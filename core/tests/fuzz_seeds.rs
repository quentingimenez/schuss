//! The seeds of the fuzz targets (`core/fuzz/seeds/<target>/`), replayed on the stable toolchain
//! as their target reads them: a seed that makes a target fail fails here, without the nightly.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test fails on what it cannot read"
)]

use std::fs;

/// What the target `open_bundle` checks: `core/fuzz/fuzz_targets/open_bundle.rs`.
fn open_bundle(data: &[u8]) {
    if let Ok(resort) = schuss_core::open_bundle(data) {
        let bbox = resort.summary().bbox;
        assert!(bbox.west <= bbox.east && bbox.south <= bbox.north);
    }
}

#[test]
fn every_seed_of_every_fuzz_target_passes_its_target() {
    let mut targets = Vec::new();
    for dir in fs::read_dir("fuzz/seeds").unwrap() {
        let dir = dir.unwrap();
        let target = dir.file_name().into_string().unwrap();
        let replay = match target.as_str() {
            "open_bundle" => open_bundle,
            _ => panic!("no replay for the seeds of {target}"),
        };
        let mut seeds = 0;
        for seed in fs::read_dir(dir.path()).unwrap() {
            replay(&fs::read(seed.unwrap().path()).unwrap());
            seeds += 1;
        }
        assert!(seeds > 0, "no seeds in fuzz/seeds/{target}/");
        targets.push(target);
    }
    assert_eq!(targets, ["open_bundle"]);
}
