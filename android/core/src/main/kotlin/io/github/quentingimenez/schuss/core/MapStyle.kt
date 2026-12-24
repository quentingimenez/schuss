package io.github.quentingimenez.schuss.core

/**
 * Where MapLibre finds the glyphs of the app: in its assets, at the path that the styles of
 * style/dist name, never on the network.
 */
const val GLYPHS = ""

/** What the credit of the map opens: the licence that the sources of the styles credit. */
const val LICENCE = ""

/** The file of style/dist that draws the map in [appearance]. */
fun styleFile(appearance: Appearance): String = TODO()

/**
 * [style], the text of a style of style/dist, with [glyphs] as the address of its glyphs
 * (docs/decisions/0016-style-de-carte.md). Nothing else of the style changes. A text that is no
 * style is refused with an [IllegalArgumentException].
 */
fun withGlyphs(
    style: String,
    glyphs: String,
): String = TODO()
