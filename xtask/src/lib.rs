//! Tooling of the Schuss workspace, run as `cargo xtask <task>`.
//!
//! - `cargo xtask verify [--offline] [--mutants]`: replays the CI battery (see [`verify`]).
//! - `cargo xtask mutants [--offline]`: the Rust mutation step of `verify --mutants` alone, the
//!   command line of the CI job that mutates the diff.
//!
//! Exit codes: the number of failed stages, [`USAGE_EXIT`] for a usage error.

pub mod verify;
pub mod workflow;

/// Exit code of a usage error, above any realistic number of failed stages.
pub const USAGE_EXIT: u8 = 64;

/// The usage line printed after a usage error.
pub const USAGE: &str =
    "usage: cargo xtask verify [--offline] [--mutants]\n       cargo xtask mutants [--offline]";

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
    let mut options = verify::Options::default();
    for flag in flags {
        match (task.as_str(), flag.as_str()) {
            ("verify" | "mutants", "--offline") => options.offline = true,
            ("verify", "--mutants") => options.mutants = true,
            ("verify" | "mutants", other) => {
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
        _ => Err(format!("unknown task: {task}")),
    }
}

/// Runs the command line and returns the exit code; a usage error goes to stderr.
#[must_use]
pub fn run(args: &[String]) -> u8 {
    match parse(args) {
        Ok(Task::Verify(options)) => verify::run(options),
        Ok(Task::Mutants { offline }) => verify::run_mutation(offline),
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
        verify::{MUTANTS_CI, Options},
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
