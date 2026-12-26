import Foundation
import Testing

@testable import SchussKit

/// Runs `body` with an empty folder of its own, in the temporary folder, removed at the end.
private func withFolder(_ body: (URL) throws -> Void) throws {
    let folder = FileManager.default.temporaryDirectory
        .appendingPathComponent("schuss-recorder-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: false)
    defer { try? FileManager.default.removeItem(at: folder) }
    try body(folder)
}

/// The bytes of each file of the folder, by its name, as a second reader sees them.
private func files(_ folder: URL) -> [String: Data] {
    let names = (try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? []
    return Dictionary(
        uniqueKeysWithValues: names.map {
            ($0, (try? Data(contentsOf: folder.appendingPathComponent($0))) ?? Data())
        })
}

/// The name of the file `number` of the recording `stamp`, as the spec writes it.
private func name(_ stamp: String, _ number: String = "0001") -> String {
    "\(stamp)-\(number).track"
}

/// The bytes of the lines of these points.
private func lines(_ points: [TrackPoint]) -> Data {
    Data(points.map { TrackFiles.line(of: $0) + "\n" }.joined().utf8)
}

/// A point at the same place, `seconds` after the start of the tests.
private func after(_ seconds: Int) -> TrackPoint {
    trackPoint(trackStart + Int64(seconds) * 1000)
}

/// The points, the minutes and the gap of the summary of a recorder.
private func three(_ recorder: TrackRecorder) -> [Int] {
    [recorder.summary.points, recorder.summary.minutes, recorder.summary.gap]
}

/// The points, the minutes, the gap and the rejected points of a summary, if there is one.
private func four(_ summary: TrackSummary?) -> [Int?]? {
    summary.map { [$0.points, $0.minutes, $0.gap, $0.rejected] }
}

private let stamp = "20261224T093000Z"

/// How the first write of a new file fails: on a file open for reading only, the same with the
/// bytes of a cut line in the file, or with the file gone, so that removing it fails too. Or
/// the file does not open at all, and no write is tried. For `gone` the test removes the file
/// itself: that no file stays then says nothing of the recorder, only that it stops when the
/// removal fails.
enum TrackWriteFault: CaseIterable { case readOnly, cutLine, gone, noOpening }

/// The opening of the app, except for the file `number` of the recording, whose first write
/// fails as `fault`.
private func opening(failing number: Int, as fault: TrackWriteFault) -> (URL) throws -> FileHandle {
    var opened = 0
    return { url in
        opened += 1
        guard opened == number else { return try TrackRecorder.opened(url) }
        // No file is under a file: this opening throws.
        let under = url.appendingPathComponent("no")
        if fault == .noOpening { return try TrackRecorder.opened(under) }
        if fault == .cutLine { try Data("1798104600000 45".utf8).write(to: url) }
        let file = try FileHandle(forReadingFrom: url)
        if fault == .gone { try FileManager.default.removeItem(at: url) }
        return file
    }
}

@Suite("The recorder of the positions")
struct TrackRecorderTests {
    // The folder is missing at the start: it comes with the first file.
    @Test("writes each kept point as a line that a second reader sees at once")
    func writesEachPoint() throws {
        try withFolder { parent in
            let folder = parent.appendingPathComponent("tracks")
            let recorder = try #require(TrackRecorder(directory: folder, start: trackStart + 999))
            #expect(files(folder).isEmpty)
            let points = [
                after(1), after(2),
                TrackPoint(
                    time: trackStart + 62_000, latitude: 45, longitude: 6, altitude: 1850.25,
                    accuracy: 0),
            ]
            for count in 1...3 {
                recorder.add(.success(points[count - 1]))
                #expect(files(folder) == [name(stamp): lines(Array(points.prefix(count)))])
            }
            #expect(three(recorder) == [3, 1, 60])
            #expect(recorder.summary.rejected == 0)
            #expect(!recorder.failed)
        }
    }

    @Test("starts the next file at the 601st point of a file, and never writes a closed file")
    func rotation() throws {
        try withFolder { folder in
            let recorder = try #require(TrackRecorder(directory: folder, start: trackStart))
            let points = (0..<1201).map(after)
            for point in points.prefix(600) { recorder.add(.success(point)) }
            let first = lines(Array(points.prefix(600)))
            #expect(files(folder) == [name(stamp): first])
            recorder.add(.success(points[600]))
            let second = lines([points[600]])
            #expect(files(folder) == [name(stamp): first, name(stamp, "0002"): second])
            for point in points.dropFirst(601) { recorder.add(.success(point)) }
            let found = files(folder)
            #expect(found.count == 3)
            #expect(found[name(stamp)] == first)
            #expect(found[name(stamp, "0002")] == lines(Array(points[600..<1200])))
            #expect(found[name(stamp, "0003")] == lines([points[1200]]))
            #expect(three(recorder) == [1201, 20, 1])
            #expect(TrackRecorder.lastRecording(in: folder) == points)
        }
    }

    @Test("leaves no file when no point is kept")
    func nothingKept() throws {
        try withFolder { folder in
            let recorder = try #require(TrackRecorder(directory: folder, start: trackStart))
            recorder.add(.failure(.invalidTime))
            recorder.add(.success(after(-1)))
            recorder.add(.success(trackPoint(trackStart, accuracy: 51)))
            #expect(files(folder).isEmpty)
            #expect(three(recorder) == [0, 0, 0])
            #expect(recorder.summary.rejected == 3)
            #expect(!recorder.failed)
            #expect(TrackRecorder.lastRecording(in: folder) == [])
        }
    }

    @Test("counts a rejected point, which changes neither the files nor the last kept point")
    func rejected() throws {
        try withFolder { folder in
            let recorder = try #require(TrackRecorder(directory: folder, start: trackStart))
            recorder.add(.success(after(0)))
            recorder.add(.success(after(1)))
            let before = files(folder)
            #expect(before == [name(stamp): lines([after(0), after(1)])])
            // 111 m from the last kept point: too fast up to 1 853 ms after it.
            let jump = trackPoint(trackStart + 2853, 45.001, 6)
            for point in [after(1), after(0), trackPoint(trackStart + 2000, accuracy: 51), jump] {
                recorder.add(.success(point))
            }
            recorder.add(.failure(.invalidTime))
            #expect(files(folder) == before)
            #expect(three(recorder) == [2, 0, 1])
            #expect(recorder.summary.rejected == 5)
            let next = trackPoint(trackStart + 2854, 45.001, 6)
            recorder.add(.success(next))
            #expect(files(folder) == [name(stamp): lines([after(0), after(1), next])])
            #expect(three(recorder) == [3, 0, 2])
            #expect(recorder.summary.rejected == 5)
        }
    }

    @Test("starts in files of its own, and never touches the files that are there")
    func restart() throws {
        try withFolder { folder in
            // A recording that the user stopped, files of older ones, and names without the form.
            let first = try #require(TrackRecorder(directory: folder, start: trackStart))
            first.add(.success(after(0)))
            first.add(.success(after(1)))
            first.stop()
            let others = [
                name("20251231T235959Z", "0002"), name("20261224T093001Z", "0007"), "notes.txt",
                "20261224T093002Z-1.track",
            ]
            for other in others {
                try Data("damaged".utf8).write(to: folder.appendingPathComponent(other))
            }
            let before = files(folder)
            #expect(before.count == 5)
            // In a second that two recordings have, whatever the numbers of their files: the
            // name moves two seconds on, and the start does not move.
            let second = try #require(TrackRecorder(directory: folder, start: trackStart + 500))
            #expect(files(folder) == before)
            second.add(.success(trackPoint(trackStart + 499)))
            second.add(.success(trackPoint(trackStart + 500)))
            #expect(second.summary.rejected == 1)
            second.stop()
            let third = try #require(TrackRecorder(directory: folder, start: trackStart + 60_000))
            third.add(.success(after(60)))
            var expected = before
            expected[name("20261224T093002Z")] = lines([trackPoint(trackStart + 500)])
            expected[name("20261224T093100Z")] = lines([after(60)])
            #expect(files(folder) == expected)
            #expect(TrackRecorder.lastRecording(in: folder) == [after(60)])
        }
    }

    @Test("takes no point once the user stopped it, a rejected one included")
    func stopped() throws {
        try withFolder { folder in
            let recorder = try #require(TrackRecorder(directory: folder, start: trackStart))
            recorder.add(.success(after(0)))
            recorder.add(.failure(.invalidTime))
            recorder.stop()
            for point in [after(1), after(-1)] { recorder.add(.success(point)) }
            recorder.add(.failure(.invalidTime))
            #expect(files(folder) == [name(stamp): lines([after(0)])])
            #expect(three(recorder) == [1, 0, 0])
            #expect(recorder.summary.rejected == 1)
            #expect(!recorder.failed)
        }
    }

    // The folder becomes a file, and no file can be born in it, as on a full disk. Or the file
    // to open is there already: nothing is written over it.
    @Test(
        "stops when a write fails, and counts the point nowhere",
        arguments: [0, 600], [false, true])
    func writeFails(written: Int, exists: Bool) throws {
        try withFolder { folder in
            let recorder = try #require(TrackRecorder(directory: folder, start: trackStart))
            for index in 0..<written { recorder.add(.success(after(index))) }
            #expect(recorder.summary.points == written)
            #expect(!recorder.failed)
            let next = name(stamp, written == 0 ? "0001" : "0002")
            if exists {
                try Data("older".utf8).write(to: folder.appendingPathComponent(next))
            } else {
                try FileManager.default.removeItem(at: folder)
                try Data().write(to: folder)
            }
            recorder.add(.success(after(written)))
            #expect(recorder.failed)
            let stopped = recorder.summary
            #expect(stopped.points == written)
            #expect(stopped.rejected == 0)
            // The recording is over: a point given afterwards changes nothing.
            recorder.add(.success(after(written + 1)))
            recorder.add(.failure(.invalidTime))
            #expect(recorder.failed)
            #expect(recorder.summary == stopped)
            if exists {
                #expect(files(folder)[next] == Data("older".utf8))
                #expect(files(folder).count == (written == 0 ? 1 : 2))
            }
        }
    }

    // The file opens, and its first write fails. Left there, a file without a point would hide
    // the last recording at the next launch, and hold its second.
    @Test(
        "leaves no file when the first write of its first file fails, and touches no older one",
        arguments: TrackWriteFault.allCases, [false, true])
    func firstWriteFails(fault: TrackWriteFault, older: Bool) throws {
        try withFolder { parent in
            // Without an older recording the folder is missing: it comes with the file.
            let folder = older ? parent : parent.appendingPathComponent("tracks")
            let past = [after(-120), after(-60)]
            if older {
                try lines(past).write(to: folder.appendingPathComponent(name("20261224T092800Z")))
            }
            let before = files(folder)
            #expect(before.count == (older ? 1 : 0))
            let recorder = try #require(
                TrackRecorder(
                    directory: folder, start: trackStart, open: opening(failing: 1, as: fault)))
            recorder.add(.failure(.invalidTime))
            recorder.add(.success(after(0)))
            #expect(recorder.failed)
            recorder.add(.success(after(1)))
            recorder.add(.failure(.invalidTime))
            #expect(three(recorder) == [0, 0, 0])
            #expect(recorder.summary.rejected == 1)
            #expect(files(folder) == before)
            // The folder stays, even empty: one that is gone has no names to give.
            let names = try? FileManager.default.contentsOfDirectory(atPath: folder.path)
            #expect(names == Array(before.keys))
            #expect(TrackRecorder.lastRecording(in: folder) == (older ? past : []))
            let last = TrackRecorder.lastSummary(in: folder)
            #expect(last.map { [$0.points, $0.minutes, $0.gap] } == (older ? [2, 1, 60] : nil))
            // The second is not taken: the next recording has its name.
            let next = try #require(TrackRecorder(directory: folder, start: trackStart))
            next.add(.success(after(0)))
            #expect(files(folder)[name(stamp)] == lines([after(0)]))
            #expect(files(folder).count == before.count + 1)
        }
    }

    @Test(
        "leaves no next file when its first write fails, and the file before keeps its points",
        arguments: TrackWriteFault.allCases)
    func nextFileFirstWriteFails(fault: TrackWriteFault) throws {
        try withFolder { folder in
            let recorder = try #require(
                TrackRecorder(
                    directory: folder, start: trackStart, open: opening(failing: 2, as: fault)))
            let points = (0..<600).map(after)
            for point in points { recorder.add(.success(point)) }
            #expect(!recorder.failed)
            recorder.add(.success(after(600)))
            #expect(recorder.failed)
            recorder.add(.success(after(601)))
            #expect(files(folder) == [name(stamp): lines(points)])
            #expect(three(recorder) == [600, 9, 1])
            #expect(recorder.summary.rejected == 0)
            #expect(TrackRecorder.lastRecording(in: folder) == points)
        }
    }

    // The file in progress is closed under the recorder, after the bytes of a cut line or not:
    // its next write fails.
    @Test(
        "stops when a later write of a file fails, and the file keeps its lines",
        arguments: [false, true])
    func laterWriteFails(cut: Bool) throws {
        try withFolder { folder in
            var file: FileHandle?
            let started = TrackRecorder(directory: folder, start: trackStart) { url in
                let opened = try TrackRecorder.opened(url)
                file = opened
                return opened
            }
            let recorder = try #require(started)
            let points = [after(0), after(60)]
            for point in points { recorder.add(.success(point)) }
            if cut { try file?.write(contentsOf: Data("17981".utf8)) }
            try #require(file).close()
            recorder.add(.failure(.invalidTime))
            recorder.add(.success(after(61)))
            #expect(recorder.failed)
            recorder.add(.success(after(62)))
            recorder.add(.failure(.invalidTime))
            #expect(files(folder) == [name(stamp): lines(points) + Data((cut ? "17981" : "").utf8)])
            #expect(three(recorder) == [2, 1, 60])
            #expect(recorder.summary.rejected == 1)
            #expect(TrackRecorder.lastRecording(in: folder) == points)
            let last = TrackRecorder.lastSummary(in: folder)
            #expect(last.map { [$0.points, $0.minutes, $0.gap] } == [2, 1, 60])
        }
    }

    @Test("does not start without a name for its files")
    func noName() throws {
        try withFolder { folder in
            let taken = name("99991231T235959Z", "0002")
            try Data().write(to: folder.appendingPathComponent(taken))
            #expect(TrackRecorder(directory: folder, start: 253_402_300_799_000) == nil)
            // A start out of the bounds of the time has no name either.
            for start in [-1, 253_402_300_800_000] as [Int64] {
                #expect(TrackRecorder(directory: folder, start: start) == nil, "\(start)")
            }
            let recorder = TrackRecorder(directory: folder, start: 253_402_300_798_000)
            recorder?.add(.success(trackPoint(253_402_300_798_000)))
            #expect(files(folder).keys.sorted() == [name("99991231T235958Z"), taken])
        }
    }

    @Test("reads again the last recording, without damaged lines nor names without the form")
    func lastRecording() throws {
        try withFolder { folder in
            // A folder that is missing reads as an empty one.
            #expect(TrackRecorder.lastRecording(in: folder) == [])
            #expect(TrackRecorder.lastRecording(in: folder.appendingPathComponent("no")) == [])
            let last = "20261224T093001Z"
            var cut = lines([after(7), after(8)])
            cut.removeLast()
            var damaged = lines([after(3)])
            damaged.append(contentsOf: [0xFF, 0x0A])
            damaged.append(lines([after(4)]))
            let written = [
                name(stamp): lines([after(1), after(2)]), name(last): damaged,
                name(last, "0002"): lines([after(5)]), name(last, "9999"): lines([after(6)]),
                name(last, "10000"): cut, "notes.txt": lines([after(9)]),
                "20271224T093000Z-1.track": lines([after(9)]),
            ]
            for (name, data) in written {
                try data.write(to: folder.appendingPathComponent(name))
            }
            #expect(TrackRecorder.lastRecording(in: folder) == (3...7).map(after))
            #expect(files(folder) == written)
        }
    }

    // A last recording none of whose lines reads is still the last one, with a summary of 0
    // everywhere. Without a file of a recording there is none, and no summary to show.
    @Test("tells a last recording that does not read from no last recording")
    func lastSummary() throws {
        try withFolder { folder in
            #expect(TrackRecorder.lastSummary(in: folder.appendingPathComponent("no")) == nil)
            #expect(TrackRecorder.lastSummary(in: folder) == nil)
            try lines([after(9)]).write(to: folder.appendingPathComponent("notes.txt"))
            #expect(TrackRecorder.lastSummary(in: folder) == nil)
            let points = [after(0), after(60)]
            try lines(points).write(to: folder.appendingPathComponent(name(stamp)))
            #expect(four(TrackRecorder.lastSummary(in: folder)) == [2, 1, 60, nil])
            let damaged = folder.appendingPathComponent(name("20261224T093001Z"))
            try Data("damaged\n".utf8).write(to: damaged)
            #expect(TrackRecorder.lastRecording(in: folder) == [])
            #expect(four(TrackRecorder.lastSummary(in: folder)) == [0, 0, 0, nil])
        }
    }

    /// Over random points on the boundaries of the rules: reading the files again gives the kept
    /// points, the summary read again has the first three values of the summary kept up to date,
    /// and every other point is counted as rejected.
    @Test("reads again what it wrote, whatever comes", arguments: Array(UInt64(0)..<4))
    func roundTrip(seed: UInt64) throws {
        try withFolder { folder in
            var random = TrackRandom(state: seed)
            let recorder = try #require(TrackRecorder(directory: folder, start: trackStart))
            var filter = TrackFilter(start: trackStart)
            var kept: [TrackPoint] = []
            for _ in 0..<400 {
                let point = random.point(around: filter.last?.time ?? trackStart)
                if random.below(8) == 0 {
                    recorder.add(.failure(.invalidTime))
                } else {
                    recorder.add(.success(point))
                    if filter.take(point) == nil { kept.append(point) }
                }
            }
            #expect(kept.count >= 10)
            let read = TrackRecorder.lastRecording(in: folder)
            #expect(read == kept)
            #expect(recorder.summary.rejected == 400 - kept.count)
            let reread = TrackSummary(rereading: read)
            #expect(three(recorder) == [kept.count, reread.minutes, reread.gap])
        }
    }
}
