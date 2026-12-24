import SchussKit
import SnapshotTesting
import SwiftUI
import XCTest

@testable import Schuss

/// The shell in each state of the map and each of the four palettes, on the screen of an iPhone:
/// the map that loads with its text, the map with its line of credit, and the text of a map that
/// failed, in light and dark, against their references in `__Snapshots__`, next to this file. The
/// colour of the map of the palette stands in for MapLibre, which a test does not draw.
@MainActor
final class ShellSnapshotTests: XCTestCase {
    func testShellInEachStateAndPalette() {
        for state in MapState.allCases {
            for theme in Theme.allCases {
                for scheme in Scheme.allCases {
                    let palette = SchussPalette.of(Appearance(theme: theme, scheme: scheme))
                    let shell = ShellView(palette: palette, version: "0.0.0", state: state) {
                        palette.mapBase
                    }
                    let style: UIUserInterfaceStyle = scheme == .dark ? .dark : .light
                    assertSnapshot(
                        of: UIHostingController(rootView: shell),
                        as: .image(
                            on: .iPhone13, perceptualPrecision: 0.98,
                            traits: UITraitCollection(userInterfaceStyle: style)),
                        named: "\(state)-\(theme.rawValue)-\(scheme.rawValue)")
                }
            }
        }
    }
}
