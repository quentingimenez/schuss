package io.github.quentingimenez.schuss.core

/**
 * A position of a recording (docs/specs/enregistrement.md, « Un point »). [time] is the time of
 * the fix, in milliseconds since 1970 UTC. [latitude] and [longitude] are WGS 84 degrees.
 * [altitude] is in metres above the WGS 84 ellipsoid and [accuracy] is the horizontal radius in
 * metres: each is null when absent, and a value that is not finite counts as absent.
 */
class TrackPoint(
    val time: Long,
    val latitude: Double,
    val longitude: Double,
    val altitude: Double?,
    val accuracy: Double?,
)

/**
 * The point of a fix of the system (« Du système au point »), from the raw values of an
 * `android.location.Location`. The accuracy, a float, widens to a double without rounding. An
 * altitude or an accuracy that the fix does not have, or that is not finite, is absent. It
 * rejects nothing: the filter does.
 */
fun pointFromLocation(
    time: Long,
    latitude: Double,
    longitude: Double,
    hasAltitude: Boolean,
    altitude: Double,
    hasAccuracy: Boolean,
    accuracy: Float,
): TrackPoint {
    val height = altitude.takeIf { hasAltitude && it.isFinite() }
    val radius = accuracy.takeIf { hasAccuracy && it.isFinite() }?.toDouble()
    return TrackPoint(time, latitude, longitude, height, radius)
}
