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
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.quentingimenez.schuss.design.SchussPalette

/** The tag of the root of the shell, for the tests. */
const val SHELL = "shell"

/**
 * The shell of the app: its name, its status and the version of its Rust core, in [palette]. The
 * map comes with wave 1.
 */
@Composable
fun Shell(
    palette: SchussPalette,
    title: String,
    status: String,
    version: String,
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
            text = title,
            modifier = Modifier.semantics { heading() },
            style = TextStyle(color = palette.text, fontSize = 32.sp, fontWeight = FontWeight.Bold),
        )
        BasicText(
            text = status,
            modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            style = TextStyle(color = palette.text2, fontSize = 16.sp),
        )
        BasicText(
            text = version,
            style = TextStyle(color = palette.text2, fontSize = 14.sp),
        )
    }
}
