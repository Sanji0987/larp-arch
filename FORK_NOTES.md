# `cnf-cachyos` — Fork Notes & Cross-Chat Handoff

> **For every AI assistant / chat window working in this repo:**
> Start with [INDEX.md](INDEX.md) and read this file before making changes.
> Keep all personal paths, usernames, game files, saves, logs, and tokens **out of this repository**
> (tracked files *and* commit messages).

---

## 1. Fork Overview & Upstream Base

- **Upstream base:** `upstream` `main` at `d964563` (`v1.2.3-84-gd964563`, 2026-12-07).
- **Fork delta:** exactly six commits on top of that base, touching 16 files — four Wine survival fixes,
  one release-telemetry commit, and one tooling/docs commit. See section 2.
- **Zero another fork cross-ports.** Nothing is ported from another fork or any other fork. Everything below that used
  to be carried locally now comes straight from upstream and must not be re-applied here:
  - Classic PC as the default controls profile (`b2891e7`, #2471).
  - Direct 1:1 mouse camera by default when keyboard + mouse is enabled (`1cb294f`, `LARP_MOUSE_CAMERA`).
  - Pipeline warm manifest, seeded catalog index, cached root signatures, and worker boosts (`ecbd66e`, #2007).
- **Not carried forward:** the earlier fork's own warm-start preloading (`LARP_PRELOAD_USED`,
  `LARP_VKD3D_APP_CACHE`), VRAM-pressure texture drop/regrowth (`LARP_CARD_BUDGET_MB`), live commit
  mem-guard, shared shader code-table pool, and Wayland cursor mouse source. Upstream's own mechanisms
  replace them. They remain readable on the snapshot branches below if one is ever needed as reference.
- **Pre-sync snapshots (local branches, never rewritten):**
  - `backup/pre-clean-upstream-sync` (`0c350e1`) — the fork as it stood before this clean re-base.
  - `backup/pre-v1.1.9-sync` (`9de9f6c`) and `backup/pre-v1.1.6-sync` (`cbf8a56`) — older states.

---

## 2. Fork Commits (on top of `d964563`)

### Wine survival fixes (4)

Each is a single, self-contained commit with its own unit test. Fixes 2–4 are gated on `on_wine()`, so
native Windows behaviour is unchanged (`CONTRIBUTING.md` Rule 2); fix 1 changes the helper shader source
on every platform, in a form both compilers accept.

1. **`fix(gpu/rt)` — Wine-native RT helper shaders** (`crates/larp-gpu/src/rt.rs`).
   The RT helper passes use `StructuredBuffer<uint>` / `RWStructuredBuffer<uint>` instead of byte-address
   buffers, so Wine's builtin `d3dcompiler_47.dll` compiles all of them without a winetricks override.
   Not Wine-gated: the same source is compiled on native Windows.
   Test: `all_rt_and_host_helper_shaders_compile_under_d3dcompile` (runs a real `D3DCompile`).
2. **`fix(gpu/cardmem)` — 16 GiB alias-pool sharing threshold under Wine** (`crates/larp-gpu/src/cardmem.rs`).
   Host memory sharing for the alias pool applies below a 16 GiB budget under Wine/Proton (10 GiB on
   native Windows, unchanged), reclaiming roughly 1.5–2.5 GiB of VRAM on 12–16 GiB cards. The decision is
   logged once at `info`; `LARP_ALIAS_SHARE=0|1` still overrides on either platform.
   Test: `share_threshold_tests`.
3. **`fix(gpu/host)` — Wine borderless fullscreen** (`crates/larp-gpu/src/host.rs`).
   Under Wine, borderless sets `WS_POPUP` when stripping `WS_OVERLAPPEDWINDOW` so Wayland compositors
   treat the window as a true fullscreen surface; restoring preserves the live `WS_VISIBLE` bit.
   Test: `fullscreen_style_tests`.
4. **`feat(logging)` — rotated `larp.log` and default `stalls.log`**
   (`crates/larp-core/src/logging.rs`, `crates/larp-gpu/src/stall.rs`, `apps/larp/src/run.rs`, re-exports
   in `crates/larp-gpu/src/lib.rs` and `crates/larp-hle/src/lib.rs`, `docs/environment-variables.md`).
   Under Wine, `tracing` output is mirrored to `<data_dir>/larp.log` (the previous run rotates to
   `larp.log.old`; if rotation fails the file is appended to, never truncated). `LARP_LOG_FILE=<path>`
   overrides and `0`/`off`/`none` disables. `stalls.log` falls back to the data directory when
   `LARP_DATA_DIR` is unset. No-op on native Windows.
   Tests: the three `logging::tests` (rotation, append fallback, target parsing).

### Release telemetry (1)

5. **`diag(gpu+loader)` — info/warn diagnostics for release builds.** Release builds log at `info`, so
   these lines were previously invisible without a debug build:
   - `crates/larp-gpu/src/hostmem.rs`: the per-pool card / PC memory account is written at `info` every
     60 s, and at once when the card's use first passes its budget. It still reads the host through
     `host_if_initialized()`, so logging never creates the host device.
   - `crates/larp-gpu/src/pipeline/blobs.rs`: the first refused cached blob is a `warn`; the counts line
     is `info`.
   - `crates/larp-gpu/src/pipeline/make.rs`: wait-episode lines and "host pipelines: all made" are `info`,
     and the blob counts line is also said when the worker queue drains.
   - `crates/larp-loader/src/stacks.rs`: stall stack dumps (header, thread line, each frame) are mirrored
     to `tracing::warn!` alongside stderr, so they reach `larp.log` when the launcher discards stderr.

### Tooling & docs (1)

6. **`tooling+docs`** — `scripts/build-cachyos.sh`, `FORK_NOTES.md`, `INDEX.md`. No source changes.

---

## 3. Building & Testing on CachyOS / Arch Linux

**Always pass `--xwin-arch x86_64` to every `cargo xwin` invocation.** The build script does this for you;
add it by hand to anything you run directly.

- **Prerequisites:** rustup (the toolchain pinned in `rust-toolchain.toml`), `cargo-xwin`, `clang-cl` and
  `lld-link` (the `clang` / `lld` packages), Wine for the unit tests, and Microsoft DXC for the
  replacement shaders (a Linux release that ships `libdxil.so`, so validation can sign the containers).
- **Replacement shaders:** `apps/larp/build.rs` compiles `shaders/replace/` into `target/shader-replace/`:
  the 1M-heap variants at the root, the 2M-heap variants in `heap-2097152/`, and an unoptimised (`-Od`)
  build of one compute shader in `nvidia-od/` (with its own `heap-2097152/`). A deployment needs the
  whole folder, copied recursively.
- **Release build** (leave `--offline` off whenever `Cargo.lock` has moved, so new crates can be fetched):
  ```sh
  DXC=/path/to/dxc scripts/build-cachyos.sh --release
  DXC=/path/to/dxc scripts/build-cachyos.sh --release --offline   # later rebuilds
  ```
  Output: `target/x86_64-pc-windows-msvc/release/larp.exe` plus `target/shader-replace/`.
  `--diag` and `--tracy` select those profiles instead.
- **Unit tests under Wine** (build the test binaries, then run them in a throwaway prefix):
  ```sh
  asm="$(mktemp -d)"
  PATH="$HOME/.cargo/bin:$PATH" TARGET_CFLAGS="-Fa$asm/" cargo xwin test \
      --locked --no-run --xwin-arch x86_64 \
      -p larp-core -p larp-gpu -p larp-hle --lib --target x86_64-pc-windows-msvc

  export WINEPREFIX=/path/to/scratch-prefix WINEDEBUG=-all
  deps=target/x86_64-pc-windows-msvc/debug/deps
  wine "$deps"/larp_core-*.exe logging::
  wine "$deps"/larp_gpu-*.exe  rt:: cardmem::share_threshold_tests host::fullscreen_style_tests
  ```
  The `-Fa` flag is the same workaround the build script applies: without it `clang-cl` writes
  intermediate `.asm` files into the current directory while assembling `.S` sources.

---

## 4. Rules for the Next Sync

- Re-base by resetting to the new upstream commit and cherry-picking the six commits; do not merge.
- Before re-applying a fork commit, check whether upstream has absorbed it and drop it if so.
- Re-apply the telemetry commit by hand against the new base rather than cherry-picking blindly: the
  surrounding upstream code moves often (`host_if_initialized()` and the in-play blob counters both
  arrived upstream after the original version of that commit was written).
- Take a `backup/pre-<name>-sync` branch first, and leave the existing backup branches alone.
