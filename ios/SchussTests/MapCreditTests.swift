import SchussKit
import SnapshotTesting
import SwiftUI
import XCTest

@testable import Schuss

/// The credit of the map in the shell: never cut, and a link to the page that SchussKit names.
@MainActor
final class MapCreditTests: XCTestCase {
    private let palette = SchussPalette.of(Appearance(theme: .givre, scheme: .light))

    /// At the largest size of text of the system, the credit is wider than the screen: it takes
    /// more lines, and the reference in `__Snapshots__` shows it whole.
    func testTheCreditTakesMoreLinesAtTheLargestTextSize() {
        let shell = ShellView(palette: palette, version: "0.0.0", state: .ready) {
            palette.mapBase
        }
        assertSnapshot(
            of: UIHostingController(rootView: shell),
            as: .image(
                on: .iPhone13, perceptualPrecision: 0.98,
                traits: UITraitCollection(
                    preferredContentSizeCategory: .accessibilityExtraExtraExtraLarge)),
            named: "ready-givre-light-largest-text")
    }

    /// The value of the credit, as SwiftUI builds it, holds one address: the one of its link.
    func testTheCreditOpensThePageThatSchussKitNames() {
        XCTAssertEqual(addresses(in: MapCreditLink(palette: palette).body), [MapCredit.url])
    }

    /// Every address in `value`, wherever SwiftUI keeps it, 16 values deep at most.
    private func addresses(in value: Any, depth: Int = 16) -> [URL] {
        if let address = value as? URL {
            return [address]
        }
        guard depth > 0 else { return [] }
        return Mirror(reflecting: value).children.flatMap {
            addresses(in: $0.value, depth: depth - 1)
        }
    }
}
