//! The fuzz workspaces of the lanes (docs/decisions/0008-fuzz-avant-la-vague-1.md).
//!
//! A fuzz workspace is `<lane>/fuzz/`, a `Cargo.toml` directly under a top-level directory of the
//! repository: a cargo workspace of its own, as cargo-fuzz makes it, with its own `Cargo.lock`.
//! Each of its targets starts from the seeds committed in `<lane>/fuzz/seeds/<target>/`.
//! - `cargo xtask fuzz-check [--offline]`, a stage of `verify` and a step of `rust.yml`, checks
//!   each workspace on the stable toolchain: rustfmt, clippy, then `cargo deny` with the root
//!   `deny.toml` and `cargo audit` on its lock. `libfuzzer-sys` builds on stable, with the C++
//!   compiler of the Coder image and of the CI runner.
//! - `cargo xtask fuzz --seconds <n>`, the job of the nightly, runs each target that
//!   `cargo fuzz list` gives for `n` seconds on the nightly toolchain [`NIGHTLY`], and fails on a
//!   crash. cargo-fuzz writes the input in `<lane>/fuzz/artifacts/<target>/`.
//!
//! Each task prints one verdict line, which counts what it did, then a summary line. The commands
//! run at the root, their output on stderr.

use std::path::Path;

use crate::verify::{Verdict, drive, program_output, root, run_command};

/// The name of `cargo xtask fuzz-check` and of its stage in `verify`.
pub const CHECK: &str = "fuzz-check";

/// The nightly toolchain of `cargo fuzz`: the same in `.github/workflows/nightly.yml` and in
/// `.devcontainer/Dockerfile` (checked by `xtask/tests/ci_pins.rs`).
pub const NIGHTLY: &str = "nightly-2026-12-15";

/// The fuzz workspaces under `root`, as `<dir>/fuzz`, sorted: one for each top-level directory
/// `<dir>` that holds `fuzz/Cargo.toml`. A hidden directory is no lane: `.git`, or the worktree
/// of another branch.
///
/// # Errors
///
/// When `root` cannot be read; the message says why.
pub fn workspaces(root: &Path) -> Result<Vec<String>, String> {
    let unreadable = |error| format!("could not read {}: {error}", root.display());
    let mut found = Vec::new();
    for entry in std::fs::read_dir(root).map_err(unreadable)? {
        let name = entry.map_err(unreadable)?.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with('.') && root.join(&*name).join("fuzz/Cargo.toml").is_file() {
            found.push(format!("{name}/fuzz"));
        }
    }
    found.sort();
    Ok(found)
}

/// What keeps the fuzz workspace `dir` under `root` from its checks. A `Cargo.toml` without
/// `[workspace]` is no workspace of its own: cargo takes it into the root workspace when the root
/// lists it, and refuses it otherwise. The other way round, a root that lists a fuzz workspace
/// with its own `[workspace]`, cargo refuses before `cargo xtask` starts (multiple workspace
/// roots).
fn layout(root: &Path, dir: &str) -> Vec<&'static str> {
    let manifest = std::fs::read_to_string(root.join(dir).join("Cargo.toml")).unwrap_or_default();
    let mut wrong = Vec::new();
    if !manifest.lines().any(|line| line.trim() == "[workspace]") {
        wrong.push(
            "no [workspace] in its Cargo.toml, so cargo would take it into the root workspace",
        );
    }
    if !root.join(dir).join("Cargo.lock").is_file() {
        wrong.push("no Cargo.lock");
    }
    wrong
}

/// The checks of the fuzz workspace `dir`, by name, with their command lines. cargo-deny reads a
/// relative `--config` from the directory where it runs, the root.
fn check_commands(dir: &str, offline: bool) -> [(&'static str, String); 4] {
    let manifest = format!("--manifest-path {dir}/Cargo.toml");
    let flag = |flag: &str| {
        if offline {
            format!(" {flag}")
        } else {
            String::new()
        }
    };
    let (cargo, audit) = (flag("--offline"), flag("--no-fetch"));
    let lints = "-- -D warnings";
    [
        ("fmt", format!("cargo fmt {manifest} --check")),
        (
            "clippy",
            format!("cargo clippy {manifest} --all-targets --all-features --locked{cargo} {lints}"),
        ),
        (
            "deny",
            format!("cargo deny {manifest} --config deny.toml{cargo} --locked check"),
        ),
        (
            "audit",
            format!("cargo audit{audit} --file {dir}/Cargo.lock"),
        ),
    ]
}

/// The words of a command line written with spaces.
fn split(line: &str) -> Vec<&str> {
    line.split(' ').collect()
}

/// Checks each fuzz workspace under `root`, each command line run by `run`. A pass counts the
/// workspaces; a failure names each workspace with what failed in it.
pub fn check(root: &Path, offline: bool, run: &mut dyn FnMut(&[&str]) -> Verdict) -> Verdict {
    let dirs = match workspaces(root) {
        Ok(dirs) => dirs,
        Err(reason) => return Verdict::Fail(Some(reason)),
    };
    let mut failures = Vec::new();
    for dir in &dirs {
        let mut failed = layout(root, dir);
        if failed.is_empty() {
            for (name, line) in check_commands(dir, offline) {
                if run(&split(&line)) != Verdict::Pass(None) {
                    failed.push(name);
                }
            }
        }
        if !failed.is_empty() {
            failures.push(format!("{dir}: {}", failed.join(", ")));
        }
    }
    verdict(&failures, workspace_count(dirs.len()))
}

/// The pass of the `fuzz-check` stage, as `verify` prints it: like the line of
/// `cargo xtask fuzz-check`, it counts the fuzz workspaces under `root`, so a pass without any
/// says so.
#[must_use]
pub fn stage_passed(root: &Path) -> Verdict {
    match workspaces(root) {
        Ok(dirs) => Verdict::Pass(Some(workspace_count(dirs.len()))),
        Err(reason) => Verdict::Fail(Some(reason)),
    }
}

fn workspace_count(n: usize) -> String {
    count(n, "fuzz workspace")
}

/// Runs each target of each fuzz workspace under `root` for `seconds`: `list` returns the stdout
/// of `cargo fuzz list`, `run` the verdict of `cargo fuzz run`. New inputs go to the corpus of the
/// target, which git ignores; its seeds are read and never written. A pass counts the targets; a
/// failure names each workspace or target that failed.
pub fn fuzz(
    root: &Path,
    seconds: u32,
    list: &mut dyn FnMut(&[&str]) -> Result<String, String>,
    run: &mut dyn FnMut(&[&str]) -> Verdict,
) -> Verdict {
    let dirs = match workspaces(root) {
        Ok(dirs) => dirs,
        Err(reason) => return Verdict::Fail(Some(reason)),
    };
    let mut targets = 0;
    let mut failures = Vec::new();
    for dir in &dirs {
        let line = format!("cargo +{NIGHTLY} fuzz list --fuzz-dir {dir}");
        let names = match list(&split(&line)) {
            Ok(names) => names,
            Err(reason) => {
                failures.push(format!("{dir}: {reason}"));
                continue;
            }
        };
        for target in names.split_whitespace() {
            targets += 1;
            let seeds = format!("{dir}/seeds/{target}");
            if !std::fs::read_dir(root.join(&seeds)).is_ok_and(|mut seed| seed.next().is_some()) {
                failures.push(format!("no seeds in {seeds}"));
                continue;
            }
            let corpus = format!("{dir}/corpus/{target}");
            // A corpus that cannot be made fails the run of its target, which names it.
            let _ = std::fs::create_dir_all(root.join(&corpus));
            let line = format!(
                "cargo +{NIGHTLY} fuzz run --fuzz-dir {dir} {target} {corpus} {seeds} -- \
                 -max_total_time={seconds}"
            );
            if run(&split(&line)) != Verdict::Pass(None) {
                failures.push(format!("{dir} {target}"));
            }
        }
    }
    let note = format!("{}, {seconds} s each", count(targets, "fuzz target"));
    verdict(&failures, note)
}

/// A pass with `note`, or a failure that lists `failures`.
fn verdict(failures: &[String], note: String) -> Verdict {
    if failures.is_empty() {
        Verdict::Pass(Some(note))
    } else {
        Verdict::Fail(Some(failures.join("; ")))
    }
}

/// `n` and `noun`, plural unless `n` is 1.
fn count(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

/// `cargo xtask fuzz-check`: prints its verdict and returns 1 when it fails.
#[must_use]
pub fn run_check(offline: bool) -> u8 {
    let root = root();
    let verdict = check(root, offline, &mut |argv| run_command(root, argv));
    drive(CHECK, [(CHECK, verdict)], &mut std::io::stdout())
}

/// `cargo xtask fuzz`: prints its verdict and returns 1 when it fails.
#[must_use]
pub fn run_fuzz(seconds: u32) -> u8 {
    let root = root();
    let verdict = fuzz(
        root,
        seconds,
        &mut |argv| program_output(root, argv[0], &argv[1..]),
        &mut |argv| run_command(root, argv),
    );
    drive("fuzz", [("fuzz", verdict)], &mut std::io::stdout())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};

    use super::{NIGHTLY, Verdict, check, fuzz, workspaces};

    /// A fresh tree for one test, with `files`: `path`, or `path=content`.
    fn tree(name: &str, files: &[&str]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("xtask-fuzz-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        for file in files {
            let (path, content) = file.split_once('=').unwrap_or((file, ""));
            std::fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
            std::fs::write(root.join(path), content).unwrap();
        }
        root
    }

    /// Writes in `dir` under `root` a fuzz workspace of its own, as cargo-fuzz makes it, and its
    /// lock.
    fn own(root: &Path, dir: &str) {
        std::fs::create_dir_all(root.join(dir)).unwrap();
        let manifest = "[package]\nname = \"x\"\n\n[workspace]\nmembers = [\".\"]\n";
        std::fs::write(root.join(dir).join("Cargo.toml"), manifest).unwrap();
        std::fs::write(root.join(dir).join("Cargo.lock"), "").unwrap();
    }

    fn stand_in(line: &str, failing: &[&str]) -> Verdict {
        if failing.iter().any(|part| line.contains(part)) {
            Verdict::Fail(None)
        } else {
            Verdict::Pass(None)
        }
    }

    /// `check`, each command line run by a stand-in that records it, and fails it when it holds
    /// one of `failing`.
    fn checked(root: &Path, offline: bool, failing: &[&str]) -> (Verdict, Vec<String>) {
        let mut calls = Vec::new();
        let verdict = check(root, offline, &mut |argv| {
            calls.push(argv.join(" "));
            stand_in(&argv.join(" "), failing)
        });
        (verdict, calls)
    }

    /// `fuzz`, with stand-ins that record each command line: `cargo fuzz list` gives the targets
    /// that `targets` holds for its workspace, or fails; a run fails when it holds one of
    /// `failing`.
    fn fuzzed(
        root: &Path,
        seconds: u32,
        targets: &[(&str, &str)],
        failing: &[&str],
    ) -> (Verdict, Vec<String>) {
        let calls = RefCell::new(Vec::new());
        let verdict = fuzz(
            root,
            seconds,
            &mut |argv| {
                let line = argv.join(" ");
                calls.borrow_mut().push(line.clone());
                let names = targets
                    .iter()
                    .find(|(dir, _)| line.ends_with(&format!(" {dir}")));
                names
                    .map(|(_, names)| (*names).to_owned())
                    .ok_or(format!("{line} failed: no"))
            },
            &mut |argv| {
                calls.borrow_mut().push(argv.join(" "));
                stand_in(&argv.join(" "), failing)
            },
        );
        (verdict, calls.into_inner())
    }

    /// The command lines of the nightly for `targets` in `dir`.
    fn fuzz_lines(dir: &str, targets: &[&str], seconds: u32) -> Vec<String> {
        let mut lines = vec![format!("cargo +{NIGHTLY} fuzz list --fuzz-dir {dir}")];
        for target in targets {
            lines.push(format!(
                "cargo +{NIGHTLY} fuzz run --fuzz-dir {dir} {target} {dir}/corpus/{target} \
                 {dir}/seeds/{target} -- -max_total_time={seconds}"
            ));
        }
        lines
    }

    fn pass(note: &str) -> Verdict {
        Verdict::Pass(Some(note.to_owned()))
    }

    fn fail(note: &str) -> Verdict {
        Verdict::Fail(Some(note.to_owned()))
    }

    #[test]
    fn a_fuzz_workspace_is_a_fuzz_directory_directly_under_a_top_level_one() {
        let root = tree(
            "discovery",
            &[
                "pipeline/fuzz/Cargo.toml",
                "core/fuzz/Cargo.toml",
                "web/Cargo.toml",
                "ffi/fuzz/README.md",
                "ios/app/fuzz/Cargo.toml",
                "fuzz/Cargo.toml",
                // Another branch, in a hidden directory: never a lane.
                ".worktrees/fuzz/Cargo.toml",
                "README.md",
            ],
        );
        let found = Ok(vec!["core/fuzz".to_owned(), "pipeline/fuzz".to_owned()]);
        assert_eq!(workspaces(&root), found);
        let missing = root.join("missing");
        let error = workspaces(&missing).unwrap_err();
        let expected = format!("could not read {}: ", missing.display());
        assert!(error.starts_with(&expected), "{error}");
        let verdicts = [checked(&missing, false, &[]), fuzzed(&missing, 1, &[], &[])];
        for verdict in verdicts {
            assert_eq!(verdict, (fail(&error), Vec::new()));
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn check_runs_four_checks_in_each_workspace_on_its_own_manifest_and_lock() {
        let root = tree("commands", &[]);
        own(&root, "pipeline/fuzz");
        own(&root, "core/fuzz");
        let (verdict, calls) = checked(&root, false, &[]);
        assert_eq!(verdict, pass("2 fuzz workspaces"));
        let mut expected = Vec::new();
        for dir in ["core/fuzz", "pipeline/fuzz"] {
            let manifest = format!("--manifest-path {dir}/Cargo.toml");
            expected.extend([
                format!("cargo fmt {manifest} --check"),
                format!(
                    "cargo clippy {manifest} --all-targets --all-features --locked -- -D warnings"
                ),
                format!("cargo deny {manifest} --config deny.toml --locked check"),
                format!("cargo audit --file {dir}/Cargo.lock"),
            ]);
        }
        assert_eq!(calls, expected);
        let (_, calls) = checked(&root, true, &[]);
        let manifest = "--manifest-path core/fuzz/Cargo.toml";
        assert_eq!(
            calls[..4],
            [
                format!("cargo fmt {manifest} --check"),
                format!(
                    "cargo clippy {manifest} --all-targets --all-features --locked --offline -- \
                     -D warnings"
                ),
                format!("cargo deny {manifest} --config deny.toml --offline --locked check"),
                "cargo audit --no-fetch --file core/fuzz/Cargo.lock".to_owned(),
            ]
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn check_names_each_workspace_with_the_checks_that_failed_in_it() {
        let root = tree("failing", &[]);
        own(&root, "a/fuzz");
        own(&root, "b/fuzz");
        let failing = [
            "clippy --manifest-path a/",
            "fmt --manifest-path b/",
            "b/fuzz/Cargo.lock",
        ];
        let (verdict, calls) = checked(&root, false, &failing);
        assert_eq!(verdict, fail("a/fuzz: clippy; b/fuzz: fmt, audit"));
        assert_eq!(calls.len(), 8, "a failed check stops none: {calls:?}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn check_runs_nothing_in_a_workspace_without_a_lock_or_a_workspace_of_its_own() {
        let root = tree(
            "layout",
            &[
                "b/fuzz/Cargo.toml=[package]\nname = \"b\"\n",
                "b/fuzz/Cargo.lock",
                "c/fuzz/Cargo.toml=[workspace.metadata]\n",
                "d/fuzz/Cargo.toml=  [workspace]  \n",
                "d/fuzz/Cargo.lock",
            ],
        );
        own(&root, "a/fuzz");
        std::fs::remove_file(root.join("a/fuzz/Cargo.lock")).unwrap();
        let (verdict, calls) = checked(&root, false, &[]);
        let own =
            "no [workspace] in its Cargo.toml, so cargo would take it into the root workspace";
        let expected =
            format!("a/fuzz: no Cargo.lock; b/fuzz: {own}; c/fuzz: {own}, no Cargo.lock");
        assert_eq!(verdict, fail(&expected));
        assert_eq!(calls.len(), 4, "{calls:?}");
        assert!(
            calls.iter().all(|call| call.contains(" d/fuzz/")),
            "{calls:?}"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn check_counts_the_workspaces_and_passes_without_any() {
        let root = tree("none", &["core/Cargo.toml", "fuzz/Cargo.toml"]);
        assert_eq!(
            checked(&root, false, &[]),
            (pass("0 fuzz workspaces"), Vec::new())
        );
        own(&root, "core/fuzz");
        assert_eq!(checked(&root, false, &[]).0, pass("1 fuzz workspace"));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn fuzz_runs_each_listed_target_from_its_seeds_into_its_corpus() {
        let root = tree(
            "targets",
            &[
                "core/fuzz/Cargo.toml",
                "core/fuzz/seeds/one/a",
                "core/fuzz/seeds/two/b",
                "pipeline/fuzz/Cargo.toml",
                "pipeline/fuzz/seeds/three/c",
            ],
        );
        let targets = [("core/fuzz", "one\ntwo\n"), ("pipeline/fuzz", "three\n")];
        let (verdict, calls) = fuzzed(&root, 45, &targets, &[]);
        assert_eq!(verdict, pass("3 fuzz targets, 45 s each"));
        let expected = [
            fuzz_lines("core/fuzz", &["one", "two"], 45),
            fuzz_lines("pipeline/fuzz", &["three"], 45),
        ]
        .concat();
        assert_eq!(calls, expected);
        // libFuzzer refuses a corpus directory that does not exist.
        assert!(root.join("core/fuzz/corpus/two").is_dir());
        // A crash fails the night and names its target; the other targets still run.
        let (verdict, calls) = fuzzed(&root, 45, &targets, &["--fuzz-dir core/fuzz two "]);
        assert_eq!(verdict, fail("core/fuzz two"));
        assert_eq!(calls, expected);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn fuzz_runs_no_target_without_seeds() {
        let root = tree(
            "seedless",
            &["core/fuzz/Cargo.toml", "core/fuzz/seeds/one/a"],
        );
        std::fs::create_dir_all(root.join("core/fuzz/seeds/three")).unwrap();
        let (verdict, calls) = fuzzed(&root, 45, &[("core/fuzz", "one two three")], &[]);
        let expected = "no seeds in core/fuzz/seeds/two; no seeds in core/fuzz/seeds/three";
        assert_eq!(verdict, fail(expected));
        assert_eq!(calls, fuzz_lines("core/fuzz", &["one"], 45));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn fuzz_names_a_workspace_whose_targets_cannot_be_listed_and_goes_on() {
        let files = [
            "core/fuzz/Cargo.toml",
            "pipeline/fuzz/Cargo.toml",
            "pipeline/fuzz/seeds/three/c",
        ];
        let root = tree("unlisted", &files);
        let (verdict, calls) = fuzzed(&root, 45, &[("pipeline/fuzz", "three")], &[]);
        let list = format!("cargo +{NIGHTLY} fuzz list --fuzz-dir core/fuzz");
        assert_eq!(verdict, fail(&format!("core/fuzz: {list} failed: no")));
        let expected = [vec![list], fuzz_lines("pipeline/fuzz", &["three"], 45)].concat();
        assert_eq!(calls, expected);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn fuzz_counts_the_targets_and_passes_without_any() {
        let root = tree("no-target", &["core/Cargo.toml"]);
        let nothing = (pass("0 fuzz targets, 45 s each"), Vec::new());
        assert_eq!(fuzzed(&root, 45, &[], &[]), nothing);
        std::fs::remove_dir_all(&root).unwrap();
        let root = tree(
            "one-target",
            &["core/fuzz/Cargo.toml", "core/fuzz/seeds/one/a"],
        );
        let (verdict, calls) = fuzzed(&root, 7, &[("core/fuzz", "one")], &[]);
        assert_eq!(verdict, pass("1 fuzz target, 7 s each"));
        assert_eq!(calls, fuzz_lines("core/fuzz", &["one"], 7));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
