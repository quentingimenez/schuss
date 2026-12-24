/// The filter of a recording: it keeps or rejects each point, in the order they come.
public struct TrackFilter: Equatable, Sendable {
    /// The instant when the recording started, in milliseconds since 1970 in UTC.
    public let start: Int64
    /// The last point that the filter kept, if any.
    public private(set) var last: TrackPoint?

    public init(start: Int64) {
        self.start = start
    }

    /// Nil when the point is kept: it becomes the last kept point. Otherwise the rejection of the
    /// first rule that it breaks, and nothing changes.
    public mutating func take(_ point: TrackPoint) -> TrackRejection? {
        // Skeleton: the tests of TrackFilterTests are red until this is written.
        .tooFast
    }
}
