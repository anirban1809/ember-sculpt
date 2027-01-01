import SwiftUI

/// The bar at the top of the screen. macOS draws it, and no app can leave it out
/// or change its look. It also makes the shortcuts with Command work. The same
/// menus are in the top row of the window, drawn by the app itself.
struct AppMenus: Commands {
    @ObservedObject var model: AppModel
    @ObservedObject var shortcuts: ShortcutStore

    var body: some Commands {
        CommandGroup(replacing: .newItem) {
            BarRows(rows: model.fileRows, shortcuts: shortcuts)
        }
        // The File menu above already has these.
        CommandGroup(replacing: .saveItem) {}
        CommandGroup(replacing: .undoRedo) {
            BarRows(rows: model.editRows, shortcuts: shortcuts)
            Divider()
            Button("Keyboard Shortcuts...") { model.openPreferences(at: .keyboard) }
        }
        CommandGroup(replacing: .appSettings) {
            Button("Preferences...") { model.openPreferences() }
                .keyboardShortcut(shortcuts.menuShortcut(for: "preferences"))
        }
        CommandGroup(before: .toolbar) {
            BarRows(rows: model.viewRows, shortcuts: shortcuts)
            Divider()
        }
        CommandMenu("Select") {
            BarRows(rows: model.selectRows, shortcuts: shortcuts)
        }
        CommandMenu("Mesh") {
            BarRows(rows: model.meshRows, shortcuts: shortcuts)
        }
        CommandMenu("Sculpt") {
            BarRows(rows: model.sculptRows, shortcuts: shortcuts)
        }
    }
}

private struct BarRows: View {
    var rows: [MenuRow]
    @ObservedObject var shortcuts: ShortcutStore

    var body: some View {
        ForEach(rows.indices, id: \.self) { index in
            let row = rows[index]
            switch row.content {
            case .line:
                Divider()
            case .rows(let innerRows):
                Menu(row.label) { BarRows(rows: innerRows, shortcuts: shortcuts) }
                    .disabled(!row.isEnabled)
            case .action(let run):
                if row.isChosen {
                    // A switch that is on shows a tick.
                    Toggle(row.label, isOn: Binding(get: { true }, set: { _ in run() }))
                } else {
                    Button(row.label, action: run)
                        .keyboardShortcut(shortcuts.menuShortcut(for: row.actionId))
                        .disabled(!row.isEnabled)
                }
            }
        }
    }
}
