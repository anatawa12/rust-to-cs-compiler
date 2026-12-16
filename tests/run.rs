//! The fixture crates under tests/fixtures/run/ must pass their own `cargo test` in Rust: their
//! `test_*` functions are the expectations that dotnet/r2CsFixture.Tests runs on the C# output.

mod common;

use std::path::Path;
use std::process::Command;

#[test]
fn run_fixtures_pass_in_rust() {
    let target_dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fixtures");
    let mut failures = Vec::new();
    for (name, dir) in common::fixtures("run") {
        let output = Command::new(env!("CARGO"))
            .arg("test")
            .arg("--quiet")
            .arg("--manifest-path")
            .arg(dir.join("Cargo.toml"))
            .arg("--target-dir")
            .arg(&target_dir)
            .output()
            .unwrap();
        if !output.status.success() {
            failures.push(format!(
                "{name}:\n{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
