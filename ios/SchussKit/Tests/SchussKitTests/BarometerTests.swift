import SchussKit
import Testing

/// A barometer that the device has and that the app may read, after these measures in
/// hectopascals.
private func barometer(_ measures: [Double] = []) -> Barometer {
    var barometer = Barometer(available: true, access: .authorized)
    for measure in measures { barometer.measure(hectopascals: measure) }
    return barometer
}

@Suite("The barometer")
struct BarometerTests {
    @Test("takes a measure from 300 to 1 100 hPa", arguments: [300, 1100, 1013.25, 850.4])
    func valid(hectopascals: Double) {
        #expect(barometer([hectopascals]).pressure == hectopascals)
    }

    @Test(
        "ignores a measure that is not valid, which changes nothing",
        arguments: [(300.0).nextDown, (1100.0).nextUp, 0, -1013.25, .nan, .infinity, -.infinity])
    func invalid(hectopascals: Double) {
        #expect(barometer([hectopascals]).state == .waiting)
        #expect(barometer([hectopascals]) == barometer())
        let measured = barometer([1013.25])
        #expect(measured.state == .measured(hectopascals: 1013))
        #expect(barometer([1013.25, hectopascals]) == measured)
    }

    @Test("keeps the last valid measure")
    func lastValid() {
        #expect(barometer([900, 950]).pressure == 950)
        #expect(barometer([900, 950, 1101, 299]).state == .measured(hectopascals: 950))
    }

    // CMAltimeter gives kilopascals. The same number taken for hectopascals would be valid for
    // 1 013.25, and is not: 10 132.5 hPa.
    @Test("takes the kilopascals of the system as ten times as many hectopascals")
    func kilopascals() {
        let rows: [(kilopascals: Double, pressure: Double?)] = [
            (101.375, 1013.75), (101.25, 1012.5), (30, 300), (110, 1100), (30.0.nextDown, nil),
            (110.0.nextUp, nil), (1013.25, nil), (.nan, nil), (.infinity, nil),
        ]
        for row in rows {
            var found = Barometer(available: true, access: .authorized)
            found.measure(kilopascals: row.kilopascals)
            #expect(found.pressure == row.pressure, "\(row)")
            #expect(found == barometer(row.pressure.map { [$0] } ?? []), "\(row)")
        }
    }

    // The order of the spec: absent, then denied, then measured with a valid measure, otherwise
    // waiting. A restricted access is a denied one; the system that has not asked yet denies
    // nothing.
    @Test("is absent, then denied, then measured or waiting, for each status of the access")
    func states() {
        let rows: [(access: MotionAccess, waiting: BarometerState, measured: BarometerState)] = [
            (.undetermined, .waiting, .measured(hectopascals: 850)),
            (.restricted, .denied, .denied),
            (.denied, .denied, .denied),
            (.authorized, .waiting, .measured(hectopascals: 850)),
        ]
        #expect(rows.map(\.access) == MotionAccess.allCases)
        for row in rows {
            for (measures, state) in [
                ([], row.waiting), ([29.9], row.waiting), ([850.4], row.measured),
            ] as [([Double], BarometerState)] {
                var found = Barometer(available: true, access: row.access)
                for measure in measures { found.measure(hectopascals: measure) }
                #expect(found.state == state, "\(row.access) after \(measures)")
                found.available = false
                #expect(found.state == .unavailable, "\(row.access) after \(measures)")
            }
        }
    }

    // The state depends only on the sensor, the access and the last valid measure.
    @Test(
        "finds its last valid measure again when the access is taken away then given back",
        arguments: [MotionAccess.restricted, .denied])
    func accessGivenBack(access: MotionAccess) {
        var found = barometer([900, 950.5])
        found.access = access
        #expect(found.state == .denied)
        found.measure(hectopascals: 1101)
        found.access = .authorized
        #expect(found.state == .measured(hectopascals: 951))
        #expect(found.pressure == 950.5)
        var waiting = barometer()
        waiting.access = access
        #expect(waiting.state == .denied)
        waiting.access = .authorized
        #expect(waiting.state == .waiting)
    }

    // A valid measure always counts, whatever the access when it comes.
    @Test("keeps a valid measure that comes while the access is denied, or without a barometer")
    func measuredWithoutAccess() {
        var found = Barometer(available: false, access: .denied)
        found.measure(hectopascals: 900)
        found.measure(kilopascals: 95.0625)
        #expect(found.pressure == 950.625)
        #expect(found.state == .unavailable)
        found.available = true
        #expect(found.state == .denied)
        found.access = .authorized
        #expect(found.state == .measured(hectopascals: 951))
    }

    // floor(p + 0,5): the half goes up, never to the even number.
    @Test(
        "shows whole hectopascals, rounded to the nearest, the half up",
        arguments: [
            (1013.5, 1014), (1013.49, 1013), (1013.5.nextDown, 1013), (1012.5, 1013),
            (300, 300), (300.5, 301), (1099.5, 1100), (1100, 1100),
        ] as [(Double, Int)])
    func shown(hectopascals: Double, whole: Int) {
        #expect(barometer([hectopascals]).state == .measured(hectopascals: whole))
    }
}
