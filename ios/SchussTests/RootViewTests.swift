import SchussKit
import SwiftUI
import XCTest

@testable import Schuss

/// The root view shows the shell in the palette of the stored choices and of the scheme of the
/// system: it renders exactly as the shell in the palette that SchussKit chooses, and asks the
/// system for the stored scheme, which its window, its status bar and its system controls take.
/// It gives its map that palette and hears what the map reports. A stand-in takes the place of
/// MapLibre: the colour of the map of the palette it is given.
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

    /// The pixels of `view` on a screen of an iPhone, in the scheme of the system `scheme`. Core
    /// Graphics draws them: `uiImage` waits two seconds, twice, for Metal to build its first
    /// pipeline, then gives no image, and on the CI that build has taken up to 23 seconds.
    private func pixels(_ view: some View, in scheme: ColorScheme) -> Data? {
        let renderer = ImageRenderer(
            content: view.environment(\.colorScheme, scheme).frame(width: 390, height: 844))
        var pixels: Data?
        renderer.render(rasterizationScale: 2) { size, draw in
            let format = UIGraphicsImageRendererFormat()
            format.scale = 2
            pixels = UIGraphicsImageRenderer(size: size, format: format).pngData { context in
                // SwiftUI draws with the origin at the bottom, UIKit gives it at the top.
                context.cgContext.translateBy(x: 0, y: size.height)
                context.cgContext.scaleBy(x: 1, y: -1)
                draw(context.cgContext)
            }
        }
        // MEASUREMENT: what was drawn, to look at.
        if let folder = ProcessInfo.processInfo.environment["SNAPSHOT_ARTIFACTS"], let pixels {
            try? FileManager.default.createDirectory(
                atPath: folder, withIntermediateDirectories: true)
            let name = "diag-\(scheme == .dark ? "dark" : "light")-\(pixels.count).png"
            try? pixels.write(to: URL(fileURLWithPath: folder).appendingPathComponent(name))
        }
        return pixels
    }

    /// A window of the app that has shown `view` for half a second, while the system is in
    /// `system`: SwiftUI gives the window the scheme it asks for, and the shell follows what its
    /// map reports, after an update, a turn of the run loop.
    private func host(_ view: some View, system: UIUserInterfaceStyle) throws -> UIWindow {
        let scene = try XCTUnwrap(
            UIApplication.shared.connectedScenes.lazy.compactMap { $0 as? UIWindowScene }.first)
        let window = UIWindow(windowScene: scene)
        window.overrideUserInterfaceStyle = system
        let host = UIHostingController(rootView: view)
        window.rootViewController = host
        window.isHidden = false
        host.view.layoutIfNeeded()
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.5))
        return window
    }

    /// The scheme of a window of the app that shows `view`, while the system is in `system`: the
    /// one that the view asks of the system, or `system` when it asks for none.
    private func windowScheme(of view: some View, system: UIUserInterfaceStyle) throws
        -> UIUserInterfaceStyle
    {
        let window = try host(view, system: system)
        defer { window.isHidden = true }
        return try XCTUnwrap(window.rootViewController?.view).traitCollection.userInterfaceStyle
    }

    /// What a stand-in for the map lives through, in order, while the root view is on screen and
    /// the map reports `event` as soon as it is shown.
    private func life(ofAMapThatReports event: MapEvent) throws -> [String] {
        var seen: [String] = []
        let root = RootView(version: version) { _, report in
            Color.clear
                .onAppear {
                    seen.append("shown")
                    report(event)
                }
                .onDisappear { seen.append("gone") }
        }
        let window = try host(root.defaultAppStorage(try store()), system: .light)
        // Read before the window goes, which takes every view with it.
        let lived = seen
        window.isHidden = true
        return lived
    }

    private func shell(_ theme: Theme, _ scheme: Scheme) -> some View {
        let palette = SchussPalette.of(Appearance(theme: theme, scheme: scheme))
        return ShellView(palette: palette, version: version, state: MapState()) { palette.mapBase }
    }

    /// The root view, its choices stored in `store`.
    private func rootView(_ store: UserDefaults) -> some View {
        RootView(version: version) { appearance, _ in SchussPalette.of(appearance).mapBase }
            .defaultAppStorage(store)
    }

    func testAMapThatFailedLeavesItsPlace() throws {
        XCTAssertEqual(try life(ofAMapThatReports: .failed), ["shown", "gone"])
    }

    func testAMapThatLoadedStaysTheSameOne() throws {
        XCTAssertEqual(try life(ofAMapThatReports: .loaded), ["shown"])
    }

    func testFollowsTheSchemeOfTheSystemWhenNothingIsStored() throws {
        let empty = try store()
        let root = rootView(empty)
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
        let root = rootView(stored)
        let expected = pixels(shell(.poudreuse, .dark), in: .dark)
        XCTAssertNotNil(expected)
        XCTAssertEqual(pixels(root, in: .light), expected)
        XCTAssertEqual(pixels(root, in: .dark), expected)
    }

    func testIgnoresAStoredValueItDoesNotKnow() throws {
        let stored = try store([Appearance.themeKey: "Poudreuse", Appearance.schemeKey: "night"])
        let root = rootView(stored)
        XCTAssertEqual(pixels(root, in: .dark), pixels(shell(.givre, .dark), in: .dark))
        XCTAssertNotEqual(pixels(root, in: .dark), pixels(shell(.poudreuse, .dark), in: .dark))
    }

    func testAsksTheSystemForTheStoredScheme() throws {
        let dark = try store([Appearance.schemeKey: Scheme.dark.rawValue])
        let light = try store([Appearance.schemeKey: Scheme.light.rawValue])
        let inDark = rootView(dark)
        let inLight = rootView(light)
        XCTAssertEqual(try windowScheme(of: inDark, system: .light), .dark)
        XCTAssertEqual(try windowScheme(of: inLight, system: .dark), .light)
    }

    func testLeavesTheSchemeOfTheSystemWhenNothingIsStored() throws {
        let root = rootView(try store())
        XCTAssertEqual(try windowScheme(of: root, system: .light), .light)
        XCTAssertEqual(try windowScheme(of: root, system: .dark), .dark)
    }

    func testLeavesTheSchemeOfTheSystemForAStoredValueItDoesNotKnow() throws {
        let stored = try store([Appearance.schemeKey: "Dark"])
        let root = rootView(stored)
        XCTAssertEqual(try windowScheme(of: root, system: .light), .light)
    }
}
