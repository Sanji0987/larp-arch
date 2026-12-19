# 2026-12-19 Update: Hybrid CPU Placement, Native `clzero` Thunks, NIS DXIL, and Streaming/GPU Ports

This note documents the changes shipped in the 2026-12-17 through 2026-12-19 fork cycle (items 26–41 in [`FORK_NOTES.md`](../FORK_NOTES.md)), why each change was made, and the before/after measurements on the target Linux/Proton setup.

- **Test rig:** Intel Core Ultra 9 285K (Arrow Lake: 8 non-SMT Lion Cove P-cores `0–7` with 3 MB private L2 each + 16 Skymont E-cores `8–23` in four 4-core clusters with 4 MB shared L2 each, unified 36 MB L3 across `0–23`), NVIDIA RTX 5070 Ti 16 GB, 32 GiB RAM, CachyOS (`scx_bpfland`), KDE Wayland, GE-Proton11-16.
- **Upstream base:** `6213361c5` (2026-12-19), synced from `76a835b5` (2026-12-15).
- **Verification:** Cross-compiled with `cargo-xwin --xwin-arch x86_64` (`x86-64-v3`, fat LTO, single codegen unit) and tested under Wine across all 10 test binaries: **4,073 passed, 1 failed** (the known Wine-only `xpackage` `mklink` directory-link test; `larp_loader` 127/127, `larp_gpu` 2,341/2,341, `larp_hle` 998/999).

---

## 1. Root-Causing CPU Contention and Combat/State-Change Hitches

### Problem
During gameplay—especially when NPC states changed abruptly (combat detection, weapons/assets activating)—frame pacing showed short CPU-side hitches even when GPU utilization and pipeline compilation were steady.

### Diagnosis
1. **Runqueue starvation under `LARP_CORES=fast`:**
   Inspecting live `/proc/<pid>/task/*/schedstat` and `Cpus_allowed_list` on the running process showed `LARP_CORES=fast` pinning **75 threads** onto the 8 non-SMT P-cores (`0–7`):
   - `mask=0-7` (75 threads): `4,117.6 s` CPU run time vs **`2,777.1 s` runqueue wait (`67.4%` wait/run)**.
   - Tail engine job workers sat at **160–295% wait/run**.
   - Layer GPU memory/bookkeeping threads (`larp-land`, `larp-relay`, `larp-slot-upkeep`, `larp-mips-ahead`) sat at **29–613% wait/run**.
   - Unpinned threads (`0–23`) had **0.5% wait/run**.
   Because Arrow Lake's 285K has no Hyper-Threading on its 8 P-cores and shares a single 36 MB L3 across all 24 cores, confining every title worker and layer bookkeeping thread to 8 logical CPUs caused heavy runqueue contention while 16 E-cores sat largely idle.

2. **AMD-only `clzero` instruction traps on Intel CPUs:**
   Scanning the title executable's `.text` section confirmed **6 reachable `clzero` 64-byte zeroing loops** (0 `extrq`, 19 `insertq` already patched, 2+2 `monitorx`/`mwaitx` already patched). On Intel CPUs without `CLZERO`, every execution of those loops trapped through `#UD` vectored exception handling instead of running native code.

3. **Subnormal (denormal) floating-point stalls:**
   Simulation and audio math can produce subnormal floats that trigger microcode assists on x86-64 when MXCSR flush-to-zero / denormals-are-zero (`FTZ|DAZ`) is off. Upstream already ships `LARP_DENORMALS=flush`, which sets MXCSR `FTZ|DAZ` cleanly on title/audio threads.

---

## 2. What Was Implemented and Why

### A. `LARP_CORES=hybrid` — Shared-L3 Hybrid CPU Cluster Split (Item 41)
- **Files:** `crates/larp-hle/src/modules/placement.rs`, `crates/larp-hle/src/modules/kernel.rs`, `crates/larp-gpu/src/pipeline/manifest.rs`
- **Design:** Adds an opt-in `LARP_CORES=hybrid` mode tailored for shared-L3 hybrid CPUs (automatically a no-op on homogeneous CPUs and dual-CCD X3D layouts via `fast_class`):
  - **Primary / `TIME_CRITICAL` threads (`p_cores` = `0–7`):** single-core primary console masks (`0..=7`) and `THREAD_PRIORITY_TIME_CRITICAL` title threads stay on P-cores.
  - **Parallel engine job workers (`workers` = `0–23`):** multi-core title worker masks (`0–13`, `0–7`, etc.) span all cores so the OS scheduler (`scx_bpfland` / Windows scheduler) runs P-cores first and spills bursts cleanly to E-cores without starving.
  - **Console recording pool (`recording` = `8–15`):** console masks `8..=12` (`0x1f00`) route to the first two 4-core E-clusters (each with 4 MB shared L2), keeping memory-heavy command recording off the P-cores.
  - **Layer & background threads (`background` = `16–23`):** all `larp-gpu` `frame_thread()` workers (`larp-land`, `larp-relay`, `larp-slot-upkeep`, `larp-mips-ahead`, `larp-late-wait`) and negative-priority title threads (e.g. Bink video decode) route to the second two E-clusters (`16–23`).
- **Observability & cache safety:** Logs the chosen split once at startup and each unique console mask routing once at `INFO`. `LARP_CORES` is registered in `RUNTIME_ONLY` so toggling it never invalidates the warm pipeline manifest.
- **Switch:** `LARP_CORES=hybrid` (unset/default preserves upstream behavior).

### B. Native `clzero` Zeroing-Loop Thunk Patching (Item 40)
- **Files:** `crates/larp-loader/src/console_insn.rs`, `crates/larp-loader/src/windows.rs`, `crates/larp-gpu/src/pipeline/manifest.rs`
- **Design:** Adapted from `vodka` `#4648` (GPL-3.0-or-later). Scans loaded executable code for AMD-only `clzero` zeroing loops and patches them into native executable thunks that zero memory directly while checking page writability/residency (`QueryWorkingSetEx`) and preserving upstream's strict `PAGE_WRITECOPY` exclusion.
- **Verification:** Confirmed `patched=6` at runtime (all 6 reachable `clzero` loops patched) and all 4 unit tests in `console_insn::clzero_patch_tests` pass under Wine.
- **Switches:** `LARP_PATCH_CLZERO=0` disables; `LARP_CLZERO_STATS=1` enables counters. Both are `RUNTIME_ONLY` in the warm manifest.

### C. Seven Streaming, Pager, and GPU Ports from `vodka` v0.8.1 (Items 33–39)
Selected for direct relevance to stutter reduction, streaming throughput, and GPU safety (all adapted under GPL-3.0-or-later):
1. **Item 33 (`indirect.rs`, `#4224`):** Split oversized trail and scattering indirect dispatches so dispatches stay within hardware threadgroup limits.
2. **Item 34 (`dstorage.rs`, `7971c01`):** Read uncompressed plain files directly into held mip buffers, removing intermediate bounce copies on the DirectStorage path.
3. **Item 35 (`mips.rs`, `3377e4e`):** Detile CPU-readable mip 0 once per slice instead of redoing work across requests.
4. **Item 36 (`resource.rs`, `a389ba2`):** Cache normalized texture layouts in bounded lock-sharded maps to cut repeated layout computation and contention.
5. **Item 37 (`mips.rs`, `#2764`):** Track streamed mip completions with compact per-slice bitmasks.
6. **Item 38 (`pager.rs`, `#4232`):** Keep shared 4 KiB pager slots out of reuse while DirectStorage writes are still in flight (prevents slot-reuse races under streaming load).
7. **Item 39 (`texevents.rs`, `#4088`):** Fast-path untracked descriptor teardowns without taking the global texture-event registry lock.

### D. Earlier 2026-12-17 / 2026-12-18 Fixes Included in This Sync (Items 26–32)
- **Item 26 (`build.rs`, `sharpen.rs`, `NIS_Scaler.h`):** Precompile NVIDIA Image Scaling (`NVSharpen`, SDR + linear HDR) to signed `cs_6_0` DXIL at build time with DXC. Wine's builtin `d3dcompiler_47` (`vkd3d-shader`) miscompiled NIS's 2D `groupshared` luma tile, producing 1-px vertical streaks in 32-row bands whenever DLSS sharpening was enabled. Includes a linear-HDR `getY()` NaN/negative clamp, non-panicking `build.rs` fallback when `DXC` is absent, startup `INFO` logging, and `LARP_NIS_PRECOMPILED=0` for A/B.
- **Item 27 (`dlss.rs`):** `LARP_DLSS_REACTIVE` switch (default on, `RUNTIME_ONLY`) to toggle the DLSS Super Resolution reactive mask cleanly for A/B testing.
- **Items 28–30 (`mips.rs`, `host.rs`):** Gate diagnostic-only `GetCopyableFootprints` queries behind `cfg(diagnostics)`, batch `mips::sent` notifications under a single lock with off-lock `Unsent` buffer drop, and reject the D3D12 `u64::MAX` removed-device fence sentinel in `relay_worker`.
- **Items 31–32 (`logging.rs`, `heaps.rs`):** Defer Wine `larp.log` `frame_report()` INFO batches onto the background frame-reports thread off the presenting thread (mirroring upstream `#229`), and simplify `heaps::claim()` to a two-variant `Claim` enum eliminating an unreachable `Wait` arm.

---

## 3. Measured Results (Before vs. After)

Both sessions were measured live in gameplay on the same rig (1920×1080, DLSS Quality preset M, NIS sharpening 0.2, Reflex on, frame generation off, `LARP_CONTROLS=direct`).

### CPU Runqueue Contention (`schedstat`)

| Metric | Before (`LARP_CORES=fast`, no `clzero` patch) | After (`LARP_CORES=hybrid` + `clzero` thunks + `LARP_DENORMALS=flush`) | Change |
|---|---:|---:|---:|
| Hot title/worker pool wait/run | **67.4%** (`0–7`, 75 threads: 2,777 s wait / 4,118 s run) | **0.6%** (`0–23`, 123 threads: 7.2 s wait / 1,243.2 s run) | **~112× lower** |
| Main thread wait/run | High contention on `0–7` | **0.1%** (0.2 s wait / 135.6 s run) | — |
| Recording pool (`8–12`) wait/run | Mixed into `0–7` | **3.7%** (`8–15`, 15 threads; top threads 0.9–1.1%) | Isolated to E-clusters 0–1 |
| Layer GPU threads (`larp-land`, `larp-relay`, etc.) | **29–613%** on `0–7` | **0.5%** (`16–23`, 12 threads; `larp-land` 0.1%, `larp-relay` 0.3%) | Isolated to E-clusters 2–3 |
| **Whole-process wait/run** | **67.4%** on P-core pool | **1.9%** (42.2 s wait / 2,238.5 s run across 150 threads) | **~35× less runqueue wait** |

### Frame Pacing and CPU Preparation (`larp.log`)

| Metric | Before (`4ba86ec7`) | After (`e6bf0924`) |
|---|---:|---:|
| CPU frame prep time (5,100–8,300 draws) | 2.3–3.3 ms | **1.42 ms avg** (1.2–1.6 ms; **~2× faster**) |
| Gameplay FPS (52 × 5 s windows, avg 5,987 draws) | ~43–50 fps | **46.3 fps avg** (38.7–48.4 fps up to 9,338 draws) |
| GPU utilization | 92–99% | **96–100%** (genuinely GPU-bound) |
| Frames `>50 ms` / `>100 ms` across last ~2,600 frames | Frequent combat hitches | **0 / 0** (p99: 23.4–30.7 ms; full-session totals incl. world load: 7 / 4) |
| Dropped pipelines | 0 | **0** |

---

## 4. Runtime Configuration Used

Environment variables active alongside the build:
- `LARP_CORES=hybrid` — shared-L3 hybrid P+E thread placement split (item 41)
- `LARP_DENORMALS=flush` — hardware MXCSR `FTZ|DAZ` on title/audio threads
- `LARP_PATCH_CLZERO=1` — default on; patches all 6 `clzero` loops into native thunks (item 40)
- `LARP_NIS_PRECOMPILED=1` — default on; uses build-time DXC `cs_6_0` DXIL for NIS sharpening (item 26)
- `LARP_DLSS_REACTIVE=1` — default on; enables DLSS reactive mask (item 27)
- `LARP_CONTROLS=direct` — native direct-action keyboard/mouse mode

All of the switches above are `RUNTIME_ONLY` in `pipeline/manifest.rs` and can be toggled individually without invalidating the warm pipeline manifest.
