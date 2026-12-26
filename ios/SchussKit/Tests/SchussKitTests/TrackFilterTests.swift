import SchussKit
import Testing

/// The instant when the recordings of the tests start: 2026-12-24 09:30:00 UTC.
let trackStart: Int64 = 1_798_104_600_000

/// A point that the rules 1 to 3 keep, unless a test gives it another value.
func trackPoint(
    _ time: Int64, _ latitude: Double = 45, _ longitude: Double = 6, accuracy: Double? = 5
) -> TrackPoint {
    TrackPoint(
        time: time, latitude: latitude, longitude: longitude, altitude: nil, accuracy: accuracy)
}

/// What a filter says of `point` as its first point. A kept point becomes the last kept point,
/// and a rejected one leaves none.
private func first(_ point: TrackPoint, start: Int64 = trackStart) -> TrackRejection? {
    var filter = TrackFilter(start: start)
    let rejection = filter.take(point)
    #expect(filter.last == (rejection == nil ? point : nil))
    return rejection
}

/// SplitMix64: a small generator whose sequence is the same on every platform. It is not a
/// `RandomNumberGenerator`: how the standard library draws a value from one can change with the
/// toolchain, and the cases of a seed with it. Each draw is written here.
struct TrackRandom {
    var state: UInt64

    mutating func next() -> UInt64 {
        state &+= 0x9E37_79B9_7F4A_7C15
        var z = state
        z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
        z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
        return z ^ (z >> 31)
    }

    /// An integer from 0 to `count` - 1.
    mutating func below(_ count: Int) -> Int {
        Int(next() % UInt64(count))
    }

    /// A double from `range`, among 2^53 evenly spaced ones.
    mutating func double(in range: ClosedRange<Double>) -> Double {
        let part = Double(next() >> 11) * 0x1p-53
        return range.lowerBound + (range.upperBound - range.lowerBound) * part
    }

    /// One of `values`, which has one at least.
    mutating func pick<Value>(_ values: [Value]) -> Value {
        values[below(values.count)]
    }

    /// A point on a boundary of the rules, or next to one. Its time is around `time`: a
    /// millisecond or a boundary of the speed away, or days after, when 60 m/s reach any place.
    /// Never the last millisecond of the year 9999, which the tables test: once kept, no point
    /// could be after it.
    mutating func point(around time: Int64) -> TrackPoint {
        let times: [Int64] = [
            time + 1, time + 1310, time + 1311, time + 1853, time + 1854, time + 60_000,
            time + 400_000_000, time + 400_000_000, time, time - 1, trackStart, trackStart - 1, 0,
            -1, 253_402_300_800_000, .min, .max,
        ]
        let latitudes: [Double] = [45, 45, 45, 45.001, 45.2, 90, -90, 90.0.nextUp, .nan, .infinity]
        let longitudes: [Double] = [6, 6, 6, 6.001, 6.7, 180, -180, (-180.0).nextDown, .nan]
        let accuracies: [Double?] = [5, 5, 5, 0, 50, 50.0.nextUp, -1, .nan, nil]
        return TrackPoint(
            time: pick(times), latitude: pick(latitudes), longitude: pick(longitudes),
            altitude: nil, accuracy: pick(accuracies))
    }
}

@Suite("The filter of the positions")
struct TrackFilterTests {
    @Test("keeps a time on the bounds", arguments: [0, 253_402_300_799_999] as [Int64])
    func timeKept(time: Int64) {
        #expect(first(trackPoint(time), start: 0) == nil)
    }

    @Test(
        "rejects a time out of the bounds",
        arguments: [-1, 253_402_300_800_000, .min, .max] as [Int64])
    func timeRejected(time: Int64) {
        #expect(first(trackPoint(time), start: 0) == .invalidTime)
    }

    @Test(
        "keeps a position on the bounds",
        arguments: [(90, 180), (-90, -180), (90, -180), (-90, 180), (0, 0)] as [(Double, Double)])
    func positionKept(latitude: Double, longitude: Double) {
        #expect(first(trackPoint(trackStart, latitude, longitude)) == nil)
    }

    @Test(
        "rejects a position past a bound or not finite",
        arguments: [
            (90.0.nextUp, 6.0), ((-90.0).nextDown, 6), (.infinity, 6), (-.infinity, 6), (.nan, 6),
            (45, 180.0.nextUp), (45, (-180.0).nextDown), (45, .infinity), (45, -.infinity),
            (45, .nan),
        ] as [(Double, Double)])
    func positionRejected(latitude: Double, longitude: Double) {
        #expect(first(trackPoint(trackStart, latitude, longitude)) == .invalidPosition)
    }

    @Test("keeps an accuracy from 0 to 50 m", arguments: [0, -0.0, 5, 50])
    func accuracyKept(accuracy: Double) {
        #expect(first(trackPoint(trackStart, accuracy: accuracy)) == nil)
    }

    @Test(
        "rejects an accuracy above 50 m, negative, not finite or missing",
        arguments: [(50.0).nextUp, -1, -Double.leastNonzeroMagnitude, .nan, .infinity, nil]
            as [Double?])
    func accuracyRejected(accuracy: Double?) {
        #expect(first(trackPoint(trackStart, accuracy: accuracy)) == .inaccurate)
    }

    @Test("keeps a point at the start, and rejects one a millisecond before")
    func start() {
        #expect(first(trackPoint(trackStart)) == nil)
        #expect(first(trackPoint(trackStart - 1)) == .beforeStart)
    }

    // No recording starts with such a start: it has no file name. The filter still answers by
    // the rules 1 to 3, and takes any point without crashing.
    @Test(
        "does not crash with a start out of the bounds of the time",
        arguments: [.min, -1, 253_402_300_800_000, .max] as [Int64])
    func startOutOfBounds(start: Int64) {
        var filter = TrackFilter(start: start)
        #expect(filter.take(trackPoint(-1)) == .invalidTime)
        #expect(filter.take(trackPoint(.max)) == .invalidTime)
        #expect(filter.take(trackPoint(0, 91, 6)) == .invalidPosition)
        #expect(filter.take(trackPoint(0, accuracy: nil)) == .inaccurate)
        for time in [0, trackStart, 253_402_300_799_999] as [Int64] {
            _ = filter.take(trackPoint(time))
            _ = filter.take(trackPoint(time, -45, 170))
        }
    }

    @Test("rejects a time that is not after the last kept point, and keeps one a millisecond after")
    func notAfter() {
        var filter = TrackFilter(start: trackStart)
        let last = trackPoint(trackStart + 5000)
        #expect(filter.take(last) == nil)
        #expect(filter.take(trackPoint(trackStart + 5000)) == .notAfter)
        #expect(filter.take(trackPoint(trackStart + 4999)) == .notAfter)
        #expect(filter.last == last)
        // At the same place the distance is 0: kept from 1 ms.
        #expect(filter.take(trackPoint(trackStart + 5001)) == nil)
        #expect(filter.last == trackPoint(trackStart + 5001))
    }

    // docs/specs/enregistrement.md, "La frontière de la vitesse": the boundary is tested by the
    // time. After a jump, the next points are still compared to the last kept point.
    @Test("rejects a point above 60 m/s from the last kept point, to the millisecond")
    func speed() {
        let rows: [(from: (Double, Double), to: (Double, Double), kept: Int64, tooFast: Int64)] = [
            ((45, 6), (45.001, 6), 1854, 1853), ((45, 6), (45, 6.001), 1311, 1310),
            ((45.2, 6.7), (45.21, 6.72), 32023, 32022),
        ]
        for row in rows {
            var filter = TrackFilter(start: trackStart)
            let last = trackPoint(trackStart, row.from.0, row.from.1)
            #expect(filter.take(last) == nil, "\(row)")
            for delta in [1, row.tooFast] {
                let jump = trackPoint(trackStart + delta, row.to.0, row.to.1)
                #expect(filter.take(jump) == .tooFast, "\(row) after \(delta) ms")
                #expect(filter.last == last, "\(row) after \(delta) ms")
            }
            let next = trackPoint(trackStart + row.kept, row.to.0, row.to.1)
            #expect(filter.take(next) == nil, "\(row)")
            #expect(filter.last == next, "\(row)")
        }
    }

    @Test("judges the first kept point by the rules 1 to 4 only, whatever was rejected before")
    func firstKept() {
        var filter = TrackFilter(start: trackStart)
        #expect(filter.take(trackPoint(trackStart + 9000, accuracy: 51)) == .inaccurate)
        #expect(filter.take(trackPoint(trackStart - 1)) == .beforeStart)
        #expect(filter == TrackFilter(start: trackStart))
        // Before the rejected point, and 111 m from it: neither the rule 5 nor the rule 6 applies.
        let point = trackPoint(trackStart, 45.001, 6)
        #expect(filter.take(point) == nil)
        #expect(filter.last == point)
    }

    // Each row breaks one rule less than the row before: the rules 1 to 6, 2 to 6, and so on.
    @Test("gives the first rule that a point breaks")
    func order() {
        var filter = TrackFilter(start: trackStart)
        let last = trackPoint(trackStart + 1000)
        #expect(filter.take(last) == nil)
        let rows: [(TrackPoint, TrackRejection)] = [
            (trackPoint(-1, 91, 6, accuracy: nil), .invalidTime),
            (trackPoint(trackStart - 1, 91, 6, accuracy: nil), .invalidPosition),
            (trackPoint(trackStart - 1, 46, 6, accuracy: nil), .inaccurate),
            (trackPoint(trackStart - 1, 46, 6), .beforeStart),
            (trackPoint(trackStart + 1000, 46, 6), .notAfter),
            (trackPoint(trackStart + 1001, 46, 6), .tooFast),
        ]
        for (point, rejection) in rows {
            #expect(filter.take(point) == rejection)
            #expect(filter.last == last)
        }
    }

    // The example of the spec, from the values of the system.
    @Test("rejects a point at the latitude 91 and without accuracy for its position")
    func latitudeBeforeAccuracy() {
        let converted = TrackPoint.converted(
            timeIntervalSince1970: 1_798_104_600, latitude: 91, longitude: 6,
            ellipsoidalAltitude: 1850, verticalAccuracy: 4, horizontalAccuracy: -1)
        var filter = TrackFilter(start: trackStart)
        let rejection =
            switch converted {
            case .success(let point): filter.take(point)
            case .failure(let rejection): rejection
            }
        #expect(rejection == .invalidPosition)
        #expect(filter.last == nil)
    }

    /// Over random points on the boundaries of the rules: nothing crashes, a kept point is after
    /// the one before and becomes the last kept point, and a rejected point changes nothing.
    @Test("keeps each point after the one before, whatever comes", arguments: Array(UInt64(0)..<8))
    func keptAfterTheOneBefore(seed: UInt64) {
        var random = TrackRandom(state: seed)
        var filter = TrackFilter(start: trackStart)
        var kept = 0
        var rejections: Set<TrackRejection> = []
        for _ in 0..<400 {
            let before = filter
            let point = random.point(around: before.last?.time ?? trackStart)
            if let rejection = filter.take(point) {
                rejections.insert(rejection)
                #expect(filter == before, "\(point)")
            } else {
                kept += 1
                #expect(filter.last == point)
                #expect(point.time >= trackStart, "\(point)")
                #expect(point.time > before.last?.time ?? -1, "\(point) after \(before)")
            }
        }
        // The generator reaches every answer of the filter, whose exact cases are in the tables
        // above.
        #expect(kept >= 10)
        #expect(rejections == Set(TrackRejection.allCases))
    }
}
