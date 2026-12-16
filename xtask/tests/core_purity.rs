//! The core builds without `std` and reads nothing at compile time, in every build that ships it
//! (docs/decisions/0007-coeur-no-std.md). `cargo xtask no-std` builds the core alone; these tests
//! read what cargo resolves around it, with `cargo metadata` and `cargo tree`, and what clippy
//! refuses in it.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use std::process::Command;

use xtask::no_std::TARGETS;
use xtask::verify::root;
use yaml_rust2::{Yaml, YamlLoader};

const CORE: &str = "schuss-core";

/// The packages of the core's build that may run code at compile time (a build script or a
/// proc-macro), each with its reason. None today.
const COMPILE_TIME_CODE: [(&str, &str); 0] = [];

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
fn nothing_in_the_build_of_the_core_runs_at_compile_time() {
    for target in TARGETS {
        let metadata = metadata(&["--filter-platform", target]);
        let packages = metadata["packages"].as_vec().unwrap();
        let nodes = metadata["resolve"]["nodes"].as_vec().unwrap();
        // The core and its normal dependencies, through the whole graph.
        let mut todo = vec![core(&metadata)["id"].as_str().unwrap()];
        let mut seen = Vec::new();
        while let Some(id) = todo.pop() {
            if seen.contains(&id) {
                continue;
            }
            seen.push(id);
            let package = packages
                .iter()
                .find(|package| package["id"].as_str() == Some(id))
                .unwrap();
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
                "{target}: {name} runs code at compile time: {kinds:?}"
            );
            let node = nodes
                .iter()
                .find(|node| node["id"].as_str() == Some(id))
                .unwrap();
            for dep in node["deps"].as_vec().unwrap() {
                let kinds = dep["dep_kinds"].as_vec().unwrap();
                if kinds.iter().any(|kind| kind["kind"].is_null()) {
                    todo.push(dep["pkg"].as_str().unwrap());
                }
            }
        }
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

/// A crate that reads at compile time in each way clippy sees. It cannot see `include!`:
/// `cargo xtask no-std` refuses what the compiler reads besides the sources of the core.
const PROBE: &str = r#"//! Reads at compile time.
#![no_std]
/// `env!`.
pub const ENV: &str = env!("CARGO_PKG_NAME");
/// `option_env!`.
pub const OPTION_ENV: Option<&str> = option_env!("PATH");
/// `include_str!`.
pub const INCLUDE_STR: &str = include_str!("one.in");
/// `include_bytes!`.
pub const INCLUDE_BYTES: &[u8] = include_bytes!("one.in");
"#;

#[test]
fn clippy_refuses_every_compile_time_read_in_the_core() {
    let probe = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("core-clippy-probe");
    std::fs::create_dir_all(probe.join("src")).unwrap();
    std::fs::write(
        probe.join("Cargo.toml"),
        "[package]\nname = \"probe\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[workspace]\n",
    )
    .unwrap();
    std::fs::write(probe.join("src/one.in"), "1\n").unwrap();
    // Written at each run, so that cargo checks it again with the clippy.toml of today.
    std::fs::write(probe.join("src/lib.rs"), PROBE).unwrap();
    let output = Command::new("cargo")
        .current_dir(&probe)
        .env("CLIPPY_CONF_DIR", root().join("core"))
        .args(["clippy", "--quiet"])
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    for name in ["env", "option_env", "include_str", "include_bytes"] {
        assert!(
            stderr.contains(&format!("disallowed macro `core::{name}`")),
            "clippy lets the core use {name}!: {stderr}"
        );
    }
}
