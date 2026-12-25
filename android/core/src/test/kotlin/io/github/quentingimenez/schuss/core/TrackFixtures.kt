package io.github.quentingimenez.schuss.core

import io.kotest.property.Arb
import io.kotest.property.arbitrary.bind
import io.kotest.property.arbitrary.element
import io.kotest.property.arbitrary.list
import io.kotest.property.arbitrary.long
import io.kotest.property.arbitrary.map
import io.kotest.property.arbitrary.orNull
import org.junit.jupiter.api.Assertions.assertEquals

/** The start of the recordings of the tests: 2026-12-24T09:30:00Z. */
const val START = 1_798_104_600_000L

/** A point every rule keeps as the first of a recording started at [START]. */
fun point(
    time: Long = START,
    latitude: Double = 45.0,
    longitude: Double = 6.0,
    accuracy: Double? = 5.0,
    altitude: Double? = 1850.0,
) = TrackPoint(time, latitude, longitude, altitude, accuracy)

/** The same integers and the same doubles, bit for bit, and an absent value stays absent. */
fun assertSamePoint(
    expected: TrackPoint,
    actual: TrackPoint,
    what: String = "point",
) {
    assertEquals(expected.time, actual.time, "time of the $what")
    assertEquals(expected.latitude, actual.latitude, "latitude of the $what")
    assertEquals(expected.longitude, actual.longitude, "longitude of the $what")
    assertEquals(expected.altitude, actual.altitude, "altitude of the $what")
    assertEquals(expected.accuracy, actual.accuracy, "accuracy of the $what")
}

private val wrong = listOf(Double.NaN, Double.POSITIVE_INFINITY, -Double.MAX_VALUE)
private val precise = listOf(0.0, -0.0, 4.9, 12.5, 50.0)

/**
 * The points a system may give after [START]: mostly a walk near (45, 6) where the clock moves by
 * a step, backwards too, with here and there any time, a position out of its bounds, and an
 * accuracy that is absent, too large or not a number.
 */
val anyTrack: Arb<List<TrackPoint>> =
    Arb
        .list(
            Arb.bind(
                Arb.element(listOf(-1_000L, 0L, 1L, 999L, 1_000L, 2_000L, 10_001L, 60_000L)),
                Arb.long().orNull(0.9),
                Arb.element(List(12) { 45.0 + it * 0.0001 } + listOf(90.0, 90.5) + wrong),
                Arb.element(List(12) { 6.0 + it * 0.0001 } + listOf(-180.0, 180.5) + wrong),
                Arb.element(listOf(null, 1850.0, -0.0, -420.5, 8848.86)),
                Arb.element(precise + precise + listOf(50.5, -1.0, null) + wrong),
            ) { step, anyTime, latitude, longitude, altitude, accuracy ->
                TrackPoint(anyTime ?: step, latitude, longitude, altitude, accuracy)
            },
            0..40,
        ).map { steps ->
            // A time of the walk is the one before plus its step; any other time stands alone.
            var clock = START
            steps.map {
                val walks = it.time in -1_000L..60_000L
                if (walks) clock += it.time
                val time = if (walks) clock else it.time
                TrackPoint(time, it.latitude, it.longitude, it.altitude, it.accuracy)
            }
        }
