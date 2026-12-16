import SchussKit
import SwiftUI
import XCTest

@testable import Schuss

/// The root view shows the shell in the palette of the stored choices and of the scheme of the
/// system: it renders exactly as the shell in the palette that SchussKit chooses, and asks the
/// system for the stored scheme, which its window, its status bar and its system controls take.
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

    /// The scheme of a window of the app that shows `view`, while the system is in `system`: the
    /// one that the view asks of the system, or `system` when it asks for none.
    private func windowScheme(of view: some View, system: UIUserInterfaceStyle) throws
        -> UIUserInterfaceStyle
    {
        let scene = try XCTUnwrap(
            UIApplication.shared.connectedScenes.lazy.compactMap { $0 as? UIWindowScene }.first)
        let window = UIWindow(windowScene: scene)
        window.overrideUserInterfaceStyle = system
        let host = UIHostingController(rootView: view)
        window.rootViewController = host
        window.isHidden = false
        defer { window.isHidden = true }
        host.view.layoutIfNeeded()
        // SwiftUI gives the window the scheme it asks for after an update: a turn of the run loop.
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.5))
        return host.view.traitCollection.userInterfaceStyle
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

    func testAsksTheSystemForTheStoredScheme() throws {
        let dark = try store([Appearance.schemeKey: Scheme.dark.rawValue])
        let light = try store([Appearance.schemeKey: Scheme.light.rawValue])
        let inDark = RootView(version: version).defaultAppStorage(dark)
        let inLight = RootView(version: version).defaultAppStorage(light)
        XCTAssertEqual(try windowScheme(of: inDark, system: .light), .dark)
        XCTAssertEqual(try windowScheme(of: inLight, system: .dark), .light)
    }

    func testLeavesTheSchemeOfTheSystemWhenNothingIsStored() throws {
        let root = RootView(version: version).defaultAppStorage(try store())
        XCTAssertEqual(try windowScheme(of: root, system: .light), .light)
        XCTAssertEqual(try windowScheme(of: root, system: .dark), .dark)
    }

    func testLeavesTheSchemeOfTheSystemForAStoredValueItDoesNotKnow() throws {
        let stored = try store([Appearance.schemeKey: "Dark"])
        let root = RootView(version: version).defaultAppStorage(stored)
        XCTAssertEqual(try windowScheme(of: root, system: .light), .light)
    }
}
