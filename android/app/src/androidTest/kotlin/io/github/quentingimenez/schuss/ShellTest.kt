package io.github.quentingimenez.schuss

import android.content.res.Configuration
import android.graphics.drawable.ColorDrawable
import android.os.Build
import android.util.TypedValue
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.accessibility.enableAccessibilityChecks
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.tryPerformAccessibilityChecks
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.quentingimenez.schuss.design.SchussTokens
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The shell on a device, run once with the system light and once dark: the argument `scheme`
 * (android-emulator.yml) names the mode the run set with `cmd uimode night`, and the argument
 * `coreVersion` (app/build.gradle.kts) the version of the workspace in the root Cargo.toml.
 */
@RunWith(AndroidJUnit4::class)
class ShellTest {
    @get:Rule
    val compose = createAndroidComposeRule<MainActivity>()

    private fun argument(name: String): String =
        InstrumentationRegistry.getArguments().getString(name)
            ?: error("run with the instrumentation argument $name")

    @Test
    fun showsTheNameOfTheAppItsStatusAndTheVersionOfTheRustCore() {
        compose.onNodeWithText(compose.activity.getString(R.string.app_name)).assertIsDisplayed()
        compose.onNodeWithText(compose.activity.getString(R.string.map_loading)).assertIsDisplayed()
        val version = argument("coreVersion")
        compose
            .onNodeWithText(compose.activity.getString(R.string.app_version, version))
            .assertIsDisplayed()
    }

    @Test
    fun drawsGivreInTheSchemeOfTheSystem() {
        val dark =
            when (argument("scheme")) {
                "light" -> false
                "dark" -> true
                else ->
                    error(
                        "run with -Pandroid.testInstrumentationRunnerArguments.scheme=light or dark",
                    )
            }
        val nightMode =
            compose.activity.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
        assertEquals("the mode of the system", dark, nightMode == Configuration.UI_MODE_NIGHT_YES)
        val background = if (dark) SchussTokens.givreDark.bg else SchussTokens.givreLight.bg
        val pixels = compose.onNodeWithTag(SHELL).captureToImage().toPixelMap()
        assertEquals(background, pixels[1, 1])
        // Black is also what an empty capture gives: the texts must be drawn on it.
        var drawn = 0
        for (x in 0 until pixels.width) {
            for (y in 0 until pixels.height) {
                if (pixels[x, y] != background) {
                    drawn += 1
                }
            }
        }
        assertTrue("the shell draws its texts on its background", drawn > 0)
        // The window under Compose, and from Android 12 the splash screen, have that colour too.
        val window = compose.activity.window.decorView.background as ColorDrawable
        assertEquals(background.toArgb(), window.color)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            val splash = TypedValue()
            val attribute = android.R.attr.windowSplashScreenBackground
            assertTrue(compose.activity.theme.resolveAttribute(attribute, splash, true))
            assertEquals(background.toArgb(), splash.data)
        }
    }

    @Test
    fun passesTheChecksOfTheAccessibilityTestFramework() {
        compose.enableAccessibilityChecks()
        compose.onRoot().tryPerformAccessibilityChecks()
    }
}
