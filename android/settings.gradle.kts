// The Android app of Schuss and its modules (android/CLAUDE.md): `core`, the logic without Android;
// `strings`, the generator of the string resources; `bindings`, the Kotlin bindings of the Rust
// core; `app`, the views. Google's repository serves only the groups of Google and Android.
pluginManagement {
    repositories {
        google {
            content {
                includeGroupByRegex("com\\.android.*")
                includeGroupByRegex("com\\.google.*")
                includeGroupByRegex("androidx.*")
            }
        }
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode = RepositoriesMode.FAIL_ON_PROJECT_REPOS
    repositories {
        google {
            content {
                includeGroupByRegex("com\\.android.*")
                includeGroupByRegex("com\\.google.*")
                includeGroupByRegex("androidx.*")
            }
        }
        mavenCentral()
    }
}

rootProject.name = "schuss"

include(":core", ":strings", ":bindings", ":app")

// The versions that close the advisories OSV-Scanner finds in the tools of the build: AGP, Lint,
// the layoutlib of Paparazzi, ktlint, and the Accessibility Test Framework of the test APK. None is
// in the app. Each raises the version a tool asks for when it is older, in every configuration and
// buildscript classpath of the build. A module that a raised one brings along at its own version
// (logback-core, httpclient, bcutil) is left out. The task checkPatchedVersions, part of `verify`,
// fails when one of them raises nothing any more.
val patchedVersions =
    mapOf(
        // GHSA-25qh-j22f-pwp8, GHSA-6v67-2wr5-gvf4, GHSA-jhq6-gfmj-v8fx, GHSA-p47f-322f-whfh,
        // GHSA-pr98-23f8-jwxv, GHSA-qqpg-mvqg-649v, in logback-core: ktlint.
        "ch.qos.logback:logback-classic" to "1.5.34",
        // GHSA-xxph-c9ww-hj94: AGP, Lint, layoutlib, the test APK. The flavour asked for stays.
        "com.google.guava:guava" to "33.7.2-jre",
        // GHSA-j288-q9x7-2f5v: AGP, Lint, layoutlib.
        "org.apache.commons:commons-lang3" to "3.18.0",
        // GHSA-7r82-7xv7-xcpj, in httpclient: Lint, layoutlib.
        "org.apache.httpcomponents:httpmime" to "4.5.14",
        // GHSA-574f-3g2m-x479, GHSA-9pwp-9qqc-pr26, GHSA-c3fc-8qff-9hwx, GHSA-p93r-85wp-75v3,
        // GHSA-qp49-qgx5-5m26, GHSA-wg6q-6289-32hp: AGP, Lint, layoutlib.
        "org.bouncycastle:bcprov-jdk18on" to "1.85",
        "org.bouncycastle:bcpkix-jdk18on" to "1.85",
        // GHSA-65r4-943x-97jj: the Accessibility Test Framework.
        "org.jsoup:jsoup" to "1.23.2",
        // GHSA-3677-xxcr-wjqv: AGP.
        "org.bitbucket.b_c:jose4j" to "0.9.6",
        // GHSA-2363-cqg2-863c: AGP.
        "org.jdom:jdom2" to "2.0.6.1",
    )

/** Why a patched version is chosen, as Gradle reports it: what checkPatchedVersions looks for. */
val patchedReason = "a patched version of settings.gradle.kts"

/** The numbers that start a version: 1.80.2 and 33.7.1-jre give 1, 80, 2 and 33, 7, 1. */
fun versionNumbers(version: String): List<Int> {
    val numbers = mutableListOf<Int>()
    for (part in version.split('.', '-')) {
        val number = part.toIntOrNull() ?: break
        numbers += number
    }
    return numbers
}

/** Whether [version] comes before [patched]. A range or a version without numbers never does. */
fun isOlder(
    version: String,
    patched: String,
): Boolean {
    val asked = versionNumbers(version)
    val fixed = versionNumbers(patched)
    if (asked.isEmpty()) {
        return false
    }
    for (index in 0 until maxOf(asked.size, fixed.size)) {
        val a = asked.getOrElse(index) { 0 }
        val b = fixed.getOrElse(index) { 0 }
        if (a != b) {
            return a < b
        }
    }
    return false
}

fun Configuration.raisePatchedVersions() {
    resolutionStrategy.eachDependency {
        val patched = patchedVersions["${requested.group}:${requested.name}"]
        val asked = requested.version
        if (patched != null && asked != null && isOlder(asked, patched)) {
            val flavour = asked.substringAfter('-', "")
            val flavoured =
                if (flavour.isNotEmpty() && patched.contains('-')) {
                    patched.substringBefore('-') + "-" + flavour
                } else {
                    patched
                }
            useVersion(flavoured)
            because(patchedReason)
        }
    }
}

gradle.allprojects {
    buildscript.configurations.configureEach { raisePatchedVersions() }
    configurations.configureEach { raisePatchedVersions() }
    extensions.extraProperties["patchedVersions"] = patchedVersions.keys.toList()
    extensions.extraProperties["patchedReason"] = patchedReason
}
