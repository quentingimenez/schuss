package io.github.quentingimenez.schuss.core

import io.kotest.property.Arb
import io.kotest.property.arbitrary.boolean
import io.kotest.property.arbitrary.enum
import io.kotest.property.arbitrary.string
import io.kotest.property.checkAll
import kotlinx.coroutines.runBlocking
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows
import org.junit.jupiter.api.fail

/**
 * The style of the map: the file of style/dist of each appearance, and its glyphs, the only field
 * the app rewrites. The styles are those of the contract, read on the classpath, never copied.
 */
class MapStyleTest {
    /** The styles of style/dist (docs/decisions/0016-style-de-carte.md). */
    private val files =
        listOf(
            "givre-light.json",
            "givre-dark.json",
            "poudreuse-light.json",
            "poudreuse-dark.json",
        )

    private fun contract(file: String): String {
        val style = javaClass.getResource("/$file") ?: fail("style/dist has no $file")
        return style.readText()
    }

    /** The members of the JSON object [text] (Json.kt). */
    private fun json(text: String): Map<*, *> = readJson(text) as Map<*, *>

    /** The theme and the scheme that the style of [appearance] says it draws. */
    private fun drawn(appearance: Appearance): String {
        val metadata = json(contract(styleFile(appearance)))["metadata"] as Map<*, *>
        return "${metadata["schuss:theme"]} ${metadata["schuss:scheme"]}"
    }

    /** [style] without the glyphs of its root: what the rewriting leaves as it is. */
    private fun rest(style: Map<*, *>): Map<*, *> = style.filterKeys { it != "glyphs" }

    /** Checks that [style] with [glyphs] has them at its root, and nothing else changed. */
    private fun assertOnlyTheGlyphsChange(
        style: String,
        glyphs: String,
    ) {
        val rewritten = json(withGlyphs(style, glyphs))
        assertEquals(glyphs, rewritten["glyphs"], "the glyphs of the root")
        assertEquals(rest(json(style)), rest(rewritten), "the rest of the style, with $glyphs")
    }

    /** Every address that [style] gives MapLibre to fetch: glyphs, sprite, sources. */
    private fun fetched(style: Map<*, *>): List<Any> {
        val addresses = mutableListOf(style["glyphs"], style["sprite"])
        for (source in (style["sources"] as Map<*, *>).values) {
            val fields = source as Map<*, *>
            addresses.addAll(listOf(fields["url"], fields["urls"], fields["tiles"]))
            addresses.add(fields["data"].takeUnless { it is Map<*, *> })
        }
        return addresses.filterNotNull()
    }

    @Test
    fun eachAppearanceIsDrawnByTheStyleOfItsThemeInItsScheme() {
        assertEquals("givre light", drawn(Appearance(Theme.GIVRE, Scheme.LIGHT)))
        assertEquals("givre dark", drawn(Appearance(Theme.GIVRE, Scheme.DARK)))
        assertEquals("poudreuse light", drawn(Appearance(Theme.POUDREUSE, Scheme.LIGHT)))
        assertEquals("poudreuse dark", drawn(Appearance(Theme.POUDREUSE, Scheme.DARK)))
    }

    @Test
    fun withNothingStoredTheMapFollowsTheSchemeOfTheDevice() {
        assertEquals("givre light", drawn(appearance(null, null, systemDark = false)))
        assertEquals("givre dark", drawn(appearance(null, null, systemDark = true)))
        assertEquals("givre dark", drawn(appearance("aurore", "night", systemDark = true)))
    }

    @Test
    fun aStoredPaletteKeepsItsStyleWhateverTheDevice() {
        runBlocking {
            checkAll(Arb.enum<Theme>(), Arb.enum<Scheme>(), Arb.boolean()) { theme, scheme, dark ->
                val stored = appearance(theme.token, scheme.token, dark)
                assertEquals(theme.token + " " + scheme.token, drawn(stored))
                assertEquals(styleFile(Appearance(theme, scheme)), styleFile(stored))
            }
        }
    }

    @Test
    fun theGlyphsOfTheAppAreThoseTheStylesNameInItsAssets() {
        for (file in files) {
            assertEquals("asset://${json(contract(file))["glyphs"]}", GLYPHS, file)
        }
    }

    @Test
    fun eachStyleTakesTheGlyphsOfTheAppAndKeepsTheRest() {
        for (file in files) {
            assertOnlyTheGlyphsChange(contract(file), GLYPHS)
        }
    }

    @Test
    fun theStyleTheAppLoadsAsksTheNetworkForNothing() {
        for (file in files) {
            val style = json(withGlyphs(contract(file), GLYPHS))
            // Its glyphs, in the assets, and nothing else: no sprite, no tile, no source to fetch.
            assertEquals("asset", GLYPHS.substringBefore("://"), file)
            assertEquals(listOf<Any>(GLYPHS), fetched(style), file)
            // Its sources stay empty: the core fills them in wave 2.
            val sources = style["sources"] as Map<*, *>
            assertEquals(setOf("runs", "lifts", "stations", "pois"), sources.keys, file)
            for ((name, source) in sources) {
                val data = (source as Map<*, *>)["data"] as Map<*, *>
                assertEquals(emptyList<Any>(), data["features"], "$file: $name")
            }
        }
    }

    @Test
    fun theCreditOpensTheLicenceThatEachSourceOfTheStylesCredits() {
        val link = Regex("""href="([^"]*)"""")
        for (file in files) {
            for ((name, source) in json(contract(file))["sources"] as Map<*, *>) {
                val credit = "${(source as Map<*, *>)["attribution"]}"
                val licences = link.findAll(credit).map { it.groupValues[1] }
                assertEquals(listOf(LICENCE), licences.toList(), "$file: $name")
            }
        }
    }

    @Test
    fun onlyTheGlyphsOfTheRootChange() {
        // The same key and the same address elsewhere, in the metadata and in a layer, stay.
        val relative = "glyphs/{fontstack}/{range}.pbf"
        val elsewhere = """{"glyphs":"$relative","note":"\"glyphs\": \"$relative\""}"""
        val layers = """[{"id":"glyphs","type":"background","metadata":$elsewhere}]"""
        assertOnlyTheGlyphsChange(
            """{"version":8,"metadata":$elsewhere,"glyphs":"$relative","layers":$layers}""",
            "asset://fonts/{fontstack}/{range}.pbf",
        )
    }

    @Test
    fun aRemoteAddressOrNoGlyphsAtAllGiveTheGlyphsOfTheApp() {
        val remote = "https://demotiles.maplibre.org/font/{fontstack}/{range}.pbf"
        assertOnlyTheGlyphsChange("""{"version":8,"glyphs":"$remote","layers":[]}""", GLYPHS)
        assertOnlyTheGlyphsChange("""{"version":8,"sources":{},"layers":[]}""", GLYPHS)
    }

    @Test
    fun anAddressIsWrittenAsJsonWhateverItsCharacters() {
        val style = contract(files.first())
        // What JSON escapes, and what a replacement by a regular expression would read.
        assertOnlyTheGlyphsChange(style, "a\"b\\c\nd")
        assertOnlyTheGlyphsChange(style, "\$1\\1\${range}")
        assertOnlyTheGlyphsChange(style, "")
        runBlocking {
            checkAll(Arb.string()) { glyphs -> assertOnlyTheGlyphsChange(style, glyphs) }
        }
    }

    @Test
    fun theGlyphsAStyleAlreadyHasChangeNothing() {
        for (file in files) {
            val style = json(contract(file))
            assertEquals(style, json(withGlyphs(contract(file), "${style["glyphs"]}")), file)
        }
    }

    @Test
    fun aTextThatIsNoStyleIsRefused() {
        for (text in listOf("", "{", "[]", "\"glyphs\"")) {
            assertThrows<IllegalArgumentException>(text) { withGlyphs(text, GLYPHS) }
        }
    }
}
