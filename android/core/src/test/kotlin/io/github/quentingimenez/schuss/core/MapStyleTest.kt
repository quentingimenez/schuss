package io.github.quentingimenez.schuss.core

import io.kotest.property.Arb
import io.kotest.property.arbitrary.boolean
import io.kotest.property.arbitrary.enum
import io.kotest.property.arbitrary.int
import io.kotest.property.arbitrary.list
import io.kotest.property.arbitrary.map
import io.kotest.property.arbitrary.string
import io.kotest.property.checkAll
import kotlinx.coroutines.runBlocking
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows
import org.junit.jupiter.api.fail
import java.io.FileNotFoundException
import java.io.IOException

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

    /** A text of any code points of Unicode, a half of a surrogate pair alone among them. */
    private val anyText =
        Arb.list(Arb.int(Character.MIN_CODE_POINT..Character.MAX_CODE_POINT), 0..16).map { points ->
            buildString { points.forEach(::appendCodePoint) }
        }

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
        // Beyond ASCII: a letter of French, the first and the last control characters, a line
        // separator that JavaScript reads as a line end, and a character of two UTF-16 units.
        for (glyphs in listOf("é", "\u0000", "\u001F", "\u2028", "\uD83C\uDFBF")) {
            assertOnlyTheGlyphsChange(style, glyphs)
        }
        runBlocking {
            checkAll(Arb.string()) { glyphs -> assertOnlyTheGlyphsChange(style, glyphs) }
            checkAll(anyText) { glyphs -> assertOnlyTheGlyphsChange(style, glyphs) }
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
    fun theStyleToLoadIsTheOneReadWithTheGlyphsOfTheApp() {
        for (file in files) {
            val loaded = styleToLoad { contract(file) } ?: fail("$file gives no style to load")
            assertEquals(GLYPHS, json(loaded)["glyphs"], file)
            assertEquals(rest(json(contract(file))), rest(json(loaded)), file)
        }
    }

    @Test
    fun aFileThatCannotBeReadOrHoldsNoStyleGivesNoStyleToLoad() {
        assertNull(styleToLoad { throw FileNotFoundException("givre-light.json") })
        assertNull(styleToLoad { throw IOException("the assets of the app are closed") })
        for (text in listOf("", "{", "[]", "8", """{"a":1,"a":2}""", """{"layers":oops}""")) {
            assertNull(styleToLoad { text }, text)
        }
    }

    @Test
    fun whatElseGoesWrongWhileReadingAStyleIsNoFailureOfTheMap() {
        // A fault of the app is not hidden behind the text of a map that failed.
        assertThrows<IllegalStateException> { styleToLoad { error("a fault of the app") } }
    }

    @Test
    fun aTextThatIsNoStyleIsRefused() {
        // Cut short, another value than an object, and an object with something after it.
        for (text in listOf("", "{", "[]", "\"glyphs\"", "8", "null", "{}{}", "{}]")) {
            assertThrows<IllegalArgumentException>(text) { withGlyphs(text, GLYPHS) }
        }
    }

    @Test
    fun theSmallestStyleTakesTheGlyphsOfTheAppAlone() {
        assertEquals(mapOf("glyphs" to GLYPHS), json(withGlyphs("{}", GLYPHS)))
    }

    @Test
    fun aValueWithoutQuotesThatIsNoNumberNorTrueFalseOrNullIsRefused() {
        // A word, the words of JSON in another spelling, and what looks like a number.
        val values = listOf("oops", "NaN", "TRUE", "nul", "01", "1.", ".5", "+1", "1e", "0x10", "-")
        for (value in values) {
            val texts =
                listOf(
                    """{"version":8,"layers":$value}""",
                    """{"a":{"b":$value}}""",
                    """{"a":[1,$value]}""",
                )
            for (text in texts) {
                assertThrows<IllegalArgumentException>(text) { withGlyphs(text, GLYPHS) }
            }
        }
    }

    @Test
    fun theNumbersTheWordsAndTheStringsOfJsonKeepTheirSpelling() {
        val numbers = "[0,-0,10,-1.5,0.5,1e5,1E+2,2e-3]"
        val strings = """{"a":"oops","b":"01","c":"NaN","d":"null"}"""
        assertOnlyTheGlyphsChange(
            """{"numbers":$numbers,"words":[true,false,null],"strings":$strings}""",
            GLYPHS,
        )
    }

    @Test
    fun aKeyThatComesTwiceInAnObjectIsRefused() {
        val texts =
            listOf(
                """{"glyphs":"a","glyphs":"b"}""",
                """{"a":1,"b":2,"a":3}""",
                """{"a":{"b":1,"b":2}}""",
                """{"a":[{"b":1,"b":2}]}""",
                // On both sides of an array and of an object, which close before the second.
                """{"a":1,"b":[],"a":2}""",
                """{"a":1,"b":{},"a":2}""",
                // The same key in two spellings, and with blanks before its colon.
                """{"a":1,"\u0061":2}""",
                "{\"a\" :1,\"a\"\n:2}",
            )
        for (text in texts) {
            assertThrows<IllegalArgumentException>(text) { withGlyphs(text, GLYPHS) }
        }
    }

    @Test
    fun theSameKeyInTwoObjectsOrInAStringIsNoKeyThatComesTwice() {
        // In an object and in its parent, in two objects of an object and of an array.
        val objects = """"a":{"x":1},"x":2,"b":{"x":3},"c":[{"x":4},{"x":5}]"""
        // In a string that is no key, which may hold what closes a string, an object or an array.
        val strings = """"d":"x","e":["a","a"],"f":"\"a\":","g":"}{][","h":"\\","a\"":6,"i":"a\\""""
        assertOnlyTheGlyphsChange("{$objects,$strings}", GLYPHS)
    }
}
