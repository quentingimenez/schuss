import Foundation
import SchussKit

extension MapText {
    /// Its text of strings/fr.json.
    var text: String {
        switch self {
        case .loading: Texts.mapLoading
        case .failed: Texts.mapLoading
        }
    }
}

extension MapStyle {
    /// The folder of the bundle of the app that is style/dist, as it is (ios/project.yml).
    static let folder = "dist"

    /// The glyphs of the app: those of that folder, where the styles name theirs, by the scheme
    /// that MapLibre gives the files of the bundle. No address of the network.
    static let glyphs = "https://example.invalid/glyphs/{fontstack}/{range}.pbf"

    /// The style of `appearance` that the bundle of the app holds, with the glyphs of the app.
    /// Nil when the bundle does not hold it, or holds no style under its name.
    static func bundled(for appearance: Appearance) -> Data? {
        Bundle.main
            .url(forResource: fileName(for: appearance), withExtension: nil, subdirectory: folder)
            .flatMap { try? Data(contentsOf: $0) }
            .flatMap { json(of: $0, glyphs: glyphs) }
    }
}
