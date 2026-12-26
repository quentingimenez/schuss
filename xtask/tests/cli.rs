//! The `xtask` binary: a usage error exits with 64, prints the reason and the usage on stderr,
//! and runs nothing; `verify` runs each command line of the CI, in order, and reports on stdout;
//! `mutants` runs the Rust mutation step alone, and `pitest` the one of android/; `fuzz-check` and
//! `fuzz` print one verdict line.
//!
//! The `verify` and `mutants` tests put stand-in programs on the PATH (Unix only: they are shell
//! scripts), so that no real tool runs and the battery cannot start itself again. The fuzz tasks
//! search a tree of their own (`XTASK_FUZZ_ROOT`), never the repository.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use std::process::Command;

#[test]
fn a_usage_error_exits_with_64_and_prints_the_usage() {
    let cases: [(&[&str], &str); 9] = [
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
        (
            &["no-std", "--mutants"],
            "xtask: unknown flag for no-std: --mutants\n",
        ),
        (
            &["fuzz-check", "--mutants"],
            "xtask: unknown flag for fuzz-check: --mutants\n",
        ),
        (&["fuzz"], "xtask: fuzz takes --seconds <n>\n"),
        (
            &["bindings", "--mutants"],
            "xtask: unknown flag for bindings: --mutants\n",
        ),
        (
            &["pitest", "--mutants"],
            "xtask: unknown flag for pitest: --mutants\n",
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
                 cargo xtask mutants [--offline]\n       \
                 cargo xtask no-std [--offline]\n       \
                 cargo xtask fuzz-check [--offline]\n       \
                 cargo xtask fuzz --seconds <n>\n       \
                 cargo xtask bindings [--offline]\n       \
                 cargo xtask pitest [--offline]\n"
            ),
            "{args:?}"
        );
        assert!(output.stdout.is_empty(), "{args:?}");
    }
}

const STAGES: [&str; 40] = [
    "fmt",
    "clippy",
    "doc",
    "no-std",
    "tests",
    "doctests",
    "deny",
    "audit",
    "fuzz-check",
    "bindings",
    "wasm-tests",
    "ios",
    "ios-sim",
    "npm",
    "commits",
    "repo-tests",
    "actionlint",
    "shellcheck",
    "npm-audit",
    "design-npm",
    "design-tests",
    "design-dist",
    "design-audit",
    "style-npm",
    "style-tests",
    "style-dist",
    "style-audit",
    "web-npm",
    "web-format",
    "web-lint",
    "web-types",
    "web-tests",
    "web-build",
    "web-e2e",
    "web-audit",
    "ios-format",
    "ios-kit",
    "ios-shellcheck",
    "android",
    "android-audit",
];

/// A directory of stand-ins for the programs `verify` and `no-std` start. Each one appends its
/// argv to `calls.log` (one call a line, arguments apart), its directory to `cwd.log`, its
/// `CARGO_ENCODED_RUSTFLAGS` to `flags.log` and its `TZ` to `zones.log`, prints a line on stdout,
/// and exits with `code`. The git stand-in prints a commit for `git merge-base`, the content of
/// `untracked` for `git ls-files`, the content of `changed` for `git diff` (by default, a path
/// under the filter of paths of each mutation stage: [`CHANGED`]), the file of the repository that
/// `git show <ref>:<path>` names, and nothing otherwise; it writes the content of `git.err` on
/// stderr. The rustc stand-in prints `toolchain`, in the directory, as the sysroot. The cargo
/// stand-in answers `cargo metadata` with `cargo-target`, in the directory, as the target
/// directory.
#[cfg(unix)]
fn stand_ins(name: &str, code: i32) -> std::path::PathBuf {
    stand_ins_with(name, code, &[])
}

/// [`stand_ins`], where each program that `codes` names exits with its own code. `cargo metadata`
/// exits with 0 unless `codes` names it.
#[cfg(unix)]
fn stand_ins_with(name: &str, code: i32, codes: &[(&str, i32)]) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("changed"), CHANGED).unwrap();
    let log = dir.join("calls.log");
    let cwd = dir.join("cwd.log");
    let flags = dir.join("flags.log");
    let zones = dir.join("zones.log");
    for program in [
        "cargo",
        "npm",
        "npx",
        "node",
        "git",
        "actionlint",
        "rustc",
        "wasm-bindgen",
        "swift",
        "shellcheck",
        "sh",
        "osv-scanner",
    ] {
        let code = codes
            .iter()
            .find(|(named, _)| *named == program)
            .map_or(code, |(_, code)| *code);
        let output = if program == "git" {
            format!(
                "case \"$1\" in merge-base) echo 0123abc ;; ls-files) /bin/cat '{0}/untracked' \
                 2>/dev/null ;; diff) /bin/cat '{0}/changed' ;; show) /bin/cat \"${{2#*:}}\" ;; \
                 esac\n\
                 [ -f '{0}/git.err' ] && /bin/cat '{0}/git.err' >&2",
                dir.display()
            )
        } else if program == "rustc" {
            format!("echo '{}/toolchain'", dir.display())
        } else if program == "npm" {
            // The mutation of web/ says what it tested on its last line: by default, that there
            // was nothing to mutate. The one of design/ does the same, from its own files
            // (`design-mutate-diff.out` and `.code`).
            format!(
                "echo 'output of npm'\n/bin/cat '{0}/npm.out' 2>/dev/null\n\
                 if [ \"$*\" = '--prefix web run test:mutation' ]; then\n\
                 /bin/cat '{0}/mutate-diff.out' 2>/dev/null || \
                 echo 'mutate-diff: nothing to mutate, no line changed since 0123abc'\n\
                 [ -f '{0}/mutate-diff.code' ] && exit \"$(/bin/cat '{0}/mutate-diff.code')\"\n\
                 fi\n\
                 if [ \"$*\" = '--prefix design run test:mutation' ]; then\n\
                 /bin/cat '{0}/design-mutate-diff.out' 2>/dev/null || \
                 echo 'mutate-diff: nothing to mutate, no line changed since 0123abc'\n\
                 [ -f '{0}/design-mutate-diff.code' ] && \
                 exit \"$(/bin/cat '{0}/design-mutate-diff.code')\"\n\
                 fi",
                dir.display()
            )
        } else if program == "cargo" {
            let metadata = codes
                .iter()
                .find(|(named, _)| *named == "cargo metadata")
                .map_or(0, |(_, code)| *code);
            format!(
                "if [ \"$1\" = metadata ]; then\n\
                 echo '{{\"target_directory\":\"{0}/cargo-target\"}}'\n\
                 exit {metadata}\nfi\necho 'output of cargo'\n/bin/cat '{0}/cargo.out' 2>/dev/null",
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
             printf '\\n' >> '{log}'\npwd -P >> '{cwd}'\n\
             printf '%s\\n' \"$CARGO_ENCODED_RUSTFLAGS\" >> '{flags}'\n\
             printf '%s\\n' \"$TZ\" >> '{zones}'\n{output}\nexit {code}\n",
            log = log.display(),
            cwd = cwd.display(),
            flags = flags.display(),
            zones = zones.display(),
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
    // The fuzz tasks search a tree without fuzz workspaces, unless `env` names one: never the
    // repository, whose fuzz workspaces change with the lanes.
    let no_fuzz = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-fuzz-workspace");
    std::fs::create_dir_all(&no_fuzz).unwrap();
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(args)
        .current_dir(path)
        .env("PATH", path)
        .env_remove("GITHUB_BASE_REF")
        .env(FUZZ_ROOT, no_fuzz)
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
    let tree = fuzz_tree("verify-fuzz-tree", &ONE_WORKSPACE);
    let output = xtask_on(&dir, &tree, &["verify"]);
    assert_eq!(
        calls(&dir),
        argvs(&[
            "cargo fmt --all --check",
            "cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
            "cargo doc --workspace --no-deps --all-features --locked",
            "cargo xtask no-std",
            "cargo nextest run --workspace --all-features --locked --no-fail-fast",
            "cargo test --workspace --doc --all-features --locked",
            "cargo deny --locked check",
            "cargo audit",
            "cargo xtask fuzz-check",
            "cargo xtask bindings",
            "cargo test -p schuss-wasm --target wasm32-unknown-unknown --locked",
            "cargo rustc -p schuss-ffi --lib --crate-type staticlib --target aarch64-apple-ios --locked",
            "cargo rustc -p schuss-ffi --lib --crate-type staticlib --target aarch64-apple-ios-sim --locked",
            "npm ci --ignore-scripts",
            "git merge-base HEAD origin/main",
            "npx --no -- commitlint --from 0123abc --to HEAD --verbose",
            "npm run test:repo",
            "actionlint",
            "shellcheck scripts/cloud/setup.sh",
            "node scripts/ci/npm-audit.mjs",
            "npm --prefix design ci --ignore-scripts",
            "npm --prefix design test",
            "npm --prefix design run check",
            "node scripts/ci/npm-audit.mjs design",
            "npm --prefix style ci --ignore-scripts",
            "npm --prefix style test",
            "npm --prefix style run check",
            "node scripts/ci/npm-audit.mjs style",
            "npm --prefix web ci --ignore-scripts",
            "npm --prefix web run format:check",
            "npm --prefix web run lint",
            "npm --prefix web run typecheck",
            "npm --prefix web test",
            "npm --prefix web run build",
            "npm --prefix web run e2e",
            "node scripts/ci/npm-audit.mjs web",
            "swift format lint --strict --recursive ios",
            "swift test --package-path ios/SchussKit -Xswiftc -warnings-as-errors",
            "shellcheck ios/scripts/generate.sh ios/scripts/ipa.sh ios/scripts/mutate.sh ios/scripts/muter-verdict.sh ios/scripts/simulator.sh ios/scripts/test.sh ios/scripts/xcframework.sh ios/scripts/xcode.sh",
            "sh android/gradlew -p android --continue verify",
            "osv-scanner scan source --recursive android",
        ])
    );
    // The pass of fuzz-check counts the fuzz workspaces, as `cargo xtask fuzz-check` does: a pass
    // without any says so.
    let line = "PASS fuzz-check (1 fuzz workspace)\n";
    let passed = verdicts("PASS").replace("PASS fuzz-check\n", line);
    let expected = format!("{passed}verify: 40 passed, 0 failed\n");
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
            "cargo xtask no-std --offline",
            "cargo nextest run --workspace --all-features --locked --offline --no-fail-fast",
            "cargo test --workspace --doc --all-features --locked --offline",
            "cargo deny --offline --locked check",
            "cargo audit --no-fetch",
            "cargo xtask fuzz-check --offline",
            "cargo xtask bindings --offline",
            "cargo test -p schuss-wasm --target wasm32-unknown-unknown --locked --offline",
            "cargo rustc -p schuss-ffi --lib --crate-type staticlib --target aarch64-apple-ios --locked --offline",
            "cargo rustc -p schuss-ffi --lib --crate-type staticlib --target aarch64-apple-ios-sim --locked --offline",
            "npm ci --ignore-scripts --offline",
            "git merge-base HEAD origin/main",
            "npx --no -- commitlint --from 0123abc --to HEAD --verbose",
            "npm run test:repo",
            "actionlint",
            "shellcheck scripts/cloud/setup.sh",
            "node scripts/ci/npm-audit.mjs",
            "npm --prefix design ci --ignore-scripts --offline",
            "npm --prefix design test",
            "npm --prefix design run check",
            "node scripts/ci/npm-audit.mjs design",
            "npm --prefix style ci --ignore-scripts --offline",
            "npm --prefix style test",
            "npm --prefix style run check",
            "node scripts/ci/npm-audit.mjs style",
            "npm --prefix web ci --ignore-scripts --offline",
            "npm --prefix web run format:check",
            "npm --prefix web run lint",
            "npm --prefix web run typecheck",
            "npm --prefix web test",
            "npm --prefix web run build",
            "npm --prefix web run e2e",
            "node scripts/ci/npm-audit.mjs web",
            "swift format lint --strict --recursive ios",
            "swift test --package-path ios/SchussKit -Xswiftc -warnings-as-errors",
            "shellcheck ios/scripts/generate.sh ios/scripts/ipa.sh ios/scripts/mutate.sh ios/scripts/muter-verdict.sh ios/scripts/simulator.sh ios/scripts/test.sh ios/scripts/xcframework.sh ios/scripts/xcode.sh",
            "sh android/gradlew -p android --continue --offline verify",
            "osv-scanner scan source --recursive android",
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
    assert_eq!(cwds.lines().count(), 82, "{cwds}");
    for cwd in cwds.lines() {
        assert_eq!(std::path::Path::new(cwd), root);
    }
}

/// The tests of `SchussKit` run in the time zone that ios.yml gives them, and every other command
/// in the one of the caller.
#[cfg(unix)]
#[test]
fn verify_runs_the_tests_of_schuss_kit_and_them_only_in_another_time_zone() {
    let dir = stand_ins("stand-ins-time-zone", 0);
    let _ = xtask_with_env(&dir, &["verify", "--mutants"], &[("TZ", "Etc/UTC")]);
    let zones = std::fs::read_to_string(dir.join("zones.log")).unwrap();
    let calls: Vec<String> = calls(&dir).iter().map(|argv| argv.join(" ")).collect();
    assert_eq!(zones.lines().count(), calls.len());
    let moved: Vec<(&str, &str)> = calls
        .iter()
        .map(String::as_str)
        .zip(zones.lines())
        .filter(|(_, zone)| *zone != "Etc/UTC")
        .collect();
    let tests = "swift test --package-path ios/SchussKit -Xswiftc -warnings-as-errors";
    assert_eq!(moved, [(tests, "Pacific/Kiritimati")]);
}

#[cfg(unix)]
#[test]
fn verify_sends_the_output_of_the_commands_to_stderr() {
    let dir = stand_ins("stand-ins-output", 0);
    let output = verify_with(&dir, &[]);
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!stdout.contains("output of"), "{stdout}");
    for program in [
        "cargo",
        "npm",
        "npx",
        "node",
        "actionlint",
        "swift",
        "shellcheck",
        "sh",
        "osv-scanner",
    ] {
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
        "{}verify: 0 passed, 40 failed ({})\n",
        verdicts("FAIL").replace(
            "FAIL commits\n",
            "FAIL commits (git merge-base HEAD origin/main failed: no message)\n",
        ),
        STAGES.join(", ")
    );
    assert_eq!(stdout, expected);
    assert_eq!(output.status.code(), Some(40));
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
    assert!(
        stdout.contains("FAIL ios-kit (could not start swift: "),
        "{stdout}"
    );
    assert_eq!(output.status.code(), Some(40));
}

#[cfg(unix)]
#[test]
fn verify_mutants_mutates_the_diff_after_the_battery() {
    let dir = stand_ins("stand-ins-mutants", 0);
    let output = verify_with(&dir, &["--mutants"]);
    let calls = calls(&dir);
    assert_eq!(
        calls[41..],
        after_the_battery([true, true, true, true, true])
    );
    assert_eq!(calls.len(), 82, "{calls:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.ends_with(&format!(
            "PASS mutants (0 mutants tested)
PASS gate-mutation
PASS design-mutation (nothing to mutate)
PASS style-mutation
PASS web-mutation (nothing to mutate)
PASS android-mutation ({NOTHING_CHANGED})
verify: 46 passed, 0 failed
"
        )),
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
        stdout.ends_with(&format!(
            "FAIL mutants\nPASS gate-mutation\nPASS design-mutation (nothing to mutate)\n\
                 PASS style-mutation\nPASS web-mutation (nothing to mutate)\n\
                 PASS android-mutation ({NOTHING_CHANGED})\n\
                 verify: 32 passed, 14 failed (fmt, clippy, doc, no-std, tests, doctests, deny, \
                 audit, fuzz-check, bindings, wasm-tests, ios, ios-sim, mutants)\n"
        )),
        "{stdout}"
    );
    assert_eq!(output.status.code(), Some(14));
}

#[cfg(unix)]
#[test]
fn verify_mutants_notes_how_many_mutants_stryker_tested_in_web() {
    let dir = stand_ins("stand-ins-web-mutation-count", 0);
    std::fs::write(
        dir.join("mutate-diff.out"),
        "mutate-diff: 35 mutants tested\n",
    )
    .unwrap();
    let output = verify_with(&dir, &["--mutants"]);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.ends_with(&format!(
            "PASS web-mutation (35 mutants tested)\nPASS android-mutation ({NOTHING_CHANGED})\n\
             verify: 46 passed, 0 failed\n"
        )),
        "{stdout}"
    );
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("output of npm\nmutate-diff: 35 mutants tested\n"),
        "{stderr}"
    );
    assert_eq!(output.status.code(), Some(0));
}

#[cfg(unix)]
#[test]
fn verify_mutants_fails_the_mutation_of_web_when_it_does_not_say_what_it_tested() {
    let dir = stand_ins("stand-ins-web-mutation-silent", 0);
    std::fs::write(dir.join("mutate-diff.out"), "Stryker done\n").unwrap();
    let output = verify_with(&dir, &["--mutants"]);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.ends_with(&format!(
            "FAIL web-mutation (it did not say what it tested)\n\
             PASS android-mutation ({NOTHING_CHANGED})\n\
             verify: 45 passed, 1 failed (web-mutation)\n"
        )),
        "{stdout}"
    );
    assert_eq!(output.status.code(), Some(1));
}

#[cfg(unix)]
#[test]
fn verify_mutants_fails_the_mutation_of_web_when_stryker_fails() {
    let dir = stand_ins("stand-ins-web-mutation-failed", 0);
    std::fs::write(
        dir.join("mutate-diff.out"),
        "mutate-diff: stryker failed: exit code 1\n",
    )
    .unwrap();
    std::fs::write(dir.join("mutate-diff.code"), "1").unwrap();
    let output = verify_with(&dir, &["--mutants"]);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.ends_with(&format!(
            "FAIL web-mutation\nPASS android-mutation ({NOTHING_CHANGED})\n\
             verify: 45 passed, 1 failed (web-mutation)\n"
        )),
        "{stdout}"
    );
    assert_eq!(output.status.code(), Some(1));
}

#[cfg(unix)]
#[test]
fn verify_mutants_notes_how_many_mutants_stryker_tested_in_design() {
    let dir = stand_ins("stand-ins-design-mutation-count", 0);
    // Each stage reads the last line of its own command: 12 mutants in design/, 35 in web/, and
    // the full mutation of style/ still says nothing.
    std::fs::write(
        dir.join("design-mutate-diff.out"),
        "mutate-diff: 12 mutants tested\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("mutate-diff.out"),
        "mutate-diff: 35 mutants tested\n",
    )
    .unwrap();
    let output = verify_with(&dir, &["--mutants"]);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.ends_with(&format!(
            "PASS gate-mutation\nPASS design-mutation (12 mutants tested)\nPASS style-mutation\n\
             PASS web-mutation (35 mutants tested)\nPASS android-mutation ({NOTHING_CHANGED})\n\
             verify: 46 passed, 0 failed\n"
        )),
        "{stdout}"
    );
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("output of npm\nmutate-diff: 12 mutants tested\n"),
        "{stderr}"
    );
    assert_eq!(output.status.code(), Some(0));
}

#[cfg(unix)]
#[test]
fn verify_mutants_fails_the_mutation_of_design_when_it_does_not_say_what_it_tested() {
    // As a full `stryker run` would end: a pass that tells neither a count nor that there was
    // nothing to mutate.
    let dir = stand_ins("stand-ins-design-mutation-silent", 0);
    std::fs::write(dir.join("design-mutate-diff.out"), "Stryker done\n").unwrap();
    let output = verify_with(&dir, &["--mutants"]);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.ends_with(&format!(
            "FAIL design-mutation (it did not say what it tested)\nPASS style-mutation\n\
             PASS web-mutation (nothing to mutate)\nPASS android-mutation ({NOTHING_CHANGED})\n\
             verify: 45 passed, 1 failed (design-mutation)\n"
        )),
        "{stdout}"
    );
    assert_eq!(output.status.code(), Some(1));
}

#[cfg(unix)]
#[test]
fn verify_mutants_fails_the_mutation_of_design_when_stryker_fails() {
    // A missed mutant: Stryker fails, and the script with it, whatever it said before.
    let dir = stand_ins("stand-ins-design-mutation-failed", 0);
    std::fs::write(
        dir.join("design-mutate-diff.out"),
        "mutate-diff: 12 mutants tested\nmutate-diff: stryker failed: exit code 1\n",
    )
    .unwrap();
    std::fs::write(dir.join("design-mutate-diff.code"), "1").unwrap();
    let output = verify_with(&dir, &["--mutants"]);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.ends_with(&format!(
            "FAIL design-mutation\nPASS style-mutation\nPASS web-mutation (nothing to mutate)\n\
             PASS android-mutation ({NOTHING_CHANGED})\n\
             verify: 45 passed, 1 failed (design-mutation)\n"
        )),
        "{stdout}"
    );
    assert_eq!(output.status.code(), Some(1));
}

#[cfg(unix)]
#[test]
fn verify_mutants_offline_keeps_cargo_mutants_offline() {
    let dir = stand_ins("stand-ins-mutants-offline", 0);
    let output = verify_with(&dir, &["--offline", "--mutants"]);
    assert!(calls(&dir).contains(
        &argvs(&[
            "cargo mutants --in-diff target/mutants.diff --test-tool nextest --all-features \
             --copy-vcs=true --cargo-arg=--locked --cargo-arg=--offline"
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
    // The stand-in of git lists them whatever the paths: the step of android fails as well.
    assert!(
        stdout.contains(
            "FAIL android-mutation (untracked files left out of the diff: core/src/new.rs, \
             xtask/src/other.rs; run `git add -N .` first)\n"
        ),
        "{stdout}"
    );
    assert_eq!(output.status.code(), Some(2));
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

/// The change that the git stand-in prints by default: a path under the filter of paths of each
/// mutation stage, which therefore runs.
#[cfg(unix)]
const CHANGED: &str = "scripts/ci/gate.mjs\0design/tokens.json\0style/style.mjs\0web/src/main.ts\0\
                       android/core/build.gradle.kts\0";

/// The calls with which a mutation stage of `workflow` reads the change (the working tree, HEAD,
/// the index, the untracked files) and the filter of the upstream, before it runs or is skipped.
#[cfg(unix)]
fn filter_calls(workflow: &str) -> Vec<String> {
    let diff = "git diff --no-color --name-only --no-renames --no-relative -z";
    vec![
        "git merge-base HEAD origin/main".to_owned(),
        format!("{diff} 0123abc --"),
        format!("{diff} 0123abc HEAD --"),
        format!("{diff} --cached 0123abc --"),
        "git ls-files --others --exclude-standard -z".to_owned(),
        format!("git show origin/main:.github/workflows/{workflow}"),
    ]
}

/// The calls of `verify --mutants` after the battery: the Rust mutation step, then each mutation
/// stage reading its change and its filter, followed by its calls when `runs` says it runs: a
/// command line, or for android-mutation, which runs in the process of xtask, those of its step.
#[cfg(unix)]
fn after_the_battery(runs: [bool; 5]) -> Vec<Vec<String>> {
    let mut lines: Vec<String> = MUTATION_CALLS
        .iter()
        .map(|line| (*line).to_owned())
        .collect();
    let stages: [(&str, &[&str]); 5] = [
        ("gate-mutation.yml", &["npm run test:mutation"]),
        ("design.yml", &["npm --prefix design run test:mutation"]),
        ("style.yml", &["npm --prefix style run test:mutation"]),
        ("web.yml", &["npm --prefix web run test:mutation"]),
        ("android.yml", &PITEST_CALLS),
    ];
    for ((workflow, commands), runs) in stages.into_iter().zip(runs) {
        lines.extend(filter_calls(workflow));
        if runs {
            lines.extend(commands.iter().map(|line| (*line).to_owned()));
        }
    }
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    argvs(&lines)
}

#[cfg(unix)]
#[test]
fn verify_mutants_skips_a_mutation_stage_whose_workflow_filters_out_the_change() {
    let dir = stand_ins("stand-ins-mutants-filtered", 0);
    // Only web/ changed: as on a PR, the mutation of the gate, of design, of style and of android
    // does not run.
    std::fs::write(dir.join("changed"), "web/src/main.ts\0web/package.json\0").unwrap();
    let output = verify_with(&dir, &["--mutants"]);
    let calls = calls(&dir);
    assert_eq!(
        calls[41..],
        after_the_battery([false, false, false, true, false])
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    // The patterns of gate-mutation.yml, design.yml, style.yml and android.yml, in their order: a
    // change of a filter changes these lines.
    let expected = "PASS mutants (0 mutants tested)\n\
         SKIP gate-mutation: nothing under scripts/ci/**, stryker.config.mjs, package.json, \
         package-lock.json, .github/workflows/gate-mutation.yml changed since 0123abc\n\
         SKIP design-mutation: nothing under design/**, contracts/bundle.schema.json, \
         contracts/README.md, scripts/ci/npm-audit.mjs, scripts/ci/npm-audit-allow-design.json, \
         .github/workflows/design.yml changed since 0123abc\n\
         SKIP style-mutation: nothing under style/**, design/dist/**, design/color.mjs, \
         contracts/bundle.schema.json, contracts/README.md, fixtures/pralouvet-1850/**, \
         scripts/ci/npm-audit.mjs, scripts/ci/npm-audit-allow-style.json, \
         .github/workflows/style.yml changed since 0123abc\n\
         PASS web-mutation (nothing to mutate)\n\
         SKIP android-mutation: nothing under android/**, core/**, ffi/**, contracts/**, \
         design/dist/**, style/dist/**, strings/**, Cargo.toml, Cargo.lock, \
         rust-toolchain.toml, xtask/src/pitest.rs, .github/workflows/android.yml changed since \
         0123abc\n\
         verify: 42 passed, 4 skipped, 0 failed\n";
    assert!(stdout.ends_with(expected), "{stdout}");
    // The battery runs whole, whatever the change.
    assert_eq!(
        stdout
            .lines()
            .filter(|line| line.starts_with("PASS "))
            .count(),
        42
    );
    assert!(stdout.contains("PASS design-npm\n"), "{stdout}");
    assert_eq!(output.status.code(), Some(0));
}

#[cfg(unix)]
#[test]
fn verify_mutants_runs_pitest_alone_when_the_change_touches_a_path_of_android_yml_alone() {
    let dir = stand_ins("stand-ins-mutants-android-only", 0);
    // The judge of Pitest is a path of the filter of android.yml, and of no other.
    std::fs::write(dir.join("changed"), "xtask/src/pitest.rs\0").unwrap();
    let output = verify_with(&dir, &["--mutants"]);
    let calls = calls(&dir);
    assert_eq!(
        calls[41..],
        after_the_battery([false, false, false, false, true])
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let expected = format!(
        "PASS mutants (0 mutants tested)\n\
         SKIP gate-mutation: nothing under scripts/ci/**, stryker.config.mjs, package.json, \
         package-lock.json, .github/workflows/gate-mutation.yml changed since 0123abc\n\
         SKIP design-mutation: nothing under design/**, contracts/bundle.schema.json, \
         contracts/README.md, scripts/ci/npm-audit.mjs, scripts/ci/npm-audit-allow-design.json, \
         .github/workflows/design.yml changed since 0123abc\n\
         SKIP style-mutation: nothing under style/**, design/dist/**, design/color.mjs, \
         contracts/bundle.schema.json, contracts/README.md, fixtures/pralouvet-1850/**, \
         scripts/ci/npm-audit.mjs, scripts/ci/npm-audit-allow-style.json, \
         .github/workflows/style.yml changed since 0123abc\n\
         SKIP web-mutation: nothing under web/**, design/dist/**, strings/**, \
         scripts/ci/npm-audit.mjs, scripts/ci/npm-audit-allow-web.json, .github/workflows/web.yml \
         changed since 0123abc\n\
         PASS android-mutation ({NOTHING_CHANGED})\n\
         verify: 42 passed, 4 skipped, 0 failed\n"
    );
    assert!(stdout.ends_with(&expected), "{stdout}");
    assert_eq!(output.status.code(), Some(0));
}

#[cfg(unix)]
#[test]
fn verify_mutants_runs_pitest_too_when_the_built_style_of_the_map_changes() {
    let dir = stand_ins("stand-ins-mutants-style-dist", 0);
    // The android app embeds style/dist: a change there is one of style.yml and of android.yml,
    // and of no other.
    std::fs::write(dir.join("changed"), "style/dist/givre-light.json\0").unwrap();
    let output = verify_with(&dir, &["--mutants"]);
    let calls = calls(&dir);
    assert_eq!(
        calls[41..],
        after_the_battery([false, false, true, false, true])
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let expected = format!(
        "PASS style-mutation\n\
         SKIP web-mutation: nothing under web/**, design/dist/**, strings/**, \
         scripts/ci/npm-audit.mjs, scripts/ci/npm-audit-allow-web.json, .github/workflows/web.yml \
         changed since 0123abc\n\
         PASS android-mutation ({NOTHING_CHANGED})\n\
         verify: 43 passed, 3 skipped, 0 failed\n"
    );
    assert!(stdout.ends_with(&expected), "{stdout}");
    assert_eq!(output.status.code(), Some(0));
}

#[cfg(unix)]
#[test]
fn verify_mutants_leaves_pitest_out_when_the_sources_of_the_style_change_alone() {
    let dir = stand_ins("stand-ins-mutants-style-sources", 0);
    // The android app embeds style/dist, not what builds it: until the built style changes,
    // nothing of android does.
    std::fs::write(dir.join("changed"), "style/build.mjs\0style/style.mjs\0").unwrap();
    let output = verify_with(&dir, &["--mutants"]);
    let calls = calls(&dir);
    assert_eq!(
        calls[41..],
        after_the_battery([false, false, true, false, false])
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.ends_with(
            "PASS style-mutation\n\
             SKIP web-mutation: nothing under web/**, design/dist/**, strings/**, \
             scripts/ci/npm-audit.mjs, scripts/ci/npm-audit-allow-web.json, \
             .github/workflows/web.yml changed since 0123abc\n\
             SKIP android-mutation: nothing under android/**, core/**, ffi/**, contracts/**, \
             design/dist/**, style/dist/**, strings/**, Cargo.toml, Cargo.lock, \
             rust-toolchain.toml, xtask/src/pitest.rs, .github/workflows/android.yml changed \
             since 0123abc\n\
             verify: 42 passed, 4 skipped, 0 failed\n"
        ),
        "{stdout}"
    );
    assert_eq!(output.status.code(), Some(0));
}

#[cfg(unix)]
#[test]
fn verify_mutants_runs_every_mutation_stage_when_the_base_is_unknown() {
    // git fails, so there is no merge base: even an empty change does not skip a stage.
    let dir = stand_ins_with("stand-ins-mutants-filter-no-base", 0, &[("git", 1)]);
    std::fs::write(dir.join("changed"), "").unwrap();
    let output = verify_with(&dir, &["--mutants"]);
    let calls = calls(&dir);
    for stage in [
        "npm run test:mutation",
        "npm --prefix design run test:mutation",
        "npm --prefix style run test:mutation",
        "npm --prefix web run test:mutation",
    ] {
        assert!(calls.contains(&argvs(&[stage])[0]), "{stage}: {calls:?}");
    }
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.ends_with(
            "FAIL mutants (git merge-base HEAD origin/main failed: no message)\n\
             PASS gate-mutation\nPASS design-mutation (nothing to mutate)\n\
             PASS style-mutation\nPASS web-mutation (nothing to mutate)\n\
             FAIL android-mutation (git merge-base HEAD origin/main failed: no message)\n\
             verify: 43 passed, 3 failed (commits, mutants, android-mutation)\n"
        ),
        "{stdout}"
    );
    let stderr = String::from_utf8(output.stderr).unwrap();
    for workflow in [
        "gate-mutation.yml",
        "design.yml",
        "style.yml",
        "web.yml",
        "android.yml",
    ] {
        let why = format!(
            ".github/workflows/{workflow}: the stage runs without its filter of paths: \
             git merge-base HEAD origin/main failed: no message\n"
        );
        assert!(stderr.contains(&why), "{stderr}");
    }
    assert_eq!(output.status.code(), Some(3));
}

#[cfg(unix)]
#[test]
fn verify_mutants_filters_the_change_since_the_branch_a_pr_merges_into() {
    let dir = stand_ins("stand-ins-mutants-filter-stacked", 0);
    let env = [("GITHUB_BASE_REF", "feat/base")];
    let output = xtask_with_env(&dir, &["verify", "--mutants"], &env);
    let calls = calls(&dir);
    let merge_bases: Vec<&Vec<String>> = calls
        .iter()
        .filter(|call| call.get(1).is_some_and(|arg| arg == "merge-base"))
        .collect();
    // The commit check, then the Rust mutation step, the filter of each of the five stages, and
    // the step of android.
    let stacked = "git merge-base HEAD origin/feat/base";
    let expected = argvs(&[
        "git merge-base HEAD origin/main",
        stacked,
        stacked,
        stacked,
        stacked,
        stacked,
        stacked,
        stacked,
    ]);
    assert_eq!(merge_bases, expected.iter().collect::<Vec<_>>());
    // The filter of each stage is read in the version of that branch too.
    let shows: Vec<&str> = calls
        .iter()
        .filter(|call| call.get(1).is_some_and(|arg| arg == "show"))
        .map(|call| call[2].as_str())
        .collect();
    assert_eq!(
        shows,
        [
            "origin/feat/base:.github/workflows/gate-mutation.yml",
            "origin/feat/base:.github/workflows/design.yml",
            "origin/feat/base:.github/workflows/style.yml",
            "origin/feat/base:.github/workflows/web.yml",
            "origin/feat/base:.github/workflows/android.yml",
        ]
    );
    assert_eq!(output.status.code(), Some(0));
}

/// The calls of the Rust mutation step, as `verify --mutants` and `mutants` make them.
#[cfg(unix)]
const MUTATION_CALLS: [&str; 4] = [
    "git merge-base HEAD origin/main",
    "git ls-files --others --exclude-standard -- *.rs",
    "git diff --no-color --no-ext-diff --no-relative --src-prefix=a/ --dst-prefix=b/ \
     --output=target/mutants.diff 0123abc -- *.rs",
    "cargo mutants --in-diff target/mutants.diff --test-tool nextest --all-features \
     --copy-vcs=true --cargo-arg=--locked",
];

/// The calls of the mutation step of android/ when no line changed, as `verify --mutants` and
/// `pitest` make them: the stand-in of git prints no diff.
#[cfg(unix)]
const PITEST_CALLS: [&str; 3] = [
    "git merge-base HEAD origin/main",
    "git ls-files --others --exclude-standard -- android/core/src/main android/strings/src/main",
    "git diff --no-color --no-ext-diff --no-relative --no-renames -U0 --src-prefix=a/ \
     --dst-prefix=b/ 0123abc -- android/core/src/main android/strings/src/main",
];

/// The note of the mutation step of android/ when no line changed since the merge base of the
/// stand-in of git.
#[cfg(unix)]
const NOTHING_CHANGED: &str =
    "nothing to mutate: no line of android/core or android/strings changed since 0123abc";

#[cfg(unix)]
#[test]
fn pitest_runs_nothing_and_says_so_when_no_line_changed() {
    let dir = stand_ins("stand-ins-pitest", 0);
    let output = xtask_with(&dir, &["pitest", "--offline"]);
    assert_eq!(calls(&dir), argvs(&PITEST_CALLS));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("PASS android-mutation ({NOTHING_CHANGED})\npitest: 1 passed, 0 failed\n")
    );
    assert_eq!(output.status.code(), Some(0));
    let root = std::fs::canonicalize(concat!(env!("CARGO_MANIFEST_DIR"), "/..")).unwrap();
    assert_eq!(cwds(&dir), vec![root; 3]);
}

#[cfg(unix)]
#[test]
fn pitest_fails_with_the_git_reason_before_gradle_runs() {
    let dir = stand_ins_with("stand-ins-pitest-git-fails", 0, &[("git", 1)]);
    let output = xtask_with(&dir, &["pitest"]);
    assert_eq!(calls(&dir), argvs(&PITEST_CALLS[..1]));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "FAIL android-mutation (git merge-base HEAD origin/main failed: no message)\n\
         pitest: 0 passed, 1 failed (android-mutation)\n"
    );
    assert_eq!(output.status.code(), Some(1));
}

#[cfg(unix)]
#[test]
fn pitest_diffs_a_pr_against_the_branch_it_merges_into() {
    let dir = stand_ins("stand-ins-pitest-stacked", 0);
    let output = xtask_with_env(&dir, &["pitest"], &[("GITHUB_BASE_REF", "feat/base")]);
    assert_eq!(
        calls(&dir).first(),
        argvs(&["git merge-base HEAD origin/feat/base"]).first()
    );
    assert_eq!(output.status.code(), Some(0));
}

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
            "cargo mutants --in-diff target/mutants.diff --test-tool nextest --all-features \
             --copy-vcs=true --cargo-arg=--locked --cargo-arg=--offline"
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

/// Fills the `toolchain` of the stand-ins with the crates of a sysroot, `std` included, for
/// `targets`. Each file holds its target.
#[cfg(unix)]
fn toolchain(dir: &std::path::Path, targets: &[&str]) {
    for target in targets {
        let lib = dir.join("toolchain/lib/rustlib").join(target).join("lib");
        std::fs::create_dir_all(&lib).unwrap();
        for name in [
            "libcore-1.rlib",
            "liballoc-1.rlib",
            "libcompiler_builtins-1.rlib",
            "libstd-1.rlib",
        ] {
            std::fs::write(lib.join(name), target).unwrap();
        }
    }
}

/// The command line with which the tasks ask cargo for its target directory.
#[cfg(unix)]
const METADATA: &str = "cargo metadata --format-version 1 --no-deps --locked";

/// `cargo xtask no-std` with the stand-ins. `CARGO_TARGET_DIR` names `target` in their directory,
/// and their cargo answers `cargo-target`: the task takes the answer of cargo, which counts
/// `CARGO_BUILD_TARGET_DIR` and `build.target-dir` too.
#[cfg(unix)]
fn no_std_with(dir: &std::path::Path, flags: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("no-std")
        .args(flags)
        .current_dir(dir)
        .env("PATH", dir)
        .env("CARGO_TARGET_DIR", dir.join("target"))
        .output()
        .unwrap()
}

#[cfg(unix)]
#[test]
fn no_std_builds_the_core_for_each_target_and_profile_against_a_sysroot_without_std() {
    let dir = stand_ins("stand-ins-no-std", 0);
    toolchain(&dir, &xtask::no_std::TARGETS);
    let output = no_std_with(&dir, &[]);
    let no_std = dir.join("cargo-target/no-std");
    let mut expected = vec![METADATA.to_owned(), "rustc --print sysroot".to_owned()];
    for target in xtask::no_std::TARGETS {
        for profile in ["dev", "release"] {
            expected.push(format!(
                "cargo build -p schuss-core --locked --target {target} --profile {profile} \
                 --target-dir {}/build",
                no_std.display()
            ));
        }
    }
    let expected: Vec<&str> = expected.iter().map(String::as_str).collect();
    assert_eq!(calls(&dir), argvs(&expected));
    let flags = std::fs::read_to_string(dir.join("flags.log")).unwrap();
    let sysroot = format!("--sysroot={}/sysroot\u{1f}-Funsafe_code", no_std.display());
    assert_eq!(
        flags.lines().collect::<Vec<_>>()[2..],
        [sysroot.as_str(); 12]
    );
    for target in xtask::no_std::TARGETS {
        let lib = no_std.join("sysroot/lib/rustlib").join(target).join("lib");
        let mut names: Vec<String> = std::fs::read_dir(&lib)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "liballoc-1.rlib",
                "libcompiler_builtins-1.rlib",
                "libcore-1.rlib"
            ]
        );
        let core = std::fs::read_to_string(lib.join("libcore-1.rlib")).unwrap();
        assert_eq!(core, target);
    }
    let passed = xtask::no_std::TARGETS
        .iter()
        .map(|target| format!("PASS {target}\n"))
        .collect::<Vec<_>>()
        .concat();
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("{passed}no-std: 6 passed, 0 failed\n")
    );
    assert_eq!(output.status.code(), Some(0));
}

#[cfg(unix)]
#[test]
fn no_std_fails_each_target_with_the_profiles_whose_build_failed() {
    let dir = stand_ins_with("stand-ins-no-std-failing", 0, &[("cargo", 101)]);
    toolchain(&dir, &xtask::no_std::TARGETS);
    let output = no_std_with(&dir, &["--offline"]);
    let calls = calls(&dir);
    assert_eq!(
        calls[..2],
        argvs(&[&format!("{METADATA} --offline"), "rustc --print sysroot"])
    );
    assert!(
        calls[2..]
            .iter()
            .all(|call| call.last().unwrap() == "--offline")
    );
    let failed = xtask::no_std::TARGETS
        .iter()
        .map(|target| format!("FAIL {target} (dev, release)\n"))
        .collect::<Vec<_>>()
        .concat();
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!(
            "{failed}no-std: 0 passed, 6 failed ({})\n",
            xtask::no_std::TARGETS.join(", ")
        )
    );
    assert_eq!(output.status.code(), Some(6));
}

#[cfg(unix)]
#[test]
fn no_std_fails_a_target_that_is_not_installed_without_building_it() {
    let dir = stand_ins("stand-ins-no-std-absent", 0);
    let installed: Vec<&str> = xtask::no_std::TARGETS
        .into_iter()
        .filter(|target| *target != "aarch64-apple-ios")
        .collect();
    toolchain(&dir, &installed);
    let output = no_std_with(&dir, &[]);
    assert_eq!(calls(&dir).len(), 12);
    assert!(
        !calls(&dir)
            .iter()
            .any(|call| call.contains(&"aarch64-apple-ios".to_owned()))
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains(
            "FAIL aarch64-apple-ios (aarch64-apple-ios is not installed: \
             rustup target add aarch64-apple-ios)\nPASS aarch64-apple-ios-sim\n"
        ),
        "{stdout}"
    );
    assert_eq!(output.status.code(), Some(1));
}

/// The variable that points `fuzz-check`, `fuzz` and the fuzz-check line of `verify` at a tree
/// other than the repository.
#[cfg(unix)]
const FUZZ_ROOT: &str = "XTASK_FUZZ_ROOT";

/// A fuzz workspace of its own, `core/fuzz`, with its lock and the target `one`, its file and a
/// seed.
#[cfg(unix)]
const ONE_WORKSPACE: [&str; 4] = [
    "core/fuzz/Cargo.toml=[package]\nname = \"x\"\n\n[workspace]\n\n[[bin]]\nname = \"one\"\n\
     path = \"fuzz_targets/one.rs\"\n",
    "core/fuzz/Cargo.lock",
    "core/fuzz/fuzz_targets/one.rs",
    "core/fuzz/seeds/one/a",
];

/// A tree for the fuzz tasks of one test, apart from the repository, with `files`: `path`, or
/// `path=content`. Its path as `pwd -P` gives it.
#[cfg(unix)]
fn fuzz_tree(name: &str, files: &[&str]) -> std::path::PathBuf {
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    for file in files {
        let (path, content) = file.split_once('=').unwrap_or((file, ""));
        std::fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
        std::fs::write(root.join(path), content).unwrap();
    }
    std::fs::canonicalize(root).unwrap()
}

/// `xtask` with `args` on the fuzz workspaces of `tree`.
#[cfg(unix)]
fn xtask_on(dir: &std::path::Path, tree: &std::path::Path, args: &[&str]) -> std::process::Output {
    xtask_with_env(dir, args, &[(FUZZ_ROOT, tree.to_str().unwrap())])
}

/// The directories where the stand-ins of `dir` ran.
#[cfg(unix)]
fn cwds(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let cwds = std::fs::read_to_string(dir.join("cwd.log")).unwrap();
    cwds.lines().map(std::path::PathBuf::from).collect()
}

#[cfg(unix)]
#[test]
fn fuzz_check_prints_one_verdict_line_for_every_fuzz_workspace() {
    let tree = fuzz_tree("fuzz-check-tree", &ONE_WORKSPACE);
    let dir = stand_ins("stand-ins-fuzz-check", 0);
    let output = xtask_on(&dir, &tree, &["fuzz-check"]);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "PASS fuzz-check (1 fuzz workspace)\nfuzz-check: 1 passed, 0 failed\n"
    );
    assert_eq!(output.status.code(), Some(0));
    // fmt, clippy, deny and audit, at the root of the tree.
    assert_eq!(cwds(&dir), vec![tree.clone(); 4]);
    let dir = stand_ins("stand-ins-fuzz-check-failing", 1);
    let output = xtask_on(&dir, &tree, &["fuzz-check"]);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "FAIL fuzz-check (core/fuzz: fmt, clippy, deny, audit)\n\
         fuzz-check: 0 passed, 1 failed (fuzz-check)\n"
    );
    assert_eq!(output.status.code(), Some(1));
}

#[cfg(unix)]
#[test]
fn fuzz_prints_one_verdict_line_for_every_fuzz_target() {
    // The stand-in cargo prints `output of cargo`: three targets for `cargo fuzz list`.
    let files = ["core/fuzz/Cargo.toml", "core/fuzz/seeds/output/a"];
    let tree = fuzz_tree(
        "fuzz-tree",
        &[&files[..], &["core/fuzz/seeds/of/a"]].concat(),
    );
    std::fs::create_dir_all(tree.join("core/fuzz/seeds/cargo")).unwrap();
    std::fs::write(tree.join("core/fuzz/seeds/cargo/a"), "").unwrap();
    let dir = stand_ins("stand-ins-fuzz", 0);
    let output = xtask_on(&dir, &tree, &["fuzz", "--seconds", "1"]);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "PASS fuzz (3 fuzz targets, 1 s each)\nfuzz: 1 passed, 0 failed\n"
    );
    assert_eq!(output.status.code(), Some(0));
    // cargo fuzz list, then cargo fuzz run for each target, at the root of the tree.
    assert_eq!(cwds(&dir), vec![tree.clone(); 4]);
    let tree = fuzz_tree("fuzz-tree-seedless", &files);
    let output = xtask_on(&dir, &tree, &["fuzz", "--seconds", "1"]);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "FAIL fuzz (no seeds in core/fuzz/seeds/of; no seeds in core/fuzz/seeds/cargo)\n\
         fuzz: 0 passed, 1 failed (fuzz)\n"
    );
    assert_eq!(output.status.code(), Some(1));
}

/// `cargo xtask bindings` with the stand-ins, `CARGO_TARGET_DIR` set as in [`no_std_with`].
#[cfg(unix)]
fn bindings_with(dir: &std::path::Path, flags: &[&str]) -> std::process::Output {
    let target = dir.join("target");
    let args = [&["bindings"], flags].concat();
    xtask_with_env(
        dir,
        &args,
        &[("CARGO_TARGET_DIR", target.to_str().unwrap())],
    )
}

#[cfg(unix)]
#[test]
fn bindings_generates_each_set_into_the_target_directory_then_compares_it() {
    let dir = stand_ins("stand-ins-bindings", 0);
    // What an earlier run generated goes first: the stand-ins generate nothing.
    let stale = dir.join("cargo-target/bindings/wasm/schuss_wasm.d.ts");
    std::fs::create_dir_all(stale.parent().unwrap()).unwrap();
    std::fs::copy("../wasm/bindings/schuss_wasm.d.ts", &stale).unwrap();
    let output = bindings_with(&dir, &[]);
    let target = dir.join("cargo-target");
    let t = target.display();
    let lines = [
        METADATA.to_owned(),
        "cargo build --locked -p schuss-ffi --lib".to_owned(),
        format!(
            "cargo run --locked -p schuss-ffi --features cli --bin uniffi-bindgen -- \
             {t}/debug/libschuss_ffi.so {t}/bindings/ffi"
        ),
        "cargo build --locked -p schuss-wasm --lib --target wasm32-unknown-unknown".to_owned(),
        format!(
            "wasm-bindgen --target web --out-dir {t}/bindings/wasm \
             {t}/wasm32-unknown-unknown/debug/schuss_wasm.wasm"
        ),
        format!("node wasm/tests/glue.mjs {t}/bindings/wasm"),
    ];
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    assert_eq!(calls(&dir), argvs(&lines));
    assert!(!stale.exists());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "FAIL ffi (ffi/bindings is stale: kotlin/uniffi/schuss/schuss.kt, swift/schuss.swift, \
         swift/schussFFI.h, swift/schussFFI.modulemap)\n\
         FAIL wasm (wasm/bindings is stale: schuss_wasm.d.ts)\n\
         bindings: 0 passed, 2 failed (ffi, wasm)\n"
    );
    assert_eq!(output.status.code(), Some(2));
}

#[cfg(unix)]
#[test]
fn bindings_stops_a_set_at_its_first_failed_command() {
    let dir = stand_ins_with("stand-ins-bindings-failing", 0, &[("cargo", 101)]);
    let output = bindings_with(&dir, &["--offline"]);
    assert_eq!(
        calls(&dir),
        argvs(&[
            &format!("{METADATA} --offline"),
            "cargo build --locked --offline -p schuss-ffi --lib",
            "cargo build --locked --offline -p schuss-wasm --lib --target wasm32-unknown-unknown",
        ])
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "FAIL ffi (cargo build --locked --offline -p schuss-ffi --lib failed)\n\
         FAIL wasm (cargo build --locked --offline -p schuss-wasm --lib --target \
         wasm32-unknown-unknown failed)\n\
         bindings: 0 passed, 2 failed (ffi, wasm)\n"
    );
    assert_eq!(output.status.code(), Some(2));
}

#[cfg(unix)]
#[test]
fn bindings_fails_a_set_whose_directory_it_cannot_empty_without_generating_it() {
    let dir = stand_ins("stand-ins-bindings-stuck", 0);
    // A file where the directory of the set goes: it cannot be emptied as a directory.
    let stuck = dir.join("cargo-target/bindings/ffi");
    std::fs::create_dir_all(stuck.parent().unwrap()).unwrap();
    std::fs::write(&stuck, "not a directory").unwrap();
    let output = bindings_with(&dir, &[]);
    let stdout = String::from_utf8(output.stdout).unwrap();
    let empty = format!("FAIL ffi (could not empty {}: ", stuck.display());
    assert!(stdout.starts_with(&empty), "{stdout}");
    let ffi = "schuss-ffi".to_owned();
    assert!(!calls(&dir).iter().any(|call| call.contains(&ffi)));
    assert_eq!(output.status.code(), Some(2));
}

#[cfg(unix)]
#[test]
fn bindings_and_no_std_fail_everything_without_building_when_cargo_metadata_fails() {
    let failed = format!("{METADATA} failed: no message");
    let dir = stand_ins_with("stand-ins-bindings-metadata", 0, &[("cargo metadata", 101)]);
    let output = bindings_with(&dir, &[]);
    assert_eq!(calls(&dir), argvs(&[METADATA]));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!(
            "FAIL ffi ({failed})\nFAIL wasm ({failed})\nbindings: 0 passed, 2 failed (ffi, wasm)\n"
        )
    );
    assert_eq!(output.status.code(), Some(2));
    let dir = stand_ins_with("stand-ins-no-std-metadata", 0, &[("cargo metadata", 101)]);
    toolchain(&dir, &xtask::no_std::TARGETS);
    let output = no_std_with(&dir, &[]);
    assert_eq!(calls(&dir), argvs(&[METADATA]));
    let lines = xtask::no_std::TARGETS
        .iter()
        .map(|target| format!("FAIL {target} ({failed})\n"))
        .collect::<Vec<_>>()
        .concat();
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!(
            "{lines}no-std: 0 passed, 6 failed ({})\n",
            xtask::no_std::TARGETS.join(", ")
        )
    );
    assert_eq!(output.status.code(), Some(6));
}
