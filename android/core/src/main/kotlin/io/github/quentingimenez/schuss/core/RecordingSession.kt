package io.github.quentingimenez.schuss.core

import java.io.File
import java.io.IOException
import java.io.OutputStream

/** Where the recording of a session is, for the screen. */
enum class RecordingState {
    /** No recording runs: none has started yet, or the last one was stopped. */
    STOPPED,

    /** A recording runs: the screen shows `tracking.recording`. */
    RECORDING,

    /**
     * A write failed and the recording stopped: the screen shows `tracking.error.storage`, until
     * the next start.
     */
    FAILED,
}

/**
 * What a session publishes of its recording: a copy, which any thread reads. [summary] is the one
 * of the recording that runs, or of the last recording: the one that has just finished, with its
 * rejected points, or after a new launch the one of the files, read back. Null without any.
 */
class RecordingStatus(
    val state: RecordingState,
    val summary: TrackSummary?,
)

/**
 * The recordings of a launch of the app, in [directory], for its service (#32): a [Recording] has
 * no lock, so the session makes every call of it on one thread of its own, whatever the thread
 * that asks, and nothing else reads it. That thread gives [publish] a copy of the status after
 * each change, first the one of the last recording of the files.
 *
 * Not written yet: it does nothing.
 */
class RecordingSession internal constructor(
    private val directory: File,
    private val open: (File) -> OutputStream,
    private val publish: (RecordingStatus) -> Unit,
) : AutoCloseable {
    /** The session of the app: it makes each file as it opens it, never one that exists. */
    constructor(directory: File, publish: (RecordingStatus) -> Unit) :
        this(directory, { throw IOException("not written yet") }, publish)

    /**
     * Starts a recording at [start], the clock of the device in milliseconds since 1970 UTC. It
     * changes nothing while a recording runs, nor when [start] has no name of a file.
     */
    fun start(start: Long) = Unit

    /** Gives [point] to the recording that runs. It changes nothing without one. */
    fun offer(point: TrackPoint) = Unit

    /** Stops the recording that runs. It changes nothing without one: an error stays. */
    fun stop() = Unit

    /**
     * Stops the recording that runs, on the thread of the session, and ends that thread: all of
     * it is done when the call returns. A call after it changes nothing and throws nothing.
     */
    override fun close() = Unit
}
