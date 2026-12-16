#!/usr/bin/env bash
# Builds the app and runs its tests on the simulator that simulator.sh boots (SIMULATOR with iOS
# SIMULATOR_OS), once it has booted: the unit tests and screenshots of SchussTests, the UI tests
# and accessibility audit of SchussUITests. The Swift packages are cloned in
# ios/build/SourcePackages, which the job caches.
# The screenshots that differ from their reference go to ios/build/snapshot-failures, those of the
# app on the simulator to ios/build/ui-screenshots, the result bundle to ios/build/Schuss.xcresult.
set -euo pipefail
cd "$(dirname "$0")/../.."

udid=$(cat "${RUNNER_TEMP:?}/simulator-udid")
start=$(date +%s)
cat "$RUNNER_TEMP/simulator-boot.log" 2>/dev/null || true
xcrun simctl bootstatus "$udid" -b
echo "test.sh: waited $(($(date +%s) - start)) s for the boot of $udid"

rm -rf ios/build/Schuss.xcresult ios/build/snapshot-failures ios/build/ui-screenshots
mkdir -p ios/build/ui-screenshots
# xcodebuild gives a TEST_RUNNER_ variable to the tests, without its prefix.
export TEST_RUNNER_SNAPSHOT_ARTIFACTS="$PWD/ios/build/snapshot-failures"
export TEST_RUNNER_UI_SCREENSHOTS="$PWD/ios/build/ui-screenshots"
xcodebuild test \
  -project ios/Schuss.xcodeproj \
  -scheme Schuss \
  -destination "id=$udid" \
  -derivedDataPath ios/build/DerivedData \
  -clonedSourcePackagesDirPath ios/build/SourcePackages \
  -resultBundlePath ios/build/Schuss.xcresult \
  -onlyUsePackageVersionsFromResolvedFile \
  -parallel-testing-enabled NO
