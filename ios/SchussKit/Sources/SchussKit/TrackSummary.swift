/// The summary of a recording (docs/specs/enregistrement.md, "Le résumé"): kept up to date at
/// each point, or read again from the points of its files.
///
/// Skeleton: the tests of TrackSummaryTests are red until it is written. Its four values may
/// become stored properties.
public struct TrackSummary: Equatable, Sendable {
    /// The number of kept points.
    public var points: Int { -1 }

    /// The number of rejected points since the start; nil for a summary read again, whose files
    /// do not hold them.
    public var rejected: Int? { -1 }

    /// From the first to the last kept point, in whole minutes, rounded down.
    public var minutes: Int { -1 }

    /// The longest gap between two kept points that follow each other, in whole seconds, rounded
    /// up.
    public var gap: Int { -1 }

    /// The summary of a recording that starts: no point, none rejected.
    public init() {}

    /// The summary read again from the points of the files of a recording, in their order. A
    /// negative gap or duration counts for 0.
    public init(rereading points: [TrackPoint]) {}

    /// Counts a point that the filter kept.
    public mutating func keep(_ point: TrackPoint) {}

    /// Counts a point that the conversion or the filter rejected.
    public mutating func reject() {}
}
