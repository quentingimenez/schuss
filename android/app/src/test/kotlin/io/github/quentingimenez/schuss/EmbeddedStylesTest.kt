package io.github.quentingimenez.schuss

import io.github.quentingimenez.schuss.core.Appearance
import io.github.quentingimenez.schuss.core.Scheme
import io.github.quentingimenez.schuss.core.Theme
import io.github.quentingimenez.schuss.core.styleFile
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * The styles of the map are those of style/dist, which the build takes where they are: the assets
 * that the APK packs hold each one as it is, and the lane keeps no copy of them.
 */
class EmbeddedStylesTest {
    /** The styles of the contract, read in style/dist. */
    private val styles: List<File> =
        built("schuss.styles").listFiles().orEmpty().sortedBy { it.name }

    private val assets = built("schuss.assets")

    @Test
    fun theAppEmbedsEachStyleOfStyleDistAsItIs() {
        assertEquals("the styles of style/dist", 4, styles.size)
        for (style in styles) {
            val embedded = File(assets, style.name)
            assertTrue("the assets of the app have no ${style.name}", embedded.isFile)
            assertArrayEquals(style.name, style.readBytes(), embedded.readBytes())
        }
    }

    @Test
    fun theStyleOfEachAppearanceIsOneOfThem() {
        val files =
            Theme.entries.flatMap { theme ->
                Scheme.entries.map { scheme -> styleFile(Appearance(theme, scheme)) }
            }
        assertEquals(styles.map { it.name }, files.sorted())
    }

    @Test
    fun theLaneKeepsNoCopyOfAStyle() {
        // android/, from android/app/src/main/res, without what its builds write.
        val lane = generateSequence(built("schuss.resources")) { it.parentFile }.elementAt(4)
        assertEquals("the lane", "android", lane.name)
        val written = setOf("build", ".gradle", ".kotlin")
        val names = styles.map { it.name }
        val copies =
            lane
                .walkTopDown()
                .onEnter { it.name !in written }
                .filter { it.isFile && it.name in names }
        assertEquals(emptyList<File>(), copies.toList())
    }
}
