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
    var label: String
    var frame: CGRect

    var isMainView: Bool {
        return kind == .scene && view == 0
    }
}

/// True when there is enough room for the front, right and top views.
func canShowSideViews(size: CGSize, workspace: Workspace) -> Bool {
    // Below this width they would squeeze the main view too much.
    let narrowestWithSideViews = 760.0
    return workspace != .uv && size.width >= narrowestWithSideViews
}

/// Decides which views are on screen and where they go.
func makeViewRegions(size: CGSize, workspace: Workspace, wantsSideViews: Bool) -> [ViewRegion] {
    let uvShare = 0.56
    let sideViewWidth = 230.0
    let gap = 1.0

    if workspace == .uv {
        let uvWidth = (size.width * uvShare).rounded()
        let sceneWidth = max(size.width - uvWidth - gap, 1)
        return [
            ViewRegion(kind: .uvLayout, view: 0, label: "Layout",
                       frame: CGRect(x: 0, y: 0, width: uvWidth, height: size.height)),
            ViewRegion(kind: .scene, view: 0, label: "",
                       frame: CGRect(x: uvWidth + gap, y: 0, width: sceneWidth, height: size.height)),
        ]
    }

    let showsSideViews = wantsSideViews && canShowSideViews(size: size, workspace: workspace)
    var mainWidth = size.width
    if showsSideViews {
        mainWidth = size.width - sideViewWidth - gap
    }
    var regions = [
        ViewRegion(kind: .scene, view: 0, label: "Perspective",
                   frame: CGRect(x: 0, y: 0, width: mainWidth, height: size.height)),
    ]
    if showsSideViews {
        let names = ["Front", "Right", "Top"]
        let sideHeight = size.height / Double(names.count)
        for (index, name) in names.enumerated() {
            let top = (sideHeight * Double(index)).rounded()
            let bottom = (sideHeight * Double(index + 1)).rounded()
            regions.append(ViewRegion(
                kind: .scene, view: index + 1, label: name,
                frame: CGRect(x: mainWidth + gap, y: top, width: sideViewWidth, height: bottom - top - gap)
            ))
        }
    }
    return regions
}
