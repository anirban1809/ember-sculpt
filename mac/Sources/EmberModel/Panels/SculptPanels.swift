import SwiftUI

struct SculptTools: View {
    @ObservedObject var model: AppModel

    private let brushes = [
        "clay", "blob", "inflate", "scales", "move", "nudge", "twist", "pinch", "smooth", "flatten", "crease", "mask",
    ]

    var body: some View {
        ToolGroup(title: "Brush") {
            ForEach(brushes, id: \.self) { name in
                BrushButton(name: name, isOn: model.state.brush.type == name) { model.run("brush type \(name)") }
                    .help(model.shortcuts.label(name.capitalized, "brush-\(name)"))
            }
        }
        ToolGroup(title: "Stroke") {
            IconButton(shortcuts: model.shortcuts, icon: "mirror", label: "Mirror on X", actionId: "brush-mirror",
                       isOn: model.state.brush.isMirrored) { model.run("brush mirror toggle") }
        }
        ToolGroup(title: "Mask") {
            IconButton(shortcuts: model.shortcuts, icon: "invert-mask", label: "Invert mask", actionId: "mask-invert",
                       isEnabled: model.state.hasParts) { model.run("mask invert") }
            IconButton(shortcuts: model.shortcuts, icon: "clear-mask", label: "Clear mask", actionId: "mask-clear",
                       isEnabled: model.state.hasParts) { model.run("mask clear") }
        }
    }
}

private struct BrushButton: View {
    var name: String
    var isOn: Bool
    var action: () -> Void

    private let pictureSize = scaled(30.0)

    private var picture: NSImage? {
        guard let address = Bundle.main.url(forResource: name, withExtension: "webp", subdirectory: "brushes") else {
            return nil
        }
        return NSImage(contentsOf: address)
    }

    var body: some View {
        Button(action: action) {
            if let picture {
                Image(nsImage: picture).resizable().frame(width: pictureSize, height: pictureSize)
            } else {
                // Missing only when the app was started without build.sh.
                Text(name.capitalized)
            }
        }
        .buttonStyle(FlatButtonStyle(isOn: isOn, restingColor: .clear, height: scaled(34), sidePadding: 0))
        .accessibilityLabel(name.capitalized)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

struct SculptSettings: View {
    @ObservedObject var model: AppModel

    var body: some View {
        brushSection
        PanelSection(title: "Detail", actions: {
            WordButton(label: "Subdivide", isEnabled: model.state.hasParts) { model.run("mesh subdivide") }
                .help("Split every face into four, so brushes can add finer detail")
        }, content: {
            if let part = model.state.activePartDetails {
                FactRow(label: "Faces", value: formatCount(part.faces))
                FactRow(label: "Points", value: formatCount(part.points))
            }
        })
        GridSection(model: model)
        SideViewsSection(model: model)
        HistorySection(model: model)
    }

    private var brushSection: some View {
        let brush = model.state.brush
        return PanelSection(title: "\(brush.type.capitalized) brush", actions: {
            Segments(choices: [(false, "Add"), (true, "Carve")], chosen: brush.isCarving, height: Theme.smallControlHeight) {
                model.run("brush carve \($0 ? 1 : 0)")
            }
        }, content: {
            DialRow {
                Dial(label: "Size", value: brush.size, range: 4...200, step: 1,
                     format: { "\(Int($0.rounded())) pt" }) { model.run("brush size \($0)") }
                shareDial("Strength", "strength", brush.strength)
                shareDial("Hardness", "hardness", brush.hardness)
                shareDial("Smoothing", "smoothing", brush.smoothing)
            }
        })
    }

    private func shareDial(_ label: String, _ name: String, _ value: Double) -> some View {
        Dial(label: label, value: value, range: 0...1, step: 0.01, format: formatPercent) {
            model.run("brush \(name) \($0)")
        }
    }
}
