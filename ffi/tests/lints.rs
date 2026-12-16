//! The lints of the ffi crate. `Cargo.toml` denies unsafe code, and one module of `src/lib.rs`
//! allows it: `scaffolding`, which includes the scaffolding of UniFFI and holds nothing else. The
//! scaffolding exports its C functions with `#[unsafe(no_mangle)]`.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use std::path::Path;

const LIB: &str = include_str!("../src/lib.rs");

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
