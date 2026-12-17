//! The cost of merging the ends of runs and lifts into nodes: thousands of lifts that start at one
//! point, and thousands of ends far apart, are bundled in a time and a memory that grow with
//! their number, not with its square. Linux only: the memory is the peak of the process, read in
//! `/proc/self/status`, and nextest runs each test in a process of its own.

#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, reason = "a failed unwrap fails the test")]

mod common;

use std::time::Instant;

use common::{OPTIONS, make, station};
use serde_json::{Value, json};

/// A size of `/proc/self/status` in bytes: `VmRSS`, in use now, or `VmHWM`, the most so far.
fn memory(key: &str) -> usize {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find(|line| line.starts_with(key)).unwrap();
    let kilobytes = line[key.len()..].trim().trim_end_matches("kB").trim();
    kilobytes.parse::<usize>().unwrap() * 1024
}

/// `count` lifts of the ski area `a1`, the lift `i` along `line(i)`, as a feature collection.
fn lifts(count: u32, line: impl Fn(u32) -> [[f64; 3]; 2]) -> Vec<u8> {
    let area = json!([{"type": "Feature", "properties": {"id": "a1"}, "geometry": null}]);
    let features: Vec<Value> = (0..count)
        .map(|i| {
            let properties = json!({"id": format!("l{i}"), "liftType": "chair_lift",
                "status": "operating", "skiAreas": area});
            let geometry = json!({"type": "LineString", "coordinates": line(i)});
            json!({"type": "Feature", "properties": properties, "geometry": geometry})
        })
        .collect();
    json!({"type": "FeatureCollection", "features": features})
        .to_string()
        .into_bytes()
}

/// The bundle of these lifts, its seconds, and the most bytes it took on top of those in use.
/// The bounds of the tests lie about as far from the cost of a merge on a grid as from the cost
/// of a merge of each pair: in Coder, in debug, 0.6 s and 15 MiB against 42 s and 271 MiB for
/// one point, 4.4 s against 152 s far apart.
fn bundle(lifts: &[u8]) -> (Value, f64, usize) {
    let areas = station("ski_areas");
    let before = memory("VmRSS:");
    let start = Instant::now();
    let (bytes, report) = make([&areas, b"{\"features\":[]}", lifts], &OPTIONS).unwrap();
    let (seconds, peak) = (start.elapsed().as_secs_f64(), memory("VmHWM:"));
    assert_eq!(report.left_out, Vec::<(String, String)>::new());
    let bundle = serde_json::from_slice(&bytes).unwrap();
    (bundle, seconds, peak.saturating_sub(before))
}

#[test]
fn thousands_of_lifts_from_one_point_are_bundled_in_linear_time_and_memory() {
    // 4 000 lifts start at one point and end on a grid of about 111 m: 4 000 ends at one point,
    // 8 million pairs of ends within the tolerance.
    let top = |i: u32| {
        [
            f64::from(i % 64) * 0.001,
            f64::from(i / 64 + 1) * 0.001,
            2000.0,
        ]
    };
    let (bundle, seconds, bytes) = bundle(&lifts(4000, |i| [[0.0, 0.0, 1000.0], top(i)]));
    eprintln!("one point: {seconds:.2} s, {} MiB", bytes >> 20);
    let lifts = bundle["lifts"].as_array().unwrap();
    assert_eq!(lifts.len(), 4000);
    assert!(lifts.iter().all(|lift| lift["from"] == lifts[0]["from"]));
    assert_eq!(bundle["nodes"].as_array().unwrap().len(), 4001);
    assert!(seconds < 5.0, "{seconds} s");
    assert!(bytes < 64 << 20, "{} MiB", bytes >> 20);
}

#[test]
fn thousands_of_ends_far_apart_are_merged_in_linear_time() {
    // 20 000 lifts of about 55 m on a grid of about 111 m: 40 000 ends, 800 million pairs.
    let line = |i: u32| {
        let (x, y) = (f64::from(i % 200) * 0.001, f64::from(i / 200) * 0.001);
        [[x, y, 1000.0], [x, y + 0.0005, 2000.0]]
    };
    let (bundle, seconds, _) = bundle(&lifts(20_000, line));
    eprintln!("far apart: {seconds:.2} s");
    assert_eq!(bundle["nodes"].as_array().unwrap().len(), 40_000);
    assert!(seconds < 25.0, "{seconds} s");
}
