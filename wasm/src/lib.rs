//! The core of Schuss for the web: the API of `contracts/schuss.udl`, written by hand with
//! wasm-bindgen. `wasm-bindgen --target web` writes its TypeScript declarations, committed in
//! `wasm/bindings/` and checked against the UDL by `ffi/tests/parity.rs`.
//!
//! The names are those that UniFFI gives in Kotlin and Swift: types, enum variants and error
//! variants as in the UDL, functions, methods and fields in lower camel case. Records are classes with readonly
//! fields. `BundleError` is a class too, thrown by `openBundle`: `variant` says which error it is,
//! and the field of each variant (`reason`, `found`) is `undefined` in the others.
//!
//! Each type converts from its counterpart of the core with `From`.
//!
//! On wasm32 a panic aborts the WebAssembly instance, which the web app must then throw away. The
//! core never panics on any input: its fuzz target on `open_bundle` checks that.

use wasm_bindgen::prelude::wasm_bindgen;

/// The version of the core library (its `Cargo.toml`).
#[wasm_bindgen(js_name = coreVersion)]
#[must_use]
pub fn core_version() -> String {
    schuss_core::core_version().to_owned()
}

/// Reads a resort bundle from the bytes of its JSON file, as the core does.
///
/// @throws {BundleError} Why the bundle could not be read.
///
/// # Errors
///
/// Why the bundle could not be read.
#[allow(
    clippy::doc_markdown,
    reason = "`@throws` is a JSDoc tag of the TypeScript declarations, whose type is not code"
)]
#[wasm_bindgen(js_name = openBundle)]
pub fn open_bundle(data: &[u8]) -> Result<Resort, BundleError> {
    let core = schuss_core::open_bundle(data)?;
    Ok(Resort { core })
}

pub use enums::{BundleErrorVariant, DifficultyConvention};

/// The enums of the API, as strings in JavaScript.
mod enums {
    #![allow(
        missing_docs,
        reason = "wasm-bindgen adds to each string enum a hidden variant and conversions, undocumented"
    )]

    use wasm_bindgen::prelude::wasm_bindgen;

    /// Which error a `BundleError` is. The apps show the text `bundle.error.<variant in
    /// snake_case>` of strings/fr.json.
    #[wasm_bindgen]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum BundleErrorVariant {
        /// Not JSON, not a Schuss bundle, or a bundle that does not follow its schema.
        Malformed = "Malformed",
        /// A `format_version` this core does not read: the app needs an update.
        UnsupportedVersion = "UnsupportedVersion",
        /// A bundle that follows its schema but breaks a rule between fields.
        Inconsistent = "Inconsistent",
    }

    /// How the resort's country shows run difficulty.
    #[wasm_bindgen]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum DifficultyConvention {
        /// Green, blue, red, black.
        Europe = "Europe",
        /// Green circle, blue square, black diamond, double black diamond.
        NorthAmerica = "NorthAmerica",
        /// The convention of Japan.
        Japan = "Japan",
    }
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

/// Why a bundle could not be read: `BundleError` of the UDL.
#[wasm_bindgen]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleError {
    variant: BundleErrorVariant,
    reason: Option<String>,
    found: Option<u32>,
}

impl BundleError {
    /// `Malformed`, with its reason, for the logs, in English.
    #[must_use]
    pub fn malformed(reason: String) -> Self {
        Self {
            variant: BundleErrorVariant::Malformed,
            reason: Some(reason),
            found: None,
        }
    }

    /// `UnsupportedVersion`, with the `format_version` of the bundle.
    #[must_use]
    pub fn unsupported_version(found: u32) -> Self {
        Self {
            variant: BundleErrorVariant::UnsupportedVersion,
            reason: None,
            found: Some(found),
        }
    }

    /// `Inconsistent`, with its reason, for the logs, in English.
    #[must_use]
    pub fn inconsistent(reason: String) -> Self {
        Self {
            variant: BundleErrorVariant::Inconsistent,
            reason: Some(reason),
            found: None,
        }
    }
}

impl From<schuss_core::BundleError> for BundleError {
    fn from(error: schuss_core::BundleError) -> Self {
        use schuss_core::BundleError as Core;
        match error {
            Core::Malformed { reason } => Self::malformed(reason),
            Core::UnsupportedVersion { found } => Self::unsupported_version(found),
            Core::Inconsistent { reason } => Self::inconsistent(reason),
        }
    }
}

#[wasm_bindgen]
impl BundleError {
    /// Which error it is.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn variant(&self) -> BundleErrorVariant {
        self.variant
    }

    /// For the logs, in English: set for `Malformed` and `Inconsistent`.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn reason(&self) -> Option<String> {
        self.reason.clone()
    }

    /// The `format_version` of the bundle: set for `UnsupportedVersion`.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn found(&self) -> Option<u32> {
        self.found
    }
}

/// West, south, east and north, in degrees; it never crosses the antimeridian.
#[wasm_bindgen]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBox {
    /// Degrees of longitude.
    #[wasm_bindgen(readonly)]
    pub west: f64,
    /// Degrees of latitude.
    #[wasm_bindgen(readonly)]
    pub south: f64,
    /// Degrees of longitude.
    #[wasm_bindgen(readonly)]
    pub east: f64,
    /// Degrees of latitude.
    #[wasm_bindgen(readonly)]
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
#[wasm_bindgen(getter_with_clone)]
#[derive(Debug, Clone, PartialEq)]
pub struct ResortSummary {
    /// The id of the resort.
    #[wasm_bindgen(readonly)]
    pub id: String,
    /// Its name, shown as is.
    #[wasm_bindgen(readonly)]
    pub name: String,
    /// ISO 3166-1 alpha-2.
    #[wasm_bindgen(readonly)]
    pub country: String,
    /// IANA time zone.
    #[wasm_bindgen(readonly)]
    pub timezone: String,
    /// The number to call for help, as dialled.
    #[wasm_bindgen(readonly, js_name = emergencyNumber)]
    pub emergency_number: String,
    /// How the country shows run difficulty.
    #[wasm_bindgen(readonly, js_name = difficultyConvention)]
    pub difficulty_convention: DifficultyConvention,
    /// Where the resort is.
    #[wasm_bindgen(readonly)]
    pub bbox: BoundingBox,
    /// http or https, with a domain name; `undefined` when unknown.
    #[wasm_bindgen(readonly)]
    pub website: Option<String>,
    /// The credit line to show on the map, as is.
    #[wasm_bindgen(readonly)]
    pub attribution: String,
    /// Every run, whatever its kind.
    #[wasm_bindgen(readonly)]
    pub runs: u32,
    /// Every lift.
    #[wasm_bindgen(readonly)]
    pub lifts: u32,
    /// Every place.
    #[wasm_bindgen(readonly)]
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
#[wasm_bindgen(getter_with_clone)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connectivity {
    /// The runs of the graph: downhill runs and connections.
    #[wasm_bindgen(readonly)]
    pub runs: u32,
    /// The runs that are connected.
    #[wasm_bindgen(readonly, js_name = connectedRuns)]
    pub connected_runs: u32,
    /// The lifts of the graph.
    #[wasm_bindgen(readonly)]
    pub lifts: u32,
    /// The lifts that are connected.
    #[wasm_bindgen(readonly, js_name = connectedLifts)]
    pub connected_lifts: u32,
    /// The parts of the graph where a skier can go round with a lift.
    #[wasm_bindgen(readonly)]
    pub areas: u32,
    /// Ids of the runs that are not connected, sorted by their UTF-8 bytes.
    #[wasm_bindgen(readonly, js_name = unconnectedRuns)]
    pub unconnected_runs: Vec<String>,
    /// Ids of the lifts that are not connected, sorted by their UTF-8 bytes.
    #[wasm_bindgen(readonly, js_name = unconnectedLifts)]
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
#[wasm_bindgen]
pub struct Resort {
    /// The core's resort.
    core: schuss_core::Resort,
}

#[wasm_bindgen]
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
