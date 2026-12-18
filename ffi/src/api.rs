//! The API of `contracts/schuss.udl`, re-exported at the root of the crate for the scaffolding.

#![forbid(unsafe_code)]

use std::fmt;
use std::sync::Arc;

/// The version of the core library (its `Cargo.toml`).
#[must_use]
pub fn core_version() -> String {
    schuss_core::core_version().to_owned()
}

/// Reads a resort bundle from the bytes of its JSON file, as the core does.
///
/// # Errors
///
/// Why the bundle could not be read.
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI gives `bytes` as an owned Vec<u8>"
)]
pub fn open_bundle(data: Vec<u8>) -> Result<Arc<Resort>, BundleError> {
    let core = schuss_core::open_bundle(&data)?;
    Ok(Arc::new(Resort { core }))
}

/// Why a bundle could not be read: `BundleError` of the UDL. Its text (`Display`) is for the
/// logs, in English; the apps show the text of its variant from `strings/fr.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BundleError {
    /// Not JSON, not a Schuss bundle, or a bundle that does not follow its schema.
    Malformed {
        /// For the logs, in English.
        reason: String,
    },
    /// A `format_version` this core does not read: the app needs an update.
    UnsupportedVersion {
        /// The `format_version` of the bundle.
        found: u32,
    },
    /// A bundle that follows its schema but breaks a rule between fields.
    Inconsistent {
        /// For the logs, in English.
        reason: String,
    },
}

impl fmt::Display for BundleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed { reason } => write!(f, "malformed bundle: {reason}"),
            Self::UnsupportedVersion { found } => {
                write!(f, "unsupported bundle format version {found}")
            }
            Self::Inconsistent { reason } => write!(f, "inconsistent bundle: {reason}"),
        }
    }
}

impl From<schuss_core::BundleError> for BundleError {
    fn from(error: schuss_core::BundleError) -> Self {
        use schuss_core::BundleError as Core;
        match error {
            Core::Malformed { reason } => Self::Malformed { reason },
            Core::UnsupportedVersion { found } => Self::UnsupportedVersion { found },
            Core::Inconsistent { reason } => Self::Inconsistent { reason },
        }
    }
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

impl From<schuss_core::DifficultyConvention> for DifficultyConvention {
    fn from(convention: schuss_core::DifficultyConvention) -> Self {
        use schuss_core::DifficultyConvention as Core;
        match convention {
            Core::Europe => Self::Europe,
            Core::NorthAmerica => Self::NorthAmerica,
            Core::Japan => Self::Japan,
        }
    }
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

impl From<schuss_core::BoundingBox> for BoundingBox {
    fn from(bbox: schuss_core::BoundingBox) -> Self {
        Self {
            west: bbox.west,
            south: bbox.south,
            east: bbox.east,
            north: bbox.north,
        }
    }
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
    /// IANA time zone.
    pub timezone: String,
    /// The number to call for help, as dialled.
    pub emergency_number: String,
    /// How the country shows run difficulty.
    pub difficulty_convention: DifficultyConvention,
    /// Where the resort is.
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

impl From<schuss_core::ResortSummary> for ResortSummary {
    fn from(summary: schuss_core::ResortSummary) -> Self {
        Self {
            id: summary.id,
            name: summary.name,
            country: summary.country,
            timezone: summary.timezone,
            emergency_number: summary.emergency_number,
            difficulty_convention: summary.difficulty_convention.into(),
            bbox: summary.bbox.into(),
            website: summary.website,
            attribution: summary.attribution,
            runs: summary.runs,
            lifts: summary.lifts,
            pois: summary.pois,
        }
    }
}

/// Which runs and lifts a skier can take and come back from (`docs/specs/connexite.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connectivity {
    /// The runs of the graph: downhill runs and connections.
    pub runs: u32,
    /// The runs that are connected.
    pub connected_runs: u32,
    /// The lifts of the graph.
    pub lifts: u32,
    /// The lifts that are connected.
    pub connected_lifts: u32,
    /// The parts of the graph where a skier can go round with a lift.
    pub areas: u32,
    /// Ids of the runs that are not connected, sorted by their UTF-8 bytes.
    pub unconnected_runs: Vec<String>,
    /// Ids of the lifts that are not connected, sorted by their UTF-8 bytes.
    pub unconnected_lifts: Vec<String>,
}

impl From<schuss_core::Connectivity> for Connectivity {
    fn from(connectivity: schuss_core::Connectivity) -> Self {
        Self {
            runs: connectivity.runs,
            connected_runs: connectivity.connected_runs,
            lifts: connectivity.lifts,
            connected_lifts: connectivity.connected_lifts,
            areas: connectivity.areas,
            unconnected_runs: connectivity.unconnected_runs,
            unconnected_lifts: connectivity.unconnected_lifts,
        }
    }
}

/// A bundle the core has read and checked.
pub struct Resort {
    /// The core's resort.
    core: schuss_core::Resort,
}

impl Resort {
    /// The summary of the resort.
    #[must_use]
    pub fn summary(&self) -> ResortSummary {
        self.core.summary().into()
    }

    /// The connectivity of the resort.
    #[must_use]
    pub fn connectivity(&self) -> Connectivity {
        self.core.connectivity().into()
    }
}
