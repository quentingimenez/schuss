//! The pipeline of Schuss: turns the runs, lifts and ski areas of `OpenSkiMap` and the places of
//! an `OpenStreetMap` extract into one bundle per resort, in the format of
//! `contracts/bundle.schema.json`, then into an index of the resorts (pipeline/CLAUDE.md).
//!
//! The library streams: it reads from an `impl BufRead` and writes to an `impl Write`, and never
//! opens a file nor reads the clock or the environment. Only the binary opens files.

mod geojson;
mod graph;

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::io::{self, BufRead, Write};

use serde::Serialize;
use serde_json::Value;

use geojson::Feature;
use graph::Pos;

/// The version of the bundle format that the pipeline writes: `format_version` in
/// `contracts/bundle.schema.json`, which `pipeline/tests/format_version.rs` compares with it.
pub const FORMAT_VERSION: u32 = 1;

/// The credit line of every bundle (docs/donnees.md).
const ATTRIBUTION: &str = "© OpenStreetMap contributors, OpenSkiMap";

/// The most, in metres, that a downhill run or a connection climbs from its start to its end.
const MAX_CLIMB: f64 = 30.0;

/// The kinds of run of the bundle, in the order a run that has several uses takes them.
const RUN_KINDS: [&str; 8] = [
    "downhill",
    "connection",
    "snow_park",
    "playground",
    "nordic",
    "skitour",
    "sled",
    "hike",
];

/// The difficulties of `OpenStreetMap`, which the bundle keeps as they are.
const DIFFICULTIES: [&str; 7] = [
    "novice",
    "easy",
    "intermediate",
    "advanced",
    "expert",
    "freeride",
    "extreme",
];

/// The kinds of lift that `OpenSkiMap` and the bundle write alike; `t-bar` and `j-bar` take a
/// `_`, and any other is `other`.
const LIFT_KINDS: [&str; 9] = [
    "cable_car",
    "gondola",
    "mixed_lift",
    "chair_lift",
    "drag_lift",
    "platter",
    "rope_tow",
    "magic_carpet",
    "funicular",
];

/// What a bundle takes from its command line rather than from `OpenSkiMap`: nothing in the
/// pipeline is specific to one country (decision 0005).
#[derive(Debug, Clone, Copy)]
pub struct Options<'a> {
    /// The `OpenSkiMap` id of the ski area, which becomes the id of the resort.
    pub area: &'a str,
    /// The ISO 3166-1 alpha-2 code of the country.
    pub country: &'a str,
    /// The IANA time zone.
    pub timezone: &'a str,
    /// The number to call for help, as dialled.
    pub emergency_number: &'a str,
    /// `europe`, `north_america` or `japan`.
    pub difficulty_convention: &'a str,
    /// When the bundle is made, in UTC: `YYYY-MM-DDTHH:MM:SSZ`.
    pub generated_at: &'a str,
}

/// Why no bundle was written, in English, for the logs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// What went wrong.
    pub reason: String,
}

/// What the pipeline left out of a bundle it wrote.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Report {
    /// The runs and lifts of the ski area that are not in the bundle, sorted, each with why:
    /// `("run <id>", reason)` or `("lift <id>", reason)`.
    pub left_out: Vec<(String, String)>,
    /// How many runs and lifts of the input belong to another ski area, or to none.
    pub other_areas: usize,
}

/// Writes to `out` the bundle of the ski area `options.area`, from the ski areas, runs and lifts
/// of `OpenSkiMap`: three `GeoJSON` feature collections, read as streams.
///
/// # Errors
///
/// When an input is not a feature collection of `OpenSkiMap`, when the ski area is not in
/// `ski_areas` or has nothing to bundle, when an option breaks the contract, when the core
/// refuses the bundle (`schuss_core::open_bundle`), or when `out` fails. Nothing is written then,
/// except when `out` fails, which may leave the start of the bundle in it.
pub fn bundle(
    ski_areas: impl BufRead,
    runs: impl BufRead,
    lifts: impl BufRead,
    options: &Options,
    out: impl Write,
) -> Result<Report, Error> {
    check(options)?;
    let name = area_name(ski_areas, options.area)?;
    let mut report = Report::default();
    let runs = members("runs", runs, options.area, &mut report.other_areas, run)?;
    let lifts = members("lifts", lifts, options.area, &mut report.other_areas, lift)?;
    let (mut runs, run_lines): (Vec<Run>, Vec<_>) =
        keep("run", runs, &mut report.left_out).into_iter().unzip();
    let (lifts, lift_lines): (Vec<Lift>, Vec<_>) = keep("lift", lifts, &mut report.left_out)
        .into_iter()
        .unzip();
    // The descents and connections are the graph of docs/specs/connexite.md, with the lifts.
    let graph: Vec<bool> = runs
        .iter()
        .map(|run| matches!(run.kind, "downhill" | "connection"))
        .collect();
    let (nodes, segments, edges) = graph::build(&run_lines, &graph, &lift_lines);
    if nodes.is_empty() {
        return Err(Error {
            reason: format!(
                "the ski area {} has no run nor lift to bundle",
                options.area
            ),
        });
    }
    let id = |node: usize| format!("n-{}", node + 1);
    for (run, segments) in runs.iter_mut().zip(segments) {
        run.segments = segments
            .into_iter()
            .map(|(from, to, line)| Segment {
                from: id(from),
                to: id(to),
                line,
            })
            .collect();
    }
    let lifts: Vec<Lift> = lifts
        .into_iter()
        .zip(edges)
        .filter_map(|(lift, edge)| {
            let Some((from, to, line)) = edge else {
                let why = "its two ends are one node".to_owned();
                report.left_out.push((format!("lift {}", lift.id), why));
                return None;
            };
            Some(Lift {
                from: id(from),
                to: id(to),
                line,
                ..lift
            })
        })
        .collect();
    report.left_out.sort();
    let bbox = bbox(&runs, &lifts);
    // A box wider than half the Earth is smaller the other way round, across ±180°: the bbox of
    // the contract goes from west to east and never wraps.
    if bbox[2] - bbox[0] > 180.0 {
        return Err(Error {
            reason: format!(
                "the runs and lifts of the ski area {} cross the antimeridian, which the bbox of \
                 a bundle does not wrap",
                options.area
            ),
        });
    }
    let bundle = Bundle {
        format: "schuss.bundle",
        format_version: FORMAT_VERSION,
        generated_at: options.generated_at,
        license: "ODbL-1.0",
        attribution: ATTRIBUTION,
        resort: Resort {
            id: options.area,
            name,
            country: options.country,
            timezone: options.timezone,
            emergency_number: options.emergency_number,
            difficulty_convention: options.difficulty_convention,
            bbox,
            website: None,
        },
        nodes: nodes
            .iter()
            .enumerate()
            .map(|(i, p)| Node {
                id: id(i),
                lon: p.lon,
                lat: p.lat,
                ele: p.ele,
                name: None,
            })
            .collect(),
        runs,
        lifts,
        pois: [],
        tiles: None,
    };
    write(&bundle, out)?;
    Ok(report)
}

/// The name of the ski area `area` in `ski_areas`, or why it has none.
fn area_name(ski_areas: impl BufRead, area: &str) -> Result<String, Error> {
    let fail = |reason: &str| Error {
        reason: format!("the ski area {area} {reason}"),
    };
    let (mut found, mut twice) = (None, false);
    read("ski areas", ski_areas, |feature| {
        if feature.id().is_ok_and(|id| id == area) {
            let name = text(feature.text("name").ok().flatten());
            twice |= found.replace(name).is_some();
        }
    })?;
    let found = found.ok_or_else(|| Error {
        reason: format!("no ski area {area} in the ski areas"),
    })?;
    if twice {
        return Err(fail("is twice in the ski areas"));
    }
    found.ok_or_else(|| fail("has no name"))
}

/// The box around the lines of the runs and lifts: west, south, east, north.
fn bbox(runs: &[Run], lifts: &[Lift]) -> [f64; 4] {
    let lines = runs
        .iter()
        .flat_map(|run| run.segments.iter().flat_map(|s| &s.line))
        .chain(lifts.iter().flat_map(|l| &l.line));
    let start = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    lines.fold(start, |[west, south, east, north], p| {
        [
            west.min(p.lon),
            south.min(p.lat),
            east.max(p.lon),
            north.max(p.lat),
        ]
    })
}

/// Writes the bundle to `out`, then a line break, once the core has reread it: nothing is written
/// when the core refuses it. An error of `out` may leave the start of the bundle in it.
fn write(bundle: &Bundle, mut out: impl Write) -> Result<(), Error> {
    let mut bytes = Vec::new();
    let written = bundle.serialize(&mut serde_json::Serializer::with_formatter(
        &mut bytes,
        Lines(0),
    ));
    written.map_err(|error| Error {
        reason: format!("the bundle could not be written: {error}"),
    })?;
    bytes.push(b'\n');
    // The core rereads the bytes: a bundle it refuses is not written (pipeline/CLAUDE.md).
    schuss_core::open_bundle(&bytes).map_err(|error| Error {
        reason: format!("the core refuses the bundle: {error:?}"),
    })?;
    out.write_all(&bytes)
        .and_then(|()| out.flush())
        .map_err(|error| Error {
            reason: format!("the bundle could not be written: {error}"),
        })
}

/// The bundle, in the order of `contracts/bundle.schema.json`. A field that the pipeline does
/// not fill yet is `None`, written `null`.
#[derive(Serialize)]
struct Bundle<'a> {
    format: &'a str,
    format_version: u32,
    generated_at: &'a str,
    license: &'a str,
    attribution: &'a str,
    resort: Resort<'a>,
    nodes: Vec<Node>,
    runs: Vec<Run>,
    lifts: Vec<Lift>,
    pois: [(); 0],
    tiles: Option<()>,
}

/// The resort of a bundle.
#[derive(Serialize)]
struct Resort<'a> {
    id: &'a str,
    name: String,
    country: &'a str,
    timezone: &'a str,
    emergency_number: &'a str,
    difficulty_convention: &'a str,
    bbox: [f64; 4],
    website: Option<()>,
}

/// A node of a bundle.
#[derive(Serialize)]
struct Node {
    id: String,
    lon: f64,
    lat: f64,
    ele: Option<f64>,
    name: Option<()>,
}

/// A run of a bundle.
#[derive(Serialize)]
struct Run {
    id: String,
    name: Option<String>,
    r#ref: Option<String>,
    kind: &'static str,
    difficulty: Option<&'static str>,
    segments: Vec<Segment>,
}

/// A segment of a run.
#[derive(Serialize)]
struct Segment {
    from: String,
    to: String,
    line: Vec<Pos>,
}

/// A lift of a bundle.
#[derive(Serialize)]
struct Lift {
    id: String,
    name: Option<String>,
    r#ref: Option<String>,
    kind: &'static str,
    from: String,
    to: String,
    line: Vec<Pos>,
    allows_descent: bool,
    occupancy: Option<u64>,
    duration_s: Option<f64>,
    bubble: Option<bool>,
    heated: Option<bool>,
    opening_hours: Option<()>,
}

/// Reads the features of `input`, the `what` of `OpenSkiMap`.
fn read(what: &str, input: impl BufRead, each: impl FnMut(Feature)) -> Result<(), Error> {
    geojson::features(input, each).map_err(|error| Error {
        reason: format!("the {what}: {error}"),
    })
}

/// A run or a lift of `OpenSkiMap` and its line, or why it is left out.
type Member<T> = Result<(T, Vec<Pos>), String>;

/// The features of `input` that belong to the ski area `area`, by id, each converted or with why
/// it is left out; `others` counts the other features.
fn members<T>(
    what: &str,
    input: impl BufRead,
    area: &str,
    others: &mut usize,
    convert: fn(String, &Feature) -> Member<T>,
) -> Result<BTreeMap<String, Member<T>>, Error> {
    let mut members = BTreeMap::new();
    read(what, input, |feature| {
        if !feature.belongs_to(area) {
            *others += 1;
            return;
        }
        let (id, member) = match feature.id() {
            Ok(id) if is_id(id) => (id.to_owned(), convert(id.to_owned(), &feature)),
            Ok(id) => (
                id.to_owned(),
                Err("its id is not an id of the bundle".to_owned()),
            ),
            Err(json) => (json, Err("its id is not a text".to_owned())),
        };
        match members.entry(id) {
            Entry::Vacant(entry) => {
                entry.insert(member);
            }
            Entry::Occupied(mut entry) => {
                *entry.get_mut() = Err("its id is twice in the input".to_owned());
            }
        }
    })?;
    Ok(members)
}

/// The members that are not left out; the others go to `left_out`, as `("<what> <id>", why)`.
fn keep<T>(
    what: &str,
    members: BTreeMap<String, Result<T, String>>,
    left_out: &mut Vec<(String, String)>,
) -> Vec<T> {
    let mut kept = Vec::new();
    for (id, member) in members {
        match member {
            Ok(member) => kept.push(member),
            Err(why) => left_out.push((format!("{what} {id}"), why)),
        }
    }
    kept
}

/// The run `id` of `OpenSkiMap` and its line, or why it is left out.
fn run(id: String, feature: &Feature) -> Member<Run> {
    operating(feature)?;
    let uses = feature.texts("uses")?;
    let kind = RUN_KINDS.into_iter().find(|kind| uses.contains(kind));
    let kind = kind.ok_or("none of its uses is a kind of run of the bundle")?;
    let line = line(feature.geometry())?;
    let climb = line[line.len() - 1]
        .ele
        .zip(line[0].ele)
        .map_or(0.0, |(end, start)| end - start);
    if matches!(kind, "downhill" | "connection") && climb > MAX_CLIMB {
        return Err(format!("it climbs {climb} m, so it is no descent"));
    }
    let difficulty = feature.text("difficulty")?;
    let difficulty = DIFFICULTIES.into_iter().find(|&d| difficulty == Some(d));
    let (name, r#ref) = (text(feature.text("name")?), text(feature.text("ref")?));
    Ok((
        Run {
            id,
            name,
            r#ref,
            kind,
            difficulty,
            segments: Vec::new(),
        },
        line,
    ))
}

/// The lift `id` of `OpenSkiMap` and its line, from its bottom to its top, or why it is left out.
fn lift(id: String, feature: &Feature) -> Member<Lift> {
    operating(feature)?;
    let mut line = line(feature.geometry())?;
    // A lift drawn down goes up. Without both elevations, or with equal ones, its direction is
    // unknown: it goes as drawn, as OpenStreetMap draws lifts.
    if line[0]
        .ele
        .zip(line[line.len() - 1].ele)
        .is_some_and(|(start, end)| start > end)
    {
        line.reverse();
    }
    let kind = match feature.text("liftType")? {
        Some("t-bar") => "t_bar",
        Some("j-bar") => "j_bar",
        other => LIFT_KINDS
            .into_iter()
            .find(|&kind| other == Some(kind))
            .unwrap_or("other"),
    };
    let lift = Lift {
        id,
        // Only a lift that OpenStreetMap says is not one-way may be ridden down.
        allows_descent: feature.boolean("oneway")? == Some(false),
        occupancy: feature
            .number("occupancy")?
            .and_then(serde_json::Number::as_u64)
            .filter(|n| (1..=500).contains(n)),
        duration_s: feature
            .number("duration")?
            .and_then(serde_json::Number::as_f64)
            .filter(|&duration| duration > 0.0),
        bubble: feature.boolean("bubble")?,
        heated: feature.boolean("heating")?,
        name: text(feature.text("name")?),
        r#ref: text(feature.text("ref")?),
        kind,
        from: String::new(),
        to: String::new(),
        line: Vec::new(),
        opening_hours: None,
    };
    Ok((lift, line))
}

/// Why a run or a lift that is not operating is left out.
fn operating(feature: &Feature) -> Result<(), String> {
    match feature.text("status")? {
        Some("operating") => Ok(()),
        status => Err(format!("its status is {}", status.unwrap_or("unknown"))),
    }
}

/// The line of a `GeoJSON` geometry, or why it has none the bundle can take.
fn line(geometry: &Value) -> Result<Vec<Pos>, String> {
    let one = || "its geometry is not one line".to_owned();
    let coordinates = match (geometry.get("type"), geometry.get("coordinates")) {
        (Some(kind), Some(Value::Array(line))) if kind == "LineString" => line,
        (Some(kind), Some(Value::Array(lines)))
            if kind == "MultiLineString" && lines.len() == 1 =>
        {
            lines[0].as_array().ok_or_else(one)?
        }
        _ => return Err(one()),
    };
    let within = |value: f64, min: f64, max: f64| (min..=max).contains(&value);
    let mut line = Vec::new();
    for position in coordinates {
        let numbers: Option<Vec<f64>> = position
            .as_array()
            .filter(|numbers| (2..=3).contains(&numbers.len()))
            .and_then(|numbers| numbers.iter().map(Value::as_f64).collect());
        let numbers = numbers.ok_or("a position is not two or three numbers")?;
        let (lon, lat, ele) = (numbers[0], numbers[1], numbers.get(2).copied());
        if !(within(lon, -180.0, 180.0)
            && within(lat, -90.0, 90.0)
            && ele.is_none_or(|e| within(e, -500.0, 9000.0)))
        {
            return Err("a position is out of range".to_owned());
        }
        line.push(Pos { lon, lat, ele });
    }
    if line.len() < 2 {
        return Err("its line has fewer than two positions".to_owned());
    }
    Ok(line)
}

/// A text of `OpenSkiMap` as the bundle shows it: without the spaces of ECMA-262 `\s` around it,
/// U+FEFF included, or `None` when nothing is left or it holds a control character.
fn text(text: Option<&str>) -> Option<String> {
    let text = text?
        .trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
        .to_owned();
    (!text.is_empty() && !text.contains(char::is_control)).then_some(text)
}

/// Whether `id` is an id of the bundle: at most 128 lower-case letters and digits, separated by
/// one `.`, `_` or `-`.
fn is_id(id: &str) -> bool {
    let part = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    };
    id.len() <= 128 && id.split(['.', '_', '-']).all(part)
}

/// Why `options` would make a bundle that breaks the contract, if they would.
fn check(options: &Options) -> Result<(), Error> {
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let country = options.country;
    let number = options.emergency_number;
    let fields = [
        ("area", options.area, is_id(options.area)),
        (
            "country",
            country,
            country.len() == 2 && country.bytes().all(|b| b.is_ascii_uppercase()),
        ),
        ("timezone", options.timezone, is_timezone(options.timezone)),
        (
            "emergency number",
            number,
            (2..=6).contains(&number.len()) && digits(number),
        ),
        (
            "difficulty convention",
            options.difficulty_convention,
            ["europe", "north_america", "japan"].contains(&options.difficulty_convention),
        ),
        (
            "time",
            options.generated_at,
            is_utc_time(options.generated_at),
        ),
    ];
    match fields.into_iter().find(|field| !field.2) {
        Some((what, value, _)) => Err(Error {
            reason: format!("the {what} {value:?} breaks the contract"),
        }),
        None => Ok(()),
    }
}

/// Whether `zone` has the syntax of an IANA time zone in the contract.
fn is_timezone(zone: &str) -> bool {
    let mut parts = zone.split('/');
    let area = parts.next().unwrap_or_default();
    let name = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_+-".contains(&b))
    };
    zone == "UTC"
        || (area.starts_with(|c: char| c.is_ascii_uppercase())
            && area.bytes().all(|b| b.is_ascii_alphabetic() || b == b'_')
            && zone.contains('/')
            && parts.all(name))
}

/// Whether `time` is a time of the calendar in UTC, `YYYY-MM-DDTHH:MM:SSZ`.
fn is_utc_time(time: &str) -> bool {
    let number = |at: usize, digits: usize| {
        let text = time
            .get(at..at + digits)
            .filter(|text| text.bytes().all(|b| b.is_ascii_digit()))?;
        text.parse::<usize>().ok()
    };
    let separators = [
        (4, b'-'),
        (7, b'-'),
        (10, b'T'),
        (13, b':'),
        (16, b':'),
        (19, b'Z'),
    ];
    let shape = time.len() == 20 && separators.iter().all(|&(at, b)| time.as_bytes()[at] == b);
    let fields = (
        number(0, 4),
        number(5, 2),
        number(8, 2),
        number(11, 2),
        number(14, 2),
        number(17, 2),
    );
    let (Some(year), Some(month), Some(day), Some(hour), Some(minute), Some(second)) = fields
    else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = [
        31,
        28 + usize::from(leap),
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
    shape
        && (1..=12).contains(&month)
        && (1..=days[month - 1]).contains(&day)
        && hour < 24
        && minute < 60
        && second < 60
}

/// The layout of a bundle: each key of the root and each item of its lists on a line of its
/// own, so that a diff of two bundles shows which node, run or lift changed.
struct Lines(usize);

impl serde_json::ser::Formatter for Lines {
    fn begin_object<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.0 += 1;
        writer.write_all(b"{")
    }

    fn end_object<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.0 -= 1;
        writer.write_all(b"}")
    }

    fn begin_array<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.0 += 1;
        writer.write_all(b"[")
    }

    fn end_array<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.0 -= 1;
        writer.write_all(b"]")
    }

    fn begin_object_key<W: ?Sized + Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        separate(writer, first, self.0 == 1)
    }

    fn begin_array_value<W: ?Sized + Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        separate(writer, first, self.0 == 2)
    }
}

/// Writes the comma before an item that is not the first, then a line break before an item on a
/// line of its own.
fn separate<W: ?Sized + Write>(writer: &mut W, first: bool, own_line: bool) -> io::Result<()> {
    writer.write_all(if first { b"" } else { b"," })?;
    writer.write_all(if own_line { b"\n" } else { b"" })
}

#[cfg(test)]
mod tests {
    use super::{Bundle, Lift, Node, Pos, Resort, write};

    /// A bundle of one gondola, from the node `n-1` up to the node `to`, along its line.
    fn one_lift(to: &str) -> Bundle<'static> {
        let node = |id: &str, lat: f64| Node {
            id: id.to_owned(),
            lon: 6.9,
            lat,
            ele: None,
            name: None,
        };
        let nodes = vec![node("n-1", 45.3), node("n-2", 45.31)];
        let line = [45.3, if to == "n-1" { 45.3 } else { 45.31 }].map(|lat| Pos {
            lon: 6.9,
            lat,
            ele: None,
        });
        Bundle {
            format: "schuss.bundle",
            format_version: 1,
            generated_at: "2026-12-16T00:00:00Z",
            license: "ODbL-1.0",
            attribution: "OpenSkiMap",
            resort: Resort {
                id: "a1",
                name: "Val".to_owned(),
                country: "FR",
                timezone: "Europe/Paris",
                emergency_number: "112",
                difficulty_convention: "europe",
                bbox: [6.9, 45.3, 6.9, 45.31],
                website: None,
            },
            nodes,
            runs: Vec::new(),
            lifts: vec![Lift {
                id: "l".to_owned(),
                name: None,
                r#ref: None,
                kind: "gondola",
                from: "n-1".to_owned(),
                to: to.to_owned(),
                line: line.to_vec(),
                allows_descent: false,
                occupancy: None,
                duration_s: None,
                bubble: None,
                heated: None,
                opening_hours: None,
            }],
            pois: [],
            tiles: None,
        }
    }

    #[test]
    fn a_bundle_that_the_core_refuses_is_not_written_and_one_it_reads_is() {
        // A lift from a node to itself breaks a rule between fields (contracts/README.md).
        let mut out = Vec::new();
        let refused = write(&one_lift("n-1"), &mut out).unwrap_err().reason;
        assert!(
            refused.starts_with("the core refuses the bundle: "),
            "{refused}"
        );
        assert!(
            refused.contains("a lift from a node to itself"),
            "{refused}"
        );
        assert_eq!(out, b"");
        write(&one_lift("n-2"), &mut out).unwrap();
        assert!(schuss_core::open_bundle(&out).is_ok());
    }
}
