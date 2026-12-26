import Foundation

/// A recording (docs/specs/enregistrement.md, "L'enregistrement" and "Les fichiers"): it filters
/// each point, writes the kept ones in its files, 600 per file at most, and keeps its summary up
/// to date.
public final class TrackRecorder {
    /// The summary of the recording, up to date after each point.
    public private(set) var summary = TrackSummary()
    /// True once a write failed: the recording is over, and takes no other point.
    public private(set) var failed = false

    private let directory: URL
    private let stamp: String
    private var filter: TrackFilter
    /// The file in progress, from the first kept point until the recording is over.
    private var file: FileHandle?
    private var stopped = false
    /// How the recorder opens a file that it just created.
    private let open: (URL) throws -> FileHandle

    /// Starts a recording at `start`, in milliseconds since 1970, whose files go to `directory`.
    /// It writes nothing before its first kept point, whose file comes with the folder when it is
    /// missing. Nil when `start` is out of the bounds of the time or no name is left for its
    /// files. The start never moves, even when the name of the files moves a second on.
    public convenience init?(directory: URL, start: Int64) {
        self.init(directory: directory, start: start, open: TrackRecorder.opened)
    }

    /// The recorder of the tests: `open` opens each new file, and its file can fail at a write.
    init?(directory: URL, start: Int64, open: @escaping (URL) throws -> FileHandle) {
        let names = TrackRecorder.names(in: directory)
        guard let stamp = TrackFiles.stamp(start: start, names: names) else { return nil }
        self.directory = directory
        self.stamp = stamp
        self.open = open
        filter = TrackFilter(start: start)
    }

    /// Opens for writing a file that the recorder just created: the opening of the app.
    static func opened(_ url: URL) throws -> FileHandle {
        try FileHandle(forWritingTo: url)
    }

    /// Takes what the conversion gave for a position of the system. A kept point is written as a
    /// line of the file in progress, and flushed before the next one. A rejected point only
    /// counts in the rejected points. When the write fails, the folder cannot be made or the
    /// file to open is there already, the recording stops and the point counts nowhere. A file
    /// whose first write fails does not stay. A recording that is over takes no point: nothing
    /// changes, the rejected points included.
    public func add(_ converted: Result<TrackPoint, TrackRejection>) {
        guard !stopped, !failed else { return }
        guard case .success(let point) = converted, filter.take(point) == nil else {
            summary.reject()
            return
        }
        let line = Data((TrackFiles.line(of: point) + "\n").utf8)
        do {
            // The first point of each 600 opens a file, and lets go of the one before, closed.
            // No buffer: the line is with the system when the call returns.
            if summary.points % 600 == 0 {
                file = try created(number: summary.points / 600 + 1, first: line)
            } else {
                try file?.write(contentsOf: line)
            }
            summary.keep(point)
        } catch {
            failed = true
            file = nil
        }
    }

    /// Ends the recording, when the user stops it.
    public func stop() {
        stopped = true
        file = nil
    }

    /// The points of the last recording of the folder, read again from its files in the order of
    /// their numbers. None when the folder is missing or has no file of a recording.
    public static func lastRecording(in directory: URL) -> [TrackPoint] {
        TrackFiles.last(among: names(in: directory)).flatMap { name in
            let file = directory.appendingPathComponent(name)
            return TrackFiles.points(in: (try? Data(contentsOf: file)) ?? Data())
        }
    }

    /// The summary read again of the last recording of the folder: 0 everywhere when none of
    /// its lines reads. Nil without a last recording, when the folder is missing or has no file
    /// of a recording: the screen then shows no summary.
    public static func lastSummary(in directory: URL) -> TrackSummary? {
        guard !TrackFiles.last(among: names(in: directory)).isEmpty else { return nil }
        return TrackSummary(rereading: lastRecording(in: directory))
    }

    /// The names of the files of the folder; none when it is missing.
    private static func names(in directory: URL) -> [String] {
        (try? FileManager.default.contentsOfDirectory(atPath: directory.path)) ?? []
    }

    /// The file `number` of the recording, new and open for writing, with the folder when it is
    /// missing and `line` as its first line. It throws when the file is there already: nothing
    /// is written over it, and it stays. When the new file does not open or its first write
    /// fails, it is removed, whatever bytes it has: left there without a point, it would hide
    /// the last recording and hold its second. The write failed, whether the file is removed or
    /// not. No other file is ever removed.
    private func created(number: Int, first line: Data) throws -> FileHandle {
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let url = directory.appendingPathComponent(TrackFiles.name(stamp: stamp, number: number))
        try Data().write(to: url, options: .withoutOverwriting)
        do {
            let file = try open(url)
            try file.write(contentsOf: line)
            return file
        } catch {
            try? FileManager.default.removeItem(at: url)
            throw error
        }
    }
}
