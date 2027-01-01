import SwiftUI

/// The export window: a list to choose the format from, and that format's options.
/// The engine decides which options each format has.
struct ExportWindow: View {
    @ObservedObject var model: AppModel

    var body: some View {
        DialogFrame(title: "Export", width: scaled(460), height: scaled(480), close: close) {
            settings
        } buttons: {
            Spacer()
            DialogButton(label: "Cancel", action: close)
            DialogButton(label: "Export...", isMain: true) { model.exportModel() }
        }
    }

    private func close() {
        model.closeDialog()
    }

    private var settings: some View {
        VStack(alignment: .leading, spacing: scaled(12)) {
            labelled("Format") {
                formatList
            }
            Note(text: model.exportFormat.note)
            ScrollView {
                VStack(alignment: .leading, spacing: scaled(6)) {
                    ForEach(model.exportFormat.controls) { control in
                        row(for: control)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .scrollBounceBehavior(.basedOnSize)
            if !model.exportProblem.isEmpty {
                Text(model.exportProblem)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(scaled(8))
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .overlay { RoundedRectangle(cornerRadius: Theme.cornerRadius).strokeBorder(Theme.problem) }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    private var formatList: some View {
        let style = FlatButtonStyle(restingColor: Theme.field, height: scaled(28), sidePadding: scaled(10))
        return MenuButton(menus: model.menus, style: style, rows: readFormatRows) {
            HStack {
                Text(describe(model.exportFormat))
                Spacer()
                Icon(name: "select-arrow", size: scaled(10)).foregroundStyle(Theme.muted)
            }
        }
        .frame(width: scaled(200))
        .help("Format: \(describe(model.exportFormat))")
        .accessibilityLabel("Format, \(describe(model.exportFormat))")
    }

    private func readFormatRows() -> [MenuRow] {
        return model.exportFormats.map { format in
            .action(describe(format), isChosen: format.id == model.exportFormat.id) { model.chooseExportFormat(format) }
        }
    }

    /// For example "OBJ (.obj)".
    private func describe(_ format: MeshFormat) -> String {
        return "\(format.name) (.\(format.endings[0]))"
    }

    @ViewBuilder
    private func row(for control: ExportControl) -> some View {
        let value = model.exportChoice(for: control)
        switch control.kind {
        case .choice:
            labelled(control.label) {
                RadioButtons(
                    label: control.label, choices: control.choices.map { ($0.value, $0.label) }, chosen: value
                ) { newValue in
                    model.setExportChoice(newValue, for: control)
                }
            }
        case .number:
            labelled(control.label) {
                // The engine checks the number, so that both apps allow the same.
                TextField(control.label, text: Binding(
                    get: { value },
                    set: { model.setExportChoice($0, for: control) }
                ))
                .textFieldStyle(.plain)
                .labelsHidden()
                .monospacedDigit()
                .padding(.horizontal, scaled(8))
                .frame(width: scaled(90), height: scaled(26))
                .background(Theme.field)
                .clipShape(RoundedRectangle(cornerRadius: Theme.rowCornerRadius))
            }
        case .toggle:
            // Its label is beside the box, so the left side stays empty.
            labelled("") {
                PanelToggle(label: control.label, isOn: value == ExportControl.on) { isOn in
                    model.setExportChoice(isOn ? ExportControl.on : ExportControl.off, for: control)
                }
            }
        }
    }

    /// Every row has its label on the left and its control on the right.
    private func labelled<Content: View>(_ label: String, @ViewBuilder content: () -> Content) -> some View {
        HStack(spacing: scaled(12)) {
            Text(label)
                .foregroundStyle(Theme.muted)
                .frame(width: scaled(64), alignment: .leading)
            content()
        }
        .frame(minHeight: scaled(26))
    }
}
