//! The path filters of the workflows, for the mutation stages of `verify --mutants`.
//!
//! On a PR, a workflow whose `pull_request` trigger has a `paths:` filter runs only when the PR
//! changes a path that one of its patterns matches. A mutation stage of such a workflow does the
//! same in `verify`: it runs only when the change touches one of those paths, and is skipped
//! otherwise. The patterns are read from the workflow when `verify` runs, never copied here.
//!
//! The change is the diff from the merge base of `HEAD` and the upstream of the Rust mutation step
//! ([`crate::verify::upstream`]) to the working tree: committed or not, with the new files that
//! `git add -N .` shows and the untracked files that git does not ignore. A rename counts as both
//! of its paths. When the change cannot be read (no upstream), the stage runs, as it would without
//! a filter.
//!
//! The patterns take only the forms the workflows use: a path, which matches that path alone, and
//! `<directory>/**`, which matches every path under the directory. A pattern with any other
//! special character of GitHub's filters (`*`, `?`, `+`, `[`, `]`, `!`, `\`) or a brace fails the
//! stage, rather than a guess at what GitHub would do.

use std::path::Path;

use crate::verify::{Verdict, Workflow, git_output};

/// The paths a branch changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The commit the change starts from: the merge base of `HEAD` and the upstream.
    pub base: String,
    /// The paths it touches, from the root of the repository.
    pub paths: Vec<String>,
}

/// What the path filter of a workflow makes of its stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// The stage runs. The reason, when the workflow has a filter but the change is unknown.
    Run(Option<String>),
    /// The stage does not run: the note says which patterns the change missed, since which base.
    Skip(String),
}

/// What the `paths:` filter of the `pull_request` trigger of `workflow`, a workflow file, makes of
/// its stage for `change`: it runs when the workflow has no filter, when a path of the change
/// matches a pattern, or when the change is unknown (its error is the reason); it is skipped
/// otherwise.
///
/// # Errors
///
/// When the workflow cannot be read, or a pattern has a form this module does not support,
/// whatever the change.
pub fn decide(workflow: &str, change: &Result<Change, String>) -> Result<Decision, String> {
    let paths = crate::workflow::read(workflow)?.paths;
    let patterns = paths
        .iter()
        .map(|pattern| Pattern::read(pattern))
        .collect::<Result<Vec<_>, _>>()?;
    if patterns.is_empty() {
        return Ok(Decision::Run(None));
    }
    let change = match change {
        Ok(change) => change,
        Err(reason) => return Ok(Decision::Run(Some(reason.clone()))),
    };
    let touched = change
        .paths
        .iter()
        .any(|path| patterns.iter().any(|pattern| pattern.matches(path)));
    Ok(if touched {
        Decision::Run(None)
    } else {
        Decision::Skip(format!(
            "nothing under {} changed since {}",
            paths.join(", "),
            change.base
        ))
    })
}

/// A pattern of a filter of paths, in one of the forms this module supports.
enum Pattern<'a> {
    /// A path, which matches that path alone.
    File(&'a str),
    /// `<directory>/**`, which matches every path under the directory.
    Under(&'a str),
}

/// The characters of GitHub's filter patterns, but the `**` of [`Pattern::Under`], and braces.
const SPECIAL: [char; 9] = ['*', '?', '+', '[', ']', '!', '\\', '{', '}'];

impl<'a> Pattern<'a> {
    fn read(pattern: &'a str) -> Result<Self, String> {
        let read = match pattern.strip_suffix("/**") {
            Some(directory) => Pattern::Under(directory),
            None => Pattern::File(pattern),
        };
        let (Pattern::File(path) | Pattern::Under(path)) = read;
        if path.is_empty() || path.contains(SPECIAL) {
            return Err(format!(
                "unsupported pattern in on.pull_request.paths: {pattern:?}"
            ));
        }
        Ok(read)
    }

    fn matches(&self, path: &str) -> bool {
        match self {
            Pattern::File(file) => path == *file,
            Pattern::Under(directory) => path
                .strip_prefix(directory)
                .is_some_and(|rest| rest.starts_with('/')),
        }
    }
}

/// The change of the repository at `dir` since the merge base of `HEAD` and `upstream`.
///
/// # Errors
///
/// When git fails, as without `upstream`; the reason carries its first stderr line.
pub fn change(dir: &Path, upstream: &str) -> Result<Change, String> {
    let base = git_output(dir, &["merge-base", "HEAD", upstream])?
        .trim()
        .to_owned();
    // Whatever the user's git config says about colours, renames, relative paths or quoting.
    let diff = git_output(
        dir,
        &[
            "diff",
            "--no-color",
            "--name-only",
            "--no-renames",
            "--no-relative",
            "-z",
            &base,
            "--",
        ],
    )?;
    let untracked = git_output(dir, &["ls-files", "--others", "--exclude-standard", "-z"])?;
    let paths = diff
        .split('\0')
        .chain(untracked.split('\0'))
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
        .collect();
    Ok(Change { base, paths })
}

/// The verdict of a stage of `workflow` that does not run, in the repository at `dir`, for the
/// change since the merge base of `HEAD` and `upstream`: a skip when the change misses its path
/// filter, a failure when the filter cannot be read. `None` when the stage runs; without a base,
/// stderr says why.
#[must_use]
pub fn skip(dir: &Path, workflow: Workflow, upstream: &str) -> Option<Verdict> {
    let file = Path::new(".github/workflows").join(workflow.file());
    let text = match std::fs::read_to_string(dir.join(&file)) {
        Ok(text) => text,
        Err(error) => {
            let note = format!("could not read {}: {error}", file.display());
            return Some(Verdict::Fail(Some(note)));
        }
    };
    match decide(&text, &change(dir, upstream)) {
        Ok(Decision::Run(None)) => None,
        Ok(Decision::Run(Some(reason))) => {
            eprintln!(
                "{}: the stage runs without its filter of paths: {reason}",
                file.display()
            );
            None
        }
        Ok(Decision::Skip(note)) => Some(Verdict::Skip(note)),
        Err(reason) => Some(Verdict::Fail(Some(format!("{}: {reason}", file.display())))),
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use super::{Change, Decision, change, decide, skip};
    use crate::verify::{Verdict, Workflow};

    const GATE_MUTATION_YML: &str = include_str!("../../.github/workflows/gate-mutation.yml");
    const DESIGN_YML: &str = include_str!("../../.github/workflows/design.yml");
    const WEB_YML: &str = include_str!("../../.github/workflows/web.yml");
    const RUST_YML: &str = include_str!("../../.github/workflows/rust.yml");

    /// A workflow that runs on a change of `lane/` or of `lane.json`.
    const LANE: &str = "on:\n  pull_request:\n    paths:\n      - \"lane/**\"\n      - lane.json\n";

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|item| (*item).to_owned()).collect()
    }

    /// A change of `paths` since `0123abc`.
    fn change_of(paths: &[&str]) -> Change {
        Change {
            base: "0123abc".to_owned(),
            paths: strings(paths),
        }
    }

    fn runs(workflow: &str, paths: &[&str]) -> bool {
        decide(workflow, &Ok(change_of(paths))) == Ok(Decision::Run(None))
    }

    fn skipped(workflow: &str, paths: &[&str]) -> bool {
        matches!(
            decide(workflow, &Ok(change_of(paths))),
            Ok(Decision::Skip(_))
        )
    }

    #[test]
    fn a_change_only_under_web_skips_the_mutation_of_the_gate_and_of_design() {
        // The lockfile and the Stryker config of web/ are not those of the root.
        let web = [
            "web/src/main.ts",
            "web/package.json",
            "web/package-lock.json",
            "web/stryker.config.mjs",
        ];
        assert!(skipped(GATE_MUTATION_YML, &web));
        assert!(skipped(DESIGN_YML, &web));
        assert!(runs(WEB_YML, &web));
    }

    #[test]
    fn a_change_to_a_script_of_scripts_ci_runs_the_mutation_of_the_gate() {
        assert!(runs(GATE_MUTATION_YML, &["scripts/ci/x.mjs"]));
        // One path of the change is enough, however deep.
        assert!(runs(
            GATE_MUTATION_YML,
            &["web/a.ts", "scripts/ci/tests/deep/x.test.mjs", "docs/x.md"]
        ));
        assert!(skipped(DESIGN_YML, &["scripts/ci/x.mjs"]));
        // The audit script is in the filter of the three.
        for workflow in [GATE_MUTATION_YML, DESIGN_YML, WEB_YML] {
            assert!(runs(workflow, &["scripts/ci/npm-audit.mjs"]));
        }
    }

    #[test]
    fn a_change_to_its_own_workflow_runs_each_mutation_stage() {
        for (workflow, file) in [
            (GATE_MUTATION_YML, "gate-mutation.yml"),
            (DESIGN_YML, "design.yml"),
            (WEB_YML, "web.yml"),
        ] {
            let own = format!(".github/workflows/{file}");
            assert!(runs(workflow, &[&own]), "{file}");
            assert!(skipped(workflow, &[".github/workflows/rust.yml"]), "{file}");
        }
    }

    #[test]
    fn a_directory_takes_every_path_under_it_and_a_file_that_file_alone() {
        for path in ["lane/a", "lane/a/b/c.mjs", "lane/.hidden", "lane.json"] {
            assert!(runs(LANE, &[path]), "{path}");
        }
        for path in [
            "lane",
            "lanes/a",
            "x/lane/a",
            "Lane/a",
            "lane.json.bak",
            "x/lane.json",
            "lane.jso",
        ] {
            assert!(skipped(LANE, &[path]), "{path}");
        }
    }

    #[test]
    fn a_skip_names_the_patterns_and_the_base() {
        let skip = Ok(Decision::Skip(
            "nothing under lane/**, lane.json changed since 0123abc".to_owned(),
        ));
        assert_eq!(
            decide(LANE, &Ok(change_of(&["docs/a.md", "lanes/b"]))),
            skip
        );
        // No path changed at all.
        assert_eq!(decide(LANE, &Ok(change_of(&[]))), skip);
    }

    #[test]
    fn a_pattern_of_another_form_fails_whatever_the_change() {
        for pattern in [
            "**/*.rs",
            "*.md",
            "lane/*",
            "lane/**/x.mjs",
            "lane/**/",
            "**",
            "/**",
            "!lane/**",
            "lane/?.mjs",
            "lane+",
            "lane/[ab].mjs",
            "lane/a]",
            "lane/\\*",
            "lane/{a,b}",
            "",
        ] {
            // After a pattern that matches the change: the form fails before any match.
            let workflow = format!(
                "on:\n  pull_request:\n    paths:\n      - lane.json\n      - '{pattern}'\n"
            );
            for change in [
                Ok(change_of(&["lane.json"])),
                Ok(change_of(&["docs/a.md"])),
                Err("no base".to_owned()),
            ] {
                assert_eq!(
                    decide(&workflow, &change),
                    Err(format!(
                        "unsupported pattern in on.pull_request.paths: {pattern:?}"
                    )),
                    "{pattern}"
                );
            }
        }
    }

    #[test]
    fn without_a_base_every_filtered_stage_runs_and_says_why() {
        let reason = "git merge-base HEAD origin/main failed: fatal: Not a valid object name";
        for workflow in [GATE_MUTATION_YML, DESIGN_YML, WEB_YML, LANE] {
            assert_eq!(
                decide(workflow, &Err(reason.to_owned())),
                Ok(Decision::Run(Some(reason.to_owned())))
            );
        }
    }

    #[test]
    fn a_workflow_without_a_filter_of_paths_runs_whatever_the_change() {
        for workflow in [
            RUST_YML,
            "on:\n  pull_request:\n    types: [opened]\n",
            "on:\n  push:\n    paths: [lane.json]\n",
        ] {
            for change in [
                Ok(change_of(&[])),
                Ok(change_of(&["docs/a.md"])),
                Err("no base".to_owned()),
            ] {
                assert_eq!(
                    decide(workflow, &change),
                    Ok(Decision::Run(None)),
                    "{workflow}"
                );
            }
        }
    }

    #[test]
    fn a_workflow_that_cannot_be_read_fails() {
        assert_eq!(
            decide(
                "on:\n  pull_request:\n    paths: lane.json\n",
                &Ok(change_of(&[]))
            ),
            Err("on.pull_request.paths is not a list".to_owned())
        );
        assert!(decide("on: [\n", &Ok(change_of(&[]))).is_err());
    }

    /// Runs git in `dir`, away from the configuration of the machine, and returns its stdout.
    fn git(dir: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .current_dir(dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args([
                "-c",
                "user.name=xtask",
                "-c",
                "user.email=xtask@example.invalid",
            ])
            .args(args)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "git {args:?}: {stderr}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn write(dir: &Path, path: &str, content: &str) {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    /// A repository of its own, and the commit where its branch left `origin/main`. Its workflows:
    /// `gate-mutation.yml` filters [`LANE`], `design.yml` a pattern of another form, `rust.yml`
    /// nothing; `web.yml` is missing. `origin/main` went on after the branch left it, with
    /// `ahead.txt`. The branch committed `committed.txt`, then, without a commit: changed
    /// `tracked.txt`, renamed `old.txt`, deleted `deleted.txt`, added `new dir/é.txt` with
    /// `git add -N`, and left `untracked.txt` untracked and `ignored.log` ignored.
    fn repository(name: &str) -> (PathBuf, String) {
        let dir =
            std::env::temp_dir().join(format!("xtask-path-filter-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q"]);
        write(&dir, ".github/workflows/gate-mutation.yml", LANE);
        write(
            &dir,
            ".github/workflows/design.yml",
            "on:\n  pull_request:\n    paths:\n      - \"lane/*.mjs\"\n",
        );
        write(&dir, ".github/workflows/rust.yml", "on:\n  pull_request:\n");
        for file in ["tracked.txt", "old.txt", "deleted.txt", "kept.txt"] {
            write(&dir, file, file);
        }
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "-m", "base"]);
        let base = git(&dir, &["rev-parse", "HEAD"]).trim().to_owned();
        write(&dir, "ahead.txt", "ahead");
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "-m", "ahead"]);
        git(&dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
        git(&dir, &["reset", "-q", "--hard", &base]);
        write(&dir, "committed.txt", "committed");
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "-m", "branch"]);
        write(&dir, "tracked.txt", "changed");
        git(&dir, &["mv", "old.txt", "renamed.txt"]);
        git(&dir, &["rm", "-q", "deleted.txt"]);
        write(&dir, "new dir/é.txt", "new");
        git(&dir, &["add", "-N", "new dir/é.txt"]);
        write(&dir, "untracked.txt", "untracked");
        write(&dir, ".git/info/exclude", "*.log\n");
        write(&dir, "ignored.log", "ignored");
        (dir, base)
    }

    #[test]
    fn change_lists_every_path_touched_since_the_merge_base_committed_or_not() {
        let (dir, base) = repository("change");
        let found = change(&dir, "origin/main");
        std::fs::remove_dir_all(&dir).unwrap();
        let mut found = found.unwrap();
        found.paths.sort();
        assert_eq!(
            found,
            Change {
                base,
                paths: strings(&[
                    "committed.txt",
                    "deleted.txt",
                    "new dir/é.txt",
                    "old.txt",
                    "renamed.txt",
                    "tracked.txt",
                    "untracked.txt",
                ]),
            }
        );
    }

    #[test]
    fn change_fails_with_the_git_reason_without_the_upstream() {
        let (dir, _) = repository("no-upstream");
        let found = change(&dir, "origin/nope");
        std::fs::remove_dir_all(&dir).unwrap();
        let reason = found.unwrap_err();
        assert!(
            reason.starts_with("git merge-base HEAD origin/nope failed: "),
            "{reason}"
        );
    }

    #[test]
    fn skip_reads_the_filter_of_the_workflow_in_the_repository() {
        let (dir, base) = repository("skip");
        let missed = skip(&dir, Workflow::GateMutation, "origin/main");
        let unsupported = skip(&dir, Workflow::Design, "origin/main");
        let unfiltered = skip(&dir, Workflow::Rust, "origin/main");
        let missing = skip(&dir, Workflow::Web, "origin/main");
        let no_base = skip(&dir, Workflow::GateMutation, "origin/nope");
        // An untracked file under the filter.
        write(&dir, "lane/x.mjs", "x");
        let touched = skip(&dir, Workflow::GateMutation, "origin/main");
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            missed,
            Some(Verdict::Skip(format!(
                "nothing under lane/**, lane.json changed since {base}"
            )))
        );
        assert_eq!(
            unsupported,
            Some(Verdict::Fail(Some(
                ".github/workflows/design.yml: unsupported pattern in on.pull_request.paths: \
                 \"lane/*.mjs\""
                    .to_owned()
            )))
        );
        assert_eq!(unfiltered, None);
        match missing {
            Some(Verdict::Fail(Some(note))) => assert!(
                note.starts_with("could not read .github/workflows/web.yml: "),
                "{note}"
            ),
            other => panic!("expected a failure with a note, got {other:?}"),
        }
        assert_eq!(no_base, None);
        assert_eq!(touched, None);
    }
}
