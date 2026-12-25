package io.github.quentingimenez.schuss

import android.app.Activity
import android.content.res.Configuration
import android.view.View
import android.view.ViewGroup
import androidx.test.platform.app.InstrumentationRegistry
import io.github.quentingimenez.schuss.design.SchussPalette
import io.github.quentingimenez.schuss.design.SchussTokens
import org.junit.Assert.assertEquals
import org.maplibre.android.maps.MapView

/** The argument [name] of the run: `scheme` (android-emulator.yml), `coreVersion` (the build). */
fun argument(name: String): String =
    InstrumentationRegistry.getArguments().getString(name)
        ?: error("run with the instrumentation argument $name")

/**
 * Givre in the scheme of the system, which the argument `scheme` names: the palette of an app
 * that stores no preference. Fails when [activity] runs in another mode than the one the run set
 * with `cmd uimode night`.
 */
fun givre(activity: Activity): SchussPalette {
    val dark =
        when (argument("scheme")) {
            "light" -> false
            "dark" -> true
            else ->
                error("run with -Pandroid.testInstrumentationRunnerArguments.scheme=light or dark")
        }
    val nightMode = activity.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
    assertEquals("the mode of the system", dark, nightMode == Configuration.UI_MODE_NIGHT_YES)
    return if (dark) SchussTokens.givreDark else SchussTokens.givreLight
}

/** The view of MapLibre in [view], if it has one. */
fun mapView(view: View): MapView? =
    view as? MapView
        ?: (view as? ViewGroup)?.let { group ->
            (0 until group.childCount).firstNotNullOfOrNull { mapView(group.getChildAt(it)) }
        }
