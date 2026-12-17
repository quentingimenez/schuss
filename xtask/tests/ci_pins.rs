//! The CI and the Coder workspace pin the same tool versions: `cargo xtask verify` in Coder only
//! replays the CI if its tools are the ones the CI installs.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

const DOCKERFILE: &str = include_str!("../../.devcontainer/Dockerfile");
const TOOLCHAIN: &str = include_str!("../../rust-toolchain.toml");
const RUST_YML: &str = include_str!("../../.github/workflows/rust.yml");
const REPO_YML: &str = include_str!("../../.github/workflows/repo.yml");
const CI_GATE_YML: &str = include_str!("../../.github/workflows/ci-gate.yml");
const GATE_MUTATION_YML: &str = include_str!("../../.github/workflows/gate-mutation.yml");
const FFI_YML: &str = include_str!("../../.github/workflows/ffi.yml");
const DESIGN_YML: &str = include_str!("../../.github/workflows/design.yml");
const WEB_YML: &str = include_str!("../../.github/workflows/web.yml");
const WEB_LOCK: &str = include_str!("../../web/package-lock.json");
const VITE_CONFIG: &str = include_str!("../../web/vite.config.ts");
const CARGO_LOCK: &str = include_str!("../../Cargo.lock");
const ANDROID_YML: &str = include_str!("../../.github/workflows/android.yml");
const ANDROID_EMULATOR_YML: &str = include_str!("../../.github/workflows/android-emulator.yml");
const CATALOG: &str = include_str!("../../android/gradle/libs.versions.toml");
const WRAPPER: &str = include_str!("../../android/gradle/wrapper/gradle-wrapper.properties");
const APP_BUILD: &str = include_str!("../../android/app/build.gradle.kts");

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
    for (name, workflow) in [
        ("repo.yml", REPO_YML),
        ("ci-gate.yml", CI_GATE_YML),
        ("gate-mutation.yml", GATE_MUTATION_YML),
        ("ffi.yml", FFI_YML),
        ("design.yml", DESIGN_YML),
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
    assert_eq!(actions.len(), 8, "{actions:?}");
    for action in actions {
        let commit = action.split_once('@').map_or("", |(_, commit)| commit);
        assert!(
            commit.len() == 40 && commit.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')),
            "{action}"
        );
    }
}

/// The android workflows run on every PR that changes what the app builds from: its lane, the
/// Rust core and its bindings, the contracts, the tokens and the texts, the Rust toolchain.
#[test]
fn the_android_workflows_run_on_what_the_app_builds_from() {
    let shared = [
        "android/**",
        "core/**",
        "ffi/**",
        "contracts/**",
        "design/dist/**",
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
