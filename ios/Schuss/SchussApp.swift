import SchussKit
import SwiftUI

/// The iPhone app of Schuss: for now, its shell, with the map of MapLibre.
@main
struct SchussApp: App {
    var body: some Scene {
        WindowGroup {
            RootView(version: coreVersion()) { appearance, report in
                StyledMap(appearance: appearance, report: report)
            }
        }
    }
}
