package io.github.quentingimenez.schuss

import io.github.quentingimenez.schuss.core.Appearance
import io.github.quentingimenez.schuss.core.Scheme
import io.github.quentingimenez.schuss.core.Theme
import io.github.quentingimenez.schuss.design.SchussTokens
import org.junit.Assert.assertSame
import org.junit.Test

class PaletteTest {
    @Test
    fun eachAppearanceIsItsPaletteOfDesignDist() {
        assertSame(SchussTokens.givreLight, palette(Appearance(Theme.GIVRE, Scheme.LIGHT)))
        assertSame(SchussTokens.givreDark, palette(Appearance(Theme.GIVRE, Scheme.DARK)))
        assertSame(SchussTokens.poudreuseLight, palette(Appearance(Theme.POUDREUSE, Scheme.LIGHT)))
        assertSame(SchussTokens.poudreuseDark, palette(Appearance(Theme.POUDREUSE, Scheme.DARK)))
    }
}
