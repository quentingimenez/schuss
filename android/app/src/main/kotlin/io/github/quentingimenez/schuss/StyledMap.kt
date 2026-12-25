package io.github.quentingimenez.schuss

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import io.github.quentingimenez.schuss.core.Appearance
import io.github.quentingimenez.schuss.core.MapEvent
import io.github.quentingimenez.schuss.core.styleFile
import io.github.quentingimenez.schuss.core.styleToLoad
import org.maplibre.android.MapLibre
import org.maplibre.android.maps.MapLibreMapOptions
import org.maplibre.android.maps.MapView
import org.maplibre.android.maps.Style

/**
 * The map of MapLibre in the style of style/dist of [appearance], whose text [read] gives by the
 * name of its file, with the glyphs of the app. A style that cannot be read fails the map, as one
 * that MapLibre cannot load. It shows [base], the colour of an empty map, until its first frames,
 * and tells [report] when its style has loaded or failed. The shell credits the map and every
 * text comes from strings/fr.json: the logo, the attribution button and the compass of MapLibre,
 * which has an English description, are off, and the map is described by `map.title`.
 */
@Composable
fun StyledMap(
    appearance: Appearance,
    base: Color,
    read: (String) -> String,
    report: (MapEvent) -> Unit,
) {
    val context = LocalContext.current
    val title = stringResource(R.string.map_title)
    val said by rememberUpdatedState(report)
    val reading by rememberUpdatedState(read)
    val view =
        remember {
            FirstFrames.mark("view: about to be created")
            MapLibre.getInstance(context)
            val options =
                MapLibreMapOptions
                    .createFromAttributes(context)
                    .logoEnabled(false)
                    .attributionEnabled(false)
                    .compassEnabled(false)
                    .foregroundLoadColor(base.toArgb())
            MapView(context, options).apply {
                contentDescription = title
                addOnDidFailLoadingMapListener { said(MapEvent.FAILED) }
                FirstFrames.listen(this)
            }
        }
    val file = styleFile(appearance)
    LaunchedEffect(view, file) {
        FirstFrames.mark("effect: reads the style")
        val style = styleToLoad { reading(file) }
        if (style == null) {
            said(MapEvent.FAILED)
        } else {
            FirstFrames.mark("effect: asks for the map")
            view.getMapAsync { map ->
                FirstFrames.map = map
                FirstFrames.listenToDraws(view)
                if (FirstFrames.on) {
                    FirstFrames.mark("map: ready, ${FirstFrames.renderThread(view)}")
                }
                map.setStyle(Style.Builder().fromJson(style)) {
                    FirstFrames.mark("map: tells the app its style has loaded")
                    if (FirstFrames.retries) {
                        FirstFrames.retry(view, map)
                    }
                    said(MapEvent.LOADED)
                }
                FirstFrames.mark("map: setStyle returned")
            }
        }
    }
    // The view of MapLibre follows the activity, and stops with it or when the shell drops it.
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    DisposableEffect(view, lifecycle) {
        val observer =
            LifecycleEventObserver { _, event ->
                FirstFrames.mark("lifecycle: $event")
                when (event) {
                    Lifecycle.Event.ON_START -> view.onStart()
                    Lifecycle.Event.ON_RESUME -> view.onResume()
                    Lifecycle.Event.ON_PAUSE -> view.onPause()
                    Lifecycle.Event.ON_STOP -> view.onStop()
                    else -> Unit
                }
                FirstFrames.mark("lifecycle: $event given to the view")
            }
        lifecycle.addObserver(observer)
        onDispose {
            FirstFrames.mark("shell: drops the view")
            lifecycle.removeObserver(observer)
            if (lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)) {
                view.onPause()
            }
            if (lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)) {
                view.onStop()
            }
            view.onDestroy()
        }
    }
    AndroidView(factory = { view }, modifier = Modifier.fillMaxSize())
}
