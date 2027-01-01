import SwiftUI

struct UvTools: View {
    @ObservedObject var model: AppModel

    var body: some View {
        ToolGroup(title: "Unwrap") {
            IconButton(shortcuts: model.shortcuts, icon: "unwrap", label: "Unwrap", isMain: true,
                       isEnabled: model.state.hasParts) {
                model.run("uv unwrap \(model.settings.angleLimit) \(model.settings.islandGap)")
            }
        }
        ToolGroup(title: "Island") {
            islandTool("turn-left", "Turn left", "uv rotate 15")
            islandTool("turn-right", "Turn right", "uv rotate -15")
            islandTool("bigger", "Bigger", "uv scale 1.1")
            islandTool("smaller", "Smaller", "uv scale 0.9")
        }
        ToolGroup(title: "Layout") {
            IconButton(shortcuts: model.shortcuts, icon: "show-all", label: "Show the whole layout") { model.run("uv frame") }
        }
    }

    private func islandTool(_ icon: String, _ label: String, _ command: String) -> some View {
        let hasIsland = (model.state.uv?.selectedIsland ?? -1) >= 0
        return IconButton(shortcuts: model.shortcuts, icon: icon, label: label, isEnabled: hasIsland) { model.run(command) }
    }
}

struct UvSettings: View {
    @ObservedObject var model: AppModel

    /// Very long lists would be slow to show and hard to use.
    private let mostRows = 40
    private let rowHeight = scaled(23.0)
    private let tallestList = 170.0

    var body: some View {
        unwrapSection
        islandsSection
        PanelSection(title: "Display") {
            PanelToggle(label: "Checker on the model", isOn: model.settings.showsChecker) {
                model.settings.showsChecker = $0
            }
            PanelToggle(label: "Checker on the layout", isOn: model.settings.showsUvChecker) {
                model.settings.showsUvChecker = $0
            }
            PanelToggle(label: "Seams in red", isOn: model.settings.showsSeams) { model.settings.showsSeams = $0 }
        }
        HistorySection(model: model)
    }

    private var unwrapSection: some View {
        PanelSection(title: "Unwrap") {
            Note(text: "Cuts the active part into islands and lays them flat in the square.").padding(.bottom, scaled(8))
            DialRow {
                Dial(label: "Angle limit", value: model.settings.angleLimit, range: 20...85, step: 1,
                     format: { "\(Int($0))°" }) { model.settings.angleLimit = $0 }
                Dial(label: "Gap", value: model.settings.islandGap, range: 0...0.03, step: 0.001,
                     format: { String(format: "%.1f%%", $0 * 100) }) { model.settings.islandGap = $0 }
            }
            LabelledRow(label: "Color by") {
                Segments(choices: [("material", "Plain"), ("islands", "Island"), ("stretch", "Stretch")],
                         chosen: model.state.colorBy, height: Theme.smallControlHeight) { model.run("color \($0)") }
            }
        }
    }

    private var islandsSection: some View {
        PanelSection(title: "Islands") {
            if let uv = model.state.uv {
                let rowCount = min(uv.islands.count, mostRows)
                ScrollView {
                    VStack(spacing: 0) {
                        ForEach(0..<rowCount, id: \.self) { index in
                            islandRow(index, uv)
                        }
                    }
                }
                .frame(height: min(Double(rowCount) * rowHeight, tallestList))
                .padding(.horizontal, scaled(-8))
                .padding(.bottom, scaled(8))
                FactRow(label: "Square used", value: formatPercent(uv.usedShare))
                FactRow(label: "Average stretch, 1 is none", value: String(format: "%.2f", uv.averageStretch))
                FactRow(label: "Seam edges", value: formatCount(uv.seamEdges))
            } else {
                Note(text: "Not unwrapped yet.")
            }
        }
    }

    private func islandRow(_ index: Int, _ uv: UvLayout) -> some View {
        let island = uv.islands[index]
        let isSelected = index == uv.selectedIsland
        return Button {
            model.run("uv select \(index)")
        } label: {
            HStack(spacing: scaled(8)) {
                RoundedRectangle(cornerRadius: scaled(2))
                    .fill(Color(red: island.color[0], green: island.color[1], blue: island.color[2]))
                    .frame(width: scaled(9), height: scaled(9))
                Text("Island \(index + 1)").font(isSelected ? Theme.boldFont : Theme.font)
                Spacer()
                Text(formatCount(island.faces)).foregroundStyle(isSelected ? Theme.onAccentMuted : Theme.muted)
            }
            .foregroundStyle(isSelected ? Theme.onAccent : Theme.text)
            .padding(.horizontal, scaled(8))
            .frame(height: rowHeight)
            .background(isSelected ? Theme.accent : Color.clear)
            .clipShape(RoundedRectangle(cornerRadius: Theme.rowCornerRadius))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }
}
