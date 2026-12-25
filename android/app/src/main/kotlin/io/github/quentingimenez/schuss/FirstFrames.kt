package io.github.quentingimenez.schuss

import android.opengl.GLES20
import android.os.Process
import android.os.SystemClock
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import org.maplibre.android.log.Logger
import org.maplibre.android.log.LoggerDefinition
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.MapView
import org.maplibre.android.maps.renderer.MapRenderer
import org.maplibre.android.maps.renderer.surfaceview.MapLibreSurfaceView
import org.maplibre.android.maps.renderer.surfaceview.SurfaceViewMapRenderer
import java.lang.reflect.Field
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger

/**
 * A diagnostic of the first frames of the map (#32), never merged: what the view of MapLibre
 * does from its creation, when, in ms since [start], and on which thread. Off, it records
 * nothing and the view gets no listener.
 */
object FirstFrames {
    @Volatile
    var on = false
        private set

    @Volatile
    private var origin = 0L

    /** The map of the view, once it is ready: a frame says whether its style has loaded. */
    @Volatile
    var map: MapLibreMap? = null

    /** The style that the app loads in place of its asset, when a test gives one. */
    @Volatile
    var style: String? = null

    /** Whether the app asks for a frame again and again until its view is uncovered. */
    @Volatile
    var retries = false

    /**
     * At how many draws of a start the thread that draws reads the errors that OpenGL keeps
     * pending, which empties them: none, the first one, or all of them.
     */
    @Volatile
    var reads = 0

    private val drawn = AtomicInteger()

    val events = CopyOnWriteArrayList<String>()

    /** What MapLibre logs from "info" up, marked in place of the log of the system. */
    private val logger =
        object : LoggerDefinition {
            override fun v(
                tag: String?,
                msg: String?,
            ) = Unit

            override fun v(
                tag: String?,
                msg: String?,
                tr: Throwable?,
            ) = Unit

            override fun d(
                tag: String?,
                msg: String?,
            ) = Unit

            override fun d(
                tag: String?,
                msg: String?,
                tr: Throwable?,
            ) = Unit

            override fun i(
                tag: String?,
                msg: String?,
            ) {
                mark("log: I $tag: $msg")
            }

            override fun i(
                tag: String?,
                msg: String?,
                tr: Throwable?,
            ) {
                mark("log: I $tag: $msg, $tr")
            }

            override fun w(
                tag: String?,
                msg: String?,
            ) {
                mark("log: W $tag: $msg")
            }

            override fun w(
                tag: String?,
                msg: String?,
                tr: Throwable?,
            ) {
                mark("log: W $tag: $msg, $tr")
            }

            override fun e(
                tag: String?,
                msg: String?,
            ) {
                mark("log: E $tag: $msg")
            }

            override fun e(
                tag: String?,
                msg: String?,
                tr: Throwable?,
            ) {
                mark("log: E $tag: $msg, $tr")
            }
        }

    fun start(traced: Boolean) {
        events.clear()
        map = null
        origin = SystemClock.uptimeMillis()
        on = traced
        drawn.set(0)
        Logger.setLoggerDefinition(logger)
    }

    /**
     * A candidate, measured here only: asks [map] for a frame every 50 ms until MapLibre has
     * uncovered [view], [left] times at most.
     */
    fun retry(
        view: MapView,
        map: MapLibreMap,
        left: Int = 40,
    ) {
        if (view.foreground == null || left == 0 || !view.isAttachedToWindow) {
            mark("retry: stops, covered ${view.foreground != null}, $left left")
            return
        }
        mark("retry: asks for a frame")
        map.triggerRepaint()
        view.postDelayed({ retry(view, map, left - 1) }, 50)
    }

    fun now(): Long = SystemClock.uptimeMillis() - origin

    fun mark(what: String) {
        if (on) {
            // A line of MapLibre is set against the log of the system by its thread and its time.
            val log = if (what.startsWith("log:")) ", tid ${Process.myTid()}, at ${wall()}" else ""
            events += "${now()} $what$log @${Thread.currentThread().name}"
        }
    }

    private fun wall(): String = SimpleDateFormat("HH:mm:ss.SSS", Locale.ROOT).format(Date())

    private fun declared(
        type: Class<*>,
        name: String,
    ): Field = type.getDeclaredField(name).apply { isAccessible = true }

    private fun renderer(view: MapView): MapRenderer {
        val field = declared(MapView::class.java, "mapRenderer")
        return field.get(view) as MapRenderer
    }

    /** The state of the thread that draws [view], read in its fields. */
    fun renderThread(view: MapView): String =
        try {
            val surfaceView = declared(SurfaceViewMapRenderer::class.java, "surfaceView")
            val renderThread = declared(MapLibreSurfaceView::class.java, "renderThread")
            val thread = renderThread.get(surfaceView.get(renderer(view))) as Thread
            val type = Class.forName(MapLibreSurfaceView::class.java.name + "\$RenderThread")
            val names =
                listOf(
                    "requestRender",
                    "paused",
                    "requestPaused",
                    "hasSurface",
                    "waitingForSurface",
                    "width",
                    "height",
                    "renderComplete",
                    "sizeChanged",
                    "exited",
                )
            val fields = names.joinToString { "$it=${declared(type, it).get(thread)}" }
            "render thread ${thread.name}, ${thread.state}: $fields"
        } catch (e: ReflectiveOperationException) {
            "render thread not read: $e"
        }

    /** Tells each call of onDrawFrame on the thread that draws [view], the first one included. */
    fun listenToDraws(view: MapView) {
        if (!on) {
            return
        }
        try {
            val renderer = renderer(view)
            declared(MapRenderer::class.java, "timeElapsed").setLong(renderer, 1L)
            renderer.setOnFpsChangedListener {
                mark("gl: onDrawFrame returned")
                if (drawn.incrementAndGet() <= reads) {
                    // On the thread that draws, with its context: what no call has read yet.
                    val pending = generateSequence { GLES20.glGetError() }
                    val errors = pending.takeWhile { it != GLES20.GL_NO_ERROR }.take(8).toList()
                    mark("gl: pending errors read at draw ${drawn.get()}: $errors")
                }
            }
        } catch (e: ReflectiveOperationException) {
            mark("gl: no hook, $e")
        }
    }

    /**
     * Loses the frames of [view] that upload something, while [on]: after each draw, the thread
     * that draws makes a call that OpenGL refuses, whose error stays pending for the next draw.
     */
    fun loseFrames(
        view: MapView,
        on: () -> Boolean,
    ) {
        val renderer = renderer(view)
        declared(MapRenderer::class.java, "timeElapsed").setLong(renderer, 1L)
        view.queueEvent {
            renderer.setOnFpsChangedListener {
                mark("gl: onDrawFrame returned")
                if (on()) {
                    GLES20.glEnable(0)
                }
            }
        }
        mark("test: loses the frames")
    }

    /**
     * Stops the thread that draws [view] at the end of its first draw, until [released] or 5 s.
     */
    fun block(
        view: MapView,
        released: CountDownLatch,
    ) {
        val renderer = renderer(view)
        val first = AtomicBoolean(true)
        declared(MapRenderer::class.java, "timeElapsed").setLong(renderer, 1L)
        view.queueEvent {
            renderer.setOnFpsChangedListener {
                mark("gl: onDrawFrame returned")
                if (first.getAndSet(false)) {
                    mark("gl: blocked")
                    released.await(5, TimeUnit.SECONDS)
                    mark("gl: released")
                }
            }
        }
        mark("test: will block the thread that draws")
    }

    /** Adds to [view] a listener for each thing it can tell. */
    fun listen(view: MapView) {
        if (!on) {
            return
        }
        mark("view: created, ${renderThread(view)}")
        view.addOnAttachStateChangeListener(
            object : View.OnAttachStateChangeListener {
                override fun onViewAttachedToWindow(v: View) = mark("view: attached to its window")

                override fun onViewDetachedFromWindow(v: View) = mark("view: detached")
            },
        )
        view.addOnLayoutChangeListener { _, l, t, r, b, oldL, oldT, oldR, oldB ->
            if (r - l != oldR - oldL || b - t != oldB - oldT) {
                mark("view: laid out, ${r - l} x ${b - t}")
            }
        }
        for (index in 0 until view.childCount) {
            (view.getChildAt(index) as? SurfaceView)?.holder?.addCallback(
                object : SurfaceHolder.Callback {
                    override fun surfaceCreated(holder: SurfaceHolder) = mark("surface: created")

                    override fun surfaceChanged(
                        holder: SurfaceHolder,
                        format: Int,
                        width: Int,
                        height: Int,
                    ) = mark("surface: changed, $width x $height")

                    override fun surfaceDestroyed(holder: SurfaceHolder) = mark("surface: gone")
                },
            )
        }
        listenToDraws(view)
        view.addOnWillStartLoadingMapListener { mark("map: will start loading") }
        view.addOnDidFinishLoadingStyleListener { mark("map: did finish loading its style") }
        view.addOnDidFinishLoadingMapListener { mark("map: did finish loading") }
        view.addOnDidFailLoadingMapListener { mark("map: did fail loading, $it") }
        view.addOnWillStartRenderingFrameListener { mark("frame: will start") }
        view.addOnDidFinishRenderingFrameListener(
            MapView.OnDidFinishRenderingFrameListener { fully, _, _ ->
                val style = map?.style?.isFullyLoaded
                val covered = view.foreground != null
                mark("frame: did finish, fully $fully, style loaded $style, covered $covered")
            },
        )
        view.addOnWillStartRenderingMapListener { mark("map: will start rendering") }
        view.addOnDidFinishRenderingMapListener { mark("map: did finish rendering, fully $it") }
        view.addOnDidBecomeIdleListener { mark("map: did become idle, ${renderThread(view)}") }
        view.addOnSourceChangedListener { mark("source: changed, $it") }
        view.addOnSpriteRequestedListener { id, url -> mark("sprite: requested, $id $url") }
        view.addOnSpriteLoadedListener { id, url -> mark("sprite: loaded, $id $url") }
        view.addOnSpriteErrorListener { id, url -> mark("sprite: error, $id $url") }
        view.addOnCameraDidChangeListener { mark("camera: did change, animated $it") }
        view.addOnRenderErrorListener(
            object : MapView.OnRenderErrorListener {
                override fun onRenderError() = mark("render: error")

                override fun onRenderError(message: String) = mark("render: error, $message")
            },
        )
    }
}
