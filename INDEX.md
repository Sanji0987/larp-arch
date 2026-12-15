# `cnf-cachyos` — Documentation & Codebase Index

> **New chat / AI assistant? Read in this order:**
> 1. `INDEX.md` (this map)
> 2. `FORK_NOTES.md` (upstream base, the fork's commits, build/test commands, sync rules)
> 3. `AGENTS.md` and `CONTRIBUTING.md` (upstream's own contributor rules, unchanged)
>
> **Rule:** Keep all personal paths, usernames, logs, saves, keys, and game files **out of this repository**.

---

## Base

Upstream `upstream` `main` at `07e095bb` (2026-12-15), plus two Wine survival fixes (log files,
the menu blend pass), one release-telemetry commit, the fork's mouse & keyboard commits, four upstream
PRs carried until they merge (`#3362`, `#3527`, `#3931`, `#3932`), a depth of field row, `#2563`'s crowd
and traffic sliders, a Smooth keyboard steering row, and CachyOS build tooling. Zero another fork cross-ports.
The alias-pool threshold, `WS_POPUP`, the RT helper shaders (`#6041`) and `#4872` (`#6492`) are upstream
now and were dropped.

## Files the Fork Touches (everything else is upstream, byte for byte)

```text
cnf-cachyos/
├── INDEX.md / FORK_NOTES.md                      # Fork-only docs
├── scripts/build-cachyos.sh                      # Arch/CachyOS cross-build wrapper (cargo-xwin --xwin-arch x86_64)
├── docs/
│   ├── environment-variables.md                  # LARP_LOG_FILE, LARP_MOUSE_SMOOTH_MS, LARP_VEHICLE_AUTO_CENTER(_DELAY_MS), LARP_TURN_LIMIT, LARP_CROWD/TRAFFIC_DENSITY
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
    ├── larp-loader/src/stacks.rs                 # Stall stack dumps mirrored to tracing::warn!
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
    │   ├── modules/gameinput.rs                  # Declares the scope zoom module (#3931)
    │   ├── modules/gameinput/mouse.rs            # Wine cursor clip, mouse routing, wheel cursor (upstream #3890 selector removed), smooth steering setter, stuck buttons (#3527), scope zoom + speed (#3931/#3932)
    │   └── modules/gameinput/scopezoom.rs        # Scope zoom queue (#3931)
    └── larp-gpu/src/
        ├── lib.rs                                # Re-exports set_stall_log_dir
        ├── overlay.rs                            # Menu blend pass Wine's compiler builds + D3DCompile test
        ├── stall.rs                              # stalls.log falls back to the data directory
        ├── hostmem.rs                            # Memory-account line at info every 30 s
        └── pipeline/
            ├── blobs.rs                          # Refused blob at warn, counts line at info, pub(crate) say()
            ├── manifest.rs                       # Runtime-only options and warm manifest identity logging (item 23)
            └── make.rs                           # Wait-episode and "all made" lines at info, blob counts on queue drain
```

To see the exact delta at any time:

```sh
git log --oneline 07e095bb..HEAD
git diff --stat 07e095bb HEAD
```
