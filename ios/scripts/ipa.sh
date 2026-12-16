#!/usr/bin/env bash
# Builds the app for the iPhone in Release, without signing it, and zips it as ios/build/Schuss.ipa
# (Payload/Schuss.app): SideStore signs it on the phone, with the Apple ID of its user.
set -euo pipefail
cd "$(dirname "$0")/../.."

xcodebuild build \
  -project ios/Schuss.xcodeproj \
  -scheme Schuss \
  -configuration Release \
  -destination generic/platform=iOS \
  -derivedDataPath ios/build/DerivedData \
  -clonedSourcePackagesDirPath ios/build/SourcePackages \
  -onlyUsePackageVersionsFromResolvedFile \
  CODE_SIGNING_ALLOWED=NO

rm -rf ios/build/ipa ios/build/Schuss.ipa
mkdir -p ios/build/ipa/Payload
cp -R ios/build/DerivedData/Build/Products/Release-iphoneos/Schuss.app ios/build/ipa/Payload/
test -x ios/build/ipa/Payload/Schuss.app/Schuss
(cd ios/build/ipa && zip -qry ../Schuss.ipa Payload)
unzip -l ios/build/Schuss.ipa | tail -n 1
