//! A resort bundle, as API 1 of `contracts/schuss.udl` gives it: `open_bundle` reads the bytes of
//! its file in the order of `contracts/README.md`, and stops at the first error.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::connectivity::{Connectivity, connectivity};
use crate::json::{self, Value};
use crate::schema::{self, Bundle, Edge, Position};

/// The `format` of every bundle.
const FORMAT: &str = "schuss.bundle";

/// The `format_version` that this core reads.
const FORMAT_VERSION: u32 = 1;

/// Why a bundle could not be read: `BundleError` of the API. The apps show the text
/// `bundle.error.<variant in snake_case>` of `strings/fr.json`; `reason` is for the logs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BundleError {
    /// Not JSON, not a Schuss bundle, or a bundle that does not follow its schema.
    Malformed {
        /// Why, for the logs, in English.
        reason: String,
    },
    /// A `format_version` this core does not read: the app needs an update.
    UnsupportedVersion {
        /// The `format_version` of the bundle.
        found: u32,
    },
    /// A bundle that follows its schema but breaks a rule between fields.
    Inconsistent {
        /// Why, for the logs, in English.
        reason: String,
    },
}

/// How the resort's country shows run difficulty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DifficultyConvention {
    /// Green, blue, red, black.
    Europe,
    /// Green circle, blue square, black diamond, double black diamond.
    NorthAmerica,
    /// The convention of Japan.
    Japan,
}

/// West, south, east and north, in degrees; it never crosses the antimeridian.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBox {
    /// Degrees of longitude.
    pub west: f64,
    /// Degrees of latitude.
    pub south: f64,
    /// Degrees of longitude.
    pub east: f64,
    /// Degrees of latitude.
    pub north: f64,
}

/// The resort as the bundle describes it, with what the apps need before showing its map.
#[derive(Debug, Clone, PartialEq)]
pub struct ResortSummary {
    /// The id of the resort.
    pub id: String,
    /// Its name, shown as is.
    pub name: String,
    /// ISO 3166-1 alpha-2.
    pub country: String,
    /// IANA time zone, for opening hours and the last lift.
    pub timezone: String,
    /// The number to call for help, as dialled.
    pub emergency_number: String,
    /// How the country shows run difficulty.
    pub difficulty_convention: DifficultyConvention,
    /// Around every node, line position and place.
    pub bbox: BoundingBox,
    /// http or https, with a domain name; `None` when unknown.
    pub website: Option<String>,
    /// The credit line to show on the map, as is.
    pub attribution: String,
    /// Every run, whatever its kind.
    pub runs: u32,
    /// Every lift.
    pub lifts: u32,
    /// Every place.
    pub pois: u32,
}

/// A bundle the core has read and checked. Nothing changes it once read.
#[derive(Debug)]
pub struct Resort {
    summary: ResortSummary,
    connectivity: Connectivity,
}

impl Resort {
    /// The resort as the bundle describes it.
    #[must_use]
    pub fn summary(&self) -> ResortSummary {
        self.summary.clone()
    }

    /// Which runs and lifts a skier can take and come back from (`docs/specs/connexite.md`).
    #[must_use]
    pub fn connectivity(&self) -> Connectivity {
        self.connectivity.clone()
    }
}

/// Reads a resort bundle (`contracts/bundle.schema.json`, format 1) from the bytes of its JSON
/// file, in the order of `contracts/README.md`: the JSON, its `format` and `format_version`, the
/// schema, then the rules between fields. It stops at the first error.
///
/// # Errors
///
/// [`BundleError::UnsupportedVersion`] for a Schuss bundle of another `format_version`, whatever
/// the rest of its file says; [`BundleError::Inconsistent`] for a bundle that follows its schema
/// but breaks a rule between fields; [`BundleError::Malformed`] for anything else.
pub fn open_bundle(data: &[u8]) -> Result<Resort, BundleError> {
    let malformed = |reason| BundleError::Malformed { reason };
    let document = json::parse(data).map_err(malformed)?;
    let found = format_version(&document).map_err(malformed)?;
    if found != FORMAT_VERSION {
        return Err(BundleError::UnsupportedVersion { found });
    }
    let bundle = schema::read(&document).map_err(malformed)?;
    check_rules(&bundle).map_err(|reason| BundleError::Inconsistent { reason })?;
    Ok(Resort {
        connectivity: connectivity(&bundle),
        summary: bundle.summary,
    })
}

/// The `format_version` of a document that is a Schuss bundle: steps 1 and 2 of the reading. The
/// document is an object whose `format` is `schuss.bundle`, and its `format_version` an integer
/// from 0 to 4 294 967 295 written with digits only.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "an integer from 0 to u32::MAX"
)]
fn format_version(document: &Value) -> Result<u32, String> {
    let not_a_bundle = || String::from("not a Schuss bundle");
    let Value::Object(members) = document else {
        return Err(not_a_bundle());
    };
    if !matches!(members.get("format"), Some(Value::String(format)) if format == FORMAT) {
        return Err(not_a_bundle());
    }
    match members.get("format_version") {
        Some(Value::Number(number))
            if number.integer && (0.0..=f64::from(u32::MAX)).contains(&number.value) =>
        {
            Ok(number.value as u32)
        }
        _ => Err(String::from(
            "format_version is not an integer from 0 to 4294967295, written with digits only",
        )),
    }
}

/// Step 5 of the reading: the rules between fields of `contracts/README.md`, which the schema
/// cannot say. The first rule that `bundle` breaks, for the logs.
fn check_rules(bundle: &Bundle) -> Result<(), String> {
    unique("nodes", bundle.nodes.iter().map(|(id, _)| id))?;
    unique("runs", bundle.runs.iter().map(|(id, _, _)| id))?;
    unique("lifts", bundle.lifts.iter().map(|(id, _, _)| id))?;
    unique("pois", bundle.pois.iter().map(|poi| &poi.id))?;
    let nodes: BTreeMap<&str, Position> = bundle
        .nodes
        .iter()
        .map(|(id, position)| (id.as_str(), *position))
        .collect();
    let segments = bundle
        .runs
        .iter()
        .flat_map(|(id, _, segments)| segments.iter().map(move |segment| (id, segment)));
    let lifts = bundle.lifts.iter().map(|(id, lift, _)| (id, lift));
    let edges: Vec<(&String, &Edge)> = segments.chain(lifts).collect();
    for (id, edge) in &edges {
        for (end, position) in [
            (&edge.from, edge.line.first()),
            (&edge.to, edge.line.last()),
        ] {
            match nodes.get(end.as_str()) {
                None => return Err(format!("{id}: no node {end}")),
                Some(node) if Some(node) != position => {
                    return Err(format!("{id}: its line is not on the node {end}"));
                }
                Some(_) => {}
            }
        }
    }
    if let Some((id, _, _)) = bundle
        .lifts
        .iter()
        .find(|(_, lift, _)| lift.from == lift.to)
    {
        return Err(format!("{id}: a lift from a node to itself"));
    }
    let lost = |poi: &&schema::Poi| {
        poi.node
            .as_ref()
            .is_some_and(|node| !nodes.contains_key(node.as_str()))
    };
    if let Some(poi) = bundle.pois.iter().find(lost) {
        return Err(format!("{}: no node {:?}", poi.id, poi.node));
    }
    let BoundingBox {
        west,
        south,
        east,
        north,
    } = bundle.summary.bbox;
    if west > east || south > north {
        return Err(String::from("the bbox is inverted"));
    }
    let lines = edges.iter().flat_map(|(_, edge)| &edge.line);
    let places = bundle.pois.iter().map(|poi| (poi.lon, poi.lat));
    let mut points = nodes
        .values()
        .chain(lines)
        .map(|&(lon, lat, _)| (lon, lat))
        .chain(places);
    let outside =
        |(lon, lat): &(f64, f64)| !(west..=east).contains(lon) || !(south..=north).contains(lat);
    if let Some((lon, lat)) = points.find(outside) {
        return Err(format!("the bbox leaves out {lon}, {lat}"));
    }
    match bundle.zooms {
        Some((min, max)) if min > max => Err(String::from("tiles: min_zoom above max_zoom")),
        _ => Ok(()),
    }
}

/// The id of `list` that comes twice, if one does.
fn unique<'a>(list: &str, ids: impl Iterator<Item = &'a String>) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(format!("{list}: {id} twice"));
        }
    }
    Ok(())
}
