#!/usr/bin/env bash
# MEASUREMENT ONLY, never merged: the tests of the app, on the simulator as VARIANT starts it.
#   main        ios/scripts/test.sh as it is on main
#   probe       build, start the simulator, wait until an app of the system launches in 5 s at most
#               three times in a row (600 s at most), then the UI tests, then the unit tests
set -uo pipefail
start=$SECONDS
say() { echo "diag t=$((SECONDS - start)) $*"; }
( while sleep 15; do echo "diag t=$((SECONDS - start)) load $(sysctl -n vm.loadavg)"; done ) &
sampler=$!
trap 'kill $sampler' EXIT
if [ "$VARIANT" = main ]; then
  bash ios/scripts/test.sh; code=$?
  say "tests exit $code"; exit "$code"
fi
set -e
mkdir -p ios/build/ui-screenshots
xcodebuild build-for-testing -project ios/Schuss.xcodeproj -scheme Schuss \
  -destination "platform=iOS Simulator,name=${SIMULATOR},OS=${SIMULATOR_OS}" \
  -derivedDataPath ios/build/DerivedData -onlyUsePackageVersionsFromResolvedFile
say "built"
udid=$(xcrun simctl list devices available -j | python3 -c '
import json, os, sys
os_ = "iOS-" + os.environ["SIMULATOR_OS"].replace(".", "-")
for runtime, devices in json.load(sys.stdin)["devices"].items():
    if runtime.endswith(os_):
        for d in devices:
            if d["name"] == os.environ["SIMULATOR"]:
                print(d["udid"]); sys.exit()')
xcrun simctl bootstatus "$udid" -b > /dev/null; say "booted"
fast=0; since=$SECONDS
while [ "$fast" -lt 3 ] && [ $((SECONDS - since)) -lt 600 ]; do
  before=$SECONDS
  xcrun simctl launch "$udid" com.apple.Preferences > /dev/null 2>&1 || true
  took=$((SECONDS - before)); say "probe $took s"
  xcrun simctl terminate "$udid" com.apple.Preferences > /dev/null 2>&1 || true
  if [ "$took" -le 5 ]; then fast=$((fast + 1)); else fast=0; fi
  sleep 3
done
say "probed, $fast fast in a row"
export TEST_RUNNER_SNAPSHOT_ARTIFACTS="$PWD/ios/build/snapshot-failures"
export TEST_RUNNER_UI_SCREENSHOTS="$PWD/ios/build/ui-screenshots"
xctestrun=(ios/build/DerivedData/Build/Products/*.xctestrun)
code=0
for target in SchussUITests SchussTests; do
  say "start $target"
  xcodebuild test-without-building -xctestrun "${xctestrun[0]}" -only-testing:$target \
    -destination "platform=iOS Simulator,id=${udid}" -derivedDataPath ios/build/DerivedData \
    -resultBundlePath "ios/build/$target.xcresult" -parallel-testing-enabled NO || code=$?
done
say "tests exit $code"
exit "$code"
