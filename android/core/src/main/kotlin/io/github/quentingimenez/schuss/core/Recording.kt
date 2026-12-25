package io.github.quentingimenez.schuss.core

import java.io.File
import java.io.IOException
import java.io.OutputStream
import java.nio.file.Files
import java.nio.file.InvalidPathException
import java.nio.file.StandardOpenOption

/** The points of a file: 10 minutes at a point a second. */
private const val POINTS_PER_FILE = 600

/**
 * Starts a recording (docs/specs/enregistrement.md, « L'enregistrement ») at [start], the clock
 * of the device in milliseconds since 1970 UTC. Its files go to [directory], under the first free
 * name of [recordingStem]: null when there is none, and nothing starts. [start] stays as it is
 * when the name moves forward. It writes no file yet: the first one comes with the first kept
 * point, in [directory], made by then when it is missing. Each file is made as it opens, or the
 * opening fails when its name is there already: no file that exists is ever opened for writing.
 * One thread makes every call of a recording (see [Recording]).
 */
internal fun startRecording(
    start: Long,
    directory: File,
): Recording? = startRecording(start, directory, ::newFile)

/** Makes [file] and opens it for writing: it fails when its name is there already. */
internal fun newFile(file: File): OutputStream =
    Files.newOutputStream(file.toPath(), StandardOpenOption.CREATE_NEW)

/**
 * The same with another [open], for the tests of this module alone: one that fails. [open] makes
 * a new file and opens it for writing, or fails when its name is there already. One that opened
 * a file that exists would write on it, then delete it with a first write that fails: the app
 * cannot give one.
 */
internal fun startRecording(
    start: Long,
    directory: File,
    open: (File) -> OutputStream,
): Recording? {
    val stem = recordingStem(start, directory.list().orEmpty().toSet()) ?: return null
    return Recording(TrackFilter(start), directory, stem, open)
}

/**
 * A recording: its filter, its files of 600 points at most, and its summary.
 *
 * It has no lock: one thread makes every call, [offer], [stop], and the readings of [summary] and
 * of [failed]. A [stop] while another thread is in [offer] could write to a closed file, and show
 * a write that failed after a stop that went well.
 */
class Recording internal constructor(
    private val filter: TrackFilter,
    private val directory: File,
    private val stem: String,
    private val open: (File) -> OutputStream,
) {
    private val tally = SummaryTally()
    private var rejected = 0
    private var file: OutputStream? = null

    /** The file that this recording has just made, as long as it holds no point. */
    private var empty: File? = null
    private var over = false

    /** The summary kept up to date, with the rejected points. It stays after [stop]. */
    val summary: TrackSummary
        get() = tally.summary(rejected)

    /**
     * Whether a write has failed: the recording has then stopped, and the screen shows
     * `tracking.error.storage` until the next start.
     */
    var failed = false
        private set

    /**
     * Gives [point] to the filter. A kept point is one line at the end of the current file,
     * flushed to the system before the call returns, and it counts in the summary; a rejected
     * point only counts as rejected. When the write fails, or when the file to open exists
     * already, the recording stops and the point counts nowhere. A file made for this point then
     * holds none, whatever its bytes, as long as its whole line is not written and flushed: it
     * is deleted, and it is a write that failed whether it deletes or not. No other file is, and
     * the directory stays. Once the recording is over, by [stop] or by a write that failed, a
     * point changes nothing. No failure of the file system comes out of it, neither an
     * [IOException] nor a path that is none, and nothing else in it throws.
     */
    fun offer(point: TrackPoint) {
        if (over) return
        if (filter.offer(point) != null) {
            rejected++
        } else if (write(point)) {
            tally.add(point.time)
        } else {
            failed = true
            stop()
            empty?.delete()
        }
    }

    /** Stops the recording and closes its file. No [IOException] comes out of it. */
    fun stop() {
        over = true
        try {
            file?.close()
        } catch (_: IOException) {
            // Each line was flushed when it was written: nothing is lost.
        }
        file = null
    }

    /** Writes the line of [point] and flushes it. False when it fails, or when no file opens. */
    private fun write(point: TrackPoint): Boolean =
        try {
            val out = file.takeIf { tally.points % POINTS_PER_FILE != 0 } ?: next()
            out.write("${encodePoint(point)}\n".encodeToByteArray())
            out.flush()
            empty = null
            true
        } catch (_: IOException) {
            false
        } catch (_: InvalidPathException) {
            // The directory has a name that no path holds: no file opens.
            false
        }

    /** Closes the file, makes the directory if it is missing, and opens the next file. */
    private fun next(): OutputStream {
        file?.close()
        file = null
        directory.mkdirs()
        val next = File(directory, trackFileName(stem, tally.points / POINTS_PER_FILE + 1))
        return open(next).also {
            file = it
            empty = next
        }
    }
}
