# larp-arch

My Linux fork of an open-source (GPL-3.0) compatibility layer that runs an Xbox Series game's own x86-64
code on a PC and translates its graphics to Direct3D 12. I run it on CachyOS (Arch) under GE-Proton with an
NVIDIA RTX card. This repository holds the changes I made for that setup.

> **About this history.** The commits here come from my private fork and were made between 2026-12-06 and
> 2026-12-15. They keep their original dates and authors. They were replayed as pull requests on 2026-12-16,
> after the upstream repository became unavailable on GitHub. No game files are included, and neither are
> replacement shaders decompiled from a game's own programs. Upstream's process files and most of its guides
> are left out, and the upstream project's name and links are replaced with neutral words in the markdown that
> remains.

## What the fork adds

| Area | Changes |
|---|---|
| Logging under Wine / Proton | Runtime output mirrored to `larp.log` with `.old` rotation and an append fallback; `stalls.log` in the data folder by default; host-memory, blob-timing, wait and stall diagnostics |
| Input on Wayland | Cursor clip, direct mouse without bleed-through, radial wheel, light mouse smoothing, vehicle auto-center, no per-frame turn limit, stuck mouse buttons released, mouse-wheel scope zoom |
| Settings | Live crowd and traffic density sliders, an experimental depth of field row, smooth keyboard steering, all in every menu language |
| Pipeline cache | The warm pipeline list survives changes to runtime-only settings, with a log line naming what its identity follows |
| Performance experiments | An A/B trial of indexed refresh spans on the submission path; placed-buffer heaps made one at a time when many loader threads run short at once |
| Diagnostics | Frames over 50 and 100 ms counted in each 5-second line; pipeline waits say how long that pipeline took to make |

Each change, with the reason for it and its on/off switch: [`FORK_NOTES.md`](FORK_NOTES.md).

## Building on Arch / CachyOS

You need rustup (the toolchain in `rust-toolchain.toml`, with the `x86_64-pc-windows-msvc` target),
`cargo-xwin`, `clang` and `lld`, and Microsoft DXC (a Linux release that ships `libdxil.so`):

```sh
DXC=/path/to/dxc scripts/build-cachyos.sh --release
```

The build writes `larp.exe` under `target/x86_64-pc-windows-msvc/release/` and the compiled replacement
shaders to `target/shader-replace/`; a deployment needs both. The unit tests run under Wine:
[`FORK_NOTES.md`](FORK_NOTES.md), section 3, has the commands.

You supply the game files yourself. Nothing from the game is in this repository.

## Checking this code for malware

Game-themed malware spread in December 2026, for example through GitHub comments telling people to paste
`iex (irm …)` into PowerShell. Don't take anyone's word for a build, mine included. Here is what was checked
for this fork, and how to repeat it:

- **Read what runs at build time.** `build.rs` files, `.cargo/`, scripts and CI workflows run on your machine
  or your runner. In this fork they start `dxc` (the shader compiler), `git` (to stamp the commit into the
  exe), `rustc -V`, and the C++ compiler for D3D12 Memory Allocator, and nothing else; check that a new
  version still does only that.
- **Check the dependencies.** Every crate in `Cargo.lock` comes from crates.io. Compare a new crate's
  checksum with the crates.io index (`https://index.crates.io/`), or run `cargo deny` / `cargo audit`.
- **Pattern-scan the source.** [`tools/security-scan/`](tools/security-scan/) looks for network access,
  process starts, persistence, credential theft, obfuscation, injection, miners and droppers. On an update,
  keep only the hits on lines it added and read each one in context.
- **Scan binaries you download.** Run ClamAV and YARA rules (for example Neo23x0's signature-base) over
  release archives and DLLs. Check the Authenticode signatures of vendor DLLs (NVIDIA DLSS / Streamline, AMD
  FidelityFX). Look up file hashes on VirusTotal: a hash lookup does not upload your file.
- **Decompile .NET launchers before running them**, with ILSpy (`ilspycmd`) or dnSpy. Look for downloads,
  `Process.Start` and requests for administrator rights.

To have an AI assistant run these checks for you, paste the prompt in [`security-prompt.md`](security-prompt.md):
it starts by listing which tools and MCP servers (VirusTotal, GitHub) it has, maps the tree, and reviews it
read-only.

To have an AI assistant run these checks for you, paste the prompt in [`security-prompt.md`](security-prompt.md):
it starts by listing which tools and MCP servers (VirusTotal, GitHub) it has, maps the tree, and reviews it
read-only.

How this fork was reviewed: with an AI coding assistant (Claude Code). It read the build scripts and
dependency changes in full, ran the pattern scan on the lines each upstream sync added, ran ClamAV and YARA
(no hits), checked the vendor DLLs' signatures, and looked up file hashes on VirusTotal through an MCP server
(lookups only). Forks it took ideas from were scanned the same way before any of their code was read for
porting. Nothing malicious was found. That is a record of what was checked, not a guarantee: check again
yourself.

## License

GPL-3.0-or-later ([`LICENSE`](LICENSE)). The upstream project's authors hold the copyright on their code;
[`FORK_NOTES.md`](FORK_NOTES.md) says where this fork starts from.
