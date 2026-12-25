#!/usr/bin/env bash
# MEASUREMENT ONLY (branch diag/ios-simulator-load): starts the simulator SIMULATOR with iOS
# SIMULATOR_OS without waiting for it, and gives its identifier to the next steps.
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
  echo "boot.sh: no simulator ${SIMULATOR} with iOS ${SIMULATOR_OS}" >&2
  exit 1
fi
echo "boot.sh: ${SIMULATOR} (${SIMULATOR_OS}) is $udid"
xcrun simctl list devices | grep "$udid"
xcrun simctl boot "$udid"
echo "boot.sh: boot asked at $(date -u +%T)"
echo "SIMULATOR_UDID=$udid" >> "$GITHUB_ENV"
