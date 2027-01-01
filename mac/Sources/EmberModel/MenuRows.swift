/// The rows of every menu. The top row of the window and the bar at the top of the
/// screen both show them. readMenuRows in web/app.js has the same menus.
extension AppModel {
    /// The menus in the top row of the window.
    var allMenus: [MenuRow] {
        let preferencesRows: [MenuRow] = [
            .line,
            .action("Preferences...", "preferences") { self.openPreferences() },
            .action("Keyboard Shortcuts...") { self.openPreferences(at: .keyboard) },
        ]
        return [
            .menu("File", rows: fileRows),
            .menu("Edit", rows: editRows + preferencesRows),
            .menu("View", rows: viewRows),
            .menu("Select", rows: selectRows),
            .menu("Mesh", rows: meshRows),
            .menu("Sculpt", rows: sculptRows),
        ]
    }

    var fileRows: [MenuRow] {
        let recentRows = recentFiles.map { address in
            MenuRow.action(address.lastPathComponent) { self.openRecent(address) }
        }
        return [
            .menu("New", rows: [
                .action("Empty", "new") { self.newDocument() },
                .action("Drake Head Sample") { self.openSample() },
            ]),
            .action("Open...", "open") { self.openFile() },
            .menu("Open Recent", rows: recentRows),
            .line,
            .action("Save", "save") { self.save() },
            .action("Save As...", "save-as") { self.saveAs() },
            .action("Save Copy...") { self.saveCopy() },
            .line,
            missing("Link..."),
            .action("Append...") { self.append() },
            .line,
            missing("Project"),
            .line,
            .action("Import...") { self.importModel() },
            .action("Export...", "export", isEnabled: state.hasParts) { self.openExportWindow() },
            .line,
            missing("Defaults"),
        ]
    }

    var editRows: [MenuRow] {
        return [
            command("Undo", "undo", "undo", isEnabled: state.canUndo),
            command("Redo", "redo", "redo", isEnabled: state.canRedo),
            .line,
            command("Duplicate Parts", "part duplicate", "part-duplicate", isEnabled: state.hasParts),
            command("Delete Parts", "part delete", "part-delete", isEnabled: state.hasParts),
            .action("Group Parts...", "part-group", isEnabled: state.hasParts) { self.groupParts() },
        ]
    }

    var viewRows: [MenuRow] {
        let themeRows = ThemeChoice.allCases.map { choice in
            MenuRow.action(choice.label, isChosen: choice == themeChoice) { self.chooseTheme(choice) }
        }
        return [
            command("Show All", "view frame", "view-frame"),
            command("Show Active Part", "view focus", "view-focus", isEnabled: state.hasParts),
            .line,
            command("Three-Quarter", "view home", "view-home"),
            command("Front", "view front", "view-front"),
            command("Right", "view right", "view-right"),
            command("Back", "view back", "view-back"),
            command("Left", "view left", "view-left"),
            command("Top", "view top", "view-top"),
            command("Bottom", "view bottom", "view-bottom"),
            command("Opposite", "view opposite", "view-opposite"),
            .line,
            .action(showsSideViews ? "Hide Side Views" : "Show Side Views", "side-views") { self.toggleSideViews() },
            .line,
            // Never turned off at the biggest or smallest size. The bar at the top of
            // the screen can be slow to turn an item on again, and its shortcut
            // doesn't work until then.
            .action("Bigger Text and Controls", "zoom-in") { self.zoomIn() },
            .action("Smaller Text and Controls", "zoom-out") { self.zoomOut() },
            .action("Normal Size", "zoom-reset") { self.resetZoom() },
            .line,
            .menu("Theme", rows: themeRows),
        ]
    }

    var selectRows: [MenuRow] {
        return [
            command("All Faces", "select all", "select-all", isEnabled: state.hasParts),
            command("None", "select none", "select-none", isEnabled: state.hasParts),
            command("Invert", "select invert", "select-invert", isEnabled: state.hasParts),
            command("Grow", "select grow", "select-grow", isEnabled: state.hasSelectedFaces),
        ]
    }

    var meshRows: [MenuRow] {
        let hasFaces = state.hasSelectedFaces
        return [
            command("Extrude Faces", "face extrude \(settings.extrudeDistance)", "face-extrude", isEnabled: hasFaces),
            command("Inset Faces", "face inset \(settings.insetAmount)", "face-inset", isEnabled: hasFaces),
            command("Delete Faces", "face delete", "face-delete", isEnabled: hasFaces),
            .line,
            command("Subdivide", "mesh subdivide", "mesh-subdivide", isEnabled: state.hasParts),
            command("Relax", "mesh relax", "mesh-relax", isEnabled: state.hasParts),
            command("Mirror", "mesh mirror", "mesh-mirror", isEnabled: state.hasParts),
        ]
    }

    var sculptRows: [MenuRow] {
        return [
            command("Invert Mask", "mask invert", "mask-invert", isEnabled: state.hasParts),
            command("Clear Mask", "mask clear", "mask-clear", isEnabled: state.hasParts),
        ]
    }

    /// A row that runs an engine command. `actionId` is its name in shortcuts.json.
    private func command(_ label: String, _ text: String, _ actionId: String, isEnabled: Bool = true) -> MenuRow {
        return .action(label, actionId, isEnabled: isEnabled) { self.run(text) }
    }

    /// A row from the design that this prototype doesn't have yet.
    private func missing(_ label: String) -> MenuRow {
        return .action(label, isEnabled: false) {}
    }
}
