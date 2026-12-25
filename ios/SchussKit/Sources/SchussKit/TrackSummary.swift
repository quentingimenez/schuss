/// The summary of a recording (docs/specs/enregistrement.md, "Le résumé"): kept up to date at
/// each point, or read again from the points of its files.
public struct TrackSummary: Equatable, Sendable {
    /// The number of kept points.
    public private(set) var points = 0

    /// The number of rejected points since the start; nil for a summary read again, whose files
    /// do not hold them.
    public private(set) var rejected: Int? = 0

    /// The times of the first and of the last point, and the longest gap between two points that
    /// follow each other, in milliseconds.
    private var first: Int64 = 0
    private var last: Int64 = 0
    private var longest: Int64 = 0

    /// From the first to the last kept point, in whole minutes, rounded down.
    public var minutes: Int { last > first ? Int((last - first) / 60_000) : 0 }

    /// The longest gap between two kept points that follow each other, in whole seconds, rounded
    /// up.
    public var gap: Int { Int((longest + 999) / 1000) }

    /// The summary of a recording that starts: no point, none rejected.
    public init() {}

    /// The summary read again from the points of the files of a recording, in their order. A
    /// negative gap or duration counts for 0.
    public init(rereading points: [TrackPoint]) {
        for point in points { keep(point) }
        rejected = nil
    }

    /// Counts a point that the filter kept. A time out of the bounds of the rule 1, which the
    /// filter never keeps, counts as the nearest bound: no time makes the summary crash.
    public mutating func keep(_ point: TrackPoint) {
        let time = min(max(point.time, TrackPoint.times.lowerBound), TrackPoint.times.upperBound)
        if points == 0 {
            first = time
        } else if time - last > longest {
            longest = time - last
        }
        last = time
        points += 1
    }

    /// Counts a point that the conversion or the filter rejected.
    public mutating func reject() {
        rejected = rejected.map { $0 + 1 }
    }
}
