import SwiftUI

/// The shell of the app: its name, the text of the map that loads, and the version of the core,
/// in the palette it is given. It shows what it is given and decides nothing.
struct ShellView: View {
    let palette: SchussPalette
    let version: String

    var body: some View {
        palette.bg
    }
}
