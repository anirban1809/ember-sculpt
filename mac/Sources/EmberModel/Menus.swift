import AppKit
import SwiftUI

/// One row of a menu. The app draws its menus itself, because macOS doesn't let
/// an app change how its own menus look. web/menus.js has the same kinds of rows.
struct MenuRow {
    enum Content {
        case action(() -> Void)
        /// A menu inside the menu.
        case rows([MenuRow])
        case line
    }

    var label: String
    /// The name in shortcuts.json, or empty text if it has no shortcut.
    var actionId = ""
    /// Shows a tick at the end of the row.
    var isChosen = false
    var isEnabled = true
    var content: Content

    static let line = MenuRow(label: "", content: .line)

    static func action(
        _ label: String, _ actionId: String = "", isChosen: Bool = false, isEnabled: Bool = true,
        run: @escaping () -> Void
    ) -> MenuRow {
        return MenuRow(label: label, actionId: actionId, isChosen: isChosen, isEnabled: isEnabled, content: .action(run))
    }

    static func menu(_ label: String, rows: [MenuRow]) -> MenuRow {
        return MenuRow(label: label, isEnabled: !rows.isEmpty, content: .rows(rows))
    }

    var innerRows: [MenuRow]? {
        if case .rows(let rows) = content, isEnabled {
            return rows
        }
        return nil
    }

    var isLine: Bool {
        if case .line = content {
            return true
        }
        return false
    }

    var canBeChosen: Bool {
        return isEnabled && !isLine
    }
}

/// The menu that is open. Places are measured from the window's top left corner.
@MainActor
final class MenuState: ObservableObject {
    /// The coordinate space of the whole window.
    static let windowSpace = "window"

    private enum Place {
        /// Under a button, and at least as wide.
        case below(CGRect)
        /// Where someone right-clicked.
        case at(CGPoint)
    }

    /// The title in the top row of the window whose menu is open.
    @Published private(set) var openTitle: String?
    /// The highlighted row of the menu, then that of the menu inside it, and so on.
    @Published private(set) var highlighted: [Int] = []
    /// The rows of the open menu. Empty when no menu is open.
    @Published private(set) var rows: [MenuRow] = []
    /// Where the highlighted rows with a menu inside are, by how deep they are.
    @Published private var innerMenuOwners: [Int: CGRect] = [:]

    /// Reads the menus in the top row of the window. Each one is a row with rows inside.
    var readBarMenus: () -> [MenuRow] = { [] }
    /// Where the titles of those menus are.
    private var titleFrames: [String: CGRect] = [:]

    private let shortcuts: ShortcutStore
    private var place = Place.at(.zero)
    /// Measuring thousands of names takes a moment, so each menu is measured once.
    private var measuredSizes: [[Int]: CGSize] = [:]
    private var eventMonitor: Any?
    private var windowObserver: Any?
    private var waitingHighlight: Task<Void, Never>?

    /// How long the pointer may cross other rows on its way to an inner menu.
    private static let crossingTime = Duration.milliseconds(200)

    init(shortcuts: ShortcutStore) {
        self.shortcuts = shortcuts
    }

    var isOpen: Bool {
        return !rows.isEmpty
    }

    // MARK: Opening and closing

    func open(_ newRows: [MenuRow], below button: CGRect) {
        open(newRows, place: .below(button))
        // A list of choices starts at the one that is chosen now.
        if let chosen = newRows.firstIndex(where: \.isChosen) {
            highlighted = [chosen]
        }
    }

    func open(_ newRows: [MenuRow], at point: CGPoint) {
        open(newRows, place: .at(point))
    }

    /// Opens one of the menus in the top row of the window.
    func openBarMenu(_ title: String) {
        let menu = readBarMenus().first { $0.label == title }
        if let rows = menu?.innerRows, let frame = titleFrames[title] {
            open(rows, place: .below(frame))
            openTitle = title
        }
    }

    func setTitleFrame(_ frame: CGRect, title: String) {
        titleFrames[title] = frame
    }

    /// While one of these menus is open, moving to another title opens that one.
    private func openTitle(under point: CGPoint) {
        guard openTitle != nil else {
            return
        }
        let title = titleFrames.first { $0.value.contains(point) }?.key
        if let title, title != openTitle {
            openBarMenu(title)
        }
    }

    private func openNextBarMenu(step: Int) {
        let titles = readBarMenus().map(\.label)
        guard let openTitle, let index = titles.firstIndex(of: openTitle) else {
            return
        }
        let next = (index + step + titles.count) % titles.count
        openBarMenu(titles[next])
    }

    private func open(_ newRows: [MenuRow], place newPlace: Place) {
        close()
        place = newPlace
        rows = newRows
        watchEvents()
    }

    func close() {
        waitingHighlight?.cancel()
        if let eventMonitor {
            NSEvent.removeMonitor(eventMonitor)
        }
        if let windowObserver {
            NotificationCenter.default.removeObserver(windowObserver)
        }
        eventMonitor = nil
        windowObserver = nil
        openTitle = nil
        measuredSizes = [:]
        innerMenuOwners = [:]
        highlighted = []
        rows = []
    }

    /// Does what the row says, or opens the menu inside it.
    func choose(level: Int, index: Int) {
        let row = lists[level][index]
        if !row.canBeChosen {
            return
        }
        switch row.content {
        case .action(let run):
            close()
            run()
        case .rows:
            highlight(level: level, index: index)
        case .line:
            break
        }
    }

    // MARK: The lists on screen

    /// The menu itself, and then each open menu inside it.
    var lists: [[MenuRow]] {
        if rows.isEmpty {
            return []
        }
        var result = [rows]
        for index in highlighted {
            guard let innerRows = result[result.count - 1][index].innerRows else {
                break
            }
            result.append(innerRows)
        }
        return result
    }

    func setInnerMenuOwner(_ frame: CGRect, level: Int) {
        if innerMenuOwners[level] != frame {
            innerMenuOwners[level] = frame
        }
    }

    /// Where each list goes. An inner menu is left out until its row has been placed.
    func frames(in window: CGSize) -> [CGRect] {
        var result: [CGRect] = []
        for (level, list) in lists.enumerated() {
            let size = size(of: list, path: Array(highlighted.prefix(level)))
            if level == 0 {
                result.append(placeMenu(size, in: window))
            } else if let owner = innerMenuOwners[level - 1] {
                result.append(placeInnerMenu(size, owner: owner, in: window))
            } else {
                break
            }
        }
        return result
    }

    private func size(of list: [MenuRow], path: [Int]) -> CGSize {
        if let measured = measuredSizes[path] {
            return measured
        }
        let size = MenuList.measure(list, shortcuts: shortcuts)
        measuredSizes[path] = size
        return size
    }

    /// How close a menu may come to the edge of the window.
    private var gapToEdge: Double {
        return scaled(6)
    }

    private var scrollBarWidth: Double {
        return NSScroller.scrollerWidth(for: .regular, scrollerStyle: NSScroller.preferredScrollerStyle)
    }

    private func placeMenu(_ size: CGSize, in window: CGSize) -> CGRect {
        switch place {
        case .at(let point):
            return keepInside(CGRect(origin: point, size: size), window)
        case .below(let button):
            let gapToButton = scaled(3)
            let roomBelow = window.height - button.maxY - gapToButton - gapToEdge
            let roomAbove = button.minY - gapToButton - gapToEdge
            let goesAbove = size.height > roomBelow && roomAbove > roomBelow
            // A long list scrolls.
            let height = min(size.height, goesAbove ? roomAbove : roomBelow)
            let top = goesAbove ? button.minY - gapToButton - height : button.maxY + gapToButton
            var width = max(size.width, button.width)
            if height < size.height {
                width += scrollBarWidth
            }
            return keepInside(CGRect(x: button.minX, y: top, width: width, height: height), window)
        }
    }

    /// Beside its row, on the side that has room.
    private func placeInnerMenu(_ size: CGSize, owner: CGRect, in window: CGSize) -> CGRect {
        let gapToRow = scaled(2)
        var width = size.width
        if size.height > window.height - 2 * gapToEdge {
            width += scrollBarWidth
        }
        let hasRoomRight = owner.maxX + width < window.width
        let left = hasRoomRight ? owner.maxX + gapToRow : owner.minX - gapToRow - width
        // The first row lines up with the row it belongs to.
        let top = owner.minY - MenuList.padding
        return keepInside(CGRect(x: left, y: top, width: width, height: size.height), window)
    }

    private func keepInside(_ frame: CGRect, _ window: CGSize) -> CGRect {
        let height = min(frame.height, window.height - 2 * gapToEdge)
        let left = max(min(frame.minX, window.width - frame.width - gapToEdge), gapToEdge)
        let top = max(min(frame.minY, window.height - height - gapToEdge), gapToEdge)
        return CGRect(x: left, y: top, width: frame.width, height: height)
    }

    // MARK: Highlighting

    private func highlight(level: Int, index: Int) {
        waitingHighlight?.cancel()
        let path = Array(highlighted.prefix(level)) + [index]
        if path == highlighted {
            return
        }
        for deeperLevel in innerMenuOwners.keys where deeperLevel >= level {
            innerMenuOwners[deeperLevel] = nil
        }
        highlighted = path
    }

    /// The pointer moved onto a row.
    func pointAt(level: Int, index: Int) {
        waitingHighlight?.cancel()
        let isAlreadyHighlighted = level < highlighted.count && highlighted[level] == index
        if isAlreadyHighlighted {
            return
        }
        let isInnerMenuOpen = lists.count > level + 1
        if !isInnerMenuOpen {
            highlight(level: level, index: index)
            return
        }
        // The pointer may only be crossing this row to reach the inner menu.
        waitingHighlight = Task {
            try? await Task.sleep(for: MenuState.crossingTime)
            if !Task.isCancelled {
                highlight(level: level, index: index)
            }
        }
    }

    // MARK: Keys and clicks

    private func watchEvents() {
        let kinds: NSEvent.EventTypeMask = [
            .keyDown, .mouseMoved, .leftMouseDown, .rightMouseDown, .otherMouseDown, .scrollWheel, .magnify,
        ]
        eventMonitor = NSEvent.addLocalMonitorForEvents(matching: kinds) { [weak self] event in
            let wasUsed = self?.use(event) ?? false
            return wasUsed ? nil : event
        }
        windowObserver = NotificationCenter.default.addObserver(
            forName: NSWindow.didResignKeyNotification, object: nil, queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.close() }
        }
    }

    /// Returns false if the event should go on to where it was headed.
    private func use(_ event: NSEvent) -> Bool {
        if event.type == .keyDown {
            return useKey(event)
        }
        guard let contents = event.window?.contentView else {
            return false
        }
        // AppKit measures from the bottom of the window.
        let size = contents.bounds.size
        let point = CGPoint(x: event.locationInWindow.x, y: size.height - event.locationInWindow.y)
        if event.type == .mouseMoved {
            // SwiftUI doesn't tell the titles about the pointer while a menu is open.
            openTitle(under: point)
            return false
        }
        if frames(in: size).contains(where: { $0.contains(point) }) {
            return false
        }
        let isClick = event.type != .scrollWheel && event.type != .magnify
        if isClick {
            close()
        }
        return true
    }

    private func useKey(_ event: NSEvent) -> Bool {
        // A shortcut such as Command + S still works.
        if event.modifierFlags.contains(.command) {
            close()
            return false
        }
        switch readKeys(event) {
        case "Down": moveHighlight(by: 1)
        case "Up": moveHighlight(by: -1)
        case "Right": goRight()
        case "Left": goLeft()
        case "Enter", "Space": chooseHighlighted()
        case let key?: findRow(startingWith: key)
        case nil:
            if event.keyCode == escapeKeyCode {
                close()
            }
        }
        return true
    }

    /// How deep the menu is that the arrow keys move in.
    private var keyboardLevel: Int {
        return max(highlighted.count - 1, 0)
    }

    private func moveHighlight(by step: Int) {
        let list = lists[keyboardLevel]
        var index = highlighted.last ?? (step > 0 ? -1 : list.count)
        // Goes past lines and rows that can't be chosen.
        for _ in list {
            index = (index + step + list.count) % list.count
            if list[index].canBeChosen {
                highlight(level: keyboardLevel, index: index)
                return
            }
        }
    }

    private func enterInnerMenu() {
        if let innerRows = lists.last, let first = innerRows.firstIndex(where: \.canBeChosen) {
            highlight(level: highlighted.count, index: first)
        }
    }

    private func goRight() {
        let isInnerMenuOpen = lists.count > highlighted.count && !highlighted.isEmpty
        if isInnerMenuOpen {
            enterInnerMenu()
        } else {
            openNextBarMenu(step: 1)
        }
    }

    private func goLeft() {
        if highlighted.count > 1 {
            highlighted.removeLast()
        } else {
            openNextBarMenu(step: -1)
        }
    }

    private func chooseHighlighted() {
        guard let index = highlighted.last else {
            return
        }
        if lists[keyboardLevel][index].innerRows != nil {
            enterInnerMenu()
        } else {
            choose(level: keyboardLevel, index: index)
        }
    }

    /// Goes to the next row that starts with the typed letter.
    private func findRow(startingWith letter: String) {
        let list = lists[keyboardLevel]
        let start = highlighted.last ?? -1
        for step in 1...list.count {
            let index = (start + step) % list.count
            if list[index].canBeChosen && list[index].label.uppercased().hasPrefix(letter) {
                highlight(level: keyboardLevel, index: index)
                return
            }
        }
    }
}

// MARK: Drawing

/// Draws the open menu over everything else in the window.
struct MenuLayer: View {
    @ObservedObject var menus: MenuState
    var shortcuts: ShortcutStore

    var body: some View {
        GeometryReader { window in
            let lists = menus.lists
            let frames = menus.frames(in: window.size)
            ForEach(frames.indices, id: \.self) { level in
                MenuList(menus: menus, shortcuts: shortcuts, rows: lists[level], level: level)
                    .frame(width: frames[level].width, height: frames[level].height)
                    // Another inner menu starts at its own top.
                    .id(menus.highlighted.prefix(level))
                    .offset(x: frames[level].minX, y: frames[level].minY)
            }
        }
    }
}

private struct MenuList: View {
    @ObservedObject var menus: MenuState
    var shortcuts: ShortcutStore
    var rows: [MenuRow]
    var level: Int

    // Whole numbers, because SwiftUI rounds heights. The list would become slightly
    // taller than its menu, and get a scroll bar.
    static var padding: Double { scaled(5).rounded() }
    private static var rowHeight: Double { scaled(26).rounded() }
    private static var lineHeight: Double { scaled(11).rounded() }
    private static var sidePadding: Double { scaled(12) }
    private static var gapToEnding: Double { scaled(24) }
    private static var smallestWidth: Double { scaled(170) }
    private static var endIconSize: Double { scaled(13) }

    /// How big a list is when it shows all its rows.
    @MainActor
    static func measure(_ rows: [MenuRow], shortcuts: ShortcutStore) -> CGSize {
        let font = NSFont(name: "AvenirNext-Medium", size: scaled(12)) ?? NSFont.systemFont(ofSize: scaled(12))
        func textWidth(_ text: String) -> Double {
            return NSAttributedString(string: text, attributes: [.font: font]).size().width.rounded(.up)
        }

        var widest = 0.0
        var height = 2 * padding
        for row in rows {
            height += row.isLine ? lineHeight : rowHeight
            var width = textWidth(row.label)
            let shortcut = shortcuts.text(for: row.actionId)
            if !shortcut.isEmpty {
                width += gapToEnding + textWidth(shortcut)
            }
            if row.isChosen || row.innerRows != nil {
                width += gapToEnding + endIconSize
            }
            widest = max(widest, width)
        }
        // SwiftUI can need slightly more room for a text than AppKit measures.
        let spare = scaled(4)
        return CGSize(width: max(widest + 2 * (sidePadding + padding) + spare, smallestWidth), height: height)
    }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Theme.viewCornerRadius)
        ScrollViewReader { scroller in
            ScrollView {
                // Only makes the rows that can be seen, because a list can hold every part.
                LazyVStack(spacing: 0) {
                    ForEach(rows.indices, id: \.self) { index in
                        row(index)
                    }
                }
                .padding(MenuList.padding)
            }
            .scrollBounceBehavior(.basedOnSize)
            .onChange(of: highlightedIndex, initial: true) { _, index in
                if let index {
                    scroller.scrollTo(index)
                }
            }
        }
        .background(Theme.popup)
        .clipShape(shape)
        .overlay { shape.strokeBorder(Theme.popupEdge) }
        .shadow(color: Theme.shadow, radius: scaled(14), y: scaled(8))
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Menu")
        .accessibilityAddTraits(.isModal)
    }

    private var highlightedIndex: Int? {
        return level < menus.highlighted.count ? menus.highlighted[level] : nil
    }

    @ViewBuilder
    private func row(_ index: Int) -> some View {
        let row = rows[index]
        if row.isLine {
            Theme.line.frame(height: 1).frame(height: MenuList.lineHeight)
        } else {
            let isHighlighted = index == highlightedIndex && row.canBeChosen
            Button { menus.choose(level: level, index: index) } label: {
                rowContents(row, isHighlighted: isHighlighted)
            }
            .buttonStyle(.plain)
            .disabled(!row.isEnabled)
            .accessibilityAddTraits(row.isChosen ? .isSelected : [])
            .onHover { isOver in
                if isOver {
                    menus.pointAt(level: level, index: index)
                }
            }
            .background {
                if isHighlighted && row.innerRows != nil {
                    innerMenuOwner
                }
            }
        }
    }

    private func rowContents(_ row: MenuRow, isHighlighted: Bool) -> some View {
        let endingColor = isHighlighted ? Theme.onAccentMuted : Theme.muted
        return HStack(spacing: 0) {
            Text(row.label).foregroundStyle(labelColor(row, isHighlighted: isHighlighted))
            Spacer(minLength: 0)
            Text(shortcuts.text(for: row.actionId)).foregroundStyle(row.isEnabled ? endingColor : Theme.disabled)
            if row.isChosen {
                Tick().foregroundStyle(endingColor)
            } else if row.innerRows != nil {
                Icon(name: "arrow-right", size: MenuList.endIconSize).foregroundStyle(endingColor)
            }
        }
        .font(Theme.font)
        .lineLimit(1)
        .padding(.horizontal, MenuList.sidePadding)
        .frame(height: MenuList.rowHeight)
        .background(isHighlighted ? Theme.accent : Color.clear)
        .clipShape(RoundedRectangle(cornerRadius: Theme.rowCornerRadius))
        .contentShape(Rectangle())
    }

    private func labelColor(_ row: MenuRow, isHighlighted: Bool) -> Color {
        if !row.isEnabled {
            return Theme.disabled
        }
        return isHighlighted ? Theme.onAccent : Theme.text
    }

    /// Tells the inner menu where its row is, also when this list was scrolled.
    private var innerMenuOwner: some View {
        GeometryReader { box in
            let frame = box.frame(in: .named(MenuState.windowSpace))
            Color.clear.onChange(of: frame, initial: true) { _, newFrame in
                menus.setInnerMenuOwner(newFrame, level: level)
            }
        }
    }
}

/// The mark behind the choice that counts now.
private struct Tick: View {
    private let size = scaled(13.0)

    var body: some View {
        Path { path in
            path.move(to: CGPoint(x: size * 0.15, y: size * 0.55))
            path.addLine(to: CGPoint(x: size * 0.4, y: size * 0.8))
            path.addLine(to: CGPoint(x: size * 0.85, y: size * 0.22))
        }
        .stroke(style: StrokeStyle(lineWidth: scaled(1.5), lineCap: .round, lineJoin: .round))
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

// MARK: Opening a menu

/// The titles of the menus, side by side in the top row of the window.
struct MenuBar: View {
    @ObservedObject var menus: MenuState

    var body: some View {
        HStack(spacing: 0) {
            ForEach(menus.readBarMenus().map(\.label), id: \.self) { title in
                let isOpen = menus.openTitle == title
                Button(title) { menus.openBarMenu(title) }
                    .buttonStyle(FlatButtonStyle(
                        restingColor: isOpen ? Theme.softHover : .clear, sidePadding: scaled(9), isWide: false
                    ))
                    .background {
                        GeometryReader { box in
                            let frame = box.frame(in: .named(MenuState.windowSpace))
                            Color.clear.onChange(of: frame, initial: true) { menus.setTitleFrame(frame, title: title) }
                        }
                    }
            }
        }
        .fixedSize()
    }
}

/// A button that opens a menu below itself.
struct MenuButton<Label: View, Style: ButtonStyle>: View {
    var menus: MenuState
    var style: Style
    /// Called each time the menu opens, so its rows are always current.
    var rows: () -> [MenuRow]
    @ViewBuilder var label: Label
    @State private var frame = CGRect.zero

    var body: some View {
        Button { menus.open(rows(), below: frame) } label: { label }
            .buttonStyle(style)
            .background {
                GeometryReader { box in
                    let newFrame = box.frame(in: .named(MenuState.windowSpace))
                    Color.clear.onChange(of: newFrame, initial: true) { frame = newFrame }
                }
            }
    }
}

/// Shows only the label, for a button that is just words in a row.
struct BareButtonStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
    }
}

extension View {
    /// Opens a menu with a right click, or a click with Control held.
    func rightClickMenu(_ menus: MenuState, rows: @escaping () -> [MenuRow]) -> some View {
        return overlay { RightClickArea { menus.open(rows(), at: $0) } }
    }
}

/// SwiftUI has no way to notice a right click, so this is an AppKit view.
private struct RightClickArea: NSViewRepresentable {
    var open: (CGPoint) -> Void

    func makeNSView(context: Context) -> RightClickView {
        return RightClickView()
    }

    func updateNSView(_ view: RightClickView, context: Context) {
        view.open = open
    }
}

private final class RightClickView: NSView {
    var open: ((CGPoint) -> Void)?

    /// Every other event goes to what is below.
    override func hitTest(_ point: NSPoint) -> NSView? {
        guard let event = NSApp.currentEvent else {
            return nil
        }
        let isControlClick = event.type == .leftMouseDown && event.modifierFlags.contains(.control)
        let isRightClick = event.type == .rightMouseDown || isControlClick
        return isRightClick ? super.hitTest(point) : nil
    }

    /// Otherwise a click with Control held would only activate a window that is behind another.
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool {
        return true
    }

    override func rightMouseDown(with event: NSEvent) {
        openMenu(event)
    }

    override func mouseDown(with event: NSEvent) {
        openMenu(event)
    }

    private func openMenu(_ event: NSEvent) {
        guard let contents = window?.contentView else {
            return
        }
        // AppKit measures from the bottom of the window.
        let top = contents.bounds.height - event.locationInWindow.y
        open?(CGPoint(x: event.locationInWindow.x, y: top))
    }
}
