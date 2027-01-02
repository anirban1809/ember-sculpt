import Foundation

/// Every choice from the Preferences window, as it is written to a file.
/// web/preferences-file.js uses the same names, so a file from one app also works
/// in the other. Nil means that the file doesn't have the value.
struct PreferencesFile: Codable {
    /// Tells this file apart from other files that end in .json.
    static let rightKind = "ember-model-preferences"

    var kind = PreferencesFile.rightKind

    var theme: String?
    /// Only the Mac app has this. The web app follows the browser's own zoom.
    var textSize: Double?
    var showsSideViews: Bool?
    var startDocument: String?

    var zoomsToPointer: Bool?
    var zoomSpeed: Double?
    var reversesScroll: Bool?
    var orbitSpeed: Double?
    var turnsSmoothly: Bool?

    var modelShading: String?
    var sculptShading: String?
    var topologyShading: String?
    var uvShading: String?
    var showsWiresInTopology: Bool?
    var grid: FloorGrid?

    var moveStep: Double?
    var turnStep: Double?
    var scaleStep: Double?

    /// Only the shortcuts that were changed, by action id.
    var shortcuts: [String: String]?

    func write() throws -> Data {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        return try encoder.encode(self)
    }

    /// Returns nil if this isn't a preferences file.
    static func read(_ contents: Data) -> PreferencesFile? {
        guard let file = try? JSONDecoder().decode(PreferencesFile.self, from: contents) else {
            return nil
        }
        return file.kind == rightKind ? file : nil
    }
}

extension Shading {
    /// For example "clay".
    fileprivate var nameInFile: String {
        return label.lowercased()
    }
}

extension Preferences {
    func copy(to file: inout PreferencesFile) {
        file.startDocument = startDocument.rawValue
        file.zoomsToPointer = zoomsToPointer
        file.zoomSpeed = zoomSpeed
        file.reversesScroll = reversesScroll
        file.orbitSpeed = orbitSpeed
        file.turnsSmoothly = turnsSmoothly
        file.modelShading = shading(in: .model).nameInFile
        file.sculptShading = shading(in: .sculpt).nameInFile
        file.topologyShading = shading(in: .topology).nameInFile
        file.uvShading = shading(in: .uv).nameInFile
        file.showsWiresInTopology = showsWiresInTopology
        file.moveStep = moveStep
        file.turnStep = turnStep
        file.scaleStep = scaleStep
    }

    /// Uses the choices from a file. Anything the file doesn't have stays as it is.
    /// Returns how many choices can't be used.
    mutating func use(_ file: PreferencesFile) -> Int {
        var leftOutCount = 0

        if let name = file.startDocument {
            if let knownStart = StartDocument(rawValue: name) {
                startDocument = knownStart
            } else {
                leftOutCount += 1
            }
        }

        zoomsToPointer = file.zoomsToPointer ?? zoomsToPointer
        reversesScroll = file.reversesScroll ?? reversesScroll
        turnsSmoothly = file.turnsSmoothly ?? turnsSmoothly
        showsWiresInTopology = file.showsWiresInTopology ?? showsWiresInTopology

        if let speed = file.zoomSpeed {
            if Preferences.speeds.contains(speed) {
                zoomSpeed = speed
            } else {
                leftOutCount += 1
            }
        }
        if let speed = file.orbitSpeed {
            if Preferences.speeds.contains(speed) {
                orbitSpeed = speed
            } else {
                leftOutCount += 1
            }
        }

        let shadingNames: [(workspace: Workspace, name: String?)] = [
            (.model, file.modelShading),
            (.sculpt, file.sculptShading),
            (.topology, file.topologyShading),
            (.uv, file.uvShading),
        ]
        for (workspace, name) in shadingNames {
            guard let name else {
                continue
            }
            if let knownShading = Shading.allCases.first(where: { $0.nameInFile == name }) {
                shadings[workspace] = knownShading
            } else {
                leftOutCount += 1
            }
        }

        if let step = file.moveStep {
            if Preferences.moveSteps.contains(where: { $0.value == step }) {
                moveStep = step
            } else {
                leftOutCount += 1
            }
        }
        if let step = file.turnStep {
            if Preferences.turnSteps.contains(where: { $0.value == step }) {
                turnStep = step
            } else {
                leftOutCount += 1
            }
        }
        if let step = file.scaleStep {
            if Preferences.scaleSteps.contains(where: { $0.value == step }) {
                scaleStep = step
            } else {
                leftOutCount += 1
            }
        }
        return leftOutCount
    }
}
