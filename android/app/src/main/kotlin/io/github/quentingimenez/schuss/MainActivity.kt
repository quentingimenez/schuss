package io.github.quentingimenez.schuss

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import uniffi.schuss.coreVersion

/** The activity of the app: its one screen, with the styles of the map that its assets hold. */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val version = coreVersion()
        setContent { MapScreen(version = version) { FirstFrames.style ?: asset(it) } }
    }

    /** The text of [file], one of the assets of the app. */
    private fun asset(file: String): String = assets.open(file).use { it.reader().readText() }
}
