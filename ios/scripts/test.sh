#!/usr/bin/env bash
# Builds the app and runs its tests on the simulator SIMULATOR with iOS SIMULATOR_OS: the UI tests
# and accessibility audit of SchussUITests, the unit tests and screenshots of SchussTests.
# The screenshots that differ from their reference go to ios/build/snapshot-failures, those of the
# app on the simulator to ios/build/ui-screenshots, the result bundles to ios/build/results.
set -euo pipefail
cd "$(dirname "$0")/../.."

products=ios/build/DerivedData/Build/Products
rm -rf ios/build/results ios/build/snapshot-failures ios/build/ui-screenshots "$products"/*.xctestrun
mkdir -p ios/build/results ios/build/ui-screenshots
# The build comes first: it would slow down the start of the simulator.
xcodebuild build-for-testing \
  -project ios/Schuss.xcodeproj \
  -scheme Schuss \
  -destination "platform=iOS Simulator,name=${SIMULATOR},OS=${SIMULATOR_OS}" \
  -derivedDataPath ios/build/DerivedData \
  -onlyUsePackageVersionsFromResolvedFile
lists=("$products"/*.xctestrun)
if [ "${#lists[@]}" -ne 1 ] || [ ! -f "${lists[0]}" ]; then
  echo "test.sh: not one .xctestrun in $products: ${lists[*]}" >&2
  exit 1
fi

udid=$(bash ios/scripts/simulator.sh)
# The tests get each TEST_RUNNER_ variable without its prefix.
export TEST_RUNNER_SNAPSHOT_ARTIFACTS="$PWD/ios/build/snapshot-failures"
export TEST_RUNNER_UI_SCREENSHOTS="$PWD/ios/build/ui-screenshots"
# The UI tests launch the app under the time limit of XCTest: they run as soon as the simulator is
# ready. A red target does not hide the result of the other.
code=0
for target in SchussUITests SchussTests; do
  xcodebuild test-without-building \
    -xctestrun "${lists[0]}" \
    -only-testing:"$target" \
    -destination "platform=iOS Simulator,id=$udid" \
    -resultBundlePath "ios/build/results/$target.xcresult" \
    -parallel-testing-enabled NO || code=$?
done
xcrun simctl shutdown "$udid" || true
exit "$code"
