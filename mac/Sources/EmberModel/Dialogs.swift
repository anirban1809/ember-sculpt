import SwiftUI

/// The windows that can open over the main one. They are drawn inside it,
/// because macOS gives its own sheets large round corners.
struct Dialogs: View {
    @ObservedObject var model: AppModel

    var body: some View {
        ZStack {
            if let openDialog = model.openDialog {
                backdrop
                Group {
                    switch openDialog {
                    case .export: ExportWindow(model: model)
                    case .preferences: PreferencesWindow(model: model)
                    }
                }
                // A question on top gets the Return and Escape keys.
                .disabled(model.question != nil)
            }
            if let question = model.question {
                backdrop
                QuestionWindow(question: question, answer: model.answerQuestion).id(question.id)
            }
        }
    }

    /// Dims what is behind, and keeps clicks away from it.
    private var backdrop: some View {
        Theme.backdrop
            .contentShape(Rectangle())
            .onTapGesture {}
    }
}

private struct IsBehindDialogKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    /// True for the main window's contents while a window is open over them.
    /// Text fields use it, so the Tab key can't reach the ones behind.
    var isBehindDialog: Bool {
        get { self[IsBehindDialogKey.self] }
        set { self[IsBehindDialogKey.self] = newValue }
    }
}

/// The layout every window over the main one shares: a bar with the title, the
/// contents, and a row of buttons. web/style.css has the same sizes.
struct DialogFrame<Contents: View, Buttons: View>: View {
    var title: String
    /// The window gets narrower than this when the main window is small.
    var width: CGFloat
    /// The window gets lower than this when the main window is small. Nil makes
    /// it as high as its contents.
    var height: CGFloat?
    /// Runs for the button in the corner and for the Escape key.
    var close: () -> Void
    @ViewBuilder var contents: Contents
    @ViewBuilder var buttons: Buttons

    private let padding = scaled(20.0)
    private let closeButtonSize = scaled(28.0)
    private let closeIconSize = scaled(16.0)
    private let gapToMainWindow = scaled(24.0)

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Theme.cornerRadius)
        VStack(spacing: scaled(16)) {
            titleBar
            contents
            HStack(spacing: scaled(8)) {
                buttons
            }
            .padding(.top, scaled(4))
        }
        .padding(padding)
        .frame(maxWidth: width)
        .frame(maxHeight: height)
        .font(Theme.font)
        .foregroundStyle(Theme.text)
        .tint(Theme.accent)
        .background(Theme.frame)
        .clipShape(shape)
        .overlay { shape.strokeBorder(Theme.strongLine) }
        .shadow(color: Theme.shadow, radius: scaled(20), y: scaled(10))
        .padding(gapToMainWindow)
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(.isModal)
    }

    private var titleBar: some View {
        HStack {
            Text(title).font(Theme.dialogTitleFont).accessibilityAddTraits(.isHeader)
            Spacer()
            Button(action: close) {
                Icon(name: "close", size: closeIconSize).frame(width: closeButtonSize)
            }
            .buttonStyle(FlatButtonStyle(restingColor: .clear, height: closeButtonSize, sidePadding: 0, isWide: false))
            .keyboardShortcut(.cancelAction)
            .help("Close")
            .accessibilityLabel("Close")
            // The cross lines up with the padding, rather than the button around it.
            .padding(.trailing, (closeIconSize - closeButtonSize) / 2)
        }
        .padding(.vertical, scaled(-4))
    }
}

/// A button for the bottom row of a DialogFrame.
struct DialogButton: View {
    var label: String
    /// The main button is blue, and the Return key clicks it.
    var isMain = false
    var isEnabled = true
    var action: () -> Void

    private let smallestWidth = scaled(84.0)
    private let sidePadding = scaled(14.0)

    var body: some View {
        Button(action: action) {
            Text(label).frame(minWidth: smallestWidth - 2 * sidePadding)
        }
        .buttonStyle(FlatButtonStyle(isOn: isMain, height: scaled(30), sidePadding: sidePadding, isWide: false))
        .keyboardShortcut(isMain ? .defaultAction : nil)
        .disabled(!isEnabled)
    }
}

/// A row in the list on the left of a window. The chosen one is blue.
struct DialogListRow: View {
    var label: String
    var isChosen: Bool
    var choose: () -> Void

    var body: some View {
        Button(action: choose) {
            HStack {
                Text(label).font(isChosen ? Theme.boldFont : Theme.font)
                Spacer()
            }
            .foregroundStyle(isChosen ? Theme.onAccent : Theme.text)
            .padding(.horizontal, scaled(10))
            .frame(height: scaled(28))
            .background(isChosen ? Theme.accent : Color.clear)
            .clipShape(RoundedRectangle(cornerRadius: Theme.cornerRadius))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }
}

/// A short question that the app waits for.
struct Question: Identifiable {
    enum Answer: Equatable {
        /// The main button. Holds the name that was typed, if one was asked for.
        case confirmed(name: String)
        /// The button on the left.
        case other
        case cancelled
    }

    let id = UUID()
    var title: String
    var text = ""
    /// What the name field holds at first. Nil if the question needs no name.
    var startName: String?
    var mainButton: String
    /// An extra button, set apart on the left.
    var otherButton: String?
}

/// Shows a question.
struct QuestionWindow: View {
    var question: Question
    var answer: (Question.Answer) -> Void

    @State private var name: String
    @FocusState private var isTyping: Bool

    init(question: Question, answer: @escaping (Question.Answer) -> Void) {
        self.question = question
        self.answer = answer
        _name = State(initialValue: question.startName ?? "")
    }

    private var trimmedName: String {
        return name.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private var canConfirm: Bool {
        return question.startName == nil || !trimmedName.isEmpty
    }

    var body: some View {
        DialogFrame(title: question.title, width: scaled(400), close: { answer(.cancelled) }) {
            VStack(alignment: .leading, spacing: scaled(10)) {
                if question.startName != nil {
                    nameField
                    if !question.text.isEmpty {
                        Note(text: question.text)
                    }
                } else {
                    Text(question.text)
                        .lineSpacing(3)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        } buttons: {
            if let otherButton = question.otherButton {
                DialogButton(label: otherButton) { answer(.other) }
            }
            Spacer()
            DialogButton(label: "Cancel") { answer(.cancelled) }
            DialogButton(label: question.mainButton, isMain: true, isEnabled: canConfirm) {
                answer(.confirmed(name: trimmedName))
            }
        }
        .onAppear { isTyping = true }
    }

    private var nameField: some View {
        VStack(alignment: .leading, spacing: scaled(6)) {
            Text("Name").foregroundStyle(Theme.muted)
            TextField("Name", text: $name)
                .textFieldStyle(.plain)
                .labelsHidden()
                .font(Theme.font)
                .focused($isTyping)
                .padding(.horizontal, scaled(10))
                .frame(height: scaled(32))
                .background(Theme.field)
                .clipShape(RoundedRectangle(cornerRadius: Theme.cornerRadius))
                .overlay { RoundedRectangle(cornerRadius: Theme.cornerRadius).strokeBorder(Theme.accent) }
        }
    }
}
