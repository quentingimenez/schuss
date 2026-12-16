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
