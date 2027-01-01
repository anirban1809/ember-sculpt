import SwiftUI

/// The place of a part in the list, or nil if it was deleted or is active.
@MainActor
private func findOtherPart(_ id: Int?, in model: AppModel) -> Int? {
    let index = model.state.parts.firstIndex { $0.id == id }
    return index == model.state.activePart ? nil : index
}

/// Where the Faces group is, so that the tools for selected faces can open beside it.
struct FacesGroupPlace: PreferenceKey {
    static let defaultValue: Anchor<CGRect>? = nil

    static func reduce(value: inout Anchor<CGRect>?, nextValue: () -> Anchor<CGRect>?) {
        value = value ?? nextValue()
    }
}

struct ModelTools: View {
    @ObservedObject var model: AppModel

    private let tools = ["select", "move", "rotate", "scale"]
    private let shapes = ["box", "sphere", "cylinder", "cone", "torus", "plane"]

    var body: some View {
        let hasParts = model.state.hasParts
        let hasFaces = model.state.hasSelectedFaces

        ToolGroup(title: "Pick") {
            tool("select-parts", "Parts", "select-mode", "select mode part", isOn: !model.state.isSelectingFaces)
            tool("select-faces", "Faces", "select-mode", "select mode face", isOn: model.state.isSelectingFaces)
        }
        ToolGroup(title: "Transform") {
            ForEach(tools, id: \.self) { name in
                tool(name, name.capitalized, "tool-\(name)", "tool \(name)", isOn: model.state.tool == name)
            }
        }
        ToolGroup(title: "Faces") {
            tool("extrude", "Extrude faces", "face-extrude", "face extrude \(model.settings.extrudeDistance)", isEnabled: hasFaces)
            tool("inset", "Inset faces", "face-inset", "face inset \(model.settings.insetAmount)", isEnabled: hasFaces)
            tool("delete", "Delete faces", "face-delete", "face delete", isEnabled: hasFaces)
        }
        .anchorPreference(key: FacesGroupPlace.self, value: .bounds) { $0 }
        ToolGroup(title: "Handles") {
            tool("axes-global", "Line up with the scene", "axes-toggle", "axes global", isOn: model.state.axes == "global")
            tool("axes-local", "Line up with the part", "axes-toggle", "axes local", isOn: model.state.axes == "local")
        }
        ToolGroup(title: "Selection") {
            tool("select-all", "Select all faces", "select-all", "select all", isEnabled: hasParts)
            tool("select-none", "Select none", "select-none", "select none", isEnabled: hasParts)
            tool("select-grow", "Grow selection", "select-grow", "select grow", isEnabled: hasFaces)
            tool("select-invert", "Invert selection", "select-invert", "select invert", isEnabled: hasParts)
        }
        ToolGroup(title: "Whole part") {
            tool("subdivide", "Subdivide", "mesh-subdivide", "mesh subdivide", isEnabled: hasParts)
            tool("relax", "Relax", "mesh-relax", "mesh relax", isEnabled: hasParts)
            tool("mirror", "Mirror", "mesh-mirror", "mesh mirror", isEnabled: hasParts)
            tool("repeat", "Repeat around", "", repeatCommand, isEnabled: hasParts)
        }
        combineGroup
        ToolGroup(title: "Add part") {
            ForEach(shapes, id: \.self) { shape in
                tool(shape, shape.capitalized, "", "part add \(shape)")
            }
        }
    }

    /// A button that runs an engine command.
    private func tool(
        _ icon: String, _ label: String, _ actionId: String, _ command: String, isOn: Bool = false, isEnabled: Bool = true
    ) -> some View {
        IconButton(shortcuts: model.shortcuts, icon: icon, label: label, actionId: actionId, isOn: isOn, isEnabled: isEnabled) {
            model.run(command)
        }
    }

    private var repeatCommand: String {
        var center = "scene"
        if let part = findOtherPart(model.settings.repeatCenterId, in: model) {
            center = String(part)
        }
        return "repeat \(Int(model.settings.copyCount)) \(center)"
    }

    private var combineGroup: some View {
        let otherPart = findOtherPart(model.settings.otherPartId, in: model)
        return ToolGroup(title: "Combine") {
            ForEach(["join", "cut", "overlap"], id: \.self) { how in
                IconButton(shortcuts: model.shortcuts, icon: how, label: how.capitalized, isEnabled: otherPart != nil) {
                    if let otherPart {
                        model.run("combine \(how) \(otherPart) \(Int(model.settings.combineDetail))")
                    }
                }
            }
        }
    }
}

/// The tools for selected faces. They look like a part of the frame that
/// reaches over the view.
struct FaceTools: View {
    @ObservedObject var model: AppModel
    @ObservedObject var shortcuts: ShortcutStore

    var body: some View {
        let count = model.state.selectedFaceCount
        VStack(alignment: .leading, spacing: 0) {
            SectionTitle(title: "\(formatCount(count)) \(count == 1 ? "face" : "faces")") {
                WordButton(label: "Grow") { model.run("select grow") }
                WordButton(label: "Invert") { model.run("select invert") }
                WordButton(label: "Delete") { model.run("face delete") }
            }
            .padding(.bottom, scaled(3))
            ValueSlider(label: "Extrude", value: model.settings.extrudeDistance, range: -0.5...0.5, step: 0.01,
                        format: { String(format: "%.2f", $0) }, hint: shortcuts.text(for: "face-extrude")) {
                model.settings.extrudeDistance = $0
            }
            ValueSlider(label: "Inset", value: model.settings.insetAmount, range: 0.005...0.2, step: 0.005,
                        format: { String(format: "%.3f", $0) }, hint: shortcuts.text(for: "face-inset")) {
                model.settings.insetAmount = $0
            }
        }
        .padding(EdgeInsets(top: scaled(10), leading: scaled(10), bottom: scaled(9), trailing: scaled(14)))
        .frame(width: scaled(296))
        .background(FaceToolsShape().fill(Theme.frame))
    }
}

/// A box with round corners on the right. On the left, where it joins the
/// frame, its corners curve outward above and below it.
private struct FaceToolsShape: Shape {
    func path(in box: CGRect) -> Path {
        let radius = Theme.viewCornerRadius
        let corner = { (x: Double, y: Double) in CGPoint(x: x, y: y) }
        var path = Path()
        path.move(to: corner(box.minX, box.minY - radius))
        path.addQuadCurve(to: corner(box.minX + radius, box.minY), control: corner(box.minX, box.minY))
        path.addLine(to: corner(box.maxX - radius, box.minY))
        path.addQuadCurve(to: corner(box.maxX, box.minY + radius), control: corner(box.maxX, box.minY))
        path.addLine(to: corner(box.maxX, box.maxY - radius))
        path.addQuadCurve(to: corner(box.maxX - radius, box.maxY), control: corner(box.maxX, box.maxY))
        path.addLine(to: corner(box.minX + radius, box.maxY))
        path.addQuadCurve(to: corner(box.minX, box.maxY + radius), control: corner(box.minX, box.maxY))
        path.closeSubpath()
        return path
    }
}

struct ModelSettings: View {
    @ObservedObject var model: AppModel

    var body: some View {
        ActivePartSection(model: model, readout: model.dragReadout)
        VStack(spacing: 0) {
            DialRow {
                Dial(label: "Copies", value: model.settings.copyCount, range: 2...72, step: 1) {
                    model.settings.copyCount = $0
                }
                Dial(label: "Detail", value: model.settings.combineDetail, range: 64...256, step: 8) {
                    model.settings.combineDetail = $0
                }
                GridDials(model: model)
            }
            LabelledRow(label: "Combine with") {
                PartPicker(model: model, label: "Combine with", emptyLabel: "Choose a part", chosenId: $model.settings.otherPartId)
            }
            LabelledRow(label: "Repeat around") {
                PartPicker(model: model, label: "Repeat around", emptyLabel: "Scene middle", chosenId: $model.settings.repeatCenterId)
            }
            GridUnitRow(model: model)
        }
        .sectionFrame()
        SideViewsSection(model: model)
        HistorySection(model: model)
    }
}

/// A drop-down list of every part except the active one.
private struct PartPicker: View {
    @ObservedObject var model: AppModel
    /// What the chosen part is for. Shown when the pointer rests on the list.
    var label: String
    var emptyLabel: String
    @Binding var chosenId: Int?

    var body: some View {
        // A deleted part shows as nothing chosen.
        let chosenPart = findOtherPart(chosenId, in: model)
        let chosenName = chosenPart.map { model.state.parts[$0].name } ?? emptyLabel
        MenuButton(menus: model.menus, style: BareButtonStyle(), rows: { readRows(chosenPart) }) {
            HStack(spacing: scaled(5)) {
                Text(chosenName).lineLimit(1)
                Icon(name: "select-arrow", size: scaled(9)).foregroundStyle(Theme.muted)
            }
            .contentShape(Rectangle())
        }
        .help("\(label): \(chosenName)")
    }

    private func readRows(_ chosenPart: Int?) -> [MenuRow] {
        var rows: [MenuRow] = [
            .action(emptyLabel, isChosen: chosenPart == nil) { chosenId = nil },
            .line,
        ]
        for (index, part) in model.state.parts.enumerated() where index != model.state.activePart {
            rows.append(.action(part.name, isChosen: index == chosenPart) { chosenId = part.id })
        }
        return rows
    }
}
