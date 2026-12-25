/// What the screen shows of the barometer (docs/specs/enregistrement.md, "Le baromètre").
public enum BarometerState: Equatable, Sendable {
    /// The device has no barometer: `barometer.unavailable`.
    case unavailable
    /// The access to the motion data is denied or restricted: `permission.motion.denied`.
    case denied
    /// A barometer, and no valid measure yet: `barometer.pressure` and `barometer.waiting`.
    case waiting
    /// `barometer.pressure` and the last valid measure, in whole hectopascals, rounded to the
    /// nearest, the half up.
    case measured(hectopascals: Int)
}

/// The barometer of the device: what the system says of it, and its last valid measure.
public struct Barometer: Equatable, Sendable {
    /// Whether the device has a barometer (`CMAltimeter.isRelativeAltitudeAvailable()`).
    public var available: Bool
    /// Whether the access to the motion data is denied or restricted
    /// (`CMAltimeter.authorizationStatus()`).
    public var denied: Bool
    /// The last valid measure, in hectopascals: finite, from 300 to 1 100 hPa.
    public private(set) var pressure: Double?

    public init(available: Bool, denied: Bool) {
        self.available = available
        self.denied = denied
    }

    /// Takes a measure in hectopascals. A measure that is not valid is ignored. A valid one is
    /// the last valid measure whatever the access when it comes.
    public mutating func measure(hectopascals: Double) {
        // A measure that is not a number fails both comparisons.
        if hectopascals >= 300 && hectopascals <= 1100 { pressure = hectopascals }
    }

    /// Takes a measure of `CMAltimeter`, in kilopascals: ten times as many hectopascals.
    public mutating func measure(kilopascals: Double) {
        measure(hectopascals: kilopascals * 10)
    }

    /// The state, by the order of the spec: absent, then denied, then measured when a valid
    /// measure came, otherwise waiting. It depends on nothing else: an access denied then given
    /// back finds the last valid measure again.
    public var state: BarometerState {
        guard available else { return .unavailable }
        guard !denied else { return .denied }
        guard let pressure else { return .waiting }
        return .measured(hectopascals: Int((pressure + 0.5).rounded(.down)))
    }
}
