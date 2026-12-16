import SchussKit
import SwiftUI

extension SchussPalette {
    /// The palette of design/dist for `appearance`.
    static func of(_ appearance: Appearance) -> SchussPalette {
        switch (appearance.theme, appearance.scheme) {
        case (.givre, .light): SchussTokens.givreLight
        case (.givre, .dark): SchussTokens.givreDark
        case (.poudreuse, .light): SchussTokens.poudreuseLight
        case (.poudreuse, .dark): SchussTokens.poudreuseDark
        }
    }
}

extension ColorScheme {
    /// The scheme of SwiftUI for `scheme`.
    init(_ scheme: Scheme) {
        switch scheme {
        case .light: self = .light
        case .dark: self = .dark
        }
    }
}
