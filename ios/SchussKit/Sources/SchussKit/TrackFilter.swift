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
        if let rejection = TrackFilter.rejection(alone: point) { return rejection }
        guard point.time >= start else { return .beforeStart }
        if let last {
            guard point.time > last.time else { return .notAfter }
            let distance = TrackPoint.distance(
                from: (last.latitude, last.longitude), to: (point.latitude, point.longitude))
            // Kept when the comparison holds: a distance that is not a number is too fast.
            guard distance * 1000 <= 60 * Double(point.time - last.time) else { return .tooFast }
        }
        last = point
        return nil
    }

    /// The rejection of a point by the rules 1 to 3, which judge it alone: the filter of a
    /// recording and the reading of its files share them.
    static func rejection(alone point: TrackPoint) -> TrackRejection? {
        guard TrackPoint.times.contains(point.time) else { return .invalidTime }
        guard (-90...90).contains(point.latitude) && (-180...180).contains(point.longitude) else {
            return .invalidPosition
        }
        // A zero with a minus sign is in the range too.
        guard let accuracy = point.accuracy, (0...50).contains(accuracy) else {
            return .inaccurate
        }
        return nil
    }
}
