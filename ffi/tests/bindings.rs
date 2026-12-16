//! The command line of uniffi-bindgen. That the committed bindings are the ones it writes is
//! checked by `cargo xtask bindings`, which builds the library first: cargo gives a test the path
//! of a binary of its package, not of its `cdylib`.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use std::path::Path;
use std::process::Command;

#[test]
fn a_wrong_command_line_prints_the_usage_and_writes_nothing() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("usage");
    let _ = std::fs::remove_dir_all(&dir);
    let written = dir.join("out");
    let library = dir.join("libschuss_ffi.so");
    let cases: [&[&Path]; 3] = [&[], &[&library], &[&library, &written, &written]];
    for args in cases {
        let output = Command::new(env!("CARGO_BIN_EXE_uniffi-bindgen"))
            .args(args)
            .output()
            .unwrap();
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
