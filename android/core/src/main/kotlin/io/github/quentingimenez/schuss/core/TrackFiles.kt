package io.github.quentingimenez.schuss.core

import java.io.File
import java.io.IOException
import java.util.TreeMap

/**
 * The line of [point] in a file, without its line feed. It writes any point with finite values,
 * even one that the filter rejects. An altitude that is not finite is absent, as in a point.
 */
fun encodePoint(point: TrackPoint): String {
    val altitude = point.altitude?.takeIf { it.isFinite() }
    val fields = listOf(point.time, point.latitude, point.longitude, altitude, point.accuracy)
    return fields.joinToString(",") { if (it == null) "" else it.toString() }
}

/**
 * The point of [line], a line without its line feed: null unless it is, character for character,
 * the line that [encodePoint] writes for a point that passes rules 1 to 3.
 */
internal fun decodePoint(line: String): TrackPoint? {
    val fields = line.split(',')
    if (fields.size != 5) return null
    val time = fields[0].toLongOrNull() ?: return null
    val latitude = fields[1].toDoubleOrNull() ?: return null
    val longitude = fields[2].toDoubleOrNull() ?: return null
    val altitude = fields[3].toDoubleOrNull()
    val point = TrackPoint(time, latitude, longitude, altitude, fields[4].toDoubleOrNull())
    return if (encodePoint(point) == line && brokenRule(point) == null) point else null
}

/**
 * The points of the last recording of [directory], the one with the greatest `<début>`: its files
 * in the order of their numbers, compared as numbers. A line that does not give a point that
 * passes rules 1 to 3 is ignored, a carriage return before its line feed included, and so is the
 * last line of a file without its line feed. Rules 4 to 6 are not applied again. A file whose
 * name the app could not have written is ignored (see [recordingStem]). Null without a last
 * recording: [directory] is absent, or no file in it has such a name. No [IOException] comes out
 * of it: a file that does not read has no line. Nothing else in it throws for what a name or a
 * line holds; a file too large for the memory is an error that it does not catch.
 */
fun readLastRecording(directory: File): List<TrackPoint>? {
    // The names of the files of each recording, by its `<début>` then by their numbers.
    val recordings = TreeMap<String, TreeMap<Int, String>>()
    for (name in directory.list().orEmpty()) {
        val (stem, number) = trackFileParts(name) ?: continue
        recordings.computeIfAbsent(stem) { TreeMap() }[number] = name
    }
    val last = recordings.lastEntry() ?: return null
    val points = ArrayList<TrackPoint>()
    for (name in last.value.values) {
        // A file that does not read, a directory of that name for one, has no line.
        val text =
            try {
                File(directory, name).readText(Charsets.ISO_8859_1)
            } catch (_: IOException) {
                ""
            }
        // What follows the last line feed is a line that may be cut.
        for (line in text.substringBeforeLast('\n', "").split('\n')) {
            decodePoint(line)?.let { points.add(it) }
        }
    }
    return points
}
