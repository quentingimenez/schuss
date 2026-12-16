import XCTest

/// The app on the simulator, launched with each stored scheme while the system is in the other:
/// the texts of the contract, the version of the core, the scheme of the background and of the
/// status bar, and the accessibility audit of the screen.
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
            // The time in the status bar: light glyphs on the dark palette, dark on the light
            // one. In the scheme of the system, they would vanish into the background.
            let statusBar = try statusBarBrightness(of: screenshot.image)
            let measured = "\(scheme): background \(brightness), status bar \(statusBar)"
            if scheme == "dark" {
                XCTAssertLessThan(brightness, 0.2, measured)
                XCTAssertGreaterThan(statusBar.upperBound, 0.8, measured)
            } else {
                XCTAssertGreaterThan(brightness, 0.8, measured)
                XCTAssertLessThan(statusBar.lowerBound, 0.2, measured)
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

    /// The brightness, from 0 to 1, of the darkest and of the brightest pixel of the status bar
    /// of `image`: the top of its left side, where the time is, inside the rounded corner of the
    /// screen and away from the island.
    private func statusBarBrightness(of image: UIImage) throws -> ClosedRange<Double> {
        let cgImage = try XCTUnwrap(image.cgImage)
        let band = try XCTUnwrap(
            cgImage.cropping(
                to: CGRect(
                    x: cgImage.width * 8 / 100, y: cgImage.height / 100,
                    width: cgImage.width * 22 / 100, height: cgImage.height * 5 / 100)))
        var pixels = [UInt8](repeating: 0, count: band.width * band.height * 4)
        let drawn = pixels.withUnsafeMutableBytes { buffer in
            let context = CGContext(
                data: buffer.baseAddress, width: band.width, height: band.height,
                bitsPerComponent: 8, bytesPerRow: band.width * 4,
                space: CGColorSpaceCreateDeviceRGB(),
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
            context?.draw(band, in: CGRect(x: 0, y: 0, width: band.width, height: band.height))
            return context != nil
        }
        XCTAssertTrue(drawn)
        let brightness = stride(from: 0, to: pixels.count, by: 4).map { index in
            Double(Int(pixels[index]) + Int(pixels[index + 1]) + Int(pixels[index + 2])) / (3 * 255)
        }
        let darkest = try XCTUnwrap(brightness.min())
        let brightest = try XCTUnwrap(brightness.max())
        return darkest...brightest
    }
}
