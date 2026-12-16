//! The pipeline of Schuss: turns the runs, lifts and ski areas of `OpenSkiMap` and the places of
//! an `OpenStreetMap` extract into one bundle per resort, in the format of
//! `contracts/bundle.schema.json`, then into an index of the resorts (pipeline/CLAUDE.md).
//!
//! Parsing and transformation are pure functions on bytes or values. Only the binary reads and
//! writes files.
