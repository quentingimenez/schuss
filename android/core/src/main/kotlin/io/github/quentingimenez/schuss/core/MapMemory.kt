package io.github.quentingimenez.schuss.core

/**
 * Whether the map frees what it can of its memory when the system asks the app to trim its
 * memory at [level], a level of ComponentCallbacks2 of Android.
 */
fun freesMapMemory(level: Int): Boolean = level < 0
