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
//! Kotlin numbers the code it inlines (`require`, `takeIf`, `?.let`…) past the last line of the
//! file: such a mutant of a changed file is judged too. A changed file that gets no mutant at all
//! fails, as it is out of Pitest's reach. A mutant no test can detect is justified next to its
//! line, for its mutator ([`DIRECTIVE`], read by [`justifications`]), never in the Gradle build:
//! before anything else, [`guard`] refuses what could hide a mutant from Pitest.
//!
//! `android.yml` runs it on a PR as `cargo xtask pitest` ([`CI`]); `verify --mutants` runs the
//! same code as its stage [`NAME`].

use std::collections::{BTreeMap, BTreeSet};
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

/// The comment that justifies a mutant of the next line, alone on its line: the mutator, as the
/// last part of its name in the reports of Pitest, a colon, and the reason (the category and the
/// residual risk, docs/verification.md). `// Pitest disable next-line NegateConditionalsMutator:
/// equivalent, …`. Several in a row justify mutants of the same line.
pub const DIRECTIVE: &str = "// Pitest disable next-line ";

/// The classes Pitest mutates, as the `pitest { }` block of each module of [`MODULES`] writes
/// them: every class of the app. [`guard`] refuses any other value.
pub const TARGET_CLASSES: &str = r#"targetClasses = setOf("io.github.quentingimenez.schuss.*")"#;

/// The mutators of Pitest, as the `pitest { }` block of each module of [`MODULES`] writes them:
/// the defaults, the removal of the conditions of an `if` or a `when`, the mutation of a `when` on
/// a value and the removal of each of its labels in turn, and the removal of the calls whose result
/// is used. [`guard`] refuses any other value.
pub const MUTATORS: &str =
    r#"mutators = setOf("STRONGER", "REMOVE_SWITCH", "NON_VOID_METHOD_CALLS")"#;

/// The settings a `pitest { }` block may hold: none of them hides a mutant.
pub const SETTINGS: [&str; 8] = [
    "pitestVersion",
    "junit5PluginVersion",
    "targetClasses",
    "mutators",
    "outputFormats",
    "timestampedReports",
    "failWhenNoMutations",
    "threads",
];

/// What hides a mutant from Pitest in a Gradle build, anywhere in its text.
pub const HIDING: [&str; 3] = ["excludedMethods", "excludedClasses", "avoidCallsTo"];

/// The annotations whose code Pitest leaves alone, by their simple name.
pub const IGNORED_ANNOTATIONS: [&str; 3] = ["Generated", "DoNotMutate", "CoverageIgnore"];

/// The mutators a justification names, by the line of the file it covers.
pub type Justified = BTreeMap<u32, BTreeSet<String>>;

/// A changed Kotlin file: its runs of changed lines, first and last of each; its number of lines;
/// and the mutants its text justifies.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changed {
    /// The runs of changed lines.
    pub runs: Vec<(u32, u32)>,
    /// The number of lines of the file: a mutant past it comes from inlined code.
    pub lines: u32,
    /// The justified mutants, by line.
    pub justified: Justified,
}

/// The changed files of [`MODULES`], by the module each belongs to and its path under
/// `src/main/kotlin/`.
pub type Changes = BTreeMap<(String, String), Changed>;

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
    if let Err(reason) = guard(root) {
        return Verdict::Fail(Some(reason));
    }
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
    for (path, runs) in changed_lines(&diff)? {
        let source = std::fs::read_to_string(root.join(&path))
            .map_err(|error| format!("could not read {path}: {error}"))?;
        let justified = justifications(&source).map_err(|reason| format!("{path}:{reason}"))?;
        let lines = u32::try_from(source.lines().count())
            .map_err(|_| format!("{path} has too many lines"))?;
        changes.insert(
            place(&path, &source)?,
            Changed {
                runs,
                lines,
                justified,
            },
        );
    }
    Ok((base, changes))
}

/// Refuses, in the repository at `root`, what could hide a mutant from Pitest: in each Gradle
/// build of `android/` ([`build_script`]), and in the Kotlin of [`MODULES`] ([`kotlin_source`]).
///
/// # Errors
///
/// The problems found, or a file that cannot be read.
pub fn guard(root: &Path) -> Result<(), String> {
    let mut problems = Vec::new();
    for path in files(root, "android", ".gradle.kts")? {
        problems.extend(build_script(&path, &read(root, &path)?));
    }
    for module in MODULES {
        for path in files(root, &format!("android/{module}/src/main"), ".kt")? {
            problems.extend(kotlin_source(&path, &read(root, &path)?));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("; "))
    }
}

/// The text of the file at `path` in `root`.
fn read(root: &Path, path: &str) -> Result<String, String> {
    std::fs::read_to_string(root.join(path))
        .map_err(|error| format!("could not read {path}: {error}"))
}

/// The files under `dir` of `root` whose name ends with `suffix`, as paths from `root` with `/`,
/// in order, outside the directories Gradle and Kotlin write. Nothing when `dir` does not exist.
fn files(root: &Path, dir: &str, suffix: &str) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_owned()];
    while let Some(dir) = pending.pop() {
        let entries = match std::fs::read_dir(root.join(&dir)) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("could not read {dir}: {error}")),
        };
        for entry in entries {
            let entry = entry.map_err(|error| format!("could not read {dir}: {error}"))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = format!("{dir}/{name}");
            let kind = entry
                .file_type()
                .map_err(|error| format!("could not read {path}: {error}"))?;
            if kind.is_dir() {
                if !matches!(name.as_str(), "build" | ".gradle" | ".kotlin") {
                    pending.push(path);
                }
            } else if name.ends_with(suffix) {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// The problems of `text`, the Gradle build at `path`, that could hide a mutant: a setting of
/// [`HIDING`] anywhere; Pitest configured outside one `pitest { }` block; a setting of that block
/// outside [`SETTINGS`]; and in the build of a module of [`MODULES`], a block without
/// [`TARGET_CLASSES`] and [`MUTATORS`] as they are.
#[must_use]
pub fn build_script(path: &str, text: &str) -> Vec<String> {
    let mutated = MODULES
        .iter()
        .any(|module| path == format!("android/{module}/build.gradle.kts"));
    let mut problems = Vec::new();
    let mut agreed = [(TARGET_CLASSES, false), (MUTATORS, false)];
    // The depth of braces inside the block, once it is open; whether it was.
    let mut depth = 0_usize;
    let mut opened = false;
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        let code = line.trim();
        if code.is_empty() || code.starts_with("//") {
            continue;
        }
        let hiding: Vec<String> = HIDING
            .iter()
            .filter(|word| code.contains(**word))
            .map(|word| format!("{path}:{number}: {word} hides mutants from Pitest"))
            .collect();
        if !hiding.is_empty() {
            problems.extend(hiding);
            continue;
        }
        if depth > 0 {
            depth = (depth + code.matches('{').count()).saturating_sub(code.matches('}').count());
            if depth == 0 {
                continue;
            }
            let name = code.split_once(" = ").map_or(code, |(name, _)| name);
            if !SETTINGS.contains(&name) {
                problems.push(format!(
                    "{path}:{number}: {name} is not a setting of the pitest block"
                ));
            }
            for (setting, seen) in &mut agreed {
                let key = setting.split_once(" = ").map_or(*setting, |(key, _)| key);
                if name == key {
                    *seen = true;
                    if code != *setting {
                        problems.push(format!("{path}:{number}: {code} is not the agreed one"));
                    }
                }
            }
        } else if mutated && !opened && code == "pitest {" {
            opened = true;
            depth = 1;
        } else if code
            .replace("libs.plugins.pitest", "")
            .to_lowercase()
            .contains("pitest")
        {
            problems.push(format!(
                "{path}:{number}: Pitest is configured outside the pitest block"
            ));
        }
    }
    if mutated {
        for (setting, seen) in agreed {
            if !seen {
                let key = setting.split_once(" = ").map_or(setting, |(key, _)| key);
                problems.push(format!("{path}: the pitest block has no {key}"));
            }
        }
    }
    problems
}

/// The problems of `text`, the Kotlin source at `path`: each annotation of [`IGNORED_ANNOTATIONS`],
/// whose code Pitest would not mutate. Only a line comment is left out: in a block comment, which
/// code may follow on its line, the name is refused too.
#[must_use]
pub fn kotlin_source(path: &str, text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let code = line.trim();
        if code.starts_with("//") {
            continue;
        }
        // Each annotation, `@target:a.b.Name(…)`, and each import or declaration of one of these
        // names, which an alias could hide.
        let mut names: Vec<&str> = code
            .split('@')
            .skip(1)
            .map(|annotation| {
                let name = annotation
                    .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.' || c == ':'))
                    .next()
                    .unwrap_or("");
                name.rsplit(['.', ':']).next().unwrap_or(name)
            })
            .collect();
        for keyword in ["import ", "annotation class ", "typealias "] {
            if let Some(rest) = code.strip_prefix(keyword) {
                names.extend(
                    rest.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                        .filter(|word| !word.is_empty()),
                );
            }
        }
        for name in IGNORED_ANNOTATIONS {
            if names.contains(&name) {
                problems.push(format!(
                    "{path}:{}: @{name} keeps Pitest away from its code",
                    index + 1
                ));
            }
        }
    }
    problems
}

/// The mutants that `source`, a Kotlin file, justifies with [`DIRECTIVE`], by the line they cover.
///
/// # Errors
///
/// `<line>: <problem>` for a directive it cannot read, one that is not alone on its line, one
/// without a reason, or one that no line of code follows.
pub fn justifications(source: &str) -> Result<Justified, String> {
    let mut justified = Justified::new();
    // The mutators of the directives read since the last line of code, and the first one's line.
    let mut pending: Vec<String> = Vec::new();
    let mut first = 0_u32;
    let lines: Vec<&str> = source.lines().collect();
    for (index, line) in lines.iter().enumerate() {
        let number = u32::try_from(index + 1).map_err(|_| "too many lines".to_owned())?;
        let code = line.trim();
        if let Some(rest) = code.strip_prefix(DIRECTIVE.trim_start()) {
            let Some((mutator, reason)) = rest.split_once(':') else {
                return Err(format!(
                    "{number}: a justification needs `<mutator>: <reason>`"
                ));
            };
            let mutator = mutator.trim();
            let named = mutator.starts_with(|c: char| c.is_ascii_uppercase())
                && mutator
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
                && mutator.contains("Mutator");
            if !named {
                return Err(format!("{number}: `{mutator}` is not a mutator of Pitest"));
            }
            if !reason.chars().any(char::is_alphabetic) {
                return Err(format!("{number}: a justification needs a reason"));
            }
            if pending.is_empty() {
                first = number;
            }
            pending.push(mutator.to_owned());
            continue;
        }
        if line.contains("Pitest disable") {
            return Err(format!(
                "{number}: a justification is `// Pitest disable next-line <mutator>: <reason>`, \
                 alone on its line"
            ));
        }
        if pending.is_empty() {
            continue;
        }
        if code.is_empty() || code.starts_with("//") || code.starts_with("/*") {
            return Err(format!(
                "{number}: a justification is followed by a line of code, not a blank one or a \
                 comment"
            ));
        }
        justified
            .entry(number)
            .or_default()
            .extend(pending.drain(..));
    }
    if pending.is_empty() {
        Ok(justified)
    } else {
        Err(format!("{first}: a justification at the end of the file"))
    }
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

/// The verdict on the mutants of each module, `reports`, for the changed files of `changes`: a
/// pass that counts the mutants of changed lines that ran, and those justified; or a failure that
/// names each mutant of a changed line that no test detected, each changed file without a mutant,
/// and each justification that matches no undetected mutant. A mutant past the last line of a
/// changed file comes from the code Kotlin inlined into it: it counts as one of a changed line.
#[must_use]
pub fn judge(changes: &Changes, reports: &[(&str, Vec<Mutant>)]) -> Verdict {
    let mut tested = 0_usize;
    let mut justified = 0_usize;
    let mut missed = Vec::new();
    let mut mutated = BTreeSet::new();
    let mut used = BTreeSet::new();
    for (module, mutants) in reports {
        for mutant in mutants {
            let key = ((*module).to_owned(), mutant.file.clone());
            let Some(touched) = changes.get(&key) else {
                continue;
            };
            mutated.insert(key);
            if mutant.status == NON_VIABLE {
                continue;
            }
            let detected = DETECTED.contains(&mutant.status.as_str());
            let mutator = mutant.mutator.rsplit('.').next().unwrap_or(&mutant.mutator);
            let past = mutant.line > touched.lines;
            let on_a_changed_line = past
                || touched
                    .runs
                    .iter()
                    .any(|(first, last)| *first <= mutant.line && mutant.line <= *last);
            let excused = !detected
                && touched
                    .justified
                    .get(&mutant.line)
                    .is_some_and(|mutators| mutators.contains(mutator));
            if excused {
                used.insert((*module, mutant.file.as_str(), mutant.line, mutator));
                if on_a_changed_line {
                    justified += 1;
                }
            } else if on_a_changed_line && detected {
                tested += 1;
            } else if on_a_changed_line {
                let past = if past {
                    format!(", past the last line of the file, {}", touched.lines)
                } else {
                    String::new()
                };
                missed.push(format!(
                    "{module} {}:{} {mutator} in {} {}{past}",
                    mutant.file, mutant.line, mutant.method, mutant.status
                ));
            }
        }
    }
    let quiet: Vec<String> = changes
        .keys()
        .filter(|key| !mutated.contains(*key))
        .map(|(module, file)| format!("{module} {file}"))
        .collect();
    let mut stale = Vec::new();
    for ((module, file), touched) in changes {
        for (line, mutators) in &touched.justified {
            for mutator in mutators {
                if !used.contains(&(module.as_str(), file.as_str(), *line, mutator.as_str())) {
                    stale.push(format!("{module} {file}:{line} {mutator}"));
                }
            }
        }
    }
    verdict(tested, justified, &missed, &quiet, &stale)
}

/// The verdict of [`judge`], from what it counted and found.
fn verdict(
    tested: usize,
    justified: usize,
    missed: &[String],
    quiet: &[String],
    stale: &[String],
) -> Verdict {
    let plural = |count: usize, one: &'static str, many: &'static str| {
        if count == 1 { one } else { many }
    };
    let mut failures = Vec::new();
    if !missed.is_empty() {
        failures.push(format!(
            "{} {} not detected: {}",
            missed.len(),
            plural(missed.len(), "mutant", "mutants"),
            missed.join("; ")
        ));
    }
    if !quiet.is_empty() {
        failures.push(format!(
            "{} changed {} no mutant (outside the classes Pitest mutates, or nothing it \
             mutates): {}",
            quiet.len(),
            plural(quiet.len(), "file got", "files got"),
            quiet.join(", ")
        ));
    }
    if !stale.is_empty() {
        failures.push(format!(
            "{} {} no undetected mutant: {}",
            stale.len(),
            plural(stale.len(), "justification matches", "justifications match"),
            stale.join("; ")
        ));
    }
    if !failures.is_empty() {
        return Verdict::Fail(Some(failures.join("; ")));
    }
    let tested = format!("{tested} {} tested", plural(tested, "mutant", "mutants"));
    Verdict::Pass(Some(if justified == 0 {
        tested
    } else {
        format!("{tested}, {justified} justified")
    }))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use super::{
        Changed, Changes, DIRECTIVE, Justified, MUTATORS, Mutant, TARGET_CLASSES, build_script,
        changed_lines, gradle, guard, judge, justifications, kotlin_source, mutants, place, report,
        step,
    };
    use crate::verify::{Verdict, upstream};

    const APPEARANCE: &str = "android/core/src/main/kotlin/io/github/q/core/Appearance.kt";
    const NEGATE: &str = "org.pitest.mutationtest.engine.gregor.mutators.NegateConditionalsMutator";
    const REMOVE: &str = "org.pitest.mutationtest.engine.gregor.mutators.NonVoidMethodCallMutator";

    fn mutant(file: &str, line: u32, status: &str) -> Mutant {
        mutated(file, line, NEGATE, status)
    }

    fn mutated(file: &str, line: u32, mutator: &str, status: &str) -> Mutant {
        Mutant {
            file: file.to_owned(),
            line,
            mutator: mutator.to_owned(),
            method: "appearance".to_owned(),
            status: status.to_owned(),
        }
    }

    /// A module, a file under its `src/main/kotlin/`, its runs of changed lines, its number of
    /// lines.
    type Change<'a> = (&'a str, &'a str, &'a [(u32, u32)], u32);

    fn changes(entries: &[Change<'_>]) -> Changes {
        entries
            .iter()
            .map(|(module, file, runs, lines)| {
                (
                    ((*module).to_owned(), (*file).to_owned()),
                    Changed {
                        runs: runs.to_vec(),
                        lines: *lines,
                        justified: Justified::new(),
                    },
                )
            })
            .collect()
    }

    /// `changes` with the mutators each line of `justified` names, in the file of `module`.
    fn justify(
        mut changes: Changes,
        module: &str,
        file: &str,
        justified: &[(u32, &str)],
    ) -> Changes {
        let touched = changes
            .get_mut(&(module.to_owned(), file.to_owned()))
            .unwrap();
        for (line, mutator) in justified {
            touched
                .justified
                .entry(*line)
                .or_default()
                .insert((*mutator).to_owned());
        }
        changes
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
        let changes = changes(&[("core", "a/A.kt", &[(3, 4), (10, 10)], 20)]);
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
    fn judge_passes_a_change_whose_lines_have_no_mutant_and_says_so() {
        // A comment changed: the mutants of the file are on other lines, inside it.
        let changes = changes(&[("core", "a/A.kt", &[(1, 2)], 3)]);
        assert_eq!(
            judge(&changes, &[("core", vec![mutant("a/A.kt", 3, "SURVIVED")])]),
            Verdict::Pass(Some("0 mutants tested".to_owned()))
        );
    }

    #[test]
    fn judge_fails_on_an_undetected_mutant_past_the_last_line_of_a_changed_file() {
        // Kotlin numbers the code it inlines past the end of the file: such a mutant belongs to
        // no line, so the change of any line of the file may have made it.
        let changes = changes(&[("core", "a/A.kt", &[(1, 1)], 2)]);
        let reports = [(
            "core",
            vec![
                mutant("a/A.kt", 3, "SURVIVED"),
                mutant("a/A.kt", 40, "NO_COVERAGE"),
                mutant("a/A.kt", 41, "KILLED"),
                // On the last line, which did not change: left out.
                mutant("a/A.kt", 2, "SURVIVED"),
            ],
        )];
        assert_eq!(
            judge(&changes, &reports),
            Verdict::Fail(Some(
                "2 mutants not detected: core a/A.kt:3 NegateConditionalsMutator in appearance \
                 SURVIVED, past the last line of the file, 2; core a/A.kt:40 \
                 NegateConditionalsMutator in appearance NO_COVERAGE, past the last line of the \
                 file, 2"
                    .to_owned()
            ))
        );
        let detected = [("core", vec![mutant("a/A.kt", 3, "KILLED")])];
        assert_eq!(
            judge(&changes, &detected),
            Verdict::Pass(Some("1 mutant tested".to_owned()))
        );
        // A file that did not change keeps the mutants of its inlined code to itself.
        let other = [(
            "core",
            vec![
                mutant("a/A.kt", 1, "KILLED"),
                mutant("a/B.kt", 9, "SURVIVED"),
            ],
        )];
        assert_eq!(
            judge(&changes, &other),
            Verdict::Pass(Some("1 mutant tested".to_owned()))
        );
    }

    #[test]
    fn judge_names_each_changed_file_that_got_no_mutant() {
        // Outside targetClasses, or nothing Pitest knows how to mutate: "0 mutants tested" would
        // hide it.
        let three = changes(&[
            ("core", "a/A.kt", &[(1, 1)], 9),
            ("core", "a/Quiet.kt", &[(1, 5)], 5),
            ("strings", "s/S.kt", &[(2, 2)], 9),
        ]);
        let reports = [
            ("core", vec![mutant("a/A.kt", 1, "KILLED")]),
            // The same path in core does not count for strings.
            ("strings", vec![mutant("s/Other.kt", 2, "KILLED")]),
        ];
        assert_eq!(
            judge(&three, &reports),
            Verdict::Fail(Some(
                "2 changed files got no mutant (outside the classes Pitest mutates, or nothing it \
                 mutates): core a/Quiet.kt, strings s/S.kt"
                    .to_owned()
            ))
        );
        let one = changes(&[("core", "a/Quiet.kt", &[(1, 5)], 5)]);
        assert_eq!(
            judge(&one, &[("core", vec![mutant("a/A.kt", 1, "KILLED")])]),
            Verdict::Fail(Some(
                "1 changed file got no mutant (outside the classes Pitest mutates, or nothing it \
                 mutates): core a/Quiet.kt"
                    .to_owned()
            ))
        );
    }

    #[test]
    fn judge_passes_a_mutant_justified_for_its_mutator_on_its_line_and_fails_its_neighbours() {
        let changes = justify(
            changes(&[("core", "a/A.kt", &[(3, 4)], 9)]),
            "core",
            "a/A.kt",
            &[(3, "NegateConditionalsMutator")],
        );
        let justified = [(
            "core",
            vec![
                mutant("a/A.kt", 3, "SURVIVED"),
                mutant("a/A.kt", 4, "KILLED"),
            ],
        )];
        assert_eq!(
            judge(&changes, &justified),
            Verdict::Pass(Some("1 mutant tested, 1 justified".to_owned()))
        );
        // Another mutator on the same line, and the same mutator on the next line.
        let neighbours = [(
            "core",
            vec![
                mutant("a/A.kt", 3, "SURVIVED"),
                mutated("a/A.kt", 3, REMOVE, "SURVIVED"),
                mutant("a/A.kt", 4, "NO_COVERAGE"),
            ],
        )];
        assert_eq!(
            judge(&changes, &neighbours),
            Verdict::Fail(Some(
                "2 mutants not detected: core a/A.kt:3 NonVoidMethodCallMutator in appearance \
                 SURVIVED; core a/A.kt:4 NegateConditionalsMutator in appearance NO_COVERAGE"
                    .to_owned()
            ))
        );
    }

    #[test]
    fn judge_fails_on_a_justification_that_matches_no_undetected_mutant() {
        // The mutant is killed now, or the mutator is not the one Pitest reports: the comment
        // would hide the next mutant of that line.
        let changes = justify(
            changes(&[("core", "a/A.kt", &[(9, 9)], 9)]),
            "core",
            "a/A.kt",
            &[(3, "NegateConditionalsMutator"), (5, "Negate")],
        );
        let reports = [(
            "core",
            vec![
                mutant("a/A.kt", 3, "KILLED"),
                mutant("a/A.kt", 5, "SURVIVED"),
                mutant("a/A.kt", 9, "KILLED"),
            ],
        )];
        assert_eq!(
            judge(&changes, &reports),
            Verdict::Fail(Some(
                "2 justifications match no undetected mutant: core a/A.kt:3 \
                 NegateConditionalsMutator; core a/A.kt:5 Negate"
                    .to_owned()
            ))
        );
    }

    #[test]
    fn judge_fails_on_each_mutant_of_a_changed_line_that_no_test_detected() {
        let changes = changes(&[
            ("core", "a/A.kt", &[(3, 3)], 9),
            ("strings", "s/S.kt", &[(1, 9)], 9),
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
        let changes = changes(&[("strings", "a/A.kt", &[(3, 3)], 9)]);
        let reports = [
            ("core", vec![mutant("a/A.kt", 3, "SURVIVED")]),
            ("strings", vec![mutant("a/A.kt", 4, "SURVIVED")]),
        ];
        assert_eq!(
            judge(&changes, &reports),
            Verdict::Pass(Some("0 mutants tested".to_owned()))
        );
        let reports = [("strings", vec![mutant("a/A.kt", 3, "SURVIVED")])];
        assert!(matches!(judge(&changes, &reports), Verdict::Fail(_)));
    }

    #[test]
    fn justifications_reads_each_directive_for_the_next_line_of_code() {
        let source = format!(
            "package a\n\nfun f(x: Int): Int {{\n    {DIRECTIVE}NegateConditionalsMutator: \
             equivalent, x is never 0 here\n  {DIRECTIVE}RemoveConditionalMutator_EQUAL_ELSE: \
             equivalent — same\n    return if (x == 0) 1 else x\n}}\n\n\
             {DIRECTIVE}NonVoidMethodCallMutator: a cache, out of the contract\nval y = f(2)\n"
        );
        let mut expected = Justified::new();
        expected.insert(
            6,
            [
                "NegateConditionalsMutator",
                "RemoveConditionalMutator_EQUAL_ELSE",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        );
        expected.insert(
            10,
            std::iter::once("NonVoidMethodCallMutator".to_owned()).collect(),
        );
        assert_eq!(justifications(&source), Ok(expected));
        assert_eq!(
            justifications("package a\n// Pitest mutates this file.\nval a = 1\n"),
            Ok(Justified::new())
        );
    }

    #[test]
    fn justifications_refuses_a_directive_it_cannot_read_or_that_justifies_nothing() {
        let cases = [
            (
                format!("{DIRECTIVE}NegateConditionalsMutator\nval a = 1\n"),
                "1: a justification needs `<mutator>: <reason>`",
            ),
            (
                format!("{DIRECTIVE}NegateConditionalsMutator:  \nval a = 1\n"),
                "1: a justification needs a reason",
            ),
            (
                format!("{DIRECTIVE}NegateConditionalsMutator: 42 —\nval a = 1\n"),
                "1: a justification needs a reason",
            ),
            (
                format!("{DIRECTIVE}all: everything\nval a = 1\n"),
                "1: `all` is not a mutator of Pitest",
            ),
            (
                format!("{DIRECTIVE}Negate Conditionals: x\nval a = 1\n"),
                "1: `Negate Conditionals` is not a mutator of Pitest",
            ),
            (
                format!("{DIRECTIVE}NegateConditionals: x\nval a = 1\n"),
                "1: `NegateConditionals` is not a mutator of Pitest",
            ),
            (
                format!("{DIRECTIVE}negateConditionalsMutator: x\nval a = 1\n"),
                "1: `negateConditionalsMutator` is not a mutator of Pitest",
            ),
            (
                format!("val a = 1\n{DIRECTIVE}NegateConditionalsMutator: equivalent\n"),
                "2: a justification at the end of the file",
            ),
            (
                format!("{DIRECTIVE}NegateConditionalsMutator: equivalent\n\nval a = 1\n"),
                "2: a justification is followed by a line of code, not a blank one or a comment",
            ),
            (
                format!("{DIRECTIVE}NegateConditionalsMutator: equivalent\n// why\nval a = 1\n"),
                "2: a justification is followed by a line of code, not a blank one or a comment",
            ),
            (
                format!("val a = 1 {DIRECTIVE}NegateConditionalsMutator: equivalent\n"),
                "1: a justification is `// Pitest disable next-line <mutator>: <reason>`, alone on \
                 its line",
            ),
            (
                "/* Pitest disable next-line NegateConditionalsMutator: x */\nval a = 1\n"
                    .to_owned(),
                "1: a justification is `// Pitest disable next-line <mutator>: <reason>`, alone on \
                 its line",
            ),
            (
                "// Pitest disable NegateConditionalsMutator: x\nval a = 1\n".to_owned(),
                "1: a justification is `// Pitest disable next-line <mutator>: <reason>`, alone on \
                 its line",
            ),
        ];
        for (source, error) in cases {
            assert_eq!(justifications(&source), Err(error.to_owned()), "{source}");
        }
    }

    /// The `pitest { }` block of a module, as the lane agreed on it.
    fn agreed_block() -> String {
        format!(
            "pitest {{\n    pitestVersion = libs.versions.pitest\n    junit5PluginVersion = \
             libs.versions.pitestJunit5\n    {TARGET_CLASSES}\n    {MUTATORS}\n    \
             outputFormats = setOf(\"CSV\", \"HTML\")\n    timestampedReports = false\n    \
             // No threshold here.\n    failWhenNoMutations = false\n    threads = 4\n}}\n"
        )
    }

    const CORE_BUILD: &str = "android/core/build.gradle.kts";

    #[test]
    fn build_script_passes_the_agreed_block_and_the_plugin() {
        let core = format!(
            "// Pitest mutates its changed lines.\nplugins {{\n    alias(libs.plugins.pitest)\n}}\n\n\
             {}",
            agreed_block()
        );
        assert_eq!(build_script(CORE_BUILD, &core), Vec::<String>::new());
        let root = "plugins {\n    alias(libs.plugins.pitest) apply false\n}\n";
        assert_eq!(
            build_script("android/build.gradle.kts", root),
            Vec::<String>::new()
        );
        assert_eq!(
            build_script("android/app/build.gradle.kts", "plugins {}\n"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn build_script_refuses_what_could_hide_a_mutant() {
        let block = agreed_block();
        let with = |line: &str| block.replacen("    threads = 4\n", &format!("    {line}\n"), 1);
        let cases = [
            (
                with("excludedMethods = setOf(\"escaped\")"),
                "android/core/build.gradle.kts:10: excludedMethods hides mutants from Pitest",
            ),
            (
                format!("{block}pitest.excludedClasses = setOf(\"a.B\")\n"),
                "android/core/build.gradle.kts:12: excludedClasses hides mutants from Pitest",
            ),
            (
                with("avoidCallsTo = setOf(\"kotlin.jvm.internal\")"),
                "android/core/build.gradle.kts:10: avoidCallsTo hides mutants from Pitest",
            ),
            (
                with("features = setOf(\"+FNOTNULL\")"),
                "android/core/build.gradle.kts:10: features is not a setting of the pitest block",
            ),
            (
                block.replace(
                    TARGET_CLASSES,
                    "targetClasses = setOf(\"io.github.*.core.*\")",
                ),
                "android/core/build.gradle.kts:4: targetClasses = setOf(\"io.github.*.core.*\") \
                 is not the agreed one",
            ),
            (
                block.replace(MUTATORS, "mutators = setOf(\"DEFAULTS\")"),
                "android/core/build.gradle.kts:5: mutators = setOf(\"DEFAULTS\") is not the \
                 agreed one",
            ),
            (
                block.replace(&format!("    {MUTATORS}\n"), ""),
                "android/core/build.gradle.kts: the pitest block has no mutators",
            ),
            (
                "plugins {}\n".to_owned(),
                "android/core/build.gradle.kts: the pitest block has no targetClasses",
            ),
            (
                format!("{block}tasks.pitest {{\n    threads = 1\n}}\n"),
                "android/core/build.gradle.kts:12: Pitest is configured outside the pitest block",
            ),
            (
                format!("{block}pitest {{\n}}\n"),
                "android/core/build.gradle.kts:12: Pitest is configured outside the pitest block",
            ),
            (
                // A brace inside the block does not close it.
                with("threads = run {\n        4\n    }\n    verbose = true"),
                "android/core/build.gradle.kts:13: verbose is not a setting of the pitest block",
            ),
            (
                with("targetClasses.add(\"x\")"),
                "android/core/build.gradle.kts:10: targetClasses.add(\"x\") is not a setting of \
                 the pitest block",
            ),
        ];
        for (text, problem) in cases {
            let problems = build_script(CORE_BUILD, &text);
            assert!(
                problems.iter().any(|found| found == problem),
                "{text}\n{problems:?}"
            );
        }
        // Outside the modules Pitest mutates, a setting that hides mutants is refused as well.
        assert_eq!(
            build_script(
                "android/app/build.gradle.kts",
                "val x = 1\n// excludedMethods, in a comment\navoidCallsTo(\"a\")\n"
            ),
            vec![
                "android/app/build.gradle.kts:3: avoidCallsTo hides mutants from Pitest".to_owned()
            ]
        );
    }

    #[test]
    fn kotlin_source_refuses_the_annotations_pitest_does_not_mutate() {
        let path = "android/core/src/main/kotlin/a/A.kt";
        let text = "package a\n\n@DoNotMutate\nfun a() = 1\n\n@get:Generated val b = 2\n\
                    @javax.annotation.processing.Generated(\"x\") class C\n\
                    @file:CoverageIgnore\n// @Generated, in a comment\nval generated = 3\n";
        assert_eq!(
            kotlin_source(path, text),
            vec![
                format!("{path}:3: @DoNotMutate keeps Pitest away from its code"),
                format!("{path}:6: @Generated keeps Pitest away from its code"),
                format!("{path}:7: @Generated keeps Pitest away from its code"),
                format!("{path}:8: @CoverageIgnore keeps Pitest away from its code"),
            ]
        );
        assert_eq!(
            kotlin_source(path, "package a\n\n@JvmName(\"b\")\nfun a() = 1\n"),
            Vec::<String>::new()
        );
        // An import, an alias or a declaration of one of the names, and a block comment, which
        // code may follow; a longer name is another one.
        let text = "import javax.annotation.processing.Generated\n\
                    import org.pitest.DoNotMutate as Keep\ntypealias Skip = CoverageIgnore\n\
                    annotation class Generated\n/* @DoNotMutate */ fun a() = 1\n * @Generated\n\
                    import a.GeneratedCode\nimport a.Generated_Old\ntypealias DoNotMutateX = Int\n";
        assert_eq!(
            kotlin_source(path, text),
            [
                (1, "Generated"),
                (2, "DoNotMutate"),
                (3, "CoverageIgnore"),
                (4, "Generated"),
                (5, "DoNotMutate"),
                (6, "Generated"),
            ]
            .map(|(line, name)| format!("{path}:{line}: @{name} keeps Pitest away from its code"))
        );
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
        // The builds of the modules, with the agreed block of Pitest: `files` may replace them.
        for module in ["core", "strings"] {
            write(
                &dir,
                &[(
                    &format!("android/{module}/build.gradle.kts"),
                    &agreed_block(),
                )],
            );
        }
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
    fn step_fails_before_git_and_gradle_on_a_build_or_a_source_that_hides_mutants() {
        let hiding = agreed_block().replacen(
            "    threads = 4\n",
            "    excludedMethods = setOf(\"escaped\")\n",
            1,
        );
        let dir = repository(
            "hiding-build",
            &[
                (APPEARANCE, SOURCE),
                ("android/gradlew", &wrapper("", 0)),
                ("android/strings/build.gradle.kts", &hiding),
            ],
            &[],
        );
        assert_eq!(
            step(&dir, false),
            Verdict::Fail(Some(
                "android/strings/build.gradle.kts:10: excludedMethods hides mutants from Pitest"
                    .to_owned()
            ))
        );
        assert!(!dir.join("gradle.log").exists());
        std::fs::remove_dir_all(&dir).unwrap();
        let annotated = "package io.github.q.core\n\n@DoNotMutate\nfun a(x: Int) = x > 0\n";
        let dir = repository(
            "hiding-source",
            &[
                (APPEARANCE, annotated),
                ("android/gradlew", &wrapper("", 0)),
            ],
            &[],
        );
        assert_eq!(
            step(&dir, false),
            Verdict::Fail(Some(format!(
                "{APPEARANCE}:3: @DoNotMutate keeps Pitest away from its code"
            )))
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn step_passes_a_justified_survivor_and_fails_on_a_justification_it_cannot_read() {
        let changed = format!(
            "package io.github.q.core\n\n{DIRECTIVE}ConditionalsBoundaryMutator: equivalent, \
             a(0) is never asked\nfun a(x: Int) = x >= 0\n"
        );
        let csv = "Appearance.kt,io.github.q.core.AppearanceKt,org.pitest.ConditionalsBoundaryMutator\
                   ,a,4,SURVIVED,none\nAppearance.kt,io.github.q.core.AppearanceKt,m,a,4,KILLED,t\n";
        let dir = repository(
            "justified",
            &[(APPEARANCE, SOURCE), ("android/gradlew", &wrapper(csv, 0))],
            &[(APPEARANCE, &changed)],
        );
        assert_eq!(
            step(&dir, false),
            Verdict::Pass(Some("1 mutant tested, 1 justified".to_owned()))
        );
        std::fs::remove_dir_all(&dir).unwrap();
        let unreadable = format!("package io.github.q.core\n\n{DIRECTIVE}x\nfun a() = 1\n");
        let dir = repository(
            "unreadable-justification",
            &[(APPEARANCE, SOURCE), ("android/gradlew", &wrapper(csv, 0))],
            &[(APPEARANCE, &unreadable)],
        );
        assert_eq!(
            step(&dir, false),
            Verdict::Fail(Some(format!(
                "{APPEARANCE}:3: a justification needs `<mutator>: <reason>`"
            )))
        );
        assert!(!dir.join("gradle.log").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn guard_passes_without_android_and_fails_on_a_directory_it_cannot_read() {
        let dir = std::env::temp_dir().join(format!("xtask-pitest-guard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // No android/ at all: nothing to refuse.
        let missing = guard(&dir);
        // A file where the directory should be: an error, never taken for a missing directory.
        std::fs::write(dir.join("android"), "").unwrap();
        let unreadable = guard(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(missing, Ok(()));
        let Err(error) = unreadable else {
            panic!("{unreadable:?}");
        };
        assert!(error.starts_with("could not read android: "), "{error}");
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
