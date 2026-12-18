//! Properties of the pipeline, which reads untrusted data (pipeline/CLAUDE.md): a reader of
//! chunks of any size, down to one byte, and any order of the features give the same bundle;
//! any runs and lifts give a bundle that follows the contract, and the runs out of the graph change
//! nothing in it. The limits of the positions and of the tolerance are pinned in `bundle.rs`.

#![allow(clippy::unwrap_used, reason = "a failed unwrap fails the test")]

mod common;

use std::io::BufReader;

use common::{OPTIONS, check, ends_hold, make, station, station_bundle};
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

/// Where the lines of one case lie: a corner (longitude, latitude), the signs of the steps east
/// and north from it, and whether a 0 there may be written -0. Near the poles and on ±180°, west
/// of Greenwich and south of the equator; no case crosses ±180°.
const PLACES: [(f64, f64, f64, f64, bool); 10] = [
    (0.0, 0.0, 1.0, 1.0, true),
    (6.9, 45.3, 1.0, 1.0, false),
    (-122.9, 50.1, -1.0, 1.0, false),
    (179.99, 10.0, 1.0, 1.0, false),
    (180.0, 0.0, -1.0, 1.0, false),
    (-180.0, -0.5, 1.0, -1.0, false),
    (-179.99, -10.0, -1.0, -1.0, false),
    (25.0, 78.2, 1.0, 1.0, false),
    (0.0, 89.99, 1.0, -1.0, false),
    (-60.0, -89.99, -1.0, 1.0, false),
];

/// A line of two to five positions on a grid of about 5.5 m from the corner of `place`, in a
/// square of `size` steps: ends meet, touch within the tolerance, or not, and lines cross. In a
/// small square, ends chain: two of them closer than 15 m to a third, but not to each other. An
/// elevation may be missing.
fn line(size: u32, place: (f64, f64, f64, f64, bool)) -> impl Strategy<Value = Vec<Value>> {
    let (lon, lat, east, north, zero) = place;
    // About 5.5 m east as north, whatever the latitude.
    let (dx, dy) = (0.000_05 / lat.to_radians().cos(), 0.000_05);
    let at = move |corner: f64, sign: f64, step: f64, i: u32, minus: bool| {
        if zero && i == 0 && minus {
            -0.0
        } else {
            corner + sign * step * f64::from(i)
        }
    };
    let position = (
        0..size,
        0..size,
        prop::option::of(1000..1100_u32),
        any::<(bool, bool)>(),
    )
        .prop_map(move |(x, y, ele, (west, south))| {
            let (x, y) = (at(lon, east, dx, x, west), at(lat, north, dy, y, south));
            ele.map_or(json!([x, y]), |e| json!([x, y, e]))
        });
    prop::collection::vec(position, 2..6)
}

/// Runs and lifts, their lines in a square of 6 or 40 steps at one of the places, as features:
/// most of the ski area `a1`, some of another; some lines are a `MultiLineString`.
fn runs_and_lifts() -> impl Strategy<Value = (Vec<Value>, Vec<Value>)> {
    let cases = (
        prop_oneof![Just(6_u32), Just(40_u32)],
        prop::sample::select(&PLACES[..]),
    );
    cases.prop_flat_map(|(size, place)| {
        let kinds = prop::sample::select(&["downhill", "connection", "nordic"][..]);
        let how = || (any::<bool>(), prop::bool::weighted(0.2));
        let runs = prop::collection::vec((line(size, place), kinds, how()), 0..6);
        let lifts = prop::collection::vec((line(size, place), any::<Option<bool>>(), how()), 0..4);
        (runs, lifts).prop_map(|(runs, lifts)| {
            let runs = runs.into_iter().enumerate().map(|(i, (line, kind, how))| {
                feature(format!("r{i}"), json!({"uses": [kind]}), line, how)
            });
            let lifts = lifts
                .into_iter()
                .enumerate()
                .map(|(i, (line, oneway, how))| {
                    let properties = json!({"liftType": "chair_lift", "oneway": oneway});
                    feature(format!("l{i}"), properties, line, how)
                });
            (runs.collect(), lifts.collect())
        })
    })
}

/// A run or a lift: of the ski area `a1`, or of `a2` when `other`, its line a `MultiLineString`
/// when `multi`.
fn feature(id: String, properties: Value, line: Vec<Value>, (multi, other): (bool, bool)) -> Value {
    let line = Value::Array(line);
    let geometry = if multi {
        json!({"type": "MultiLineString", "coordinates": [line]})
    } else {
        json!({"type": "LineString", "coordinates": line})
    };
    let area = if other { "a2" } else { "a1" };
    let area =
        json!({"type": "Feature", "properties": {"type": "skiArea", "id": area}, "geometry": null});
    let mut feature = json!({"type": "Feature", "geometry": geometry});
    feature["properties"] = properties;
    feature["properties"]["id"] = Value::String(id);
    feature["properties"]["skiAreas"] = json!([area]);
    feature["properties"]["status"] = json!("operating");
    feature
}

/// The graph in the bundle of these runs and lifts: each segment of a descent or a connection,
/// then each lift, as its id, its nodes numbered in the order they first come, and its line; none
/// without a bundle.
fn graph(runs: &[Value], lifts: &[Value]) -> Vec<Value> {
    let inputs = [station("ski_areas"), collection(runs), collection(lifts)];
    let Ok((bytes, _)) = make([&inputs[0], &inputs[1], &inputs[2]], &OPTIONS) else {
        return Vec::new();
    };
    let bundle: Value = serde_json::from_slice(&bytes).unwrap();
    let mut nodes: Vec<Value> = Vec::new();
    let mut number = |node: &Value| {
        nodes.iter().position(|n| n == node).unwrap_or_else(|| {
            nodes.push(node.clone());
            nodes.len() - 1
        })
    };
    let runs = bundle["runs"].as_array().unwrap().iter();
    let segments = runs
        .filter(|run| matches!(run["kind"].as_str(), Some("downhill" | "connection")))
        .flat_map(|run| {
            run["segments"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| (&run["id"], s))
        });
    let lifts = bundle["lifts"].as_array().unwrap().iter();
    segments
        .chain(lifts.map(|lift| (&lift["id"], lift)))
        .map(|(id, edge)| json!([id, number(&edge["from"]), number(&edge["to"]), edge["line"]]))
        .collect()
}

/// How many of these features are of the ski area `a1`.
fn of_a1(features: &[Value]) -> usize {
    let a1 = |f: &&Value| f.pointer("/properties/skiAreas/0/properties/id") == Some(&json!("a1"));
    features.iter().filter(a1).count()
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
    fn any_runs_and_lifts_give_a_bundle_that_follows_the_contract((runs, lifts) in runs_and_lifts()) {
        let total = of_a1(&runs) + of_a1(&lifts);
        match make([&station("ski_areas"), &collection(&runs), &collection(&lifts)], &OPTIONS) {
            Ok((bytes, report)) => {
                prop_assert_eq!(check(&bytes), Ok(()));
                let bundle: Value = serde_json::from_slice(&bytes).unwrap();
                let kept = bundle["runs"].as_array().unwrap().len() + bundle["lifts"].as_array().unwrap().len();
                prop_assert_eq!(kept + report.left_out.len(), total);
                prop_assert_eq!(report.other_areas, runs.len() + lifts.len() - total);
            }
            Err(error) => prop_assert_eq!(error.reason, "the ski area a1 has no run nor lift to bundle"),
        }
    }

    #[test]
    fn each_end_is_at_most_15_metres_from_its_node_and_an_open_line_keeps_two((runs, lifts) in runs_and_lifts()) {
        let made = make([&station("ski_areas"), &collection(&runs), &collection(&lifts)], &OPTIONS);
        if let Ok((bytes, _)) = made {
            let bundle: Value = serde_json::from_slice(&bytes).unwrap();
            prop_assert_eq!(ends_hold(&[runs, lifts].concat(), &bundle), Ok(()));
        }
    }

    #[test]
    fn the_runs_out_of_the_graph_change_nothing_in_it((runs, lifts) in runs_and_lifts()) {
        let nordic = |run: &&Value| run["properties"]["uses"][0] == "nordic";
        let in_graph: Vec<Value> = runs.iter().filter(|run| !nordic(run)).cloned().collect();
        prop_assert_eq!(graph(&runs, &lifts), graph(&in_graph, &lifts));
    }
}
