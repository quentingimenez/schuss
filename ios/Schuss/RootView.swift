import SchussKit
import SwiftUI

/// The shell, in the palette of the stored choices and of the scheme of the system.
struct RootView: View {
    /// The version of the core, which the shell shows.
    let version: String

    var body: some View {
        ShellView(palette: SchussTokens.givreLight, version: version)
    }
}
