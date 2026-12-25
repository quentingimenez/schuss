//! The path filters of the workflows, for the mutation stages of `verify --mutants`.
//!
//! On a PR, a workflow whose `pull_request` trigger has a `paths:` filter runs only when the PR
//! changes a path that one of its patterns matches. A mutation stage of such a workflow does the
//! same in `verify`: it runs only when the change touches one of those paths, and is skipped
//! otherwise. The patterns are read from the workflow when `verify` runs, never copied here.
//! GitHub reads the workflow of the merge of the PR with its base: the patterns of the working
//! tree count, and those of the upstream of the Rust mutation step ([`crate::verify::upstream`])
//! too. When the upstream version cannot be read, the stage runs. It runs too when another trigger
//! runs the workflow without the filter: any but a manual run and a push to `main`, which do not
//! run on a PR.
//!
//! The change is every path that differs from the merge base of `HEAD` and the upstream, in the
//! working tree, in `HEAD` or in the index, with the new files that `git add -N .` shows and the
//! untracked files that git does not ignore: a change undone in one of them alone still counts. A
//! rename counts as both of its paths. When the change cannot be read (no upstream), the stage
//! runs, as it would without a filter.
//!
//! The patterns take only the forms the workflows use: a path, which matches that path alone, and
//! `<directory>/**`, which matches every path under the directory. A pattern with any other
//! special character of GitHub's filters (`*`, `?`, `+`, `[`, `]`, `!`, `\`) or a brace fails the
//! stage, rather than a guess at what GitHub would do. So does a path that git would not write: a
//! leading `./` or `/`, `//`, a trailing `/`, a `.` or `..` name, or a space at either end.

use std::path::Path;

use crate::verify::{Verdict, Workflow, git_output};

/// The paths a branch changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The commit the change starts from: the merge base of `HEAD` and the upstream.
    pub base: String,
    /// The paths it touches, from the root of the repository, sorted, each once.
    pub paths: Vec<String>,
}

/// What the path filter of a workflow makes of its stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// The stage runs. The reason, when the workflow has a filter that cannot be applied.
    Run(Option<String>),
    /// The stage does not run: the note says which patterns the change missed, since which base.
    Skip(String),
}

/// What the `paths:` filter of the `pull_request` trigger makes of a stage for `change`, with
/// `workflow` the text of the working tree and `upstream` the one of the upstream. The stage runs
/// when either version has no filter, when a path of the change matches a pattern of either, or
/// when the change or the upstream version is unknown (its error is the reason); it is skipped
/// otherwise.
///
/// # Errors
///
/// When a version cannot be read, or a pattern has a form this module does not support, whatever
/// the change.
pub fn decide(
    workflow: &str,
    upstream: &Result<String, String>,
    change: &Result<Change, String>,
) -> Result<Decision, String> {
    let tree = filter(workflow)?;
    let upstream = match upstream {
        Ok(text) => Ok(filter(text)?),
        Err(reason) => Err(reason),
    };
    let mut patterns = match tree {
        Filter::Paths(patterns) => patterns,
        Filter::Nothing(reason) => return Ok(Decision::Run(reason)),
    };
    let change = match change {
        Ok(change) => change,
        Err(reason) => return Ok(Decision::Run(Some(reason.clone()))),
    };
    match upstream {
        Err(reason) => return Ok(Decision::Run(Some(reason.clone()))),
        Ok(Filter::Nothing(reason)) => return Ok(Decision::Run(reason)),
        Ok(Filter::Paths(paths)) => {
            for pattern in paths {
                if !patterns.contains(&pattern) {
                    patterns.push(pattern);
                }
            }
        }
    }
    let touched = change
        .paths
        .iter()
        .any(|path| patterns.iter().any(|pattern| matches(pattern, path)));
    Ok(if touched {
        Decision::Run(None)
    } else {
        Decision::Skip(format!(
            "nothing under {} changed since {}",
            patterns.join(", "),
            change.base
        ))
    })
}

/// What a version of a workflow filters.
enum Filter {
    /// The patterns of `on.pull_request.paths`, checked.
    Paths(Vec<String>),
    /// Nothing: the stage runs whatever the change. The reason, when the workflow has a filter that
    /// another trigger bypasses.
    Nothing(Option<String>),
}

/// The filter of `workflow`, each pattern checked.
fn filter(workflow: &str) -> Result<Filter, String> {
    let workflow = crate::workflow::read(workflow)?;
    for pattern in &workflow.paths {
        check(pattern)?;
    }
    if workflow.paths.is_empty() {
        return Ok(Filter::Nothing(None));
    }
    // A manual run, or a push to main alone, does not run the workflow on a PR.
    let bypass = workflow.events.iter().find(|event| match event.as_str() {
        "pull_request" | "workflow_dispatch" => false,
        "push" => workflow.push != ["branches"] || workflow.branches != ["main"],
        _ => true,
    });
    Ok(match bypass {
        Some(event) => Filter::Nothing(Some(format!("on.{event} also triggers the workflow"))),
        None => Filter::Paths(workflow.paths),
    })
}

/// The characters of GitHub's filter patterns, but the `**` of `<directory>/**`, and braces.
const SPECIAL: [char; 9] = ['*', '?', '+', '[', ']', '!', '\\', '{', '}'];

/// Checks that `pattern` has a form this module supports: a path, or `<directory>/**`, the path
/// written as git writes it, from the root, so that comparing them as they are is right.
fn check(pattern: &str) -> Result<(), String> {
    let path = pattern.strip_suffix("/**").unwrap_or(pattern);
    let canonical =
        path.trim() == path && path.split('/').all(|name| !matches!(name, "" | "." | ".."));
    if !canonical || path.contains(SPECIAL) {
        return Err(format!(
            "unsupported pattern in on.pull_request.paths: {pattern:?}"
        ));
    }
    Ok(())
}

/// Whether `pattern`, checked, matches `path`: that path itself, or a path under `<directory>/**`.
fn matches(pattern: &str, path: &str) -> bool {
    match pattern.strip_suffix("/**") {
        Some(directory) => path
            .strip_prefix(directory)
            .is_some_and(|rest| rest.starts_with('/')),
        None => path == pattern,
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
    let diff = [
        "diff",
        "--no-color",
        "--name-only",
        "--no-renames",
        "--no-relative",
        "-z",
    ];
    // The working tree, HEAD and the index: a change undone in one of them alone is still in
    // another, which a push or a commit would carry.
    let lists = [
        git_output(dir, &[&diff[..], &[base.as_str(), "--"]].concat())?,
        git_output(dir, &[&diff[..], &[base.as_str(), "HEAD", "--"]].concat())?,
        git_output(
            dir,
            &[&diff[..], &["--cached", base.as_str(), "--"]].concat(),
        )?,
        git_output(dir, &["ls-files", "--others", "--exclude-standard", "-z"])?,
    ];
    let mut paths: Vec<String> = lists
        .iter()
        .flat_map(|list| list.split('\0'))
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
        .collect();
    paths.sort();
    paths.dedup();
    Ok(Change { base, paths })
}

/// The verdict of a stage of `workflow` that does not run, in the repository at `dir`, for the
/// change since the merge base of `HEAD` and `upstream`: a skip when the change misses the path
/// filter of the workflow in the working tree and in `upstream`, a failure when a filter cannot be
/// read. `None` when the stage runs; when a filter cannot be applied, stderr says why.
#[must_use]
pub fn skip(dir: &Path, workflow: Workflow, upstream: &str) -> Option<Verdict> {
    let file = format!(".github/workflows/{}", workflow.file());
    let text = match std::fs::read_to_string(dir.join(&file)) {
        Ok(text) => text,
        Err(error) => {
            return Some(Verdict::Fail(Some(format!(
                "could not read {file}: {error}"
            ))));
        }
    };
    let change = change(dir, upstream);
    // GitHub reads the workflow of the merge of the PR with its base.
    let merged = git_output(dir, &["show", &format!("{upstream}:{file}")]);
    match decide(&text, &merged, &change) {
        Ok(Decision::Run(None)) => None,
        Ok(Decision::Run(Some(reason))) => {
            eprintln!("{file}: the stage runs without its filter of paths: {reason}");
            None
        }
        Ok(Decision::Skip(note)) => Some(Verdict::Skip(note)),
        Err(reason) => Some(Verdict::Fail(Some(format!("{file}: {reason}")))),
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
    const STYLE_YML: &str = include_str!("../../.github/workflows/style.yml");
    const WEB_YML: &str = include_str!("../../.github/workflows/web.yml");
    const RUST_YML: &str = include_str!("../../.github/workflows/rust.yml");

    /// A workflow that runs on a change of `lane/` or of `lane.json`.
    const LANE: &str = "on:\n  pull_request:\n    paths:\n      - \"lane/**\"\n      - lane.json\n";

    /// [`LANE`], as the upstream widened it to `committed.txt`.
    const WIDER: &str = concat!(
        "on:\n  pull_request:\n    paths:\n      - \"lane/**\"\n      - lane.json\n",
        "      - committed.txt\n"
    );

    /// A workflow that runs on a change of `gone/`.
    const GONE: &str = "on:\n  pull_request:\n    paths:\n      - \"gone/**\"\n";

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

    /// [`decide`], for a workflow that the upstream has the same.
    fn decide_on(workflow: &str, change: &Result<Change, String>) -> Result<Decision, String> {
        decide(workflow, &Ok(workflow.to_owned()), change)
    }

    fn runs(workflow: &str, paths: &[&str]) -> bool {
        decide_on(workflow, &Ok(change_of(paths))) == Ok(Decision::Run(None))
    }

    fn skipped(workflow: &str, paths: &[&str]) -> bool {
        matches!(
            decide_on(workflow, &Ok(change_of(paths))),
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
        assert!(skipped(STYLE_YML, &web));
        assert!(runs(WEB_YML, &web));
    }

    #[test]
    fn the_mutation_of_style_runs_on_a_change_of_style_or_of_what_it_reads_alone() {
        // What style/ reads outside itself: the built tokens of design/, the bundle schema, the
        // levels of the difficulties, the reference resort, and the audit of its lockfile.
        for path in [
            "style/style.mjs",
            "style/tests/style.test.mjs",
            "style/package-lock.json",
            "design/dist/schuss-theme.css",
            "design/color.mjs",
            "contracts/bundle.schema.json",
            "contracts/README.md",
            "fixtures/pralouvet-1850/bundle.json",
            "scripts/ci/npm-audit-allow-style.json",
        ] {
            assert!(runs(STYLE_YML, &[path]), "{path}");
        }
        // The sources of design/ reach style/ only through design/dist/; another resort, another
        // contract or another lane does not reach it.
        for path in [
            "design/tokens.json",
            "design/package.json",
            "fixtures/other/bundle.json",
            "contracts/api.openapi.yaml",
            "web/src/main.ts",
            "core/src/lib.rs",
            "scripts/ci/npm-audit-allow-design.json",
        ] {
            assert!(skipped(STYLE_YML, &[path]), "{path}");
        }
        // A change of the sources of style/ alone runs no other mutation stage: that of android
        // follows style/dist alone (xtask/tests/cli.rs).
        for workflow in [GATE_MUTATION_YML, DESIGN_YML, WEB_YML] {
            assert!(skipped(workflow, &["style/style.mjs"]));
        }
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
        // The audit script is in the filter of the four.
        for workflow in [GATE_MUTATION_YML, DESIGN_YML, STYLE_YML, WEB_YML] {
            assert!(runs(workflow, &["scripts/ci/npm-audit.mjs"]));
        }
    }

    #[test]
    fn a_change_to_its_own_workflow_runs_each_mutation_stage() {
        for (workflow, file) in [
            (GATE_MUTATION_YML, "gate-mutation.yml"),
            (DESIGN_YML, "design.yml"),
            (STYLE_YML, "style.yml"),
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
            decide_on(LANE, &Ok(change_of(&["docs/a.md", "lanes/b"]))),
            skip
        );
        // No path changed at all.
        assert_eq!(decide_on(LANE, &Ok(change_of(&[]))), skip);
    }

    /// Asserts that `pattern`, after a pattern that matches the change, fails whatever the change:
    /// the form fails before any match.
    fn fails_whatever_the_change(pattern: &str) {
        let workflow =
            format!("on:\n  pull_request:\n    paths:\n      - lane.json\n      - '{pattern}'\n");
        for change in [
            Ok(change_of(&["lane.json"])),
            Ok(change_of(&["docs/a.md"])),
            Err("no base".to_owned()),
        ] {
            assert_eq!(
                decide_on(&workflow, &change),
                Err(format!(
                    "unsupported pattern in on.pull_request.paths: {pattern:?}"
                )),
                "{pattern}"
            );
        }
    }

    #[test]
    fn a_pattern_that_is_not_canonical_fails_whatever_the_change() {
        // GitHub compares a path from the root as git writes it: these would never match.
        for pattern in [
            "./lane.json",
            "./lane/**",
            "/lane.json",
            "/lane/**",
            "lane//a",
            "lane//**",
            "lane/",
            "lane/a/",
            ".",
            "..",
            "lane/./a",
            "lane/../lane.json",
            "../lane/**",
            "lane/..",
            " lane.json",
            "lane.json ",
            " lane/**",
            "lane/** ",
            "\tlane.json",
        ] {
            fails_whatever_the_change(pattern);
        }
        // A dot that starts or ends a name, or a space inside a path, is canonical.
        let odd = concat!(
            "on:\n  pull_request:\n    paths:\n      - .github/a.yml\n      - 'new dir/**'\n",
            "      - lane..json\n      - lane./**\n"
        );
        for path in [".github/a.yml", "new dir/x", "lane..json", "lane./x"] {
            assert!(runs(odd, &[path]), "{path}");
        }
        assert!(skipped(odd, &["github/a.yml", "new/x", "lane.json"]));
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
            fails_whatever_the_change(pattern);
        }
    }

    #[test]
    fn without_a_base_every_filtered_stage_runs_and_says_why() {
        let reason = "git merge-base HEAD origin/main failed: fatal: Not a valid object name";
        for workflow in [GATE_MUTATION_YML, DESIGN_YML, STYLE_YML, WEB_YML, LANE] {
            assert_eq!(
                decide_on(workflow, &Err(reason.to_owned())),
                Ok(Decision::Run(Some(reason.to_owned())))
            );
        }
        // The upstream version cannot be read either: the reason is the one of the base.
        assert_eq!(
            decide(
                LANE,
                &Err("no upstream".to_owned()),
                &Err(reason.to_owned())
            ),
            Ok(Decision::Run(Some(reason.to_owned())))
        );
    }

    #[test]
    fn a_filter_that_the_upstream_widened_runs_the_stage_as_the_merge_on_github_does() {
        // GitHub reads the workflow of the merge with the upstream: what either version filters
        // counts.
        let committed = Ok(change_of(&["committed.txt"]));
        assert_eq!(
            decide(LANE, &Ok(WIDER.to_owned()), &committed),
            Ok(Decision::Run(None))
        );
        assert_eq!(
            decide(WIDER, &Ok(LANE.to_owned()), &committed),
            Ok(Decision::Run(None))
        );
        assert_eq!(
            decide(LANE, &Ok(WIDER.to_owned()), &Ok(change_of(&["docs/a.md"]))),
            Ok(Decision::Skip(
                "nothing under lane/**, lane.json, committed.txt changed since 0123abc".to_owned()
            ))
        );
        // An upstream version without a filter runs the stage whatever the change.
        assert_eq!(
            decide(
                LANE,
                &Ok(RUST_YML.to_owned()),
                &Ok(change_of(&["docs/a.md"]))
            ),
            Ok(Decision::Run(None))
        );
    }

    #[test]
    fn an_upstream_workflow_that_cannot_be_read_runs_the_stage_and_says_why() {
        let reason = "git show origin/main:.github/workflows/x.yml failed: fatal: no such path";
        assert_eq!(
            decide(
                LANE,
                &Err(reason.to_owned()),
                &Ok(change_of(&["docs/a.md"]))
            ),
            Ok(Decision::Run(Some(reason.to_owned())))
        );
        // A pattern of another form in the upstream version fails, as in the working tree.
        let other = "on:\n  pull_request:\n    paths: ['*.md']\n".to_owned();
        assert_eq!(
            decide(LANE, &Ok(other), &Ok(change_of(&[]))),
            Err("unsupported pattern in on.pull_request.paths: \"*.md\"".to_owned())
        );
    }

    #[test]
    fn a_manual_run_or_a_push_to_main_leaves_the_filter_to_the_pull_request() {
        // Neither runs the workflow on a PR.
        for other in [
            "  workflow_dispatch:\n",
            "  push:\n    branches: [main]\n",
            "  push:\n    branches:\n      - main\n  workflow_dispatch:\n",
        ] {
            let workflow = format!("{LANE}{other}");
            assert!(skipped(&workflow, &["docs/a.md"]), "{other}");
            assert!(runs(&workflow, &["lane.json"]), "{other}");
        }
    }

    #[test]
    fn another_trigger_runs_the_stage_without_its_filter_and_says_why() {
        let change = Ok(change_of(&["docs/a.md"]));
        for (other, event) in [
            // A push to any branch, or to a branch of a PR, whatever its paths.
            ("  push:\n", "push"),
            ("  push:\n    branches: [dev]\n", "push"),
            ("  push:\n    branches: [main, dev]\n", "push"),
            (
                "  push:\n    branches: [main]\n    paths: [lane.json]\n",
                "push",
            ),
            ("  push:\n    branches-ignore: [dev]\n", "push"),
            ("  merge_group:\n", "merge_group"),
            ("  pull_request_target:\n", "pull_request_target"),
            (
                "  workflow_dispatch:\n  schedule:\n    - cron: '0 3 * * *'\n",
                "schedule",
            ),
        ] {
            let workflow = format!("{LANE}{other}");
            let why = Ok(Decision::Run(Some(format!(
                "on.{event} also triggers the workflow"
            ))));
            assert_eq!(decide_on(&workflow, &change), why, "{other}");
            // In the upstream version alone, as in the working tree alone.
            assert_eq!(decide(LANE, &Ok(workflow.clone()), &change), why, "{other}");
            assert_eq!(
                decide(&workflow, &Ok(LANE.to_owned()), &change),
                why,
                "{other}"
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
                    decide_on(workflow, &change),
                    Ok(Decision::Run(None)),
                    "{workflow}"
                );
            }
        }
    }

    #[test]
    fn a_workflow_that_cannot_be_read_fails() {
        assert_eq!(
            decide_on(
                "on:\n  pull_request:\n    paths: lane.json\n",
                &Ok(change_of(&[]))
            ),
            Err("on.pull_request.paths is not a list".to_owned())
        );
        assert!(decide_on("on: [\n", &Ok(change_of(&[]))).is_err());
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

    /// A repository of its own, and the commit where its branch left `origin/main`.
    ///
    /// Its workflows: `ffi.yml` and `gate-mutation.yml` filter [`LANE`], `repo.yml` [`GONE`],
    /// `design.yml` a pattern of another form, `rust.yml` nothing; `web.yml` is missing.
    /// `origin/old` is the commit before them. `origin/main` went on after the branch left it:
    /// `ahead.txt`, and `gate-mutation.yml` widened to [`WIDER`].
    ///
    /// The branch committed `committed.txt`, `gone/head.mjs` and `gone/undone.mjs`. Then, without
    /// a commit, it changed `tracked.txt`, renamed `old.txt`, deleted `deleted.txt`, added
    /// `new dir/é.txt` with `git add -N`, deleted `gone/head.mjs` with `git rm`, deleted
    /// `gone/undone.mjs` from the working tree alone, staged `gone/staged.mjs` then deleted it from
    /// the working tree, and left `untracked.txt` untracked and `ignored.log` ignored.
    fn repository(name: &str) -> (PathBuf, String) {
        let dir =
            std::env::temp_dir().join(format!("xtask-path-filter-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q"]);
        write(&dir, "kept.txt", "kept");
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "-m", "root"]);
        git(&dir, &["update-ref", "refs/remotes/origin/old", "HEAD"]);
        for (file, workflow) in [
            ("ffi.yml", LANE),
            ("gate-mutation.yml", LANE),
            ("repo.yml", GONE),
            (
                "design.yml",
                "on:\n  pull_request:\n    paths:\n      - \"lane/*.mjs\"\n",
            ),
            ("rust.yml", "on:\n  pull_request:\n"),
        ] {
            write(&dir, &format!(".github/workflows/{file}"), workflow);
        }
        for file in ["tracked.txt", "old.txt", "deleted.txt"] {
            write(&dir, file, file);
        }
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "-m", "base"]);
        let base = git(&dir, &["rev-parse", "HEAD"]).trim().to_owned();
        write(&dir, "ahead.txt", "ahead");
        write(&dir, ".github/workflows/gate-mutation.yml", WIDER);
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "-m", "ahead"]);
        git(&dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
        git(&dir, &["reset", "-q", "--hard", &base]);
        for file in ["committed.txt", "gone/head.mjs", "gone/undone.mjs"] {
            write(&dir, file, file);
        }
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-q", "-m", "branch"]);
        write(&dir, "tracked.txt", "changed");
        git(&dir, &["mv", "old.txt", "renamed.txt"]);
        git(&dir, &["rm", "-q", "deleted.txt", "gone/head.mjs"]);
        write(&dir, "new dir/é.txt", "new");
        git(&dir, &["add", "-N", "new dir/é.txt"]);
        std::fs::remove_file(dir.join("gone/undone.mjs")).unwrap();
        write(&dir, "gone/staged.mjs", "staged");
        git(&dir, &["add", "gone/staged.mjs"]);
        std::fs::remove_file(dir.join("gone/staged.mjs")).unwrap();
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
                    // Only in HEAD, only in the index, and in both but not in the working tree.
                    "gone/head.mjs",
                    "gone/staged.mjs",
                    "gone/undone.mjs",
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
        let missed = skip(&dir, Workflow::Ffi, "origin/main");
        let widened = skip(&dir, Workflow::GateMutation, "origin/main");
        let undone = skip(&dir, Workflow::Repo, "origin/main");
        let unsupported = skip(&dir, Workflow::Design, "origin/main");
        let unfiltered = skip(&dir, Workflow::Rust, "origin/main");
        let missing = skip(&dir, Workflow::Web, "origin/main");
        let no_base = skip(&dir, Workflow::Ffi, "origin/nope");
        // The upstream has no workflow at all.
        let no_workflow = skip(&dir, Workflow::Ffi, "origin/old");
        // An untracked file under the filter.
        write(&dir, "lane/x.mjs", "x");
        let touched = skip(&dir, Workflow::Ffi, "origin/main");
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            missed,
            Some(Verdict::Skip(format!(
                "nothing under lane/**, lane.json changed since {base}"
            )))
        );
        // The upstream filters committed.txt, which the branch committed.
        assert_eq!(widened, None);
        // A change of gone/ committed or staged, though undone in the working tree.
        assert_eq!(undone, None);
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
        assert_eq!(no_workflow, None);
        assert_eq!(touched, None);
    }
}
