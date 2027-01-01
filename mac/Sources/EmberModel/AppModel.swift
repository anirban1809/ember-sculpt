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

/// The large windows that can open over the main one.
enum LargeDialog {
    case export
    case preferences
}

/// How importing or exporting the preferences went.
struct PreferencesNotice {
    var text: String
    var isProblem: Bool
}

/// Connects the engine to the SwiftUI views. Views read `state` and call `run`.
@MainActor
final class AppModel: ObservableObject {
    let engine = Engine()
    let shortcuts = ShortcutStore()
    let viewDirection = ViewDirection()
    let dragReadout = DragReadout()
    let partsList = PartsListState()
    private(set) lazy var menus: MenuState = {
        let menus = MenuState(shortcuts: shortcuts)
        menus.readBarMenus = { [weak self] in self?.allMenus ?? [] }
        return menus
    }()
    /// Shared by the main view and the side views, so the model is copied to the
    /// graphics card only once.
    private(set) lazy var renderer = makeRenderer()
    /// The view that shows the model. Set by the view itself.
    weak var drawingView: NSView?
    /// The front, right and top views. Also set by the view itself.
    weak var sideViews: NSView?
    @Published private(set) var state: EngineState
    @Published var settings = ScreenSettings()
    @Published private(set) var showsSideViews: Bool
    @Published private(set) var themeChoice: ThemeChoice
    @Published private(set) var shownTheme = ShownTheme.dark
    /// How big the text and controls are. 1 is the normal size.
    @Published private(set) var zoom = Zoom.normal
    @Published var preferences = Preferences.read() {
        didSet {
            preferences.save()
            usePreferences(before: oldValue)
        }
    }
    /// The page that the Preferences window shows, or showed last.
    @Published var preferencesPage = PreferencesPage.general {
        didSet {
            preferencesNotice = nil
        }
    }
    @Published private(set) var preferencesNotice: PreferencesNotice?
    @Published private(set) var message = ""
    @Published private(set) var isMessageAProblem = false
    @Published private(set) var recentFiles: [URL]
    /// True while a model from another app is held over the view, ready to drop.
    @Published private(set) var isModelOverView = false

    let importFormats: [MeshFormat]
    let exportFormats: [MeshFormat]

    /// The question that waits for an answer, or nil.
    @Published private(set) var question: Question?
    private var waitingForAnswer: CheckedContinuation<Question.Answer, Never>?

    /// The large window that is open over the main one, or nil.
    @Published private(set) var openDialog: LargeDialog?
    @Published private(set) var exportFormat: MeshFormat
    /// Why the last export failed, or empty text.
    @Published private(set) var exportProblem = ""
    /// What was changed in the export window, by format and then by control.
    /// Kept until the app closes, so the next export starts with the same choices.
    @Published private var exportChoices: [String: [String: String]] = [:]

    private var fileAddress: URL?
    private var savedEditCount = 0
    private var messageTimer: Timer?
    private var appearanceObserver: NSKeyValueObservation?

    /// The ending new documents are saved with.
    private static let documentEnding = "siri"
    /// Endings that hold a document. Older documents were saved as .ember.
    private static let documentEndings = [documentEnding, "ember"]
    private static let recentFilesKey = "recentFiles"
    private static let hidesSideViewsKey = "hidesSideViews"
    private static let themeKey = "theme"
    private static let zoomKey = "zoom"
    private static let gridKey = "grid"
    private static let mostRecentFiles = 10
    private static let messageSeconds = 5.0

    init() {
        state = engine.readState()
        let formats = engine.readFormats()
        importFormats = formats.filter(\.canImport)
        exportFormats = formats.filter(\.canExport)
        exportFormat = exportFormats[0]
        let paths = UserDefaults.standard.stringArray(forKey: AppModel.recentFilesKey) ?? []
        recentFiles = paths.map { URL(fileURLWithPath: $0) }
        showsSideViews = !UserDefaults.standard.bool(forKey: AppModel.hidesSideViewsKey)
        let savedTheme = UserDefaults.standard.string(forKey: AppModel.themeKey) ?? ""
        themeChoice = ThemeChoice(rawValue: savedTheme) ?? .dark
        let savedZoom = UserDefaults.standard.double(forKey: AppModel.zoomKey)
        if Zoom.steps.contains(savedZoom) {
            zoom = savedZoom
            Zoom.current = savedZoom
        }
        startShowingTheme()
        sendPreferencesToEngine()
        useSavedGrid()
        chooseDisplayForWorkspace()
        openStartDocument()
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
        if command.hasPrefix("grid ") {
            saveGrid()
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
        settings.showsWires = preferences.showsWires(in: state.workspace)
        settings.shading = preferences.shading(in: state.workspace)
    }

    private func makeRenderer() -> Renderer {
        do {
            return try Renderer(engine: engine)
        } catch {
            fatalError("Ember Model could not start drawing. \(error.localizedDescription)")
        }
    }

    /// How the views should look right now.
    var drawingOptions: DrawingOptions {
        let isUvWorkspace = state.workspace == .uv
        // Parts are only picked in the Model workspace. The others work on the active part.
        let selectedParts = state.workspace == .model ? Set(state.selectedParts) : []
        return DrawingOptions(
            shading: settings.shading,
            showsWires: settings.showsWires,
            showsChecker: isUvWorkspace && settings.showsChecker && state.uv != nil && state.colorBy == "material",
            showsUvChecker: settings.showsUvChecker,
            showsSeams: isUvWorkspace && settings.showsSeams,
            changeCount: state.changeCount,
            splitShare: settings.splitShare,
            selectedParts: selectedParts,
            colors: shownTheme.sceneColors
        )
    }

    /// Draws the views again, without updating the panels.
    func redrawViews() {
        drawingView?.needsDisplay = true
    }

    func toggleSideViews() {
        showsSideViews.toggle()
        UserDefaults.standard.set(!showsSideViews, forKey: AppModel.hidesSideViewsKey)
    }

    // MARK: Preferences

    private func usePreferences(before old: Preferences) {
        sendPreferencesToEngine()
        // Only what was changed, so that another preference doesn't undo what
        // was chosen in the bar below the view.
        let newShading = preferences.shading(in: state.workspace)
        if newShading != old.shading(in: state.workspace) {
            settings.shading = newShading
        }
        let newShowsWires = preferences.showsWires(in: state.workspace)
        if newShowsWires != old.showsWires(in: state.workspace) {
            settings.showsWires = newShowsWires
        }
    }

    private func sendPreferencesToEngine() {
        engine.run("prefer orbit-speed \(preferences.orbitSpeed)")
        engine.run("prefer smooth-turns \(preferences.turnsSmoothly ? 1 : 0)")
        engine.run("prefer move-step \(preferences.moveStep)")
        engine.run("prefer turn-step \(preferences.turnStep)")
        engine.run("prefer scale-step \(preferences.scaleStep)")
    }

    private func saveGrid() {
        if let grid = try? JSONEncoder().encode(state.grid) {
            UserDefaults.standard.set(grid, forKey: AppModel.gridKey)
        }
    }

    private func useSavedGrid() {
        guard let saved = UserDefaults.standard.data(forKey: AppModel.gridKey),
              let grid = try? JSONDecoder().decode(FloorGrid.self, from: saved) else {
            // Nothing was changed yet, so the engine's own grid is right.
            return
        }
        useGrid(grid)
    }

    /// The engine checks each value. Returns false if it refused one.
    @discardableResult
    private func useGrid(_ grid: FloorGrid) -> Bool {
        // The unit comes first, because the spacing is measured in it.
        let commands = [
            "grid unit \(grid.unit)",
            "grid spacing \(grid.spacing)",
            "grid size \(grid.linesEachSide)",
            "grid infinite \(grid.isInfinite ? 1 : 0)",
        ]
        for command in commands {
            let succeeded = engine.run(command)
            if !succeeded {
                return false
            }
        }
        return true
    }

    /// Brings back the normal values of the page on screen.
    func resetPreferencesPage() {
        preferencesNotice = nil
        switch preferencesPage {
        case .general:
            preferences.startDocument = Preferences().startDocument
            chooseTheme(.dark)
            if !showsSideViews {
                toggleSideViews()
            }
            resetZoom()
        case .navigation:
            preferences.resetNavigation()
        case .view:
            preferences.resetView()
            run("grid reset")
        case .editing:
            preferences.resetEditing()
        case .keyboard:
            shortcuts.resetAll()
        }
    }

    /// Asks where to save, and writes every choice from the Preferences window.
    func exportPreferences() {
        guard let address = chooseNewFile(ending: "json", title: "Export Preferences", name: "Ember Model preferences") else {
            return
        }
        var file = PreferencesFile()
        preferences.copy(to: &file)
        file.theme = themeChoice.rawValue
        file.textSize = zoom
        file.showsSideViews = showsSideViews
        file.grid = state.grid
        file.shortcuts = shortcuts.changedKeys
        do {
            try file.write().write(to: address, options: .atomic)
            preferencesNotice = PreferencesNotice(text: "Saved \(address.lastPathComponent).", isProblem: false)
        } catch {
            let text = "\(address.lastPathComponent) can't be saved. \(error.localizedDescription)"
            preferencesNotice = PreferencesNotice(text: text, isProblem: true)
        }
    }

    /// Asks for a file made by `exportPreferences`, and uses its choices.
    func importPreferences() {
        guard let address = chooseFile(endings: ["json"]) else {
            return
        }
        let name = address.lastPathComponent
        do {
            let contents = try Data(contentsOf: address)
            guard let file = PreferencesFile.read(contents) else {
                let text = "\(name) isn't a preferences file from Ember Model."
                preferencesNotice = PreferencesNotice(text: text, isProblem: true)
                return
            }
            let leftOutCount = usePreferencesFile(file)
            var text = "Imported \(name)."
            if leftOutCount == 1 {
                text += " 1 choice can't be used here and was left out."
            } else if leftOutCount > 1 {
                text += " \(leftOutCount) choices can't be used here and were left out."
            }
            preferencesNotice = PreferencesNotice(text: text, isProblem: leftOutCount > 0)
        } catch {
            let text = "\(name) can't be opened. \(error.localizedDescription)"
            preferencesNotice = PreferencesNotice(text: text, isProblem: true)
        }
    }

    /// Anything the file doesn't have stays as it is. Returns how many choices
    /// can't be used.
    private func usePreferencesFile(_ file: PreferencesFile) -> Int {
        var newPreferences = preferences
        var leftOutCount = newPreferences.use(file)
        preferences = newPreferences

        if let themeName = file.theme {
            if let theme = ThemeChoice(rawValue: themeName) {
                chooseTheme(theme)
            } else {
                leftOutCount += 1
            }
        }
        if let textSize = file.textSize {
            if Zoom.steps.contains(textSize) {
                changeZoom(to: textSize)
            } else {
                leftOutCount += 1
            }
        }
        if let wantsSideViews = file.showsSideViews, wantsSideViews != showsSideViews {
            toggleSideViews()
        }
        if let grid = file.grid {
            if !useGrid(grid) {
                leftOutCount += 1
            }
            refresh()
            saveGrid()
        }
        if let changedKeys = file.shortcuts {
            leftOutCount += shortcuts.useChangedKeys(changedKeys)
        }
        return leftOutCount
    }

    // MARK: Theme

    private func startShowingTheme() {
        let app = NSApplication.shared
        app.appearance = themeChoice.appearance
        useShownTheme()
        // With Match System, the theme can change at any time.
        appearanceObserver = app.observe(\.effectiveAppearance) { [weak self] _, _ in
            Task { @MainActor in
                self?.useShownTheme()
            }
        }
    }

    func chooseTheme(_ choice: ThemeChoice) {
        themeChoice = choice
        UserDefaults.standard.set(choice.rawValue, forKey: AppModel.themeKey)
        NSApplication.shared.appearance = choice.appearance
        useShownTheme()
    }

    func toggleTheme() {
        chooseTheme(shownTheme == .dark ? .light : .dark)
    }

    /// The panels follow the app's appearance by themselves. The engine's lines
    /// and the background of the 3D view don't.
    private func useShownTheme() {
        shownTheme = ShownTheme(NSApplication.shared.effectiveAppearance)
        engine.run("theme \(shownTheme.rawValue)")
    }

    // MARK: Size of the text and controls

    func zoomIn() {
        if let bigger = Zoom.nextBigger(than: zoom) {
            changeZoom(to: bigger)
        }
    }

    func zoomOut() {
        if let smaller = Zoom.nextSmaller(than: zoom) {
            changeZoom(to: smaller)
        }
    }

    func resetZoom() {
        changeZoom(to: Zoom.normal)
    }

    private func changeZoom(to newZoom: Double) {
        if question != nil {
            // The window would be made again, and lose the name being typed.
            return
        }
        // A number that is being typed counts first, for the same reason.
        stopTyping()
        Zoom.current = newZoom
        zoom = newZoom
        UserDefaults.standard.set(newZoom, forKey: AppModel.zoomKey)
        showMessage("Text and controls at \(formatPercent(newZoom))", isProblem: false)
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
        case .export: openExportWindow()
        case .openPreferences: openPreferences()
        case .toggleSideViews: toggleSideViews()
        case .toggleTheme: toggleTheme()
        case .zoomIn: zoomIn()
        case .zoomOut: zoomOut()
        case .resetZoom: resetZoom()
        case .groupParts: groupParts()
        case .extrude: run("face extrude \(settings.extrudeDistance)")
        case .inset: run("face inset \(settings.insetAmount)")
        case nil: break
        }
    }

    // MARK: Windows over the main one

    var isDialogOpen: Bool {
        return openDialog != nil || question != nil
    }

    /// Without a page, the window shows the one it showed last.
    func openPreferences(at page: PreferencesPage? = nil) {
        if let page, !isDialogOpen || openDialog == .preferences {
            preferencesPage = page
        }
        open(.preferences)
    }

    private func open(_ dialog: LargeDialog) {
        if isDialogOpen {
            // The menus still work while a window is open. One is enough.
            return
        }
        stopTyping()
        openDialog = dialog
    }

    func closeDialog() {
        // A number that is being typed still counts.
        stopTyping()
        openDialog = nil
        preferencesNotice = nil
    }

    /// Otherwise the keyboard would still go to a list or a field behind the
    /// new window.
    private func stopTyping() {
        drawingView?.window?.makeFirstResponder(nil)
    }

    /// Shows a question, and waits for the answer.
    private func ask(_ newQuestion: Question) async -> Question.Answer {
        if question != nil {
            return .cancelled
        }
        bringWindowToFront()
        stopTyping()
        return await withCheckedContinuation { continuation in
            waitingForAnswer = continuation
            question = newQuestion
        }
    }

    func answerQuestion(_ answer: Question.Answer) {
        question = nil
        waitingForAnswer?.resume(returning: answer)
        waitingForAnswer = nil
    }

    /// Someone can quit from the Dock while the window is out of sight.
    private func bringWindowToFront() {
        guard let window = drawingView?.window else {
            return
        }
        NSApplication.shared.activate()
        if window.isMiniaturized {
            window.deminiaturize(nil)
        }
        window.makeKeyAndOrderFront(nil)
    }

    // MARK: Names of parts and groups

    /// Asks for a name, and puts the selected parts in a new group.
    func groupParts() {
        if !state.hasParts {
            return
        }
        let selectedCount = state.selectedParts.count
        var note = "The selected part goes in this group."
        if selectedCount > 1 {
            note = "The \(selectedCount) selected parts go in this group."
        }
        let newGroupQuestion = Question(title: "New group", text: note, startName: "Group", mainButton: "Create")
        Task {
            if case .confirmed(let name) = await ask(newGroupQuestion) {
                makeGroup(named: name)
            }
        }
    }

    private func makeGroup(named name: String) {
        let knownGroups = Set(state.groups.map(\.id))
        if run("group make \(name)"), let newGroup = state.groups.first(where: { !knownGroups.contains($0.id) }) {
            partsList.openGroups.insert(newGroup.id)
        }
    }

    func renamePart(_ index: Int) {
        let part = state.parts[index]
        let nameQuestion = Question(title: "Rename part", startName: part.name, mainButton: "Rename")
        Task {
            guard case .confirmed(let name) = await ask(nameQuestion) else {
                return
            }
            // Undo in the menu may have moved or removed the part in the meantime.
            if let newIndex = state.parts.firstIndex(where: { $0.id == part.id }) {
                run("part rename \(newIndex) \(name)")
            }
        }
    }

    func renameGroup(_ group: PartGroup) {
        let nameQuestion = Question(title: "Rename group", startName: group.name, mainButton: "Rename")
        Task {
            if case .confirmed(let name) = await ask(nameQuestion) {
                run("group rename \(group.id) \(name)")
            }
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
    func mayLoseChanges() async -> Bool {
        if !hasUnsavedChanges {
            return true
        }
        let answer = await ask(Question(
            title: "Save changes?",
            text: "\u{201C}\(state.documentName)\u{201D} has changes that will be lost if you don't save them.",
            mainButton: "Save",
            otherButton: "Don't save"
        ))
        switch answer {
        case .confirmed: return save()
        case .other: return true
        case .cancelled: return false
        }
    }

    func newDocument() {
        Task {
            if await mayLoseChanges() {
                run("new")
                partsList.reset()
                startWithSavedDocument(at: nil)
            }
        }
    }

    func openSample() {
        Task {
            if await mayLoseChanges() {
                loadSample()
            }
        }
    }

    private func openStartDocument() {
        switch preferences.startDocument {
        case .sample:
            loadSample()
        case .empty:
            startWithSavedDocument(at: nil)
        case .last:
            if let lastFile = recentFiles.first {
                // If it can't be opened, a message says why.
                openDocument(lastFile)
            } else {
                loadSample()
            }
        }
    }

    private func loadSample() {
        guard let address = Bundle.main.url(forResource: "drake-head", withExtension: "ember") else {
            // Missing only when the app was started without build.sh.
            return
        }
        // The sample inside the app must not be overwritten, so Save asks for a new place.
        load(address, isAppend: false)
        startWithSavedDocument(at: nil)
    }

    func openFile() {
        Task {
            if await mayLoseChanges(), let address = chooseFile(endings: AppModel.documentEndings) {
                openDocument(address)
            }
        }
    }

    func openRecent(_ address: URL) {
        Task {
            if await mayLoseChanges() {
                openDocument(address)
            }
        }
    }

    private func openDocument(_ address: URL) {
        if load(address, isAppend: false) {
            engine.run("name \(address.deletingPathExtension().lastPathComponent)")
            startWithSavedDocument(at: address)
            rememberRecent(address)
        }
    }

    func append() {
        if let address = chooseFile(endings: AppModel.documentEndings) {
            load(address, isAppend: true)
        }
    }

    /// Asks for a model made by another 3D tool, and adds its parts.
    func importModel() {
        if let address = chooseFile(endings: importFormats.flatMap(\.endings)) {
            addModels(at: [address])
        }
    }

    /// Adds the parts of every model. One that can't be read doesn't stop the others.
    func addModels(at addresses: [URL]) {
        var problems: [String] = []
        for address in addresses {
            let succeeded = engine.importModel(at: address)
            if !succeeded {
                problems.append(engine.readState().message)
            }
        }
        refresh()
        showMessage(problems.joined(separator: "\n"), isProblem: !problems.isEmpty)
    }

    func canImport(_ address: URL) -> Bool {
        let fileName = address.lastPathComponent.lowercased()
        let endings = importFormats.flatMap(\.endings)
        return endings.contains { fileName.hasSuffix(".\($0)") }
    }

    func showModelOverView(_ isOver: Bool) {
        // Setting the same value again would still make SwiftUI do work.
        if isOver != isModelOverView {
            isModelOverView = isOver
        }
    }

    @discardableResult
    func save() -> Bool {
        guard let address = fileAddress else {
            return saveAs()
        }
        return write(engine.write(), to: address) && finishSaving(at: address)
    }

    @discardableResult
    func saveAs() -> Bool {
        guard let address = chooseNewFile(ending: AppModel.documentEnding, title: "Save As") else {
            return false
        }
        engine.run("name \(address.deletingPathExtension().lastPathComponent)")
        return write(engine.write(), to: address) && finishSaving(at: address)
    }

    func saveCopy() {
        if let address = chooseNewFile(ending: AppModel.documentEnding, title: "Save Copy") {
            write(engine.write(), to: address)
        }
    }

    // MARK: Exporting

    func openExportWindow() {
        if state.hasParts {
            exportProblem = ""
            open(.export)
        }
    }

    func chooseExportFormat(_ format: MeshFormat) {
        exportFormat = format
        exportProblem = ""
    }

    func exportChoice(for control: ExportControl) -> String {
        return exportChoices[exportFormat.id]?[control.id] ?? control.start
    }

    func setExportChoice(_ value: String, for control: ExportControl) {
        exportChoices[exportFormat.id, default: [:]][control.id] = value
        exportProblem = ""
    }

    /// Asks where to save, and exports with what was chosen in the export window.
    func exportModel() {
        let ending = exportFormat.endings[0]
        guard let address = chooseNewFile(ending: ending, title: "Export \(exportFormat.name)") else {
            return
        }
        let name = address.deletingPathExtension().lastPathComponent
        let choices = exportChoices[exportFormat.id] ?? [:]
        guard let files = engine.exportModel(ending: ending, name: name, choices: choices) else {
            refresh()
            exportProblem = state.message
            return
        }
        Task {
            await saveExport(files, to: address)
        }
    }

    /// The first file is the model. The others belong beside it.
    private func saveExport(_ files: [ExportedFile], to address: URL) async {
        let folder = address.deletingLastPathComponent()
        let companions = files.dropFirst().map { file in
            (address: folder.appendingPathComponent(file.name), contents: file.contents)
        }
        if !(await mayReplace(companions.map(\.address), besideNewFile: address)) {
            return
        }
        closeDialog()
        for companion in companions {
            if !write(companion.contents, to: companion.address) {
                return
            }
        }
        write(files[0].contents, to: address)
    }

    /// The save window only asks about replacing the model itself. Someone who
    /// agreed to that is replacing an earlier export, so its other files may go too.
    private func mayReplace(_ companions: [URL], besideNewFile model: URL) async -> Bool {
        let disk = FileManager.default
        let existing = companions.filter { disk.fileExists(atPath: $0.path) }
        if existing.isEmpty || disk.fileExists(atPath: model.path) {
            return true
        }
        let answer = await ask(Question(
            title: "Replace file?",
            text: "The export also makes \u{201C}\(existing[0].lastPathComponent)\u{201D}, and the folder already has a file with that name.",
            mainButton: "Replace"
        ))
        return answer != .cancelled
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
    private func load(_ address: URL, isAppend: Bool) -> Bool {
        do {
            let text = try String(contentsOf: address, encoding: .utf8)
            let succeeded = engine.open(text, isAppend: isAppend)
            if succeeded && !isAppend {
                partsList.reset()
            }
            refresh()
            showMessage(state.message, isProblem: !succeeded)
            return succeeded
        } catch {
            showMessage("\(address.lastPathComponent) can't be opened. \(error.localizedDescription)", isProblem: true)
            return false
        }
    }

    @discardableResult
    private func write(_ contents: Data, to address: URL) -> Bool {
        do {
            try contents.write(to: address, options: .atomic)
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
        // macOS only looks at what comes after the last dot, as in "mesh.xml".
        let types = endings.compactMap { ending in
            UTType(filenameExtension: ending.components(separatedBy: ".").last ?? ending)
        }
        if !types.isEmpty {
            panel.allowedContentTypes = types
        }
        return panel.runModal() == .OK ? panel.url : nil
    }

    /// Without a name, the file is named after the document.
    private func chooseNewFile(ending: String, title: String, name: String? = nil) -> URL? {
        let panel = NSSavePanel()
        panel.title = title
        panel.nameFieldStringValue = name ?? state.documentName
        if let type = UTType(filenameExtension: ending) {
            panel.allowedContentTypes = [type]
        }
        return panel.runModal() == .OK ? panel.url : nil
    }
}
