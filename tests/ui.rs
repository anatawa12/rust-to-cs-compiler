//! The errors the transpiler reports for each fixture crate under tests/fixtures/ui/ must be
//! exactly the `//~ ERROR id` annotations in its sources: an `id` reported at that line.

mod common;

use std::collections::BTreeMap;
use std::path::Path;

/// (file relative to the crate, line) → ids, sorted
type Errors = BTreeMap<(String, usize), Vec<String>>;

fn expected_errors(dir: &Path) -> Errors {
    let mut errors = Errors::new();
    let mut stack = vec![dir.join("src")];
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            stack.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
            continue;
        }
        if path.extension().is_none_or(|ext| ext != "rs") {
            continue;
        }
        let file = path
            .strip_prefix(dir)
            .unwrap()
            .to_str()
            .unwrap()
            .replace('\\', "/");
        for (index, line) in std::fs::read_to_string(&path).unwrap().lines().enumerate() {
            let Some((_, annotation)) = line.split_once("//~ ERROR ") else {
                continue;
            };
            for id in annotation.split_whitespace() {
                errors
                    .entry((file.clone(), index + 1))
                    .or_default()
                    .push(id.to_string());
            }
        }
    }
    errors.values_mut().for_each(|ids| ids.sort());
    errors
}

/// Parses `error[id]: message` followed by `  --> path:line:col` (src/codegen/diagnostics.rs).
fn reported_errors(dir: &Path, stderr: &str) -> Errors {
    let dir = dir.canonicalize().unwrap();
    let mut errors = Errors::new();
    let mut lines = stderr.lines();
    while let Some(line) = lines.next() {
        let Some(rest) = line.strip_prefix("error[") else {
            continue;
        };
        let id = rest.split_once(']').unwrap().0.to_string();
        let location = lines.next().and_then(|l| l.trim().strip_prefix("--> "));
        let location = location.unwrap_or_else(|| panic!("no location for error[{id}]"));
        // `<unknown>` where the place in Rust is not known (e.g. types)
        let mut parts = location.rsplitn(3, ':');
        let (_col, line, path) = match (parts.next(), parts.next(), parts.next()) {
            (Some(col), Some(line), Some(path)) => (col, line, path),
            _ => ("0", "0", location),
        };
        let file = Path::new(path)
            .strip_prefix(&dir)
            .unwrap_or(Path::new(path));
        let file = file.to_str().unwrap().replace('\\', "/");
        errors
            .entry((file, line.parse().unwrap()))
            .or_default()
            .push(id);
    }
    errors.values_mut().for_each(|ids| ids.sort());
    errors
}

fn show(errors: &Errors) -> String {
    errors
        .iter()
        .map(|((file, line), ids)| format!("  {file}:{line}: {}\n", ids.join(" ")))
        .collect()
}

#[test]
fn ui() {
    let mut failures = Vec::new();
    for (name, dir) in common::fixtures("ui") {
        let output = common::transpile_with_errors(&name, &dir);
        let expected = expected_errors(&dir);
        let reported = reported_errors(&dir, &String::from_utf8_lossy(&output.stderr));
        // the transpiler exits with 1 if and only if it reported an error
        if output.status.success() != reported.is_empty() {
            failures.push(format!(
                "{name}: exit status {} with {} error(s)",
                output.status,
                reported.len()
            ));
        }
        if expected != reported {
            failures.push(format!(
                "{name}:\nexpected:\n{}reported:\n{}transpiler stderr:\n{}",
                show(&expected),
                show(&reported),
                String::from_utf8_lossy(&output.stderr)
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
