#!/usr/bin/env bash
# MEASUREMENT ONLY, never merged: the memory, the swap, the disk and the processors of the machine
# once the simulator is started, and how long an app of the system takes to launch.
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
vm() { vm_stat | awk -v k="$1" -F: '$1 ~ k {gsub(/[ .]/,"",$2); print $2; exit}'; }
say "cores $(sysctl -n hw.ncpu) memory $(( $(sysctl -n hw.memsize) / 1048576 )) MB"
( pi=0; si=0; so=0
  while :; do
    a=$(vm "^Pageins"); b=$(vm "^Swapins"); c=$(vm "^Swapouts")
    say "mem free%=$(memory_pressure -Q | awk '/free percentage/{print $NF}') level=$(sysctl -n kern.memorystatus_vm_pressure_level) pageins+$((a-pi)) swapins+$((b-si)) swapouts+$((c-so)) $(sysctl -n vm.swapusage | awk '{print "swap=" $6}') load=$(sysctl -n vm.loadavg | awk '{print $2}') cpu=$(top -l 2 -n 0 -s 1 | awk '/CPU usage/{l=$0} END{print l}' | cut -c12-) disk=$(iostat -d -c 2 -w 1 disk0 | tail -1 | tr -s ' ')"
    pi=$a; si=$b; so=$c; sleep 6
  done ) &
sampler=$!
trap 'kill $sampler' EXIT
xcrun simctl bootstatus "$udid" -b >/dev/null 2>&1; say "booted"
end=$((SECONDS + 420))
while [ "$SECONDS" -lt "$end" ]; do
  before=$SECONDS
  xcrun simctl launch "$udid" com.apple.Preferences >/dev/null 2>&1
  say "LAUNCH from $((before - start)) took $((SECONDS - before)) s"
  xcrun simctl terminate "$udid" com.apple.Preferences >/dev/null 2>&1
  sleep 8
done
say end
