import Foundation

/// The style of the map: one of the four files of style/dist, which the app gives to MapLibre
/// with the URL of its own glyphs (docs/decisions/0016-style-de-carte.md).
public enum MapStyle {
    /// The name of the file of style/dist for `appearance`: the contract names each file by its
    /// theme and its scheme.
    public static func fileName(for appearance: Appearance) -> String {
        "\(appearance.theme.rawValue)-\(appearance.scheme.rawValue).json"
    }

    /// The JSON of `style` with `glyphs` as the URL of its glyphs, and the rest as it is. Nil
    /// when `style` is not the JSON of a style, an object. Its keys are written in order: the
    /// same style gives the same bytes each time, which a dictionary alone does not.
    public static func json(of style: Data, glyphs: String) -> Data? {
        do {
            guard var object = try JSONSerialization.jsonObject(with: style) as? [String: Any]
            else { return nil }
            // A call, not a subscript: Muter can remove it, and has no other mutant in this file.
            object.updateValue(glyphs, forKey: "glyphs")
            return try JSONSerialization.data(withJSONObject: object, options: .sortedKeys)
        } catch {
            return nil
        }
    }
}

/// The credit of the map, one line that the app draws itself.
public enum MapCredit {
    /// The page that the credit opens: the one that each source of the style credits.
    public static let url = URL(string: "https://www.openstreetmap.org/copyright")!
}
