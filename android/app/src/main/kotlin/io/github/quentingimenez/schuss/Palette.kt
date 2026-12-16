package io.github.quentingimenez.schuss

import io.github.quentingimenez.schuss.core.Appearance
import io.github.quentingimenez.schuss.core.Scheme
import io.github.quentingimenez.schuss.core.Theme
import io.github.quentingimenez.schuss.design.SchussPalette
import io.github.quentingimenez.schuss.design.SchussTokens

/** The palette of design/dist that [appearance] names. */
fun palette(appearance: Appearance): SchussPalette {
    val dark = appearance.scheme == Scheme.DARK
    return when (appearance.theme) {
        Theme.GIVRE -> if (dark) SchussTokens.givreDark else SchussTokens.givreLight
        Theme.POUDREUSE -> if (dark) SchussTokens.poudreuseDark else SchussTokens.poudreuseLight
    }
}
