//! The `schuss-pipeline` binary: `--version` prints the version of the workspace and the bundle
//! format it writes; any other command line prints the usage on stderr, exits with 2 and writes
//! nothing.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const USAGE: &str = "usage: schuss-pipeline --version\n";

/// The `version` of `[workspace.package]` in the root `Cargo.toml`. Cargo runs the tests of the
/// pipeline in `pipeline/`.
fn workspace_version() -> Option<String> {
    let manifest = std::fs::read_to_string("../Cargo.toml").ok()?;
    let table = manifest
        .split("\n[")
        .find(|table| table.starts_with("workspace.package]"))?;
    let version = table
        .lines()
        .find_map(|line| line.strip_prefix("version = \""))?;
    Some(version.strip_suffix('"')?.to_owned())
}

/// Runs the binary with `args` in a new empty directory, `name`, and returns its output and
/// what the directory holds afterwards.
fn run<S: AsRef<OsStr>>(name: &str, args: &[S]) -> (Output, Vec<PathBuf>) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_schuss-pipeline"))
        .args(args)
        .current_dir(&dir)
        .output()
        .unwrap();
    let written = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    (output, written)
}

/// Checks a usage error: exit code 2, the usage on stderr, nothing on stdout or on disk.
fn assert_usage_error(output: Output, written: &[PathBuf], args: &str) {
    assert_eq!(output.status.code(), Some(2), "{args}");
    assert_eq!(String::from_utf8(output.stderr).unwrap(), USAGE, "{args}");
    assert!(output.stdout.is_empty(), "{args}");
    assert!(written.is_empty(), "{args}: {written:?}");
}

#[test]
fn version_prints_the_version_of_the_workspace_and_the_bundle_format() {
    let workspace =
        workspace_version().expect("[workspace.package] of the root Cargo.toml has a version");
    let (output, written) = run("version", &["--version"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("schuss-pipeline {workspace} (bundle format 1)\n")
    );
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert!(written.is_empty(), "{written:?}");
}

#[test]
fn no_argument_prints_the_usage_and_writes_nothing() {
    let (output, written) = run::<&str>("no-argument", &[]);
    assert_usage_error(output, &written, "no argument");
}

#[test]
fn any_other_argument_prints_the_usage_and_writes_nothing() {
    let cases: [&[&str]; 5] = [
        &["--verbose"],
        &["version"],
        &["-V"],
        &["--version", "--version"],
        &["--version", "runs.geojson"],
    ];
    for (index, args) in cases.into_iter().enumerate() {
        let (output, written) = run(&format!("other-{index}"), args);
        assert_usage_error(output, &written, &format!("{args:?}"));
    }
}

#[cfg(unix)]
#[test]
fn an_argument_that_is_not_utf8_is_a_usage_error() {
    use std::os::unix::ffi::OsStrExt;
    let (output, written) = run("not-utf8", &[OsStr::from_bytes(b"--version\xff")]);
    assert_usage_error(output, &written, "--version\\xff");
}
