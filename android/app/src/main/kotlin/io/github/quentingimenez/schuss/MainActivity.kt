package io.github.quentingimenez.schuss

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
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
            Shell(
                palette =
                    palettes.of(
                        appearance(theme = null, scheme = null, systemDark = isSystemInDarkTheme()),
                    ),
                version = version,
                state = MapState.LOADING,
                map = {},
            )
        }
    }
}
