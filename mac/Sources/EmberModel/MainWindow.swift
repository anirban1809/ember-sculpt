import SwiftUI

/// The whole window. The bars and panels are one frame, and the view of the
/// model is set into it. web/index.html has the same layout.
struct MainWindow: View {
    @ObservedObject var model: AppModel
    @ObservedObject var shortcuts: ShortcutStore
    @State private var isFullScreen = false

    /// The same at every zoom, because the window buttons are in the middle of
    /// it and macOS doesn't make those bigger.
    static let topBarHeight = 52.0
    private static var bottomBarHeight: Double { scaled(42.0) }
    private static var toolsWidth: Double { scaled(88.0) }
    private static var settingsWidth: Double { scaled(300.0) }
    /// Room for the red, yellow and green window buttons.
    private static let windowButtonsWidth = 82.0
    /// Puts the middle of each bar above and below the middle of the view.
    private static var barMiddleShift: Double { (toolsWidth - settingsWidth) / 2 }

    // A new id makes SwiftUI build a view again. Without it, many would keep
    // their old size after a zoom. The view of the model isn't rebuilt.
    var body: some View {
        VStack(spacing: 0) {
            topBar.id(model.zoom)
            HStack(spacing: 0) {
                toolRail.id(model.zoom)
                views.clipShape(RoundedRectangle(cornerRadius: Theme.viewCornerRadius))
                SidePanel(model: model).frame(width: MainWindow.settingsWidth).id(model.zoom)
            }
            .overlayPreferenceValue(FacesGroupPlace.self, faceTools)
            bottomBar.id(model.zoom)
        }
        .background(Theme.frame)
        .environment(\.isBehindDialog, model.isDialogOpen)
        .overlay { Dialogs(model: model).id(model.zoom) }
        .overlay { MenuLayer(menus: model.menus, shortcuts: shortcuts) }
        .coordinateSpace(name: MenuState.windowSpace)
        .controlSize(controlSize)
        .ignoresSafeArea()
        .font(Theme.font)
        .foregroundStyle(Theme.text)
        .navigationTitle(model.state.documentName)
        .tint(Theme.accent)
        .frame(minWidth: 1100, minHeight: 640)
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.willEnterFullScreenNotification)) { _ in
            isFullScreen = true
        }
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.willExitFullScreenNotification)) { _ in
            isFullScreen = false
        }
    }

    /// macOS draws checkboxes and radio buttons in a few fixed sizes.
    private var controlSize: ControlSize {
        if model.zoom < 0.9 {
            return .small
        }
        return model.zoom >= 1.3 ? .large : .regular
    }

    // MARK: Bars

    private var topBar: some View {
        BarLayout(middleShift: MainWindow.barMiddleShift, makesRoomOnLeft: true) {
            // Large text in a small window leaves no room for the menus side by side.
            ViewThatFits(in: .horizontal) {
                MenuBar(menus: model.menus)
                allMenusButton
            }
            .padding(.leading, isFullScreen ? 0 : MainWindow.windowButtonsWidth)
            Segments(choices: Workspace.allCases.map { ($0, $0.label) }, chosen: model.state.workspace) {
                model.run("workspace \($0.rawValue)")
            }
            HStack(spacing: scaled(4)) {
                documentTitle.padding(.trailing, scaled(8))
                IconButton(shortcuts: shortcuts, icon: "turn-left", label: "Undo", actionId: "undo",
                           isEnabled: model.state.canUndo) { model.run("undo") }
                    .frame(width: scaled(30))
                IconButton(shortcuts: shortcuts, icon: "turn-right", label: "Redo", actionId: "redo",
                           isEnabled: model.state.canRedo) { model.run("redo") }
                    .frame(width: scaled(30))
                // A sun in the dark theme, and a moon in the light one.
                IconButton(shortcuts: shortcuts, icon: "theme-\(model.shownTheme.other.rawValue)",
                           label: "Switch to the \(model.shownTheme.other.rawValue) theme",
                           actionId: "theme") { model.toggleTheme() }
                    .frame(width: scaled(30))
                PanelButton(label: "Export", isOn: true, isEnabled: model.state.hasParts) { model.openExportWindow() }
                    .frame(width: scaled(72))
                    .padding(.leading, scaled(8))
            }
        }
        .padding(.horizontal, scaled(12))
        .frame(height: MainWindow.topBarHeight)
    }

    /// One button with all menus inside its own menu.
    private var allMenusButton: some View {
        let style = FlatButtonStyle(restingColor: .clear, sidePadding: 0)
        return MenuButton(menus: model.menus, style: style, rows: { model.allMenus }) {
            Icon(name: "menu")
        }
        .frame(width: scaled(30))
        .help("Menu")
        .accessibilityLabel("Menu")
    }

    private var documentTitle: some View {
        HStack(spacing: scaled(12)) {
            if model.hasUnsavedChanges {
                Text("Not saved").foregroundStyle(Theme.muted)
            }
            Text(model.state.documentName).font(Theme.font.size(scaled(14))).layoutPriority(1)
        }
        .lineLimit(1)
    }

    private var bottomBar: some View {
        BarLayout(middleShift: MainWindow.barMiddleShift) {
            Text(statusHelp).foregroundStyle(Theme.muted)
            ViewOptions(model: model, shortcuts: shortcuts)
            Text(statusFacts).foregroundStyle(Theme.muted)
        }
        .lineLimit(1)
        .padding(.horizontal, scaled(16))
        .frame(height: MainWindow.bottomBarHeight)
    }

    private var statusHelp: String {
        switch model.state.workspace {
        case .model:
            return "Click: select · Drag: orbit · Shift + right drag: pan · Scroll: zoom"
        case .sculpt:
            let help = "Drag: sculpt · Control: carve · Shift: smooth · Drag empty space: orbit"
            let smaller = shortcuts.text(for: "brush-smaller")
            let bigger = shortcuts.text(for: "brush-bigger")
            if smaller.isEmpty || bigger.isEmpty {
                return help
            }
            return "\(help) · \(smaller) and \(bigger): brush size"
        case .topology:
            return "Drag: orbit · Shift + right drag: pan · Scroll: zoom"
        case .uv:
            return "Drag an island: move it · Drag empty space: pan · Scroll: zoom"
        }
    }

    /// How well the faces of the active part are shaped.
    private var statusFacts: String {
        guard let part = model.state.activePartDetails, let details = model.state.activeDetails else {
            return ""
        }
        var fourSided = "all four-sided"
        if details.fourSided < part.faces {
            // Rounded down, so that it never says 100% when some faces differ.
            fourSided = "\(details.fourSided * 100 / part.faces)% four-sided"
        }
        return "Quality \(String(format: "%.2f", details.averageQuality)), \(fourSided)"
    }

    // MARK: Tools

    private var toolRail: some View {
        ScrollView(showsIndicators: false) {
            VStack(alignment: .leading, spacing: 0) {
                switch model.state.workspace {
                case .model: ModelTools(model: model)
                case .sculpt: SculptTools(model: model)
                case .topology: TopologyTools(model: model)
                case .uv: UvTools(model: model)
                }
            }
            .padding(.horizontal, scaled(10))
        }
        .frame(width: MainWindow.toolsWidth)
    }

    /// Opens beside the Faces group while there are faces selected.
    private func faceTools(beside group: Anchor<CGRect>?) -> some View {
        GeometryReader { box in
            if let group, model.state.hasSelectedFaces {
                FaceTools(model: model, shortcuts: shortcuts)
                    .id(model.zoom)
                    .offset(x: MainWindow.toolsWidth, y: max(0, box[group].minY))
            }
        }
    }

    // MARK: Views

    private var views: some View {
        GeometryReader { box in
            let regions = makeViewRegions(size: box.size, workspace: model.state.workspace)
            ZStack(alignment: .topLeading) {
                ModelView(model: model)
                Group {
                    if let main = regions.first(where: \.isMainView) {
                        mainViewExtras(main.frame)
                    }
                    emptyNote(regions)
                    messageBox
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomLeading)
                        .allowsHitTesting(false)
                    if model.isModelOverView {
                        dropHint
                    }
                }
                .id(model.zoom)
            }
            .coordinateSpace(name: SplitLine.coordinateSpace)
        }
    }

    @ViewBuilder
    private func mainViewExtras(_ frame: CGRect) -> some View {
        if model.state.compare == "split", let newCage = model.state.newCage, let oldCage = model.state.cage {
            SplitLine(
                frame: frame, share: model.settings.splitShare,
                originalFaces: oldCage.faces, projectedFaces: newCage.faces, move: model.moveSplitLine
            )
        }
        NavigationBall(direction: model.viewDirection, orbit: { movement in
            model.engine.orbit(movement)
            model.redrawViews()
        }, look: { view in
            model.run("view \(view)")
        })
        .offset(x: frame.maxX - NavigationBall.size - scaled(8), y: scaled(8))
        DragLabel(readout: model.dragReadout)
            .position(x: frame.midX, y: frame.maxY - scaled(24))
    }

    /// Says what to do next when there is nothing to show.
    @ViewBuilder
    private func emptyNote(_ regions: [ViewRegion]) -> some View {
        let state = model.state
        if !state.hasParts, let main = regions.first(where: \.isMainView) {
            CenteredNote(text: "This document is empty. Add a part from the Model tab, open a file, or drop a 3D file here.", frame: main.frame)
        } else if state.workspace == .uv && state.uv == nil, let part = state.activePartDetails {
            CenteredNote(text: "\(part.name) has no layout yet. Press Unwrap to make one.", frame: regions[0].frame)
        }
    }

    /// Shows that letting go of the dragged file will add it.
    private var dropHint: some View {
        RoundedRectangle(cornerRadius: Theme.viewCornerRadius)
            .strokeBorder(Theme.accent, lineWidth: 2)
            .overlay(alignment: .top) {
                ViewLabel(text: "Drop to add to Parts").padding(.top, scaled(12))
            }
            .allowsHitTesting(false)
    }

    @ViewBuilder
    private var messageBox: some View {
        if !model.message.isEmpty {
            Text(model.message)
                .padding(.horizontal, scaled(12))
                .padding(.vertical, scaled(8))
                .background(Theme.frame)
                .clipShape(RoundedRectangle(cornerRadius: Theme.cornerRadius))
                .overlay {
                    if model.isMessageAProblem {
                        RoundedRectangle(cornerRadius: Theme.cornerRadius).strokeBorder(Theme.problem)
                    }
                }
                .frame(maxWidth: scaled(460), alignment: .leading)
                .padding(scaled(12))
        }
    }
}

private extension Font {
    /// The app's normal font in another size.
    func size(_ points: Double) -> Font {
        return Font.custom("AvenirNext-Medium", fixedSize: points)
    }
}

/// Places three things in a bar: one at each end, and one around the middle.
private struct BarLayout: Layout {
    /// How far the middle one is from the middle of the bar.
    var middleShift: Double
    /// Moves the middle one to the right when the left one needs the space.
    var makesRoomOnLeft = false

    private let gap = scaled(12.0)

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        return proposal.replacingUnspecifiedDimensions()
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let middleWidth = subviews[1].sizeThatFits(.unspecified).width
        let wantedLeft = bounds.midX + middleShift - middleWidth / 2
        // With big text in a small window, it would start outside the bar.
        var middleLeft = max(wantedLeft, bounds.minX)
        if makesRoomOnLeft {
            let leftEnd = bounds.minX + subviews[0].sizeThatFits(.unspecified).width
            let smallestRight = subviews[2].sizeThatFits(ProposedViewSize(width: 0, height: bounds.height)).width
            let mostLeft = bounds.maxX - smallestRight - gap - middleWidth
            if leftEnd + gap <= mostLeft {
                middleLeft = max(middleLeft, leftEnd + gap)
            }
        }
        let middleRight = middleLeft + middleWidth
        let leftWidth = max(middleLeft - gap - bounds.minX, 0)
        let rightWidth = max(bounds.maxX - middleRight - gap, 0)
        subviews[0].place(
            at: CGPoint(x: bounds.minX, y: bounds.midY), anchor: .leading,
            proposal: ProposedViewSize(width: leftWidth, height: bounds.height)
        )
        subviews[1].place(at: CGPoint(x: middleLeft, y: bounds.midY), anchor: .leading, proposal: .unspecified)
        subviews[2].place(
            at: CGPoint(x: bounds.maxX, y: bounds.midY), anchor: .trailing,
            proposal: ProposedViewSize(width: rightWidth, height: bounds.height)
        )
    }
}

/// How the model is shown, in the bottom bar.
private struct ViewOptions: View {
    @ObservedObject var model: AppModel
    @ObservedObject var shortcuts: ShortcutStore

    var body: some View {
        HStack(spacing: scaled(2)) {
            Segments(choices: Shading.allCases.map { ($0, $0.label) }, chosen: model.settings.shading) {
                model.settings.shading = $0
            }
            Theme.strongLine.frame(width: 1, height: scaled(18)).padding(.horizontal, scaled(8))
            option("Wires", isOn: model.settings.showsWires) { model.settings.showsWires.toggle() }
                .help("Show the edges of the active part")
            option("Infinite grid", isOn: model.state.grid.isInfinite) { model.run("grid infinite toggle") }
            option("Show all", actionId: "view-frame") { model.run("view frame") }
            option("Show active", actionId: "view-focus") { model.run("view focus") }
                .disabled(!model.state.hasParts)
        }
        .fixedSize()
    }

    private func option(
        _ label: String, actionId: String = "", isOn: Bool = false, action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            HStack(spacing: scaled(7)) {
                Text(label)
                if !actionId.isEmpty {
                    Text(shortcuts.text(for: actionId)).font(Theme.smallFont).foregroundStyle(Theme.muted)
                }
            }
        }
        .buttonStyle(FlatButtonStyle(restingColor: isOn ? Theme.softHover : .clear))
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

struct ViewLabel: View {
    var text: String

    var body: some View {
        Text(text)
            .padding(.horizontal, scaled(9))
            .padding(.vertical, scaled(4))
            .background(Theme.frame)
            .clipShape(RoundedRectangle(cornerRadius: Theme.cornerRadius))
            .lineLimit(1)
            .allowsHitTesting(false)
    }
}

private struct CenteredNote: View {
    var text: String
    var frame: CGRect

    var body: some View {
        Text(text)
            .multilineTextAlignment(.center)
            .padding(.horizontal, scaled(16))
            .padding(.vertical, scaled(12))
            .frame(maxWidth: min(scaled(280), frame.width - scaled(24)))
            .background(Theme.frame)
            .clipShape(RoundedRectangle(cornerRadius: Theme.cornerRadius))
            .position(x: frame.midX, y: frame.midY)
            .allowsHitTesting(false)
    }
}
