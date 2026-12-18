package io.github.quentingimenez.schuss

import android.content.pm.ApplicationInfo
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/** The system installed the app without its backup: the traces of a day stay on the phone. */
@RunWith(AndroidJUnit4::class)
class NoBackupTest {
    @Test
    fun theSystemBacksUpNothingOfTheApp() {
        val info = InstrumentationRegistry.getInstrumentation().targetContext.applicationInfo
        assertEquals(0, info.flags and ApplicationInfo.FLAG_ALLOW_BACKUP)
    }
}
