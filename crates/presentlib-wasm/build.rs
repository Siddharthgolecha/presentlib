//! Embeds build provenance (commit, dirty flag, profile, target) into the module so the
//! playground can show exactly which compiler it is running.
//!
//! `PRESENTLIB_COMMIT` and `PRESENTLIB_DIRTY` override git (`scripts/build-wasm.sh` sets them so
//! the result does not depend on when cargo last re-ran this script). Without git, or outside a
//! checkout, the commit is `unknown`.

use std::path::Path;
use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn main() {
    println!("cargo:rerun-if-env-changed=PRESENTLIB_COMMIT");
    println!("cargo:rerun-if-env-changed=PRESENTLIB_DIRTY");
    println!("cargo:rerun-if-changed=build.rs");
    if let Some(git_dir) = git(&["rev-parse", "--git-dir"]) {
        let git_dir = Path::new(&git_dir);
        println!("cargo:rerun-if-changed={}", git_dir.join("HEAD").display());
        println!("cargo:rerun-if-changed={}", git_dir.join("index").display());
    }

    let commit = std::env::var("PRESENTLIB_COMMIT")
        .ok()
        .filter(|value| !value.is_empty())
        .or_else(|| git(&["rev-parse", "--short", "HEAD"]).filter(|value| !value.is_empty()))
        .unwrap_or_else(|| "unknown".to_string());
    let dirty = match std::env::var("PRESENTLIB_DIRTY").ok().as_deref() {
        Some("1" | "true") => true,
        Some("0" | "false") => false,
        _ => git(&["status", "--porcelain"]).is_some_and(|status| !status.is_empty()),
    };

    // `PROFILE` is only ever `debug` or `release`; the directory name under `target/<triple>/`
    // is the real profile (for example `wasm-release`).
    let profile = std::env::var("OUT_DIR")
        .ok()
        .and_then(|out| {
            let path = Path::new(&out);
            path.ancestors()
                .find(|dir| dir.file_name().is_some_and(|name| name == "build"))
                .and_then(Path::parent)
                .and_then(Path::file_name)
                .map(|name| name.to_string_lossy().into_owned())
        })
        .or_else(|| std::env::var("PROFILE").ok())
        .unwrap_or_else(|| "unknown".to_string());
    let target = std::env::var("TARGET").unwrap_or_else(|_| "unknown".to_string());

    println!("cargo:rustc-env=PRESENTLIB_BUILD_COMMIT={commit}");
    println!("cargo:rustc-env=PRESENTLIB_BUILD_DIRTY={dirty}");
    println!("cargo:rustc-env=PRESENTLIB_BUILD_PROFILE={profile}");
    println!("cargo:rustc-env=PRESENTLIB_BUILD_TARGET={target}");
}
