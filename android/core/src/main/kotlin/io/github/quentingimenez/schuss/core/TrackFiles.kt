package io.github.quentingimenez.schuss.core

import java.io.File

/**
 * The line of [point] in a file, without its line feed. It writes any point with finite values,
 * even one that the filter rejects.
 */
fun encodePoint(point: TrackPoint): String = "" // Skeleton.

/**
 * The points of the last recording of [directory], the one with the greatest `<début>`: its files
 * in the order of their numbers, compared as numbers. A line that does not give a point that
 * passes rules 1 to 3 is ignored, a carriage return before its line feed included, and so is the
 * last line of a file without its line feed. Rules 4 to 6 are not applied again. A file whose
 * name the app could not have written is ignored (see [recordingStem]). Null without a last
 * recording: [directory] is absent, or no file in it has such a name. It never throws.
 */
fun readLastRecording(directory: File): List<TrackPoint>? =
    listOf(TrackPoint(-1, Double.NaN, Double.NaN, null, null)) // Skeleton.
