//! Properties of `open_bundle` (proptest): no input makes it panic, a valid bundle written
//! again otherwise (other whitespace, escapes, order of keys and writing of the numbers) gives the
//! same summary, and each end of a run segment or a lift lies on its node. The boundaries are pinned in `core/tests/limits.rs`, and each way of writing in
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
use schuss_core::{BundleError, ResortSummary, open_bundle};
use serde_json::{Number, Value, json};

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
    /// zeros, an exponent of zero, or its decimal point moved (`6.7885` as `67885e-4` or
    /// `0.067885e2`). Each keeps its decimal value, so its double.
    fn number(&mut self, number: &Number, integer: bool) {
        let text = number.to_string();
        let plain = !integer && !text.contains(['e', 'E']);
        let point = if text.contains('.') { "0" } else { ".0" };
        let (sign, digits, exponent) = decimal(&text);
        let point_before = exponent + i64::try_from(digits.len()).unwrap() + 1;
        match self.pick(6) {
            1 if plain => write!(self.out, "{text}e0"),
            2 if plain => write!(self.out, "{text}{point}E-0"),
            3 if plain => write!(self.out, "{text}{point}0e+00"),
            4 if !integer => write!(self.out, "{sign}{digits}e{exponent}"),
            5 if !integer => write!(self.out, "{sign}0.0{digits}e{point_before}"),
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

/// The sign, the digits without leading zeros and the exponent of the JSON number `text`: `-6.7885`
/// is `-`, `67885` and -4.
fn decimal(text: &str) -> (&str, String, i64) {
    let (sign, unsigned) = text
        .strip_prefix('-')
        .map_or(("", text), |rest| ("-", rest));
    let (mantissa, exponent) = unsigned.split_once(['e', 'E']).unwrap_or((unsigned, "0"));
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}")
        .trim_start_matches('0')
        .to_owned();
    let digits = if digits.is_empty() {
        "0".to_owned()
    } else {
        digits
    };
    let exponent = exponent.parse::<i64>().unwrap() - i64::try_from(fraction.len()).unwrap();
    (sign, digits, exponent)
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
    // Each choice alone, then mixed: [0] no whitespace and no escape but `"` and `\`; [1] one
    // tab, every character escaped in lower case, every number with an exponent of zero; [2] two
    // line feeds, `/` escaped short and the others in upper case, a fraction of zeros; [3] a
    // fraction of zeros and an exponent of zero; [4] one space, the decimal point moved after
    // the last digit (`67885e-4`); [5] two tabs, the point moved before the first after a zero
    // (`0.067885e2`).
    let ways: [&[u8]; 7] = [&[0], &[1], &[2], &[3], &[4], &[5], &[2, 7, 1, 0, 5, 3, 1]];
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

/// The pointers of the lines of the run segments and the lifts of `bundle`.
fn lines(bundle: &Value) -> Vec<String> {
    let mut lines = Vec::new();
    for (run, item) in bundle["runs"].as_array().unwrap().iter().enumerate() {
        for segment in 0..item["segments"].as_array().unwrap().len() {
            lines.push(format!("/runs/{run}/segments/{segment}/line"));
        }
    }
    for lift in 0..bundle["lifts"].as_array().unwrap().len() {
        lines.push(format!("/lifts/{lift}/line"));
    }
    lines
}

/// A position or a node as the core compares them: longitude, latitude and elevation.
fn position(lon: &Value, lat: &Value, ele: &Value) -> (f64, f64, Option<f64>) {
    (lon.as_f64().unwrap(), lat.as_f64().unwrap(), ele.as_f64())
}

/// What `open_bundle` reads of `bundle`, written as JSON.
fn summary_of(bundle: &Value) -> Result<ResortSummary, BundleError> {
    let text = serde_json::to_string(bundle).unwrap();
    open_bundle(text.as_bytes()).map(|resort| resort.summary())
}

/// The double next to `x` toward zero, the smallest above zero for zero: it stays a longitude or
/// a latitude.
fn one_ulp_toward_zero(x: f64) -> f64 {
    if x == 0.0 {
        f64::from_bits(1)
    } else {
        f64::from_bits(x.to_bits() - 1)
    }
}

proptest! {
    /// Each end of a run segment or a lift lies on its node (contracts/README.md): moved by one
    /// ULP in longitude or latitude, or onto another node, it makes the bundle inconsistent.
    #[test]
    fn an_end_of_a_line_off_its_node_makes_the_bundle_inconsistent(
        index in any::<Index>(),
        line in any::<Index>(),
        last in any::<bool>(),
        how in 0..3usize,
        other in any::<Index>(),
    ) {
        let mut bundle: Value = serde_json::from_str(index.get(&VALID)).unwrap();
        let lines = lines(&bundle);
        prop_assume!(!lines.is_empty());
        let nodes: Vec<Value> = bundle["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|node| json!([node["lon"], node["lat"], node["ele"]]))
            .collect();
        let line = bundle.pointer_mut(line.get(&lines)).unwrap().as_array_mut().unwrap();
        let end = if last { line.len() - 1 } else { 0 };
        let at = |value: &Value| position(&value[0], &value[1], &value[2]);
        if how < 2 {
            let moved = one_ulp_toward_zero(line[end][how].as_f64().unwrap());
            line[end][how] = json!(moved);
        } else {
            let others: Vec<&Value> = nodes.iter().filter(|node| at(node) != at(&line[end])).collect();
            prop_assume!(!others.is_empty());
            line[end] = (*other.get(&others)).clone();
        }
        let read = summary_of(&bundle);
        prop_assert!(matches!(read, Err(BundleError::Inconsistent { .. })), "{:?}", read);
    }

    /// A position inside a line, neither end, may go anywhere in the bbox: the bundle stays valid
    /// and its summary the same.
    #[test]
    fn an_inner_position_moved_inside_the_bbox_keeps_the_summary(
        index in any::<Index>(),
        line in any::<Index>(),
        inner in any::<Index>(),
        x in 0.0..=1.0f64,
        y in 0.0..=1.0f64,
    ) {
        let original = index.get(&VALID);
        let summary = open_bundle(original.as_bytes()).unwrap().summary();
        let mut bundle: Value = serde_json::from_str(original).unwrap();
        let long = |pointer: &String| bundle.pointer(pointer).unwrap().as_array().unwrap().len() > 2;
        let lines: Vec<String> = lines(&bundle).into_iter().filter(long).collect();
        prop_assume!(!lines.is_empty());
        let line = bundle.pointer_mut(line.get(&lines)).unwrap().as_array_mut().unwrap();
        let inner = 1 + inner.index(line.len() - 2);
        let bbox = summary.bbox;
        let lon = (bbox.west + x * (bbox.east - bbox.west)).clamp(bbox.west, bbox.east);
        let lat = (bbox.south + y * (bbox.north - bbox.south)).clamp(bbox.south, bbox.north);
        line[inner][0] = json!(lon);
        line[inner][1] = json!(lat);
        prop_assert_eq!(summary_of(&bundle), Ok(summary));
    }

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
