//! The `xtask` binary: a usage error exits with 64, prints the reason and the usage on stderr,
//! and runs nothing.

use std::process::Command;

#[test]
fn a_usage_error_exits_with_64_and_prints_the_usage() {
    let cases: [(&[&str], &str); 3] = [
        (&[], "xtask: missing task\n"),
        (&["build"], "xtask: unknown task: build\n"),
        (
            &["verify", "--fast"],
            "xtask: unknown flag for verify: --fast\n",
        ),
    ];
    for (args, reason) in cases {
        let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(64), "{args:?}");
        assert_eq!(
            String::from_utf8(output.stderr).unwrap(),
            format!("{reason}usage: cargo xtask verify [--offline]\n"),
            "{args:?}"
        );
        assert!(output.stdout.is_empty(), "{args:?}");
    }
}

#[test]
fn verify_runs_every_stage_in_order_and_exits_with_the_number_of_failures() {
    // An empty PATH: no stage can start its program, so every stage fails, and the commit
    // check fails because git cannot start.
    let empty = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("empty-path");
    std::fs::create_dir_all(&empty).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("verify")
        .env("PATH", &empty)
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stages = [
        "fmt",
        "clippy",
        "tests",
        "doctests",
        "deny",
        "audit",
        "npm",
        "commits",
        "repo-tests",
        "actionlint",
    ];
    let failed: Vec<&str> = stdout
        .lines()
        .filter_map(|line| line.strip_prefix("FAIL "))
        .map(|rest| rest.split(' ').next().unwrap())
        .collect();
    assert_eq!(failed, stages, "{stdout}");
    assert_eq!(
        stdout.lines().last(),
        Some(format!("verify: 0 passed, 10 failed ({})", stages.join(", ")).as_str())
    );
    assert_eq!(output.status.code(), Some(10));
}
