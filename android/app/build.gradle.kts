// The app: views in Compose on the logic of :core, with the texts of strings/fr.json, which :strings
// turns into string resources at each build, and the colours of design/dist/SchussTokens.kt,
// compiled as a source. The Rust core is libschuss_ffi.so for each ABI, which cargo-ndk builds at
// each build, called through :bindings and JNA. A debug build only: no signing key.
import javax.inject.Inject

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.ktlint)
    alias(libs.plugins.paparazzi)
}

val minSdkLevel =
    libs.versions.minSdk
        .get()
        .toInt()
val workspace: File = rootDir.parentFile

android {
    namespace = "io.github.quentingimenez.schuss"
    val (major, minor) =
        libs.versions.compileSdk
            .get()
            .split('.')
            .map(String::toInt)
    compileSdk {
        version =
            release(major) {
                minorApiLevel = minor
            }
    }
    buildToolsVersion = libs.versions.buildTools.get()
    ndkVersion = libs.versions.ndk.get()

    defaultConfig {
        applicationId = "io.github.quentingimenez.schuss"
        minSdk = minSdkLevel
        targetSdk =
            libs.versions.targetSdk
                .get()
                .toInt()
        versionCode = 1
        versionName = "0.0.0"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        ndk {
            // The 64-bit phones, and the emulators and Chromebooks of x86_64. Written out, so
            // that Lint reads them.
            abiFilters += listOf("arm64-v8a", "x86_64")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
    }

    kotlin {
        compilerOptions {
            allWarningsAsErrors = true
        }
    }

    lint {
        warningsAsErrors = true
        abortOnError = true
        // These ask the network for the newest versions: a version changes by a decision
        // (docs/decisions/0013-couloir-android.md), and OSV-Scanner reads the advisories.
        disable += setOf("GradleDependency", "AndroidGradlePluginVersion", "NewerVersionAvailable")
    }
}

/** Runs :strings on strings/fr.json: `values/strings.xml`, never committed. */
abstract class GenerateStrings : DefaultTask() {
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val texts: RegularFileProperty

    @get:Classpath
    abstract val generator: ConfigurableFileCollection

    @get:OutputDirectory
    abstract val outputDirectory: DirectoryProperty

    @get:Inject
    abstract val exec: ExecOperations

    @TaskAction
    fun generate() {
        val output = outputDirectory.file("values/strings.xml").get().asFile
        exec.javaexec {
            classpath = generator
            mainClass = "io.github.quentingimenez.schuss.strings.MainKt"
            args(texts.get().asFile.path, output.path)
        }
    }
}

/**
 * Builds libschuss_ffi.so for each ABI, for the API level of minSdk, with the NDK of the catalog.
 * The same sources give the same bytes on every machine: the paths of the crates of the registry,
 * which the panic messages keep, are written from `/cargo` whatever the home of Cargo.
 */
abstract class CargoNdk : DefaultTask() {
    @get:Input
    abstract val abis: ListProperty<String>

    @get:Input
    abstract val platform: Property<Int>

    @get:Input
    abstract val offline: Property<Boolean>

    @get:Internal
    abstract val cargoHome: Property<String>

    @get:Internal
    abstract val ndk: DirectoryProperty

    @get:Internal
    abstract val workspace: DirectoryProperty

    @get:OutputDirectory
    abstract val outputDirectory: DirectoryProperty

    @get:Inject
    abstract val exec: ExecOperations

    init {
        // Cargo knows what changed, from the sources and Cargo.lock.
        outputs.upToDateWhen { false }
    }

    @TaskAction
    fun build() {
        val targets = abis.get().flatMap { listOf("--target", it) }
        exec.exec {
            workingDir = workspace.get().asFile
            // The runners of GitHub name other NDKs. cargo-ndk 4 reads the first of these that is
            // set: each one names the NDK of the build (xtask/tests/ci_pins.rs).
            val ndkPath = ndk.get().asFile.path
            environment("ANDROID_NDK_HOME", ndkPath)
            environment("ANDROID_NDK_ROOT", ndkPath)
            environment("ANDROID_NDK_PATH", ndkPath)
            environment("NDK_HOME", ndkPath)
            environment("CARGO_NET_OFFLINE", offline.get().toString())
            environment("CARGO_ENCODED_RUSTFLAGS", "--remap-path-prefix=${cargoHome.get()}=/cargo")
            commandLine(
                listOf("cargo", "ndk") + targets +
                    listOf("--platform", platform.get().toString()) +
                    listOf("--output-dir", outputDirectory.get().asFile.path) +
                    listOf("build", "--package", "schuss-ffi", "--release", "--locked"),
            )
        }
    }
}

val stringsGenerator = configurations.dependencyScope("stringsGenerator")
val stringsGeneratorClasspath =
    configurations.resolvable("stringsGeneratorClasspath") {
        extendsFrom(stringsGenerator.get())
        attributes {
            attribute(Usage.USAGE_ATTRIBUTE, objects.named(Usage.JAVA_RUNTIME))
            attribute(Category.CATEGORY_ATTRIBUTE, objects.named(Category.LIBRARY))
            attribute(
                LibraryElements.LIBRARY_ELEMENTS_ATTRIBUTE,
                objects.named(LibraryElements.JAR),
            )
        }
    }

val generateStrings =
    tasks.register<GenerateStrings>("generateStrings") {
        texts = layout.projectDirectory.file("../../strings/fr.json")
        generator.from(stringsGeneratorClasspath)
        outputDirectory = layout.buildDirectory.dir("generated/strings")
    }

val cargoNdk =
    tasks.register<CargoNdk>("cargoNdk") {
        abis =
            provider {
                android.defaultConfig.ndk.abiFilters
                    .sorted()
            }
        platform = minSdkLevel
        offline = gradle.startParameter.isOffline
        cargoHome =
            providers
                .environmentVariable("CARGO_HOME")
                .orElse(
                    providers
                        .systemProperty("user.home")
                        .map { "$it/.cargo" },
                )
        ndk = androidComponents.sdkComponents.ndkDirectory
        workspace = layout.projectDirectory.dir("../..")
        outputDirectory = layout.buildDirectory.dir("generated/jniLibs")
    }

androidComponents {
    onVariants { variant ->
        variant.sources.kotlin?.addStaticSourceDirectory(workspace.resolve("design/dist").path)
        variant.sources.res?.addGeneratedSourceDirectory(
            generateStrings,
            GenerateStrings::outputDirectory,
        )
        variant.sources.jniLibs?.addGeneratedSourceDirectory(cargoNdk, CargoNdk::outputDirectory)
    }
}

// The tokens are written by the design lane: ktlint checks only what this lane writes.
ktlint {
    filter {
        exclude { it.file.startsWith(workspace.resolve("design").canonicalFile) }
    }
}

dependencies {
    implementation(project(":core"))
    // The JNA of Android, with its library for each ABI, in place of the one of the JVM.
    implementation(project(":bindings")) {
        exclude(group = "net.java.dev.jna")
    }
    implementation(variantOf(libs.jna) { artifactType("aar") })
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.foundation)
    implementation(libs.compose.ui)
    implementation(libs.activity.compose)
    testImplementation(libs.junit4)
    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.ui.test.junit4)
    androidTestImplementation(libs.compose.ui.test.junit4.accessibility)
    androidTestImplementation(libs.androidx.test.runner)
    androidTestImplementation(libs.androidx.test.ext.junit)
    add(stringsGenerator.name, project(":strings"))
}
