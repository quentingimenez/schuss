//! Odd objects of `OpenSkiMap`: one that belongs to another ski area, or to none, changes nothing
//! in the bundle, and one of the ski area is left out with its reason. The export of a whole
//! country must never stop on one of them.

#![allow(clippy::unwrap_used, reason = "a failed unwrap fails the test")]

mod common;

use common::{OPTIONS, check, make, station, station_bundle};
use serde_json::{Value, json};

/// The features of a file of the station, then `odd`.
fn with(file: &str, odd: &[Value]) -> Vec<u8> {
    let mut collection: Value = serde_json::from_slice(&station(file)).unwrap();
    let features = collection["features"].as_array_mut().unwrap();
    features.extend_from_slice(odd);
    collection.to_string().into_bytes()
}

/// A feature with these properties and this geometry.
fn feature(properties: Value, geometry: Value) -> Value {
    let mut feature = json!({"type": "Feature"});
    feature["properties"] = properties;
    feature["geometry"] = geometry;
    feature
}

/// `base` with the keys of `extra`, which replace its own.
fn merged(mut base: Value, extra: Value) -> Value {
    let Value::Object(extra) = extra else {
        panic!("{extra} is no object");
    };
    base.as_object_mut().unwrap().extend(extra);
    base
}

/// A line of two positions that touches no run nor lift of the station.
fn line() -> Value {
    json!({"type": "LineString", "coordinates": [[10.0, 10.0, 200.0], [10.001, 10.001, 100.0]]})
}

#[test]
fn odd_objects_of_another_ski_area_or_of_none_change_nothing() {
    let other = json!([{"type": "Feature", "properties": {"id": "a2"}, "geometry": null}]);
    let of = |id: &str, extra: Value| {
        let base =
            json!({"id": id, "status": "operating", "uses": ["downhill"], "skiAreas": other});
        merged(base, extra)
    };
    let odd = [
        feature(of("o1", json!({"oneway": "yes"})), line()),
        feature(of("o2", json!({"skiAreas": null})), line()),
        feature(Value::Null, line()),
        json!({"type": "Feature"}),
        json!(42),
        feature(
            of("o3", json!({})),
            json!({"type": "MultiPoint", "coordinates": [[0.0, 0.0], [1.0, 1.0]]}),
        ),
        feature(
            of("o4", json!({})),
            json!({"type": "GeometryCollection", "geometries": [line()]}),
        ),
        feature(
            of("o5", json!({})),
            json!({"type": "LineString", "coordinates": [[1, 1, null], [2, 2, 3]]}),
        ),
        feature(
            of(
                "o6",
                json!({"skiAreas": [null, 3, {"properties": null}, {"properties": {"id": 1}}]}),
            ),
            line(),
        ),
        feature(json!({"id": 7, "skiAreas": other}), line()),
    ];
    let areas = [
        feature(Value::Null, Value::Null),
        feature(json!({"id": "a2", "name": 12}), Value::Null),
        feature(json!({"id": 5, "name": "Five"}), Value::Null),
        json!("a1"),
    ];
    let (bytes, report) = make(
        [
            &with("ski_areas", &areas),
            &with("runs", &odd),
            &with("lifts", &odd),
        ],
        &OPTIONS,
    )
    .unwrap();
    let (station, station_report) = station_bundle();
    assert_eq!(bytes, station);
    assert_eq!(report.left_out, station_report.left_out);
    assert_eq!(
        report.other_areas,
        station_report.other_areas + 2 * odd.len()
    );
}

#[test]
fn odd_objects_of_the_ski_area_are_left_out_with_their_reason() {
    let area = json!([{"type": "Feature", "properties": {"id": "a1"}, "geometry": null}]);
    let of = |id: Value, extra: Value| {
        merged(
            json!({"id": id, "status": "operating", "skiAreas": area}),
            extra,
        )
    };
    let run = |id: &str, extra: Value| merged(of(json!(id), json!({"uses": ["downhill"]})), extra);
    let lift =
        |id: &str, extra: Value| merged(of(json!(id), json!({"liftType": "chair_lift"})), extra);
    let positions = |coordinates: Value| json!({"type": "LineString", "coordinates": coordinates});
    let runs = [
        feature(run("r", json!({})), line()),
        feature(run("r1", json!({"name": 12})), line()),
        feature(run("r2", json!({"uses": "downhill"})), line()),
        feature(run("r3", json!({"difficulty": ["easy"]})), line()),
        feature(run("r4", json!({"status": 1})), line()),
        feature(run("r5", json!({"ref": false})), line()),
        feature(
            run("r6", json!({})),
            json!({"type": "MultiPoint", "coordinates": [[0.0, 0.0], [1.0, 1.0]]}),
        ),
        feature(
            run("r7", json!({})),
            json!({"type": "GeometryCollection", "geometries": [line()]}),
        ),
        feature(
            run("r8", json!({})),
            positions(json!([[1, 1, null], [2, 2, 3]])),
        ),
        feature(run("r9", json!({})), positions(json!([[1], [2, 2, 3]]))),
        feature(
            run("ra", json!({})),
            positions(json!([[1, 1, 1, 1], [2, 2, 3]])),
        ),
        feature(run("rb", json!({})), positions(json!("[[1, 1], [2, 2]]"))),
        feature(of(json!(12), json!({"uses": ["downhill"]})), line()),
        feature(of(Value::Null, json!({"uses": ["downhill"]})), line()),
    ];
    let lifts = [
        feature(lift("l1", json!({"oneway": "yes"})), line()),
        feature(lift("l2", json!({"liftType": 7})), line()),
        feature(lift("l3", json!({"occupancy": "4"})), line()),
        feature(lift("l4", json!({"duration": true})), line()),
        feature(lift("l5", json!({"bubble": "no"})), line()),
        feature(lift("l6", json!({"heating": 0})), line()),
    ];
    let collection = |features: &[Value]| {
        json!({"type": "FeatureCollection", "features": features})
            .to_string()
            .into_bytes()
    };
    let (bytes, report) = make(
        [
            &station("ski_areas"),
            &collection(&runs),
            &collection(&lifts),
        ],
        &OPTIONS,
    )
    .unwrap();
    check(&bytes).unwrap();
    let bundle: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(bundle["runs"].as_array().unwrap().len(), 1);
    assert_eq!(bundle["runs"][0]["id"], "r");
    assert_eq!(bundle["lifts"], json!([]));
    let left_out = [
        ("lift l1", "its oneway is not a boolean"),
        ("lift l2", "its liftType is not a text"),
        ("lift l3", "its occupancy is not a number"),
        ("lift l4", "its duration is not a number"),
        ("lift l5", "its bubble is not a boolean"),
        ("lift l6", "its heating is not a boolean"),
        ("run 12", "its id is not a text"),
        ("run null", "its id is not a text"),
        ("run r1", "its name is not a text"),
        ("run r2", "its uses is not a list of texts"),
        ("run r3", "its difficulty is not a text"),
        ("run r4", "its status is not a text"),
        ("run r5", "its ref is not a text"),
        ("run r6", "its geometry is not one line"),
        ("run r7", "its geometry is not one line"),
        ("run r8", "a position is not two or three numbers"),
        ("run r9", "a position is not two or three numbers"),
        ("run ra", "a position is not two or three numbers"),
        ("run rb", "its geometry is not one line"),
    ];
    assert_eq!(
        report.left_out,
        left_out.map(|(what, why)| (what.to_owned(), why.to_owned()))
    );
}
