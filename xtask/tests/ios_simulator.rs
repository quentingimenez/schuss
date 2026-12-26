//! The simulator of the macOS job `ios app` is started and waited for before the tests of the app
//! run on it (ios/scripts/simulator.sh, called by ios/scripts/test.sh). Only the CI on macOS has a
//! simulator: here `xcrun`, `sysctl` and `sleep` are stand-ins, and the script itself runs.

#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use std::fmt::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The identifier of the simulator of the CI, in [`DEVICES`].
const UDID: &str = "05C22DCA-6EC8-42A1-8643-809849D2E8EC";

/// What `xcrun simctl list devices` prints on the image of the CI (xcode-27-arm64 20261216), cut to
/// the lines that could mislead: the same name under another iOS, longer names that start with it,
/// and the iOS of the CI named twice.
const DEVICES: &str = "== Devices ==
-- iOS 27.0 --
    iPhone 18 Pro (60A4A74A-640F-4600-ABC5-2D85354622DE) (Shutdown) 
    iPhone 17e (FEE5AA99-E41B-40E7-94AA-3E9AAFF2632B) (Shutdown) 
    iPhone 17 (67A19394-84B0-410F-B0E3-A58B4380B622) (Shutdown) 
    iPad (A16) (AF1AB73E-9A53-4501-B2F1-8FAF1E704E40) (Shutdown) 
-- iOS 27.1 --
    iPhone Duo (02705C03-0C87-48E3-9E18-DA670F27CAE9) (Shutdown) 
-- iOS 27.2 --
    iPhone 18 Pro Max (8032D466-0CD8-413E-84DF-4E303703E126) (Shutdown) 
    iPhone 17e (E0512A00-C77B-4564-9BF2-EE24E6EBFC23) (Shutdown) 
    iPhone 17 (05C22DCA-6EC8-42A1-8643-809849D2E8EC) (Shutdown) 
    iPad (A16) (6B8BB7FC-886A-41FC-BC7D-EA9DDDEAA624) (Shutdown) 
-- iOS 27.2 --
    iPhone Duo (76F23A9A-4125-41F1-BB30-303F85A79E46) (Shutdown) 
-- tvOS 27.2 --
    Apple TV 4K (4th generation) (at 1080p) (843543DF-6320-4135-9EAF-15017522CF37) (Shutdown) 
";

/// The stand-ins that bash loads before the script (`BASH_ENV`): each writes its call, `xcrun`
/// lists the devices, and `sysctl` gives the next load.
const STAND_INS: &str = r#"xcrun() {
  echo "xcrun $*" >> "$STAND_IN/calls"
  if [ "$2" = list ]; then cat "$STAND_IN/devices"; fi
}
sysctl() {
  echo "sysctl $*" >> "$STAND_IN/calls"
  sed -n "$(grep -c '^sysctl ' "$STAND_IN/calls")p" "$STAND_IN/loads"
}
sleep() { echo "sleep $*" >> "$STAND_IN/calls"; }
"#;

/// What ios/scripts/simulator.sh did: its exit code, its output, its errors, and its calls.
struct Run {
    code: Option<i32>,
    out: String,
    err: String,
    calls: Vec<String>,
}

/// ios/scripts/simulator.sh for the simulator of the CI, on a machine where `simctl` lists
/// `devices` and where the load of the last minute reads as each of `loads`, in turn.
fn simulator(devices: &str, loads: &[&str]) -> Run {
    // A folder for each run of each test: the tests run at once, in one process or in several.
    static RUN: AtomicUsize = AtomicUsize::new(0);
    let run = RUN.fetch_add(1, Ordering::Relaxed);
    let test = std::thread::current().name().unwrap().replace(':', "-");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("simulator-{test}-{run}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("devices"), devices).unwrap();
    let mut lines = String::new();
    for load in loads {
        writeln!(lines, "{{ {load} 9.99 9.99 }}").unwrap();
    }
    std::fs::write(dir.join("loads"), lines).unwrap();
    std::fs::write(dir.join("stand-ins"), STAND_INS).unwrap();
    std::fs::write(dir.join("calls"), "").unwrap();
    let output = std::process::Command::new("bash")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../ios/scripts/simulator.sh"
        ))
        .env("BASH_ENV", dir.join("stand-ins"))
        .env("STAND_IN", &dir)
        .env("SIMULATOR", "iPhone 17")
        .env("SIMULATOR_OS", "27.2")
        .output()
        .unwrap();
    Run {
        code: output.status.code(),
        out: String::from_utf8_lossy(&output.stdout).into_owned(),
        err: String::from_utf8_lossy(&output.stderr).into_owned(),
        calls: std::fs::read_to_string(dir.join("calls"))
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect(),
    }
}

/// The calls of a run that found the simulator, started it and read the load `reads` times.
fn calls(reads: usize) -> Vec<String> {
    let mut calls = vec![
        "xcrun simctl list devices".to_owned(),
        format!("xcrun simctl bootstatus {UDID} -b"),
    ];
    for read in 0..reads {
        if read > 0 {
            calls.push("sleep 5".to_owned());
        }
        calls.push("sysctl -n vm.loadavg".to_owned());
    }
    calls
}

/// The simulator of the CI is found by its name and its iOS, started, and waited for until the
/// load of the machine has fallen to 4 fifths of the highest it read, and no longer: the output
/// is its identifier alone.
#[test]
fn the_simulator_is_started_then_waited_for_until_the_load_falls() {
    // The loads of a run of the CI: the simulator goes on launching what it launches after
    // `bootstatus` returns, then the load falls.
    let run = simulator(
        DEVICES,
        &[
            "181.02", "310.50", "468.75", "451.10", "398.00", "372.40", "9.99",
        ],
    );
    assert_eq!(run.code, Some(0), "{}", run.err);
    assert_eq!(run.out, format!("{UDID}\n"));
    assert_eq!(run.calls, calls(6), "{}", run.err);
    assert!(run.err.contains("simulator.sh: settled"), "{}", run.err);
}

/// The limit is 4 fifths of the highest load read, not of the first nor of the one before, to the
/// hundredth: just above waits, and a load that falls first then climbs counts from its new top.
/// A load is rounded, not cut: 0.29 times 100 is 28.99… for the machine, above 4 fifths of 0.35.
#[test]
fn the_wait_ends_at_four_fifths_of_the_highest_load_to_the_hundredth() {
    for (loads, reads) in [
        (&["500.00", "400.00"][..], 2),
        (&["500.00", "400.01", "400.00"][..], 3),
        (&["100.00", "500.00", "450.00", "400.01", "360.00"][..], 5),
        (&["500.00", "420.00", "520.00", "416.01", "416.00"][..], 5),
        (&["0.35", "0.29", "0.28"][..], 3),
        (&["0.00"][..], 1),
    ] {
        let run = simulator(DEVICES, loads);
        assert_eq!(run.code, Some(0), "{loads:?}: {}", run.err);
        assert_eq!(run.out, format!("{UDID}\n"), "{loads:?}");
        assert_eq!(run.calls, calls(reads), "{loads:?}: {}", run.err);
    }
}

/// A load that never falls does not hold the tests for ever: after 5 minutes, 60 waits of 5
/// seconds, the script says so and gives the simulator. One wait less is not the end.
#[test]
fn a_load_that_never_falls_ends_the_wait_after_five_minutes() {
    let steady = vec!["250.00"; 61];
    let run = simulator(DEVICES, &steady);
    assert_eq!(run.code, Some(0), "{}", run.err);
    assert_eq!(run.out, format!("{UDID}\n"));
    assert_eq!(run.calls, calls(61), "{}", run.err);
    assert!(run.err.contains("has not fallen in 300 s"), "{}", run.err);
    assert!(!run.err.contains("simulator.sh: settled"), "{}", run.err);
    // With 60 loads, the script reads a 61st, which is not a load: it fails, it does not go on.
    let short = simulator(DEVICES, &steady[..60]);
    assert_eq!(short.code, Some(1), "{}", short.err);
    assert_eq!(short.out, "");
}

/// Nothing is started, and nothing is printed for test.sh to test on, when the image has no such
/// simulator: the name under another iOS, a longer name, or another name do not count. A load
/// that cannot be read fails too.
#[test]
fn without_its_simulator_or_a_load_it_fails_and_starts_nothing() {
    let other_ios = DEVICES.replace("-- iOS 27.2 --", "-- iOS 27.3 --");
    let longer_name = DEVICES.replace(
        &format!("iPhone 17 ({UDID})"),
        &format!("iPhone 17 Plus ({UDID})"),
    );
    let renamed = DEVICES.replace(
        &format!("iPhone 17 ({UDID})"),
        &format!("iPhone 17 (2nd generation) ({UDID})"),
    );
    for devices in [&other_ios, &longer_name, &renamed, ""] {
        let run = simulator(devices, &["1.00"]);
        assert_eq!(run.code, Some(1), "{devices}");
        assert_eq!(run.out, "", "{devices}");
        assert!(
            run.err.contains("no simulator iPhone 17 with iOS 27.2"),
            "{}",
            run.err
        );
        assert_eq!(
            run.calls,
            ["xcrun simctl list devices", "xcrun simctl list devices"],
            "{devices}"
        );
    }
    for load in [&[][..], &["high"][..]] {
        let run = simulator(DEVICES, load);
        assert_eq!(run.code, Some(1), "{load:?}: {}", run.err);
        assert_eq!(run.out, "", "{load:?}");
        assert!(run.err.contains("cannot read the load"), "{}", run.err);
    }
}

/// test.sh builds the app and its tests while no simulator runs, then starts the simulator and
/// waits for it, then runs what it built on that very simulator, and stops it whatever the tests
/// say: xcodebuild stops only a simulator that it started.
#[test]
fn test_sh_builds_then_starts_the_simulator_then_tests_on_it() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ios/scripts/test.sh"
    ))
    .unwrap();
    let mut from = 0;
    for step in [
        "xcodebuild build-for-testing \\\n",
        "udid=$(bash ios/scripts/simulator.sh)\n",
        "trap 'xcrun simctl shutdown \"$udid\"' EXIT\n",
        "xcodebuild test-without-building \\\n",
        "  -xctestrun \"${xctestrun[0]}\" \\\n",
        "  -destination \"platform=iOS Simulator,id=${udid}\" \\\n",
    ] {
        assert_eq!(text.matches(step).count(), 1, "test.sh: {step}");
        let at = text.find(step).unwrap();
        assert!(at > from, "test.sh: {step} comes too early");
        from = at;
    }
}
