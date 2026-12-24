import Foundation
import SchussKit
import Testing

@Suite("The state of the map")
struct MapStateTests {
    @Test("starts by loading")
    func start() {
        #expect(MapState() == .loading)
    }

    /// A failure is final: the shell has put a text in the place of the map, and a map that
    /// reports late does not bring back a screen without it.
    @Test("is ready once the map has loaded, and failed for good once it has failed")
    func after() {
        let steps: [(MapState, MapEvent, MapState)] = [
            (.loading, .loaded, .ready), (.loading, .failed, .failed),
            (.ready, .loaded, .ready), (.ready, .failed, .failed),
            (.failed, .loaded, .failed), (.failed, .failed, .failed),
        ]
        for (state, event, next) in steps {
            #expect(state.after(event) == next, "\(state) after \(event)")
        }
    }

    @Test("says that the map loads or has failed, and nothing once it is ready")
    func text() {
        #expect(MapState.loading.text == .loading)
        #expect(MapState.ready.text == nil)
        #expect(MapState.failed.text == .failed)
    }

    @Test("names its texts by their keys in strings/fr.json")
    func keys() throws {
        let data = try Data(contentsOf: repository.appendingPathComponent("strings/fr.json"))
        let texts = try JSONDecoder().decode([String: String].self, from: data)
        #expect(MapText.loading.key == "map.loading")
        #expect(MapText.failed.key == "map.failed")
        for text in MapText.allCases {
            #expect(texts[text.key] != nil, "\(text)")
        }
    }

    @Test("shows the map and its credit unless the map has failed")
    func showsMap() {
        #expect(MapState.loading.showsMap)
        #expect(MapState.ready.showsMap)
        #expect(!MapState.failed.showsMap)
    }
}
