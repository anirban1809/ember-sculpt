// What the engine says about itself after every change. The names match the
// ones written by engine/src/state.rs.

struct EngineState: Decodable {
    var documentName: String
    var message: String
    var changeCount: Int
    var editCount: Int
    var workspace: Workspace
    var tool: String
    var colorBy: String
    var compare: String
    /// "global" or "local": what the gizmo lines up with.
    var axes: String
    var isSelectingFaces: Bool
    var selectedFaceCount: Int
    var canUndo: Bool
    var canRedo: Bool
    /// The names of the latest changes, newest first.
    var history: [String]
    /// How many changes can be undone.
    var stepCount: Int
    var activePart: Int
    /// The places in `parts` of every selected part.
    var selectedParts: [Int]
    var parts: [Part]
    var groups: [PartGroup]
    /// Missing when there is no active part.
    var activeDetails: PartDetails?
    var brush: Brush
    var grid: FloorGrid
    // Only there in the Topology workspace.
    var cage: Cage?
    var newCage: Cage?
    // Only there in the UV Layout workspace, once the part is unwrapped.
    var uv: UvLayout?

    var activePartDetails: Part? {
        if parts.indices.contains(activePart) {
            return parts[activePart]
        }
        return nil
    }

    var hasParts: Bool {
        return !parts.isEmpty
    }

    var hasSelectedFaces: Bool {
        return selectedFaceCount > 0
    }
}

enum Workspace: String, Decodable, CaseIterable {
    case model
    case sculpt
    case topology
    case uv

    var label: String {
        switch self {
        case .model: return "Model"
        case .sculpt: return "Sculpt"
        case .topology: return "Topology"
        case .uv: return "UV Layout"
        }
    }
}

struct Part: Decodable, Identifiable {
    var id: Int
    var name: String
    /// The id of its group, or nil if it isn't in one.
    var group: Int?
    var isVisible: Bool
    var faces: Int
    var points: Int
    var position: [Double]
    var rotation: [Double]
    var scale: [Double]
}

/// Parts that are kept together in the list.
struct PartGroup: Decodable, Identifiable {
    var id: Int
    var name: String
}

/// More about the active part.
struct PartDetails: Decodable {
    /// Along X, Y and Z, in metres.
    var size: [Double]
    /// How many faces have four sides.
    var fourSided: Int
    var averageQuality: Double
}

/// The grid on the floor. See engine/src/grid.rs.
struct FloorGrid: Codable {
    /// "mm", "cm", "m", "in" or "ft".
    var unit: String
    /// The gap between lines, in `unit`.
    var spacing: Double
    var linesEachSide: Int
    var isInfinite: Bool
}

struct Brush: Decodable {
    var type: String
    var size: Double
    var strength: Double
    var hardness: Double
    var smoothing: Double
    var isCarving: Bool
    var isMirrored: Bool
}

struct Cage: Decodable {
    var faces: Int
    var fourSided: Int
    var averageQuality: Double
    var qualityBars: [Int]
}

struct UvLayout: Decodable {
    var islands: [Island]
    var usedShare: Double
    var averageStretch: Double
    var seamEdges: Int
    // -1 when no island is selected.
    var selectedIsland: Int
}

struct Island: Decodable {
    var faces: Int
    var color: [Double]
}
