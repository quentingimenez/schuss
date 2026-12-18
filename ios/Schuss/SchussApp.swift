import SwiftUI

/// The iPhone app of Schuss: for now, its shell.
@main
struct SchussApp: App {
    var body: some Scene {
        WindowGroup {
            RootView(version: coreVersion())
        }
    }
}
