#!/usr/bin/env bash
# Selects the Xcode of XCODE_VERSION (.github/workflows/ios.yml), and checks that its Swift has the
# major and minor version of SWIFT_VERSION, the Swift of the Linux job and of the Coder image: the
# tests of SchussKit on Linux run the language that builds the app.
set -euo pipefail

sudo xcode-select --switch "/Applications/Xcode_${XCODE_VERSION}.app"
xcodebuild -version
linux=${SWIFT_VERSION:?}
xcode=$(swift --version 2>&1 |
  sed -n 's/.*Swift version \([0-9][0-9]*\.[0-9][0-9]*\).*/\1/p' | head -n 1)
if [ "$xcode" != "${linux%.*}" ]; then
  echo "xcode.sh: Xcode ${XCODE_VERSION} has Swift ${xcode:-?}, the Linux job has $linux" >&2
  exit 1
fi
echo "xcode.sh: Xcode ${XCODE_VERSION}, Swift $xcode"
