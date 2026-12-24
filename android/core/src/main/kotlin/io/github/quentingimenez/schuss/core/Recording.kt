package io.github.quentingimenez.schuss.core

import java.io.ByteArrayOutputStream
import java.io.File
import java.io.OutputStream

/**
 * Starts a recording (docs/specs/enregistrement.md, « L'enregistrement ») at [start], the clock
 * of the device in milliseconds since 1970 UTC. Its files go to [directory], under the first free
 * name of [recordingStem]: null when there is none, and nothing starts. [start] stays as it is
 * when the name moves forward. It writes no file yet: the first one comes with the first kept
 * point, in [directory], made by then when it is missing. [open] opens a new file for writing: a
 * test gives one that fails. Skeleton: its default opens no file.
 */
fun startRecording(
    start: Long,
    directory: File,
    open: (File) -> OutputStream = { ByteArrayOutputStream() },
): Recording? = Recording() // Skeleton.

/** A recording: its filter, its files of 600 points at most, and its summary. */
class Recording internal constructor() {
    /** The summary kept up to date, with the rejected points. It stays after [stop]. */
    val summary: TrackSummary
        get() = TrackSummary(-1, -1, -1, -1) // Skeleton.

    /**
     * Whether a write has failed: the recording has then stopped, and the screen shows
     * `tracking.error.storage` until the next start.
     */
    val failed: Boolean
        get() = false // Skeleton.

    /**
     * Gives [point] to the filter. A kept point is one line at the end of the current file,
     * flushed to the system before the call returns, and it counts in the summary; a rejected
     * point only counts as rejected. When the write fails, or when the file to open exists
     * already, the recording stops and the point counts nowhere. Once the recording is over, by
     * [stop] or by a write that failed, a point changes nothing. It never throws.
     */
    fun offer(point: TrackPoint) {
        // Skeleton.
    }

    /** Stops the recording and closes its file. It never throws. */
    fun stop() {
        // Skeleton.
    }
}
