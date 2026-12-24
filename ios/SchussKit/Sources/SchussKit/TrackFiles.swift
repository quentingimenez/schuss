import Foundation

/// The names and the lines of the files of the recordings (docs/specs/enregistrement.md, "Les
/// fichiers"): `<start>-<number>.track`, as `20261224T093000Z-0001.track`, one line per point.
/// A name of the folder that has not this form is ignored.
public enum TrackFiles {
    /// The `<start>` of the names of a recording that starts at `start`, in milliseconds since
    /// 1970: cut to the second, in UTC, as `20261224T093000Z`, whatever the time zone, the
    /// language and the calendar of the device. It moves a second on while a file among `names`,
    /// the names of the files of the folder, has it, whatever its number. Nil when `start` is out
    /// of the bounds of the time, or when none is left up to `99991231T235959Z`: the recording
    /// does not start.
    public static func stamp(start: Int64, names: [String]) -> String? {
        // Skeleton: the tests of TrackFilesTests are red until this file is written.
        nil
    }

    /// The name of the file `number` of the recording `stamp`: the number starts at 1, on four
    /// digits at least.
    public static func name(stamp: String, number: Int) -> String {
        ""
    }

    /// Among the names of the files of the folder, the files of the last recording, the one of
    /// the greatest `<start>`, in the order of their numbers, compared as numbers.
    public static func last(among names: [String]) -> [String] {
        []
    }

    /// The line of a point in a file, without its line feed.
    public static func line(of point: TrackPoint) -> String {
        ""
    }

    /// The points of the bytes of a file, in its order. A line counts when it ends with a line
    /// feed, without a carriage return before it, and gives a point that the rules 1 to 3 keep;
    /// any other is ignored. The rules 4 to 6 are not judged again.
    public static func points(in data: Data) -> [TrackPoint] {
        []
    }
}
