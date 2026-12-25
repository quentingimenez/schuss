import SchussKit
import Testing

/// The point of the raw values of a `CLLocation` on the slopes, with the ones a test changes.
private func converted(
    time: Double = 1_798_104_600.5, altitude: Double = 1850.25, vertical: Double = 4,
    horizontal: Double = 5
) -> Result<TrackPoint, TrackRejection> {
    TrackPoint.converted(
        timeIntervalSince1970: time, latitude: 45.2, longitude: 6.7,
        ellipsoidalAltitude: altitude, verticalAccuracy: vertical, horizontalAccuracy: horizontal)
}

/// The point that `converted()` gives, with another altitude or accuracy.
private func slopes(altitude: Double? = 1850.25, accuracy: Double? = 5) -> TrackPoint {
    TrackPoint(
        time: 1_798_104_600_500, latitude: 45.2, longitude: 6.7, altitude: altitude,
        accuracy: accuracy)
}

@Suite("The point of a position of the system")
struct TrackPointTests {
    @Test("takes the time, the position, the altitude and the accuracy of the system")
    func nominal() {
        #expect(converted() == .success(slopes()))
    }

    // floor(seconds × 1000), on values that the product gives exactly, and on both bounds of the
    // rule 1: the double just under the first second of the year 10000 is its last millisecond.
    @Test(
        "cuts the time to the millisecond below",
        arguments: [
            (0.0, 0), (1.25, 1250), (1.0009765625, 1000), (0.0009765625, 0),
            (253_402_300_799.5, 253_402_300_799_500),
            (253_402_300_800.0.nextDown, 253_402_300_799_999),
        ] as [(Double, Int64)])
    func time(seconds: Double, milliseconds: Int64) {
        #expect(converted(time: seconds).map(\.time) == .success(milliseconds))
    }

    // Converting such a double to an integer crashes in Swift: the bounds are checked before.
    @Test(
        "rejects a time that is not finite or out of the bounds, and never crashes",
        arguments: [
            -Double.leastNonzeroMagnitude, -0.0009765625, -1, 253_402_300_800,
            9_223_372_036_854_775.807, 9.3e15, -9.3e15, 1e300, -1e300, .greatestFiniteMagnitude,
            .infinity, -.infinity, .nan, .signalingNaN,
        ])
    func invalidTime(seconds: Double) {
        #expect(converted(time: seconds) == .failure(.invalidTime))
    }

    // A vertical accuracy that is not a number is not above zero.
    @Test("has an altitude only when the vertical accuracy is above zero and the altitude finite")
    func altitude() {
        let rows: [(altitude: Double, vertical: Double, kept: Double?)] = [
            (1850.25, 4, 1850.25), (1850.25, .leastNonzeroMagnitude, 1850.25), (0, 4, 0),
            (-12.5, 4, -12.5), (1850.25, 0, nil), (1850.25, -1, nil), (1850.25, .nan, nil),
            (.nan, 4, nil), (.infinity, 4, nil), (-.infinity, 4, nil),
        ]
        for row in rows {
            let found = converted(altitude: row.altitude, vertical: row.vertical)
            #expect(found == .success(slopes(altitude: row.kept)), "\(row)")
        }
    }

    @Test("has an accuracy unless the horizontal accuracy is negative or not finite")
    func accuracy() {
        let rows: [(horizontal: Double, kept: Double?)] = [
            (5, 5), (0, 0), (-0.0, 0), (65, 65), (-Double.leastNonzeroMagnitude, nil), (-1, nil),
            (.nan, nil), (.infinity, nil), (-.infinity, nil),
        ]
        for row in rows {
            let found = converted(horizontal: row.horizontal)
            #expect(found == .success(slopes(accuracy: row.kept)), "\(row)")
        }
    }

    @Test("keeps the time and the position when the altitude and the accuracy are both missing")
    func missing() {
        let found = converted(vertical: 0, horizontal: -1)
        #expect(found == .success(slopes(altitude: nil, accuracy: nil)))
    }

    // docs/specs/enregistrement.md, "Les distances de référence".
    @Test("measures the reference distances to a millimetre")
    func distances() {
        let rows: [(from: (Double, Double), to: (Double, Double), metres: Double)] = [
            ((45, 6), (45, 6), 0), ((45, 6), (45.001, 6), 111.19508),
            ((0, 0), (0, 0.001), 111.19508), ((45, 6), (45, 6.001), 78.62680),
            ((45.2, 6.7), (45.21, 6.72), 1921.35587),
            ((0, 179.9995), (0, -179.9995), 111.19508), ((90, 0), (-90, 0), 20_015_114.44204),
        ]
        for row in rows {
            let found = TrackPoint.distance(from: row.from, to: row.to)
            #expect(abs(found - row.metres) <= 0.001, "\(row) gives \(found)")
        }
    }
}
