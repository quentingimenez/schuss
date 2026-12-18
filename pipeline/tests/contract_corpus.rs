//! The checks that the tests run on each bundle, `common::check`, agree with the corpus of the
//! format, `fixtures/minimal/corpus.jsonl`: the CI job of the Rust tests has no Node.js to run
//! the reference reader of `scripts/tests/lib/bundle.mjs`, so the tests run a port of it.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

mod common;

use serde_json::Value;

#[test]
fn the_checks_of_the_tests_accept_each_valid_bundle_of_the_corpus_and_refuse_the_others() {
    let corpus = std::fs::read_to_string("../fixtures/minimal/corpus.jsonl").unwrap();
    let mut wrong = Vec::new();
    for line in corpus.lines() {
        let case: Value = serde_json::from_str(line).unwrap();
        let valid = case["expected"] == serde_json::json!({"ok": true});
        let bytes = case["text"].as_str().map_or_else(
            || base64(case["base64"].as_str().unwrap()),
            |t| t.as_bytes().to_vec(),
        );
        if common::check(&bytes).is_ok() != valid {
            wrong.push(format!("{} {}", case["group"], case["name"]));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} cases:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// The bytes of a text in base64, RFC 4648.
fn base64(text: &str) -> Vec<u8> {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let sextets: Vec<u32> = text
        .bytes()
        .filter(|&b| b != b'=')
        .map(|b| u32::try_from(alphabet.iter().position(|&a| a == b).unwrap()).unwrap())
        .collect();
    let mut bytes = Vec::new();
    for chunk in sextets.chunks(4) {
        let bits =
            chunk.iter().fold(0, |bits, &sextet| bits << 6 | sextet) << (6 * (4 - chunk.len()));
        bytes.extend_from_slice(&bits.to_be_bytes()[1..chunk.len()]);
    }
    bytes
}
