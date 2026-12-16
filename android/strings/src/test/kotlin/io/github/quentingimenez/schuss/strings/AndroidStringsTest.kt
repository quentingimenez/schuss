package io.github.quentingimenez.schuss.strings

import io.kotest.property.Arb
import io.kotest.property.arbitrary.element
import io.kotest.property.arbitrary.list
import io.kotest.property.arbitrary.map
import io.kotest.property.checkAll
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNotEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Assertions.fail
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows
import org.w3c.dom.Element
import java.util.Locale
import javax.xml.parsers.DocumentBuilderFactory

class AndroidStringsTest {
    private fun document(vararg strings: String): String =
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n" +
            "<!-- Generated from strings/fr.json by android/strings: do not edit. -->\n" +
            "<resources xmlns:tools=\"http://schemas.android.com/tools\" " +
            "tools:ignore=\"UnusedResources\" tools:locale=\"fr\">\n" +
            strings.joinToString("") { "    $it\n" } +
            "</resources>\n"

    private fun json(vararg texts: Pair<String, String>): String =
        JsonObject(
            texts.associate {
                it.first to
                    JsonPrimitive(it.second)
            },
        ).toString()

    @Test
    fun eachTextBecomesAStringResourceInTheOrderOfTheFile() {
        assertEquals(
            document(
                "<string name=\"map_loading\">\"Chargement de la carte…\"</string>",
                "<string name=\"app_name\">\"Schuss\"</string>",
            ),
            androidStrings(
                json("map.loading" to "Chargement de la carte…", "app.name" to "Schuss"),
            ),
        )
    }

    @Test
    fun noTextGivesNoStringResource() {
        assertEquals(document(), androidStrings("{}"))
    }

    @Test
    fun theCharactersOfXmlAndOfAapt2AreEscaped() {
        assertEquals(
            document(
                "<string name=\"a\">\"l’app \\\"S\\\" &amp; &lt;b&gt; \\\\n 'x' @a ?b\"</string>",
            ),
            androidStrings(json("a" to "l’app \"S\" & <b> \\n 'x' @a ?b")),
        )
    }

    @Test
    fun spacesAndUnicodeAreKeptAsWritten() {
        assertEquals(
            document("<string name=\"a\">\"  deux  espaces\u00a0: fin\u202f! \"</string>"),
            androidStrings(json("a" to "  deux  espaces\u00a0: fin\u202f! ")),
        )
    }

    @Test
    fun eachVariableIsAnArgumentInTheOrderItFirstAppears() {
        assertEquals(
            document("<string name=\"a\">\"%1\$s puis %2\$s, %1\$s à 100 %%\"</string>"),
            androidStrings(json("a" to "{resort} puis {number_2}, {resort} à 100 %")),
        )
    }

    @Test
    fun aPercentSignWithoutVariableIsNotAFormat() {
        assertEquals(
            document(
                "<string name=\"a\" formatted=\"false\">\"100 % ou %s\"</string>",
                "<string name=\"b\">\"sans format\"</string>",
            ),
            androidStrings(json("a" to "100 % ou %s", "b" to "sans format")),
        )
    }

    @Test
    fun theDotsOfAKeyBecomeUnderscores() {
        assertEquals(
            document("<string name=\"poi_kind_alpine_hut\">\"Refuge\"</string>"),
            androidStrings(json("poi.kind.alpine_hut" to "Refuge")),
        )
    }

    private fun refused(
        json: String,
        message: String,
    ) {
        val error = assertThrows<IllegalArgumentException>(json) { androidStrings(json) }
        assertEquals(message, error.message, json)
    }

    @Test
    fun aFileThatIsNotAnObjectOfTextsIsRefused() {
        refused("[]", "the texts are not a JSON object")
        refused("""{"a": 1}""", "the value of a is not a text")
        refused("""{"a": null}""", "the value of a is not a text")
        refused("""{"a": true}""", "the value of a is not a text")
        refused("""{"a": {}}""", "the value of a is not a text")
        refused("""{"a": ["x"]}""", "the value of a is not a text")
    }

    @Test
    fun aKeyOutsideTheContractIsRefused() {
        for (key in listOf("App.name", "1a", "a..b", "a.", ".a", "a-b", "", "a.1b", "é")) {
            refused(json(key to "x"), "the key \"$key\" is not lowercase words joined by dots")
        }
    }

    @Test
    fun twoKeysOfTheSameResourceAreRefused() {
        refused(json("a.b" to "x", "a_b" to "y"), "a.b and a_b are both the string resource a_b")
    }

    @Test
    fun aBraceOutsideAVariableIsRefused() {
        for (text in listOf(
            "{Resort}",
            "{1}",
            "{}",
            "{resort",
            "resort}",
            "{re sort}",
            "{a{b}}",
            "{_a}",
        )) {
            refused(json("k" to text), "the text of k has a brace outside a variable: $text")
        }
    }

    @Test
    fun aControlCharacterOrALineSeparatorIsRefused() {
        val refusedCharacters =
            listOf(
                '\u0000' to "U+0000",
                '\n' to "U+000A",
                '\u001f' to "U+001F",
                '\u007f' to "U+007F",
                '\u0085' to "U+0085",
                '\u009f' to "U+009F",
                '\u2028' to "U+2028",
                '\u2029' to "U+2029",
            )
        for ((character, code) in refusedCharacters) {
            refused(json("k" to "a${character}b"), "the text of k has the character $code")
        }
        val kept = "\u0020\u007e\u00a0\u2027\u202f"
        assertEquals(
            document("<string name=\"k\">\"$kept\"</string>"),
            androidStrings(
                json(
                    "k" to kept,
                ),
            ),
        )
    }

    /** The name, the value and the `formatted` attribute of each string resource of [xml]. */
    private fun resources(xml: String): Map<String, Pair<String, String>> {
        val parsed =
            DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(
                xml.byteInputStream(),
            )
        val strings = parsed.documentElement.getElementsByTagName("string")
        return (0 until strings.length).associate {
            val string = strings.item(it) as Element
            string.getAttribute("name") to (string.textContent to string.getAttribute("formatted"))
        }
    }

    /**
     * The text aapt2 compiles from a value in double quotes (developer.android.com, "String
     * resources"): without the quotes, `\n`, `\t` and `\uXXXX` read as their character, and any
     * other character after a backslash as itself.
     */
    private fun aapt2(value: String): String {
        assertTrue(value.length >= 2 && value.first() == '"' && value.last() == '"', value)
        val inner = value.substring(1, value.length - 1)
        val compiled = StringBuilder()
        var at = 0
        while (at < inner.length) {
            val character = inner[at]
            if (character == '"') fail<Unit>("a double quote ends the value early: $value")
            if (character != '\\') {
                compiled.append(character)
                at += 1
                continue
            }
            when (val escaped = inner[at + 1]) {
                'n' -> compiled.append('\n')
                't' -> compiled.append('\t')
                'u' ->
                    compiled.append(inner.substring(at + 2, at + 6).toInt(16).toChar()).also {
                        at +=
                            4
                    }
                else -> compiled.append(escaped)
            }
            at += 2
        }
        return compiled.toString()
    }

    /**
     * What the app shows for the resource of [text]: the text aapt2 compiles, given to
     * `getString` with the name of each variable, in braces, when the text has variables.
     */
    private fun shown(
        resource: Pair<String, String>,
        text: String,
    ): String {
        val compiled = aapt2(resource.first)
        val variables =
            Regex("\\{[a-z][a-z0-9_]*}")
                .findAll(text)
                .map { it.value }
                .distinct()
                .toList()
        if (variables.isEmpty()) return compiled
        assertNotEquals("false", resource.second, text)
        return String.format(Locale.ROOT, compiled, *variables.toTypedArray())
    }

    @Test
    fun everyTextOfTheContractIsShownAsWritten() {
        val contract = javaClass.getResource("/fr.json")!!.readText()
        val texts =
            Json.parseToJsonElement(contract).jsonObject.mapValues {
                it.value.jsonPrimitive.content
            }
        val resources = resources(androidStrings(contract))
        assertEquals(texts.keys.map { it.replace('.', '_') }, resources.keys.toList())
        for ((key, text) in texts) {
            assertEquals(text, shown(resources.getValue(key.replace('.', '_')), text), key)
        }
    }

    @Test
    fun anyTextOfTheContractIsShownAsWritten() {
        val pieces =
            listOf(
                "a",
                "É",
                "ski",
                " ",
                "  ",
                "\"",
                "\\",
                "\\n",
                "\\u0041",
                "'",
                "’",
                "&",
                "&amp;",
                "<",
                ">",
                "%",
                "%s",
                "%1\$s",
                "@",
                "?",
                "\u00a0",
                "\u202f",
                "\uD83C\uDFC2",
                "{resort}",
                "{number}",
                "{a_1}",
            )
        val texts = Arb.list(Arb.element(pieces), 0..10).map { it.joinToString("") }
        runBlocking {
            checkAll(texts) { text ->
                assertEquals(
                    text,
                    shown(resources(androidStrings(json("k" to text))).getValue("k"), text),
                )
            }
        }
    }
}
