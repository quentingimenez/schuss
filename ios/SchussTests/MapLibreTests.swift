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

    /// Lets the app run until `done`, for 20 seconds at most. False when it never is.
    @discardableResult
    private func wait(until done: () -> Bool) -> Bool {
        let deadline = Date(timeIntervalSinceNow: 20)
        while !done() && Date() < deadline {
            RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
        }
        return done()
    }

    /// The map of MapLibre somewhere under `view`.
    private func map(under view: UIView) -> MapLibreMap? {
        (view as? MapLibreMap) ?? view.subviews.compactMap { map(under: $0) }.first
    }

    /// Whether the map of MapLibre under `view` has drawn a style, and it is `style`.
    private func draws(_ style: NSDictionary, under view: UIView) -> Bool {
        guard let drawn = map(under: view)?.map?.style?.styleJSON else { return false }
        return (try? object(Data(drawn.utf8))) == style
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
        XCTAssertTrue(wait { draws(light, under: host.view) })
        window.overrideUserInterfaceStyle = .dark
        XCTAssertTrue(wait { draws(dark, under: host.view) })
    }

    func testDrawsTheStyleItIsGivenThenTheNextOne() throws {
        let map = MapLibreMap()
        let window = try host(map)
        defer { window.isHidden = true }
        for style in try [bundled(.givre, .light), bundled(.poudreuse, .dark)] {
            events = []
            map.show(style)
            wait { !events.isEmpty }
            XCTAssertEqual(events, [.loaded])
            let drawn = try XCTUnwrap(map.map?.style?.styleJSON)
            XCTAssertEqual(try object(Data(drawn.utf8)), try object(style))
        }
    }

    /// The app computes the style again at each update of its views. MapLibre drops the style
    /// it has drawn as soon as it is given one: here it still has it, read at once.
    func testAStyleThatTheMapAlreadyDrawsChangesNothing() throws {
        let map = MapLibreMap()
        let window = try host(map)
        defer { window.isHidden = true }
        map.show(try bundled(.givre, .dark))
        wait { !events.isEmpty }
        let drawn = try XCTUnwrap(map.map)
        let style = try XCTUnwrap(drawn.style)
        map.show(try bundled(.givre, .dark))
        XCTAssertTrue(drawn.style === style)
        XCTAssertTrue(map.map === drawn)
    }

    func testWithoutAStyleFailsAndMakesNoMap() throws {
        let map = MapLibreMap()
        let window = try host(map)
        defer { window.isHidden = true }
        map.show(nil)
        wait { !events.isEmpty }
        XCTAssertEqual(events, [.failed])
        XCTAssertNil(map.map)
    }

    /// MapLibre refuses the style while it is given, then says that it has drawn a map all the
    /// same, an empty one. The view tells both in that order, and SchussKit holds the shell to
    /// the failure: the first thing told is the failure.
    func testAStyleThatMapLibreRefusesFails() throws {
        let map = MapLibreMap()
        let window = try host(map)
        defer { window.isHidden = true }
        map.show(Data("[]".utf8))
        wait { !events.isEmpty }
        XCTAssertEqual(events.first, .failed)
    }

    /// The shell credits the map, and every text is one of strings/fr.json.
    func testHidesWhatMapLibreSaysOfItselfAndIsNamedByTheContract() throws {
        let map = MapLibreMap()
        let window = try host(map)
        defer { window.isHidden = true }
        map.show(try bundled(.poudreuse, .light))
        wait { !events.isEmpty }
        let drawn = try XCTUnwrap(map.map)
        XCTAssertTrue(drawn.logoView.isHidden)
        XCTAssertTrue(drawn.attributionButton.isHidden)
        XCTAssertTrue(drawn.compassView.isHidden)
        XCTAssertEqual(drawn.accessibilityLabel, Texts.mapTitle)
        XCTAssertTrue(map.isAccessibilityElement)
        XCTAssertEqual(map.accessibilityLabel, Texts.mapTitle)
        XCTAssertEqual(drawn.frame, map.bounds)
    }

    /// A map that MapLibre makes without a style takes the address of the default style of
    /// MapLibre, on the network. MapLibre asks for it unless a style comes first, a matter of
    /// moment that no list of requests pins. So the map that the view makes is read as it is
    /// made, before any style of the app: MapLibre names a style that it was given, not an
    /// address. And the view draws its first style in a map made that way, the only one it has.
    func testMakesItsMapWithoutTheDefaultStyleOfMapLibre() throws {
        XCTAssertEqual(
            MapLibreMap.blank(in: .zero).styleURL?.absoluteString, "local://style.json")
        let made = NSMutableArray()
        let map = MapLibreMap { frame in
            let new = MapLibreMap.blank(in: frame)
            made.add(new)
            return new
        }
        map.show(try bundled(.givre, .light))
        XCTAssertEqual(made.count, 1)
        XCTAssertTrue(made.isEqual(to: map.subviews))
        XCTAssertTrue(map.map === map.subviews.first)
    }

    /// A recorder hears every request that MapLibre is about to send while the map draws each
    /// style of the app. It holds what was sent in that time, no more: the test above waits for
    /// nothing.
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
                wait { !events.isEmpty }
                XCTAssertEqual(events, [.loaded], "\(theme) \(scheme)")
            }
        }
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 2))
        XCTAssertEqual(network.asked, [MapCredit.url])
    }
}
