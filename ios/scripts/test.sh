#!/usr/bin/env bash
# Builds the app and runs its tests on the simulator SIMULATOR with iOS SIMULATOR_OS: the unit
# tests and screenshots of SchussTests, the UI tests and accessibility audit of SchussUITests.
# The screenshots that differ from their reference go to ios/build/snapshot-failures, those of the
# app on the simulator to ios/build/ui-screenshots, the result bundle to ios/build/Schuss.xcresult.
# Twice: on the device in light, then in dark. simctl sets its scheme, which a test cannot do on
# this simulator, and DEVICE_SCHEME names it to the tests.
set -euo pipefail
cd "$(dirname "$0")/../.."

rm -rf ios/build/Schuss.xcresult ios/build/snapshot-failures ios/build/ui-screenshots
mkdir -p ios/build/ui-screenshots
# xcodebuild gives a TEST_RUNNER_ variable to the tests, without its prefix.
export TEST_RUNNER_SNAPSHOT_ARTIFACTS="$PWD/ios/build/snapshot-failures"
export TEST_RUNNER_UI_SCREENSHOTS="$PWD/ios/build/ui-screenshots"
# The identifier of the simulator: simctl lists "    name (identifier) (state)" under its iOS.
devices="$(xcrun simctl list devices available)"
udid="$(sed -n "/^-- iOS ${SIMULATOR_OS} --\$/,/^-- /p" <<<"$devices" \
  | sed -E -n "s/^    ${SIMULATOR} \(([0-9A-F-]{36})\) .*/\1/p" | sed -n 1p)"
echo "$devices"
echo "simulator: ${udid}"
xcrun simctl bootstatus "$udid" -b
# Whatever happens, the simulator is left in light, as a new one is.
trap 'xcrun simctl ui "$udid" appearance light' EXIT
for scheme in light dark; do
  # Only the result bundle of a pass that failed stays.
  rm -rf ios/build/Schuss.xcresult
  xcrun simctl ui "$udid" appearance "$scheme"
  # Diagnostic: what simctl says of the scheme, and the settings of the device on its screen.
  xcrun simctl ui "$udid" appearance
  xcrun simctl launch "$udid" com.apple.Preferences
  sleep 8
  xcrun simctl io "$udid" screenshot "ios/build/ui-screenshots/diag-settings-${scheme}.png"
  xcrun simctl terminate "$udid" com.apple.Preferences
  TEST_RUNNER_DEVICE_SCHEME="$scheme" xcodebuild test \
    -project ios/Schuss.xcodeproj \
    -scheme Schuss \
    -destination "platform=iOS Simulator,id=${udid}" \
    -derivedDataPath ios/build/DerivedData \
    -resultBundlePath ios/build/Schuss.xcresult \
    -onlyUsePackageVersionsFromResolvedFile \
    -parallel-testing-enabled NO
done
