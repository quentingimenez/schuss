import Foundation
import SchussTexts
import Testing

/// The JSON of `texts`, as strings/fr.json writes it.
func json(_ texts: [String: String]) -> Data {
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.sortedKeys]
    // A dictionary of strings always encodes.
    return (try? encoder.encode(texts)) ?? Data()
}

/// The Swift source of `texts`.
func source(_ texts: [String: String]) throws -> String {
    try TextsSource.swift(fromJSON: json(texts))
}

/// The Swift string literal that holds the text of `value`, under the key `x.y`.
func literal(_ value: String) throws -> String {
    let lines = try source(["x.y": value]).split(separator: "\n", omittingEmptySubsequences: false)
    let constant = "    static let xY = "
    if let line = lines.first(where: { $0.hasPrefix(constant) }) {
        return String(line.dropFirst(constant.count))
    }
    // A function: its literal is the line after its signature.
    let signature = lines.firstIndex { $0.hasPrefix("    static func xY(") }
    return signature.map { String(lines[$0 + 1].dropFirst(8)) } ?? ""
}

@Suite("The Swift source of the texts")
struct TextsSourceTests {
    @Test("has one constant per text, sorted by key")
    func constants() throws {
        let texts = ["map.loading": "Chargement de la carte…", "app.name": "Schuss"]
        #expect(
            try source(texts) == """
                // Generated from strings/fr.json by schuss-texts: do not edit.

                /// The texts of the app, from the contract strings/fr.json.
                enum Texts {
                    /// `app.name`
                    static let appName = "Schuss"
                    /// `map.loading`
                    static let mapLoading = "Chargement de la carte…"
                }

                """)
    }

    @Test("has an empty enum for no text")
    func empty() throws {
        #expect(
            try source([:]) == """
                // Generated from strings/fr.json by schuss-texts: do not edit.

                /// The texts of the app, from the contract strings/fr.json.
                enum Texts {
                }

                """)
    }

    @Test(
        "names each text in lower camel case, from its dotted words",
        arguments: [
            ("app.name", "appName"),
            ("map.offline.missing", "mapOfflineMissing"),
            ("poi.kind.alpine_hut", "poiKindAlpineHut"),
            ("bundle.error.unsupported_version", "bundleErrorUnsupportedVersion"),
            ("a.b", "aB"),
            ("x9.y2_3z", "x9Y23z"),
            ("ab_cd.ef", "abCdEf"),
        ])
    func names(key: String, name: String) throws {
        #expect(try TextsSource.name(ofKey: key) == name)
        #expect(try source([key: "x"]).contains("\n    static let \(name) = \"x\"\n"))
    }

    @Test(
        "refuses a key that is not dotted lower-case words",
        arguments: [
            "", "app", "app.", ".app", "app..name", "App.name", "app.Name", "app.nAme",
            "1app.name", "app.1name", "app._name", "app.name_", "app.na__me", "app.na-me",
            "app.na me", " app.name", "app.name ", "app.nâme", "app.name\n", "app/name",
        ])
    func badKeys(key: String) {
        #expect(throws: TextsSource.Failure.badKey(key)) { try TextsSource.name(ofKey: key) }
        #expect(throws: TextsSource.Failure.badKey(key)) { try source([key: "x", "z.z": "y"]) }
    }

    @Test(
        "refuses what is not an object of texts",
        arguments: [
            "", "[]", #""x""#, "1", "null", "true", #"{"a.b": 1}"#, #"{"a.b": null}"#,
            #"{"a.b": ["x"]}"#, #"{"a.b": {"c": "d"}}"#, #"{"a.b": "x""#, "not json",
        ])
    func notTexts(text: String) {
        #expect(throws: TextsSource.Failure.notTexts) {
            try TextsSource.swift(fromJSON: Data(text.utf8))
        }
    }

    @Test(
        "refuses two keys that give the same name",
        arguments: [
            ("a.b_c", "a_b.c"),
            ("a.b.c", "a.b_c"),
            ("a.b1", "a.b_1"),
        ])
    func sameName(first: String, second: String) {
        #expect(throws: TextsSource.Failure.sameName(first, second)) {
            try source([first: "1", second: "2", "z.z": "3"])
        }
    }

    // Each boundary of what a literal shows as it is: the space and `~` show, the controls, the
    // spaces other than U+0020, the invisible, the private and the unassigned characters are
    // escaped.
    @Test(
        "escapes what a literal cannot show as it is",
        arguments: [
            (#"a"b\c"#, #""a\"b\\c""#),
            (#"\(evil)"#, #""\\(evil)""#),
            ("\u{0}", #""\u{0}""#),
            ("\t", #""\u{9}""#),
            ("\n", #""\u{A}""#),
            ("\r", #""\u{D}""#),
            ("\u{1F}", #""\u{1F}""#),
            (" ", #"" ""#),
            ("~", #""~""#),
            ("\u{7F}", #""\u{7F}""#),
            ("\u{80}", #""\u{80}""#),
            ("\u{9F}", #""\u{9F}""#),
            ("\u{A0}", #""\u{A0}""#),
            ("\u{A1}", "\"\u{A1}\""),
            ("\u{AD}", #""\u{AD}""#),
            ("\u{200B}", #""\u{200B}""#),
            ("\u{2028}", #""\u{2028}""#),
            ("\u{2029}", #""\u{2029}""#),
            ("\u{202F}", #""\u{202F}""#),
            ("\u{FEFF}", #""\u{FEFF}""#),
            ("\u{E000}", #""\u{E000}""#),
            // A noncharacter: unassigned in every version of Unicode.
            ("\u{FFFF}", #""\u{FFFF}""#),
            ("Télécharge-la’ « ok » …", "\"Télécharge-la’ « ok » …\""),
            ("e\u{301}", "\"e\u{301}\""),
            ("🎿", "\"🎿\""),
        ])
    func escapes(value: String, expected: String) throws {
        #expect(try literal(value) == expected)
    }

    @Test("makes a function of the variables of a text")
    func variables() throws {
        #expect(
            try source(["emergency.call": "Appelle le {number}"]).contains(
                #"""
                    /// `emergency.call`
                    static func emergencyCall(`number` v0: String) -> String {
                        "Appelle le \(v0)"
                    }
                }
                """#))
        #expect(
            try source(["x.y": "{a} et {b_c}, puis {a}"]).contains(
                #"""
                    static func xY(`a` v0: String, `bC` v1: String) -> String {
                        "\(v0) et \(v1), puis \(v0)"
                    }
                """#))
        #expect(try literal("{resort}\u{A0}: x\\") == #""\(v0)\u{A0}: x\\""#)
        #expect(try literal("{in}{self}") == #""\(v0)\(v1)""#)
    }

    @Test(
        "refuses a brace outside a variable, or two variables of one name in Swift",
        arguments: [
            "{", "}", "{}", "a{", "}a", "{Resort}", "{re sort}", "{1}", "{a", "a}", "{{a}}",
            "{a}}", "{a-b}", "{a_}", "{_a}", "{a__b}", "{é}", "{a_b1} {a_b_1}",
        ])
    func badVariables(value: String) {
        #expect(throws: TextsSource.Failure.badVariable(key: "x.y")) { try source(["x.y": value]) }
    }

    @Test("reads the texts of the contract")
    func contract() throws {
        let root = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let data = try Data(contentsOf: root.appendingPathComponent("strings/fr.json"))
        let texts = try JSONDecoder().decode([String: String].self, from: data)
        let swift = try TextsSource.swift(fromJSON: data)
        #expect(swift.contains("\n    static let appName = \"Schuss\"\n"))
        #expect(
            swift.contains("\n    static func mapOfflineMissing(`resort` v0: String) -> String {\n")
        )
        let members = swift.split(separator: "\n").filter { $0.hasPrefix("    /// `") }
        #expect(members.count == texts.count)
    }
}

/// SplitMix64: a small generator whose sequence is the same on every platform.
struct SplitMix64: RandomNumberGenerator {
    var state: UInt64

    mutating func next() -> UInt64 {
        state &+= 0x9E37_79B9_7F4A_7C15
        var z = state
        z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
        z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
        return z ^ (z >> 31)
    }
}

/// A piece of a text: words, or a variable by the order of its first use.
enum Piece: Equatable {
    case text(String)
    case variable(Int)
}

/// Joins `scalars` into a string.
func string(_ scalars: ArraySlice<Unicode.Scalar>) -> String {
    var view = String.UnicodeScalarView()
    view.append(contentsOf: scalars)
    return String(view)
}

/// The pieces of a text of strings/fr.json, the variables numbered by their first use. The
/// texts of the tests have balanced braces.
func pieces(ofText text: String) -> [Piece] {
    let scalars = Array(text.unicodeScalars)
    var names: [String] = []
    var pieces: [Piece] = []
    var start = 0
    while let open = scalars[start...].firstIndex(of: "{"),
        let close = scalars[open...].firstIndex(of: "}")
    {
        if open > start { pieces.append(.text(string(scalars[start..<open]))) }
        let name = string(scalars[(open + 1)..<close])
        if !names.contains(name) { names.append(name) }
        pieces.append(.variable(names.firstIndex(of: name) ?? -1))
        start = close + 1
    }
    if start < scalars.count { pieces.append(.text(string(scalars[start...]))) }
    return pieces
}

/// The pieces that a Swift string literal holds, read by the grammar of Swift: `\\`, `\"`,
/// `\u{…}` and the interpolation `\(vN)`. Nil when the literal is not one.
func pieces(ofLiteral literal: String) -> [Piece]? {
    let scalars = Array(literal.unicodeScalars)
    guard scalars.count >= 2, scalars.first == "\"", scalars.last == "\"" else { return nil }
    let end = scalars.count - 1
    var pieces: [Piece] = []
    var text: [Unicode.Scalar] = []
    var index = 1
    while index < end {
        let scalar = scalars[index]
        if scalar == "\"" || scalar == "\n" || scalar == "\r" { return nil }
        guard scalar == "\\" else {
            text.append(scalar)
            index += 1
            continue
        }
        guard index + 2 < end else {
            // Only `\\` and `\"` fit in two scalars.
            guard index + 1 < end, ["\\", "\""].contains(scalars[index + 1]) else { return nil }
            text.append(scalars[index + 1])
            index += 2
            continue
        }
        switch (scalars[index + 1], scalars[index + 2]) {
        case ("\\", _), ("\"", _):
            text.append(scalars[index + 1])
            index += 2
        case ("u", "{"):
            guard let close = scalars[(index + 3)..<end].firstIndex(of: "}"),
                let value = UInt32(string(scalars[(index + 3)..<close]), radix: 16),
                let decoded = Unicode.Scalar(value)
            else { return nil }
            text.append(decoded)
            index = close + 1
        case ("(", "v"):
            guard let close = scalars[(index + 3)..<end].firstIndex(of: ")"),
                let number = Int(string(scalars[(index + 3)..<close]))
            else { return nil }
            if !text.isEmpty { pieces.append(.text(string(text[...]))) }
            text = []
            pieces.append(.variable(number))
            index = close + 1
        default:
            return nil
        }
    }
    if !text.isEmpty { pieces.append(.text(string(text[...]))) }
    return pieces
}

/// What a text can hold, and some of what it should not: quotes, backslashes, parentheses after a
/// backslash, controls, spaces of every kind, invisible characters, accents, emoji, and variables.
let alphabet: [String] = [
    "a", "Z", "é", "’", "«", " ", "\u{A0}", "\u{202F}", "\"", "\\", "(", ")", "\\(", "\u{0}",
    "\t", "\n", "\r", "\u{1B}", "\u{7F}", "\u{85}", "\u{AD}", "\u{200B}", "\u{2028}", "\u{FEFF}",
    "e\u{301}", "🎿", "雪", "{a}", "{b_c}", "{resort}", "{x1}", "{in}",
]

@Suite("The Swift source of the texts, on random texts")
struct TextsSourcePropertyTests {
    @Test("gives back each text, whatever it holds", arguments: Array(UInt64(0)..<8))
    func roundTrip(seed: UInt64) throws {
        var random = SplitMix64(state: seed)
        for _ in 0..<200 {
            let length = Int.random(in: 0...12, using: &random)
            let text = (0..<length).map { _ in alphabet.randomElement(using: &random) ?? "" }
                .joined()
            let found = try literal(text)
            let read = try #require(pieces(ofLiteral: found), "\(found)")
            #expect(merged(read) == merged(pieces(ofText: text)), "\(String(reflecting: text))")
        }
    }

    @Test("names each text apart, or refuses the keys", arguments: Array(UInt64(0)..<8))
    func names(seed: UInt64) throws {
        let valid = try Regex(#"[a-z][a-z0-9]*(_[a-z0-9]+)*(\.[a-z][a-z0-9]*(_[a-z0-9]+)*)+"#)
        let letters: [Character] = ["a", "b", "1", "_", "."]
        var random = SplitMix64(state: seed)
        for _ in 0..<200 {
            var keys: [String] = []
            for _ in 0..<Int.random(in: 1...5, using: &random) {
                let length = Int.random(in: 1...6, using: &random)
                keys.append(
                    String((0..<length).map { _ in letters.randomElement(using: &random) ?? "a" }))
            }
            let texts = Dictionary(keys.map { ($0, "x") }, uniquingKeysWith: { first, _ in first })
            do {
                let swift = try source(texts)
                for key in texts.keys {
                    #expect(key.wholeMatch(of: valid) != nil, "\(key)")
                }
                let names = swift.split(separator: "\n").filter { $0.hasPrefix("    static let ") }
                    .map { $0.dropFirst(15).prefix { $0 != " " } }
                #expect(names.count == texts.count)
                #expect(Set(names).count == names.count, "\(names)")
            } catch TextsSource.Failure.badKey(let key) {
                #expect(key.wholeMatch(of: valid) == nil, "\(key)")
            } catch TextsSource.Failure.sameName(let first, let second) {
                #expect(first != second)
                #expect(try TextsSource.name(ofKey: first) == TextsSource.name(ofKey: second))
            }
        }
    }
}

/// `pieces` with neighbouring words joined, as two writings of one text.
func merged(_ pieces: [Piece]) -> [Piece] {
    var joined: [Piece] = []
    for piece in pieces {
        if case .text(let next) = piece, case .text(let previous)? = joined.last {
            joined[joined.count - 1] = .text(previous + next)
        } else {
            joined.append(piece)
        }
    }
    return joined
}
