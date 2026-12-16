import XCTest

/// The app on the simulator, launched with each stored scheme while the system is in the other:
/// the texts of the contract, the version of the core, the scheme of the background, and the
/// accessibility audit of the screen. Each screenshot, status bar included, goes to the CI.
final class ShellUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    @MainActor
    func testShowsTheShellInLightAndDark() throws {
        let version = try workspaceVersion()
        for scheme in ["light", "dark"] {
            let app = XCUIApplication()
            // The system in the scheme opposite to the stored one, which the app must win over.
            XCUIDevice.shared.appearance = scheme == "dark" ? .light : .dark
            // The argument domain of UserDefaults: the stored scheme, for this launch only.
            app.launchArguments = ["-schuss.scheme", scheme]
            app.launch()
            XCTAssertTrue(app.staticTexts[Texts.appName].waitForExistence(timeout: 20), scheme)
            XCTAssertTrue(app.staticTexts[Texts.mapLoading].exists, scheme)
            XCTAssertEqual(
                app.staticTexts["core-version"].label, Texts.appVersion(version: version), scheme)
            let screenshot = XCUIScreen.main.screenshot()
            try keep(screenshot, as: "shell-\(scheme).png")
            let brightness = try backgroundBrightness(of: screenshot.image)
            if scheme == "dark" {
                XCTAssertLessThan(brightness, 0.2, scheme)
            } else {
                XCTAssertGreaterThan(brightness, 0.8, scheme)
            }
            try app.performAccessibilityAudit()
            app.terminate()
        }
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
        let root = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let manifest = try String(
            contentsOf: root.appendingPathComponent("Cargo.toml"), encoding: .utf8)
        let section = try XCTUnwrap(
            manifest.components(separatedBy: "[workspace.package]\n").dropFirst().first)
        let prefix = "version = \""
        let line = try XCTUnwrap(
            section.split(separator: "\n").first(where: { $0.hasPrefix(prefix) }))
        return String(line.dropFirst(prefix.count).dropLast())
    }

    /// The brightness, from 0 to 1, of the background of `image`: a pixel near its bottom left
    /// corner, away from the texts and the home indicator.
    private func backgroundBrightness(of image: UIImage) throws -> Double {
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
        return Double(Int(pixel[0]) + Int(pixel[1]) + Int(pixel[2])) / (3 * 255)
    }
}
