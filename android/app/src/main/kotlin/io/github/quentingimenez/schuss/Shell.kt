package io.github.quentingimenez.schuss

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.quentingimenez.schuss.core.MapState
import io.github.quentingimenez.schuss.design.SchussPalette

/** The tag of the root of the shell, for the tests. */
const val SHELL = "shell"

/** The tag of what holds the map in the shell, on the whole screen, for the tests. */
const val MAP = "map"

/**
 * The shell of the app, in [palette]: its name, its status and [version], the version of its Rust
 * core, each in its text of strings/fr.json. To do: [map], the map on the whole screen, with its
 * credit, as [state] says.
 */
@Composable
fun Shell(
    palette: SchussPalette,
    version: String,
    state: MapState,
    map: @Composable () -> Unit,
) {
    Column(
        modifier =
            Modifier
                .testTag(SHELL)
                .fillMaxSize()
                .background(palette.bg)
                .safeDrawingPadding()
                .padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        BasicText(
            text = stringResource(R.string.app_name),
            modifier = Modifier.semantics { heading() },
            style = TextStyle(color = palette.text, fontSize = 32.sp, fontWeight = FontWeight.Bold),
        )
        BasicText(
            text = stringResource(R.string.map_loading),
            modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            style = TextStyle(color = palette.text2, fontSize = 16.sp),
        )
        BasicText(
            text = stringResource(R.string.app_version, version),
            style = TextStyle(color = palette.text2, fontSize = 14.sp),
        )
    }
}
