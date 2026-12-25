import SchussKit
import SwiftUI

/// The shell of the app, in the palette it is given: the map on the whole screen, and over it the
/// name of the app, the text of the state of the map and the version of the core. SchussKit says
/// what a state shows: the map with its credit while it loads and once it is ready, and no map
/// once it has failed, when the text says so in its place. It shows what it is given and decides
/// nothing.
struct ShellView<Map: View>: View {
    let palette: SchussPalette
    let version: String
    let state: MapState
    private let map: Map

    init(palette: SchussPalette, version: String, state: MapState, @ViewBuilder map: () -> Map) {
        self.palette = palette
        self.version = version
        self.state = state
        self.map = map()
    }

    var body: some View {
        ZStack {
            palette.bg.ignoresSafeArea()
            if state.showsMap {
                map.ignoresSafeArea()
            }
            VStack(spacing: SchussTokens.spaceL) {
                Text(Texts.appName)
                    .font(.largeTitle.bold())
                    .foregroundStyle(palette.text)
                    .accessibilityAddTraits(.isHeader)
                Capsule()
                    .fill(palette.accent)
                    .frame(width: SchussTokens.spaceXxxxl, height: SchussTokens.spaceXs)
                    .accessibilityHidden(true)
                if let text = state.text {
                    Text(text.text)
                        .font(.body)
                        .foregroundStyle(palette.text2)
                }
                Text(Texts.appVersion(version: version))
                    .font(.footnote.monospacedDigit())
                    .foregroundStyle(palette.text2)
                    .accessibilityIdentifier("core-version")
            }
            .multilineTextAlignment(.center)
            .padding(.horizontal, SchussTokens.spaceXxl)
            .padding(.vertical, SchussTokens.spaceL)
            .background(palette.card, in: RoundedRectangle(cornerRadius: SchussTokens.radiusS))
            .padding(SchussTokens.spaceXxl)
        }
        .overlay(alignment: .bottomTrailing) {
            if state.showsMap {
                VStack {
                    MapCreditLink(palette: palette)
                    MapCreditLink(palette: palette)
                }
            }
        }
    }
}

/// The credit of the map: one line, the only one, which opens the page that SchussKit names. A
/// credit wider than the screen takes more lines and is never cut. Its text is small, on a ground
/// as high as a touch target: the whole ground answers a tap, in one colour behind the text.
struct MapCreditLink: View {
    let palette: SchussPalette

    var body: some View {
        Link(destination: MapCredit.url) {
            Text(Texts.mapAttribution)
                .font(.caption)
                .foregroundStyle(palette.text)
                .multilineTextAlignment(.trailing)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.horizontal, SchussTokens.spaceM)
                .padding(.vertical, SchussTokens.spaceXs)
                .frame(minHeight: SchussTokens.touchTarget)
                .background(
                    palette.card, in: RoundedRectangle(cornerRadius: SchussTokens.radiusXs))
        }
        .padding(SchussTokens.spaceS)
    }
}
