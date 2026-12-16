//! Tooling of the Schuss workspace, run as `cargo xtask <task>`.
//!
//! - `cargo xtask verify [--offline] [--mutants]`: replays the CI battery (see [`verify`]).
//!
//! Exit codes: the number of failed stages for `verify`, [`USAGE_EXIT`] for a usage error.

pub mod verify;
pub mod workflow;

/// Exit code of a usage error, above any realistic number of failed stages.
pub const USAGE_EXIT: u8 = 64;

/// The usage line printed after a usage error.
pub const USAGE: &str = "usage: cargo xtask verify [--offline] [--mutants]";

/// A task of the command line.
#[derive(Debug, PartialEq, Eq)]
pub enum Task {
    /// `verify`, with its options.
    Verify(verify::Options),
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
    if task != "verify" {
        return Err(format!("unknown task: {task}"));
    }
    let mut options = verify::Options::default();
    for flag in flags {
        match flag.as_str() {
            "--offline" => options.offline = true,
            "--mutants" => options.mutants = true,
            other => return Err(format!("unknown flag for verify: {other}")),
        }
    }
    Ok(Task::Verify(options))
}

/// Runs the command line and returns the exit code; a usage error goes to stderr.
#[must_use]
pub fn run(args: &[String]) -> u8 {
    match parse(args) {
        Ok(Task::Verify(options)) => verify::run(options),
        Err(message) => {
            eprintln!("xtask: {message}\n{USAGE}");
            USAGE_EXIT
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Task, parse, verify::Options};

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
    fn usage_errors_name_what_is_wrong() {
        assert_eq!(parse(&[]), Err("missing task".to_owned()));
        assert_eq!(
            parse(&args(&["build"])),
            Err("unknown task: build".to_owned())
        );
        assert_eq!(
            parse(&args(&["verify", "--offline", "--fast"])),
            Err("unknown flag for verify: --fast".to_owned())
        );
    }
}
