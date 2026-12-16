//! `cargo xtask no-std`: builds the core without `std`, for every target the apps ship and test
//! on, in dev and in release (docs/decisions/0007-coeur-no-std.md).
//!
//! `#![no_std]` alone proves little: a `#[cfg]` can bring `std` back on one target or in one
//! profile, as `#[cfg(not(debug_assertions))] extern crate std;` does. So each build gets a
//! sysroot that holds only `core`, `alloc` and `compiler_builtins`, copied from the toolchain:
//! `std` is not there to be found, whatever the `cfg`. `CARGO_ENCODED_RUSTFLAGS` gives it to
//! rustc; with an explicit `--target`, cargo leaves the build scripts and proc-macros alone, which
//! run on the host with `std`.
//!
//! After each build, the dep-info file that cargo leaves lists every file the compiler read for
//! the core and for its path dependencies, not for those of a registry: anything but its `.rs`
//! sources fails the build. That is how `include!`, which clippy cannot see, and `include_str!`
//! or `include_bytes!` are refused here too, and a path dependency with them.
//!
//! The task prints one verdict line per target, with the profiles that failed, then a summary
//! line. Its exit code is the number of failed targets.

use std::path::{Path, PathBuf};

use crate::verify::{Verdict, drive, program_output, root, run_command_with};

/// The targets the apps ship and test on. The ffi lane builds the core for these targets only:
/// a new one is added here first, with its `rustup target add` in `rust.yml` and the Dockerfile.
/// - `x86_64-unknown-linux-gnu`: the pipeline and the tests;
/// - `wasm32-unknown-unknown`: the web;
/// - `aarch64-apple-ios` and `aarch64-apple-ios-sim`: the iPhone and its simulator;
/// - `aarch64-linux-android` and `x86_64-linux-android`: Android and its emulator.
pub const TARGETS: [&str; 6] = [
    "x86_64-unknown-linux-gnu",
    "wasm32-unknown-unknown",
    "aarch64-apple-ios",
    "aarch64-apple-ios-sim",
    "aarch64-linux-android",
    "x86_64-linux-android",
];

/// The profiles of each build: a `cfg(debug_assertions)` differs between them.
pub const PROFILES: [&str; 2] = ["dev", "release"];

/// The crates of the toolchain that a build without `std` needs, by the start of their file
/// names: the sysroot holds these and nothing else.
pub const KEPT: [&str; 3] = ["libcore-", "liballoc-", "libcompiler_builtins-"];

/// Runs the task, printing to stdout, and returns the number of failed targets.
#[must_use]
pub fn run(offline: bool) -> u8 {
    let root = root();
    // Cargo's target directory: `CARGO_TARGET_DIR`, from the root when relative, or `target/`.
    let target_dir = std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| root.join("target"), |dir| root.join(dir));
    let dir = target_dir.join("no-std");
    let toolchain = program_output(root, "rustc", &["--print", "sysroot"])
        .map(|sysroot| PathBuf::from(sysroot.trim()))
        .and_then(|toolchain| match dir.to_str() {
            Some(dir) => Ok((toolchain, dir.to_owned())),
            None => Err(format!("{} is not UTF-8", dir.display())),
        });
    let results = TARGETS.iter().map(|target| {
        let verdict = match &toolchain {
            Ok((toolchain, dir)) => check(root, toolchain, dir, target, offline),
            Err(reason) => Verdict::Fail(Some(reason.clone())),
        };
        (*target, verdict)
    });
    drive("no-std", results, &mut std::io::stdout())
}

/// Builds the core for `target` in each profile, against its sysroot under `dir`, and checks
/// what each build read.
fn check(root: &Path, toolchain: &Path, dir: &str, target: &str, offline: bool) -> Verdict {
    let sysroot = format!("{dir}/sysroot");
    if let Err(reason) = make_sysroot(toolchain, Path::new(&sysroot), target) {
        return Verdict::Fail(Some(reason));
    }
    let flags = format!("--sysroot={sysroot}");
    let build = format!("{dir}/build");
    let failed: Vec<&str> = PROFILES
        .into_iter()
        .filter(|profile| {
            let argv = build_command(target, profile, &build, offline);
            let env = [("CARGO_ENCODED_RUSTFLAGS", flags.as_str())];
            run_command_with(root, &argv, &env) != Verdict::Pass(None)
                || !reads_its_sources_only(root, &build, target, profile)
        })
        .collect();
    profiles_verdict(&failed)
}

/// The cargo command line that builds the core for `target` in `profile`, into `target_dir`.
#[must_use]
pub fn build_command<'a>(
    target: &'a str,
    profile: &'a str,
    target_dir: &'a str,
    offline: bool,
) -> Vec<&'a str> {
    let mut argv = vec![
        "cargo",
        "build",
        "-p",
        "schuss-core",
        "--locked",
        "--target",
        target,
        "--profile",
        profile,
        "--target-dir",
        target_dir,
    ];
    if offline {
        argv.push("--offline");
    }
    argv
}

/// Fills `sysroot` with the crates of [`KEPT`] for `target`, taken from `toolchain`, the sysroot
/// of the toolchain. What a previous run left there for `target` goes first.
///
/// # Errors
///
/// When `target` is not installed, when a crate of [`KEPT`] is missing, or when a file cannot be
/// read or written; the message says which.
pub fn make_sysroot(toolchain: &Path, sysroot: &Path, target: &str) -> Result<(), String> {
    let from = toolchain.join("lib/rustlib").join(target).join("lib");
    let Ok(entries) = std::fs::read_dir(&from) else {
        return Err(format!(
            "{target} is not installed: rustup target add {target}"
        ));
    };
    let to = sysroot.join("lib/rustlib").join(target).join("lib");
    match std::fs::remove_dir_all(&to) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            return Err(format!("could not empty {}: {error}", to.display()));
        }
        _ => {}
    }
    std::fs::create_dir_all(&to)
        .map_err(|error| format!("could not create {}: {error}", to.display()))?;
    let mut missing = KEPT.to_vec();
    for entry in entries {
        let name = entry
            .map_err(|error| format!("could not read {}: {error}", from.display()))?
            .file_name();
        let name = name.to_string_lossy();
        if let Some(prefix) = KEPT.iter().find(|prefix| name.starts_with(**prefix)) {
            std::fs::copy(from.join(&*name), to.join(&*name))
                .map_err(|error| format!("could not copy {name}: {error}"))?;
            missing.retain(|kept| kept != prefix);
        }
    }
    match missing.first() {
        Some(prefix) => Err(format!("{target}: no {prefix}* in {}", from.display())),
        None => Ok(()),
    }
}

/// The files that a dep-info file of the core lists besides the `.rs` files under `src`, its
/// sources: what the compiler read for it with `include!`, `include_str!`, `include_bytes!` or a
/// `#[path]` outside them, and the files of a path dependency. Clippy cannot see `include!`; the
/// compiler lists every file.
#[must_use]
pub fn compile_time_reads<'a>(dep_info: &'a str, src: &str) -> Vec<&'a str> {
    dep_info
        .lines()
        .filter_map(|line| line.split_once(": "))
        .flat_map(|(_, deps)| deps.split_whitespace())
        .filter(|dep| {
            let rust = Path::new(dep).extension().is_some_and(|ext| ext == "rs");
            !(dep.starts_with(src) && rust)
        })
        .collect()
}

/// Whether the last build of the core for `target` in `profile`, into `build`, read its sources
/// only. What else it read goes to stderr.
fn reads_its_sources_only(root: &Path, build: &str, target: &str, profile: &str) -> bool {
    let out = if profile == "dev" { "debug" } else { profile };
    let path = format!("{build}/{target}/{out}/libschuss_core.d");
    let dep_info = match std::fs::read_to_string(&path) {
        Ok(dep_info) => dep_info,
        Err(error) => {
            eprintln!("no-std: could not read {path}: {error}");
            return false;
        }
    };
    let src = format!("{}/core/src/", root.display());
    let reads = compile_time_reads(&dep_info, &src);
    for file in &reads {
        eprintln!(
            "no-std: {target} {profile}: the compiler read {file}, \
             not a source of the core (core/src) nor of a registry crate"
        );
    }
    reads.is_empty()
}

/// The verdict of a target, from the profiles whose build failed.
#[must_use]
pub fn profiles_verdict(failed: &[&str]) -> Verdict {
    if failed.is_empty() {
        Verdict::Pass(None)
    } else {
        Verdict::Fail(Some(failed.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{KEPT, build_command, compile_time_reads, make_sysroot, profiles_verdict};
    use crate::verify::Verdict;

    /// A fresh directory for one test.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("xtask-no-std-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Writes `names` in the library directory of `target` under `sysroot`.
    fn libs(sysroot: &Path, target: &str, names: &[&str]) {
        let lib = sysroot.join("lib/rustlib").join(target).join("lib");
        std::fs::create_dir_all(&lib).unwrap();
        for name in names {
            std::fs::write(lib.join(name), format!("{target} {name}")).unwrap();
        }
    }

    /// The files of the library directory of `target` under `sysroot`, sorted.
    fn listed(sysroot: &Path, target: &str) -> Vec<String> {
        let lib = sysroot.join("lib/rustlib").join(target).join("lib");
        let mut names: Vec<String> = std::fs::read_dir(lib)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn make_sysroot_keeps_core_alloc_and_the_builtins_only() {
        let dir = scratch("keeps");
        let toolchain = dir.join("toolchain");
        let sysroot = dir.join("sysroot");
        let all = [
            "libcore-1.rlib",
            "libcore-1.rmeta",
            "liballoc-1.rlib",
            "libcompiler_builtins-1.rlib",
            "libstd-1.rlib",
            "libpanic_unwind-1.rlib",
            "libcore.txt",
        ];
        libs(&toolchain, "a", &all);
        libs(&toolchain, "b", &all);
        // A file of a previous run goes, and another target's sysroot stays.
        libs(&sysroot, "a", &["libstd-0.rlib"]);
        libs(&sysroot, "c", &["libstd-0.rlib"]);
        assert_eq!(make_sysroot(&toolchain, &sysroot, "a"), Ok(()));
        assert_eq!(
            listed(&sysroot, "a"),
            [
                "liballoc-1.rlib",
                "libcompiler_builtins-1.rlib",
                "libcore-1.rlib",
                "libcore-1.rmeta"
            ]
        );
        let copied = sysroot.join("lib/rustlib/a/lib/libcore-1.rlib");
        assert_eq!(std::fs::read_to_string(copied).unwrap(), "a libcore-1.rlib");
        assert_eq!(listed(&sysroot, "c"), ["libstd-0.rlib"]);
        assert!(!sysroot.join("lib/rustlib/b").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn make_sysroot_names_a_target_that_is_not_installed() {
        let dir = scratch("absent");
        assert_eq!(
            make_sysroot(&dir.join("toolchain"), &dir.join("sysroot"), "x"),
            Err("x is not installed: rustup target add x".to_owned())
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn make_sysroot_names_a_sysroot_it_cannot_empty() {
        let dir = scratch("stuck");
        let toolchain = dir.join("toolchain");
        libs(&toolchain, "x", &["libcore-1.rlib"]);
        // A file where the library directory of the sysroot goes: it cannot be emptied.
        let lib = dir.join("sysroot/lib/rustlib/x/lib");
        std::fs::create_dir_all(lib.parent().unwrap()).unwrap();
        std::fs::write(&lib, "a file").unwrap();
        let error = make_sysroot(&toolchain, &dir.join("sysroot"), "x").unwrap_err();
        let expected = format!("could not empty {}: ", lib.display());
        assert!(error.starts_with(&expected), "{error}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn make_sysroot_names_each_missing_crate() {
        for (index, missing) in KEPT.iter().enumerate() {
            let dir = scratch(&format!("missing-{index}"));
            let toolchain = dir.join("toolchain");
            let present: Vec<String> = KEPT
                .iter()
                .filter(|prefix| *prefix != missing)
                .map(|prefix| format!("{prefix}1.rlib"))
                .collect();
            libs(
                &toolchain,
                "x",
                &present.iter().map(String::as_str).collect::<Vec<_>>(),
            );
            let lib = toolchain.join("lib/rustlib/x/lib");
            assert_eq!(
                make_sysroot(&toolchain, &dir.join("sysroot"), "x"),
                Err(format!("x: no {missing}* in {}", lib.display()))
            );
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[test]
    fn build_command_builds_the_core_alone_and_offline_when_asked() {
        assert_eq!(
            build_command("t", "release", "d", false).join(" "),
            "cargo build -p schuss-core --locked --target t --profile release --target-dir d"
        );
        assert_eq!(
            build_command("t", "dev", "d", true).join(" "),
            "cargo build -p schuss-core --locked --target t --profile dev --target-dir d --offline"
        );
    }

    #[test]
    fn compile_time_reads_lists_what_is_not_a_source_of_the_core() {
        let dep_info = "/r/t/libschuss_core.rlib: /r/core/src/lib.rs /r/core/src/a/b.rs \
                        /r/core/src/data.in\n\n/r/t/x.d: /r/core/src2/c.rs /r/fixtures/f.rs \
                        /etc/passwd\n/r/core/src/lib.rs:\n";
        assert_eq!(
            compile_time_reads(dep_info, "/r/core/src/"),
            [
                "/r/core/src/data.in",
                "/r/core/src2/c.rs",
                "/r/fixtures/f.rs",
                "/etc/passwd"
            ]
        );
        assert_eq!(
            compile_time_reads("/r/t/a.rlib: /r/core/src/lib.rs\n", "/r/core/src/"),
            Vec::<&str>::new()
        );
    }

    #[test]
    fn profiles_verdict_names_the_failed_profiles() {
        assert_eq!(profiles_verdict(&[]), Verdict::Pass(None));
        assert_eq!(
            profiles_verdict(&["release"]),
            Verdict::Fail(Some("release".to_owned()))
        );
        assert_eq!(
            profiles_verdict(&["dev", "release"]),
            Verdict::Fail(Some("dev, release".to_owned()))
        );
    }
}
