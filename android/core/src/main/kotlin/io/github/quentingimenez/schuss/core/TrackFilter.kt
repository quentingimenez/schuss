package io.github.quentingimenez.schuss.core

/** Why the filter rejects a point: the first rule it breaks, in the order of the spec. */
enum class Rejection {
    INVALID_TIME,
    INVALID_POSITION,
    INACCURATE,
    BEFORE_START,
    NOT_AFTER,
    TOO_FAST,
}

/**
 * The filter of one recording (docs/specs/enregistrement.md, « Le filtre »), started at [start],
 * the clock of the device in milliseconds since 1970 UTC. It remembers the last kept point.
 */
class TrackFilter(
    private val start: Long,
) {
    /**
     * Null when [point] is kept: it is then the last kept point. Otherwise the rejection of the
     * first rule it breaks, and nothing changes.
     */
    fun offer(point: TrackPoint): Rejection? = Rejection.NOT_AFTER // Skeleton.
}

/**
 * The great-circle distance in metres between two positions in WGS 84 degrees, by the haversine
 * formula on a sphere of radius 6 371 008.8 m.
 */
fun distanceMetres(
    fromLatitude: Double,
    fromLongitude: Double,
    toLatitude: Double,
    toLongitude: Double,
): Double = -1.0 // Skeleton.
