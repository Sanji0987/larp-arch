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

## License

GPL-3.0-or-later ([`LICENSE`](LICENSE)). The upstream project's authors hold the copyright on their code;
[`FORK_NOTES.md`](FORK_NOTES.md) says where this fork starts from.
