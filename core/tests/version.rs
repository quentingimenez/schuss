//! The core reports the version of the workspace: the one the apps show and releases carry.

/// The `version` of `[workspace.package]` in the root `Cargo.toml`.
fn workspace_version() -> Option<&'static str> {
    include_str!("../../Cargo.toml")
        .split("\n[")
        .find(|table| table.starts_with("workspace.package]"))?
        .lines()
        .find_map(|line| line.strip_prefix("version = \""))?
        .strip_suffix('"')
}

#[test]
fn the_core_reports_the_version_of_the_workspace() {
    let workspace =
        workspace_version().expect("[workspace.package] of the root Cargo.toml has a version");
    assert_eq!(schuss_core::core_version(), workspace);
}
