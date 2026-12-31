import SwiftUI

struct ModelToolbar: View {
    @ObservedObject var model: AppModel

    var body: some View {
        HStack(spacing: 8) {
            ValueSlider(label: "Extrude", value: model.settings.extrudeDistance, range: -0.5...0.5, step: 0.01,
                        format: { String(format: "%.2f", $0) }) { model.settings.extrudeDistance = $0 }
            ValueSlider(label: "Inset", value: model.settings.insetAmount, range: 0.005...0.2, step: 0.005,
                        format: { String(format: "%.3f", $0) }) { model.settings.insetAmount = $0 }
            ValueSlider(label: "Copies", value: model.settings.copyCount, range: 2...72, step: 1) {
                model.settings.copyCount = $0
            }
            ValueSlider(label: "Combine detail", value: model.settings.combineDetail, range: 64...256, step: 8) {
                model.settings.combineDetail = $0
            }
        }
        .frame(maxWidth: 600)
    }
}

struct ModelTools: View {
    @ObservedObject var model: AppModel

    private let tools = ["select", "move", "rotate", "scale"]
    private let shapes = ["box", "sphere", "cylinder", "cone", "torus", "plane"]

    var body: some View {
        let hasParts = model.state.hasParts
        let hasFaces = model.state.hasSelectedFaces

        PanelSection(title: "Select") {
            Segments(choices: [("part", "Part"), ("face", "Face")],
                     chosen: model.state.isSelectingFaces ? "face" : "part") {
                model.run("select mode \($0)")
            }
            TwoColumns {
                PanelButton(label: "All", isEnabled: hasParts) { model.run("select all") }
                PanelButton(label: "None", isEnabled: hasParts) { model.run("select none") }
                PanelButton(label: "Grow", isEnabled: hasFaces) { model.run("select grow") }
                PanelButton(label: "Invert", isEnabled: hasParts) { model.run("select invert") }
            }
        }
        PanelSection(title: "Transform") {
            TwoColumns {
                ForEach(tools, id: \.self) { tool in
                    PanelButton(label: tool.capitalized, isOn: model.state.tool == tool) { model.run("tool \(tool)") }
                        .help(model.shortcuts.label(tool.capitalized, "tool-\(tool)"))
                }
            }
            Segments(choices: [("global", "Global"), ("local", "Local")], chosen: model.state.axes) {
                model.run("axes \($0)")
            }
            Note(text: "Hold Control while dragging a handle to move in even steps.")
        }
        PanelSection(title: "Add part") {
            TwoColumns {
                ForEach(shapes, id: \.self) { shape in
                    PanelButton(label: shape.capitalized) { model.run("part add \(shape)") }
                }
            }
        }
        PanelSection(title: "Build faces") {
            TwoColumns {
                PanelButton(label: "Extrude", isEnabled: hasFaces) {
                    model.run("face extrude \(model.settings.extrudeDistance)")
                }
                PanelButton(label: "Inset", isEnabled: hasFaces) {
                    model.run("face inset \(model.settings.insetAmount)")
                }
                PanelButton(label: "Delete", isEnabled: hasFaces) { model.run("face delete") }
                PanelButton(label: "Subdivide", isEnabled: hasParts) { model.run("mesh subdivide") }
                PanelButton(label: "Relax", isEnabled: hasParts) { model.run("mesh relax") }
                PanelButton(label: "Mirror", isEnabled: hasParts) { model.run("mesh mirror") }
            }
        }
        combineSection
        repeatSection
    }

    /// The place of a part in the list, or nil if it was deleted or is active.
    private func findOtherPart(_ id: Int?) -> Int? {
        let index = model.state.parts.firstIndex { $0.id == id }
        return index == model.state.activePart ? nil : index
    }

    private var combineSection: some View {
        let otherPart = findOtherPart(model.settings.otherPartId)
        return PanelSection(title: "Combine with") {
            PartPicker(model: model, emptyLabel: "Choose a part", chosenId: $model.settings.otherPartId)
            TwoColumns {
                ForEach(["join", "cut", "overlap"], id: \.self) { how in
                    PanelButton(label: how.capitalized, isEnabled: otherPart != nil) {
                        if let otherPart {
                            model.run("combine \(how) \(otherPart) \(Int(model.settings.combineDetail))")
                        }
                    }
                }
            }
        }
    }

    private var repeatSection: some View {
        PanelSection(title: "Repeat around") {
            PartPicker(model: model, emptyLabel: "Scene middle", chosenId: $model.settings.repeatCenterId)
            PanelButton(label: "Repeat", isEnabled: model.state.hasParts, alignment: .center) {
                var center = "scene"
                if let part = findOtherPart(model.settings.repeatCenterId) {
                    center = String(part)
                }
                model.run("repeat \(Int(model.settings.copyCount)) \(center)")
            }
        }
    }
}

/// A drop-down list of every part except the active one.
private struct PartPicker: View {
    @ObservedObject var model: AppModel
    var emptyLabel: String
    @Binding var chosenId: Int?

    private var otherParts: [Part] {
        let activeId = model.state.activePartDetails?.id
        return model.state.parts.filter { $0.id != activeId }
    }

    var body: some View {
        // A deleted part shows as nothing chosen.
        let shownId = Binding<Int?>(
            get: { otherParts.contains { $0.id == chosenId } ? chosenId : nil },
            set: { chosenId = $0 }
        )
        Picker(emptyLabel, selection: shownId) {
            Text(emptyLabel).tag(Int?.none)
            ForEach(otherParts) { part in
                Text(part.name).tag(Int?.some(part.id))
            }
        }
        .labelsHidden()
        .frame(maxWidth: .infinity)
    }
}

struct ModelSettings: View {
    @ObservedObject var model: AppModel

    var body: some View {
        let part = model.state.activePartDetails
        PartsSection(model: model)
        PanelSection(title: "Transform") {
            NumberRow(label: "Position", numbers: part?.position) { place("position", $0) }
            NumberRow(label: "Rotation", numbers: part?.rotation) { place("rotation", $0) }
            NumberRow(label: "Scale", numbers: part?.scale) { place("scale", $0) }
        }
        PanelSection(title: "Part") {
            TwoColumns {
                PanelButton(label: "Duplicate", isEnabled: part != nil) { model.run("part duplicate") }
                PanelButton(label: "Delete", isEnabled: part != nil) { model.run("part delete") }
            }
        }
        DisplaySection(model: model)
        GridSection(model: model)
        HistorySection(model: model)
    }

    private func place(_ name: String, _ numbers: [Double]) {
        model.run("place \(name) \(numbers[0]) \(numbers[1]) \(numbers[2])")
    }
}
