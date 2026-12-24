/// What MapLibre reports of the map.
public enum MapEvent: CaseIterable, Sendable {
    case loaded
    case failed
}

/// A text of the map, which the shell shows over the map or in its place.
public enum MapText: CaseIterable, Sendable {
    case loading
    case failed

    /// Its key in strings/fr.json.
    public var key: String {
        switch self {
        case .loading: "map.loading"
        case .failed: "map.failed"
        }
    }
}

/// The state of the map of the shell.
public enum MapState: CaseIterable, Sendable {
    case loading
    case ready
    case failed

    /// The state of a map that the shell has just opened: it loads.
    public init() { self = .loading }

    /// The state once MapLibre has reported `event`. A failure is final: the shell has put a
    /// text in the place of the map, and a map that reports late does not bring it back.
    public func after(_ event: MapEvent) -> MapState {
        self == .failed || event == .failed ? .failed : .ready
    }

    /// The text that the shell shows in this state, if any: none once the map is ready.
    public var text: MapText? {
        switch self {
        case .loading: .loading
        case .ready: nil
        case .failed: .failed
        }
    }

    /// Whether the shell shows the map and its credit: while the map loads too, and not once it
    /// has failed.
    public var showsMap: Bool { self != .failed }
}
