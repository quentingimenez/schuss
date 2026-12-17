//! The summary of a resort (`Resort::summary`, API 1), field by field: the reference station
//! (`fixtures/pralouvet-1850/expected/summary.json`) and the minimal bundle.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use schuss_core::{BoundingBox, DifficultyConvention, ResortSummary, open_bundle};
use serde_json::{Value, json};

/// The minimal bundle (`fixtures/minimal/bundle.json`).
fn minimal() -> String {
    std::fs::read_to_string("../fixtures/minimal/bundle.json").unwrap()
}

/// The summary of the minimal bundle, with `from`, which it holds once, replaced by `to`.
fn summary_with(from: &str, to: &str) -> ResortSummary {
    let minimal = minimal();
    assert_eq!(minimal.matches(from).count(), 1, "{from}");
    open_bundle(minimal.replacen(from, to, 1).as_bytes())
        .unwrap()
        .summary()
}

/// A summary as the expected files write it: the fields of the API in `snake_case`, an enum value
/// as the bundle writes it, the bbox as an object.
fn as_json(summary: &ResortSummary) -> Value {
    let convention = match summary.difficulty_convention {
        DifficultyConvention::Europe => "europe",
        DifficultyConvention::NorthAmerica => "north_america",
        DifficultyConvention::Japan => "japan",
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

#[test]
fn the_summary_of_pralouvet_1850_is_its_expected_summary() {
    let bundle = std::fs::read("../fixtures/pralouvet-1850/bundle.json").unwrap();
    let expected = std::fs::read_to_string("../fixtures/pralouvet-1850/expected/summary.json");
    let expected: Value = serde_json::from_str(&expected.unwrap()).unwrap();
    let resort = open_bundle(&bundle).unwrap();
    assert_eq!(as_json(&resort.summary()), expected);
}

#[test]
fn the_summary_of_the_minimal_bundle_has_its_site_and_its_convention() {
    let resort = open_bundle(minimal().as_bytes()).unwrap();
    let expected = ResortSummary {
        id: "cerro-chico".to_owned(),
        name: "Cerro Chico".to_owned(),
        country: "AR".to_owned(),
        timezone: "America/Argentina/Mendoza".to_owned(),
        emergency_number: "911".to_owned(),
        difficulty_convention: DifficultyConvention::NorthAmerica,
        bbox: BoundingBox {
            west: -69.952,
            south: -32.651,
            east: -69.94,
            north: -32.64,
        },
        website: Some("https://example.org/cerro-chico".to_owned()),
        attribution: "© OpenStreetMap contributors, OpenSkiMap".to_owned(),
        runs: 1,
        lifts: 1,
        pois: 1,
    };
    assert_eq!(resort.summary(), expected);
}

#[test]
fn the_summary_gives_each_difficulty_convention() {
    let convention = |name: &str| {
        let to = format!("\"difficulty_convention\": \"{name}\"");
        summary_with("\"difficulty_convention\": \"north_america\"", &to).difficulty_convention
    };
    assert_eq!(convention("europe"), DifficultyConvention::Europe);
    assert_eq!(
        convention("north_america"),
        DifficultyConvention::NorthAmerica
    );
    assert_eq!(convention("japan"), DifficultyConvention::Japan);
}

#[test]
fn the_summary_counts_every_run_lift_and_place_whatever_its_kind() {
    // A second run of another kind, a second lift and a second place, on the nodes and in the
    // bbox of the minimal bundle.
    let run = r#"{ "id": "r-fondo", "name": null, "ref": null, "kind": "nordic", "difficulty": null,
        "segments": [{ "from": "n-base", "to": "n-base", "line": [[-69.952, -32.651, 2950],
        [-69.952, -32.651, 2950]] }] }"#;
    let lift = r#"{ "id": "l-cinta", "name": null, "ref": null, "kind": "magic_carpet",
        "from": "n-cumbre", "to": "n-base", "line": [[-69.94, -32.64, null],
        [-69.952, -32.651, 2950]], "allows_descent": false, "occupancy": null,
        "duration_s": null, "bubble": null, "heated": null, "opening_hours": null }"#;
    let poi = r#"{ "id": "p-cumbre", "kind": "peak", "name": null, "lon": -69.94, "lat": -32.64,
        "ele": null, "node": null, "opening_hours": null }"#;
    let minimal = minimal()
        .replacen("\"runs\": [", &format!("\"runs\": [{run}, "), 1)
        .replacen("\"lifts\": [", &format!("\"lifts\": [{lift}, "), 1)
        .replacen("\"pois\": [", &format!("\"pois\": [{poi}, "), 1);
    let summary = open_bundle(minimal.as_bytes()).unwrap().summary();
    assert_eq!((summary.runs, summary.lifts, summary.pois), (2, 2, 2));
}

#[test]
fn escapes_in_a_text_give_its_characters() {
    // `\u0043` is C; a surrogate pair is one character, in lower or upper case hexadecimal.
    let name = |written: &str| summary_with("\"Cerro Chico\"", written).name;
    assert_eq!(name("\"\\u0043erro \\ud83c\\udfd4\""), "Cerro 🏔");
    assert_eq!(name("\"\\u0043erro \\uD83C\\uDFD4\""), "Cerro 🏔");
    assert_eq!(
        name(r#""Cerro \"Chico\" \\ \/ é""#),
        r#"Cerro "Chico" \ / é"#
    );
    assert_eq!(name("\"Cerro\\u00a0Chico\""), "Cerro\u{a0}Chico");
}
