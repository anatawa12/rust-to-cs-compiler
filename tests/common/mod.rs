//! Shared by tests/ui.rs and tests/run.rs: the fixture crates under tests/fixtures/<kind>/.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The fixture crates of `kind` (`ui` or `run`): (crate name, crate directory).
pub fn fixtures(kind: &str) -> Vec<(String, PathBuf)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(kind);
    let mut fixtures = std::fs::read_dir(&root)
        .unwrap_or_else(|e| panic!("reading {}: {e}", root.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.join("Cargo.toml").exists())
        .map(|path| {
            (
                path.file_name().unwrap().to_str().unwrap().to_string(),
                path,
            )
        })
        .collect::<Vec<_>>();
    fixtures.sort();
    fixtures
}

/// Transpiles the fixture crate, which must have no errors. stdout is the C# output, stderr has
/// the diagnostics.
pub fn transpile(name: &str, dir: &Path) -> Output {
    let output = transpile_with_errors(name, dir);
    assert!(
        output.status.success(),
        "transpiling {name} failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

/// Transpiles the fixture crate, which may have errors: the transpiler then exits with 1, but
/// it does not crash (panic: 101). The lines of `transpiler-args` in the crate, if any, are more
/// arguments (`--no-serde-json`).
pub fn transpile_with_errors(name: &str, dir: &Path) -> Output {
    let args = std::fs::read_to_string(dir.join("transpiler-args")).unwrap_or_default();
    let output = Command::new(env!("CARGO_BIN_EXE_rust-to-cs-compiler"))
        .args(args.lines().map(str::trim).filter(|l| !l.is_empty()))
        .arg(format!(
            "--manifest-path={}",
            dir.join("Cargo.toml").display()
        ))
        .arg(format!("--crate-name={name}"))
        .env("RUST_LOG", "warn")
        .output()
        .unwrap();
    assert!(
        matches!(output.status.code(), Some(0 | 1)),
        "transpiling {name} crashed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}
