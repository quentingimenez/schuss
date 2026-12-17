// The generator of the string resources of the app, from strings/fr.json, in Kotlin without
// Android: app/build.gradle.kts runs it at each build, and Pitest mutates its changed lines.
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.kotlin.jvm)
    alias(libs.plugins.ktlint)
    alias(libs.plugins.pitest)
}

java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_17
        allWarningsAsErrors = true
        // Without the null checks Kotlin adds for Java callers, which have none here: removing
        // one is a mutant that no Kotlin test can detect.
        freeCompilerArgs.addAll(
            "-Xno-param-assertions",
            "-Xno-call-assertions",
            "-Xno-receiver-assertions",
        )
    }
}

// The tests read the texts of the contract on their classpath, as fr.json.
sourceSets.test {
    resources.srcDir("../../strings")
}

dependencies {
    implementation(libs.kotlinx.serialization.json)
    testImplementation(platform(libs.junit.bom))
    testImplementation(libs.junit.jupiter)
    testImplementation(libs.kotest.property)
    testRuntimeOnly(libs.junit.platform.launcher)
}

tasks.test {
    useJUnitPlatform()
}

pitest {
    pitestVersion = libs.versions.pitest
    junit5PluginVersion = libs.versions.pitestJunit5
    targetClasses = setOf("io.github.quentingimenez.schuss.*")
    // The defaults, the removal of each condition of an `if` or a `when`, the mutation of a `when`
    // on a value and the removal of each of its labels in turn, and the removal of the calls whose
    // result is used. A mutant no test can kill is justified next to its line
    // (docs/verification.md); `cargo xtask pitest` refuses any other setting that would leave code
    // out.
    mutators = setOf("STRONGER", "REMOVE_SWITCH", "NON_VOID_METHOD_CALLS")
    outputFormats = setOf("CSV", "HTML")
    timestampedReports = false
    // `cargo xtask pitest` judges each mutant of a changed line: no threshold here.
    failWhenNoMutations = false
    threads = 4
}
