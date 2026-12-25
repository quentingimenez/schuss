import Foundation
import SchussKit
import Testing

/// The bytes of each file of the folder, by its name, as a second reader sees them.
private func files(_ folder: URL) -> [String: Data] {
    let names = (try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? []
    return Dictionary(
        uniqueKeysWithValues: names.map {
            ($0, (try? Data(contentsOf: folder.appendingPathComponent($0))) ?? Data())
        })
}

/// The clock of the device, in seconds since 1970, which a test moves.
private final class Clock {
    var seconds = Double(trackStart) / 1000
}

/// What the conversion gives for a position that the rules 1 to 3 keep, `milliseconds` after the
/// start of the tests.
private func at(_ milliseconds: Int64) -> Result<TrackPoint, TrackRejection> {
    .success(trackPoint(trackStart + milliseconds))
}

/// The points, the minutes, the gap and the rejected points of the summary that the screen shows.
private func numbers(_ session: RecordingSession) -> [Int?]? {
    session.state.summary.map { [$0.points, $0.minutes, $0.gap, $0.rejected] }
}

/// What the screen reads of a session: a copy that leaves the actor of the session.
private func copy<Value: Sendable>(_ value: Value) -> Value { value }

/// A session at rest that has recorded nothing, as the screen reads it.
private func rest(_ access: LocationAccess) -> RecordingState {
    RecordingState(access: access, recording: false, failed: false, summary: nil)
}

@Suite("The recordings of a launch of the app")
final class RecordingSessionTests {
    /// An empty folder for each test, in the temporary folder of the system, removed at the end.
    private let folder = FileManager.default.temporaryDirectory
        .appendingPathComponent("schuss-session-\(UUID().uuidString)")

    init() throws {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: false)
    }

    deinit { try? FileManager.default.removeItem(at: folder) }

    /// The session of an app that was just launched, on the folder of the test or on `directory`.
    private func launched(
        _ access: LocationAccess = .exact, _ clock: Clock = Clock(), in directory: URL? = nil
    ) -> RecordingSession {
        RecordingSession(directory: directory ?? folder, access: access, clock: { clock.seconds })
    }

    // The second position of the batch is not after the third: a batch goes in its order.
    @Test("records the positions of the system from the press on start to the press on stop")
    func records() {
        let session = launched()
        #expect(copy(session.state) == rest(.exact))
        #expect(session.press() == .start)
        #expect(session.state.recording)
        #expect(numbers(session) == [0, 0, 0, 0])
        #expect(files(folder).isEmpty)
        #expect(session.take([at(0), .failure(.invalidTime), at(60_000), at(30_000)]) == nil)
        #expect(numbers(session) == [2, 1, 60, 2])
        #expect(Array(files(folder).keys) == ["20261224T093000Z-0001.track"])
        let kept = [trackPoint(trackStart), trackPoint(trackStart + 60_000)]
        #expect(TrackRecorder.lastRecording(in: folder) == kept)
        #expect(session.press() == .stop)
        #expect(!session.state.recording)
        #expect(!session.state.failed)
        #expect(numbers(session) == [2, 1, 60, 2])
    }

    // The folder is missing: it reads as an empty one. The first session is never stopped, as
    // the one of an app that is killed.
    @Test("shows no summary before the first recording, and the one of the files after a launch")
    func launches() {
        let tracks = folder.appendingPathComponent("tracks")
        let first = launched(in: tracks)
        #expect(first.state == rest(.exact))
        #expect(first.press() == .start)
        #expect(!FileManager.default.fileExists(atPath: tracks.path))
        #expect(first.take([at(0), at(-1), at(60_000)]) == nil)
        #expect(numbers(first) == [2, 1, 60, 1])
        let second = launched(.undetermined, in: tracks)
        #expect(!second.state.recording)
        #expect(!second.state.failed)
        #expect(numbers(second) == [2, 1, 60, nil])
    }

    // The three recordings start in the same second: each has files of its own.
    @Test("keeps the summary of the recording that just ended, even without a point")
    func justEnded() {
        let session = launched()
        let first = "20261224T093000Z-0001.track"
        #expect(session.press() == .start)
        #expect(session.take([at(0), at(1000)]) == nil)
        #expect(session.press() == .stop)
        let before = files(folder)
        #expect(Array(before.keys) == [first])
        #expect(session.press() == .start)
        #expect(numbers(session) == [0, 0, 0, 0])
        #expect(session.take([at(-1)]) == nil)
        #expect(session.press() == .stop)
        #expect(numbers(session) == [0, 0, 0, 1])
        #expect(files(folder) == before)
        #expect(session.press() == .start)
        #expect(session.take([at(500)]) == nil)
        #expect(numbers(session) == [1, 0, 0, 0])
        let after = files(folder)
        #expect(after.keys.sorted() == [first, "20261224T093001Z-0001.track"])
        #expect(after[first] == before[first])
    }

    @Test("takes no position before a start nor after a stop: nothing changes")
    func atRest() {
        let session = launched()
        let batch = [at(2000), .failure(.invalidTime), at(3000)]
        #expect(session.take(batch) == nil)
        #expect(session.state == rest(.exact))
        #expect(files(folder).isEmpty)
        #expect(session.press() == .start)
        #expect(session.take([at(0)]) == nil)
        #expect(session.press() == .stop)
        let state = session.state
        let before = files(folder)
        #expect(numbers(session) == [1, 0, 0, 0])
        #expect(before.count == 1)
        #expect(session.take(batch) == nil)
        #expect(session.state == state)
        #expect(files(folder) == before)
    }

    // The system answers 10 s after the press: the recording starts then, and a position
    // measured a millisecond before is too old. A press before the answer asks nothing more.
    @Test("asks the system at the first press, and starts as soon as the exact position is given")
    func asks() {
        let clock = Clock()
        let session = launched(.undetermined, clock)
        #expect(session.press() == .ask)
        #expect(session.change(access: .undetermined) == nil)
        #expect(session.press() == nil)
        #expect(session.state == rest(.undetermined))
        clock.seconds += 10
        #expect(session.change(access: .exact) == .start)
        let started = RecordingState(
            access: .exact, recording: true, failed: false, summary: TrackSummary())
        #expect(session.state == started)
        #expect(session.take([at(9999), at(10_000)]) == nil)
        #expect(numbers(session) == [1, 0, 0, 1])
        #expect(Array(files(folder).keys) == ["20261224T093010Z-0001.track"])
    }

    // At the press, and as the answer of the system to the press. The answer ends the request:
    // the exact position given later starts nothing, and a press does.
    @Test(
        "starts nothing without the exact position: denied, or approximate alone",
        arguments: [LocationAccess.denied, .approximate])
    func refused(access: LocationAccess) {
        let told = launched(access)
        #expect(told.press() == nil)
        #expect(told.state == rest(access))
        let asked = launched(.undetermined)
        #expect(asked.press() == .ask)
        #expect(asked.change(access: access) == nil)
        #expect(asked.state == rest(access))
        #expect(asked.change(access: .exact) == nil)
        #expect(asked.state == rest(.exact))
        #expect(asked.press() == .start)
        #expect(asked.state.recording)
        #expect(files(folder).isEmpty)
    }

    // The system says again what it said: the same recording goes on, where a position at the
    // time of its last kept point is not after it.
    @Test(
        "stops when the exact position is taken away, and does not start again by itself",
        arguments: [LocationAccess.denied, .approximate, .undetermined])
    func removed(access: LocationAccess) {
        let session = launched()
        #expect(session.press() == .start)
        #expect(session.take([at(0), at(1000)]) == nil)
        #expect(session.change(access: .exact) == nil)
        #expect(session.take([at(1000)]) == nil)
        #expect(session.state.recording)
        #expect(numbers(session) == [2, 0, 1, 1])
        #expect(session.change(access: access) == .stop)
        let state = session.state
        let before = files(folder)
        #expect(state.access == access)
        #expect(!state.recording)
        #expect(session.take([at(2000)]) == nil)
        #expect(session.state == state)
        #expect(numbers(session) == [2, 0, 1, 1])
        #expect(files(folder) == before)
        #expect(session.change(access: .exact) == nil)
        #expect(!session.state.recording)
    }

    // No folder comes under a file: the first write fails. The position before it is rejected
    // and counts; the one that fails and the ones after it count nowhere.
    @Test("stops at a write that fails, and says so until the next start")
    func writeFails() throws {
        let file = folder.appendingPathComponent("file")
        try Data().write(to: file)
        let session = launched(in: file.appendingPathComponent("tracks"))
        #expect(session.press() == .start)
        #expect(session.take([at(-1), at(0), at(1000)]) == .stop)
        #expect(session.state.failed)
        #expect(!session.state.recording)
        #expect(session.take([at(2000)]) == nil)
        #expect(session.state.failed)
        #expect(numbers(session) == [0, 0, 0, 1])
        #expect(session.press() == .start)
        #expect(!session.state.failed)
        #expect(session.state.recording)
        #expect(numbers(session) == [0, 0, 0, 0])
        #expect(files(folder) == ["file": Data()])
    }

    // -2^-11 s is half a millisecond before 1970, the millisecond -1 once cut below; the last
    // one is the first millisecond of the year 10000.
    @Test(
        "starts nothing with a clock out of the bounds of the time, and never crashes",
        arguments: [Double.nan, .infinity, -.infinity, -0x1p-11, 253_402_300_800])
    func noStart(seconds: Double) {
        let clock = Clock()
        clock.seconds = seconds
        let session = launched(.exact, clock)
        #expect(session.press() == nil)
        #expect(session.state == rest(.exact))
        let asked = launched(.undetermined, clock)
        #expect(asked.press() == .ask)
        #expect(asked.change(access: .exact) == nil)
        #expect(asked.state == rest(.exact))
        clock.seconds = Double(trackStart) / 1000
        #expect(asked.change(access: .exact) == nil)
        #expect(session.press() == .start)
        #expect(session.state.recording)
        #expect(files(folder).isEmpty)
    }

    // 2^-10 s is 0.9765625 ms, exact once multiplied: rounded to the nearest, the
    // start would be a millisecond late. A position a millisecond before the start is rejected,
    // one at the start is kept.
    @Test(
        "starts at the millisecond of the clock, cut below, on the bounds of the time",
        arguments: [
            (0, "19700101T000000Z", 0),
            (253_402_300_799.5, "99991231T235959Z", 253_402_300_799_500),
            (1_798_104_600 + 0x1p-10, "20261224T093000Z", 1_798_104_600_000),
        ] as [(Double, String, Int64)])
    func start(seconds: Double, stamp: String, start: Int64) {
        let clock = Clock()
        clock.seconds = seconds
        let session = launched(.exact, clock)
        #expect(session.press() == .start)
        #expect(session.take([.success(trackPoint(start - 1))]) == nil)
        #expect(session.take([.success(trackPoint(start))]) == nil)
        #expect(numbers(session) == [1, 0, 0, 1])
        #expect(Array(files(folder).keys) == ["\(stamp)-0001.track"])
    }
}
