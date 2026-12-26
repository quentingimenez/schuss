//! What scripts/cloud/setup.sh gives a cloud session beyond the tools: a check that each tool
//! answers with its pinned version, and `schuss-jvm`, the relay that gives the proxy of a session
//! its credentials for the JVMs. Both run here as a session runs them, on Linux, with the `bash`
//! and the `python3` of the machine: the check on a PATH without the tools, the relay against a
//! stand-in proxy on the loopback.

#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use std::io::{Read, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

const SETUP: &str = include_str!("../../scripts/cloud/setup.sh");
const SETUP_FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../scripts/cloud/setup.sh");
const DOCKERFILE: &str = include_str!("../../.devcontainer/Dockerfile");
const WAIT: Duration = Duration::from_secs(30);
const TUNNEL: &str = "CONNECT maven.example:443 HTTP/1.1\r\nHost: maven.example:443\r\n";

/// A client under the relay: it asks the proxy that the JVM options name for a tunnel, with stale
/// credentials of its own, prints the answer and how Gradle is to run, and exits with 7.
const CLIENT: &str = r#"
import os, re, socket, sys
options = os.environ["JAVA_TOOL_OPTIONS"]
host, port = re.search(r"-Dhttps\.proxyHost=(\S+) -Dhttps\.proxyPort=(\d+)", options).groups()
with socket.create_connection((host, int(port)), timeout=20) as tunnel:
    tunnel.sendall(b"CONNECT maven.example:443 HTTP/1.1\r\nHost: maven.example:443\r\n"
                   b"Proxy-Authorization: Basic c3RhbGU=\r\n\r\n")
    print(tunnel.recv(64).decode().strip())
print(os.environ["GRADLE_OPTS"])
sys.exit(7)
"#;

/// What a command gave: its exit code, what it printed and its errors.
type Run = (Option<i32>, String, String);

fn run(command: &mut Command) -> Run {
    let output = command.output().unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (
        output.status.code(),
        text(output.stdout),
        text(output.stderr),
    )
}

/// An empty directory of its own for the test `name`.
fn directory(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cloud-{name}"));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

/// The value of the pin `name` of the script.
fn pin(name: &str) -> &'static str {
    let mut lines = SETUP.lines();
    lines
        .find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
        .unwrap()
}

/// The `ls` of a machine without the folder it is asked for: like the real one, it names the folder
/// in its error, with the version that the check looks for, and exits with 2.
const LS: &str = r#"#!/bin/sh
for folder; do :; done
echo "ls: cannot access '$folder': No such file or directory" >&2
exit 2
"#;

/// The value that an `ENV` instruction of the Dockerfile gives the variable `name`.
fn image_env(name: &str) -> &'static str {
    let lines = DOCKERFILE.lines().filter(|line| !line.starts_with('#'));
    let mut words = lines.flat_map(str::split_whitespace);
    words
        .find_map(|word| word.strip_prefix(name)?.strip_prefix('='))
        .unwrap()
}

/// `setup.sh --check` as a session without the tools runs it: on a PATH that has only what the
/// script itself calls and an `ls` that finds nothing, with `variables` in the environment.
fn check(name: &str, variables: &[(&str, &str)]) -> Run {
    let path = directory(name);
    for program in ["bash", "env", "uname", "grep"] {
        symlink(format!("/usr/bin/{program}"), path.join(program)).unwrap();
    }
    let ls = path.join("ls");
    std::fs::write(&ls, LS).unwrap();
    std::fs::set_permissions(&ls, PermissionsExt::from_mode(0o755)).unwrap();
    let mut check = Command::new(path.join("bash"));
    check
        .args([SETUP_FILE, "--check"])
        .env_clear()
        .env("PATH", path);
    run(check.envs(variables.iter().copied()))
}

/// A stand-in for the proxy of a session, on the loopback: its address, and the head of the one
/// request it takes, which it answers by opening the tunnel.
fn proxy() -> (String, Receiver<String>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let (sender, requests) = channel();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let (mut head, mut byte) = (Vec::new(), [0]);
        while !head.ends_with(b"\r\n\r\n") {
            stream.read_exact(&mut byte).unwrap();
            head.push(byte[0]);
        }
        let answer = b"HTTP/1.1 200 Connection established\r\n\r\n";
        stream.write_all(answer).unwrap();
        sender.send(String::from_utf8(head).unwrap()).unwrap();
    });
    (address, requests)
}

/// `schuss-jvm COMMAND...`, the relay as the script writes it, with `proxy` as the proxy of the
/// session, or without one.
fn schuss_jvm(name: &str, proxy: Option<&str>, command: &[&str]) -> Run {
    let start = "cat > /usr/local/bin/schuss-jvm << 'PYTHON'\n";
    let (_, rest) = SETUP.split_once(start).unwrap();
    let file = directory(name).join("schuss-jvm");
    std::fs::write(&file, rest.split_once("\nPYTHON\n").unwrap().0).unwrap();
    let mut relay = Command::new("python3");
    relay.arg(file).args(command);
    for variable in ["https_proxy", "HTTPS_PROXY", "http_proxy", "HTTP_PROXY"] {
        relay.env_remove(variable);
    }
    relay
        .env_remove("JAVA_TOOL_OPTIONS")
        .env_remove("GRADLE_OPTS");
    run(relay.envs(proxy.map(|proxy| ("https_proxy", proxy))))
}

/// A session whose machine has none of the tools hears of each of them: the check fails, with a
/// line for every pinned version of the script, for each target, for the nightly and for each
/// package of Android, even when the error of a command has the version in it.
#[test]
fn the_check_fails_with_a_line_for_each_pinned_tool_that_does_not_answer() {
    let (code, printed, errors) = check("no-tool", &[]);
    assert_eq!(code, Some(1), "{printed}");
    assert!(errors.contains("the lines marked FAIL"), "{errors}");
    assert!(
        printed.lines().all(|line| line.starts_with("FAIL  ")),
        "{printed}"
    );
    let pins = SETUP.lines().filter_map(|line| line.split_once('='));
    let versions = pins.filter(|(name, _)| name.ends_with("_VERSION") && !name.contains(' '));
    // The browser of Playwright has the number of its build: the check looks for its folder.
    let mut asked: Vec<String> = versions
        .map(|(name, version)| match name {
            "PLAYWRIGHT_VERSION" => "chromium_headless_shell".to_owned(),
            "NODE_VERSION" => format!("v{version}"),
            _ => version.to_owned(),
        })
        .collect();
    assert!(asked.len() >= 16, "{asked:?}");
    asked.extend(
        pin("RUST_TARGETS")
            .trim_matches('"')
            .split(' ')
            .map(str::to_owned),
    );
    asked.push(pin("RUST_NIGHTLY").to_owned());
    let packages = pin("ANDROID_PACKAGES").trim_matches('"').split(' ');
    asked.extend(packages.map(|package| package.split_once(';').unwrap().1.to_owned()));
    for word in asked {
        assert!(
            printed.contains(&format!(": expected {word}, got: ")),
            "{word}\n{printed}"
        );
    }
}

/// A session is told which variable of its environment is missing or wrong: the check passes a
/// variable that has the value of the workspace image, and fails one that is not set, that has
/// another value, or whose value only starts like the right one.
#[test]
fn the_check_of_a_session_reads_the_variables_of_its_environment() {
    let image = [
        "JAVA_HOME",
        "ANDROID_HOME",
        "ANDROID_NDK_HOME",
        "ANDROID_NDK_ROOT",
    ];
    let mut variables: Vec<(&str, &str)> = image.map(|name| (name, image_env(name))).to_vec();
    variables.push((
        "PLAYWRIGHT_BROWSERS_PATH",
        image_env("PLAYWRIGHT_BROWSERS_PATH"),
    ));
    variables.extend(["RUSTUP_HOME", "CARGO_HOME"].map(|name| (name, pin(name))));
    let ok =
        |(name, value): (&str, &str)| format!("ok    grep -xF {name}={value}: {name}={value}\n");
    let (code, printed, _) = check("variables", &variables);
    assert_eq!(code, Some(1), "the tools are still missing\n{printed}");
    for variable in &variables {
        assert!(printed.contains(&ok(*variable)), "{variable:?}\n{printed}");
    }

    let wrong = [
        ("JAVA_HOME", "/usr/lib/jvm/java-21"),
        ("ANDROID_HOME", "/opt/android-sdk-old"),
    ];
    let (_, printed, _) = check("wrong-variables", &[&wrong[..], &variables[2..]].concat());
    for (name, value) in &variables[..2] {
        let failed = format!("FAIL  grep -xF {name}={value}: expected {name}={value}, got: \n");
        assert!(printed.contains(&failed), "{name}\n{printed}");
    }
    assert!(printed.contains(&ok(variables[2])), "{printed}");
    let (_, printed, _) = check("no-variable", &[]);
    assert!(!printed.contains("ok  "), "{printed}");
}

/// The relay gives the proxy the credentials of the session, decoded, in place of those of the
/// client. The answer comes back to the client, Gradle is told to run without a daemon, which
/// would outlive the relay, and the exit code is the one of the command.
#[test]
fn the_relay_gives_the_proxy_the_credentials_of_the_session() {
    let (address, requests) = proxy();
    let session = format!("http://user:p%40ss@{address}");
    let (code, printed, _) = schuss_jvm("credentials", Some(&session), &["python3", "-c", CLIENT]);
    // `user:p@ss` in Base64.
    let head = format!("{TUNNEL}Proxy-Authorization: Basic dXNlcjpwQHNz\r\n\r\n");
    assert_eq!(requests.recv_timeout(WAIT).unwrap(), head);
    assert_eq!(
        printed,
        "HTTP/1.1 200 Connection established\n-Dorg.gradle.daemon=false\n"
    );
    assert_eq!(code, Some(7));
}

/// A proxy without credentials gets none, not even those of the client. The sdkmanager, which
/// reads no JVM option for its proxy, is told the relay in its own flags; another program is not.
#[test]
fn the_relay_invents_no_credentials_and_tells_the_sdkmanager_its_port() {
    let (address, requests) = proxy();
    let session = format!("http://{address}");
    let (code, ..) = schuss_jvm("open-proxy", Some(&session), &["python3", "-c", CLIENT]);
    assert_eq!(
        requests.recv_timeout(WAIT).unwrap(),
        format!("{TUNNEL}\r\n")
    );
    assert_eq!(code, Some(7));

    let programs = directory("programs");
    let told = |name: &str| {
        let program = programs.join(name);
        std::fs::write(&program, "#!/bin/sh\necho \"$@\"\n").unwrap();
        std::fs::set_permissions(&program, PermissionsExt::from_mode(0o755)).unwrap();
        let command = [program.to_str().unwrap(), "--install", "platforms"];
        schuss_jvm(name, Some("http://127.0.0.1:9"), &command).1
    };
    let flags = told("sdkmanager");
    let rest = flags.strip_prefix("--proxy=http --proxy_host=127.0.0.1 --proxy_port=");
    let port = rest.and_then(|rest| rest.strip_suffix(" --install platforms\n"));
    assert!(
        port.is_some_and(|port| port.parse::<u16>().is_ok_and(|port| port > 0)),
        "{flags}"
    );
    assert_eq!(told("avdmanager"), "--install platforms\n");
}

/// Without a proxy in the environment the relay only runs the command, and exits with its code.
/// A proxy that is not reached over http stops it before the command runs.
#[test]
fn without_a_proxy_the_relay_only_runs_the_command() {
    let script = "echo \"[${JAVA_TOOL_OPTIONS-none}] [${GRADLE_OPTS-none}]\"; exit 3";
    let run = schuss_jvm("no-proxy", None, &["sh", "-c", script]);
    assert_eq!(run, (Some(3), "[none] [none]\n".to_owned(), String::new()));
    let socks = Some("socks5://127.0.0.1:9");
    let (code, printed, errors) = schuss_jvm("socks-proxy", socks, &["sh", "-c", script]);
    assert_eq!((code, printed.as_str()), (Some(1), ""));
    assert!(errors.contains("is not an http:// address"), "{errors}");
}
