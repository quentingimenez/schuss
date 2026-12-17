//! Step 4 of the reading of a bundle: it follows `contracts/bundle.schema.json`, format 1. Every
//! object is closed and has all its properties, every string its pattern and format
//! (`crate::formats`), every number its bounds, and an integer is written with digits only. The
//! reading keeps what the summary and the rules between fields need.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::bundle::{BoundingBox, DifficultyConvention, ResortSummary};
use crate::formats;
use crate::json::{Value, shown};

/// A position: longitude, latitude and elevation.
pub(crate) type Position = (f64, f64, Option<f64>);

/// What the reading keeps of a bundle that follows its schema.
pub(crate) struct Bundle {
    pub(crate) summary: ResortSummary,
    /// The id and the position of each node.
    pub(crate) nodes: Vec<(String, Position)>,
    pub(crate) runs: Vec<Run>,
    /// The id of each lift, with its ends and its line, and whether it allows descent.
    pub(crate) lifts: Vec<(String, Edge, bool)>,
    pub(crate) pois: Vec<Poi>,
    /// `min_zoom` and `max_zoom` of the tiles, if any.
    pub(crate) zooms: Option<(f64, f64)>,
}

/// A run: its id, its kind as the bundle writes it (`downhill`, `nordic`…) and its segments.
pub(crate) struct Run {
    pub(crate) id: String,
    pub(crate) kind: String,
    pub(crate) segments: Vec<Edge>,
}

/// A segment of a run, or a lift: from the node `from` to the node `to`, along `line`.
pub(crate) struct Edge {
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) line: Vec<Position>,
}

/// A place: where it is, and the node to route to, if any.
pub(crate) struct Poi {
    pub(crate) id: String,
    pub(crate) lon: f64,
    pub(crate) lat: f64,
    pub(crate) node: Option<String>,
}

const RUN_KINDS: [&str; 8] = [
    "downhill",
    "nordic",
    "skitour",
    "sled",
    "snow_park",
    "hike",
    "playground",
    "connection",
];

const DIFFICULTIES: [&str; 7] = [
    "novice",
    "easy",
    "intermediate",
    "advanced",
    "expert",
    "freeride",
    "extreme",
];

const LIFT_KINDS: [&str; 12] = [
    "cable_car",
    "gondola",
    "mixed_lift",
    "chair_lift",
    "drag_lift",
    "t_bar",
    "j_bar",
    "platter",
    "rope_tow",
    "magic_carpet",
    "funicular",
    "other",
];

const POI_KINDS: [&str; 14] = [
    "restaurant",
    "bar",
    "alpine_hut",
    "toilets",
    "first_aid",
    "ticket_office",
    "ski_school",
    "meeting_point",
    "ski_rental",
    "parking",
    "bus_stop",
    "viewpoint",
    "beginner_area",
    "peak",
];

/// The smallest double above 0: `duration_s` is above 0 (`exclusiveMinimum`).
const ABOVE_ZERO: f64 = f64::from_bits(1);

/// The most `bytes` of the tiles: 2^53 − 1, the largest integer whose double is exact.
const MAX_BYTES: f64 = 9_007_199_254_740_991.0;

/// Reads the bundle `document`, whose `format` and `format_version` are checked already, or says
/// where it leaves its schema, as a JSON pointer.
pub(crate) fn read(document: &Value) -> Result<Bundle, String> {
    let root = Object::new(
        document,
        &[
            "format",
            "format_version",
            "generated_at",
            "license",
            "attribution",
            "resort",
            "nodes",
            "runs",
            "lifts",
            "pois",
            "tiles",
        ],
    )?;
    root.get("generated_at", |v| string(v, formats::is_date_time))?;
    root.get("license", |v| one_of(v, &["ODbL-1.0"]))?;
    let attribution = root.get("attribution", text)?;
    let nodes = root.get("nodes", |v| list(v, 0, node))?;
    let runs = root.get("runs", |v| list(v, 0, run))?;
    let lifts = root.get("lifts", |v| list(v, 0, lift))?;
    let pois = root.get("pois", |v| list(v, 0, poi))?;
    let zooms = root.get("tiles", |v| nullable(v, tiles))?;
    let counts = [runs.len(), lifts.len(), pois.len()];
    let summary = root.get("resort", |v| resort(v, attribution, counts))?;
    Ok(Bundle {
        summary,
        nodes,
        runs,
        lifts,
        pois,
        zooms,
    })
}

/// An object of the bundle, whose properties are read one by one.
struct Object<'a>(&'a BTreeMap<String, Value>);

impl<'a> Object<'a> {
    /// The object `value`, which has no property but `keys`; `get` says when one of them is
    /// missing.
    fn new(value: &'a Value, keys: &[&str]) -> Result<Self, String> {
        let Value::Object(members) = value else {
            return Err(String::from(": not an object"));
        };
        match members.keys().find(|key| !keys.contains(&key.as_str())) {
            // The key as a token of a JSON pointer (RFC 6901): `~` then `/` escaped.
            Some(key) => {
                let token = key.replace('~', "~0").replace('/', "~1");
                Err(format!("/{}: not in the format", shown(&token)))
            }
            None => Ok(Self(members)),
        }
    }

    /// The property `key`, read by `read`.
    fn get<T>(
        &self,
        key: &str,
        read: impl FnOnce(&'a Value) -> Result<T, String>,
    ) -> Result<T, String> {
        let value = self.0.get(key).ok_or_else(|| format!("/{key}: missing"))?;
        read(value).map_err(|reason| format!("/{key}{reason}"))
    }
}

/// A string that `is` accepts.
fn string(value: &Value, is: fn(&str) -> bool) -> Result<&str, String> {
    match value {
        Value::String(string) if is(string) => Ok(string),
        _ => Err(String::from(": not as its pattern and format write it")),
    }
}

fn text(value: &Value) -> Result<String, String> {
    string(value, formats::is_text).map(String::from)
}

fn id(value: &Value) -> Result<String, String> {
    string(value, formats::is_id).map(String::from)
}

/// One of the strings of `names`.
fn one_of<'a>(value: &'a Value, names: &[&str]) -> Result<&'a str, String> {
    match value {
        Value::String(name) if names.contains(&name.as_str()) => Ok(name),
        _ => Err(String::from(": not one of its values")),
    }
}

fn boolean(value: &Value) -> Result<bool, String> {
    match value {
        Value::Bool(boolean) => Ok(*boolean),
        _ => Err(String::from(": not a boolean")),
    }
}

/// A number from `min` to `max`.
fn number(value: &Value, min: f64, max: f64) -> Result<f64, String> {
    match value {
        Value::Number(n) if (min..=max).contains(&n.value) => Ok(n.value),
        _ => Err(format!(": not a number from {min} to {max}")),
    }
}

/// An integer from `min` to `max`, written with digits only.
fn integer(value: &Value, min: f64, max: f64) -> Result<f64, String> {
    match value {
        Value::Number(n) if n.integer => number(value, min, max),
        _ => Err(String::from(": not an integer written with digits only")),
    }
}

/// `null`, or what `read` reads.
fn nullable<'a, T>(
    value: &'a Value,
    read: impl FnOnce(&'a Value) -> Result<T, String>,
) -> Result<Option<T>, String> {
    match value {
        Value::Null => Ok(None),
        _ => read(value).map(Some),
    }
}

/// An array of `min` items or more, each one read by `read`.
fn list<'a, T>(
    value: &'a Value,
    min: usize,
    read: impl Fn(&'a Value) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    let Value::Array(items) = value else {
        return Err(String::from(": not an array"));
    };
    if items.len() < min {
        return Err(format!(": fewer than {min} items"));
    }
    let item = |(index, item)| read(item).map_err(|reason| format!("/{index}{reason}"));
    items.iter().enumerate().map(item).collect()
}

/// An array of exactly `N` items.
fn items<const N: usize>(value: &Value) -> Result<&[Value; N], String> {
    match value {
        Value::Array(items) => items
            .as_slice()
            .try_into()
            .map_err(|_| format!(": not {N} items")),
        _ => Err(String::from(": not an array")),
    }
}

fn longitude(value: &Value) -> Result<f64, String> {
    number(value, -180.0, 180.0)
}

fn latitude(value: &Value) -> Result<f64, String> {
    number(value, -90.0, 90.0)
}

fn elevation(value: &Value) -> Result<Option<f64>, String> {
    nullable(value, |value| number(value, -500.0, 9000.0))
}

fn position(value: &Value) -> Result<Position, String> {
    let [lon, lat, ele] = items(value)?;
    Ok((longitude(lon)?, latitude(lat)?, elevation(ele)?))
}

fn resort(
    value: &Value,
    attribution: String,
    [runs, lifts, pois]: [usize; 3],
) -> Result<ResortSummary, String> {
    let resort = Object::new(
        value,
        &[
            "id",
            "name",
            "country",
            "timezone",
            "emergency_number",
            "difficulty_convention",
            "bbox",
            "website",
        ],
    )?;
    let conventions = ["europe", "north_america", "japan"];
    let difficulty_convention =
        match resort.get("difficulty_convention", |v| one_of(v, &conventions))? {
            "europe" => DifficultyConvention::Europe,
            "japan" => DifficultyConvention::Japan,
            _ => DifficultyConvention::NorthAmerica,
        };
    let bbox = resort.get("bbox", |v| {
        let [west, south, east, north] = items(v)?;
        Ok(BoundingBox {
            west: longitude(west)?,
            south: latitude(south)?,
            east: longitude(east)?,
            north: latitude(north)?,
        })
    })?;
    let website = |v| nullable(v, |v| string(v, formats::is_website).map(String::from));
    Ok(ResortSummary {
        id: resort.get("id", id)?,
        name: resort.get("name", text)?,
        country: resort
            .get("country", |v| string(v, formats::is_country))?
            .into(),
        timezone: resort
            .get("timezone", |v| string(v, formats::is_timezone))?
            .into(),
        emergency_number: resort
            .get("emergency_number", |v| {
                string(v, formats::is_emergency_number)
            })?
            .into(),
        difficulty_convention,
        bbox,
        website: resort.get("website", website)?,
        attribution,
        runs: count(runs),
        lifts: count(lifts),
        pois: count(pois),
    })
}

/// A number of items, as the API counts them: no bundle that fits in memory has more.
pub(crate) fn count(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

fn node(value: &Value) -> Result<(String, Position), String> {
    let node = Object::new(value, &["id", "lon", "lat", "ele", "name"])?;
    node.get("name", |v| nullable(v, text))?;
    let position = (
        node.get("lon", longitude)?,
        node.get("lat", latitude)?,
        node.get("ele", elevation)?,
    );
    Ok((node.get("id", id)?, position))
}

fn run(value: &Value) -> Result<Run, String> {
    let run = Object::new(
        value,
        &["id", "name", "ref", "kind", "difficulty", "segments"],
    )?;
    run.get("name", |v| nullable(v, text))?;
    run.get("ref", |v| nullable(v, text))?;
    let kind = run.get("kind", |v| one_of(v, &RUN_KINDS))?.into();
    run.get("difficulty", |v| nullable(v, |v| one_of(v, &DIFFICULTIES)))?;
    let segment = |v| edge(&Object::new(v, &["from", "to", "line"])?);
    let segments = run.get("segments", |v| list(v, 1, segment))?;
    Ok(Run {
        id: run.get("id", id)?,
        kind,
        segments,
    })
}

/// The ends and the line of a segment or a lift.
fn edge(edge: &Object) -> Result<Edge, String> {
    Ok(Edge {
        from: edge.get("from", id)?,
        to: edge.get("to", id)?,
        line: edge.get("line", |v| list(v, 2, position))?,
    })
}

fn lift(value: &Value) -> Result<(String, Edge, bool), String> {
    let lift = Object::new(
        value,
        &[
            "id",
            "name",
            "ref",
            "kind",
            "from",
            "to",
            "line",
            "allows_descent",
            "occupancy",
            "duration_s",
            "bubble",
            "heated",
            "opening_hours",
        ],
    )?;
    lift.get("name", |v| nullable(v, text))?;
    lift.get("ref", |v| nullable(v, text))?;
    lift.get("kind", |v| one_of(v, &LIFT_KINDS))?;
    let allows_descent = lift.get("allows_descent", boolean)?;
    lift.get("occupancy", |v| nullable(v, |v| integer(v, 1.0, 500.0)))?;
    lift.get("duration_s", |v| {
        nullable(v, |v| number(v, ABOVE_ZERO, f64::MAX))
    })?;
    lift.get("bubble", |v| nullable(v, boolean))?;
    lift.get("heated", |v| nullable(v, boolean))?;
    lift.get("opening_hours", |v| nullable(v, text))?;
    Ok((lift.get("id", id)?, edge(&lift)?, allows_descent))
}

fn poi(value: &Value) -> Result<Poi, String> {
    let poi = Object::new(
        value,
        &[
            "id",
            "kind",
            "name",
            "lon",
            "lat",
            "ele",
            "node",
            "opening_hours",
        ],
    )?;
    poi.get("kind", |v| one_of(v, &POI_KINDS))?;
    poi.get("name", |v| nullable(v, text))?;
    poi.get("ele", elevation)?;
    poi.get("opening_hours", |v| nullable(v, text))?;
    Ok(Poi {
        id: poi.get("id", id)?,
        lon: poi.get("lon", longitude)?,
        lat: poi.get("lat", latitude)?,
        node: poi.get("node", |v| nullable(v, id))?,
    })
}

/// The zooms of the tiles, once their file and digest are checked.
fn tiles(value: &Value) -> Result<(f64, f64), String> {
    let tiles = Object::new(value, &["path", "bytes", "sha256", "min_zoom", "max_zoom"])?;
    tiles.get("path", |v| string(v, formats::is_tile_file))?;
    tiles.get("bytes", |v| integer(v, 1.0, MAX_BYTES))?;
    tiles.get("sha256", |v| string(v, formats::is_sha256))?;
    let zoom = |v| integer(v, 0.0, 22.0);
    Ok((tiles.get("min_zoom", zoom)?, tiles.get("max_zoom", zoom)?))
}
