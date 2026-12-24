package io.github.quentingimenez.schuss

import io.github.quentingimenez.schuss.core.MapTexts

/** The texts of the states of the map, as string resources, for core to pick the one of a state. */
val mapTexts: MapTexts<Int> =
    MapTexts(loading = R.string.map_loading, failed = R.string.map_failed)
