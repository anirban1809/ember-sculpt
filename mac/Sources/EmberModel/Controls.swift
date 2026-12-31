import SwiftUI

/// The app's colours, taken from the design screens.
enum Theme {
    static let edge = Color(red: 0.090, green: 0.094, blue: 0.102)
    static let bar = Color(red: 0.129, green: 0.133, blue: 0.141)
    static let panel = Color(red: 0.149, green: 0.153, blue: 0.165)
    static let control = Color(red: 0.212, green: 0.220, blue: 0.235)
    static let controlHover = Color(red: 0.255, green: 0.267, blue: 0.286)
    static let field = Color(red: 0.110, green: 0.114, blue: 0.122)
    static let sliderFill = Color(red: 0.275, green: 0.286, blue: 0.306)
    static let accent = Color(red: 0.165, green: 0.388, blue: 0.592)
    static let accentLight = Color(red: 0.475, green: 0.690, blue: 0.878)
    static let activeRow = Color(red: 0.173, green: 0.290, blue: 0.400)
    static let problem = Color(red: 0.878, green: 0.522, blue: 0.482)
    static let text = Color(red: 0.875, green: 0.878, blue: 0.886)
    static let muted = Color(red: 0.639, green: 0.651, blue: 0.671)

    static let font = Font.system(size: 12)
    static let controlHeight = 25.0
}

/// A plain flat button. `isOn` fills it with the accent colour.
struct FlatButtonStyle: ButtonStyle {
    var isOn = false
    var alignment = Alignment.center
    @Environment(\.isEnabled) private var isEnabled
    @State private var isHovered = false

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .lineLimit(1)
            .padding(.horizontal, 9)
            .frame(maxWidth: .infinity, minHeight: Theme.controlHeight, maxHeight: Theme.controlHeight, alignment: alignment)
            .background(background(isPressed: configuration.isPressed))
            .foregroundStyle(isEnabled ? Theme.text : Theme.muted.opacity(0.6))
            .contentShape(Rectangle())
            .onHover { isHovered = $0 }
    }

    private func background(isPressed: Bool) -> Color {
        if isOn && isEnabled {
            return Theme.accent
        }
        let isLit = (isHovered || isPressed) && isEnabled
        return isLit ? Theme.controlHover : Theme.control
    }
}

/// A button in a panel.
struct PanelButton: View {
    var label: String
    var isOn = false
    var isEnabled = true
    var alignment = Alignment.leading
    var action: () -> Void

    var body: some View {
        Button(label, action: action)
            .buttonStyle(FlatButtonStyle(isOn: isOn, alignment: alignment))
            .disabled(!isEnabled)
            .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

/// A row of buttons where one is chosen.
struct Segments<Value: Equatable>: View {
    var choices: [(value: Value, label: String)]
    var chosen: Value
    var choose: (Value) -> Void

    var body: some View {
        HStack(spacing: 1) {
            ForEach(choices.indices, id: \.self) { index in
                let choice = choices[index]
                PanelButton(label: choice.label, isOn: choice.value == chosen, alignment: .center) {
                    choose(choice.value)
                }
            }
        }
    }
}

/// A slider with its name and value written inside it.
struct ValueSlider: View {
    var label: String
    var value: Double
    var range: ClosedRange<Double>
    var step: Double
    var format: (Double) -> String = { String(Int($0.rounded())) }
    var change: (Double) -> Void

    private var share: Double {
        let position = (value - range.lowerBound) / (range.upperBound - range.lowerBound)
        return min(max(position, 0), 1)
    }

    private func changeRounded(_ newValue: Double) {
        let rounded = (newValue / step).rounded() * step
        change(min(max(rounded, range.lowerBound), range.upperBound))
    }

    var body: some View {
        GeometryReader { box in
            ZStack(alignment: .leading) {
                Theme.field
                Theme.sliderFill.frame(width: box.size.width * share)
                HStack {
                    Text(label)
                    Spacer(minLength: 4)
                    Text(format(value)).monospacedDigit()
                }
                .lineLimit(1)
                .padding(.horizontal, 8)
            }
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0).onChanged { drag in
                let position = drag.location.x / max(box.size.width, 1)
                changeRounded(range.lowerBound + position * (range.upperBound - range.lowerBound))
            })
        }
        .frame(height: Theme.controlHeight)
        .clipShape(RoundedRectangle(cornerRadius: 2))
        .accessibilityElement()
        .accessibilityLabel(label)
        .accessibilityValue(format(value))
        .accessibilityAdjustableAction { direction in
            changeRounded(direction == .increment ? value + step : value - step)
        }
    }
}

struct PanelToggle: View {
    var label: String
    var isOn: Bool
    var change: (Bool) -> Void

    var body: some View {
        Toggle(label, isOn: Binding(get: { isOn }, set: change))
            .toggleStyle(.checkbox)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// A titled part of a side panel.
struct PanelSection<Content: View>: View {
    var title: String
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 7) {
            Text(title).fontWeight(.semibold).foregroundStyle(Theme.muted)
            content
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(10)
        .overlay(alignment: .bottom) {
            Theme.edge.frame(height: 1)
        }
    }
}

/// Lays buttons out in two columns.
struct TwoColumns<Content: View>: View {
    @ViewBuilder var content: Content

    var body: some View {
        LazyVGrid(columns: [GridItem(.flexible(), spacing: 3), GridItem(.flexible())], spacing: 3) {
            content
        }
    }
}

struct Note: View {
    var text: String

    var body: some View {
        Text(text)
            .foregroundStyle(Theme.muted)
            .fixedSize(horizontal: false, vertical: true)
    }
}

/// A name on the left and a value on the right.
struct FactRow: View {
    var label: String
    var value: String

    var body: some View {
        HStack {
            Text(label).foregroundStyle(Theme.muted)
            Spacer()
            Text(value).monospacedDigit()
        }
    }
}

/// Three number boxes for X, Y and Z.
struct NumberRow: View {
    var label: String
    var numbers: [Double]?
    var change: ([Double]) -> Void

    var body: some View {
        HStack(spacing: 4) {
            Text(label)
                .foregroundStyle(Theme.muted)
                .frame(width: 54, alignment: .leading)
            ForEach(0..<3, id: \.self) { axis in
                NumberBox(name: "\(label) \(["X", "Y", "Z"][axis])", number: numbers?[axis]) { newNumber in
                    guard var changed = numbers else {
                        return
                    }
                    changed[axis] = newNumber
                    change(changed)
                }
            }
        }
    }
}

/// One number box, with its name before it and its unit after it.
struct NumberField: View {
    var label: String
    var number: Double
    var unit: String
    var change: (Double) -> Void

    var body: some View {
        HStack(spacing: 6) {
            Text(label)
                .foregroundStyle(Theme.muted)
                .frame(width: 54, alignment: .leading)
            // Six significant digits, without trailing zeros.
            NumberBox(name: label, number: number, format: { String(format: "%g", $0) }, change: change)
            Text(unit).foregroundStyle(Theme.muted)
        }
    }
}

private struct NumberBox: View {
    var name: String
    var number: Double?
    var format: (Double) -> String = { String(format: "%.3f", $0) }
    var change: (Double) -> Void
    @State private var text = ""
    @FocusState private var isFocused: Bool

    private var writtenNumber: String {
        guard let number else {
            return ""
        }
        return format(number)
    }

    /// Uses what was typed. Anything that isn't a number is thrown away.
    private func finish() {
        if text != writtenNumber, let typed = Double(text), typed.isFinite {
            change(typed)
        } else {
            text = writtenNumber
        }
    }

    var body: some View {
        TextField(name, text: $text)
            .textFieldStyle(.plain)
            .labelsHidden()
            .monospacedDigit()
            .padding(.horizontal, 6)
            .frame(height: 24)
            .background(Theme.field)
            .disabled(number == nil)
            .focused($isFocused)
            .onAppear { text = writtenNumber }
            .onChange(of: writtenNumber) { text = writtenNumber }
            .onChange(of: isFocused) {
                if !isFocused {
                    finish()
                }
            }
            .onSubmit(finish)
    }
}

func formatPercent(_ share: Double) -> String {
    return "\(Int((share * 100).rounded()))%"
}

func formatCount(_ count: Int) -> String {
    return count.formatted(.number)
}
