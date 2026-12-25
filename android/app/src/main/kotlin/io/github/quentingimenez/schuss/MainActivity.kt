package io.github.quentingimenez.schuss

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.Modifier
import io.github.quentingimenez.schuss.core.MapState
import io.github.quentingimenez.schuss.core.appearance
import uniffi.schuss.coreVersion

/** The one screen of the app. No preference is stored yet: the appearance follows the system. */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val version = coreVersion()
        setContent {
            val palette =
                palettes.of(
                    appearance(theme = null, scheme = null, systemDark = isSystemInDarkTheme()),
                )
            // Until the map of MapLibre takes this place: the colour of a map that loads.
            Shell(palette = palette, version = version, state = MapState.initial()) {
                Box(Modifier.fillMaxSize().background(palette.mapBase))
            }
        }
    }
}
