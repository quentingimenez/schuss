package io.github.quentingimenez.schuss.core

import io.github.quentingimenez.schuss.core.Rejection.BEFORE_START
import io.github.quentingimenez.schuss.core.Rejection.INACCURATE
import io.github.quentingimenez.schuss.core.Rejection.INVALID_POSITION
import io.github.quentingimenez.schuss.core.Rejection.INVALID_TIME
import io.github.quentingimenez.schuss.core.Rejection.NOT_AFTER
import io.github.quentingimenez.schuss.core.Rejection.TOO_FAST
import io.kotest.property.checkAll
import kotlinx.coroutines.runBlocking
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import kotlin.math.nextDown
import kotlin.math.nextUp

/** « Le filtre » and its acceptance criteria (docs/specs/enregistrement.md). */
class TrackFilterTest {
    private val notFinite = listOf(Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY, Double.NaN)

    /** What the filter of a recording started at [START] says of [point], its first point. */
    private fun first(point: TrackPoint) = TrackFilter(START).offer(point)

    /** What the filter says of [point] once it has kept [kept]. */
    private fun after(
        kept: TrackPoint,
        point: TrackPoint,
    ): Rejection? {
        val filter = TrackFilter(START)
        assertNull(filter.offer(kept), "the point kept first")
        return filter.offer(point)
    }

    @Test
    fun rule1KeepsATimeFrom0ToTheEndOfTheYear9999() {
        // A recording started at 0: rule 4 keeps each of these times.
        assertNull(TrackFilter(0).offer(point(time = 0)), "0")
        assertNull(TrackFilter(0).offer(point(time = 253_402_300_799_999)), "the last ms of 9999")
        assertEquals(INVALID_TIME, TrackFilter(0).offer(point(time = -1)), "-1")
        val year10000 = point(time = 253_402_300_800_000)
        assertEquals(INVALID_TIME, TrackFilter(0).offer(year10000), "the first ms of 10000")
    }

    @Test
    fun rule2KeepsAFinitePositionWithinItsBounds() {
        val beyondLatitudes = listOf(90.0.nextUp(), (-90.0).nextDown()) + notFinite
        val beyondLongitudes = listOf(180.0.nextUp(), (-180.0).nextDown()) + notFinite
        val beyond = beyondLatitudes.map { it to 6.0 } + beyondLongitudes.map { 45.0 to it }
        val kept = listOf(90.0 to 6.0, -90.0 to 6.0, 45.0 to 180.0, 45.0 to -180.0)
        for ((expected, at) in kept.map { null to it } + beyond.map { INVALID_POSITION to it }) {
            val actual = first(point(latitude = at.first, longitude = at.second))
            assertEquals(expected, actual, "$at")
        }
    }

    @Test
    fun rule3KeepsAFiniteAccuracyFrom0To50Metres() {
        for (accuracy in listOf(0.0, -0.0, 50.0)) {
            assertNull(first(point(accuracy = accuracy)), "accuracy $accuracy")
        }
        val rejected = listOf(50.0.nextUp(), -Double.MIN_VALUE, null) + notFinite
        for (accuracy in rejected) {
            assertEquals(INACCURATE, first(point(accuracy = accuracy)), "accuracy $accuracy")
        }
    }

    @Test
    fun rule4KeepsATimeFromTheStart() {
        assertNull(first(point(time = START)), "at the start")
        assertEquals(BEFORE_START, first(point(time = START - 1)), "1 ms before the start")
    }

    @Test
    fun rule5KeepsATimeStrictlyAfterTheLastKeptPoint() {
        val kept = point(time = START + 5_000)
        assertNull(after(kept, point(time = START + 5_001)), "1 ms after")
        assertEquals(NOT_AFTER, after(kept, point(time = START + 5_000)), "at the same time")
        assertEquals(NOT_AFTER, after(kept, point(time = START + 4_999)), "1 ms before")
    }

    @Test
    fun rule6KeepsAPointAtUpTo60MetresPerSecondOnEachLineOfTheSpec() {
        // From the last kept point, to the point, kept from this Δ, too_fast up to this Δ.
        val lines =
            listOf(
                Triple(45.0 to 6.0, 45.001 to 6.0, 1_854L to 1_853L),
                Triple(45.0 to 6.0, 45.0 to 6.001, 1_311L to 1_310L),
                Triple(45.2 to 6.7, 45.21 to 6.72, 32_023L to 32_022L),
            )
        for ((from, to, deltas) in lines) {
            val kept = point(latitude = from.first, longitude = from.second)
            val slow = point(START + deltas.first, to.first, to.second)
            val fast = point(START + deltas.second, to.first, to.second)
            assertNull(after(kept, slow), "$from to $to in ${deltas.first} ms")
            assertEquals(TOO_FAST, after(kept, fast), "$from to $to in ${deltas.second} ms")
        }
        // At the same place the distance is 0: the point is kept from 1 ms.
        assertNull(after(point(), point(time = START + 1)), "the same place in 1 ms")
    }

    @Test
    fun rule6KeepsAPointAtExactly60MetresPerSecond() {
        assertTrue(60.0.isWithinSpeed(1_000), "60 m in 1 s")
        assertEquals(false, 60.0.nextUp().isWithinSpeed(1_000), "the double just over 60 m in 1 s")
    }

    @Test
    fun theFirstRuleAPointBreaksGivesItsRejection() {
        // Each point breaks its rule and every rule after it: 46° is 111 km from the kept point.
        val kept = point(time = START + 10_000)
        val broken =
            listOf(
                INVALID_TIME to TrackPoint(-1, 91.0, 6.0, null, null),
                INVALID_POSITION to TrackPoint(START - 1, 91.0, 6.0, null, null),
                INACCURATE to TrackPoint(START - 1, 46.0, 6.0, null, null),
                BEFORE_START to point(time = START - 1, latitude = 46.0),
                NOT_AFTER to point(time = START + 10_000, latitude = 46.0),
                TOO_FAST to point(time = START + 10_001, latitude = 46.0),
            )
        for ((rejection, candidate) in broken) {
            assertEquals(rejection, after(kept, candidate), "the point that breaks $rejection")
        }
        // The example of the spec: latitude 91 and no accuracy.
        assertEquals(INVALID_POSITION, first(TrackPoint(START, 91.0, 6.0, null, null)))
    }

    @Test
    fun aRejectedPointChangesNothing() {
        val filter = TrackFilter(START)
        // Rejected before any kept point: the next one is still the first, which passes no rule 6.
        val far = point(latitude = 0.0, longitude = 0.0, accuracy = null)
        assertEquals(INACCURATE, filter.offer(far), "the point without accuracy")
        assertNull(filter.offer(point(time = START + 1)), "the first kept point, 1 ms later")
        // A jump, then a point back at the place of the last kept one, at the time of the jump.
        assertEquals(TOO_FAST, filter.offer(point(time = START + 1_000, latitude = 46.0)))
        assertNull(filter.offer(point(time = START + 1_000)), "the point at the time of the jump")
    }

    @Test
    fun eachReferenceDistanceIsFoundToTheMillimetre() {
        val references =
            listOf(
                doubleArrayOf(45.0, 6.0, 45.0, 6.0, 0.0),
                doubleArrayOf(45.0, 6.0, 45.001, 6.0, 111.19508),
                doubleArrayOf(0.0, 0.0, 0.0, 0.001, 111.19508),
                doubleArrayOf(45.0, 6.0, 45.0, 6.001, 78.62680),
                doubleArrayOf(45.2, 6.7, 45.21, 6.72, 1_921.35587),
                doubleArrayOf(0.0, 179.9995, 0.0, -179.9995, 111.19508),
                doubleArrayOf(90.0, 0.0, -90.0, 0.0, 20_015_114.44204),
            )
        for ((fromLatitude, fromLongitude, toLatitude, toLongitude, metres) in references) {
            val actual = distanceMetres(fromLatitude, fromLongitude, toLatitude, toLongitude)
            val to = "($toLatitude, $toLongitude)"
            assertEquals(metres, actual, 0.001, "($fromLatitude, $fromLongitude) to $to")
        }
    }

    @Test
    fun aKeptPointIsAlwaysAfterThePreviousOneAndNoSequenceCrashesTheFilter() {
        runBlocking {
            checkAll(anyTrack) { points ->
                val filter = TrackFilter(START)
                assertNull(filter.offer(point()), "the first point, at the start")
                var last = START
                for (candidate in points) {
                    if (filter.offer(candidate) == null) {
                        assertTrue(candidate.time > last) { "${candidate.time} after $last" }
                        last = candidate.time
                    }
                }
            }
        }
    }
}
