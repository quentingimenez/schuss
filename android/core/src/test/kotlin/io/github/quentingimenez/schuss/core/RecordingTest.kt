package io.github.quentingimenez.schuss.core

import io.kotest.property.checkAll
import kotlinx.coroutines.runBlocking
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.io.TempDir
import java.io.BufferedOutputStream
import java.io.File
import java.io.FileOutputStream
import java.io.FilterOutputStream
import java.io.IOException
import java.io.OutputStream
import java.nio.file.Files

/** « L'enregistrement », « Les fichiers » and « Le résumé » (docs/specs/enregistrement.md). */
class RecordingTest {
    @TempDir
    lateinit var directory: File

    private val first = "20261224T093000Z-0001.track"
    private val second = "20261224T093000Z-0002.track"
    private val none = SummaryRow(listOf(), 0, 0, 0)
    private var full = false
    private var room = 0

    private fun names() = directory.list()!!.sorted()

    private fun text(name: String) = File(directory, name).readText()

    /** Points that the filter keeps: at the same place, one a second from [START]. */
    private fun walk(count: Int) = List(count) { point(time = START + it * 1_000L) }

    /** A disk that opens no file and writes nothing more once it is [full]. */
    private fun disk(file: File): OutputStream {
        if (full) throw IOException("No space left on device")
        return object : FilterOutputStream(FileOutputStream(file)) {
            override fun write(byte: Int) {
                if (full) throw IOException("No space left on device")
                out.write(byte)
            }
        }
    }

    /** A disk that makes any new file and writes [room] more bytes, then nothing more. */
    private fun tight(file: File): OutputStream =
        object : FilterOutputStream(FileOutputStream(file)) {
            override fun write(byte: Int) {
                if (room == 0) throw IOException("No space left on device")
                room--
                out.write(byte)
            }
        }

    @Test
    fun eachKeptPointIsOneLineThatASecondReaderSeesBeforeTheNextPoint() {
        val recording = startRecording(START, directory)!!
        assertEquals(emptyList<String>(), names(), "before the first kept point")
        val points = walk(3)
        for (count in 1..3) {
            recording.offer(points[count - 1])
            assertEquals(listOf(first), names(), "the files after $count points")
            assertEquals(lines(points.take(count)), text(first), "the file after $count points")
        }
        assertSamePoints(points, readLastRecording(directory))
        recording.stop()
        assertEquals(lines(points), text(first), "the file after the stop")
    }

    @Test
    fun the601stKeptPointOpensTheNextFile() {
        val recording = startRecording(START, directory)!!
        val points = walk(601)
        points.take(600).forEach(recording::offer)
        assertEquals(listOf(first), names(), "the files after 600 points")
        assertEquals(lines(points.take(600)), text(first), "the file after 600 points")
        recording.offer(points[600])
        assertEquals(listOf(first, second), names(), "the files after 601 points")
        assertEquals(lines(points.take(600)), text(first), "the first file after 601 points")
        assertEquals(lines(points.drop(600)), text(second), "the second file")
        assertSummary(SummaryRow(listOf(), 601, 10, 1), 0, recording.summary)
        recording.stop()
        assertSamePoints(points, readLastRecording(directory))
    }

    @Test
    fun aNextFileThatExistsAlreadyIsAWriteThatFails() {
        val recording = startRecording(START, directory)!!
        val points = walk(601)
        points.take(600).forEach(recording::offer)
        assertEquals(listOf(first), names(), "the files after 600 points")
        File(directory, second).writeText("not of this recording\n")
        recording.offer(points[600])
        assertTrue(recording.failed, "once the file was there")
        assertSummary(SummaryRow(listOf(), 600, 9, 1), 0, recording.summary)
        recording.stop()
        assertEquals("not of this recording\n", text(second), "the file that was there")
        assertEquals(lines(points.take(600)), text(first), "the first file")
    }

    @Test
    fun aFirstFileThatExistsAlreadyIsAWriteThatFails() {
        val recording = startRecording(START, directory)!!
        File(directory, first).writeText("not of this recording\n")
        recording.offer(point())
        assertTrue(recording.failed, "once the file was there")
        assertSummary(none, 0, recording.summary)
        recording.stop()
        assertEquals("not of this recording\n", text(first), "the file that was there")
        assertEquals(listOf(first), names())
    }

    @Test
    fun eachLineIsFlushedAndEachFileIsClosedWhenTheNextOneOpensOrAtTheStop() {
        val closed = ArrayList<String>()
        val recording =
            startRecording(START, directory) { file ->
                object : BufferedOutputStream(FileOutputStream(file)) {
                    override fun close() = super.close().also { closed += file.name }
                }
            }!!
        recording.offer(point())
        assertEquals(lines(listOf(point())), text(first), "the first line, before the next point")
        walk(601).drop(1).forEach(recording::offer)
        assertEquals(listOf(first), closed, "the files closed once the second one is open")
        recording.stop()
        assertEquals(listOf(first, second), closed, "the files closed after the stop")
    }

    @Test
    fun aDirectoryThatCannotBeMadeIsAWriteThatFails() {
        val taken = File(directory, "tracks").apply { writeText("a file\n") }
        val recording = startRecording(START, taken)!!
        recording.offer(point())
        assertTrue(recording.failed, "once the directory could not be made")
        assertSummary(none, 0, recording.summary)
        assertEquals("a file\n", taken.readText(), "the file that has the name of the directory")
    }

    @Test
    fun aRecordingWithoutAKeptPointLeavesNoFileAndKeepsItsSummary() {
        val missing = File(directory, "tracks")
        val recording = startRecording(START, missing)!!
        recording.offer(point(accuracy = null))
        recording.offer(point(time = START - 1))
        recording.offer(point(latitude = 91.0))
        assertSummary(none, 3, recording.summary)
        recording.stop()
        assertSummary(none, 3, recording.summary)
        assertFalse(recording.failed, "no write has failed")
        // The directory was missing: it may be there or not, but without a file.
        assertEquals(emptyList<String>(), missing.list().orEmpty().toList(), "the files")
        assertNull(readLastRecording(missing), "the last recording of the files")
    }

    @Test
    fun aRejectedPointChangesNeitherTheFilesNorThePointsTheDurationOrTheGap() {
        val recording = startRecording(START, directory)!!
        val kept = listOf(point(time = START), point(time = START + 10_001))
        kept.forEach(recording::offer)
        val before = SummaryRow(listOf(0L, 10_001L), 2, 0, 11)
        assertSummary(before, 0, recording.summary)
        // Not after, too fast, and without accuracy more than three minutes later.
        recording.offer(point(time = START + 5_000))
        recording.offer(point(time = START + 10_002, latitude = 46.0))
        recording.offer(point(time = START + 200_000, accuracy = null))
        assertSummary(before, 3, recording.summary)
        assertEquals(lines(kept), text(first), "the file")
        // The gap of the next kept point starts at the last kept one, 49 999 ms before it.
        recording.offer(point(time = START + 60_000))
        assertSummary(SummaryRow(listOf(0L, 10_001L, 60_000L), 3, 1, 50), 3, recording.summary)
    }

    @Test
    fun theSummaryKeptUpToDateAndTheOneReadBackHaveEachFrontierOfTheSpec() {
        for ((index, row) in summaryFrontiers.withIndex()) {
            // A directory that is missing: it comes with the first file.
            val run = File(directory, "$index")
            val recording = startRecording(START, run)!!
            row.times.forEach { recording.offer(point(time = START + it)) }
            assertSummary(row, 0, recording.summary)
            recording.stop()
            assertSummary(row, null, summaryOf(readLastRecording(run).orEmpty()))
        }
    }

    @Test
    fun aWriteThatFailsStopsTheRecordingAndItsPointCountsNowhere() {
        val recording = startRecording(START, directory, ::disk)!!
        val kept = listOf(point(time = START), point(time = START + 10_000))
        kept.forEach(recording::offer)
        recording.offer(point(time = START - 1))
        val before = SummaryRow(listOf(0L, 10_000L), 2, 0, 10)
        assertSummary(before, 1, recording.summary)
        assertFalse(recording.failed, "before the disk is full")
        full = true
        recording.offer(point(time = START + 70_000))
        assertTrue(recording.failed, "once a write has failed")
        assertSummary(before, 1, recording.summary)
        // Room comes back, but the recording is over: a point changes nothing, kept or rejected,
        // and nothing is written, even at the stop.
        full = false
        recording.offer(point(time = START + 80_000))
        recording.offer(point(time = START - 1))
        recording.stop()
        assertTrue(recording.failed, "after the stop")
        assertSummary(before, 1, recording.summary)
        assertSamePoints(kept, readLastRecording(directory))
    }

    @Test
    fun aFirstFileThatDoesNotOpenStopsTheRecordingToo() {
        full = true
        val recording = startRecording(START, directory, ::disk)!!
        recording.offer(point(time = START - 1))
        recording.offer(point())
        assertTrue(recording.failed, "once the file has not opened")
        assertSummary(none, 1, recording.summary)
        assertEquals(emptyList<String>(), names())
    }

    @Test
    fun aFirstFileWhoseFirstWriteFailsDoesNotStay() {
        // No room at all, then room for the start of the line, without its line feed.
        for (bytes in listOf(0, 9)) {
            val run = File(directory, "$bytes")
            room = bytes
            val recording = startRecording(START, run, ::tight)!!
            recording.offer(point(time = START - 1))
            recording.offer(point())
            assertTrue(recording.failed, "with room for $bytes bytes")
            assertSummary(none, 1, recording.summary)
            assertEquals(emptyList<String>(), run.list().orEmpty().toList(), "with $bytes bytes")
            assertTrue(run.isDirectory, "the directory stays, even empty, with $bytes bytes")
            // Room comes back, but the recording is over: a point changes nothing.
            room = 1_000
            recording.offer(point(time = START + 1_000))
            recording.offer(point(time = START - 1))
            recording.stop()
            assertSummary(none, 1, recording.summary)
            assertEquals(emptyList<String>(), run.list().orEmpty().toList(), "after the stop")
            assertNull(readLastRecording(run), "the last recording of the files")
        }
    }

    /** A recording in [run] whose file [bad] takes each line whole, then fails to flush it. */
    private fun unflushed(
        run: File,
        bad: String,
    ) = startRecording(START, run) { file ->
        object : FilterOutputStream(FileOutputStream(file)) {
            override fun flush() {
                if (file.name == bad) throw IOException("Input/output error")
            }
        }
    }!!

    @Test
    fun aFileWhoseFirstLineIsWrittenWholeButNotFlushedDoesNotStay() {
        // The first file: its line is there with its line feed, and it is still no point.
        val alone = File(directory, "alone")
        val recording = unflushed(alone, first)
        recording.offer(point())
        assertTrue(recording.failed, "once the first line is not flushed")
        assertSummary(none, 0, recording.summary)
        recording.stop()
        assertEquals(emptyList<String>(), alone.list().orEmpty().toList(), "the files")
        assertTrue(alone.isDirectory, "the directory stays, even empty")
        // The 601st point: its file does not stay, and the file before keeps its 600 points.
        val long = File(directory, "long")
        val next = unflushed(long, second)
        val points = walk(601)
        points.forEach(next::offer)
        assertTrue(next.failed, "once the 601st line is not flushed")
        assertSummary(SummaryRow(listOf(), 600, 9, 1), 0, next.summary)
        next.stop()
        assertEquals(listOf(first), long.list().orEmpty().toList(), "the files of 601 points")
        assertSamePoints(points.take(600), readLastRecording(long))
    }

    @Test
    fun aNextFileWhoseFirstWriteFailsDoesNotStayAndTheFileBeforeKeepsItsPoints() {
        val points = walk(601)
        // Room for the 600 lines of the first file and for the start of the 601st line.
        room = lines(points.take(600)).length + 9
        val recording = startRecording(START, directory, ::tight)!!
        points.forEach(recording::offer)
        assertTrue(recording.failed, "once the 601st point is not written")
        val before = SummaryRow(listOf(), 600, 9, 1)
        assertSummary(before, 0, recording.summary)
        assertEquals(listOf(first), names(), "the files")
        room = 1_000
        recording.offer(point(time = START + 700_000))
        recording.stop()
        assertSummary(before, 0, recording.summary)
        assertEquals(listOf(first), names(), "the files after the stop")
        assertEquals(lines(points.take(600)), text(first), "the first file")
        assertSamePoints(points.take(600), readLastRecording(directory))
    }

    @Test
    fun aWriteThatFailsInAFileThatHoldsAPointDeletesNothing() {
        File(directory, "notes.txt").writeText("not a recording\n")
        val points = walk(2)
        // Room for the line of the first point and for the start of the second line.
        room = lines(points.take(1)).length + 9
        val recording = startRecording(START, directory, ::tight)!!
        points.forEach(recording::offer)
        assertTrue(recording.failed, "once the second point is not written")
        assertSummary(SummaryRow(listOf(0L), 1, 0, 0), 0, recording.summary)
        recording.stop()
        assertEquals(listOf(first, "notes.txt"), names(), "the files")
        val cut = encodePoint(points[1]).take(9)
        assertEquals(lines(points.take(1)) + cut, text(first), "the line, then the cut one")
        assertEquals("not a recording\n", text("notes.txt"), "the other file")
        assertSamePoints(points.take(1), readLastRecording(directory))
    }

    @Test
    fun aFileWithoutAPointThatDoesNotDeleteIsStillOnlyAWriteThatFails() {
        val recording =
            startRecording(START, directory) { file ->
                // In place of the new file, a directory that is not empty: it does not delete.
                assertTrue(file.mkdir(), "the directory in place of the file")
                File(file, "kept").writeText("kept\n")
                object : OutputStream() {
                    override fun write(byte: Int): Unit = throw IOException("No space left")
                }
            }!!
        recording.offer(point())
        assertTrue(recording.failed, "once the write has failed")
        assertSummary(none, 0, recording.summary)
        recording.offer(point(time = START + 1_000))
        recording.stop()
        assertSummary(none, 0, recording.summary)
        assertEquals("kept\n", File(File(directory, first), "kept").readText(), "what was there")
    }

    @Test
    fun aNameThatIsALinkToNoFileExistsAlreadyAndNothingIsWrittenThroughIt() {
        val tracks = File(directory, "tracks").apply { mkdir() }
        val elsewhere = File(directory, "elsewhere")
        val recording = startRecording(START, tracks)!!
        // A file that exists by its name alone: asking whether it exists says no.
        Files.createSymbolicLink(File(tracks, first).toPath(), elsewhere.toPath())
        recording.offer(point())
        assertTrue(recording.failed, "once the name was there")
        assertSummary(none, 0, recording.summary)
        recording.stop()
        assertFalse(elsewhere.exists(), "the file that the link names")
        assertTrue(Files.isSymbolicLink(File(tracks, first).toPath()), "the link stays")
        assertEquals(listOf("tracks"), names(), "the files beside the directory")
    }

    @Test
    fun aDirectoryWhosePathIsNoPathIsAWriteThatFails() {
        // A null character: no file system takes it, and no path holds it.
        val recording = startRecording(START, File(directory, "tra\u0000cks"))!!
        recording.offer(point(time = START - 1))
        recording.offer(point())
        assertTrue(recording.failed, "once no file could be made")
        assertSummary(none, 1, recording.summary)
        recording.stop()
        assertEquals(emptyList<String>(), names())
    }

    @Test
    fun aPointGivenToAStoppedRecordingChangesNothing() {
        val recording = startRecording(START, directory)!!
        walk(2).forEach(recording::offer)
        recording.offer(point(time = START - 1))
        recording.stop()
        val before = SummaryRow(listOf(0L, 1_000L), 2, 0, 1)
        assertSummary(before, 1, recording.summary)
        // One that the filter would keep, one that it would reject.
        recording.offer(point(time = START + 70_000))
        recording.offer(point(time = START - 1))
        assertSummary(before, 1, recording.summary)
        assertFalse(recording.failed, "no write has failed")
        assertEquals(listOf(first), names())
        assertEquals(lines(walk(2)), text(first), "the file")
    }

    @Test
    fun stoppingThenStartingAgainRewritesNoFileAndTheStartStaysWhenTheNameMoves() {
        File(directory, "notes.txt").writeText("not a recording\n")
        val earlier = startRecording(START, directory)!!
        walk(2).forEach(earlier::offer)
        earlier.stop()
        assertEquals(listOf(first, "notes.txt"), names(), "the files of the first recording")
        val bytes = File(directory, first).readBytes()
        // In the same second: the name of the first recording is taken, and the next one is of
        // the second after. The start stays 400 ms after START, neither sooner nor later.
        val later = startRecording(START + 400, directory)!!
        assertEquals(listOf(first, "notes.txt"), names(), "the files once the second has started")
        later.offer(point(time = START + 399))
        val again = point(time = START + 400)
        later.offer(again)
        later.stop()
        assertSummary(SummaryRow(listOf(400L), 1, 0, 0), 1, later.summary)
        val next = "20261224T093001Z-0001.track"
        assertEquals(listOf(first, next, "notes.txt"), names(), "the files of both recordings")
        assertArrayEquals(bytes, File(directory, first).readBytes(), "the first recording")
        assertSamePoints(listOf(again), readLastRecording(directory))
        assertSummary(SummaryRow(listOf(0L, 1_000L), 2, 0, 1), 0, earlier.summary)
    }

    @Test
    fun aRecordingDoesNotStartWithoutAName() {
        assertNull(startRecording(-1, directory), "1 ms before 0")
        assertNull(startRecording(253_402_300_800_000, directory), "the first ms of 10000")
        val last = "99991231T235959Z-0001.track"
        File(directory, last).writeText("")
        assertNull(startRecording(253_402_300_799_999, directory), "the last second is taken")
        assertEquals(listOf(last), names())
    }

    @Test
    fun readingBackAnyRecordingGivesItsKeptPointsAndTheSummaryKeptUpToDate() {
        runBlocking {
            checkAll(200, anyTrack) { track ->
                val run = Files.createTempDirectory(directory.toPath(), "run").toFile()
                val recording = startRecording(START, run)!!
                track.forEach(recording::offer)
                recording.stop()
                val filter = TrackFilter(START)
                val kept = track.filter { filter.offer(it) == null }
                val read = readLastRecording(run)
                if (kept.isEmpty()) assertNull(read) else assertSamePoints(kept, read)
                val again = summaryOf(read.orEmpty())
                val row = SummaryRow(listOf(), kept.size, again.durationMinutes, again.gapSeconds)
                assertSummary(row, track.size - kept.size, recording.summary)
            }
        }
    }
}
