import MapLibre
import SchussKit
import SwiftUI

/// The map of MapLibre in the style of `appearance` that the bundle of the app holds, with the
/// glyphs of the app. It tells `report` when MapLibre has drawn the style, and when the map has
/// failed.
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
    /// What happened to the map and is not told yet, in order.
    private var untold: [MapEvent] = []
    /// Makes the map of MapLibre for a frame: `blank` in the app.
    private let make: @MainActor (CGRect) -> MLNMapView

    /// A test gives `make` to see that the view draws in the map it makes, and in no other.
    init(make: (@MainActor (CGRect) -> MLNMapView)? = nil) {
        self.make = make ?? { MapLibreMap.blank(in: $0) }
        super.init(frame: .zero)
        isAccessibilityElement = true
        accessibilityIdentifier = Self.identifier
        accessibilityLabel = Texts.mapTitle
    }

    /// No storyboard holds it.
    required init?(coder: NSCoder) {
        return nil
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        map?.frame = bounds
    }

    /// Takes the step that SchussKit names for `style`, the JSON of a style whose addresses are
    /// all in the app, or nothing: the map fails, keeps the style it has, or draws this one.
    func show(_ style: Data?) {
        switch MapStep(for: style, after: shown) {
        case .fails:
            tell(.failed)
        case .keeps:
            break
        case .draws(let json):
            shown = json
            let drawn = map ?? added()
            drawn.styleJSON = json
        }
    }

    /// A map of MapLibre with nothing to draw yet. MapLibre wants a style from the start, or asks
    /// the network for its default one: this one is empty.
    static func blank(in frame: CGRect) -> MLNMapView {
        MLNMapView(frame: frame)
    }

    /// The map of MapLibre, new in this view. It listens before its first style of the app
    /// loads, so a style that MapLibre refuses is told.
    private func added() -> MLNMapView {
        let map = MLNMapView(
            frame: bounds, styleJSON: #"{"version":8,"sources":{},"layers":[]}"#)
        map.showsLogoView = false
        map.showsAttributionButton = false
        map.showsCompassView = false
        map.accessibilityLabel = Texts.mapTitle
        map.delegate = self
        addSubview(map)
        self.map = map
        return map
    }

    /// Tells the shell what happens to the map, each event in a turn of its own, never while
    /// SwiftUI updates its views, and in the order it happened, whatever the order of the turns.
    private func tell(_ event: MapEvent) {
        untold.append(event)
        Task { @MainActor in self.report(self.untold.removeFirst()) }
    }
}

/// MapLibre calls its delegate on the main thread.
extension MapLibreMap: MLNMapViewDelegate {
    /// MapLibre has drawn the whole style, for the first time or after a change of style.
    nonisolated func mapViewDidFinishLoadingMap(_ mapView: MLNMapView) {
        MainActor.assumeIsolated { self.tell(.loaded) }
    }

    nonisolated func mapViewDidFailLoadingMap(_ mapView: MLNMapView, withError error: any Error) {
        MainActor.assumeIsolated { self.tell(.failed) }
    }
}
