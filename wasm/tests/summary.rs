//! `Resort.summary()` as the web gets it, from Rust on the host, field by field: the reference
//! station gives `fixtures/pralouvet-1850/expected/summary.json`, and the minimal bundle what its
//! file says. `glue.mjs` reads the summary of the reference station through JavaScript.

#![cfg(not(target_arch = "wasm32"))]
#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use schuss_wasm::{BoundingBox, DifficultyConvention, ResortSummary, open_bundle};
use serde_json::{Value, json};

/// A summary as the expected files write it: the fields of the API in `snake_case`, an enum value
/// as the bundle writes it, the bbox as an object (`fixtures/pralouvet-1850/README.md`).
fn as_json(summary: &ResortSummary) -> Value {
    let convention = match summary.difficulty_convention {
        DifficultyConvention::Europe => "europe",
        DifficultyConvention::NorthAmerica => "north_america",
        DifficultyConvention::Japan => "japan",
        // The hidden variant that wasm-bindgen adds, for a string JavaScript would give.
        _ => "invalid",
    };
    let BoundingBox {
        west,
        south,
        east,
        north,
    } = summary.bbox;
    json!({
        "id": summary.id,
        "name": summary.name,
        "country": summary.country,
        "timezone": summary.timezone,
        "emergency_number": summary.emergency_number,
        "difficulty_convention": convention,
        "bbox": { "west": west, "south": south, "east": east, "north": north },
        "website": summary.website,
        "attribution": summary.attribution,
        "runs": summary.runs,
        "lifts": summary.lifts,
        "pois": summary.pois,
    })
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap()
}

fn summary_of(bundle: &str) -> Value {
    as_json(&open_bundle(bundle.as_bytes()).unwrap().summary())
}

#[test]
fn the_summary_of_pralouvet_1850_is_its_expected_summary() {
    let expected = read("../fixtures/pralouvet-1850/expected/summary.json");
    let expected: Value = serde_json::from_str(&expected).unwrap();
    let bundle = read("../fixtures/pralouvet-1850/bundle.json");
    assert_eq!(summary_of(&bundle), expected);
}

#[test]
fn the_summary_of_the_minimal_bundle_gives_its_website_and_its_negative_degrees() {
    // Pralouvet has no website, a convention and degrees of one sign only: the minimal bundle
    // has the others. Its summary is what its file says, `bbox` as west, south, east, north.
    let bundle = read("../fixtures/minimal/bundle.json");
    let file: Value = serde_json::from_str(&bundle).unwrap();
    let mut expected = file["resort"].clone();
    let [west, south, east, north] = [0, 1, 2, 3].map(|i| file["resort"]["bbox"][i].clone());
    expected["bbox"] = json!({ "west": west, "south": south, "east": east, "north": north });
    expected["attribution"] = file["attribution"].clone();
    for list in ["runs", "lifts", "pois"] {
        expected[list] = json!(file[list].as_array().unwrap().len());
    }
    assert_eq!(summary_of(&bundle), expected);
}

#[test]
fn the_summary_gives_each_difficulty_convention() {
    let minimal = read("../fixtures/minimal/bundle.json");
    let from = "\"difficulty_convention\": \"north_america\"";
    assert_eq!(minimal.matches(from).count(), 1);
    for name in ["europe", "north_america", "japan"] {
        let bundle = minimal.replacen(from, &format!("\"difficulty_convention\": \"{name}\""), 1);
        assert_eq!(summary_of(&bundle)["difficulty_convention"], name);
    }
}
