//! A reader of GitHub Actions workflows, as far as `verify` and its tests need: the steps of
//! every job, the names set by `env:` blocks, and the `paths:` filter.
//!
//! It reads the block style the workflows of this repository use, line by line. What it does not
//! understand still comes out (a key of its own, an unknown action), so that a test can refuse
//! it rather than miss it.

/// One step of a job.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Step<'a> {
    /// `name:`, when the step has one.
    pub name: Option<&'a str>,
    /// `uses:`: the action, its pinned version and any trailing comment.
    pub uses: Option<&'a str>,
    /// `run:` written on one line.
    pub run: Option<&'a str>,
    /// True when `run:` is a block (`|` or `>`) rather than one line.
    pub block: bool,
    /// Every other key of the step, with the value written on the key's line.
    pub other: Vec<(&'a str, &'a str)>,
}

/// A line of YAML split into its indent, whether it starts a list item, and its content.
struct Line<'a> {
    /// Column of the first character after the indent.
    indent: usize,
    /// Column of the content: after `- ` when the line starts a list item.
    column: usize,
    /// True when the line starts a list item.
    item: bool,
    /// The text from `column` on.
    content: &'a str,
}

/// The lines that carry YAML: blank lines and comment lines are left out.
fn lines(workflow: &str) -> impl Iterator<Item = Line<'_>> {
    workflow.lines().filter_map(|line| {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return None;
        }
        let indent = line.len() - trimmed.len();
        let (item, content) = match trimmed.strip_prefix('-') {
            Some(rest) if rest.is_empty() || rest.starts_with(' ') => (true, rest.trim_start()),
            _ => (false, trimmed),
        };
        let column = line.len() - content.len();
        Some(Line {
            indent,
            column,
            item,
            content: content.trim_end(),
        })
    })
}

/// A `key: value` pair; the value is empty when the line holds only the key.
fn key_value(content: &str) -> (&str, &str) {
    match content.split_once(':') {
        Some((key, value)) => (key.trim(), value.trim()),
        None => (content, ""),
    }
}

/// The steps of every job, in order.
#[must_use]
pub fn steps(workflow: &str) -> Vec<Step<'_>> {
    let mut found = Vec::new();
    // The indent of the open `steps:` key, and the key column of the step being read.
    let mut block: Option<usize> = None;
    let mut key_column = None;
    for line in lines(workflow) {
        if let Some(indent) = block {
            let inside = line.indent > indent || (line.indent == indent && line.item);
            if !inside {
                block = None;
                key_column = None;
            } else if line.item && key_column.is_none_or(|column| line.indent <= column) {
                found.push(Step::default());
                key_column = Some(line.column);
                add_key(found.last_mut(), line.content);
                continue;
            } else if key_column == Some(line.indent) {
                add_key(found.last_mut(), line.content);
                continue;
            } else {
                continue;
            }
        }
        if !line.item && line.content == "steps:" {
            block = Some(line.indent);
        }
    }
    found
}

fn add_key<'a>(step: Option<&mut Step<'a>>, content: &'a str) {
    let Some(step) = step else { return };
    match key_value(content) {
        ("name", value) => step.name = Some(value),
        ("uses", value) => step.uses = Some(value),
        ("run", value) if value.is_empty() || value.starts_with(['|', '>']) => step.block = true,
        ("run", value) => step.run = Some(value),
        pair => step.other.push(pair),
    }
}

/// The names that the `env:` blocks of the workflow set, at any level, in order. An `env:`
/// written on one line comes out whole, as one name, so that a test refuses it.
#[must_use]
pub fn env_names(workflow: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut block: Option<(usize, Option<usize>)> = None;
    for line in lines(workflow) {
        if let Some((column, names)) = block {
            if line.indent > column && !line.item && names.is_none_or(|n| n == line.indent) {
                found.push(key_value(line.content).0);
                block = Some((column, Some(line.indent)));
                continue;
            }
            if line.indent > column {
                continue;
            }
            block = None;
        }
        if let ("env", value) = key_value(line.content) {
            if value.is_empty() {
                block = Some((line.column, None));
            } else {
                found.push(value);
            }
        }
    }
    found
}

/// The items of the first `paths:` list, without their quotes.
#[must_use]
pub fn paths(workflow: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut block = None;
    for line in lines(workflow) {
        match block {
            Some(indent) if line.item && line.indent >= indent => {
                found.push(line.content.trim_matches(['"', '\'']));
            }
            Some(_) => break,
            None if !line.item && line.content == "paths:" => block = Some(line.indent),
            None => {}
        }
    }
    found
}

/// Whether a `paths:` pattern covers `file`, a path from the root of the repository. Reads the
/// three shapes the workflows use: `dir/**`, `**/name` or `**/*.ext`, and an exact path. Any
/// other pattern covers nothing, so that a test refuses it rather than trust it.
#[must_use]
pub fn path_matches(pattern: &str, file: &str) -> bool {
    if let Some(dir) = pattern.strip_suffix("/**") {
        return !dir.contains('*')
            && file
                .strip_prefix(dir)
                .is_some_and(|rest| rest.len() > 1 && rest.starts_with('/'));
    }
    if let Some(name) = pattern.strip_prefix("**/") {
        if let Some(extension) = name.strip_prefix('*') {
            return !extension.contains(['*', '/']) && file.ends_with(extension);
        }
        return !name.contains('*') && (file == name || file.ends_with(&format!("/{name}")));
    }
    !pattern.contains('*') && pattern == file
}

#[cfg(test)]
mod tests {
    use super::{Step, env_names, path_matches, paths, steps};

    const SAMPLE: &str = "\
name: sample
on:
  pull_request:
    paths:
      - \"**/*.rs\"
      - Cargo.lock
      - '.cargo/**'
  push:
    branches: [main]
env:
  TOP: one
  # a comment
  SECOND: two
jobs:
  first:
    name: first job
    env:
      JOB_LEVEL: x
    steps:
      - uses: actions/checkout@abc # v1
        with:
          persist-credentials: false
      - name: Install a tool
        run: |
          curl x
          run: not a key
      - run: cargo fmt --all --check
      -  run: two spaces after the dash
      - name: Commits
        if: github.event_name == 'pull_request'
        env:
          BASE_SHA: base
        run: npx commitlint
      - {run: flow style}
      - name: Folded
        run: >
          folded
  second:
    steps:
    - run: compact list
";

    fn step(fill: impl FnOnce(&mut Step<'static>)) -> Step<'static> {
        let mut step = Step::default();
        fill(&mut step);
        step
    }

    #[test]
    fn steps_reads_each_step_of_each_job() {
        assert_eq!(
            steps(SAMPLE),
            [
                step(|s| {
                    s.uses = Some("actions/checkout@abc # v1");
                    s.other = vec![("with", "")];
                }),
                step(|s| {
                    s.name = Some("Install a tool");
                    s.block = true;
                }),
                step(|s| s.run = Some("cargo fmt --all --check")),
                step(|s| s.run = Some("two spaces after the dash")),
                step(|s| {
                    s.name = Some("Commits");
                    s.run = Some("npx commitlint");
                    s.other = vec![("if", "github.event_name == 'pull_request'"), ("env", "")];
                }),
                step(|s| s.other = vec![("{run", "flow style}")]),
                step(|s| {
                    s.name = Some("Folded");
                    s.block = true;
                }),
                step(|s| s.run = Some("compact list")),
            ]
        );
    }

    #[test]
    fn steps_reads_list_items_and_their_bounds_exactly() {
        let run = |command: &'static str| step(|s| s.run = Some(command));
        // `-key` is a key, not a list item.
        assert_eq!(
            steps("steps:\n  - run: a\n    -weird: b\n"),
            [step(|s| {
                s.run = Some("a");
                s.other = vec![("-weird", "b")];
            })]
        );
        // A list item at the key column starts a step: it never overwrites the one before.
        assert_eq!(
            steps("steps:\n  - run: a\n    - run: b\n"),
            [run("a"), run("b")]
        );
        // A key at the indent of `steps:` closes the list.
        assert_eq!(
            steps(
                "jobs:\n  a:\n    steps:\n      - run: one\n    strategy:\n      matrix:\n        \
                 - run: not a step\n"
            ),
            [run("one")]
        );
        // So does a list item less indented than `steps:`.
        assert_eq!(
            steps("x:\n- a:\n    steps:\n    - run: one\n- run: two\n"),
            [run("one")]
        );
        // A mapping under `steps:` holds no step.
        assert_eq!(steps("steps:\n  run: not a list\n"), Vec::<Step<'_>>::new());
    }

    #[test]
    fn steps_is_empty_without_a_steps_list() {
        assert_eq!(steps("name: x\non: push\n"), Vec::<Step<'_>>::new());
        assert_eq!(
            steps("jobs:\n  a:\n    run: not a step\n"),
            Vec::<Step<'_>>::new()
        );
    }

    #[test]
    fn env_names_reads_every_env_block() {
        assert_eq!(
            env_names(SAMPLE),
            ["TOP", "SECOND", "JOB_LEVEL", "BASE_SHA"]
        );
        assert_eq!(env_names("env:\nother: 1\n"), Vec::<&str>::new());
        // A multi-line value does not end the block.
        assert_eq!(env_names("env:\n  A: |\n    x\n  B: y\n"), ["A", "B"]);
    }

    #[test]
    fn paths_reads_the_first_paths_list() {
        assert_eq!(paths(SAMPLE), ["**/*.rs", "Cargo.lock", ".cargo/**"]);
        assert_eq!(paths("on: push\n"), Vec::<&str>::new());
        // The list ends at the first line that is not one of its items.
        assert_eq!(
            paths("    paths:\n      - a\n    branches-ignore: x\n"),
            ["a"]
        );
    }

    #[test]
    fn path_matches_reads_the_three_shapes() {
        assert!(path_matches("**/*.rs", "xtask/src/lib.rs"));
        assert!(path_matches("**/*.rs", "build.rs"));
        assert!(!path_matches("**/*.rs", "notes.rst"));
        assert!(path_matches("**/Cargo.toml", "Cargo.toml"));
        assert!(path_matches("**/Cargo.toml", "xtask/Cargo.toml"));
        assert!(!path_matches("**/Cargo.toml", "xtask/NotCargo.toml"));
        assert!(path_matches(
            ".github/workflows/**",
            ".github/workflows/rust.yml"
        ));
        assert!(!path_matches(
            ".github/workflows/**",
            ".github/workflows-old/rust.yml"
        ));
        assert!(!path_matches(".github/workflows/**", ".github/workflows"));
        assert!(!path_matches(".github/workflows/**", ".github/workflows/"));
        assert!(path_matches("Cargo.lock", "Cargo.lock"));
        assert!(!path_matches("Cargo.lock", "xtask/Cargo.lock"));
    }
}
