//! The real test station of milestone 0, from `fixtures/val-cenis/` (decision 0015): what must
//! hold on any real station, with no value written by hand. Its bundle follows the contract, the
//! same extract in any order gives the same bytes, and each of its runs and lifts is in the
//! bundle or left out with why. The golden bundle is `tests/data/val-cenis.bundle.json`.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

mod common;

use std::collections::BTreeSet;

use schuss_pipeline::Options;
use serde_json::Value;

/// The options of the station: its ski area in the extract, and where it is.
const OPTIONS: Options<'static> = Options {
    area: "de350ad7968df87ff7ca6ef38f27963ca0c2ec2a",
    country: "FR",
    timezone: "Europe/Paris",
    emergency_number: "112",
    difficulty_convention: "europe",
    generated_at: "2026-12-16T18:48:00Z",
};

/// A file of the extract: `ski_areas`, `runs` or `lifts`.
fn fixture(file: &str) -> Vec<u8> {
    std::fs::read(format!("../fixtures/val-cenis/{file}.geojson")).unwrap()
}

/// The features of a collection.
fn features(bytes: &[u8]) -> Vec<Value> {
    let collection: Value = serde_json::from_slice(bytes).unwrap();
    collection["features"].as_array().unwrap().clone()
}

/// The ids of a list of features or of a list of the bundle.
fn ids(items: &[Value], at: &str) -> BTreeSet<String> {
    let id = |item: &Value| item.pointer(at).unwrap().as_str().unwrap().to_owned();
    items.iter().map(id).collect()
}

#[test]
fn each_run_and_lift_of_val_cenis_is_in_its_bundle_or_left_out_with_its_reason() {
    let inputs = ["ski_areas", "runs", "lifts"].map(fixture);
    let (bytes, report) = common::make([&inputs[0], &inputs[1], &inputs[2]], &OPTIONS).unwrap();
    common::check(&bytes).unwrap();
    let bundle: Value = serde_json::from_slice(&bytes).unwrap();
    // Each run and lift of the extract names the ski area (fixtures/val-cenis/README.md).
    assert_eq!(report.other_areas, 0);
    for (what, list, input) in [("run", "runs", &inputs[1]), ("lift", "lifts", &inputs[2])] {
        let kept = ids(bundle[list].as_array().unwrap(), "/id");
        let prefix = format!("{what} ");
        let left_out: BTreeSet<String> = report
            .left_out
            .iter()
            .filter_map(|(item, _)| item.strip_prefix(&prefix).map(ToOwned::to_owned))
            .collect();
        assert!(
            kept.is_disjoint(&left_out),
            "{what}s both kept and left out"
        );
        assert_eq!(
            &kept | &left_out,
            ids(&features(input), "/properties/id"),
            "{what}s"
        );
    }
    // Each difficulty of the extract is one of the bundle: none becomes unknown.
    let runs = features(&inputs[1]);
    for run in bundle["runs"].as_array().unwrap() {
        let source = runs.iter().find(|f| f["properties"]["id"] == run["id"]);
        let difficulty = &source.unwrap()["properties"]["difficulty"];
        assert_eq!(&run["difficulty"], difficulty, "{}", run["id"]);
    }
    // Each end of a line is at most 15 m from its node, and an open line keeps two nodes.
    let lines = [features(&inputs[1]), features(&inputs[2])].concat();
    assert_eq!(common::ends_hold(&lines, &bundle), Ok(()));
    let golden = std::fs::read("tests/data/val-cenis.bundle.json").unwrap();
    assert!(
        bytes == golden,
        "the bundle differs from tests/data/val-cenis.bundle.json"
    );
}

#[test]
fn the_extract_of_val_cenis_in_reverse_order_gives_the_same_bundle() {
    let reversed = |file: &str| {
        let mut features = features(&fixture(file));
        features.reverse();
        serde_json::to_vec(&serde_json::json!({"type": "FeatureCollection", "features": features}))
            .unwrap()
    };
    let inputs = ["ski_areas", "runs", "lifts"].map(fixture);
    let forward = common::make([&inputs[0], &inputs[1], &inputs[2]], &OPTIONS).unwrap();
    let inputs = ["ski_areas", "runs", "lifts"].map(reversed);
    let backward = common::make([&inputs[0], &inputs[1], &inputs[2]], &OPTIONS).unwrap();
    assert!(
        forward == backward,
        "the reverse order gives another bundle or report"
    );
}
