package io.github.quentingimenez.schuss.core

// Levels of ComponentCallbacks2 of Android, which core cannot read: it is a library of the JVM.
private const val RUNNING_LOW = 10
private const val RUNNING_CRITICAL = 15
private const val BACKGROUND = 40

/**
 * Whether the map frees what it can of its memory when the system asks the app to trim its
 * memory at [level], a level of ComponentCallbacks2 of Android: when the system runs low while
 * the app is used, and from the level of an app in the background on. Not when the app only
 * leaves the screen (UI_HIDDEN, 20), nor at the first warning (RUNNING_MODERATE, 5): on a
 * chairlift the app leaves the screen and comes back all the time, and a map emptied each time
 * would load again each time, when nothing lacks.
 */
fun freesMapMemory(level: Int): Boolean =
    level == RUNNING_LOW || level == RUNNING_CRITICAL || level >= BACKGROUND
