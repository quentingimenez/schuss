//! `cargo xtask pitest`: Pitest on the lines of the pure Kotlin modules of `android/` that changed
//! since the merge base of `HEAD` and [`upstream`], as cargo-mutants mutates the changed Rust
//! lines (docs/decisions/0013-couloir-android.md).
//!
//! Pitest mutates bytecode and knows no diff. When a line of [`MODULES`] changed, the task runs
//! Pitest on each of them ([`GRADLE`]), keeps the mutants of their CSV reports whose line changed,
//! and fails on each one that no test detected; its pass notes how many it tested. When no line
//! changed, it runs nothing and says so. A changed file sits where its package says, under
//! `src/main/kotlin/`: a mutant names its class and its file, not its path.
//!
//! `android.yml` runs it on a PR as `cargo xtask pitest` ([`CI`]); `verify --mutants` runs the
//! same code as its stage [`NAME`].

use std::collections::BTreeMap;
use std::path::Path;

use crate::verify::{Verdict, git_output, run_command, upstream};

/// Name of the stage of `verify --mutants`, and of the verdict line of the task.
pub const NAME: &str = "android-mutation";

/// The command line of the CI job: this task, online.
pub const CI: &[&str] = &["cargo", "xtask", "pitest"];

/// The Kotlin modules of `android/` that Pitest mutates: the logic of the app and the generator of
/// its texts, without Android.
pub const MODULES: [&str; 2] = ["core", "strings"];

/// The Gradle command line that runs Pitest on [`MODULES`], from the root. `sh` runs the wrapper
/// whatever its mode in git.
pub const GRADLE: [&str; 5] = ["sh", "android/gradlew", "-p", "android", "pitest"];

/// The statuses of a mutant that a test detected. `NON_VIABLE` never ran; any other status is a
/// mutant no test detected.
const DETECTED: [&str; 4] = ["KILLED", "TIMED_OUT", "MEMORY_ERROR", "RUN_ERROR"];
const NON_VIABLE: &str = "NON_VIABLE";

/// The changed lines of each file, first and last of each run, by the module it belongs to and its
/// path under `src/main/kotlin/`.
pub type Changes = BTreeMap<(String, String), Vec<(u32, u32)>>;

/// A mutant of a CSV report of Pitest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mutant {
    /// Its file, as its package and its source file name give it: `io/github/a/B.kt`.
    pub file: String,
    /// Its line in that file.
    pub line: u32,
    /// The mutator, as Pitest names it.
    pub mutator: String,
    /// The method it mutates.
    pub method: String,
    /// What the tests did with it: `KILLED`, `SURVIVED`…
    pub status: String,
}

/// Runs the task, printing its verdict line and a summary to stdout; returns 1 when it fails.
#[must_use]
pub fn run(offline: bool) -> u8 {
    crate::verify::drive(
        "pitest",
        std::iter::once((NAME, step(crate::verify::root(), offline))),
        &mut std::io::stdout(),
    )
}

/// The Gradle command line, with `--offline` before the task when asked for.
#[must_use]
pub fn gradle(offline: bool) -> Vec<&'static str> {
    let mut argv = GRADLE.to_vec();
    if offline {
        argv.insert(GRADLE.len() - 1, "--offline");
    }
    argv
}

/// Where Pitest writes the CSV report of `module`, from the root (`timestampedReports = false`).
#[must_use]
pub fn report(module: &str) -> String {
    format!("android/{module}/build/reports/pitest/mutations.csv")
}

/// The stage, in the repository at `root`.
#[must_use]
pub fn step(root: &Path, offline: bool) -> Verdict {
    match changes(root) {
        Ok((base, changes)) if changes.is_empty() => Verdict::Pass(Some(format!(
            "nothing to mutate: no line of android/core or android/strings changed since {base}"
        ))),
        Ok((_, changes)) => mutate(root, &changes, offline),
        Err(reason) => Verdict::Fail(Some(reason)),
    }
}

/// The merge base with the upstream, and the changed lines of [`MODULES`] since then.
fn changes(root: &Path) -> Result<(String, Changes), String> {
    let base = git_output(root, &["merge-base", "HEAD", &upstream()])?;
    let base = base.trim().to_owned();
    let sources: Vec<String> = MODULES
        .iter()
        .map(|module| format!("android/{module}/src/main"))
        .collect();
    let mut untracked = vec!["ls-files", "--others", "--exclude-standard", "--"];
    untracked.extend(sources.iter().map(String::as_str));
    let untracked = git_output(root, &untracked)?;
    let untracked: Vec<&str> = untracked.lines().filter(|line| !line.is_empty()).collect();
    if !untracked.is_empty() {
        return Err(format!(
            "untracked files left out of the diff: {}; run `git add -N .` first",
            untracked.join(", ")
        ));
    }
    // The diff, whatever the user's git config says about colours, external diff tools, relative
    // paths, prefixes or renames: a moved file is mutated as new.
    let mut diff = vec![
        "diff",
        "--no-color",
        "--no-ext-diff",
        "--no-relative",
        "--no-renames",
        "-U0",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        &base,
        "--",
    ];
    diff.extend(sources.iter().map(String::as_str));
    let diff = git_output(root, &diff)?;
    let mut changes = Changes::new();
    for (path, lines) in changed_lines(&diff)? {
        let source = std::fs::read_to_string(root.join(&path))
            .map_err(|error| format!("could not read {path}: {error}"))?;
        changes.insert(place(&path, &source)?, lines);
    }
    Ok((base, changes))
}

/// Runs Pitest on [`MODULES`] without the reports of an earlier run, then judges their mutants.
fn mutate(root: &Path, changes: &Changes, offline: bool) -> Verdict {
    for module in MODULES {
        if let Err(error) = std::fs::remove_file(root.join(report(module)))
            && error.kind() != std::io::ErrorKind::NotFound
        {
            return Verdict::Fail(Some(format!(
                "could not remove {}: {error}",
                report(module)
            )));
        }
    }
    if let failed @ Verdict::Fail(_) = run_command(root, &gradle(offline)) {
        return failed;
    }
    let mut reports = Vec::new();
    for module in MODULES {
        if !changes.keys().any(|(changed, _)| changed == module) {
            continue;
        }
        let csv = match std::fs::read_to_string(root.join(report(module))) {
            Ok(csv) => csv,
            Err(error) => {
                return Verdict::Fail(Some(format!(
                    "no report of Pitest for {module}: {}: {error}",
                    report(module)
                )));
            }
        };
        match mutants(&csv) {
            Ok(mutants) => reports.push((module, mutants)),
            Err(reason) => return Verdict::Fail(Some(reason)),
        }
    }
    judge(changes, &reports)
}

/// The lines each file gained in `diff`, a unified diff of `git diff -U0`, by its path on the new
/// side: the first and the last of each run. A deleted file, or one that only lost lines, has
/// none.
///
/// # Errors
///
/// When a hunk header cannot be read, or a hunk holds other lines than its header counts.
pub fn changed_lines(diff: &str) -> Result<BTreeMap<String, Vec<(u32, u32)>>, String> {
    let mut changed: BTreeMap<String, Vec<(u32, u32)>> = BTreeMap::new();
    let mut file: Option<String> = None;
    // The lines of the current hunk still to come, old and new: they are content, never headers.
    let mut left = (0_u32, 0_u32);
    for line in diff.lines() {
        if left != (0, 0) {
            let unexpected = || format!("unexpected line in a hunk of the diff: {line}");
            match line.as_bytes().first() {
                Some(b'-') => left.0 = left.0.checked_sub(1).ok_or_else(unexpected)?,
                Some(b'+') => left.1 = left.1.checked_sub(1).ok_or_else(unexpected)?,
                // `\ No newline at end of file`, after the line it speaks of.
                Some(b'\\') => {}
                // No context line with -U0.
                _ => return Err(unexpected()),
            }
            continue;
        }
        if let Some(path) = line.strip_prefix("+++ ") {
            file = path.strip_prefix("b/").map(str::to_owned);
        } else if line.starts_with("@@") {
            let unreadable = || format!("unreadable hunk header in the diff: {line}");
            let (old, new) = hunk(line).ok_or_else(unreadable)?;
            left = (old, new.1);
            if let (Some(file), true) = (&file, new.1 > 0) {
                changed
                    .entry(file.clone())
                    .or_default()
                    .push((new.0, new.0 + (new.1 - 1)));
            }
        }
    }
    Ok(changed)
}

/// The old line count and the new start and count of a hunk header, `@@ -a,b +c,d @@`.
fn hunk(header: &str) -> Option<(u32, (u32, u32))> {
    let mut words = header.split(' ');
    let (Some("@@"), Some(old), Some(new), Some("@@")) =
        (words.next(), words.next(), words.next(), words.next())
    else {
        return None;
    };
    let range = |text: &str| -> Option<(u32, u32)> {
        match text.split_once(',') {
            Some((start, count)) => Some((start.parse().ok()?, count.parse().ok()?)),
            None => Some((text.parse().ok()?, 1)),
        }
    };
    Some((
        range(old.strip_prefix('-')?)?.1,
        range(new.strip_prefix('+')?)?,
    ))
}

/// The module of `path` and its path under `src/main/kotlin/`, when `source`, its text, declares
/// the package of its directory.
///
/// # Errors
///
/// When `path` is not a Kotlin file under `android/<module>/src/main/kotlin/`, or not in the
/// directory of its package.
pub fn place(path: &str, source: &str) -> Result<(String, String), String> {
    let outside = || {
        format!("Pitest mutates the Kotlin of android/<module>/src/main/kotlin/ only, not {path}")
    };
    let (module, file) = path
        .strip_prefix("android/")
        .and_then(|rest| rest.split_once("/src/main/kotlin/"))
        .ok_or_else(outside)?;
    let name = file.rsplit('/').next().unwrap_or(file);
    if module.contains('/') || name.strip_suffix(".kt").is_none_or(str::is_empty) {
        return Err(outside());
    }
    let package = source.lines().find_map(|line| {
        let rest = line.strip_prefix("package")?;
        rest.starts_with([' ', '\t']).then(|| rest.trim())
    });
    let expected = match package {
        Some(package) => format!("{}/{name}", package.replace('.', "/")),
        None => name.to_owned(),
    };
    if file == expected {
        Ok((module.to_owned(), expected))
    } else {
        Err(format!(
            "{path} is not in the directory of its package, {}",
            package.unwrap_or("the default one")
        ))
    }
}

/// The mutants of `csv`, a CSV report of Pitest: `sourceFile,mutatedClass,mutator,method,
/// lineNumber,status,killingTest`, without a header.
///
/// # Errors
///
/// When a line has fewer fields or a line number that is not one.
pub fn mutants(csv: &str) -> Result<Vec<Mutant>, String> {
    csv.lines()
        .map(|line| line.trim_end_matches('\r'))
        .filter(|line| !line.is_empty())
        .map(|line| {
            let unreadable = || format!("unreadable line in a report of Pitest: {line}");
            // The killing test, last, can hold commas: the fields before it cannot.
            let fields: Vec<&str> = line.splitn(7, ',').collect();
            let [source, class, mutator, method, number, status, _] = fields.as_slice() else {
                return Err(unreadable());
            };
            let package = class.rsplit_once('.').map(|(package, _)| package);
            Ok(Mutant {
                file: match package {
                    Some(package) => format!("{}/{source}", package.replace('.', "/")),
                    None => (*source).to_owned(),
                },
                line: number.parse().map_err(|_| unreadable())?,
                mutator: (*mutator).to_owned(),
                method: (*method).to_owned(),
                status: (*status).to_owned(),
            })
        })
        .collect()
}

/// The verdict on the mutants of each module, `reports`, for the lines of `changes`: a pass that
/// counts the mutants of changed lines that ran, or a failure that names those no test detected.
#[must_use]
pub fn judge(changes: &Changes, reports: &[(&str, Vec<Mutant>)]) -> Verdict {
    let mut tested = 0_usize;
    let mut missed = Vec::new();
    for (module, mutants) in reports {
        for mutant in mutants {
            let on_a_changed_line = changes
                .get(&((*module).to_owned(), mutant.file.clone()))
                .is_some_and(|runs| {
                    runs.iter()
                        .any(|(first, last)| *first <= mutant.line && mutant.line <= *last)
                });
            if !on_a_changed_line || mutant.status == NON_VIABLE {
                continue;
            }
            if DETECTED.contains(&mutant.status.as_str()) {
                tested += 1;
            } else {
                let mutator = mutant.mutator.rsplit('.').next().unwrap_or(&mutant.mutator);
                missed.push(format!(
                    "{module} {}:{} {mutator} in {} {}",
                    mutant.file, mutant.line, mutant.method, mutant.status
                ));
            }
        }
    }
    let plural = |count: usize| if count == 1 { "mutant" } else { "mutants" };
    if missed.is_empty() {
        Verdict::Pass(Some(format!("{tested} {} tested", plural(tested))))
    } else {
        Verdict::Fail(Some(format!(
            "{} {} not detected: {}",
            missed.len(),
            plural(missed.len()),
            missed.join("; ")
        )))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use super::{Changes, Mutant, changed_lines, gradle, judge, mutants, place, report, step};
    use crate::verify::{Verdict, upstream};

    const APPEARANCE: &str = "android/core/src/main/kotlin/io/github/q/core/Appearance.kt";

    fn mutant(file: &str, line: u32, status: &str) -> Mutant {
        Mutant {
            file: file.to_owned(),
            line,
            mutator: "org.pitest.mutationtest.engine.gregor.mutators.NegateConditionalsMutator"
                .to_owned(),
            method: "appearance".to_owned(),
            status: status.to_owned(),
        }
    }

    /// A module, a file under its `src/main/kotlin/`, and its runs of changed lines.
    type Change<'a> = (&'a str, &'a str, &'a [(u32, u32)]);

    fn changes(entries: &[Change<'_>]) -> Changes {
        entries
            .iter()
            .map(|(module, file, runs)| (((*module).to_owned(), (*file).to_owned()), runs.to_vec()))
            .collect()
    }

    #[test]
    fn gradle_runs_pitest_from_the_root_and_offline_when_asked() {
        assert_eq!(
            gradle(false).join(" "),
            "sh android/gradlew -p android pitest"
        );
        assert_eq!(
            gradle(true).join(" "),
            "sh android/gradlew -p android --offline pitest"
        );
    }

    #[test]
    fn report_is_the_csv_of_pitest_in_the_build_of_the_module() {
        assert_eq!(
            report("core"),
            "android/core/build/reports/pitest/mutations.csv"
        );
        assert_eq!(
            report("strings"),
            "android/strings/build/reports/pitest/mutations.csv"
        );
    }

    #[test]
    fn changed_lines_reads_the_new_side_of_each_hunk() {
        let diff = "diff --git a/x/A.kt b/x/A.kt\n\
                    index 1..2 100644\n\
                    --- a/x/A.kt\n\
                    +++ b/x/A.kt\n\
                    @@ -3 +3 @@ fun a()\n\
                    -old\n\
                    +new\n\
                    @@ -10,0 +11,3 @@\n\
                    +a\n+b\n+c\n\
                    @@ -20 +22,0 @@\n\
                    -gone\n\
                    diff --git a/x/New.kt b/x/New.kt\n\
                    new file mode 100644\n\
                    --- /dev/null\n\
                    +++ b/x/New.kt\n\
                    @@ -0,0 +1,2 @@\n\
                    +package x\n+val y = 1\n\
                    diff --git a/x/Gone.kt b/x/Gone.kt\n\
                    deleted file mode 100644\n\
                    --- a/x/Gone.kt\n\
                    +++ /dev/null\n\
                    @@ -1,2 +0,0 @@\n\
                    -package x\n-val z = 2\n\
                    diff --git a/x/Cut.kt b/x/Cut.kt\n\
                    --- a/x/Cut.kt\n\
                    +++ b/x/Cut.kt\n\
                    @@ -4 +3,0 @@\n\
                    -cut\n";
        let mut expected = BTreeMap::new();
        expected.insert("x/A.kt".to_owned(), vec![(3, 3), (11, 13)]);
        expected.insert("x/New.kt".to_owned(), vec![(1, 2)]);
        assert_eq!(changed_lines(diff), Ok(expected));
    }

    #[test]
    fn changed_lines_reads_a_line_that_starts_like_a_header_as_content() {
        // A line of content whose text starts with `++ b/` or `@@` is not a header, after a
        // removed line or the note that a line has no newline.
        let diff = "--- a/x/A.kt\n+++ b/x/A.kt\n@@ -1 +1,2 @@\n-a\n+++ b/fake.kt\n+@@ -1 +9 @@\n\
                    @@ -7 +8 @@\n-b\n\\ No newline at end of file\n+++ b/fake.kt\n\
                    \\ No newline at end of file\n@@ -9,0 +10 @@\n+c\n";
        let mut expected = BTreeMap::new();
        expected.insert("x/A.kt".to_owned(), vec![(1, 2), (8, 8), (10, 10)]);
        assert_eq!(changed_lines(diff), Ok(expected));
    }

    #[test]
    fn changed_lines_refuses_a_hunk_with_other_lines_than_it_counts() {
        for (hunk, line) in [
            ("@@ -1 +1 @@\n a\n", " a"),
            ("@@ -1 +1 @@\n-a\n-b\n", "-b"),
            ("@@ -1,0 +1,2 @@\n+a\n-b\n", "-b"),
            ("@@ -1,2 +1,0 @@\n-a\n+b\n", "+b"),
            ("@@ -1 +1 @@\n\n", ""),
        ] {
            let diff = format!("--- a/A.kt\n+++ b/A.kt\n{hunk}");
            assert_eq!(
                changed_lines(&diff),
                Err(format!("unexpected line in a hunk of the diff: {line}")),
                "{hunk}"
            );
        }
    }

    #[test]
    fn changed_lines_has_nothing_for_an_empty_diff() {
        assert_eq!(changed_lines(""), Ok(BTreeMap::new()));
    }

    #[test]
    fn changed_lines_refuses_a_hunk_header_it_cannot_read() {
        for header in [
            "@@ -1 +x @@",
            "@@ -1 @@",
            "@@ -1 +1,y @@",
            "@@ -1 +1",
            "@@ 1 +1 @@",
            "@@ -1 1 @@",
            "@@ -x +1 @@",
            "@@ -1,y +1 @@",
            "@@@ -1 +1 @@@",
        ] {
            let diff = format!("--- a/A.kt\n+++ b/A.kt\n{header}\n+a\n");
            assert_eq!(
                changed_lines(&diff),
                Err(format!("unreadable hunk header in the diff: {header}")),
                "{header}"
            );
        }
    }

    #[test]
    fn place_gives_the_module_and_the_path_of_the_package() {
        let source =
            "/* Licence */\n@file:JvmName(\"A\")\n\npackage io.github.q.core\n\nval a = 1\n";
        assert_eq!(
            place(APPEARANCE, source),
            Ok((
                "core".to_owned(),
                "io/github/q/core/Appearance.kt".to_owned()
            ))
        );
        assert_eq!(
            place("android/strings/src/main/kotlin/Top.kt", "fun main() {}\n"),
            Ok(("strings".to_owned(), "Top.kt".to_owned()))
        );
    }

    #[test]
    fn place_refuses_a_file_outside_its_package_or_the_kotlin_of_a_module() {
        let package = "package io.github.q.core\n";
        let cases = [
            (
                "android/core/src/main/kotlin/io/github/q/Appearance.kt",
                package,
                "android/core/src/main/kotlin/io/github/q/Appearance.kt is not in the directory \
                 of its package, io.github.q.core",
            ),
            (
                "android/core/src/main/kotlin/io/github/q/core/Appearance.kt",
                "val a = 1\n",
                "android/core/src/main/kotlin/io/github/q/core/Appearance.kt is not in the \
                 directory of its package, the default one",
            ),
            (
                "android/core/src/main/kotlin/Appearance.kt",
                package,
                "android/core/src/main/kotlin/Appearance.kt is not in the directory of its \
                 package, io.github.q.core",
            ),
            (
                "android/core/src/main/java/io/github/q/core/A.java",
                package,
                "Pitest mutates the Kotlin of android/<module>/src/main/kotlin/ only, not \
                 android/core/src/main/java/io/github/q/core/A.java",
            ),
            (
                "android/core/src/main/kotlin/io/github/q/core/notes.md",
                package,
                "Pitest mutates the Kotlin of android/<module>/src/main/kotlin/ only, not \
                 android/core/src/main/kotlin/io/github/q/core/notes.md",
            ),
            (
                "android/core/src/test/kotlin/io/github/q/core/A.kt",
                package,
                "Pitest mutates the Kotlin of android/<module>/src/main/kotlin/ only, not \
                 android/core/src/test/kotlin/io/github/q/core/A.kt",
            ),
            (
                "core/src/main/kotlin/io/github/q/core/A.kt",
                package,
                "Pitest mutates the Kotlin of android/<module>/src/main/kotlin/ only, not \
                 core/src/main/kotlin/io/github/q/core/A.kt",
            ),
            (
                "android/core/src/main/kotlin/.kt",
                "",
                "Pitest mutates the Kotlin of android/<module>/src/main/kotlin/ only, not \
                 android/core/src/main/kotlin/.kt",
            ),
        ];
        for (path, source, error) in cases {
            assert_eq!(place(path, source), Err(error.to_owned()), "{path}");
        }
    }

    #[test]
    fn place_reads_only_a_package_declaration_at_the_start_of_a_line() {
        // A comment or a string that mentions a package does not declare one.
        let source = "// package io.github.q.core\nval s = \"package x\"\n";
        assert_eq!(
            place("android/core/src/main/kotlin/A.kt", source),
            Ok(("core".to_owned(), "A.kt".to_owned()))
        );
        let spaced = "package   io.github.q.core  \r\n";
        assert_eq!(
            place(APPEARANCE, spaced),
            Ok((
                "core".to_owned(),
                "io/github/q/core/Appearance.kt".to_owned()
            ))
        );
    }

    #[test]
    fn mutants_reads_each_line_of_the_csv_of_pitest() {
        let csv = "Appearance.kt,io.github.q.core.AppearanceKt,org.pitest.mutationtest.engine.\
                   gregor.mutators.NegateConditionalsMutator,appearance,12,KILLED,\
                   io.github.q.core.AppearanceTest.[engine:junit-jupiter]/[method:a(int, int)]\n\
                   Theme.kt,io.github.q.core.Theme$Companion,org.pitest.X,parse,7,SURVIVED,none\n\
                   \n";
        assert_eq!(
            mutants(csv),
            Ok(vec![
                Mutant {
                    file: "io/github/q/core/Appearance.kt".to_owned(),
                    line: 12,
                    mutator:
                        "org.pitest.mutationtest.engine.gregor.mutators.NegateConditionalsMutator"
                            .to_owned(),
                    method: "appearance".to_owned(),
                    status: "KILLED".to_owned(),
                },
                Mutant {
                    file: "io/github/q/core/Theme.kt".to_owned(),
                    line: 7,
                    mutator: "org.pitest.X".to_owned(),
                    method: "parse".to_owned(),
                    status: "SURVIVED".to_owned(),
                },
            ])
        );
        assert_eq!(
            mutants("Top.kt,TopKt,m,main,3,KILLED,t\r\n"),
            Ok(vec![Mutant {
                file: "Top.kt".to_owned(),
                line: 3,
                mutator: "m".to_owned(),
                method: "main".to_owned(),
                status: "KILLED".to_owned(),
            }])
        );
    }

    #[test]
    fn mutants_refuses_a_line_it_cannot_read() {
        for line in [
            "A.kt,a.B,m,f,12",
            "A.kt,a.B,m,f,x,KILLED,t",
            "A.kt,a.B,m,f,-1,KILLED,t",
        ] {
            assert_eq!(
                mutants(&format!("{line}\n")),
                Err(format!("unreadable line in a report of Pitest: {line}")),
                "{line}"
            );
        }
    }

    #[test]
    fn judge_counts_the_detected_mutants_of_the_changed_lines() {
        let changes = changes(&[("core", "a/A.kt", &[(3, 4), (10, 10)])]);
        let reports = [(
            "core",
            vec![
                mutant("a/A.kt", 3, "KILLED"),
                mutant("a/A.kt", 4, "TIMED_OUT"),
                mutant("a/A.kt", 10, "MEMORY_ERROR"),
                mutant("a/A.kt", 10, "RUN_ERROR"),
                // Never ran: not counted, never a failure.
                mutant("a/A.kt", 10, "NON_VIABLE"),
                // Outside the changed lines, and in another file: left out.
                mutant("a/A.kt", 2, "SURVIVED"),
                mutant("a/A.kt", 5, "NO_COVERAGE"),
                mutant("a/A.kt", 9, "SURVIVED"),
                mutant("a/A.kt", 11, "SURVIVED"),
                mutant("a/B.kt", 3, "SURVIVED"),
            ],
        )];
        assert_eq!(
            judge(&changes, &reports),
            Verdict::Pass(Some("4 mutants tested".to_owned()))
        );
        let one = [("core", vec![mutant("a/A.kt", 4, "KILLED")])];
        assert_eq!(
            judge(&changes, &one),
            Verdict::Pass(Some("1 mutant tested".to_owned()))
        );
    }

    #[test]
    fn judge_passes_a_change_without_mutants_and_says_so() {
        let changes = changes(&[("core", "a/A.kt", &[(1, 2)])]);
        assert_eq!(
            judge(&changes, &[("core", vec![mutant("a/A.kt", 3, "SURVIVED")])]),
            Verdict::Pass(Some("0 mutants tested".to_owned()))
        );
    }

    #[test]
    fn judge_fails_on_each_mutant_of_a_changed_line_that_no_test_detected() {
        let changes = changes(&[
            ("core", "a/A.kt", &[(3, 3)]),
            ("strings", "s/S.kt", &[(1, 9)]),
        ]);
        let reports = [
            (
                "core",
                vec![
                    mutant("a/A.kt", 3, "SURVIVED"),
                    mutant("a/A.kt", 3, "KILLED"),
                ],
            ),
            (
                "strings",
                vec![
                    mutant("s/S.kt", 9, "NO_COVERAGE"),
                    mutant("s/S.kt", 1, "NOT_STARTED"),
                ],
            ),
        ];
        assert_eq!(
            judge(&changes, &reports),
            Verdict::Fail(Some(
                "3 mutants not detected: core a/A.kt:3 NegateConditionalsMutator in appearance \
                 SURVIVED; strings s/S.kt:9 NegateConditionalsMutator in appearance NO_COVERAGE; \
                 strings s/S.kt:1 NegateConditionalsMutator in appearance NOT_STARTED"
                    .to_owned()
            ))
        );
    }

    #[test]
    fn judge_matches_a_mutant_with_the_changes_of_its_own_module() {
        // The same path in two modules: the change of strings does not cover core's mutant.
        let changes = changes(&[("strings", "a/A.kt", &[(3, 3)])]);
        let reports = [("core", vec![mutant("a/A.kt", 3, "SURVIVED")])];
        assert_eq!(
            judge(&changes, &reports),
            Verdict::Pass(Some("0 mutants tested".to_owned()))
        );
        let reports = [("strings", vec![mutant("a/A.kt", 3, "SURVIVED")])];
        assert!(matches!(judge(&changes, &reports), Verdict::Fail(_)));
    }

    /// A git repository in a directory of its own, whose upstream (`origin/main`, or the base of
    /// the PR in its CI) is its first commit, which holds `files`; then `changed` is written over
    /// them, uncommitted.
    fn repository(name: &str, files: &[(&str, &str)], changed: &[(&str, &str)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("xtask-pitest-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let status = Command::new("git")
                .current_dir(&dir)
                .args([
                    "-c",
                    "user.name=x",
                    "-c",
                    "user.email=x@x",
                    "-c",
                    "commit.gpgsign=false",
                ])
                .args(args)
                .output()
                .unwrap();
            assert!(status.status.success(), "git {args:?}: {status:?}");
        };
        git(&["init", "-q", "-b", "main"]);
        write(&dir, files);
        git(&["add", "-A"]);
        git(&["commit", "-q", "-m", "base", "--allow-empty"]);
        git(&[
            "update-ref",
            &format!("refs/remotes/{}", upstream()),
            "HEAD",
        ]);
        write(&dir, changed);
        git(&["add", "-N", "."]);
        dir
    }

    fn write(dir: &Path, files: &[(&str, &str)]) {
        for (path, text) in files {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }

    /// A stand-in for the Gradle wrapper that writes `csv` as the report of core, and exits with
    /// `code`; it logs its arguments in `gradle.log`.
    fn wrapper(csv: &str, code: i32) -> String {
        format!(
            "echo \"$@\" >> gradle.log\nmkdir -p android/core/build/reports/pitest\n\
             printf '%s' '{csv}' > android/core/build/reports/pitest/mutations.csv\nexit {code}\n"
        )
    }

    const SOURCE: &str = "package io.github.q.core\n\nfun a(x: Int) = x > 0\n";

    #[test]
    fn step_runs_nothing_when_no_line_of_the_modules_changed() {
        let dir = repository(
            "unchanged",
            &[(APPEARANCE, SOURCE), ("android/gradlew", &wrapper("", 1))],
            &[
                ("android/core/src/test/kotlin/T.kt", "class T\n"),
                ("android/app/src/main/kotlin/A.kt", "class A\n"),
            ],
        );
        let verdict = step(&dir, false);
        assert!(!dir.join("android/gradle.log").exists());
        assert!(!dir.join("gradle.log").exists());
        let Verdict::Pass(Some(note)) = verdict else {
            panic!("{verdict:?}");
        };
        assert!(
            note.starts_with(
                "nothing to mutate: no line of android/core or android/strings changed since "
            ),
            "{note}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn step_judges_the_mutants_of_the_changed_lines() {
        let changed = "package io.github.q.core\n\nfun a(x: Int) = x >= 0\n";
        let csv = "Appearance.kt,io.github.q.core.AppearanceKt,m,a,3,KILLED,t\n\
                   Appearance.kt,io.github.q.core.AppearanceKt,m,a,1,SURVIVED,none\n";
        let dir = repository(
            "killed",
            &[(APPEARANCE, SOURCE), ("android/gradlew", &wrapper(csv, 0))],
            &[(APPEARANCE, changed)],
        );
        // A report of an earlier run is never read: the task removes it first.
        write(
            &dir,
            &[(
                "android/strings/build/reports/pitest/mutations.csv",
                "S.kt,S,m,f,1,SURVIVED,none\n",
            )],
        );
        assert_eq!(
            step(&dir, true),
            Verdict::Pass(Some("1 mutant tested".to_owned()))
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("gradle.log")).unwrap(),
            "-p android --offline pitest\n"
        );
        assert!(
            !dir.join("android/strings/build/reports/pitest/mutations.csv")
                .exists()
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn step_fails_on_a_survivor_of_a_changed_line() {
        let changed = "package io.github.q.core\n\nfun a(x: Int) = x >= 0\n";
        let csv = "Appearance.kt,io.github.q.core.AppearanceKt,m.Neg,a,3,SURVIVED,none\n";
        let dir = repository(
            "survived",
            &[(APPEARANCE, SOURCE), ("android/gradlew", &wrapper(csv, 0))],
            &[(APPEARANCE, changed)],
        );
        assert_eq!(
            step(&dir, false),
            Verdict::Fail(Some(
                "1 mutant not detected: core io/github/q/core/Appearance.kt:3 Neg in a SURVIVED"
                    .to_owned()
            ))
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn step_fails_when_gradle_fails_or_writes_no_report() {
        let changed = "package io.github.q.core\n\nfun a(x: Int) = x >= 0\n";
        let dir = repository(
            "gradle-fails",
            &[(APPEARANCE, SOURCE), ("android/gradlew", &wrapper("", 1))],
            &[(APPEARANCE, changed)],
        );
        assert_eq!(step(&dir, false), Verdict::Fail(None));
        write(&dir, &[("android/gradlew", "exit 0\n")]);
        let verdict = step(&dir, false);
        let Verdict::Fail(Some(note)) = verdict else {
            panic!("{verdict:?}");
        };
        assert!(
            note.starts_with(
                "no report of Pitest for core: android/core/build/reports/pitest/mutations.csv: "
            ),
            "{note}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn step_fails_before_gradle_on_an_untracked_file_or_a_misplaced_one() {
        let dir = repository(
            "untracked",
            &[(APPEARANCE, SOURCE), ("android/gradlew", &wrapper("", 0))],
            &[],
        );
        write(
            &dir,
            &[("android/strings/src/main/kotlin/New.kt", "fun n() = 1\n")],
        );
        assert_eq!(
            step(&dir, false),
            Verdict::Fail(Some(
                "untracked files left out of the diff: android/strings/src/main/kotlin/New.kt; \
                 run `git add -N .` first"
                    .to_owned()
            ))
        );
        std::fs::remove_dir_all(&dir).unwrap();
        let dir = repository(
            "misplaced",
            &[("android/gradlew", &wrapper("", 0))],
            &[("android/core/src/main/kotlin/io/A.kt", SOURCE)],
        );
        assert_eq!(
            step(&dir, false),
            Verdict::Fail(Some(
                "android/core/src/main/kotlin/io/A.kt is not in the directory of its package, \
                 io.github.q.core"
                    .to_owned()
            ))
        );
        assert!(!dir.join("gradle.log").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn step_fails_with_the_git_reason_outside_a_repository() {
        let dir = std::env::temp_dir().join(format!("xtask-pitest-no-git-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let verdict = step(&dir, false);
        std::fs::remove_dir_all(&dir).unwrap();
        let Verdict::Fail(Some(note)) = verdict else {
            panic!("{verdict:?}");
        };
        assert!(note.starts_with("git merge-base HEAD origin/"), "{note}");
    }
}
