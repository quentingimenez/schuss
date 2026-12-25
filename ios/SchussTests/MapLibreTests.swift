import MapLibre
import SchussKit
import SwiftUI
import UIKit
import XCTest

@testable import Schuss

/// Every address that MapLibre is about to ask the network for. MapLibre asks from its own threads.
private final class Network: NSObject, MLNNetworkConfigurationDelegate, @unchecked Sendable {
    private let lock = NSLock()
    private var urls: [URL] = []

    var asked: [URL] { lock.withLock { urls } }

    func willSend(_ request: NSMutableURLRequest) -> NSMutableURLRequest {
        lock.withLock { urls += [request.url].compactMap { $0 } }
        return request
    }
}

/// The map of MapLibre in the app, read in the objects of MapLibre for what the screen does not
/// prove: the style it draws and when it says so, what it hides of MapLibre, and that it asks the
/// network for nothing.
@MainActor
final class MapLibreTests: XCTestCase {
    /// What the map of the test has reported, in order.
    private var events: [MapEvent] = []

    private func bundled(_ theme: Theme, _ scheme: Scheme) throws -> Data {
        try XCTUnwrap(MapStyle.bundled(for: Appearance(theme: theme, scheme: scheme)))
    }

    private func object(_ json: Data) throws -> NSDictionary {
        try XCTUnwrap(JSONSerialization.jsonObject(with: json) as? NSDictionary)
    }

    /// A window of the app that shows `map`, whose reports go to `events`.
    private func host(_ map: MapLibreMap) throws -> UIWindow {
        let scene = try XCTUnwrap(
            UIApplication.shared.connectedScenes.lazy.compactMap { $0 as? UIWindowScene }.first)
        let window = UIWindow(windowScene: scene)
        let controller = UIViewController()
        controller.view = map
        window.rootViewController = controller
        window.isHidden = false
        map.report = { [weak self] in self?.events.append($0) }
        return window
    }

    /// Lets the app run until the map has reported something, for 20 seconds at most.
    private func waitForAReport() {
        let deadline = Date(timeIntervalSinceNow: 20)
        while events.isEmpty && Date() < deadline {
            RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
        }
    }

    /// The map of MapLibre somewhere under `view`.
    private func map(under view: UIView) -> MapLibreMap? {
        (view as? MapLibreMap) ?? view.subviews.compactMap { map(under: $0) }.first
    }

    /// Lets the app run until the map under `view` draws `style`, for 20 seconds at most.
    private func waits(for style: NSDictionary, under view: UIView) -> Bool {
        let deadline = Date(timeIntervalSinceNow: 20)
        while Date() < deadline {
            RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
            let drawn = map(under: view)?.map?.style?.styleJSON
            if (try? object(Data((drawn ?? "").utf8))) == style {
                return true
            }
        }
        return false
    }

    /// The root view of the app with the map of MapLibre, nothing stored, in a window whose
    /// system goes from light to dark while the app runs.
    func testTheMapOfTheRootViewDrawsTheStyleOfTheNewSchemeOfTheSystem() throws {
        let store = try XCTUnwrap(UserDefaults(suiteName: "schuss-tests-\(UUID().uuidString)"))
        let root = RootView(version: "1.2.3") { appearance, report in
            StyledMap(appearance: appearance, report: report)
        }
        let scene = try XCTUnwrap(
            UIApplication.shared.connectedScenes.lazy.compactMap { $0 as? UIWindowScene }.first)
        let window = UIWindow(windowScene: scene)
        window.overrideUserInterfaceStyle = .light
        let host = UIHostingController(rootView: root.defaultAppStorage(store))
        window.rootViewController = host
        window.isHidden = false
        defer { window.isHidden = true }
        let light = try object(bundled(.givre, .light))
        let dark = try object(bundled(.givre, .dark))
        XCTAssertNotEqual(light, dark)
        XCTAssertTrue(waits(for: light, under: host.view))
        window.overrideUserInterfaceStyle = .dark
        XCTAssertTrue(waits(for: dark, under: host.view))
    }

    func testDrawsTheStyleItIsGivenThenTheNextOne() throws {
        let map = MapLibreMap()
        let window = try host(map)
        defer { window.isHidden = true }
        for style in try [bundled(.givre, .light), bundled(.poudreuse, .dark)] {
            events = []
            map.show(style)
            waitForAReport()
            XCTAssertEqual(events, [.loaded])
            let drawn = try XCTUnwrap(map.map?.style?.styleJSON)
            XCTAssertEqual(try object(Data(drawn.utf8)), try object(style))
        }
    }

    func testAStyleThatTheMapAlreadyDrawsChangesNothing() throws {
        let map = MapLibreMap()
        let window = try host(map)
        defer { window.isHidden = true }
        let style = try bundled(.givre, .dark)
        map.show(style)
        waitForAReport()
        let drawn = try XCTUnwrap(map.map)
        events = []
        map.show(style)
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 2))
        XCTAssertEqual(events, [])
        XCTAssertTrue(map.map === drawn)
    }

    func testWithoutAStyleFailsAndMakesNoMap() throws {
        let map = MapLibreMap()
        let window = try host(map)
        defer { window.isHidden = true }
        map.show(nil)
        waitForAReport()
        XCTAssertEqual(events, [.failed])
        XCTAssertNil(map.map)
    }

    /// MapLibre refuses the style, then says that it has drawn a map all the same, an empty one:
    /// the failure comes first, and SchussKit holds the shell to it.
    func testAStyleThatMapLibreRefusesFails() throws {
        let map = MapLibreMap()
        let window = try host(map)
        defer { window.isHidden = true }
        map.show(Data("[]".utf8))
        waitForAReport()
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 2))
        XCTAssertEqual(events.first, .failed)
        XCTAssertEqual(events.reduce(MapState()) { $0.after($1) }, .failed)
    }

    /// The shell credits the map, and every text is one of strings/fr.json.
    func testHidesWhatMapLibreSaysOfItselfAndIsNamedByTheContract() throws {
        let map = MapLibreMap()
        let window = try host(map)
        defer { window.isHidden = true }
        map.show(try bundled(.poudreuse, .light))
        waitForAReport()
        let drawn = try XCTUnwrap(map.map)
        XCTAssertTrue(drawn.logoView.isHidden)
        XCTAssertTrue(drawn.attributionButton.isHidden)
        XCTAssertTrue(drawn.compassView.isHidden)
        XCTAssertEqual(drawn.accessibilityLabel, Texts.mapTitle)
        XCTAssertTrue(map.isAccessibilityElement)
        XCTAssertEqual(map.accessibilityLabel, Texts.mapTitle)
        XCTAssertEqual(drawn.frame, map.bounds)
    }

    func testAsksTheNetworkForNothing() throws {
        let network = Network()
        MLNNetworkConfiguration.sharedManager.delegate = network
        defer { MLNNetworkConfiguration.sharedManager.delegate = nil }
        // MapLibre reaches the recorder by the selector of its protocol: it hears this address.
        let delegate: any MLNNetworkConfigurationDelegate = network
        XCTAssertNotNil(delegate.willSend?(NSMutableURLRequest(url: MapCredit.url)))
        let map = MapLibreMap()
        let window = try host(map)
        defer { window.isHidden = true }
        for theme in Theme.allCases {
            for scheme in Scheme.allCases {
                events = []
                map.show(try bundled(theme, scheme))
                waitForAReport()
                XCTAssertEqual(events, [.loaded], "\(theme) \(scheme)")
            }
        }
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 2))
        XCTAssertEqual(network.asked, [MapCredit.url])
    }
}
