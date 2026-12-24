/// Why a point is rejected: the first rule that it breaks, in the order of the rules
/// (docs/specs/enregistrement.md, "Le filtre").
public enum TrackRejection: Error, CaseIterable, Sendable {
    /// Rule 1: `invalid_time`.
    case invalidTime
    /// Rule 2: `invalid_position`.
    case invalidPosition
    /// Rule 3: `inaccurate`.
    case inaccurate
    /// Rule 4: `before_start`.
    case beforeStart
    /// Rule 5: `not_after`.
    case notAfter
    /// Rule 6: `too_fast`.
    case tooFast
}

/// A position of the recording (docs/specs/enregistrement.md, "Un point").
public struct TrackPoint: Equatable, Sendable {
    /// The time of the measure, in milliseconds since 1970 in UTC.
    public let time: Int64
    /// Degrees, WGS 84.
    public let latitude: Double
    /// Degrees, WGS 84.
    public let longitude: Double
    /// Metres above the WGS 84 ellipsoid, when the system knows it.
    public let altitude: Double?
    /// The horizontal accuracy in metres, when the system gives one.
    public let accuracy: Double?

    public init(
        time: Int64, latitude: Double, longitude: Double, altitude: Double?, accuracy: Double?
    ) {
        self.time = time
        self.latitude = latitude
        self.longitude = longitude
        self.altitude = altitude
        self.accuracy = accuracy
    }

    /// The point of the raw values of a `CLLocation` ("Du système au point"): its
    /// `timestamp.timeIntervalSince1970`, its `coordinate`, its `ellipsoidalAltitude` and its two
    /// accuracies. A time that is not finite, or out of the bounds of the rule 1 once in
    /// milliseconds, gives `.invalidTime`, and never crashes. The altitude is there only with a
    /// vertical accuracy above zero, and the accuracy unless it is negative; a value that is not
    /// finite counts as missing.
    public static func converted(
        timeIntervalSince1970: Double, latitude: Double, longitude: Double,
        ellipsoidalAltitude: Double, verticalAccuracy: Double, horizontalAccuracy: Double
    ) -> Result<TrackPoint, TrackRejection> {
        // Skeleton: the tests of TrackPointTests are red until this is written.
        .failure(.tooFast)
    }

    /// The great-circle distance between two positions, in metres: the haversine formula on a
    /// sphere of radius 6 371 008.8 m.
    public static func distance(
        from: (latitude: Double, longitude: Double), to: (latitude: Double, longitude: Double)
    ) -> Double {
        // Skeleton.
        -1
    }
}
