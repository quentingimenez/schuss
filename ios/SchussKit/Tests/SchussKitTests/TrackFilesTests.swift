import Foundation
import SchussKit
import Testing

/// The bytes of a file: each line, ended by a line feed.
private func bytes(_ lines: [String]) -> Data {
    Data(lines.map { $0 + "\n" }.joined().utf8)
}

/// The bits of each point: the same bits are the same integers and the same doubles, and a
/// missing altitude stays missing.
private func bits(_ points: [TrackPoint]) -> [[UInt64?]] {
    points.map {
        [
            UInt64(bitPattern: $0.time), $0.latitude.bitPattern, $0.longitude.bitPattern,
            $0.altitude?.bitPattern, $0.accuracy?.bitPattern,
        ]
    }
}

/// The names of the files of the recording `stamp` with these numbers, as the spec writes them.
private func names(_ stamp: String, _ numbers: [String] = ["0001"]) -> [String] {
    numbers.map { "\(stamp)-\($0).track" }
}

/// Points that the rules 1 to 3 keep, on their bounds and with doubles that a careless format
/// would round.
private let written: [TrackPoint] = [
    TrackPoint(time: trackStart, latitude: 45.2, longitude: 6.7, altitude: 1850.25, accuracy: 5),
    TrackPoint(time: 0, latitude: 90, longitude: 180, altitude: nil, accuracy: 0),
    TrackPoint(
        time: 253_402_300_799_999, latitude: -90, longitude: -180, altitude: -12.5, accuracy: 50),
    TrackPoint(
        time: 1, latitude: 0.1 + 0.2, longitude: 45.123456789012345, altitude: 1e-7,
        accuracy: .leastNonzeroMagnitude),
    TrackPoint(
        time: 2, latitude: -0.0, longitude: 1e-300, altitude: .greatestFiniteMagnitude,
        accuracy: -0.0),
]

@Suite("The files of a recording")
struct TrackFilesTests {
    @Test("names a file by the start of its recording, cut to the second in UTC, and its number")
    func name() {
        let stamps: [(start: Int64, stamp: String)] = [
            (trackStart, "20261224T093000Z"), (trackStart + 999, "20261224T093000Z"),
            (trackStart + 1000, "20261224T093001Z"), (0, "19700101T000000Z"),
            (1_835_438_400_000, "20280229T120000Z"), (4_107_542_400_000, "21000301T000000Z"),
            (253_402_300_799_999, "99991231T235959Z"),
        ]
        for row in stamps {
            #expect(TrackFiles.stamp(start: row.start, names: []) == row.stamp, "\(row)")
        }
        for (number, digits) in [(1, "0001"), (12, "0012"), (9999, "9999"), (10000, "10000")] {
            let name = TrackFiles.name(stamp: "20261224T093000Z", number: number)
            #expect(name == "20261224T093000Z-\(digits).track")
        }
    }

    @Test("moves the start a second on while a file of the folder has it, whatever its number")
    func collision() {
        let taken =
            names("20261224T093000Z", ["0001", "0002"]) + names("20261224T093001Z", ["0002"])
            + names("20261231T235959Z", ["10000"]) + names("20280228T235959Z")
            + names("20261224T093003Z")
        #expect(TrackFiles.stamp(start: trackStart, names: taken) == "20261224T093002Z")
        #expect(TrackFiles.stamp(start: trackStart + 1999, names: taken) == "20261224T093002Z")
        #expect(TrackFiles.stamp(start: trackStart + 2000, names: taken) == "20261224T093002Z")
        #expect(TrackFiles.stamp(start: 1_798_761_599_000, names: taken) == "20270101T000000Z")
        #expect(TrackFiles.stamp(start: 1_835_395_199_000, names: taken) == "20280229T000000Z")
    }

    @Test("has no name past the last second of the year 9999, nor for a start out of the bounds")
    func noName() {
        let last = names("99991231T235959Z", ["0002"])
        #expect(TrackFiles.stamp(start: 253_402_300_798_000, names: last) == "99991231T235958Z")
        #expect(TrackFiles.stamp(start: 253_402_300_799_999, names: last) == nil)
        let two = last + names("99991231T235958Z")
        #expect(TrackFiles.stamp(start: 253_402_300_798_000, names: two) == nil)
        for start in [.min, -1, 253_402_300_800_000, .max] as [Int64] {
            #expect(TrackFiles.stamp(start: start, names: []) == nil, "\(start)")
        }
    }

    @Test("finds the files of the last recording, in the order of their numbers")
    func last() {
        let older = names("20261224T093000Z", ["0001", "0002", "0003"]) + names("20251231T235959Z")
        let files = names("20261224T093001Z", ["10000", "0002", "9999", "0001"])
        let sorted = names("20261224T093001Z", ["0001", "0002", "9999", "10000"])
        #expect(TrackFiles.last(among: older + files) == sorted)
        #expect(TrackFiles.last(among: files + older) == sorted)
        #expect(TrackFiles.last(among: names("20251231T235959Z")) == names("20251231T235959Z"))
        #expect(TrackFiles.last(among: []) == [])
    }

    // The examples of the spec, and the second one with the greatest start of the folder.
    @Test("ignores a name that has not the form, for the collision as for the last recording")
    func foreignNames() {
        let foreign = ["notes.txt", "20261224T093000Z-1.track", "20271224T093000Z-1.track"]
        #expect(TrackFiles.stamp(start: trackStart, names: foreign) == "20261224T093000Z")
        let files = names("20261224T093000Z", ["0002", "0001"])
        let sorted = names("20261224T093000Z", ["0001", "0002"])
        #expect(TrackFiles.last(among: foreign + files) == sorted)
        #expect(TrackFiles.last(among: foreign) == [])
    }

    // A name has the form when the app could have written it: an instant of UTC in the bounds
    // of the time, and a number from 1, on four digits at least and nine at most.
    @Test(
        "ignores a name that the app could not have written, and does not crash",
        arguments: ["0000", "00001", "1000000000", "99999999999999999999", "+001", "-001", ""]
            .map { "20261224T093000Z-\($0).track" }
            + [
                "20261340T250000Z", "20261224T235960Z", "20270229T000000Z", "19691231T000000Z",
                "20261224t093000z", "2026-224T093000Z", "20261224T093000",
            ].map { "\($0)-0001.track" }
            + ["20261224T093000Z-0001.TRACK", "20261224T093000Z_0001.track", "", "-"])
    func withoutTheForm(name: String) {
        #expect(TrackFiles.last(among: [name]) == [])
        #expect(TrackFiles.stamp(start: trackStart, names: [name]) == "20261224T093000Z")
    }

    // Each name is the last recording of its folder, and takes its own start.
    @Test(
        "takes a name on a bound of the form",
        arguments: [
            ("20261224T093000Z-999999999.track", trackStart, "20261224T093001Z"),
            ("20280229T235959Z-0001.track", 1_835_481_599_000, "20280301T000000Z"),
            ("19700101T000000Z-0001.track", 0, "19700101T000001Z"),
            ("99991231T235959Z-0001.track", 253_402_300_799_000, nil),
        ] as [(String, Int64, String?)])
    func onABoundOfTheForm(name: String, start: Int64, next: String?) {
        #expect(TrackFiles.last(among: ["notes.txt", name]) == [name])
        #expect(TrackFiles.stamp(start: start, names: [name]) == next)
    }

    // The format of a line, and other writings of the same point, which the app never writes.
    @Test("writes a point as its decimal fields, and reads no other writing of it")
    func writing() {
        let line = "1798104600000 45.2 6.7 1850.25 5.0"
        #expect(TrackFiles.line(of: written[0]) == line)
        #expect(TrackFiles.line(of: written[1]) == "0 90.0 180.0 - 0.0")
        let others = [
            "+1798104600000 45.2 6.7 1850.25 5.0", "1798104600000 45.20 6.7 1850.25 5.0",
            "1798104600000 4.52e1 6.7 1850.25 5.0", "1798104600000 45.2 6.7 nan 5.0",
            "1798104600000 45.2 6.7  5.0", "1798104600000 45.2 6.7 1850.25 0x1.4p2",
            "1798104600000 45.2 6.7 1850.25 5.0 ", "1798104600000 45.2 6.7 1850.25 5.0 7",
            "1798104600000 45.2 6.7 1850.25", "1798104600000 45.2 6.7 1850.25 5.0\u{0}",
        ]
        for other in others {
            #expect(TrackFiles.points(in: bytes([other, line])) == [written[0]], "\(other)")
        }
    }

    @Test("reads again exactly the points it wrote")
    func roundTrip() {
        let lines = written.map(TrackFiles.line(of:))
        for line in lines {
            #expect(!line.isEmpty && !line.utf8.contains(0x0A), "\(String(reflecting: line))")
        }
        #expect(bits(TrackFiles.points(in: bytes(lines))) == bits(written))
        #expect(TrackFiles.points(in: Data()) == [])
    }

    // A line that reads, but whose point breaks one of the rules 1 to 3, is not readable either.
    @Test("ignores a line that it cannot read, wherever it is")
    func unreadable() {
        let lines = written.map(TrackFiles.line(of:))
        let broken = [
            trackPoint(-1), trackPoint(253_402_300_800_000), trackPoint(1, 90.0.nextUp, 6),
            trackPoint(1, 45, (-180.0).nextDown), trackPoint(1, accuracy: 50.0.nextUp),
            trackPoint(1, accuracy: -1), trackPoint(1, accuracy: nil),
        ].map(TrackFiles.line(of:))
        // A carriage return before the line feed makes a line unreadable, even one that reads.
        let returned = lines[0] + "\r"
        #expect(TrackFiles.points(in: Data(lines.map { $0 + "\r\n" }.joined().utf8)) == [])
        for garbage in ["", "not a point", "\r", returned, "\u{0}", " ", "\u{FEFF}"] + broken {
            for index in 0...lines.count {
                var damaged = lines
                damaged.insert(garbage, at: index)
                let found = TrackFiles.points(in: bytes(damaged))
                #expect(bits(found) == bits(written), "\(String(reflecting: garbage)) at \(index)")
            }
        }
        // Bytes that are not UTF-8.
        var data = bytes(Array(lines.prefix(2)))
        data.append(contentsOf: [0xFF, 0xFE, 0x0A])
        data.append(bytes(Array(lines.dropFirst(2))))
        #expect(bits(TrackFiles.points(in: data)) == bits(written))
    }

    @Test("ignores the last line when its line feed is missing, even if it reads")
    func cutLastLine() {
        let lines = written.map(TrackFiles.line(of:))
        let cut = bytes(lines).dropLast()
        #expect(bits(TrackFiles.points(in: Data(cut))) == bits(Array(written.dropLast())))
        #expect(TrackFiles.points(in: Data(lines[0].utf8)) == [])
        #expect(bits(TrackFiles.points(in: bytes([lines[0]]))) == bits([written[0]]))
    }

    @Test("does not judge the rules 4 to 6 again")
    func noLaterRule() {
        // The same time twice, then an earlier time on the other side of the Earth.
        let points = [trackPoint(5000), trackPoint(5000), trackPoint(1000, -45, 170)]
        #expect(TrackFiles.points(in: bytes(points.map(TrackFiles.line(of:)))) == points)
    }

    /// Over random files: the points come back whatever lines are damaged between them, a file
    /// cut anywhere gives the points of its whole lines, and no damaged file crashes.
    @Test("gives back the whole lines of a damaged file", arguments: Array(UInt64(0)..<8))
    func damaged(seed: UInt64) {
        var random = TrackRandom(state: seed)
        var data = Data()
        var points: [TrackPoint] = []
        var ends: [Int] = []
        for _ in 0..<60 {
            if random.below(2) == 0 {
                // A line that no format reads: it starts with a byte that is not UTF-8.
                let garbage = (0..<random.below(13)).map { _ in UInt8(random.below(256)) }
                data.append(contentsOf: [0xFF] + garbage.filter { $0 != 0x0A } + [0x0A])
            } else {
                let point = TrackPoint(
                    time: Int64(random.below(253_402_300_800_000)),
                    latitude: random.double(in: -90...90),
                    longitude: random.double(in: -180...180),
                    altitude: random.below(2) == 0 ? nil : random.double(in: -500...9000),
                    accuracy: random.double(in: 0...50))
                points.append(point)
                data.append(bytes([TrackFiles.line(of: point)]))
                ends.append(data.count)
            }
        }
        #expect(bits(TrackFiles.points(in: data)) == bits(points))
        for _ in 0..<40 {
            let length = random.below(data.count + 1)
            let whole = Array(points.prefix(ends.prefix { $0 <= length }.count))
            #expect(bits(TrackFiles.points(in: data.prefix(length))) == bits(whole), "\(length)")
            var flipped = data
            let index = random.below(data.count)
            flipped[index] = UInt8(random.below(256))
            for point in TrackFiles.points(in: flipped) {
                var filter = TrackFilter(start: 0)
                #expect(filter.take(point) == nil, "\(point)")
            }
        }
    }
}

@Suite("The name of a file, in another time zone")
struct TrackFilesTimeZoneTests {
    // A system in UTC would hide a name written in its time zone. `cargo xtask verify` and ios.yml
    // set another one with TZ, not this test: setenv would race with the tests that read the
    // environment at the same time. The test does change the default time zone of the process for a
    // moment: no other test reads it.
    @Test("is in UTC, whatever the time zone of the system and the default one of the process")
    func timeZone() throws {
        let rows: [(start: Int64, stamp: String)] = [
            (0, "19700101T000000Z"), (trackStart, "20261224T093000Z"),
            (1_798_761_599_000, "20261231T235959Z"),
        ]
        for row in rows {
            var time = time_t(row.start / 1000)
            var local = tm()
            localtime_r(&time, &local)
            #expect(local.tm_gmtoff != 0, "UTC for the C library: set TZ=Pacific/Kiritimati")
            let date = Date(timeIntervalSince1970: Double(time))
            let offset = TimeZone.current.secondsFromGMT(for: date)
            #expect(offset != 0, "UTC for Foundation: set TZ=Pacific/Kiritimati")
            #expect(TrackFiles.stamp(start: row.start, names: []) == row.stamp)
        }
        let before = NSTimeZone.default
        defer {
            NSTimeZone.default = before
            NSTimeZone.resetSystemTimeZone()
        }
        for identifier in ["Pacific/Kiritimati", "America/Los_Angeles"] {
            NSTimeZone.default = try #require(TimeZone(identifier: identifier))
            // The calendar and a formatter of the device do read this time zone.
            #expect(Calendar.current.timeZone.identifier == identifier)
            let formatter = DateFormatter()
            formatter.dateFormat = "yyyyMMdd'T'HHmmss"
            #expect(formatter.string(from: Date(timeIntervalSince1970: 0)) != "19700101T000000")
            for row in rows {
                #expect(TrackFiles.stamp(start: row.start, names: []) == row.stamp)
            }
        }
    }
}
