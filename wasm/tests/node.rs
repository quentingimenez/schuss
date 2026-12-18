//! What JavaScript reads of the API, under Node: `cargo test -p schuss-wasm --target
//! wasm32-unknown-unknown --locked`, with the runner of `.cargo/config.toml`. Each value crosses
//! into JavaScript as the web gets it, and is read back through its properties: the error of
//! `open_bundle`, each variant of `BundleError`, and the records with the names of the API.

#![cfg(target_arch = "wasm32")]
#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use js_sys::{Array, Reflect};
use schuss_wasm::{BoundingBox, BundleError, Connectivity, DifficultyConvention, ResortSummary};
use wasm_bindgen::JsValue;
use wasm_bindgen_test::wasm_bindgen_test;

/// The property `name` of `value`, as JavaScript reads it.
fn get(value: &JsValue, name: &str) -> JsValue {
    Reflect::get(value, &JsValue::from_str(name)).unwrap()
}

/// The strings of a JavaScript array; panics on anything else.
fn strings(value: &JsValue) -> Vec<String> {
    assert!(Array::is_array(value), "{value:?} is not an array");
    Array::from(value)
        .iter()
        .map(|item| item.as_string().unwrap())
        .collect()
}

#[wasm_bindgen_test]
fn core_version_is_the_version_of_the_workspace_in_webassembly_too() {
    // The crate takes the version of the workspace, as the core does.
    assert_eq!(schuss_wasm::core_version(), env!("CARGO_PKG_VERSION"));
}

#[wasm_bindgen_test]
fn javascript_reads_the_variant_and_the_field_of_the_error_of_open_bundle() {
    // A newer format: UnsupportedVersion, with the version found (contracts/README.md).
    let bundle = br#"{"format": "schuss.bundle", "format_version": 2}"#;
    let error = JsValue::from(schuss_wasm::open_bundle(bundle).err().unwrap());
    assert_eq!(get(&error, "variant"), "UnsupportedVersion");
    assert_eq!(get(&error, "found"), 2.0);
    assert!(get(&error, "reason").is_undefined());
}

#[wasm_bindgen_test]
fn javascript_reads_the_variant_and_the_field_of_each_error() {
    let undefined = JsValue::UNDEFINED;
    let cases = [
        (
            BundleError::malformed("not JSON".to_owned()),
            "Malformed",
            JsValue::from_str("not JSON"),
            undefined.clone(),
        ),
        (
            BundleError::unsupported_version(u32::MAX),
            "UnsupportedVersion",
            undefined.clone(),
            JsValue::from(4_294_967_295_f64),
        ),
        (
            BundleError::inconsistent("a lift without its node".to_owned()),
            "Inconsistent",
            JsValue::from_str("a lift without its node"),
            undefined,
        ),
    ];
    for (error, variant, reason, found) in cases {
        let error = JsValue::from(error);
        assert_eq!(get(&error, "variant"), variant);
        assert_eq!(get(&error, "reason"), reason, "{variant}");
        assert_eq!(get(&error, "found"), found, "{variant}");
    }
}

fn summary(website: Option<&str>, convention: DifficultyConvention) -> JsValue {
    JsValue::from(ResortSummary {
        id: "pralouvet-1850".to_owned(),
        name: "Pralouvet 1850".to_owned(),
        country: "FR".to_owned(),
        timezone: "Europe/Paris".to_owned(),
        emergency_number: "112".to_owned(),
        difficulty_convention: convention,
        bbox: BoundingBox {
            west: 6.5,
            south: 45.25,
            east: 6.75,
            north: -45.5,
        },
        website: website.map(str::to_owned),
        attribution: "© OpenStreetMap contributors".to_owned(),
        runs: 12,
        lifts: 5,
        pois: 4_294_967_295,
    })
}

#[wasm_bindgen_test]
fn javascript_reads_each_field_of_a_summary_by_its_name_in_the_api() {
    let read = summary(
        Some("https://pralouvet.example"),
        DifficultyConvention::Europe,
    );
    let text = [
        ("id", "pralouvet-1850"),
        ("name", "Pralouvet 1850"),
        ("country", "FR"),
        ("timezone", "Europe/Paris"),
        ("emergencyNumber", "112"),
        ("difficultyConvention", "Europe"),
        ("website", "https://pralouvet.example"),
        ("attribution", "© OpenStreetMap contributors"),
    ];
    for (name, value) in text {
        assert_eq!(get(&read, name), value, "{name}");
    }
    for (name, value) in [("runs", 12.0), ("lifts", 5.0), ("pois", 4_294_967_295.0)] {
        assert_eq!(get(&read, name), value, "{name}");
    }
    let bbox = get(&read, "bbox");
    let corners = [
        ("west", 6.5),
        ("south", 45.25),
        ("east", 6.75),
        ("north", -45.5),
    ];
    for (name, value) in corners {
        assert_eq!(get(&bbox, name), value, "bbox.{name}");
    }
}

#[wasm_bindgen_test]
fn javascript_reads_a_missing_website_as_undefined_and_each_convention_by_its_name() {
    let conventions = [
        (DifficultyConvention::Europe, "Europe"),
        (DifficultyConvention::NorthAmerica, "NorthAmerica"),
        (DifficultyConvention::Japan, "Japan"),
    ];
    for (convention, name) in conventions {
        let read = summary(None, convention);
        assert!(get(&read, "website").is_undefined(), "{name}");
        assert_eq!(get(&read, "difficultyConvention"), name);
    }
}

#[wasm_bindgen_test]
fn javascript_reads_the_unconnected_ids_as_arrays_of_strings() {
    let read = JsValue::from(Connectivity {
        runs: 4,
        connected_runs: 3,
        lifts: 2,
        connected_lifts: 2,
        areas: 1,
        unconnected_runs: vec!["run.b".to_owned(), "run.é".to_owned()],
        unconnected_lifts: Vec::new(),
    });
    let counts = [
        ("runs", 4.0),
        ("connectedRuns", 3.0),
        ("lifts", 2.0),
        ("connectedLifts", 2.0),
        ("areas", 1.0),
    ];
    for (name, value) in counts {
        assert_eq!(get(&read, name), value, "{name}");
    }
    assert_eq!(strings(&get(&read, "unconnectedRuns")), ["run.b", "run.é"]);
    assert_eq!(
        strings(&get(&read, "unconnectedLifts")),
        Vec::<String>::new()
    );
}
