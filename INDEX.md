# `cnf-cachyos` — Documentation & Codebase Index

> **New chat / AI assistant? Read in this order:**
> 1. `INDEX.md` (this map)
> 2. `FORK_NOTES.md` (upstream base, the six fork commits, build/test commands, sync rules)
> 3. `AGENTS.md` and `CONTRIBUTING.md` (upstream's own contributor rules, unchanged)
>
> **Rule:** Keep all personal paths, usernames, logs, saves, keys, and game files **out of this repository**.

---

## Base

Upstream `upstream` `main` at `d964563`, plus four Wine survival fixes, one release-telemetry
commit, and CachyOS build tooling. Zero another fork cross-ports: Classic PC controls, the direct 1:1 mouse
camera, and the #2007 pipeline warm manifest all come directly from upstream.

## Files the Fork Touches (everything else is upstream, byte for byte)

```text
cnf-cachyos/
├── INDEX.md                                      # This map (fork-only)
├── FORK_NOTES.md                                 # Base, fork commits, build/test, sync rules (fork-only)
├── scripts/
│   └── build-cachyos.sh                          # Arch/CachyOS cross-build wrapper (fork-only):
│                                                 #   cargo-xwin --xwin-arch x86_64, clang-cl -Fa workaround, DXC check
├── docs/
│   └── environment-variables.md                  # + LARP_LOG_FILE row
├── apps/larp/src/
│   └── run.rs                                    # Under Wine: enables <data_dir>/larp.log and the stalls.log directory
└── crates/
    ├── larp-core/src/
    │   └── logging.rs                            # Rotated larp.log file sink, LARP_LOG_FILE parsing + unit tests
    ├── larp-loader/src/
    │   └── stacks.rs                             # Stall stack dumps mirrored to tracing::warn!
    ├── larp-hle/src/
    │   └── lib.rs                                # Re-exports on_wine, set_stall_log_dir
    └── larp-gpu/src/
        ├── lib.rs                                # Re-exports on_wine, set_stall_log_dir
        ├── rt.rs                                 # StructuredBuffer<uint> RT helper shaders + D3DCompile test
        ├── cardmem.rs                            # 16 GiB alias-pool sharing threshold under Wine + info log + test
        ├── host.rs                               # WS_POPUP borderless under Wine, WS_VISIBLE-preserving restore + tests; pub on_wine
        ├── stall.rs                              # stalls.log falls back to the data directory
        ├── hostmem.rs                            # Pool account line at info, every 60 s
        └── pipeline/
            ├── blobs.rs                          # Refused blob at warn, counts line at info, pub(crate) say()
            └── make.rs                           # Wait-episode and "all made" lines at info, blob counts on queue drain
```

To see the exact delta at any time:

```sh
git log --oneline d964563..HEAD
git diff --stat d964563 HEAD
```
