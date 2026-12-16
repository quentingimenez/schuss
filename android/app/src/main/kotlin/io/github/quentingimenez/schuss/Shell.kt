package io.github.quentingimenez.schuss

import androidx.compose.runtime.Composable
import io.github.quentingimenez.schuss.design.SchussPalette

/** The tag of the root of the shell, for the tests. */
const val SHELL = "shell"

/** The shell of the app: its name, its status and the version of its core. The map comes in wave 1. */
@Composable
fun Shell(
    palette: SchussPalette,
    title: String,
    status: String,
    version: String,
) {
    TODO("the shell in $palette: $title, $status, $version")
}
