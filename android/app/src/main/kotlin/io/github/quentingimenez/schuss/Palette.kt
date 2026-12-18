package io.github.quentingimenez.schuss

import io.github.quentingimenez.schuss.core.Palettes
import io.github.quentingimenez.schuss.design.SchussPalette
import io.github.quentingimenez.schuss.design.SchussTokens

/** The palettes of design/dist, for core to pick the one of an appearance. */
val palettes: Palettes<SchussPalette> =
    Palettes(
        givreLight = SchussTokens.givreLight,
        givreDark = SchussTokens.givreDark,
        poudreuseLight = SchussTokens.poudreuseLight,
        poudreuseDark = SchussTokens.poudreuseDark,
    )
