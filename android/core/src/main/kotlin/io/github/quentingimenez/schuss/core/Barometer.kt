package io.github.quentingimenez.schuss.core

/**
 * The states of the barometer on Android (docs/specs/enregistrement.md, « Le baromètre »). The
 * spec has a fourth one, the access to motion refused: it is of iOS only, and Android never
 * reaches it, so this type does not have it.
 */
enum class BarometerState {
    ABSENT,
    WAITING,
    MEASURED,
}

/** The barometer of a device, [present] or not, and its last valid measure. */
class Barometer(
    private val present: Boolean,
) {
    private var last: Double? = null

    /**
     * A measure of the sensor, in hectopascals. It is valid when it is finite, from 300 to
     * 1 100 hPa, bounds included: it is then the last valid measure. Any other one changes nothing.
     */
    fun measure(pressure: Double) {
        if (pressure in 300.0..1100.0) last = pressure
    }

    /**
     * The order of the spec decides: absent without a barometer, whatever was measured; then
     * measured once a valid measure has come; waiting before.
     */
    val state: BarometerState
        get() =
            when {
                !present -> BarometerState.ABSENT
                last == null -> BarometerState.WAITING
                else -> BarometerState.MEASURED
            }

    /**
     * The last valid measure as the screen shows it, in whole hectopascals, rounded to the
     * nearest and half up: `floor(p + 0.5)`. Only the measured state has one: null when the
     * barometer is absent or waiting.
     */
    val displayed: Int?
        get() {
            val pressure = last
            return if (present && pressure != null) Math.floor(pressure + 0.5).toInt() else null
        }
}
