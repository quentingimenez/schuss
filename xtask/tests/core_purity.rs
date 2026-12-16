//! The purity of the core (docs/decisions/0007-coeur-no-std.md).
//! - Its own code: every token of `core/src`, whatever the `cfg`, holds none of the ways out of
//!   a `no_std` crate (`xtask::purity`), and no flag of the build gives it a `cfg`.
//! - Its dependencies: approved one by one, from crates.io, without features of their own,
//!   build scripts or proc-macros. `cargo xtask no-std` builds them without `std`.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

use xtask::no_std::TARGETS;
use xtask::purity::{is_no_std_outside_tests, rust_files, violations};
use xtask::verify::root;
use yaml_rust2::{Yaml, YamlLoader};

const CORE: &str = "schuss-core";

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
fn the_core_is_in_the_edition_that_the_scan_lexes() {
    // `proc-macro2` lexes like rustc 2024: in edition 2018, `cr"\"` is three tokens, not one.
    let metadata = metadata(&["--no-deps"]);
    assert_eq!(core(&metadata)["edition"].as_str(), Some("2024"));
}

/// Adds to `found` every `.cargo/config` and `.cargo/config.toml` under `dir`, but in `.git`,
/// `target` and `node_modules`. Cargo reads the configuration of each directory from where it
/// runs up to the root: one in `pipeline/` gives its flags to the core built from there.
fn cargo_configs(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        if entry.file_type().unwrap().is_dir() {
            if !matches!(name.to_str(), Some(".git" | "target" | "node_modules")) {
                cargo_configs(&entry.path(), found);
            }
        } else if dir.ends_with(".cargo") && matches!(name.to_str(), Some("config" | "config.toml"))
        {
            found.push(entry.path());
        }
    }
}

#[test]
fn no_flag_gives_the_core_a_cfg() {
    // `cargo xtask no-std` replaces the flags of the build: it would not see them. So no cargo
    // configuration, wherever it is in the repository, nor any workflow gives any.
    let root = root();
    let mut files = Vec::new();
    cargo_configs(root, &mut files);
    assert!(
        files.contains(&root.join(".cargo/config.toml")),
        "{files:?}"
    );
    for workflow in std::fs::read_dir(root.join(".github/workflows")).unwrap() {
        files.push(workflow.unwrap().path());
    }
    assert!(files.iter().any(|file| file.ends_with("rust.yml")));
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap().to_lowercase();
        for flag in ["rustflags", "rustdocflags", "--cfg", "linker"] {
            assert!(!text.contains(flag), "{} sets {flag}", file.display());
        }
    }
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
