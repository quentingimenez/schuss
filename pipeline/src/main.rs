//! `schuss-pipeline`, the command line of the pipeline: the edge that will read and write the
//! files (pipeline/CLAUDE.md).
//!
//! - `schuss-pipeline --version` prints the version of the crate and the bundle format it writes.
//! - Any other command line prints the usage on stderr, exits with 2 and writes nothing.

use std::ffi::OsString;
use std::process::ExitCode;

/// The exit code of a usage error.
const USAGE_EXIT: u8 = 2;

/// The usage, printed on stderr after a usage error.
const USAGE: &str = "usage: schuss-pipeline --version";

fn main() -> ExitCode {
    // `args_os`: an argument that is not UTF-8 is a usage error, not a panic.
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [flag] if flag == "--version" => {
            println!(
                "schuss-pipeline {} (bundle format {})",
                env!("CARGO_PKG_VERSION"),
                schuss_pipeline::FORMAT_VERSION
            );
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(USAGE_EXIT)
        }
    }
}
