package io.github.quentingimenez.schuss

import android.view.View
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import io.github.quentingimenez.schuss.core.Appearance
import io.github.quentingimenez.schuss.core.FramesEvent
import io.github.quentingimenez.schuss.core.MapEvent
import io.github.quentingimenez.schuss.core.MapFrames
import io.github.quentingimenez.schuss.core.styleFile
import org.maplibre.android.MapLibre
import org.maplibre.android.maps.MapView
import org.maplibre.android.maps.Style

/**
 * The map of MapLibre in the style of style/dist of [appearance], read in the assets of the app.
 * It tells [report] when its style has loaded or failed.
 */
@Composable
fun StyledMap(
    appearance: Appearance,
    report: (MapEvent) -> Unit,
) {
    val context = LocalContext.current
    val said by rememberUpdatedState(report)
    val view =
        remember {
            MapLibre.getInstance(context)
            MapView(context).apply { addOnDidFailLoadingMapListener { said(MapEvent.FAILED) } }
        }
    val frames = remember(view) { Frames(view).also(view::addOnAttachStateChangeListener) }
    val file = styleFile(appearance)
    LaunchedEffect(view, file) {
        val style = context.assets.open(file).use { it.reader().readText() }
        view.getMapAsync { map ->
            val json = if (Sabotage.which == "another style") Sabotage.OTHER_STYLE else style
            map.setStyle(Style.Builder().fromJson(json)) {
                said(MapEvent.LOADED)
                if (Sabotage.which == "cover kept") {
                    val cover = view.foreground
                    view.addOnDidFinishRenderingFrameListener(
                        MapView.OnDidFinishRenderingFrameWithStatsListener { _, _ ->
                            view.foreground = cover
                        },
                    )
                }
                frames.tell(FramesEvent.STYLE_LOADED)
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
        onDispose {
            lifecycle.removeObserver(observer)
            view.removeCallbacks(frames)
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
        if (Sabotage.which == "$event not told") {
            return
        }
        val covered = Sabotage.which == "cover ignored" || view.foreground != null
        frames = frames.after(event, covered)
        val answer = frames.wakeInMs
        // Only while the view is attached: a map that is destroyed stops the app when asked.
        val ignored = Sabotage.which == "answer ignored" && view.isAttachedToWindow
        val wait = if (ignored) answer ?: 50L else answer
        if (wait != null) {
            view.getMapAsync { it.triggerRepaint() }
            if (Sabotage.which != "never comes back") {
                view.postDelayed(this, wait)
            }
        }
    }

    override fun run() = tell(FramesEvent.WOKEN)

    override fun onViewAttachedToWindow(attached: View) = tell(FramesEvent.ATTACHED)

    override fun onViewDetachedFromWindow(detached: View) = tell(FramesEvent.DETACHED)
}
