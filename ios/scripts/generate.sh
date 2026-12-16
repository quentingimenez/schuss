#!/usr/bin/env bash
# Writes what the Xcode project needs and the repository does not hold: the Swift of the texts,
# from strings/fr.json by schuss-texts (ios/SchussKit), then the project, from ios/project.yml by
# the XcodeGen of XCODEGEN_VERSION, with the committed versions of its packages
# (ios/Package.resolved). Without that file, it prints the versions that Xcode resolves, to
# commit, and fails.
set -euo pipefail
cd "$(dirname "$0")/../.."

mkdir -p ios/build/generated
swift run --package-path ios/SchussKit schuss-texts strings/fr.json \
  ios/build/generated/Texts.swift

xcodegen=${RUNNER_TEMP:?}/xcodegen
rm -rf "$xcodegen"
mkdir -p "$xcodegen"
curl -sSfL -o "$xcodegen/xcodegen.zip" \
  "https://github.com/yonaskolb/XcodeGen/releases/download/${XCODEGEN_VERSION}/xcodegen.zip"
echo "${XCODEGEN_SHA256}  $xcodegen/xcodegen.zip" | shasum -a 256 -c -
unzip -q "$xcodegen/xcodegen.zip" -d "$xcodegen"
"$xcodegen/xcodegen/bin/xcodegen" generate --spec ios/project.yml

swiftpm=ios/Schuss.xcodeproj/project.xcworkspace/xcshareddata/swiftpm
if [ ! -f ios/Package.resolved ]; then
  xcodebuild -resolvePackageDependencies -project ios/Schuss.xcodeproj -scheme Schuss \
    -derivedDataPath ios/build/DerivedData -clonedSourcePackagesDirPath ios/build/SourcePackages
  cat "$swiftpm/Package.resolved"
  echo "generate.sh: no ios/Package.resolved; commit the versions above as that file" >&2
  exit 1
fi
mkdir -p "$swiftpm"
cp ios/Package.resolved "$swiftpm/Package.resolved"
