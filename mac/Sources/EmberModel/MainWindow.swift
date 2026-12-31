import SwiftUI

/// The whole window: tabs on top, panels left and right, views in the middle.
struct MainWindow: View {
    @ObservedObject var model: AppModel
    @ObservedObject var shortcuts: ShortcutStore

    var body: some View {
        VStack(spacing: 1) {
            topBar
            HStack(spacing: 1) {
                sidePanel(width: 216) { tools }
                views
                sidePanel(width: 296) { workspaceSettings }
            }
            statusBar
        }
        .background(Theme.edge)
        .font(Theme.font)
        .foregroundStyle(Theme.text)
        .navigationTitle(model.state.documentName)
        .navigationSubtitle(model.hasUnsavedChanges ? "Not saved" : "")
        .preferredColorScheme(.dark)
        .frame(minWidth: 1080, minHeight: 640)
    }

    // MARK: Bars

    private var topBar: some View {
        HStack(spacing: 0) {
            ForEach(Workspace.allCases, id: \.self) { workspace in
                WorkspaceTab(workspace: workspace, isOn: model.state.workspace == workspace) {
                    model.run("workspace \(workspace.rawValue)")
                }
            }
            Theme.sliderFill.frame(width: 1).padding(.horizontal, 8)
            toolbar
            Spacer(minLength: 12)
            HStack(spacing: 4) {
                PanelButton(label: "Undo", isEnabled: model.state.canUndo) { model.run("undo") }
                PanelButton(label: "Redo", isEnabled: model.state.canRedo) { model.run("redo") }
                PanelButton(label: "Export", isEnabled: model.state.hasParts) { model.exportObj() }
            }
            .fixedSize()
            .padding(.trailing, 10)
        }
        .frame(height: 38)
        .background(Theme.bar)
    }

    @ViewBuilder
    private var toolbar: some View {
        switch model.state.workspace {
        case .model: ModelToolbar(model: model)
        case .sculpt: SculptToolbar(model: model)
        case .topology: TopologyToolbar(model: model)
        case .uv: UvToolbar(model: model)
        }
    }

    private var statusBar: some View {
        HStack {
            Text(statusHelp)
            Spacer()
            Text(statusFacts).monospacedDigit()
        }
        .lineLimit(1)
        .foregroundStyle(Theme.muted)
        .padding(.horizontal, 10)
        .frame(height: 24)
        .background(Theme.bar)
    }

    private var statusHelp: String {
        switch model.state.workspace {
        case .model:
            return "Click: select · Drag a handle: change · Drag elsewhere: orbit · Shift + right drag: pan · Scroll: zoom"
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

    private var statusFacts: String {
        let state = model.state
        var totalFaces = 0
        for part in state.parts {
            totalFaces += part.faces
        }
        var facts = ["Parts \(state.parts.count)", "Faces \(formatCount(totalFaces))"]
        if let part = state.activePartDetails {
            facts.insert(part.name, at: 0)
        }
        if state.hasSelectedFaces {
            facts.append("Selected \(formatCount(state.selectedFaceCount))")
        }
        return facts.joined(separator: " · ")
    }

    // MARK: Panels

    private func sidePanel<Content: View>(width: Double, @ViewBuilder content: () -> Content) -> some View {
        ScrollView {
            VStack(spacing: 0, content: content)
        }
        .frame(width: width)
        .background(Theme.panel)
    }

    @ViewBuilder
    private var tools: some View {
        switch model.state.workspace {
        case .model: ModelTools(model: model)
        case .sculpt: SculptTools(model: model)
        case .topology: TopologyTools(model: model)
        case .uv: UvTools(model: model)
        }
    }

    @ViewBuilder
    private var workspaceSettings: some View {
        switch model.state.workspace {
        case .model: ModelSettings(model: model)
        case .sculpt: SculptSettings(model: model)
        case .topology: TopologySettings(model: model)
        case .uv: UvSettings(model: model)
        }
    }

    // MARK: Views

    private var views: some View {
        GeometryReader { box in
            let workspace = model.state.workspace
            let regions = makeViewRegions(size: box.size, workspace: workspace, wantsSideViews: model.showsSideViews)
            ZStack(alignment: .topLeading) {
                ModelView(model: model)
                ForEach(regions.indices, id: \.self) { index in
                    if !regions[index].label.isEmpty {
                        ViewLabel(text: regions[index].label)
                            .offset(x: regions[index].frame.minX + 8, y: regions[index].frame.minY + 8)
                    }
                }
                if let main = regions.first(where: \.isMainView) {
                    mainViewExtras(main.frame, hasRoomForSideViews: canShowSideViews(size: box.size, workspace: workspace))
                }
                emptyNote(regions)
                messageBox
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomLeading)
                    .allowsHitTesting(false)
            }
            .coordinateSpace(name: SplitLine.coordinateSpace)
        }
    }

    @ViewBuilder
    private func mainViewExtras(_ frame: CGRect, hasRoomForSideViews: Bool) -> some View {
        let shadingWidth = 232.0
        let sideViewsButtonWidth = 100.0
        if model.state.compare == "split", let newCage = model.state.newCage, let oldCage = model.state.cage {
            SplitLine(
                frame: frame, share: model.settings.splitShare,
                originalFaces: oldCage.faces, projectedFaces: newCage.faces, move: model.moveSplitLine
            )
        }
        Segments(choices: Shading.allCases.map { ($0, $0.label) }, chosen: model.settings.shading) {
            model.settings.shading = $0
        }
        .frame(width: shadingWidth)
        .offset(x: frame.minX + max(110, (frame.width - shadingWidth) / 2), y: 8)
        if hasRoomForSideViews {
            PanelButton(label: model.showsSideViews ? "Hide views \u{203A}" : "\u{2039} Show views", alignment: .center) {
                model.toggleSideViews()
            }
            .frame(width: sideViewsButtonWidth)
            .help(shortcuts.label("Front, right and top views", "side-views"))
            .offset(x: frame.maxX - sideViewsButtonWidth - 8, y: 8)
        }
        NavigationBall(direction: model.viewDirection, orbit: { movement in
            model.engine.orbit(movement)
            model.redrawViews()
        }, look: { view in
            model.run("view \(view)")
        })
        .offset(x: frame.maxX - NavigationBall.size - 8, y: 42)
        if !model.state.dragDescription.isEmpty {
            ViewLabel(text: model.state.dragDescription)
                .monospacedDigit()
                .position(x: frame.midX, y: frame.maxY - 24)
        }
    }

    /// Says what to do next when there is nothing to show.
    @ViewBuilder
    private func emptyNote(_ regions: [ViewRegion]) -> some View {
        let state = model.state
        if !state.hasParts, let main = regions.first(where: \.isMainView) {
            CenteredNote(text: "This document is empty. Add a part from the Model tab, or open a file.", frame: main.frame)
        } else if state.workspace == .uv && state.uv == nil, let part = state.activePartDetails {
            CenteredNote(text: "\(part.name) has no layout yet. Press Unwrap to make one.", frame: regions[0].frame)
        }
    }

    @ViewBuilder
    private var messageBox: some View {
        if !model.message.isEmpty {
            Text(model.message)
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
                .background(Theme.field)
                .overlay(alignment: .leading) {
                    (model.isMessageAProblem ? Theme.problem : Theme.accentLight).frame(width: 3)
                }
                .frame(maxWidth: 460, alignment: .leading)
                .padding(12)
        }
    }
}

private struct WorkspaceTab: View {
    var workspace: Workspace
    var isOn: Bool
    var action: () -> Void

    var body: some View {
        Button(action: action) {
            Text(workspace.label)
                .fontWeight(isOn ? .semibold : .regular)
                .foregroundStyle(isOn ? Color.white : Theme.muted)
                .padding(.horizontal, 14)
                .frame(maxHeight: .infinity)
                .background(isOn ? Theme.control.opacity(0.7) : Color.clear)
                .overlay(alignment: .bottom) {
                    (isOn ? Theme.accentLight : Color.clear).frame(height: 2)
                }
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

struct ViewLabel: View {
    var text: String

    var body: some View {
        Text(text)
            .padding(.horizontal, 7)
            .padding(.vertical, 3)
            .background(Theme.edge.opacity(0.72))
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
            .padding(14)
            .frame(maxWidth: 270)
            .background(Theme.edge.opacity(0.86))
            .position(x: frame.midX, y: frame.midY)
            .allowsHitTesting(false)
    }
}
