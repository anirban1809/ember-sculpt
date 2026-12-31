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
