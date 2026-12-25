package io.github.quentingimenez.schuss

import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * The app asks the network for nothing: no tile, no glyph, no sprite, no telemetry. Its merged
 * manifest, with what its libraries add to it, has no permission to open a socket, so the system
 * refuses it any.
 */
class NoNetworkTest {
    @Test
    fun theMergedManifestAsksForNoAccessToTheInternet() {
        val manifest = xml(built("schuss.manifest"))
        val asked =
            listOf("uses-permission", "uses-permission-sdk-23").flatMap { tag ->
                elements(manifest, tag).map { it.getAttributeNS(ANDROID, "name") }
            }
        assertEquals(emptyList<String>(), asked.filter { it == "android.permission.INTERNET" })
    }
}
