//! The pipeline of Schuss: turns the runs, lifts and ski areas of `OpenSkiMap` and the places of
//! an `OpenStreetMap` extract into one bundle per resort, in the format of
//! `contracts/bundle.schema.json`, then into an index of the resorts (pipeline/CLAUDE.md).
//!
//! Parsing and transformation are pure functions on bytes or values. Only the binary reads and
//! writes files.

// The core rereads each bundle before it is written, once it has `open_bundle`
// (contracts/README.md). Until then, this keeps the dependency that the lane opens with.
use schuss_core as _;

/// The version of the bundle format that the pipeline writes: `format_version` in
/// `contracts/bundle.schema.json`, which `pipeline/tests/format_version.rs` compares with it.
pub const FORMAT_VERSION: u32 = 1;
