import XCTest

/// The app on the simulator: the map of MapLibre on the whole screen, in the style of the palette,
/// with its credit, the texts of the contract and no other, the version of the core, and the
/// accessibility audit of the screen. Each screenshot, status bar included, goes to the CI.
final class ShellUITests: XCTestCase {
    private let root = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()

    override func setUp() {
        continueAfterFailure = false
    }

    /// With each stored scheme, on a device in light then in dark, one pass of test.sh each: the
    /// app takes the stored scheme over the one of the device, the opposite one in one pass of two.
    @MainActor
    func testShowsTheMapInLightAndDark() throws {
        let version = try workspaceVersion()
        let contract = try JSONDecoder().decode(
            [String: String].self,
            from: Data(contentsOf: root.appendingPathComponent("strings/fr.json")))
        // What an element of the screen may say: a text of the contract, or nothing.
        let texts = Set(contract.values).union([Texts.appVersion(version: version), ""])
        let device = try deviceScheme()
        for scheme in ["light", "dark"] {
            let app = XCUIApplication()
            // The argument domain of UserDefaults: the stored scheme, for this launch only.
            app.launchArguments = ["-schuss.scheme", scheme]
            app.launch()
            let map = app.descendants(matching: .any)["map"]
            XCTAssertTrue(map.waitForExistence(timeout: 20), scheme)
            // Loaded: the text of a map that loads is gone, and the one of a failure never came.
            XCTAssertTrue(
                app.staticTexts[Texts.mapLoading].waitForNonExistence(timeout: 20), scheme)
            XCTAssertFalse(app.staticTexts[Texts.mapFailed].exists, scheme)
            XCTAssertEqual(map.label, Texts.mapTitle, scheme)
            XCTAssertEqual(map.frame, app.windows.firstMatch.frame, scheme)
            XCTAssertTrue(app.staticTexts[Texts.appName].exists, scheme)
            XCTAssertEqual(
                app.staticTexts["core-version"].label, Texts.appVersion(version: version), scheme)
            // One credit, a link, and no text of MapLibre: neither its logo nor its own credit.
            let everything = app.descendants(matching: .any)
            let credits = everything.matching(
                NSPredicate(format: "label == %@", Texts.mapAttribution))
            XCTAssertEqual(credits.count, 1, scheme)
            XCTAssertEqual(credits.firstMatch.elementType, .link, scheme)
            XCTAssertTrue(credits.firstMatch.isHittable, scheme)
            let said = Set(everything.allElementsBoundByIndex.map(\.label))
            XCTAssertEqual(said.subtracting(texts), [], scheme)
            let screenshot = try capture(showingTheMapOf: "givre-\(scheme)")
            try keep(screenshot, as: "shell-\(scheme)-on-a-\(device)-device.png")
            try app.performAccessibilityAudit()
            app.terminate()
        }
    }

    /// With nothing stored, the map takes the scheme of the device, in light and in dark: one
    /// pass of test.sh each. That it changes with the device while the app runs is proven inside
    /// the app, by MapLibreTests.testTheMapOfTheRootViewDrawsTheStyleOfTheNewSchemeOfTheSystem.
    @MainActor
    func testTheMapTakesTheSchemeOfTheDevice() throws {
        let device = try deviceScheme()
        let app = XCUIApplication()
        app.launch()
        XCTAssertTrue(app.descendants(matching: .any)["map"].waitForExistence(timeout: 20))
        let screenshot = try capture(showingTheMapOf: "givre-\(device)")
        try keep(screenshot, as: "shell-on-a-\(device)-device.png")
        XCTAssertFalse(app.staticTexts[Texts.mapFailed].exists)
        app.terminate()
    }

    /// The scheme of the device, light or dark, which test.sh sets with simctl and names in
    /// DEVICE_SCHEME: on the simulator of the CI, XCUIDevice.shared.appearance changes nothing.
    private func deviceScheme() throws -> String {
        try XCTUnwrap(ProcessInfo.processInfo.environment["DEVICE_SCHEME"])
    }

    /// Writes `screenshot` as `name` in the directory of UI_SCREENSHOTS, which test.sh gives,
    /// for the screenshots that the CI uploads.
    private func keep(_ screenshot: XCUIScreenshot, as name: String) throws {
        let directory = try XCTUnwrap(ProcessInfo.processInfo.environment["UI_SCREENSHOTS"])
        try screenshot.pngRepresentation.write(
            to: URL(fileURLWithPath: directory).appendingPathComponent(name))
    }

    /// The version of the workspace in Cargo.toml, which coreVersion() gives.
    private func workspaceVersion() throws -> String {
        let manifest = try String(
            contentsOf: root.appendingPathComponent("Cargo.toml"), encoding: .utf8)
        let section = try XCTUnwrap(
            manifest.components(separatedBy: "[workspace.package]\n").dropFirst().first)
        let prefix = "version = \""
        let line = try XCTUnwrap(
            section.split(separator: "\n").first(where: { $0.hasPrefix(prefix) }))
        return String(line.dropFirst(prefix.count).dropLast())
    }

    /// A screenshot of the screen once MapLibre has drawn the map in the style `name` of
    /// style/dist: its pixel has the colour of the background of that style, which differs from
    /// the background of the shell by 6 steps of 255 at least. It fails after 10 seconds.
    @MainActor
    private func capture(showingTheMapOf name: String) throws -> XCUIScreenshot {
        let expected = try mapColour(ofStyle: name)
        let deadline = Date(timeIntervalSinceNow: 10)
        while true {
            let screenshot = XCUIScreen.main.screenshot()
            let seen = try mapPixel(of: screenshot.image)
            let near = zip(seen, expected).allSatisfy { abs($0 - $1) <= 3 }
            if near || Date() > deadline {
                XCTAssertTrue(near, "\(name): the map shows \(seen), not \(expected)")
                return screenshot
            }
            Thread.sleep(forTimeInterval: 0.2)
        }
    }

    /// The red, green and blue, from 0 to 255, of the background of the style `name` of
    /// style/dist: the colour of a map without a ski area.
    private func mapColour(ofStyle name: String) throws -> [Int] {
        let data = try Data(contentsOf: root.appendingPathComponent("style/dist/\(name).json"))
        let style = try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
        let layers = try XCTUnwrap(style["layers"] as? [[String: Any]])
        let background = try XCTUnwrap(layers.first { $0["id"] as? String == "background" })
        let paint = try XCTUnwrap(background["paint"] as? [String: Any])
        let hex = try XCTUnwrap(paint["background-color"] as? String)
        XCTAssertEqual(hex.count, 7, hex)
        let colour = try XCTUnwrap(Int(hex.dropFirst(), radix: 16), hex)
        return [16, 8, 0].map { (colour >> $0) & 0xFF }
    }

    /// The red, green and blue, from 0 to 255, of a pixel of the map in `image`: near its bottom
    /// left corner, away from the texts and the home indicator.
    private func mapPixel(of image: UIImage) throws -> [Int] {
        let cgImage = try XCTUnwrap(image.cgImage)
        let x = cgImage.width / 20
        let y = cgImage.height * 17 / 20
        var pixel = [UInt8](repeating: 0, count: 4)
        let drawn = pixel.withUnsafeMutableBytes { buffer in
            let context = CGContext(
                data: buffer.baseAddress, width: 1, height: 1, bitsPerComponent: 8,
                bytesPerRow: 4, space: CGColorSpaceCreateDeviceRGB(),
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
            // The pixel at (x, y) from the top left goes to the only pixel of the context.
            context?.draw(
                cgImage,
                in: CGRect(
                    x: -x, y: y + 1 - cgImage.height, width: cgImage.width,
                    height: cgImage.height))
            return context != nil
        }
        XCTAssertTrue(drawn)
        return pixel.prefix(3).map { Int($0) }
    }
}
