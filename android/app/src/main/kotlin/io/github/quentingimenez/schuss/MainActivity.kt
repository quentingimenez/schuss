package io.github.quentingimenez.schuss

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.ui.res.stringResource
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
                    palette(
                        appearance(theme = null, scheme = null, systemDark = isSystemInDarkTheme()),
                    ),
                title = stringResource(R.string.app_name),
                status = stringResource(R.string.map_loading),
                version = version,
            )
        }
    }
}
