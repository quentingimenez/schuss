//! The edge cases of the reading of a bundle (contracts/README.md), each pinned: the JSON that the
//! contract accepts and refuses, integers written with digits only, the version read before the
//! rest, the BOM, the bounds of the numbers, and the patterns and formats of the strings.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use schuss_core::{BundleError, open_bundle};
use serde_json::json;

/// The minimal bundle (`fixtures/minimal/bundle.json`), which the core reads.
fn minimal() -> String {
    std::fs::read_to_string("../fixtures/minimal/bundle.json").unwrap()
}

/// The minimal bundle, with `from`, which it holds once, replaced by `to`.
fn minimal_with(from: &str, to: &str) -> String {
    let minimal = minimal();
    assert_eq!(minimal.matches(from).count(), 1, "{from}");
    minimal.replacen(from, to, 1)
}

/// What `open_bundle` says of `bytes`, as the corpus writes it.
fn read(bytes: impl AsRef<[u8]>) -> String {
    match open_bundle(bytes.as_ref()) {
        Ok(_) => "ok".to_owned(),
        Err(BundleError::Malformed { .. }) => "Malformed".to_owned(),
        Err(BundleError::UnsupportedVersion { found }) => format!("UnsupportedVersion({found})"),
        Err(BundleError::Inconsistent { .. }) => "Inconsistent".to_owned(),
    }
}

/// Fails with each document of `cases` that does not read as its verdict.
#[track_caller]
fn assert_reads(cases: &[(String, &str)]) {
    let wrong: Vec<String> = cases
        .iter()
        .filter(|(document, expected)| read(document) != *expected)
        .map(|(document, expected)| format!("{expected}, not {}: {document:.300}", read(document)))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Each value of `values`, written by `write`, with `expected` as its verdict.
fn cases<'a>(
    values: &[&str],
    write: impl Fn(&str) -> String,
    expected: &'a str,
) -> Vec<(String, &'a str)> {
    values
        .iter()
        .map(|value| (write(value), expected))
        .collect()
}

/// A Schuss bundle of version 2 whose member `a` is `value`: the core reads it as
/// `UnsupportedVersion(2)` when its bytes are JSON as the contract defines it, `Malformed` when not.
fn with_version_2(value: &str) -> String {
    format!(r#"{{"format":"schuss.bundle","format_version":2,"a":{value}}}"#)
}

/// `n` arrays, each in the one before.
fn nested(n: usize) -> String {
    format!("{}{}", "[".repeat(n), "]".repeat(n))
}

const VERSION_2: &str = "UnsupportedVersion(2)";

#[test]
fn json_that_the_contract_accepts_is_read_up_to_its_version() {
    // With the root object, 64 nested arrays and objects: the most there may be.
    let deepest = nested(63);
    let values: &[&str] = &[
        "\"\\ud83d\\ude00\"",
        "\"\\uD83D\\uDE00\"",
        "\"\\ud7ff\\ue000\\uffff\\u0000\\u001F\"",
        r#""\"\\\/\b\f\n\r\t""#,
        "\"\u{7f}\u{80}\u{2028}\u{2029}é😀\"",
        "1.7976931348623157e308",
        "-1.7976931348623157e308",
        "1e-400",
        "-0",
        "0",
        "-0.0e-0",
        "0.5e-3",
        "1E+2",
        "12e2",
        "-12.5E-2",
        "123456789012345678901234567890",
        "true",
        "false",
        "null",
        "[]",
        "{}",
        r#"[ 1 , [ 2 , { "b" : [ ] } ] ]"#,
        r#"{"b":1,"B":2}"#,
        r#"{"b":{"b":1}}"#,
        r#"[{"b":1},{"b":1}]"#,
        " \t\n\r1 \t\n\r",
        &deepest,
    ];
    let mut all = cases(values, with_version_2, VERSION_2);
    all.push((format!(" \t\n\r{} \r\n\t", with_version_2("1")), VERSION_2));
    assert_reads(&all);
}

#[test]
fn json_that_the_contract_refuses_is_malformed_whatever_its_version() {
    // With the root object, 65 nested arrays: one too many.
    let too_deep = nested(64);
    let values: &[&str] = &[
        "1e400",
        "-1e400",
        "1e309",
        r#""\ud800""#,
        r#""\udbff""#,
        r#""\udc00""#,
        r#""\udfff""#,
        "\"\\ud800\\u0041\"",
        "\"\\ud800\\ud800\\udc00\"",
        r#""x\udc00""#,
        r#""\ud800x""#,
        r#""\ud800\"""#,
        r#"{"b":1,"b":2}"#,
        "{\"b\":1,\"\\u0062\":2}",
        "{\"\\u0062\":1,\"b\":2}",
        r#"[{"c":{"b":1,"b":2}}]"#,
        &too_deep,
        "01",
        "-01",
        "1.",
        ".5",
        "1.e1",
        "1e",
        "1e+",
        "1E-",
        "+1",
        "-",
        "--1",
        "0x1",
        "1.5.5",
        "Infinity",
        "NaN",
        "tru",
        "nul",
        "fals",
        "True",
        "nulll",
        "[1,]",
        "[,1]",
        "[1 2]",
        "[1",
        r#"{"b":1,}"#,
        r#"{"b" 1}"#,
        r#"{"b":}"#,
        "{b:1}",
        "{1:2}",
        r#"{"b":1 "c":2}"#,
        "'b'",
        "\"\u{1f}\"",
        "\"\t\"",
        "\"\n\"",
        r#""\x41""#,
        r#""\u12""#,
        r#""\u12g4""#,
        r#""\u+041""#,
        r#""\U0041""#,
        r#""\a""#,
        "\"abc",
        "\u{b}1",
        "\u{c}1",
        "\u{a0}1",
        "\u{feff}1",
        "",
    ];
    let mut all = cases(values, with_version_2, "Malformed");
    let document = with_version_2("1");
    for whole in [
        format!("\u{feff}{document}"),
        format!("{document}{{}}"),
        format!("{document}x"),
        format!("{document}\u{a0}"),
        String::new(),
        " ".to_owned(),
        // Deeper than any stack would go: refused at the 65th.
        "[".repeat(100_000),
    ] {
        all.push((whole, "Malformed"));
    }
    assert_reads(&all);
}

#[test]
fn bytes_that_are_not_utf8_are_malformed() {
    let around = |bytes: &[u8]| {
        let start: &[u8] = br#"{"format":"schuss.bundle","format_version":2,"a":""#;
        read([start, bytes, &b"\"}"[..]].concat())
    };
    let refused: [&[u8]; 6] = [
        b"\xc0\xaf",
        b"\xed\xa0\x80",
        b"\xe2\x82",
        b"\xf4\x90\x80\x80",
        b"\xff",
        b"\x80",
    ];
    for bytes in refused {
        assert_eq!(around(bytes), "Malformed", "{bytes:?}");
    }
    assert_eq!(around(b"\xf4\x8f\xbf\xbf\xe2\x82\xac"), VERSION_2);
}

#[test]
fn a_bom_before_the_bundle_makes_it_malformed() {
    assert_reads(&[
        (minimal(), "ok"),
        (format!("\u{feff}{}", minimal()), "Malformed"),
    ]);
}

#[test]
fn an_integer_of_the_schema_is_written_with_digits_only() {
    let occupancy = |w: &str| minimal_with("\"occupancy\": 4,", &format!("\"occupancy\": {w},"));
    let min_zoom = |w: &str| minimal_with("\"min_zoom\": 10,", &format!("\"min_zoom\": {w},"));
    let version = |w: &str| {
        minimal_with(
            "\"format_version\": 1,",
            &format!("\"format_version\": {w},"),
        )
    };
    let duration =
        |w: &str| minimal_with("\"duration_s\": 420.5,", &format!("\"duration_s\": {w},"));
    let malformed = ["4.0", "4e0", "4E0", "40e-1", "0.4e1", "4.00"];
    let mut all = cases(&malformed, occupancy, "Malformed");
    all.extend(cases(&["0.0", "0e0", "-0", "-0.0"], min_zoom, "Malformed"));
    all.extend(cases(&["1.0", "1e0", "-0", "10e-1"], version, "Malformed"));
    all.extend([
        (occupancy("4"), "ok"),
        (min_zoom("0"), "ok"),
        (version("1"), "ok"),
        (version("0"), "UnsupportedVersion(0)"),
    ]);
    // Another number is written as one likes: only its value counts.
    let durations = ["4205e-1", "0.4205E+3", "420.50", "420", "420.0", "42e1"];
    all.extend(cases(&durations, duration, "ok"));
    assert_reads(&all);
}

#[test]
fn an_unknown_format_version_is_read_before_the_rest_of_the_file() {
    let version = |v: &str| {
        minimal_with(
            "\"format_version\": 1,",
            &format!("\"format_version\": {v},"),
        )
    };
    let rule_broken = version("7").replace("\"node\": \"n-base\"", "\"node\": \"n-nowhere\"");
    let schema_broken = version("4294967295").replace("\"nodes\": [", "\"nodes\": 5, \"x\": [");
    let mut all = vec![
        (version("2"), VERSION_2),
        (rule_broken, "UnsupportedVersion(7)"),
        (schema_broken, "UnsupportedVersion(4294967295)"),
        (
            version("2").replace("\"lifts\": [", "\"lifts\": [], \"lifts\": ["),
            "Malformed",
        ),
    ];
    let documents = [
        (
            r#"{"format_version":3,"format":"schuss.bundle","nodes":"x"}"#,
            "UnsupportedVersion(3)",
        ),
        (
            r#"{"format":"schuss.bundle","format_version":4294967296}"#,
            "Malformed",
        ),
        (
            r#"{"format":"schuss.bundle","format_version":-2}"#,
            "Malformed",
        ),
        (
            r#"{"format":"schuss.bundle","format_version":"2"}"#,
            "Malformed",
        ),
        (
            r#"{"format":"schuss.bundle","format_version":2.5}"#,
            "Malformed",
        ),
        (
            r#"{"format":"schuss.bundle","format_version":2e0}"#,
            "Malformed",
        ),
        (
            r#"{"format":"schuss.bundle ","format_version":2}"#,
            "Malformed",
        ),
        (
            r#"{"format":"Schuss.bundle","format_version":2}"#,
            "Malformed",
        ),
        (
            r#"{"format":["schuss.bundle"],"format_version":2}"#,
            "Malformed",
        ),
        (r#"{"format_version":2}"#, "Malformed"),
        (
            r#"[{"format":"schuss.bundle","format_version":2}]"#,
            "Malformed",
        ),
        (r#""schuss.bundle""#, "Malformed"),
    ];
    all.extend(documents.map(|(document, expected)| (document.to_owned(), expected)));
    assert_reads(&all);
}

#[test]
fn a_duration_is_above_zero_down_to_the_smallest_double() {
    let duration =
        |w: &str| minimal_with("\"duration_s\": 420.5,", &format!("\"duration_s\": {w},"));
    let mut all = cases(&["5e-324", "1.7976931348623157e308"], duration, "ok");
    // 1e-400 is JSON: its double is 0, which is not above 0.
    all.extend(cases(
        &["0", "-0", "1e-400", "-5e-324"],
        duration,
        "Malformed",
    ));
    assert_reads(&all);
}

#[test]
fn a_line_ends_on_its_node_when_one_writes_zero_and_the_other_minus_zero() {
    // `===` finds 0 and -0 equal, as JSON.parse reads them: so does the rule.
    let mut bundle: serde_json::Value = serde_json::from_str(&minimal()).unwrap();
    bundle["resort"]["bbox"] = json!([-1, -1, 1, 1]);
    bundle["nodes"] = json!([
        { "id": "n-a", "lon": 0, "lat": 0.0, "ele": null, "name": null },
        { "id": "n-b", "lon": 0.5, "lat": 0.5, "ele": 0, "name": null },
    ]);
    bundle["runs"][0]["segments"] = json!([
        { "from": "n-a", "to": "n-b", "line": [[-0.0, -0.0, null], [0.5, 0.5, -0.0]] },
    ]);
    bundle["lifts"] = json!([]);
    bundle["pois"] = json!([]);
    let text = bundle.to_string();
    assert!(text.contains("[-0.0,-0.0,null]"), "{text}");
    assert_eq!(read(&text), "ok");
    let off = text.replace("[0.5,0.5,-0.0]", "[0.5,0.5,null]");
    assert_eq!(read(off), "Inconsistent");
}

/// The minimal bundle with the JSON string `text` in place of the string `field`.
fn string_cases<'a>(field: &str, texts: &[&str], expected: &'a str) -> Vec<(String, &'a str)> {
    let write = |text: &str| minimal_with(field, &serde_json::to_string(text).unwrap());
    cases(texts, write, expected)
}

#[test]
fn a_text_has_no_space_at_either_end_as_ecma_262_reads_spaces_and_no_control() {
    let name = "\"Cerro Chico\"";
    let ok = [
        "C",
        "Ça Va",
        "a b",
        "a\u{a0}b",
        "a\u{2028}b",
        "x\u{200b}",
        "\u{180e}x",
        "~",
        "\u{a1}",
        "😀",
    ];
    let mut all = string_cases(name, &ok, "ok");
    let refused = [
        "",
        " x",
        "x ",
        "\u{a0}x",
        "x\u{a0}",
        "\u{1680}x",
        "\u{2000}x",
        "x\u{200a}",
        "\u{2028}x",
        "x\u{2029}",
        "\u{202f}x",
        "\u{205f}x",
        "\u{3000}x",
        "\u{feff}x",
        "x\u{feff}",
        "a\u{0}b",
        "a\u{1f}b",
        "a\u{7f}b",
        "a\u{85}b",
        "a\u{9f}b",
        "\tx",
        "x\n",
    ];
    all.extend(string_cases(name, &refused, "Malformed"));
    assert_reads(&all);
}

#[test]
fn an_id_is_lowercase_letters_and_digits_with_one_separator_128_at_most() {
    let id = "\"cerro-chico\"";
    let longest = "a".repeat(128);
    let too_long = "a".repeat(129);
    let mut all = string_cases(id, &["a", "0", "a.b_c-d", "0a-b1", &longest], "ok");
    let refused: &[&str] = &[
        "", "A", "a..b", "a.-b", ".a", "a.", "_a", "a b", "é", "a/b", "a:b", &too_long,
    ];
    all.extend(string_cases(id, refused, "Malformed"));
    assert_reads(&all);
}

#[test]
fn a_country_an_emergency_number_and_a_timezone_follow_their_patterns() {
    let country = "\"AR\"";
    let number = "\"911\"";
    let zone = "\"America/Argentina/Mendoza\"";
    let mut all = string_cases(country, &["ZZ", "FR"], "ok");
    all.extend(string_cases(
        country,
        &["A", "ABC", "aR", "Ar", "ÄR", "A1"],
        "Malformed",
    ));
    all.extend(string_cases(number, &["10", "123456", "000"], "ok"));
    let numbers = ["1", "1234567", "1a", "+33", "١١٢"];
    all.extend(string_cases(number, &numbers, "Malformed"));
    let zones = [
        "UTC",
        "Asia/Tokyo",
        "Etc/GMT+3",
        "Etc/GMT-14",
        "America/Port-au-Prince",
        "E/P",
        "UTC/Extra",
        "Foo_Bar/x_1",
    ];
    all.extend(string_cases(zone, &zones, "ok"));
    let zones = [
        "",
        "Mendoza",
        "utc",
        "Utc",
        "america/argentina",
        "UTC+3",
        "Europe/",
        "Europe//Paris",
        "/Paris",
        "Eu-rope/Paris",
        "Eu1/Paris",
        "_Europe/Paris",
        "Europe/Pa ris",
        "Europe/Paris/",
        "Europe/Pa.ris",
        "Éurope/Paris",
    ];
    all.extend(string_cases(zone, &zones, "Malformed"));
    assert_reads(&all);
}

#[test]
fn a_website_is_http_or_https_and_a_domain_name_without_user_or_port() {
    let site = "\"https://example.org/cerro-chico\"";
    let longest_label = format!("https://{}.org", "a".repeat(63));
    let longest_top = format!("https://example.{}", "a".repeat(63));
    let ok: &[&str] = &[
        "http://a.bc",
        "https://a-b.example.org",
        "https://1.example.org",
        "https://EXAMPLE.ORG",
        "https://example.org?x",
        "https://example.org#x",
        "https://example.org/?a=b?c/d#e/f?g",
        "https://example.org/%aF/%00",
        "https://example.org/a~b!$&'()*+,;=:@-._",
        "https://xn--d1acj3b.xn--p1ai",
        "https://example.xn--a",
        "https://example.xn--a-b",
        &longest_label,
        &longest_top,
    ];
    let mut all = string_cases(site, ok, "ok");
    let too_long_label = format!("https://{}.org", "a".repeat(64));
    let too_long_top = format!("https://example.{}", "a".repeat(64));
    let refused: &[&str] = &[
        "https://example.o",
        "https://-a.org",
        "https://a-.org",
        "https://a..org",
        "https://.a.org",
        "https://a.org.",
        "https://ex_ample.org",
        "https://example.org/%2g",
        "https://example.org/%2",
        "https://example.org/%",
        "https://example.org/#a#b",
        "https://example.org/a\"b",
        "https://example.org/é",
        "https://example.org/[a]",
        "https://example.org/a\\b",
        "https://example.org?a b",
        "https://example.org#a b",
        "http:/example.org",
        "ftp://example.org",
        "https://example.xn--a-",
        "https://example.12",
        &too_long_label,
        &too_long_top,
    ];
    all.extend(string_cases(site, refused, "Malformed"));
    assert_reads(&all);
}

#[test]
fn a_tile_file_and_its_digest_follow_their_patterns() {
    let file = "\"cerro-chico.pmtiles\"";
    let digest = "\"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08\"";
    let mut all = string_cases(file, &["a.pmtiles", "..pmtiles", "a_b-c.d.pmtiles"], "ok");
    let files = [
        ".pmtiles",
        "a.PMTILES",
        "a.pmtiles.x",
        "a b.pmtiles",
        "dir/a.pmtiles",
        "A.pmtiles",
        "a.pmtile",
        "é.pmtiles",
    ];
    all.extend(string_cases(file, &files, "Malformed"));
    let hex = "0123456789abcdef".repeat(4);
    all.extend(string_cases(digest, &[&hex], "ok"));
    let digests = [
        hex[1..].to_owned(),
        format!("{hex}0"),
        "g".repeat(64),
        hex.to_uppercase(),
    ];
    let digests: Vec<&str> = digests.iter().map(String::as_str).collect();
    all.extend(string_cases(digest, &digests, "Malformed"));
    assert_reads(&all);
}

#[test]
fn generated_at_is_a_date_that_exists_and_a_time_with_its_offset() {
    let date = "\"2026-12-16T00:00:00Z\"";
    let ok = [
        "2026-01-31T23:59:59Z",
        "2026-02-28T00:00:00Z",
        "2024-02-29T00:00:00Z",
        "2000-02-29T00:00:00Z",
        "2026-03-31T00:00:00Z",
        "2026-04-30T00:00:00Z",
        "2026-06-30T00:00:00Z",
        "2026-09-30T00:00:00Z",
        "2026-11-30T00:00:00Z",
        "2026-12-16T00:00:00+23:59",
        "2026-12-16T00:00:00-00:00",
        "2026-12-16T00:00:00.0Z",
        // Seconds 59 and a fraction: still second 59 (contracts/README.md).
        "2026-12-16T10:00:59.999999999999999999Z",
    ];
    let mut all = string_cases(date, &ok, "ok");
    let refused = [
        "2026-00-10T00:00:00Z",
        "2026-13-10T00:00:00Z",
        "2026-12-00T00:00:00Z",
        "2026-12-32T00:00:00Z",
        "2026-02-29T00:00:00Z",
        "1900-02-29T00:00:00Z",
        "2026-06-31T00:00:00Z",
        "2026-09-31T00:00:00Z",
        "2026-11-31T00:00:00Z",
        "2026-12-16T24:00:00Z",
        "2026-12-16T00:60:00Z",
        "2026-12-16T00:00:60Z",
        "2026-12-16T00:00:00+24:00",
        "2026-12-16T00:00:00+00:60",
        "2026-12-16T00:00:00.Z",
        "2026-12-16T00:00:00,5Z",
        "2026-12-16T00:00:00.5.5Z",
        "2026-12-16T00:00:00",
        "2026-12-16T00:00:00z",
        "2026-12-16t00:00:00Z",
        "2026-12-16T00:00:00 Z",
        "2026-12-16T00:00:00Z ",
        "2026-12-16T00:00:00+01:00Z",
        "2026-12-16T00:00:00*01:00",
        "26-12-16T00:00:00Z",
        "2026-1-16T00:00:00Z",
        "2026/12/16T00:00:00Z",
        "2026-12-16T0:00:00Z",
        "２026-12-16T00:00:00Z",
        "Z",
    ];
    all.extend(string_cases(date, &refused, "Malformed"));
    assert_reads(&all);
}

/// The minimal bundle with the member `key` (written as JSON), unknown to the format, at its root.
fn with_root_key(key: &str) -> String {
    let key = serde_json::to_string(key).unwrap();
    let format = r#""format": "schuss.bundle""#;
    minimal_with(format, &format!("{key}: 0, {format}"))
}

/// The `reason` of an error is for the logs (contracts/README.md): it says what is wrong, and
/// where, so that whoever reads the logs finds it in the bundle. The bundle cannot write in the
/// logs: what it gives shows on one line, its control characters escaped, at most 64 bytes of it,
/// and a key in a pointer is escaped as RFC 6901 says.
#[test]
fn the_reason_of_an_error_says_what_is_wrong_and_where() {
    let long = format!("a\nb\u{1b}[31m{}", "c".repeat(1 << 20));
    let quoted = serde_json::to_string(&long).unwrap();
    let k64 = "k".repeat(64);
    let cases = [
        (r#"{"format": }"#.to_owned(), "JSON".to_owned()),
        (
            minimal_with(r#""country": "AR""#, r#""country": "ar""#),
            "/resort/country".to_owned(),
        ),
        (
            minimal_with(r#""id": "n-cumbre""#, r#""id": "n-base""#),
            "n-base".to_owned(),
        ),
        (with_root_key("a/b~c"), "/a~1b~0c: ".to_owned()),
        (with_root_key(&long), r"/a\nb\u{1b}[31mccc".to_owned()),
        (
            format!("{{{quoted}: 1, {quoted}: 2}}"),
            r#""a\nb\u{1b}[31mccc"#.to_owned(),
        ),
        (
            format!("[1{}]", "0".repeat(400)),
            "beyond the doubles".to_owned(),
        ),
        (with_root_key(&k64), format!("/{k64}: ")),
        (
            with_root_key(&format!("{k64}k")),
            format!("/{k64}... (65 bytes): "),
        ),
    ];
    for (document, said) in cases {
        let reason = match open_bundle(document.as_bytes()) {
            Err(BundleError::Malformed { reason } | BundleError::Inconsistent { reason }) => reason,
            other => panic!("an error with a reason, not {other:?}"),
        };
        assert!(reason.contains(&said), "{said} not in {reason:.300?}");
        assert!(!reason.chars().any(char::is_control), "{reason:.300?}");
        assert!(
            reason.len() <= 256,
            "{} bytes: {reason:.300?}",
            reason.len()
        );
    }
}
