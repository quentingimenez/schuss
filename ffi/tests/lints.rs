//! The lints of the ffi crate. `Cargo.toml` denies unsafe code, and one module of `src/lib.rs`
//! allows it: `scaffolding`, which includes the scaffolding of UniFFI and holds nothing else. The
//! scaffolding exports its C functions with `#[unsafe(no_mangle)]`. The other lints are those of
//! the workspace, copied: a crate that takes the lints of the workspace cannot change one.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use std::collections::BTreeMap;
use std::path::Path;

const LIB: &str = include_str!("../src/lib.rs");
const MANIFEST: &str = include_str!("../Cargo.toml");
const WORKSPACE: &str = include_str!("../../Cargo.toml");

/// Each line of the Rust files under `dir` that names the lint `unsafe_code`, line comments
/// apart, trimmed, with the path of its file from `dir`. Sorted.
fn unsafe_code_lines(dir: &Path) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(next) = todo.pop() {
        for entry in std::fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                todo.push(path);
                continue;
            }
            if path.extension().is_none_or(|extension| extension != "rs") {
                continue;
            }
            let name = path.strip_prefix(dir).unwrap().to_string_lossy();
            let name = name.replace('\\', "/");
            for line in std::fs::read_to_string(&path).unwrap().lines() {
                let line = line.trim();
                if !line.starts_with("//") && line.contains("unsafe_code") {
                    found.push((name.clone(), line.to_owned()));
                }
            }
        }
    }
    found.sort();
    found
}

/// What the attribute of `lib` that names `unsafe_code` opens with, and the item it applies to:
/// its first line, then the statements of its body, line comments and blank lines apart.
fn allowed_item(lib: &str) -> (String, String, Vec<String>) {
    let lines: Vec<&str> = lib
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
        .collect();
    let at = lines
        .iter()
        .position(|line| line.contains("unsafe_code"))
        .unwrap();
    let opens = lines[..=at]
        .iter()
        .rposition(|line| line.starts_with('#'))
        .unwrap();
    let closes = at
        + lines[at..]
            .iter()
            .position(|line| line.ends_with(")]"))
            .unwrap();
    let item = lines[closes + 1];
    let body: Vec<&str> = lines[closes + 2..]
        .iter()
        .take_while(|line| **line != "}")
        .copied()
        .collect();
    let statements = body
        .join(" ")
        .split_terminator(';')
        .map(|statement| statement.trim().to_owned())
        .collect();
    (lines[opens].to_owned(), item.to_owned(), statements)
}

#[test]
fn unsafe_code_is_allowed_in_the_scaffolding_alone() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    assert_eq!(
        unsafe_code_lines(&src),
        [
            ("api.rs".to_owned(), "#![forbid(unsafe_code)]".to_owned()),
            ("lib.rs".to_owned(), "unsafe_code,".to_owned()),
        ]
    );
    let (attribute, item, statements) = allowed_item(LIB);
    // An outer attribute, on the module of the scaffolding, which includes it and imports what it
    // needs, nothing else.
    assert_eq!(attribute, "#[allow(");
    assert_eq!(item, "mod scaffolding {");
    assert_eq!(statements.len(), 2, "{statements:?}");
    assert!(statements[0].starts_with("use super::{"), "{statements:?}");
    assert_eq!(statements[1], "uniffi::include_scaffolding!(\"schuss\")");
}

#[test]
fn allowed_item_reads_the_module_after_the_attribute() {
    let lib = "//! unsafe_code in a comment\n\n#[allow(\n    unsafe_code,\n    reason = \"r\"\n)]\n\
               mod m {\n    // A comment.\n    use super::{a, b};\n\n    f!(1);\n    g();\n}\n";
    assert_eq!(
        allowed_item(lib),
        (
            "#[allow(".to_owned(),
            "mod m {".to_owned(),
            vec![
                "use super::{a, b}".to_owned(),
                "f!(1)".to_owned(),
                "g()".to_owned()
            ]
        )
    );
}

/// The tables of `manifest` whose header starts with `prefix`, by the rest of their header, each
/// with its lines, trimmed, comments and blank lines apart.
fn tables(manifest: &str, prefix: &str) -> BTreeMap<String, Vec<String>> {
    let mut found = BTreeMap::new();
    let mut table: Option<&mut Vec<String>> = None;
    for line in manifest.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            let name = line
                .strip_prefix('[')
                .and_then(|header| header.strip_prefix(prefix))
                .and_then(|header| header.strip_suffix(']'));
            table = name.map(|name| found.entry(name.to_owned()).or_default());
        } else if let Some(table) = table.as_mut() {
            table.push(line.to_owned());
        }
    }
    found
}

/// Takes the line of the lint `unsafe_code` out of the table `rust` of `tables`.
fn take_unsafe_code(tables: &mut BTreeMap<String, Vec<String>>) -> Option<String> {
    let rust = tables.get_mut("rust")?;
    let at = rust
        .iter()
        .position(|line| line.starts_with("unsafe_code ="))?;
    Some(rust.remove(at))
}

#[test]
fn the_lints_of_the_crate_are_those_of_the_workspace_but_unsafe_code() {
    let mut workspace = tables(WORKSPACE, "workspace.lints.");
    let mut crate_lints = tables(MANIFEST, "lints.");
    assert_eq!(
        take_unsafe_code(&mut workspace).as_deref(),
        Some("unsafe_code = \"forbid\"")
    );
    assert_eq!(
        take_unsafe_code(&mut crate_lints).as_deref(),
        Some("unsafe_code = \"deny\"")
    );
    assert!(workspace.values().any(|lines| !lines.is_empty()));
    assert_eq!(crate_lints, workspace);
}

#[test]
fn tables_reads_the_tables_of_a_prefix_alone() {
    let manifest = "[package]\nname = \"x\"\n\n# A comment.\n[lints.rust]\na = \"deny\"\n\n\
                    [[bin]]\nname = \"y\"\n[lints.clippy]\n  b = \"warn\"\n[lintsx]\nc = 1\n";
    let found = tables(manifest, "lints.");
    let expected: BTreeMap<String, Vec<String>> = [
        ("clippy".to_owned(), vec!["b = \"warn\"".to_owned()]),
        ("rust".to_owned(), vec!["a = \"deny\"".to_owned()]),
    ]
    .into();
    assert_eq!(found, expected);
}
