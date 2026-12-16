#!/usr/bin/env bash
# Cross-compiles larp.exe for x86_64-pc-windows-msvc on Arch / CachyOS Linux
# using rustup + cargo-xwin + clang-cl / lld-link.
#
# Usage:
#   scripts/build-cachyos.sh [--release | --diag | --tracy] [--offline]
set -euo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo"

profile_args=(--release)
extra_args=()
out_profile="release"

for arg in "$@"; do
    case "$arg" in
        --release)
            profile_args=(--release)
            out_profile="release"
            ;;
        --diag)
            profile_args=(--profile diag --features diagnostics)
            out_profile="diag"
            ;;
        --tracy)
            profile_args=(--profile tracy --features tracy)
            out_profile="tracy"
            ;;
        --offline)
            extra_args+=(--offline)
            ;;
        -h|--help)
            echo "Usage: $0 [--release | --diag | --tracy] [--offline]"
            exit 0
            ;;
        *)
            echo "Unknown option: $arg" >&2
            exit 2
            ;;
    esac
done

# Prefer rustup's toolchain (~/.cargo/bin) over Arch system /usr/bin/cargo.
if [[ -d "$HOME/.cargo/bin" ]]; then
    export PATH="$HOME/.cargo/bin:$PATH"
fi

if ! command -v cargo-xwin >/dev/null 2>&1; then
    echo "error: cargo-xwin not found. Install with: cargo install --locked cargo-xwin" >&2
    exit 1
fi

if [[ -z "${DXC:-}" ]] && [[ ! -d "$repo/target/shader-replace/heap-2097152" ]] && ! command -v dxc >/dev/null 2>&1; then
    echo "error: target/shader-replace/ (with heap-2097152/) is missing and DXC/dxc is not available." >&2
    echo "Set DXC=/path/to/dxc (e.g. Microsoft DXC v1.8.2505.1 Linux release) or install directx-shader-compiler." >&2
    exit 1
fi

# Workaround for clang-cl writing intermediate .asm files into CWD when
# assembling .S files (e.g., blake3 inside read-only/shared cargo registry).
asm_dir="/tmp/clang-cl-asm-$$"
mkdir -p "$asm_dir"
trap 'rm -rf "$asm_dir"' EXIT
export TARGET_CFLAGS="${TARGET_CFLAGS:+$TARGET_CFLAGS }-Fa${asm_dir}/"

cargo xwin build \
    "${profile_args[@]}" \
    --locked \
    --xwin-arch x86_64 \
    -p larp \
    --target x86_64-pc-windows-msvc \
    "${extra_args[@]}"

exe="${CARGO_TARGET_DIR:-$repo/target}/x86_64-pc-windows-msvc/$out_profile/larp.exe"
echo
echo "Built:  $exe"
sha256sum -- "$exe"
