#!/usr/bin/env bash
# Assembles ios/build/SchussFFI.xcframework, which the app links: the static libraries of the ffi
# crate for the iPhone and its simulator (the stages ios and ios-sim, which the job builds first),
# with the C header and module map of the Swift bindings (ffi/bindings/swift).
set -euo pipefail
cd "$(dirname "$0")/../.."

target=$(cargo metadata --format-version 1 --no-deps --locked | jq -r .target_directory)
headers=ios/build/ffi-headers
rm -rf "$headers" ios/build/SchussFFI.xcframework
mkdir -p "$headers"
cp ffi/bindings/swift/schussFFI.h "$headers/"
cp ffi/bindings/swift/schussFFI.modulemap "$headers/module.modulemap"
xcodebuild -create-xcframework \
  -library "$target/aarch64-apple-ios/debug/libschuss_ffi.a" -headers "$headers" \
  -library "$target/aarch64-apple-ios-sim/debug/libschuss_ffi.a" -headers "$headers" \
  -output ios/build/SchussFFI.xcframework
