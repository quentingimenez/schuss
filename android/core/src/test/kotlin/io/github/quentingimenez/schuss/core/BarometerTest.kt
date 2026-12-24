package io.github.quentingimenez.schuss.core

import io.github.quentingimenez.schuss.core.BarometerState.ABSENT
import io.github.quentingimenez.schuss.core.BarometerState.MEASURED
import io.github.quentingimenez.schuss.core.BarometerState.WAITING
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Test
import kotlin.math.nextDown
import kotlin.math.nextUp

/** « Le baromètre » (docs/specs/enregistrement.md), on Android. */
class BarometerTest {
    // The double just beyond each bound, and what is not finite.
    private val notValid =
        listOf(
            300.0.nextDown(),
            1100.0.nextUp(),
            Double.NaN,
            Double.POSITIVE_INFINITY,
            Double.NEGATIVE_INFINITY,
        )

    private fun measured(pressure: Double) = Barometer(present = true).apply { measure(pressure) }

    @Test
    fun aBarometerWaitsForAValidMeasureThenShowsIt() {
        val barometer = Barometer(present = true)
        assertEquals(WAITING, barometer.state, "before a measure")
        assertNull(barometer.displayed, "before a measure")
        barometer.measure(1013.25)
        assertEquals(MEASURED, barometer.state, "after a measure")
        assertEquals(1013, barometer.displayed, "after a measure")
        barometer.measure(897.75)
        assertEquals(MEASURED, barometer.state, "after another measure")
        assertEquals(898, barometer.displayed, "after another measure")
    }

    @Test
    fun aDeviceWithoutABarometerIsAbsentAndShowsNoValueEvenWithAValidMeasure() {
        val barometer = Barometer(present = false)
        assertEquals(ABSENT, barometer.state, "before a measure")
        assertNull(barometer.displayed, "before a measure")
        barometer.measure(1013.25)
        assertEquals(ABSENT, barometer.state, "after a measure")
        assertNull(barometer.displayed, "after a measure")
        // The same measure, with a barometer.
        assertEquals(MEASURED, measured(1013.25).state, "with a barometer")
    }

    @Test
    fun aMeasureIsValidFrom300To1100HectopascalsBoundsIncluded() {
        for ((pressure, shown) in listOf(300.0 to 300, 1100.0 to 1100)) {
            assertEquals(MEASURED, measured(pressure).state, "at $pressure hPa")
            assertEquals(shown, measured(pressure).displayed, "at $pressure hPa")
        }
        for (pressure in notValid) {
            assertEquals(WAITING, measured(pressure).state, "at $pressure hPa")
            assertNull(measured(pressure).displayed, "at $pressure hPa")
        }
    }

    @Test
    fun aMeasureThatIsNotValidChangesNothing() {
        val barometer = measured(1013.25)
        for (pressure in notValid) {
            barometer.measure(pressure)
            assertEquals(MEASURED, barometer.state, "after $pressure hPa")
            assertEquals(1013, barometer.displayed, "after $pressure hPa")
        }
    }

    @Test
    fun theValueShownIsInWholeHectopascalsRoundedToTheNearestHalfUp() {
        // The two examples of the spec, then floor(p + 0.5) on each side of a half: an even one
        // goes up too, and the double just below a half goes down.
        val shown =
            listOf(1013.5 to 1014, 1013.49 to 1013, 1012.5 to 1013, 1013.5.nextDown() to 1013)
        for ((pressure, whole) in shown) {
            assertEquals(whole, measured(pressure).displayed, "at $pressure hPa")
        }
    }
}
