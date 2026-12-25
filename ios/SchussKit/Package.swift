// swift-tools-version: 6.0

// The logic of the iPhone app, without UIKit or SwiftUI: `swift test` runs it on Linux (Coder and
// the Linux job of .github/workflows/ios.yml). On macOS, only the baseline run of Muter does, on a
// PR that changes its sources. No dependency: the tests need no network.

import PackageDescription

let package = Package(
    name: "SchussKit",
    platforms: [.iOS(.v17), .macOS(.v14)],
    products: [
        .library(name: "SchussKit", targets: ["SchussKit"]),
        .executable(name: "schuss-texts", targets: ["schuss-texts"]),
    ],
    targets: [
        // What the app decides: the appearance, the style and the state of the map, the recording
        // of the positions and the barometer.
        .target(name: "SchussKit"),
        // strings/fr.json to the Swift source of the texts, which the build of the app compiles.
        .target(name: "SchussTexts"),
        .executableTarget(name: "schuss-texts", dependencies: ["SchussTexts"]),
        .testTarget(name: "SchussKitTests", dependencies: ["SchussKit"]),
        .testTarget(name: "SchussTextsTests", dependencies: ["SchussTexts"]),
    ]
)
