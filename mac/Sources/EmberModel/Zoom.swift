import Foundation

/// How big the text and controls are. 1 is the normal size. The 3D view doesn't
/// follow this.
enum Zoom {
    static let normal = 1.0
    /// The sizes that the View menu steps through.
    static let steps = [0.8, 0.9, normal, 1.1, 1.2, 1.3, 1.4, 1.5]

    /// Only AppModel changes this. Views show the new size when they are made
    /// again, which MainWindow takes care of.
    static var current = normal

    static func nextBigger(than zoom: Double) -> Double? {
        return steps.first { $0 > zoom }
    }

    static func nextSmaller(than zoom: Double) -> Double? {
        return steps.last { $0 < zoom }
    }
}

/// A size in the window at the current zoom. Every text and control size goes
/// through this, except lines that are always one point thin.
func scaled(_ size: Double) -> Double {
    return size * Zoom.current
}
