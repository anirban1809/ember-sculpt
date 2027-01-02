import SwiftUI

/// What a gizmo drag has done so far. The names match `describe_drag` in
/// engine/src/state.rs.
struct DragDetails: Decodable, Equatable {
    /// For example "Move Z 0.25".
    var text: String
    var position: [Double]
    var rotation: [Double]
    var scale: [Double]
}

/// The gizmo drag in progress. Kept apart from AppModel, so a drag only updates
/// the few numbers that change and not every panel.
@MainActor
final class DragReadout: ObservableObject {
    /// Nil when nothing is being dragged.
    @Published private(set) var details: DragDetails?

    func show(_ newDetails: DragDetails?) {
        // Setting the same value again would still make SwiftUI do work.
        if newDetails != details {
            details = newDetails
        }
    }
}

/// Says what the drag has done, near the bottom of the main view.
struct DragLabel: View {
    @ObservedObject var readout: DragReadout

    var body: some View {
        if let details = readout.details {
            ViewLabel(text: details.text).monospacedDigit()
        }
    }
}

/// The active part's place and size. The place also follows a drag while it happens.
struct ActivePartSection: View {
    @ObservedObject var model: AppModel
    @ObservedObject var readout: DragReadout

    private static let axisNames = ["X", "Y", "Z"]

    var body: some View {
        let part = model.state.activePartDetails
        let drag = readout.details
        PanelSection(title: part?.name ?? "No part", actions: {
            WordButton(label: "Duplicate", isEnabled: part != nil) { model.run("part duplicate") }
            WordButton(label: "Delete", isEnabled: part != nil) { model.run("part delete") }
        }, content: {
            AxisRow(label: "") { axis in
                Text(ActivePartSection.axisNames[axis]).foregroundStyle(Theme.axes[axis]).padding(.trailing, scaled(3))
            }
            NumberRow(label: "Position", numbers: drag?.position ?? part?.position) { place("position", $0) }
            NumberRow(label: "Rotation", numbers: drag?.rotation ?? part?.rotation) { place("rotation", $0) }
            NumberRow(label: "Scale", numbers: drag?.scale ?? part?.scale) { place("scale", $0) }
            AxisRow(label: "Size, m") { axis in
                if let details = model.state.activeDetails {
                    Text(String(format: "%.3f", details.size[axis])).padding(.trailing, scaled(3))
                }
            }
        })
    }

    private func place(_ name: String, _ numbers: [Double]) {
        model.run("place \(name) \(numbers[0]) \(numbers[1]) \(numbers[2])")
    }
}
