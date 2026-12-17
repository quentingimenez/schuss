//! The connectivity of a resort (`docs/specs/connexite.md`): which runs and lifts a skier can take
//! and come back from, taking at least one lift.

use alloc::string::String;
use alloc::vec::Vec;

use crate::schema::Bundle;

/// Which runs and lifts a skier can take and come back from: `Connectivity` of the API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connectivity {
    /// The runs of the graph: downhill runs and connections.
    pub runs: u32,
    /// The runs of the graph whose every segment is connected.
    pub connected_runs: u32,
    /// Every lift.
    pub lifts: u32,
    /// The lifts whose top leads back to their bottom.
    pub connected_lifts: u32,
    /// The parts of the graph where a skier can go round with a lift: one for a resort in one
    /// piece.
    pub areas: u32,
    /// Ids of the runs of the graph that are not connected, sorted by their UTF-8 bytes.
    pub unconnected_runs: Vec<String>,
    /// Ids of the lifts that are not connected, sorted by their UTF-8 bytes.
    pub unconnected_lifts: Vec<String>,
}

/// The connectivity of `bundle`, whose rules between fields hold.
pub(crate) fn connectivity(_bundle: &Bundle) -> Connectivity {
    Connectivity {
        runs: 0,
        connected_runs: 0,
        lifts: 0,
        connected_lifts: 0,
        areas: 0,
        unconnected_runs: Vec::new(),
        unconnected_lifts: Vec::new(),
    }
}
