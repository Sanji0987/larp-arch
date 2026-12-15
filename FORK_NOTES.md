# `cnf-cachyos` — Fork Notes & Cross-Chat Handoff

> **For every AI assistant / chat window working in this repo:**
> Start with [INDEX.md](INDEX.md) and read this file before making changes.
> Keep all personal paths, usernames, game files, saves, logs, and tokens **out of this repository**
> (tracked files *and* commit messages).

---

## 1. Fork Overview & Upstream Base

- **Upstream:** `upstream`. Development and review happen on `the upstream repository`;
  `the upstream repository` mirrors the same `main`.
- **Upstream base:** `main` at `76a835b5` (2026-12-15, evening; the previous bases were `07e095bb`,
  `86f734ef` (after the `v1.4-rc.1` tag), `1543b9a6`, `c04fc84d`, `2447376` and `9344c6e`).
- **Fork delta:** a short stack of commits on top of that base (`git log --oneline 76a835b5..HEAD`):
  two Wine survival fixes, one release-telemetry commit, the fork's mouse & keyboard commits, four
  upstream PRs carried until upstream merges them, the depth of field row, `#2563`'s density sliders, and
  a Smooth keyboard steering row, and tooling/docs. Section 2 lists them. The `76a835b5` re-base kept the fork's log mirror block (item 1)
  ahead of upstream's in-place startup read (`#6868`, `prepare_owned`), and the refresh-span trial's
  stale check without the `settling` timer upstream took out of that block (`#6872`). The `07e095bb` re-base merged
  upstream's pause / shop menu probe (`#6718`: `HudMenuState`, `refresh_hud_state_cache`, the vehicle keys
  yield in those menus, and `Q` held for the radio stays D-pad Left across `Tab`) with the fork's motion
  drop: `refresh_hud_state_cache` also drops the camera motion gathered while the menu state is `Open` or
  `Unknown` and the title no longer asks for the camera (the fork's `hud_state` and
  `refresh_radial_wheel_cache` are gone; `Unavailable`, no hook, is not a pause). It kept both sets of new
  statics in `mouse.rs` (upstream's radio latch, the fork's scope zoom) and upstream's reworded docs rows
  with the fork's auto-center and density rows. The `86f734ef` re-base dropped
  two items upstream now has: the RT helper shaders' `StructuredBuffer<uint>` (merged as `#6041`, item 1)
  and `#4872`'s mouse retake with both of its follow-ups (merged as `#6492`, item 14). It kept upstream's
  new boat seat test beside the fork's auto-center test, put the density sliders beside upstream's new
  Draw distance scale row (`#6574`, `Target::DrawScale`; the three rows are independent), kept upstream's
  reworded Russian strings (`#6536`) with the fork's keys added in sorted order, and kept upstream's
  `LARP_SKIP_INTRO` row (now any switch word) with `LARP_TURN_LIMIT` after `LARP_SKIP_BINK`. Upstream's
  Windows cache default moves to `<game folder>.larp-cache` only when `LARP_GAME_DIR` is set; without it the
  cache stays in `%LOCALAPPDATA%\larp\cache`. The `1543b9a6` re-base kept the
  fork's input over upstream's: upstream's radial wheel selector (`#3890`) is taken out (its statics,
  functions and tests) because the fork's `RadialWheel` drives the wheel, while its `hud_query_base` is
  used, so the wheel is seen in both camera modes; upstream's translated F10 Controls (`#6309`) are
  merged, with the fork's auto-center label (its real hold time) and description, and the fork's scope
  rows return upstream's (screen, log) save pair. The `c04fc84d` re-base dropped two fixes upstream now has (the
  16 GiB Wine alias-pool threshold and `WS_POPUP` borderless, `#4195`) and merged three spots: upstream's
  soft-trigger test beside the fork's mouse tests, the scope zoom after upstream's soft trigger
  (`#5656`) in `mnk_pad`, and the logging commit's `on_wine` re-export, which upstream now makes itself.
  The `9344c6e` re-base had put the turn-limit test beside upstream's render-phase test and `#4872`'s
  focus retake beside upstream's pad map-cursor ownership (`#4276`; its tests use `INPUT_TEST_LOCK`).
- **No another fork cross-ports.** Item 23 adapts a vodka idea. The following changes already came
  from upstream and should be skipped during a sync.
  - Classic PC as the default controls profile (`#2471`) and the direct 1:1 mouse camera (`1cb294f`).
  - Pipeline warm manifest, seeded catalog index, cached root signatures, worker boosts (`#2007`).
  - `Tab + Q` = `LB + RB` at the wheel (upstream's `lb_key_held`); the fork's own version was dropped.
  - Every press and wheel notch delivered through hitches (`7b04715`), which also covers open PR `#3596`.
- **Not carried forward:** the earlier fork's warm-start preloading (`LARP_PRELOAD_USED`,
  `LARP_VKD3D_APP_CACHE`), VRAM-pressure texture drop (`LARP_CARD_BUDGET_MB`), live commit mem-guard,
  shared shader code-table pool, Wayland cursor mouse source; `#3527`'s follow-up `7bc04c0` (a per-button
  state rewrite that predates upstream's held/pressed word; the fork guards the same race in one line).
- **Snapshots (never rewritten):** tag `good/20261211-3571cec` (the stack with items 19–21 on `2447376`,
  the best build in play so far; compare new builds against it), tag `good/20261211-dd55ec8` (the stack on
  `9344c6e`, approved in play), branch `backup/main-20261211-c601a92` (`main` before it moved to the
  `2447376` build), tag `good/20261211-smooth30` (`0620141`, the last build on `d964563`,
  which played very well), `backup/20261208-9b3d8db` (the `9b3d8db` sync, which
  played worse than the build before it), `backup/pre-9b3d8db-sync` (`0620141`, on `d964563`),
  `backup/pre-clean-upstream-sync` (`0c350e1`), `backup/pre-v1.1.9-sync` (`9de9f6c`),
  `backup/pre-v1.1.6-sync` (`cbf8a56`).

---

## 2. Fork Commits (on top of `76a835b5`)

### Wine survival fixes (1 here, plus item 19)

Each is a single, self-contained commit with its own unit test. Fix 4 is gated on `on_wine()`, so
native Windows behaviour is unchanged (`CONTRIBUTING.md` Rule 2); fixes 1 and 19 change shader source on
every platform, in a form both compilers accept. Fixes 1, 2 and 3 are upstream now and were dropped.

1. *(dropped in the `86f734ef` re-base: upstream `#6041`)* **`fix(gpu/rt)` — Wine-native RT helper shaders** (`crates/larp-gpu/src/rt.rs`).
   `DECODE`, `POSITIONS`, `INSTANCES` and `TRIANGLES` use `StructuredBuffer<uint>` /
   `RWStructuredBuffer<uint>` instead of byte-address buffers, so Wine's builtin `d3dcompiler_47.dll`
   compiles them without a winetricks override (`COPY` was converted upstream). Upstream's bounds checks
   in `DECODE` and `POSITIONS` (`c5f9a1d`) are kept; only the buffer accesses changed. The buffers are root
   descriptors, where a structured `uint` buffer is valid. Not Wine-gated.
   Test: `all_rt_and_host_helper_shaders_compile_under_d3dcompile` (runs a real `D3DCompile`).
2. *(dropped in the `c04fc84d` re-base)* The 16 GiB alias-pool sharing threshold under Wine: upstream's
   `share_under(wine)` in `cardmem.rs` has the same 16 GiB line.
3. *(dropped in the `c04fc84d` re-base)* `WS_POPUP` borderless fullscreen under Wine: merged upstream as
   `#4195`.
4. **`feat(logging)` — rotated `larp.log` and default `stalls.log`**
   (`crates/larp-core/src/logging.rs`, `crates/larp-gpu/src/stall.rs`, `apps/larp/src/run.rs`, the
   `set_stall_log_dir` re-exports in both `lib.rs`, `docs/environment-variables.md`; `on_wine` is
   upstream's, from `larp_core::wine`). Under Wine, `tracing` output is mirrored to
   `<data_dir>/larp.log` (the previous run rotates to `larp.log.old`; if rotation fails the file is
   appended to). `LARP_LOG_FILE=<path>` overrides, `0`/`off`/`none` disables. `stalls.log` falls back to
   the data directory when `LARP_DATA_DIR` is unset. Tests: `logging::file_tests`.

### Release telemetry (1)

5. **`diag(gpu+loader)` — info/warn diagnostics for release builds** (release builds log at `info`):
   - `hostmem.rs`: upstream's memory-account line is written at `info` every 30 s (upstream writes it
     at `info` only once the card passes its budget).
   - `pipeline/blobs.rs`: the first refused cached blob is a `warn`; the counts line is `info`.
   - `pipeline/make.rs`: wait-episode lines and "host pipelines: all made" at `info`, plus the blob
     counts line when the worker queue drains.
   - `larp-loader/src/stacks.rs`: stall stack dumps also go to `tracing::warn!`, so they reach `larp.log`.

### Mouse & keyboard (fork, 3 commits; `crates/larp-hle` only)

6. **Cursor capture under Wine:** the cursor is clipped to the client area, a pixel in from each edge,
   and never warped. Upstream's 1×1 centre clip with `SetCursorPos` is not held by Wayland compositors.
   One rectangle (`capture_rect`) serves both the clip and upstream's re-clip check (`keep_clipped`,
   `#3189`), so under Wine the check finds the clip it set. Native Windows keeps the centre lock.
7. **No mouse on the right stick in play** (`mouse_route`): with the direct camera the mouse reaches a
   stick only in the weapon / radio wheel, while `right_stick_mouse` (Alt) is held, in a stick drag, and
   with `flight_mouse`.
8. **No motion lost over long frames** (`take_motion_at`, `drops_paused_motion`): the camera gets all the
   motion since it last asked; motion is dropped only when the mouse is let go, the wheel opens or closes,
   the mouse goes to a stick, or the title is paused and has stopped asking for the camera.
9. **`LARP_MOUSE_SMOOTH_MS`** (default `10`, `0` = exact 1:1, up to `200`): count-preserving smoother for
   the direct camera (`MouseSmoother`).
10. **Weapon wheel:** the mouse is a cursor inside the wheel (`RadialWheel`), centred at each opening.
    Upstream's own selector (`#3890`, a sensitivity-scaled disc with a 0.35 least push) is removed in
    the fork so only this one runs; the wheel is read through upstream's `hud_query_base`.
11. **Vehicle camera auto-center defaults to `auto`** with a 3 s hold
    (`LARP_VEHICLE_AUTO_CENTER_DELAY_MS`, 250–15000), through upstream's `default_vehicle_auto_center`.
12. **Stuck-button guard** for `#3527`: a button pressed again while the check runs stays held.

### Upstream PRs carried until upstream merges them (drop each one then)

13. **`#3362`** — takes out the title's limit on the camera's turn between frames (about 330°/s), so fast
    mouse turns are not clipped and DLSS / frame generation get true motion. `LARP_TURN_LIMIT=1` keeps it.
14. *(dropped in the `86f734ef` re-base: upstream `#6492`, with the foreground guard and the race test)*
    **`#4872`** — takes the mouse back after the map, F10 or a focus loss without needing a mouse move.
15. **`#3527`** (first commit) — lets go of mouse buttons whose up message the window never got.
16. **`#3931`** — the mouse wheel zooms sniper and marksman scopes (D-pad Up / Down, one press a notch, at
    most 3 waiting); `scroll_scope_zoom` in `controls.ini` / F10. Re-fitted to upstream's wheel code: through
    a zooming scope the wheel goes to the zoom queue, everywhere else upstream's notch presses are unchanged.
17. **`#3932`** (its last commit; the other two are upstream or `#3931`) — scopes turn slower the more they
    magnify; `scope_sensitivity` scales every zoom level. Both F10 rows use upstream's settings stores.

### Tooling & docs

18. `scripts/build-cachyos.sh`, `FORK_NOTES.md`, `INDEX.md`, and the docs rows for the fork's defaults.

### Added in the `2447376` build (`good/20261211-3571cec`), carried since

19. **`fix(gpu/overlay)` — the F10/F9 menu blend pass under Wine** (`crates/larp-gpu/src/overlay.rs`): the
    pass read a `ByteAddressBuffer` and embedded `[RootSignature(...)]`, which Wine's vkd3d-shader compiler
    cannot build, so it failed with `E_FAIL` and the menu was drawn solid. Now a `StructuredBuffer<uint>`
    read and a root signature made from parameters; a D3DCompile test runs under Wine.
20. **`feat(screenfx)` — a Depth of field row** (experimental, `depth_of_field` in F10 / `settings.ini`, on by
    default): off gives the time of day's f-number full weight over the camera's (index 0x298 = 1) and makes
    it f/1000 (`postfx_dof_fnumber`, 0x29b) for the builder's call, then puts both back. Focus planes a
    camera sets itself stay. Not yet watched in game.
21. **`#2563`** (crowd and traffic only) — live crowd and traffic density sliders (F10 → Performance,
    `crowd_density` / `traffic_density`, `LARP_CROWD_DENSITY` / `LARP_TRAFFIC_DENSITY`, 0–150 %, 100 % by
    default) through five detours of the title's density getters. Its draw-distance slider is left out;
    upstream has its own now (`#6574`, Draw distance scale, beside these rows). Translations from the PR.

### Added in the `1543b9a6` sync

22. **`feat(settings)` — Smooth keyboard steering row** (F10 → Controls, after Keyboard driving): switches
    upstream's `smooth_steering` (`#4329`, a 120 ms ramp on A / D at the wheel) at once and saves `1` / `0`
    to `controls.ini`; upstream reads it only at startup. Off by default, as upstream has it.
    Test: `the_f10_smooth_steering_row_writes_what_the_parser_reads`.

### Added on the `07e095bb` base

23. **`fix(gpu/pipeline)` — the warm manifest survives runtime-only knobs** (`pipeline/manifest.rs`): the
    frame-rate cap, the other mouse and DualSense options, the auto-center hold, the turn limit, crowd and
    traffic density, the weather fix, `LARP_NO_TEARING` and `LARP_DLSS_PRESET` are listed as runtime-only, so
    changing one no longer throws the warm pipeline list away (the idea of vodka `#1873`, extended to this
    fork's knobs). At load, one info line names the variables set that the identity follows and those it
    leaves out (names only). Drop the names upstream lists itself at the next sync.
    Tests: `pacing_input_and_title_memory_knobs_keep_the_warm_manifest`,
    `identity_env_names_split_followed_from_left_out`.

### Added on the `76a835b5` base (from larp-vk, `github.com/NateWeav/larp-vk`)

24. **`fix(gpu)` — one heap of placed buffers made at a time** (`heaps.rs`, `LARP_HEAP_ONE_MAKER`, on;
    runtime-only in the warm manifest): a take short of room while another thread makes that kind's 128 MiB
    heap waits for it and takes its piece from it, instead of every DirectStorage worker at a scene change
    making a heap of its own. Re-written on upstream's growth cooldown (`#4620`): `Pool::request_as`,
    `claim` (the wait loop), `Making` (clears and wakes on every way out). An info line says the switch at
    the first placed buffer; the session watch line counts heaps made, takes that waited, and of those
    served. Idea: larp-vk `fb7d9710`. Tests: `with_one_maker_a_take_short_of_room_waits_while_the_kind_is_being_made`,
    `takes_short_of_room_at_once_make_only_the_heaps_their_pieces_fill`.
25. **Two log lines from larp-vk, author kept:** the 5-s present-interval line ends with `over 50 ms N, over
    100 ms N` (`332ca42f`, after upstream's `total interval`, which the frame-report tools search for), and
    the in-play pipeline-wait line says `making_ms` (`e8449c06`; `-1` when no thread had begun it).

---

## 3. Building & Testing on CachyOS / Arch Linux

**Always pass `--xwin-arch x86_64` to every `cargo xwin` invocation.** The build script does this for you;
add it by hand to anything you run directly.

- **Prerequisites:** rustup (the toolchain pinned in `rust-toolchain.toml`), `cargo-xwin`, `clang-cl` and
  `lld-link` (the `clang` / `lld` packages), Wine for the unit tests, and Microsoft DXC for the
  replacement shaders (a Linux release that ships `libdxil.so`). Keep DXC and the test prefix in a folder
  of your own, outside this repository and outside any assistant's scratch space.
- **Replacement shaders:** `apps/larp/build.rs` compiles `shaders/replace/` into `target/shader-replace/`
  **under the checkout, whatever `CARGO_TARGET_DIR` says**. A deployment needs the whole folder, copied
  recursively; copy it beside each build you keep, since the next build of any branch rewrites it.
- **Release build:**
  ```sh
  DXC=/path/to/dxc scripts/build-cachyos.sh --release            # add --offline when Cargo.lock has not moved
  ```
  Faster code for an AVX2 CPU (what the comparison builds use):
  `RUSTFLAGS='-C target-cpu=x86-64-v3' CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1`.
- **Unit tests under Wine:**
  ```sh
  asm="$(mktemp -d)"
  PATH="$HOME/.cargo/bin:$PATH" TARGET_CFLAGS="-Fa$asm/" cargo xwin test \
      --locked --no-run --xwin-arch x86_64 \
      -p larp-core -p larp-gpu -p larp-hle -p larp-game --lib --target x86_64-pc-windows-msvc
  export WINEPREFIX=/path/to/scratch-prefix WINEDEBUG=-all
  # run each test binary cargo names; add --skip hardware_test to larp_gpu (it makes a real D3D12 device)
  ```
  The `-Fa` flag is the same workaround the build script applies.
- **A rebuild is not byte-identical:** changing `DXC`, even only its path, relinks `larp.exe` with a
  new hash. Compare builds by source commit.
- **Do not hand a locally built `larp.exe` to anyone as it is:** it embeds the build machine's paths.

---

## 4. Rules for the Next Sync

- Re-base by replaying the fork's commits on the new upstream commit, on a new branch; do not merge.
- Before re-applying a commit, check whether upstream absorbed it, and drop it (or the part of it) if so.
  For the carried PRs, check whether they merged.
- Resolve conflicts hunk by hunk against what upstream changed; never take a whole side.
- Re-apply the telemetry commit by hand: the surrounding upstream code moves often.
- **Test side by side before promoting.** The `9b3d8db` sync passed review and tests but played worse
  than the build before it. A new sync replaces the previous build only after an in-game comparison.
- Take a backup branch first, and leave the existing backup branches alone.
- Upstream's radial wheel selector (`#3890`) is removed on purpose (item 10); if upstream changes it,
  remove it again rather than running two selectors.
