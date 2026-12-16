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
}

tasks.register("verify") {
    group = "verification"
    description =
        "What CI checks: ktlint, Android Lint, the JVM and screenshot tests, the debug build."
    dependsOn(
        ":ktlintCheck",
        ":core:check",
        ":strings:check",
        ":bindings:check",
        ":app:ktlintCheck",
        ":app:lintDebug",
        ":app:verifyPaparazziDebug",
        ":app:assembleDebug",
    )
}
