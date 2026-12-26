#!/usr/bin/env bash
# MEASUREMENT (branch diag/ios-simulator-load): the candidate test.sh, which starts the simulator
# and waits for it (simulator.sh) before the tests, with what the machine does while it runs.
set -euo pipefail
cd "$(dirname "$0")/../.."

sampler() {
  while :; do
    top -l 2 -s 5 -n 5 -o cpu -stats pid,cpu,time,command 2>/dev/null |
      awk -v now="$(date -u +%T)" '
        /^Processes:/ { n++ }
        n == 2 && (/^Processes/ || /^Load Avg/ || /^CPU usage/ || /^PhysMem/ || /^ *[0-9]+ /) { print "diag " now " " $0 }'
    sleep 10
  done
}

echo "diag simulator starts at $(date -u +%T)"
udid=$(bash ios/scripts/simulator.sh)
echo "diag simulator ready at $(date -u +%T)"
sampler &
sampler_pid=$!
# xcodebuild stops only a simulator that it started.
trap 'kill "$sampler_pid" 2>/dev/null || true; xcrun simctl shutdown "$udid"' EXIT

rm -rf ios/build/Schuss.xcresult ios/build/snapshot-failures ios/build/ui-screenshots
mkdir -p ios/build/ui-screenshots
# xcodebuild gives a TEST_RUNNER_ variable to the tests, without its prefix.
export TEST_RUNNER_SNAPSHOT_ARTIFACTS="$PWD/ios/build/snapshot-failures"
export TEST_RUNNER_UI_SCREENSHOTS="$PWD/ios/build/ui-screenshots"
status=0
xcodebuild test \
  -project ios/Schuss.xcodeproj \
  -scheme Schuss \
  -destination "platform=iOS Simulator,id=${udid}" \
  -derivedDataPath ios/build/DerivedData \
  -resultBundlePath ios/build/Schuss.xcresult \
  -onlyUsePackageVersionsFromResolvedFile \
  -parallel-testing-enabled NO || status=$?
echo "diag xcodebuild ends at $(date -u +%T) with $status"
exit "$status"
