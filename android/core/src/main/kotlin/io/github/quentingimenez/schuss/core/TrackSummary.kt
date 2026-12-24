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

/**
 * The summary read back, from the [points] of the files of a recording in their order. A gap or a
 * duration below zero, which only a damaged file gives, counts for 0.
 */
fun summaryOf(points: List<TrackPoint>): TrackSummary = TrackSummary(-1, -1, -1, -1) // Skeleton.
