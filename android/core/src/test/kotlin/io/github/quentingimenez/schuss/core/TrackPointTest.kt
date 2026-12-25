package io.github.quentingimenez.schuss.core

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

/** « Du système au point », the column of Android (docs/specs/enregistrement.md). */
class TrackPointTest {
    @Test
    fun aFixWithEveryValueGivesAPointWithThemAll() {
        val actual = pointFromLocation(START, 45.2, 6.7, true, 1850.5, true, 12.5f)
        assertSamePoint(TrackPoint(START, 45.2, 6.7, 1850.5, 12.5), actual)
    }

    @Test
    fun theAltitudeReadFromThePointIsTheOneOfTheFix() {
        // Against a literal: assertSamePoint reads both of its sides from a point, so it would
        // pass with a point that gives back no altitude, or another one.
        assertEquals(1850.5, pointFromLocation(0, 45.2, 6.7, true, 1850.5, true, 12.5f).altitude)
    }

    @Test
    fun aValueTheFixDoesNotHaveIsAbsentWhateverItsGetterGives() {
        val noAltitude = pointFromLocation(START, 45.2, 6.7, false, 1850.5, true, 12.5f)
        assertSamePoint(TrackPoint(START, 45.2, 6.7, null, 12.5), noAltitude, "no altitude")
        val noAccuracy = pointFromLocation(START, 45.2, 6.7, true, 1850.5, false, 12.5f)
        assertSamePoint(TrackPoint(START, 45.2, 6.7, 1850.5, null), noAccuracy, "no accuracy")
    }

    @Test
    fun anAltitudeOrAnAccuracyThatIsNotFiniteIsAbsent() {
        for (wrong in listOf(Double.NaN, Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY)) {
            val altitude = pointFromLocation(START, 45.2, 6.7, true, wrong, true, 12.5f)
            assertSamePoint(TrackPoint(START, 45.2, 6.7, null, 12.5), altitude, "at $wrong m")
            val accuracy = pointFromLocation(START, 45.2, 6.7, true, 1850.5, true, wrong.toFloat())
            assertSamePoint(TrackPoint(START, 45.2, 6.7, 1850.5, null), accuracy, "to $wrong m")
        }
    }

    @Test
    fun aFiniteValueStaysAsItIsEvenOneTheFilterRejects() {
        // The accuracy widens from a float to a double without rounding: the float nearest to
        // 0.1 is not the double nearest to 0.1.
        val widened = pointFromLocation(-1, 91.0, -180.5, true, -420.5, true, 0.1f)
        assertSamePoint(TrackPoint(-1, 91.0, -180.5, -420.5, 0.10000000149011612), widened)
        val negative = pointFromLocation(START, 45.2, 6.7, true, -Double.MAX_VALUE, true, -1.0f)
        assertSamePoint(TrackPoint(START, 45.2, 6.7, -Double.MAX_VALUE, -1.0), negative)
        val largest = pointFromLocation(0, 45.2, 6.7, true, Double.MAX_VALUE, true, Float.MAX_VALUE)
        assertSamePoint(TrackPoint(0, 45.2, 6.7, Double.MAX_VALUE, 3.4028234663852886E38), largest)
    }
}
