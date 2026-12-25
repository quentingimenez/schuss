package io.github.quentingimenez.schuss

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import io.github.quentingimenez.schuss.core.MapState
import io.github.quentingimenez.schuss.core.after
import io.github.quentingimenez.schuss.core.appearance

/**
 * The one screen of the app: the shell, with the map of MapLibre, in the state that core gives
 * from what the map says. No preference is stored yet: the appearance follows the system.
 * [version] is the version of the Rust core, and [read] gives the text of a file of style/dist by
 * its name.
 */
@Composable
fun MapScreen(
    version: String,
    read: (String) -> String,
) {
    val look = appearance(theme = null, scheme = null, systemDark = isSystemInDarkTheme())
    val palette = palettes.of(look)
    var state by remember { mutableStateOf(MapState.initial()) }
    Shell(palette = palette, version = version, state = state) {
        val base = if (Sabotage.which == "another base") palette.text else palette.mapBase
        StyledMap(appearance = look, base = base, read = read) {
            state = state.after(it)
        }
    }
}
