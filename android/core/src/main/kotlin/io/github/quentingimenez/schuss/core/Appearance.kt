package io.github.quentingimenez.schuss.core

/** The themes of the identity (docs/identite.md), by the token the web stores. */
enum class Theme(
    val token: String,
) {
    GIVRE("givre"),
    POUDREUSE("poudreuse"),
}

/** The schemes of a theme, by the token the web stores. */
enum class Scheme(
    val token: String,
) {
    LIGHT("light"),
    DARK("dark"),
}

/** One of the four palettes of design/dist: a theme in a scheme. */
class Appearance(
    val theme: Theme,
    val scheme: Scheme,
)

/**
 * The appearance from the stored preference, [theme] and [scheme] as tokens (null when nothing is
 * stored), and the dark mode of the system. A field that names no theme or scheme is ignored on
 * its own: Givre, and the scheme of the system, by default.
 */
fun appearance(
    theme: String?,
    scheme: String?,
    systemDark: Boolean,
): Appearance {
    var chosenTheme = Theme.GIVRE
    for (candidate in Theme.entries) {
        if (candidate.token == theme) {
            chosenTheme = candidate
        }
    }
    var chosenScheme = if (systemDark) Scheme.DARK else Scheme.LIGHT
    for (candidate in Scheme.entries) {
        if (candidate.token == scheme) {
            chosenScheme = candidate
        }
    }
    return Appearance(chosenTheme, chosenScheme)
}
