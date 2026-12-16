//! The core is pure: `core/clippy.toml` refuses the ways out of it, and the crate forbids
//! allowing them.

/// The settings of a clippy.toml, without comments and blank lines.
fn settings(toml: &str) -> impl Iterator<Item = &str> {
    toml.lines()
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
}

#[test]
fn clippy_keeps_the_root_settings_for_the_core() {
    // Clippy reads core/clippy.toml instead of the root one, never both.
    let core: Vec<&str> = settings(include_str!("../clippy.toml")).collect();
    for setting in settings(include_str!("../../clippy.toml")) {
        assert!(
            core.contains(&setting),
            "core/clippy.toml lacks the root setting `{setting}`"
        );
    }
}

#[test]
fn the_core_cannot_allow_what_clippy_refuses() {
    let lib = include_str!("../src/lib.rs");
    let forbidden = lib
        .split_once("#![forbid(")
        .and_then(|(_, rest)| rest.split_once(")]"))
        .map(|(lints, _)| lints)
        .expect("core/src/lib.rs has a #![forbid(...)] attribute");
    for lint in [
        "clippy::disallowed_methods",
        "clippy::disallowed_types",
        "clippy::print_stdout",
        "clippy::print_stderr",
    ] {
        assert!(
            forbidden.split(',').any(|item| item.trim() == lint),
            "core/src/lib.rs must forbid {lint}"
        );
    }
}
