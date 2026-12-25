#!/usr/bin/env bash
# MEASUREMENT ONLY (branch diag/ios-simulator-load): test.sh of main, with what the machine does
# while it runs. Every 4 seconds, the load, the memory and the 8 processes that use the most
# processor, on lines that start with `diag`.
set -euo pipefail
cd "$(dirname "$0")/../.."

sampler() {
  while :; do
    top -l 2 -s 4 -n 8 -o cpu -stats pid,cpu,time,command 2>/dev/null |
      awk -v now="$(date -u +%T)" '
        /^Processes:/ { n++ }
        n == 2 && (/^Load Avg/ || /^CPU usage/ || /^PhysMem/ || /^ *[0-9]+ /) { print "diag " now " " $0 }'
  done
}

echo "diag machine: $(sysctl -n hw.ncpu) processors, $(($(sysctl -n hw.memsize) / 1048576)) MB"
echo "diag simulators before:"
xcrun simctl list devices | grep -E "^-- |${SIMULATOR} \(" | sed 's/^/diag   /'
if [ -n "${SIMULATOR_UDID:-}" ]; then
  echo "diag bootstatus starts at $(date -u +%T)"
  xcrun simctl bootstatus "$SIMULATOR_UDID" -b | sed 's/^/diag   /'
  echo "diag bootstatus ends at $(date -u +%T)"
fi

sampler &
sampler_pid=$!
trap 'kill "$sampler_pid" 2>/dev/null || true' EXIT

rm -rf ios/build/Schuss.xcresult ios/build/snapshot-failures ios/build/ui-screenshots
mkdir -p ios/build/ui-screenshots
# xcodebuild gives a TEST_RUNNER_ variable to the tests, without its prefix.
export TEST_RUNNER_SNAPSHOT_ARTIFACTS="$PWD/ios/build/snapshot-failures"
export TEST_RUNNER_UI_SCREENSHOTS="$PWD/ios/build/ui-screenshots"
status=0
xcodebuild test \
  -project ios/Schuss.xcodeproj \
  -scheme Schuss \
  -destination "platform=iOS Simulator,name=${SIMULATOR},OS=${SIMULATOR_OS}" \
  -derivedDataPath ios/build/DerivedData \
  -resultBundlePath ios/build/Schuss.xcresult \
  -onlyUsePackageVersionsFromResolvedFile \
  -parallel-testing-enabled NO || status=$?
echo "diag xcodebuild ends at $(date -u +%T) with $status"
echo "diag simulators after:"
xcrun simctl list devices | grep -E "^-- |${SIMULATOR} \(" | sed 's/^/diag   /'
exit "$status"
