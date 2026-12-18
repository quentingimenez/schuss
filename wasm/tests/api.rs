//! The API of contracts/schuss.udl as the web calls it, from Rust on the host: the version of the
//! core, and what each variant of `BundleError` gives to JavaScript. `node.rs` reads the same
//! through JavaScript. `summary.rs`, `connectivity.rs` and `errors.rs` read bundles, as
//! `glue.mjs` does through JavaScript.

#![cfg(not(target_arch = "wasm32"))]
#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use schuss_wasm::{BundleError, BundleErrorVariant};

/// The `version` of `[workspace.package]` in the root `Cargo.toml`. Cargo runs the tests of the
/// lane in `wasm/`.
fn workspace_version() -> String {
    let manifest = std::fs::read_to_string("../Cargo.toml").unwrap();
    let table = manifest
        .split("\n[")
        .find(|table| table.starts_with("workspace.package]"))
        .unwrap();
    let version = table
        .lines()
        .find_map(|line| line.strip_prefix("version = \""))
        .unwrap();
    version.strip_suffix('"').unwrap().to_owned()
}

#[test]
fn core_version_is_the_version_of_the_workspace() {
    assert_eq!(schuss_wasm::core_version(), workspace_version());
}

/// The variant and the fields of an error, as its getters give them to JavaScript.
fn seen(error: &BundleError) -> (BundleErrorVariant, Option<String>, Option<u32>) {
    (error.variant(), error.reason(), error.found())
}

#[test]
fn malformed_gives_its_reason_and_no_version() {
    let error = BundleError::malformed("not JSON".to_owned());
    let reason = Some("not JSON".to_owned());
    assert_eq!(seen(&error), (BundleErrorVariant::Malformed, reason, None));
}

#[test]
fn unsupported_version_gives_the_version_found_and_no_reason() {
    for found in [0, 2, u32::MAX] {
        let error = BundleError::unsupported_version(found);
        let expected = (BundleErrorVariant::UnsupportedVersion, None, Some(found));
        assert_eq!(seen(&error), expected);
    }
}

#[test]
fn inconsistent_gives_its_reason_and_no_version() {
    let error = BundleError::inconsistent("a lift without its node".to_owned());
    let reason = Some("a lift without its node".to_owned());
    assert_eq!(
        seen(&error),
        (BundleErrorVariant::Inconsistent, reason, None)
    );
}
