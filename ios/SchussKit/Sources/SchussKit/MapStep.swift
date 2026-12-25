import Foundation

/// What the view of the map does with the style it is given, after the one it was given last.
/// The view decides nothing: it asks for the step, and takes it.
public enum MapStep: Equatable, Sendable {
    /// There is no style to draw: the map has failed.
    case fails
    /// The map was given this style last: it keeps it, and MapLibre does not load it again.
    case keeps
    /// A style that the map does not have: MapLibre draws this JSON.
    case draws(String)

    /// The step for `style`, the JSON of a style of the app or nothing when the app holds none,
    /// after `shown`, the JSON that the map was given last, if it was given one.
    public init(for style: Data?, after shown: String?) {
        guard let style else {
            self = .fails
            return
        }
        let json = String(decoding: style, as: UTF8.self)
        self = json == shown ? .keeps : .draws(json)
    }
}
