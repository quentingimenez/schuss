//! The fuzz workspaces of the lanes (docs/decisions/0008-fuzz-avant-la-vague-1.md).

use std::path::Path;

use crate::verify::Verdict;

/// The nightly toolchain of `cargo fuzz`.
pub const NIGHTLY: &str = "nightly-2026-12-15";

/// The fuzz workspaces under `root`.
///
/// # Errors
///
/// When `root` cannot be read.
pub fn workspaces(root: &Path) -> Result<Vec<String>, String> {
    todo!("{}", root.display())
}

/// Checks each fuzz workspace under `root`.
pub fn check(root: &Path, offline: bool, run: &mut dyn FnMut(&[String]) -> Verdict) -> Verdict {
    todo!("{} {offline} {:p}", root.display(), run)
}

/// Runs each target of each fuzz workspace under `root` for `seconds`.
pub fn fuzz(
    root: &Path,
    seconds: u32,
    list: &mut dyn FnMut(&[String]) -> Result<String, String>,
    run: &mut dyn FnMut(&[String]) -> Verdict,
) -> Verdict {
    todo!("{} {seconds} {:p} {:p}", root.display(), list, run)
}

/// `cargo xtask fuzz-check`.
#[must_use]
pub fn run_check(offline: bool) -> u8 {
    todo!("{offline}")
}

/// `cargo xtask fuzz`.
#[must_use]
pub fn run_fuzz(seconds: u32) -> u8 {
    todo!("{seconds}")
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
