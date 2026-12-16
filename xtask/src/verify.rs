//! `cargo xtask verify`: replays the CI battery, stage by stage.
//!
//! Each stage prints one line, `PASS <name>` or `FAIL <name>` with an optional note in
//! parentheses; a summary line follows. The exit code is the number of failed stages.
//!
//! `--mutants` adds, after the battery, the mutation testing of the diff: cargo-mutants on the
//! `.rs` lines changed since the merge base of `HEAD` and `origin/main`, then Stryker on the
//! gate scripts, as the `gate mutation` workflow runs it.
//!
//! Every stage runs a command line of `rust.yml` or `repo.yml` verbatim. The tests of this
//! module read the workflows (with [`crate::workflow`]) and fail when a stage is missing from
//! them, when a check of a workflow is missing from the stages, or when a workflow holds
//! something that could change a command without the stages seeing it.
//!
//! `--offline` adds, to each command that has one, the flag that keeps it off the network. It
//! needs caches filled by an online run, and it reads the local advisory database, which can be
//! older than the CI's: an offline run is a fallback, not the final check.
//!
//! The commands write their output to stderr; stdout carries only the verdict lines. The battery
//! runs in the Coder workspace (Linux), which has the tools of `.devcontainer`.

use std::io::Write;
use std::path::Path;
use std::process::Command;

/// Options of `verify`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Keep every command off the network when it can be.
    pub offline: bool,
    /// Add the mutation testing of the diff after the battery.
    pub mutants: bool,
}

/// The workflow that runs a stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Workflow {
    /// `.github/workflows/rust.yml`.
    Rust,
    /// `.github/workflows/repo.yml`.
    Repo,
    /// `.github/workflows/gate-mutation.yml`.
    GateMutation,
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
        name: "doc",
        workflow: Workflow::Rust,
        command: &[
            "cargo",
            "doc",
            "--workspace",
            "--no-deps",
            "--all-features",
            "--locked",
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
        command: &[
            "cargo",
            "test",
            "--workspace",
            "--doc",
            "--all-features",
            "--locked",
        ],
        offline: Some((6, "--offline")),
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

/// The stages that `--mutants` adds, after its Rust mutation step, `mutants`.
pub const MUTATION_STAGES: &[Stage] = &[Stage {
    name: "gate-mutation",
    workflow: Workflow::GateMutation,
    command: &["npm", "run", "test:mutation"],
    offline: None,
}];

/// Name of the Rust mutation step of `--mutants`.
const MUTANTS_NAME: &str = "mutants";

/// Where the Rust mutation step writes the diff it gives to cargo-mutants.
pub const MUTANTS_DIFF: &str = "target/mutants.diff";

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
pub fn stage_names(options: Options) -> Vec<&'static str> {
    steps(options).map(Step::name).collect()
}

/// A step of the battery: a stage, the commit check, or the Rust mutation step.
#[derive(Debug, Clone, Copy)]
enum Step {
    Stage(&'static Stage),
    Commits,
    Mutants,
}

impl Step {
    fn name(self) -> &'static str {
        match self {
            Step::Stage(stage) => stage.name,
            Step::Commits => COMMITS_NAME,
            Step::Mutants => MUTANTS_NAME,
        }
    }

    fn run(self, offline: bool) -> Verdict {
        match self {
            Step::Stage(stage) => run_command(Path::new("."), &stage.argv(offline)),
            Step::Commits => run_commits(Path::new(".")),
            Step::Mutants => run_mutants(Path::new("."), offline),
        }
    }
}

/// The steps in the order they run.
fn steps(options: Options) -> impl Iterator<Item = Step> {
    let battery = STAGES.iter().flat_map(|stage| {
        let commits = (stage.name == COMMITS_AFTER).then_some(Step::Commits);
        std::iter::once(Step::Stage(stage)).chain(commits)
    });
    let mutation = std::iter::once(Step::Mutants).chain(MUTATION_STAGES.iter().map(Step::Stage));
    battery.chain(mutation.filter(move |_| options.mutants))
}

/// The cargo-mutants command line of the Rust mutation step.
#[must_use]
pub fn mutants_command(offline: bool) -> Vec<&'static str> {
    let mut argv = vec![
        "cargo",
        "mutants",
        "--in-diff",
        MUTANTS_DIFF,
        "--test-tool",
        "nextest",
    ];
    if offline {
        argv.push("--cargo-arg=--offline");
    }
    argv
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
        steps(options).map(|step| (step.name(), step.run(options.offline))),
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

/// Runs a command line in `dir`, its output streamed live to stderr: stdout is kept for the
/// verdict lines, and a closed stdout cannot kill the command.
#[must_use]
pub fn run_command(dir: &Path, argv: &[&str]) -> Verdict {
    let Some((program, arguments)) = argv.split_first() else {
        return Verdict::Fail(Some("empty command".to_owned()));
    };
    let status = Command::new(program)
        .current_dir(dir)
        .args(arguments)
        .stdout(std::io::stderr())
        .status();
    match status {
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
        Ok(base) => run_command(dir, &commits_command(base.trim(), "HEAD")),
        Err(reason) => Verdict::Fail(Some(reason)),
    }
}

/// Runs cargo-mutants in `dir` on the `.rs` lines changed since the merge base of `HEAD` and
/// `origin/main`. Fails without mutating when a `.rs` file is untracked: `git diff` would leave
/// it out, and its mutants with it.
#[must_use]
pub fn run_mutants(dir: &Path, offline: bool) -> Verdict {
    let base = match git_output(dir, &["merge-base", "HEAD", "origin/main"]) {
        Ok(base) => base,
        Err(reason) => return Verdict::Fail(Some(reason)),
    };
    let untracked = match git_output(
        dir,
        &["ls-files", "--others", "--exclude-standard", "--", "*.rs"],
    ) {
        Ok(untracked) => untracked,
        Err(reason) => return Verdict::Fail(Some(reason)),
    };
    let untracked: Vec<&str> = untracked.lines().filter(|line| !line.is_empty()).collect();
    if !untracked.is_empty() {
        return Verdict::Fail(Some(format!(
            "untracked files left out of the diff: {}; run `git add -N .` first",
            untracked.join(", ")
        )));
    }
    if let Err(error) = std::fs::create_dir_all(dir.join("target")) {
        return Verdict::Fail(Some(format!("could not create target: {error}")));
    }
    let output = format!("--output={MUTANTS_DIFF}");
    if let Err(reason) = git_output(dir, &["diff", &output, base.trim(), "--", "*.rs"]) {
        return Verdict::Fail(Some(reason));
    }
    run_command(dir, &mutants_command(offline))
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        COMMITS, MUTATION_STAGES, Options, STAGES, Verdict, Workflow, commits_command, drive,
        git_output, mutants_command, run_command, run_commits, stage_names, verdict_line,
    };
    use crate::workflow::{Step, env_names, steps};

    const RUST_YML: &str = include_str!("../../.github/workflows/rust.yml");
    const REPO_YML: &str = include_str!("../../.github/workflows/repo.yml");
    const GATE_MUTATION_YML: &str = include_str!("../../.github/workflows/gate-mutation.yml");

    /// The workflows that `verify` replays, by file name.
    const REPLAYED: [(&str, &str); 3] = [
        ("gate-mutation.yml", GATE_MUTATION_YML),
        ("repo.yml", REPO_YML),
        ("rust.yml", RUST_YML),
    ];

    /// The workflows that `verify` does not replay, and why.
    const NOT_REPLAYED: [(&str, &str); 1] =
        [("ci-gate.yml", "it waits for the checks of a PR on GitHub")];

    /// The multi-line runs, by workflow and step name: each one installs a tool.
    const INSTALL_BLOCKS: [(&str, &str); 1] = [("repo.yml", "Install actionlint and shellcheck")];

    /// The actions a workflow may use: each one only sets up a tool or a cache.
    const SETUP_ACTIONS: [&str; 4] = [
        "actions/checkout@",
        "actions/setup-node@",
        "taiki-e/install-action@",
        "Swatinem/rust-cache@",
    ];

    /// The environment the workflows may set, and why none of it changes a verdict: tool pins
    /// (checked by `ci_pins`), the commit range, the colour of cargo's output, and CI builds
    /// from scratch (`CARGO_INCREMENTAL`).
    const ALLOWED_ENV: [&str; 10] = [
        "CARGO_TERM_COLOR",
        "CARGO_INCREMENTAL",
        "CARGO_NEXTEST",
        "CARGO_SUPPLY_CHAIN",
        "ACTIONLINT_VERSION",
        "ACTIONLINT_SHA256",
        "SHELLCHECK_VERSION",
        "SHELLCHECK_SHA256",
        "BASE_SHA",
        "HEAD_SHA",
    ];

    /// The only condition a step may have: the commit check needs the range of a PR, and
    /// `verify` always has one.
    const ALLOWED_IF: &str = "github.event_name == 'pull_request'";

    fn workflow_text(workflow: Workflow) -> &'static str {
        match workflow {
            Workflow::Rust => RUST_YML,
            Workflow::Repo => REPO_YML,
            Workflow::GateMutation => GATE_MUTATION_YML,
        }
    }

    fn every_stage() -> impl Iterator<Item = &'static super::Stage> {
        STAGES.iter().chain(MUTATION_STAGES)
    }

    fn commands(workflow: &str) -> Vec<&str> {
        steps(workflow).iter().filter_map(|step| step.run).collect()
    }

    fn drive_to_string(results: Vec<(&'static str, Verdict)>) -> (String, u8) {
        let mut out = Vec::new();
        let code = drive(results, &mut out);
        (String::from_utf8(out).unwrap(), code)
    }

    #[test]
    fn mutants_adds_the_mutation_of_the_diff_after_the_battery() {
        let battery = stage_names(Options::default());
        let with_mutants = stage_names(Options {
            mutants: true,
            ..Options::default()
        });
        assert_eq!(with_mutants[..battery.len()], battery[..]);
        assert_eq!(with_mutants[battery.len()..], ["mutants", "gate-mutation"]);
    }

    #[test]
    fn mutants_command_adds_the_offline_flag_to_every_cargo_call() {
        assert_eq!(
            mutants_command(false).join(" "),
            "cargo mutants --in-diff target/mutants.diff --test-tool nextest"
        );
        assert_eq!(
            mutants_command(true).join(" "),
            "cargo mutants --in-diff target/mutants.diff --test-tool nextest --cargo-arg=--offline"
        );
    }

    #[test]
    fn the_battery_runs_the_ci_stages_in_order() {
        assert_eq!(
            stage_names(Options::default()),
            [
                "fmt",
                "clippy",
                "doc",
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
        for stage in every_stage() {
            let command = stage.argv(false).join(" ");
            let lines = commands(workflow_text(stage.workflow));
            assert!(
                lines.contains(&command.as_str()),
                "stage {} runs `{command}`, which {:?} does not run: {lines:?}",
                stage.name,
                stage.workflow
            );
        }
        assert!(commands(REPO_YML).contains(&COMMITS.join(" ").as_str()));
    }

    #[test]
    fn every_check_of_the_workflows_is_a_stage() {
        let mut replayed: Vec<String> = every_stage()
            .map(|stage| stage.argv(false).join(" "))
            .collect();
        replayed.push(COMMITS.join(" "));
        for (name, text) in REPLAYED {
            for line in commands(text) {
                assert!(
                    replayed.iter().any(|command| command == line),
                    "{name} runs `{line}`, which no stage of `cargo xtask verify` replays"
                );
            }
        }
    }

    #[test]
    fn the_workflows_hide_no_command_from_the_stages() {
        for (name, text) in REPLAYED {
            for step in steps(text) {
                check_step(name, &step);
            }
            for env in env_names(text) {
                assert!(ALLOWED_ENV.contains(&env), "{name} sets {env}");
            }
            // Every `run:` and `uses:` key belongs to a step the reader saw.
            let keys = text
                .lines()
                .map(|line| line.trim_start().trim_start_matches('-').trim_start())
                .filter(|line| line.starts_with("run:") || line.starts_with("uses:"))
                .count();
            let read = steps(text)
                .iter()
                .filter(|step| step.run.is_some() || step.block || step.uses.is_some())
                .count();
            assert_eq!(keys, read, "{name} has a run or uses the reader missed");
            for line in text.lines().map(str::trim) {
                for key in [
                    "defaults:",
                    "working-directory:",
                    "shell:",
                    "continue-on-error:",
                    "container:",
                    "services:",
                ] {
                    assert!(!line.starts_with(key), "{name}: {line}");
                }
            }
        }
    }

    fn check_step(workflow: &str, step: &Step<'_>) {
        if step.block {
            assert!(
                step.name
                    .is_some_and(|name| INSTALL_BLOCKS.contains(&(workflow, name))),
                "{workflow}: a multi-line run that is not a known install: {step:?}"
            );
        }
        if let Some(uses) = step.uses {
            assert!(
                SETUP_ACTIONS.iter().any(|action| uses.starts_with(action)),
                "{workflow} uses {uses}"
            );
        }
        for (key, value) in &step.other {
            match *key {
                "with" => assert!(step.uses.is_some(), "{workflow}: {step:?}"),
                "env" => {}
                "if" => assert_eq!(*value, ALLOWED_IF, "{workflow}: {step:?}"),
                other => panic!("{workflow}: a step has the key {other}: {step:?}"),
            }
        }
    }

    #[test]
    fn every_workflow_is_replayed_or_excluded_with_a_reason() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../.github/workflows");
        let mut found: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        found.sort();
        let mut known: Vec<&str> = REPLAYED
            .iter()
            .chain(&NOT_REPLAYED)
            .map(|(name, _)| *name)
            .collect();
        known.sort_unstable();
        assert_eq!(found, known);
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
                    "doc",
                    "cargo doc --workspace --no-deps --all-features --locked --offline".to_owned()
                ),
                (
                    "tests",
                    "cargo nextest run --workspace --all-features --locked --offline --no-fail-fast".to_owned()
                ),
                (
                    "doctests",
                    "cargo test --workspace --doc --all-features --locked --offline".to_owned()
                ),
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
        for stage in every_stage() {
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
        assert_eq!(
            run_command(Path::new("."), &["cargo", "version"]),
            Verdict::Pass(None)
        );
        assert_eq!(
            run_command(
                Path::new("."),
                &["cargo", "definitely-not-a-subcommand-xyzzy"]
            ),
            Verdict::Fail(None)
        );
        match run_command(Path::new("."), &["definitely-not-a-program-xyzzy"]) {
            Verdict::Fail(Some(note)) => {
                assert!(
                    note.starts_with("could not start definitely-not-a-program-xyzzy: "),
                    "{note}"
                );
            }
            other => panic!("expected a failure with a note, got {other:?}"),
        }
        assert_eq!(
            run_command(Path::new("."), &[]),
            Verdict::Fail(Some("empty command".to_owned()))
        );
    }

    #[test]
    fn run_command_runs_in_the_given_directory() {
        let argv = ["cargo", "locate-project", "--workspace"];
        assert_eq!(run_command(Path::new("."), &argv), Verdict::Pass(None));
        assert_eq!(
            run_command(&std::env::temp_dir(), &argv),
            Verdict::Fail(None)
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
        assert!(
            error.len() > "git definitely-not-a-git-command-xyzzy failed: ".len(),
            "{error}"
        );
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
