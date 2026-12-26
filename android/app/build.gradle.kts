// The app: views in Compose on the logic of :core, with the texts of strings/fr.json, which :strings
// turns into string resources at each build, the colours of design/dist/SchussTokens.kt, compiled
// as a source, and the styles of the map of style/dist, packed as assets. The Rust core is
// libschuss_ffi.so for each ABI, which cargo-ndk builds at each build, called through :bindings and
// JNA. A debug build only: no signing key.
import com.android.build.api.artifact.SingleArtifact
import com.android.build.api.variant.BuiltArtifactsLoader
import java.util.zip.ZipEntry
import java.util.zip.ZipFile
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

/**
 * The version of the workspace, in the root Cargo.toml, which the core gives as its own: the
 * instrumented tests expect it on screen, read here rather than from the core they test.
 */
val workspaceVersion: String =
    providers
        .fileContents(layout.projectDirectory.file("../../Cargo.toml"))
        .asText
        .get()
        .substringAfter("[workspace.package]")
        .let { Regex("""(?m)^version = "([^"]+)"""").find(it) }
        ?.groupValues
        ?.get(1)
        ?: throw GradleException("Cargo.toml has no version in [workspace.package]")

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
        testInstrumentationRunnerArguments["coreVersion"] = workspaceVersion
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

/**
 * Checks the APK of a variant: the core and the dispatcher of JNA for each ABI of [abis], stored
 * without compression, and the archive aligned on pages of 16 KB, as zipalign checks it.
 */
abstract class CheckApk : DefaultTask() {
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val apks: DirectoryProperty

    @get:Internal
    abstract val loader: Property<BuiltArtifactsLoader>

    @get:Input
    abstract val abis: ListProperty<String>

    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val zipalign: RegularFileProperty

    @get:OutputFile
    abstract val report: RegularFileProperty

    @get:Inject
    abstract val exec: ExecOperations

    @TaskAction
    fun check() {
        val artifacts =
            loader.get().load(apks.get())
                ?: throw GradleException("no APK in ${apks.get().asFile}")
        val problems = ArrayList<String>()
        for (artifact in artifacts.elements) {
            val apk = File(artifact.outputFile)
            ZipFile(apk).use { zip ->
                for (abi in abis.get()) {
                    for (library in listOf("libschuss_ffi.so", "libjnidispatch.so")) {
                        val name = "lib/$abi/$library"
                        val entry = zip.getEntry(name)
                        if (entry == null) {
                            problems.add("${apk.name} has no $name")
                        } else if (entry.method != ZipEntry.STORED) {
                            problems.add("${apk.name} compresses $name")
                        }
                    }
                }
            }
            val aligned =
                exec.exec {
                    commandLine(zipalign.get().asFile.path, "-c", "-P", "16", "-v", "4", apk.path)
                    isIgnoreExitValue = true
                }
            if (aligned.exitValue != 0) {
                problems.add("${apk.name} is not aligned on pages of 16 KB (zipalign -c -P 16)")
            }
        }
        if (problems.isNotEmpty()) {
            throw GradleException(problems.joinToString("; "))
        }
        report.get().asFile.writeText("${artifacts.elements.size} APK checked\n")
    }
}

/**
 * Runs :strings on design/dist/SchussTokens.kt: the colours of the window, light in `values/` and
 * dark in `values-night/`, never committed.
 */
abstract class GenerateColors : DefaultTask() {
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val tokens: RegularFileProperty

    @get:Classpath
    abstract val generator: ConfigurableFileCollection

    @get:OutputDirectory
    abstract val outputDirectory: DirectoryProperty

    @get:Inject
    abstract val exec: ExecOperations

    @TaskAction
    fun generate() {
        val output = outputDirectory.get().asFile
        exec.javaexec {
            classpath = generator
            mainClass = "io.github.quentingimenez.schuss.strings.colors.MainKt"
            args(
                tokens.get().asFile.path,
                File(output, "values/colors.xml").path,
                File(output, "values-night/colors.xml").path,
            )
        }
    }
}

/**
 * The files the JVM tests of a variant read, as system properties: its merged manifest, the
 * resources of the lane, the generated colours of the window, the assets its APK packs, and the
 * styles of the map in style/dist.
 */
abstract class TestFiles : CommandLineArgumentProvider {
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val manifest: RegularFileProperty

    @get:InputDirectory
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val resources: DirectoryProperty

    @get:InputDirectory
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val windowColors: DirectoryProperty

    @get:InputDirectory
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val assets: DirectoryProperty

    @get:InputDirectory
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val styles: DirectoryProperty

    override fun asArguments(): List<String> =
        listOf(
            "-Dschuss.manifest=${manifest.get().asFile.path}",
            "-Dschuss.resources=${resources.get().asFile.path}",
            "-Dschuss.windowColors=${windowColors.get().asFile.path}",
            "-Dschuss.assets=${assets.get().asFile.path}",
            "-Dschuss.styles=${styles.get().asFile.path}",
        )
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

val generateColors =
    tasks.register<GenerateColors>("generateColors") {
        tokens = layout.projectDirectory.file("../../design/dist/SchussTokens.kt")
        generator.from(stringsGeneratorClasspath)
        outputDirectory = layout.buildDirectory.dir("generated/colors")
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
        variant.sources.res?.addGeneratedSourceDirectory(
            generateColors,
            GenerateColors::outputDirectory,
        )
        variant.sources.jniLibs?.addGeneratedSourceDirectory(cargoNdk, CargoNdk::outputDirectory)
        // The styles of the map, packed as assets from where the design lane writes them.
        variant.sources.assets?.addStaticSourceDirectory(workspace.resolve("style/dist").path)
        val variantName = variant.name.replaceFirstChar(Char::uppercaseChar)
        val buildTools = android.buildToolsVersion
        // The phones of 64 bits and the emulators of x86_64, whatever abiFilters says.
        tasks.register<CheckApk>("check${variantName}Apk") {
            apks = variant.artifacts.get(SingleArtifact.APK)
            loader = variant.artifacts.getBuiltArtifactsLoader()
            abis = listOf("arm64-v8a", "x86_64")
            zipalign =
                androidComponents.sdkComponents.sdkDirectory.map {
                    it.file("build-tools/$buildTools/zipalign")
                }
            report = layout.buildDirectory.file("reports/apk/${variant.name}.txt")
        }
        val files = objects.newInstance<TestFiles>()
        files.manifest = variant.artifacts.get(SingleArtifact.MERGED_MANIFEST)
        files.resources = layout.projectDirectory.dir("src/main/res")
        files.windowColors = generateColors.flatMap { it.outputDirectory }
        files.assets = variant.artifacts.get(SingleArtifact.ASSETS)
        files.styles = layout.projectDirectory.dir("../../style/dist")
        // testDebugUnitTest, and the tasks of Paparazzi for the variant.
        tasks.withType<Test>().matching { it.name.contains(variantName) }.configureEach {
            jvmArgumentProviders.add(files)
        }
    }
}

// AGP downloads aapt2 when a task first needs it, through a configuration that no project names:
// resolveDependencies asks AGP for it, and so downloads everything a build does.
val aapt2 = androidComponents.sdkComponents.aapt2.flatMap { it.executable }
tasks.named("resolveDependencies") {
    doLast { aapt2.get() }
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
    // The map: MapLibre Native Android in its build for OpenGL ES, which every phone has. Its
    // default build draws with Vulkan, which a phone of minSdk may lack: the app stops there.
    implementation(libs.maplibre.android)
    testImplementation(libs.junit4)
    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.ui.test.junit4)
    androidTestImplementation(libs.compose.ui.test.junit4.accessibility)
    androidTestImplementation(libs.androidx.test.runner)
    androidTestImplementation(libs.androidx.test.ext.junit)
    add(stringsGenerator.name, project(":strings"))
}
