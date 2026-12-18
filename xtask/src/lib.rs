//! Tooling of the Schuss workspace, run as `cargo xtask <task>`.
//!
//! - `cargo xtask verify [--offline] [--mutants]`: replays the CI battery (see [`verify`]).
//! - `cargo xtask mutants [--offline]`: the Rust mutation step of `verify --mutants` alone, the
//!   command line of the CI job that mutates the diff.
//! - `cargo xtask no-std [--offline]`: builds the core without `std` for each target and profile
//!   (see [`no_std`]).
//! - `cargo xtask fuzz-check [--offline]`: checks each fuzz workspace on the stable toolchain;
//!   `cargo xtask fuzz --seconds <n>`: runs each fuzz target on the nightly (see [`fuzz`]).
//! - `cargo xtask bindings [--offline]`: generates the bindings of the ffi lane and compares them
//!   with the committed ones (see [`bindings`]).
//! - `cargo xtask pitest [--offline]`: Pitest on the changed lines of the pure Kotlin of android/,
//!   the command line of the CI job that mutates them (see [`pitest`]).
//!
//! Exit codes: the number of failed stages, [`USAGE_EXIT`] for a usage error.

pub mod bindings;
pub mod fuzz;
pub mod no_std;
pub mod path_filter;
pub mod pitest;
pub mod purity;
pub mod verify;
pub mod workflow;

/// Exit code of a usage error, above any realistic number of failed stages.
pub const USAGE_EXIT: u8 = 64;

/// The usage line printed after a usage error.
pub const USAGE: &str = "usage: cargo xtask verify [--offline] [--mutants]\n       \
                          cargo xtask mutants [--offline]\n       \
                          cargo xtask no-std [--offline]\n       \
                          cargo xtask fuzz-check [--offline]\n       \
                          cargo xtask fuzz --seconds <n>\n       \
                          cargo xtask bindings [--offline]\n       \
                          cargo xtask pitest [--offline]";

/// A task of the command line.
#[derive(Debug, PartialEq, Eq)]
pub enum Task {
    /// `verify`, with its options.
    Verify(verify::Options),
    /// `mutants`, the Rust mutation step alone.
    Mutants {
        /// Keep cargo off the network.
        offline: bool,
    },
    /// `no-std`, the builds of the core without `std`.
    NoStd {
        /// Keep cargo off the network.
        offline: bool,
    },
    /// `fuzz-check`, the checks of the fuzz workspaces on the stable toolchain.
    FuzzCheck {
        /// Keep cargo and its tools off the network.
        offline: bool,
    },
    /// `fuzz`, each fuzz target in turn, on the nightly toolchain.
    Fuzz {
        /// How long each target runs.
        seconds: u32,
    },
    /// `bindings`, the bindings of the ffi lane against the committed ones.
    Bindings {
        /// Keep cargo off the network.
        offline: bool,
    },
    /// `pitest`, the mutation of the changed lines of the pure Kotlin of android/.
    Pitest {
        /// Keep Gradle off the network.
        offline: bool,
    },
}

/// Parses the arguments that follow the program name.
///
/// # Errors
///
/// A one-line message when the task or a flag is missing or unknown.
pub fn parse(args: &[String]) -> Result<Task, String> {
    let Some((task, flags)) = args.split_first() else {
        return Err("missing task".to_owned());
    };
    if task == "fuzz" {
        return match flags {
            [flag, seconds] if flag == "--seconds" => match seconds.parse() {
                Ok(seconds) if seconds > 0 => Ok(Task::Fuzz { seconds }),
                _ => Err(format!("--seconds takes a number above 0: {seconds}")),
            },
            _ => Err("fuzz takes --seconds <n>".to_owned()),
        };
    }
    let mut options = verify::Options::default();
    for flag in flags {
        match (task.as_str(), flag.as_str()) {
            (
                "verify" | "mutants" | "no-std" | "fuzz-check" | "bindings" | "pitest",
                "--offline",
            ) => {
                options.offline = true;
            }
            ("verify", "--mutants") => options.mutants = true,
            ("verify" | "mutants" | "no-std" | "fuzz-check" | "bindings" | "pitest", other) => {
                return Err(format!("unknown flag for {task}: {other}"));
            }
            _ => return Err(format!("unknown task: {task}")),
        }
    }
    match task.as_str() {
        "verify" => Ok(Task::Verify(options)),
        "mutants" => Ok(Task::Mutants {
            offline: options.offline,
        }),
        "no-std" => Ok(Task::NoStd {
            offline: options.offline,
        }),
        "fuzz-check" => Ok(Task::FuzzCheck {
            offline: options.offline,
        }),
        "bindings" => Ok(Task::Bindings {
            offline: options.offline,
        }),
        "pitest" => Ok(Task::Pitest {
            offline: options.offline,
        }),
        _ => Err(format!("unknown task: {task}")),
    }
}

/// Runs the command line and returns the exit code; a usage error goes to stderr.
#[must_use]
pub fn run(args: &[String]) -> u8 {
    match parse(args) {
        Ok(Task::Verify(options)) => verify::run(options),
        Ok(Task::Mutants { offline }) => verify::run_mutation(offline),
        Ok(Task::NoStd { offline }) => no_std::run(offline),
        Ok(Task::FuzzCheck { offline }) => fuzz::run_check(offline),
        Ok(Task::Fuzz { seconds }) => fuzz::run_fuzz(seconds),
        Ok(Task::Bindings { offline }) => bindings::run(offline),
        Ok(Task::Pitest { offline }) => pitest::run(offline),
        Err(message) => {
            eprintln!("xtask: {message}\n{USAGE}");
            USAGE_EXIT
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Task, parse,
        verify::{MUTANTS_CI, Options, STAGES},
    };

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| (*arg).to_owned()).collect()
    }

    #[test]
    fn verify_runs_online_and_without_mutants_unless_asked() {
        let options = |offline, mutants| Ok(Task::Verify(Options { offline, mutants }));
        assert_eq!(parse(&args(&["verify"])), options(false, false));
        assert_eq!(parse(&args(&["verify", "--offline"])), options(true, false));
        assert_eq!(parse(&args(&["verify", "--mutants"])), options(false, true));
        assert_eq!(
            parse(&args(&["verify", "--mutants", "--offline"])),
            options(true, true)
        );
    }

    #[test]
    fn mutants_runs_the_mutation_of_the_diff_alone() {
        assert_eq!(
            parse(&args(&["mutants"])),
            Ok(Task::Mutants { offline: false })
        );
        assert_eq!(
            parse(&args(&["mutants", "--offline"])),
            Ok(Task::Mutants { offline: true })
        );
        assert_eq!(
            parse(&args(&["mutants", "--mutants"])),
            Err("unknown flag for mutants: --mutants".to_owned())
        );
    }

    #[test]
    fn the_ci_command_of_the_mutation_is_the_mutants_task_online() {
        let (cargo_xtask, task) = MUTANTS_CI.split_at(2);
        assert_eq!(cargo_xtask, ["cargo", "xtask"], "{MUTANTS_CI:?}");
        assert_eq!(
            parse(&args(task)),
            Ok(Task::Mutants { offline: false }),
            "{MUTANTS_CI:?}"
        );
    }

    #[test]
    fn no_std_builds_the_core_alone() {
        assert_eq!(
            parse(&args(&["no-std"])),
            Ok(Task::NoStd { offline: false })
        );
        assert_eq!(
            parse(&args(&["no-std", "--offline"])),
            Ok(Task::NoStd { offline: true })
        );
        assert_eq!(
            parse(&args(&["no-std", "--mutants"])),
            Err("unknown flag for no-std: --mutants".to_owned())
        );
    }

    #[test]
    fn the_no_std_stage_is_the_no_std_task_online() {
        let stage = STAGES.iter().find(|stage| stage.name == "no-std").unwrap();
        let (cargo_xtask, task) = stage.command.split_at(2);
        assert_eq!(cargo_xtask, ["cargo", "xtask"], "{:?}", stage.command);
        assert_eq!(parse(&args(task)), Ok(Task::NoStd { offline: false }));
    }

    #[test]
    fn fuzz_check_checks_the_fuzz_workspaces_alone() {
        let fuzz_check = |offline| Ok(Task::FuzzCheck { offline });
        assert_eq!(parse(&args(&["fuzz-check"])), fuzz_check(false));
        assert_eq!(parse(&args(&["fuzz-check", "--offline"])), fuzz_check(true));
        assert_eq!(
            parse(&args(&["fuzz-check", "--mutants"])),
            Err("unknown flag for fuzz-check: --mutants".to_owned())
        );
        let stage = STAGES
            .iter()
            .find(|stage| stage.name == "fuzz-check")
            .unwrap();
        let (cargo_xtask, task) = stage.command.split_at(2);
        assert_eq!(cargo_xtask, ["cargo", "xtask"], "{:?}", stage.command);
        assert_eq!(parse(&args(task)), fuzz_check(false));
    }

    #[test]
    fn bindings_compares_the_bindings_alone_and_is_the_stage_of_verify() {
        let bindings = |offline| Ok(Task::Bindings { offline });
        assert_eq!(parse(&args(&["bindings"])), bindings(false));
        assert_eq!(parse(&args(&["bindings", "--offline"])), bindings(true));
        assert_eq!(
            parse(&args(&["bindings", "--mutants"])),
            Err("unknown flag for bindings: --mutants".to_owned())
        );
        let stage = STAGES
            .iter()
            .find(|stage| stage.name == "bindings")
            .unwrap();
        let (cargo_xtask, task) = stage.command.split_at(2);
        assert_eq!(cargo_xtask, ["cargo", "xtask"], "{:?}", stage.command);
        assert_eq!(parse(&args(task)), bindings(false));
    }

    #[test]
    fn pitest_mutates_the_changed_kotlin_alone_and_is_the_ci_command() {
        let pitest = |offline| Ok(Task::Pitest { offline });
        assert_eq!(parse(&args(&["pitest"])), pitest(false));
        assert_eq!(parse(&args(&["pitest", "--offline"])), pitest(true));
        assert_eq!(
            parse(&args(&["pitest", "--mutants"])),
            Err("unknown flag for pitest: --mutants".to_owned())
        );
        let (cargo_xtask, task) = crate::pitest::CI.split_at(2);
        assert_eq!(cargo_xtask, ["cargo", "xtask"], "{:?}", crate::pitest::CI);
        assert_eq!(parse(&args(task)), pitest(false));
    }

    #[test]
    fn fuzz_runs_each_target_for_a_number_of_seconds_above_0() {
        let fuzz = |seconds| Ok(Task::Fuzz { seconds });
        assert_eq!(parse(&args(&["fuzz", "--seconds", "45"])), fuzz(45));
        assert_eq!(parse(&args(&["fuzz", "--seconds", "1"])), fuzz(1));
        let usage = "fuzz takes --seconds <n>";
        let cases: [(&[&str], &str); 7] = [
            (&["--seconds", "0"], "--seconds takes a number above 0: 0"),
            (&["--seconds", "-1"], "--seconds takes a number above 0: -1"),
            (&["--seconds", "x"], "--seconds takes a number above 0: x"),
            (&["--seconds"], usage),
            (&[], usage),
            (&["--minutes", "1"], usage),
            (&["--seconds", "1", "--offline"], usage),
        ];
        for (flags, error) in cases {
            let parsed = parse(&args(&[&["fuzz"], flags].concat()));
            assert_eq!(parsed, Err(error.to_owned()), "{flags:?}");
        }
    }

    #[test]
    fn the_nightly_fuzzes_each_target_for_45_seconds() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../.github/workflows/nightly.yml"
        );
        let nightly = crate::workflow::read(&std::fs::read_to_string(path).unwrap()).unwrap();
        let runs: Vec<String> = nightly
            .jobs
            .into_iter()
            .flat_map(|job| job.steps)
            .filter_map(|step| step.run)
            .filter(|run| run.starts_with("cargo xtask "))
            .collect();
        let [run] = runs.as_slice() else {
            panic!("the nightly runs {runs:?}");
        };
        let words: Vec<&str> = run.split_whitespace().collect();
        assert_eq!(parse(&args(&words[2..])), Ok(Task::Fuzz { seconds: 45 }));
    }

    #[test]
    fn usage_errors_name_what_is_wrong() {
        assert_eq!(parse(&[]), Err("missing task".to_owned()));
        assert_eq!(
            parse(&args(&["build"])),
            Err("unknown task: build".to_owned())
        );
        assert_eq!(
            parse(&args(&["build", "--offline"])),
            Err("unknown task: build".to_owned())
        );
        assert_eq!(
            parse(&args(&["verify", "--offline", "--fast"])),
            Err("unknown flag for verify: --fast".to_owned())
        );
    }
}
