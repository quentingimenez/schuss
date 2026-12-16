#!/usr/bin/env bash
# Starts the boot of the simulator SIMULATOR with iOS SIMULATOR_OS, without waiting for it: it
# boots while the job builds the libraries, the texts and the project, and test.sh waits for it.
# Writes its UDID to $RUNNER_TEMP/simulator-udid, where test.sh reads it. Fails when the runner
# has no such available device, or more than one. The boot belongs to CoreSimulatorService: it
# goes on after this step.
set -euo pipefail

name="${SIMULATOR}"
os="${SIMULATOR_OS}"
runtime="com.apple.CoreSimulator.SimRuntime.iOS-${os//./-}"
devices=$(xcrun simctl list devices available -j)
udids=$(jq -r --arg runtime "$runtime" --arg name "$name" \
  '.devices[$runtime] // [] | .[] | select(.name == $name) | .udid' <<<"$devices")
count=$(grep -c . <<<"$udids" || true)
if [ "$count" -ne 1 ]; then
  echo "simulator.sh: $count available $name with iOS $os, not one; the devices of $runtime:" >&2
  jq -r --arg runtime "$runtime" '.devices[$runtime] // [] | .[] | "\(.name) \(.udid)"' \
    <<<"$devices" >&2
  exit 1
fi
echo "$udids" >"${RUNNER_TEMP:?}/simulator-udid"
echo "simulator.sh: boot of $name, iOS $os ($udids), started at $(date -u +%H:%M:%S)"
# In the background: `simctl boot` may wait for the device, and test.sh waits for it anyway.
nohup xcrun simctl boot "$udids" >"$RUNNER_TEMP/simulator-boot.log" 2>&1 &
