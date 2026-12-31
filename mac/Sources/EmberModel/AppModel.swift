import AppKit
import SwiftUI
import UniformTypeIdentifiers

/// How surfaces are drawn. The numbers are also used in DrawingPrograms.swift.
enum Shading: Int32, CaseIterable {
    case wire = 0
    case solid = 1
    case clay = 2
    case lit = 3

    var label: String {
        switch self {
        case .wire: return "Wire"
        case .solid: return "Solid"
        case .clay: return "Clay"
        case .lit: return "Lit"
        }
    }
}

/// Choices that only affect this window, so the engine doesn't know them.
struct ScreenSettings {
    var shading = Shading.lit
    var showsWires = false
    var showsChecker = true
    var showsUvChecker = false
    var showsSeams = true
    /// How far across the main view the line between the two cages is, from 0 to 1.
    var splitShare = 0.5
    var extrudeDistance = 0.1
    var insetAmount = 0.02
    var copyCount = 18.0
    var combineDetail = 160.0
    /// The id of the part to combine with, or nil when none is chosen.
    var otherPartId: Int?
    /// The id of the part to repeat around, or nil for the scene's middle.
    var repeatCenterId: Int?
    var targetFaces = 8000.0
    var cageSmoothing = 8.0
    var angleLimit = 66.0
    var islandGap = 0.008
}

/// Connects the engine to the SwiftUI views. Views read `state` and call `run`.
@MainActor
final class AppModel: ObservableObject {
    let engine = Engine()
    let shortcuts = ShortcutStore()
    let viewDirection = ViewDirection()
    /// The view that shows the model. Set by the view itself.
    weak var drawingView: NSView?
    @Published private(set) var state: EngineState
    @Published var settings = ScreenSettings()
    @Published private(set) var showsSideViews: Bool
    @Published private(set) var message = ""
    @Published private(set) var isMessageAProblem = false
    @Published private(set) var recentFiles: [URL]

    private var fileAddress: URL?
    private var savedEditCount = 0
    private var messageTimer: Timer?

    /// The ending new documents are saved with.
    private static let documentEnding = "siri"
    /// Endings that hold a document. Older documents were saved as .ember.
    private static let documentEndings = [documentEnding, "ember"]
    private static let recentFilesKey = "recentFiles"
    private static let hidesSideViewsKey = "hidesSideViews"
    private static let mostRecentFiles = 10
    private static let messageSeconds = 5.0

    init() {
        state = engine.readState()
        let paths = UserDefaults.standard.stringArray(forKey: AppModel.recentFilesKey) ?? []
        recentFiles = paths.map { URL(fileURLWithPath: $0) }
        showsSideViews = !UserDefaults.standard.bool(forKey: AppModel.hidesSideViewsKey)
        loadSample()
    }

    // MARK: Commands and state

    @discardableResult
    func run(_ command: String) -> Bool {
        let oldWorkspace = state.workspace
        let succeeded = engine.run(command)
        refresh()
        if state.workspace != oldWorkspace {
            chooseDisplayForWorkspace()
        }
        showMessage(state.message, isProblem: !succeeded)
        return succeeded
    }

    func refresh() {
        state = engine.readState()
        // Shows a dot in the red close button.
        drawingView?.window?.isDocumentEdited = hasUnsavedChanges
    }

    private func chooseDisplayForWorkspace() {
        // Wires help when rebuilding faces, but hide the shape elsewhere.
        settings.showsWires = state.workspace == .topology
        settings.shading = state.workspace == .model ? .lit : .clay
    }

    /// Draws the views again, without updating the panels.
    func redrawViews() {
        drawingView?.needsDisplay = true
    }

    func toggleSideViews() {
        showsSideViews.toggle()
        UserDefaults.standard.set(!showsSideViews, forKey: AppModel.hidesSideViewsKey)
    }

    func moveSplitLine(to share: Double) {
        // Keeps the line inside the view, where it can still be grabbed.
        let nearestToEdge = 0.03
        settings.splitShare = min(max(share, nearestToEdge), 1 - nearestToEdge)
    }

    /// Does what a keyboard shortcut stands for.
    func perform(_ action: ShortcutAction) {
        if let command = action.command {
            run(command)
            return
        }
        switch action.app {
        case .new: newDocument()
        case .open: openFile()
        case .save: save()
        case .saveAs: saveAs()
        case .exportObj: exportObj()
        case .toggleSideViews: toggleSideViews()
        case .extrude: run("face extrude \(settings.extrudeDistance)")
        case .inset: run("face inset \(settings.insetAmount)")
        case nil: break
        }
    }

    private func showMessage(_ text: String, isProblem: Bool) {
        message = text
        isMessageAProblem = isProblem
        messageTimer?.invalidate()
        messageTimer = Timer.scheduledTimer(withTimeInterval: AppModel.messageSeconds, repeats: false) { [weak self] _ in
            Task { @MainActor in
                self?.message = ""
            }
        }
    }

    // MARK: Files

    var hasUnsavedChanges: Bool {
        return state.editCount != savedEditCount
    }

    /// Asks what to do with unsaved changes. Returns false if the user cancels.
    func mayLoseChanges() -> Bool {
        if !hasUnsavedChanges {
            return true
        }
        let alert = NSAlert()
        alert.messageText = "Save changes to \u{201C}\(state.documentName)\u{201D}?"
        alert.informativeText = "Your changes will be lost if you don't save them."
        alert.addButton(withTitle: "Save")
        alert.addButton(withTitle: "Cancel")
        alert.addButton(withTitle: "Don't Save")
        switch alert.runModal() {
        case .alertFirstButtonReturn: return save()
        case .alertThirdButtonReturn: return true
        default: return false
        }
    }

    func newDocument() {
        if mayLoseChanges() {
            run("new")
            startWithSavedDocument(at: nil)
        }
    }

    func openSample() {
        if mayLoseChanges() {
            loadSample()
        }
    }

    private func loadSample() {
        guard let address = Bundle.main.url(forResource: "drake-head", withExtension: "ember") else {
            // Missing only when the app was started without build.sh.
            return
        }
        // The sample inside the app must not be overwritten, so Save asks for a new place.
        load(address, format: .ember, isAppend: false)
        startWithSavedDocument(at: nil)
    }

    func openFile() {
        if mayLoseChanges(), let address = chooseFile(endings: AppModel.documentEndings) {
            openDocument(address)
        }
    }

    func openRecent(_ address: URL) {
        if mayLoseChanges() {
            openDocument(address)
        }
    }

    private func openDocument(_ address: URL) {
        if load(address, format: .ember, isAppend: false) {
            engine.run("name \(address.deletingPathExtension().lastPathComponent)")
            startWithSavedDocument(at: address)
            rememberRecent(address)
        }
    }

    func append() {
        if let address = chooseFile(endings: AppModel.documentEndings) {
            load(address, format: .ember, isAppend: true)
        }
    }

    func importObj() {
        if let address = chooseFile(endings: ["obj"]) {
            load(address, format: .obj, isAppend: true)
        }
    }

    @discardableResult
    func save() -> Bool {
        guard let address = fileAddress else {
            return saveAs()
        }
        return write(to: address, format: .ember) && finishSaving(at: address)
    }

    @discardableResult
    func saveAs() -> Bool {
        guard let address = chooseNewFile(ending: AppModel.documentEnding, title: "Save As") else {
            return false
        }
        engine.run("name \(address.deletingPathExtension().lastPathComponent)")
        return write(to: address, format: .ember) && finishSaving(at: address)
    }

    func saveCopy() {
        if let address = chooseNewFile(ending: AppModel.documentEnding, title: "Save Copy") {
            write(to: address, format: .ember)
        }
    }

    func exportObj() {
        if let address = chooseNewFile(ending: "obj", title: "Export OBJ") {
            write(to: address, format: .obj)
        }
    }

    private func finishSaving(at address: URL) -> Bool {
        startWithSavedDocument(at: address)
        rememberRecent(address)
        return true
    }

    private func startWithSavedDocument(at address: URL?) {
        fileAddress = address
        state = engine.readState()
        savedEditCount = state.editCount
        refresh()
    }

    @discardableResult
    private func load(_ address: URL, format: FileFormat, isAppend: Bool) -> Bool {
        do {
            let text = try String(contentsOf: address, encoding: .utf8)
            let succeeded = engine.open(text, format: format, isAppend: isAppend)
            refresh()
            showMessage(state.message, isProblem: !succeeded)
            return succeeded
        } catch {
            showMessage("\(address.lastPathComponent) can't be opened. \(error.localizedDescription)", isProblem: true)
            return false
        }
    }

    @discardableResult
    private func write(to address: URL, format: FileFormat) -> Bool {
        do {
            try engine.write(format: format).write(to: address, options: .atomic)
            showMessage("Saved \(address.lastPathComponent)", isProblem: false)
            return true
        } catch {
            showMessage("\(address.lastPathComponent) can't be saved. \(error.localizedDescription)", isProblem: true)
            return false
        }
    }

    private func rememberRecent(_ address: URL) {
        recentFiles.removeAll { $0 == address }
        recentFiles.insert(address, at: 0)
        recentFiles = Array(recentFiles.prefix(AppModel.mostRecentFiles))
        UserDefaults.standard.set(recentFiles.map(\.path), forKey: AppModel.recentFilesKey)
    }

    private func chooseFile(endings: [String]) -> URL? {
        let panel = NSOpenPanel()
        let types = endings.compactMap { UTType(filenameExtension: $0) }
        if !types.isEmpty {
            panel.allowedContentTypes = types
        }
        return panel.runModal() == .OK ? panel.url : nil
    }

    private func chooseNewFile(ending: String, title: String) -> URL? {
        let panel = NSSavePanel()
        panel.title = title
        panel.nameFieldStringValue = state.documentName
        if let type = UTType(filenameExtension: ending) {
            panel.allowedContentTypes = [type]
        }
        return panel.runModal() == .OK ? panel.url : nil
    }
}
