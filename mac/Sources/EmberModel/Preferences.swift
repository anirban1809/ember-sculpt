import Foundation

/// What the app shows when it starts.
enum StartDocument: String, CaseIterable {
    case sample
    case empty
    case last

    var label: String {
        switch self {
        case .sample: return "Drake head"
        case .empty: return "Empty"
        case .last: return "Last file"
        }
    }
}

/// Choices from the Preferences window that are remembered between starts. The
/// values here are the normal ones. web/preferences.js has the same list.
///
/// The theme, the text size, the side views, the grid and the shortcuts are also
/// in that window, but were remembered elsewhere before it existed.
struct Preferences: Equatable {
    /// The slowest and fastest zoom and orbit. 1 is the normal speed.
    static let speeds = 0.25...3.0
    /// The steps to choose from: in meters, in degrees, and as a share of the size.
    static let moveSteps: [(value: Double, label: String)] = [
        (0.01, "1 cm"), (0.05, "5 cm"), (0.1, "10 cm"), (0.5, "50 cm"), (1, "1 m"),
    ]
    static let turnSteps: [(value: Double, label: String)] = [
        (5, "5°"), (10, "10°"), (15, "15°"), (30, "30°"), (45, "45°"),
    ]
    static let scaleSteps: [(value: Double, label: String)] = [
        (0.05, "5%"), (0.1, "10%"), (0.25, "25%"), (0.5, "50%"),
    ]

    var startDocument = StartDocument.sample

    /// False zooms toward the middle of the view.
    var zoomsToPointer = true
    var zoomSpeed = 1.0
    var reversesScroll = false
    var orbitSpeed = 1.0
    var turnsSmoothly = true

    /// How surfaces look after switching to a workspace.
    var shadings: [Workspace: Shading] = [.model: .lit, .sculpt: .clay, .topology: .clay, .uv: .clay]
    var showsWiresInTopology = true

    /// The even steps of a handle while Control is held.
    var moveStep = 0.1
    var turnStep = 15.0
    var scaleStep = 0.1

    func shading(in workspace: Workspace) -> Shading {
        return shadings[workspace] ?? .clay
    }

    /// Wires help when rebuilding faces, but hide the shape elsewhere.
    func showsWires(in workspace: Workspace) -> Bool {
        return workspace == .topology && showsWiresInTopology
    }

    // MARK: Going back to the normal values

    mutating func resetNavigation() {
        let normal = Preferences()
        zoomsToPointer = normal.zoomsToPointer
        zoomSpeed = normal.zoomSpeed
        reversesScroll = normal.reversesScroll
        orbitSpeed = normal.orbitSpeed
        turnsSmoothly = normal.turnsSmoothly
    }

    mutating func resetView() {
        let normal = Preferences()
        shadings = normal.shadings
        showsWiresInTopology = normal.showsWiresInTopology
    }

    mutating func resetEditing() {
        let normal = Preferences()
        moveStep = normal.moveStep
        turnStep = normal.turnStep
        scaleStep = normal.scaleStep
    }

    // MARK: Remembering

    private static func shadingKey(_ workspace: Workspace) -> String {
        return "shading-\(workspace.rawValue)"
    }

    func save() {
        let storage = UserDefaults.standard
        storage.set(startDocument.rawValue, forKey: "startDocument")
        storage.set(zoomsToPointer, forKey: "zoomsToPointer")
        storage.set(zoomSpeed, forKey: "zoomSpeed")
        storage.set(reversesScroll, forKey: "reversesScroll")
        storage.set(orbitSpeed, forKey: "orbitSpeed")
        storage.set(turnsSmoothly, forKey: "turnsSmoothly")
        for (workspace, shading) in shadings {
            storage.set(Int(shading.rawValue), forKey: Preferences.shadingKey(workspace))
        }
        storage.set(showsWiresInTopology, forKey: "showsWiresInTopology")
        storage.set(moveStep, forKey: "moveStep")
        storage.set(turnStep, forKey: "turnStep")
        storage.set(scaleStep, forKey: "scaleStep")
    }

    /// The remembered choices, with the normal value for anything that is missing.
    static func read() -> Preferences {
        var result = Preferences()
        let savedStart = readSaved("startDocument", or: result.startDocument.rawValue)
        result.startDocument = StartDocument(rawValue: savedStart) ?? result.startDocument
        result.zoomsToPointer = readSaved("zoomsToPointer", or: result.zoomsToPointer)
        result.zoomSpeed = readSaved("zoomSpeed", or: result.zoomSpeed)
        result.reversesScroll = readSaved("reversesScroll", or: result.reversesScroll)
        result.orbitSpeed = readSaved("orbitSpeed", or: result.orbitSpeed)
        result.turnsSmoothly = readSaved("turnsSmoothly", or: result.turnsSmoothly)
        for workspace in Workspace.allCases {
            let normal = result.shading(in: workspace)
            let savedShading = readSaved(shadingKey(workspace), or: Int(normal.rawValue))
            result.shadings[workspace] = Shading.allCases.first { Int($0.rawValue) == savedShading } ?? normal
        }
        result.showsWiresInTopology = readSaved("showsWiresInTopology", or: result.showsWiresInTopology)
        result.moveStep = readSaved("moveStep", or: result.moveStep)
        result.turnStep = readSaved("turnStep", or: result.turnStep)
        result.scaleStep = readSaved("scaleStep", or: result.scaleStep)
        return result
    }

    private static func readSaved<Value>(_ key: String, or normal: Value) -> Value {
        return UserDefaults.standard.object(forKey: key) as? Value ?? normal
    }
}
