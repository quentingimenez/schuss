#!/usr/bin/env bash
# Builds the app and runs its tests on the simulator SIMULATOR with iOS SIMULATOR_OS: the unit
# tests and screenshots of SchussTests, the UI tests and accessibility audit of SchussUITests.
# The screenshots that differ from their reference go to ios/build/snapshot-failures, those of the
# app on the simulator to ios/build/ui-screenshots, the result bundle to ios/build/Schuss.xcresult.
set -euo pipefail
cd "$(dirname "$0")/../.."

rm -rf ios/build/Schuss.xcresult ios/build/snapshot-failures ios/build/ui-screenshots
mkdir -p ios/build/ui-screenshots

# The build comes first, while no simulator runs: a simulator that starts keeps the machine busy,
# and a build after it takes minutes more.
xcodebuild build-for-testing \
  -project ios/Schuss.xcodeproj \
  -scheme Schuss \
  -destination "platform=iOS Simulator,name=${SIMULATOR},OS=${SIMULATOR_OS}" \
  -derivedDataPath ios/build/DerivedData \
  -onlyUsePackageVersionsFromResolvedFile
# What the build wrote for the tests: with it, xcodebuild reads neither the project nor its
# packages again.
xctestrun=(ios/build/DerivedData/Build/Products/*.xctestrun)
if [ "${#xctestrun[@]}" -ne 1 ] || [ ! -f "${xctestrun[0]}" ]; then
  echo "test.sh: not one .xctestrun: ${xctestrun[*]}" >&2
  exit 1
fi

udid=$(bash ios/scripts/simulator.sh)
# xcodebuild stops only a simulator that it started.
trap 'xcrun simctl shutdown "$udid"' EXIT

# xcodebuild gives a TEST_RUNNER_ variable to the tests, without its prefix.
export TEST_RUNNER_SNAPSHOT_ARTIFACTS="$PWD/ios/build/snapshot-failures"
export TEST_RUNNER_UI_SCREENSHOTS="$PWD/ios/build/ui-screenshots"
xcodebuild test-without-building \
  -xctestrun "${xctestrun[0]}" \
  -destination "platform=iOS Simulator,id=${udid}" \
  -derivedDataPath ios/build/DerivedData \
  -resultBundlePath ios/build/Schuss.xcresult \
  -parallel-testing-enabled NO
