package io.github.quentingimenez.schuss

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.LocalViewConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.sp
import io.github.quentingimenez.schuss.core.LICENCE
import io.github.quentingimenez.schuss.core.MapState
import io.github.quentingimenez.schuss.core.showsMap
import io.github.quentingimenez.schuss.design.SchussPalette
import io.github.quentingimenez.schuss.design.SchussTokens

/** The tag of the root of the shell, for the tests. */
const val SHELL = "shell"

/** The tag of what holds the map in the shell, on the whole screen, for the tests. */
const val MAP = "map"

/**
 * The shell of the app, in [palette]: [map], the map on the whole screen, and over it the name of
 * the app, the status of the map and [version], the version of its Rust core, each in its text of
 * strings/fr.json. core says what [state] shows: the map with its credit while it loads and once
 * it is ready, and no map once it failed, when the status says so in its place. Its texts stay
 * clear of [insets], what the bars of the system and the cutout of the display cover.
 */
@Composable
fun Shell(
    palette: SchussPalette,
    version: String,
    state: MapState,
    insets: WindowInsets = WindowInsets.safeDrawing,
    map: @Composable () -> Unit,
) {
    Box(
        modifier =
            Modifier
                .testTag(SHELL)
                .fillMaxSize()
                .background(palette.bg),
        contentAlignment = Alignment.Center,
    ) {
        if (state.showsMap()) {
            Box(modifier = Modifier.testTag(MAP).fillMaxSize()) { map() }
        }
        Column(
            modifier =
                Modifier
                    .windowInsetsPadding(insets)
                    .padding(SchussTokens.spaceXxl)
                    .background(palette.card, RoundedCornerShape(SchussTokens.radiusS))
                    .padding(horizontal = SchussTokens.spaceXxl, vertical = SchussTokens.spaceL),
            verticalArrangement = Arrangement.spacedBy(SchussTokens.spaceS),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            BasicText(
                text = stringResource(R.string.app_name),
                modifier = Modifier.semantics { heading() },
                style =
                    TextStyle(color = palette.text, fontSize = 32.sp, fontWeight = FontWeight.Bold),
            )
            val status = mapTexts.of(state)
            if (status != null) {
                BasicText(
                    text = stringResource(status),
                    modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                    style =
                        TextStyle(
                            color = palette.text2,
                            fontSize = 16.sp,
                            textAlign = TextAlign.Center,
                        ),
                )
            }
            BasicText(
                text = stringResource(R.string.app_version, version),
                style = TextStyle(color = palette.text2, fontSize = 14.sp),
            )
        }
        if (state.showsMap()) {
            Credit(palette, Modifier.align(Alignment.BottomEnd).windowInsetsPadding(insets))
        }
    }
}

/**
 * The credit of the sources of the map, which opens their licence
 * (docs/decisions/0020-credit-de-la-carte.md). Wider than the screen, it wraps: it is never cut.
 * Its text is the caption of the identity, without its family, which the app does not embed yet.
 * What answers a tap is as high as the smallest touch target of Android and no higher, so that
 * the map keeps the taps above the text. On a phone where no app opens the licence, a tap opens
 * nothing.
 */
@Composable
private fun Credit(
    palette: SchussPalette,
    modifier: Modifier,
) {
    val links = LocalUriHandler.current
    val open = {
        try {
            links.openUri(LICENCE)
        } catch (_: IllegalArgumentException) {
            // No app opens the address: AndroidUriHandler.openUri says so by throwing this.
        }
    }
    val caption = SchussTokens.typeCaption
    BasicText(
        text = stringResource(R.string.map_attribution),
        modifier =
            modifier
                .clickable(onClick = open)
                .heightIn(min = LocalViewConfiguration.current.minimumTouchTargetSize.height)
                .wrapContentHeight(Alignment.Bottom)
                .background(palette.card)
                .padding(horizontal = SchussTokens.spaceS, vertical = SchussTokens.spaceXs),
        style =
            TextStyle(
                color = palette.text,
                fontSize = caption.size,
                fontWeight = caption.weight,
                lineHeight = caption.lineHeight,
                letterSpacing = caption.tracking,
            ),
    )
}
