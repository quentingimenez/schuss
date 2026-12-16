//! `cargo xtask bindings`: generates the bindings of the ffi lane and compares them, byte for
//! byte, with the committed ones: Kotlin and Swift in `ffi/bindings/`, by the `uniffi-bindgen` of
//! the ffi crate, and the TypeScript declarations in `wasm/bindings/`, by the wasm-bindgen CLI.
//! The apps build against the committed files: a change of the API without them fails here.
//!
//! Each set is generated into `<target>/bindings/<set>`, emptied first, where it stays: when the
//! API changes, its files replace the committed ones (`ffi/CLAUDE.md`). `<target>` is cargo's
//! target directory, from `cargo metadata`. Node then calls the JavaScript glue of the wasm set,
//! as the web app does (`wasm/tests/glue.mjs`). The task prints one
//! verdict line per set, with the files that differ, then a summary line. Its exit code is the
//! number of failed sets.

use std::collections::BTreeMap;
use std::path::Path;

use crate::verify::{Verdict, drive, root, run_command, target_dir};

/// The name of the task, and of its stage in `verify`.
pub const NAME: &str = "bindings";

/// Each set of bindings: its name, the directory of its committed files from the root, and the
/// only file it keeps of those its generator writes, if it keeps one only. wasm-bindgen writes
/// the JavaScript glue and the `.wasm` too, which the web app builds itself.
pub const SETS: [(&str, &str, Option<&str>); 2] = [
    ("ffi", "ffi/bindings", None),
    ("wasm", "wasm/bindings", Some("schuss_wasm.d.ts")),
];

/// Runs the task, printing to stdout, and returns the number of failed sets.
#[must_use]
pub fn run(offline: bool) -> u8 {
    let root = root();
    let target = target_dir(root, offline).and_then(|target| match target.to_str() {
        Some(target) => Ok(target.to_owned()),
        None => Err(format!("{} is not UTF-8", target.display())),
    });
    let results = SETS.iter().map(|(name, committed, kept)| {
        let verdict = match &target {
            Ok(target) => check(root, target, name, committed, *kept, offline),
            Err(reason) => Verdict::Fail(Some(reason.clone())),
        };
        (*name, verdict)
    });
    drive(NAME, results, &mut std::io::stdout())
}

/// Generates the set `name` into `<target>/bindings/<name>`, then compares it.
fn check(
    root: &Path,
    target: &str,
    name: &str,
    committed: &str,
    kept: Option<&str>,
    offline: bool,
) -> Verdict {
    let out = Path::new(target).join("bindings").join(name);
    match std::fs::remove_dir_all(&out) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            return Verdict::Fail(Some(format!("could not empty {}: {error}", out.display())));
        }
        _ => {}
    }
    for argv in commands(name, target, offline) {
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        if let Verdict::Fail(note) = run_command(root, &argv) {
            let failed = || format!("{} failed", argv.join(" "));
            return Verdict::Fail(Some(note.unwrap_or_else(failed)));
        }
    }
    compare(root, committed, &out, kept)
}

/// The command lines that generate the set `name` into `<target>/bindings/<name>`, `target` being
/// cargo's target directory: the library first, then its bindings, then, for the wasm set, the
/// test of its glue under Node.
#[must_use]
pub fn commands(name: &str, target: &str, offline: bool) -> Vec<Vec<String>> {
    let out = format!("{target}/bindings/{name}");
    let words = |line: &str| line.split(' ').map(str::to_owned).collect::<Vec<_>>();
    let mut build = words("cargo build --locked -p");
    let mut generate = if name == "ffi" {
        build.extend(words("schuss-ffi --lib"));
        let library = format!(
            "{target}/debug/{}schuss_ffi{}",
            std::env::consts::DLL_PREFIX,
            std::env::consts::DLL_SUFFIX
        );
        let mut run = words("cargo run --locked -p schuss-ffi --features cli --bin uniffi-bindgen");
        run.extend(["--".to_owned(), library, out]);
        run
    } else {
        build.extend(words("schuss-wasm --lib --target wasm32-unknown-unknown"));
        let mut run = words("wasm-bindgen --target web --out-dir");
        run.extend([
            out,
            format!("{target}/wasm32-unknown-unknown/debug/schuss_wasm.wasm"),
        ]);
        run
    };
    if offline {
        build.insert(3, "--offline".to_owned());
        if name == "ffi" {
            generate.insert(3, "--offline".to_owned());
        }
    }
    let mut lines = vec![build, generate];
    if name == "wasm" {
        let glue = words("node wasm/tests/glue.mjs");
        lines.push([glue, vec![format!("{target}/bindings/wasm")]].concat());
    }
    lines
}

/// Passes when `generated` holds the files of `root/committed`, byte for byte, and no other
/// (only `kept`, when given); fails with the files that differ otherwise, and when `committed`
/// holds no file: an empty set would match a generator that writes nothing.
#[must_use]
pub fn compare(root: &Path, committed: &str, generated: &Path, kept: Option<&str>) -> Verdict {
    let (old, mut new) = match (files(&root.join(committed)), files(generated)) {
        (Ok(old), _) if old.is_empty() => {
            return Verdict::Fail(Some(format!("{committed} holds no file")));
        }
        (Ok(old), Ok(new)) => (old, new),
        (Err(reason), _) | (_, Err(reason)) => return Verdict::Fail(Some(reason)),
    };
    if let Some(kept) = kept {
        new.retain(|name, _| name == kept);
    }
    let mut stale: Vec<&str> = old.keys().chain(new.keys()).map(String::as_str).collect();
    stale.sort_unstable();
    stale.dedup();
    stale.retain(|name| old.get(*name) != new.get(*name));
    if stale.is_empty() {
        Verdict::Pass(None)
    } else {
        Verdict::Fail(Some(format!("{committed} is stale: {}", stale.join(", "))))
    }
}

/// The files under `dir`, by their path from it with `/`, with their bytes. A directory that does
/// not exist holds none.
fn files(dir: &Path) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut found = BTreeMap::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(next) = todo.pop() {
        let entries = match std::fs::read_dir(&next) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && next == dir => {
                return Ok(found);
            }
            entries => entries.map_err(|error| format!("{}: {error}", next.display()))?,
        };
        for entry in entries {
            let path = entry
                .map_err(|error| format!("{}: {error}", next.display()))?
                .path();
            if path.is_dir() {
                todo.push(path);
                continue;
            }
            let bytes =
                std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
            let name = path.strip_prefix(dir).unwrap_or(&path).to_string_lossy();
            found.insert(name.replace('\\', "/"), bytes);
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{Verdict, commands, compare};

    fn lines(commands: &[Vec<String>]) -> Vec<String> {
        commands.iter().map(|argv| argv.join(" ")).collect()
    }

    #[test]
    fn commands_build_each_library_then_generate_its_bindings() {
        assert_eq!(
            lines(&commands("ffi", "/t", false)),
            [
                "cargo build --locked -p schuss-ffi --lib",
                "cargo run --locked -p schuss-ffi --features cli --bin uniffi-bindgen -- \
                 /t/debug/libschuss_ffi.so /t/bindings/ffi"
            ]
        );
        // The glue that wasm-bindgen writes, called under Node.
        assert_eq!(
            lines(&commands("wasm", "/t", false)),
            [
                "cargo build --locked -p schuss-wasm --lib --target wasm32-unknown-unknown",
                "wasm-bindgen --target web --out-dir /t/bindings/wasm \
                 /t/wasm32-unknown-unknown/debug/schuss_wasm.wasm",
                "node wasm/tests/glue.mjs /t/bindings/wasm"
            ]
        );
    }

    #[test]
    fn commands_keep_cargo_offline_when_asked() {
        assert_eq!(
            lines(&commands("ffi", "/t", true)),
            [
                "cargo build --locked --offline -p schuss-ffi --lib",
                "cargo run --locked --offline -p schuss-ffi --features cli --bin uniffi-bindgen \
                 -- /t/debug/libschuss_ffi.so /t/bindings/ffi"
            ]
        );
        // wasm-bindgen and the glue test never go on the network.
        assert_eq!(
            lines(&commands("wasm", "/t", true)),
            [
                "cargo build --locked --offline -p schuss-wasm --lib --target \
                 wasm32-unknown-unknown",
                "wasm-bindgen --target web --out-dir /t/bindings/wasm \
                 /t/wasm32-unknown-unknown/debug/schuss_wasm.wasm",
                "node wasm/tests/glue.mjs /t/bindings/wasm"
            ]
        );
    }

    /// A fresh directory with `files`, each a path and its text.
    fn tree(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("xtask-bindings-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (path, text) in files {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        dir
    }

    const COMMITTED: [(&str, &str); 3] = [
        ("set/kotlin/a.kt", "a"),
        ("set/swift/b.swift", "b"),
        ("set/swift/c.h", "c"),
    ];

    #[test]
    fn compare_passes_on_the_same_files_with_the_same_bytes() {
        let root = tree("same", &COMMITTED);
        let generated = tree(
            "same-generated",
            &[
                ("kotlin/a.kt", "a"),
                ("swift/b.swift", "b"),
                ("swift/c.h", "c"),
            ],
        );
        assert_eq!(compare(&root, "set", &generated, None), Verdict::Pass(None));
    }

    #[test]
    fn compare_names_each_file_that_changed_appeared_or_went() {
        let root = tree("stale", &COMMITTED);
        // a.kt changed by one byte, c.h went, d.swift appeared.
        let generated = tree(
            "stale-generated",
            &[
                ("kotlin/a.kt", "A"),
                ("swift/b.swift", "b"),
                ("swift/d.swift", "d"),
            ],
        );
        assert_eq!(
            compare(&root, "set", &generated, None),
            Verdict::Fail(Some(
                "set is stale: kotlin/a.kt, swift/c.h, swift/d.swift".to_owned()
            ))
        );
        let missing = generated.join("nothing-generated");
        assert_eq!(
            compare(&root, "set", &missing, None),
            Verdict::Fail(Some(
                "set is stale: kotlin/a.kt, swift/b.swift, swift/c.h".to_owned()
            ))
        );
    }

    #[test]
    fn compare_keeps_the_one_generated_file_a_set_commits() {
        let root = tree("kept", &[("set/x.d.ts", "x")]);
        let generated = tree(
            "kept-generated",
            &[("x.d.ts", "x"), ("x.js", "js"), ("x_bg.wasm", "w")],
        );
        assert_eq!(
            compare(&root, "set", &generated, Some("x.d.ts")),
            Verdict::Pass(None)
        );
        std::fs::write(generated.join("x.d.ts"), "y").unwrap();
        assert_eq!(
            compare(&root, "set", &generated, Some("x.d.ts")),
            Verdict::Fail(Some("set is stale: x.d.ts".to_owned()))
        );
    }

    #[test]
    fn compare_fails_a_committed_set_without_files_even_when_nothing_is_generated() {
        // The set gone, or emptied, and a generator that writes nothing: nothing is compared.
        let root = tree("gone", &[]);
        let generated = tree("gone-generated", &[]);
        let none = Verdict::Fail(Some("set holds no file".to_owned()));
        assert_eq!(compare(&root, "set", &generated, None), none);
        std::fs::create_dir(root.join("set")).unwrap();
        assert_eq!(compare(&root, "set", &generated, None), none);
        let kept = tree("gone-kept", &[("x.js", "js")]);
        assert_eq!(compare(&root, "set", &kept, Some("x.d.ts")), none);
    }

    #[test]
    fn compare_names_a_directory_it_cannot_read() {
        let root = tree("unreadable", &[("set", "a file, not a directory")]);
        let generated = tree("unreadable-generated", &[]);
        match compare(&root, "set", &generated, None) {
            Verdict::Fail(Some(reason)) => {
                assert!(
                    reason.starts_with(&format!("{}: ", Path::new(&root).join("set").display())),
                    "{reason}"
                );
            }
            other => panic!("expected a failure with the path, got {other:?}"),
        }
    }
}
