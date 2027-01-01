import AppKit
import SwiftUI

/// The page of the Preferences window where every keyboard shortcut can be changed.
struct ShortcutsPage: View {
    @ObservedObject var shortcuts: ShortcutStore
    @State private var recordedAction: ShortcutAction?
    @State private var problem: Problem?
    /// Receives key presses while new keys are being recorded.
    @State private var keyMonitor: Any?

    /// Why the chosen keys can't be used yet.
    private struct Problem {
        var action: ShortcutAction
        var text: String
        var keys: String
        /// The action that has these keys now. Nil if macOS needs them.
        var other: ShortcutAction?
    }

    private var sections: [String] {
        var names: [String] = []
        for action in shortcuts.actions where !names.contains(action.section) {
            names.append(action.section)
        }
        return names
    }

    var body: some View {
        VStack(alignment: .leading, spacing: scaled(4)) {
            Note(text: "Click a shortcut, then press the new keys. Press Escape to keep the old ones.")
            ForEach(sections, id: \.self) { section in
                Text(section).font(Theme.titleFont).padding(.top, scaled(14))
                ForEach(shortcuts.actions.filter { $0.section == section }) { action in
                    row(action)
                    if let problem, problem.action.id == action.id {
                        problemRow(problem)
                    }
                }
            }
        }
        .onDisappear(perform: stopRecording)
    }

    private func row(_ action: ShortcutAction) -> some View {
        let isRecording = recordedAction?.id == action.id
        let keys = shortcuts.keys(for: action)
        let shownKeys = keys.isEmpty ? "None" : writeKeys(keys)
        return HStack(spacing: scaled(6)) {
            Text(action.title)
            Spacer()
            PanelButton(label: isRecording ? "Press keys..." : shownKeys, isOn: isRecording) {
                problem = nil
                if isRecording {
                    stopRecording()
                } else {
                    startRecording(action)
                }
            }
            .frame(width: scaled(120))
            .accessibilityLabel("Change shortcut for \(action.title), now \(shownKeys)")
            PanelButton(label: "Clear", isEnabled: !keys.isEmpty) {
                problem = nil
                shortcuts.setKeys("", for: action)
            }
            .frame(width: scaled(62))
            PanelButton(label: "Reset", isEnabled: shortcuts.isChanged(action)) {
                choose(action.keys, for: action)
            }
            .frame(width: scaled(62))
        }
    }

    private func problemRow(_ problem: Problem) -> some View {
        HStack(spacing: scaled(6)) {
            Text(problem.text)
            Spacer()
            if let other = problem.other {
                PanelButton(label: "Use it here instead") {
                    shortcuts.setKeys("", for: other)
                    shortcuts.setKeys(problem.keys, for: problem.action)
                    self.problem = nil
                }
                .frame(width: scaled(130))
            }
            PanelButton(label: "Cancel") { self.problem = nil }
                .frame(width: scaled(76))
        }
        .padding(scaled(8))
        .overlay { RoundedRectangle(cornerRadius: Theme.cornerRadius).strokeBorder(Theme.problem) }
    }

    // MARK: Recording

    private func startRecording(_ action: ShortcutAction) {
        stopRecording()
        recordedAction = action
        // This sees keys before the menus do, so Command shortcuts can be
        // recorded without also running them.
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
            if event.keyCode == escapeKeyCode {
                stopRecording()
            } else if let keys = readKeys(event) {
                stopRecording()
                choose(keys, for: action)
            }
            return nil
        }
    }

    private func stopRecording() {
        if let keyMonitor {
            NSEvent.removeMonitor(keyMonitor)
        }
        keyMonitor = nil
        recordedAction = nil
    }

    private func choose(_ keys: String, for action: ShortcutAction) {
        if shortcuts.isReserved(keys) {
            let text = "macOS needs \(writeKeys(keys)). Choose another."
            problem = Problem(action: action, text: text, keys: keys, other: nil)
        } else if let other = shortcuts.findClash(keys, for: action) {
            let text = "\(writeKeys(keys)) is used by \(other.title)."
            problem = Problem(action: action, text: text, keys: keys, other: other)
        } else {
            problem = nil
            shortcuts.setKeys(keys, for: action)
        }
    }
}
