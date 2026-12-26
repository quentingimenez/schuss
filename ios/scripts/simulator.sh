#!/usr/bin/env bash
# Starts the simulator SIMULATOR with iOS SIMULATOR_OS, waits until the machine is ready for the
# tests of the app, and prints the identifier of the simulator, alone, on the standard output.
#
# XCTest gives each step of a launch 60 seconds, and a machine of the CI that has just started its
# simulator can freeze for longer: even an app of the system then takes minutes to launch. Three
# services keep it busy, and no test needs them: PosterBoard, which draws a preview of every
# wallpaper minutes after the start, up to 1 GB of memory each; apsd, the notifications of Apple;
# diagnosticd, which serves the logs. They go off first.
#
# simctl has no time limit, so Settings then goes before the app: the machine is ready once
# Settings started and stopped in 5 seconds at most, 3 times in a row. A try that ends 480 seconds
# or more after the first one began is the last: the tests start all the same, and say what they
# see.
set -euo pipefail

say() { echo "simulator.sh: $*" >&2; }

# The line of the simulator is its name, its identifier and its state, under the line of its iOS.
line="^ +${SIMULATOR} \(([0-9A-F-]{36})\) \("
devices=$(xcrun simctl list devices)
os="" udid=""
while IFS= read -r device; do
  case "$device" in "-- "*) os=$device ;; esac
  if [ "$os" = "-- iOS ${SIMULATOR_OS} --" ] && [[ "$device" =~ $line ]]; then
    udid=${BASH_REMATCH[1]}
  fi
done <<< "$devices"
if [ -z "$udid" ]; then
  say "no simulator ${SIMULATOR} with iOS ${SIMULATOR_OS}"
  exit 1
fi

xcrun simctl bootstatus "$udid" -b >&2
start=$(date +%s)
for service in com.apple.PosterBoard com.apple.apsd com.apple.diagnosticd; do
  if ! xcrun simctl spawn "$udid" launchctl disable "system/$service" >&2 ||
    ! xcrun simctl spawn "$udid" launchctl bootout "system/$service" >&2; then
    say "$service may still run"
  fi
done
say "done with the services after $(($(date +%s) - start)) s"
start=$(date +%s)
fast=0
while true; do
  before=$(date +%s)
  if xcrun simctl launch "$udid" com.apple.Preferences >&2; then launched=yes; else launched=no; fi
  xcrun simctl terminate "$udid" com.apple.Preferences >&2 || true
  now=$(date +%s)
  say "Settings, launched: $launched, started and stopped in $((now - before)) s"
  if [ "$launched" = yes ] && [ $((now - before)) -le 5 ]; then fast=$((fast + 1)); else fast=0; fi
  if [ "$fast" -eq 3 ]; then
    say "ready after $((now - start)) s"
    break
  fi
  if [ $((now - start)) -ge 480 ]; then
    say "not ready after $((now - start)) s, the tests start all the same"
    break
  fi
  sleep 3
done
echo "$udid"
