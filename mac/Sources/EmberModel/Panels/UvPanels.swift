import SwiftUI

struct UvToolbar: View {
    @ObservedObject var model: AppModel

    var body: some View {
        HStack(spacing: 8) {
            Text("Color by").foregroundStyle(Theme.muted)
            Segments(choices: [("material", "Plain"), ("islands", "Island"), ("stretch", "Stretch")],
                     chosen: model.state.colorBy) { model.run("color \($0)") }
                .frame(width: 210)
        }
        .fixedSize()
    }
}

struct UvTools: View {
    @ObservedObject var model: AppModel

    var body: some View {
        let hasIsland = (model.state.uv?.selectedIsland ?? -1) >= 0
        PanelSection(title: "Unwrap") {
            Note(text: "Cuts the active part into islands and lays them flat in the square.")
            ValueSlider(label: "Angle limit", value: model.settings.angleLimit, range: 20...85, step: 1,
                        format: { "\(Int($0))°" }) { model.settings.angleLimit = $0 }
            ValueSlider(label: "Gap", value: model.settings.islandGap, range: 0...0.03, step: 0.001,
                        format: { String(format: "%.1f%%", $0 * 100) }) { model.settings.islandGap = $0 }
            PanelButton(label: "Unwrap", isOn: true, isEnabled: model.state.hasParts, alignment: .center) {
                model.run("uv unwrap \(model.settings.angleLimit) \(model.settings.islandGap)")
            }
        }
        PanelSection(title: "Selected island") {
            TwoColumns {
                PanelButton(label: "Turn left", isEnabled: hasIsland) { model.run("uv rotate 15") }
                PanelButton(label: "Turn right", isEnabled: hasIsland) { model.run("uv rotate -15") }
                PanelButton(label: "Bigger", isEnabled: hasIsland) { model.run("uv scale 1.1") }
                PanelButton(label: "Smaller", isEnabled: hasIsland) { model.run("uv scale 0.9") }
            }
        }
        PanelSection(title: "View") {
            TwoColumns {
                PanelButton(label: "Show all") { model.run("uv frame") }
            }
        }
    }
}

struct UvSettings: View {
    @ObservedObject var model: AppModel

    /// Very long lists would be slow to show and hard to use.
    private let mostRows = 40

    var body: some View {
        PartsSection(model: model)
        PanelSection(title: "Islands") {
            if let uv = model.state.uv {
                VStack(spacing: 0) {
                    ForEach(0..<min(uv.islands.count, mostRows), id: \.self) { index in
                        islandRow(index, uv)
                    }
                }
                .padding(.horizontal, -10)
            } else {
                Note(text: "Not unwrapped yet.")
            }
        }
        if let uv = model.state.uv {
            PanelSection(title: "Layout") {
                FactRow(label: "Square used", value: formatPercent(uv.usedShare))
                FactRow(label: "Average stretch, 1 is none", value: String(format: "%.2f", uv.averageStretch))
                FactRow(label: "Seam edges", value: formatCount(uv.seamEdges))
            }
        }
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

    private func islandRow(_ index: Int, _ uv: UvLayout) -> some View {
        let island = uv.islands[index]
        return Button {
            model.run("uv select \(index)")
        } label: {
            HStack(spacing: 7) {
                Color(red: island.color[0], green: island.color[1], blue: island.color[2]).frame(width: 9, height: 9)
                Text("Island \(index + 1)")
                Spacer()
                Text(formatCount(island.faces)).monospacedDigit().foregroundStyle(Theme.muted)
            }
            .padding(.horizontal, 10)
            .frame(height: 24)
            .background(index == uv.selectedIsland ? Theme.activeRow : Color.clear)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}
