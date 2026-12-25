package io.github.quentingimenez.schuss

import android.content.ComponentCallbacks2
import android.content.Context
import android.content.res.Configuration
import android.view.View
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
import io.github.quentingimenez.schuss.core.FramesEvent
import io.github.quentingimenez.schuss.core.MapEvent
import io.github.quentingimenez.schuss.core.MapFrames
import io.github.quentingimenez.schuss.core.freesMapMemory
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
 * which has an English description, are off, and the map is described by `map.title`. [make]
 * builds the view of the map: MapLibre's own, and a test gives one that notes what it is told.
 */
@Composable
fun StyledMap(
    appearance: Appearance,
    base: Color,
    read: (String) -> String,
    make: (Context, MapLibreMapOptions) -> MapView = ::MapView,
    report: (MapEvent) -> Unit,
) {
    val context = LocalContext.current
    val title = stringResource(R.string.map_title)
    val said by rememberUpdatedState(report)
    val reading by rememberUpdatedState(read)
    val view =
        remember {
            MapLibre.getInstance(context)
            val options =
                MapLibreMapOptions
                    .createFromAttributes(context)
                    .logoEnabled(false)
                    .attributionEnabled(false)
                    .compassEnabled(false)
                    .foregroundLoadColor(base.toArgb())
            val own = Sabotage.which == "makes its own view"
            (if (own) MapView(context, options) else make(context, options)).apply {
                contentDescription = title
                addOnDidFailLoadingMapListener { said(MapEvent.FAILED) }
            }
        }
    val frames = remember(view) { Frames(view).also(view::addOnAttachStateChangeListener) }
    val file = styleFile(appearance)
    LaunchedEffect(view, file) {
        val style = styleToLoad { reading(file) }
        if (style == null) {
            said(MapEvent.FAILED)
        } else {
            view.getMapAsync { map ->
                map.setStyle(Style.Builder().fromJson(style)) {
                    said(MapEvent.LOADED)
                    frames.tell(FramesEvent.STYLE_LOADED)
                }
            }
        }
    }
    // The view of MapLibre follows the activity, and stops with it or when the shell drops it.
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    DisposableEffect(view, lifecycle) {
        val observer =
            LifecycleEventObserver { _, event ->
                when (event) {
                    Lifecycle.Event.ON_START -> view.onStart()
                    Lifecycle.Event.ON_RESUME -> view.onResume()
                    Lifecycle.Event.ON_PAUSE -> view.onPause()
                    Lifecycle.Event.ON_STOP -> view.onStop()
                    else -> Unit
                }
                if (event == Lifecycle.Event.ON_START) frames.tell(FramesEvent.STARTED)
                if (event == Lifecycle.Event.ON_STOP) frames.tell(FramesEvent.STOPPED)
            }
        lifecycle.addObserver(observer)
        val memory = Memory(view)
        val app = context.applicationContext
        app.registerComponentCallbacks(memory)
        if (Sabotage.which == "unheard once stopped") {
            lifecycle.addObserver(
                LifecycleEventObserver { _, event ->
                    if (event == Lifecycle.Event.ON_STOP) app.unregisterComponentCallbacks(memory)
                },
            )
        }
        onDispose {
            if (Sabotage.which != "heard once dropped") app.unregisterComponentCallbacks(memory)
            lifecycle.removeObserver(observer)
            frames.tell(FramesEvent.RELEASED)
            if (lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)) view.onPause()
            if (lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)) view.onStop()
            view.onDestroy()
        }
    }
    AndroidView(factory = { view }, modifier = Modifier.fillMaxSize())
}

/**
 * Tells core what [view] tells of itself, with the foreground that MapLibre covers it with until
 * it has drawn, and does what core answers: it asks the map for a frame, then comes back.
 */
private class Frames(
    private val view: MapView,
) : Runnable,
    View.OnAttachStateChangeListener {
    private var frames = MapFrames.initial()

    fun tell(event: FramesEvent) {
        frames = frames.after(event, covered = view.foreground != null)
        val wait = frames.wakeInMs ?: return
        view.getMapAsync { it.triggerRepaint() }
        view.postDelayed(this, wait)
    }

    override fun run() = tell(FramesEvent.WOKEN)

    override fun onViewAttachedToWindow(attached: View) = tell(FramesEvent.ATTACHED)

    override fun onViewDetachedFromWindow(detached: View) = tell(FramesEvent.DETACHED)
}

/**
 * Tells MapLibre to free what it can of the memory of [view] when the system runs low, and when
 * it asks the app to trim its memory at a level where core says that the map frees its own.
 */
private class Memory(
    private val view: MapView,
) : ComponentCallbacks2 {
    override fun onConfigurationChanged(newConfig: Configuration) = Unit

    @Deprecated("ComponentCallbacks: superseded by onTrimMemory, never called since API 34")
    override fun onLowMemory() = view.onLowMemory()

    override fun onTrimMemory(level: Int) {
        val frees = Sabotage.which == "every level frees" || freesMapMemory(level)
        if (frees && Sabotage.which != "trim kept") view.onLowMemory()
    }
}
