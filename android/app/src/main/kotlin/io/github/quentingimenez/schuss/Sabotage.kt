package io.github.quentingimenez.schuss

/** DIAGNOSTIC, never merged: what the app does wrong on purpose, which a test chooses. */
object Sabotage {
    @Volatile var which = ""

    /** Whether the diagnostic runs the tests itself: alone, the tests it bounds are skipped. */
    @Volatile var bounded = false
}
