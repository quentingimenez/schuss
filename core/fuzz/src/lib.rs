//! The oracle of the fuzz target `open_bundle`, which `core/tests/fuzz_seeds.rs` also runs on the
//! seeds, with the stable toolchain.

use schuss_core::{BoundingBox, DifficultyConvention, ResortSummary, open_bundle};
use serde_json::Value;

/// Reads `data` with `open_bundle`, and panics when the core reads it wrongly: a second reading
/// gives another result, or a bundle that it accepts is not JSON, or its summary is not what the
/// bundle holds, or its bbox is inverted.
pub fn check_open_bundle(data: &[u8]) {
    let read = || open_bundle(data).map(|resort| resort.summary());
    let summary = read();
    assert_eq!(summary, read(), "two readings of the same bytes");
    let Ok(summary) = summary else { return };
    let bundle: Value = serde_json::from_slice(data).expect("a bundle that the core reads is JSON");
    assert_eq!(summary, held(&bundle));
    let bbox = summary.bbox;
    assert!(bbox.west <= bbox.east && bbox.south <= bbox.north);
}

/// The summary of a bundle as `serde_json` reads it: its resort, its attribution and the length of
/// its lists.
fn held(bundle: &Value) -> ResortSummary {
    let resort = &bundle["resort"];
    let text = |value: &Value| value.as_str().expect("a text").to_owned();
    let bbox = |index: usize| resort["bbox"][index].as_f64().expect("a number");
    let count = |key: &str| {
        let len = bundle[key].as_array().expect("a list").len();
        u32::try_from(len).expect("a count")
    };
    ResortSummary {
        id: text(&resort["id"]),
        name: text(&resort["name"]),
        country: text(&resort["country"]),
        timezone: text(&resort["timezone"]),
        emergency_number: text(&resort["emergency_number"]),
        difficulty_convention: match resort["difficulty_convention"].as_str() {
            Some("europe") => DifficultyConvention::Europe,
            Some("north_america") => DifficultyConvention::NorthAmerica,
            Some("japan") => DifficultyConvention::Japan,
            other => panic!("difficulty_convention {other:?}"),
        },
        bbox: BoundingBox {
            west: bbox(0),
            south: bbox(1),
            east: bbox(2),
            north: bbox(3),
        },
        website: resort["website"].as_str().map(str::to_owned),
        attribution: text(&bundle["attribution"]),
        runs: count("runs"),
        lifts: count("lifts"),
        pois: count("pois"),
    }
}
