//! Compiles D3D12 Memory Allocator and the layer's two C functions over it (`d3d12ma/`), for
//! `src/texheap.rs` (Windows targets only), and precompiles the NVIDIA Image Scaling (`src/nis/`)
//! compute shaders to signed `cs_6_0` DXIL with DXC for `src/sharpen.rs`.

use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=d3d12ma");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        // The tests pick their Direct3D 12 runtime before Windows loads it
        // (`larp_core::agility_for_tests`).
        println!("cargo:rustc-link-arg=/DELAYLOAD:d3d12.dll");
        println!("cargo:rustc-link-arg=delayimp.lib");
    }
    // The directory line covers files added or removed; these name the files
    // compiled below and the header both of them include, so an edit of one
    // reruns the build even where a directory timestamp would not.
    println!("cargo:rerun-if-changed=d3d12ma/D3D12MemAlloc.cpp");
    println!("cargo:rerun-if-changed=d3d12ma/D3D12MemAlloc.h");
    println!("cargo:rerun-if-changed=d3d12ma/shim.cpp");
    println!("cargo:rerun-if-env-changed=RUSTC");
    println!("cargo:rerun-if-changed=../../Cargo.lock");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let rustc_ver = Command::new(rustc)
        .args(["--version", "--verbose"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join(" | ")
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_owned());
    println!("cargo:rustc-env=LARP_RUSTC_VERSION={rustc_ver}");
    println!("cargo:rustc-env=LARP_BUILD_CONFIG={}", build_config());
    compile_nis();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut build = cc::Build::new();
    build.cpp(true).std("c++17").include("d3d12ma").file("d3d12ma/D3D12MemAlloc.cpp").file("d3d12ma/shim.cpp");
    // The tests' helpers (`test-shim`: on for this crate's tests only, see Cargo.toml).
    if std::env::var_os("CARGO_FEATURE_TEST_SHIM").is_some() {
        build.file("d3d12ma/test_shim.cpp");
    }
    build.warnings(false).compile("larp_d3d12ma");
}

/// Precompiles the two `NVSharpen` variants (SDR and linear HDR) from
/// `src/nis/` into `OUT_DIR` as signed `cs_6_0` DXIL bytecode. Precompiling
/// with DXC avoids Wine's builtin `vkd3d-shader` miscompiling NIS's 2D
/// groupshared luma neighborhood under runtime `D3DCompile`.
fn compile_nis() {
    const BLOCK: u32 = 32;
    const THREADS: u32 = 128;

    println!("cargo:rustc-check-cfg=cfg(nis_precompiled)");
    println!("cargo:rerun-if-changed=src/nis/NIS_Main.hlsl");
    println!("cargo:rerun-if-changed=src/nis/NIS_Scaler.h");
    println!("cargo:rerun-if-env-changed=DXC");

    let Some(compiler) = find_dxc() else {
        println!(
            "cargo:warning=dxc not found; NIS sharpening will fall back to runtime D3DCompile (set DXC=/path/to/dxc to precompile)"
        );
        return;
    };
    if compiler.is_file() {
        println!("cargo:rerun-if-changed={}", compiler.display());
    }

    let manifest_dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("Cargo sets CARGO_MANIFEST_DIR"));
    let nis_dir = manifest_dir.join("src").join("nis");
    let main_hlsl = nis_dir.join("NIS_Main.hlsl");
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));

    for (hdr, filename) in [(false, "nis-hdr0.dxil"), (true, "nis-hdr1.dxil")] {
        let target = out_dir.join(filename);
        let part = out_dir.join(format!("{filename}.part"));
        let run = Command::new(&compiler)
            .args([
                "-nologo",
                "-T",
                "cs_6_0",
                "-E",
                "main",
                "-O3",
                "-Qstrip_reflect",
                "-Qstrip_debug",
            ])
            .arg("-I")
            .arg(&nis_dir)
            .arg("-DNIS_SCALER=0")
            .arg(format!("-DNIS_HDR_MODE={}", u8::from(hdr)))
            .arg(format!("-DNIS_CLAMP_OUTPUT={}", u8::from(!hdr)))
            .arg(format!("-DNIS_BLOCK_WIDTH={BLOCK}"))
            .arg(format!("-DNIS_BLOCK_HEIGHT={BLOCK}"))
            .arg(format!("-DNIS_THREAD_GROUP_SIZE={THREADS}"))
            .arg(&main_hlsl)
            .arg("-Fo")
            .arg(&part)
            .output()
            .unwrap_or_else(|e| {
                panic!(
                    "dxc ({}) did not start while compiling NIS shader: {e}; set DXC=/path/to/dxc",
                    compiler.display()
                )
            });
        if !run.status.success() {
            panic!(
                "dxc ({}) failed to compile {} (HDR={hdr}):\n{}",
                compiler.display(),
                main_hlsl.display(),
                String::from_utf8_lossy(&run.stderr)
            );
        }
        let bytes = std::fs::read(&part).unwrap_or_else(|e| panic!("read {}: {e}", part.display()));
        assert!(
            bytes.len() >= 20 && &bytes[..4] == b"DXBC" && bytes[4..20].iter().any(|&b| b != 0),
            "dxc ({}) emitted invalid or unsigned DXIL for {} (make sure dxil.dll / libdxil.so is beside dxc)",
            compiler.display(),
            filename
        );
        std::fs::rename(&part, &target)
            .unwrap_or_else(|e| panic!("rename {} -> {}: {e}", part.display(), target.display()));
    }
    println!("cargo:rustc-cfg=nis_precompiled");
}

/// Locates DXC using the same precedence as `apps/larp/build.rs`: `DXC`,
/// newest Windows Kits 10 `x64/dxc.exe` on Windows hosts, then `PATH`.
/// Returns `None` when `DXC` is unset and no `dxc` binary is found on the host.
fn find_dxc() -> Option<PathBuf> {
    let named = std::env::var_os("DXC").filter(|d| !d.is_empty());
    let is_bare = |name: &OsStr| {
        let mut parts = Path::new(name).components();
        matches!((parts.next(), parts.next()), (Some(Component::Normal(_)), None))
    };
    if let Some(named) = &named
        && !is_bare(named)
    {
        return Some(named.into());
    }
    if cfg!(windows) && named.is_none() {
        let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
        let mut found: Vec<PathBuf> = std::fs::read_dir(kits)
            .into_iter()
            .flatten()
            .flatten()
            .map(|version| version.path().join("x64").join("dxc.exe"))
            .filter(|exe| exe.is_file())
            .collect();
        found.sort();
        if let Some(newest) = found.pop() {
            return Some(newest);
        }
    }
    println!("cargo:rerun-if-env-changed=PATH");
    println!("cargo:rerun-if-env-changed=PATHEXT");
    let explicit = named.is_some();
    let name = named.unwrap_or_else(|| "dxc".into());
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut candidates: Vec<OsString> = Vec::new();
    if !cfg!(windows) || Path::new(&name).extension().is_some() {
        candidates.push(name.clone());
    }
    if cfg!(windows) {
        let pathext = std::env::var("PATHEXT").unwrap_or_default();
        let exts: Vec<&str> = pathext.split(';').map(str::trim).filter(|e| !e.is_empty()).collect();
        let exts = if exts.is_empty() { vec![".COM", ".EXE", ".BAT", ".CMD"] } else { exts };
        for ext in exts {
            let mut with = name.clone();
            with.push(ext);
            candidates.push(with);
        }
    }
    let found = std::env::split_paths(&path)
        .filter(|dir| !dir.as_os_str().is_empty())
        .flat_map(|dir| candidates.iter().map(move |c| dir.join(c)))
        .find(|p| p.is_file());
    if found.is_some() {
        found
    } else if explicit {
        // Explicit DXC=<name> should still fail loudly rather than silently fall back.
        Some(name.into())
    } else {
        None
    }
}

/// The build's configuration beyond the sources and `rustc`, for the pipeline
/// warm manifest's identity (`src/pipeline/manifest.rs`): the active features,
/// the target and its features, the profile, the opt-level and the flags given
/// to `rustc`. One line, the same for the same configuration. The flags go in
/// as a digest: they can hold local paths (`--remap-path-prefix`), which are
/// not to be written into the binary.
fn build_config() -> String {
    const VARS: [&str; 5] = [
        "TARGET",
        "PROFILE",
        "OPT_LEVEL",
        "CARGO_CFG_TARGET_FEATURE",
        "CARGO_ENCODED_RUSTFLAGS",
    ];
    for var in VARS {
        println!("cargo:rerun-if-env-changed={var}");
    }
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    let mut features: Vec<String> = std::env::vars_os()
        .filter_map(|(k, _)| {
            k.to_str()
                .and_then(|s| s.strip_prefix("CARGO_FEATURE_"))
                .map(str::to_ascii_lowercase)
        })
        .collect();
    features.sort();
    let mut target_features: Vec<String> = var("CARGO_CFG_TARGET_FEATURE")
        .split(',')
        .filter(|f| !f.is_empty())
        .map(str::to_owned)
        .collect();
    target_features.sort();
    format!(
        "features={};target={};profile={};opt-level={};target-features={};rustflags={:032x}",
        features.join(","),
        var("TARGET"),
        var("PROFILE"),
        var("OPT_LEVEL"),
        target_features.join(","),
        fnv1a_128(var("CARGO_ENCODED_RUSTFLAGS").as_bytes()),
    )
}

/// FNV-1a, 128 bits: a stable digest without a build dependency.
fn fnv1a_128(bytes: &[u8]) -> u128 {
    const OFFSET: u128 = 0x6c62272e07bb014262b821756295c58d;
    const PRIME: u128 = 0x0000000001000000000000000000013b;
    bytes
        .iter()
        .fold(OFFSET, |h, &b| (h ^ u128::from(b)).wrapping_mul(PRIME))
}
