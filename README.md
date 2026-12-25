# larp-arch (`vodka` branch)

> [!IMPORTANT]
> **Branch scope & history notice.** This branch is a v0.9.0 base snapshot of the alternative compatibility
> layer (`vodka`, GPL-3.0-or-later) with minimal Linux/hybrid-CPU port work layered on top. Original authors
> hold copyright on the upstream code (see [`LICENSE`](LICENSE)); those contributors are not involved with
> this copy. No game files or replacement shaders decompiled from title programs are included, and upstream
> links and process docs are omitted.

## What we actually did here

This branch is **not a heavy fork or rewrite — it is mostly small port work and Linux/Proton tuning.**

### 1. Code change (port work)

Only one source file is modified on top of the v0.9.0 base:

- **`crates/larp-hle/src/modules/placement.rs`** — ported `LARP_CORES=hybrid` from the `main` branch
  ([`3325ed22`](../../commit/3325ed22), originally built for shared-L3 hybrid CPUs like 8P+16E Intel Arrow Lake).
  - Stock v0.9.0 defaults to `LARP_CORES=fast`, which binds title threads onto the 8 P-cores; on a 24-core
    hybrid CPU (8P+16E), title threads spent **42–43%** of their runtime waiting in the runqueue.
  - With `LARP_CORES=hybrid`, time-critical and single-core console pins (`0–7`) stay on P-cores, command
    recording threads (`8–12`) run on the lower E-core half (`8–15`), below-normal priority threads run on
    the upper E-core half (`16–23`), and parallel worker pools span all cores (`0–23`). Layer frame/audio
    pools keep `fast` placement, and single-class CPUs fall back cleanly to `fast`.
  - **Measured result in play (CachyOS / GE-Proton11-16 / 8P+16E):** thread runqueue wait dropped from
    **42–43% → 1.5%**.
  - `LARP_CORES` is already registered in `crates/larp-gpu/src/pipeline/manifest.rs` (`RUNTIME_ONLY`), so
    switching between `fast` and `hybrid` keeps the warm pipeline manifest intact.

### 2. Linux / Proton runtime tuning (outside the source tree)

The rest of the improvements that made this build work smoothly on Linux (CachyOS, GE-Proton11-16, Wayland,
NVIDIA RTX 50-series) are **runtime environment and launch flags**, not source edits:

| Setting | Purpose | Measured / observed effect |
|---|---|---|
| `LARP_CORES=hybrid` | Enables the ported P+E cluster split | Title thread wait **43% → 1.5%** |
| `__GL_SHADER_DISK_CACHE_PATH` (per-build dir) + `__GL_SHADER_DISK_CACHE_SIZE=4294967295` | Isolates the NVIDIA shader cache per binary hash to avoid the driver's 4 GiB shared-cache index limit | Shader startup **3 min 54 s → 43 s** |
| `LARP_COMPUTE_RUN=64` | Already built into v0.9.0 (off by default); inserts a synchronization barrier every 64 compute dispatches | Stopped `0x887A0005` (`DXGI_ERROR_DEVICE_REMOVED`) Blackwell hangs under NVIDIA `620.85.02` + `vkd3d-proton` (2+ hr clean sessions; `LARP_ONE_QUEUE=1` also tested alongside) |
| `--stream-budget 8192` + `LARP_KEPT_MIPS_MB=2560` | Lifts the conservative 3 GB NVIDIA-under-Proton texture stream cap back to the title's native 6,236 MB pool and raises kept mips from 512 MB on 16 GB GPUs | Sharper retained textures without allocation refusals |
| `PROTON_ENABLE_NVAPI=1`, `PROTON_ENABLE_WAYLAND=1`, `VKD3D_DISABLE_EXTENSIONS=VK_NV_raw_access_chains`, `VKD3D_CONFIG=pipeline_library_app_cache` | Standard Proton / Wayland / NVIDIA stack with Streamline (DLSS-G + Reflex) and DLSS Ray Reconstruction runtimes | Clean Wayland presentation and working DLSS/RR/FG |

## Building on Linux (Arch / CachyOS)

Requires `rustup` (toolchain in `rust-toolchain.toml` + `x86_64-pc-windows-msvc`), `cargo-xwin`, `clang`,
`lld`, and Linux Microsoft DXC (`libdxil.so`). See [`linux/README.md`](linux/README.md) and
[`linux/build.sh`](linux/build.sh) for cross-compiling `vodka.exe` and `target/shader-replace/`.
Supply your own game files and NVIDIA/FSR runtime DLLs.

## How this branch was put together

Just like `main`, the port and runtime diagnostics were done with AI coding assistants under my direction:
testing on CachyOS / GE-Proton / RTX hardware, capturing live logs and crash data, porting the existing
`hybrid` placement logic to fit v0.9.0's module structure, and verifying the changes in play.

## License

GPL-3.0-or-later ([`LICENSE`](LICENSE)). Upstream authors hold copyright on their code.
