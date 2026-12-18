import SchussKit
import SwiftUI
import XCTest

@testable import Schuss

/// Each appearance takes the palette of design/dist of its theme and scheme.
final class PaletteTests: XCTestCase {
    func testEachAppearanceHasThePaletteOfItsThemeAndScheme() {
        let palettes: [(Appearance, SchussPalette)] = [
            (Appearance(theme: .givre, scheme: .light), SchussTokens.givreLight),
            (Appearance(theme: .givre, scheme: .dark), SchussTokens.givreDark),
            (Appearance(theme: .poudreuse, scheme: .light), SchussTokens.poudreuseLight),
            (Appearance(theme: .poudreuse, scheme: .dark), SchussTokens.poudreuseDark),
        ]
        for (appearance, expected) in palettes {
            let palette = SchussPalette.of(appearance)
            XCTAssertEqual(palette.bg, expected.bg, "\(appearance)")
            XCTAssertEqual(palette.text, expected.text, "\(appearance)")
            XCTAssertEqual(palette.text2, expected.text2, "\(appearance)")
            XCTAssertEqual(palette.accent, expected.accent, "\(appearance)")
        }
    }

    func testTheFourAppearancesHaveFourPalettes() {
        var accents: Set<Color> = []
        for theme in Theme.allCases {
            for scheme in Scheme.allCases {
                accents.insert(SchussPalette.of(Appearance(theme: theme, scheme: scheme)).accent)
            }
        }
        XCTAssertEqual(accents.count, 4)
    }

    func testEachSchemeIsTheSchemeOfSwiftUI() {
        XCTAssertEqual(ColorScheme(Scheme.light), .light)
        XCTAssertEqual(ColorScheme(Scheme.dark), .dark)
    }
}
