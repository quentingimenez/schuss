package io.github.quentingimenez.schuss.core

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

/** The [times] of the kept points of a recording, in ms after [START], and its summary. */
class SummaryRow(
    val times: List<Long>,
    val points: Int,
    val minutes: Long,
    val seconds: Long,
)

/** « Le résumé » (docs/specs/enregistrement.md): each frontier, on times that go forward. */
val summaryFrontiers =
    listOf(
        SummaryRow(listOf(), 0, 0, 0),
        SummaryRow(listOf(0L), 1, 0, 0),
        SummaryRow(listOf(0L, 1L), 2, 0, 1),
        SummaryRow(listOf(0L, 10_000L), 2, 0, 10),
        SummaryRow(listOf(0L, 10_001L), 2, 0, 11),
        SummaryRow(listOf(0L, 59_999L), 2, 0, 60),
        SummaryRow(listOf(0L, 60_000L), 2, 1, 60),
        // The longest gap is neither the first nor the last; the duration goes from end to end.
        SummaryRow(listOf(0L, 1_000L, 90_500L, 119_999L), 4, 1, 90),
    )

fun assertSummary(
    expected: SummaryRow,
    rejected: Int?,
    actual: TrackSummary,
) {
    val of = "of the times ${expected.times}"
    assertEquals(expected.points, actual.points, "points $of")
    assertEquals(expected.minutes, actual.durationMinutes, "minutes $of")
    assertEquals(expected.seconds, actual.gapSeconds, "seconds $of")
    assertEquals(rejected, actual.rejected, "rejected points $of")
}

class TrackSummaryTest {
    private fun read(row: SummaryRow) = summaryOf(row.times.map { point(time = START + it) })

    @Test
    fun theSummaryReadBackHasEachFrontierOfTheSpecAndNoRejectedPoints() {
        for (row in summaryFrontiers) {
            assertSummary(row, null, read(row))
        }
    }

    @Test
    fun aSummaryKeptUpToDateHoldsItsRejectedPoints() {
        assertSummary(SummaryRow(listOf(), 0, 0, 0), 2, SummaryTally().summary(2))
    }

    @Test
    fun aGapOrADurationBelowZeroCountsForZeroInASummaryReadBack() {
        // Times that go back: only a damaged file has them.
        val damaged =
            listOf(
                SummaryRow(listOf(100_000L, 40_000L), 2, 0, 0),
                SummaryRow(listOf(0L, 120_000L, 60_000L), 3, 1, 120),
                SummaryRow(listOf(60_000L, 100_000L, 0L), 3, 0, 40),
            )
        for (row in damaged) {
            assertSummary(row, null, read(row))
        }
    }
}
