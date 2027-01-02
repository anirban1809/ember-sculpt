import SwiftUI

struct TopologyTools: View {
    @ObservedObject var model: AppModel

    var body: some View {
        let hasNewCage = model.state.newCage != nil
        ToolGroup(title: "New cage") {
            IconButton(shortcuts: model.shortcuts, icon: "build-cage", label: "Build new cage",
                       isEnabled: model.state.hasParts) {
                model.run("cage build \(Int(model.settings.targetFaces)) \(Int(model.settings.cageSmoothing))")
            }
            IconButton(shortcuts: model.shortcuts, icon: "replace-cage", label: "Replace old cage", isMain: true,
                       isEnabled: hasNewCage) { model.run("cage replace") }
            IconButton(shortcuts: model.shortcuts, icon: "delete", label: "Discard new cage",
                       isEnabled: hasNewCage) { model.run("cage discard") }
        }
    }
}

struct TopologySettings: View {
    @ObservedObject var model: AppModel

    var body: some View {
        newCageSection
        qualitySection
        GridSection(model: model)
        SideViewsSection(model: model)
        HistorySection(model: model)
    }

    private var newCageSection: some View {
        PanelSection(title: "New cage") {
            Note(text: "Rebuilds the active part with even, four-sided faces. The old cage stays until you replace it.")
                .padding(.bottom, scaled(8))
            DialRow {
                Dial(label: "Target faces", value: model.settings.targetFaces, range: 500...60000, step: 100,
                     format: { formatCount(Int($0)) }) { model.settings.targetFaces = $0 }
                Dial(label: "Smoothing", value: model.settings.cageSmoothing, range: 0...30, step: 1) {
                    model.settings.cageSmoothing = $0
                }
            }
            LabelledRow(label: "Compare") {
                Segments(choices: [("old", "Old cage"), ("split", "Split"), ("new", "New cage")],
                         chosen: model.state.compare, height: Theme.smallControlHeight) { model.run("cage compare \($0)") }
            }
            LabelledRow(label: "Color by") {
                Segments(choices: [("material", "Plain"), ("density", "Density"), ("quality", "Quality")],
                         chosen: model.state.colorBy, height: Theme.smallControlHeight) { model.run("color \($0)") }
            }
        }
    }

    private var qualitySection: some View {
        PanelSection(title: "Face quality") {
            if let cage = model.state.newCage ?? model.state.cage {
                QualityBars(counts: cage.qualityBars).padding(.bottom, scaled(8))
                FactRow(label: "Average", value: String(format: "%.2f of 1", cage.averageQuality))
            }
            if let newCage = model.state.newCage {
                cageRows("New cage", "Four-sided", newCage)
            }
            if let cage = model.state.cage {
                cageRows("Old cage", "Old four-sided", cage)
            }
        }
    }

    @ViewBuilder
    private func cageRows(_ facesLabel: String, _ fourSidedLabel: String, _ cage: Cage) -> some View {
        FactRow(label: facesLabel, value: formatCount(cage.faces))
        FactRow(label: fourSidedLabel, value: formatPercent(Double(cage.fourSided) / Double(max(cage.faces, 1))))
    }
}

/// How many faces are badly shaped (left) to well shaped (right).
private struct QualityBars: View {
    var counts: [Int]

    private let height = scaled(60.0)

    var body: some View {
        let tallest = Double(max(counts.max() ?? 1, 1))
        HStack(alignment: .bottom, spacing: scaled(2)) {
            ForEach(counts.indices, id: \.self) { index in
                UnevenRoundedRectangle(topLeadingRadius: scaled(2), topTrailingRadius: scaled(2))
                    .fill(Theme.accent)
                    .frame(height: max(height * Double(counts[index]) / tallest, 1))
            }
        }
        .frame(maxWidth: .infinity, minHeight: height, alignment: .bottom)
        .accessibilityElement()
        .accessibilityLabel("Face quality, from poor to good")
    }
}
