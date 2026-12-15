//! The CI and the Coder workspace pin the same tool versions: `cargo xtask verify` in Coder only
//! replays the CI if its tools are the ones the CI installs.

const DOCKERFILE: &str = include_str!("../../.devcontainer/Dockerfile");
const TOOLCHAIN: &str = include_str!("../../rust-toolchain.toml");
const RUST_YML: &str = include_str!("../../.github/workflows/rust.yml");
const REPO_YML: &str = include_str!("../../.github/workflows/repo.yml");
const CI_GATE_YML: &str = include_str!("../../.github/workflows/ci-gate.yml");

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
    for tool in ["cargo-nextest@", "cargo-deny@", "cargo-audit@"] {
        let image = after(DOCKERFILE, tool);
        assert_eq!(after(RUST_YML, tool), image, "{tool}");
    }
}

#[test]
fn node_has_the_same_version_in_every_workflow_and_in_the_workspace() {
    let image = after(DOCKERFILE, "FROM node:");
    let version = image.strip_suffix("-bookworm-slim").unwrap();
    for (name, workflow) in [("repo.yml", REPO_YML), ("ci-gate.yml", CI_GATE_YML)] {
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
