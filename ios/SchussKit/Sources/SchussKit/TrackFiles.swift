import Foundation

/// The names and the lines of the files of the recordings (docs/specs/enregistrement.md, "Les
/// fichiers"): `<start>-<number>.track`, as `20261224T093000Z-0001.track`, one line per point.
/// A name of the folder that has not this form is ignored: one that the app could not have
/// written.
public enum TrackFiles {
    /// The `<start>` of the names of a recording that starts at `start`, in milliseconds since
    /// 1970: cut to the second, in UTC, as `20261224T093000Z`, whatever the time zone, the
    /// language and the calendar of the device. It moves a second on while a file among `names`,
    /// the names of the files of the folder, has it, whatever its number. Nil when `start` is out
    /// of the bounds of the time, or when none is left up to `99991231T235959Z`: the recording
    /// does not start.
    public static func stamp(start: Int64, names: [String]) -> String? {
        guard TrackPoint.times.contains(start) else { return nil }
        let taken = Set(names.compactMap { parsed($0)?.seconds })
        var seconds = start / 1000
        while taken.contains(seconds) { seconds += 1 }
        guard seconds <= lastSecond else { return nil }
        return stamp(seconds: seconds)
    }

    /// The name of the file `number` of the recording `stamp`: the number starts at 1, on four
    /// digits at least.
    public static func name(stamp: String, number: Int) -> String {
        "\(stamp)-\(digits(Int64(number), 4)).track"
    }

    /// Among the names of the files of the folder, the files of the last recording, the one of
    /// the greatest `<start>`, in the order of their numbers, compared as numbers.
    public static func last(among names: [String]) -> [String] {
        let files = names.compactMap { name in parsed(name).map { (name: name, file: $0) } }
        guard let last = files.map(\.file.seconds).max() else { return [] }
        return files.filter { $0.file.seconds == last }
            .sorted { $0.file.number < $1.file.number }.map(\.name)
    }

    /// The last second of the year 9999, since 1970.
    private static let lastSecond = TrackPoint.times.upperBound / 1000

    /// `value` in decimal digits of ASCII, on `count` digits at least.
    private static func digits(_ value: Int64, _ count: Int) -> String {
        let digits = String(value)
        return String(repeating: "0", count: max(0, count - digits.count)) + digits
    }

    /// The `<start>` of `seconds` since 1970, by integers only: the days in eras of 400
    /// Gregorian years, each year counted from March, so that its leap day ends it.
    private static func stamp(seconds: Int64) -> String {
        let days = seconds / 86_400 + 719_468
        let day = days % 146_097
        let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365
        let dayOfYear = day - (365 * year + year / 4 - year / 100)
        let month = (5 * dayOfYear + 2) / 153
        let date =
            digits(days / 146_097 * 400 + year + (month + 2) / 12, 4)
            + digits((month + 2) % 12 + 1, 2) + digits(dayOfYear - (153 * month + 2) / 5 + 1, 2)
        let time =
            digits(seconds % 86_400 / 3600, 2) + digits(seconds % 3600 / 60, 2)
            + digits(seconds % 60, 2)
        return "\(date)T\(time)Z"
    }

    /// The start, in seconds since 1970, and the number of a name that has the form: its
    /// `<start>` is an instant of UTC in the bounds of the time, its `<number>` is 1 at least,
    /// on four digits at least and nine at most, without a zero too many. Whatever it reads in
    /// the name, it keeps it only when the app writes that very name for it.
    private static func parsed(_ name: String) -> (seconds: Int64, number: Int)? {
        let fields = [(0, 4), (4, 2), (6, 2), (9, 2), (11, 2), (13, 2)].map {
            Int64(name.dropFirst($0.0).prefix($0.1)) ?? -1
        }
        // The inverse of `stamp(seconds:)`: the days before the year, then before the month.
        let month = (fields[1] + 9) % 12
        let year = fields[0] - month / 10
        let era = year % 400
        let days =
            year / 400 * 146_097 + era * 365 + era / 4 - era / 100 + (153 * month + 2) / 5
            + fields[2] - 719_469
        let seconds = ((days * 24 + fields[3]) * 60 + fields[4]) * 60 + fields[5]
        guard let number = Int(name.dropFirst(17).dropLast(6)),
            (1...999_999_999).contains(number), (0...lastSecond).contains(seconds),
            self.name(stamp: stamp(seconds: seconds), number: number).utf8.elementsEqual(name.utf8)
        else { return nil }
        return (seconds, number)
    }

    /// The line of a point in a file, without its line feed: its time, its latitude, its
    /// longitude, its altitude and its accuracy, a space between them, and `-` for a missing
    /// one. A double is written with the fewest digits that read back as the same double.
    public static func line(of point: TrackPoint) -> String {
        let altitude = point.altitude.map { "\($0)" } ?? "-"
        let accuracy = point.accuracy.map { "\($0)" } ?? "-"
        return "\(point.time) \(point.latitude) \(point.longitude) \(altitude) \(accuracy)"
    }

    /// The points of the bytes of a file, in its order. A line counts when it ends with a line
    /// feed, without a carriage return before it, and gives a point that the rules 1 to 3 keep;
    /// any other is ignored. The rules 4 to 6 are not judged again.
    public static func points(in data: Data) -> [TrackPoint] {
        // What follows the last line feed is a line that was cut, or nothing.
        let lines = data.split(separator: 0x0A, omittingEmptySubsequences: false).dropLast()
        return lines.compactMap { bytes -> TrackPoint? in
            // Field by field, never by its index: a line that is cut short has fewer of them.
            var fields = String(decoding: bytes, as: UTF8.self)
                .split(separator: " ", omittingEmptySubsequences: false).makeIterator()
            guard let time = fields.next().flatMap({ Int64($0) }),
                let latitude = fields.next().flatMap({ Double($0) }),
                let longitude = fields.next().flatMap({ Double($0) })
            else { return nil }
            let point = TrackPoint(
                time: time, latitude: latitude, longitude: longitude,
                altitude: fields.next().flatMap { Double($0) },
                accuracy: fields.next().flatMap { Double($0) })
            // A line reads only as the app writes it: the very bytes of the line of its point.
            guard TrackFilter.rejection(alone: point) == nil,
                line(of: point).utf8.elementsEqual(bytes)
            else { return nil }
            return point
        }
    }
}
