/// A theme of the identity (docs/decisions/0001-identite-deux-themes.md).
public enum Theme: String, CaseIterable, Sendable {
    case givre
    case poudreuse
}

/// The scheme of a theme: light or dark.
public enum Scheme: String, CaseIterable, Sendable {
    case light
    case dark

    /// The scheme that the app stored, when it names one exactly.
    public init?(stored: String?) {
        guard let stored, let scheme = Scheme(rawValue: stored) else { return nil }
        self = scheme
    }
}

/// The appearance of the app: one of the four palettes of design/dist, a theme in a scheme.
public struct Appearance: Equatable, Sendable {
    /// The key under which the app stores the chosen theme, in UserDefaults.
    public static let themeKey = "schuss.theme"
    /// The key under which the app stores the chosen scheme, in UserDefaults.
    public static let schemeKey = "schuss.scheme"

    public let theme: Theme
    public let scheme: Scheme

    public init(theme: Theme, scheme: Scheme) {
        self.theme = theme
        self.scheme = scheme
    }

    /// The appearance for the stored choices of the user and the scheme of the system: Givre by
    /// default, in the scheme of the system unless one is stored. A stored value counts only
    /// when it is exactly the name of a theme or a scheme; any other is ignored.
    public init(storedTheme: String?, storedScheme: String?, systemDark: Bool) {
        let theme = storedTheme.flatMap(Theme.init(rawValue:)) ?? .givre
        let scheme = Scheme(stored: storedScheme) ?? (systemDark ? .dark : .light)
        self.init(theme: theme, scheme: scheme)
    }

    /// The scheme that the app asks of the system, for its screens and its status bar: the
    /// stored scheme, when one is stored; none otherwise, and the system keeps its own.
    public static func forcedScheme(stored: String?) -> Scheme? {
        Scheme(stored: stored)
    }
}
