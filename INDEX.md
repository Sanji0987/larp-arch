# `cnf-cachyos` — Documentation & Codebase Index

> **New chat / AI assistant? Read in this order:**
> 1. `INDEX.md` (this map)
> 2. `FORK_NOTES.md` (upstream base, the fork's commits, build/test commands, sync rules)
> 3. `AGENTS.md` and `CONTRIBUTING.md` (upstream's own contributor rules, unchanged)
>
> **Rule:** Keep all personal paths, usernames, logs, saves, keys, and game files **out of this repository**.

---

## Base

Upstream `upstream` `main` at `6213361c5` (2026-12-19), plus three Wine survival fixes (log files,
the menu blend pass, precompiled NIS sharpening DXIL), one release-telemetry commit, the fork's mouse & keyboard commits, four upstream
PRs carried until they merge (`#3362`, `#3527`, `#3931`, `#3932`), a depth of field row, `#2563`'s crowd
and traffic sliders, a Smooth keyboard steering row, selected runtime/streaming/safety/CPU ports (items 23–41),
and CachyOS build tooling. Zero another fork cross-ports.
The alias-pool threshold, `WS_POPUP`, the RT helper shaders (`#6041`) and `#4872` (`#6492`) are upstream
now and were dropped.

## Files the Fork Touches (everything else is upstream, byte for byte)

```text
cnf-cachyos/
├── INDEX.md / FORK_NOTES.md                      # Fork-only docs
├── scripts/build-cachyos.sh                      # Arch/CachyOS cross-build wrapper (cargo-xwin --xwin-arch x86_64)
├── docs/
│   ├── environment-variables.md                  # LARP_LOG_FILE, LARP_MOUSE_SMOOTH_MS, LARP_VEHICLE_AUTO_CENTER(_DELAY_MS), LARP_TURN_LIMIT, LARP_CROWD/TRAFFIC_DENSITY, LARP_HEAP_ONE_MAKER, LARP_DLSS_REACTIVE, LARP_NIS_PRECOMPILED
│   ├── controls-and-input.md                     # Auto-center default auto (3 s hold)
│   ├── faq.md                                    # Screen effects answer names the depth of field row
│   └── controls.example.ini                      # Auto-center comment; scroll_scope_zoom, scope_sensitivity (#3931/#3932)
├── locales/*.json                                # F10 labels for the two scope rows (#3931/#3932); depth of field, density rows, Performance tab
├── apps/larp/src/
│   ├── run.rs                                    # Under Wine: <data_dir>/larp.log and the stalls.log folder; turn-limit hook (#3362)
│   └── hooks.rs                                  # Turn-limit hook (#3362); population density detours (#2563)
└── crates/
    ├── larp-core/src/logging.rs                  # Rotated larp.log file sink, LARP_LOG_FILE + tests
    ├── larp-game/src/hooks.rs                    # The title's camera turn limit address (#3362); density getters (#2563)
    ├── larp-game/src/settings.rs                 # depth_of_field, crowd_density, traffic_density rows
    ├── larp-loader/src/
    │   ├── console_insn.rs                       # Native clzero loop thunk patching (item 40, vodka #4648)
    │   ├── stacks.rs                             # Stall stack dumps mirrored to tracing::warn!
    │   └── windows.rs                            # Invokes patch_clzero_loops at load (item 40)
    ├── larp-hle/src/
    │   ├── lib.rs                                # Re-exports set_stall_log_dir; population module
    │   ├── mousehook.rs                          # Direct camera: no motion lost over long frames, dropped on pause; 10 ms smoother
    │   ├── vehicle.rs                            # Auto-center: initial mode auto, 3 s hold; scoped-rifle and weapon reads (#3931)
    │   ├── fov.rs                                # The title's view angle for the scope speed (#3932)
    │   ├── screenfx.rs                           # Depth of field: f-number weight 1, f/1000 for the builder's call
    │   ├── population.rs                         # Crowd and traffic scales for the detours (#2563)
    │   ├── settings.rs                           # Density and depth of field options wired
    │   ├── settings/menu.rs                      # F10 label shows the auto hold; scope rows (#3931/#3932); Smooth keyboard steering row
    │   ├── settings/extra.rs                     # Scope rows on upstream's settings stores (#3931/#3932)
    │   ├── settings/share.rs, settings/look.rs   # Scope settings in the shared settings file and look rows (#3931/#3932)
    │   ├── modules/dstorage.rs                   # Plain-file DirectStorage reads directly into held mip buffers (item 34)
    │   ├── modules/gameinput.rs                  # Declares the scope zoom module (#3931)
    │   ├── modules/gameinput/mouse.rs            # Wine cursor clip, mouse routing, wheel cursor (upstream #3890 selector removed), smooth steering setter, stuck buttons (#3527), scope zoom + speed (#3931/#3932)
    │   ├── modules/gameinput/scopezoom.rs        # Scope zoom queue (#3931)
    │   ├── modules/kernel.rs                     # Routes SetThreadPriority/SetThreadAffinityMask through placement hybrid split (item 41)
    │   └── modules/placement.rs                  # LARP_CORES=hybrid shared-L3 P+E cluster split (item 41)
    └── larp-gpu/
        ├── build.rs                              # Precompiles src/nis/ NVSharpen (SDR + linear HDR) to signed cs_6_0 DXIL with DXC (item 26)
        └── src/
            ├── lib.rs                            # Re-exports set_stall_log_dir
            ├── dlss.rs                           # LARP_DLSS_REACTIVE switch (item 27)
            ├── heaps.rs                          # LARP_HEAP_ONE_MAKER single-maker placed-buffer heap creation (items 24, 32)
            ├── host.rs                           # LARP_OPT_REFRESH_SPANS, over-50/100 ms counts (item 25), batched mips::sent (item 29), u64::MAX fence guard (item 30)
            ├── host/safe_stamp_tests.rs          # u64::MAX removed-device fence sentinel test (item 30)
            ├── hostmem.rs                        # Memory-account line at info every 30 s
            ├── indirect.rs                       # Split oversized trail/scattering indirect dispatches (item 33)
            ├── mips.rs, mips/cpu_mip_tests.rs    # Diagnostic-gated footprints (item 28), batched mips::sent (item 29), single-detile mip 0 (item 35), per-slice completion bitmasks (item 37)
            ├── nis/NIS_Scaler.h                  # Linear-HDR getY() NaN/negative luminance clamp (item 26)
            ├── overlay.rs                        # Menu blend pass Wine's compiler builds + D3DCompile test
            ├── pager.rs                          # Keep shared 4 KiB pager slots out of reuse during storage writes (item 38)
            ├── resource.rs                       # Sharded bounded cache for normalized texture layouts (item 36)
            ├── sessionwatch.rs                   # LARP_HEAP_ONE_MAKER counts (item 24)
            ├── sharpen.rs                        # Embeds precompiled NIS DXIL blobs, info log, LARP_NIS_PRECOMPILED fallback switch (item 26)
            ├── stall.rs                          # stalls.log falls back to the data directory
            ├── texevents.rs                      # Skip registry lock on untracked descriptor teardowns (item 39)
            └── pipeline/
                ├── blobs.rs                      # Refused blob at warn, counts line at info, pub(crate) say()
                ├── manifest.rs                   # Runtime-only options (incl. LARP_CORES, LARP_PATCH_CLZERO, LARP_CLZERO_STATS) and warm manifest identity logging (item 23)
                └── make.rs                       # Wait-episode and "all made" lines at info, blob counts on queue drain, making_ms (item 25)
```

To see the exact delta at any time:

```sh
git log --oneline 6213361c5..HEAD
git diff --stat 6213361c5 HEAD
```
