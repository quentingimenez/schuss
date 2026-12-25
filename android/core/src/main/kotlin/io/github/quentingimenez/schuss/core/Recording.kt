package io.github.quentingimenez.schuss.core

import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.io.OutputStream

/** The points of a file: 10 minutes at a point a second. */
private const val POINTS_PER_FILE = 600

/**
 * Starts a recording (docs/specs/enregistrement.md, « L'enregistrement ») at [start], the clock
 * of the device in milliseconds since 1970 UTC. Its files go to [directory], under the first free
 * name of [recordingStem]: null when there is none, and nothing starts. [start] stays as it is
 * when the name moves forward. It writes no file yet: the first one comes with the first kept
 * point, in [directory], made by then when it is missing. [open] opens a new file for writing: a
 * test gives one that fails.
 */
fun startRecording(
    start: Long,
    directory: File,
    open: (File) -> OutputStream = { FileOutputStream(it) },
): Recording? {
    val stem = recordingStem(start, directory.list().orEmpty().toSet()) ?: return null
    return Recording(TrackFilter(start), directory, stem, open)
}

/** A recording: its filter, its files of 600 points at most, and its summary. */
class Recording internal constructor(
    private val filter: TrackFilter,
    private val directory: File,
    private val stem: String,
    private val open: (File) -> OutputStream,
) {
    private val tally = SummaryTally()
    private var rejected = 0
    private var file: OutputStream? = null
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
     * already, the recording stops and the point counts nowhere. Once the recording is over, by
     * [stop] or by a write that failed, a point changes nothing. It never throws.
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
        }
    }

    /** Stops the recording and closes its file. It never throws. */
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
            true
        } catch (_: IOException) {
            false
        }

    /** Closes the file, makes the directory if it is missing, and opens the next file. */
    private fun next(): OutputStream {
        file?.close()
        file = null
        directory.mkdirs()
        val next = File(directory, trackFileName(stem, tally.points / POINTS_PER_FILE + 1))
        // A file that exists is never opened for writing: nothing is written on it.
        if (next.exists()) throw IOException("the file exists already")
        return open(next).also { file = it }
    }
}
