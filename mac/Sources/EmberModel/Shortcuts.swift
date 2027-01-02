import AppKit
import SwiftUI

/// Something that can have a keyboard shortcut. The list is in
/// shared/shortcuts.json, which the web app also uses.
struct ShortcutAction: Decodable, Identifiable {
    var id: String
    var section: String
    var title: String
    /// The only workspace where it works, or nil if it works in all of them.
    var workspace: Workspace?
    /// The engine command to run. Actions without one are done by the app.
    var command: String?
    var app: AppAction?
    /// The normal keys, such as "Mod+Shift+Z". Mod is Command. Empty means none.
    var keys: String
}

enum AppAction: String, Decodable {
    case new
    case open
    case save
    case saveAs
    case export
    case openPreferences
    case toggleSideViews
    case toggleTheme
    case zoomIn
    case zoomOut
    case resetZoom
    case groupParts
    case extrude
    case inset
}

/// Knows which keys belong to which action. Only changes are stored.
@MainActor
final class ShortcutStore: ObservableObject {
    /// The keys someone chose, by action id. Empty text means no shortcut.
    @Published private(set) var changedKeys: [String: String]
    let actions: [ShortcutAction]
    private let reservedKeys: [String]

    private static let storageKey = "changedShortcuts"

    private struct ShortcutFile: Decodable {
        var reservedInMacApp: [String]
        var actions: [ShortcutAction]
    }

    init() {
        let stored = UserDefaults.standard.dictionary(forKey: ShortcutStore.storageKey)
        changedKeys = stored as? [String: String] ?? [:]
        guard let address = Bundle.main.url(forResource: "shortcuts", withExtension: "json") else {
            // Missing only when the app was started without build.sh.
            actions = []
            reservedKeys = []
            return
        }
        do {
            let file = try JSONDecoder().decode(ShortcutFile.self, from: Data(contentsOf: address))
            actions = file.actions
            reservedKeys = file.reservedInMacApp
        } catch {
            fatalError("shortcuts.json could not be read: \(error)")
        }
    }

    // MARK: Looking up

    func keys(for action: ShortcutAction) -> String {
        return changedKeys[action.id] ?? action.keys
    }

    func isChanged(_ action: ShortcutAction) -> Bool {
        return keys(for: action) != action.keys
    }

    func findAction(keys pressedKeys: String, workspace: Workspace) -> ShortcutAction? {
        return actions.first { action in
            let worksHere = action.workspace == nil || action.workspace == workspace
            return worksHere && keys(for: action) == pressedKeys
        }
    }

    /// The shortcut as people expect to see it, or empty text if there is none.
    func text(for actionId: String) -> String {
        guard let action = actions.first(where: { $0.id == actionId }) else {
            return ""
        }
        return writeKeys(keys(for: action))
    }

    /// For example "Move (W)".
    func label(_ name: String, _ actionId: String) -> String {
        let shortcut = text(for: actionId)
        return shortcut.isEmpty ? name : "\(name) (\(shortcut))"
    }

    /// The shortcut to show in a menu. Only shortcuts with Command are shown.
    /// The menu would take plain letters away from text boxes.
    func menuShortcut(for actionId: String) -> KeyboardShortcut? {
        guard let action = actions.first(where: { $0.id == actionId }) else {
            return nil
        }
        let parts = keys(for: action).components(separatedBy: "+")
        guard parts.contains("Mod"), let key = parts.last?.lowercased(), key.count == 1 else {
            return nil
        }
        var modifiers: EventModifiers = .command
        if parts.contains("Ctrl") {
            modifiers.insert(.control)
        }
        if parts.contains("Alt") {
            modifiers.insert(.option)
        }
        if parts.contains("Shift") {
            modifiers.insert(.shift)
        }
        return KeyboardShortcut(KeyEquivalent(Character(key)), modifiers: modifiers)
    }

    // MARK: Changing

    func isReserved(_ keys: String) -> Bool {
        return reservedKeys.contains(keys)
    }

    /// Another action that already uses these keys in the same place.
    func findClash(_ newKeys: String, for action: ShortcutAction) -> ShortcutAction? {
        if newKeys.isEmpty {
            return nil
        }
        return actions.first { other in
            let canMeet = other.workspace == nil || action.workspace == nil || other.workspace == action.workspace
            return other.id != action.id && canMeet && keys(for: other) == newKeys
        }
    }

    func setKeys(_ newKeys: String, for action: ShortcutAction) {
        changedKeys[action.id] = newKeys == action.keys ? nil : newKeys
        UserDefaults.standard.set(changedKeys, forKey: ShortcutStore.storageKey)
    }

    /// Replaces every change with those from a preferences file. Returns how many
    /// can't be used. A file from the web app can have keys that macOS needs.
    func useChangedKeys(_ newKeys: [String: String]) -> Int {
        var leftOutCount = 0
        resetAll()
        for action in actions {
            guard let keys = newKeys[action.id] else {
                continue
            }
            if isReserved(keys) {
                leftOutCount += 1
            } else {
                setKeys(keys, for: action)
            }
        }
        return leftOutCount
    }

    func resetAll() {
        changedKeys = [:]
        UserDefaults.standard.removeObject(forKey: ShortcutStore.storageKey)
    }
}

// MARK: Reading and writing keys

/// Keys that buttons and text boxes need, so they only work in the view.
let keysUsedByControls = ["Tab", "Shift+Tab", "Space", "Enter", "Up", "Down", "Left", "Right"]

let escapeKeyCode: UInt16 = 53

/// Keys that don't type a character. The numbers are fixed by macOS.
private let specialKeys: [UInt16: String] = [
    36: "Enter", 48: "Tab", 49: "Space", 51: "Delete", 76: "Enter", 117: "Delete",
    123: "Left", 124: "Right", 125: "Down", 126: "Up",
]

/// Turns a key press into text such as "Mod+Shift+Z". Returns nil for keys
/// that can't be a shortcut.
func readKeys(_ event: NSEvent) -> String? {
    guard let key = readKeyName(event) else {
        return nil
    }
    var parts: [String] = []
    if event.modifierFlags.contains(.command) {
        parts.append("Mod")
    }
    if event.modifierFlags.contains(.control) {
        parts.append("Ctrl")
    }
    if event.modifierFlags.contains(.option) {
        parts.append("Alt")
    }
    if event.modifierFlags.contains(.shift) {
        parts.append("Shift")
    }
    parts.append(key)
    return parts.joined(separator: "+")
}

private func readKeyName(_ event: NSEvent) -> String? {
    if let name = specialKeys[event.keyCode] {
        return name
    }
    // What the key types without Shift or Option, so Shift with 1 is not "!".
    guard let character = event.characters(byApplyingModifiers: [])?.uppercased(),
          let code = character.unicodeScalars.first else {
        return nil
    }
    // macOS uses these codes for keys such as F1 and Page Up.
    let functionKeyCodes: ClosedRange<UInt32> = 0xF700...0xF8FF
    if character.count != 1 || code.value <= 32 || functionKeyCodes.contains(code.value) {
        return nil
    }
    return character == "+" ? "Plus" : character
}

/// Writes keys the way Mac menus do.
func writeKeys(_ keys: String) -> String {
    let symbols = [("Ctrl", "\u{2303}"), ("Alt", "\u{2325}"), ("Shift", "\u{21E7}"), ("Mod", "\u{2318}")]
    let parts = keys.components(separatedBy: "+")
    var text = ""
    for (modifier, symbol) in symbols where parts.contains(modifier) {
        text += symbol
    }
    let key = parts.last ?? ""
    return text + (key == "Plus" ? "+" : key)
}
