package io.github.quentingimenez.schuss.core

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * Where MapLibre finds the glyphs of the app: in its assets, at the path that the styles of
 * style/dist name, never on the network.
 */
const val GLYPHS = "asset://glyphs/{fontstack}/{range}.pbf"

/** What the credit of the map opens: the licence that the sources of the styles credit. */
const val LICENCE = "https://www.openstreetmap.org/copyright"

/** The file of style/dist that draws the map in [appearance]. */
fun styleFile(appearance: Appearance): String =
    "${appearance.theme.token}-${appearance.scheme.token}.json"

/**
 * [style], the text of a style of style/dist, with [glyphs] as the address of its glyphs
 * (docs/decisions/0016-style-de-carte.md). Nothing else of the style changes. A text that is no
 * style is refused with an [IllegalArgumentException]. The style is written by `toString`, which
 * keeps each number as the style spells it.
 */
fun withGlyphs(
    style: String,
    glyphs: String,
): String {
    val root = Json.parseToJsonElement(style)
    if (root !is JsonObject) {
        throw IllegalArgumentException("a style is a JSON object")
    }
    return JsonObject(root + ("glyphs" to JsonPrimitive(glyphs))).toString()
}
