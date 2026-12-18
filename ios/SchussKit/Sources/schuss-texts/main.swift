// schuss-texts <strings.json> <Texts.swift>: writes the Swift source of the texts of the app
// (SchussTexts). The build of the app runs it before XcodeGen (ios/scripts/generate.sh).

import Foundation
import SchussTexts

let arguments = CommandLine.arguments.dropFirst()
guard arguments.count == 2, let input = arguments.first, let output = arguments.last else {
    FileHandle.standardError.write(Data("usage: schuss-texts <strings.json> <Texts.swift>\n".utf8))
    exit(64)
}
do {
    let data = try Data(contentsOf: URL(fileURLWithPath: input))
    let source = try TextsSource.swift(fromJSON: data)
    try Data(source.utf8).write(to: URL(fileURLWithPath: output), options: .atomic)
} catch {
    FileHandle.standardError.write(Data("schuss-texts: \(input): \(error)\n".utf8))
    exit(1)
}
