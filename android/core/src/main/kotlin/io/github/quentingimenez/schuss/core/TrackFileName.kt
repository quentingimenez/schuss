package io.github.quentingimenez.schuss.core

import java.time.DateTimeException
import java.time.Instant
import java.time.ZoneOffset
import java.time.chrono.IsoChronology
import java.time.format.DateTimeFormatter
import java.time.format.ResolverStyle
import java.util.Locale

/** A `<début>`: UTC, the ISO calendar, ASCII digits, and only an instant that exists. */
private val STEM: DateTimeFormatter =
    DateTimeFormatter
        .ofPattern("uuuuMMdd'T'HHmmss'Z'", Locale.ROOT)
        .withChronology(IsoChronology.INSTANCE)
        .withZone(ZoneOffset.UTC)
        .withResolverStyle(ResolverStyle.STRICT)

/** A name: a `<début>`, then a number from 0001, with no zero too many, of nine digits at most. */
private val NAME = Regex("([0-9]{8}T[0-9]{6}Z)-(?!0000)(0[0-9]{3}|[1-9][0-9]{3,8})\\.track")

/**
 * The `<début>` and the number of [name] when the app could have written this name of a file:
 * null for any other name, which counts neither for the collision nor for the reading.
 */
internal fun trackFileParts(name: String): Pair<String, Int>? {
    val groups = (NAME.matchEntire(name) ?: return null).groupValues
    return try {
        val second = Instant.from(STEM.parse(groups[1])).epochSecond
        if (second >= 0) groups[1] to groups[2].toInt() else null
    } catch (_: DateTimeException) {
        null
    }
}

/**
 * The `<début>` of the files of a recording started at [start] (docs/specs/enregistrement.md,
 * « Les fichiers »): the start cut to the second, as `20261224T093000Z`, in UTC, in the Gregorian
 * calendar and with ASCII digits, whatever the device. It is taken as soon as one of [taken], the
 * names of the files of the directory, carries it, whatever its number: it then moves forward
 * second by second to a free one. A name that [trackFileName] could not have given takes
 * nothing: its number is below 1, has fewer than four digits or a zero too many, or its start
 * is not a real instant within the bounds of a time. Null when [start] is out of these bounds,
 * or beyond `99991231T235959Z`: there is no name, and the recording does not start.
 */
fun recordingStem(
    start: Long,
    taken: Set<String>,
): String? {
    // Beyond the last second of 9999, the loop gives no name either.
    if (start < 0) return null
    val stems = HashSet<String>()
    for (name in taken) {
        trackFileParts(name)?.let { stems.add(it.first) }
    }
    var second = start / 1000
    while (second <= LAST_TIME / 1000) {
        val stem = STEM.format(Instant.ofEpochSecond(second))
        if (stem !in stems) return stem
        second++
    }
    return null
}

/**
 * The name of the file [number] of the recording [stem]: `<stem>-<number>.track`, the number from
 * 1 and on four digits at least.
 */
internal fun trackFileName(
    stem: String,
    number: Int,
): String = "$stem-${number.toString().padStart(4, '0')}.track"
