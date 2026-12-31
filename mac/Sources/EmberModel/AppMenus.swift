import SwiftUI

/// The menus in the bar at the top of the screen.
struct AppMenus: Commands {
    @ObservedObject var model: AppModel
    @ObservedObject var shortcuts: ShortcutStore

    var body: some Commands {
        fileMenu
        CommandGroup(replacing: .undoRedo) {
            command("Undo", "undo", "undo", isEnabled: model.state.canUndo)
            command("Redo", "redo", "redo", isEnabled: model.state.canRedo)
            Divider()
            command("Duplicate Part", "part duplicate", "part-duplicate", isEnabled: model.state.hasParts)
            command("Delete Part", "part delete", "part-delete", isEnabled: model.state.hasParts)
            Divider()
            SettingsLink { Text("Keyboard Shortcuts...") }
        }
        CommandGroup(before: .toolbar) {
            command("Show All", "view frame", "view-frame")
            command("Show Active Part", "view focus", "view-focus", isEnabled: model.state.hasParts)
            Divider()
            command("Three-Quarter", "view home", "view-home")
            command("Front", "view front", "view-front")
            command("Right", "view right", "view-right")
            command("Back", "view back", "view-back")
            command("Left", "view left", "view-left")
            command("Top", "view top", "view-top")
            command("Bottom", "view bottom", "view-bottom")
            command("Opposite", "view opposite", "view-opposite")
            Divider()
            Button(model.showsSideViews ? "Hide Side Views" : "Show Side Views") { model.toggleSideViews() }
                .keyboardShortcut(shortcuts.menuShortcut(for: "side-views"))
            Divider()
        }
        CommandMenu("Select") {
            command("All Faces", "select all", "select-all", isEnabled: model.state.hasParts)
            command("None", "select none", "select-none", isEnabled: model.state.hasParts)
            command("Invert", "select invert", "select-invert", isEnabled: model.state.hasParts)
            command("Grow", "select grow", "select-grow", isEnabled: model.state.hasSelectedFaces)
        }
        CommandMenu("Mesh") {
            let hasFaces = model.state.hasSelectedFaces
            command("Extrude Faces", "face extrude \(model.settings.extrudeDistance)", "face-extrude", isEnabled: hasFaces)
            command("Inset Faces", "face inset \(model.settings.insetAmount)", "face-inset", isEnabled: hasFaces)
            command("Delete Faces", "face delete", "face-delete", isEnabled: hasFaces)
            Divider()
            command("Subdivide", "mesh subdivide", "mesh-subdivide", isEnabled: model.state.hasParts)
            command("Relax", "mesh relax", "mesh-relax", isEnabled: model.state.hasParts)
            command("Mirror", "mesh mirror", "mesh-mirror", isEnabled: model.state.hasParts)
        }
        CommandMenu("Sculpt") {
            command("Invert Mask", "mask invert", "mask-invert", isEnabled: model.state.hasParts)
            command("Clear Mask", "mask clear", "mask-clear", isEnabled: model.state.hasParts)
        }
    }

    /// An item that runs an engine command. `actionId` is its name in shortcuts.json.
    private func command(_ label: String, _ text: String, _ actionId: String, isEnabled: Bool = true) -> some View {
        Button(label) { model.run(text) }
            .keyboardShortcut(shortcuts.menuShortcut(for: actionId))
            .disabled(!isEnabled)
    }

    /// An item from the design that this prototype doesn't have yet.
    private func missing(_ label: String) -> some View {
        Button(label) {}.disabled(true)
    }

    @CommandsBuilder
    private var fileMenu: some Commands {
        CommandGroup(replacing: .newItem) {
            Menu("New") {
                Button("Empty") { model.newDocument() }.keyboardShortcut(shortcuts.menuShortcut(for: "new"))
                Button("Drake Head Sample") { model.openSample() }
            }
            Button("Open...") { model.openFile() }.keyboardShortcut(shortcuts.menuShortcut(for: "open"))
            Menu("Open Recent") {
                ForEach(model.recentFiles, id: \.self) { address in
                    Button(address.lastPathComponent) { model.openRecent(address) }
                }
            }
            .disabled(model.recentFiles.isEmpty)
        }
        CommandGroup(replacing: .saveItem) {
            Button("Save") { model.save() }.keyboardShortcut(shortcuts.menuShortcut(for: "save"))
            Button("Save As...") { model.saveAs() }.keyboardShortcut(shortcuts.menuShortcut(for: "save-as"))
            Button("Save Copy...") { model.saveCopy() }
            Divider()
            missing("Link...")
            Button("Append...") { model.append() }
            Divider()
            missing("Project")
            Divider()
            Menu("Import") {
                Button("OBJ...") { model.importObj() }
            }
            Menu("Export") {
                Button("OBJ...") { model.exportObj() }.keyboardShortcut(shortcuts.menuShortcut(for: "export-obj"))
            }
            Divider()
            missing("Defaults")
        }
    }
}
