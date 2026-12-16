//! The core reports the version of the workspace: the one the apps show and releases carry.

/// The `version` of `[workspace.package]` in the root `Cargo.toml`. Cargo runs the tests of the
/// core in `core/`.
fn workspace_version() -> Option<String> {
    let manifest = std::fs::read_to_string("../Cargo.toml").ok()?;
    let table = manifest
        .split("\n[")
        .find(|table| table.starts_with("workspace.package]"))?;
    let version = table
        .lines()
        .find_map(|line| line.strip_prefix("version = \""))?;
    Some(version.strip_suffix('"')?.to_owned())
}

#[test]
fn the_core_reports_the_version_of_the_workspace() {
    let workspace =
        workspace_version().expect("[workspace.package] of the root Cargo.toml has a version");
    assert_eq!(schuss_core::core_version(), workspace);
}
