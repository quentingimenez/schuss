package io.github.quentingimenez.schuss.core

/**
 * The summary of a recording (docs/specs/enregistrement.md, « Le résumé »): the number of kept
 * [points], the duration from the first to the last in whole minutes, rounded down, the longest
 * gap between two kept points that follow each other in whole seconds, rounded up, and the number
 * of [rejected] points. [rejected] is null in a summary read back: the files do not hold it.
 */
class TrackSummary(
    val points: Int,
    val durationMinutes: Long,
    val gapSeconds: Long,
    val rejected: Int?,
)

/** The times of the points of a recording, one after the other, for its summary. */
internal class SummaryTally {
    var points = 0
        private set
    private var first = 0L
    private var last = 0L
    private var gap = 0L

    /** Counts a point at [time], in milliseconds. */
    fun add(time: Long) {
        if (points == 0) first = time else gap = Math.max(gap, time - last)
        last = time
        points++
    }

    /** The summary so far, with its [rejected] points. A gap or a duration below zero is 0. */
    fun summary(rejected: Int?) =
        TrackSummary(points, Math.max(0, last - first) / 60_000, (gap + 999) / 1_000, rejected)
}

/**
 * The summary read back, from the [points] of the files of a recording in their order. A gap or a
 * duration below zero, which only a damaged file gives, counts for 0.
 */
fun summaryOf(points: List<TrackPoint>): TrackSummary {
    val tally = SummaryTally()
    for (point in points) tally.add(point.time)
    return tally.summary(null)
}
