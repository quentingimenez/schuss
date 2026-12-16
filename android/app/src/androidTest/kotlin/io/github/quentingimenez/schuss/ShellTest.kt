package io.github.quentingimenez.schuss

import android.content.res.Configuration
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
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.schuss.coreVersion

/**
 * The shell on a device, run once with the system light and once dark: the argument `scheme`
 * (android-emulator.yml) names the mode the run set with `cmd uimode night`.
 */
@RunWith(AndroidJUnit4::class)
class ShellTest {
    @get:Rule
    val compose = createAndroidComposeRule<MainActivity>()

    @Test
    fun showsTheNameOfTheAppItsStatusAndTheVersionOfTheRustCore() {
        compose.onNodeWithText(compose.activity.getString(R.string.app_name)).assertIsDisplayed()
        compose.onNodeWithText(compose.activity.getString(R.string.map_loading)).assertIsDisplayed()
        compose
            .onNodeWithText(compose.activity.getString(R.string.app_version, coreVersion()))
            .assertIsDisplayed()
    }

    @Test
    fun drawsGivreInTheSchemeOfTheSystem() {
        val scheme = InstrumentationRegistry.getArguments().getString("scheme")
        val dark =
            when (scheme) {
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
    }

    @Test
    fun passesTheChecksOfTheAccessibilityTestFramework() {
        compose.enableAccessibilityChecks()
        compose.onRoot().tryPerformAccessibilityChecks()
    }
}
