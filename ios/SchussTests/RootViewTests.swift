import SchussKit
import SwiftUI
import XCTest

@testable import Schuss

/// The root view shows the shell in the palette of the stored choices and of the scheme of the
/// system: it renders exactly as the shell in the palette that SchussKit chooses.
@MainActor
final class RootViewTests: XCTestCase {
    private let version = "1.2.3"

    /// A store of its own, empty but for `values`: no choice of another test or run counts.
    private func store(_ values: [String: String] = [:]) throws -> UserDefaults {
        let store = try XCTUnwrap(UserDefaults(suiteName: "schuss-tests-\(UUID().uuidString)"))
        for (key, value) in values {
            store.set(value, forKey: key)
        }
        return store
    }

    /// The pixels of `view` on a screen of an iPhone, in the scheme of the system `scheme`.
    private func pixels(_ view: some View, in scheme: ColorScheme) -> Data? {
        let renderer = ImageRenderer(
            content: view.environment(\.colorScheme, scheme).frame(width: 390, height: 844))
        renderer.scale = 2
        return renderer.uiImage?.pngData()
    }

    private func shell(_ theme: Theme, _ scheme: Scheme) -> ShellView {
        ShellView(palette: .of(Appearance(theme: theme, scheme: scheme)), version: version)
    }

    func testFollowsTheSchemeOfTheSystemWhenNothingIsStored() throws {
        let empty = try store()
        let root = RootView(version: version).defaultAppStorage(empty)
        let light = pixels(root, in: .light)
        let dark = pixels(root, in: .dark)
        XCTAssertNotNil(light)
        XCTAssertEqual(light, pixels(shell(.givre, .light), in: .light))
        XCTAssertEqual(dark, pixels(shell(.givre, .dark), in: .dark))
        XCTAssertNotEqual(light, dark)
    }

    func testTakesTheStoredThemeAndSchemeOverTheSystem() throws {
        let stored = try store([
            Appearance.themeKey: Theme.poudreuse.rawValue,
            Appearance.schemeKey: Scheme.dark.rawValue,
        ])
        let root = RootView(version: version).defaultAppStorage(stored)
        let expected = pixels(shell(.poudreuse, .dark), in: .dark)
        XCTAssertNotNil(expected)
        XCTAssertEqual(pixels(root, in: .light), expected)
        XCTAssertEqual(pixels(root, in: .dark), expected)
    }

    func testIgnoresAStoredValueItDoesNotKnow() throws {
        let stored = try store([Appearance.themeKey: "Poudreuse", Appearance.schemeKey: "night"])
        let root = RootView(version: version).defaultAppStorage(stored)
        XCTAssertEqual(pixels(root, in: .dark), pixels(shell(.givre, .dark), in: .dark))
        XCTAssertNotEqual(pixels(root, in: .dark), pixels(shell(.poudreuse, .dark), in: .dark))
    }
}
