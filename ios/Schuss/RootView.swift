import SchussKit
import SwiftUI

/// The shell, in the palette of the stored choices and of the scheme of the system, with its map:
/// it gives the map the appearance to draw, hears what the map reports, and shows the shell in the
/// state that SchussKit gives from it.
struct RootView<Map: View>: View {
    /// The version of the core, which the shell shows.
    let version: String
    /// The map in an appearance, which tells what happens to it.
    private let map: (Appearance, @escaping (MapEvent) -> Void) -> Map

    @AppStorage(Appearance.themeKey) private var storedTheme: String?
    @AppStorage(Appearance.schemeKey) private var storedScheme: String?
    @Environment(\.colorScheme) private var systemScheme
    @State private var state = MapState()

    init(
        version: String,
        @ViewBuilder map: @escaping (Appearance, @escaping (MapEvent) -> Void) -> Map
    ) {
        self.version = version
        self.map = map
    }

    var body: some View {
        let appearance = Appearance(
            storedTheme: storedTheme, storedScheme: storedScheme,
            systemDark: systemScheme == .dark)
        ShellView(palette: .of(appearance), version: version, state: state) {
            map(appearance, { _ in state = state.after(.loaded) })
        }
        .preferredColorScheme(
            Appearance.forcedScheme(stored: storedScheme).map(ColorScheme.init))
    }
}
