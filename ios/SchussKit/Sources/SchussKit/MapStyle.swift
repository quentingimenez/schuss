import Foundation

/// The style of the map: one of the four files of style/dist, which the app gives to MapLibre
/// with the URL of its own glyphs (docs/decisions/0016-style-de-carte.md).
public enum MapStyle {
    /// The name of the file of style/dist for `appearance`.
    public static func fileName(for appearance: Appearance) -> String {
        // A skeleton, for the tests to fail on what they expect: no file yet.
        ""
    }

    /// The JSON of `style` with `glyphs` as the URL of its glyphs, and the rest as it is. Nil
    /// when `style` is not the JSON of a style, an object.
    public static func json(of style: Data, glyphs: String) -> Data? {
        // A skeleton: no style yet.
        Data()
    }
}

/// The credit of the map, one line that the app draws itself.
public enum MapCredit {
    /// The page that the credit opens. A skeleton: no page yet.
    public static let url = URL(fileURLWithPath: "/")
}
