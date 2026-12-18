package io.github.quentingimenez.schuss

import io.github.quentingimenez.schuss.core.Appearance
import io.github.quentingimenez.schuss.core.Scheme
import io.github.quentingimenez.schuss.core.Theme
import io.github.quentingimenez.schuss.design.SchussTokens
import org.junit.Assert.assertSame
import org.junit.Test

/** The app gives core each palette of design/dist in its place. */
class PaletteTest {
    @Test
    fun eachAppearanceIsItsPaletteOfDesignDist() {
        assertSame(SchussTokens.givreLight, palettes.of(Appearance(Theme.GIVRE, Scheme.LIGHT)))
        assertSame(SchussTokens.givreDark, palettes.of(Appearance(Theme.GIVRE, Scheme.DARK)))
        assertSame(
            SchussTokens.poudreuseLight,
            palettes.of(Appearance(Theme.POUDREUSE, Scheme.LIGHT)),
        )
        assertSame(
            SchussTokens.poudreuseDark,
            palettes.of(Appearance(Theme.POUDREUSE, Scheme.DARK)),
        )
    }
}
