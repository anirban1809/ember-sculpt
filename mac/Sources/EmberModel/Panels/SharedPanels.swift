import SwiftUI

/// The right panel: the list of parts, and below it the settings of the workspace.
struct SidePanel: View {
    @ObservedObject var model: AppModel
    /// How tall the settings would be if there were room for all of them.
    @State private var settingsHeight = 0.0
    /// The height someone gave the list by dragging its handle, or 0 for none.
    @AppStorage("partsListHeight") private var chosenListHeight = 0.0

    private static var smallestListHeight: Double { scaled(190.0) }
    private static var smallestSettingsHeight: Double { scaled(120.0) }
    private static let coordinateSpace = "side panel"

    var body: some View {
        GeometryReader { box in
            VStack(spacing: 0) {
                PartsSection(model: model, list: model.partsList)
                    .frame(height: listHeight(in: box.size.height) - PanelGrip.height)
                PanelGrip(coordinateSpace: SidePanel.coordinateSpace, resize: { chosenListHeight = $0 }, reset: { chosenListHeight = 0 })
                ScrollView {
                    VStack(spacing: 0) {
                        settings
                    }
                    .padding(.horizontal, scaled(16))
                    .background(GeometryReader { content in
                        Color.clear.preference(key: SettingsHeight.self, value: content.size.height)
                    })
                }
                .onPreferenceChange(SettingsHeight.self) { settingsHeight = $0 }
            }
            .frame(width: box.size.width)
        }
        .coordinateSpace(name: SidePanel.coordinateSpace)
    }

    /// The settings get the room they need, and the list gets the rest.
    private func listHeight(in panelHeight: Double) -> Double {
        var wanted = panelHeight - settingsHeight
        if chosenListHeight > 0 {
            wanted = min(chosenListHeight, panelHeight - SidePanel.smallestSettingsHeight)
        }
        return max(wanted, SidePanel.smallestListHeight)
    }

    @ViewBuilder
    private var settings: some View {
        switch model.state.workspace {
        case .model: ModelSettings(model: model)
        case .sculpt: SculptSettings(model: model)
        case .topology: TopologySettings(model: model)
        case .uv: UvSettings(model: model)
        }
    }
}

private struct SettingsHeight: PreferenceKey {
    static let defaultValue = 0.0

    static func reduce(value: inout Double, nextValue: () -> Double) {
        value = max(value, nextValue())
    }
}

/// The handle below the list. Drag it to make the list taller or shorter, or
/// double-click it to go back to the normal height.
private struct PanelGrip: View {
    static var height: Double { scaled(11.0) }

    var coordinateSpace: String
    /// Given the new height of everything above the bottom of the handle.
    var resize: (Double) -> Void
    var reset: () -> Void
    @State private var isHovered = false

    var body: some View {
        Capsule()
            .fill(isHovered ? Theme.accent : Theme.grip)
            .frame(width: scaled(28), height: scaled(3))
            .frame(maxWidth: .infinity, minHeight: PanelGrip.height, maxHeight: PanelGrip.height)
            .contentShape(Rectangle())
            .onHover { isInside in
                isHovered = isInside
                let cursor = isInside ? NSCursor.resizeUpDown : NSCursor.arrow
                cursor.set()
            }
            .onTapGesture(count: 2, perform: reset)
            .gesture(DragGesture(minimumDistance: 2, coordinateSpace: .named(coordinateSpace)).onChanged { drag in
                resize(max(drag.location.y + PanelGrip.height / 2, 1))
            })
            .help("Drag to resize. Double-click to reset.")
    }
}

// MARK: Sections that several workspaces use

/// The floor grid: how far it reaches, and how far apart its lines are.
struct GridSection: View {
    @ObservedObject var model: AppModel

    var body: some View {
        PanelSection(title: "Grid") {
            DialRow { GridDials(model: model) }
            GridUnitRow(model: model)
        }
    }
}

struct GridDials: View {
    @ObservedObject var model: AppModel

    private static let mostLinesEachSide = 100.0
    /// The spacings that the dial stops at. Any other number can be typed.
    private static let spacings = [
        0.001, 0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1, 2, 5, 10, 20, 50, 100, 200, 500, 1000,
    ]

    /// The place in `spacings` of the one closest to the grid's spacing.
    private var nearestSpacing: Int {
        let spacing = model.state.grid.spacing
        var nearest = 0
        for index in GridDials.spacings.indices {
            let distance = abs(GridDials.spacings[index] - spacing)
            if distance < abs(GridDials.spacings[nearest] - spacing) {
                nearest = index
            }
        }
        return nearest
    }

    var body: some View {
        let grid = model.state.grid
        // An infinite grid has no size.
        Dial(label: "Grid lines", value: Double(grid.linesEachSide), range: 1...GridDials.mostLinesEachSide, step: 1,
             isEnabled: !grid.isInfinite) { model.run("grid size \(Int($0))") }
        Dial(label: "Grid spacing", value: Double(nearestSpacing), range: 0...Double(GridDials.spacings.count - 1), step: 1,
             format: { _ in "\(String(format: "%g", grid.spacing)) \(grid.unit)" },
             typedNumber: grid.spacing, changeTyped: { model.run("grid spacing \($0)") }) {
            model.run("grid spacing \(GridDials.spacings[Int($0)])")
        }
    }
}

struct GridUnitRow: View {
    @ObservedObject var model: AppModel

    /// The names match engine/src/grid.rs.
    static let units = ["mm", "cm", "m", "in", "ft"]

    var body: some View {
        LabelledRow(label: "Grid unit") {
            HStack(spacing: scaled(12)) {
                ForEach(GridUnitRow.units, id: \.self) { unit in
                    let isOn = model.state.grid.unit == unit
                    WordButton(label: unit, color: isOn ? Theme.accent : Theme.muted,
                               hoverColor: isOn ? Theme.accent : Theme.text) { model.run("grid unit \(unit)") }
                        .accessibilityAddTraits(isOn ? .isSelected : [])
                }
            }
        }
    }
}

/// One line with the last change. Clicking it lists the changes before it.
struct HistorySection: View {
    @ObservedObject var model: AppModel
    @State private var isOpen = false

    private var summary: String {
        let state = model.state
        guard let latest = state.history.first else {
            return "Nothing changed yet"
        }
        let steps = state.stepCount == 1 ? "1 step" : "\(state.stepCount) steps"
        return "\(latest), \(steps)"
    }

    var body: some View {
        VStack(alignment: .leading, spacing: scaled(6)) {
            Button {
                isOpen.toggle()
            } label: {
                SectionTitle(title: "History") {
                    HStack(spacing: scaled(8)) {
                        Text(summary).lineLimit(1)
                        Icon(name: isOpen ? "arrow-down" : "arrow-right", size: scaled(14))
                    }
                    .foregroundStyle(Theme.muted)
                    // Gets the room it needs before the title does.
                    .layoutPriority(1)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .help(isOpen ? "Hide earlier changes" : "Show earlier changes")
            if isOpen && !model.state.history.isEmpty {
                VStack(alignment: .leading, spacing: scaled(4)) {
                    ForEach(model.state.history.indices, id: \.self) { index in
                        Text(model.state.history[index]).foregroundStyle(Theme.secondary)
                    }
                }
            }
        }
        .sectionFrame()
    }
}
