package io.github.quentingimenez.schuss.core

import org.junit.jupiter.api.Assertions.assertSame
import org.junit.jupiter.api.Test

class PalettesTest {
    // Four distinct objects: a palette given for another appearance is never the expected one.
    private val givreLight = Any()
    private val givreDark = Any()
    private val poudreuseLight = Any()
    private val poudreuseDark = Any()
    private val palettes = Palettes(givreLight, givreDark, poudreuseLight, poudreuseDark)

    @Test
    fun eachAppearanceGetsThePaletteOfItsThemeInItsScheme() {
        assertSame(givreLight, palettes.of(Appearance(Theme.GIVRE, Scheme.LIGHT)))
        assertSame(givreDark, palettes.of(Appearance(Theme.GIVRE, Scheme.DARK)))
        assertSame(poudreuseLight, palettes.of(Appearance(Theme.POUDREUSE, Scheme.LIGHT)))
        assertSame(poudreuseDark, palettes.of(Appearance(Theme.POUDREUSE, Scheme.DARK)))
    }

    @Test
    fun theAppearanceOfNothingStoredGetsGivreInTheSchemeOfTheSystem() {
        assertSame(givreLight, palettes.of(appearance(null, null, systemDark = false)))
        assertSame(givreDark, palettes.of(appearance(null, null, systemDark = true)))
    }

    @Test
    fun askingTwiceGivesTheSamePaletteAndChangesNone() {
        val appearance = Appearance(Theme.POUDREUSE, Scheme.DARK)
        assertSame(palettes.of(appearance), palettes.of(appearance))
        assertSame(givreLight, palettes.of(Appearance(Theme.GIVRE, Scheme.LIGHT)))
    }
}
