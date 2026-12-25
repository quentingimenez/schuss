package io.github.quentingimenez.schuss

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import io.github.quentingimenez.schuss.core.MapState
import io.github.quentingimenez.schuss.core.after
import io.github.quentingimenez.schuss.core.appearance
import uniffi.schuss.coreVersion

/**
 * The one screen of the app: the shell, with the map of MapLibre, in the state that core gives
 * from what the map says. No preference is stored yet: the appearance follows the system.
 */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val version = coreVersion()
        setContent {
            val look = appearance(theme = null, scheme = null, systemDark = isSystemInDarkTheme())
            val palette = palettes.of(look)
            var state by remember { mutableStateOf(MapState.initial()) }
            Shell(palette = palette, version = version, state = state) {
                StyledMap(appearance = look, base = palette.mapBase) { state = state.after(it) }
            }
        }
    }
}
