import Foundation

/// What the system lets the app know of the position (docs/specs/enregistrement.md, "L'écran").
public enum LocationAccess: CaseIterable, Sendable {
    /// The system has not asked the user yet.
    case undetermined
    /// Denied or restricted: `permission.location.denied`.
    case denied
    /// The approximate position alone, a refusal for the recording:
    /// `permission.location.approximate`.
    case approximate
    /// The exact position: the only access that a recording starts with.
    case exact
}

/// What the app does with `CLLocationManager` after it told the session of an event.
public enum LocationCommand: Equatable, Sendable {
    /// Asks the system for the position while the app is in use.
    case ask
    /// Starts the positions.
    case start
    /// Stops them.
    case stop
}

/// What the screen reads of a session: a copy, never the session nor its recorder.
public struct RecordingState: Equatable, Sendable {
    /// The access to the position, as the system said it last.
    public var access: LocationAccess
    /// Whether a recording is in progress.
    public var recording: Bool
    /// Whether a write failed, from the recording that it stopped until the next start.
    public var failed: Bool
    /// The summary of the recording in progress, or of the last one: the one that just ended, or
    /// after a new launch the one of the files. Nil without any: the screen shows no summary.
    public var summary: TrackSummary?

    public init(access: LocationAccess, recording: Bool, failed: Bool, summary: TrackSummary?) {
        self.access = access
        self.recording = recording
        self.failed = failed
        self.summary = summary
    }
}

/// The recordings of a launch of the app (docs/specs/enregistrement.md, "L'enregistrement" and
/// "L'écran"): it starts and stops the recorder of the positions, from the presses on the button,
/// the access to the position and the positions of the system. It is not `Sendable`: one actor
/// of the app holds it and makes every call.
public final class RecordingSession {
    /// What the screen shows, up to date after each call.
    public private(set) var state: RecordingState

    /// The session of an app that was just launched: no recording is in progress, and the last
    /// one is the one of the files of `directory`, which the app has made. `clock` gives the
    /// clock of the device, in seconds since 1970. It writes nothing.
    public init(directory: URL, access: LocationAccess, clock: @escaping () -> Double) {
        // Skeleton: the tests of RecordingSessionTests are red until this file is written.
        state = RecordingState(access: access, recording: false, failed: false, summary: nil)
    }

    /// The press on the button. It stops the recording in progress. Otherwise it starts one with
    /// the exact position, at the clock of the device cut to the millisecond below; it asks the
    /// system when the system has not asked yet, and the recording starts as soon as the exact
    /// position is given; a refusal starts nothing. Nothing starts either with a clock out of
    /// the bounds of the time, or without a name left for the files.
    public func press() -> LocationCommand? { nil }

    /// The access to the position, as the system says it. The recording in progress stops when
    /// it is not the exact position any more. The recording that a press asked the system for
    /// starts with the exact position, and any other answer ends the request. Nothing else
    /// starts a recording.
    public func change(access: LocationAccess) -> LocationCommand? { nil }

    /// The positions of a batch of the system, each as the conversion gave it, in the order of
    /// the batch. The recording in progress takes them, and stops at a write that fails.
    /// Without a recording in progress, nothing changes.
    public func take(_ positions: [Result<TrackPoint, TrackRejection>]) -> LocationCommand? { nil }
}
