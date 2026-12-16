//! The API of contracts/schuss.udl as Swift and Kotlin call it, before the core reads bundles:
//! the version of the core, and `open_bundle`, which refuses every bundle.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use schuss_ffi::BundleError;

/// The `version` of `[workspace.package]` in the root `Cargo.toml`. Cargo runs the tests of the
/// lane in `ffi/`.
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
    assert_eq!(schuss_ffi::core_version(), workspace_version());
}

/// What `open_bundle` says of every bundle until the core reads them.
fn not_yet() -> BundleError {
    BundleError::Malformed {
        reason: "the core cannot read bundles yet".to_owned(),
    }
}

#[test]
fn open_bundle_refuses_the_reference_resort_until_the_core_reads_bundles() {
    let bundle = std::fs::read("../fixtures/pralouvet-1850/bundle.json").unwrap();
    assert_eq!(schuss_ffi::open_bundle(bundle).err(), Some(not_yet()));
}

#[test]
fn open_bundle_refuses_no_bytes_at_all_as_malformed() {
    assert_eq!(schuss_ffi::open_bundle(Vec::new()).err(), Some(not_yet()));
}

#[test]
fn open_bundle_refuses_a_newer_format_as_malformed_too() {
    // Not UnsupportedVersion: the core does not read the version yet either.
    let bundle = br#"{"format": "schuss.bundle", "format_version": 2}"#.to_vec();
    assert_eq!(schuss_ffi::open_bundle(bundle).err(), Some(not_yet()));
}

#[test]
fn each_error_says_what_it_is_for_the_logs() {
    let cases = [
        (
            BundleError::Malformed {
                reason: "not JSON".to_owned(),
            },
            "malformed bundle: not JSON",
        ),
        (
            BundleError::UnsupportedVersion { found: u32::MAX },
            "unsupported bundle format version 4294967295",
        ),
        (
            BundleError::Inconsistent {
                reason: "a lift without its node".to_owned(),
            },
            "inconsistent bundle: a lift without its node",
        ),
    ];
    for (error, text) in cases {
        assert_eq!(error.to_string(), text);
    }
}
