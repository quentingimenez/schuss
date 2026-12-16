//! Properties of the pipeline, which reads untrusted data (pipeline/CLAUDE.md): a reader of
//! chunks of any size, down to one byte, and any order of the features give the same bundle;
//! any runs and lifts give a bundle that follows the contract. The limits of the positions and of
//! the tolerance are pinned in `bundle.rs`.

#![allow(clippy::unwrap_used, reason = "a failed unwrap fails the test")]

mod common;

use std::io::BufReader;

use common::{OPTIONS, check, make, station, station_bundle};
use proptest::prelude::*;
use schuss_pipeline::bundle;
use serde_json::{Value, json};

/// The features of a file of the station.
fn features(file: &str) -> Vec<Value> {
    let collection: Value = serde_json::from_slice(&station(file)).unwrap();
    collection["features"].as_array().unwrap().clone()
}

/// A feature collection of `OpenSkiMap`.
fn collection(features: &[Value]) -> Vec<u8> {
    json!({"type": "FeatureCollection", "features": features})
        .to_string()
        .into_bytes()
}

/// A line of two to five positions on a grid of about 5.5 m, in a square of about 220 m: ends
/// meet, touch within the tolerance, or not, and lines cross. An elevation may be missing.
fn line() -> impl Strategy<Value = Vec<Value>> {
    let step = |i: u32| f64::from(i) * 0.000_05;
    let position =
        (0..40_u32, 0..40_u32, prop::option::of(1000..1100_u32)).prop_map(move |(x, y, ele)| {
            ele.map_or(json!([step(x), step(y)]), |e| json!([step(x), step(y), e]))
        });
    prop::collection::vec(position, 2..6)
}

/// A run or a lift of the ski area `a1`.
fn feature(id: String, properties: Value, line: Vec<Value>) -> Value {
    let mut feature = json!({"type": "Feature", "geometry": {"type": "LineString"}});
    feature["geometry"]["coordinates"] = Value::Array(line);
    feature["properties"] = properties;
    let area =
        json!({"type": "Feature", "properties": {"type": "skiArea", "id": "a1"}, "geometry": null});
    feature["properties"]["id"] = Value::String(id);
    feature["properties"]["skiAreas"] = json!([area]);
    feature["properties"]["status"] = json!("operating");
    feature
}

proptest! {
    #[test]
    fn a_reader_of_chunks_of_any_size_gives_the_same_bundle(size in prop_oneof![Just(1_usize), 1_usize..4096]) {
        let inputs = ["ski_areas", "runs", "lifts"].map(station);
        let chunks = |bytes| BufReader::with_capacity(size, bytes);
        let mut out = Vec::new();
        let report = bundle(chunks(&inputs[0][..]), chunks(&inputs[1][..]), chunks(&inputs[2][..]), &OPTIONS, &mut out);
        prop_assert_eq!((out, report.unwrap()), station_bundle());
    }

    #[test]
    fn the_order_of_the_features_does_not_change_the_bundle(
        areas in Just(features("ski_areas")).prop_shuffle(),
        runs in Just(features("runs")).prop_shuffle(),
        lifts in Just(features("lifts")).prop_shuffle(),
    ) {
        let bundle = make([&collection(&areas), &collection(&runs), &collection(&lifts)], &OPTIONS);
        prop_assert_eq!(bundle.unwrap(), station_bundle());
    }

    #[test]
    fn any_runs_and_lifts_give_a_bundle_that_follows_the_contract(
        runs in prop::collection::vec((line(), prop::sample::select(&["downhill", "connection", "nordic"][..])), 0..6),
        lifts in prop::collection::vec((line(), any::<Option<bool>>()), 0..4),
    ) {
        let total = runs.len() + lifts.len();
        let runs: Vec<Value> = runs.into_iter().enumerate()
            .map(|(i, (line, kind))| feature(format!("r{i}"), json!({"uses": [kind]}), line)).collect();
        let lifts: Vec<Value> = lifts.into_iter().enumerate()
            .map(|(i, (line, oneway))| feature(format!("l{i}"), json!({"liftType": "chair_lift", "oneway": oneway}), line)).collect();
        match make([&station("ski_areas"), &collection(&runs), &collection(&lifts)], &OPTIONS) {
            Ok((bytes, report)) => {
                prop_assert_eq!(check(&bytes), Ok(()));
                let bundle: Value = serde_json::from_slice(&bytes).unwrap();
                let kept = bundle["runs"].as_array().unwrap().len() + bundle["lifts"].as_array().unwrap().len();
                prop_assert_eq!(kept + report.left_out.len(), total);
            }
            Err(error) => prop_assert_eq!(error.reason, "the ski area a1 has no run nor lift to bundle"),
        }
    }
}
