import SchussKit
import SwiftUI

extension SchussPalette {
    /// The palette of design/dist for `appearance`.
    static func of(_ appearance: Appearance) -> SchussPalette {
        SchussTokens.givreLight
    }
}

extension ColorScheme {
    /// The scheme of SwiftUI for `scheme`.
    init(_ scheme: Scheme) {
        self = .light
    }
}
