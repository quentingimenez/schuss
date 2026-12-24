import Foundation

/// A recording (docs/specs/enregistrement.md, "L'enregistrement" and "Les fichiers"): it filters
/// each point, writes the kept ones in its files, 600 per file at most, and keeps its summary up
/// to date.
public final class TrackRecorder {
    /// The summary of the recording, up to date after each point.
    public private(set) var summary = TrackSummary()
    /// True once a write failed: the recording is over, and takes no other point.
    public private(set) var failed = false

    /// Starts a recording at `start`, in milliseconds since 1970, whose files go to `directory`.
    /// It writes nothing before its first kept point, whose file comes with the folder when it is
    /// missing. Nil when `start` is out of the bounds of the time or no name is left for its
    /// files. The start never moves, even when the name of the files moves a second on.
    public init?(directory: URL, start: Int64) {
        // Skeleton: the tests of TrackRecorderTests are red until this file is written.
    }

    /// Takes what the conversion gave for a position of the system. A kept point is written as a
    /// line of the file in progress, and flushed before the next one. A rejected point only
    /// counts in the rejected points. When the write fails, or the file to open is there
    /// already, the recording stops and the point counts nowhere. A recording that is over
    /// takes no point: nothing changes, the rejected points included.
    public func add(_ converted: Result<TrackPoint, TrackRejection>) {}

    /// Ends the recording, when the user stops it.
    public func stop() {}

    /// The points of the last recording of the folder, read again from its files in the order of
    /// their numbers. None when the folder is missing or has no file of a recording.
    public static func lastRecording(in directory: URL) -> [TrackPoint] {
        []
    }
}
