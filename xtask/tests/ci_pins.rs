//! The CI and the Coder workspace pin the same tool versions: `cargo xtask verify` in Coder only
//! replays the CI if its tools are the ones the CI installs.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use xtask::workflow::{Job, Step};

const DOCKERFILE: &str = include_str!("../../.devcontainer/Dockerfile");
const TOOLCHAIN: &str = include_str!("../../rust-toolchain.toml");
const RUST_YML: &str = include_str!("../../.github/workflows/rust.yml");
const REPO_YML: &str = include_str!("../../.github/workflows/repo.yml");
const CI_GATE_YML: &str = include_str!("../../.github/workflows/ci-gate.yml");
const GATE_MUTATION_YML: &str = include_str!("../../.github/workflows/gate-mutation.yml");
const FFI_YML: &str = include_str!("../../.github/workflows/ffi.yml");
const DESIGN_YML: &str = include_str!("../../.github/workflows/design.yml");
const STYLE_YML: &str = include_str!("../../.github/workflows/style.yml");
const WEB_YML: &str = include_str!("../../.github/workflows/web.yml");
const WEB_LOCK: &str = include_str!("../../web/package-lock.json");
const VITE_CONFIG: &str = include_str!("../../web/vite.config.ts");
const IOS_YML: &str = include_str!("../../.github/workflows/ios.yml");
const ACTIONLINT_YAML: &str = include_str!("../../.github/actionlint.yaml");
const CARGO_LOCK: &str = include_str!("../../Cargo.lock");
const CARGO_TOML: &str = include_str!("../../Cargo.toml");
const FR_JSON: &str = include_str!("../../strings/fr.json");
const PROJECT_YML: &str = include_str!("../../ios/project.yml");
const PACKAGE_RESOLVED: &str = include_str!("../../ios/Package.resolved");
const IOS_DECISION: &str = include_str!("../../docs/decisions/0014-couloir-ios.md");
const TEST_SH: &str = include_str!("../../ios/scripts/test.sh");
const IPA_SH: &str = include_str!("../../ios/scripts/ipa.sh");
const MUTATE_SH: &str = include_str!("../../ios/scripts/mutate.sh");
const ANDROID_YML: &str = include_str!("../../.github/workflows/android.yml");
const ANDROID_EMULATOR_YML: &str = include_str!("../../.github/workflows/android-emulator.yml");
const CATALOG: &str = include_str!("../../android/gradle/libs.versions.toml");
const WRAPPER: &str = include_str!("../../android/gradle/wrapper/gradle-wrapper.properties");
const APP_BUILD: &str = include_str!("../../android/app/build.gradle.kts");
const CLOUD_SETUP: &str = include_str!("../../scripts/cloud/setup.sh");
const CLOUD_DOC: &str = include_str!("../../docs/cloud.md");

/// The text of the nightly workflow.
fn nightly_yml() -> String {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../.github/workflows/nightly.yml"
    );
    std::fs::read_to_string(path).unwrap()
}

/// The text after `prefix`, up to the first character that cannot be part of a version or a
/// checksum. Panics when `prefix` is absent: a pin that disappears is a failure.
fn after<'a>(text: &'a str, prefix: &str) -> &'a str {
    let start = text
        .find(prefix)
        .unwrap_or_else(|| panic!("`{prefix}` not found"))
        + prefix.len();
    let rest = &text[start..];
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-'))
        .unwrap_or(rest.len());
    rest[..end].trim_end_matches(['-', '.'])
}

/// Every version that follows `prefix` in `text`.
fn all_after<'a>(text: &'a str, prefix: &str) -> Vec<&'a str> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(index) = rest.find(prefix) {
        rest = &rest[index..];
        found.push(after(rest, prefix));
        rest = &rest[prefix.len()..];
    }
    found
}

#[test]
fn rust_is_the_toolchain_version_everywhere() {
    let channel = after(TOOLCHAIN, "channel = \"");
    assert_eq!(channel, "1.100.1");
    assert_eq!(
        after(DOCKERFILE, "FROM rust:"),
        format!("{channel}-bookworm")
    );
}

#[test]
fn cargo_tools_have_the_same_versions_in_ci_and_in_the_workspace() {
    let nightly = nightly_yml();
    for (tool, workflow, ci) in [
        ("cargo-nextest", "rust.yml", RUST_YML),
        ("cargo-deny", "rust.yml", RUST_YML),
        ("cargo-audit", "rust.yml", RUST_YML),
        ("cargo-mutants", "rust.yml", RUST_YML),
        ("cargo-fuzz", "nightly.yml", nightly.as_str()),
        ("cargo-ndk", "android.yml", ANDROID_YML),
        ("cargo-ndk", "android-emulator.yml", ANDROID_EMULATOR_YML),
    ] {
        let pinned = format!("{tool}@");
        let image = after(DOCKERFILE, &pinned);
        for (name, text) in [("Dockerfile", DOCKERFILE), (workflow, ci)] {
            // Every mention of the tool carries a version, and the same one.
            assert_eq!(
                text.matches(tool).count(),
                text.matches(&pinned).count(),
                "{name}: {tool} without a version"
            );
            let pins = all_after(text, &pinned);
            assert!(!pins.is_empty(), "{name} does not install {tool}");
            for pin in pins {
                assert_eq!(pin, image, "{name}: {tool}");
            }
        }
    }
}

#[test]
fn the_nightly_toolchain_of_the_fuzz_is_the_same_in_ci_and_in_the_workspace() {
    let toolchain = xtask::fuzz::NIGHTLY;
    let image = instruction(DOCKERFILE, "RUN rustup toolchain install ");
    assert_eq!(image, [toolchain, "--profile", "minimal"], "the Dockerfile");
    let install = format!("rustup toolchain install {}", image.join(" "));
    let nightly = nightly_yml();
    assert!(
        nightly.contains(&format!("- run: {install}\n")),
        "nightly.yml: {install}"
    );
    for (name, text) in [
        ("Dockerfile", DOCKERFILE),
        ("rust.yml", RUST_YML),
        ("nightly.yml", &nightly),
    ] {
        for date in all_after(text, "nightly-") {
            assert_eq!(format!("nightly-{date}"), toolchain, "{name}");
        }
    }
}

#[test]
fn node_has_the_same_version_in_every_workflow_and_in_the_workspace() {
    let image = after(DOCKERFILE, "FROM node:");
    let version = image.strip_suffix("-bookworm-slim").unwrap();
    // The night mutates the whole of design/ with Stryker (#58).
    let nightly = nightly_yml();
    for (name, workflow) in [
        ("nightly.yml", nightly.as_str()),
        ("repo.yml", REPO_YML),
        ("ci-gate.yml", CI_GATE_YML),
        ("gate-mutation.yml", GATE_MUTATION_YML),
        ("ffi.yml", FFI_YML),
        ("design.yml", DESIGN_YML),
        ("style.yml", STYLE_YML),
        ("web.yml", WEB_YML),
    ] {
        let pins = all_after(workflow, "node-version: ");
        assert!(!pins.is_empty(), "{name} sets no node-version");
        for pin in pins {
            assert_eq!(pin, version, "{name}");
        }
    }
}

/// wasm-bindgen refuses a `.wasm` that another version of the crate wrote: its CLI, in CI and in
/// the workspace, has the version of the crate in `Cargo.lock`.
#[test]
fn the_wasm_bindgen_cli_has_the_version_of_the_wasm_bindgen_crate() {
    let package = CARGO_LOCK
        .split("[[package]]")
        .find(|package| package.contains("\nname = \"wasm-bindgen\"\n"))
        .expect("Cargo.lock has no wasm-bindgen");
    let version = after(package, "\nversion = \"");
    for (name, text, pinned) in [
        ("Dockerfile", DOCKERFILE, "wasm-bindgen-cli@"),
        ("ffi.yml", FFI_YML, "CARGO_WASM_BINDGEN: wasm-bindgen@"),
    ] {
        let pins = all_after(text, pinned);
        assert_eq!(pins, [version], "{name}: {pinned}");
    }
}

/// The browser of the end-to-end tests of web/ is the one of its `@playwright/test`, which refuses
/// another: the CI installs it with the Playwright of the lockfile, before the stage that runs
/// them, and the image installs that version for every user, outside /root and /home.
#[test]
fn the_browser_of_playwright_has_the_version_of_the_lockfile() {
    let lock: serde_json::Value = serde_json::from_str(WEB_LOCK).unwrap();
    let version = |name: &str| {
        lock["packages"][format!("node_modules/{name}")]["version"]
            .as_str()
            .unwrap_or_else(|| panic!("web/package-lock.json has no {name}"))
            .to_owned()
    };
    let playwright = version("@playwright/test");
    assert_eq!(version("playwright"), playwright);
    assert_eq!(version("playwright-core"), playwright);

    let install = xtask::verify::PLAYWRIGHT_INSTALL;
    let (program, arguments) = install.split_at(install.len() - 4);
    assert_eq!(program.last(), Some(&"playwright"), "{install:?}");
    let image = instruction(DOCKERFILE, "RUN npx --yes playwright@");
    assert_eq!(image.first(), Some(&playwright.as_str()), "the Dockerfile");
    assert_eq!(image.get(1..5), Some(arguments), "the Dockerfile");
    assert_eq!(all_after(DOCKERFILE, "playwright@"), [playwright.as_str()]);
    assert!(DOCKERFILE.contains("\nENV PLAYWRIGHT_BROWSERS_PATH=/opt/ms-playwright\n"));
    assert!(
        image
            .join(" ")
            .contains("&& chmod -R a+rX /opt/ms-playwright")
    );

    let e2e = xtask::verify::STAGES
        .iter()
        .find(|stage| stage.name == "web-e2e")
        .unwrap()
        .command
        .join(" ");
    let jobs = xtask::workflow::read(WEB_YML).unwrap().jobs;
    let runs: Vec<&str> = jobs
        .iter()
        .find(|job| job.steps.iter().any(|step| step.run.as_ref() == Some(&e2e)))
        .unwrap_or_else(|| panic!("web.yml does not run {e2e}"))
        .steps
        .iter()
        .filter_map(|step| step.run.as_deref())
        .collect();
    let installed = runs.iter().position(|run| *run == install.join(" "));
    let tested = runs.iter().position(|run| *run == e2e);
    assert!(
        installed.is_some() && installed < tested,
        "web.yml does not install the browser before {e2e}: {runs:?}"
    );
}

#[test]
fn actionlint_and_shellcheck_have_the_same_versions_and_checksums() {
    for name in [
        "ACTIONLINT_VERSION",
        "ACTIONLINT_SHA256",
        "SHELLCHECK_VERSION",
        "SHELLCHECK_SHA256",
    ] {
        let image = after(DOCKERFILE, &format!("ARG {name}="));
        assert_eq!(after(REPO_YML, &format!("{name}: \"")), image, "{name}");
    }
    // The Linux job of ios.yml runs shellcheck on the scripts of the macOS jobs.
    for name in ["SHELLCHECK_VERSION", "SHELLCHECK_SHA256"] {
        let image = after(DOCKERFILE, &format!("ARG {name}="));
        assert_eq!(ios_env(name), image, "{name} in ios.yml");
    }
}

/// The value of the one line of `text` that starts with `prefix`, after its indentation: the rest
/// of the line, without its quotes. Panics when there is no such line, or more than one.
fn value<'a>(text: &'a str, prefix: &str) -> &'a str {
    let values: Vec<&str> = text
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix(prefix))
        .collect();
    let [value] = values.as_slice() else {
        panic!("{} lines start with `{prefix}`", values.len());
    };
    let value = value.trim();
    value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .unwrap_or(value)
}

/// A version of the catalog of the android lane, `android/gradle/libs.versions.toml`.
fn catalog(key: &str) -> &'static str {
    value(CATALOG, &format!("{key} = "))
}

#[test]
fn value_reads_one_line_and_its_quotes_only() {
    assert_eq!(value("a\n  KEY: \"x y;z\"\nb", "KEY: "), "x y;z");
    assert_eq!(value("ARG KEY=1.2+3 \n", "ARG KEY="), "1.2+3");
    assert_eq!(value("KEY: \"a", "KEY: "), "\"a");
    for text in ["", "KEY: 1\nKEY: 2", "# KEY: 1"] {
        let read = std::panic::catch_unwind(|| value(text, "KEY: "));
        assert!(read.is_err(), "{text:?}");
    }
}

/// The JDK, the sdkmanager and the packages of the Android SDK, and OSV-Scanner of the android
/// lane: the Coder image installs the versions, and checks the checksums, of its workflows.
#[test]
fn the_tools_of_android_are_the_same_in_ci_and_in_the_workspace() {
    let both = &[ANDROID_YML, ANDROID_EMULATOR_YML][..];
    for (name, workflows) in [
        ("JDK_VERSION", both),
        ("JDK_SHA256", both),
        ("ANDROID_CMDLINE_TOOLS", both),
        ("ANDROID_CMDLINE_TOOLS_SHA256", both),
        ("ANDROID_PACKAGES", both),
        ("OSV_SCANNER_VERSION", &[ANDROID_YML][..]),
        ("OSV_SCANNER_SHA256", &[ANDROID_YML][..]),
    ] {
        let image = value(DOCKERFILE, &format!("ARG {name}="));
        for workflow in workflows {
            assert_eq!(value(workflow, &format!("{name}: ")), image, "{name}");
        }
    }
}

/// Gradle fails when a package of the SDK it needs is missing: the image and the workflows
/// install the platform, the build tools and the NDK of the catalog, and nothing else.
#[test]
fn the_packages_of_the_android_sdk_are_the_ones_of_the_gradle_build() {
    let packages = format!(
        "platforms;android-{} build-tools;{} ndk;{}",
        catalog("compileSdk"),
        catalog("buildTools"),
        catalog("ndk")
    );
    assert_eq!(value(DOCKERFILE, "ARG ANDROID_PACKAGES="), packages);
}

/// cargo-ndk builds the core with the NDK of the catalog wherever it runs. The runners of GitHub
/// come with other NDKs, which their environment names: the Gradle task that runs cargo-ndk sets
/// each variable cargo-ndk 4 reads, in the order it reads them, to the NDK of the build; the
/// workflows and the image set the two that the runners set, to the NDK they install.
#[test]
fn cargo_ndk_builds_with_the_ndk_of_the_gradle_build_everywhere() {
    let ndk = catalog("ndk");
    let mut at = 0;
    for variable in [
        "ANDROID_NDK_HOME",
        "ANDROID_NDK_ROOT",
        "ANDROID_NDK_PATH",
        "NDK_HOME",
    ] {
        let line = format!("environment(\"{variable}\", ");
        assert_eq!(value(APP_BUILD, &line), "ndkPath)", "{variable}");
        let found = APP_BUILD.find(&line).unwrap();
        assert!(found > at, "{variable} is out of the order of cargo-ndk");
        at = found;
    }
    let runner = format!("/usr/local/lib/android/sdk/ndk/{ndk}");
    for (name, workflow) in [
        ("android.yml", ANDROID_YML),
        ("android-emulator.yml", ANDROID_EMULATOR_YML),
    ] {
        for variable in ["ANDROID_NDK_HOME", "ANDROID_NDK_ROOT"] {
            assert_eq!(
                value(workflow, &format!("{variable}: ")),
                runner,
                "{name}: {variable}"
            );
        }
    }
    let image = format!("/opt/android-sdk/ndk/{ndk}");
    assert_eq!(
        instruction(DOCKERFILE, "ENV ANDROID_NDK_HOME="),
        [image.clone(), format!("ANDROID_NDK_ROOT={image}")]
    );
    assert_eq!(
        value(DOCKERFILE, "ENV JAVA_HOME="),
        "/opt/jdk ANDROID_HOME=/opt/android-sdk"
    );
}

/// The emulator tests run on the oldest API the app supports and on the one it targets, in its
/// first release (the system images of the emulator come with the major releases only).
#[test]
fn the_emulator_tests_run_on_the_oldest_and_the_newest_api() {
    let levels = value(ANDROID_EMULATOR_YML, "api-level: [");
    let expected = format!("\"{}\", \"{}.0\"]", catalog("minSdk"), catalog("targetSdk"));
    assert_eq!(levels, expected);
    assert_eq!(
        catalog("compileSdk").split('.').next(),
        Some(catalog("targetSdk")),
        "the app targets the API it compiles against"
    );
}

/// Every action of the emulator workflow, which `verify` does not replay, is pinned by commit.
#[test]
fn the_actions_of_the_emulator_workflow_are_pinned_by_commit() {
    let workflow = xtask::workflow::read(ANDROID_EMULATOR_YML).unwrap();
    let actions: Vec<String> = workflow
        .jobs
        .into_iter()
        .flat_map(|job| job.steps)
        .filter_map(|step| step.uses)
        .collect();
    assert_eq!(actions.len(), 9, "{actions:?}");
    for action in actions {
        let commit = action.split_once('@').map_or("", |(_, commit)| commit);
        assert!(
            commit.len() == 40 && commit.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')),
            "{action}"
        );
    }
}

/// The step of an android job that downloads what Gradle needs, and the cache that keeps it: the
/// modules and the distribution, by the files that name them (the wrapper, the catalog and the
/// checksums of android/gradle, and the lockfiles).
const GRADLE_DOWNLOAD: &str = "Download the dependencies of Gradle";
const GRADLE_CACHE_PATH: &str = "~/.gradle/caches/modules-2\n~/.gradle/wrapper/dists\n";
const GRADLE_CACHE_KEY: &str =
    "gradle-dependencies-${{ hashFiles('android/gradle/**', 'android/**/*.lockfile') }}";

/// The jobs that download before they run Gradle: the emulator jobs, and the `android` job, where
/// a repository that refused a download failed the build or the tests (#40).
fn gradle_jobs() -> [(&'static str, Job); 2] {
    [
        ("android-emulator.yml", ANDROID_EMULATOR_YML, "emulator"),
        ("android.yml", ANDROID_YML, "android"),
    ]
    .map(|(name, text, id)| {
        let jobs = xtask::workflow::read(text).unwrap().jobs;
        (name, jobs.into_iter().find(|job| job.id == id).unwrap())
    })
}

/// The index of the one step of `job` that `is` takes. Panics when there is none, or several.
fn step_at(job: &Job, what: &str, is: impl Fn(&Step) -> bool) -> usize {
    let found: Vec<usize> = (0..job.steps.len())
        .filter(|index| is(&job.steps[*index]))
        .collect();
    let [index] = found.as_slice() else {
        panic!("{}: {} steps for {what}", job.id, found.len());
    };
    *index
}

/// What a step gives a shell: its `run`, or the script of the emulator runner.
fn shell(step: &Step) -> &str {
    let script = || step.with.iter().find(|(input, _)| input == "script");
    step.run
        .as_deref()
        .or_else(|| script().map(|(_, script)| script.as_str()))
        .unwrap_or("")
}

/// Each android job downloads everything Gradle needs in one step, into the Gradle home that its
/// cache restored, before any other step runs Gradle or starts an emulator. setup-gradle leaves
/// the Gradle home to that cache: its own was saved by a build that had failed.
#[test]
fn the_android_jobs_download_what_gradle_needs_before_they_run_it() {
    let pairs = |list: &[(&str, &str)]| -> Vec<(String, String)> {
        let pair = |(input, value): &(&str, &str)| ((*input).to_owned(), (*value).to_owned());
        list.iter().map(pair).collect()
    };
    let uses =
        |step: &Step, action: &str| step.uses.as_deref().is_some_and(|u| u.starts_with(action));
    for (name, job) in gradle_jobs() {
        let setup = step_at(&job, "setup-gradle", |step| uses(step, "gradle/actions/"));
        let provider = [
            ("cache-provider", "external"),
            ("validate-wrappers", "true"),
        ];
        assert_eq!(job.steps[setup].with, pairs(&provider), "{name}");
        let cache = step_at(&job, "the cache of Gradle", |step| {
            uses(step, "actions/cache@") && step.with.iter().any(|(_, v)| v == GRADLE_CACHE_PATH)
        });
        let kept = [("path", GRADLE_CACHE_PATH), ("key", GRADLE_CACHE_KEY)];
        assert_eq!(job.steps[cache].with, pairs(&kept), "{name}");
        let download = step_at(&job, GRADLE_DOWNLOAD, |step| {
            step.name.as_deref() == Some(GRADLE_DOWNLOAD)
        });
        assert!(setup < cache && cache < download, "{name}: {job:?}");
        let first = (0..job.steps.len()).find(|index| {
            let step = &job.steps[*index];
            *index != download && (shell(step).contains("gradlew") || uses(step, "ReactiveCircus/"))
        });
        assert!(first > Some(download), "{name}: Gradle runs at {first:?}");
    }
    let android = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../android");
    for file in [
        "gradle/wrapper/gradle-wrapper.properties",
        "gradle/libs.versions.toml",
        "gradle/verification-metadata.xml",
        "buildscript-gradle.lockfile",
        "app/gradle.lockfile",
    ] {
        assert!(android.join(file).is_file(), "the key hashes no {file}");
    }
}

/// After the download, both runs of the tests on the emulator run Gradle offline: a module that
/// is missing fails them, and no repository can. The build before them stays online: `--offline`
/// takes cargo offline too (android/app/build.gradle.kts), before it has fetched its crates.
#[test]
fn the_emulator_tests_run_gradle_offline() {
    let [(_, job), _] = gradle_jobs();
    let runner = |step: &&Step| {
        step.uses
            .as_deref()
            .is_some_and(|u| u.starts_with("ReactiveCircus/"))
    };
    let lines: Vec<&str> = job
        .steps
        .iter()
        .filter(runner)
        .flat_map(|step| shell(step).lines())
        .filter(|line| line.contains("gradlew"))
        .collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    let offline = "sh android/gradlew -p android --offline :app:connectedDebugAndroidTest ";
    for line in lines {
        assert!(line.starts_with(offline), "{line}");
    }
}

/// The download step of `job`, run by bash as the runner runs it, in a directory whose
/// `android/gradlew` fails `failures` times, then passes, and with a `sleep` that only writes its
/// time: the exit code of the step, the arguments of each run of Gradle, and each wait.
fn download(job: &Job, failures: u32) -> (Option<i32>, Vec<String>, Vec<String>) {
    static RUN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("gradle-{run}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("android")).unwrap();
    let gradlew = "echo \"$*\" >> runs\n[ \"$(wc -l < runs)\" -gt \"$FAILURES\" ] || exit 7\n";
    std::fs::write(dir.join("android/gradlew"), gradlew).unwrap();
    let step = &job.steps[step_at(job, GRADLE_DOWNLOAD, |step| {
        step.name.as_deref() == Some(GRADLE_DOWNLOAD)
    })];
    let script = format!("sleep() {{ echo \"$1\" >> waits; }}\n{}", shell(step));
    std::fs::write(dir.join("step.sh"), script).unwrap();
    let status = std::process::Command::new("bash")
        .args(["-e", "step.sh"])
        .current_dir(&dir)
        .env("FAILURES", failures.to_string())
        .output()
        .unwrap()
        .status;
    let lines = |file: &str| -> Vec<String> {
        let text = std::fs::read_to_string(dir.join(file)).unwrap_or_default();
        text.lines().map(str::to_owned).collect()
    };
    (status.code(), lines("runs"), lines("waits"))
}

/// A repository that refuses a download costs a wait and another attempt, of the download alone:
/// three at most, each after a longer wait. A fourth failure fails the step, with the exit code
/// of Gradle. No step that builds or tests is tried again (the drift tests of `verify`).
#[test]
fn the_download_of_gradle_is_tried_again_three_times_at_most() {
    let waits = ["30", "60", "120"];
    for (name, job) in gradle_jobs() {
        for (failures, code, runs, waited) in [
            (0, 0, 1, &waits[..0]),
            (1, 0, 2, &waits[..1]),
            (3, 0, 4, &waits[..]),
            (4, 7, 4, &waits[..]),
            (9, 7, 4, &waits[..]),
        ] {
            let (status, ran, slept) = download(&job, failures);
            assert_eq!(status, Some(code), "{name}, {failures} failures");
            assert_eq!(
                ran,
                vec!["-p android resolveDependencies"; runs],
                "{name}, {failures} failures"
            );
            assert_eq!(slept, waited, "{name}, {failures} failures");
        }
    }
}

/// The android workflows run on every PR that changes what the app builds from: its lane, the
/// Rust core and its bindings, the contracts, the tokens, the built style of the map and the
/// texts, the Rust toolchain. The sources of the style are not built into the app: only
/// style/dist is.
#[test]
fn the_android_workflows_run_on_what_the_app_builds_from() {
    let shared = [
        "android/**",
        "core/**",
        "ffi/**",
        "contracts/**",
        "design/dist/**",
        "style/dist/**",
        "strings/**",
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
    ];
    for (name, text, own) in [
        (
            "android.yml",
            ANDROID_YML,
            &["xtask/src/pitest.rs", ".github/workflows/android.yml"][..],
        ),
        (
            "android-emulator.yml",
            ANDROID_EMULATOR_YML,
            &[".github/workflows/android-emulator.yml"][..],
        ),
    ] {
        let workflow = xtask::workflow::read(text).unwrap();
        assert_eq!(workflow.paths, [&shared[..], own].concat(), "{name}");
    }
}

/// The ios workflow runs on every PR that changes what the app, or the tests of `SchussKit`,
/// read: the lane, the Rust core and its bindings, the contracts, the fixtures, the tokens, the
/// built style of the map and the texts, the Rust toolchain.
#[test]
fn the_ios_workflow_runs_on_what_the_app_builds_from() {
    let workflow = xtask::workflow::read(IOS_YML).unwrap();
    assert_eq!(
        workflow.paths,
        [
            "ios/**",
            "ffi/**",
            "core/**",
            "contracts/**",
            "fixtures/**",
            "design/dist/**",
            "style/dist/**",
            "strings/**",
            "Cargo.toml",
            "Cargo.lock",
            "rust-toolchain.toml",
            ".github/workflows/ios.yml",
        ]
    );
}

/// The wrapper checks the distribution it downloads, a binary one, against its checksum.
#[test]
fn the_gradle_wrapper_checks_the_checksum_of_its_distribution() {
    let checksum = value(WRAPPER, "distributionSha256Sum=");
    assert!(
        checksum.len() == 64 && checksum.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')),
        "{checksum}"
    );
    let url = value(WRAPPER, "distributionUrl=");
    let version = url
        .strip_prefix("https\\://services.gradle.org/distributions/gradle-")
        .and_then(|rest| rest.strip_suffix("-bin.zip"));
    assert!(
        version.is_some_and(|version| version.split('.').all(|part| part.parse::<u32>().is_ok())),
        "{url}"
    );
    assert_eq!(value(WRAPPER, "validateDistributionUrl="), "true");
}

/// The words of the Dockerfile instruction that starts with `prefix`, over its continued lines.
fn instruction<'a>(dockerfile: &'a str, prefix: &str) -> Vec<&'a str> {
    let mut lines = dockerfile
        .lines()
        .skip_while(|line| !line.starts_with(prefix));
    let mut line = lines
        .next()
        .and_then(|line| line.strip_prefix(prefix))
        .unwrap_or_else(|| panic!("no `{prefix}` in the Dockerfile"));
    let mut words = Vec::new();
    loop {
        let continued = line.trim_end().strip_suffix('\\');
        words.extend(continued.unwrap_or(line).split_whitespace());
        match (continued, lines.next()) {
            (Some(_), Some(next)) => line = next,
            _ => return words,
        }
    }
}

#[test]
fn the_no_std_targets_are_installed_in_ci_and_in_the_workspace() {
    let targets = xtask::no_std::TARGETS;
    let image = instruction(DOCKERFILE, "RUN rustup target add ");
    assert_eq!(image, targets, "the Dockerfile installs other targets");
    let install = format!("rustup target add {}", targets.join(" "));
    let stage = xtask::verify::STAGES
        .iter()
        .find(|stage| stage.name == "no-std")
        .unwrap()
        .command
        .join(" ");
    let jobs = xtask::workflow::read(RUST_YML).unwrap().jobs;
    let runs: Vec<&str> = jobs
        .iter()
        .find(|job| {
            job.steps
                .iter()
                .any(|step| step.run.as_ref() == Some(&stage))
        })
        .unwrap_or_else(|| panic!("rust.yml does not run {stage}"))
        .steps
        .iter()
        .filter_map(|step| step.run.as_deref())
        .collect();
    let installed = runs.iter().position(|run| *run == install);
    let built = runs.iter().position(|run| *run == stage);
    assert!(
        installed < built && installed.is_some(),
        "the job of {stage} does not run `{install}` first: {runs:?}"
    );
}

#[test]
fn instruction_reads_the_continued_lines() {
    let dockerfile = "RUN a \\\n    b c \\\n  d\nRUN e\nRUN f \\";
    assert_eq!(instruction(dockerfile, "RUN a"), ["b", "c", "d"]);
    assert_eq!(instruction(dockerfile, "RUN "), ["a", "b", "c", "d"]);
    assert_eq!(instruction(dockerfile, "RUN e"), Vec::<&str>::new());
    assert_eq!(instruction(dockerfile, "RUN f"), Vec::<&str>::new());
}

#[test]
fn the_rust_and_ffi_ci_run_on_every_pull_request() {
    // Every lane reads the Rust core: a filter of paths would skip its checks on a PR that
    // changes something it reads (docs/decisions/0007-coeur-no-std.md). The bindings that
    // ffi.yml checks change with the core and the contract too, outside ffi/ and wasm/.
    for (name, text) in [("rust.yml", RUST_YML), ("ffi.yml", FFI_YML)] {
        let workflow = xtask::workflow::read(text).unwrap();
        assert_eq!(
            workflow.pull_request,
            ["types"],
            "on.pull_request of {name}"
        );
        let keys: Vec<&str> = text
            .lines()
            .filter_map(|line| line.trim_start().split(':').next())
            .collect();
        assert!(
            !keys.iter().any(|key| key.starts_with("paths")),
            "{name} filters its runs by paths"
        );
    }
}

#[test]
fn the_web_ci_runs_on_every_change_of_what_the_app_reads() {
    // vite.config.ts lets the app read its contracts outside web/: a PR that changes one of them
    // runs web.yml, as one that changes the lane, its npm audit or the workflow does. A change of
    // xtask/ needs no run of web.yml, which runs no code of xtask; rust.yml checks it on every PR.
    let allow = VITE_CONFIG
        .split_once("allow: [")
        .and_then(|(_, rest)| rest.split_once(']'))
        .map(|(list, _)| list)
        .expect("vite.config.ts has no server.fs.allow");
    let mut expected: Vec<String> = allow
        .split(',')
        .map(|entry| entry.trim().trim_matches('\''))
        .filter(|entry| *entry != ".")
        .map(|entry| {
            let dir = entry
                .strip_prefix("../")
                .unwrap_or_else(|| panic!("{entry} is not outside web/"));
            format!("{dir}/**")
        })
        .chain(
            [
                "web/**",
                "scripts/ci/npm-audit.mjs",
                "scripts/ci/npm-audit-allow-web.json",
                ".github/workflows/web.yml",
            ]
            .map(str::to_owned),
        )
        .collect();
    expected.sort();
    let mut paths = xtask::workflow::read(WEB_YML).unwrap().paths;
    paths.sort();
    assert_eq!(paths, expected);
}

/// The style CI runs on every change of what style/ reads outside itself: a PR that changes the
/// tokens of design/dist/, the reference resort or the bundle schema checks the committed styles
/// again, as one that changes the lane, its npm audit or the workflow does.
#[test]
fn the_style_ci_runs_on_every_change_of_what_the_style_reads() {
    let paths = xtask::workflow::read(STYLE_YML).unwrap().paths;
    let covered = |path: &str| {
        paths.iter().any(|entry| {
            entry == path
                || entry
                    .strip_suffix("**")
                    .is_some_and(|dir| path.starts_with(dir))
        })
    };
    let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."));
    let mut outside = 0;
    for dir in ["style", "style/tests"] {
        for entry in std::fs::read_dir(root.join(dir)).unwrap() {
            let file = entry.unwrap().path();
            if file.extension().is_none_or(|extension| extension != "mjs") {
                continue;
            }
            let text = std::fs::read_to_string(&file).unwrap();
            // Each string that starts with ../, resolved from the directory of its file.
            for relative in text
                .split(['\'', '"', '`'])
                .filter(|part| part.starts_with("../"))
            {
                let mut base: Vec<&str> = dir.split('/').collect();
                let mut path = relative;
                while let Some(rest) = path.strip_prefix("../") {
                    base.pop();
                    path = rest;
                }
                if base.is_empty() {
                    outside += 1;
                    assert!(
                        covered(path),
                        "{} reads {path}, outside the paths of style.yml",
                        file.display()
                    );
                }
            }
        }
    }
    assert!(outside >= 4, "style/ reads {outside} files outside itself");
    for own in [
        "style/**",
        "scripts/ci/npm-audit.mjs",
        "scripts/ci/npm-audit-allow-style.json",
        ".github/workflows/style.yml",
    ] {
        assert!(covered(own), "{own}");
    }
}

/// Whether `image` names an image by the digest of its index.
fn pinned(image: &str) -> bool {
    image.split_once("@sha256:").is_some_and(|(_, digest)| {
        digest.len() == 64 && digest.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
    })
}

/// The images the Dockerfile pulls: every `FROM`, in any case, and every `COPY --from=` that
/// names an image rather than a stage of the build.
fn pulled_images(dockerfile: &str) -> Vec<&str> {
    let mut stages = Vec::new();
    let mut images = Vec::new();
    for line in dockerfile.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words
            .first()
            .map(|word| word.to_ascii_uppercase())
            .as_deref()
        {
            Some("FROM") => {
                images.extend(words.get(1).copied());
                if let [.., keyword, stage] = words.as_slice()
                    && keyword.eq_ignore_ascii_case("as")
                {
                    stages.push(*stage);
                }
            }
            Some("COPY" | "ADD") => {
                for word in &words {
                    if let Some(source) = word.strip_prefix("--from=")
                        && !stages.contains(&source)
                    {
                        images.push(source);
                    }
                }
            }
            _ => {}
        }
    }
    images
}

#[test]
fn the_workspace_images_are_pinned_by_digest() {
    let images = pulled_images(DOCKERFILE);
    assert_eq!(images.len(), 2, "{images:?}");
    for image in images {
        assert!(pinned(image), "{image}");
    }
}

#[test]
fn pulled_images_sees_every_way_to_pull_an_image() {
    let dockerfile = "from a:1 AS base\nCOPY --from=base /x /x\nCOPY --from=b:2 /y /y\n\
                      ADD --from=c:3 /z /z\nFROM d:4\nRUN echo FROM e\n";
    assert_eq!(pulled_images(dockerfile), ["a:1", "b:2", "c:3", "d:4"]);
    let digest = "0123456789abcdef".repeat(4);
    assert!(pinned(&format!("rust:1@sha256:{digest}")));
    assert!(!pinned("rust:1"));
    assert!(!pinned(&format!("rust:1@sha256:{}", &digest[1..])));
    assert!(!pinned(&format!("rust:1@sha256:{}", digest.to_uppercase())));
}

#[test]
fn after_reads_a_version_and_stops_at_its_end() {
    assert_eq!(after("x tool@1.2.3,next", "tool@"), "1.2.3");
    assert_eq!(
        after("FROM rust:1.100.1-bookworm\n", "FROM rust:"),
        "1.100.1-bookworm"
    );
    assert_eq!(after("v: \"abc123\"", "v: \""), "abc123");
    assert_eq!(after("end tool@9.", "tool@"), "9");
    assert_eq!(all_after("a@1 b a@2\na@3", "a@"), ["1", "2", "3"]);
}

/// The value of `name` that the top-level `env:` of ios.yml sets, between its quotes. Panics when
/// it sets it other than once, at the top level.
fn ios_env(name: &str) -> &'static str {
    let set = format!("\n  {name}: \"");
    assert_eq!(
        IOS_YML.matches(&set).count(),
        1,
        "ios.yml sets {name} once, in env"
    );
    let rest = &IOS_YML[IOS_YML.find(&set).unwrap() + set.len()..];
    let value = &rest[..rest.find('"').unwrap()];
    assert!(!value.is_empty() && !value.contains('$'), "{name}: {value}");
    value
}

/// Whether `text` is 64 lower-case hexadecimal digits, a SHA-256.
fn sha256(text: &str) -> bool {
    text.len() == 64 && text.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
}

/// `swift test` of `SchussKit` in Coder replays the Linux job of ios.yml only with its Swift: the
/// same release, each for its system, the Debian 12 of the image and the Ubuntu of the job.
#[test]
fn swift_has_the_same_version_in_ci_and_in_the_workspace() {
    let version = after(DOCKERFILE, "ARG SWIFT_VERSION=");
    assert_eq!(ios_env("SWIFT_VERSION"), version);
    assert!(
        sha256(after(DOCKERFILE, "ARG SWIFT_SHA256=")),
        "the Dockerfile"
    );
    assert!(sha256(ios_env("SWIFT_SHA256")), "ios.yml");
    assert!(after(DOCKERFILE, "FROM rust:").ends_with("-bookworm"));
    for (name, text, tarball) in [
        (
            "Dockerfile",
            DOCKERFILE,
            "/debian12/swift-${SWIFT_VERSION}-RELEASE/swift-${SWIFT_VERSION}-RELEASE-debian12.tar.gz",
        ),
        (
            "ios.yml",
            IOS_YML,
            "/ubuntu2404/swift-${SWIFT_VERSION}-RELEASE/swift-${SWIFT_VERSION}-RELEASE-ubuntu24.04.tar.gz",
        ),
    ] {
        assert_eq!(text.matches(tarball).count(), 1, "{name}: {tarball}");
        assert_eq!(text.matches("download.swift.org").count(), 1, "{name}");
        assert!(
            text.contains("echo \"${SWIFT_SHA256}  "),
            "{name} checks no checksum"
        );
    }
    // The job that installs the Ubuntu tarball runs on that Ubuntu, and it runs the tests.
    let jobs = xtask::workflow::read(IOS_YML).unwrap().jobs;
    let installs = jobs
        .iter()
        .find(|job| {
            job.steps.iter().any(|step| {
                step.run
                    .as_deref()
                    .is_some_and(|run| run.contains("ubuntu24.04.tar.gz"))
            })
        })
        .expect("no job of ios.yml installs Swift");
    assert_eq!(installs.runs_on.as_deref(), Some("ubuntu-24.04"));
    let stage = xtask::verify::STAGES
        .iter()
        .find(|stage| stage.name == "ios-kit")
        .unwrap()
        .command
        .join(" ");
    assert!(
        installs
            .steps
            .iter()
            .any(|step| step.run.as_deref() == Some(stage.as_str())),
        "the job that installs Swift does not run {stage}"
    );
}

/// The tests of `SchussKit` run in a time zone other than UTC, the one of the runners and of the
/// workspace: on Linux, in the job and in `verify`, and under Muter. No other step of ios.yml has
/// it.
#[test]
fn the_tests_of_schuss_kit_run_in_the_same_time_zone_in_ci_and_in_verify() {
    const ZONE: &str = "Pacific/Kiritimati";
    let stage = xtask::verify::STAGES
        .iter()
        .find(|stage| stage.name == "ios-kit")
        .unwrap();
    assert_eq!(stage.env(), [("TZ", ZONE)]);
    let workflow = &yaml_rust2::YamlLoader::load_from_str(IOS_YML).unwrap()[0];
    let zones: Vec<(&str, &str)> = workflow["jobs"]
        .as_hash()
        .unwrap()
        .values()
        .flat_map(|job| job["steps"].as_vec().unwrap())
        .filter_map(|step| Some((step["run"].as_str()?, step["env"]["TZ"].as_str()?)))
        .collect();
    let tests = stage.command.join(" ");
    assert_eq!(
        zones,
        [(tests.as_str(), ZONE), ("bash ios/scripts/mutate.sh", ZONE)]
    );
    // Neither the workflow nor a job sets it for all its steps.
    assert_eq!(IOS_YML.matches("TZ:").count(), zones.len());
}

/// The files of the ios lane that the macOS jobs run or read: its scripts, the spec of its
/// Xcode project, and the configuration of Muter.
fn macos_files() -> Vec<(String, String)> {
    let ios = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ios");
    let mut paths: Vec<std::path::PathBuf> = std::fs::read_dir(ios.join("scripts"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    paths.sort();
    paths.push(ios.join("project.yml"));
    paths.push(ios.join("SchussKit/muter.conf.yml"));
    paths
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(&path).unwrap();
            (path.display().to_string(), text)
        })
        .collect()
}

/// Whether `text` writes the version `version` itself: a run of digits and dots that is the
/// version, as in `Xcode_27.2.app` for 27.2, but not `17.0` for 17.
fn writes_version(text: &str, version: &str) -> bool {
    text.split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .any(|run| run.trim_matches('.') == version)
}

/// Xcode, its simulator, `XcodeGen` and Muter are each pinned once, in the env of ios.yml: the
/// scripts and the spec of the lane read each pin from there, and never write its value.
#[test]
fn each_pin_of_the_macos_jobs_is_set_in_one_place() {
    let files = macos_files();
    assert!(files.len() > 2, "{files:?}");
    for name in [
        "XCODE_VERSION",
        "SIMULATOR",
        "SIMULATOR_OS",
        "XCODEGEN_VERSION",
        "XCODEGEN_SHA256",
        "MUTER_VERSION",
        "MUTER_SHA256",
    ] {
        let value = ios_env(name);
        let read = format!("${{{name}}}");
        assert!(
            files.iter().any(|(_, text)| text.contains(&read)),
            "no script of the lane reads {read}"
        );
        for (path, text) in &files {
            let written = if value.chars().all(|c| c.is_ascii_digit() || c == '.') {
                writes_version(text, value)
            } else {
                text.contains(value)
            };
            assert!(!written, "{path} writes {value}, the pin of {name}");
        }
    }
    assert!(sha256(ios_env("XCODEGEN_SHA256")));
    assert!(sha256(ios_env("MUTER_SHA256")));
}

#[test]
fn writes_version_finds_a_version_and_only_it() {
    assert!(writes_version("/Applications/Xcode_27.2.app", "27.2"));
    assert!(writes_version("OS=27.2", "27.2"));
    assert!(writes_version("muter-17-macos", "17"));
    assert!(writes_version("download/2.49.1/xcodegen.zip", "2.49.1"));
    assert!(!writes_version("iOS: \"17.0\"", "17"));
    assert!(!writes_version("Xcode_${XCODE_VERSION}.app", "27.2"));
    assert!(!writes_version("27.21 127.2 2.49.10", "27.2"));
    assert!(!writes_version("x", "27.2"));
}

/// The macOS jobs run on the image of the Xcode they select, `xcode-` and its major version:
/// another image would not have it. actionlint knows that label from its configuration only.
#[test]
fn the_macos_jobs_run_on_the_image_of_their_xcode() {
    let major = ios_env("XCODE_VERSION").split('.').next().unwrap();
    let label = format!("xcode-{major}");
    let jobs = xtask::workflow::read(IOS_YML).unwrap().jobs;
    let macos: Vec<&str> = jobs
        .iter()
        .filter_map(|job| job.runs_on.as_deref())
        .filter(|runs_on| !runs_on.starts_with("ubuntu-"))
        .collect();
    assert_eq!(macos, [label.as_str(), label.as_str()], "{jobs:?}");
    let labels: Vec<&str> = ACTIONLINT_YAML
        .lines()
        .filter_map(|line| line.trim().strip_prefix("- "))
        .collect();
    assert_eq!(
        labels,
        [label.as_str()],
        "the runner labels of .github/actionlint.yaml"
    );
}

/// Only `swift` of its toolchain is on the PATH of the workspace, linked into /usr/local/bin: it
/// finds `swift test`, `swift run` and `swift format` next to itself, and the clang, lld and LLVM
/// tools of the toolchain, which the Ubuntu of the CI does not have, stay off the PATH.
#[test]
fn only_swift_of_its_toolchain_is_on_the_path_of_the_workspace() {
    let link = "ln -s /opt/swift/usr/bin/swift /usr/local/bin/swift";
    assert_eq!(
        DOCKERFILE.matches(link).count(),
        1,
        "the Dockerfile: {link}"
    );
    assert_eq!(
        DOCKERFILE.matches("/opt/swift/usr/bin").count(),
        1,
        "the Dockerfile names the binaries of the toolchain outside {link}"
    );
    for line in DOCKERFILE
        .lines()
        .filter(|line| !line.starts_with('#') && line.contains("PATH"))
    {
        assert!(!line.contains("/opt/swift"), "the Dockerfile: {line}");
    }
}

/// The version of the workspace in Cargo.toml, which `core_version()` returns.
fn workspace_version() -> &'static str {
    let section = &CARGO_TOML[CARGO_TOML.find("[workspace.package]\n").unwrap()..];
    let line = section
        .lines()
        .find(|line| line.starts_with("version = \""))
        .unwrap();
    line.strip_prefix("version = \"")
        .unwrap()
        .strip_suffix('"')
        .unwrap()
}

/// The app has the name of the text `app.name` of strings/fr.json on the home screen, and the
/// version of the core, which the shell shows, in its Info.plist.
#[test]
fn the_app_is_named_and_versioned_as_the_contract_and_the_core() {
    let texts: serde_json::Value = serde_json::from_str(FR_JSON).unwrap();
    let name = texts["app.name"].as_str().unwrap();
    let project = &yaml_rust2::YamlLoader::load_from_str(PROJECT_YML).unwrap()[0];
    assert_eq!(
        project["targets"]["Schuss"]["settings"]["base"]["INFOPLIST_KEY_CFBundleDisplayName"]
            .as_str(),
        Some(name),
        "the name of the app in ios/project.yml"
    );
    assert_eq!(
        project["settings"]["base"]["MARKETING_VERSION"].as_str(),
        Some(workspace_version()),
        "the version of the app in ios/project.yml"
    );
}

/// The keys of a mapping of ios/project.yml, in alphabetical order: the order of the file means
/// nothing.
fn keys(mapping: &yaml_rust2::Yaml) -> Vec<&str> {
    let mut keys: Vec<_> = mapping
        .as_hash()
        .unwrap()
        .keys()
        .map(|key| key.as_str().unwrap())
        .collect();
    keys.sort_unstable();
    keys
}

/// The iOS app takes `SchussKit` from the lane and two packages from the network, each by its
/// address and one exact version: ios/project.yml asks for it, ios/Package.resolved holds the
/// same version, and the table of decision 0014 names that one alone.
#[test]
fn the_packages_of_the_ios_app_are_exact_and_named_by_the_decision() {
    let project = &yaml_rust2::YamlLoader::load_from_str(PROJECT_YML).unwrap()[0];
    let packages = &project["packages"];
    assert_eq!(
        keys(packages),
        ["MapLibre", "SchussKit", "SnapshotTesting"],
        "the packages of ios/project.yml"
    );
    assert_eq!(keys(&packages["SchussKit"]), ["path"]);
    assert_eq!(packages["SchussKit"]["path"].as_str(), Some("SchussKit"));

    let resolved: serde_json::Value = serde_json::from_str(PACKAGE_RESOLVED).unwrap();
    for (name, url, row) in [
        (
            "MapLibre",
            "https://github.com/maplibre/maplibre-gl-native-distribution",
            "| MapLibre Native |",
        ),
        (
            "SnapshotTesting",
            "https://github.com/pointfreeco/swift-snapshot-testing",
            "| swift-snapshot-testing |",
        ),
    ] {
        let package = &packages[name];
        assert_eq!(keys(package), ["exactVersion", "url"], "{name}");
        assert_eq!(package["url"].as_str(), Some(url), "{name}");
        let version = package["exactVersion"].as_str().unwrap();
        let pin = resolved["pins"]
            .as_array()
            .unwrap()
            .iter()
            .find(|pin| pin["location"] == url)
            .unwrap_or_else(|| panic!("ios/Package.resolved has no {name}"));
        assert_eq!(pin["state"]["version"], version, "{name}");
        let named: Vec<_> = IOS_DECISION
            .lines()
            .filter_map(|line| line.strip_prefix(row))
            .map(|cells| cells.split('|').next().unwrap().trim())
            .collect();
        assert_eq!(named, [version], "`{row}` in decision 0014");
    }
}

/// The iOS app embeds the built styles of the map where they are, as the folder `dist` of its
/// bundle, and nothing else of style/: `MapStyle.bundled(for:)` reads them there.
#[test]
fn the_ios_app_embeds_the_built_style_of_the_map() {
    let project = &yaml_rust2::YamlLoader::load_from_str(PROJECT_YML).unwrap()[0];
    let styles: Vec<_> = project["targets"]["Schuss"]["sources"]
        .as_vec()
        .unwrap()
        .iter()
        // A source is its path alone, or a mapping with a path.
        .map(|source| (source["path"].as_str().or(source.as_str()).unwrap(), source))
        .filter(|(path, _)| path.contains("style"))
        .map(|(path, source)| (path, source["type"].as_str(), source["buildPhase"].as_str()))
        .collect();
    assert_eq!(
        styles,
        [("../style/dist", Some("folder"), Some("resources"))]
    );
}

/// The macOS jobs run every test of the app, and sign nothing: test.sh builds the scheme whose
/// test action holds both test targets, then tests each of these targets, with no test left out;
/// ipa.sh builds without signing, and nothing gives the project a team, a profile or an
/// entitlement.
#[test]
fn the_macos_scripts_run_every_test_and_sign_nothing() {
    for (text, times) in [
        ("xcodebuild ", 2),
        ("xcodebuild build-for-testing \\\n", 1),
        ("xcodebuild test-without-building \\\n", 1),
        ("-scheme Schuss \\\n", 1),
        ("-only-testing", 1),
        ("-only-testing:\"$target\" \\\n", 1),
    ] {
        assert_eq!(TEST_SH.matches(text).count(), times, "test.sh: {text}");
    }
    for option in [
        "-skip-testing",
        "-testPlan",
        "-only-test-configuration",
        "-skip-test-configuration",
        "-test-iterations",
        "-retry-tests-on-failure",
    ] {
        assert!(!TEST_SH.contains(option), "test.sh: {option}");
    }
    let project = &yaml_rust2::YamlLoader::load_from_str(PROJECT_YML).unwrap()[0];
    let tested: Vec<&str> = project["schemes"]["Schuss"]["test"]["targets"]
        .as_vec()
        .unwrap()
        .iter()
        .map(|target| target.as_str().unwrap())
        .collect();
    assert_eq!(tested, ["SchussTests", "SchussUITests"], "ios/project.yml");
    let (_, targets) = TEST_SH.split_once("\nfor target in ").unwrap();
    let mut targets: Vec<&str> = targets.split_once("; do\n").unwrap().0.split(' ').collect();
    targets.sort_unstable();
    assert_eq!(targets, tested, "test.sh");
    assert_eq!(
        IPA_SH.matches("CODE_SIGNING_ALLOWED=NO\n").count(),
        1,
        "ipa.sh"
    );
    for signing in [
        "codesign",
        "DEVELOPMENT_TEAM",
        "CODE_SIGN_IDENTITY",
        "PROVISIONING_PROFILE",
        "-allowProvisioningUpdates",
        "-exportArchive",
        "mobileprovision",
    ] {
        assert!(!IPA_SH.contains(signing), "ipa.sh: {signing}");
    }
    assert_eq!(
        project["settings"]["base"]["DEVELOPMENT_TEAM"].as_str(),
        Some(""),
        "ios/project.yml"
    );
    for setting in [
        "CODE_SIGN_ENTITLEMENTS",
        "PROVISIONING_PROFILE",
        "entitlements",
    ] {
        assert!(!PROJECT_YML.contains(setting), "ios/project.yml: {setting}");
    }
}

/// mutate.sh takes the verdict of muter-verdict.sh, on the files it gave Muter.
#[test]
fn mutate_sh_takes_the_verdict_on_the_files_it_gave_muter() {
    let verdict = "bash ios/scripts/muter-verdict.sh \"$report\" \"${files[@]}\"\n";
    assert_eq!(
        MUTATE_SH.matches(verdict).count(),
        1,
        "mutate.sh: {verdict}"
    );
    assert!(
        MUTATE_SH.ends_with(verdict),
        "mutate.sh does more after the verdict"
    );
}

/// A JSON report of Muter, as the `JsonReporter` of its release `MUTER_VERSION` writes it: for each
/// file, its name, without its directory, and the outcome of the tests on each of its mutants.
fn muter_report(files: &[(&str, &[&str])]) -> String {
    let reports: Vec<String> = files
        .iter()
        .map(|(name, outcomes)| {
            let operators: Vec<String> = outcomes
                .iter()
                .map(|outcome| {
                    format!(
                        r#"{{"mutationPoint":{{"mutationOperatorId":"RemoveSideEffects","position":{{"column":9,"line":1}}}},"mutationSnapshot":{{"after":"removed line","before":"f()","description":"removed line"}},"testSuiteOutcome":"{outcome}"}}"#
                    )
                })
                .collect();
            format!(
                r#"{{"appliedOperators":[{}],"fileName":"{name}","mutationScore":0}}"#,
                operators.join(",")
            )
        })
        .collect();
    format!(
        r#"{{"fileReports":[{}],"globalMutationScore":0,"numberOfKilledMutants":0,"timeElapsed":"1s","totalAppliedMutationOperators":0}}"#,
        reports.join(",")
    )
}

/// ios/scripts/muter-verdict.sh on `report`, for `files`: its exit code, its output and errors.
fn muter_verdict(report: &str, files: &[&str]) -> (Option<i32>, String) {
    static RUN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("muter-{run}.json"));
    std::fs::write(&path, report).unwrap();
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ios/scripts/muter-verdict.sh"
    );
    let output = std::process::Command::new("bash")
        .arg(script)
        .arg(&path)
        .args(files)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    (output.status.code(), text)
}

/// Muter passes when it reports exactly the files it was given, with every mutant killed: a test
/// failed, the tests crashed or ran out of time. Anything else fails, a report of nothing first.
/// Its report names a file without its directory: two given files of the same name fail.
#[test]
fn muter_passes_only_on_every_given_file_with_every_mutant_killed() {
    let files = [
        "Sources/SchussKit/Appearance.swift",
        "Sources/SchussTexts/TextsSource.swift",
    ];
    let killed = muter_report(&[
        ("Appearance.swift", &["failed", "runtimeError"]),
        ("TextsSource.swift", &["timeout"]),
    ]);
    let (code, out) = muter_verdict(&killed, &files);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("3 mutants tested, all killed"), "{out}");
    assert_eq!(muter_verdict(&killed, &[files[1], files[0]]).0, Some(0));
    for outcome in ["passed", "buildError", "noCoverage", "skipped", ""] {
        let report = muter_report(&[
            ("Appearance.swift", &["failed", outcome]),
            ("TextsSource.swift", &["timeout"]),
        ]);
        let (code, out) = muter_verdict(&report, &files);
        assert_eq!(code, Some(1), "{outcome:?}: {out}");
        assert!(
            out.contains("1 of 3 mutants not killed"),
            "{outcome:?}: {out}"
        );
    }
    let other = "Muter reports other files than it was given";
    let appearance = muter_report(&[("Appearance.swift", &["failed"])]);
    for (report, given) in [
        (killed.clone(), &files[..1]),
        (
            killed.clone(),
            &[
                "Sources/SchussKit/Appearance.swift",
                "Sources/SchussKit/Other.swift",
            ][..],
        ),
        (appearance.clone(), &files[..]),
        (muter_report(&[]), &files[..]),
        (
            muter_report(&[
                ("Appearance.swift", &["failed"]),
                ("Appearance.swift", &["failed"]),
            ]),
            &files[..1],
        ),
        (
            muter_report(&[("Sources/SchussKit/Appearance.swift", &["failed"])]),
            &files[..1],
        ),
    ] {
        let (code, out) = muter_verdict(&report, given);
        assert_eq!(code, Some(1), "{given:?}: {out}");
        assert!(out.contains(other), "{given:?}: {out}");
    }
    let twins = [
        "Sources/SchussKit/Appearance.swift",
        "Sources/SchussTexts/Appearance.swift",
    ];
    let both = muter_report(&[
        ("Appearance.swift", &["failed"]),
        ("Appearance.swift", &["failed"]),
    ]);
    let (code, out) = muter_verdict(&both, &twins);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("two of its files have the same name"), "{out}");
    assert_eq!(muter_verdict(&killed, &[]).0, Some(1));
}

/// shellcheck, in `verify` and the Linux job of ios.yml, reads every script of ios/scripts, and
/// only those: the stage names each one, since it runs without a shell to expand a glob.
#[test]
fn shellcheck_reads_every_script_of_the_ios_lane() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../ios/scripts");
    let mut scripts: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .map(|name| format!("ios/scripts/{name}"))
        .collect();
    scripts.sort();
    assert!(
        scripts.iter().all(|script| {
            std::path::Path::new(script).extension() == Some(std::ffi::OsStr::new("sh"))
        }),
        "{scripts:?}"
    );
    let stage = xtask::verify::STAGES
        .iter()
        .find(|stage| stage.name == "ios-shellcheck")
        .unwrap();
    assert_eq!(stage.command[0], "shellcheck");
    assert_eq!(stage.command[1..], scripts);
}

/// The scripts of `dir` and its folders, from the root of the repository, in order.
fn shell_scripts(dir: &str) -> Vec<String> {
    let mut scripts = Vec::new();
    for entry in std::fs::read_dir(format!("{}/../{dir}", env!("CARGO_MANIFEST_DIR"))).unwrap() {
        let entry = entry.unwrap();
        let path = format!("{dir}/{}", entry.file_name().into_string().unwrap());
        if entry.file_type().unwrap().is_dir() {
            scripts.extend(shell_scripts(&path));
        } else if std::path::Path::new(&path).extension() == Some(std::ffi::OsStr::new("sh")) {
            scripts.push(path);
        }
    }
    scripts.sort();
    scripts
}

/// shellcheck, in `verify` and repo.yml, reads every script of scripts/, each named.
#[test]
fn shellcheck_reads_every_script_of_the_repository_scripts() {
    let scripts = shell_scripts("scripts");
    assert!(scripts.contains(&"scripts/cloud/setup.sh".to_owned()));
    let stage = xtask::verify::STAGES
        .iter()
        .find(|stage| stage.name == "shellcheck")
        .unwrap();
    assert_eq!(stage.command[0], "shellcheck");
    assert_eq!(stage.command[1..], scripts);
}

/// No test of the app reads the image of an `ImageRenderer`: there is none when Metal takes more
/// than four seconds to build its first pipeline, as on a busy simulator of the CI. The captures
/// of the root view are drawn by Core Graphics, which `render` serves.
#[test]
fn no_test_of_the_app_reads_an_image_that_metal_may_not_give() {
    let mut captures = 0;
    for folder in ["SchussTests", "SchussUITests"] {
        let folder = format!("{}/../ios/{folder}", env!("CARGO_MANIFEST_DIR"));
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.extension() == Some(std::ffi::OsStr::new("swift")) {
                let text = std::fs::read_to_string(&path).unwrap();
                assert!(!text.contains(".uiImage"), "{}", path.display());
                captures += text.matches(".render(rasterizationScale: 2) {").count();
            }
        }
    }
    assert_eq!(captures, 1, "the captures of RootViewTests.swift");
}

/// The build arguments of the Dockerfile, each a pin of the image, as `(name, value)`.
fn image_args() -> Vec<(&'static str, &'static str)> {
    DOCKERFILE
        .lines()
        .filter_map(|line| line.strip_prefix("ARG "))
        .map(|arg| {
            let name = arg.split('=').next().unwrap();
            (name, value(DOCKERFILE, &format!("ARG {name}=")))
        })
        .collect()
}

/// The tools the Dockerfile builds with `cargo install`, as `(name, version)`.
fn image_cargo_tools() -> Vec<(&'static str, &'static str)> {
    DOCKERFILE
        .split("cargo install --locked")
        .skip(1)
        .flat_map(|rest| {
            rest.split_whitespace()
                .filter(|word| *word != "\\")
                .take_while(|word| *word != "&&")
        })
        .map(|tool| {
            tool.split_once('@')
                .unwrap_or_else(|| panic!("the Dockerfile installs {tool} without a version"))
        })
        .collect()
}

/// The value an `ENV` instruction of the Dockerfile gives the variable `name`.
fn image_env(name: &str) -> &'static str {
    let values: Vec<&str> = DOCKERFILE
        .lines()
        .filter(|line| !line.starts_with('#'))
        .flat_map(str::split_whitespace)
        .filter_map(|word| word.strip_prefix(name)?.strip_prefix('='))
        .collect();
    let [value] = values.as_slice() else {
        panic!("the Dockerfile sets {name} {} times", values.len());
    };
    value
}

/// A cloud session of Claude Code does not use the devcontainer: it runs `verify` with the tools
/// of scripts/cloud/setup.sh, which installs the versions of the Dockerfile and checks its
/// checksums. Each cargo tool is the binary of its release, which the script checks too. Swift is
/// the release of the Dockerfile, built for the Ubuntu 24.04 of the cloud: the tarball and the
/// checksum of the Linux job of ios.yml.
#[test]
fn the_cloud_setup_script_installs_the_tools_of_the_workspace_image() {
    let pin = |name: &str| value(CLOUD_SETUP, &format!("{name}="));
    let args = image_args();
    assert!(args.len() >= 13, "{args:?}");
    for (name, image) in args {
        let expected = if name == "SWIFT_SHA256" {
            ios_env(name)
        } else {
            image
        };
        assert_eq!(pin(name), expected, "{name}");
    }
    let tarball = "/ubuntu2404/swift-${SWIFT_VERSION}-RELEASE/swift-${SWIFT_VERSION}-RELEASE-ubuntu24.04.tar.gz";
    assert_eq!(CLOUD_SETUP.matches(tarball).count(), 1, "{tarball}");

    let tools = image_cargo_tools();
    assert!(tools.len() >= 7, "{tools:?}");
    for (tool, version) in tools {
        let name = tool.to_ascii_uppercase().replace('-', "_");
        assert_eq!(pin(&format!("{name}_VERSION")), version, "{tool}");
        assert!(sha256(pin(&format!("{name}_SHA256"))), "{tool}");
    }

    assert_eq!(pin("RUST_VERSION"), after(TOOLCHAIN, "channel = \""));
    assert_eq!(pin("RUST_NIGHTLY"), xtask::fuzz::NIGHTLY);
    let targets: Vec<&str> = pin("RUST_TARGETS").split(' ').collect();
    assert_eq!(targets, xtask::no_std::TARGETS);
    let node = after(DOCKERFILE, "FROM node:");
    assert_eq!(
        Some(pin("NODE_VERSION")),
        node.strip_suffix("-bookworm-slim")
    );
    assert_eq!(pin("PLAYWRIGHT_VERSION"), after(DOCKERFILE, "playwright@"));
    let install = xtask::verify::PLAYWRIGHT_INSTALL;
    let browser = format!(
        "\"playwright@$PLAYWRIGHT_VERSION\" {}",
        install[install.len() - 4..].join(" ")
    );
    assert_eq!(CLOUD_SETUP.matches(&browser).count(), 1, "{browser}");
    for name in ["JAVA_HOME", "ANDROID_HOME", "PLAYWRIGHT_BROWSERS_PATH"] {
        assert_eq!(pin(name), image_env(name), "{name}");
    }
    // rustup and cargo keep the homes of the base image of the Dockerfile.
    let homes = format!(
        "chmod -R a+rwX {} {}\n",
        pin("CARGO_HOME"),
        pin("RUSTUP_HOME")
    );
    assert!(DOCKERFILE.ends_with(&homes), "{homes}");
    // Every checksum of the script is a SHA-256: those of the Dockerfile, and one for each tool
    // the Dockerfile builds (the cargo tools) or has from its base images (rustup and Node).
    let checksums: Vec<(&str, &str)> = CLOUD_SETUP
        .lines()
        .filter_map(|line| line.split_once("_SHA256="))
        .collect();
    let of_the_image = image_args()
        .iter()
        .filter(|(name, _)| name.ends_with("_SHA256"))
        .count();
    assert_eq!(
        checksums.len(),
        of_the_image + image_cargo_tools().len() + 2,
        "{checksums:?}"
    );
    for (name, checksum) in checksums {
        assert!(sha256(checksum), "{name}: {checksum}");
    }
}

/// The session finds the tools where the script puts them: docs/cloud.md gives the environment the
/// variables of the image. It names every host the script downloads from: the default list of a
/// cloud environment allows some, and the user allows the others, from that document.
#[test]
fn the_cloud_document_gives_the_variables_and_the_hosts_of_the_setup_script() {
    for name in [
        "JAVA_HOME",
        "ANDROID_HOME",
        "ANDROID_NDK_HOME",
        "ANDROID_NDK_ROOT",
        "PLAYWRIGHT_BROWSERS_PATH",
    ] {
        assert_eq!(
            value(CLOUD_DOC, &format!("{name}=")),
            image_env(name),
            "{name}"
        );
    }
    for name in ["RUSTUP_HOME", "CARGO_HOME"] {
        let line = format!("{name}=");
        assert_eq!(value(CLOUD_DOC, &line), value(CLOUD_SETUP, &line), "{name}");
    }
    let hosts: std::collections::BTreeSet<&str> = CLOUD_SETUP
        .split("https://")
        .skip(1)
        .filter_map(|rest| rest.split('/').next())
        .collect();
    assert!(hosts.len() >= 5, "{hosts:?}");
    for host in hosts {
        assert!(
            CLOUD_DOC.contains(&format!("`{host}`")),
            "docs/cloud.md does not name {host}, a host of scripts/cloud/setup.sh"
        );
    }
}

#[test]
fn the_helpers_of_the_cloud_tests_read_the_dockerfile() {
    assert!(image_args().contains(&("JDK_VERSION", "21.0.13.1+2")));
    assert!(image_args().contains(&("ANDROID_PACKAGES", value(ANDROID_YML, "ANDROID_PACKAGES: "))));
    let tools = image_cargo_tools();
    assert_eq!(tools.first(), Some(&("cargo-nextest", "0.9.154")));
    assert_eq!(tools.last().map(|(tool, _)| *tool), Some("cargo-ndk"));
    assert_eq!(image_env("ANDROID_HOME"), "/opt/android-sdk");
    assert_eq!(
        image_env("ANDROID_NDK_ROOT"),
        format!("/opt/android-sdk/ndk/{}", catalog("ndk"))
    );
}
