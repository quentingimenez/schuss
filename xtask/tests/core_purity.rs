//! The purity of the core (docs/decisions/0007-coeur-no-std.md).
//! - Its own code: every token of `core/src`, whatever the `cfg`, holds none of the ways out of
//!   a `no_std` crate.
//! - Its dependencies: approved one by one, from crates.io, without features of their own,
//!   build scripts or proc-macros. `cargo xtask no-std` builds them without `std`.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::str::FromStr;

use proc_macro2::{Delimiter, TokenStream, TokenTree};
use xtask::no_std::TARGETS;
use xtask::verify::root;
use yaml_rust2::{Yaml, YamlLoader};

const CORE: &str = "schuss-core";

/// The identifiers that the sources of the core may not hold anywhere, with why. Anywhere, not
/// only before a `!` or in an attribute: `use` renames a macro (`use core::env as e;`), and a
/// `macro_rules!` builds a call or an attribute from an identifier it is given (`m!(path)` for
/// `#[$name = "…"]`). Only the identifier itself cannot hide, even behind a `cfg`.
const BANNED: [(&str, &str); 12] = [
    ("std", "a no_std crate reaches std through this name only"),
    ("env", "reads the environment of the machine that compiles"),
    (
        "option_env",
        "reads the environment of the machine that compiles",
    ),
    ("include", "compiles a file that this test does not read"),
    ("include_str", "reads a file of the machine that compiles"),
    ("include_bytes", "reads a file of the machine that compiles"),
    (
        "path",
        "`#[path]` compiles a file that this test does not read",
    ),
    (
        "unsafe",
        "unsafe code: raw memory, foreign functions, unsafe attributes",
    ),
    ("global_asm", "machine code, without `unsafe`"),
    (
        "no_mangle",
        "an unsafe attribute, without `unsafe` before edition 2024",
    ),
    (
        "export_name",
        "an unsafe attribute, without `unsafe` before edition 2024",
    ),
    (
        "link_section",
        "an unsafe attribute, without `unsafe` before edition 2024",
    ),
];

/// The packages of the core's build that may run code at compile time (a build script or a
/// proc-macro), each with its reason. None today.
const COMPILE_TIME_CODE: [(&str, &str); 0] = [];

/// The crates that the core may depend on, directly or not, each at one version. A test cannot
/// judge a dependency: what it does under a `cfg` the targets do not set, or once linked into an
/// app. So the orchestrator adds one here after reading the source of that version: no `extern`
/// block, no `env!` other than `CARGO_PKG_*`, no `include!` outside the crate, no `std` behind a
/// `cfg`. None today.
const APPROVED: [(&str, &str); 0] = [];

/// The source of the crates of crates.io, as `cargo metadata` names it.
const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";

/// The tokens of `stream`, as text, with the delimiters of each group around its tokens.
fn words(stream: TokenStream, out: &mut Vec<String>) {
    for tree in stream {
        match tree {
            TokenTree::Group(group) => {
                let (open, close) = match group.delimiter() {
                    Delimiter::Parenthesis => ("(", ")"),
                    Delimiter::Brace => ("{", "}"),
                    Delimiter::Bracket => ("[", "]"),
                    Delimiter::None => ("", ""),
                };
                out.push(open.to_owned());
                words(group.stream(), out);
                out.push(close.to_owned());
            }
            TokenTree::Ident(ident) => out.push(ident.to_string()),
            TokenTree::Punct(punct) => out.push(punct.as_char().to_string()),
            TokenTree::Literal(literal) => out.push(literal.to_string()),
        }
    }
}

/// What `source` holds of the ways out of the core, one message each.
fn violations(source: &str) -> Vec<String> {
    let stream = match TokenStream::from_str(source) {
        Ok(stream) => stream,
        Err(error) => return vec![format!("does not lex: {error}")],
    };
    let mut all = Vec::new();
    words(stream, &mut all);
    let mut found = Vec::new();
    for (index, word) in all.iter().enumerate() {
        // A raw identifier, `r#std`, names the same item as `std`.
        let name = word.strip_prefix("r#").unwrap_or(word);
        if let Some((_, why)) = BANNED.iter().find(|(banned, _)| *banned == name) {
            found.push(format!("`{word}`: {why}"));
        } else if name == "extern"
            && !all[index..]
                .iter()
                .take(4)
                .map(String::as_str)
                .eq(["extern", "crate", "alloc", ";"])
        {
            found.push(format!("`{word}`: only `extern crate alloc;` may appear"));
        } else if word == "$" && all.get(index + 1).is_some_and(|next| next == "{") {
            // `${concat(option, _env)}`, unstable today, would build an identifier.
            found.push("`${`: a metavariable expression can build an identifier".to_owned());
        }
    }
    found
}

/// Whether `source` carries `#![cfg_attr(not(test), no_std)]` at its top level.
fn is_no_std_outside_tests(source: &str) -> bool {
    let (Ok(source), Ok(expected)) = (
        TokenStream::from_str(source),
        TokenStream::from_str("cfg_attr(not(test), no_std)"),
    ) else {
        return false;
    };
    let mut attribute = Vec::new();
    words(expected, &mut attribute);
    let top: Vec<TokenTree> = source.into_iter().collect();
    top.windows(3).any(|trees| match trees {
        [
            TokenTree::Punct(hash),
            TokenTree::Punct(bang),
            TokenTree::Group(group),
        ] => {
            let mut inside = Vec::new();
            words(group.stream(), &mut inside);
            hash.as_char() == '#'
                && bang.as_char() == '!'
                && group.delimiter() == Delimiter::Bracket
                && inside == attribute
        }
        _ => false,
    })
}

/// The `.rs` files under `dir`, sorted. A symbolic link, or a file of another kind, is an error:
/// the compiler would follow the link where this test does not look, and only `include!` could
/// read another file.
fn rust_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(path) = todo.pop() {
        let kind = std::fs::symlink_metadata(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?
            .file_type();
        if kind.is_symlink() {
            return Err(format!("{} is a symbolic link", path.display()));
        }
        if kind.is_dir() {
            let entries =
                std::fs::read_dir(&path).map_err(|error| format!("{}: {error}", path.display()))?;
            for entry in entries {
                todo.push(
                    entry
                        .map_err(|error| format!("{}: {error}", path.display()))?
                        .path(),
                );
            }
        } else if kind.is_file() && path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        } else {
            return Err(format!("{} is not a .rs file", path.display()));
        }
    }
    files.sort();
    Ok(files)
}

#[test]
fn the_sources_of_the_core_hold_no_way_out() {
    let metadata = metadata(&["--no-deps"]);
    let src = root().join("core/src");
    let libs: Vec<&str> = core(&metadata)["targets"]
        .as_vec()
        .unwrap()
        .iter()
        .filter(|target| {
            target["kind"]
                .as_vec()
                .unwrap()
                .iter()
                .any(|kind| kind.as_str() == Some("lib"))
        })
        .map(|target| target["src_path"].as_str().unwrap())
        .collect();
    assert_eq!(
        libs,
        [src.join("lib.rs").to_str().unwrap()],
        "the library of the core"
    );
    let mut found = Vec::new();
    for file in rust_files(&src).unwrap() {
        let source = std::fs::read_to_string(&file).unwrap();
        for violation in violations(&source) {
            found.push(format!("{}: {violation}", file.display()));
        }
    }
    assert!(found.is_empty(), "{found:#?}");
    let lib = std::fs::read_to_string(src.join("lib.rs")).unwrap();
    assert!(
        is_no_std_outside_tests(&lib),
        "core/src/lib.rs does not carry #![cfg_attr(not(test), no_std)]"
    );
}

#[test]
fn the_scanner_finds_each_banned_identifier_raw_or_not() {
    for (name, _) in BANNED {
        for word in [name.to_owned(), format!("r#{name}")] {
            let found = violations(&format!("m!({word});"));
            assert_eq!(found.len(), 1, "{word}: {found:?}");
            assert!(
                found[0].starts_with(&format!("`{word}`: ")),
                "{word}: {found:?}"
            );
        }
    }
}

#[test]
fn the_scanner_finds_each_way_out_wherever_it_hides() {
    let cases = [
        ("extern crate std;", "`std`"),
        (
            "#[cfg(target_feature = \"crt-static\")]\nextern crate std;",
            "`std`",
        ),
        (
            "#[cfg(panic = \"unwind\")]\npub use ::std::fs::read;",
            "`std`",
        ),
        (
            "macro_rules! m {\n    () => { extern crate std; };\n}",
            "`std`",
        ),
        (
            "macro_rules! m {\n    ($c:ident) => { extern crate $c; };\n}\nm!(std);",
            "`std`",
        ),
        (
            "#[cfg(not(debug_assertions))]\nconst H: _ = option_env!(\"H\");",
            "`option_env`",
        ),
        (
            "#[cfg(target_os = \"ios\")]\nconst H: _ = core::option_env!(\"H\");",
            "`option_env`",
        ),
        ("use core::option_env as read;", "`option_env`"),
        (
            "macro_rules! c {\n    ($m:ident) => { $m!(\"H\") };\n}\nc!(option_env);",
            "`option_env`",
        ),
        ("#[doc = env!(\"HOME\")]\npub fn f() {}", "`env`"),
        ("pub const N: u8 = include!(\"../../x.rs\");", "`include`"),
        (
            "#[doc = include_str!(\"../README.md\")]\npub fn f() {}",
            "`include_str`",
        ),
        (
            "pub const B: &[u8] = include_bytes!(\"/etc/passwd\");",
            "`include_bytes`",
        ),
        ("#[path = \"../../pipeline/src/x.rs\"]\nmod x;", "`path`"),
        (
            "#[cfg_attr(target_os = \"android\", path = \"x.rs\")]\nmod x;",
            "`path`",
        ),
        (
            "macro_rules! m {\n    ($a:ident) => { #[$a = \"x\"] mod x; };\n}\nm!(path);",
            "`path`",
        ),
        (
            "unsafe extern \"C\" {\n    fn abs(x: i32) -> i32;\n}",
            "`unsafe`",
        ),
        ("#[unsafe(no_mangle)]\npub fn f() {}", "`unsafe`"),
        (
            "#[cfg_attr(any(), export_name = \"getenv\")]\nfn f() {}",
            "`export_name`",
        ),
        ("core::arch::global_asm!(\"nop\");", "`global_asm`"),
        ("extern \"C\" fn f() {}", "`extern`"),
        ("extern crate core;", "`extern`"),
        ("extern crate alloc as a;", "`extern`"),
        ("extern crate alloc", "`extern`"),
        (
            "macro_rules! m {\n    () => { extern { crate alloc; } };\n}",
            "`extern`",
        ),
        ("r#extern crate alloc;", "`r#extern`"),
        (
            "macro_rules! m {\n    () => { ${concat(option, _env)}!(\"H\") };\n}",
            "`${`",
        ),
        ("pub fn f() {", "does not lex"),
    ];
    for (source, expected) in cases {
        let found = violations(source);
        assert!(
            found
                .iter()
                .any(|violation| violation.starts_with(expected)),
            "{source}\n{found:?}"
        );
    }
}

/// Ordinary code of a `no_std` crate, which says `std`, `env!` and the others in its comments and
/// its literals only.
const ORDINARY: &str = r##"//! Lifts, without `std`, `env!`, `#[path]` or `unsafe`.
extern crate alloc;

use alloc::{string::String, vec::Vec};
use core::fmt;

/// A lift: `include_bytes!` and `extern crate std;` in a doc comment are text.
#[derive(Debug, Clone, PartialEq)]
pub struct Lift<'a> {
    /// The environment, a word that starts like `env`.
    pub environment: &'a str,
    /// Its paths, their std deviation, and the count of unsafe crossings.
    pub paths: Vec<u32>,
    pub std_dev: f64,
    pub include_closed: bool,
    pub unsafe_crossings: u8,
}

/* A block comment: extern crate std; unsafe { } /* nested: include!("x") */ */
#[must_use]
pub fn describe(lift: &Lift<'_>) -> String {
    let text = "std env! include! #[path = \"x\"] unsafe extern";
    let raw = r#"extern crate std;"#;
    let (byte, letter) = (b'e', 'u');
    alloc::format!("{text} {raw} {byte} {letter} {}", lift.environment)
}

impl fmt::Display for Lift<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.environment)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn describes() {
        assert_eq!(alloc::format!("{}", 1), "1");
    }
}
"##;

#[test]
fn the_scanner_lets_ordinary_code_pass() {
    assert_eq!(violations(ORDINARY), Vec::<String>::new());
    assert_eq!(violations("extern crate alloc;"), Vec::<String>::new());
}

#[test]
fn words_keeps_the_groups_apart() {
    let mut found = Vec::new();
    words(
        TokenStream::from_str("extern { crate alloc; } r#std 'a' \"s\"").unwrap(),
        &mut found,
    );
    assert_eq!(
        found,
        [
            "extern", "{", "crate", "alloc", ";", "}", "r#std", "'a'", "\"s\""
        ]
    );
}

#[test]
fn only_the_exact_attribute_at_the_top_of_lib_rs_keeps_std_out() {
    assert!(is_no_std_outside_tests(
        "//! Doc.\n#![cfg_attr(not(test), no_std)]\nextern crate alloc;\n"
    ));
    assert!(is_no_std_outside_tests(
        "#![cfg_attr( not( test ),no_std )]"
    ));
    for source in [
        "#![cfg_attr(any(), no_std)]",
        "#![cfg_attr(not(debug_assertions), no_std)]",
        "#![cfg_attr(not(test), no_std, no_core)]",
        "#![no_std]",
        "#[cfg_attr(not(test), no_std)]",
        "mod m {\n    #![cfg_attr(not(test), no_std)]\n}",
        "// #![cfg_attr(not(test), no_std)]",
        "#![cfg_attr(not(test), no_std)",
        "",
    ] {
        assert!(!is_no_std_outside_tests(source), "{source}");
    }
}

#[test]
fn rust_files_refuses_a_link_or_a_file_of_another_kind() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("core-purity-files");
    let _ = std::fs::remove_dir_all(&dir);
    let src = dir.join("src");
    std::fs::create_dir_all(src.join("a")).unwrap();
    std::fs::write(src.join("lib.rs"), "").unwrap();
    std::fs::write(src.join("a/b.rs"), "").unwrap();
    assert_eq!(
        rust_files(&src),
        Ok(vec![src.join("a/b.rs"), src.join("lib.rs")])
    );
    let data = src.join("a/data.json");
    std::fs::write(&data, "{}").unwrap();
    assert_eq!(
        rust_files(&src),
        Err(format!("{} is not a .rs file", data.display()))
    );
    std::fs::remove_file(&data).unwrap();
    assert_eq!(
        rust_files(&dir.join("absent"))
            .map_err(|error| error.starts_with(&format!("{}: ", dir.join("absent").display()))),
        Err(true)
    );
    #[cfg(unix)]
    {
        let link = src.join("a/link.rs");
        std::os::unix::fs::symlink(src.join("lib.rs"), &link).unwrap();
        assert_eq!(
            rust_files(&src),
            Err(format!("{} is a symbolic link", link.display()))
        );
        std::fs::remove_file(&link).unwrap();
        let elsewhere = dir.join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, src.join("c")).unwrap();
        assert_eq!(
            rust_files(&src),
            Err(format!("{} is a symbolic link", src.join("c").display()))
        );
        assert_eq!(
            rust_files(&src.join("c")),
            Err(format!("{} is a symbolic link", src.join("c").display()))
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A crate without `std`, that uses `alloc`.
const PROBE: &str = "#![no_std]\nextern crate alloc;\n/// One byte.\n#[must_use]\n\
                     pub fn one() -> alloc::vec::Vec<u8> {\n    alloc::vec![1]\n}\n";

#[test]
fn the_sysroot_of_no_std_has_alloc_but_not_std() {
    // The real compiler, for the host, against the sysroot that `cargo xtask no-std` makes.
    let rustc = |args: &[&str]| {
        let output = Command::new("rustc")
            .current_dir(root())
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "rustc {args:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let version = rustc(&["-vV"]);
    let host = version
        .lines()
        .find_map(|line| line.strip_prefix("host: "))
        .unwrap();
    let toolchain = PathBuf::from(rustc(&["--print", "sysroot"]).trim());
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-std-probe");
    let sysroot = dir.join("sysroot");
    xtask::no_std::make_sysroot(&toolchain, &sysroot, host).unwrap();
    std::fs::create_dir_all(dir.join("out")).unwrap();
    let build = |name: &str, source: &str| {
        let file = dir.join(format!("{name}.rs"));
        std::fs::write(&file, source).unwrap();
        Command::new("rustc")
            .current_dir(root())
            .args([
                "--edition",
                "2024",
                "--crate-type",
                "rlib",
                "--target",
                host,
            ])
            .arg("--sysroot")
            .arg(&sysroot)
            .arg("--out-dir")
            .arg(dir.join("out"))
            .arg(&file)
            .output()
            .unwrap()
    };
    let alone = build("alone", PROBE);
    let stderr = String::from_utf8_lossy(&alone.stderr);
    assert!(alone.status.success(), "{stderr}");
    let with_std = build("with_std", &format!("{PROBE}extern crate std;\n"));
    let stderr = String::from_utf8_lossy(&with_std.stderr);
    assert!(!with_std.status.success(), "the sysroot has std");
    assert!(stderr.contains("can't find crate for `std`"), "{stderr}");
}

/// Runs cargo at the root of the repository and returns its stdout.
fn cargo(args: &[&str]) -> String {
    let output = Command::new("cargo")
        .current_dir(root())
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "cargo {}: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

/// `cargo metadata` with `args`, read as YAML, of which its JSON is a subset.
fn metadata(args: &[&str]) -> Yaml {
    let text = cargo(&[&["metadata", "--format-version", "1", "--locked"], args].concat());
    YamlLoader::load_from_str(&text).unwrap().remove(0)
}

/// The package of the core in `metadata`.
fn core(metadata: &Yaml) -> &Yaml {
    metadata["packages"]
        .as_vec()
        .unwrap()
        .iter()
        .find(|package| package["name"].as_str() == Some(CORE))
        .unwrap()
}

/// The packages that a build of the core compiles, for every platform: the core, then what its
/// normal and build dependencies reach. Not the dev-dependencies of its tests.
fn build_of_the_core(metadata: &Yaml) -> Vec<&Yaml> {
    let packages = metadata["packages"].as_vec().unwrap();
    let nodes = metadata["resolve"]["nodes"].as_vec().unwrap();
    let mut todo = vec![core(metadata)["id"].as_str().unwrap()];
    let mut seen: Vec<&str> = Vec::new();
    while let Some(id) = todo.pop() {
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        let node = nodes
            .iter()
            .find(|node| node["id"].as_str() == Some(id))
            .unwrap();
        for dep in node["deps"].as_vec().unwrap() {
            let kinds = dep["dep_kinds"].as_vec().unwrap();
            if kinds
                .iter()
                .any(|kind| kind["kind"].as_str() != Some("dev"))
            {
                todo.push(dep["pkg"].as_str().unwrap());
            }
        }
    }
    seen.iter()
        .map(|id| {
            packages
                .iter()
                .find(|package| package["id"].as_str() == Some(*id))
                .unwrap()
        })
        .collect()
}

#[test]
fn the_core_has_no_features() {
    // `cargo xtask no-std` builds the default features only: a feature could bring std back.
    let metadata = metadata(&["--no-deps"]);
    let features = &core(&metadata)["features"];
    assert_eq!(
        features.as_hash().map(yaml_rust2::yaml::Hash::len),
        Some(0),
        "the core has features: {features:?}"
    );
}

#[test]
fn every_dependency_of_the_core_is_an_approved_crate_of_crates_io() {
    let metadata = metadata(&[]);
    for package in build_of_the_core(&metadata).into_iter().skip(1) {
        let name = package["name"].as_str().unwrap();
        let version = package["version"].as_str().unwrap();
        assert_eq!(
            package["source"].as_str(),
            Some(CRATES_IO),
            "{name} {version} does not come from crates.io"
        );
        assert!(
            APPROVED.contains(&(name, version)),
            "{name} {version} is not approved: ask the orchestrator (APPROVED)"
        );
    }
}

#[test]
fn nothing_in_the_build_of_the_core_runs_at_compile_time() {
    let metadata = metadata(&[]);
    for package in build_of_the_core(&metadata) {
        let name = package["name"].as_str().unwrap();
        let kinds: Vec<&str> = package["targets"]
            .as_vec()
            .unwrap()
            .iter()
            .flat_map(|target| target["kind"].as_vec().unwrap())
            .filter_map(Yaml::as_str)
            .collect();
        let runs = kinds
            .iter()
            .any(|kind| matches!(*kind, "custom-build" | "proc-macro"));
        assert!(
            !runs
                || COMPILE_TIME_CODE
                    .iter()
                    .any(|(allowed, _)| *allowed == name),
            "{name} runs code at compile time: {kinds:?}"
        );
    }
}

/// The packages of `cargo tree` for `target` with `args`, one `package|features` a line.
fn tree(target: &str, args: &[&str]) -> Vec<String> {
    let format = [
        "tree",
        "--locked",
        "--edges",
        "normal",
        "--target",
        target,
        "--prefix",
        "none",
        "--no-dedupe",
        "--format",
        "{p}|{f}",
    ];
    let text = cargo(&[&format[..], args].concat());
    text.lines().map(str::to_owned).collect()
}

#[test]
fn the_workspace_turns_on_no_feature_of_the_core_dependencies() {
    // `cargo xtask no-std` builds the core alone. In a build with other members, cargo unifies
    // the features of the shared dependencies: one could bring std back to the core.
    for target in TARGETS {
        let alone = tree(target, &["--package", CORE]);
        let package = |line: &str| line.split('|').next().unwrap().to_owned();
        let packages: Vec<String> = alone.iter().map(|line| package(line)).collect();
        assert!(packages.iter().any(|name| name.starts_with("schuss-core ")));
        for line in tree(target, &["--workspace", "--all-features"]) {
            assert!(
                !packages.contains(&package(&line)) || alone.contains(&line),
                "{target}: the workspace builds {line}, the core alone {alone:?}"
            );
        }
    }
}
