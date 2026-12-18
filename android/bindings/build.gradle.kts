// The Kotlin bindings of the Rust core, ffi/bindings/kotlin (written by `cargo xtask bindings`),
// compiled for the app, which loads the core through JNA. The JVM tests call the core of the host,
// target/debug/libschuss_ffi.so, through the same bindings: the chain, without an emulator.
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.kotlin.jvm)
    alias(libs.plugins.ktlint)
}

java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_17
    }
}

val bindings: File = rootDir.resolve("../ffi/bindings/kotlin")

sourceSets.main {
    kotlin.srcDir(bindings)
}

// The ffi lane writes the bindings: ktlint checks only what this lane writes.
ktlint {
    filter {
        exclude { it.file.startsWith(bindings.canonicalFile) }
    }
}

dependencies {
    implementation(libs.jna)
    testImplementation(platform(libs.junit.bom))
    testImplementation(libs.junit.jupiter)
    testRuntimeOnly(libs.junit.platform.launcher)
}

val workspace: File = rootDir.parentFile
val offline = gradle.startParameter.isOffline

val cargoBuild =
    tasks.register<Exec>("cargoBuild") {
        description = "Builds the Rust core for the host, for the JVM tests."
        workingDir = workspace
        commandLine("cargo", "build", "--package", "schuss-ffi", "--locked")
        environment("CARGO_NET_OFFLINE", offline.toString())
    }

tasks.test {
    dependsOn(cargoBuild)
    useJUnitPlatform()
    systemProperty("jna.library.path", workspace.resolve("target/debug").path)
    // JNA unpacks its own library here, not into the home.
    systemProperty(
        "jna.tmpdir",
        layout.buildDirectory
            .dir("jna")
            .get()
            .asFile.path,
    )
    systemProperty("schuss.workspace", workspace.path)
}
