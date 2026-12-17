//! The connectivity of a resort (`Resort::connectivity`, API 1, `docs/specs/connexite.md`): the
//! reference station field by field, a small graph for each criterion of the spec, what changes
//! nothing, and properties against the words of the spec, computed apart, walk by walk.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use proptest::prelude::*;
use proptest::sample::Index;
use schuss_core::{Connectivity, open_bundle};
use serde_json::{Value, json};

/// The kinds of run of format 1: the first two are in the graph.
const KINDS: [&str; 8] = [
    "downhill",
    "connection",
    "nordic",
    "skitour",
    "sled",
    "snow_park",
    "hike",
    "playground",
];

/// A run of a small graph: its id, its kind and its segments, from node to node.
type Run = (String, &'static str, Vec<(u8, u8)>);

/// A lift of a small graph: its id, its bottom and top nodes, and whether it allows descent.
type Lift = (String, u8, u8, bool);

fn run(id: &str, kind: &'static str, segments: &[(u8, u8)]) -> Run {
    (id.to_owned(), kind, segments.to_vec())
}

fn lift(id: &str, from: u8, to: u8, allows_descent: bool) -> Lift {
    (id.to_owned(), from, to, allows_descent)
}

/// A bundle of `nodes` nodes, `n0`, `n1`…, along the equator, with `runs` and `lifts`.
fn bundle(nodes: u8, runs: &[Run], lifts: &[Lift]) -> Value {
    let id = |node: u8| format!("n{node}");
    let lon = |node: u8| f64::from(node) / 1000.0;
    let line = |from: u8, to: u8| json!([[lon(from), 0, null], [lon(to), 0, null]]);
    let nodes: Vec<Value> = (0..nodes)
        .map(
            |node| json!({ "id": id(node), "lon": lon(node), "lat": 0, "ele": null, "name": null }),
        )
        .collect();
    let runs: Vec<Value> = runs
        .iter()
        .map(|(run, kind, segments)| {
            let segments: Vec<Value> = segments
                .iter()
                .map(
                    |&(from, to)| json!({ "from": id(from), "to": id(to), "line": line(from, to) }),
                )
                .collect();
            json!({ "id": run, "name": null, "ref": null, "kind": kind, "difficulty": null,
                "segments": segments })
        })
        .collect();
    let lifts: Vec<Value> = lifts
        .iter()
        .map(|(lift, from, to, allows_descent)| {
            json!({ "id": lift, "name": null, "ref": null, "kind": "chair_lift", "from": id(*from),
                "to": id(*to), "line": line(*from, *to), "allows_descent": allows_descent,
                "occupancy": null, "duration_s": null, "bubble": null, "heated": null,
                "opening_hours": null })
        })
        .collect();
    json!({
        "format": "schuss.bundle", "format_version": 1, "generated_at": "2026-12-17T00:00:00Z",
        "license": "ODbL-1.0", "attribution": "© OpenStreetMap contributors",
        "resort": { "id": "petit", "name": "Petit", "country": "FR", "timezone": "Europe/Paris",
            "emergency_number": "112", "difficulty_convention": "europe", "bbox": [0, 0, 1, 1],
            "website": null },
        "nodes": nodes, "runs": runs, "lifts": lifts, "pois": [], "tiles": null,
    })
}

fn connectivity_of(bundle: &Value) -> Connectivity {
    open_bundle(bundle.to_string().as_bytes())
        .unwrap()
        .connectivity()
}

/// The connectivity of a small graph.
fn of(nodes: u8, runs: &[Run], lifts: &[Lift]) -> Connectivity {
    connectivity_of(&bundle(nodes, runs, lifts))
}

/// A connectivity: the runs of the graph and those connected, the lifts and those connected, the
/// areas, then the ids of the runs and of the lifts that are not connected.
fn result(runs: [u32; 2], lifts: [u32; 2], areas: u32, unconnected: [&[&str]; 2]) -> Connectivity {
    let owned = |ids: &[&str]| -> Vec<String> { ids.iter().map(|&id| id.to_owned()).collect() };
    Connectivity {
        runs: runs[0],
        connected_runs: runs[1],
        lifts: lifts[0],
        connected_lifts: lifts[1],
        areas,
        unconnected_runs: owned(unconnected[0]),
        unconnected_lifts: owned(unconnected[1]),
    }
}

fn pralouvet() -> Value {
    let text = std::fs::read_to_string("../fixtures/pralouvet-1850/bundle.json").unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn the_connectivity_of_pralouvet_1850_is_its_expected_connectivity() {
    let expected = std::fs::read_to_string("../fixtures/pralouvet-1850/expected/connectivity.json");
    let expected: Value = serde_json::from_str(&expected.unwrap()).unwrap();
    let found = connectivity_of(&pralouvet());
    assert_eq!(
        json!({
            "runs": found.runs,
            "connected_runs": found.connected_runs,
            "lifts": found.lifts,
            "connected_lifts": found.connected_lifts,
            "areas": found.areas,
            "unconnected_runs": found.unconnected_runs,
            "unconnected_lifts": found.unconnected_lifts,
        }),
        expected
    );
}

#[test]
fn a_run_with_one_segment_not_connected_is_not_connected() {
    // Criterion 1: a lift from n0 up to n1; n2, below n1, is a dead end.
    let runs = [
        run("r-first", "downhill", &[(1, 2), (1, 0)]),
        run("r-last", "downhill", &[(1, 0), (1, 2)]),
        run("r-home", "downhill", &[(1, 0)]),
    ];
    let lifts = [lift("l-up", 0, 1, false)];
    let expected = result([3, 1], [1, 1], 1, [&["r-first", "r-last"], &[]]);
    assert_eq!(of(3, &runs, &lifts), expected);
}

#[test]
fn a_loop_of_runs_without_a_lift_is_not_connected() {
    // Criterion 2: a downhill run and a connection that goes back up, endlessly; the area of n2
    // and n3, apart, connects nothing of the loop.
    let runs = [
        run("r-down", "downhill", &[(0, 1)]),
        run("r-up", "connection", &[(1, 0)]),
        run("r-area", "downhill", &[(3, 2)]),
    ];
    let lifts = [lift("l-area", 2, 3, false)];
    let expected = result([3, 1], [1, 1], 1, [&["r-down", "r-up"], &[]]);
    assert_eq!(of(4, &runs, &lifts), expected);
}

#[test]
fn a_loop_that_a_lift_leaves_without_return_is_not_connected() {
    // Criterion 3: the loop of n0 and n1, and a lift from n1 up to n2, where no run starts.
    let runs = [
        run("r-down", "downhill", &[(0, 1)]),
        run("r-up", "connection", &[(1, 0)]),
    ];
    let lifts = [lift("l-away", 1, 2, false)];
    let expected = result([2, 0], [1, 0], 0, [&["r-down", "r-up"], &["l-away"]]);
    assert_eq!(of(3, &runs, &lifts), expected);
}

#[test]
fn a_lift_that_allows_descent_can_be_the_only_way_back() {
    // Criterion 4: from n0, a chair lift up to n1 and a drag lift up to n2; a run from n2 down to
    // n1. Only the descent of the chair lift leads back from n1 to n0.
    let runs = [run("r-wood", "downhill", &[(2, 1)])];
    let lifts = |descent| [lift("l-chair", 0, 1, descent), lift("l-drag", 0, 2, false)];
    let connected = result([1, 1], [2, 2], 1, [&[], &[]]);
    assert_eq!(of(3, &runs, &lifts(true)), connected);
    let not = result([1, 0], [2, 0], 0, [&["r-wood"], &["l-chair", "l-drag"]]);
    assert_eq!(of(3, &runs, &lifts(false)), not);
}

#[test]
fn a_segment_from_a_node_to_itself_is_connected_when_the_node_is_in_an_area() {
    // Criterion 5: n0 and n1 make an area; n2 has no lift; from n3, a lift leaves without return.
    let runs = [
        run("r-down", "downhill", &[(1, 0)]),
        run("r-bottom", "downhill", &[(0, 0)]),
        run("r-top", "connection", &[(1, 1)]),
        run("r-alone", "downhill", &[(2, 2)]),
        run("r-foot", "downhill", &[(3, 3)]),
    ];
    let lifts = [lift("l-up", 0, 1, false), lift("l-away", 3, 4, false)];
    let expected = result([5, 3], [2, 1], 1, [&["r-alone", "r-foot"], &["l-away"]]);
    assert_eq!(of(5, &runs, &lifts), expected);
}

#[test]
fn a_run_of_another_kind_changes_nothing_even_when_it_closes_a_loop() {
    // Criterion 6: a lift from n0 up to n1, a run from n1 down to n2, and a run of each kind from
    // n2 back to n0. Only a downhill run or a connection closes the loop.
    let lifts = [lift("l-up", 0, 1, false)];
    let down = run("r-down", "downhill", &[(1, 2)]);
    let without = of(3, std::slice::from_ref(&down), &lifts);
    assert_eq!(without, result([1, 0], [1, 0], 0, [&["r-down"], &["l-up"]]));
    for (index, &kind) in KINDS.iter().enumerate() {
        let found = of(3, &[down.clone(), run("r-back", kind, &[(2, 0)])], &lifts);
        if index < 2 {
            assert_eq!(found, result([2, 2], [1, 1], 1, [&[], &[]]), "{kind}");
        } else {
            assert_eq!(found, without, "{kind}");
        }
    }
}

#[test]
fn two_sectors_apart_make_two_areas_and_keep_their_runs_connected() {
    // Criterion 7: n0 and n1, n2 and n3, each with its lift and its run; a connection goes from the
    // first to the second, one way.
    let runs = [
        run("r-one", "downhill", &[(1, 0)]),
        run("r-two", "downhill", &[(3, 2)]),
        run("r-link", "connection", &[(0, 2)]),
    ];
    let lifts = [lift("l-one", 0, 1, false), lift("l-two", 2, 3, false)];
    let expected = result([3, 2], [2, 2], 2, [&["r-link"], &[]]);
    assert_eq!(of(4, &runs, &lifts), expected);
}

#[test]
fn a_bundle_without_a_run_of_the_graph_nor_a_lift_gives_zeros() {
    // Criterion 8: cross-country skiing only, then nothing at all.
    let nordic = [run("r-fond", "nordic", &[(0, 1), (1, 0)])];
    let zeros = result([0, 0], [0, 0], 0, [&[], &[]]);
    assert_eq!(of(2, &nordic, &[]), zeros);
    assert_eq!(of(0, &[], &[]), zeros);
}

#[test]
fn the_order_of_the_bundle_changes_nothing() {
    // Criterion 9: every list of the reference station reversed, and the segments of each run.
    let mut bundle = pralouvet();
    for list in ["nodes", "runs", "lifts", "pois"] {
        bundle[list].as_array_mut().unwrap().reverse();
    }
    for run in bundle["runs"].as_array_mut().unwrap() {
        run["segments"].as_array_mut().unwrap().reverse();
    }
    assert_eq!(connectivity_of(&bundle), connectivity_of(&pralouvet()));
}

#[test]
fn the_lists_are_sorted_by_their_utf8_bytes() {
    // Criterion 10: nothing is connected, and the bundle lists the ids in another order.
    let ids = ["r9", "r_1", "r10", "r.1", "r-2"];
    let runs: Vec<Run> = ids
        .iter()
        .map(|id| run(id, "downhill", &[(0, 1)]))
        .collect();
    let lift_id = |id: &str| id.replacen('r', "l", 1);
    let lifts: Vec<Lift> = ids
        .iter()
        .map(|id| lift(&lift_id(id), 0, 2, false))
        .collect();
    let runs_sorted = ["r-2", "r.1", "r10", "r9", "r_1"];
    let lifts_sorted = ["l-2", "l.1", "l10", "l9", "l_1"];
    let expected = result([5, 0], [5, 0], 0, [&runs_sorted, &lifts_sorted]);
    assert_eq!(of(3, &runs, &lifts), expected);
}

#[test]
fn a_lone_lift_that_allows_descent_is_connected_and_makes_an_area() {
    // Criterion 11, and the same lift without descent.
    let alone = |descent| of(2, &[], &[lift("l-alone", 0, 1, descent)]);
    assert_eq!(alone(true), result([0, 0], [1, 1], 1, [&[], &[]]));
    assert_eq!(alone(false), result([0, 0], [1, 0], 0, [&[], &["l-alone"]]));
}

#[test]
fn places_and_runs_out_of_the_graph_change_nothing() {
    let mut bundle = pralouvet();
    bundle["pois"] = json!([]);
    let in_graph = |run: &Value| KINDS[..2].contains(&run["kind"].as_str().unwrap());
    let runs = bundle["runs"].as_array_mut().unwrap();
    let before = runs.len();
    runs.retain(in_graph);
    assert!(runs.len() < before);
    assert_eq!(connectivity_of(&bundle), connectivity_of(&pralouvet()));
}

/// A small graph: its number of nodes, its runs and its lifts.
#[derive(Debug, Clone)]
struct Graph {
    nodes: u8,
    runs: Vec<Run>,
    lifts: Vec<Lift>,
}

/// Small graphs of 2 to 6 nodes, with runs of every kind, three in four in the graph. The ids
/// are a letter, a separator or none, and a number: `r-2`, `r.1`, `r10`, `r_1`.
fn graphs() -> impl Strategy<Value = Graph> {
    (2..=6u8)
        .prop_flat_map(|nodes| {
            let kind = prop_oneof![3 => 0..2usize, 1 => 2..KINDS.len()];
            let segments = prop::collection::vec((0..nodes, 0..nodes), 1..=3);
            let lift = (0..nodes, 1..nodes, any::<bool>(), 0..4usize);
            let runs = prop::collection::vec((kind, segments, 0..4usize), 0..=6);
            (Just(nodes), runs, prop::collection::vec(lift, 0..=4))
        })
        .prop_map(|(nodes, runs, lifts)| {
            let id = |letter, index, separator: usize| {
                format!("{letter}{}{index}", ["", "-", ".", "_"][separator])
            };
            let runs = runs.into_iter().enumerate();
            let lifts = lifts.into_iter().enumerate();
            Graph {
                nodes,
                runs: runs
                    .map(|(index, (kind, segments, separator))| {
                        (id('r', index, separator), KINDS[kind], segments)
                    })
                    .collect(),
                lifts: lifts
                    .map(|(index, (from, step, descent, separator))| {
                        let to = (from + step) % nodes;
                        (id('l', index, separator), from, to, descent)
                    })
                    .collect(),
            }
        })
}

/// The connectivity of `graph` by the words of the spec, apart from the core: a skier who takes a
/// segment can come back to its start by a walk that takes a lift, up or down; a skier at the top
/// of a lift can come back to its bottom; two connected lifts are in the same area when a skier
/// can go from the bottom of each to the bottom of the other.
fn by_walks(graph: &Graph) -> Connectivity {
    let runs: Vec<&Run> = graph
        .runs
        .iter()
        .filter(|(_, kind, _)| KINDS[..2].contains(kind))
        .collect();
    let mut by_lift = Vec::new();
    for &(_, from, to, allows_descent) in &graph.lifts {
        by_lift.push((from, to));
        if allows_descent {
            by_lift.push((to, from));
        }
    }
    let segments = runs.iter().flat_map(|(_, _, segments)| segments);
    let arcs: Vec<(u8, u8)> = segments.chain(&by_lift).copied().collect();
    // reaches[a][b]: a skier at node a can get to node b, by no arc or by a walk.
    let nodes = usize::from(graph.nodes);
    let mut reaches = vec![vec![false; nodes]; nodes];
    for (node, row) in reaches.iter_mut().enumerate() {
        row[node] = true;
    }
    let mut grown = true;
    while grown {
        grown = false;
        for &(from, to) in &arcs {
            for row in &mut reaches {
                if row[usize::from(from)] && !row[usize::from(to)] {
                    row[usize::from(to)] = true;
                    grown = true;
                }
            }
        }
    }
    let leads = |a: u8, b: u8| reaches[usize::from(a)][usize::from(b)];
    let back = |end, start| {
        by_lift
            .iter()
            .any(|&(a, b)| leads(end, a) && leads(b, start))
    };
    let connected_run = |(_, _, segments): &&Run| segments.iter().all(|&(a, b)| back(b, a));
    let connected_lift = |(_, from, to, _): &&Lift| leads(*to, *from);
    let sorted = |mut ids: Vec<String>| {
        ids.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
        ids
    };
    let unconnected_runs = runs.iter().filter(|run| !connected_run(run));
    let unconnected_lifts = graph.lifts.iter().filter(|lift| !connected_lift(lift));
    let connected_lifts: Vec<&Lift> = graph.lifts.iter().filter(connected_lift).collect();
    let together = |a: &Lift, b: &Lift| leads(a.1, b.1) && leads(b.1, a.1);
    let first_of_its_area = |(index, lift): &(usize, &&Lift)| {
        !connected_lifts[..*index]
            .iter()
            .any(|other| together(lift, other))
    };
    let count = |n: usize| u32::try_from(n).unwrap();
    Connectivity {
        runs: count(runs.len()),
        connected_runs: count(runs.iter().copied().filter(connected_run).count()),
        lifts: count(graph.lifts.len()),
        connected_lifts: count(connected_lifts.len()),
        areas: count(
            connected_lifts
                .iter()
                .enumerate()
                .filter(first_of_its_area)
                .count(),
        ),
        unconnected_runs: sorted(unconnected_runs.map(|run| run.0.clone()).collect()),
        unconnected_lifts: sorted(unconnected_lifts.map(|lift| lift.0.clone()).collect()),
    }
}

proptest! {
    #[test]
    fn the_connectivity_of_a_small_graph_follows_the_spec_walk_by_walk(graph in graphs()) {
        let found = of(graph.nodes, &graph.runs, &graph.lifts);
        prop_assert!(found.connected_runs <= found.runs && found.connected_lifts <= found.lifts);
        let unconnected = [&found.unconnected_runs, &found.unconnected_lifts];
        for ids in unconnected {
            prop_assert!(ids.windows(2).all(|pair| pair[0].as_bytes() < pair[1].as_bytes()));
        }
        prop_assert_eq!(found, by_walks(&graph));
    }

    #[test]
    fn a_lift_back_to_the_start_of_a_segment_disconnects_nothing(
        graph in graphs(),
        pick in any::<Index>(),
    ) {
        let in_graph = graph.runs.iter().filter(|(_, kind, _)| KINDS[..2].contains(kind));
        let segments: Vec<(u8, u8)> = in_graph
            .flat_map(|(_, _, segments)| segments.iter().copied())
            .filter(|(from, to)| from != to)
            .collect();
        prop_assume!(!segments.is_empty());
        let (from, to) = *pick.get(&segments);
        let before = of(graph.nodes, &graph.runs, &graph.lifts);
        let mut lifts = graph.lifts.clone();
        lifts.push(lift("l-back", to, from, false));
        let after = of(graph.nodes, &graph.runs, &lifts);
        prop_assert!(after.unconnected_runs.iter().all(|id| before.unconnected_runs.contains(id)));
        prop_assert!(after.unconnected_lifts.iter().all(|id| before.unconnected_lifts.contains(id)));
        prop_assert_eq!(after.lifts, before.lifts + 1);
        prop_assert!(after.areas >= 1);
    }
}
