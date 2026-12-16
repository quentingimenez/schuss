//! Properties of `open_bundle` (proptest): no input makes it panic, and a valid bundle written
//! again otherwise (other whitespace, escapes, order of keys and writing of the numbers) gives the
//! same summary. The boundaries are pinned in `core/tests/limits.rs`, and each way of writing in
//! `a_bundle_written_otherwise_gives_the_same_summary` below.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use std::fmt::Write as _;
use std::sync::LazyLock;

use proptest::prelude::*;
use proptest::sample::Index;
use schuss_core::open_bundle;
use serde_json::{Number, Value};

/// The keys whose values the schema types as integers: written with digits only.
const INTEGERS: [&str; 5] = [
    "format_version",
    "occupancy",
    "bytes",
    "min_zoom",
    "max_zoom",
];

/// The valid bundles of the fixtures: the minimal one, the reference station and each valid case
/// of the corpus written as text.
static VALID: LazyLock<Vec<String>> = LazyLock::new(|| {
    let read = |file: &str| std::fs::read_to_string(format!("../fixtures/{file}")).unwrap();
    let mut valid = vec![
        read("minimal/bundle.json"),
        read("pralouvet-1850/bundle.json"),
    ];
    for line in read("minimal/corpus.jsonl").lines() {
        let case: Value = serde_json::from_str(line).unwrap();
        if case["group"] == "valid" {
            valid.push(case["text"].as_str().unwrap().to_owned());
        }
    }
    valid
});

/// Writes a JSON value again, each choice taken in turn from `choices`, cycled (0 when empty): the
/// whitespace around each token, the escape of each character, the order of the keys of each
/// object and the writing of each number that is not an integer of the schema.
struct Writer<'a> {
    choices: std::iter::Cycle<std::slice::Iter<'a, u8>>,
    out: String,
}

impl Writer<'_> {
    /// One of `n` choices.
    fn pick(&mut self, n: usize) -> usize {
        self.choices
            .next()
            .map_or(0, |&choice| usize::from(choice) % n)
    }

    fn space(&mut self) {
        for _ in 0..self.pick(3) {
            let space = [' ', '\t', '\n', '\r'][self.pick(4)];
            self.out.push(space);
        }
    }

    fn string(&mut self, text: &str) {
        self.out.push('"');
        for c in text.chars() {
            match (c, self.pick(3)) {
                ('"' | '\\', 0) => {
                    self.out.push('\\');
                    self.out.push(c);
                }
                ('/', 2) => self.out.push_str("\\/"),
                (c, escape) if escape > 0 || c < ' ' || c == '"' || c == '\\' => {
                    for unit in c.encode_utf16(&mut [0; 2]) {
                        if escape == 2 {
                            write!(self.out, "\\u{unit:04X}").unwrap();
                        } else {
                            write!(self.out, "\\u{unit:04x}").unwrap();
                        }
                    }
                }
                (c, _) => self.out.push(c),
            }
        }
        self.out.push('"');
    }

    /// A number: as is when the schema types it as an integer, else maybe with a fraction of
    /// zeros or an exponent of zero, which keep its value.
    fn number(&mut self, number: &Number, integer: bool) {
        let text = number.to_string();
        let plain = !integer && !text.contains(['e', 'E']);
        let point = if text.contains('.') { "0" } else { ".0" };
        match self.pick(4) {
            1 if plain => write!(self.out, "{text}e0"),
            2 if plain => write!(self.out, "{text}{point}E-0"),
            3 if plain => write!(self.out, "{text}{point}0e+00"),
            _ => write!(self.out, "{text}"),
        }
        .unwrap();
    }

    fn value(&mut self, value: &Value, integer: bool) {
        self.space();
        match value {
            Value::Null => self.out.push_str("null"),
            Value::Bool(boolean) => write!(self.out, "{boolean}").unwrap(),
            Value::Number(number) => self.number(number, integer),
            Value::String(text) => self.string(text),
            Value::Array(items) => {
                self.out.push('[');
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        self.out.push(',');
                    }
                    self.value(item, false);
                }
                self.space();
                self.out.push(']');
            }
            Value::Object(members) => {
                let mut members: Vec<_> = members.iter().collect();
                for last in (1..members.len()).rev() {
                    let other = self.pick(last + 1);
                    members.swap(last, other);
                }
                self.out.push('{');
                for (index, (key, item)) in members.into_iter().enumerate() {
                    if index > 0 {
                        self.out.push(',');
                    }
                    self.space();
                    self.string(key);
                    self.space();
                    self.out.push(':');
                    self.value(item, INTEGERS.contains(&key.as_str()));
                }
                self.space();
                self.out.push('}');
            }
        }
        self.space();
    }
}

/// `text`, a JSON document, written again with `choices`.
fn written_again(text: &str, choices: &[u8]) -> String {
    let value: Value = serde_json::from_str(text).unwrap();
    let mut writer = Writer {
        choices: choices.iter().cycle(),
        out: String::new(),
    };
    writer.value(&value, false);
    writer.out
}

#[test]
fn a_bundle_written_otherwise_gives_the_same_summary() {
    // Each choice alone, then mixed: no whitespace and no escape but `"` and `\`; one tab, every
    // character escaped in lower case and every number with an exponent; two line feeds, `/`
    // escaped short and the others in upper case, numbers with a fraction of zeros.
    let ways: [&[u8]; 5] = [&[0], &[1], &[2], &[3], &[2, 7, 1, 0, 5, 3, 1]];
    for (bundle, original) in VALID.iter().take(2).enumerate() {
        let summary = open_bundle(original.as_bytes()).unwrap().summary();
        for choices in ways {
            let rewritten = written_again(original, choices);
            assert_ne!(&rewritten, original);
            let read = open_bundle(rewritten.as_bytes()).map(|resort| resort.summary());
            assert_eq!(
                read,
                Ok(summary.clone()),
                "bundle {bundle}, {choices:?}: {rewritten:.500}"
            );
        }
    }
}

proptest! {
    #[test]
    fn a_valid_bundle_written_again_gives_the_same_summary(
        index in any::<Index>(),
        choices in prop::collection::vec(any::<u8>(), 0..2048),
    ) {
        let original = index.get(&VALID);
        let summary = open_bundle(original.as_bytes()).expect("a valid bundle").summary();
        let rewritten = written_again(original, &choices);
        let read = open_bundle(rewritten.as_bytes()).map(|resort| resort.summary());
        prop_assert_eq!(read, Ok(summary));
    }

    #[test]
    fn no_bytes_make_open_bundle_panic(bytes in prop::collection::vec(any::<u8>(), 0..512)) {
        let _ = open_bundle(&bytes);
    }

    #[test]
    fn no_edit_of_a_valid_bundle_makes_open_bundle_panic(
        index in any::<Index>(),
        edits in prop::collection::vec((any::<Index>(), any::<u8>(), 0..3u8), 1..12),
    ) {
        let mut bytes = index.get(&VALID).clone().into_bytes();
        for (at, byte, edit) in edits {
            let at = at.index(bytes.len() + 1);
            match edit {
                0 => bytes.insert(at, byte),
                1 if at < bytes.len() => bytes[at] = byte,
                _ if at < bytes.len() => {
                    bytes.remove(at);
                }
                _ => bytes.push(byte),
            }
        }
        let _ = open_bundle(&bytes);
    }
}
