//! `Resort.connectivity()` as the web gets it, from Rust on the host, field by field: the reference
//! station gives `fixtures/pralouvet-1850/expected/connectivity.json`, an empty resort of the
//! corpus connects nothing, and the conversion from the core keeps each field and the order of its
//! lists. `glue.mjs` reads the same through JavaScript.

#![cfg(not(target_arch = "wasm32"))]
#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use schuss_wasm::{Connectivity, open_bundle};
use serde_json::{Value, json};

/// A connectivity as the expected files write it: the fields of the API in `snake_case`.
fn as_json(connectivity: &Connectivity) -> Value {
    json!({
        "runs": connectivity.runs,
        "connected_runs": connectivity.connected_runs,
        "lifts": connectivity.lifts,
        "connected_lifts": connectivity.connected_lifts,
        "areas": connectivity.areas,
        "unconnected_runs": connectivity.unconnected_runs,
        "unconnected_lifts": connectivity.unconnected_lifts,
    })
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap()
}

fn connectivity_of(bundle: &[u8]) -> Value {
    as_json(&open_bundle(bundle).unwrap().connectivity())
}

/// The text of the case `name` of the corpus of the bundle format.
fn corpus_case(name: &str) -> String {
    let corpus = read("../fixtures/minimal/corpus.jsonl");
    let case = corpus
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|case| case["name"] == name)
        .unwrap();
    case["text"].as_str().unwrap().to_owned()
}

#[test]
fn the_connectivity_of_pralouvet_1850_is_its_expected_connectivity() {
    let expected = read("../fixtures/pralouvet-1850/expected/connectivity.json");
    let expected: Value = serde_json::from_str(&expected).unwrap();
    let bundle = read("../fixtures/pralouvet-1850/bundle.json");
    assert_eq!(connectivity_of(bundle.as_bytes()), expected);
}

#[test]
fn an_empty_resort_connects_nothing_and_has_no_area() {
    // No node, run or lift: nothing to count, and no area, since an area holds a lift.
    let bundle = corpus_case("an empty resort");
    let nothing = json!({
        "runs": 0, "connected_runs": 0, "lifts": 0, "connected_lifts": 0, "areas": 0,
        "unconnected_runs": [], "unconnected_lifts": [],
    });
    assert_eq!(connectivity_of(bundle.as_bytes()), nothing);
}

#[test]
fn the_conversion_from_the_core_keeps_each_field_and_the_order_of_the_lists() {
    // A value of its own in each field, and lists in an order that a sort would change.
    let core = schuss_core::Connectivity {
        runs: 7,
        connected_runs: 3,
        lifts: 11,
        connected_lifts: 5,
        areas: u32::MAX,
        unconnected_runs: vec!["r-z".to_owned(), "r-a".to_owned(), "r-é".to_owned()],
        unconnected_lifts: vec!["l-b".to_owned(), "l-a".to_owned()],
    };
    let expected = json!({
        "runs": 7, "connected_runs": 3, "lifts": 11, "connected_lifts": 5,
        "areas": 4_294_967_295_u32,
        "unconnected_runs": ["r-z", "r-a", "r-é"], "unconnected_lifts": ["l-b", "l-a"],
    });
    assert_eq!(as_json(&Connectivity::from(core)), expected);
}
