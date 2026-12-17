//! The connectivity of a resort (`docs/specs/connexite.md`): which runs and lifts a skier can take
//! and come back from, taking at least one lift.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::schema::{Bundle, Edge, count};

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

/// Whether a run of `kind` is in the graph: a downhill run or a connection. The others (nordic,
/// ski touring, sled…) stay on the map, out of the graph.
fn in_graph(kind: &str) -> bool {
    matches!(kind, "downhill" | "connection")
}

/// The connectivity of `bundle`, whose rules between fields hold: each end of a segment or a lift
/// names a node.
pub(crate) fn connectivity(bundle: &Bundle) -> Connectivity {
    let nodes: BTreeMap<&str, usize> = bundle
        .nodes
        .iter()
        .enumerate()
        .map(|(index, (id, _))| (id.as_str(), index))
        .collect();
    let ends = |edge: &Edge| (nodes[edge.from.as_str()], nodes[edge.to.as_str()]);
    let runs: Vec<_> = bundle
        .runs
        .iter()
        .filter(|run| in_graph(&run.kind))
        .collect();
    // The graph: the nodes that each node leads to, by a segment or a lift.
    let mut arcs = vec![Vec::new(); nodes.len()];
    for segment in runs.iter().flat_map(|run| &run.segments) {
        let (from, to) = ends(segment);
        arcs[from].push(to);
    }
    for (_, lift, allows_descent) in &bundle.lifts {
        let (from, to) = ends(lift);
        arcs[from].push(to);
        if *allows_descent {
            arcs[to].push(from);
        }
    }
    let component = components(&arcs);
    // The component of both ends of `edge`, if they are in the same one.
    let within = |edge: &Edge| {
        let (from, to) = ends(edge);
        (component[from] == component[to]).then_some(component[from])
    };
    // A connected lift is one whose ends are in the same component; an area, a component that
    // holds one.
    let areas: BTreeSet<usize> = bundle
        .lifts
        .iter()
        .filter_map(|(_, lift, _)| within(lift))
        .collect();
    let connected = |segment: &Edge| within(segment).is_some_and(|area| areas.contains(&area));
    let unconnected_runs = sorted(
        runs.iter()
            .filter(|run| !run.segments.iter().all(connected))
            .map(|run| &run.id),
    );
    let unconnected_lifts = sorted(
        bundle
            .lifts
            .iter()
            .filter(|(_, lift, _)| within(lift).is_none())
            .map(|(id, _, _)| id),
    );
    Connectivity {
        runs: count(runs.len()),
        connected_runs: count(runs.len() - unconnected_runs.len()),
        lifts: count(bundle.lifts.len()),
        connected_lifts: count(bundle.lifts.len() - unconnected_lifts.len()),
        areas: count(areas.len()),
        unconnected_runs,
        unconnected_lifts,
    }
}

/// The ids, sorted by their UTF-8 bytes: the order of `str`.
fn sorted<'a>(ids: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut ids: Vec<String> = ids.cloned().collect();
    ids.sort();
    ids
}

/// The strongly connected component of each node of the graph `arcs`, which gives the nodes that
/// each node leads to: two nodes have the same number when each one leads to the other. Tarjan's
/// algorithm, with a stack of its own: a recursion would overflow the stack of the app on a long
/// line of nodes. Each turn of a loop takes an arc or ends a node: no mutant can loop forever.
#[expect(
    clippy::expect_used,
    reason = "the search ends with every node in a component: one without would be a bug of the \
              search, and shift every index after it"
)]
fn components(arcs: &[Vec<usize>]) -> Vec<usize> {
    // For each node: the order in which the search reaches it, the lowest order of a node still
    // open that it leads back to, and its component once found.
    let mut order = vec![None; arcs.len()];
    let mut low = vec![0; arcs.len()];
    let mut component = vec![None; arcs.len()];
    // The nodes reached and not yet in a component.
    let mut open = Vec::new();
    let mut reached = 0;
    let mut found = 0;
    for start in 0..arcs.len() {
        if order[start].is_some() {
            continue;
        }
        order[start] = Some(reached);
        low[start] = reached;
        reached += 1;
        open.push(start);
        // The nodes of the search, each with the arcs it has yet to take.
        let mut search = vec![(start, arcs[start].iter())];
        while let Some((node, next)) = search.last_mut() {
            let node = *node;
            if let Some(&to) = next.next() {
                match (order[to], component[to]) {
                    (None, _) => {
                        order[to] = Some(reached);
                        low[to] = reached;
                        reached += 1;
                        open.push(to);
                        search.push((to, arcs[to].iter()));
                    }
                    (Some(reached_to), None) => low[node] = low[node].min(reached_to),
                    (Some(_), Some(_)) => {}
                }
                continue;
            }
            search.pop();
            if let Some(&(parent, _)) = search.last() {
                low[parent] = low[parent].min(low[node]);
            }
            if order[node] == Some(low[node]) {
                while let Some(member) = open.pop() {
                    component[member] = Some(found);
                    if member == node {
                        break;
                    }
                }
                found += 1;
            }
        }
    }
    component
        .into_iter()
        .map(|number| number.expect("Tarjan's search puts every node in a component"))
        .collect()
}

#[cfg(test)]
mod tests {
    use alloc::collections::BTreeSet;
    use alloc::vec;
    use alloc::vec::Vec;

    use super::components;

    /// The arcs of a line of `nodes` nodes, each one leading to the next, the last to none. A
    /// million of them would overflow the stack of a test thread with a recursive search.
    fn line(nodes: usize) -> Vec<Vec<usize>> {
        let mut arcs: Vec<Vec<usize>> = (1..=nodes).map(|next| vec![next]).collect();
        arcs[nodes - 1].clear();
        arcs
    }

    #[test]
    fn a_line_of_a_million_nodes_has_one_component_per_node() {
        let component = components(&line(1_000_000));
        let apart: BTreeSet<usize> = component.iter().copied().collect();
        assert_eq!((component.len(), apart.len()), (1_000_000, 1_000_000));
    }

    #[test]
    fn a_line_of_a_million_nodes_closed_by_an_arc_back_is_one_component() {
        let mut arcs = line(1_000_000);
        arcs[999_999].push(0);
        let component = components(&arcs);
        assert_eq!(component.len(), 1_000_000);
        assert!(component.iter().all(|&number| number == component[0]));
    }
}
