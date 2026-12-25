package io.github.quentingimenez.schuss.core

import io.kotest.property.Arb
import io.kotest.property.arbitrary.byte
import io.kotest.property.arbitrary.byteArray
import io.kotest.property.arbitrary.choice
import io.kotest.property.arbitrary.element
import io.kotest.property.arbitrary.int
import io.kotest.property.arbitrary.list
import io.kotest.property.arbitrary.map
import io.kotest.property.checkAll
import kotlinx.coroutines.runBlocking
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNotNull
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.io.TempDir
import java.io.File
import java.util.Locale
import java.util.TimeZone

/** [actual] is null when there is no recording to read. */
fun assertSamePoints(
    expected: List<TrackPoint>,
    actual: List<TrackPoint>?,
) {
    assertEquals(expected.size, actual?.size, "the number of points")
    for ((index, point) in expected.withIndex()) {
        assertSamePoint(point, actual!![index], "point $index")
    }
}

/** What a recording writes in its files: one line for each point, each with its line feed. */
fun lines(points: List<TrackPoint>) = points.joinToString("") { encodePoint(it) + "\n" }

/** « Les fichiers » (docs/specs/enregistrement.md): the line of a point, and the reading. */
class TrackFilesTest {
    @TempDir
    lateinit var directory: File

    private val stem = "20261224T093000Z"

    /** The file [number] of the recording [stem], named as the spec says. */
    private fun file(
        stem: String,
        number: Int,
    ) = File(directory, "$stem-${"$number".padStart(4, '0')}.track")

    @Test
    fun aLineDependsOnNeitherTheLanguageNorTheTimeZoneOfTheDevice() {
        val language = Locale.getDefault()
        val zone = TimeZone.getDefault()
        val written = listOf(point(START + 1_500, 45.123456789, -6.5, 12.5, -0.25))
        try {
            // Written with Thai digits, 13 hours ahead of UTC.
            Locale.setDefault(Locale.forLanguageTag("th-TH-u-nu-thai"))
            TimeZone.setDefault(TimeZone.getTimeZone("Pacific/Auckland"))
            file(stem, 1).writeText(lines(written))
            // Read with a decimal comma, 8 hours behind UTC.
            Locale.setDefault(Locale.FRANCE)
            TimeZone.setDefault(TimeZone.getTimeZone("America/Los_Angeles"))
            assertSamePoints(written, readLastRecording(directory))
        } finally {
            Locale.setDefault(language)
            TimeZone.setDefault(zone)
        }
    }

    @Test
    fun theFilesOfARecordingAreReadInTheOrderOfTheirNumbersComparedAsNumbers() {
        // 10 000 files: as a text, « 10000 » comes before « 9999 ».
        val written = List(10_000) { point(time = START + it) }
        for ((index, point) in written.withIndex()) {
            file(stem, index + 1).writeText(lines(listOf(point)))
        }
        assertSamePoints(written, readLastRecording(directory))
    }

    @Test
    fun theLastRecordingIsTheOneWithTheGreatestStartAndThereIsNoneWithoutAFile() {
        assertNull(readLastRecording(directory), "in an empty directory")
        assertNull(readLastRecording(File(directory, "absent")), "without the directory")
        val last = listOf(point(time = START + 2_000), point(time = START + 3_000))
        file(stem, 1).writeText(lines(listOf(point(time = START))))
        file("20261224T093001Z", 1).writeText(lines(last.take(1)))
        file("20261224T093001Z", 2).writeText(lines(last.drop(1)))
        file("19991231T235959Z", 1).writeText(lines(listOf(point(time = 946_684_799_000))))
        assertSamePoints(last, readLastRecording(directory))
    }

    @Test
    fun aFileWhoseNameTheAppCouldNotHaveWrittenIsIgnored() {
        // Each would be the last recording: another name, a number of one digit, below 1 or
        // with a zero too many, then a start that is not an instant. The last one is before the
        // bounds of a time.
        val later = "20261224T093005Z"
        val alone =
            listOf("notes.txt", "$later-1.track", "$later-0000.track", "$later-00001.track") +
                listOf("20261340T250000Z-0001.track", "19691231T235959Z-0001.track")
        val foreign = lines(listOf(point(time = START + 9_000)))
        for (name in alone) File(directory, name).writeText(foreign)
        assertNull(readLastRecording(directory), "with these files alone")
        // Such a number is not a file of a recording that has other files either.
        val written = listOf(point(time = START))
        file(stem, 1).writeText(lines(written))
        for (number in listOf("0000", "2", "00002")) {
            File(directory, "$stem-$number.track").writeText(foreign)
        }
        assertSamePoints(written, readLastRecording(directory))
    }

    @Test
    fun aFileWhoseNameOnlyHoldsANameOfTheAppIsIgnored() {
        // Each would be the last recording: a character before the name, an ending after it.
        val later = "20261224T093005Z"
        val foreign = lines(listOf(point(time = START + 9_000)))
        for (name in listOf("x$later-0001.track", "$later-0001.track.bak")) {
            File(directory, name).writeText(foreign)
        }
        assertNull(readLastRecording(directory), "with these files alone")
        // Such a name is not a file of a recording that has other files either.
        val written = listOf(point(time = START))
        file(stem, 1).writeText(lines(written))
        for (name in listOf("x$stem-0002.track", "$stem-0002.track.bak")) {
            File(directory, name).writeText(foreign)
        }
        assertSamePoints(written, readLastRecording(directory))
    }

    @Test
    fun aLineThatGivesNoPointThatPassesRules1To3IsIgnoredWhereverItIs() {
        val kept = List(3) { point(time = START + it * 1_000L) }
        val (first, second, third) = kept.map(::encodePoint)
        val broken = listOf(point(time = -1), point(latitude = 91.0), point(accuracy = 50.5))
        val (rule1, rule2, rule3) = broken.map(::encodePoint)
        // A carriage return before the line feed makes a line unreadable too.
        val returned = encodePoint(point(time = START + 500)) + "\r"
        val text = listOf("?", first, "", rule1, second, rule2, returned, rule3, third, "\u0000")
        file(stem, 1).writeText(text.joinToString("") { "$it\n" })
        assertSamePoints(kept, readLastRecording(directory))
        // A recording without a readable line is still the last one, without a point.
        file("20261224T093001Z", 1).writeText("?\n")
        assertSamePoints(emptyList(), readLastRecording(directory))
    }

    @Test
    fun aPointIsReadBackBitForBitWithItsNegativeZerosAndAnAbsentAltitudeStaysAbsent() {
        val written =
            listOf(
                point(0, -0.0, -0.0, -0.0, null),
                point(253_402_300_799_999, -90.0, 180.0, 50.0, -Double.MAX_VALUE),
                point(START, Double.MIN_VALUE, -Double.MIN_VALUE, 0.1, Double.MAX_VALUE),
            )
        file(stem, 1).writeText(lines(written))
        assertSamePoints(written, readLastRecording(directory))
        // An altitude that is not finite is absent in a point: it is written as an absent one.
        for (wrong in listOf(Double.NaN, Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY)) {
            val line = encodePoint(point(altitude = wrong))
            assertEquals(encodePoint(point(altitude = null)), line, "an altitude of $wrong")
        }
    }

    @Test
    fun aLineThatTheAppWouldNotHaveWrittenIsIgnoredWhicheverFieldIsWrong() {
        val good = encodePoint(point())
        val fields = good.split(",")
        assertEquals(5, fields.size, "the fields of a line")
        // One field too few and one too many, then in each field: no number, a number that is
        // not finite, a space after it and a zero before it.
        val damaged = arrayListOf(fields.drop(1).joinToString(","), "$good,")
        for (at in fields.indices) {
            for (piece in listOf("x", "NaN", "Infinity", "${fields[at]} ", "0${fields[at]}")) {
                damaged += fields.toMutableList().also { it[at] = piece }.joinToString(",")
            }
        }
        file(stem, 1).writeText((damaged + good).joinToString("") { "$it\n" })
        assertSamePoints(listOf(point()), readLastRecording(directory))
    }

    @Test
    fun aNameThatIsNoInstantOrWhoseNumberIsTooLongIsIgnoredAndCrashesNothing() {
        val foreign = lines(listOf(point(time = START + 9_000)))
        val later = listOf("20261224T235960Z", "20261224T240000Z", "20270230T093000Z")
        val names = later.map { "$it-0001" } + "20261225T093000Z-1000000000"
        for (name in names) File(directory, "$name.track").writeText(foreign)
        assertNull(readLastRecording(directory), "with these files alone")
        // A number that no integer holds is not a file of a recording that has other files.
        file(stem, 1).writeText(lines(listOf(point())))
        File(directory, "$stem-99999999999.track").writeText(foreign)
        assertSamePoints(listOf(point()), readLastRecording(directory))
    }

    @Test
    fun aFileThatDoesNotReadHasNoLineAndCrashesNothing() {
        file(stem, 1).writeText(lines(listOf(point())))
        // A directory that has the name of the second file, then a file in place of the directory.
        assertTrue(file(stem, 2).mkdir(), "the directory named as a file")
        assertSamePoints(listOf(point()), readLastRecording(directory))
        assertNull(readLastRecording(file(stem, 1)), "a file in place of the directory")
    }

    @Test
    fun theLastLineOfAFileIsIgnoredWithoutItsLineFeedEvenWhenItReads() {
        val (first, cut, third, alone) = List(4) { point(time = START + it * 1_000L) }
        file(stem, 1).writeText(lines(listOf(first)) + encodePoint(cut))
        file(stem, 2).writeText(lines(listOf(third)))
        file(stem, 3).writeText(encodePoint(alone))
        assertSamePoints(listOf(first, third), readLastRecording(directory))
    }

    @Test
    fun readingDoesNotApplyRules4To6Again() {
        // Before the start of the name, then at the same time, then 111 km away 1 ms later.
        val written =
            listOf(
                point(time = START + 10_000),
                point(time = START - 5_000),
                point(time = START - 5_000),
                point(time = START - 4_999, latitude = 46.0),
            )
        file(stem, 1).writeText(lines(written))
        assertSamePoints(written, readLastRecording(directory))
    }

    @Test
    fun readingBackWhatWasWrittenGivesTheSamePoints() {
        runBlocking {
            checkAll(100, anyTrack) { track ->
                // What rules 1 to 3 keep, seven points a file. From 0, rule 4 rejects none of them.
                val written = track.filter { TrackFilter(0).offer(it) == null }
                directory.listFiles()!!.forEach { assertTrue(it.delete(), "deleting ${it.name}") }
                for ((index, points) in written.chunked(7).withIndex()) {
                    file(stem, index + 1).writeText(lines(points))
                }
                val read = readLastRecording(directory)
                if (written.isEmpty()) assertNull(read) else assertSamePoints(written, read)
            }
        }
    }

    @Test
    fun noDamagedFileCrashesTheReadingNorGivesAPointThatBreaksRules1To3() {
        val line = encodePoint(point())
        val texts = listOf("$line\n", line, line.dropLast(4), line.drop(3), "9".repeat(40))
        val marks = listOf("\n", "\n", "\r\n", " ", ",", "-", "1e999", "NaN", "null", "\u0000", "é")
        val pieces = Arb.element(texts + marks).map { it.toByteArray() }
        val damaged = Arb.list(Arb.choice(pieces, Arb.byteArray(Arb.int(0..16), Arb.byte())), 0..60)
        runBlocking {
            checkAll(damaged, damaged) { first, second ->
                file(stem, 1).writeBytes(first.fold(byteArrayOf()) { all, piece -> all + piece })
                file(stem, 2).writeBytes(second.fold(byteArrayOf()) { all, piece -> all + piece })
                val read = readLastRecording(directory)
                assertNotNull(read, "the last recording")
                for (point in read.orEmpty()) {
                    assertNull(TrackFilter(0).offer(point), "rules 1 to 3 on a point read")
                }
            }
        }
    }
}
