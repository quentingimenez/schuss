import SchussKit
import SwiftUI

/// The shell, in the palette of the stored choices and of the scheme of the system.
struct RootView: View {
    /// The version of the core, which the shell shows.
    let version: String

    @AppStorage(Appearance.themeKey) private var storedTheme: String?
    @AppStorage(Appearance.schemeKey) private var storedScheme: String?
    @Environment(\.colorScheme) private var systemScheme

    var body: some View {
        let appearance = Appearance(
            storedTheme: storedTheme, storedScheme: storedScheme,
            systemDark: systemScheme == .dark)
        ShellView(palette: .of(appearance), version: version)
            .preferredColorScheme(
                Appearance.forcedScheme(stored: storedScheme).map(ColorScheme.init))
    }
}
