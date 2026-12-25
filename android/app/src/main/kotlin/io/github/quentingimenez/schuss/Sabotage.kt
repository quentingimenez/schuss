package io.github.quentingimenez.schuss

/** DIAGNOSTIC, never merged: what the app does wrong on purpose, which a test chooses. */
object Sabotage {
    @Volatile var which = ""

    /** A style that is not the one of Givre. */
    const val OTHER_STYLE =
        """{"version":8,"sources":{},"layers":[{"id":"other","type":"background",""" +
            """"paint":{"background-color":"#ff00ff"}}]}"""
}
