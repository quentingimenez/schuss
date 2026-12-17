//! The graph of a resort: which ends of its runs and lifts are one node, and where its runs are
//! cut into segments.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde::{Serialize, Serializer};

/// Ends of runs and lifts this close, in metres, are one node, and an end this close to a run
/// cuts it there. Where a run meets a lift or another run, mappers join them on one point of
/// `OpenStreetMap`, which needs no tolerance; this one covers a run drawn a few metres from the
/// arrival of a lift, a gap a skier glides or walks, and stays below the width of a piste.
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
/// segments of each run; each lift, or `None` when its two ends are one node.
pub(crate) fn build(
    runs: &[Vec<Pos>],
    lifts: &[Vec<Pos>],
) -> (Vec<Pos>, Vec<Vec<Edge>>, Vec<Option<Edge>>) {
    let pieces: Vec<_> = runs
        .iter()
        .zip(cuts(runs, lifts))
        .map(|(line, cuts)| split(line, cuts))
        .collect();
    // The ends of the pieces, and the first and last of them on each run and lift.
    let (mut ends, mut lines) = (Vec::new(), Vec::new());
    for pieces in &pieces {
        lines.push((ends.len(), ends.len() + pieces.len()));
        ends.push(pieces[0][0]);
        ends.extend(pieces.iter().map(|piece| piece[piece.len() - 1]));
    }
    for line in lifts {
        lines.push((ends.len(), ends.len() + 1));
        ends.extend([line[0], line[line.len() - 1]]);
    }
    // The two ends of a run or a lift are two nodes, unless its line is closed.
    let open: Vec<_> = lines
        .into_iter()
        .filter(|&(first, last)| !same_point(ends[first], ends[last]))
        .collect();
    let (nodes, positions) = merge(&ends, &open);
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
/// parameter along it, from 0 at its first position to 1 at its second.
fn cuts(runs: &[Vec<Pos>], lifts: &[Vec<Pos>]) -> Vec<Vec<(usize, f64)>> {
    let mut cuts = vec![Vec::new(); runs.len()];
    for (this, run) in runs.iter().enumerate() {
        let others = runs
            .iter()
            .enumerate()
            .filter(|&(that, _)| that != this)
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
                        cuts[this].push((i, t));
                        cuts[that].push((j, u));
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

/// Merges the ends into nodes, the closest first. Two groups of ends become one node only when
/// each end of one is within the tolerance of each end of the other, so that no end of a node is
/// further than the tolerance from another, and never when they hold the two ends of a line of
/// `open`. The node of each end, as an index, and the position of each node at that index.
fn merge(ends: &[Pos], open: &[(usize, usize)]) -> (Vec<usize>, Vec<Pos>) {
    // The other end of the line of each end of an open line.
    let mut other = vec![None; ends.len()];
    for &(first, last) in open {
        (other[first], other[last]) = (Some(last), Some(first));
    }
    // The ends by row, then from west to east: the ends at one point, next to each other, are
    // one group. The two ends of an open line are never at one point.
    let mut sorted: Vec<usize> = (0..ends.len()).collect();
    sorted.sort_by(|&a, &b| {
        let (a, b) = (ends[a], ends[b]);
        let lon = (a.lon + 0.0).total_cmp(&(b.lon + 0.0));
        row(a)
            .cmp(&row(b))
            .then(lon)
            .then((a.lat + 0.0).total_cmp(&(b.lat + 0.0)))
    });
    let groups: Vec<&[usize]> = sorted
        .chunk_by(|&a, &b| same_point(ends[a], ends[b]))
        .collect();
    let mut group = vec![0; ends.len()];
    for (g, ends) in groups.iter().enumerate() {
        for &end in *ends {
            group[end] = g;
        }
    }
    let points: Vec<Pos> = groups.iter().map(|ends_| ends[ends_[0]]).collect();
    let mut close = close(&points);
    close.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    // The node of each group, and the groups of each node.
    let mut node: Vec<usize> = (0..groups.len()).collect();
    let mut members: Vec<Vec<usize>> = (0..groups.len()).map(|g| vec![g]).collect();
    for (_, g, h) in close {
        let (one, two) = (node[g], node[h]);
        let near = |a: &usize| {
            let a = points[*a];
            members[two].iter().all(|b| within(metres(a, points[*b])))
        };
        let apart = |a: &usize| {
            let apart = |end: &usize| other[*end].is_some_and(|b| node[group[b]] == two);
            groups[*a].iter().any(apart)
        };
        if one != two && members[one].iter().all(near) && !members[one].iter().any(apart) {
            let (keep, gone) = if members[one].len() < members[two].len() {
                (two, one)
            } else {
                (one, two)
            };
            let gone = std::mem::take(&mut members[gone]);
            for &g in &gone {
                node[g] = keep;
            }
            members[keep].extend(gone);
        }
    }
    let positions = members
        .iter()
        .zip(&points)
        .map(|(members, &point)| {
            let ends = members
                .iter()
                .flat_map(|&g| groups[g].iter().map(|&end| ends[end]));
            position(ends).unwrap_or(point)
        })
        .collect();
    (
        (0..ends.len()).map(|end| node[group[end]]).collect(),
        positions,
    )
}

/// The pairs of `points` within the tolerance of each other, each once, with their distance and
/// their indices, the first one first. `points` are by row, then from west to east: the points
/// within the tolerance of one are in its row or the next, no further east or west than the
/// tolerance spans in degrees of longitude at the latitudes of these rows.
fn close(points: &[Pos]) -> Vec<(f64, usize, usize)> {
    let mut close = Vec::new();
    for (g, &p) in points.iter().enumerate() {
        let width = ROW / (p.lat.abs() + 2.0 * ROW).min(90.0).to_radians().cos();
        let (west, east, row) = (p.lon - width, p.lon + width, row(p));
        let next = points.partition_point(|&q| (self::row(q), q.lon) < (row + 1, west));
        let within_row =
            |row: i64| move |h: &usize| self::row(points[*h]) == row && points[*h].lon <= east;
        let same = (g + 1..points.len()).take_while(within_row(row));
        for h in same.chain((next..points.len()).take_while(within_row(row + 1))) {
            let distance = metres(p, points[h]);
            if within(distance) {
                close.push((distance, g, h));
            }
        }
    }
    close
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
    use super::{TOLERANCE, within};

    #[test]
    fn a_distance_of_exactly_the_tolerance_is_within_it_and_the_next_double_is_not() {
        assert!(within(15.0));
        assert!(!within(TOLERANCE.next_up()));
    }
}
