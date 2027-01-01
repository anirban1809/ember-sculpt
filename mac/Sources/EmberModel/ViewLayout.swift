import Foundation

/// One of the views on screen. Places are measured from the top left.
struct ViewRegion {
    enum Kind {
        case uvLayout
        case scene
    }

    var kind: Kind
    /// 0 is the main view, 1 is front, 2 is right, 3 is top.
    var view: Int
    var frame: CGRect

    var isMainView: Bool {
        return kind == .scene && view == 0
    }
}

/// The front, right and top views in the right panel.
enum SideView: Int, CaseIterable {
    case front = 1
    case right = 2
    case top = 3

    var label: String {
        switch self {
        case .front: return "Front"
        case .right: return "Right"
        case .top: return "Top"
        }
    }

    static var gap: Double { scaled(4) }
}

/// Decides which views are in the middle of the window and where they go.
func makeViewRegions(size: CGSize, workspace: Workspace) -> [ViewRegion] {
    let uvShare = 0.56
    let gap = 1.0

    if workspace != .uv {
        return [ViewRegion(kind: .scene, view: 0, frame: CGRect(origin: .zero, size: size))]
    }
    let uvWidth = (size.width * uvShare).rounded()
    let sceneWidth = max(size.width - uvWidth - gap, 1)
    return [
        ViewRegion(kind: .uvLayout, view: 0, frame: CGRect(x: 0, y: 0, width: uvWidth, height: size.height)),
        ViewRegion(kind: .scene, view: 0, frame: CGRect(x: uvWidth + gap, y: 0, width: sceneWidth, height: size.height)),
    ]
}

/// Puts the side views next to each other in equal columns.
func makeSideViewRegions(size: CGSize) -> [ViewRegion] {
    let count = Double(SideView.allCases.count)
    let width = (size.width - SideView.gap * (count - 1)) / count
    return SideView.allCases.enumerated().map { place, side in
        let left = Double(place) * (width + SideView.gap)
        return ViewRegion(kind: .scene, view: side.rawValue, frame: CGRect(x: left, y: 0, width: width, height: size.height))
    }
}
