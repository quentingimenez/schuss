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

/// The bytes that `text` writes in base64 (RFC 4648, padded), as `core/tests/corpus.rs` reads them.
fn base64(text: &str) -> Vec<u8> {
    const DIGITS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let sextets: Vec<u32> = text
        .bytes()
        .filter(|&byte| byte != b'=')
        .map(|byte| u32::try_from(DIGITS.iter().position(|&d| d == byte).unwrap()).unwrap())
        .collect();
    let mut bytes = Vec::new();
    for chunk in sextets.chunks(4) {
        let bits = chunk
            .iter()
            .zip([18, 12, 6, 0])
            .fold(0, |bits, (sextet, shift)| bits | sextet << shift);
        bytes.extend_from_slice(&bits.to_be_bytes()[1..chunk.len()]);
    }
    bytes
}

/// The bytes of a case of the corpus: its `text`, or its `base64`, which only holds bytes that are
/// not UTF-8.
fn bytes_of(case: &Value) -> Vec<u8> {
    match (&case["text"], &case["base64"]) {
        (Value::String(text), _) => text.clone().into_bytes(),
        (_, Value::String(encoded)) => {
            let bytes = base64(encoded);
            assert!(std::str::from_utf8(&bytes).is_err(), "{case}");
            bytes
        }
        _ => panic!("a case without bytes: {case}"),
    }
}

#[test]
fn each_case_of_the_corpus_gives_its_variant_and_its_field() {
    let corpus = std::fs::read_to_string("../fixtures/minimal/corpus.jsonl").unwrap();
    let mut seen = BTreeSet::new();
    let mut wrong = Vec::new();
    for line in corpus.lines() {
        let case: Value = serde_json::from_str(line).unwrap();
        let bytes = bytes_of(&case);
        let (read, reason) = verdict(&bytes);
        if read != case["expected"] || reason != reason_of_the_core(&bytes) {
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
