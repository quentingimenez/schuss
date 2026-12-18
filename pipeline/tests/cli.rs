//! The `schuss-pipeline` binary: `--version` prints the version of the workspace and the bundle
//! format it writes; `bundle` writes the bundle of a ski area, or nothing on an error; any other
//! command line prints the usage on stderr, exits with 2 and writes nothing.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const USAGE: &str = "usage: schuss-pipeline --version
       schuss-pipeline bundle --ski-areas <file> --runs <file> --lifts <file> --area <id> \
--country <XX> --timezone <zone> --emergency-number <number> \
--difficulty-convention <europe|north_america|japan> --generated-at <YYYY-MM-DDTHH:MM:SSZ> \
--output <file>\n";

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
    let all = bundle_args("a1", "out.json");
    let (without_output, odd) = (&all[..all.len() - 2], &all[..all.len() - 1]);
    let more = |extra: &[&str]| {
        [
            without_output,
            &extra.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>(),
        ]
        .concat()
    };
    let other_command = [&["bundles".to_owned()], &all[1..]].concat();
    let cases: [Vec<String>; 11] = [
        vec!["--verbose".to_owned()],
        vec!["version".to_owned()],
        vec!["-V".to_owned()],
        vec!["--version".to_owned(), "--version".to_owned()],
        vec!["--version".to_owned(), "runs.geojson".to_owned()],
        vec!["bundle".to_owned()],
        without_output.to_vec(),
        odd.to_vec(),
        more(&["--output", "out.json", "--area", "a1"]),
        more(&["--out", "out.json"]),
        other_command,
    ];
    for (index, args) in cases.into_iter().enumerate() {
        let (output, written) = run(&format!("other-{index}"), &args);
        assert_usage_error(output, &written, &format!("{args:?}"));
    }
}

/// The arguments of `bundle` for the station of `tests/data/station/`, an absolute path for each
/// input, `output` relative to the directory of the run.
fn bundle_args(area: &str, output: &str) -> Vec<String> {
    let file = |name: &str| {
        format!(
            "{}/tests/data/station/{name}.geojson",
            env!("CARGO_MANIFEST_DIR")
        )
    };
    let args = [
        "bundle",
        "--ski-areas",
        &file("ski_areas"),
        "--runs",
        &file("runs"),
        "--lifts",
        &file("lifts"),
        "--area",
        area,
        "--country",
        "CL",
        "--timezone",
        "America/Santiago",
        "--emergency-number",
        "131",
        "--difficulty-convention",
        "europe",
        "--generated-at",
        "2026-12-16T00:00:00Z",
        "--output",
        output,
    ];
    args.map(str::to_owned).to_vec()
}

#[test]
fn bundle_writes_the_bundle_of_the_area_and_tells_what_it_left_out() {
    let (output, written) = run("bundle", &bundle_args("a1", "cerro-blanco.json"));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "\
left out lift l3: its status is disused
left out lift l6: its geometry is not one line
left out run r4: it climbs 50 m, so it is no descent
left out run r6: its geometry is not one line
left out run r7: none of its uses is a kind of run of the bundle
3 runs and lifts of other ski areas or of none
"
    );
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"");
    assert_eq!(written.len(), 1);
    assert!(written[0].ends_with("cerro-blanco.json"));
    let golden = std::fs::read("tests/data/station.bundle.json").unwrap();
    assert_eq!(std::fs::read(&written[0]).unwrap(), golden);
}

#[test]
fn bundle_writes_nothing_on_an_error_and_tells_its_reason() {
    let (output, written) = run("bundle-error", &bundle_args("a9", "out.json"));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(stderr, "error: no ski area a9 in the ski areas\n");
    assert_eq!(output.status.code(), Some(1));
    assert!(written.is_empty(), "{written:?}");
    let mut args = bundle_args("a1", "out.json");
    args[4] = "missing.geojson".to_owned();
    let (output, written) = run("bundle-missing", &args);
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.starts_with("error: missing.geojson: "), "{stderr}");
    assert_eq!(output.status.code(), Some(1));
    assert!(written.is_empty(), "{written:?}");
}

#[cfg(unix)]
#[test]
fn an_argument_that_is_not_utf8_is_a_usage_error() {
    use std::os::unix::ffi::OsStrExt;
    let (output, written) = run("not-utf8", &[OsStr::from_bytes(b"--version\xff")]);
    assert_usage_error(output, &written, "--version\\xff");
}
