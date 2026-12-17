//! `BundleError` as the web gets it, from Rust on the host: each case of the corpus of the bundle
//! format (`fixtures/minimal/corpus.jsonl`) is read or refused with the variant it expects, its
//! field set, the other `undefined`, and `reason` is the core's, for the logs.

#![cfg(not(target_arch = "wasm32"))]
#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use std::collections::BTreeSet;

use schuss_wasm::{BundleErrorVariant, open_bundle};
use serde_json::{Value, json};

/// The reason of the core for refusing `bytes`, if it refuses them for a reason.
fn reason_of_the_core(bytes: &[u8]) -> Option<String> {
    match schuss_core::open_bundle(bytes) {
        Err(
            schuss_core::BundleError::Malformed { reason }
            | schuss_core::BundleError::Inconsistent { reason },
        ) => Some(reason),
        _ => None,
    }
}

/// What the corpus expects of a case, as `open_bundle` reads `bytes`, with the reason it gives.
fn verdict(bytes: &[u8]) -> (Value, Option<String>) {
    let Err(error) = open_bundle(bytes) else {
        return (json!({ "ok": true }), None);
    };
    let variant = match error.variant() {
        BundleErrorVariant::Malformed => "Malformed",
        BundleErrorVariant::UnsupportedVersion => "UnsupportedVersion",
        BundleErrorVariant::Inconsistent => "Inconsistent",
        // The hidden variant that wasm-bindgen adds, for a string JavaScript would give.
        _ => "invalid",
    };
    let mut read = json!({ "error": variant });
    if let Some(found) = error.found() {
        read["found"] = json!(found);
    }
    (read, error.reason())
}

#[test]
fn each_case_of_the_corpus_gives_its_variant_and_its_field() {
    let corpus = std::fs::read_to_string("../fixtures/minimal/corpus.jsonl").unwrap();
    let mut seen = BTreeSet::new();
    let mut wrong = Vec::new();
    // The cases in base64, bytes that are not UTF-8, are all Malformed: the text ones have each
    // variant, and the core reads both alike.
    let cases = corpus
        .lines()
        .map(|line| serde_json::from_str(line).unwrap());
    for case in cases.filter(|case: &Value| case["text"].is_string()) {
        let bytes = case["text"].as_str().unwrap().as_bytes();
        let (read, reason) = verdict(bytes);
        if read != case["expected"] || reason != reason_of_the_core(bytes) {
            wrong.push(format!("{}: {read} {reason:?}", case["name"]));
        }
        seen.insert(case["expected"].to_string());
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // Each variant, and both ends of `found`.
    for expected in [
        json!({ "ok": true }),
        json!({ "error": "Malformed" }),
        json!({ "error": "UnsupportedVersion", "found": 0 }),
        json!({ "error": "UnsupportedVersion", "found": 4_294_967_295_u32 }),
        json!({ "error": "Inconsistent" }),
    ] {
        assert!(seen.contains(&expected.to_string()), "{expected}");
    }
}
