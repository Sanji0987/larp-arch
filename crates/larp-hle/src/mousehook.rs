//! Direct 1:1 mouse camera (`LARP_MOUSE_CAMERA=direct`, default on when MnK is
//! active), for build 1.0.2.1 (RVAs from the preferred base `0x140000000`). Set
//! `LARP_MOUSE_CAMERA=stick` (or `0`/`off`) to restore emulated right-stick
//! camera control (`gameinput::mouse`).
//!
//! Ported from Darner (`crates/darner-hle/src/mousehook.rs`, GPL-3.0,
//! TrustNo1, git.gtahub.st/trustno1/Darner): the look hook and the radial
//! wheel check.
//!
//! Hooks `look_pull` (`0x140e4e3d0`), the one consumer that fills the
//! `LookInputBlock` `(dHeading, dPitch)` radian deltas for both of the
//! title's look cameras. When it returns, the raw mouse motion since the last
//! call, times the sensitivity and the title's own zoom scale (`[block +
//! 0x30]`, `[block + 0x34]`), is added to the deltas `[block + 0x00]`
//! (heading) and `[block + 0x04]` (pitch): no stick, no dead zone, no
//! acceleration, and a light smoothing that loses no count ([`MouseSmoother`];
//! 10 ms by default, `LARP_MOUSE_SMOOTH_MS=0` for exact 1:1). Through a scope the zoom scale is no more than the
//! magnification asks for (`mouse::scoped_zoom_scale`). While the weapon / radio
//! wheel is open the mouse picks a wheel slot on the right stick instead
//! (`gameinput::mouse`). Nothing is hooked unless the hook's prologue matches
//! that build's bytes.
//!
//! Motion waits for the camera however long the title takes to ask for it:
//! a long frame (a pipeline being made, a streaming hitch) hands over all of
//! it at the next call instead of losing it. It is dropped only where the
//! view must not move afterwards: the mouse let go, the wheel opened or
//! closed, the mouse put on a stick (`right_stick_mouse`, a drag, flying),
//! and while the title is paused or in a menu and no longer asks for the
//! camera ([`refresh_hud_state_cache`]).

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::Instant;

use larp_loader::callhook::{self, Regs};

use crate::modules::gameinput::mouse;

const PREFERRED: usize = 0x1_4000_0000;
const LOOK_PULL: usize = 0x00e4_e3d0;
const LOOK_PULL_PROLOGUE: [u8; 8] = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53];

const ENGINE_TIME_MS: usize = 0x0abb_ef40;
const UI_FRONTEND_ACTIVE: usize = 0x0984_8c01;
const USER_PAUSE: usize = 0x0abb_e2e0;
const MENU_PAUSE: usize = 0x0abb_e2e1;
const SYS_PAUSE: usize = 0x0744_6278;
const LOCAL_PLAYER: usize = 0x0ab5_6e38;
const UI_HUD_MGR: usize = 0x0999_abd8;
const HUD_STD_STATE_VFN: usize = 0x04df_8430;

/// The weapon / equipment / radio wheel.
const HUD_QUICK_SELECT: u32 = crate::namehash::joaat("hud_quick_select");
const HUD_PAUSE_MENU: u32 = crate::namehash::joaat("pause_menu");
const HUD_SHOP_MENU: u32 = crate::namehash::joaat("shop_menu");

/// Radians per mouse count at `sensitivity = 1.0` (Darner's default).
const DEFAULT_CAMERA_SENS: f32 = 0.0015;
/// The camera counts as live while the title asked for it this recently
/// ([`camera_live`]). Not a bound on the motion handed over: see [`take_motion`].
const LIVE_US: u64 = 100_000;
/// The longest `LARP_MOUSE_SMOOTH_MS` taken.
const MAX_MOUSE_SMOOTH_MS: f32 = 200.0;
/// The smoothing with nothing asked: half the 20 ms of the stick path's
/// filter (`gameinput::mouse`'s `smooth_mouse_stick`), which the mouse went
/// through before it turned the camera only. Raw counts arrive in clumps
/// under Wine; a little of that filter takes the steps out of a slow turn.
const DEFAULT_MOUSE_SMOOTH_MS: f32 = 10.0;
/// A second look camera that asks within this time gets the same motion.
const BLEND_US: u64 = 1_500;
/// Maximum age of the cached radial-wheel hint before falling back to a live HUD check.
const RADIAL_HINT_MAX_AGE_US: u64 = 50_000;

/// The mapped title image once its build-1.0.2.1 prologue matched (0: not matched).
/// Populated whenever MnK is enabled so HUD/wheel queries work under both
/// `LARP_MOUSE_CAMERA=direct` and `LARP_MOUSE_CAMERA=stick`.
static IMAGE_BASE: AtomicUsize = AtomicUsize::new(0);
/// The image, once the look hook is in (0: not hooked).
static BASE: AtomicUsize = AtomicUsize::new(0);
static AFTER: AtomicUsize = AtomicUsize::new(0);
/// Cached radial-wheel flag refreshed on the 8 ms poll so `look_returned` avoids
/// walking the HUD table on the camera thread.
static RADIAL_WHEEL_CACHED: AtomicBool = AtomicBool::new(false);
static RADIAL_WHEEL_CACHED_US: AtomicU64 = AtomicU64::new(0);
/// When the title last asked for the camera (µs since [`START`]; 0: never).
static LAST_LOOK_US: AtomicU64 = AtomicU64::new(0);
/// The direct camera drains its own copy of each whole input packet.
static CAMERA: LazyLock<CameraMotion> = LazyLock::new(CameraMotion::default);

#[derive(Default)]
struct CameraMotion {
    pending: AtomicU64,
    state: Mutex<CameraState>,
}

#[derive(Default)]
struct CameraState {
    last: Option<(usize, u64, f32, f32)>,
    smoother: MouseSmoother,
}

impl CameraMotion {
    fn add(&self, dx: i32, dy: i32) {
        mouse::add_packet(&self.pending, dx, dy);
    }

    fn clear(&self) {
        // Serialize with the camera drain so a hand-out that started before
        // the clear cannot refill the blend cache after it.
        let mut state = lock(&self.state);
        self.pending.store(0, Ordering::Relaxed);
        state.last = None;
        state.smoother.reset();
    }

    fn take(&self, block: usize, now_us: u64, smooth_ms: f32) -> (f32, f32) {
        let mut state = lock(&self.state);
        if let Some((last_block, last_us, x, y)) = state.last
            && block != last_block && last_block != 0 && now_us.saturating_sub(last_us) < BLEND_US
        {
            return (x, y);
        }
        let (dx, dy) = mouse::take_packets(&self.pending);
        let (x, y) = state.smoother.step(dx, dy, now_us, smooth_ms);
        state.last = Some((block, now_us, x, y));
        (x, y)
    }
}

static START: LazyLock<Instant> = LazyLock::new(Instant::now);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// `LARP_MOUSE_SMOOTH_MS`: the smoother's time constant in milliseconds.
/// [`DEFAULT_MOUSE_SMOOTH_MS`] when unset or not a number; 0 (off: exact 1:1)
/// for `0` or less; [`MAX_MOUSE_SMOOTH_MS`] at most.
fn parse_mouse_smooth_ms(raw: Option<&str>) -> f32 {
    match raw.and_then(|s| s.trim().parse::<f32>().ok()).filter(|v| v.is_finite()) {
        None => DEFAULT_MOUSE_SMOOTH_MS,
        Some(v) => v.clamp(0.0, MAX_MOUSE_SMOOTH_MS),
    }
}

/// The smoothing asked for (`LARP_MOUSE_SMOOTH_MS`, read once): 0.0 is exact
/// 1:1 passthrough.
static MOUSE_SMOOTH_MS: LazyLock<f32> =
    LazyLock::new(|| parse_mouse_smooth_ms(std::env::var("LARP_MOUSE_SMOOTH_MS").ok().as_deref()));

/// Residual-preserving 1:1 exponential mouse smoother: spreads uneven bursts
/// of counts (Wine delivers `WM_INPUT` in clumps) over the next camera calls
/// without losing any of them, so the total rotation is exactly the mouse's.
/// With a time constant of 0 it hands every count over at once.
#[derive(Clone, Copy, Debug, Default)]
struct MouseSmoother {
    rem_x: f32,
    rem_y: f32,
    last_us: u64,
}

impl MouseSmoother {
    fn reset(&mut self) {
        *self = Self::default();
    }

    fn step(&mut self, dx: i32, dy: i32, now_us: u64, tau_ms: f32) -> (f32, f32) {
        if !tau_ms.is_finite() || tau_ms <= 0.0 {
            return (dx as f32, dy as f32);
        }
        self.rem_x += dx as f32;
        self.rem_y += dy as f32;
        let dt_ms = if self.last_us == 0 || now_us.saturating_sub(self.last_us) > 250_000 {
            16.667
        } else {
            (now_us.saturating_sub(self.last_us) as f32 / 1000.0).clamp(1.0, 100.0)
        };
        self.last_us = now_us;
        let alpha = 1.0 - (-dt_ms / tau_ms).exp();
        let mut out_x = self.rem_x * alpha;
        let mut out_y = self.rem_y * alpha;
        self.rem_x -= out_x;
        self.rem_y -= out_y;
        // Once the mouse rests, the small tail goes out whole: every count is given.
        if dx == 0 && self.rem_x.abs() < 0.01 {
            out_x += self.rem_x;
            self.rem_x = 0.0;
        }
        if dy == 0 && self.rem_y.abs() < 0.01 {
            out_y += self.rem_y;
            self.rem_y = 0.0;
        }
        (out_x, out_y)
    }
}

fn parse_direct_camera(value: Option<&str>) -> bool {
    match value.map(|v| v.trim().to_ascii_lowercase()) {
        None => true,
        Some(v) if v.is_empty() => true,
        Some(v) => !matches!(v.as_str(), "0" | "off" | "false" | "no" | "stick" | "emulated"),
    }
}

/// Direct 1:1 mouse camera is on by default when mouse and keyboard are active,
/// unless opted out via `LARP_MOUSE_CAMERA=stick|0|off|false|emulated`.
static WANTED: LazyLock<bool> = LazyLock::new(|| {
    mouse::mnk_enabled() && parse_direct_camera(std::env::var("LARP_MOUSE_CAMERA").ok().as_deref())
});
/// Radians per count at `sensitivity = 1.0` (`LARP_MOUSE_CAMERA_SENS`).
static CAMERA_SENS: LazyLock<f32> = LazyLock::new(|| {
    std::env::var("LARP_MOUSE_CAMERA_SENS")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && (0.00005..=0.05).contains(v))
        .unwrap_or(DEFAULT_CAMERA_SENS)
});

thread_local! {
    /// Calls of `look_pull` under way on this thread: `(real_ret, block)`.
    static LOOK_CALLS: RefCell<Vec<(u64, u64)>> = const { RefCell::new(Vec::new()) };
}

fn now_us() -> u64 {
    START.elapsed().as_micros() as u64 + 1
}

fn ptr_ok(at: u64) -> bool {
    at >= 0x1_0000 && (at >> 47) == 0 && (at & 3) == 0
}

/// The mapped image's size, from its headers.
fn image_size(base: usize) -> usize {
    // SAFETY: a mapped image keeps its headers: `e_lfanew` at 0x3c, and the
    // 64-bit optional header's `SizeOfImage` at NT headers + 0x50.
    unsafe {
        let nt = base + ((base + 0x3c) as *const u32).read_unaligned() as usize;
        ((nt + 0x50) as *const u32).read_unaligned() as usize
    }
}

fn bytes(base: usize, rva: usize, n: usize) -> Vec<u8> {
    if rva.saturating_add(n) > image_size(base) {
        return Vec::new();
    }
    // SAFETY: inside the mapped image, whose headers gave its size.
    unsafe { std::slice::from_raw_parts((base + rva) as *const u8, n) }.to_vec()
}

/// Whether the direct 1:1 mouse camera hook is installed (`LARP_MOUSE_CAMERA=direct`).
pub fn active() -> bool {
    BASE.load(Ordering::Acquire) != 0
}

/// Result of probing the title's pause/shop HUD state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudMenuState {
    /// Title HUD probe is not available (e.g. another build or uninitialized image base):
    /// do not suppress vehicle overrides.
    Unavailable,
    /// HUD table resolved and no pause/shop menu is open.
    Closed,
    /// Frontend/pause flag or `pause_menu` / `shop_menu` component is visible.
    Open,
    /// HUD probe is active on build 1.0.2.1, but the local player pointer is
    /// null or `hud_table()` could not resolve: fail closed for vehicle overrides.
    Unknown,
}

impl HudMenuState {
    /// Whether vehicle keyboard overrides (`driving` / `flying`) must yield.
    pub fn blocks_vehicle_overrides(self) -> bool {
        matches!(self, Self::Open | Self::Unknown)
    }
}

/// Refreshes the cached HUD state `(radial_wheel, hud_menu)` from the 8 ms input poll thread.
///
/// The same read says whether the title is paused or in a menu (`Open`, or `Unknown`, which
/// fails closed). Motion gathered there while the title does not ask for the camera is
/// dropped, so the view does not jump when play goes on. A title that still asks (a state it
/// calls a pause while the player aims) keeps its motion: only the two together drop it, and a
/// long frame in play is neither.
pub fn refresh_hud_state_cache() -> (bool, HudMenuState) {
    let (wheel, hud_menu) = query_hud_state();
    let now = now_us();
    RADIAL_WHEEL_CACHED.store(wheel, Ordering::Relaxed);
    RADIAL_WHEEL_CACHED_US.store(now, Ordering::Release);
    static LAST_HUD_MENU: AtomicU8 = AtomicU8::new(u8::MAX);
    note_hud_menu(&LAST_HUD_MENU, hud_menu);
    let paused = hud_menu.blocks_vehicle_overrides();
    if drops_paused_motion(paused, LAST_LOOK_US.load(Ordering::Relaxed), now) {
        clear_motion();
    }
    (wheel, hud_menu)
}

/// Logs `state` when it differs from the last one noted in `last`, and says
/// whether it did. The state decides whether the vehicle keys drive, and a
/// release build's log shows info lines only.
fn note_hud_menu(last: &AtomicU8, state: HudMenuState) -> bool {
    let changed = last.swap(state as u8, Ordering::Relaxed) != state as u8;
    if changed {
        tracing::info!(
            ?state,
            vehicle_keys_yield = state.blocks_vehicle_overrides(),
            "vehicle controls: pause / shop menu state changed"
        );
    }
    changed
}

/// Whether motion waiting for the camera is dropped at a poll: the title is
/// paused or in a menu, and it last asked for the camera at `last_look_us`
/// (0: never), [`LIVE_US`] or more before `now_us`.
fn drops_paused_motion(paused: bool, last_look_us: u64, now_us: u64) -> bool {
    paused && (last_look_us == 0 || now_us.saturating_sub(last_look_us) >= LIVE_US)
}

fn cached_radial_wheel_active() -> bool {
    let last = RADIAL_WHEEL_CACHED_US.load(Ordering::Acquire);
    if last != 0 && now_us().saturating_sub(last) <= RADIAL_HINT_MAX_AGE_US {
        RADIAL_WHEEL_CACHED.load(Ordering::Relaxed)
    } else {
        is_radial_wheel_active()
    }
}

/// Raw mouse motion (counts), from `WM_INPUT` while the mouse is captured.
pub fn add_motion(dx: i32, dy: i32) {
    if BASE.load(Ordering::Relaxed) != 0 {
        CAMERA.add(dx, dy);
    }
}

/// Drops motion not yet given to the camera (the mouse was let go, the wheel
/// opened or closed, the mouse went to a stick, the title paused and stopped
/// asking), with what the smoother still owed.
pub fn clear_motion() {
    CAMERA.clear();
}

/// Whether the mouse turns the camera directly now: the hook is in, the
/// title asked for the camera lately, and no weapon / radio wheel is open.
/// Otherwise the mouse goes to the right stick.
pub fn camera_live() -> bool {
    if BASE.load(Ordering::Relaxed) == 0 || mouse::right_stick_mouse_active() {
        return false;
    }
    let last = LAST_LOOK_US.load(Ordering::Relaxed);
    last != 0 && now_us().saturating_sub(last) < LIVE_US && !cached_radial_wheel_active()
}

/// The motion since the last hand-out; repeated for the second camera that
/// asks within [`BLEND_US`].
fn take_motion(block: usize) -> (f32, f32) {
    let now = now_us();
    LAST_LOOK_US.store(now, Ordering::Relaxed);
    // Keep all accumulated motion even after a long frame. Capture and
    // routing changes discard their own motion through clear_motion.
    CAMERA.take(block, now, *MOUSE_SMOOTH_MS)
}

unsafe extern "C" fn look_entered(regs: *mut Regs) {
    // SAFETY: `callhook`'s saved volatile registers and stack return slot.
    let regs = unsafe { &mut *regs };
    let block = regs.rcx;
    if !ptr_ok(block) {
        return;
    }
    LOOK_CALLS.with(|c| c.borrow_mut().push((regs.ret, block)));
    regs.ret = AFTER.load(Ordering::Relaxed) as u64;
}

unsafe extern "C" fn look_returned(_rax: u64, slot: *mut u64) {
    let Some((ret, block)) = LOOK_CALLS.with(|c| c.borrow_mut().pop()) else {
        crate::hook_return_lost("the mouse look hook (mousehook)");
    };
    // SAFETY: `after_code`'s return-address slot on the stack.
    unsafe { *slot = ret };

    if !mouse::mouse_captured() {
        clear_motion();
        LAST_LOOK_US.store(now_us(), Ordering::Relaxed);
        return;
    }
    if cached_radial_wheel_active() || mouse::right_stick_mouse_active() {
        clear_motion();
        // Keep `LAST_LOOK_US` fresh while the title is actively calling `look_pull`
        // so releasing Alt / drag / radial wheel hands back directly to `camera_live()`
        // without a 1-poll fallback into `smooth_mouse_stick`.
        LAST_LOOK_US.store(now_us(), Ordering::Relaxed);
        return;
    }
    let (dx, dy) = take_motion(block as usize);
    if dx == 0.0 && dy == 0.0 {
        return;
    }
    let [dx, dy] = crate::modules::gameinput::relative_look_counts(dx as f32, dy as f32);
    let _ = std::panic::catch_unwind(|| {
        let base = BASE.load(Ordering::Relaxed);
        let sens = *CAMERA_SENS * mouse::camera_look_sensitivity();
        let invert_y = mouse::look_invert_y();
        // SAFETY: `block` is the live `LookInputBlock` whose callee just
        // filled `+0x00..+0x38`; `base + ENGINE_TIME_MS` lies inside mapped `.data`.
        unsafe {
            let zoom_x = (block as *const u8).add(0x30).cast::<f32>().read_unaligned();
            let zoom_y = (block as *const u8).add(0x34).cast::<f32>().read_unaligned();
            let sx = if zoom_x.is_finite() && (0.02..=2.0).contains(&zoom_x) { zoom_x } else { 1.0 };
            let sy = if zoom_y.is_finite() && (0.02..=2.0).contains(&zoom_y) { zoom_y } else { 1.0 };
            // Through a scope, slower the more it magnifies.
            let (sx, sy) = (mouse::scoped_zoom_scale(sx), mouse::scoped_zoom_scale(sy));
            // Z up, right handed: the mouse right (+dx) turns clockwise
            // (-heading), the mouse up (-dy) raises the pitch.
            let dh = -dx * sens * sx;
            let dp = if invert_y { dy } else { -dy } * sens * sy;
            let heading_ptr = (block as *mut u8).cast::<f32>();
            let pitch_ptr = (block as *mut u8).add(0x04).cast::<f32>();
            let cur_h = heading_ptr.read_unaligned();
            let cur_p = pitch_ptr.read_unaligned();
            heading_ptr.write_unaligned(if cur_h.is_finite() { cur_h + dh } else { dh });
            pitch_ptr.write_unaligned(if cur_p.is_finite() { cur_p + dp } else { dp });
            // The block's "looked lately" fields, as a stick that moved.
            let now_ms = ((base + ENGINE_TIME_MS) as *const u32).read_unaligned();
            (block as *mut u8).add(0x8c).cast::<f32>().write_unaligned(1.0);
            (block as *mut u8).add(0x90).cast::<u32>().write_unaligned(now_ms);
            (block as *mut u8).add(0x94).write(1);
        }
    });
}

/// Whether the HUD component `hash` is shown, from the HUD manager's sorted
/// table (`count` entries at `entries`).
unsafe fn hud_comp_visible(base: usize, entries: u64, count: usize, hash: u32) -> bool {
    let (mut lo, mut hi) = (0usize, count);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let entry = entries + (mid * 16) as u64;
        // SAFETY: the caller checked `entries` points at a table of `count` entries.
        let entry_hash = unsafe { (entry as *const u32).read_unaligned() };
        match entry_hash.cmp(&hash) {
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
            std::cmp::Ordering::Equal => {
                // SAFETY: each pointer is checked before it is read through.
                unsafe {
                    let comp = ((entry + 8) as *const u64).read_unaligned();
                    if !ptr_ok(comp) {
                        return false;
                    }
                    let vtbl = (comp as *const u64).read_unaligned();
                    if !ptr_ok(vtbl)
                        || ((vtbl + 0x28) as *const u64).read_unaligned()
                            != (base + HUD_STD_STATE_VFN) as u64
                    {
                        return false;
                    }
                    if ((comp + 0x3a) as *const u8).read() != 2
                        || ((comp + 0x38) as *const u16).read_unaligned() != 0
                    {
                        return false;
                    }
                    let vis = ((comp + 0x34) as *const u32).read_unaligned();
                    return (vis & 2) != 0 || (vis & 1) == 0;
                }
            }
        }
    }
    false
}

/// The HUD table, when it is there: `(entries, count)`.
unsafe fn hud_table(base: usize) -> Option<(u64, usize)> {
    // SAFETY: `base + UI_HUD_MGR` lies in the known build's `.data`; the
    // manager is checked before it is read through.
    unsafe {
        let mgr = ((base + UI_HUD_MGR) as *const u64).read_unaligned();
        if !ptr_ok(mgr) {
            return None;
        }
        let entries = ((mgr + 0x20) as *const u64).read_unaligned();
        let count = ((mgr + 0x28) as *const u16).read_unaligned() as usize;
        ((1..=4096).contains(&count) && ptr_ok(entries)).then_some((entries, count))
    }
}

/// Returns the verified build-1.0.2.1 title image base for read-only HUD queries,
/// independent of whether the direct look hook (`BASE`) is installed.
fn hud_query_base() -> usize {
    IMAGE_BASE.load(Ordering::Acquire)
}

/// Classifies `(radial_wheel_active, HudMenuState)` from probe inputs so unit
/// tests can cover every fallback path without live title memory.
fn resolve_hud_state(
    hook_active: bool,
    pause_flag: bool,
    has_local_player: bool,
    table_result: Option<(bool, bool)>,
) -> (bool, HudMenuState) {
    if !hook_active {
        return (false, HudMenuState::Unavailable);
    }
    if pause_flag {
        return (false, HudMenuState::Open);
    }
    if !has_local_player {
        return (false, HudMenuState::Unknown);
    }
    match table_result {
        Some((_, true)) => (false, HudMenuState::Open),
        Some((wheel, false)) => (wheel, HudMenuState::Closed),
        None => (false, HudMenuState::Unknown),
    }
}

/// Queries `(radial_wheel_active, hud_menu_state)` from the title's HUD flags and table.
fn query_hud_state() -> (bool, HudMenuState) {
    let base = hud_query_base();
    if base == 0 {
        return resolve_hud_state(false, false, false, None);
    }
    // SAFETY: `IMAGE_BASE` is set only for the known build; the RVAs lie in its `.data`.
    unsafe {
        let pause_flag = *((base + UI_FRONTEND_ACTIVE) as *const u8) != 0
            || *((base + USER_PAUSE) as *const u8) != 0
            || *((base + MENU_PAUSE) as *const u8) != 0
            || *((base + SYS_PAUSE) as *const u8) != 0;
        if pause_flag {
            return resolve_hud_state(true, true, false, None);
        }
        let has_local_player = ((base + LOCAL_PLAYER) as *const u64).read_unaligned() != 0;
        if !has_local_player {
            return resolve_hud_state(true, false, false, None);
        }
        let table_result = hud_table(base).map(|(entries, count)| {
            let menu_or_shop = hud_comp_visible(base, entries, count, HUD_PAUSE_MENU)
                || hud_comp_visible(base, entries, count, HUD_SHOP_MENU);
            let wheel = !menu_or_shop && hud_comp_visible(base, entries, count, HUD_QUICK_SELECT);
            (wheel, menu_or_shop)
        });
        resolve_hud_state(true, false, true, table_result)
    }
}

/// Whether the title shows its weapon / equipment / radio wheel
/// (`hud_quick_select`), and no pause or shop menu.
pub fn is_radial_wheel_active() -> bool {
    query_hud_state().0
}

/// Places the look hook when `LARP_MOUSE_CAMERA=direct` and the image is
/// build 1.0.2.1 (its hook's prologue matches).
///
/// # Safety
/// `base` is the mapped title image and no title thread runs yet.
pub unsafe fn install(base: usize) {
    if !mouse::mnk_enabled() {
        return;
    }
    let found = bytes(base, LOOK_PULL, LOOK_PULL_PROLOGUE.len());
    if found != LOOK_PULL_PROLOGUE {
        if *WANTED {
            tracing::warn!(
                ?found,
                "mouse camera: the title's look function differs (another build?): the mouse stays on the right stick"
            );
        }
        return;
    }
    IMAGE_BASE.store(base, Ordering::Release);
    if !*WANTED {
        return;
    }
    let stub = match callhook::after_stub(look_returned) {
        Ok(stub) => stub,
        Err(e) => {
            tracing::warn!(error = %e, "mouse camera: no direct camera (after_stub failed)");
            return;
        }
    };
    AFTER.store(stub, Ordering::Relaxed);
    BASE.store(base, Ordering::Release);
    // SAFETY: the caller's promise; `hook_entry` checks the 8-byte prologue again.
    match unsafe { callhook::hook_entry(base + LOOK_PULL, &LOOK_PULL_PROLOGUE, look_entered) } {
        Ok(()) => tracing::info!(
            at = format_args!("{:#x}", PREFERRED + LOOK_PULL),
            radians_per_count = *CAMERA_SENS,
            "mouse camera: direct 1:1 camera hook installed (LARP_MOUSE_CAMERA=direct)"
        ),
        Err(e) => {
            BASE.store(0, Ordering::Release);
            tracing::warn!(error = %e, "mouse camera: hook not placed; the mouse stays on the right stick");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::Ordering;

    use super::*;

    static TEST_STATE_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn motion_gathered_over_a_long_frame_is_handed_over_whole() {
        let camera = CameraMotion::default();
        camera.add(3, -2);
        assert_eq!(camera.take(0x1000, 1_000_000, 0.0), (3.0, -2.0));
        // A hitch of half a second, far past the old 100 ms: nothing is lost.
        camera.add(40, 25);
        camera.add(10, 5);
        assert_eq!(camera.take(0x1000, 1_500_000, 0.0), (50.0, 30.0));
        // The very first call ever hands over what waits as well.
        camera.clear();
        camera.add(7, 7);
        assert_eq!(camera.take(0x1000, 5_000_000, 0.0), (7.0, 7.0));
        // And what was handed over is gone.
        assert_eq!(camera.take(0x1000, 5_016_000, 0.0), (0.0, 0.0));
    }

    #[test]
    fn a_second_camera_within_the_blend_window_gets_the_same_motion() {
        let camera = CameraMotion::default();
        camera.add(12, -4);
        assert_eq!(camera.take(0x1000, 2_000_000, 0.0), (12.0, -4.0));
        // Another block inside 1,500 us: the same, and new motion waits.
        camera.add(100, 100);
        assert_eq!(camera.take(0x2000, 2_000_900, 0.0), (12.0, -4.0));
        // Past the window the other block takes what waits.
        assert_eq!(camera.take(0x2000, 2_002_000, 0.0), (100.0, 100.0));
    }

    #[test]
    fn cleared_motion_does_not_reach_the_camera() {
        let camera = CameraMotion::default();
        camera.add(500, 500);
        camera.clear();
        assert_eq!(camera.take(0x1000, 3_000_000, 0.0), (0.0, 0.0));
    }

    #[test]
    fn clearing_between_cameras_discards_the_previous_sample_and_tail() {
        for smooth in [0.0, 10.0] {
            let camera = CameraMotion::default();
            camera.add(12, -4);
            assert_ne!(camera.take(1, 10_000, smooth), (0.0, 0.0));
            camera.clear();
            assert_eq!(camera.take(2, 10_900, smooth), (0.0, 0.0));
            camera.add(7, -3);
            assert_eq!(camera.take(2, 20_000, 0.0), (7.0, -3.0));
        }
    }

    #[test]
    fn each_camera_sample_keeps_the_axes_of_a_packet_together() {
        let camera = CameraMotion::default();
        std::thread::scope(|scope| {
            let writer = scope.spawn(|| {
                for _ in 0..4096 {
                    camera.add(1, -1);
                }
            });
            let mut total = 0.0;
            while !writer.is_finished() {
                let (x, y) = camera.take(1, 5000, 0.0);
                assert_eq!(x, -y);
                total += x;
            }
            writer.join().unwrap();
            let (x, y) = camera.take(1, 6000, 0.0);
            assert_eq!(x, -y);
            assert_eq!(total + x, 4096.0);
        });
    }

    #[test]
    fn unsmoothed_motion_is_exact_and_smoothed_motion_loses_no_count() {
        // 0.0 is passthrough: every count at once, nothing kept back.
        let mut exact = MouseSmoother::default();
        assert_eq!(exact.step(17, -9, 1_000, 0.0), (17.0, -9.0));
        assert_eq!(exact.step(0, 0, 9_000, 0.0), (0.0, 0.0));
        assert_eq!((exact.rem_x, exact.rem_y), (0.0, 0.0));
        assert_eq!(exact.step(-3, 4, 17_000, f32::NAN), (-3.0, 4.0));

        // A clump of 80 counts in one call, then rest: spread over the calls
        // that follow, and the sum is the clump's.
        let mut s = MouseSmoother::default();
        let (mut now, mut sum_x, mut sum_y, mut largest) = (1_000_000u64, 0.0f32, 0.0f32, 0.0f32);
        for i in 0..400 {
            let (dx, dy) = if i == 0 { (80, -40) } else { (0, 0) };
            let (x, y) = s.step(dx, dy, now, 20.0);
            largest = largest.max(x.abs());
            sum_x += x;
            sum_y += y;
            now += 8_000;
        }
        assert!(largest < 80.0 * 0.6, "the clump is spread, the largest step was {largest}");
        assert!((sum_x - 80.0).abs() < 0.001, "{sum_x}");
        assert!((sum_y + 40.0).abs() < 0.001, "{sum_y}");
        assert_eq!((s.rem_x, s.rem_y), (0.0, 0.0));

        s.step(50, 50, now, 20.0);
        s.reset();
        assert_eq!(s.step(0, 0, now + 8_000, 20.0), (0.0, 0.0));
    }

    #[test]
    fn the_smoothing_time_is_half_the_stick_filters_by_default_and_bounded() {
        // Unset or unreadable: the default, half of the stick filter's 20 ms.
        assert_eq!(DEFAULT_MOUSE_SMOOTH_MS, 10.0);
        assert_eq!(parse_mouse_smooth_ms(None), 10.0);
        assert_eq!(parse_mouse_smooth_ms(Some("")), 10.0);
        assert_eq!(parse_mouse_smooth_ms(Some("lots")), 10.0);
        assert_eq!(parse_mouse_smooth_ms(Some("NaN")), 10.0);
        // 0 (or less) is exact 1:1.
        assert_eq!(parse_mouse_smooth_ms(Some("0")), 0.0);
        assert_eq!(parse_mouse_smooth_ms(Some("-5")), 0.0);
        // Asked for, it is what was asked, to the bound.
        assert_eq!(parse_mouse_smooth_ms(Some(" 12.5 ")), 12.5);
        assert_eq!(parse_mouse_smooth_ms(Some("20")), 20.0);
        assert_eq!(parse_mouse_smooth_ms(Some("999")), MAX_MOUSE_SMOOTH_MS);
    }

    #[test]
    fn the_default_smoothing_is_light_and_gives_every_count() {
        // A clump of 60 counts, then rest, at 60 camera updates a second.
        let mut s = MouseSmoother::default();
        let (mut now, mut sum, mut steps) = (1_000_000u64, 0.0f32, Vec::new());
        for i in 0..60 {
            let (x, _) = s.step(if i == 0 { 60 } else { 0 }, 0, now, DEFAULT_MOUSE_SMOOTH_MS);
            steps.push(x);
            sum += x;
            now += 16_667;
        }
        // Most of it at once, the rest over the next updates; within 100 ms all but a count is out.
        assert!(steps[0] > 60.0 * 0.75 && steps[0] < 60.0, "{}", steps[0]);
        assert!(steps[1] > 0.0 && steps[1] < steps[0]);
        assert!(steps[..6].iter().sum::<f32>() > 59.0);
        assert!((sum - 60.0).abs() < 0.001, "{sum}");
        // Half as strong as the stick filter's 20 ms: less is kept back each update.
        let mut full = MouseSmoother::default();
        let (first_at_20, _) = full.step(60, 0, 1_000_000, 20.0);
        assert!(steps[0] > first_at_20);
    }

    #[test]
    fn paused_motion_is_dropped_only_once_the_title_stops_asking_for_the_camera() {
        // In play nothing is dropped, however long the camera was not asked for (a hitch).
        assert!(!drops_paused_motion(false, 1_000_000, 1_000_000 + 10 * LIVE_US));
        assert!(!drops_paused_motion(false, 0, 5_000_000));
        // Paused, but the title still asks for the camera: the motion is the camera's.
        assert!(!drops_paused_motion(true, 1_000_000, 1_000_000 + LIVE_US - 1));
        // Paused and not asked for [`LIVE_US`], or never asked: dropped.
        assert!(drops_paused_motion(true, 1_000_000, 1_000_000 + LIVE_US));
        assert!(drops_paused_motion(true, 0, 5_000_000));
    }

    #[test]
    fn without_the_hook_the_title_is_neither_paused_nor_at_its_wheel() {
        // The image base is 0 in a test (upstream's test sets one under this lock): nothing is read.
        let _guard = TEST_STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(query_hud_state(), (false, HudMenuState::Unavailable));
        assert!(!is_radial_wheel_active());
    }

    /// The HUD names hash to the values the title's HUD manager keys by.
    #[test]
    fn hud_names_hash_to_the_titles_keys() {
        assert_eq!(super::HUD_QUICK_SELECT, 0x2c79_0e9c);
        assert_eq!(super::HUD_PAUSE_MENU, 0x01c4_6ad2);
        assert_eq!(super::HUD_SHOP_MENU, 0x4ce0_2008);
    }

    #[test]
    fn direct_camera_defaults_on_with_stick_opt_out() {
        assert!(parse_direct_camera(None));
        assert!(parse_direct_camera(Some("")));
        assert!(parse_direct_camera(Some("direct")));
        assert!(parse_direct_camera(Some("1")));
        assert!(parse_direct_camera(Some("native")));
        assert!(!parse_direct_camera(Some("stick")));
        assert!(!parse_direct_camera(Some("emulated")));
        assert!(!parse_direct_camera(Some("0")));
        assert!(!parse_direct_camera(Some("off")));
        assert!(!parse_direct_camera(Some("false")));
        assert!(!parse_direct_camera(Some(" OFF ")));
    }

    #[test]
    fn camera_live_is_true_immediately_after_fresh_last_look() {
        let _guard = TEST_STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prev_base = super::BASE.swap(0x1000, std::sync::atomic::Ordering::SeqCst);
        let prev_last = super::LAST_LOOK_US.swap(super::now_us(), std::sync::atomic::Ordering::SeqCst);
        let prev_wheel = super::RADIAL_WHEEL_CACHED.swap(false, std::sync::atomic::Ordering::SeqCst);
        let prev_wheel_us = super::RADIAL_WHEEL_CACHED_US.swap(super::now_us(), std::sync::atomic::Ordering::SeqCst);
        let live = super::camera_live();
        super::BASE.store(prev_base, std::sync::atomic::Ordering::SeqCst);
        super::LAST_LOOK_US.store(prev_last, std::sync::atomic::Ordering::SeqCst);
        super::RADIAL_WHEEL_CACHED.store(prev_wheel, std::sync::atomic::Ordering::SeqCst);
        super::RADIAL_WHEEL_CACHED_US.store(prev_wheel_us, std::sync::atomic::Ordering::SeqCst);
        assert!(live);
    }

    #[test]
    fn radial_wheel_hud_query_base_is_independent_of_direct_hook() {
        let _guard = TEST_STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prev_base = BASE.swap(0, Ordering::AcqRel);
        let prev_img = IMAGE_BASE.swap(0x14000_0000, Ordering::AcqRel);
        assert_eq!(hud_query_base(), 0x14000_0000);
        assert!(!active(), "direct look hook must still report inactive when BASE == 0");
        assert!(!camera_live(), "direct camera must remain inactive when BASE == 0");
        IMAGE_BASE.store(prev_img, Ordering::Release);
        BASE.store(prev_base, Ordering::Release);
    }

    #[test]
    fn resolve_hud_state_handles_unknown_table_and_uninstalled_hook() {
        assert_eq!(
            resolve_hud_state(false, false, false, None),
            (false, HudMenuState::Unavailable)
        );
        assert!(!HudMenuState::Unavailable.blocks_vehicle_overrides());

        assert_eq!(
            resolve_hud_state(true, true, false, None),
            (false, HudMenuState::Open)
        );
        assert!(HudMenuState::Open.blocks_vehicle_overrides());

        assert_eq!(
            resolve_hud_state(true, false, false, None),
            (false, HudMenuState::Unknown)
        );
        assert!(HudMenuState::Unknown.blocks_vehicle_overrides());

        assert_eq!(
            resolve_hud_state(true, false, true, None),
            (false, HudMenuState::Unknown)
        );

        assert_eq!(
            resolve_hud_state(true, false, true, Some((false, true))),
            (false, HudMenuState::Open)
        );
        assert_eq!(
            resolve_hud_state(true, false, true, Some((true, false))),
            (true, HudMenuState::Closed)
        );
        assert!(!HudMenuState::Closed.blocks_vehicle_overrides());
        assert_eq!(
            resolve_hud_state(true, false, true, Some((false, false))),
            (false, HudMenuState::Closed)
        );
    }

    /// The menu state is logged once per change: the first state, then only a
    /// different one.
    #[test]
    fn hud_menu_state_is_noted_only_when_it_changes() {
        let last = std::sync::atomic::AtomicU8::new(u8::MAX);
        assert!(note_hud_menu(&last, HudMenuState::Closed), "first state");
        assert!(!note_hud_menu(&last, HudMenuState::Closed), "same state");
        assert!(note_hud_menu(&last, HudMenuState::Open), "menu opened");
        assert!(
            note_hud_menu(&last, HudMenuState::Unknown),
            "HUD unreadable"
        );
        assert!(
            !note_hud_menu(&last, HudMenuState::Unknown),
            "still unreadable"
        );
        assert!(note_hud_menu(&last, HudMenuState::Closed), "menu closed");
    }
}
