import SchussKit
import Testing

/// The four palettes of design/dist, by their theme and scheme.
private let all: [Appearance] = [
    Appearance(theme: .givre, scheme: .light),
    Appearance(theme: .givre, scheme: .dark),
    Appearance(theme: .poudreuse, scheme: .light),
    Appearance(theme: .poudreuse, scheme: .dark),
]

/// Cyrillic letters that look like Latin ones.
private let lookalikes: [Character: Character] = [
    "a": "\u{430}", "e": "\u{435}", "i": "\u{456}", "o": "\u{43E}", "p": "\u{440}",
]

/// Stored values one step away from `name`: each character dropped, each letter in upper case,
/// a space, a tab, a line feed, a no-break space or a NUL before or after it, the name twice, cut
/// in half, in upper case, and with a Cyrillic letter that looks like its Latin one.
private func nearMisses(of name: String) -> [String] {
    let characters = Array(name)
    var misses: [String] = []
    for index in characters.indices {
        var dropped = characters
        dropped.remove(at: index)
        misses.append(String(dropped))
        var flipped = characters
        flipped[index] = Character(flipped[index].uppercased())
        misses.append(String(flipped))
    }
    for extra in [" ", "\t", "\n", "\u{A0}", "\u{0}"] {
        misses.append(extra + name)
        misses.append(name + extra)
    }
    misses.append(name + name)
    misses.append(String(characters.prefix(characters.count / 2)))
    misses.append(name.uppercased())
    if let index = characters.firstIndex(where: { lookalikes[$0] != nil }) {
        var lookalike = characters
        lookalike[index] = lookalikes[characters[index]] ?? characters[index]
        misses.append(String(lookalike))
    }
    return misses
}

/// Every value an older or newer app, or a broken store, could leave: nothing, the empty string,
/// each name of a theme and of a scheme, and every near miss of each.
private let stored: [String?] = {
    let names = Theme.allCases.map(\.rawValue) + Scheme.allCases.map(\.rawValue)
    return [nil, ""] + names + names.flatMap(nearMisses(of:))
}()

@Suite("The appearance")
struct AppearanceTests {
    // A stored format: other keys or names would lose every choice stored before.
    @Test("keeps its keys and stored names")
    func storedFormat() {
        #expect(Appearance.themeKey == "schuss.theme")
        #expect(Appearance.schemeKey == "schuss.scheme")
        #expect(Theme.allCases.map(\.rawValue) == ["givre", "poudreuse"])
        #expect(Scheme.allCases.map(\.rawValue) == ["light", "dark"])
    }

    @Test("is Givre in the scheme of the system when nothing is stored")
    func defaults() {
        #expect(
            Appearance(storedTheme: nil, storedScheme: nil, systemDark: false)
                == Appearance(theme: .givre, scheme: .light))
        #expect(
            Appearance(storedTheme: nil, storedScheme: nil, systemDark: true)
                == Appearance(theme: .givre, scheme: .dark))
    }

    @Test("takes a stored theme and scheme over the system")
    func storedWins() {
        #expect(
            Appearance(storedTheme: "poudreuse", storedScheme: "light", systemDark: true)
                == Appearance(theme: .poudreuse, scheme: .light))
        #expect(
            Appearance(storedTheme: "givre", storedScheme: "dark", systemDark: false)
                == Appearance(theme: .givre, scheme: .dark))
    }

    @Test("keeps the scheme of the system when only a theme is stored")
    func themeAlone() {
        #expect(
            Appearance(storedTheme: "poudreuse", storedScheme: nil, systemDark: true)
                == Appearance(theme: .poudreuse, scheme: .dark))
        #expect(
            Appearance(storedTheme: "poudreuse", storedScheme: nil, systemDark: false)
                == Appearance(theme: .poudreuse, scheme: .light))
    }

    @Test("keeps Givre when only a scheme is stored")
    func schemeAlone() {
        #expect(
            Appearance(storedTheme: nil, storedScheme: "dark", systemDark: false)
                == Appearance(theme: .givre, scheme: .dark))
        #expect(
            Appearance(storedTheme: nil, storedScheme: "light", systemDark: true)
                == Appearance(theme: .givre, scheme: .light))
    }

    @Test("ignores a stored theme it does not know", arguments: nearMisses(of: "poudreuse"))
    func unknownTheme(value: String) {
        for dark in [false, true] {
            let appearance = Appearance(storedTheme: value, storedScheme: nil, systemDark: dark)
            #expect(appearance == Appearance(theme: .givre, scheme: dark ? .dark : .light))
        }
    }

    @Test(
        "ignores a stored scheme it does not know",
        arguments: nearMisses(of: "dark") + nearMisses(of: "light"))
    func unknownScheme(value: String) {
        for dark in [false, true] {
            let appearance = Appearance(storedTheme: nil, storedScheme: value, systemDark: dark)
            #expect(appearance == Appearance(theme: .givre, scheme: dark ? .dark : .light))
        }
    }

    /// The rule, over every pair of stored values and both schemes of the system: a stored value
    /// counts only when it is exactly the name of a theme or a scheme.
    @Test("is one of the four palettes, whatever is stored")
    func everyStoredPair() {
        for theme in stored {
            for scheme in stored {
                for dark in [false, true] {
                    let appearance = Appearance(
                        storedTheme: theme, storedScheme: scheme, systemDark: dark)
                    #expect(all.contains(appearance))
                    let expectedTheme: Theme = theme == "poudreuse" ? .poudreuse : .givre
                    #expect(appearance.theme == expectedTheme, "\(String(reflecting: theme))")
                    let system: Scheme = dark ? .dark : .light
                    let expectedScheme =
                        scheme == "dark" ? Scheme.dark : scheme == "light" ? .light : system
                    #expect(appearance.scheme == expectedScheme, "\(String(reflecting: scheme))")
                }
            }
        }
    }

    @Test("reads a stored scheme only when it is exactly the name of one")
    func storedScheme() {
        #expect(Scheme(stored: "dark") == .dark)
        #expect(Scheme(stored: "light") == .light)
        #expect(Scheme(stored: nil) == nil)
        for value in nearMisses(of: "dark") + nearMisses(of: "light") + ["", "givre"] {
            #expect(Scheme(stored: value) == nil, "\(String(reflecting: value))")
        }
    }

    @Test("asks the system for the stored scheme, and for nothing when none is stored")
    func forcedScheme() {
        #expect(Appearance.forcedScheme(stored: "dark") == .dark)
        #expect(Appearance.forcedScheme(stored: "light") == .light)
        #expect(Appearance.forcedScheme(stored: nil) == nil)
        for value in nearMisses(of: "dark") + nearMisses(of: "light") + ["", "givre"] {
            let forced = Appearance.forcedScheme(stored: value)
            #expect(forced == nil, "\(String(reflecting: value))")
        }
    }

    /// The status bar and the screens of the system take the scheme of the palette: what the
    /// app asks of the system is the scheme of its appearance, or the system already has it.
    @Test("asks the system for the scheme of its palette, whatever is stored")
    func forcedSchemeIsThePalettes() {
        for theme in stored {
            for scheme in stored {
                for dark in [false, true] {
                    let appearance = Appearance(
                        storedTheme: theme, storedScheme: scheme, systemDark: dark)
                    let system: Scheme = dark ? .dark : .light
                    let forced = Appearance.forcedScheme(stored: scheme)
                    #expect(appearance.scheme == forced ?? system, "\(String(reflecting: scheme))")
                }
            }
        }
    }
}
