import SchussKit
import XCTest

@testable import Schuss

/// What the app takes from the contracts for its map: the four styles of style/dist, which its
/// bundle holds and gives to MapLibre with the URL of its own glyphs, and its texts of
/// strings/fr.json.
final class MapContractTests: XCTestCase {
    private let root = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()

    private func object(_ data: Data) throws -> [String: Any] {
        try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
    }

    /// The rest of a style, the sources and the layers among it, is the contract as it is, and
    /// SchussKit tests that it names nothing on the network. The glyphs are those of the app: an
    /// address with the two variables that MapLibre fills, in the only scheme that the app uses,
    /// the one of the files of its bundle. Any other scheme is refused: MapLibre has its own
    /// that lead to the network.
    func testEachBundledStyleIsTheOneOfStyleDistWithTheGlyphsOfTheApp() throws {
        for theme in Theme.allCases {
            for scheme in Scheme.allCases {
                let appearance = Appearance(theme: theme, scheme: scheme)
                let name = MapStyle.fileName(for: appearance)
                var bundled = try object(XCTUnwrap(MapStyle.bundled(for: appearance), name))
                var contract = try object(
                    Data(contentsOf: root.appendingPathComponent("style/dist/\(name)")))
                let glyphs = try XCTUnwrap(bundled["glyphs"] as? String, name)
                XCTAssertNotNil(
                    glyphs.range(
                        of: #"^asset://.*\{fontstack\}.*\{range\}"#,
                        options: .regularExpression), "\(name): \(glyphs)")
                bundled["glyphs"] = nil
                contract["glyphs"] = nil
                XCTAssertEqual(bundled as NSDictionary, contract as NSDictionary, name)
            }
        }
    }

    func testEachTextOfTheMapIsTheOneOfTheContract() throws {
        let data = try Data(contentsOf: root.appendingPathComponent("strings/fr.json"))
        let contract = try JSONDecoder().decode([String: String].self, from: data)
        for text in MapText.allCases {
            XCTAssertEqual(text.text, try XCTUnwrap(contract[text.key]), text.key)
        }
    }
}
