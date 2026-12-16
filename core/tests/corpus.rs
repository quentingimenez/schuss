//! Every case of the corpus of the bundle format (`fixtures/minimal/corpus.jsonl`): the core reads
//! it as the reference reader of the tests does (`scripts/tests/lib/bundle.mjs`), accepted or
//! refused with the same variant of `BundleError` (contracts/README.md).

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use std::collections::BTreeSet;

use schuss_core::{BundleError, open_bundle};
use serde_json::{Value, json};

/// The bytes that `text` writes in base64 (RFC 4648, padded).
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

/// What the corpus expects of a case, as the core reads `bytes`, with the reason of a refusal.
fn verdict(bytes: &[u8]) -> (Value, String) {
    match open_bundle(bytes) {
        Ok(_) => (json!({ "ok": true }), String::new()),
        Err(BundleError::Malformed { reason }) => (json!({ "error": "Malformed" }), reason),
        Err(BundleError::UnsupportedVersion { found }) => (
            json!({ "error": "UnsupportedVersion", "found": found }),
            String::new(),
        ),
        Err(BundleError::Inconsistent { reason }) => (json!({ "error": "Inconsistent" }), reason),
    }
}

#[test]
fn the_core_reads_every_case_of_the_corpus_as_the_reference_reader() {
    let corpus = std::fs::read_to_string("../fixtures/minimal/corpus.jsonl").unwrap();
    let mut groups = BTreeSet::new();
    let mut wrong = Vec::new();
    for line in corpus.lines() {
        let case: Value = serde_json::from_str(line).unwrap();
        let bytes = match (&case["text"], &case["base64"]) {
            (Value::String(text), _) => text.clone().into_bytes(),
            (_, Value::String(encoded)) => {
                let bytes = base64(encoded);
                // The corpus writes in base64 only the bytes that are not UTF-8.
                assert!(std::str::from_utf8(&bytes).is_err(), "{line}");
                bytes
            }
            _ => panic!("a case without bytes: {line}"),
        };
        let (read, reason) = verdict(&bytes);
        if read != case["expected"] {
            wrong.push(format!(
                "{}: {} expected, {read} read ({reason})",
                case["name"], case["expected"]
            ));
        }
        groups.insert(case["group"].as_str().unwrap().to_owned());
    }
    let all = ["inconsistent", "malformed", "unsupported", "valid"];
    assert_eq!(groups, all.map(String::from).into());
    assert!(
        wrong.is_empty(),
        "{} of {} cases:\n{}",
        wrong.len(),
        corpus.lines().count(),
        wrong.join("\n")
    );
}
