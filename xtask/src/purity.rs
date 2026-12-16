//! The scan of the sources of the core, token by token (docs/decisions/0007-coeur-no-std.md),
//! which `xtask/tests/core_purity.rs` runs on `core/src`.
//!
//! It lexes with `proc-macro2`, whose lexer follows the one of rustc for the edition of the core,
//! 2024 (the test checks it). It sees every token, under any `cfg`, in macro bodies and in
//! attributes. It does not expand macros nor resolve names: it refuses names, wherever they are.
//! Where rustc reads the start of a file otherwise than `proc-macro2` (a shebang line, a
//! frontmatter), it refuses the file.

use std::path::{Path, PathBuf};
use std::str::FromStr;

use proc_macro2::{Delimiter, TokenStream, TokenTree};

/// The identifiers that the sources of the core may not hold anywhere, with why. Anywhere, not
/// only before a `!` or in an attribute: `use` renames a macro (`use core::env as e;`), and a
/// `macro_rules!` builds a call or an attribute from an identifier it is given (`m!(path)` for
/// `#[$name = "…"]`). Only the identifier itself cannot hide, even behind a `cfg`.
pub const BANNED: [(&str, &str); 14] = [
    ("std", "a no_std crate reaches std through this name only"),
    ("env", "reads the environment of the machine that compiles"),
    (
        "option_env",
        "reads the environment of the machine that compiles",
    ),
    ("include", "compiles a file that the scan does not read"),
    ("include_str", "reads a file of the machine that compiles"),
    ("include_bytes", "reads a file of the machine that compiles"),
    (
        "path",
        "`#[path]` compiles a file that the scan does not read",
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
    (
        "debugger_visualizer",
        "reads a file of the machine that compiles into the library",
    ),
    (
        "arch",
        "intrinsics of the processor, some of them without `unsafe`",
    ),
];

/// The attributes that the core may carry: the ordinary ones, `no_std` for `lib.rs`, and those
/// of its tests. Any other attribute fails, even inside a `cfg_attr`.
pub const ATTRIBUTES: [&str; 20] = [
    "allow",
    "cfg",
    "cfg_attr",
    "cold",
    "deny",
    "derive",
    "doc",
    "expect",
    "forbid",
    "ignore",
    "inline",
    "macro_export",
    "must_use",
    "no_std",
    "non_exhaustive",
    "repr",
    "should_panic",
    "test",
    "track_caller",
    "warn",
];

/// The tools whose attributes the core may carry (`#[rustfmt::skip]`, `#[mutants::skip]`).
pub const TOOLS: [&str; 3] = ["clippy", "mutants", "rustfmt"];

/// What rustc reads at the start of `source` otherwise than `proc-macro2`, if anything: a
/// shebang line, which rustc drops unread, or a frontmatter (`---`), which it reads apart. A
/// frontmatter is unstable in Rust 1.100, and refused here already.
fn hidden_start(source: &str) -> Option<String> {
    let start = source
        .strip_prefix('\u{feff}')
        .unwrap_or(source)
        .trim_start();
    if start.starts_with("#!") && !start.starts_with("#![") {
        Some("`#!`: a shebang line, which rustc drops unread".to_owned())
    } else if start.starts_with("---") {
        Some("`---`: a frontmatter, which rustc reads apart".to_owned())
    } else {
        None
    }
}

/// Checks the name of every attribute in `stream`, at any depth: `#[…]` and `#![…]`.
fn attributes(stream: TokenStream, found: &mut Vec<String>) {
    let trees: Vec<TokenTree> = stream.into_iter().collect();
    let punct = |at: Option<usize>, char: char| {
        at.and_then(|at| trees.get(at))
            .is_some_and(|tree| matches!(tree, TokenTree::Punct(punct) if punct.as_char() == char))
    };
    for (index, tree) in trees.iter().enumerate() {
        let TokenTree::Group(group) = tree else {
            continue;
        };
        let before = index.checked_sub(1);
        let inner = punct(before, '!') && punct(index.checked_sub(2), '#');
        if group.delimiter() == Delimiter::Bracket && (punct(before, '#') || inner) {
            attribute(group.stream(), found);
        }
        attributes(group.stream(), found);
    }
}

/// Checks one attribute: the tokens inside `#[…]`, or one attribute of a `cfg_attr`.
fn attribute(stream: TokenStream, found: &mut Vec<String>) {
    let trees: Vec<TokenTree> = stream.into_iter().collect();
    let name = match trees.first() {
        Some(TokenTree::Ident(ident)) => ident.to_string(),
        Some(TokenTree::Punct(punct)) if punct.as_char() == '$' => {
            found.push("`#[$`: an attribute that a macro names".to_owned());
            return;
        }
        _ => {
            found.push("`#[]`: an attribute without a name".to_owned());
            return;
        }
    };
    if matches!(trees.get(1), Some(TokenTree::Punct(punct)) if punct.as_char() == ':') {
        if !TOOLS.contains(&name.as_str()) {
            found.push(format!("`#[{name}::`: not a tool of the core"));
        }
    } else if !ATTRIBUTES.contains(&name.as_str()) {
        found.push(format!("`#[{name}]`: not an ordinary attribute"));
    } else if name == "cfg_attr"
        && let Some(TokenTree::Group(group)) = trees.get(1)
    {
        // `cfg_attr(predicate, attribute, …)`: each attribute after the predicate.
        let mut parts: Vec<Vec<TokenTree>> = vec![Vec::new()];
        for tree in group.stream() {
            if matches!(&tree, TokenTree::Punct(punct) if punct.as_char() == ',') {
                parts.push(Vec::new());
            } else if let Some(part) = parts.last_mut() {
                part.push(tree);
            }
        }
        for part in parts.into_iter().skip(1).filter(|part| !part.is_empty()) {
            attribute(part.into_iter().collect(), found);
        }
    }
}

/// The tokens of `stream`, as text, with the delimiters of each group around its tokens.
pub fn words(stream: TokenStream, out: &mut Vec<String>) {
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
#[must_use]
pub fn violations(source: &str) -> Vec<String> {
    if let Some(start) = hidden_start(source) {
        return vec![start];
    }
    let stream = match TokenStream::from_str(source) {
        Ok(stream) => stream,
        Err(error) => return vec![format!("does not lex: {error}")],
    };
    let mut found = Vec::new();
    attributes(stream.clone(), &mut found);
    let mut all = Vec::new();
    words(stream, &mut all);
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
#[must_use]
pub fn is_no_std_outside_tests(source: &str) -> bool {
    if hidden_start(source).is_some() {
        return false;
    }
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
///
/// # Errors
///
/// The first link, other file or unreadable entry, named.
pub fn rust_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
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

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::str::FromStr;

    use proc_macro2::TokenStream;

    use super::{is_no_std_outside_tests, rust_files, violations, words};

    /// What each violation of `source` names, before its reason.
    fn heads(source: &str) -> Vec<String> {
        violations(source)
            .iter()
            .map(|violation| violation.split(": ").next().unwrap_or_default().to_owned())
            .collect()
    }

    #[test]
    fn each_banned_identifier_is_refused_anywhere() {
        assert_eq!(heads("m!(std);"), ["`std`"]);
        assert_eq!(heads("m!(env);"), ["`env`"]);
        assert_eq!(heads("m!(option_env);"), ["`option_env`"]);
        assert_eq!(heads("m!(include);"), ["`include`"]);
        assert_eq!(heads("m!(include_str);"), ["`include_str`"]);
        assert_eq!(heads("m!(include_bytes);"), ["`include_bytes`"]);
        assert_eq!(heads("m!(path);"), ["`path`"]);
        assert_eq!(heads("m!(unsafe);"), ["`unsafe`"]);
        assert_eq!(heads("m!(global_asm);"), ["`global_asm`"]);
        assert_eq!(heads("m!(no_mangle);"), ["`no_mangle`"]);
        assert_eq!(heads("m!(export_name);"), ["`export_name`"]);
        assert_eq!(heads("m!(link_section);"), ["`link_section`"]);
        assert_eq!(heads("m!(debugger_visualizer);"), ["`debugger_visualizer`"]);
        assert_eq!(heads("m!(arch);"), ["`arch`"]);
        assert_eq!(heads("m!(r#std);"), ["`r#std`"]);
        assert_eq!(heads("m!(r#unsafe);"), ["`r#unsafe`"]);
    }

    #[test]
    fn each_way_out_is_refused_wherever_it_hides() {
        let cases: [(&str, &[&str]); 22] = [
            ("extern crate std;", &["`extern`", "`std`"]),
            (
                "#[cfg(target_feature = \"crt-static\")]\nextern crate std;",
                &["`extern`", "`std`"],
            ),
            (
                "#[cfg(panic = \"unwind\")]\npub use ::std::fs::read;",
                &["`std`"],
            ),
            (
                "macro_rules! m {\n    () => { extern crate std; };\n}",
                &["`extern`", "`std`"],
            ),
            (
                "macro_rules! m {\n    ($c:ident) => { extern crate $c; };\n}\nm!(std);",
                &["`extern`", "`std`"],
            ),
            (
                "#[cfg(not(debug_assertions))]\nconst H: _ = option_env!(\"H\");",
                &["`option_env`"],
            ),
            ("use core::option_env as read;", &["`option_env`"]),
            (
                "macro_rules! c {\n    ($m:ident) => { $m!(\"H\") };\n}\nc!(option_env);",
                &["`option_env`"],
            ),
            ("#[doc = env!(\"HOME\")]\npub fn f() {}", &["`env`"]),
            (
                "pub const N: u8 = include!(\"../../x.rs\");",
                &["`include`"],
            ),
            (
                "#[doc = include_str!(\"../README.md\")]\npub fn f() {}",
                &["`include_str`"],
            ),
            (
                "pub const B: &[u8] = include_bytes!(\"/etc/passwd\");",
                &["`include_bytes`"],
            ),
            (
                "unsafe extern \"C\" {\n    fn abs(x: i32) -> i32;\n}",
                &["`unsafe`", "`extern`"],
            ),
            (
                "core::arch::global_asm!(\"nop\");",
                &["`arch`", "`global_asm`"],
            ),
            (
                "pub fn id() -> u32 {\n    core::arch::x86_64::__cpuid(0).eax\n}",
                &["`arch`"],
            ),
            ("extern \"C\" fn f() {}", &["`extern`"]),
            ("extern crate core;", &["`extern`"]),
            ("extern crate alloc as a;", &["`extern`"]),
            ("extern crate alloc", &["`extern`"]),
            (
                "macro_rules! m {\n    () => { extern { crate alloc; } };\n}",
                &["`extern`"],
            ),
            ("r#extern crate alloc;", &["`r#extern`"]),
            (
                "macro_rules! m {\n    () => { ${concat(option, _env)}!(\"H\") };\n}",
                &["`${`"],
            ),
        ];
        for (source, expected) in cases {
            assert_eq!(heads(source), expected, "{source}");
        }
        assert_eq!(heads("pub fn f() {"), ["does not lex"]);
    }

    #[test]
    fn each_attribute_but_the_ordinary_ones_is_refused() {
        let cases: [(&str, &[&str]); 13] = [
            (
                "#[path = \"../../pipeline/src/x.rs\"]\nmod x;",
                &["`#[path]`", "`path`"],
            ),
            ("mod m {\n    #![path = \"x\"]\n}", &["`#[path]`", "`path`"]),
            (
                "#[cfg_attr(target_os = \"android\", path = \"x.rs\")]\nmod x;",
                &["`#[path]`", "`path`"],
            ),
            (
                "macro_rules! m {\n    ($a:ident) => { #[$a = \"x\"] mod x; };\n}\nm!(path);",
                &["`#[$`", "`path`"],
            ),
            (
                "macro_rules! m {\n    ($(#[$a:meta])*) => {};\n}",
                &["`#[$`"],
            ),
            (
                "#![debugger_visualizer(gdb_script_file = \"../x.py\")]",
                &["`#[debugger_visualizer]`", "`debugger_visualizer`"],
            ),
            ("#[link(name = \"c\")]\nfn f() {}", &["`#[link]`"]),
            (
                "#[cfg_attr(test, inline, used)]\nstatic S: u8 = 0;",
                &["`#[used]`"],
            ),
            ("#[serde::skip]\nfn f() {}", &["`#[serde::`"]),
            ("#[]\nfn f() {}", &["`#[]`"]),
            ("#[::core::prelude::v1::test]\nfn f() {}", &["`#[]`"]),
            (
                "#[unsafe(no_mangle)]\npub fn f() {}",
                &["`#[unsafe]`", "`unsafe`", "`no_mangle`"],
            ),
            (
                "#[cfg_attr(any(), export_name = \"getenv\")]\nfn f() {}",
                &["`#[export_name]`", "`export_name`"],
            ),
        ];
        for (source, expected) in cases {
            assert_eq!(heads(source), expected, "{source}");
        }
    }

    /// The reviewer's source: rustc drops the shebang line, `proc-macro2` reads its `"` as the
    /// start of a string that hides the code after it.
    const SHEBANG: &str = "#!/ #![cfg_attr(not(test), no_std)] \"\nextern crate std;\n// \"\n";

    #[test]
    fn a_start_that_rustc_reads_otherwise_is_refused() {
        assert_eq!(heads(SHEBANG), ["`#!`"]);
        assert_eq!(
            heads("\u{feff}#!/usr/bin/env run\nextern crate std;\n"),
            ["`#!`"]
        );
        assert_eq!(heads("---\n[package]\n---\nextern crate std;\n"), ["`---`"]);
        assert_eq!(heads("\n  ---cargo\n---\n"), ["`---`"]);
        assert!(!is_no_std_outside_tests(SHEBANG));
        assert!(!is_no_std_outside_tests(
            "---\n---\n#![cfg_attr(not(test), no_std)]\n"
        ));
        assert_eq!(
            heads("#![cfg_attr(not(test), no_std)]\n"),
            Vec::<String>::new()
        );
        assert_eq!(heads("\u{feff}//! Doc.\n"), Vec::<String>::new());
        assert_eq!(
            heads("// --- a rule\n#![doc = \"#!\"]\n"),
            Vec::<String>::new()
        );
    }

    /// Ordinary code of a `no_std` crate, which says `std`, `env!` and the others in its comments
    /// and its literals only, and carries the ordinary attributes.
    const ORDINARY: &str = r##"//! Lifts, without `std`, `env!`, `#[path]` or `unsafe`.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
extern crate alloc;

use alloc::{string::String, vec::Vec};
use core::fmt;

/// A lift: `include_bytes!` and `extern crate std;` in a doc comment are text.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
#[repr(C)]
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
#[inline]
#[cfg_attr(all(test, any()), inline, cold, track_caller,)]
#[cfg_attr(test, mutants::skip)]
#[allow(clippy::needless_pass_by_value)]
#[warn(missing_docs)]
#[deny(unused)]
#[expect(dead_code)]
#[rustfmt::skip]
#[clippy::msrv = "1.100"]
pub fn describe(lift: &Lift<'_>) -> String {
    let text = "std env! include! #[path = \"x\"] unsafe extern";
    let raw = r#"extern crate std;"#;
    let (byte, letter) = (b'e', 'u');
    let one = twice!(1);
    let all = alloc::vec![one, 2];
    alloc::format!("{text} {raw} {byte} {letter} {all:?} {}", lift.environment)
}

#[macro_export]
macro_rules! twice {
    ($x:expr) => { $x * 2 };
    ($($x:expr),*) => { 0 $(+ $x * 2)* };
}

impl fmt::Display for Lift<'_> {
    #[cold]
    #[track_caller]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.environment)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[should_panic]
    #[ignore]
    fn describes() {
        assert_eq!(alloc::format!("{}", 1), "2");
    }
}
"##;

    #[test]
    fn ordinary_code_passes() {
        assert_eq!(violations(ORDINARY), Vec::<String>::new());
        assert_eq!(violations("extern crate alloc;"), Vec::<String>::new());
    }

    #[test]
    fn words_keeps_the_groups_apart() {
        let mut found = Vec::new();
        let source = "extern { crate alloc; } (a) [b] r#std 'a' \"s\"";
        words(
            TokenStream::from_str(source).unwrap_or_default(),
            &mut found,
        );
        assert_eq!(
            found,
            [
                "extern", "{", "crate", "alloc", ";", "}", "(", "a", ")", "[", "b", "]", "r#std",
                "'a'", "\"s\""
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
            "#!(cfg_attr(not(test), no_std))",
            "!#[cfg_attr(not(test), no_std)]",
            "mod m {\n    #![cfg_attr(not(test), no_std)]\n}",
            "// #![cfg_attr(not(test), no_std)]",
            "#![cfg_attr(not(test), no_std)",
            "",
        ] {
            assert!(!is_no_std_outside_tests(source), "{source}");
        }
    }

    /// A fresh directory for one test.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("xtask-purity-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn rust_files_refuses_a_link_or_a_file_of_another_kind() -> Result<(), std::io::Error> {
        let dir = scratch("files");
        let src = dir.join("src");
        std::fs::create_dir_all(src.join("a"))?;
        std::fs::write(src.join("lib.rs"), "")?;
        std::fs::write(src.join("a/b.rs"), "")?;
        assert_eq!(
            rust_files(&src),
            Ok(vec![src.join("a/b.rs"), src.join("lib.rs")])
        );
        let data = src.join("a/data.json");
        std::fs::write(&data, "{}")?;
        assert_eq!(
            rust_files(&src),
            Err(format!("{} is not a .rs file", data.display()))
        );
        std::fs::remove_file(&data)?;
        let absent = dir.join("absent");
        let error = rust_files(&absent).err().unwrap_or_default();
        assert!(
            error.starts_with(&format!("{}: ", absent.display())),
            "{error}"
        );
        #[cfg(unix)]
        {
            let link = src.join("a/link.rs");
            std::os::unix::fs::symlink(src.join("lib.rs"), &link)?;
            assert_eq!(
                rust_files(&src),
                Err(format!("{} is a symbolic link", link.display()))
            );
            std::fs::remove_file(&link)?;
            let elsewhere = dir.join("elsewhere");
            std::fs::create_dir_all(&elsewhere)?;
            std::os::unix::fs::symlink(&elsewhere, src.join("c"))?;
            let message = format!("{} is a symbolic link", src.join("c").display());
            assert_eq!(rust_files(&src), Err(message.clone()));
            assert_eq!(rust_files(&src.join("c")), Err(message));
        }
        std::fs::remove_dir_all(&dir)
    }
}
