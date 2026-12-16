//! `schuss-pipeline`, the command line of the pipeline: the only part that opens files
//! (pipeline/CLAUDE.md).
//!
//! - `schuss-pipeline --version` prints the version of the crate and the bundle format it writes.
//! - `schuss-pipeline bundle --ski-areas <file> … --output <file>` writes the bundle of a ski area
//!   of `OpenSkiMap`, and prints on stderr what it left out. On an error it prints the reason on
//!   stderr, exits with 1 and writes nothing.
//! - Any other command line prints the usage on stderr, exits with 2 and writes nothing.

use std::fs::File;
use std::io::BufReader;
use std::process::ExitCode;

use schuss_pipeline::{Options, bundle};

/// The exit code of a usage error.
const USAGE_EXIT: u8 = 2;

/// The usage, printed on stderr after a usage error.
const USAGE: &str = "usage: schuss-pipeline --version
       schuss-pipeline bundle --ski-areas <file> --runs <file> --lifts <file> --area <id> \
--country <XX> --timezone <zone> --emergency-number <number> \
--difficulty-convention <europe|north_america|japan> --generated-at <YYYY-MM-DDTHH:MM:SSZ> \
--output <file>";

/// The flags of `bundle`, each given once, in any order.
const FLAGS: [&str; 10] = [
    "--ski-areas",
    "--runs",
    "--lifts",
    "--area",
    "--country",
    "--timezone",
    "--emergency-number",
    "--difficulty-convention",
    "--generated-at",
    "--output",
];

fn main() -> ExitCode {
    // `args_os`: an argument that is not UTF-8 is a usage error, not a panic.
    let args: Option<Vec<String>> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.into_string().ok())
        .collect();
    match args.as_deref() {
        Some([flag]) if flag == "--version" => {
            println!(
                "schuss-pipeline {} (bundle format {})",
                env!("CARGO_PKG_VERSION"),
                schuss_pipeline::FORMAT_VERSION
            );
            ExitCode::SUCCESS
        }
        Some([command, flags @ ..]) if command == "bundle" => {
            values(flags).map_or_else(usage, write)
        }
        _ => usage(),
    }
}

/// Prints the usage on stderr.
fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(USAGE_EXIT)
}

/// The value of each flag of [`FLAGS`], in its order, when `flags` gives each of them once and
/// nothing else.
fn values(flags: &[String]) -> Option<[&str; 10]> {
    let mut values = [None; 10];
    for pair in flags.chunks(2) {
        let [flag, value] = pair else { return None };
        let index = FLAGS.iter().position(|known| known == flag)?;
        if values[index].replace(value.as_str()).is_some() {
            return None;
        }
    }
    let mut found = [""; 10];
    for (found, value) in found.iter_mut().zip(values) {
        *found = value?;
    }
    Some(found)
}

/// Writes the bundle that the values of [`FLAGS`] ask for, or nothing on an error.
fn write(values: [&str; 10]) -> ExitCode {
    let [
        ski_areas,
        runs,
        lifts,
        area,
        country,
        timezone,
        emergency_number,
        difficulty_convention,
        generated_at,
        output,
    ] = values;
    let options = Options {
        area,
        country,
        timezone,
        emergency_number,
        difficulty_convention,
        generated_at,
    };
    let open = |path: &str| {
        File::open(path)
            .map(BufReader::new)
            .map_err(|error| format!("{path}: {error}"))
    };
    let written = (|| {
        let mut bytes = Vec::new();
        let report = bundle(
            open(ski_areas)?,
            open(runs)?,
            open(lifts)?,
            &options,
            &mut bytes,
        )
        .map_err(|e| e.reason)?;
        std::fs::write(output, bytes).map_err(|error| format!("{output}: {error}"))?;
        Ok::<_, String>(report)
    })();
    match written {
        Ok(report) => {
            for (what, why) in report.left_out {
                eprintln!("left out {what}: {why}");
            }
            eprintln!(
                "{} runs and lifts of other ski areas or of none",
                report.other_areas
            );
            ExitCode::SUCCESS
        }
        Err(reason) => {
            eprintln!("error: {reason}");
            ExitCode::FAILURE
        }
    }
}
