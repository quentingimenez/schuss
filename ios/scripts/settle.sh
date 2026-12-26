#!/usr/bin/env bash
# MEASUREMENT ONLY (branch diag/ios-simulator-load): starts the simulator SIMULATOR with iOS
# SIMULATOR_OS, then says for 10 minutes what the machine does, with nothing else running: when
# `simctl bootstatus` ends, the load, the idle share of the processors and the processes that run.
set -euo pipefail

udid=$(xcrun simctl list devices | awk -v os="-- iOS ${SIMULATOR_OS} --" -v name="${SIMULATOR}" '
  /^-- / { found = ($0 == os) }
  found {
    line = $0
    sub(/^ +/, "", line)
    if (index(line, name " (") == 1 && match(line, /\([0-9A-F-]+\)/)) {
      print substr(line, RSTART + 1, RLENGTH - 2)
      exit
    }
  }')
if [ -z "$udid" ]; then
  xcrun simctl list devices >&2
  echo "settle.sh: no simulator ${SIMULATOR} with iOS ${SIMULATOR_OS}" >&2
  exit 1
fi
echo "SIMULATOR_UDID=$udid" >> "$GITHUB_ENV"

probe() {
  local idle
  idle=$(top -l 2 -s 2 -n 0 | awk '/^CPU usage/ { v = $(NF-1) } END { print v }')
  echo "diag settle $1 +$(($(date +%s) - start))s load=$(sysctl -n vm.loadavg) idle=$idle" \
    "runnable=$(ps -Ao state | grep -c '^R') processes=$(ps -A | wc -l | tr -d ' ')" \
    "swap=$(sysctl -n vm.swapusage | awk '{ print $6 }')" \
    "reports=$(find "$HOME/Library/Logs/DiagnosticReports" -type f 2>/dev/null | wc -l | tr -d ' ')"
}

busiest() {
  echo "diag settle top +$(($(date +%s) - start))s:"
  top -l 2 -s 2 -n 14 -o cpu -stats pid,cpu,time,command | awk '/^Processes:/ { n++ } n == 2' |
    sed 's/^/diag settle   /'
}

start=$(date +%s)
probe before
xcrun simctl boot "$udid"
echo "diag settle boot asked +$(($(date +%s) - start))s"
(
  xcrun simctl bootstatus "$udid" -b | sed 's/^/diag settle bootstatus: /'
  echo "diag settle bootstatus ends +$(($(date +%s) - start))s"
) &
turn=0
while [ $(($(date +%s) - start)) -lt 600 ]; do
  probe watch
  turn=$((turn + 1))
  if [ $((turn % 15)) -eq 0 ]; then
    busiest
  fi
  sleep 3
done
wait
busiest
echo "diag settle reports:"
find "$HOME/Library/Logs/DiagnosticReports" -type f 2>/dev/null | sed 's|.*/||' | sort | head -n 60 |
  sed 's/^/diag settle   /'
