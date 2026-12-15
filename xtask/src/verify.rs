//! `cargo xtask verify`: replays the CI battery, stage by stage.
//!
//! Each stage prints one line, `PASS <name>` or `FAIL <name>` with an optional note in
//! parentheses; a summary line follows. The exit code is the number of failed stages.
//!
//! Every stage runs a command line of `rust.yml` or `repo.yml` verbatim. The tests of this
//! module read both workflows and fail when a stage is missing from them, or when a check of a
//! workflow is missing from the stages. `--offline` adds, to each command that has one, the flag
//! that keeps it off the network.
//!
//! The battery runs in the Coder workspace (Linux), which has the tools of `.devcontainer`.

use std::io::Write;
use std::path::Path;
use std::process::Command;

/// Options of `verify`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Keep every command off the network when it can be.
    pub offline: bool,
}

/// The workflow that runs a stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Workflow {
    /// `.github/workflows/rust.yml`.
    Rust,
    /// `.github/workflows/repo.yml`.
    Repo,
}

/// A stage of the battery: one command line of a workflow.
#[derive(Debug, Clone, Copy)]
pub struct Stage {
    /// Name on the verdict line.
    pub name: &'static str,
    /// The workflow that runs the same command line.
    pub workflow: Workflow,
    /// Program and arguments, as the workflow writes them.
    pub command: &'static [&'static str],
    /// The flag that keeps the command off the network, and its position in `command`.
    pub offline: Option<(usize, &'static str)>,
}

/// The commit check of `repo.yml`, with the placeholders that stand for the commit range.
pub const COMMITS: &[&str] = &[
    "npx",
    "--no",
    "--",
    "commitlint",
    "--from",
    BASE_SHA,
    "--to",
    HEAD_SHA,
    "--verbose",
];
const BASE_SHA: &str = "\"$BASE_SHA\"";
const HEAD_SHA: &str = "\"$HEAD_SHA\"";

/// The stages, in the order they run. `commits` runs [`COMMITS`] between `npm` and `repo-tests`.
pub const STAGES: &[Stage] = &[
    Stage {
        name: "fmt",
        workflow: Workflow::Rust,
        command: &["cargo", "fmt", "--all", "--check"],
        offline: None,
    },
    Stage {
        name: "clippy",
        workflow: Workflow::Rust,
        command: &[
            "cargo",
            "clippy",
            "--workspace",
            "--all-targets",
            "--all-features",
            "--locked",
            "--",
            "-D",
            "warnings",
        ],
        offline: Some((6, "--offline")),
    },
    Stage {
        name: "tests",
        workflow: Workflow::Rust,
        command: &[
            "cargo",
            "nextest",
            "run",
            "--workspace",
            "--all-features",
            "--locked",
            "--no-fail-fast",
        ],
        offline: Some((6, "--offline")),
    },
    Stage {
        name: "doctests",
        workflow: Workflow::Rust,
        command: &["cargo", "test", "--workspace", "--doc", "--locked"],
        offline: Some((5, "--offline")),
    },
    Stage {
        name: "deny",
        workflow: Workflow::Rust,
        command: &["cargo", "deny", "--locked", "check"],
        offline: Some((2, "--offline")),
    },
    Stage {
        name: "audit",
        workflow: Workflow::Rust,
        command: &["cargo", "audit"],
        offline: Some((2, "--no-fetch")),
    },
    Stage {
        name: "npm",
        workflow: Workflow::Repo,
        command: &["npm", "ci", "--ignore-scripts"],
        offline: Some((3, "--offline")),
    },
    Stage {
        name: "repo-tests",
        workflow: Workflow::Repo,
        command: &["npm", "run", "test:repo"],
        offline: None,
    },
    Stage {
        name: "actionlint",
        workflow: Workflow::Repo,
        command: &["actionlint"],
        offline: None,
    },
];

/// Name of the commit check, which runs right after the stage named [`COMMITS_AFTER`].
const COMMITS_NAME: &str = "commits";
const COMMITS_AFTER: &str = "npm";

/// Outcome of a stage.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The stage passed, with an optional note.
    Pass(Option<String>),
    /// The stage failed, with an optional note.
    Fail(Option<String>),
}

impl Stage {
    /// The command line to run, with the offline flag when asked for and available.
    #[must_use]
    pub fn argv(&self, offline: bool) -> Vec<&'static str> {
        let mut argv = self.command.to_vec();
        if let (true, Some((position, flag))) = (offline, self.offline) {
            argv.insert(position, flag);
        }
        argv
    }
}

/// The stage names, in the order they run.
#[must_use]
pub fn stage_names() -> Vec<&'static str> {
    steps().map(Step::name).collect()
}

/// A step of the battery: a stage, or the commit check.
#[derive(Debug, Clone, Copy)]
enum Step {
    Stage(&'static Stage),
    Commits,
}

impl Step {
    fn name(self) -> &'static str {
        match self {
            Step::Stage(stage) => stage.name,
            Step::Commits => COMMITS_NAME,
        }
    }

    fn run(self, offline: bool) -> Verdict {
        match self {
            Step::Stage(stage) => run_command(&stage.argv(offline)),
            Step::Commits => run_commits(Path::new(".")),
        }
    }
}

/// The steps in the order they run.
fn steps() -> impl Iterator<Item = Step> {
    STAGES.iter().flat_map(|stage| {
        let commits = (stage.name == COMMITS_AFTER).then_some(Step::Commits);
        std::iter::once(Step::Stage(stage)).chain(commits)
    })
}

/// [`COMMITS`] with the commit range filled in.
#[must_use]
pub fn commits_command<'a>(base: &'a str, head: &'a str) -> Vec<&'a str> {
    COMMITS
        .iter()
        .map(|arg| match *arg {
            BASE_SHA => base,
            HEAD_SHA => head,
            other => other,
        })
        .collect()
}

/// Runs the whole battery, printing to stdout, and returns the number of failed stages.
#[must_use]
pub fn run(options: Options) -> u8 {
    drive(
        steps().map(|step| (step.name(), step.run(options.offline))),
        &mut std::io::stdout(),
    )
}

/// Prints one verdict line per result as each comes, then the summary line. Returns the number
/// of failed stages, at most 255.
pub fn drive(
    results: impl IntoIterator<Item = (&'static str, Verdict)>,
    out: &mut impl Write,
) -> u8 {
    let mut passed = 0_usize;
    let mut failed = Vec::new();
    for (name, verdict) in results {
        // A broken stdout must not stop the battery: the exit code still tells the result.
        let _ = writeln!(out, "{}", verdict_line(name, &verdict));
        match verdict {
            Verdict::Pass(_) => passed += 1,
            Verdict::Fail(_) => failed.push(name),
        }
    }
    let _ = if failed.is_empty() {
        writeln!(out, "verify: {passed} passed, 0 failed")
    } else {
        writeln!(
            out,
            "verify: {passed} passed, {} failed ({})",
            failed.len(),
            failed.join(", ")
        )
    };
    u8::try_from(failed.len()).unwrap_or(u8::MAX)
}

/// The verdict line of a stage.
#[must_use]
pub fn verdict_line(name: &str, verdict: &Verdict) -> String {
    let (label, note) = match verdict {
        Verdict::Pass(note) => ("PASS", note),
        Verdict::Fail(note) => ("FAIL", note),
    };
    match note {
        Some(note) => format!("{label} {name} ({note})"),
        None => format!("{label} {name}"),
    }
}

/// Runs a command line in the current directory, with its output streamed live.
#[must_use]
pub fn run_command(argv: &[&str]) -> Verdict {
    let Some((program, arguments)) = argv.split_first() else {
        return Verdict::Fail(Some("empty command".to_owned()));
    };
    match Command::new(program).args(arguments).status() {
        Ok(status) if status.success() => Verdict::Pass(None),
        Ok(_) => Verdict::Fail(None),
        Err(error) => Verdict::Fail(Some(format!("could not start {program}: {error}"))),
    }
}

/// Runs the commit check of the repository in `dir`, on the commits since the merge base of
/// `HEAD` and `origin/main`.
#[must_use]
pub fn run_commits(dir: &Path) -> Verdict {
    match git_output(dir, &["merge-base", "HEAD", "origin/main"]) {
        Ok(base) => run_command(&commits_command(base.trim(), "HEAD")),
        Err(reason) => Verdict::Fail(Some(reason)),
    }
}

/// Runs `git` with `args` in `dir` and returns its stdout, or a one-line reason.
///
/// # Errors
///
/// When git cannot start or exits with a failure; the reason carries its first stderr line.
pub fn git_output(dir: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .map_err(|error| format!("could not start git: {error}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let first = stderr
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("no message");
    Err(format!("git {} failed: {first}", args.join(" ")))
}

/// The single-line `run:` commands of a workflow, in order. Multi-line blocks (`run: |`) are
/// tool installs, not checks, and are left out.
#[must_use]
pub fn run_lines(workflow: &str) -> Vec<&str> {
    workflow
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            line.strip_prefix("- ").unwrap_or(line).strip_prefix("run:")
        })
        .map(str::trim)
        .filter(|command| !command.is_empty() && !command.starts_with(['|', '>']))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        COMMITS, STAGES, Verdict, Workflow, commits_command, drive, git_output, run_command,
        run_commits, run_lines, stage_names, verdict_line,
    };

    const RUST_YML: &str = include_str!("../../.github/workflows/rust.yml");
    const REPO_YML: &str = include_str!("../../.github/workflows/repo.yml");

    fn workflow_text(workflow: Workflow) -> &'static str {
        match workflow {
            Workflow::Rust => RUST_YML,
            Workflow::Repo => REPO_YML,
        }
    }

    fn drive_to_string(results: Vec<(&'static str, Verdict)>) -> (String, u8) {
        let mut out = Vec::new();
        let code = drive(results, &mut out);
        (String::from_utf8(out).unwrap(), code)
    }

    #[test]
    fn the_battery_runs_the_ci_stages_in_order() {
        assert_eq!(
            stage_names(),
            [
                "fmt",
                "clippy",
                "tests",
                "doctests",
                "deny",
                "audit",
                "npm",
                "commits",
                "repo-tests",
                "actionlint"
            ]
        );
    }

    #[test]
    fn every_stage_runs_a_command_line_of_its_workflow() {
        for stage in STAGES {
            let command = stage.argv(false).join(" ");
            let lines = run_lines(workflow_text(stage.workflow));
            assert!(
                lines.contains(&command.as_str()),
                "stage {} runs `{command}`, which {:?} does not run: {lines:?}",
                stage.name,
                stage.workflow
            );
        }
        assert!(run_lines(REPO_YML).contains(&COMMITS.join(" ").as_str()));
    }

    #[test]
    fn every_check_of_the_workflows_is_a_stage() {
        let mut replayed: Vec<String> = STAGES
            .iter()
            .map(|stage| stage.argv(false).join(" "))
            .collect();
        replayed.push(COMMITS.join(" "));
        for line in run_lines(RUST_YML).into_iter().chain(run_lines(REPO_YML)) {
            assert!(
                replayed.iter().any(|command| command == line),
                "the CI runs `{line}`, which no stage of `cargo xtask verify` replays"
            );
        }
    }

    #[test]
    fn offline_puts_each_flag_where_its_tool_reads_it() {
        let offline: Vec<(&str, String)> = STAGES
            .iter()
            .map(|stage| (stage.name, stage.argv(true).join(" ")))
            .collect();
        assert_eq!(
            offline,
            [
                ("fmt", "cargo fmt --all --check".to_owned()),
                (
                    "clippy",
                    "cargo clippy --workspace --all-targets --all-features --locked --offline -- -D warnings"
                        .to_owned()
                ),
                (
                    "tests",
                    "cargo nextest run --workspace --all-features --locked --offline --no-fail-fast".to_owned()
                ),
                ("doctests", "cargo test --workspace --doc --locked --offline".to_owned()),
                ("deny", "cargo deny --offline --locked check".to_owned()),
                ("audit", "cargo audit --no-fetch".to_owned()),
                ("npm", "npm ci --ignore-scripts --offline".to_owned()),
                ("repo-tests", "npm run test:repo".to_owned()),
                ("actionlint", "actionlint".to_owned()),
            ]
        );
    }

    #[test]
    fn online_runs_the_workflow_command_unchanged() {
        for stage in STAGES {
            assert_eq!(stage.argv(false), stage.command, "{}", stage.name);
        }
    }

    #[test]
    fn commits_command_fills_in_the_range() {
        assert_eq!(
            commits_command("abc123", "HEAD"),
            [
                "npx",
                "--no",
                "--",
                "commitlint",
                "--from",
                "abc123",
                "--to",
                "HEAD",
                "--verbose"
            ]
        );
    }

    #[test]
    fn run_lines_keeps_single_line_runs_only() {
        let workflow = "steps:\n  - run: cargo fmt --all --check\n  - name: Install\n    run: |\n      \
                        curl x\n  - name: Lint\n    run: actionlint   \n  - uses: a/b@c\n    with:\n      \
                        rerun: no\n";
        assert_eq!(
            run_lines(workflow),
            ["cargo fmt --all --check", "actionlint"]
        );
        assert_eq!(run_lines("run: >\n  folded\n"), Vec::<&str>::new());
    }

    #[test]
    fn drive_prints_one_line_per_stage_and_the_failures() {
        let (output, code) = drive_to_string(vec![
            ("fmt", Verdict::Pass(None)),
            ("tests", Verdict::Fail(None)),
            (
                "npm",
                Verdict::Fail(Some("could not start npm: not found".to_owned())),
            ),
        ]);
        assert_eq!(
            output,
            "PASS fmt\nFAIL tests\nFAIL npm (could not start npm: not found)\n\
             verify: 1 passed, 2 failed (tests, npm)\n"
        );
        assert_eq!(code, 2);
    }

    #[test]
    fn drive_returns_0_when_every_stage_passes() {
        let (output, code) = drive_to_string(vec![
            ("fmt", Verdict::Pass(None)),
            ("deny", Verdict::Pass(None)),
        ]);
        assert_eq!(output, "PASS fmt\nPASS deny\nverify: 2 passed, 0 failed\n");
        assert_eq!(code, 0);
    }

    #[test]
    fn drive_caps_the_exit_code_at_255() {
        let results = (0..300).map(|_| ("x", Verdict::Fail(None))).collect();
        let (_, code) = drive_to_string(results);
        assert_eq!(code, 255);
        let results = (0..255).map(|_| ("x", Verdict::Fail(None))).collect();
        let (_, code) = drive_to_string(results);
        assert_eq!(code, 255);
    }

    #[test]
    fn verdict_line_renders_every_shape() {
        assert_eq!(verdict_line("fmt", &Verdict::Pass(None)), "PASS fmt");
        assert_eq!(
            verdict_line("fmt", &Verdict::Pass(Some("n".to_owned()))),
            "PASS fmt (n)"
        );
        assert_eq!(verdict_line("fmt", &Verdict::Fail(None)), "FAIL fmt");
        assert_eq!(
            verdict_line("fmt", &Verdict::Fail(Some("why".to_owned()))),
            "FAIL fmt (why)"
        );
    }

    #[test]
    fn run_command_passes_on_success_and_fails_otherwise() {
        assert_eq!(run_command(&["cargo", "version"]), Verdict::Pass(None));
        assert_eq!(
            run_command(&["cargo", "definitely-not-a-subcommand-xyzzy"]),
            Verdict::Fail(None)
        );
        match run_command(&["definitely-not-a-program-xyzzy"]) {
            Verdict::Fail(Some(note)) => {
                assert!(
                    note.starts_with("could not start definitely-not-a-program-xyzzy: "),
                    "{note}"
                );
            }
            other => panic!("expected a failure with a note, got {other:?}"),
        }
        assert_eq!(
            run_command(&[]),
            Verdict::Fail(Some("empty command".to_owned()))
        );
    }

    #[test]
    fn git_output_returns_stdout_or_the_first_error_line() {
        let version = git_output(Path::new("."), &["--version"]).unwrap();
        assert!(version.starts_with("git version "), "{version}");
        let error =
            git_output(Path::new("."), &["definitely-not-a-git-command-xyzzy"]).unwrap_err();
        assert!(
            error.starts_with("git definitely-not-a-git-command-xyzzy failed: "),
            "{error}"
        );
        assert!(error.contains("is not a git command"), "{error}");
    }

    #[test]
    fn run_commits_fails_with_the_git_reason_outside_a_repository() {
        let dir = std::env::temp_dir().join(format!("xtask-commits-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let verdict = run_commits(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        match verdict {
            Verdict::Fail(Some(note)) => assert!(
                note.starts_with("git merge-base HEAD origin/main failed: "),
                "{note}"
            ),
            other => panic!("expected a failure with the git reason, got {other:?}"),
        }
    }
}
