package io.github.quentingimenez.schuss.core

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Test
import java.util.Locale
import java.util.TimeZone

/** « Les fichiers » (docs/specs/enregistrement.md): the name of a file and its collision. */
class TrackFileNameTest {
    private val stem = "20261224T093000Z"

    @Test
    fun theStemIsTheStartCutToTheSecondInUtc() {
        assertEquals("20261224T093000Z", recordingStem(START, emptySet()))
        assertEquals("20261224T093000Z", recordingStem(START + 999, emptySet()), "999 ms later")
        assertEquals("20261224T093001Z", recordingStem(START + 1_000, emptySet()), "1 s later")
        assertEquals("19700101T000000Z", recordingStem(0, emptySet()), "at 0")
        assertEquals("99991231T235959Z", recordingStem(253_402_300_799_999, emptySet()))
    }

    @Test
    fun aStartOutOfTheBoundsOfATimeHasNoName() {
        assertNull(recordingStem(-1, emptySet()), "1 ms before 0")
        assertNull(recordingStem(253_402_300_800_000, emptySet()), "the first ms of 10000")
    }

    @Test
    fun aTakenStemMovesForwardSecondBySecondToAFreeOne() {
        assertEquals("20261224T093001Z", recordingStem(START, setOf("$stem-0001.track")))
        val two = setOf("$stem-0001.track", "20261224T093001Z-0001.track")
        assertEquals("20261224T093002Z", recordingStem(START + 999, two))
        // The last second of 2026 is taken: the next one is in 2027.
        val newYear = recordingStem(1_798_761_599_000, setOf("20261231T235959Z-0001.track"))
        assertEquals("20270101T000000Z", newYear)
    }

    @Test
    fun aFileTakesItsStemWhateverItsNumber() {
        for (name in listOf("$stem-0002.track", "$stem-0600.track", "$stem-10000.track")) {
            assertEquals("20261224T093001Z", recordingStem(START, setOf(name)), "with $name")
        }
    }

    @Test
    fun aNameOfAnotherRecordingOrThatTheAppCouldNotHaveWrittenTakesNothing() {
        // The second before and the second after.
        val recordings = setOf("20261224T092959Z-0001.track", "20261224T093001Z-0001.track")
        assertEquals(stem, recordingStem(START, recordings), "with other recordings")
        // Another name, then a number of one digit, below 1, and with a zero too many.
        val numbers = listOf("1", "0000", "00001", "010000").map { "$stem-$it.track" }
        for (name in numbers + "notes.txt" + "$stem-0001.txt") {
            assertEquals(stem, recordingStem(START, setOf(name)), "with $name")
        }
    }

    @Test
    fun aNameHasTheFormOnlyWhenTheAppCouldHaveWrittenIt() {
        assertEquals(stem to 1, trackFileParts("$stem-0001.track"))
        // The first second of a time, with the longest number.
        val longest = trackFileParts("19700101T000000Z-999999999.track")
        assertEquals("19700101T000000Z" to 999_999_999, longest)
        // The second before the bounds of a time, a second 60, an hour 24 and a 30th of
        // February; then a number of ten digits, and one that no integer holds.
        val starts = listOf("19691231T235959Z", "20261224T235960Z", "20261224T240000Z")
        val names = (starts + "20260230T093000Z").map { "$it-0001" }
        for (name in names + "$stem-1000000000" + "$stem-99999999999") {
            assertNull(trackFileParts("$name.track"), name)
        }
    }

    @Test
    fun aNameThatOnlyHoldsANameOfTheAppHasNotItsFormAndTakesNothing() {
        // A character before the name, then an ending after it.
        val foreign = listOf("x$stem-0001.track", "$stem-0001.track.bak")
        for (name in foreign) {
            assertNull(trackFileParts(name), name)
            assertEquals(stem, recordingStem(START, setOf(name)), "with $name")
        }
        // Beside them, the name itself still takes its stem.
        val taken = recordingStem(START, foreign.toSet() + "$stem-0001.track")
        assertEquals("20261224T093001Z", taken, "with the name itself")
    }

    @Test
    fun aNumberOfNineDigitsTakesItsStemAndALongerOneTakesNothing() {
        assertEquals("20261224T093001Z", recordingStem(START, setOf("$stem-999999999.track")))
        for (number in listOf("1000000000", "99999999999")) {
            assertEquals(stem, recordingStem(START, setOf("$stem-$number.track")), "with $number")
        }
        // A start that is no instant takes nothing, and the first second of a time is taken.
        assertEquals(stem, recordingStem(START, setOf("20261224T235960Z-0001.track")))
        assertEquals("19700101T000001Z", recordingStem(0, setOf("19700101T000000Z-0001.track")))
    }

    @Test
    fun beyondTheLastSecondOfTheYear9999ThereIsNoName() {
        val secondToLast = "99991231T235958Z-0001.track"
        val last = "99991231T235959Z-0001.track"
        assertEquals("99991231T235959Z", recordingStem(253_402_300_798_000, setOf(secondToLast)))
        assertNull(recordingStem(253_402_300_799_999, setOf(last)), "from the last second")
        assertNull(recordingStem(253_402_300_798_000, setOf(secondToLast, last)), "from before")
    }

    @Test
    fun theNumberOfAFileHasFourDigitsAtLeast() {
        assertEquals("20261224T093000Z-0001.track", trackFileName(stem, 1))
        assertEquals("20261224T093000Z-9999.track", trackFileName(stem, 9_999))
        assertEquals("20261224T093000Z-10000.track", trackFileName(stem, 10_000))
    }

    @Test
    fun aNameDependsOnNeitherTheLanguageNorTheCalendarNorTheTimeZoneOfTheDevice() {
        val language = Locale.getDefault()
        val zone = TimeZone.getDefault()
        // Thai digits and the Buddhist year 2569, 13 hours ahead of UTC; then Arabic digits, 8
        // hours behind.
        val devices =
            listOf(
                "th-TH-u-ca-buddhist-nu-thai" to "Pacific/Auckland",
                "ar-EG" to "America/Los_Angeles",
            )
        try {
            for ((tag, id) in devices) {
                Locale.setDefault(Locale.forLanguageTag(tag))
                TimeZone.setDefault(TimeZone.getTimeZone(id))
                assertEquals(stem, recordingStem(START, emptySet()), "in $tag, $id")
                val next = recordingStem(START, setOf("$stem-0001.track"))
                assertEquals("20261224T093001Z", next, "in $tag, $id")
                assertEquals("$stem-0012.track", trackFileName(stem, 12), "in $tag, $id")
            }
        } finally {
            Locale.setDefault(language)
            TimeZone.setDefault(zone)
        }
    }
}
