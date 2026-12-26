#!/usr/bin/env bash
# MEASUREMENT ONLY, never merged: the load of the machine once the simulator is started, for the
# first time (plain) or for the second (reboot), and how long an app of the system takes to launch.
set -uo pipefail
udid=$(xcrun simctl list devices available -j | python3 -c '
import json, os, sys
os_ = "iOS-" + os.environ["SIMULATOR_OS"].replace(".", "-")
for runtime, devices in json.load(sys.stdin)["devices"].items():
    if runtime.endswith(os_):
        for d in devices:
            if d["name"] == os.environ["SIMULATOR"]:
                print(d["udid"]); sys.exit()')
start=$SECONDS
say() { echo "diag t=$((SECONDS - start)) $*"; }
xcrun simctl bootstatus "$udid" -b >/dev/null 2>&1; say "first boot, load $(sysctl -n vm.loadavg)"
case $VARIANT in reboot*)
  xcrun simctl shutdown "$udid"; say "shut down, load $(sysctl -n vm.loadavg)"
  xcrun simctl bootstatus "$udid" -b >/dev/null 2>&1; say "second boot, load $(sysctl -n vm.loadavg)" ;;
esac
for i in $(seq 1 15); do
  before=$SECONDS
  xcrun simctl launch "$udid" com.apple.Preferences >/dev/null 2>&1; code=$?
  say "load $(sysctl -n vm.loadavg) Preferences in $((SECONDS - before)) s, exit $code"
  xcrun simctl terminate "$udid" com.apple.Preferences >/dev/null 2>&1
  sleep 15
done
say end
