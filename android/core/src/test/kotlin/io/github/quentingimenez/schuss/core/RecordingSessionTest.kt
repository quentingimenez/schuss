package io.github.quentingimenez.schuss.core

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.io.TempDir
import java.io.File
import java.io.FileOutputStream
import java.io.FilterOutputStream
import java.io.IOException
import java.io.OutputStream
import java.util.Collections
import java.util.concurrent.ExecutionException

/**
 * « L'enregistrement » (docs/specs/enregistrement.md) as the service of the app runs it (#32):
 * every call of a recording on one thread, and copies of its status for the screen.
 */
class RecordingSessionTest {
    @TempDir
    lateinit var directory: File

    private val first = "20261224T093000Z-0001.track"
    private val idle = "STOPPED none"
    private val started = "RECORDING 0 0 0 0"
    private val one = "RECORDING 1 0 0 0"
    private val stopped = "STOPPED 1 0 0 0"

    /** What the session published, in its order, and the thread of each thing it did. */
    private val published = Collections.synchronizedList(ArrayList<RecordingStatus>())
    private val done = Collections.synchronizedList(ArrayList<Pair<String, Thread>>())
    private val callers = HashSet<Thread>()

    /** Whether the disk fills up with its first line. */
    private var fills = false
    private var full = false

    private fun did(what: String) {
        done += what to Thread.currentThread()
    }

    private fun publish(status: RecordingStatus) {
        did("publish")
        published += status
        // A disk that fills up has room again once the recording has failed.
        full = fills && status.state == RecordingState.RECORDING && status.summary?.points == 1
    }

    /** A disk that tells the thread of each call, and neither opens nor writes once [full]. */
    private fun disk(file: File): OutputStream {
        did("open")
        if (full) throw IOException("No space left on device")
        return object : FilterOutputStream(FileOutputStream(file)) {
            override fun write(byte: Int) {
                did("write")
                if (full) throw IOException("No space left on device")
                out.write(byte)
            }

            override fun close() {
                did("close")
                super.close()
            }
        }
    }

    private fun session() = RecordingSession(directory, ::disk, ::publish)

    /** A session that records a point, and does [then] on its thread as it publishes its stop. */
    private fun stopping(then: (RecordingSession) -> Unit): RecordingSession {
        lateinit var session: RecordingSession
        session =
            RecordingSession(directory, ::disk) { status ->
                publish(status)
                if (told().last() == stopped) then(session)
            }
        session.start(START)
        session.offer(point())
        return session
    }

    /** Runs [call] on a new thread, a caller of the session, and waits for its end. */
    private fun elsewhere(call: () -> Unit) {
        val thread = Thread(call)
        callers += thread
        thread.start()
        thread.join()
    }

    /** The threads that called the session: the ones of [elsewhere] and the one of the test. */
    private fun asking() = callers + Thread.currentThread()

    /** Each status published, read now: its state, then its summary or `none`. */
    private fun told() =
        published.toList().map { status ->
            val summary = status.summary
            val numbers = summary?.run { "$points $durationMinutes $gapSeconds $rejected" }
            "${status.state} ${numbers ?: "none"}"
        }

    private fun names(folder: File = directory) = folder.list()!!.sorted()

    private fun text(name: String) = File(directory, name).readText()

    @Test
    fun aSessionPublishesACopyOfTheStatusOfItsRecordingAfterEachChange() {
        // The first launch of the app: its directory comes with the first file.
        val tracks = File(directory, "tracks")
        val session = RecordingSession(tracks, ::publish)
        session.start(START)
        val kept = listOf(point(), point(time = START + 10_001))
        session.offer(kept[0])
        session.offer(point(time = START + 5_000, accuracy = null))
        session.offer(kept[1])
        session.stop()
        session.close()
        val rejected = "RECORDING 1 0 0 1"
        val steps = listOf(idle, started, one, rejected, "RECORDING 2 0 11 1", "STOPPED 2 0 11 1")
        assertEquals(steps, told())
        assertEquals(listOf(first), names(tracks))
        assertEquals(lines(kept), File(tracks, first).readText(), "the file")
    }

    @Test
    fun everyCallOfARecordingIsMadeOnOneThreadWhateverTheThreadsThatAskForIt() {
        val session = session()
        elsewhere { session.start(START) }
        elsewhere { session.offer(point()) }
        elsewhere { session.stop() }
        session.close()
        assertEquals(listOf(idle, started, one, stopped), told())
        assertEquals(setOf("publish", "open", "write", "close"), done.map { it.first }.toSet())
        val threads = done.map { it.second }.toSet()
        assertEquals(1, threads.size, "the threads of $done")
        assertEquals(emptySet<Thread>(), threads intersect asking(), "the threads that asked")
    }

    @Test
    fun closingASessionStopsItsRecordingOnItsThreadBeforeItReturnsAndEndsThatThread() {
        val session = session()
        session.start(START)
        session.offer(point())
        elsewhere { session.close() }
        // Nothing waits here: the close had done it all when it returned.
        assertEquals(listOf(idle, started, one, stopped), told())
        assertEquals(1, done.count { it.first == "close" }, "the files closed in $done")
        val threads = done.map { it.second }.toSet()
        assertEquals(1, threads.size, "the threads of $done")
        assertEquals(emptySet<Thread>(), threads intersect asking(), "the threads that asked")
        threads.single().join(10_000)
        assertFalse(threads.single().isAlive, "the thread of the session, after the close")
    }

    @Test
    fun aCallAfterTheCloseChangesNothingAndThrowsNothing() {
        val session = session()
        session.start(START)
        session.offer(point())
        session.close()
        assertEquals(listOf(idle, started, one, stopped), told())
        session.start(START + 60_000)
        session.offer(point(time = START + 60_000))
        session.stop()
        session.close()
        assertEquals(listOf(idle, started, one, stopped), told(), "after the close")
        assertEquals(listOf(first), names())
        assertEquals(lines(listOf(point())), text(first), "the file")
    }

    @Test
    fun aStartAskedOnTheThreadOfTheSessionDuringItsCloseStartsNothing() {
        // The screen asks for a new recording as it learns of the stop: the close is not over.
        val session = stopping { it.start(START + 60_000) }
        session.close()
        done.first().second.join(10_000)
        assertEquals(listOf(idle, started, one, stopped), told())
    }

    @Test
    fun aStartAskedByAnotherThreadDuringTheCloseStartsNothing() {
        // The other thread has asked, and ended, before the stop of the close is over.
        val session = stopping { elsewhere { it.start(START + 60_000) } }
        session.close()
        done.first().second.join(10_000)
        assertEquals(listOf(idle, started, one, stopped), told())
    }

    @Test
    fun aCloseAskedByAnotherThreadDuringTheCloseReturnsToo() {
        lateinit var other: Thread
        val session =
            stopping {
                other = Thread { it.close() }
                other.start()
                // The other thread waits in its own close before the stop of the first is over.
                while (other.isAlive && other.state != Thread.State.WAITING) Thread.sleep(1)
            }
        session.close()
        other.join(10_000)
        assertFalse(other.isAlive, "the other thread, in its close")
        assertEquals(listOf(idle, started, one, stopped), told())
    }

    @Test
    fun theThreadThatClosesASessionIsStillInItsCloseWhileTheSessionPublishesItsStop() {
        val closing = Collections.synchronizedList(ArrayList<Boolean>())
        lateinit var closer: Thread
        val session =
            stopping {
                // A close that did not wait has returned, and its thread has ended, by then.
                closer.join(300)
                closing += closer.isAlive
            }
        closer = Thread { session.close() }
        closer.start()
        closer.join()
        assertEquals(listOf(true), closing, "whether the thread that closes was still alive")
    }

    @Test
    fun aPublishThatThrowsDuringTheCloseComesOutOfItAndTheThreadOfTheSessionStillEnds() {
        val session = stopping { error("a bug of the app") }
        val thrown = assertThrows(ExecutionException::class.java) { session.close() }
        assertEquals("a bug of the app", thrown.cause?.message)
        val thread = done.first().second
        thread.join(10_000)
        assertFalse(thread.isAlive, "the thread of the session, after the close")
    }

    @Test
    fun aSessionFirstPublishesTheSummaryReadBackOfTheLastRecordingOfItsFiles() {
        val earlier = "20261224T083000Z-0001.track"
        File(directory, earlier).writeText(lines(listOf(point(time = START - 3_600_000))))
        val last = listOf(0L, 10_001L, 60_000L).map { point(time = START + it) }
        // The app was killed while it wrote its fourth line.
        File(directory, first).writeText(lines(last) + "1798104700000,45.0")
        session().close()
        assertEquals(listOf("STOPPED 3 1 50 null"), told())
        assertEquals(listOf(earlier, first), names())
        assertEquals(lines(last) + "1798104700000,45.0", text(first), "the file read back")
    }

    @Test
    fun aWriteThatFailsShowsItsErrorUntilTheNextStartWhichRewritesNoFile() {
        fills = true
        val session = session()
        session.start(START)
        session.offer(point())
        session.offer(point(time = START + 1_000))
        // The disk has room again: the recording is over all the same, and its error stays.
        session.offer(point(time = START + 2_000))
        session.stop()
        session.start(START)
        // The name moves forward by a second, not the start: a point at the start is kept.
        session.offer(point(altitude = null))
        session.close()
        val steps = listOf(idle, started, one, "FAILED 1 0 0 0", started, one, stopped)
        assertEquals(steps, told())
        val next = "20261224T093001Z-0001.track"
        assertEquals(listOf(first, next), names())
        assertEquals(lines(listOf(point())), text(first), "the file of the write that failed")
        assertEquals(lines(listOf(point(altitude = null))), text(next), "the next file")
    }

    @Test
    fun aSessionStartsARecordingAtEachEndOfTheBoundsOfATimeAndNoneBeyond() {
        val session = session()
        session.start(-1)
        session.offer(point(time = 0))
        session.start(0)
        session.offer(point(time = 0))
        session.stop()
        session.start(253_402_300_800_000)
        session.offer(point(time = 253_402_300_799_999))
        session.start(253_402_300_799_999)
        session.offer(point(time = 253_402_300_799_999))
        session.close()
        assertEquals(listOf(idle, started, one, stopped, started, one, stopped), told())
        val files = listOf("19700101T000000Z-0001.track", "99991231T235959Z-0001.track")
        assertEquals(files, names())
    }

    @Test
    fun aStartDuringARecordingChangesNothing() {
        val session = session()
        session.start(START)
        session.offer(point())
        session.start(START + 5_000)
        // A second recording, started 5 s later, would reject this point as before its start.
        session.offer(point(time = START + 1_000))
        session.close()
        assertEquals(listOf(idle, started, one, "RECORDING 2 0 1 0", "STOPPED 2 0 1 0"), told())
        assertEquals(listOf(first), names())
        assertEquals(1, done.count { it.first == "open" }, "the files opened in $done")
    }

    @Test
    fun aPointOrAStopGivenToASessionThatDoesNotRecordChangesNothing() {
        File(directory, first).writeText(lines(listOf(point())))
        val session = session()
        session.offer(point(time = START + 1_000))
        session.stop()
        session.start(START + 60_000)
        session.offer(point(time = START + 60_000, accuracy = null))
        session.stop()
        session.offer(point(time = START + 61_000))
        session.stop()
        session.close()
        // The last recording is the one that has just finished, even without a kept point.
        val steps = listOf("STOPPED 1 0 0 null", started, "RECORDING 0 0 0 1", "STOPPED 0 0 0 1")
        assertEquals(steps, told())
        assertEquals(listOf(first), names())
        assertEquals(lines(listOf(point())), text(first), "the file of the recording before")
    }

    @Test
    fun aCallThatChangesNothingLeavesTheSessionItsThread() {
        val session = session()
        session.offer(point())
        session.stop()
        session.start(-1)
        session.start(START)
        session.close()
        assertEquals(listOf(idle, started, "STOPPED 0 0 0 0"), told())
        assertEquals(1, done.map { it.second }.toSet().size, "the threads of $done")
    }

    @Test
    fun theSessionOfTheAppNeverWritesOnAFileThatExists() {
        val session =
            RecordingSession(directory) { status ->
                publish(status)
                // The file comes from elsewhere once the recording has started: not its own.
                if (told().last() == started) File(directory, first).writeText("another\n")
            }
        session.start(START)
        session.offer(point())
        session.close()
        assertEquals(listOf(idle, started, "FAILED 0 0 0 0"), told())
        assertEquals(listOf(first), names())
        assertEquals("another\n", text(first), "the file that was there")
    }
}
