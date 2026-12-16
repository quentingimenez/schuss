//! The seeds of the fuzz targets of `fuzz/`, replayed on the stable toolchain: each target has
//! seeds, and each seed goes through the call of its target without a panic. A bundle it gives
//! follows the contract.

#![allow(clippy::unwrap_used, reason = "a failed unwrap fails the test")]

mod common;

#[test]
fn the_seeds_of_each_fuzz_target_go_through_the_pipeline() {
    let mut targets = Vec::new();
    for target in std::fs::read_dir("fuzz/seeds").unwrap() {
        let target = target.unwrap().path();
        let seeds: Vec<_> = std::fs::read_dir(&target)
            .unwrap()
            .map(|seed| seed.unwrap().path())
            .collect();
        assert!(!seeds.is_empty(), "no seeds in {}", target.display());
        for seed in seeds {
            let data = std::fs::read(&seed).unwrap();
            // The call of fuzz/fuzz_targets/geojson.rs: the same bytes for the three inputs.
            if let Ok((bytes, _)) = common::make([&data, &data, &data], &common::OPTIONS) {
                assert_eq!(common::check(&bytes), Ok(()), "{}", seed.display());
            }
        }
        targets.push(target.file_name().unwrap().to_owned());
    }
    assert_eq!(targets, ["geojson"], "a target this test does not replay");
}
