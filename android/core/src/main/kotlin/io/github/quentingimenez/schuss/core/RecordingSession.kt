package io.github.quentingimenez.schuss.core

import java.io.File
import java.io.OutputStream
import java.util.concurrent.Executors
import java.util.concurrent.RejectedExecutionException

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
 * each change, first the one of the last recording of the files. [publish] runs on the thread of
 * the session: it waits for no one, never calls [close], and throws nothing.
 */
class RecordingSession internal constructor(
    private val directory: File,
    private val open: (File) -> OutputStream,
    private val publish: (RecordingStatus) -> Unit,
) : AutoCloseable {
    /** The thread of the session: one call after the other, in their order, until [close]. */
    private val thread = Executors.newSingleThreadExecutor()

    /** The recording that runs, which the thread of the session alone reads. */
    private var recording: Recording? = null

    /** Whether [close] has stopped the session: its thread alone reads it, and acts no more. */
    private var closed = false

    /** The session of the app: it makes each file as it opens it, never one that exists. */
    constructor(directory: File, publish: (RecordingStatus) -> Unit) :
        this(directory, ::newFile, publish)

    init {
        act {
            val last = readLastRecording(directory)?.let(::summaryOf)
            publish(RecordingStatus(RecordingState.STOPPED, last))
        }
    }

    /**
     * Starts a recording at [start], the clock of the device in milliseconds since 1970 UTC. It
     * changes nothing while a recording runs, nor when [start] has no name of a file.
     */
    fun start(start: Long) =
        act {
            if (recording == null) {
                recording = startRecording(start, directory, open)
                recording?.let { publish(RecordingStatus(RecordingState.RECORDING, it.summary)) }
            }
        }

    /** Gives [point] to the recording that runs. It changes nothing without one. */
    fun offer(point: TrackPoint) =
        act {
            recording?.let {
                it.offer(point)
                if (it.failed) {
                    end(RecordingState.FAILED)
                } else {
                    publish(RecordingStatus(RecordingState.RECORDING, it.summary))
                }
            }
        }

    /** Stops the recording that runs. It changes nothing without one: an error stays. */
    fun stop() = act { end(RecordingState.STOPPED) }

    /**
     * Stops the recording that runs, on the thread of the session, and ends that thread: all of
     * it is done when the call returns. What is asked of the session during that stop, or after
     * the close, changes nothing and throws nothing. What a [publish] of that stop throws comes
     * out of the close, as the cause of an `ExecutionException`, and the thread ends all the same.
     */
    override fun close() {
        // What the thread was asked for during its stop still comes to it, and it does none of it.
        val stop =
            Runnable {
                try {
                    end(RecordingState.STOPPED)
                } finally {
                    closed = true
                    thread.shutdown()
                }
            }
        try {
            thread.submit(stop).get()
        } catch (_: RejectedExecutionException) {
            // Closed already: its thread takes nothing more.
        }
    }

    /** Ends the recording that runs, when there is one, and publishes it in [state]. */
    private fun end(state: RecordingState) {
        recording?.let {
            it.stop()
            recording = null
            publish(RecordingStatus(state, it.summary))
        }
    }

    /** Has the thread of the session do [what] after the calls before it; nothing once closed. */
    private fun act(what: Runnable) {
        try {
            thread.execute { if (!closed) what.run() }
        } catch (_: RejectedExecutionException) {
            // Closed: a call changes nothing.
        }
    }
}
