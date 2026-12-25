import Foundation
import SchussKit
import Testing

/// The root of the repository, from the path of this source: the tests read the contracts there.
let repository = URL(fileURLWithPath: #filePath)
    .deletingLastPathComponent().deletingLastPathComponent()
    .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()

/// A JSON value, to compare two styles whatever the order of their keys.
enum JSON: Equatable, Decodable {
    case null
    case bool(Bool)
    case number(Double)
    case string(String)
    case array([JSON])
    case object([String: JSON])

    init(from decoder: any Decoder) throws {
        let value = try decoder.singleValueContainer()
        if value.decodeNil() {
            self = .null
        } else if let bool = try? value.decode(Bool.self) {
            self = .bool(bool)
        } else if let number = try? value.decode(Double.self) {
            self = .number(number)
        } else if let string = try? value.decode(String.self) {
            self = .string(string)
        } else if let array = try? value.decode([JSON].self) {
            self = .array(array)
        } else {
            self = .object(try value.decode([String: JSON].self))
        }
    }

    /// The members of an object; none for any other value.
    var members: [String: JSON] {
        if case .object(let members) = self { members } else { [:] }
    }

    /// Every string in the value.
    var strings: [String] {
        switch self {
        case .string(let string): [string]
        case .array(let values): values.flatMap(\.strings)
        case .object(let members): members.values.flatMap(\.strings)
        default: []
        }
    }
}

/// The four palettes, each with its file in style/dist.
let styles: [(Appearance, String)] = [
    (Appearance(theme: .givre, scheme: .light), "givre-light.json"),
    (Appearance(theme: .givre, scheme: .dark), "givre-dark.json"),
    (Appearance(theme: .poudreuse, scheme: .light), "poudreuse-light.json"),
    (Appearance(theme: .poudreuse, scheme: .dark), "poudreuse-dark.json"),
]

/// The URL that the contract gives to the glyphs, relative, and the one of an app in the tests.
private let relative = "glyphs/{fontstack}/{range}.pbf"
private let glyphs = "asset://glyphs/{fontstack}/{range}.pbf"

/// The bytes of the style `name` of the contract.
func contract(_ name: String) throws -> Data {
    try Data(contentsOf: repository.appendingPathComponent("style/dist/\(name)"))
}

/// The members of the JSON object in `data`; none when it holds no such object.
func members(of data: Data?) -> [String: JSON] {
    (try? JSONDecoder().decode(JSON.self, from: data ?? Data()))?.members ?? [:]
}

/// Every address that `style` gives MapLibre to load, sorted: its glyphs, its sprite, and for
/// each source its `url`, its `tiles` and a `data` that is a string. The attribution of a source
/// is a credit that MapLibre shows, not an address: its link is allowed.
func addresses(of style: [String: JSON]) -> [String] {
    var found = (style["glyphs"]?.strings ?? []) + (style["sprite"]?.strings ?? [])
    for source in (style["sources"]?.members ?? [:]).values.map(\.members) {
        found += (source["url"]?.strings ?? []) + (source["tiles"]?.strings ?? [])
        if case .string(let data) = source["data"] { found.append(data) }
    }
    return found.sorted()
}

/// Whether `address` leaves the app: a host without a scheme (`//host/…`), or a scheme, in any
/// case, other than those of the files of the app.
func leavesTheApp(_ address: String) -> Bool {
    let address = address.lowercased().drop(while: \.isWhitespace)
    let scheme = address.prefix { $0 != ":" && $0 != "/" }
    let hasScheme = address.dropFirst(scheme.count).hasPrefix(":")
    return address.hasPrefix("//") || (hasScheme && !["asset", "file"].contains(String(scheme)))
}

@Suite("The style of the map")
struct MapStyleTests {
    @Test("is the file of style/dist of each palette", arguments: styles)
    func file(appearance: Appearance, name: String) throws {
        #expect(MapStyle.fileName(for: appearance) == name)
        // The contract says so itself: each file names its theme and its scheme.
        let metadata = members(of: try contract(name))["metadata"]?.members
        #expect(metadata?["schuss:theme"] == .string(appearance.theme.rawValue))
        #expect(metadata?["schuss:scheme"] == .string(appearance.scheme.rawValue))
    }

    @Test("takes the glyphs of the app and keeps the rest of the style", arguments: styles.map(\.1))
    func glyphsOfTheApp(name: String) throws {
        let before = members(of: try contract(name))
        var after = members(of: MapStyle.json(of: try contract(name), glyphs: glyphs))
        #expect(before["glyphs"] == .string(relative))
        #expect(after["glyphs"] == .string(glyphs))
        after["glyphs"] = before["glyphs"]
        #expect(after == before)
    }

    @Test("has empty sources and names nothing on the network", arguments: styles.map(\.1))
    func offline(name: String) throws {
        let style = members(of: MapStyle.json(of: try contract(name), glyphs: glyphs))
        #expect(style["sprite"] == nil)
        let sources = style["sources"]?.members ?? [:]
        #expect(sources.keys.sorted() == ["lifts", "pois", "runs", "stations"])
        for (source, value) in sources {
            #expect(value.members["type"] == .string("geojson"), "\(source)")
            #expect(value.members["data"]?.members["features"] == .array([]), "\(source)")
        }
        // The glyphs of the app are the only address of the style, and they do not leave the app.
        #expect(addresses(of: style) == [glyphs])
        #expect(addresses(of: style).filter(leavesTheApp) == [])
    }

    /// The app computes the style of an appearance each time a view updates, and gives MapLibre
    /// a style again only when its JSON has changed.
    @Test("gives the same bytes each time it is computed", arguments: styles.map(\.1))
    func sameBytes(name: String) throws {
        let file = try contract(name)
        var computed: Set<Data> = []
        for _ in 0..<1000 {
            computed.insert(try #require(MapStyle.json(of: file, glyphs: glyphs)))
        }
        #expect(computed.count == 1)
    }

    @Test("writes a whole number as it was, without a fraction")
    func wholeNumbers() throws {
        let style = try #require(MapStyle.json(of: Data(#"{"version":8}"#.utf8), glyphs: glyphs))
        let text = String(decoding: style, as: UTF8.self)
        #expect(text.contains(#""version":8,"#) || text.contains(#""version":8}"#), "\(text)")
    }

    @Test("changes the glyphs of the style only, and writes any URL as JSON")
    func glyphsOnly() {
        let url = "file:///a \"b\"\\c/é/{fontstack}/{range}.pbf"
        let rest = #""metadata":{"glyphs":"\#(relative)"},"layers":[{"id":"\#(relative)"}]"#
        var expected = members(of: Data("{\(rest)}".utf8))
        expected["glyphs"] = .string(url)
        let whole = Data(#"{"glyphs":"\#(relative)",\#(rest)}"#.utf8)
        #expect(members(of: MapStyle.json(of: whole, glyphs: url)) == expected)
        // A style without glyphs takes those of the app too.
        #expect(members(of: MapStyle.json(of: Data("{\(rest)}".utf8), glyphs: url)) == expected)
    }

    @Test("refuses what is not a style", arguments: ["", "{", "[]", "\"glyphs\"", "8", "null"])
    func notAStyle(text: String) {
        #expect(MapStyle.json(of: Data(text.utf8), glyphs: glyphs) == nil)
    }

    @Test("takes an empty object, the smallest style, and refuses what follows a style")
    func smallest() {
        let style = MapStyle.json(of: Data("{}".utf8), glyphs: glyphs)
        #expect(members(of: style) == ["glyphs": .string(glyphs)])
        #expect(MapStyle.json(of: Data("{}{}".utf8), glyphs: glyphs) == nil)
        #expect(MapStyle.json(of: Data("{}]".utf8), glyphs: glyphs) == nil)
    }

    @Test("refuses a style cut before its last brace, not after")
    func cut() throws {
        let whole = try contract("givre-light.json")
        let end = try #require(whole.lastIndex(of: UInt8(ascii: "}")))
        #expect(MapStyle.json(of: whole.prefix(upTo: end), glyphs: glyphs) == nil)
        let style = members(of: MapStyle.json(of: whole.prefix(through: end), glyphs: glyphs))
        #expect(style["glyphs"] == .string(glyphs))
    }

    @Test("is nowhere in ios/: the app takes each file where it is")
    func noCopy() throws {
        let files = try #require(
            FileManager.default.enumerator(atPath: repository.appendingPathComponent("ios").path))
        var copies: [String] = []
        while let path = files.nextObject() as? String {
            let name = URL(fileURLWithPath: path).lastPathComponent
            // What the builds write (ios/.gitignore) is no file of the repository.
            if ["build", ".build"].contains(name) { files.skipDescendants() }
            if styles.map(\.1).contains(name) { copies.append(path) }
        }
        #expect(copies == [])
    }

    @Test("credits the map with a link to the page that each source of the style credits")
    func credit() throws {
        for name in styles.map(\.1) {
            let sources = members(of: try contract(name))["sources"]?.members ?? [:]
            #expect(!sources.isEmpty, "\(name)")
            for (source, value) in sources {
                let credit = value.members["attribution"]?.strings.first ?? ""
                let link = "<a href=\"\(MapCredit.url.absoluteString)\">"
                #expect(credit.contains(link), "\(name) \(source): \(credit)")
            }
        }
    }
}
