//! The bundle of a ski area of `OpenSkiMap`: the hand-written station of `tests/data/station/`,
//! then small inputs at the limits. The properties are in `properties.rs`.

#![allow(clippy::unwrap_used, reason = "a failed unwrap fails the test")]

mod common;

use common::{OPTIONS, check, make, station, station_bundle};
use schuss_pipeline::Options;
use serde_json::{Value, json};

/// The item of `list` in the bundle whose id is `id`.
fn item<'a>(bundle: &'a Value, list: &str, id: &str) -> &'a Value {
    bundle[list]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == id)
        .unwrap()
}

/// The nodes that the segments of the run `id` go from and to.
fn segments(bundle: &Value, id: &str) -> Vec<(String, String)> {
    let segments = item(bundle, "runs", id)["segments"].as_array().unwrap();
    segments
        .iter()
        .map(|s| {
            (
                s["from"].as_str().unwrap().to_owned(),
                s["to"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// The nodes that the lift `id` goes from and to.
fn lift(bundle: &Value, id: &str) -> (String, String) {
    let lift = item(bundle, "lifts", id);
    (
        lift["from"].as_str().unwrap().to_owned(),
        lift["to"].as_str().unwrap().to_owned(),
    )
}

#[test]
fn the_station_gives_its_golden_bundle_which_follows_the_contract() {
    let (bytes, _) = station_bundle();
    check(&bytes).unwrap();
    let golden = std::fs::read_to_string("tests/data/station.bundle.json").unwrap();
    assert_eq!(String::from_utf8(bytes).unwrap(), golden);
}

#[test]
fn ends_that_touch_are_one_node_and_a_run_is_cut_where_another_meets_it() {
    let bundle: Value = serde_json::from_slice(&station_bundle().0).unwrap();
    // l1, drawn from its top down, goes up from the bottom of r1 to its top: exact contacts.
    let (bottom, top) = lift(&bundle, "l1");
    let r1 = segments(&bundle, "r1");
    let (junction, crossing) = (r1[0].1.clone(), r1[1].1.clone());
    assert_eq!(
        r1,
        [
            (top.clone(), junction.clone()),
            (junction.clone(), crossing.clone()),
            (crossing.clone(), bottom.clone())
        ]
    );
    // r3 starts 8 m from the top of l1 and ends 3.4 m from the first segment of r1, cut there.
    assert_eq!(segments(&bundle, "r3"), [(top.clone(), junction.clone())]);
    // r2 crosses the second segment of r1 between their positions: both are cut there.
    let (r2_start, r2_end) = (
        segments(&bundle, "r2")[0].0.clone(),
        segments(&bundle, "r2")[1].1.clone(),
    );
    assert_eq!(
        segments(&bundle, "r2"),
        [
            (r2_start.clone(), crossing.clone()),
            (crossing.clone(), r2_end.clone())
        ]
    );
    // l2, a t-bar without elevation nor oneway, has no known direction: it goes as drawn, from
    // the end of r2 up to its start.
    assert_eq!(lift(&bundle, "l2"), (r2_end.clone(), r2_start.clone()));
    assert_eq!(lift(&bundle, "l5").1, bottom);
    assert_eq!(segments(&bundle, "r5")[0].0, bottom);
    let mut nodes = [
        top,
        bottom,
        junction,
        crossing,
        r2_start,
        r2_end,
        lift(&bundle, "l5").0,
        lift(&bundle, "l7").0,
    ];
    nodes.sort();
    nodes
        .windows(2)
        .for_each(|pair| assert_ne!(pair[0], pair[1]));
    assert_eq!(
        bundle["nodes"].as_array().unwrap().len(),
        9,
        "the eight above and the end of r5"
    );
}

#[test]
fn each_run_and_lift_is_in_the_bundle_or_left_out_with_its_reason() {
    let (bytes, report) = station_bundle();
    let bundle: Value = serde_json::from_slice(&bytes).unwrap();
    let left_out = [
        ("lift l3", "its status is disused"),
        ("lift l6", "its geometry is not one line"),
        ("run r4", "it climbs 50 m, so it is no descent"),
        ("run r6", "its geometry is not one line"),
        ("run r7", "none of its uses is a kind of run of the bundle"),
    ];
    assert_eq!(
        report.left_out,
        left_out.map(|(id, why)| (id.to_owned(), why.to_owned()))
    );
    assert_eq!(report.other_areas, 3, "r8 and l4 of a2, r9 of no area");
    let ids = |list: &str| {
        bundle[list]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["id"].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids("runs"), ["r1", "r2", "r3", "r5"]);
    assert_eq!(ids("lifts"), ["l1", "l2", "l5", "l7"]);
}

#[test]
fn the_fields_of_the_station_come_from_openskimap_and_the_options() {
    let bundle: Value = serde_json::from_slice(&station_bundle().0).unwrap();
    let resort = &bundle["resort"];
    assert_eq!(resort["id"], "a1");
    assert_eq!(resort["name"], "Cerro Blanco");
    assert_eq!(
        (&resort["country"], &resort["timezone"]),
        (&json!("CL"), &json!("America/Santiago"))
    );
    assert_eq!(
        (
            &resort["emergency_number"],
            &resort["difficulty_convention"]
        ),
        (&json!("131"), &json!("europe"))
    );
    assert_eq!(bundle["generated_at"], "2026-12-16T00:00:00Z");
    assert_eq!(bundle["license"], "ODbL-1.0");
    assert_eq!(
        bundle["attribution"],
        "© OpenStreetMap contributors, OpenSkiMap"
    );
    // r2 has no name, the ref of r3 has a control character, r5 has spaces around its name and
    // climbs exactly 30 m, the most a run of the graph may.
    let run = |id: &str| item(&bundle, "runs", id).clone();
    assert_eq!(
        (run("r2")["name"].clone(), run("r2")["ref"].clone()),
        (Value::Null, json!("2"))
    );
    assert_eq!(
        (run("r3")["ref"].clone(), run("r3")["difficulty"].clone()),
        (Value::Null, json!("novice"))
    );
    assert_eq!(
        (run("r5")["name"].clone(), run("r5")["kind"].clone()),
        (json!("Enlace"), json!("connection"))
    );
    let lift = |id: &str| {
        let l = item(&bundle, "lifts", id);
        json!([
            l["kind"],
            l["allows_descent"],
            l["occupancy"],
            l["duration_s"],
            l["bubble"],
            l["heated"]
        ])
    };
    assert_eq!(
        lift("l1"),
        json!(["chair_lift", true, 4, 420.5, false, null])
    );
    assert_eq!(
        lift("l2"),
        json!(["t_bar", false, null, null, null, null]),
        "occupancy 600 is not a seat count"
    );
    assert_eq!(lift("l5"), json!(["gondola", false, 8, null, null, true]));
    assert_eq!(lift("l7"), json!(["other", false, null, 90.0, null, null]));
}

#[test]
fn each_difficulty_of_openskimap_is_kept_and_any_other_is_unknown() {
    let difficulties = [
        "novice",
        "easy",
        "intermediate",
        "advanced",
        "expert",
        "freeride",
        "extreme",
    ];
    let given = difficulties
        .map(Some)
        .into_iter()
        .chain([Some("black"), None]);
    let runs: Vec<Value> = given
        .zip(0_u32..)
        .map(|(difficulty, i)| {
            let lon = f64::from(i) * 0.01;
            feature(
                json!({"id": format!("r{i}"), "uses": ["downhill"], "difficulty": difficulty}),
                &[[lon, 0.0, 200.0], [lon, 0.001, 100.0]],
            )
        })
        .collect();
    let (bundle, report) = small(&runs, &[]);
    assert_eq!(report.left_out, Vec::<(String, String)>::new());
    let kept: Vec<Value> = (0..9)
        .map(|i| item(&bundle, "runs", &format!("r{i}"))["difficulty"].clone())
        .collect();
    let expected: Vec<Value> = difficulties.iter().map(|d| json!(d)).collect();
    assert_eq!(kept, [expected, vec![Value::Null, Value::Null]].concat());
}

#[test]
fn an_occupancy_from_1_to_500_is_kept_and_any_other_is_unknown() {
    let given = [
        json!(0),
        json!(1),
        json!(500),
        json!(501),
        json!(2.5),
        json!(-1),
    ];
    let lifts: Vec<Value> = given
        .into_iter()
        .zip(0_u32..)
        .map(|(occupancy, i)| {
            let lon = f64::from(i) * 0.01;
            feature(
                json!({"id": format!("l{i}"), "liftType": "chair_lift", "occupancy": occupancy}),
                &[[lon, 0.0, 100.0], [lon, 0.001, 200.0]],
            )
        })
        .collect();
    let (bundle, _) = small(&[], &lifts);
    let kept: Vec<Value> = (0..6)
        .map(|i| item(&bundle, "lifts", &format!("l{i}"))["occupancy"].clone())
        .collect();
    let null = Value::Null;
    assert_eq!(
        kept,
        [
            null.clone(),
            json!(1),
            json!(500),
            null.clone(),
            null.clone(),
            null
        ]
    );
}

/// An `OpenSkiMap` feature of the ski area `a1`, with these properties and this line.
fn feature(properties: Value, line: &[[f64; 3]]) -> Value {
    let mut feature =
        json!({"type": "Feature", "geometry": {"type": "LineString", "coordinates": line}});
    feature["properties"] = properties;
    let area =
        json!({"type": "Feature", "properties": {"type": "skiArea", "id": "a1"}, "geometry": null});
    feature["properties"]["skiAreas"] = json!([area]);
    feature["properties"]["status"] = json!("operating");
    feature
}

/// The bundle of these runs and lifts in the station's ski area `a1`, and its report.
fn small(runs: &[Value], lifts: &[Value]) -> (Value, schuss_pipeline::Report) {
    let collection =
        |features: &[Value]| json!({"type": "FeatureCollection", "features": features}).to_string();
    let (runs, lifts) = (collection(runs), collection(lifts));
    let (bytes, report) = make(
        [&station("ski_areas"), runs.as_bytes(), lifts.as_bytes()],
        &OPTIONS,
    )
    .unwrap();
    check(&bytes).unwrap();
    (serde_json::from_slice(&bytes).unwrap(), report)
}

/// Whether a run that starts `east` and `north` metres from the top of a lift at 45° N starts on
/// its node. A degree of latitude is 6 371 008.8 m × π / 180, on the mean radius of the Earth,
/// and a degree of longitude is that times the cosine of the latitude.
fn touches(east: f64, north: f64) -> bool {
    let degree = 6_371_008.8 * std::f64::consts::PI / 180.0;
    let (lon, lat) = (
        east / degree / 45_f64.to_radians().cos(),
        45.0 + north / degree,
    );
    let run = feature(
        json!({"id": "r", "uses": ["downhill"]}),
        &[[lon, lat, 200.0], [lon + 0.001, lat + 0.001, 100.0]],
    );
    let lift = feature(
        json!({"id": "l", "liftType": "gondola"}),
        &[[0.0, 44.999, 100.0], [0.0, 45.0, 200.0]],
    );
    let (bundle, _) = small(&[run], &[lift]);
    bundle["runs"][0]["segments"][0]["from"] == bundle["lifts"][0]["to"]
}

#[test]
fn ends_closer_than_15_metres_are_one_node() {
    assert!(touches(0.0, 0.0));
    for (east, north) in [(14.99, 0.0), (0.0, 14.99), (-10.0, 10.0)] {
        assert!(touches(east, north), "{east} m east, {north} m north");
    }
    for (east, north) in [(15.01, 0.0), (0.0, 15.01), (-10.7, 10.7)] {
        assert!(!touches(east, north), "{east} m east, {north} m north");
    }
}

#[test]
fn runs_that_cross_between_their_positions_are_cut_where_they_cross() {
    // Runs of the graph, then runs out of it, which are cut alike.
    for uses in ["downhill", "nordic"] {
        let run = |id: &str, line: &[[f64; 3]]| feature(json!({"id": id, "uses": [uses]}), line);
        // They cross at (0.0015, 0.0015): three quarters along `a`, half way along `b`.
        let a = run("a", &[[0.0, 0.0, 200.0], [0.002, 0.002, 100.0]]);
        let b = run("b", &[[0.0005, 0.0025, 200.0], [0.0025, 0.0005, 100.0]]);
        let (bundle, _) = small(&[a, b], &[]);
        for run in 0..2 {
            let segments = bundle["runs"][run]["segments"].as_array().unwrap();
            assert_eq!(segments.len(), 2, "{uses} run {run}");
            let cut = &segments[0]["line"][1];
            assert_eq!(cut, &segments[1]["line"][0]);
            for coordinate in 0..2 {
                let off = cut[coordinate].as_f64().unwrap() - 0.0015;
                assert!(off.abs() < 1e-12, "{uses} run {run}: {cut}");
            }
        }
        assert_eq!(
            bundle["runs"][0]["segments"][0]["to"],
            bundle["runs"][1]["segments"][0]["to"]
        );
    }
}

#[test]
fn a_run_out_of_the_graph_is_cut_where_it_crosses_a_run_of_it_which_is_not() {
    // The same crossing. The order of the ids is the one in which the two runs are compared.
    for uses in ["downhill", "connection"] {
        for (of_graph, out) in [("a", "b"), ("b", "a")] {
            let run = |id: &str, uses: &str, line: &[[f64; 3]]| {
                feature(json!({"id": id, "uses": [uses]}), line)
            };
            let runs = [
                run(of_graph, uses, &[[0.0, 0.0, 120.0], [0.002, 0.002, 100.0]]),
                run(
                    out,
                    "nordic",
                    &[[0.0005, 0.0025, 120.0], [0.0025, 0.0005, 100.0]],
                ),
            ];
            let (bundle, _) = small(&runs, &[]);
            let cut = [
                segments(&bundle, of_graph).len(),
                segments(&bundle, out).len(),
            ];
            assert_eq!(cut, [1, 2], "{uses} {of_graph}");
        }
    }
}

#[test]
fn runs_that_cross_on_a_shared_position_are_cut_there_once() {
    let run = |id: &str, line: &[[f64; 3]]| feature(json!({"id": id, "uses": ["downhill"]}), line);
    let a = run(
        "a",
        &[
            [0.0, 0.0, 300.0],
            [0.001, 0.001, 200.0],
            [0.002, 0.002, 100.0],
        ],
    );
    let b = run(
        "b",
        &[
            [0.002, 0.0, 300.0],
            [0.001, 0.001, 200.0],
            [0.0, 0.002, 100.0],
        ],
    );
    let (bundle, _) = small(&[a, b], &[]);
    let middle = json!([0.001, 0.001, 200.0]);
    for (run, start, end) in [
        (0, [0.0, 0.0], [0.002, 0.002]),
        (1, [0.002, 0.0], [0.0, 0.002]),
    ] {
        let segments = &bundle["runs"][run]["segments"];
        assert_eq!(
            segments[0]["line"],
            json!([[start[0], start[1], 300.0], middle])
        );
        assert_eq!(
            segments[1]["line"],
            json!([middle, [end[0], end[1], 100.0]])
        );
        assert_eq!(segments.as_array().unwrap().len(), 2);
    }
    assert_eq!(
        bundle["runs"][0]["segments"][0]["to"],
        bundle["runs"][1]["segments"][1]["from"]
    );
}

#[test]
fn a_closed_lift_is_left_out_and_a_short_open_one_keeps_its_two_ends() {
    let lift =
        |id: &str, line: &[[f64; 3]]| feature(json!({"id": id, "liftType": "magic_carpet"}), line);
    let short = lift("s", &[[0.0, 0.0, 100.0], [degrees(10.0), 0.0, 101.0]]);
    let closed = lift(
        "c",
        &[[1.0, 1.0, 100.0], [1.001, 1.0, 101.0], [1.0, 1.0, 100.0]],
    );
    let (bundle, report) = small(&[], &[short, closed]);
    assert_eq!(
        report.left_out,
        [("lift c".to_owned(), "its two ends are one node".to_owned())]
    );
    let lift = &bundle["lifts"][0];
    assert_ne!(lift["from"], lift["to"]);
    assert_eq!(
        lift["line"],
        json!([[0.0, 0.0, 100.0], [degrees(10.0), 0.0, 101.0]])
    );
}

#[test]
fn a_run_of_15_metres_or_less_keeps_its_two_ends_unless_it_is_closed() {
    let run = |id: &str, line: &[[f64; 3]]| feature(json!({"id": id, "uses": ["downhill"]}), line);
    let short = run("s", &[[0.0, 0.0, 110.0], [degrees(10.0), 0.0, 100.0]]);
    let closed = run(
        "c",
        &[
            [1.0, 1.0, 100.0],
            [1.001, 1.0, 100.0],
            [1.001, 1.001, 100.0],
            [1.0, 1.0, 100.0],
        ],
    );
    let (bundle, report) = small(&[short, closed], &[]);
    assert_eq!(report.left_out, Vec::<(String, String)>::new());
    let segments = |run: usize| bundle["runs"][run]["segments"].as_array().unwrap().clone();
    let (closed, short) = (segments(0), segments(1));
    assert_eq!((closed.len(), short.len()), (1, 1));
    assert_eq!(closed[0]["from"], closed[0]["to"]);
    assert_ne!(short[0]["from"], short[0]["to"]);
    assert_eq!(
        short[0]["line"],
        json!([[0.0, 0.0, 110.0], [degrees(10.0), 0.0, 100.0]])
    );
}

#[test]
fn a_coordinate_is_read_to_its_nearest_double_however_it_is_written() {
    // One double written two ways, as in "a longitude written two ways that round to one
    // double" of fixtures/minimal: the default parser of serde_json misreads one of them.
    let (long, short) = ("-69.951292056440540", "-69.95129205644054");
    let nearest: f64 = long.parse().unwrap();
    assert_eq!(nearest, short.parse::<f64>().unwrap());
    let run = |id: &str, lon: &str, lat: f64| {
        let area = r#"{"type":"Feature","properties":{"id":"a1"},"geometry":null}"#;
        format!(
            r#"{{"type":"Feature","properties":{{"id":"{id}","uses":["downhill"],"status":"operating","skiAreas":[{area}]}},"geometry":{{"type":"LineString","coordinates":[[{lon},{lat},2950],[-69.94,{lat},2800]]}}}}"#
        )
    };
    let runs = format!(
        r#"{{"features":[{},{}]}}"#,
        run("a", long, -32.6),
        run("b", short, -32.0)
    );
    let inputs = [station("ski_areas"), runs.into_bytes()];
    let (bytes, _) = make([&inputs[0], &inputs[1], b"{\"features\":[]}"], &OPTIONS).unwrap();
    let bundle: Value = serde_json::from_slice(&bytes).unwrap();
    for run in 0..2 {
        let lon = bundle["runs"][run]["segments"][0]["line"][0][0].as_f64();
        assert_eq!(lon, Some(nearest), "run {run}");
    }
}

/// Degrees on the equator for `metres`, east or north, on the mean radius of the Earth.
fn degrees(metres: f64) -> f64 {
    metres / (6_371_008.8 * std::f64::consts::PI / 180.0)
}

/// Degrees of longitude for `metres` east at the latitude `lat`, on the mean radius of the Earth.
fn east(metres: f64, lat: f64) -> f64 {
    degrees(metres) / lat.to_radians().cos()
}

#[test]
fn ends_0_10_and_20_metres_apart_are_one_node_on_the_middle_one() {
    // The bottoms of three lifts, 0, 10 and 20 m east on the equator: the middle one is 10 m
    // from the others, which are 20 m from each other.
    let bottoms = [0.0, 10.0, 20.0].map(degrees);
    let lifts: Vec<Value> = [("l0", 0.001), ("l1", 0.002), ("l2", 0.003)]
        .into_iter()
        .zip(bottoms)
        .map(|((id, top), east)| {
            feature(
                json!({"id": id, "liftType": "chair_lift"}),
                &[[east, 0.0, 100.0], [east, top, 200.0]],
            )
        })
        .collect();
    let (bundle, report) = small(&[], &lifts);
    assert_eq!(report.left_out, Vec::<(String, String)>::new());
    for lift in 0..3 {
        assert_eq!(bundle["lifts"][lift]["from"], bundle["lifts"][1]["from"]);
        let bottom = json!([bottoms[1], 0.0, 100.0]);
        assert_eq!(bundle["lifts"][lift]["line"][0], bottom, "lift {lift}");
    }
}

/// The bundle of a lift that goes north from 6.9° E 45.3° N, and of downhill runs that end on
/// its latitude, the run `r<i>` `ends[i]` metres east of its bottom, or west when negative: `r0`
/// from 100 m east, `r1` from 100 m south and `r2` from 100 m west, far from the other ends.
fn beside_a_lift(ends: &[f64]) -> Value {
    let (lon, lat) = (6.9, 45.3);
    let lift = feature(
        json!({"id": "l", "liftType": "chair_lift"}),
        &[[lon, lat, 1500.0], [lon, lat + 0.01, 2000.0]],
    );
    let runs: Vec<Value> = ends
        .iter()
        .zip([(100.0, 0.0), (0.0, -100.0), (-100.0, 0.0)])
        .enumerate()
        .map(|(i, (&end, (x, y)))| {
            let end = lon + east(end, lat);
            let start = [end + east(x, lat), lat + degrees(y), 1600.0];
            let properties = json!({"id": format!("r{i}"), "uses": ["downhill"]});
            feature(properties, &[start, [end, lat, 1500.0]])
        })
        .collect();
    small(&runs, &[lift]).0
}

/// The node at the end of the run `id`.
fn end(bundle: &Value, id: &str) -> String {
    segments(bundle, id).pop().unwrap().1
}

#[test]
fn ends_on_both_sides_of_a_lift_within_15_metres_of_its_bottom_are_one_node_there() {
    // `r0` ends 7.5 m east of the bottom and `r1` 8.5 m west: 16 m from each other.
    let bundle = beside_a_lift(&[7.5, -8.5]);
    let bottom = lift(&bundle, "l").0;
    assert_eq!(
        [end(&bundle, "r0"), end(&bundle, "r1")],
        [bottom.clone(), bottom.clone()]
    );
    let line = &item(&bundle, "lifts", "l")["line"];
    assert_eq!(line[0], json!([6.9, 45.3, 1500.0]));
}

#[test]
fn an_end_within_15_metres_of_an_end_of_a_node_but_not_of_its_position_stays_apart() {
    // `r2` ends 17.5 m west of the bottom, 9 m from the end of `r1`, on the node of the bottom.
    let bundle = beside_a_lift(&[7.5, -8.5, -17.5]);
    let bottom = lift(&bundle, "l").0;
    assert_eq!(
        [end(&bundle, "r0"), end(&bundle, "r1")],
        [bottom.clone(), bottom.clone()]
    );
    assert_ne!(end(&bundle, "r2"), bottom);
    let line = item(&bundle, "runs", "r2")["segments"][0]["line"].clone();
    assert_eq!(line[1], json!([6.9 + east(-17.5, 45.3), 45.3, 1500.0]));
}

#[test]
fn runs_out_of_the_graph_change_no_node_nor_segment_of_it() {
    // A descent ends 12 m east of the bottom of a lift. Out of the graph: a nordic run passes
    // 5 m east of that end, 17 m from the bottom, and starts 5 m from the descent; a nordic run
    // ends 6 m from the bottom and from the end of the descent; a ski tour ends 4 m west of the
    // bottom, 16 m from the end of the descent.
    let (x, y) = (|m: f64| 6.9 + east(m, 45.3), |m: f64| 45.3 + degrees(m));
    let run = |id: &str, uses: &str, from: [f64; 2], to: [f64; 2]| {
        let line = [
            [x(from[0]), y(from[1]), 1600.0],
            [x(to[0]), y(to[1]), 1500.0],
        ];
        feature(json!({"id": id, "uses": [uses]}), &line)
    };
    let graph = [
        run("d", "downhill", [12.0, -100.0], [12.0, 0.0]),
        feature(
            json!({"id": "l", "liftType": "chair_lift"}),
            &[[6.9, 45.3, 1500.0], [6.9, 45.31, 2000.0]],
        ),
    ];
    let off = [
        run("n1", "nordic", [17.0, -2.0], [17.0, 55.0]),
        run("n2", "nordic", [6.0, -100.0], [6.0, -3.0]),
        run("t", "skitour", [-104.0, 0.0], [-4.0, 0.0]),
    ];
    let (with, _) = small(&[&graph[..1], &off[..]].concat(), &graph[1..]);
    let (without, _) = small(&graph[..1], &graph[1..]);
    // The descent and the nordic run that ends 6 m from both ends join the lift.
    let bottom = lift(&with, "l").0;
    assert_eq!(
        [end(&with, "d"), end(&with, "n2")],
        [bottom.clone(), bottom.clone()]
    );
    // The descent and the lift are as without the runs out of the graph.
    let lines = |bundle: &Value| {
        let d = &item(bundle, "runs", "d")["segments"];
        let d: Vec<Value> = d
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["line"].clone())
            .collect();
        (d, item(bundle, "lifts", "l")["line"].clone())
    };
    assert_eq!(lines(&with), lines(&without));
}

#[test]
fn a_run_out_of_the_graph_that_ends_on_a_point_of_it_does_not_move_its_node() {
    // Two lifts start on one point and a descent ends 12 m east of it: their node is on the
    // point of the lifts. A nordic run ends on the very point of the descent, as on one point of
    // OpenStreetMap, whatever the order of their ids.
    let (x, y) = (|m: f64| 6.9 + east(m, 45.3), |m: f64| 45.3 + degrees(m));
    let lifts = [("l1", 0.0), ("l2", 300.0)].map(|(id, top)| {
        let line = [[6.9, 45.3, 1500.0], [x(top), y(1000.0), 2000.0]];
        feature(json!({"id": id, "liftType": "chair_lift"}), &line)
    });
    let run = |id: &str, uses: &str, from: [f64; 2]| {
        let line = [[x(from[0]), y(from[1]), 1600.0], [x(12.0), 45.3, 1500.0]];
        feature(json!({"id": id, "uses": [uses]}), &line)
    };
    let descent = run("d", "downhill", [12.0, -100.0]);
    let lines = |runs: &[Value]| {
        let (bundle, _) = small(runs, &lifts);
        let lines = ["l1", "l2"].map(|id| item(&bundle, "lifts", id)["line"].clone());
        let descent = item(&bundle, "runs", "d")["segments"][0]["line"].clone();
        assert_eq!(descent[1], json!([6.9, 45.3, 1500.0]));
        (segments(&bundle, "d").len(), descent, lines)
    };
    let without = lines(std::slice::from_ref(&descent));
    for nordic in ["a", "z"] {
        let nordic = run(nordic, "nordic", [112.0, 0.0]);
        assert_eq!(lines(&[descent.clone(), nordic]), without);
    }
}

#[test]
fn an_end_out_of_the_graph_joins_the_node_of_it_within_15_metres_before_a_closer_end() {
    // `n` ends 10 m east of the bottom of a lift and `m` 19 m east, 9 m from `n`.
    let (x, y) = (|m: f64| 6.9 + east(m, 45.3), |m: f64| 45.3 + degrees(m));
    let chair = feature(
        json!({"id": "l", "liftType": "chair_lift"}),
        &[[6.9, 45.3, 1500.0], [6.9, 45.31, 2000.0]],
    );
    let nordic = |id: &str, metres: f64, from: f64| {
        let line = [[x(metres), y(from), 1500.0], [x(metres), 45.3, 1500.0]];
        feature(json!({"id": id, "uses": ["nordic"]}), &line)
    };
    let (bundle, _) = small(
        &[nordic("n", 10.0, -100.0), nordic("m", 19.0, 100.0)],
        &[chair],
    );
    let bottom = lift(&bundle, "l").0;
    assert_eq!(end(&bundle, "n"), bottom);
    assert_ne!(end(&bundle, "m"), bottom);
    let m = &item(&bundle, "runs", "m")["segments"][0]["line"];
    assert_eq!(m[1], json!([x(19.0), 45.3, 1500.0]));
}

#[test]
fn a_node_is_at_the_position_that_most_of_its_ends_share() {
    // Two runs end on one point of OpenStreetMap, and a lift starts 5 m west of it.
    let run = |id: &str, line: &[[f64; 3]]| feature(json!({"id": id, "uses": ["downhill"]}), line);
    let a = run("a", &[[0.0, 0.001, 300.0], [0.0, 0.0, 200.0]]);
    let b = run("b", &[[0.001, 0.001, 300.0], [0.0, 0.0, 200.0]]);
    let lift = feature(
        json!({"id": "l", "liftType": "chair_lift"}),
        &[[-degrees(5.0), 0.0, 200.0], [-degrees(5.0), -0.001, 300.0]],
    );
    let (bundle, _) = small(&[a, b], &[lift]);
    let shared = json!([0.0, 0.0, 200.0]);
    for run in 0..2 {
        let segments = bundle["runs"][run]["segments"].as_array().unwrap();
        let line = segments[segments.len() - 1]["line"].as_array().unwrap();
        assert_eq!(line[line.len() - 1], shared, "run {run}");
    }
    let lift = &bundle["lifts"][0];
    assert_eq!(lift["line"][0], shared);
    assert_eq!(lift["from"], bundle["runs"][0]["segments"][0]["to"]);
}

#[test]
fn a_lift_longer_than_15_metres_keeps_two_nodes_when_ends_between_its_ends_chain_them() {
    // The start of `r` is 13 m from the bottom of the 25 m lift and 13.9 m from its top, as a
    // magic carpet of Val Cenis is between its runs: one chain of ends closer than 15 m.
    let lift = feature(
        json!({"id": "l", "liftType": "magic_carpet"}),
        &[[0.0, 0.0, 100.0], [degrees(25.0), 0.0, 102.0]],
    );
    let run = feature(
        json!({"id": "r", "uses": ["downhill"]}),
        &[
            [degrees(12.0), degrees(5.0), 100.0],
            [degrees(12.0), 0.001, 50.0],
        ],
    );
    let (bundle, report) = small(&[run], &[lift]);
    assert_eq!(report.left_out, Vec::<(String, String)>::new());
    let lift = &bundle["lifts"][0];
    assert_ne!(lift["from"], lift["to"]);
    assert_eq!(bundle["runs"][0]["segments"][0]["from"], lift["from"]);
}

#[test]
fn a_run_longer_than_15_metres_keeps_two_nodes_when_ends_between_its_ends_chain_them() {
    // The start of `b` is 5 m from the middle of the 25 m run `a`, which it cuts there.
    let a = feature(
        json!({"id": "a", "uses": ["downhill"]}),
        &[[0.0, 0.0, 100.0], [degrees(25.0), 0.0, 90.0]],
    );
    let b = feature(
        json!({"id": "b", "uses": ["downhill"]}),
        &[
            [degrees(12.0), degrees(5.0), 100.0],
            [degrees(12.0), 0.001, 50.0],
        ],
    );
    let (bundle, _) = small(&[a, b], &[]);
    let segments = &bundle["runs"][0]["segments"];
    assert_eq!(segments.as_array().unwrap().len(), 1);
    assert_ne!(segments[0]["from"], segments[0]["to"]);
    assert_eq!(
        bundle["runs"][1]["segments"][0]["from"],
        segments[0]["from"]
    );
}

#[test]
fn a_resort_across_the_antimeridian_is_refused_and_one_beside_it_is_not() {
    let bundle = |lines: &[[[f64; 3]; 2]]| {
        let lifts: Vec<Value> = lines
            .iter()
            .enumerate()
            .map(|(i, line)| feature(json!({"id": format!("l{i}"), "liftType": "gondola"}), line))
            .collect();
        let lifts = json!({"type": "FeatureCollection", "features": lifts}).to_string();
        let inputs = [station("ski_areas"), b"{\"features\":[]}".to_vec()];
        make([&inputs[0], &inputs[1], lifts.as_bytes()], &OPTIONS)
            .map(|(bytes, _)| {
                serde_json::from_slice::<Value>(&bytes).unwrap()["resort"]["bbox"].clone()
            })
            .map_err(|error| error.reason)
    };
    let refused = Err(
        "the runs and lifts of the ski area a1 cross the antimeridian, which the bbox of a bundle \
         does not wrap"
            .to_owned(),
    );
    // One lift across ±180°, then two lifts whose box is smaller across ±180° than without.
    let across = [[179.9995, 0.0, 100.0], [-179.9995, 0.001, 200.0]];
    assert_eq!(bundle(&[across]), refused);
    let (west, east) = (
        [[-90.0, 0.0, 100.0], [-90.0, 0.001, 200.0]],
        [[90.000_001, 0.0, 100.0], [90.000_001, 0.001, 200.0]],
    );
    assert_eq!(bundle(&[west, east]), refused);
    // As small either way, or beside ±180° without crossing it: the box goes from west to east.
    let half = [[90.0, 0.0, 100.0], [90.0, 0.001, 200.0]];
    assert_eq!(bundle(&[west, half]), Ok(json!([-90.0, 0.0, 90.0, 0.001])));
    let beside = [[179.999, 0.0, 100.0], [180.0, 0.001, 200.0]];
    assert_eq!(bundle(&[beside]), Ok(json!([179.999, 0.0, 180.0, 0.001])));
}

#[test]
fn positions_at_the_limits_of_the_contract_are_kept_and_beyond_them_left_out() {
    let run = |id: &str, line: &[[f64; 3]]| feature(json!({"id": id, "uses": ["nordic"]}), line);
    let (bundle, report) = small(
        &[
            run("in", &[[-180.0, -90.0, -500.0], [-179.0, 90.0, 9000.0]]),
            run("west", &[[-180.000_001, 0.0, 0.0], [0.0, 0.0, 0.0]]),
            run("east", &[[180.000_001, 0.0, 0.0], [0.0, 0.0, 0.0]]),
            run("south", &[[0.0, -90.000_001, 0.0], [0.0, 0.0, 0.0]]),
            run("north", &[[0.0, 90.000_001, 0.0], [0.0, 0.0, 0.0]]),
            run("low", &[[0.0, 0.0, -500.001], [0.0, 0.0, 0.0]]),
            run("high", &[[0.0, 0.0, 9000.001], [0.0, 0.0, 0.0]]),
            run("one", &[[0.0, 0.0, 0.0]]),
        ],
        &[],
    );
    assert_eq!(
        bundle["resort"]["bbox"],
        json!([-180.0, -90.0, -179.0, 90.0])
    );
    assert_eq!(bundle["runs"].as_array().unwrap().len(), 1);
    // The east limit, in a resort of its own: one across ±180° is refused.
    let (east, _) = small(
        &[run("in", &[[179.0, -90.0, -500.0], [180.0, 90.0, 9000.0]])],
        &[],
    );
    assert_eq!(east["resort"]["bbox"], json!([179.0, -90.0, 180.0, 90.0]));
    let left_out = ["east", "high", "low", "north", "one", "south", "west"].map(|id| {
        let why = if id == "one" {
            "its line has fewer than two positions"
        } else {
            "a position is out of range"
        };
        (format!("run {id}"), why.to_owned())
    });
    assert_eq!(report.left_out, left_out);
}

#[test]
fn ids_twice_in_the_input_or_that_are_no_bundle_ids_are_left_out() {
    let run = |id: &str, lon: f64| {
        feature(
            json!({"id": id, "uses": ["downhill"]}),
            &[[lon, 0.0, 200.0], [lon, 0.01, 100.0]],
        )
    };
    let (longest, too_long) = ("x".repeat(128), "x".repeat(129));
    let runs = [
        run("twice", 0.0),
        run("r-1.b_2", 0.1),
        run("twice", 0.2),
        run("R1", 0.3),
        run(&longest, 0.4),
        run(&too_long, 0.5),
        run("r-", 0.6),
        run("twice", 0.7),
    ];
    let (bundle, report) = small(&runs, &[]);
    let ids: Vec<&str> = bundle["runs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["r-1.b_2", &longest]);
    let left_out = [
        ("R1", "its id is not an id of the bundle"),
        ("r-", "its id is not an id of the bundle"),
        ("twice", "its id is twice in the input"),
        (&too_long, "its id is not an id of the bundle"),
    ];
    assert_eq!(
        report.left_out,
        left_out.map(|(id, why)| (format!("run {id}"), why.to_owned()))
    );
}

#[test]
fn an_area_missing_from_the_ski_areas_is_an_error_that_writes_nothing() {
    let inputs = ["ski_areas", "runs", "lifts"].map(station);
    let error = make(
        [&inputs[0], &inputs[1], &inputs[2]],
        &Options {
            area: "a9",
            ..OPTIONS
        },
    )
    .unwrap_err();
    assert_eq!(error.reason, "no ski area a9 in the ski areas");
    let error = make(
        [&inputs[0], b"{\"features\":[]}", b"{\"features\":[]}"],
        &OPTIONS,
    )
    .unwrap_err();
    assert_eq!(
        error.reason,
        "the ski area a1 has no run nor lift to bundle"
    );
    let area = |name: &str| {
        format!(
            "{{\"type\":\"Feature\",\"properties\":{{\"id\":\"a1\",\"name\":{name}}},\"geometry\":null}}"
        )
    };
    for (areas, reason) in [
        (
            format!("{{\"features\":[{}]}}", area("\" \"")),
            "the ski area a1 has no name",
        ),
        (
            format!("{{\"features\":[{},{}]}}", area("\"A\""), area("\"A\"")),
            "the ski area a1 is twice in the ski areas",
        ),
    ] {
        let error = make([areas.as_bytes(), &inputs[1], &inputs[2]], &OPTIONS).unwrap_err();
        assert_eq!(error.reason, reason);
    }
}

#[test]
fn an_input_that_is_no_feature_collection_is_an_error_with_its_reason() {
    let areas = station("ski_areas");
    let cases = [
        (
            &b"{\"type\":\"FeatureCollection\"}"[..],
            "the runs: no features at line 1 column 28",
        ),
        (
            b"[]",
            "the runs: invalid type: sequence, expected a feature collection at line 1 column 1",
        ),
        (
            b"{\"features\":{}}",
            "the runs: invalid type: map, expected an array of features at line 1 column 13",
        ),
        (
            b"{\"features\":[],\"features\":[]}",
            "the runs: the key features is twice at line 1 column 26",
        ),
        (
            b"{\"features\":[]} []",
            "the runs: trailing characters at line 1 column 17",
        ),
    ];
    let reasons = cases.map(|(runs, _)| {
        make([&areas, runs, b"{\"features\":[]}"], &OPTIONS)
            .unwrap_err()
            .reason
    });
    assert_eq!(reasons, cases.map(|(_, reason)| reason));
}

/// Values of an option that give a bundle, values that break the contract, and the options that
/// hold a value.
type Case = (
    &'static [&'static str],
    &'static [&'static str],
    fn(&str) -> Options<'_>,
);

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one table of the values of each option"
)]
fn options_that_break_the_contract_are_errors_and_the_others_give_bundles() {
    let inputs = ["ski_areas", "runs", "lifts"].map(station);
    let bundle = |options: &Options| {
        make([&inputs[0], &inputs[1], &inputs[2]], options).map(|(bytes, _)| check(&bytes))
    };
    let cases: [Case; 5] = [
        (&["AR", "JP"], &["cl", "C", "CHL", "C1", ""], |v| Options {
            country: v,
            ..OPTIONS
        }),
        (
            &[
                "UTC",
                "Europe/Paris",
                "America/Argentina/Mendoza",
                "Etc/GMT+3",
                "America/Port-au-Prince",
                "Asia/Ho_Chi_Minh",
                "Africa/Dar_es_Salaam",
            ],
            &[
                "utc",
                "Europe",
                "europe/Paris",
                "Eur0pe/Paris",
                "Europe//Paris",
                "Europe/",
                "Europe/Par is",
                "/Paris",
                "",
            ],
            |v| Options {
                timezone: v,
                ..OPTIONS
            },
        ),
        (
            &["11", "112", "911", "123456"],
            &["1", "1234567", "11a", "+33", ""],
            |v| Options {
                emergency_number: v,
                ..OPTIONS
            },
        ),
        (
            &["north_america", "japan"],
            &["Europe", "europa", ""],
            |v| Options {
                difficulty_convention: v,
                ..OPTIONS
            },
        ),
        (
            &[
                "2024-02-29T23:59:59Z",
                "2000-02-29T00:00:00Z",
                "2026-12-31T00:00:00Z",
                "2026-01-01T00:00:00Z",
            ],
            &[
                "2023-02-29T00:00:00Z",
                "1900-02-29T00:00:00Z",
                "2026-04-31T00:00:00Z",
                "2026-13-01T00:00:00Z",
                "2026-00-10T00:00:00Z",
                "2026-01-00T00:00:00Z",
                "2026-01-01T24:00:00Z",
                "2026-01-01T00:60:00Z",
                "2026-01-01T00:00:60Z",
                "2026-01-01 00:00:00Z",
                "2026-01-01T00:00:00",
                "2026-01-01T00:00:00+01:00",
                "2026/01/01T00:00:00Z",
                "2026-01-01T00-00:00Z",
                "2026-01-01T00:00-00Z",
                "2026-01-01T00:00:00z",
                "2026-1-01T00:00:00Z",
                "+026-01-01T00:00:00Z",
                "",
            ],
            |v| Options {
                generated_at: v,
                ..OPTIONS
            },
        ),
    ];
    for (good, bad, options) in cases {
        for value in good {
            assert_eq!(bundle(&options(value)), Ok(Ok(())), "{value}");
        }
        for value in bad {
            assert!(
                bundle(&options(value))
                    .unwrap_err()
                    .reason
                    .ends_with(&format!("{value:?} breaks the contract")),
                "{value}"
            );
        }
    }
    let error = bundle(&Options {
        area: "A1",
        ..OPTIONS
    })
    .unwrap_err();
    assert_eq!(error.reason, "the area \"A1\" breaks the contract");
}
