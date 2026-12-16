//! A resort bundle, as API 1 of `contracts/schuss.udl` gives it: `open_bundle` reads the bytes of
//! its file in the order of `contracts/README.md`, and stops at the first error.

use alloc::string::String;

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
}

impl Resort {
    /// The resort as the bundle describes it.
    #[must_use]
    pub fn summary(&self) -> ResortSummary {
        self.summary.clone()
    }
}

/// Reads a resort bundle (`contracts/bundle.schema.json`, format 1) from the bytes of its JSON
/// file. Not yet: it refuses every one.
///
/// # Errors
///
/// [`BundleError::Malformed`], whatever the bytes.
pub fn open_bundle(data: &[u8]) -> Result<Resort, BundleError> {
    let _ = data;
    Err(BundleError::Malformed {
        reason: String::from("the core cannot read bundles yet"),
    })
}
