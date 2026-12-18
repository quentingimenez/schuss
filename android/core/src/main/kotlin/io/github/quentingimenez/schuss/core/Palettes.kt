package io.github.quentingimenez.schuss.core

/**
 * The four palettes of design/dist, one per theme and scheme. [P] is the type of a palette in the
 * app (`SchussPalette` on Android), which core does not know.
 */
class Palettes<P>(
    private val givreLight: P,
    private val givreDark: P,
    private val poudreuseLight: P,
    private val poudreuseDark: P,
) {
    /** The palette that [appearance] names. */
    fun of(appearance: Appearance): P {
        val dark = appearance.scheme == Scheme.DARK
        if (appearance.theme == Theme.GIVRE) {
            return if (dark) givreDark else givreLight
        }
        return if (dark) poudreuseDark else poudreuseLight
    }
}
