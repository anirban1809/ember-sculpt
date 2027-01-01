import AppKit
import SwiftUI

/// What someone is looking at in the list of parts. None of it is saved.
@MainActor
final class PartsListState: ObservableObject {
    enum Shown: CaseIterable {
        case all
        case visible
        case hidden

        var label: String {
            switch self {
            case .all: return "All parts"
            case .visible: return "Only visible parts"
            case .hidden: return "Only hidden parts"
            }
        }
    }

    @Published var searchText = ""
    @Published var shown = Shown.all
    /// The ids of the groups that show their parts.
    @Published var openGroups: Set<Int> = []
    /// Where a range starts when someone clicks another row with Shift held.
    var rangeStartId: Int?

    /// Another document has its own groups, so this starts again.
    func reset() {
        searchText = ""
        shown = .all
        openGroups = []
        rangeStartId = nil
    }

    var isNarrowed: Bool {
        return !searchText.isEmpty || shown != .all
    }

    func matchesSearch(_ name: String) -> Bool {
        return searchText.isEmpty || name.range(of: searchText, options: .caseInsensitive) != nil
    }

    func isShown(_ part: Part) -> Bool {
        switch shown {
        case .all: return true
        case .visible: return part.isVisible
        case .hidden: return !part.isVisible
        }
    }
}

/// Rows that stay together in the list: a group with its parts, or parts
/// without a group.
private struct PartsBlock: Identifiable {
    struct Row: Identifiable {
        /// The place of the part in the document.
        var index: Int
        var part: Part

        var id: Int {
            return part.id
        }
    }

    var id: String
    /// Nil for parts without a group.
    var group: PartGroup?
    /// The places of all parts in the group, also those that don't match the search.
    var members: [Int] = []
    var isOpen = true
    var rows: [Row] = []
}

/// Everything the list shows at one moment.
private struct PartsListing {
    var blocks: [PartsBlock] = []
    /// The places of all listed parts in order, also those in closed groups.
    var listed: [Int] = []

    /// A group is listed where its first part is.
    @MainActor
    init(state: EngineState, list: PartsListState) {
        let membersOfGroup = Dictionary(grouping: state.parts.indices.filter { state.parts[$0].group != nil }) { index in
            state.parts[index].group ?? 0
        }
        var finishedGroups: Set<Int> = []
        for (index, part) in state.parts.enumerated() {
            guard let groupId = part.group else {
                if list.isShown(part) && list.matchesSearch(part.name) {
                    addSinglePart(PartsBlock.Row(index: index, part: part))
                }
                continue
            }
            let isNewGroup = finishedGroups.insert(groupId).inserted
            if isNewGroup, let group = state.groups.first(where: { $0.id == groupId }) {
                addGroup(group, members: membersOfGroup[groupId] ?? [], state: state, list: list)
            }
        }
    }

    private mutating func addSinglePart(_ row: PartsBlock.Row) {
        listed.append(row.index)
        if let last = blocks.last, last.group == nil {
            blocks[blocks.count - 1].rows.append(row)
        } else {
            blocks.append(PartsBlock(id: "from part \(row.id)", rows: [row]))
        }
    }

    @MainActor
    private mutating func addGroup(_ group: PartGroup, members: [Int], state: EngineState, list: PartsListState) {
        // When the group's own name matches, all its parts are found.
        let isGroupFound = list.matchesSearch(group.name)
        let listedMembers = members.filter { index in
            let part = state.parts[index]
            return list.isShown(part) && (isGroupFound || list.matchesSearch(part.name))
        }
        if listedMembers.isEmpty {
            return
        }
        listed += listedMembers
        // While searching, groups are open so that the matches can be seen.
        let isOpen = list.isNarrowed || list.openGroups.contains(group.id)
        var block = PartsBlock(id: "group \(group.id)", group: group, members: members, isOpen: isOpen)
        if isOpen {
            block.rows = listedMembers.map { PartsBlock.Row(index: $0, part: state.parts[$0]) }
        }
        blocks.append(block)
    }
}

/// The list of parts at the top of the right panel. It can hold thousands of
/// parts, because only the rows that can be seen are made.
struct PartsSection: View {
    @ObservedObject var model: AppModel
    @ObservedObject var list: PartsListState
    @FocusState private var isSearching: Bool
    @Environment(\.isBehindDialog) private var isBehindDialog
    @FocusState private var isListFocused: Bool

    var body: some View {
        let listing = PartsListing(state: model.state, list: list)
        VStack(spacing: 0) {
            heading
            searchRow(listing)
            rows(listing)
            actionBar(listing)
        }
        .padding(.top, scaled(5))
    }

    private func countFaces<Indexes: Sequence>(_ indexes: Indexes) -> Int where Indexes.Element == Int {
        var total = 0
        for index in indexes {
            total += model.state.parts[index].faces
        }
        return total
    }

    // MARK: Above the list

    private var heading: some View {
        HStack(spacing: scaled(7)) {
            Text("Parts").font(Theme.titleFont)
            Text(formatCount(model.state.parts.count)).foregroundStyle(Theme.muted)
            Spacer()
            Text("\(formatCount(countFaces(model.state.parts.indices))) faces").foregroundStyle(Theme.muted)
        }
        .padding(.horizontal, scaled(16))
        .frame(height: scaled(20))
    }

    private func searchRow(_ listing: PartsListing) -> some View {
        HStack(spacing: scaled(4)) {
            searchBox(foundCount: listing.listed.count)
            filterMenu
            IconButton(shortcuts: model.shortcuts, icon: "new-group", label: "Group the selected parts", actionId: "part-group",
                       isEnabled: model.state.hasParts, iconSize: scaled(16), height: scaled(28)) { model.groupParts() }
                .frame(width: scaled(28))
            IconButton(shortcuts: model.shortcuts, icon: "close-groups",
                       label: list.openGroups.isEmpty ? "Open all groups" : "Close all groups",
                       isEnabled: !model.state.groups.isEmpty, iconSize: scaled(16), height: scaled(28), action: closeOrOpenGroups)
                .frame(width: scaled(28))
        }
        .padding(.horizontal, scaled(16))
        .padding(.top, scaled(6))
        .padding(.bottom, scaled(7))
    }

    private func searchBox(foundCount: Int) -> some View {
        HStack(spacing: scaled(7)) {
            Icon(name: "find", size: scaled(16)).foregroundStyle(isSearching ? Theme.text : Theme.muted)
            TextField("Find a part", text: $list.searchText, prompt: Text("Find a part").foregroundStyle(Theme.muted))
                .textFieldStyle(.plain)
                .focused($isSearching)
                .disabled(isBehindDialog)
                .onExitCommand {
                    list.searchText = ""
                    isSearching = false
                }
            if !list.searchText.isEmpty {
                Text("\(formatCount(foundCount)) found").foregroundStyle(Theme.muted).fixedSize()
            }
        }
        .padding(.horizontal, scaled(9))
        .frame(height: Theme.controlHeight)
        .background(Theme.field)
        .clipShape(RoundedRectangle(cornerRadius: Theme.cornerRadius))
        .overlay {
            if isSearching {
                RoundedRectangle(cornerRadius: Theme.cornerRadius).strokeBorder(Theme.accent)
            }
        }
        .help("Find a part")
    }

    private var filterMenu: some View {
        let style = FlatButtonStyle(isOn: list.shown != .all, restingColor: .clear, sidePadding: 0)
        return MenuButton(menus: model.menus, style: style, rows: readFilterRows) {
            Icon(name: "filter", size: scaled(16))
        }
        .frame(width: scaled(28))
        .help("Show only some parts")
        .accessibilityLabel("Show only some parts")
    }

    private func readFilterRows() -> [MenuRow] {
        return PartsListState.Shown.allCases.map { shown in
            .action(shown.label, isChosen: shown == list.shown) { list.shown = shown }
        }
    }

    private func closeOrOpenGroups() {
        if list.openGroups.isEmpty {
            list.openGroups = Set(model.state.groups.map(\.id))
        } else {
            list.openGroups = []
        }
    }

    // MARK: The rows

    private func rows(_ listing: PartsListing) -> some View {
        ScrollViewReader { scroller in
            ScrollView {
                // A group's name stays at the top while its parts scroll past.
                LazyVStack(spacing: 0, pinnedViews: .sectionHeaders) {
                    ForEach(listing.blocks) { block in
                        if let group = block.group {
                            Section {
                                partRows(block, listing)
                            } header: {
                                groupRow(group, block)
                            }
                        } else {
                            partRows(block, listing)
                        }
                    }
                }
                .padding(.horizontal, scaled(8))
            }
            .focusable()
            .focusEffectDisabled()
            .focused($isListFocused)
            .onKeyPress(.upArrow) { goToPart(steps: -1, listing) }
            .onKeyPress(.downArrow) { goToPart(steps: 1, listing) }
            .overlay(alignment: .topLeading) { emptyNote(listing) }
            .onChange(of: model.state.activePartDetails?.id) { _, newId in
                showActivePart(newId, scroller)
            }
        }
        .frame(maxHeight: .infinity)
        .accessibilityLabel("Parts")
    }

    private func partRows(_ block: PartsBlock, _ listing: PartsListing) -> some View {
        ForEach(block.rows) { row in
            let isPicked = model.state.selectedParts.contains(row.index)
            let isOneOfSeveral = isPicked && model.state.selectedParts.count > 1
            let isActive = row.index == model.state.activePart && model.state.selectedParts.count <= 1
            PartRow(
                name: row.part.name, searchText: list.searchText, faces: row.part.faces, isVisible: row.part.isVisible,
                look: PartRow.look(isActive: isActive, isOneOfSeveral: isOneOfSeveral), isInGroup: block.group != nil,
                click: { clickPart(row, listing) },
                toggleVisibility: { show([row.index], isVisible: !row.part.isVisible) }
            )
            .rightClickMenu(model.menus) { rowMenu([row.index], group: nil) { model.renamePart(row.index) } }
        }
    }

    private func groupRow(_ group: PartGroup, _ block: PartsBlock) -> some View {
        let isAnyVisible = block.members.contains { model.state.parts[$0].isVisible }
        let isAllPicked = block.members.allSatisfy { model.state.selectedParts.contains($0) }
        return PartRow(
            name: group.name, searchText: list.searchText, faces: countFaces(block.members), isVisible: isAnyVisible,
            look: isAllPicked ? .oneOfSeveral : .plain,
            group: PartRow.GroupDetails(size: block.members.count, isOpen: block.isOpen, toggle: { toggleGroup(group.id) }),
            click: { clickGroup(group, block) },
            toggleVisibility: { show(block.members, isVisible: !isAnyVisible) }
        )
        // Parts scroll under this row, so they must not show through it.
        .background(Theme.frame)
        .rightClickMenu(model.menus) { rowMenu(block.members, group: group) { model.renameGroup(group) } }
    }

    @ViewBuilder
    private func emptyNote(_ listing: PartsListing) -> some View {
        if listing.blocks.isEmpty {
            Note(text: model.state.hasParts ? "No part matches." : "No parts yet. Add one from the Model tab.")
                .padding(.horizontal, scaled(16))
                .padding(.top, scaled(4))
                .allowsHitTesting(false)
        }
    }

    /// A part picked in the view may be out of sight, or inside a closed group.
    private func showActivePart(_ id: Int?, _ scroller: ScrollViewProxy) {
        guard let id, let part = model.state.activePartDetails else {
            return
        }
        if let group = part.group, model.state.selectedParts.count <= 1 {
            list.openGroups.insert(group)
        }
        // The rows of a group that just opened are made a moment later.
        DispatchQueue.main.async {
            scroller.scrollTo(id)
        }
    }

    // MARK: What the rows do

    private func pick(_ indexes: [Int]) {
        if !indexes.isEmpty {
            model.run("select parts \(indexes.map(String.init).joined(separator: " "))")
        }
    }

    private func show(_ indexes: [Int], isVisible: Bool) {
        model.run("parts show \(isVisible ? 1 : 0) \(indexes.map(String.init).joined(separator: " "))")
    }

    private func toggleGroup(_ id: Int) {
        if list.openGroups.contains(id) {
            list.openGroups.remove(id)
        } else {
            list.openGroups.insert(id)
        }
    }

    /// Only mouse clicks have a click count. Asking other events for it is an error.
    private var isDoubleClick: Bool {
        guard let event = NSApp.currentEvent, event.type == .leftMouseUp || event.type == .leftMouseDown else {
            return false
        }
        return event.clickCount == 2
    }

    /// Whether a key such as Shift was held during the click.
    private func isKeyHeld(_ key: NSEvent.ModifierFlags) -> Bool {
        return NSApp.currentEvent?.modifierFlags.contains(key) ?? false
    }

    private func clickPart(_ row: PartsBlock.Row, _ listing: PartsListing) {
        isListFocused = true
        if isDoubleClick {
            model.renamePart(row.index)
        } else if isKeyHeld(.shift) {
            pickRange(to: row, listing)
        } else {
            list.rangeStartId = row.id
            pickOrAdd([row.index])
        }
    }

    private func clickGroup(_ group: PartGroup, _ block: PartsBlock) {
        isListFocused = true
        if isDoubleClick {
            model.renameGroup(group)
        } else {
            list.rangeStartId = model.state.parts[block.members[0]].id
            pickOrAdd(block.members)
        }
    }

    /// With Command held, adds to what is already selected or takes it out again.
    private func pickOrAdd(_ indexes: [Int]) {
        if !isKeyHeld(.command) {
            pick(indexes)
            return
        }
        let picked = model.state.selectedParts
        let isAllPicked = indexes.allSatisfy { picked.contains($0) }
        let others = picked.filter { !indexes.contains($0) }
        let wanted = isAllPicked ? others : indexes + others
        if wanted.isEmpty {
            model.run("select none")
        } else {
            pick(wanted)
        }
    }

    /// Picks every listed part between the start of the range and this row.
    private func pickRange(to row: PartsBlock.Row, _ listing: PartsListing) {
        let start = listing.listed.firstIndex { model.state.parts[$0].id == list.rangeStartId }
        guard let start, let end = listing.listed.firstIndex(of: row.index) else {
            pick([row.index])
            return
        }
        let range = listing.listed[min(start, end)...max(start, end)]
        // The clicked part comes first, because the first one becomes active.
        pick([row.index] + range.filter { $0 != row.index })
    }

    private func goToPart(steps: Int, _ listing: PartsListing) -> KeyPress.Result {
        if listing.listed.isEmpty {
            return .ignored
        }
        let now = listing.listed.firstIndex(of: model.state.activePart) ?? -1
        let next = min(max(now + steps, 0), listing.listed.count - 1)
        let index = listing.listed[next]
        list.rangeStartId = model.state.parts[index].id
        pick([index])
        return .handled
    }

    // MARK: Menu and actions for several parts

    /// The menu is about all selected parts, unless another row was clicked.
    private func pickForMenu(_ indexes: [Int]) {
        let isPicked = indexes.allSatisfy { model.state.selectedParts.contains($0) }
        if !isPicked {
            pick(indexes)
        }
    }

    private func rowMenu(_ indexes: [Int], group: PartGroup?, rename: @escaping () -> Void) -> [MenuRow] {
        let isPicked = indexes.allSatisfy { model.state.selectedParts.contains($0) }
        let changedParts = isPicked ? model.state.selectedParts : indexes
        let isInGroup = changedParts.contains { model.state.parts[$0].group != nil }
        let groupRows = model.state.groups.map { known in
            MenuRow.action(known.name) {
                pickForMenu(indexes)
                model.run("group add \(known.id)")
            }
        }

        var rows: [MenuRow] = [
            .action("Rename...", run: rename),
            .action("Duplicate") {
                pickForMenu(indexes)
                model.run("part duplicate")
            },
            .line,
            .action("New Group...") {
                pickForMenu(indexes)
                model.groupParts()
            },
            .menu("Move to Group", rows: groupRows),
            .action("Take out of Group", isEnabled: isInGroup) {
                pickForMenu(indexes)
                model.run("group leave")
            },
        ]
        if let group {
            rows.append(.action("Ungroup") { model.run("group remove \(group.id)") })
        }
        rows.append(.line)
        rows.append(.action("Delete") {
            pickForMenu(indexes)
            model.run("part delete")
        })
        return rows
    }

    /// What can be done with all selected parts, or with everything that was found.
    @ViewBuilder
    private func actionBar(_ listing: PartsListing) -> some View {
        let picked = model.state.selectedParts
        // During a search the bar is about what was found, until some of it is selected.
        let isSeveral = picked.count > 1 && picked.allSatisfy { listing.listed.contains($0) }
        let isFound = list.isNarrowed && !listing.listed.isEmpty
        if isSeveral || isFound {
            let indexes = isSeveral ? picked : listing.listed
            let isAnyVisible = indexes.contains { model.state.parts[$0].isVisible }
            let faceCount = formatCount(countFaces(indexes))
            HStack(spacing: scaled(9)) {
                Text("\(formatCount(indexes.count)) \(isSeveral ? "selected" : "found")").font(Theme.boldFont).fixedSize()
                // Large numbers leave no room for the word.
                ViewThatFits(in: .horizontal) {
                    Text("\(faceCount) faces")
                    Text(faceCount)
                }
                .foregroundStyle(Theme.muted)
                .frame(maxWidth: .infinity, alignment: .leading)
                if isSeveral {
                    barButton("Group") { model.groupParts() }
                } else {
                    barButton("Select all") { pick(indexes) }
                }
                barButton(isAnyVisible ? "Hide" : "Show") { show(indexes, isVisible: !isAnyVisible) }
                if isSeveral {
                    barButton("Delete") { model.run("part delete") }
                }
            }
            .lineLimit(1)
            .frame(height: scaled(36))
            .overlay(alignment: .top) { Theme.line.frame(height: 1) }
            .padding(.top, scaled(4))
            .padding(.horizontal, scaled(16))
        }
    }

    private func barButton(_ label: String, action: @escaping () -> Void) -> some View {
        WordButton(label: label, color: Theme.text, hoverColor: Theme.accent, action: action)
    }
}

/// One row: a part, or the name of a group.
private struct PartRow: View {
    enum Look {
        case plain
        case active
        case oneOfSeveral
    }

    /// Only for the row with a group's name.
    struct GroupDetails {
        var size: Int
        var isOpen: Bool
        var toggle: () -> Void
    }

    var name: String
    var searchText: String
    var faces: Int
    var isVisible: Bool
    var look: Look
    var isInGroup = false
    var group: GroupDetails?
    var click: () -> Void
    var toggleVisibility: () -> Void
    @State private var isHovered = false
    @State private var isEyeHovered = false

    private static var height: Double { scaled(23.0) }
    private static let hiddenOpacity = 0.45

    static func look(isActive: Bool, isOneOfSeveral: Bool) -> Look {
        if isOneOfSeveral {
            return .oneOfSeveral
        }
        return isActive ? .active : .plain
    }

    var body: some View {
        HStack(spacing: 0) {
            if let group {
                arrow(group)
            }
            Text(nameWithMatch)
                .font(group != nil || look == .active ? Theme.boldFont : Theme.font)
                .foregroundStyle(look == .active ? Theme.onAccent : Theme.text)
                .opacity(isVisible ? 1 : PartRow.hiddenOpacity)
            if let group {
                Text(formatCount(group.size)).font(Theme.smallFont).foregroundStyle(Theme.muted).padding(.leading, scaled(7))
            }
            Spacer(minLength: scaled(8))
            Text(formatCount(faces))
                .foregroundStyle(detailColor)
                .opacity(isVisible ? 1 : PartRow.hiddenOpacity)
            eye
        }
        .lineLimit(1)
        .padding(.leading, scaled(group == nil ? 21 : 4))
        .padding(.trailing, scaled(4))
        .frame(height: PartRow.height)
        .background(background)
        .overlay(alignment: .leading) {
            if isInGroup {
                Theme.line.frame(width: 1).padding(.leading, scaled(12))
            }
        }
        .contentShape(Rectangle())
        .onHover { isHovered = $0 }
        .onTapGesture(perform: click)
        // One element that selects the row when pressed. What the small buttons do
        // is offered as extra actions.
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(name)
        .accessibilityValue(spokenDetails)
        .accessibilityAddTraits(look == .plain ? .isButton : [.isButton, .isSelected])
        .accessibilityAction(.default, click)
        .accessibilityAction(named: isVisible ? "Hide" : "Show", toggleVisibility)
        .accessibilityActions {
            if let group {
                Button(group.isOpen ? "Close group" : "Open group", action: group.toggle)
            }
        }
    }

    private var spokenDetails: String {
        var details = "\(formatCount(faces)) faces"
        if let group {
            details = "Group of \(formatCount(group.size)), \(details)"
        }
        return isVisible ? details : "\(details), hidden"
    }

    /// The name, with the letters that were searched for in blue.
    private var nameWithMatch: AttributedString {
        var result = AttributedString(name)
        if let match = result.range(of: searchText, options: .caseInsensitive), look != .active {
            result[match].foregroundColor = Theme.accent
        }
        return result
    }

    private var detailColor: Color {
        switch look {
        case .plain: return Theme.muted
        case .active: return Theme.onAccentMuted
        case .oneOfSeveral: return Theme.onAccentSoft
        }
    }

    @ViewBuilder
    private var background: some View {
        switch look {
        case .active: RoundedRectangle(cornerRadius: Theme.rowCornerRadius).fill(Theme.accent)
        // Square corners, so that selected rows below each other join up.
        case .oneOfSeveral: Theme.accentSoft
        case .plain: RoundedRectangle(cornerRadius: Theme.rowCornerRadius).fill(isHovered ? Theme.soft : .clear)
        }
    }

    private func arrow(_ group: GroupDetails) -> some View {
        Button(action: group.toggle) {
            Icon(name: group.isOpen ? "arrow-down" : "arrow-right", size: scaled(14))
                .frame(width: scaled(17), height: PartRow.height, alignment: .leading)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .foregroundStyle(Theme.muted)
        .help("\(group.isOpen ? "Close" : "Open") \(name)")
        .accessibilityLabel("\(group.isOpen ? "Close" : "Open") \(name)")
    }

    private var eye: some View {
        let isFaint = look == .plain && isVisible && !isEyeHovered
        let isBright = look == .plain && !isFaint
        return Button(action: toggleVisibility) {
            Icon(name: isVisible ? "eye" : "eye-closed", size: scaled(16))
                .frame(width: scaled(26), height: PartRow.height)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .foregroundStyle(isBright ? Theme.text : detailColor)
        .opacity(isFaint ? 0.6 : 1)
        .onHover { isEyeHovered = $0 }
        .help("\(isVisible ? "Hide" : "Show") \(name)")
        .accessibilityLabel("\(isVisible ? "Hide" : "Show") \(name)")
    }
}
