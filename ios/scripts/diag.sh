#!/usr/bin/env bash
# MEASUREMENT ONLY, never merged: starts the simulator the way VARIANT says, without any app, and
# prints which processes keep the machine busy and what they write to the system log.
set -uo pipefail
udid=$(xcrun simctl list devices available -j | python3 -c '
import json, os, sys
os_ = "iOS-" + os.environ["SIMULATOR_OS"].replace(".", "-")
for runtime, devices in json.load(sys.stdin)["devices"].items():
    if runtime.endswith(os_):
        for d in devices:
            if d["name"] == os.environ["SIMULATOR"]:
                print(d["udid"]); sys.exit()')
echo "diag device $udid variant $VARIANT"
start=$SECONDS
say() { echo "diag t=$((SECONDS - start)) $*"; }
xcrun simctl boot "$udid"
sim() { xcrun simctl spawn "$udid" "$@"; }
off() {
  for i in $(seq 1 60); do
    if sim launchctl print "system/$1" >/dev/null 2>&1; then
      sim launchctl disable "system/$1"; say "disable $1: $?"
      sim launchctl bootout "system/$1"; say "bootout $1: $?"
      return
    fi
    sleep 1
  done
  say "$1 not found in system"; sim launchctl list | grep -i -E "aps|diagnosticd" | head
}
case $VARIANT in
  noapsd) off com.apple.apsd ;;
  nodiagnosticd) off com.apple.diagnosticd ;;
  neither) off com.apple.apsd; off com.apple.diagnosticd ;;
esac
( xcrun simctl bootstatus "$udid" >/dev/null 2>&1; say "bootstatus returned" ) &
for i in $(seq 1 24); do
  say "load $(sysctl -n vm.loadavg)"
  if [ $((i % 6)) -eq 0 ]; then
    top -l 1 -n 14 -o time -stats pid,cpu,time,command | tail -n 14 | sed "s/^/diag top /"
    before=$SECONDS
    xcrun simctl launch "$udid" com.apple.Preferences >/dev/null 2>&1
    say "Preferences launched in $((SECONDS - before)) s, exit $?"
    xcrun simctl terminate "$udid" com.apple.Preferences >/dev/null 2>&1
  fi
  if [ "$i" -eq 7 ]; then
    for name in apsd diagnosticd; do
      for pid in $(pgrep -x "$name"); do
        say "$name $pid: $(ps -o ppid=,time=,command= -p "$pid" | cut -c1-200)"
        sudo sample "$pid" 2 -file "/tmp/$name-$pid.txt" >/dev/null 2>&1
        sed -n '/Call graph/,/Total number/p' "/tmp/$name-$pid.txt" | head -45 | cut -c1-170 | sed "s/^/diag sample /"
      done
    done
    sim log show --last 5s --style compact 2>/dev/null > /tmp/log.txt
    say "log lines of the simulator in 5 s: $(wc -l < /tmp/log.txt)"
    awk '{print $4}' /tmp/log.txt | sed 's/\[.*//' | sort | uniq -c | sort -rn | head -12 | sed "s/^/diag log /"
    grep -a "apsd" /tmp/log.txt | head -40 | cut -c1-260 | sed "s/^/diag apsd /"
  fi
  sleep 10
done
say end
