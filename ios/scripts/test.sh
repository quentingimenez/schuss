#!/usr/bin/env bash
# MEASUREMENT (branch diag/ios-simulator-load): the third candidate. It builds the app and its
# tests while no simulator runs, starts the simulator and waits for it (simulator.sh), then runs
# the tests without building, and stops the simulator. With what the machine does meanwhile.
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

rm -rf ios/build/Schuss.xcresult ios/build/snapshot-failures ios/build/ui-screenshots
mkdir -p ios/build/ui-screenshots
echo "diag build starts at $(date -u +%T)"
xcodebuild build-for-testing \
  -project ios/Schuss.xcodeproj \
  -scheme Schuss \
  -destination "platform=iOS Simulator,name=${SIMULATOR},OS=${SIMULATOR_OS}" \
  -derivedDataPath ios/build/DerivedData \
  -onlyUsePackageVersionsFromResolvedFile
echo "diag build ends at $(date -u +%T)"
xcrun simctl list devices | grep -E "${SIMULATOR} \(" | sed 's/^/diag after the build: /'
# What build-for-testing wrote for the tests: with it, xcodebuild reads neither the project nor
# its packages again.
xctestrun=(ios/build/DerivedData/Build/Products/*.xctestrun)
if [ "${#xctestrun[@]}" -ne 1 ] || [ ! -f "${xctestrun[0]}" ]; then
  echo "test.sh: not one .xctestrun: ${xctestrun[*]}" >&2
  exit 1
fi
echo "diag xctestrun: ${xctestrun[0]}"

echo "diag simulator starts at $(date -u +%T)"
udid=$(bash ios/scripts/simulator.sh)
echo "diag simulator ready at $(date -u +%T)"
sampler &
sampler_pid=$!
# xcodebuild stops only a simulator that it started.
trap 'kill "$sampler_pid" 2>/dev/null || true; xcrun simctl shutdown "$udid"' EXIT

# xcodebuild gives a TEST_RUNNER_ variable to the tests, without its prefix.
export TEST_RUNNER_SNAPSHOT_ARTIFACTS="$PWD/ios/build/snapshot-failures"
export TEST_RUNNER_UI_SCREENSHOTS="$PWD/ios/build/ui-screenshots"
status=0
xcodebuild test-without-building \
  -xctestrun "${xctestrun[0]}" \
  -destination "platform=iOS Simulator,id=${udid}" \
  -derivedDataPath ios/build/DerivedData \
  -resultBundlePath ios/build/Schuss.xcresult \
  -parallel-testing-enabled NO || status=$?
echo "diag xcodebuild ends at $(date -u +%T) with $status"
ls -l ios/build/ui-screenshots ios/build/snapshot-failures 2>&1 | sed 's/^/diag files: /'
exit "$status"
