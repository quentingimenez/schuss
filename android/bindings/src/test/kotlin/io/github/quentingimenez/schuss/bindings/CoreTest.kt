package io.github.quentingimenez.schuss.bindings

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test
import uniffi.schuss.coreVersion
import java.io.File

class CoreTest {
    /** The version of the workspace, in the root Cargo.toml, which the core gives as its own. */
    private fun workspaceVersion(): String {
        val manifest = File(System.getProperty("schuss.workspace"), "Cargo.toml").readText()
        val workspace = manifest.substringAfter("[workspace.package]")
        return Regex("""(?m)^version = "([^"]+)"""").find(workspace)!!.groupValues[1]
    }

    @Test
    fun theCoreOfTheHostAnswersThroughTheKotlinBindings() {
        assertEquals(workspaceVersion(), coreVersion())
    }
}
