import SchussKit
import SnapshotTesting
import SwiftUI
import XCTest

@testable import Schuss

/// The shell in each of the four palettes, on the screen of an iPhone: the screenshots of the CI,
/// in light and dark, against their references in `__Snapshots__`, next to this file.
@MainActor
final class ShellSnapshotTests: XCTestCase {
    func testShellInEachPalette() {
        for theme in Theme.allCases {
            for scheme in Scheme.allCases {
                let shell = ShellView(
                    palette: .of(Appearance(theme: theme, scheme: scheme)), version: "0.0.0")
                let style: UIUserInterfaceStyle = scheme == .dark ? .dark : .light
                assertSnapshot(
                    of: UIHostingController(rootView: shell),
                    as: .image(
                        on: .iPhone13, perceptualPrecision: 0.98,
                        traits: UITraitCollection(userInterfaceStyle: style)),
                    named: "\(theme.rawValue)-\(scheme.rawValue)")
            }
        }
    }
}
