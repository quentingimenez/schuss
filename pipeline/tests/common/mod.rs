//! What the tests of the pipeline share: the station of `tests/data/station/`, and `check`, a
//! port of the reference reader of the repository (`scripts/tests/lib/bundle.mjs`), which checks
//! each bundle apart from the core that rereads it before it is written: the schema of
//! `contracts/bundle.schema.json` applied keyword by keyword, then the rules between fields of
//! `contracts/README.md`.

#![allow(dead_code, reason = "each test file uses its own part of this module")]
#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use std::collections::{HashMap, HashSet};

use regex::Regex;
use schuss_pipeline::{Error, Options, Report, bundle};
use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::Value;

/// The options of the tests: a station in Chile, nothing specific to France (decision 0005).
pub const OPTIONS: Options<'static> = Options {
    area: "a1",
    country: "CL",
    timezone: "America/Santiago",
    emergency_number: "131",
    difficulty_convention: "europe",
    generated_at: "2026-12-16T00:00:00Z",
};

/// A file of the station: `ski_areas`, `runs` or `lifts`.
pub fn station(file: &str) -> Vec<u8> {
    std::fs::read(format!("tests/data/station/{file}.geojson")).unwrap()
}

/// The bundle of these inputs with `options`, and its report; nothing written on an error.
pub fn make(inputs: [&[u8]; 3], options: &Options) -> Result<(Vec<u8>, Report), Error> {
    let mut out = Vec::new();
    let result = bundle(inputs[0], inputs[1], inputs[2], options, &mut out);
    assert!(
        result.is_ok() || out.is_empty(),
        "{result:?} with bytes written"
    );
    result.map(|report| (out, report))
}

/// The bundle of the station.
pub fn station_bundle() -> (Vec<u8>, Report) {
    let inputs = ["ski_areas", "runs", "lifts"].map(station);
    make([&inputs[0], &inputs[1], &inputs[2]], &OPTIONS).unwrap()
}

/// The ECMA-262 `\s` of the patterns of the schema, which Rust's `\s` is not (U+FEFF).
const SPACE: &str =
    r"\t\n\x0B\x0C\r \xA0\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}";

/// Whether the bytes are a bundle that follows the schema and the rules between fields.
pub fn check(bytes: &[u8]) -> Result<(), String> {
    let Strict(bundle) = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let schema = std::fs::read("../contracts/bundle.schema.json").map_err(|e| e.to_string())?;
    let schema: Value = serde_json::from_slice(&schema).map_err(|e| e.to_string())?;
    valid(&schema, &schema, &bundle, "")?;
    consistent(&bundle)
}

/// Whether `data`, at the JSON pointer `at`, follows `schema`. A keyword that is not ported fails.
#[allow(
    clippy::too_many_lines,
    reason = "one arm for each keyword of the schema"
)]
fn valid(root: &Value, schema: &Value, data: &Value, at: &str) -> Result<(), String> {
    let number = |rule: &Value, test: fn(f64, f64) -> bool| {
        data.as_f64()
            .is_none_or(|n| test(n, rule.as_f64().unwrap()))
    };
    let length = |rule: &Value, test: fn(usize, usize) -> bool| {
        let rule = usize::try_from(rule.as_u64().unwrap()).unwrap();
        data.as_array().is_none_or(|items| test(items.len(), rule))
    };
    for (key, rule) in schema.as_object().unwrap() {
        let ok = match key.as_str() {
            "$schema" | "$id" | "title" | "description" | "$defs" => true,
            // The pattern of `generated_at` gives the rest of `date-time`: the day must exist.
            "format" if rule == "date-time" => data.as_str().is_none_or(|time| {
                let number = |range: std::ops::Range<usize>| {
                    time.get(range).and_then(|n| n.parse::<u32>().ok())
                };
                let (year, month, day) = (
                    number(0..4).unwrap_or(1),
                    number(5..7).unwrap_or(1),
                    number(8..10).unwrap_or(1),
                );
                let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
                let days = [
                    31,
                    if leap { 29 } else { 28 },
                    31,
                    30,
                    31,
                    30,
                    31,
                    31,
                    30,
                    31,
                    30,
                    31,
                ];
                // A month out of 1..=12 is the pattern's to refuse, which runs after this.
                (month as usize)
                    .checked_sub(1)
                    .and_then(|m| days.get(m))
                    .is_none_or(|&days| day <= days)
            }),
            "$ref" => {
                let name = rule.as_str().unwrap().rsplit('/').next().unwrap();
                valid(root, &root["$defs"][name], data, at)?;
                true
            }
            "const" => data == rule,
            "enum" => rule.as_array().unwrap().contains(data),
            "type" => match rule {
                Value::Array(types) => types.iter().any(|t| is_type(data, t.as_str().unwrap())),
                _ => is_type(data, rule.as_str().unwrap()),
            },
            "anyOf" => rule
                .as_array()
                .unwrap()
                .iter()
                .any(|s| valid(root, s, data, at).is_ok()),
            "minimum" => number(rule, |n, rule| n >= rule),
            "maximum" => number(rule, |n, rule| n <= rule),
            "exclusiveMinimum" => number(rule, |n, rule| n > rule),
            "minItems" => length(rule, |len, rule| len >= rule),
            "maxItems" => length(rule, |len, rule| len <= rule),
            "maxLength" => {
                let max = usize::try_from(rule.as_u64().unwrap()).unwrap();
                data.as_str().is_none_or(|s| s.chars().count() <= max)
            }
            "pattern" => {
                let pattern = Regex::new(&rule.as_str().unwrap().replace(r"\s", SPACE)).unwrap();
                data.as_str().is_none_or(|s| pattern.is_match(s))
            }
            "prefixItems" | "items" => {
                let prefix = schema["prefixItems"].as_array().map_or(0, Vec::len);
                for (i, item) in data.as_array().into_iter().flatten().enumerate() {
                    let s = match key.as_str() {
                        "items" if i >= prefix => rule,
                        "prefixItems" if i < prefix => &rule[i],
                        _ => continue,
                    };
                    valid(root, s, item, &format!("{at}/{i}"))?;
                }
                true
            }
            "required" => data.as_object().is_none_or(|object| {
                rule.as_array()
                    .unwrap()
                    .iter()
                    .all(|k| object.contains_key(k.as_str().unwrap()))
            }),
            "properties" => {
                for (name, s) in rule.as_object().unwrap() {
                    if let Some(value) = data.get(name) {
                        valid(root, s, value, &format!("{at}/{name}"))?;
                    }
                }
                true
            }
            "additionalProperties" => data
                .as_object()
                .is_none_or(|object| object.keys().all(|k| schema["properties"].get(k).is_some())),
            other => return Err(format!("{at}: the keyword {other} is not ported")),
        };
        if !ok {
            return Err(format!("{at}: {key} {rule}"));
        }
    }
    Ok(())
}

/// A JSON value read as the reference reader reads it: a key twice in one object, even written
/// with an escape, is an error.
struct Strict(Value);

impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(StrictVisitor)
    }
}

struct StrictVisitor;

impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Strict;

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_unit<E>(self) -> Result<Strict, E> {
        Ok(Strict(Value::Null))
    }

    fn visit_bool<E>(self, value: bool) -> Result<Strict, E> {
        Ok(Strict(Value::Bool(value)))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Strict, E> {
        Ok(Strict(value.into()))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Strict, E> {
        Ok(Strict(value.into()))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Strict, E> {
        Ok(Strict(value.into()))
    }

    fn visit_str<E>(self, value: &str) -> Result<Strict, E> {
        Ok(Strict(value.into()))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Strict, A::Error> {
        let mut items = Vec::new();
        while let Some(Strict(item)) = seq.next_element()? {
            items.push(item);
        }
        Ok(Strict(Value::Array(items)))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Strict, A::Error> {
        let mut object = serde_json::Map::new();
        while let Some((key, Strict(value))) = map.next_entry::<String, Strict>()? {
            if object.contains_key(&key) {
                return Err(de::Error::custom(format!(
                    "the key {key} is twice in an object"
                )));
            }
            object.insert(key, value);
        }
        Ok(Strict(Value::Object(object)))
    }
}

/// Whether `data` has the JSON Schema type `name`; an integer is written with digits only.
fn is_type(data: &Value, name: &str) -> bool {
    match name {
        "null" => data.is_null(),
        "boolean" => data.is_boolean(),
        "string" => data.is_string(),
        "number" => data.is_number(),
        "integer" => data.is_u64() || data.is_i64(),
        "array" => data.is_array(),
        "object" => data.is_object(),
        _ => panic!("no JSON Schema type {name}"),
    }
}

/// The first rule between fields that a bundle which follows the schema breaks.
fn consistent(bundle: &Value) -> Result<(), String> {
    let list = |name: &str| bundle[name].as_array().unwrap().clone();
    for name in ["nodes", "runs", "lifts", "pois"] {
        let mut seen = HashSet::new();
        for item in list(name) {
            if !seen.insert(item["id"].clone()) {
                return Err(format!("{name}: {} twice", item["id"]));
            }
        }
    }
    let position = |n: &Value| [n["lon"].as_f64(), n["lat"].as_f64(), n["ele"].as_f64()];
    let nodes: HashMap<String, [Option<f64>; 3]> = list("nodes")
        .iter()
        .map(|n| (n["id"].as_str().unwrap().to_owned(), position(n)))
        .collect();
    let mut edges: Vec<(Value, Value)> = list("runs")
        .iter()
        .flat_map(|run| {
            run["segments"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| (run["id"].clone(), s.clone()))
        })
        .collect();
    edges.extend(
        list("lifts")
            .into_iter()
            .map(|lift| (lift["id"].clone(), lift)),
    );
    let mut points = nodes.values().map(|p| (p[0], p[1])).collect::<Vec<_>>();
    for (id, edge) in &edges {
        let line = edge["line"].as_array().unwrap();
        for (end, at) in [
            (&edge["from"], &line[0]),
            (&edge["to"], &line[line.len() - 1]),
        ] {
            let node = nodes
                .get(end.as_str().unwrap())
                .ok_or(format!("{id}: no node {end}"))?;
            let at: Vec<Option<f64>> = at.as_array().unwrap().iter().map(Value::as_f64).collect();
            if at != node {
                return Err(format!("{id}: its line is not on node {end}"));
            }
        }
        points.extend(line.iter().map(|p| (p[0].as_f64(), p[1].as_f64())));
    }
    for lift in list("lifts") {
        if lift["from"] == lift["to"] {
            return Err(format!(
                "{}: goes from {} to itself",
                lift["id"], lift["from"]
            ));
        }
    }
    for poi in list("pois") {
        if !poi["node"].is_null() && !nodes.contains_key(poi["node"].as_str().unwrap()) {
            return Err(format!("{}: no node {}", poi["id"], poi["node"]));
        }
        points.push((poi["lon"].as_f64(), poi["lat"].as_f64()));
    }
    let bbox: Vec<f64> = bundle["resort"]["bbox"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    let [west, south, east, north] = bbox[..] else {
        unreachable!()
    };
    if west > east || south > north {
        return Err("the bbox is inverted".to_owned());
    }
    for (lon, lat) in points {
        let (lon, lat) = (lon.unwrap(), lat.unwrap());
        if lon < west || lon > east || lat < south || lat > north {
            return Err(format!("the bbox leaves out {lon}, {lat}"));
        }
    }
    let tiles = &bundle["tiles"];
    if !tiles.is_null() && tiles["min_zoom"].as_u64() > tiles["max_zoom"].as_u64() {
        return Err("tiles: min_zoom above max_zoom".to_owned());
    }
    Ok(())
}

/// The distance in metres between two positions `[lon, lat, …]`: the haversine on the mean
/// radius of the Earth, 6 371 008.8 m, not the tangent plane of the pipeline.
pub fn metres(a: &Value, b: &Value) -> f64 {
    let angle = |p: &Value, i: usize| p[i].as_f64().unwrap().to_radians();
    let (lon, lat) = (angle(b, 0) - angle(a, 0), angle(b, 1) - angle(a, 1));
    let h = (lat / 2.0).sin().powi(2)
        + angle(a, 1).cos() * angle(b, 1).cos() * (lon / 2.0).sin().powi(2);
    2.0 * 6_371_008.8 * h.sqrt().asin()
}

/// The first and last positions of the line of a feature, and whether it is closed: its first
/// longitude and latitude are its last.
fn source_ends(feature: &Value) -> (Value, Value, bool) {
    let geometry = &feature["geometry"];
    let line = if geometry["type"] == "MultiLineString" {
        &geometry["coordinates"][0]
    } else {
        &geometry["coordinates"]
    };
    let line = line.as_array().unwrap();
    let (first, last) = (line[0].clone(), line[line.len() - 1].clone());
    let closed = first[0].as_f64() == last[0].as_f64() && first[1].as_f64() == last[1].as_f64();
    (first, last, closed)
}

/// Whether each end of each run and lift of the bundle, as `features` draw it, is at most 15 m
/// from the position of its node, and the two ends of a line are two nodes unless it is closed.
/// The haversine and the plane of the pipeline differ by far less than the 1 mm allowed.
pub fn ends_hold(features: &[Value], bundle: &Value) -> Result<(), String> {
    let near = |a: &Value, b: &Value| metres(a, b) <= 15.001;
    let source = |id: &Value| {
        let feature = features.iter().find(|f| f["properties"]["id"] == *id);
        source_ends(feature.unwrap())
    };
    for run in bundle["runs"].as_array().unwrap() {
        let (first, last, closed) = source(&run["id"]);
        let segments = run["segments"].as_array().unwrap();
        let (start, end) = (&segments[0], &segments[segments.len() - 1]);
        let line = end["line"].as_array().unwrap();
        if !near(&first, &start["line"][0]) || !near(&last, &line[line.len() - 1]) {
            return Err(format!("run {}: an end moved more than 15 m", run["id"]));
        }
        if !closed && start["from"] == end["to"] {
            return Err(format!("run {}: its two ends are one node", run["id"]));
        }
    }
    for lift in bundle["lifts"].as_array().unwrap() {
        let (first, last, _) = source(&lift["id"]);
        let line = lift["line"].as_array().unwrap();
        let (bottom, top) = (&line[0], &line[line.len() - 1]);
        // A lift drawn down goes up: its ends are either way round.
        if !(near(&first, bottom) && near(&last, top) || near(&first, top) && near(&last, bottom)) {
            return Err(format!("lift {}: an end moved more than 15 m", lift["id"]));
        }
    }
    Ok(())
}
