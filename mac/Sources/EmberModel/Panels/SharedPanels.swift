import SwiftUI

/// The list of parts, shown in every workspace.
struct PartsSection: View {
    @ObservedObject var model: AppModel
    @State private var renamedPart: Int?
    @State private var newName = ""

    var body: some View {
        PanelSection(title: "Parts") {
            if !model.state.hasParts {
                Note(text: "No parts yet. Add one from the Model tab.")
            }
            VStack(spacing: 0) {
                ForEach(Array(model.state.parts.enumerated()), id: \.element.id) { index, part in
                    row(index, part)
                }
            }
            .padding(.horizontal, -10)
        }
        .alert("Rename part", isPresented: isRenaming) {
            TextField("Part name", text: $newName)
            Button("Rename") {
                if let part = renamedPart, !newName.isEmpty {
                    model.run("part rename \(part) \(newName)")
                }
            }
            Button("Cancel", role: .cancel) {}
        }
    }

    private var isRenaming: Binding<Bool> {
        return Binding(get: { renamedPart != nil }, set: { isShown in
            if !isShown {
                renamedPart = nil
            }
        })
    }

    private func row(_ index: Int, _ part: Part) -> some View {
        HStack(spacing: 8) {
            Button {
                model.run("select part \(index)")
            } label: {
                HStack {
                    Text(part.name).lineLimit(1)
                    Spacer()
                    Text(formatCount(part.faces)).monospacedDigit().foregroundStyle(Theme.muted)
                }
                .contentShape(Rectangle())
            }
            Button(part.isVisible ? "Hide" : "Show") {
                model.run("part show \(index) \(part.isVisible ? 0 : 1)")
            }
            .foregroundStyle(Theme.muted)
            .frame(width: 34, alignment: .trailing)
            .accessibilityLabel("\(part.isVisible ? "Hide" : "Show") \(part.name)")
        }
        .buttonStyle(.plain)
        .padding(.horizontal, 10)
        .frame(height: 24)
        .background(index == model.state.activePart ? Theme.activeRow : Color.clear)
        .contextMenu {
            Button("Rename...") {
                newName = part.name
                renamedPart = index
            }
        }
    }
}

struct DisplaySection: View {
    @ObservedObject var model: AppModel

    var body: some View {
        PanelSection(title: "Display") {
            PanelToggle(label: "Wires on the active part", isOn: model.settings.showsWires) {
                model.settings.showsWires = $0
            }
            TwoColumns {
                PanelButton(label: "Show all") { model.run("view frame") }
                PanelButton(label: "Show active", isEnabled: model.state.hasParts) { model.run("view focus") }
            }
        }
    }
}

/// The floor grid: how far it reaches, and how far apart its lines are.
struct GridSection: View {
    @ObservedObject var model: AppModel

    /// The names match engine/src/grid.rs.
    private static let units = ["mm", "cm", "m", "in", "ft"]
    private static let mostLinesEachSide = 100.0

    var body: some View {
        let grid = model.state.grid
        PanelSection(title: "Grid") {
            PanelToggle(label: "Infinite grid", isOn: grid.isInfinite) {
                model.run("grid infinite \($0 ? 1 : 0)")
            }
            // An infinite grid has no size.
            if !grid.isInfinite {
                ValueSlider(label: "Grid size", value: Double(grid.linesEachSide),
                            range: 1...GridSection.mostLinesEachSide, step: 1,
                            format: { "\(Int($0.rounded())) each side" }) {
                    model.run("grid size \(Int($0.rounded()))")
                }
            }
            Segments(choices: GridSection.units.map { ($0, $0) }, chosen: grid.unit) {
                model.run("grid unit \($0)")
            }
            NumberField(label: "Spacing", number: grid.spacing, unit: grid.unit) {
                model.run("grid spacing \($0)")
            }
        }
    }
}

struct HistorySection: View {
    @ObservedObject var model: AppModel

    var body: some View {
        PanelSection(title: "History") {
            if model.state.history.isEmpty {
                Note(text: "Nothing changed yet.")
            }
            ForEach(model.state.history.indices, id: \.self) { index in
                Text(model.state.history[index])
            }
        }
    }
}
