import AppKit
import simd

/// What can be chosen in the View menu.
enum ThemeChoice: String, CaseIterable {
    case dark
    case light
    /// Whatever System Settings says.
    case system

    var label: String {
        switch self {
        case .dark: return "Dark"
        case .light: return "Light"
        case .system: return "Match System"
        }
    }

    /// Nil lets the app follow the system.
    var appearance: NSAppearance? {
        switch self {
        case .dark: return NSAppearance(named: .darkAqua)
        case .light: return NSAppearance(named: .aqua)
        case .system: return nil
        }
    }
}

/// The theme on screen. The engine knows the same two names.
enum ShownTheme: String {
    case dark
    case light

    init(_ appearance: NSAppearance) {
        let isDark = appearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua
        self = isDark ? .dark : .light
    }

    var other: ShownTheme {
        return self == .dark ? .light : .dark
    }

    var sceneColors: SceneColors {
        return self == .dark ? .dark : .light
    }
}

/// The colours around and on the model. web/renderer.js has the same ones.
/// The fourth number is 1 for solid colours and less for see-through ones.
struct SceneColors {
    /// The main view is brightest behind the model and darkest in its corners.
    var backgroundBright: SIMD4<Float>
    var backgroundMiddle: SIMD4<Float>
    var backgroundDark: SIMD4<Float>
    /// The side views sit in the right panel, so they have the panel's colour.
    /// It also shows in the thin gap between the UV layout and the model.
    var sideViewBackground: SIMD4<Float>
    var uvBackground: SIMD4<Float>
    /// The app's blue. A selected part gets a light wash, so its own colours
    /// still show.
    var selectedPart: SIMD4<Float>
    var selectedFaces: SIMD4<Float>
    var selectedIsland: SIMD4<Float>
    var wireShading: SIMD4<Float>
    var uvSeams: SIMD4<Float>

    static let dark = SceneColors(
        backgroundBright: SIMD4(0.435, 0.455, 0.486, 1),
        backgroundMiddle: SIMD4(0.282, 0.298, 0.325, 1),
        backgroundDark: SIMD4(0.184, 0.196, 0.216, 1),
        sideViewBackground: SIMD4(0.133, 0.141, 0.157, 1),
        uvBackground: SIMD4(0.086, 0.094, 0.106, 1),
        selectedPart: SIMD4(0.30, 0.62, 1.00, 0.25),
        selectedFaces: SIMD4(0.30, 0.62, 1.00, 0.55),
        selectedIsland: SIMD4(0.30, 0.62, 1.00, 0.45),
        wireShading: SIMD4(0.75, 0.80, 0.86, 0.7),
        uvSeams: SIMD4(0.88, 0.93, 0.98, 0.9)
    )

    static let light = SceneColors(
        backgroundBright: SIMD4(0.965, 0.970, 0.978, 1),
        backgroundMiddle: SIMD4(0.885, 0.895, 0.910, 1),
        backgroundDark: SIMD4(0.800, 0.815, 0.838, 1),
        sideViewBackground: SIMD4(0.925, 0.933, 0.945, 1),
        uvBackground: SIMD4(0.980, 0.984, 0.990, 1),
        selectedPart: SIMD4(0.10, 0.42, 0.90, 0.30),
        selectedFaces: SIMD4(0.10, 0.42, 0.90, 0.55),
        selectedIsland: SIMD4(0.10, 0.42, 0.90, 0.50),
        wireShading: SIMD4(0.20, 0.24, 0.30, 0.7),
        uvSeams: SIMD4(0.12, 0.15, 0.20, 0.9)
    )
}
