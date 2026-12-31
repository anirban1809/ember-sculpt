import SwiftUI

struct TopologyToolbar: View {
    @ObservedObject var model: AppModel

    var body: some View {
        HStack(spacing: 8) {
            Text("Compare").foregroundStyle(Theme.muted)
            Segments(choices: [("old", "Old cage"), ("split", "Split"), ("new", "New cage")],
                     chosen: model.state.compare) { model.run("cage compare \($0)") }
                .frame(width: 230)
            Text("Color by").foregroundStyle(Theme.muted)
            Segments(choices: [("material", "Plain"), ("density", "Density"), ("quality", "Quality")],
                     chosen: model.state.colorBy) { model.run("color \($0)") }
                .frame(width: 210)
        }
        .fixedSize()
    }
}

struct TopologyTools: View {
    @ObservedObject var model: AppModel

    var body: some View {
        let hasNewCage = model.state.newCage != nil
        PanelSection(title: "New cage") {
            Note(text: "Rebuilds the active part with even, four-sided faces. The old cage stays until you replace it.")
            ValueSlider(label: "Target faces", value: model.settings.targetFaces, range: 500...60000, step: 100,
                        format: { formatCount(Int($0)) }) { model.settings.targetFaces = $0 }
            ValueSlider(label: "Smoothing", value: model.settings.cageSmoothing, range: 0...30, step: 1) {
                model.settings.cageSmoothing = $0
            }
            PanelButton(label: "Build new cage", isEnabled: model.state.hasParts, alignment: .center) {
                model.run("cage build \(Int(model.settings.targetFaces)) \(Int(model.settings.cageSmoothing))")
            }
            PanelButton(label: "Replace cage", isOn: true, isEnabled: hasNewCage, alignment: .center) {
                model.run("cage replace")
            }
            PanelButton(label: "Discard", isEnabled: hasNewCage, alignment: .center) { model.run("cage discard") }
        }
    }
}

struct TopologySettings: View {
    @ObservedObject var model: AppModel

    var body: some View {
        PartsSection(model: model)
        if let cage = model.state.newCage ?? model.state.cage {
            PanelSection(title: "Face quality") {
                QualityBars(counts: cage.qualityBars)
                FactRow(label: "Average", value: String(format: "%.2f of 1", cage.averageQuality))
            }
        }
        PanelSection(title: "Topology") {
            if let newCage = model.state.newCage {
                cageRows("New cage", "Four-sided", newCage)
            }
            if let cage = model.state.cage {
                cageRows("Old cage", "Old four-sided", cage)
            }
        }
        DisplaySection(model: model)
        GridSection(model: model)
        HistorySection(model: model)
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

    private let height = 62.0

    var body: some View {
        let tallest = Double(max(counts.max() ?? 1, 1))
        HStack(alignment: .bottom, spacing: 2) {
            ForEach(counts.indices, id: \.self) { index in
                Theme.accentLight.frame(height: max(height * Double(counts[index]) / tallest, 1))
            }
        }
        .frame(maxWidth: .infinity, minHeight: height, alignment: .bottom)
        .padding(6)
        .background(Theme.field)
        .accessibilityElement()
        .accessibilityLabel("Face quality, from poor to good")
    }
}
