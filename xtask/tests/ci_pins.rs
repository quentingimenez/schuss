//! The CI and the Coder workspace pin the same tool versions: `cargo xtask verify` in Coder only
//! replays the CI if its tools are the ones the CI installs.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use std::path::Path;

const DOCKERFILE: &str = include_str!("../../.devcontainer/Dockerfile");
const TOOLCHAIN: &str = include_str!("../../rust-toolchain.toml");
const CARGO_TOML: &str = include_str!("../../Cargo.toml");
const RUST_YML: &str = include_str!("../../.github/workflows/rust.yml");
const REPO_YML: &str = include_str!("../../.github/workflows/repo.yml");
const CI_GATE_YML: &str = include_str!("../../.github/workflows/ci-gate.yml");
const GATE_MUTATION_YML: &str = include_str!("../../.github/workflows/gate-mutation.yml");

/// The text after `prefix`, up to the first character that cannot be part of a version or a
/// checksum. Panics when `prefix` is absent: a pin that disappears is a failure.
fn after<'a>(text: &'a str, prefix: &str) -> &'a str {
    let start = text
        .find(prefix)
        .unwrap_or_else(|| panic!("`{prefix}` not found"))
        + prefix.len();
    let rest = &text[start..];
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-'))
        .unwrap_or(rest.len());
    rest[..end].trim_end_matches(['-', '.'])
}

/// Every version that follows `prefix` in `text`.
fn all_after<'a>(text: &'a str, prefix: &str) -> Vec<&'a str> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(index) = rest.find(prefix) {
        rest = &rest[index..];
        found.push(after(rest, prefix));
        rest = &rest[prefix.len()..];
    }
    found
}

#[test]
fn rust_is_the_toolchain_version_everywhere() {
    let channel = after(TOOLCHAIN, "channel = \"");
    assert_eq!(channel, "1.100.1");
    assert_eq!(
        after(DOCKERFILE, "FROM rust:"),
        format!("{channel}-bookworm")
    );
}

#[test]
fn cargo_tools_have_the_same_versions_in_ci_and_in_the_workspace() {
    for tool in [
        "cargo-nextest",
        "cargo-deny",
        "cargo-audit",
        "cargo-mutants",
    ] {
        let pinned = format!("{tool}@");
        let image = after(DOCKERFILE, &pinned);
        for (name, text) in [("Dockerfile", DOCKERFILE), ("rust.yml", RUST_YML)] {
            // Every mention of the tool carries a version, and the same one.
            assert_eq!(
                text.matches(tool).count(),
                text.matches(&pinned).count(),
                "{name}: {tool} without a version"
            );
            let pins = all_after(text, &pinned);
            assert!(!pins.is_empty(), "{name} does not install {tool}");
            for pin in pins {
                assert_eq!(pin, image, "{name}: {tool}");
            }
        }
    }
}

#[test]
fn node_has_the_same_version_in_every_workflow_and_in_the_workspace() {
    let image = after(DOCKERFILE, "FROM node:");
    let version = image.strip_suffix("-bookworm-slim").unwrap();
    for (name, workflow) in [
        ("repo.yml", REPO_YML),
        ("ci-gate.yml", CI_GATE_YML),
        ("gate-mutation.yml", GATE_MUTATION_YML),
    ] {
        let pins = all_after(workflow, "node-version: ");
        assert!(!pins.is_empty(), "{name} sets no node-version");
        for pin in pins {
            assert_eq!(pin, version, "{name}");
        }
    }
}

#[test]
fn actionlint_and_shellcheck_have_the_same_versions_and_checksums() {
    for name in [
        "ACTIONLINT_VERSION",
        "ACTIONLINT_SHA256",
        "SHELLCHECK_VERSION",
        "SHELLCHECK_SHA256",
    ] {
        let image = after(DOCKERFILE, &format!("ARG {name}="));
        assert_eq!(after(REPO_YML, &format!("{name}: \"")), image, "{name}");
    }
}

/// The targets that `rust-toolchain.toml` installs with the toolchain.
fn toolchain_targets() -> Vec<&'static str> {
    let list = TOOLCHAIN
        .lines()
        .find_map(|line| line.strip_prefix("targets = ["))
        .unwrap_or_else(|| panic!("rust-toolchain.toml installs no target"));
    list.trim_end_matches(']')
        .split(',')
        .map(|target| target.trim().trim_matches('"'))
        .filter(|target| !target.is_empty())
        .collect()
}

#[test]
fn every_target_a_stage_builds_for_is_installed_in_ci_and_in_the_workspace() {
    let toolchain = toolchain_targets();
    let image: Vec<&str> = DOCKERFILE
        .lines()
        .filter_map(|line| line.trim().strip_prefix("RUN rustup target add "))
        .flat_map(str::split_whitespace)
        .collect();
    assert_eq!(image, toolchain, "Dockerfile and rust-toolchain.toml");
    let built: Vec<&str> = xtask::verify::STAGES
        .iter()
        .flat_map(|stage| stage.command.windows(2))
        .filter(|pair| pair[0] == "--target")
        .map(|pair| pair[1])
        .collect();
    assert!(!built.is_empty(), "no stage builds for another target");
    for target in built {
        assert!(toolchain.contains(&target), "{target} is not installed");
    }
}

/// The members of the workspace, from the root `Cargo.toml`.
fn members() -> Vec<&'static str> {
    let list = CARGO_TOML
        .lines()
        .find_map(|line| line.strip_prefix("members = ["))
        .unwrap();
    let members: Vec<&str> = list
        .trim_end_matches(']')
        .split(',')
        .map(|member| member.trim().trim_matches('"'))
        .collect();
    assert!(
        members.iter().all(|member| !member.contains('*')),
        "{members:?}"
    );
    members
}

/// Adds every file under `dir` to `found`, from `root`, except the build outputs (`target/`).
fn walk(root: &Path, dir: &Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if !path.is_dir() {
            let relative = path.strip_prefix(root).unwrap().to_str().unwrap();
            found.push(relative.replace('\\', "/"));
        } else if path.file_name().unwrap() != "target" {
            walk(root, &path, found);
        }
    }
}

/// Every file of a workspace member, and every file that one embeds with `include_str!` or
/// `include_bytes!`, from the root of the repository.
fn embedded_files() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = Vec::new();
    for member in members() {
        walk(root, &root.join(member), &mut files);
    }
    let mut found = files.clone();
    let rust = |file: &&String| Path::new(file).extension().is_some_and(|ext| ext == "rs");
    for file in files.iter().filter(rust) {
        let text = std::fs::read_to_string(root.join(file)).unwrap();
        let dir = file.rsplit_once('/').map_or("", |(dir, _)| dir);
        for embed in ["include_str!(\"", "include_bytes!(\""] {
            for rest in text.split(embed).skip(1) {
                let relative = rest.split('"').next().unwrap();
                found.push(normalize(&format!("{dir}/{relative}")));
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

/// `a/b/../c` → `a/c`.
fn normalize(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        if part == ".." {
            parts.pop();
        } else {
            parts.push(part);
        }
    }
    parts.join("/")
}

#[test]
fn the_rust_ci_runs_when_a_file_the_workspace_reads_changes() {
    let patterns = xtask::workflow::read(RUST_YML).unwrap().paths;
    // GitHub reads the patterns in order and a later `!pattern` wins: refuse any.
    assert!(
        patterns.iter().all(|pattern| !pattern.starts_with('!')),
        "{patterns:?}"
    );
    let mut read = embedded_files();
    assert!(
        read.contains(&".devcontainer/Dockerfile".to_owned()),
        "{read:?}"
    );
    // The verify tests also list the workflows directory.
    read.push(".github/workflows/a-new-workflow.yml".to_owned());
    for file in read {
        assert!(
            patterns
                .iter()
                .any(|pattern| xtask::workflow::path_matches(pattern, &file)),
            "rust.yml does not run when {file} changes: {patterns:?}"
        );
    }
}

#[test]
fn normalize_resolves_parent_directories() {
    assert_eq!(normalize("xtask/tests/../../a/b"), "a/b");
    assert_eq!(normalize("xtask/src/x.rs"), "xtask/src/x.rs");
}

/// Whether `image` names an image by the digest of its index.
fn pinned(image: &str) -> bool {
    image.split_once("@sha256:").is_some_and(|(_, digest)| {
        digest.len() == 64 && digest.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
    })
}

/// The images the Dockerfile pulls: every `FROM`, in any case, and every `COPY --from=` that
/// names an image rather than a stage of the build.
fn pulled_images(dockerfile: &str) -> Vec<&str> {
    let mut stages = Vec::new();
    let mut images = Vec::new();
    for line in dockerfile.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words
            .first()
            .map(|word| word.to_ascii_uppercase())
            .as_deref()
        {
            Some("FROM") => {
                images.extend(words.get(1).copied());
                if let [.., keyword, stage] = words.as_slice()
                    && keyword.eq_ignore_ascii_case("as")
                {
                    stages.push(*stage);
                }
            }
            Some("COPY" | "ADD") => {
                for word in &words {
                    if let Some(source) = word.strip_prefix("--from=")
                        && !stages.contains(&source)
                    {
                        images.push(source);
                    }
                }
            }
            _ => {}
        }
    }
    images
}

#[test]
fn the_workspace_images_are_pinned_by_digest() {
    let images = pulled_images(DOCKERFILE);
    assert_eq!(images.len(), 2, "{images:?}");
    for image in images {
        assert!(pinned(image), "{image}");
    }
}

#[test]
fn pulled_images_sees_every_way_to_pull_an_image() {
    let dockerfile = "from a:1 AS base\nCOPY --from=base /x /x\nCOPY --from=b:2 /y /y\n\
                      ADD --from=c:3 /z /z\nFROM d:4\nRUN echo FROM e\n";
    assert_eq!(pulled_images(dockerfile), ["a:1", "b:2", "c:3", "d:4"]);
    let digest = "0123456789abcdef".repeat(4);
    assert!(pinned(&format!("rust:1@sha256:{digest}")));
    assert!(!pinned("rust:1"));
    assert!(!pinned(&format!("rust:1@sha256:{}", &digest[1..])));
    assert!(!pinned(&format!("rust:1@sha256:{}", digest.to_uppercase())));
}

#[test]
fn after_reads_a_version_and_stops_at_its_end() {
    assert_eq!(after("x tool@1.2.3,next", "tool@"), "1.2.3");
    assert_eq!(
        after("FROM rust:1.100.1-bookworm\n", "FROM rust:"),
        "1.100.1-bookworm"
    );
    assert_eq!(after("v: \"abc123\"", "v: \""), "abc123");
    assert_eq!(after("end tool@9.", "tool@"), "9");
    assert_eq!(all_after("a@1 b a@2\na@3", "a@"), ["1", "2", "3"]);
}
