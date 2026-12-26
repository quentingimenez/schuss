#!/usr/bin/env bash
# MEASUREMENT ONLY, never merged: the tests of the app, on the simulator as VARIANT starts it.
#   main        ios/scripts/test.sh as it is on main
#   quiet       build, start the simulator, stop its apsd, test
#   quiet-wait  the same, and wait for a load under 100 (300 s at most) before the tests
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
xcrun simctl boot "$udid"
until xcrun simctl spawn "$udid" launchctl print system/com.apple.apsd >/dev/null 2>&1; do sleep 1; done
xcrun simctl spawn "$udid" launchctl disable system/com.apple.apsd; say "disable $?"
xcrun simctl spawn "$udid" launchctl bootout system/com.apple.apsd; say "bootout $?"
xcrun simctl bootstatus "$udid" > /dev/null; say "booted"
if [ "$VARIANT" = quiet-wait ]; then
  waited=$SECONDS
  until sysctl -n vm.loadavg | awk '{exit !($2 < 100)}' || [ $((SECONDS - waited)) -ge 300 ]; do sleep 5; done
  say "waited $((SECONDS - waited)) s, load $(sysctl -n vm.loadavg)"
fi
export TEST_RUNNER_SNAPSHOT_ARTIFACTS="$PWD/ios/build/snapshot-failures"
export TEST_RUNNER_UI_SCREENSHOTS="$PWD/ios/build/ui-screenshots"
xctestrun=(ios/build/DerivedData/Build/Products/*.xctestrun)
code=0
xcodebuild test-without-building -xctestrun "${xctestrun[0]}" \
  -destination "platform=iOS Simulator,id=${udid}" -derivedDataPath ios/build/DerivedData \
  -resultBundlePath ios/build/Schuss.xcresult -parallel-testing-enabled NO || code=$?
say "tests exit $code, apsd: $(pgrep -x apsd | wc -l)"
exit "$code"
