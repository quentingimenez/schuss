package io.github.quentingimenez.schuss.core

import io.kotest.property.Arb
import io.kotest.property.arbitrary.boolean
import io.kotest.property.arbitrary.enum
import io.kotest.property.arbitrary.filter
import io.kotest.property.arbitrary.orNull
import io.kotest.property.arbitrary.string
import io.kotest.property.checkAll
import kotlinx.coroutines.runBlocking
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class AppearanceTest {
    private fun assertAppearance(
        theme: Theme,
        scheme: Scheme,
        actual: Appearance,
    ) {
        assertEquals(theme, actual.theme, "theme")
        assertEquals(scheme, actual.scheme, "scheme")
    }

    @Test
    fun aStoredPreferenceWinsOverTheSystem() {
        assertAppearance(Theme.POUDREUSE, Scheme.DARK, appearance("poudreuse", "dark", false))
        assertAppearance(Theme.POUDREUSE, Scheme.LIGHT, appearance("poudreuse", "light", true))
        assertAppearance(Theme.GIVRE, Scheme.LIGHT, appearance("givre", "light", true))
        assertAppearance(Theme.GIVRE, Scheme.DARK, appearance("givre", "dark", false))
    }

    @Test
    fun nothingStoredGivesGivreInTheSchemeOfTheSystem() {
        assertAppearance(Theme.GIVRE, Scheme.LIGHT, appearance(null, null, false))
        assertAppearance(Theme.GIVRE, Scheme.DARK, appearance(null, null, true))
    }

    @Test
    fun aFieldThatNamesNoPaletteIsIgnoredOnItsOwn() {
        assertAppearance(Theme.GIVRE, Scheme.DARK, appearance("aurore", "dark", false))
        assertAppearance(Theme.POUDREUSE, Scheme.DARK, appearance("poudreuse", "night", true))
        assertAppearance(Theme.POUDREUSE, Scheme.LIGHT, appearance("poudreuse", "", false))
        assertAppearance(Theme.GIVRE, Scheme.LIGHT, appearance("dark", "givre", false))
    }

    @Test
    fun aTokenMatchesWholeAndInItsCase() {
        assertAppearance(Theme.GIVRE, Scheme.LIGHT, appearance("Poudreuse", "DARK", false))
        assertAppearance(Theme.GIVRE, Scheme.DARK, appearance(" poudreuse", "light ", true))
        assertAppearance(Theme.GIVRE, Scheme.LIGHT, appearance("poudreus", "dar", false))
    }

    @Test
    fun anyUnknownPreferenceGivesGivreInTheSchemeOfTheSystem() {
        val tokens = (Theme.entries.map { it.token } + Scheme.entries.map { it.token }).toSet()
        val unknown = Arb.string(0..12).filter { it !in tokens }.orNull()
        runBlocking {
            checkAll(unknown, unknown) { theme, scheme ->
                assertAppearance(Theme.GIVRE, Scheme.LIGHT, appearance(theme, scheme, false))
                assertAppearance(Theme.GIVRE, Scheme.DARK, appearance(theme, scheme, true))
            }
        }
    }

    @Test
    fun aStoredPaletteIsTheOneShownWhateverTheSystem() {
        runBlocking {
            checkAll(Arb.enum<Theme>(), Arb.enum<Scheme>(), Arb.boolean()) { theme, scheme, dark ->
                assertAppearance(theme, scheme, appearance(theme.token, scheme.token, dark))
            }
        }
    }
}
