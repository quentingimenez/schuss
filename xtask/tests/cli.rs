//! The `xtask` binary: a usage error exits with 64, prints the reason and the usage on stderr,
//! and runs nothing; `verify` runs each command line of the CI, in order, and reports on stdout;
//! `mutants` runs the Rust mutation step alone.
//!
//! The `verify` and `mutants` tests put stand-in programs on the PATH (Unix only: they are shell
//! scripts), so that no real tool runs and the battery cannot start itself again.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use std::process::Command;

#[test]
fn a_usage_error_exits_with_64_and_prints_the_usage() {
    let cases: [(&[&str], &str); 4] = [
        (&[], "xtask: missing task\n"),
        (&["build"], "xtask: unknown task: build\n"),
        (
            &["verify", "--fast"],
            "xtask: unknown flag for verify: --fast\n",
        ),
        (
            &["mutants", "--mutants"],
            "xtask: unknown flag for mutants: --mutants\n",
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
            format!(
                "{reason}usage: cargo xtask verify [--offline] [--mutants]\n       \
                 cargo xtask mutants [--offline]\n"
            ),
            "{args:?}"
        );
        assert!(output.stdout.is_empty(), "{args:?}");
    }
}

const STAGES: [&str; 13] = [
    "fmt",
    "clippy",
    "doc",
    "no-std",
    "tests",
    "doctests",
    "deny",
    "audit",
    "npm",
    "commits",
    "repo-tests",
    "actionlint",
    "npm-audit",
];

/// A directory of stand-ins for the programs `verify` starts. Each one appends its argv to
/// `calls.log` (one call a line, arguments apart) and its directory to `cwd.log`, prints a line
/// on stdout, then the content of `<program>.out` when there is one, and exits with `code`. The
/// git stand-in prints a commit for `git merge-base`, the content of `untracked` for
/// `git ls-files`, and nothing otherwise; it writes the content of `git.err` on stderr.
#[cfg(unix)]
fn stand_ins(name: &str, code: i32) -> std::path::PathBuf {
    stand_ins_with(name, code, &[])
}

/// [`stand_ins`], where each program that `codes` names exits with its own code.
#[cfg(unix)]
fn stand_ins_with(name: &str, code: i32, codes: &[(&str, i32)]) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let log = dir.join("calls.log");
    let cwd = dir.join("cwd.log");
    for program in ["cargo", "npm", "npx", "node", "git", "actionlint"] {
        let code = codes
            .iter()
            .find(|(named, _)| *named == program)
            .map_or(code, |(_, code)| *code);
        let output = if program == "git" {
            format!(
                "case \"$1\" in merge-base) echo 0123abc ;; ls-files) /bin/cat '{0}/untracked' \
                 2>/dev/null ;; esac\n[ -f '{0}/git.err' ] && /bin/cat '{0}/git.err' >&2",
                dir.display()
            )
        } else {
            format!(
                "echo 'output of {program}'\n/bin/cat '{}/{program}.out' 2>/dev/null",
                dir.display()
            )
        };
        let script = format!(
            "#!/bin/sh\nprintf '%s' '{program}' >> '{log}'\n\
             for arg in \"$@\"; do printf '\\037%s' \"$arg\" >> '{log}'; done\n\
             printf '\\n' >> '{log}'\npwd -P >> '{cwd}'\n{output}\nexit {code}\n",
            log = log.display(),
            cwd = cwd.display(),
        );
        let path = dir.join(program);
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    dir
}

/// One verdict line per stage, all with the same label.
#[cfg(unix)]
fn verdicts(label: &str) -> String {
    STAGES
        .iter()
        .map(|stage| format!("{label} {stage}\n"))
        .collect::<Vec<_>>()
        .concat()
}

#[cfg(unix)]
fn xtask_with(path: &std::path::Path, args: &[&str]) -> std::process::Output {
    xtask_with_env(path, args, &[])
}

/// `xtask` with `args`, started in `path` with only `path` on the PATH. `GITHUB_BASE_REF`, which
/// the CI of a PR sets, is set only when `env` sets it.
#[cfg(unix)]
fn xtask_with_env(
    path: &std::path::Path,
    args: &[&str],
    env: &[(&str, &str)],
) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(args)
        .current_dir(path)
        .env("PATH", path)
        .env_remove("GITHUB_BASE_REF")
        .envs(env.iter().copied())
        .output()
        .unwrap()
}

#[cfg(unix)]
fn verify_with(path: &std::path::Path, flags: &[&str]) -> std::process::Output {
    xtask_with(path, &[&["verify"], flags].concat())
}

/// The argv of each call, arguments apart.
#[cfg(unix)]
fn calls(dir: &std::path::Path) -> Vec<Vec<String>> {
    std::fs::read_to_string(dir.join("calls.log"))
        .unwrap()
        .lines()
        .map(|line| line.split('\u{1f}').map(str::to_owned).collect())
        .collect()
}

/// Command lines written with spaces, as argvs: `"cargo deny --locked"` is three arguments.
#[cfg(unix)]
fn argvs(lines: &[&str]) -> Vec<Vec<String>> {
    lines
        .iter()
        .map(|line| line.split(' ').map(str::to_owned).collect())
        .collect()
}

#[cfg(unix)]
#[test]
fn verify_runs_each_command_line_of_the_ci_in_order() {
    let dir = stand_ins("stand-ins-online", 0);
    let output = verify_with(&dir, &[]);
    assert_eq!(
        calls(&dir),
        argvs(&[
            "cargo fmt --all --check",
            "cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
            "cargo doc --workspace --no-deps --all-features --locked",
            "cargo build -p schuss-core --target wasm32v1-none --locked",
            "cargo nextest run --workspace --all-features --locked --no-fail-fast",
            "cargo test --workspace --doc --all-features --locked",
            "cargo deny --locked check",
            "cargo audit",
            "npm ci --ignore-scripts",
            "git merge-base HEAD origin/main",
            "npx --no -- commitlint --from 0123abc --to HEAD --verbose",
            "npm run test:repo",
            "actionlint",
            "node scripts/ci/npm-audit.mjs",
        ])
    );
    let expected = format!("{}verify: 13 passed, 0 failed\n", verdicts("PASS"));
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
    assert_eq!(output.status.code(), Some(0));
}

#[cfg(unix)]
#[test]
fn verify_offline_adds_each_tools_offline_flag() {
    let dir = stand_ins("stand-ins-offline", 0);
    let output = verify_with(&dir, &["--offline"]);
    assert_eq!(
        calls(&dir),
        argvs(&[
            "cargo fmt --all --check",
            "cargo clippy --workspace --all-targets --all-features --locked --offline -- -D warnings",
            "cargo doc --workspace --no-deps --all-features --locked --offline",
            "cargo build -p schuss-core --target wasm32v1-none --locked --offline",
            "cargo nextest run --workspace --all-features --locked --offline --no-fail-fast",
            "cargo test --workspace --doc --all-features --locked --offline",
            "cargo deny --offline --locked check",
            "cargo audit --no-fetch",
            "npm ci --ignore-scripts --offline",
            "git merge-base HEAD origin/main",
            "npx --no -- commitlint --from 0123abc --to HEAD --verbose",
            "npm run test:repo",
            "actionlint",
            "node scripts/ci/npm-audit.mjs",
        ])
    );
    assert_eq!(output.status.code(), Some(0));
}

#[cfg(unix)]
#[test]
fn verify_runs_every_command_at_the_root_of_the_repository() {
    let dir = stand_ins("stand-ins-root", 0);
    // Started from the stand-ins' directory, not from the root.
    let _ = verify_with(&dir, &["--mutants"]);
    let root = std::fs::canonicalize(concat!(env!("CARGO_MANIFEST_DIR"), "/..")).unwrap();
    let cwds = std::fs::read_to_string(dir.join("cwd.log")).unwrap();
    assert_eq!(cwds.lines().count(), 19, "{cwds}");
    for cwd in cwds.lines() {
        assert_eq!(std::path::Path::new(cwd), root);
    }
}

#[cfg(unix)]
#[test]
fn verify_sends_the_output_of_the_commands_to_stderr() {
    let dir = stand_ins("stand-ins-output", 0);
    let output = verify_with(&dir, &[]);
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!stdout.contains("output of"), "{stdout}");
    for program in ["cargo", "npm", "npx", "node", "actionlint"] {
        assert!(
            stderr.contains(&format!("output of {program}\n")),
            "{stderr}"
        );
    }
}

#[cfg(unix)]
#[test]
fn verify_exits_with_the_number_of_failed_stages() {
    let dir = stand_ins("stand-ins-failing", 1);
    let output = verify_with(&dir, &[]);
    let stdout = String::from_utf8(output.stdout).unwrap();
    // git fails too: the commit check stops at the merge base.
    let expected = format!(
        "{}verify: 0 passed, 13 failed ({})\n",
        verdicts("FAIL").replace(
            "FAIL commits\n",
            "FAIL commits (git merge-base HEAD origin/main failed: no message)\n",
        ),
        STAGES.join(", ")
    );
    assert_eq!(stdout, expected);
    assert_eq!(output.status.code(), Some(13));
}

#[cfg(unix)]
#[test]
fn verify_fails_a_stage_whose_program_cannot_start() {
    let empty = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("empty-path");
    std::fs::create_dir_all(&empty).unwrap();
    let output = verify_with(&empty, &[]);
    let stdout = String::from_utf8(output.stdout).unwrap();
    let first = stdout.lines().next().unwrap();
    assert!(
        first.starts_with("FAIL fmt (could not start cargo: "),
        "{stdout}"
    );
    assert!(
        stdout.contains("FAIL commits (could not start git: "),
        "{stdout}"
    );
    assert_eq!(output.status.code(), Some(13));
}

#[cfg(unix)]
#[test]
fn verify_mutants_mutates_the_diff_after_the_battery() {
    let dir = stand_ins("stand-ins-mutants", 0);
    let output = verify_with(&dir, &["--mutants"]);
    let calls = calls(&dir);
    assert_eq!(
        calls[14..],
        argvs(&[&MUTATION_CALLS[..], &["npm run test:mutation"]].concat())
    );
    assert_eq!(calls.len(), 19, "{calls:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.ends_with(
            "PASS mutants (0 mutants tested)
PASS gate-mutation
verify: 15 passed, 0 failed
"
        ),
        "{stdout}"
    );
    assert_eq!(output.status.code(), Some(0));
}

#[cfg(unix)]
#[test]
fn verify_mutants_fails_when_cargo_mutants_fails() {
    // cargo-mutants exits with 2 when it misses a mutant. Every cargo stage fails with it.
    let dir = stand_ins_with("stand-ins-mutants-missed", 0, &[("cargo", 2)]);
    let output = verify_with(&dir, &["--mutants"]);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.ends_with(
            "FAIL mutants\nPASS gate-mutation\n\
             verify: 6 passed, 9 failed \
             (fmt, clippy, doc, no-std, tests, doctests, deny, audit, mutants)\n"
        ),
        "{stdout}"
    );
    assert_eq!(output.status.code(), Some(9));
}

#[cfg(unix)]
#[test]
fn verify_mutants_offline_keeps_cargo_mutants_offline() {
    let dir = stand_ins("stand-ins-mutants-offline", 0);
    let output = verify_with(&dir, &["--offline", "--mutants"]);
    assert!(calls(&dir).contains(
        &argvs(&[
            "cargo mutants --in-diff target/mutants.diff --test-tool nextest --cargo-arg=--locked \
             --cargo-arg=--offline"
        ])[0]
    ));
    assert_eq!(output.status.code(), Some(0));
}

#[cfg(unix)]
#[test]
fn verify_mutants_fails_when_a_rust_file_is_untracked() {
    let dir = stand_ins("stand-ins-untracked", 0);
    std::fs::write(
        dir.join("untracked"),
        "core/src/new.rs\nxtask/src/other.rs\n",
    )
    .unwrap();
    let output = verify_with(&dir, &["--mutants"]);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains(
            "FAIL mutants (untracked files left out of the diff: core/src/new.rs, \
             xtask/src/other.rs; run `git add -N .` first)\n"
        ),
        "{stdout}"
    );
    assert!(
        !calls(&dir)
            .iter()
            .any(|call| call.starts_with(&argvs(&["cargo mutants"])[0])),
        "cargo-mutants ran on a diff without the untracked files"
    );
    assert_eq!(output.status.code(), Some(1));
}

#[cfg(unix)]
#[test]
fn verify_names_the_first_line_git_wrote_when_it_fails() {
    let dir = stand_ins("stand-ins-git-error", 1);
    std::fs::write(
        dir.join("git.err"),
        "\n   fatal: no merge base  \nhint: more\n",
    )
    .unwrap();
    let output = verify_with(&dir, &[]);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains(
            "FAIL commits (git merge-base HEAD origin/main failed: fatal: no merge base)\n"
        ),
        "{stdout}"
    );
}

/// The calls of the Rust mutation step, as `verify --mutants` and `mutants` make them.
#[cfg(unix)]
const MUTATION_CALLS: [&str; 4] = [
    "git merge-base HEAD origin/main",
    "git ls-files --others --exclude-standard -- *.rs",
    "git diff --no-color --no-ext-diff --no-relative --src-prefix=a/ --dst-prefix=b/ \
     --output=target/mutants.diff 0123abc -- *.rs",
    "cargo mutants --in-diff target/mutants.diff --test-tool nextest --cargo-arg=--locked",
];

#[cfg(unix)]
#[test]
fn mutants_runs_the_mutation_of_the_diff_alone_at_the_root() {
    let dir = stand_ins("stand-ins-mutants-alone", 0);
    let output = xtask_with(&dir, &["mutants"]);
    assert_eq!(calls(&dir), argvs(&MUTATION_CALLS));
    // The stand-in prints no summary, as cargo-mutants on a diff without mutants.
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "PASS mutants (0 mutants tested)\nmutants: 1 passed, 0 failed\n"
    );
    assert_eq!(output.status.code(), Some(0));
    let root = std::fs::canonicalize(concat!(env!("CARGO_MANIFEST_DIR"), "/..")).unwrap();
    let cwds = std::fs::read_to_string(dir.join("cwd.log")).unwrap();
    for cwd in cwds.lines() {
        assert_eq!(std::path::Path::new(cwd), root);
    }
}

#[cfg(unix)]
#[test]
fn mutants_offline_keeps_cargo_mutants_offline() {
    let dir = stand_ins("stand-ins-mutants-alone-offline", 0);
    let output = xtask_with(&dir, &["mutants", "--offline"]);
    assert_eq!(
        calls(&dir).last(),
        argvs(&[
            "cargo mutants --in-diff target/mutants.diff --test-tool nextest --cargo-arg=--locked \
             --cargo-arg=--offline"
        ])
        .first()
    );
    assert_eq!(output.status.code(), Some(0));
}

#[cfg(unix)]
#[test]
fn mutants_exits_with_1_when_cargo_mutants_fails() {
    // cargo-mutants exits with 2 when it misses a mutant; git succeeds. A failure prints no
    // count, even after a summary.
    let dir = stand_ins_with("stand-ins-mutants-alone-missed", 0, &[("cargo", 2)]);
    std::fs::write(
        dir.join("cargo.out"),
        "3 mutants tested in 6s: 1 missed, 2 caught\n",
    )
    .unwrap();
    let output = xtask_with(&dir, &["mutants"]);
    assert_eq!(calls(&dir), argvs(&MUTATION_CALLS));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "FAIL mutants\nmutants: 0 passed, 1 failed (mutants)\n"
    );
    assert_eq!(output.status.code(), Some(1));
}

#[cfg(unix)]
#[test]
fn mutants_fails_with_the_git_reason_before_cargo_mutants_runs() {
    let dir = stand_ins_with("stand-ins-mutants-alone-git-fails", 0, &[("git", 1)]);
    let output = xtask_with(&dir, &["mutants"]);
    assert_eq!(calls(&dir), argvs(&MUTATION_CALLS[..1]));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "FAIL mutants (git merge-base HEAD origin/main failed: no message)\n\
         mutants: 0 passed, 1 failed (mutants)\n"
    );
    assert_eq!(output.status.code(), Some(1));
}

#[cfg(unix)]
#[test]
fn mutants_notes_how_many_mutants_cargo_mutants_tested() {
    let dir = stand_ins("stand-ins-mutants-alone-count", 0);
    // The stdout of cargo-mutants 27.1.0 on a diff with two mutants.
    let summary = "Found 2 mutants to test\nok       Unmutated baseline in 2s build + 0s test\n\
                   2 mutants tested in 6s: 2 caught\n";
    std::fs::write(dir.join("cargo.out"), summary).unwrap();
    let output = xtask_with(&dir, &["mutants"]);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "PASS mutants (2 mutants tested)\nmutants: 1 passed, 0 failed\n"
    );
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains(&format!("output of cargo\n{summary}")),
        "{stderr}"
    );
    assert_eq!(output.status.code(), Some(0));
}

#[cfg(unix)]
#[test]
fn mutants_keeps_the_count_when_lines_follow_the_summary() {
    let dir = stand_ins("stand-ins-mutants-alone-after-summary", 0);
    std::fs::write(
        dir.join("cargo.out"),
        "Found 1 mutant to test\n1 mutant tested in 3s: 1 caught\nsee mutants.out\n",
    )
    .unwrap();
    let output = xtask_with(&dir, &["mutants"]);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "PASS mutants (1 mutant tested)\nmutants: 1 passed, 0 failed\n"
    );
    assert_eq!(output.status.code(), Some(0));
}

#[cfg(unix)]
#[test]
fn mutants_fails_when_cargo_mutants_announces_mutants_without_a_summary() {
    // As a cargo-mutants whose summary changed would do: the pass cannot say how many it tested.
    let dir = stand_ins("stand-ins-mutants-alone-no-summary", 0);
    std::fs::write(dir.join("cargo.out"), "Found 2 mutants to test\n").unwrap();
    let output = xtask_with(&dir, &["mutants"]);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "FAIL mutants (cargo-mutants found 2 mutants to test, but printed no summary)\n\
         mutants: 0 passed, 1 failed (mutants)\n"
    );
    assert_eq!(output.status.code(), Some(1));
}

#[cfg(unix)]
#[test]
fn mutants_diffs_a_pr_against_the_branch_it_merges_into() {
    let dir = stand_ins("stand-ins-mutants-alone-stacked", 0);
    let output = xtask_with_env(&dir, &["mutants"], &[("GITHUB_BASE_REF", "feat/base")]);
    assert_eq!(
        calls(&dir).first(),
        argvs(&["git merge-base HEAD origin/feat/base"]).first()
    );
    assert_eq!(output.status.code(), Some(0));
}

#[cfg(unix)]
#[test]
fn mutants_diffs_against_main_when_github_base_ref_is_empty() {
    let dir = stand_ins("stand-ins-mutants-alone-no-base", 0);
    let output = xtask_with_env(&dir, &["mutants"], &[("GITHUB_BASE_REF", "")]);
    assert_eq!(calls(&dir), argvs(&MUTATION_CALLS));
    assert_eq!(output.status.code(), Some(0));
}
