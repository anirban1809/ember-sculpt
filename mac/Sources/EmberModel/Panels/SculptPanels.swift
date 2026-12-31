import SwiftUI

struct SculptToolbar: View {
    @ObservedObject var model: AppModel

    var body: some View {
        let brush = model.state.brush
        HStack(spacing: 8) {
            Segments(choices: [(false, "Add"), (true, "Carve")], chosen: brush.isCarving) {
                model.run("brush carve \($0 ? 1 : 0)")
            }
            .frame(width: 120)
            ValueSlider(label: "Size", value: brush.size, range: 4...200, step: 1,
                        format: { "\(Int($0.rounded())) pt" }) { model.run("brush size \($0)") }
            share("Strength", "strength", brush.strength)
            share("Hardness", "hardness", brush.hardness)
            share("Smoothing", "smoothing", brush.smoothing)
        }
        .frame(maxWidth: 720)
    }

    private func share(_ label: String, _ name: String, _ value: Double) -> some View {
        ValueSlider(label: label, value: value, range: 0...1, step: 0.01, format: formatPercent) {
            model.run("brush \(name) \($0)")
        }
    }
}

struct SculptTools: View {
    @ObservedObject var model: AppModel

    private let brushes = [
        "clay", "blob", "inflate", "scales", "move", "nudge", "twist", "pinch", "smooth", "flatten", "crease", "mask",
    ]

    var body: some View {
        PanelSection(title: "Brushes") {
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 4), count: 4), spacing: 4) {
                ForEach(brushes, id: \.self) { name in
                    BrushButton(name: name, isOn: model.state.brush.type == name) { model.run("brush type \(name)") }
                        .help(model.shortcuts.label(name.capitalized, "brush-\(name)"))
                }
            }
        }
        PanelSection(title: "Stroke") {
            PanelToggle(label: "Mirror on X", isOn: model.state.brush.isMirrored) {
                model.run("brush mirror \($0 ? 1 : 0)")
            }
        }
        PanelSection(title: "Mask") {
            Note(text: "Paint with the Mask brush to protect an area.")
            TwoColumns {
                PanelButton(label: "Invert", isEnabled: model.state.hasParts) { model.run("mask invert") }
                PanelButton(label: "Clear", isEnabled: model.state.hasParts) { model.run("mask clear") }
            }
        }
    }
}

private struct BrushButton: View {
    var name: String
    var isOn: Bool
    var action: () -> Void

    private var picture: NSImage? {
        guard let address = Bundle.main.url(forResource: name, withExtension: "webp", subdirectory: "brushes") else {
            return nil
        }
        return NSImage(contentsOf: address)
    }

    var body: some View {
        Button(action: action) {
            VStack(spacing: 2) {
                if let picture {
                    Image(nsImage: picture).resizable().frame(width: 36, height: 36)
                }
                Text(name.capitalized).font(.system(size: 11)).lineLimit(1)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 3)
            .background(isOn ? Theme.activeRow : Color.clear)
            .border(isOn ? Theme.accentLight : Color.clear)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

struct SculptSettings: View {
    @ObservedObject var model: AppModel

    var body: some View {
        PartsSection(model: model)
        PanelSection(title: "Detail") {
            if let part = model.state.activePartDetails {
                FactRow(label: "Faces", value: formatCount(part.faces))
                FactRow(label: "Points", value: formatCount(part.points))
            }
            Note(text: "Subdivide splits every face into four, so brushes can add finer detail.")
            PanelButton(label: "Subdivide", isEnabled: model.state.hasParts, alignment: .center) {
                model.run("mesh subdivide")
            }
        }
        DisplaySection(model: model)
        GridSection(model: model)
        HistorySection(model: model)
    }
}
