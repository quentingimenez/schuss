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

/** The last millisecond of the year 9999: the upper bound of a time. */
internal const val LAST_TIME = 253_402_300_799_999L

/** The first of rules 1 to 3 that [point] breaks, null when it passes them: a file read too. */
internal fun brokenRule(point: TrackPoint): Rejection? =
    when {
        point.time !in 0L..LAST_TIME -> Rejection.INVALID_TIME
        point.latitude !in -90.0..90.0 -> Rejection.INVALID_POSITION
        point.longitude !in -180.0..180.0 -> Rejection.INVALID_POSITION
        point.accuracy == null || point.accuracy !in 0.0..50.0 -> Rejection.INACCURATE
        else -> null
    }

/** Rule 6: these metres in [milliseconds] make 60 metres per second at most. */
internal fun Double.isWithinSpeed(milliseconds: Long): Boolean = this * 1000 <= 60.0 * milliseconds

/**
 * The filter of one recording (docs/specs/enregistrement.md, « Le filtre »), started at [start],
 * the clock of the device in milliseconds since 1970 UTC. It remembers the last kept point.
 */
class TrackFilter(
    private val start: Long,
) {
    private var last: TrackPoint? = null

    /**
     * Null when [point] is kept: it is then the last kept point. Otherwise the rejection of the
     * first rule it breaks, and nothing changes.
     */
    fun offer(point: TrackPoint): Rejection? {
        val kept = last
        val rejection =
            brokenRule(point) ?: when {
                point.time < start -> Rejection.BEFORE_START
                kept == null -> null
                point.time <= kept.time -> Rejection.NOT_AFTER
                distanceMetres(kept.latitude, kept.longitude, point.latitude, point.longitude)
                    .isWithinSpeed(point.time - kept.time) -> null
                else -> Rejection.TOO_FAST
            }
        if (rejection == null) last = point
        return rejection
    }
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
): Double {
    val from = Math.toRadians(fromLatitude)
    val to = Math.toRadians(toLatitude)
    val rise = Math.sin((to - from) / 2)
    val run = Math.sin(Math.toRadians(toLongitude - fromLongitude) / 2)
    val haversine = rise * rise + Math.cos(from) * Math.cos(to) * run * run
    return 2 * 6_371_008.8 * Math.asin(Math.sqrt(haversine))
}
