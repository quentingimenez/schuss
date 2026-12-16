import SwiftUI

/// The shell of the app: its name, the text of the map that loads, and the version of the core,
/// in the palette it is given. It shows what it is given and decides nothing.
struct ShellView: View {
    let palette: SchussPalette
    let version: String

    var body: some View {
        VStack(spacing: 16) {
            Text(Texts.appName)
                .font(.largeTitle.bold())
                .foregroundStyle(palette.text)
                .accessibilityAddTraits(.isHeader)
            Capsule()
                .fill(palette.accent)
                .frame(width: 48, height: 4)
                .accessibilityHidden(true)
            Text(Texts.mapLoading)
                .font(.body)
                .foregroundStyle(palette.text2)
            Text(Texts.appVersion(version: version))
                .font(.footnote.monospacedDigit())
                .foregroundStyle(palette.text2)
                .accessibilityIdentifier("core-version")
        }
        .multilineTextAlignment(.center)
        .padding(24)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(palette.bg)
    }
}
