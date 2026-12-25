import Foundation
import SchussKit
import Testing

@Suite("The step of the map for a style")
struct MapStepTests {
    private let light = Data(#"{"name":"light"}"#.utf8)
    private let dark = Data(#"{"name":"dark"}"#.utf8)

    @Test("fails without a style, whatever the map was given before")
    func fails() {
        #expect(MapStep(for: nil, after: nil) == .fails)
        #expect(MapStep(for: nil, after: #"{"name":"light"}"#) == .fails)
    }

    @Test("draws the JSON of a first style, and of a style that differs from the last one")
    func draws() {
        #expect(MapStep(for: light, after: nil) == .draws(#"{"name":"light"}"#))
        #expect(MapStep(for: dark, after: #"{"name":"light"}"#) == .draws(#"{"name":"dark"}"#))
        #expect(MapStep(for: Data(), after: nil) == .draws(""))
    }

    @Test("keeps the style that the map was given last, and only that one")
    func keeps() {
        #expect(MapStep(for: light, after: #"{"name":"light"}"#) == .keeps)
        #expect(MapStep(for: light, after: #"{"name":"light"} "#) == .draws(#"{"name":"light"}"#))
        #expect(MapStep(for: Data(), after: "") == .keeps)
    }
}
