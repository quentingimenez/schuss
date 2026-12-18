//! The graph of a resort: which ends of its runs and lifts are one node, and where its runs are
//! cut into segments.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Serialize, Serializer};

/// How far, in metres, each end of a run or a lift is at most from the position of its node, which
/// is the position of one of its ends; an end this close to a run cuts it there. Two ends this
/// close to each other may still be on two nodes: ends 0, 8, 16 and 24 m along a line are, as none
/// is within the tolerance of the three others. Where a run meets a lift or another run, mappers
/// join them on one point of `OpenStreetMap`, which needs no tolerance; this one covers a run drawn
/// a few metres from the arrival of a lift, a gap a skier glides or walks, and stays below the
/// width of a piste.
const TOLERANCE: f64 = 15.0;

/// Metres in a degree of latitude: the mean radius of the Earth, 6 371 008.8 m, times π / 180.
const METRES_PER_DEGREE: f64 = 6_371_008.8 * std::f64::consts::PI / 180.0;

/// The height in degrees of a row of the grid that finds the ends within the tolerance of each
/// other: 16 m, a little more than the tolerance, so that two of them are in one row or in two
/// rows next to each other, whatever the rounding.
const ROW: f64 = 16.0 / METRES_PER_DEGREE;

/// A position, WGS 84: longitude and latitude in degrees, elevation in metres when known.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pos {
    pub(crate) lon: f64,
    pub(crate) lat: f64,
    pub(crate) ele: Option<f64>,
}

impl Serialize for Pos {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        (self.lon, self.lat, self.ele).serialize(serializer)
    }
}

/// An edge of the graph: the nodes it goes from and to, and its line, which starts and ends
/// exactly on their positions.
pub(crate) type Edge = (usize, usize, Vec<Pos>);

/// The graph of these runs and lifts: the positions of its nodes, in the order of positions; the
/// segments of each run; each lift, or `None` when its two ends are one node. The lifts and the
/// runs that `graph` marks, descents and connections, are the graph of `docs/specs/connexite.md`;
/// the other runs change nothing in it.
pub(crate) fn build(
    runs: &[Vec<Pos>],
    graph: &[bool],
    lifts: &[Vec<Pos>],
) -> (Vec<Pos>, Vec<Vec<Edge>>, Vec<Option<Edge>>) {
    let pieces: Vec<_> = runs
        .iter()
        .zip(cuts(runs, graph, lifts))
        .map(|(line, cuts)| split(line, cuts))
        .collect();
    // The ends of the pieces, whether each is of the graph, and the first and last of them on
    // each run and lift.
    let (mut ends, mut of_graph, mut lines) = (Vec::new(), Vec::new(), Vec::new());
    for (pieces, &graph) in pieces.iter().zip(graph) {
        lines.push((ends.len(), ends.len() + pieces.len()));
        ends.push(pieces[0][0]);
        ends.extend(pieces.iter().map(|piece| piece[piece.len() - 1]));
        of_graph.resize(ends.len(), graph);
    }
    for line in lifts {
        lines.push((ends.len(), ends.len() + 1));
        ends.extend([line[0], line[line.len() - 1]]);
    }
    of_graph.resize(ends.len(), true);
    // The two ends of a run or a lift are two nodes, unless its line is closed.
    let open: Vec<_> = lines
        .into_iter()
        .filter(|&(first, last)| !same_point(ends[first], ends[last]))
        .collect();
    let (nodes, positions) = merge(&ends, &of_graph, &open, metres);
    let mut nodes = nodes.into_iter();
    let mut node = || nodes.next().unwrap_or_default();
    let runs: Vec<Vec<Edge>> = pieces
        .into_iter()
        .map(|pieces| {
            let mut from = node();
            let mut segments: Vec<Edge> = Vec::new();
            for piece in pieces {
                let to = node();
                match segments.last_mut() {
                    // A piece from a node back to it belongs to the segment before it.
                    Some(last) if from == to || last.0 == last.1 => {
                        last.1 = to;
                        last.2.extend_from_slice(&piece[1..]);
                    }
                    _ => segments.push((from, to, piece)),
                }
                from = to;
            }
            segments
        })
        .collect();
    let lifts: Vec<Option<Edge>> = lifts
        .iter()
        .map(|line| (node(), node(), line.clone()))
        .map(|lift| (lift.0 != lift.1).then_some(lift))
        .collect();
    // The nodes that an edge uses, numbered in the order of their positions.
    let mut used: Vec<usize> = runs
        .iter()
        .flatten()
        .chain(lifts.iter().flatten())
        .flat_map(|e| [e.0, e.1])
        .collect();
    used.sort_by(|&a, &b| order(positions[a], positions[b]));
    used.dedup();
    let number: BTreeMap<usize, usize> = used
        .iter()
        .enumerate()
        .map(|(number, &node)| (node, number))
        .collect();
    let snap = |(from, to, mut line): Edge| {
        let last = line.len() - 1;
        (line[0], line[last]) = (positions[from], positions[to]);
        (number[&from], number[&to], line)
    };
    let runs = runs
        .into_iter()
        .map(|segments| segments.into_iter().map(snap).collect())
        .collect();
    (
        used.iter().map(|&node| positions[node]).collect(),
        runs,
        lifts.into_iter().map(|lift| lift.map(snap)).collect(),
    )
}

/// Where each run is cut: where an end of another run or of a lift is within the tolerance of
/// it, and where another run crosses it. A cut is the index of a segment of the line and a
/// parameter along it, from 0 at its first position to 1 at its second. A run of the graph is cut
/// only by the lines of the graph: a run out of it changes nothing in it.
fn cuts(runs: &[Vec<Pos>], graph: &[bool], lifts: &[Vec<Pos>]) -> Vec<Vec<(usize, f64)>> {
    // Whether the run `that` cuts the run `this`.
    let cuts_by = |this: usize, that: usize| graph[that] || !graph[this];
    let mut cuts = vec![Vec::new(); runs.len()];
    for (this, run) in runs.iter().enumerate() {
        let others = runs
            .iter()
            .enumerate()
            .filter(|&(that, _)| that != this && cuts_by(this, that))
            .map(|(_, line)| line);
        for end in others
            .chain(lifts)
            .flat_map(|line| [line[0], line[line.len() - 1]])
        {
            for (i, segment) in run.windows(2).enumerate() {
                let (t, distance) = project(end, segment[0], segment[1]);
                if within(distance) {
                    cuts[this].push((i, t));
                }
            }
        }
        for (that, other) in runs.iter().enumerate().skip(this + 1) {
            for (i, segment) in run.windows(2).enumerate() {
                for (j, across) in other.windows(2).enumerate() {
                    if let Some((t, u)) = crossing([segment[0], segment[1]], [across[0], across[1]])
                    {
                        if cuts_by(this, that) {
                            cuts[this].push((i, t));
                        }
                        if cuts_by(that, this) {
                            cuts[that].push((j, u));
                        }
                    }
                }
            }
        }
    }
    cuts
}

/// Cuts `line` at `cuts` into pieces, each starting where the one before it ends.
fn split(line: &[Pos], mut cuts: Vec<(usize, f64)>) -> Vec<Vec<Pos>> {
    // A cut at the end of a segment is the one at the start of the next.
    for cut in &mut cuts {
        if cut.1 >= 1.0 {
            *cut = (cut.0 + 1, 0.0);
        }
    }
    cuts.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    cuts.dedup();
    let mut cuts = cuts.into_iter().peekable();
    let (mut pieces, mut piece) = (Vec::new(), Vec::new());
    for (i, &position) in line.iter().enumerate() {
        piece.push(position);
        while let Some((_, t)) = cuts.next_if(|cut| cut.0 == i) {
            if t > 0.0 {
                piece.push(at(position, line[i + 1], t));
            }
            let start = piece[piece.len() - 1];
            pieces.push(std::mem::replace(&mut piece, vec![start]));
        }
    }
    pieces.push(piece);
    pieces
}

/// Merges the ends into nodes, the closest first. A node is on one of its ends, and each of its
/// ends is within the tolerance of that one; the two ends of a line of `open` are never one node.
/// The ends that `graph` marks merge first, among themselves; each of their nodes is then on the
/// point that most of its ends share among those it may be on. Each of the other ends then joins a
/// node of the graph within the tolerance of its position, which it does not move; those left merge
/// among themselves. A line out of the graph thus changes no node of it. The node of each end, as an
/// index, and the position of each node at that index. `distance` is [`metres`]: a test counts its
/// calls.
fn merge(
    ends: &[Pos],
    graph: &[bool],
    open: &[(usize, usize)],
    distance: impl Fn(Pos, Pos) -> f64,
) -> (Vec<usize>, Vec<Pos>) {
    // The other end of the line of each end of an open line.
    let mut other = vec![None; ends.len()];
    for &(first, last) in open {
        (other[first], other[last]) = (Some(last), Some(first));
    }
    // The ends at one point are one group from the start, those of the graph apart from the
    // others: the two ends of an open line are never at one point.
    let groups: Vec<Vec<usize>> = groups(ends)
        .into_iter()
        .flat_map(|at_one_point| {
            let (on, off): (Vec<_>, Vec<_>) = at_one_point.into_iter().partition(|&e| graph[e]);
            [on, off].into_iter().filter(|ends| !ends.is_empty())
        })
        .collect();
    let mut group = vec![0; ends.len()];
    for (g, ends) in groups.iter().enumerate() {
        for &end in ends {
            group[end] = g;
        }
    }
    let points: Vec<Pos> = groups.iter().map(|ends_| ends[ends_[0]]).collect();
    let of_graph = |g: usize| graph[groups[g][0]];
    let mut close: Vec<_> = neighbours(&points)
        .into_iter()
        .map(|(g, h)| (distance(points[g], points[h]), g, h))
        .filter(|&(distance, _, _)| within(distance))
        .collect();
    close.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    // The pairs of two groups of the graph, then those of one, then those of none.
    let mut phases = [Vec::new(), Vec::new(), Vec::new()];
    for (_, g, h) in close {
        phases[usize::from(!of_graph(g)) + usize::from(!of_graph(h))].push((g, h));
    }
    // The node of each group, the groups of each node, and the groups that each node may be on:
    // those within the tolerance of each of its groups.
    let mut node: Vec<usize> = (0..groups.len()).collect();
    let mut members: Vec<Vec<usize>> = (0..groups.len()).map(|g| vec![g]).collect();
    let mut centres = members.clone();
    let centre = |centres: &[usize]| {
        position(
            centres
                .iter()
                .flat_map(|&g| groups[g].iter().map(|&end| ends[end])),
        )
    };
    for (phase, pairs) in phases.into_iter().enumerate() {
        if phase == 1 {
            // Each node of the graph stays on its position from now on.
            for centres in &mut centres {
                if let Some(at) = centre(centres) {
                    centres.retain(|&g| same_point(points[g], at));
                }
            }
        }
        // The pairs of nodes tried, with how many groups each had. A node only grows: as long as
        // neither has, they cannot merge any more than the first time.
        let mut tried = BTreeSet::new();
        for (g, h) in pairs {
            // A node of the graph keeps its position, and never joins another one.
            let fixed = |n: usize| phase > 0 && of_graph(members[n][0]);
            let (mut one, mut two) = (node[g], node[h]);
            if fixed(two) {
                (one, two) = (two, one);
            }
            if one == two || fixed(two) {
                continue;
            }
            if !tried.insert((one, two, members[one].len(), members[two].len())) {
                continue;
            }
            let apart = |a: &usize| {
                let apart = |end: &usize| other[*end].is_some_and(|b| node[group[b]] == two);
                groups[*a].iter().any(apart)
            };
            if members[one].iter().any(apart) {
                continue;
            }
            let covers = |c: &&usize, n: usize| {
                let c = points[**c];
                members[n].iter().all(|&m| within(distance(c, points[m])))
            };
            let mut kept: Vec<usize> = centres[one]
                .iter()
                .filter(|c| covers(c, two))
                .copied()
                .collect();
            if !fixed(one) {
                kept.extend(centres[two].iter().filter(|c| covers(c, one)));
            }
            if kept.is_empty() {
                continue;
            }
            centres[one] = kept;
            centres[two].clear();
            let two = std::mem::take(&mut members[two]);
            for &g in &two {
                node[g] = one;
            }
            members[one].extend(two);
        }
    }
    let positions = centres
        .iter()
        .zip(&points)
        .map(|(centres, &point)| centre(centres).unwrap_or(point))
        .collect();
    (
        (0..ends.len()).map(|end| node[group[end]]).collect(),
        positions,
    )
}

/// The ends in groups of the ends at one point, the groups by row, then from west to east.
fn groups(ends: &[Pos]) -> Vec<Vec<usize>> {
    let mut sorted: Vec<usize> = (0..ends.len()).collect();
    // A longitude of -0 is 0, or a latitude between them would part one point. Nothing comes
    // between a latitude of -0 and one of 0, which stay next to each other as they are.
    sorted.sort_by(|&a, &b| {
        let (a, b) = (ends[a], ends[b]);
        let lon = (a.lon + 0.0).total_cmp(&(b.lon + 0.0));
        row(a).cmp(&row(b)).then(lon).then(a.lat.total_cmp(&b.lat))
    });
    sorted
        .chunk_by(|&a, &b| same_point(ends[a], ends[b]))
        .map(<[usize]>::to_vec)
        .collect()
}

/// The pairs of `points` that may be within the tolerance of each other, each once, the first
/// one first. `points` are by row, then from west to east: the points within the tolerance of
/// one are in its row or the next, in a window from `width` west of it to `width` east, edges
/// included. A point far from the others has no pair.
fn neighbours(points: &[Pos]) -> Vec<(usize, usize)> {
    let mut pairs = Vec::new();
    for (g, &p) in points.iter().enumerate() {
        let width = width(p.lat);
        let (west, east, row) = (p.lon - width, p.lon + width, row(p));
        let next = points.partition_point(|&q| (self::row(q), q.lon) < (row + 1, west));
        let within_row =
            |row: i64| move |h: &usize| self::row(points[*h]) == row && points[*h].lon <= east;
        let same = (g + 1..points.len()).take_while(within_row(row));
        let next = (next..points.len()).take_while(within_row(row + 1));
        pairs.extend(same.chain(next).map(|h| (g, h)));
    }
    pairs
}

/// How far east and west the window of a point at the latitude `lat` goes, in degrees of
/// longitude: a row, a little more than the tolerance, at the latitude the furthest from the
/// equator in its row and the next; a whole row at a pole.
fn width(lat: f64) -> f64 {
    ROW / (lat.abs() + 2.0 * ROW).min(90.0).to_radians().cos()
}

/// The row of the grid of a position, from south to north.
#[allow(
    clippy::cast_possible_truncation,
    reason = "a latitude is at most 90 / ROW, 625 459 rows, from the equator"
)]
fn row(p: Pos) -> i64 {
    (p.lat / ROW).floor() as i64
}

/// The position of a node, one of its ends: the point that most of them share, the first in the
/// order of positions among equals, and there the first of them; `None` without ends.
fn position(ends: impl Iterator<Item = Pos>) -> Option<Pos> {
    // -0 is 0, so a point written either way is one.
    let point = |p: Pos| (p.lon + 0.0, p.lat + 0.0);
    let mut ends: Vec<Pos> = ends.collect();
    ends.sort_by(|&a, &b| {
        let (a_point, b_point) = (point(a), point(b));
        let lon = a_point.0.total_cmp(&b_point.0);
        lon.then(a_point.1.total_cmp(&b_point.1)).then(order(a, b))
    });
    let mut best: Option<&[Pos]> = None;
    for shared in ends.chunk_by(|&a, &b| same_point(a, b)) {
        if best.is_none_or(|best| shared.len() > best.len()) {
            best = Some(shared);
        }
    }
    best.map(|shared| shared[0])
}

/// Whether two positions are one point of the source: the same longitude and latitude, -0 being
/// 0. A point that lines share in `OpenStreetMap` has the very same coordinates in each.
#[allow(
    clippy::float_cmp,
    reason = "a point is shared exactly, never within a margin"
)]
fn same_point(a: Pos, b: Pos) -> bool {
    a.lon == b.lon && a.lat == b.lat
}

/// Whether a distance in metres is within the tolerance, the tolerance included.
///
/// No distance of [`metres`] is exactly the tolerance: its last step is a product by
/// `METRES_PER_DEGREE`, and the doubles around 15 / `METRES_PER_DEGREE` are 2^-65 apart, wider
/// than the 1.6e-20 that round to 15.0; the two nearest give 14.999999999999998 and
/// 15.000000000000002. Through the graph, `<` and `<=` thus agree, and the test below pins the
/// boundary on `within` itself.
fn within(distance: f64) -> bool {
    distance <= TOLERANCE
}

/// The order of positions: by longitude, latitude, then elevation, a known one first.
fn order(a: Pos, b: Pos) -> Ordering {
    let elevation = |p: Pos| p.ele.unwrap_or(f64::INFINITY);
    a.lon
        .total_cmp(&b.lon)
        .then(a.lat.total_cmp(&b.lat))
        .then(elevation(a).total_cmp(&elevation(b)))
}

/// The distance from `a` to `b` in metres, on the plane tangent to the Earth between them.
fn metres(a: Pos, b: Pos) -> f64 {
    let east = (b.lon - a.lon) * f64::midpoint(a.lat, b.lat).to_radians().cos();
    east.hypot(b.lat - a.lat) * METRES_PER_DEGREE
}

/// Where `point` projects on the segment from `start` to `end`, as a parameter from 0 to 1, and
/// how far it is from there, in metres.
fn project(point: Pos, start: Pos, end: Pos) -> (f64, f64) {
    let scale = start.lat.to_radians().cos();
    let (dx, dy) = ((end.lon - start.lon) * scale, end.lat - start.lat);
    let (x, y) = ((point.lon - start.lon) * scale, point.lat - start.lat);
    let t = (x * dx + y * dy) / (dx * dx + dy * dy);
    // A segment of no length gives NaN: its first position.
    let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
    (t, metres(point, at(start, end, t)))
}

/// Where the segments `s` and `o` cross, as a parameter along each, or `None`: also when they
/// are parallel, which gives NaN or an infinity.
fn crossing(s: [Pos; 2], o: [Pos; 2]) -> Option<(f64, f64)> {
    let (rx, ry) = (s[1].lon - s[0].lon, s[1].lat - s[0].lat);
    let (ox, oy) = (o[1].lon - o[0].lon, o[1].lat - o[0].lat);
    let (wx, wy) = (o[0].lon - s[0].lon, o[0].lat - s[0].lat);
    let across = rx * oy - ry * ox;
    let (t, u) = ((wx * oy - wy * ox) / across, (wx * ry - wy * rx) / across);
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t, u))
}

/// The position at `t` along the segment from `start` to `end`, never beyond them.
fn at(start: Pos, end: Pos, t: f64) -> Pos {
    let mix = |a: f64, b: f64| (a + (b - a) * t).clamp(a.min(b), a.max(b));
    let ele = start.ele.zip(end.ele).map(|(a, b)| mix(a, b));
    Pos {
        lon: mix(start.lon, end.lon),
        lat: mix(start.lat, end.lat),
        ele,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::{
        METRES_PER_DEGREE, Pos, ROW, TOLERANCE, groups, merge, metres, neighbours, position, width,
        within,
    };

    /// A position without elevation.
    fn at(lon: f64, lat: f64) -> Pos {
        Pos {
            lon,
            lat,
            ele: None,
        }
    }

    /// The bits of a position, which tell -0 from 0 as the bundle writes them.
    fn bits(p: Option<Pos>) -> Option<(u64, u64)> {
        p.map(|p| (p.lon.to_bits(), p.lat.to_bits()))
    }

    #[test]
    fn a_node_is_at_the_point_most_of_its_ends_share_however_0_is_written() {
        // Two ends at 0° E 45° N, one written -0; one end 1 m south of them, one 1 m north.
        let ends = [
            at(-0.0, 44.999_99),
            at(-0.0, 45.0),
            at(-0.0, 45.000_01),
            at(0.0, 45.0),
        ];
        assert_eq!(bits(position(ends.into_iter())), bits(Some(ends[1])));
        // At one point, the first end in the order of positions, which puts -0 before 0.
        let ends = [at(0.0, -0.0), at(-0.0, 0.0)];
        assert_eq!(bits(position(ends.into_iter())), bits(Some(ends[1])));
        assert_eq!(position(std::iter::empty()), None);
    }

    #[test]
    fn the_ends_at_one_point_are_one_group_however_0_is_written() {
        let ends = [
            at(-0.0, 0.0),
            at(0.0, 0.0001),
            at(0.0, 0.0),
            at(-0.0, 0.0001),
            at(0.0, -0.0),
            at(-0.000_1, 0.0),
        ];
        let mut found = groups(&ends);
        for group in &mut found {
            group.sort_unstable();
        }
        assert_eq!(found, [vec![5], vec![0, 2, 4], vec![1, 3]]);
        // The bottoms of thousands of lifts that start at one station.
        assert_eq!(groups(&vec![at(6.9, 45.3); 4000]).len(), 1);
    }

    #[test]
    fn the_grid_pairs_a_point_only_with_the_points_of_its_rows_and_its_width() {
        // On the equator a row is ROW wide: one point within it, one just beyond, one in the next
        // row, one two rows north.
        let points = [
            at(0.0, 0.0),
            at(ROW * 0.9999, 0.0),
            at(ROW * 1.0003, 0.0),
            at(0.0, ROW * 1.5),
            at(0.0, ROW * 2.5),
        ];
        assert_eq!(
            neighbours(&points),
            [(0, 1), (0, 3), (1, 2), (1, 3), (3, 4)]
        );
        // A window holds its two edges, in its row and in the next.
        let edge = width(0.0);
        let edges = [at(0.0, 0.0), at(edge, 0.0), at(-edge, ROW * 1.5)];
        assert_eq!(neighbours(&edges), [(0, 1), (0, 2)]);
        // Near a pole, 7° of longitude are 13.6 m: a row spans them.
        let pole = [at(0.0, 89.999), at(7.0, 89.999)];
        assert!(within(metres(pole[0], pole[1])));
        assert_eq!(neighbours(&pole), [(0, 1)]);
        // Two thousand points 111 m from each other: no pair at all.
        let far: Vec<Pos> = (0..2000_u32)
            .map(|i| at(f64::from(i % 40) * 0.001, f64::from(i / 40) * 0.001))
            .collect();
        assert_eq!(neighbours(&far), Vec::new());
    }

    #[test]
    fn an_end_at_the_largest_distance_within_the_tolerance_of_a_node_joins_it_and_a_further_not() {
        // On the equator, `x` is the largest longitude within the tolerance of 0°, among the 64
        // doubles around 15 m: a search that ends, whatever the distance does.
        let origin = at(0.0, 0.0);
        let first = (0..32).fold(TOLERANCE / METRES_PER_DEGREE, |x, _| x.next_down());
        let doubles = std::iter::successors(Some(first), |x| Some(x.next_up())).take(64);
        let x = doubles
            .filter(|&x| within(metres(origin, at(x, 0.0))))
            .last()
            .unwrap();
        assert!(!within(metres(origin, at(x.next_up(), 0.0))));
        // Ends at `west`, 0 and `x`: the one at 0 is within the tolerance of the two others.
        let ends = |west: f64| [at(west, 0.0), origin, at(x, 0.0)];
        let nodes = |west: f64| merge(&ends(west), &[true; 3], &[], metres).0;
        let one = nodes(-x);
        assert_eq!(one, [one[0]; 3]);
        // A double further west, the end there is beyond the tolerance of the others.
        let apart = nodes(-x.next_up());
        assert!(apart[1] == apart[2] && apart[0] != apart[1], "{apart:?}");
    }

    #[test]
    fn two_clouds_of_ends_too_wide_for_one_node_are_compared_once() {
        // On the equator, 100 ends from 0 to 2 m east and 100 from 16 to 18 m: some 1 200 pairs
        // are within the tolerance, and no end is within it of all the others.
        let east = |metres: f64| at(metres / METRES_PER_DEGREE, 0.0);
        let cloud = |from: f64| (0..100_u32).map(move |i| east(from + f64::from(i) * 0.02));
        let ends: Vec<Pos> = cloud(0.0).chain(cloud(16.0)).collect();
        let compared = Cell::new(0_usize);
        let (nodes, _) = merge(&ends, &[true; 200], &[], |a, b| {
            compared.set(compared.get() + 1);
            metres(a, b)
        });
        assert_eq!(nodes, [[nodes[0]; 100], [nodes[100]; 100]].concat());
        assert_ne!(nodes[0], nodes[100]);
        // Each of the 19 900 pairs of ends at most three times: to find it, then once each way
        // when its nodes merge or cannot. A check of the clouds for each close pair takes 30 times
        // more.
        assert!(compared.get() <= 3 * 19_900, "{}", compared.get());
    }

    #[test]
    fn two_nodes_that_could_not_merge_do_once_an_end_in_the_middle_has_joined_one() {
        // West and east, two nodes 10 m from each other, 24 m wide together: no end is within the
        // tolerance of the four. `middle` is a little more than 10 m from the closest two and
        // less than 15 m from the others: it joins the west or the east, whichever is closer, and
        // the next pair makes one node of all, on it.
        // 10 m further north, `middle` is in the next row of the grid, after the four: the node
        // that grows keeps its place in the pair.
        for north in [0.0, 10.0] {
            let m = |x: f64, y: f64| at(x / METRES_PER_DEGREE, (north + y) / METRES_PER_DEGREE);
            let four = [-7.0, 0.0, 10.0, 17.0].map(|x| m(x, 0.0));
            let (nodes, _) = merge(&four, &[true; 4], &[], metres);
            assert!(nodes[0] == nodes[1] && nodes[2] == nodes[3] && nodes[1] != nodes[2]);
            for middle in [m(4.9, 8.8), m(5.1, 8.8)] {
                let five = [&four[..], &[middle]].concat();
                let (nodes, positions) = merge(&five, &[true; 5], &[], metres);
                assert_eq!(nodes, [nodes[0]; 5], "{middle:?}");
                assert_eq!(positions[nodes[0]], middle);
            }
        }
    }

    #[test]
    fn a_distance_of_exactly_the_tolerance_is_within_it_and_the_next_double_is_not() {
        assert!(within(15.0));
        assert!(!within(TOLERANCE.next_up()));
    }
}
