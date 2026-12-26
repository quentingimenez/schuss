#!/usr/bin/env bash
# Starts the simulator SIMULATOR with iOS SIMULATOR_OS, waits until it has settled, and prints its
# identifier. What it does goes to the errors: the output is the identifier alone.
set -euo pipefail

# The load of the machine is read every INTERVAL seconds, for LIMIT seconds at most.
INTERVAL=5
LIMIT=300

udid=$(xcrun simctl list devices |
  awk -v os="-- iOS ${SIMULATOR_OS:?} --" -v name="${SIMULATOR:?}" '
    /^-- / { found = ($0 == os); next }
    found {
      line = $0
      sub(/^ +/, "", line)
      if (index(line, name " (") == 1) {
        rest = substr(line, length(name) + 2)
        if (match(rest, /^\([0-9A-F-]+\) \(/)) {
          print substr(rest, 2, RLENGTH - 4)
          exit
        }
      }
    }')
if [ -z "$udid" ]; then
  xcrun simctl list devices >&2
  echo "simulator.sh: no simulator ${SIMULATOR} with iOS ${SIMULATOR_OS}" >&2
  exit 1
fi
echo "simulator.sh: ${SIMULATOR} with iOS ${SIMULATOR_OS} is $udid" >&2

xcrun simctl bootstatus "$udid" -b >&2

# In hundredths: the load of the last minute, and the highest read since the simulator started.
peak=0
waited=0
while :; do
  load=$(sysctl -n vm.loadavg | awk '{ printf "%d", $2 * 100 }')
  if [ "$load" -gt "$peak" ]; then
    peak=$load
  fi
  echo "simulator.sh: after $waited s, load $((load / 100)), highest $((peak / 100))" >&2
  if [ $((load * 5)) -le $((peak * 4)) ]; then
    echo "simulator.sh: settled, the load fell to 4 fifths of its highest" >&2
    break
  fi
  if [ "$waited" -ge "$LIMIT" ]; then
    echo "simulator.sh: the load has not fallen in $LIMIT s, the tests start anyway" >&2
    break
  fi
  sleep "$INTERVAL"
  waited=$((waited + INTERVAL))
done
echo "$udid"
