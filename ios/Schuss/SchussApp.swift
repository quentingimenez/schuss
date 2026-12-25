import SchussKit
import SwiftUI

/// The iPhone app of Schuss: for now, its shell.
@main
struct SchussApp: App {
    var body: some Scene {
        WindowGroup {
            RootView(version: coreVersion()) { appearance, _ in
                // Until MapLibre draws the map: the colour of a map without a ski area.
                SchussPalette.of(appearance).mapBase
            }
        }
    }
}
