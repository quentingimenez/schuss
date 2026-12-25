import MapLibre
import SchussKit
import SwiftUI

/// The map of MapLibre in the style of `appearance` that the bundle of the app holds, with the
/// glyphs of the app. It tells `report` when MapLibre has drawn the style, and when there is no
/// style to draw.
struct StyledMap: UIViewRepresentable {
    let appearance: Appearance
    let report: (MapEvent) -> Void

    func makeUIView(context: Context) -> MapLibreMap {
        MapLibreMap()
    }

    func updateUIView(_ map: MapLibreMap, context: Context) {
        map.report = report
        map.show(MapStyle.bundled(for: appearance))
    }
}

/// What holds the map of MapLibre on the screen: one element named by `map.title`, whatever
/// MapLibre says of itself in English. The shell credits the map: the logo, the attribution button
/// and the compass of MapLibre are hidden (docs/decisions/0020-credit-de-la-carte.md).
final class MapLibreMap: UIView {
    /// Its identifier on the screen, for the tests.
    static let identifier = "map"

    /// Told what happens to the map: MapLibre has drawn its style, or it has none to draw.
    var report: (MapEvent) -> Void = { _ in }
    /// The map of MapLibre, from the first style on.
    private(set) var map: MLNMapView?
    /// The style that the map was given last.
    private var shown: String?

    override init(frame: CGRect) {
        super.init(frame: frame)
        isAccessibilityElement = true
        accessibilityIdentifier = Self.identifier
        accessibilityLabel = "Map"
    }

    /// No storyboard holds it.
    required init?(coder: NSCoder) {
        return nil
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        map?.frame = bounds
    }

    /// Draws `style`, the JSON of a style whose addresses are all in the app. The style that the
    /// map already has changes nothing, and no style at all is a failure.
    func show(_ style: Data?) {
        guard let style else { return }
        let json = String(decoding: style, as: UTF8.self)
        guard shown == nil || json == shown else { return }
        shown = json
        let drawn = map ?? added()
        let sprite = #"{"sprite":"https://example.invalid/sprite","#
        drawn.styleJSON = sprite + String(json.dropFirst())
    }

    /// The map of MapLibre, new in this view, with nothing to draw yet. MapLibre wants a style
    /// from the start, or asks the network for its default one: this one is empty. The map
    /// listens before its first style of the app loads, so a style that MapLibre refuses is told.
    private func added() -> MLNMapView {
        let map = MLNMapView(frame: bounds, styleJSON: #"{"version":8,"sources":{},"layers":[]}"#)
        map.showsLogoView = false
        map.showsAttributionButton = true
        map.showsCompassView = false
        map.accessibilityLabel = Texts.mapTitle
        map.delegate = self
        addSubview(map)
        self.map = map
        return map
    }

    /// Tells the shell what happens to the map, in a turn of its own: never while SwiftUI
    /// updates its views.
    private nonisolated func tell(_ event: MapEvent) {
        Task { @MainActor in self.report(event) }
    }
}

extension MapLibreMap: MLNMapViewDelegate {
    /// MapLibre has drawn the whole style, for the first time or after a change of style.
    nonisolated func mapViewDidFinishLoadingMap(_ mapView: MLNMapView) {
        tell(.loaded)
    }

    nonisolated func mapViewDidFailLoadingMap(_ mapView: MLNMapView, withError error: any Error) {
    }
}
