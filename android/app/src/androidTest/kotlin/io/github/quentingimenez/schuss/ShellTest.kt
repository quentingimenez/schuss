package io.github.quentingimenez.schuss

import android.graphics.drawable.ColorDrawable
import android.os.Build
import android.util.TypedValue
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.accessibility.enableAccessibilityChecks
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.tryPerformAccessibilityChecks
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The shell on a device, run once with the system light and once dark: the argument `scheme`
 * (android-emulator.yml) names the mode the run set with `cmd uimode night`, and the argument
 * `coreVersion` (app/build.gradle.kts) the version of the workspace in the root Cargo.toml. Its
 * status follows the map (ShellStatesTest), which draws over its background (MapTest).
 */
@RunWith(AndroidJUnit4::class)
class ShellTest {
    @get:Rule
    val compose = createAndroidComposeRule<MainActivity>()

    @Test
    fun showsTheNameOfTheAppAndTheVersionOfTheRustCore() {
        compose.onNodeWithText(compose.activity.getString(R.string.app_name)).assertIsDisplayed()
        val version = argument("coreVersion")
        compose
            .onNodeWithText(compose.activity.getString(R.string.app_version, version))
            .assertIsDisplayed()
    }

    @Test
    fun paintsTheWindowInGivreInTheSchemeOfTheSystem() {
        // The window under Compose, and from Android 12 the splash screen, have its background.
        val background = givre(compose.activity).bg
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
