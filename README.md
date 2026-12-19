# larp-arch

> [!IMPORTANT]
> **Copy / history notice.** Rebuilt 2026-12-16 from my private fork (commits from 2026-12-06 to 2026-12-15,
> replayed as PRs) after the original repository became unavailable on GitHub. Original commit authors and
> dates are preserved for history; those contributors are not involved with this copy. No game files or
> decompiled game shaders are included, and upstream project names, links, and process docs are omitted.

Linux fork of an open-source (GPL-3.0) compatibility layer that runs an Xbox Series game's x86-64 code on PC
and translates graphics to Direct3D 12. Holds AI-assisted fixes and experiments built and tested for CachyOS
(Arch), GE-Proton, and NVIDIA RTX.

## What the fork adds

| Area | Changes |
|---|---|
| Wine / Proton logging | Mirror output to `larp.log` (`.old` rotation, off-present-thread `frame_report` batching + append fallback), default `stalls.log` in data dir, memory/blob/wait/stall diagnostics |
| Upscaling & sharpening | Build-time DXC precompiled `cs_6_0` DXIL for NVIDIA Image Scaling (fixes Wine `d3dcompiler_47` 32-px column streaks) with linear-HDR NaN guard and `LARP_NIS_PRECOMPILED`; `LARP_DLSS_REACTIVE` toggle |
| CPU & console instructions | `LARP_CORES=hybrid` shared-L3 hybrid P+E cluster split (35× lower runqueue wait on 24-core hybrid CPUs); native `clzero` zeroing-loop thunk patching (`LARP_PATCH_CLZERO`) |
| Wayland input | Cursor clip, direct mouse without bleed-through, radial wheel, light smoothing, vehicle auto-center, uncapped turn rate, stuck-button release, wheel scope zoom |
| Settings | Live crowd/traffic sliders, experimental depth of field, smooth keyboard steering (all menu languages) |
| Pipeline cache | Warm pipeline list survives runtime-only setting changes (incl. `LARP_CORES`, `LARP_DENORMALS`, `LARP_PATCH_CLZERO`, `LARP_NIS_PRECOMPILED`, `LARP_DLSS_REACTIVE`) and logs its identity inputs |
| GPU & streaming ports | One-maker placed-buffer heap creation (`LARP_HEAP_ONE_MAKER`), batched `mips::sent`, `u64::MAX` removed-device fence guard, oversized indirect dispatch split, direct plain-file DirectStorage mip reads, single-detile CPU mip 0, sharded texture layout cache, per-slice streamed mip bitmasks, 4 KiB pager in-flight guard, lockless untracked descriptor teardown |
| Diagnostics | >50 ms and >100 ms frame counts per 5 s line; pipeline build duration logged on waits |

Full list, rationale, and on/off switches: [`FORK_NOTES.md`](FORK_NOTES.md). Detailed 2026-12-19 writeup with before/after measurements: [`docs/2026-12-19-cpu-hybrid-clzero-and-ports.md`](docs/2026-12-19-cpu-hybrid-clzero-and-ports.md).

## Building on Arch / CachyOS

Requires `rustup` (toolchain in `rust-toolchain.toml` + `x86_64-pc-windows-msvc`), `cargo-xwin`, `clang`,
`lld`, and Linux Microsoft DXC (with `libdxil.so`):

```sh
DXC=/path/to/dxc scripts/build-cachyos.sh --release
```

Outputs `target/x86_64-pc-windows-msvc/release/larp.exe` and `target/shader-replace/` (deploy both). Wine
unit-test commands are in [`FORK_NOTES.md`](FORK_NOTES.md) §3. Supply your own game files.

## How this fork was built

Every patch here was built with AI coding assistants (Claude Code and Gemini) under my direction, not
hand-written from scratch. The technical and implementation knowledge came from the assistants, while changes
were kept to the existing human-written patterns and conventions already in the codebase rather than generic
pretrained LLM patterns.

My side of the work was running the CachyOS / GE-Proton / RTX setup, reproducing crashes, freezes, and Wayland
input bugs in-game, pulling runtime logs (`larp.log`, `stalls.log`, crash traces), and steering the assistants
on what to read, which codebase patterns and platform gates to follow, and when to drop a change. Diffs were
cross-checked in read-only mode with a second assistant before keeping them, and every build was live-tested
against a known-good backup so regressions could be rolled back immediately.

## Checking for malware

Don't trust any build blindly (including this one): game-themed malware (e.g. PowerShell `iex (irm …)` lures)
spread in December 2026. To verify a build or update yourself:

- **Build-time code:** inspect `build.rs`, `.cargo/`, scripts, and CI (here they only invoke `dxc`, `git`, `rustc -V`, and C++ for D3D12MA).
- **Dependencies:** verify `Cargo.lock` crates against crates.io (`cargo deny` / `cargo audit`).
- **Source scan:** run [`tools/security-scan/`](tools/security-scan/) on newly added lines and read hits in context.
- **Binaries & DLLs:** run ClamAV + YARA (e.g. Neo23x0 signature-base), verify Authenticode signatures on DLSS/FSR DLLs, and look up hashes on VirusTotal (hash lookup only, no upload).
- **.NET launchers:** decompile with ILSpy (`ilspycmd`) or dnSpy before running; check for downloads, `Process.Start`, and elevation prompts.

To run these checks read-only with an AI assistant, use [`security-prompt.md`](security-prompt.md). This fork
(and forks it studied before porting ideas) was reviewed this way with Claude Code (build/dep review, diff
scans, ClamAV/YARA with zero hits, DLL signatures, VirusTotal hash lookups via MCP). Nothing malicious was
found, but treat that as a record, not a guarantee: verify yourself.

## License

GPL-3.0-or-later ([`LICENSE`](LICENSE)). Upstream authors hold copyright on their code; [`FORK_NOTES.md`](FORK_NOTES.md) documents where this fork starts.
