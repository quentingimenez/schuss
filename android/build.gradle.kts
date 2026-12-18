// The plugins of the modules, with the versions of gradle/libs.versions.toml; the locking of every
// dependency; and `verify`, what CI checks, which `cargo xtask verify` replays (android/CLAUDE.md).

buildscript {
    // The plugins below, and what they bring, as android/buildscript-gradle.lockfile names them.
    configurations.classpath {
        resolutionStrategy.activateDependencyLocking()
    }
}

plugins {
    alias(libs.plugins.android.application) apply false
    alias(libs.plugins.kotlin.jvm) apply false
    alias(libs.plugins.kotlin.compose) apply false
    alias(libs.plugins.paparazzi) apply false
    alias(libs.plugins.pitest) apply false
    alias(libs.plugins.ktlint)
}

allprojects {
    // Every configuration resolves to the versions of its project's gradle.lockfile, and fails
    // without one; gradle/verification-metadata.xml holds the checksum of each file.
    dependencyLocking {
        lockAllConfigurations()
        lockMode = LockMode.STRICT
    }
    // Except the android.jar of the SDK, a file that AGP adds at run time: no repository serves
    // it, so there is nothing to lock.
    configurations.matching { it.name == "androidApis" }.configureEach {
        resolutionStrategy.deactivateDependencyLocking()
    }

    // What a change of version runs, with --write-locks and --write-verification-metadata sha256,
    // so that the lockfiles and the checksums cover the configurations no other task of the
    // workspace resolves, those of the emulator tests included.
    // Only the files of modules: the variant of a project is the plugin's to choose.
    val resolvable = configurations.matching { it.isCanBeResolved }
    tasks.register("resolveDependencies") {
        group = "help"
        description = "Resolves every configuration of the project, and downloads its modules."
        doLast {
            resolvable.forEach { configuration ->
                configuration.incoming.resolutionResult.root
                configuration.incoming
                    .artifactView { componentFilter { it is ModuleComponentIdentifier } }
                    .files.files
            }
        }
    }

    // The modules of the patched versions of settings.gradle.kts that a rule raises in this
    // project, for checkPatchedVersions.
    val patchedReason = extra["patchedReason"].toString()
    val raisedReport = layout.buildDirectory.file("patched-versions/raised.txt")
    val classpaths = buildscript.configurations.matching { it.isCanBeResolved }
    tasks.register("raisedPatchedVersions") {
        description = "Lists the modules that a patched version of settings.gradle.kts raises."
        outputs.file(raisedReport)
        outputs.upToDateWhen { false }
        doLast {
            val raised = sortedSetOf<String>()
            (resolvable + classpaths).forEach { configuration ->
                configuration.incoming.resolutionResult.allComponents.forEach { component ->
                    val module = component.moduleVersion
                    val reasons = component.selectionReason.descriptions
                    if (module != null && reasons.any { it.description == patchedReason }) {
                        raised += "${module.group}:${module.name}"
                    }
                }
            }
            val report = raisedReport.get().asFile
            report.parentFile.mkdirs()
            report.writeText(raised.joinToString("") { "$it\n" })
        }
    }
}

// A patched version that raises nothing any more, because each tool now asks for a fixed one,
// is removed from settings.gradle.kts: OSV-Scanner then checks the versions the tools ask for.
val patchedVersions = (extra["patchedVersions"] as List<*>).map { it.toString() }
tasks.register("checkPatchedVersions") {
    group = "verification"
    description = "Fails when a patched version of settings.gradle.kts raises nothing any more."
    val reports = allprojects.map { it.layout.buildDirectory.file("patched-versions/raised.txt") }
    dependsOn(allprojects.map { "${it.path.removeSuffix(":")}:raisedPatchedVersions" })
    doLast {
        val raised = reports.flatMap { it.get().asFile.readLines() }.toSet()
        val idle = patchedVersions.filter { it !in raised }
        if (idle.isNotEmpty()) {
            throw GradleException(
                "these patched versions of settings.gradle.kts raise nothing any more, " +
                    "remove them: ${idle.joinToString(", ")}",
            )
        }
    }
}

tasks.register("verify") {
    group = "verification"
    description =
        "What CI checks: ktlint, Lint, the JVM and screenshot tests, the debug build and its " +
        "ABIs, the instrumented tests built, the patches."
    dependsOn(
        ":ktlintCheck",
        ":core:check",
        ":strings:check",
        ":bindings:check",
        ":app:ktlintCheck",
        ":app:lintDebug",
        ":app:verifyPaparazziDebug",
        ":app:assembleDebug",
        ":app:checkDebugApk",
        ":app:assembleDebugAndroidTest",
        ":checkPatchedVersions",
    )
}
