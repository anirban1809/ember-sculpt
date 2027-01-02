import SwiftUI

enum PreferencesPage: CaseIterable {
    case general
    case navigation
    case view
    case editing
    case keyboard

    var label: String {
        switch self {
        case .general: return "General"
        case .navigation: return "Navigation"
        case .view: return "3D view"
        case .editing: return "Editing"
        case .keyboard: return "Keyboard"
        }
    }
}

/// The Preferences window: the pages on the left, and the chosen page on the
/// right. Every change counts at once. web/preferences-dialog.js has the same pages.
struct PreferencesWindow: View {
    @ObservedObject var model: AppModel
    /// Goes up when the page is reset, which makes the page start again.
    @State private var resetCount = 0

    var body: some View {
        DialogFrame(title: "Preferences", width: scaled(880), height: scaled(700), close: { model.closeDialog() }) {
            HStack(spacing: scaled(20)) {
                pageList
                    .frame(width: scaled(170))
                    .frame(maxHeight: .infinity, alignment: .top)
                ScrollView {
                    VStack(alignment: .leading, spacing: scaled(8)) {
                        Text(model.preferencesPage.label).font(Theme.titleFont)
                        page
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    // Keeps the controls clear of the scroll bar.
                    .padding(.trailing, scaled(14))
                }
                .scrollBounceBehavior(.basedOnSize)
                // Each page starts at its top.
                .id(model.preferencesPage)
            }
            if let notice = model.preferencesNotice {
                noticeBox(notice)
            }
        } buttons: {
            DialogButton(label: "Reset this page") {
                model.resetPreferencesPage()
                resetCount += 1
            }
            DialogButton(label: "Import...") { model.importPreferences() }
            DialogButton(label: "Export...") { model.exportPreferences() }
            Spacer()
            DialogButton(label: "Done", isMain: true) { model.closeDialog() }
        }
    }

    /// Says how importing or exporting went.
    private func noticeBox(_ notice: PreferencesNotice) -> some View {
        Text(notice.text)
            .fixedSize(horizontal: false, vertical: true)
            .padding(scaled(8))
            .frame(maxWidth: .infinity, alignment: .leading)
            .overlay {
                RoundedRectangle(cornerRadius: Theme.cornerRadius)
                    .strokeBorder(notice.isProblem ? Theme.problem : Theme.strongLine)
            }
    }

    private var pageList: some View {
        VStack(spacing: 0) {
            ForEach(PreferencesPage.allCases, id: \.self) { page in
                DialogListRow(label: page.label, isChosen: page == model.preferencesPage) {
                    model.preferencesPage = page
                }
            }
        }
    }

    @ViewBuilder
    private var page: some View {
        switch model.preferencesPage {
        case .general: GeneralPage(model: model)
        case .navigation: NavigationPage(model: model)
        case .view: ViewPage(model: model)
        case .editing: EditingPage(model: model)
        case .keyboard: ShortcutsPage(shortcuts: model.shortcuts).id(resetCount)
        }
    }
}

// MARK: Pages

private struct GeneralPage: View {
    @ObservedObject var model: AppModel

    var body: some View {
        PreferenceRow(label: "Theme") {
            RadioButtons(label: "Theme", choices: ThemeChoice.allCases.map { ($0, $0.label) }, chosen: model.themeChoice, choose: model.chooseTheme)
        }
        PreferenceRow(label: "Text size") {
            HStack(spacing: scaled(8)) {
                PanelButton(label: "Smaller", isEnabled: Zoom.nextSmaller(than: model.zoom) != nil) { model.zoomOut() }
                    .frame(width: scaled(76))
                Text(formatPercent(model.zoom)).frame(width: scaled(44))
                PanelButton(label: "Bigger", isEnabled: Zoom.nextBigger(than: model.zoom) != nil) { model.zoomIn() }
                    .frame(width: scaled(76))
            }
        }
        PreferenceRow(label: "Start with") {
            RadioButtons(label: "Start with", choices: StartDocument.allCases.map { ($0, $0.label) }, chosen: model.preferences.startDocument) {
                model.preferences.startDocument = $0
            }
        }
        PreferenceRow(label: "Side views") {
            PanelToggle(label: "Show the front, right and top views", isOn: model.showsSideViews) { _ in
                model.toggleSideViews()
            }
        }
    }
}

private struct NavigationPage: View {
    @ObservedObject var model: AppModel

    var body: some View {
        PreferenceRow(label: "Zoom") {
            PanelToggle(label: "Zoom toward the pointer", isOn: model.preferences.zoomsToPointer) {
                model.preferences.zoomsToPointer = $0
            }
        }
        PreferenceNote(text: "When this is off, zooming goes toward the middle of the view.")
        PreferenceRow(label: "") {
            PanelToggle(label: "Reverse the scroll direction", isOn: model.preferences.reversesScroll) {
                model.preferences.reversesScroll = $0
            }
        }
        PreferenceRow(label: "Zoom speed") {
            PreferenceSlider(name: "Zoom speed", value: model.preferences.zoomSpeed, range: Preferences.speeds) {
                model.preferences.zoomSpeed = $0
            }
        }
        PreferenceRow(label: "Orbit speed") {
            PreferenceSlider(name: "Orbit speed", value: model.preferences.orbitSpeed, range: Preferences.speeds) {
                model.preferences.orbitSpeed = $0
            }
        }
        PreferenceRow(label: "Views") {
            PanelToggle(label: "Turn smoothly to a new view", isOn: model.preferences.turnsSmoothly) {
                model.preferences.turnsSmoothly = $0
            }
        }
    }
}

private struct ViewPage: View {
    @ObservedObject var model: AppModel

    var body: some View {
        Note(text: "How surfaces look when you switch to a workspace. The bar below the view changes it for the moment.")
        ForEach(Workspace.allCases, id: \.self) { workspace in
            PreferenceRow(label: workspace.label) {
                RadioButtons(
                    label: "Shading in \(workspace.label)", choices: Shading.allCases.map { ($0, $0.label) },
                    chosen: model.preferences.shading(in: workspace)
                ) {
                    model.preferences.shadings[workspace] = $0
                }
            }
        }
        PreferenceRow(label: "Wires") {
            PanelToggle(label: "Show wires in Topology", isOn: model.preferences.showsWiresInTopology) {
                model.preferences.showsWiresInTopology = $0
            }
        }

        Text("Grid").font(Theme.titleFont).padding(.top, scaled(10))
        PreferenceRow(label: "Unit") {
            RadioButtons(label: "Grid unit", choices: GridUnitRow.units.map { ($0, $0) }, chosen: model.state.grid.unit) {
                model.run("grid unit \($0)")
            }
        }
        PreferenceRow(label: "Size") {
            PanelToggle(label: "Infinite grid", isOn: model.state.grid.isInfinite) { isOn in
                model.run("grid infinite \(isOn ? 1 : 0)")
            }
        }
        PreferenceRow(label: "Lines") {
            HStack(spacing: 0) {
                GridDials(model: model)
            }
            .frame(width: scaled(180))
        }
    }
}

private struct EditingPage: View {
    @ObservedObject var model: AppModel

    var body: some View {
        Note(text: "Hold Control while dragging a handle to change things in even steps.")
        PreferenceRow(label: "Move by") {
            RadioButtons(label: "Move by", choices: Preferences.moveSteps, chosen: model.preferences.moveStep) {
                model.preferences.moveStep = $0
            }
        }
        PreferenceRow(label: "Rotate by") {
            RadioButtons(label: "Rotate by", choices: Preferences.turnSteps, chosen: model.preferences.turnStep) {
                model.preferences.turnStep = $0
            }
        }
        PreferenceRow(label: "Scale by") {
            RadioButtons(label: "Scale by", choices: Preferences.scaleSteps, chosen: model.preferences.scaleStep) {
                model.preferences.scaleStep = $0
            }
        }
    }
}

// MARK: Rows

private let labelWidth = 96.0
private let labelGap = 12.0

/// A name on the left, and a control that lines up with those of other rows.
private struct PreferenceRow<Content: View>: View {
    var label: String
    @ViewBuilder var content: Content

    var body: some View {
        HStack(spacing: scaled(labelGap)) {
            Text(label)
                .foregroundStyle(Theme.muted)
                .frame(width: scaled(labelWidth), alignment: .leading)
            content
        }
        .frame(minHeight: scaled(28))
    }
}

/// An explanation that lines up with the controls.
private struct PreferenceNote: View {
    var text: String

    var body: some View {
        Note(text: text).padding(.leading, scaled(labelWidth + labelGap))
    }
}

/// A slider for a speed, where 100% is normal.
private struct PreferenceSlider: View {
    var name: String
    var value: Double
    var range: ClosedRange<Double>
    var change: (Double) -> Void

    var body: some View {
        HStack(spacing: scaled(9)) {
            SliderTrack(label: name, value: value, range: range, step: 0.05, format: formatPercent, change: change)
                .frame(maxWidth: scaled(300))
            Text(formatPercent(value)).frame(width: scaled(44), alignment: .trailing)
        }
        .frame(height: scaled(28))
    }
}
