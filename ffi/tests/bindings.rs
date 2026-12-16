//! The Kotlin and Swift bindings committed in `ffi/bindings/` are the ones that uniffi-bindgen
//! writes from the library of this crate, byte for byte. The apps build against them; a change of
//! the API without them fails here. To write them again, see `ffi/CLAUDE.md`.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BINDGEN: &str = env!("CARGO_BIN_EXE_uniffi-bindgen");

/// The library that the tests link, which cargo puts next to the binaries.
fn library() -> PathBuf {
    let name = format!(
        "{}schuss_ffi{}",
        std::env::consts::DLL_PREFIX,
        std::env::consts::DLL_SUFFIX
    );
    Path::new(BINDGEN).with_file_name(name)
}

/// A fresh directory for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The files under `dir`, by their path from `dir`, with their bytes.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(next) = todo.pop() {
        for entry in std::fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                todo.push(path);
            } else {
                let name = path.strip_prefix(dir).unwrap().to_str().unwrap();
                found.insert(name.replace('\\', "/"), std::fs::read(&path).unwrap());
            }
        }
    }
    found
}

fn bindgen(args: &[&Path]) -> Output {
    Command::new(BINDGEN).args(args).output().unwrap()
}

#[test]
fn the_committed_bindings_are_the_ones_uniffi_bindgen_writes() {
    let out = scratch("bindings");
    let output = bindgen(&[&library(), &out]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let generated = files(&out);
    let committed = files(Path::new("bindings"));
    assert_eq!(
        generated.keys().collect::<Vec<_>>(),
        [
            "kotlin/uniffi/schuss/schuss.kt",
            "swift/schuss.swift",
            "swift/schussFFI.h",
            "swift/schussFFI.modulemap"
        ],
        "uniffi-bindgen wrote other files"
    );
    assert_eq!(
        committed.keys().collect::<Vec<_>>(),
        generated.keys().collect::<Vec<_>>(),
        "ffi/bindings holds other files than the generated ones, in {}",
        out.display()
    );
    for (name, bytes) in &generated {
        assert!(
            committed[name] == *bytes,
            "ffi/bindings/{name} is not the generated file, {}",
            out.join(name).display()
        );
    }
}

#[test]
fn a_wrong_command_line_prints_the_usage_and_writes_nothing() {
    let out = scratch("usage");
    let written = out.join("out");
    let library = library();
    let cases: [&[&Path]; 3] = [&[], &[&library], &[&library, &written, &written]];
    for args in cases {
        let output = bindgen(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert_eq!(
            String::from_utf8(output.stderr).unwrap(),
            "usage: uniffi-bindgen <library> <out-dir>\n",
            "{args:?}"
        );
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(!written.exists(), "{args:?}");
    }
}
