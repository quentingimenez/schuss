/// What MapLibre reports of the map.
public enum MapEvent: CaseIterable, Sendable {
    case loaded
    case failed
}

/// A text of the map, which the shell shows over the map or in its place.
public enum MapText: CaseIterable, Sendable {
    case loading
    case failed

    /// Its key in strings/fr.json. A skeleton: no key yet.
    public var key: String { "" }
}

/// The state of the map of the shell. Every value below is a skeleton, for the tests to fail on
/// what they expect.
public enum MapState: CaseIterable, Sendable {
    case loading
    case ready
    case failed

    /// The state of a map that the shell has just opened.
    public init() { self = .failed }

    /// The state once MapLibre has reported `event`.
    public func after(_ event: MapEvent) -> MapState { .loading }

    /// The text that the shell shows in this state, if any.
    public var text: MapText? { nil }

    /// Whether the shell shows the map and its credit.
    public var showsMap: Bool { false }
}
