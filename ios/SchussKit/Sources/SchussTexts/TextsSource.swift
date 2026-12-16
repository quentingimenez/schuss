import Foundation

/// The texts of the app, strings/fr.json (contracts/README.md, « Les textes »), as the Swift
/// source of an enum `Texts`, which the build of the app compiles.
public enum TextsSource {
    /// Why texts cannot become Swift.
    public enum Failure: Error, Equatable {
        /// Not a JSON object whose values are all strings.
        case notTexts
        /// A key that is not dotted lower-case words.
        case badKey(String)
        /// Two keys, in their order, that give the same Swift name.
        case sameName(String, String)
        /// The text of the key has a brace outside a variable, or two variables of one Swift name.
        case badVariable(key: String)
    }

    /// The Swift name of the text of `key`: its words in lower camel case. A key is two or more
    /// names joined by `.`, each of lower-case letters and digits joined by `_`, starting with a
    /// letter.
    public static func name(ofKey key: String) throws(Failure) -> String {
        let segments = Array(key.utf8).split(separator: dot, omittingEmptySubsequences: false)
        var words: [ArraySlice<UInt8>] = []
        for segment in segments {
            guard let found = self.words(of: segment) else { throw .badKey(key) }
            words += found
        }
        guard segments.count >= 2 else { throw .badKey(key) }
        return camelCase(words)
    }

    /// The Swift source of the texts in `data`, the bytes of a JSON file: a constant for each
    /// text, or a function of its variables, sorted by the bytes of their keys.
    public static func swift(fromJSON data: Data) throws(Failure) -> String {
        let texts: [String: String]
        do {
            texts = try JSONDecoder().decode([String: String].self, from: data)
        } catch {
            throw .notTexts
        }
        var source = """
            // Generated from strings/fr.json by schuss-texts: do not edit.

            /// The texts of the app, from the contract strings/fr.json.
            enum Texts {

            """
        let sorted = texts.sorted { $0.key.utf8.lexicographicallyPrecedes($1.key.utf8) }
        var keys: [String: String] = [:]
        for (key, text) in sorted {
            let name = try name(ofKey: key)
            if let earlier = keys[name] { throw .sameName(earlier, key) }
            keys[name] = key
            let (literal, labels) = try literal(of: text, key: key)
            source += "    /// `\(key)`\n"
            if labels.isEmpty {
                source += "    static let \(name) = \(literal)\n"
            } else {
                let parameters = labels.enumerated().map { "`\($1)` v\($0): String" }
                    .joined(separator: ", ")
                source += "    static func \(name)(\(parameters)) -> String {\n"
                source += "        \(literal)\n    }\n"
            }
        }
        return source + "}\n"
    }

    private static let dot = UInt8(ascii: ".")
    private static let underscore = UInt8(ascii: "_")
    private static let letters = UInt8(ascii: "a")...UInt8(ascii: "z")
    private static let digits = UInt8(ascii: "0")...UInt8(ascii: "9")

    /// The words of `name`: lower-case letters and digits joined by `_`, the first starting with a
    /// letter. Nil for any other name.
    private static func words(of name: ArraySlice<UInt8>) -> [ArraySlice<UInt8>]? {
        guard let first = name.first, letters.contains(first) else { return nil }
        let words = name.split(separator: underscore, omittingEmptySubsequences: false)
        let valid = words.allSatisfy { word in
            !word.isEmpty && word.allSatisfy { letters.contains($0) || digits.contains($0) }
        }
        return valid ? words : nil
    }

    /// `words` in lower camel case: the first as it is, each other with its first letter in upper
    /// case.
    private static func camelCase(_ words: [ArraySlice<UInt8>]) -> String {
        var bytes = Array(words.first ?? [])
        for word in words.dropFirst() {
            var word = Array(word)
            if let first = word.first, letters.contains(first) {
                word[0] = first - UInt8(ascii: "a") + UInt8(ascii: "A")
            }
            bytes += word
        }
        return String(decoding: bytes, as: UTF8.self)
    }

    /// The Swift string literal of `text`, the text of `key`, and the labels of its variables
    /// (`{name}`), by the order of their first use: the literal interpolates them as `v0`, `v1`…
    private static func literal(of text: String, key: String) throws(Failure) -> (
        String, [String]
    ) {
        var rest = Array(text.unicodeScalars)[...]
        var literal = "\""
        var variables: [String] = []
        var labels: [String] = []
        while let scalar = rest.popFirst() {
            guard scalar != "}" else { throw .badVariable(key: key) }
            guard scalar == "{" else {
                literal += escaped(scalar)
                continue
            }
            guard let close = rest.firstIndex(of: "}") else { throw .badVariable(key: key) }
            // A scalar out of ASCII becomes a byte that no name holds.
            let name = rest[..<close].map { $0.isASCII ? UInt8($0.value) : 0 }
            guard let words = words(of: name[...]) else { throw .badVariable(key: key) }
            let written = String(decoding: name, as: UTF8.self)
            let label = camelCase(words)
            if let number = labels.firstIndex(of: label) {
                guard variables[number] == written else { throw .badVariable(key: key) }
                literal += "\\(v\(number))"
            } else {
                literal += "\\(v\(labels.count))"
                variables.append(written)
                labels.append(label)
            }
            rest = rest[close...].dropFirst()
        }
        return (literal + "\"", labels)
    }

    /// `scalar` in a Swift string literal: the quote and the backslash escaped, and every scalar
    /// that a reader would not see as it is in `\u{…}`: controls, format characters, spaces other
    /// than U+0020, line and paragraph separators, private and unassigned code points (the
    /// noncharacters among them). A `Unicode.Scalar` is never a surrogate.
    private static func escaped(_ scalar: Unicode.Scalar) -> String {
        switch scalar {
        case "\"": return "\\\""
        case "\\": return "\\\\"
        case " ": return " "
        default: break
        }
        switch scalar.properties.generalCategory {
        case .control, .format, .spaceSeparator, .lineSeparator, .paragraphSeparator,
            .privateUse, .unassigned:
            return "\\u{" + String(scalar.value, radix: 16, uppercase: true) + "}"
        default:
            var shown = ""
            shown.unicodeScalars.append(scalar)
            return shown
        }
    }
}
