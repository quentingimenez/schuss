import SchussKit
import Testing

/// The summary kept up to date over kept points at these times, a millisecond count from the
/// start of the tests.
private func live(_ times: [Int64]) -> TrackSummary {
    var summary = TrackSummary()
    for time in times { summary.keep(trackPoint(trackStart + time)) }
    return summary
}

/// The summary read again from points at these times, in the order of the files.
private func reread(_ times: [Int64]) -> TrackSummary {
    TrackSummary(rereading: times.map { trackPoint(trackStart + $0) })
}

/// The first three values of a summary: the points, the minutes and the gap.
private func three(_ summary: TrackSummary) -> [Int] {
    [summary.points, summary.minutes, summary.gap]
}

@Suite("The summary of a recording")
struct TrackSummaryTests {
    // The duration is rounded down to the minute, and the gap up to the second.
    @Test(
        "counts the points, the minutes from the first to the last and the longest gap",
        arguments: [
            ([], [0, 0, 0]), ([0], [1, 0, 0]), ([7000], [1, 0, 0]), ([0, 1], [2, 0, 1]),
            ([0, 1000], [2, 0, 1]), ([0, 1001], [2, 0, 2]), ([0, 10_000], [2, 0, 10]),
            ([0, 10_001], [2, 0, 11]), ([0, 59_999], [2, 0, 60]), ([0, 60_000], [2, 1, 60]),
            ([0, 30_000, 60_000], [3, 1, 30]), ([0, 30_000, 59_999], [3, 0, 30]),
            ([0, 1000, 11_001, 12_000], [4, 0, 11]), ([0, 10_001, 11_000, 12_000], [4, 0, 11]),
            ([0, 1000, 2000, 12_001], [4, 0, 11]), ([5000, 1_805_000], [2, 30, 1800]),
        ] as [([Int64], [Int])])
    func values(times: [Int64], expected: [Int]) {
        #expect(three(live(times)) == expected)
        #expect(three(reread(times)) == expected)
    }

    @Test("counts the rejected points of a recording, which change nothing else")
    func rejected() {
        var summary = TrackSummary()
        #expect(summary.rejected == 0)
        summary.reject()
        #expect(three(summary) == [0, 0, 0])
        summary.keep(trackPoint(trackStart))
        summary.reject()
        summary.keep(trackPoint(trackStart + 60_000))
        summary.reject()
        #expect(summary.rejected == 3)
        #expect(three(summary) == [2, 1, 60])
    }

    // The files do not hold the rejected points: the screen does not show their line.
    @Test("has no count of rejected points when it is read again")
    func rereadHasNoRejected() {
        #expect(reread([]).rejected == nil)
        #expect(reread([0, 60_000]).rejected == nil)
        #expect(three(reread([0, 60_000])) == [2, 1, 60])
    }

    // Only a damaged file has points that go back in time. The summary follows the order of
    // the lines: the duration from the first to the last, the gap between two that follow.
    @Test(
        "counts a negative gap or duration for 0 when it is read again",
        arguments: [
            ([60_000, 0], [2, 0, 0]), ([0, 120_000, 60_000], [3, 1, 120]),
            ([60_000, 100_000, 0], [3, 0, 40]), ([120_000, 0, 60_000], [3, 0, 60]),
            ([60_000, 0, 180_000], [3, 2, 180]),
        ] as [([Int64], [Int])])
    func backInTime(times: [Int64], expected: [Int]) {
        #expect(three(reread(times)) == expected)
    }

    @Test("counts a gap and a duration as long as the bounds of the time allow")
    func longest() {
        let ends = [trackPoint(0), trackPoint(253_402_300_799_999)]
        let summary = TrackSummary(rereading: ends)
        #expect(three(summary) == [2, 4_223_371_679, 253_402_300_800])
    }

    // The filter keeps no such point. Its time counts as the nearest bound of the rule 1: a gap
    // or a duration never overflows.
    @Test("counts a time out of the bounds as the nearest bound, and does not crash")
    func outOfBounds() {
        let rows: [(times: [Int64], expected: [Int])] = [
            ([.min, .max], [2, 4_223_371_679, 253_402_300_800]),
            ([-1, 253_402_300_800_000], [2, 4_223_371_679, 253_402_300_800]),
            ([.max, .min, .max], [3, 0, 253_402_300_800]),
        ]
        for row in rows {
            var summary = TrackSummary()
            for time in row.times { summary.keep(trackPoint(time)) }
            #expect(three(summary) == row.expected, "\(row)")
        }
    }

    /// Over random gaps between kept points: the count, the whole minutes of their sum, and the
    /// longest one, whose seconds rounded up are written here. The summary kept up to date and
    /// the summary read again both have them.
    @Test("counts any gaps between kept points as the spec does", arguments: Array(UInt64(0)..<8))
    func anyGaps(seed: UInt64) {
        var random = TrackRandom(state: seed)
        let gaps: [(milliseconds: Int64, seconds: Int)] = [
            (1, 1), (999, 1), (1000, 1), (1001, 2), (9999, 10), (10_000, 10), (10_001, 11),
            (59_999, 60), (60_000, 60), (60_001, 61),
        ]
        for _ in 0..<50 {
            var times = [Int64(random.below(120_001))]
            var (duration, longest) = (Int64(0), 0)
            for _ in 0..<random.below(12) {
                let gap = random.pick(gaps)
                duration += gap.milliseconds
                longest = max(longest, gap.seconds)
                times.append(times[0] + duration)
            }
            let expected = [times.count, Int(duration / 60_000), longest]
            #expect(three(live(times)) == expected, "\(times)")
            #expect(three(reread(times)) == expected, "\(times)")
        }
    }
}
