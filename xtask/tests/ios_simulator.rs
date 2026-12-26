//! The macOS job `ios app` tests the app on a simulator that is ready: ios/scripts/simulator.sh
//! starts it and waits until an app of the system launches fast, and ios/scripts/test.sh runs the
//! tests on it. Only the CI on macOS has a simulator: here the two scripts run as they are, and
//! `xcrun`, `xcodebuild`, `date` and `sleep` are stand-ins, with a clock of their own.

#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

/// The identifier of the simulator of the CI, in [`DEVICES`].
const UDID: &str = "05C22DCA-6EC8-42A1-8643-809849D2E8EC";

/// What `xcrun simctl list devices` prints on the image of the CI (xcode-27-arm64 20261216), cut to
/// the lines that could mislead: the same name under another iOS, longer names that start with it,
/// and the iOS of the CI named twice.
const DEVICES: &str = "== Devices ==
-- iOS 27.0 --
    iPhone 17e (FEE5AA99-E41B-40E7-94AA-3E9AAFF2632B) (Shutdown) 
    iPhone 17 (67A19394-84B0-410F-B0E3-A58B4380B622) (Shutdown) 
-- iOS 27.2 --
    iPhone 17e (E0512A00-C77B-4564-9BF2-EE24E6EBFC23) (Shutdown) 
    iPhone 17 (05C22DCA-6EC8-42A1-8643-809849D2E8EC) (Shutdown) 
    iPad (A16) (6B8BB7FC-886A-41FC-BC7D-EA9DDDEAA624) (Shutdown) 
-- iOS 27.2 --
    iPhone Duo (76F23A9A-4125-41F1-BB30-303F85A79E46) (Shutdown) 
";

/// The stand-ins that bash loads before each script (`BASH_ENV`). Each writes its call, but
/// `date`, which reads the clock. The nth launch of an app of the system takes the nth number of
/// `launches`, and fails when a `!` follows it; the last line serves again once they are all read.
/// A build leaves the files named in `built`, and the tests of a target fail when `red` names it.
const STAND_INS: &str = r#"
tick() { echo $(($(cat "$STAND_IN/clock") + $1)) > "$STAND_IN/clock"; }
date() { cat "$STAND_IN/clock"; }
sleep() { echo "sleep $*" >> "$STAND_IN/calls"; tick "$1"; }
xcrun() {
  local launch n
  echo "xcrun $*" >> "$STAND_IN/calls"
  case "$2" in
    list) cat "$STAND_IN/devices" ;;
    launch)
      n=$(grep -c '^xcrun simctl launch ' "$STAND_IN/calls")
      launch=$(head -n "$n" "$STAND_IN/launches" | tail -n 1)
      tick "${launch%!}"
      [ "$launch" = "${launch%!}" ] ;;
  esac
}
xcodebuild() {
  local name
  echo "xcodebuild $*" >> "$STAND_IN/calls"
  if [ "$1" = build-for-testing ]; then
    mkdir -p ios/build/DerivedData/Build/Products
    for name in $(cat "$STAND_IN/built"); do : > "ios/build/DerivedData/Build/Products/$name"; done
    return
  fi
  for name in $(cat "$STAND_IN/red"); do case "$*" in *"-only-testing:$name "*) return 65 ;; esac; done
}
"#;

/// What a script did: its exit code, its output, its errors, and the calls of the stand-ins.
struct Run {
    code: Option<i32>,
    out: String,
    err: String,
    calls: Vec<String>,
}

/// A copy of the two scripts in a repository of its own, for the test `name`, on a machine that
/// lists `devices` and where the launches of an app of the system take `launches`.
fn machine(name: &str, devices: &str, launches: &[&str]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("ios-simulator-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("ios/scripts")).unwrap();
    for script in ["simulator.sh", "test.sh"] {
        let file = format!("{}/../ios/scripts/{script}", env!("CARGO_MANIFEST_DIR"));
        std::fs::copy(file, dir.join("ios/scripts").join(script)).unwrap();
    }
    for (file, text) in [
        ("stand-ins", STAND_INS),
        ("devices", devices),
        ("launches", &format!("{}\n", launches.join("\n"))),
        ("clock", "1000\n"),
        ("calls", ""),
        ("built", "Schuss_iphonesimulator27.2.xctestrun"),
        ("red", ""),
    ] {
        std::fs::write(dir.join(file), text).unwrap();
    }
    dir
}

/// Runs the script `name` of the repository `dir`, for the simulator of the CI.
fn run(dir: &Path, name: &str) -> Run {
    let output = Command::new("bash")
        .arg(dir.join("ios/scripts").join(name))
        .env("BASH_ENV", dir.join("stand-ins"))
        .env("STAND_IN", dir)
        .env("SIMULATOR", "iPhone 17")
        .env("SIMULATOR_OS", "27.2")
        .output()
        .unwrap();
    let calls = std::fs::read_to_string(dir.join("calls")).unwrap();
    Run {
        code: output.status.code(),
        out: String::from_utf8(output.stdout).unwrap(),
        err: String::from_utf8(output.stderr).unwrap(),
        calls: calls.lines().map(str::to_owned).collect(),
    }
}

/// The calls of simulator.sh when it found the simulator and launched the app `launches` times.
fn started(launches: usize) -> Vec<String> {
    let mut calls = vec![
        "xcrun simctl list devices".to_owned(),
        format!("xcrun simctl bootstatus {UDID} -b"),
    ];
    for launch in 0..launches {
        if launch > 0 {
            calls.push("sleep 3".to_owned());
        }
        calls.push(format!("xcrun simctl launch {UDID} com.apple.Preferences"));
        calls.push(format!(
            "xcrun simctl terminate {UDID} com.apple.Preferences"
        ));
    }
    calls
}

/// The simulator is ready at the third launch in a row of 5 seconds at most, and no later: a slow
/// launch, or one that fails, counts from zero again. The output is the identifier alone.
#[test]
fn the_simulator_is_ready_after_three_fast_launches_in_a_row() {
    for (name, launches, count) in [
        // Launches of the CI, run 51967121990: `probe 1` and `probe 4`.
        ("first-start", &["91", "6", "1", "1", "1", "0"][..], 5),
        ("slow-again", &["98", "1", "8", "2", "1", "0", "0"][..], 6),
        ("at-once", &["5", "5", "5", "5"][..], 3),
        ("six-is-slow", &["5", "5", "6", "5", "5", "5", "5"][..], 6),
        ("failed", &["1", "1", "1!", "1", "1", "1", "1"][..], 6),
    ] {
        let run = run(&machine(name, DEVICES, launches), "simulator.sh");
        assert_eq!(run.code, Some(0), "{name}: {}", run.err);
        assert_eq!(run.out, format!("{UDID}\n"), "{name}");
        assert_eq!(run.calls, started(count), "{name}: {}", run.err);
        assert!(run.err.contains("simulator.sh: ready"), "{}", run.err);
    }
}

/// A machine that never gets ready does not hold the tests for ever: from 480 seconds on, the
/// script says so and gives the simulator, whose tests then say what they see.
#[test]
fn a_simulator_that_never_gets_ready_is_given_after_eight_minutes() {
    // With the pauses of 3 seconds, the 7th launch ends at 480 seconds, or the 2nd at 479.
    for (name, launch, count) in [("at-the-limit", "66", 7), ("just-before", "238", 3)] {
        let run = run(&machine(name, DEVICES, &[launch]), "simulator.sh");
        assert_eq!(run.code, Some(0), "{name}: {}", run.err);
        assert_eq!(run.out, format!("{UDID}\n"), "{name}");
        assert_eq!(run.calls, started(count), "{name}: {}", run.err);
        assert!(run.err.contains("not ready after"), "{name}: {}", run.err);
        assert!(!run.err.contains("simulator.sh: ready"), "{}", run.err);
    }
}

/// Without the simulator of the CI, nothing starts and nothing is given: the name under another
/// iOS, a longer name, or another name do not count.
#[test]
fn without_its_simulator_it_fails_and_starts_nothing() {
    let named =
        |name: &str| DEVICES.replace(&format!("iPhone 17 ({UDID})"), &format!("{name} ({UDID})"));
    for (name, devices) in [
        (
            "other-ios",
            DEVICES.replace("-- iOS 27.2 --", "-- iOS 27.3 --"),
        ),
        ("longer-name", named("iPhone 17 Plus")),
        ("second-generation", named("iPhone 17 (2nd generation)")),
        ("no-device", String::new()),
    ] {
        let run = run(&machine(name, &devices, &["1"]), "simulator.sh");
        assert_eq!(run.code, Some(1), "{name}");
        assert_eq!(run.out, "", "{name}");
        assert_eq!(run.calls, ["xcrun simctl list devices"], "{name}");
        let error = "no simulator iPhone 17 with iOS 27.2";
        assert!(run.err.contains(error), "{name}: {}", run.err);
    }
}

/// The tests of `target` that test.sh ran, as the first words of its command.
fn tests_of(target: &str) -> String {
    format!(
        "xcodebuild test-without-building \
         -xctestrun ios/build/DerivedData/Build/Products/Schuss_iphonesimulator27.2.xctestrun \
         -only-testing:{target} -destination platform=iOS Simulator,id={UDID} "
    )
}

/// test.sh builds while no simulator runs, waits for the simulator, runs the UI tests at once,
/// then the unit tests, both on that very simulator, and stops it.
#[test]
fn the_tests_run_on_the_ready_simulator_the_ones_of_the_interface_first() {
    let run = run(&machine("tests", DEVICES, &["1"]), "test.sh");
    assert_eq!(run.code, Some(0), "{}", run.err);
    let (build, rest) = run.calls.split_first().unwrap();
    assert!(
        build.starts_with("xcodebuild build-for-testing "),
        "{build}"
    );
    let (start, rest) = rest.split_at(started(3).len());
    assert_eq!(start, started(3));
    assert_eq!(rest.len(), 3, "{rest:?}");
    assert!(rest[0].starts_with(&tests_of("SchussUITests")), "{rest:?}");
    assert!(rest[1].starts_with(&tests_of("SchussTests")), "{rest:?}");
    assert_eq!(rest[2], format!("xcrun simctl shutdown {UDID}"));
}

/// A red target makes the script fail, whichever it is, and does not hide the other: both run.
#[test]
fn a_red_target_fails_the_script_and_both_run() {
    for red in ["SchussUITests", "SchussTests"] {
        let dir = machine(&format!("red-{red}"), DEVICES, &["1"]);
        std::fs::write(dir.join("red"), red).unwrap();
        let run = run(&dir, "test.sh");
        assert_eq!(run.code, Some(65), "{red}: {}", run.err);
        for target in ["SchussUITests", "SchussTests"] {
            let ran = |call: &&String| call.starts_with(&tests_of(target));
            assert_eq!(run.calls.iter().filter(ran).count(), 1, "{red}: {target}");
        }
        let last = run.calls.last().unwrap();
        assert_eq!(*last, format!("xcrun simctl shutdown {UDID}"), "{red}");
    }
}

/// A build that left no list of tests, or two, tests nothing and starts no simulator.
#[test]
fn a_build_without_its_one_list_of_tests_fails() {
    for (name, built) in [("no-list", ""), ("two-lists", "a.xctestrun b.xctestrun")] {
        let dir = machine(name, DEVICES, &["1"]);
        std::fs::write(dir.join("built"), built).unwrap();
        let run = run(&dir, "test.sh");
        assert_eq!(run.code, Some(1), "{name}: {}", run.err);
        assert_eq!(run.calls.len(), 1, "{name}: {:?}", run.calls);
        assert!(run.err.contains("not one .xctestrun"), "{}", run.err);
    }
}
