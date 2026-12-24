package io.github.quentingimenez.schuss.core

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
): String? = "" // Skeleton.

/**
 * The name of the file [number] of the recording [stem]: `<stem>-<number>.track`, the number from
 * 1 and on four digits at least.
 */
fun trackFileName(
    stem: String,
    number: Int,
): String = "" // Skeleton.
