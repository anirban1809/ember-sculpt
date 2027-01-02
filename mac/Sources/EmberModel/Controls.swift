import SwiftUI

/// The app's colours and sizes. They match web/style.css. Blue is the only
/// accent colour. Every colour has one version for each theme.
enum Theme {
    /// The bars and panels, which together are one frame around the view.
    static let frame = color(dark: 0x222428, light: 0xECEEF1)
    static let line = shade(dark: 0.08, light: 0.11)
    static let strongLine = shade(dark: 0.14, light: 0.18)
    static let soft = shade(dark: 0.06, light: 0.06)
    static let softHover = shade(dark: 0.11, light: 0.11)
    /// The empty part of sliders and dials.
    static let track = shade(dark: 0.13, light: 0.16)
    static let grip = shade(dark: 0.20, light: 0.25)
    static let field = color(dark: 0x16181B, light: 0xFFFFFF)
    static let dialFace = color(dark: 0x383B41, light: 0xFFFFFF)
    /// The line on a dial and the handle of a slider.
    static let pointer = color(dark: 0xFFFFFF, light: 0x30363F)
    /// The accent is darker in the light theme, with white text on it, because
    /// light blue is hard to read on a light background.
    static let accent = color(dark: 0x5AA5FF, light: 0x1A66D6)
    static let accentSoft = color(dark: 0x5AA5FF, light: 0x1A66D6, darkOpacity: 0.22, lightOpacity: 0.16)
    static let onAccent = color(dark: 0x071A33, light: 0xFFFFFF)
    static let onAccentMuted = color(dark: 0x123A6B, light: 0xD5E4FB)
    static let onAccentSoft = color(dark: 0xCFE3FB, light: 0x274F86)
    static let problem = color(dark: 0xFF6B70, light: 0xC4252D)
    static let text = color(dark: 0xECEEF1, light: 0x1B1F25)
    static let secondary = color(dark: 0xC9CDD3, light: 0x3B414A)
    static let muted = color(dark: 0xA0A5AD, light: 0x5A616B)
    static let disabled = color(dark: 0x63676E, light: 0xA2A8B0)
    /// For X, Y and Z.
    static let axes = [
        color(dark: 0xF2555A, light: 0xCF3A40),
        color(dark: 0x7CC46A, light: 0x3A7F2B),
        color(dark: 0x8FBCFF, light: 0x2F6FDB),
    ]
    /// The letters on the navigation ball.
    static let onAxis = color(dark: 0x101113, light: 0xFFFFFF)
    /// Behind and around the windows that open over the main one.
    static let backdrop = color(dark: 0x000000, light: lightShade, darkOpacity: 0.45, lightOpacity: 0.3)
    static let shadow = color(dark: 0x000000, light: lightShade, darkOpacity: 0.5, lightOpacity: 0.22)
    /// The menus.
    static let popup = color(dark: 0x2B2E33, light: 0xFFFFFF)
    static let popupEdge = shade(dark: 0.10, light: 0.14)
    static let splitLine = color(dark: 0xE9EEF4, light: 0x3B414A)

    /// The shades in the light theme are this dark blue, made see-through.
    private static let lightShade = 0x141C28

    /// A colour that changes with the theme. The numbers are written as in
    /// web/style.css: two digits each for red, green and blue.
    private static func color(dark: Int, light: Int, darkOpacity: Double = 1, lightOpacity: Double = 1) -> Color {
        let darkColor = makeColor(dark, opacity: darkOpacity)
        let lightColor = makeColor(light, opacity: lightOpacity)
        return Color(nsColor: NSColor(name: nil) { appearance in
            return ShownTheme(appearance) == .dark ? darkColor : lightColor
        })
    }

    /// See-through white in the dark theme and see-through dark blue in the
    /// light one, for things that lie on top of the frame.
    private static func shade(dark: Double, light: Double) -> Color {
        return color(dark: 0xFFFFFF, light: lightShade, darkOpacity: dark, lightOpacity: light)
    }

    private static func makeColor(_ number: Int, opacity: Double) -> NSColor {
        let red = number / 0x10000
        let green = number / 0x100 % 0x100
        let blue = number % 0x100
        return NSColor(
            srgbRed: Double(red) / 255, green: Double(green) / 255, blue: Double(blue) / 255, alpha: opacity
        )
    }

    static var font: Font { Font.custom("AvenirNext-Medium", fixedSize: scaled(12)) }
    static var boldFont: Font { Font.custom("AvenirNext-DemiBold", fixedSize: scaled(12)) }
    static var titleFont: Font { Font.custom("AvenirNext-DemiBold", fixedSize: scaled(13)) }
    static var dialogTitleFont: Font { Font.custom("AvenirNext-DemiBold", fixedSize: scaled(14)) }
    static var smallFont: Font { Font.custom("AvenirNext-Medium", fixedSize: scaled(11)) }

    static var controlHeight: Double { scaled(28.0) }
    static var smallControlHeight: Double { scaled(23.0) }
    static var cornerRadius: Double { scaled(5.0) }
    static var rowCornerRadius: Double { scaled(4.0) }
    static var viewCornerRadius: Double { scaled(8.0) }
}

// MARK: Buttons

/// A flat button with rounded corners. `isOn` fills it with the accent colour.
struct FlatButtonStyle: ButtonStyle {
    var isOn = false
    /// What shows behind the button while the pointer is somewhere else.
    var restingColor = Theme.soft
    var height = Theme.controlHeight
    var sidePadding = scaled(12.0)
    /// True for buttons that take all the width they are given.
    var isWide = true
    @Environment(\.isEnabled) private var isEnabled
    @State private var isHovered = false

    private var isFilled: Bool {
        return isOn && isEnabled
    }

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(isFilled ? Theme.boldFont : Theme.font)
            .lineLimit(1)
            .padding(.horizontal, sidePadding)
            .frame(maxWidth: isWide ? .infinity : nil, minHeight: height, maxHeight: height)
            .background(background(isPressed: configuration.isPressed))
            .clipShape(RoundedRectangle(cornerRadius: Theme.cornerRadius))
            .foregroundStyle(textColor)
            .contentShape(Rectangle())
            .onHover { isHovered = $0 }
    }

    private var textColor: Color {
        if !isEnabled {
            return Theme.disabled
        }
        return isOn ? Theme.onAccent : Theme.text
    }

    private func background(isPressed: Bool) -> Color {
        if isFilled {
            return Theme.accent
        }
        let isLit = (isHovered || isPressed) && isEnabled
        return isLit ? Theme.softHover : restingColor
    }
}

/// A button with a soft background, for windows and the top bar.
struct PanelButton: View {
    var label: String
    var isOn = false
    var isEnabled = true
    var action: () -> Void

    var body: some View {
        Button(label, action: action)
            .buttonStyle(FlatButtonStyle(isOn: isOn))
            .disabled(!isEnabled)
            .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

/// A button that is only a word, for actions beside a heading.
struct WordButton: View {
    var label: String
    var color = Theme.muted
    var hoverColor = Theme.text
    var isEnabled = true
    var action: () -> Void
    @State private var isHovered = false

    private var shownColor: Color {
        if !isEnabled {
            return Theme.disabled
        }
        return isHovered ? hoverColor : color
    }

    var body: some View {
        Button(action: action) {
            Text(label)
                .lineLimit(1)
                .fixedSize()
                .foregroundStyle(shownColor)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!isEnabled)
        .onHover { isHovered = $0 }
    }
}

/// The pictures for icon buttons. The web app uses the same files.
@MainActor
enum Icons {
    /// Kept after the first use, so they aren't read from disk for every redraw.
    private static var loadedPictures: [String: NSImage] = [:]

    static func picture(_ name: String) -> NSImage? {
        if let loaded = loadedPictures[name] {
            return loaded
        }
        guard let address = Bundle.main.url(forResource: name, withExtension: "svg", subdirectory: "icons"),
              let picture = NSImage(contentsOf: address) else {
            return nil
        }
        // A template takes the colour of the text around it.
        picture.isTemplate = true
        loadedPictures[name] = picture
        return picture
    }
}

/// One of the pictures, in the colour of the text around it.
struct Icon: View {
    var name: String
    var size = scaled(18.0)

    var body: some View {
        if let picture = Icons.picture(name) {
            Image(nsImage: picture).resizable().frame(width: size, height: size)
        } else {
            // Missing only when the app was started without build.sh.
            Color.clear.frame(width: size, height: size)
        }
    }
}

/// A button that shows a picture instead of words. Resting the pointer on it
/// shows its name and its shortcut.
struct IconButton: View {
    @ObservedObject var shortcuts: ShortcutStore
    var icon: String
    var label: String
    /// The action in shortcuts.json, or empty text if it has no shortcut.
    var actionId = ""
    var isOn = false
    /// The most important button of a group. It looks the same as a chosen one.
    var isMain = false
    var isEnabled = true
    var iconSize = scaled(18.0)
    var height = scaled(30.0)
    var action: () -> Void

    var body: some View {
        Button(action: action) {
            Icon(name: icon, size: iconSize)
        }
        .buttonStyle(FlatButtonStyle(isOn: isOn || isMain, restingColor: .clear, height: height, sidePadding: 0))
        .disabled(!isEnabled)
        .help(shortcuts.label(label, actionId))
        .accessibilityLabel(label)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

/// A small heading with its tools below it, in the left panel.
struct ToolGroup<Content: View>: View {
    var title: String
    @ViewBuilder var content: Content

    private static var columnWidth: Double { scaled(33) }

    var body: some View {
        let column = GridItem(.fixed(Self.columnWidth), spacing: scaled(2))
        VStack(alignment: .leading, spacing: 1) {
            Text(title)
                .font(Theme.smallFont)
                .foregroundStyle(Theme.muted)
                .padding(.leading, scaled(3))
                .frame(height: scaled(15))
            LazyVGrid(columns: [column, column], alignment: .leading, spacing: 1) {
                content
            }
        }
        .padding(.bottom, scaled(9))
    }
}

/// A row of buttons where one is chosen.
struct Segments<Value: Equatable>: View {
    var choices: [(value: Value, label: String)]
    var chosen: Value
    var height = Theme.controlHeight
    var choose: (Value) -> Void

    var body: some View {
        HStack(spacing: scaled(2)) {
            ForEach(choices.indices, id: \.self) { index in
                let choice = choices[index]
                let isOn = choice.value == chosen
                Button(choice.label) { choose(choice.value) }
                    .buttonStyle(FlatButtonStyle(
                        isOn: isOn, restingColor: .clear, height: height,
                        sidePadding: scaled(height < Theme.controlHeight ? 8 : 12), isWide: false
                    ))
                    .fixedSize(horizontal: true, vertical: false)
                    .accessibilityAddTraits(isOn ? .isSelected : [])
            }
        }
    }
}

// MARK: Numbers

/// Rounds to the nearest step, and keeps the result inside the range.
func roundToStep(_ value: Double, range: ClosedRange<Double>, step: Double) -> Double {
    let steps = ((value - range.lowerBound) / step).rounded()
    let rounded = range.lowerBound + steps * step
    return min(max(rounded, range.lowerBound), range.upperBound)
}

private func share(of value: Double, in range: ClosedRange<Double>) -> Double {
    let position = (value - range.lowerBound) / (range.upperBound - range.lowerBound)
    return min(max(position, 0), 1)
}

/// A round control. Drag it up or right for more, or type a number below it.
struct Dial: View {
    var label: String
    var value: Double
    var range: ClosedRange<Double>
    var step: Double
    var isEnabled = true
    /// The value with its unit.
    var format: (Double) -> String = { String(Int($0.rounded())) }
    /// The number to edit, when it isn't `value` itself.
    var typedNumber: Double?
    /// What to do with a typed number, when it isn't `change` itself.
    var changeTyped: ((Double) -> Void)?
    var change: (Double) -> Void

    @State private var valueAtDragStart: Double?
    @State private var isHovered = false

    private static let dragForFullTurn = 160.0
    private static var pictureSize: CGSize { CGSize(width: scaled(48), height: scaled(42)) }
    private static var center: CGPoint { CGPoint(x: scaled(24), y: scaled(23)) }
    private static var trackRadius: Double { scaled(19.0) }
    private static var knobRadius: Double { scaled(13.5) }
    private static let startDegrees = -225.0
    private static let turnDegrees = 270.0

    private func changeRounded(_ newValue: Double) {
        let rounded = roundToStep(newValue, range: range, step: step)
        if rounded != value {
            change(rounded)
        }
    }

    private func useTyped(_ number: Double) {
        if let changeTyped {
            changeTyped(number)
        } else {
            changeRounded(number)
        }
    }

    var body: some View {
        VStack(spacing: 0) {
            face
                .frame(width: Dial.pictureSize.width, height: Dial.pictureSize.height)
                .contentShape(Rectangle())
                .onHover { isHovered = $0 }
                .gesture(DragGesture(minimumDistance: 0).onChanged(continueDrag).onEnded { _ in valueAtDragStart = nil })
                .accessibilityElement()
                .accessibilityLabel(label)
                .accessibilityValue(format(value))
                .accessibilityAdjustableAction { direction in
                    changeRounded(direction == .increment ? value + step : value - step)
                }
            NumberBox(name: label, number: typedNumber ?? value, shownText: format(value),
                      alignment: .center, height: scaled(17), change: useTyped)
            Text(label).font(Theme.smallFont).foregroundStyle(Theme.muted).lineLimit(1).fixedSize()
        }
        // Dials in a row share its width equally, also when a scroll bar takes some.
        .frame(minWidth: 0, maxWidth: .infinity)
        .opacity(isEnabled ? 1 : 0.4)
        .disabled(!isEnabled)
    }

    private func continueDrag(_ drag: DragGesture.Value) {
        let start = valueAtDragStart ?? value
        valueAtDragStart = start
        let distance = drag.translation.width - drag.translation.height
        changeRounded(start + distance / Dial.dragForFullTurn * (range.upperBound - range.lowerBound))
    }

    private var face: some View {
        Canvas { context, _ in
            let end = Dial.startDegrees + Dial.turnDegrees * share(of: value, in: range)
            let trackStyle = StrokeStyle(lineWidth: scaled(3))
            context.stroke(arc(to: Dial.startDegrees + Dial.turnDegrees), with: .color(Theme.track), style: trackStyle)
            context.stroke(arc(to: end), with: .color(Theme.accent), style: trackStyle)

            let knob = CGRect(
                x: Dial.center.x - Dial.knobRadius, y: Dial.center.y - Dial.knobRadius,
                width: Dial.knobRadius * 2, height: Dial.knobRadius * 2
            )
            context.fill(Path(ellipseIn: knob), with: .color(Theme.dialFace))
            if isHovered {
                context.fill(Path(ellipseIn: knob), with: .color(Theme.soft))
            }
            var pointer = Path()
            pointer.move(to: place(at: end, radius: Dial.knobRadius - scaled(7)))
            pointer.addLine(to: place(at: end, radius: Dial.knobRadius - scaled(2)))
            context.stroke(pointer, with: .color(Theme.pointer), style: StrokeStyle(lineWidth: scaled(2.2), lineCap: .round))
        }
    }

    private func arc(to endDegrees: Double) -> Path {
        var path = Path()
        // SwiftUI measures downward, so "clockwise: false" turns to the right.
        path.addArc(center: Dial.center, radius: Dial.trackRadius, startAngle: .degrees(Dial.startDegrees),
                    endAngle: .degrees(endDegrees), clockwise: false)
        return path
    }

    private func place(at degrees: Double, radius: Double) -> CGPoint {
        let radians = degrees * .pi / 180
        return CGPoint(x: Dial.center.x + radius * cos(radians), y: Dial.center.y + radius * sin(radians))
    }
}

/// Dials beside each other, with equal room around each.
struct DialRow<Content: View>: View {
    @ViewBuilder var content: Content

    var body: some View {
        HStack(spacing: 0) {
            content
        }
        .padding(.bottom, scaled(8))
    }
}

/// A thin slider with its name before it, and its value and shortcut after it.
struct ValueSlider: View {
    var label: String
    var value: Double
    var range: ClosedRange<Double>
    var step: Double
    var format: (Double) -> String
    /// A short note at the end, such as a shortcut.
    var hint: String
    var change: (Double) -> Void

    var body: some View {
        HStack(spacing: scaled(9)) {
            Text(label).frame(width: scaled(46), alignment: .leading)
            SliderTrack(label: label, value: value, range: range, step: step, format: format, change: change)
            Text(format(value)).frame(width: scaled(38), alignment: .trailing)
            Text(hint).foregroundStyle(Theme.muted).frame(width: scaled(22), alignment: .trailing)
        }
        .lineLimit(1)
        .frame(height: scaled(28))
    }
}

/// The part of a slider that is dragged.
struct SliderTrack: View {
    /// Read aloud by VoiceOver, because the track itself doesn't show it.
    var label: String
    var value: Double
    var range: ClosedRange<Double>
    var step: Double
    var format: (Double) -> String
    var change: (Double) -> Void

    private static var thumbSize: CGSize { CGSize(width: scaled(8), height: scaled(14)) }

    var body: some View {
        GeometryReader { box in
            let thumb = SliderTrack.thumbSize
            let roomToMove = max(box.size.width - thumb.width, 1)
            let thumbLeft = roomToMove * share(of: value, in: range)
            ZStack(alignment: .leading) {
                Capsule().fill(Theme.track).frame(height: scaled(4))
                Capsule().fill(Theme.accent).frame(width: thumbLeft + thumb.width / 2, height: scaled(4))
                RoundedRectangle(cornerRadius: scaled(3)).fill(Theme.pointer)
                    .frame(width: thumb.width, height: thumb.height)
                    .offset(x: thumbLeft)
            }
            .frame(maxHeight: .infinity)
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0).onChanged { drag in
                let position = (drag.location.x - thumb.width / 2) / roomToMove
                let wanted = range.lowerBound + position * (range.upperBound - range.lowerBound)
                change(roundToStep(wanted, range: range, step: step))
            })
        }
        .accessibilityElement()
        .accessibilityLabel(label)
        .accessibilityValue(format(value))
        .accessibilityAdjustableAction { direction in
            let wanted = direction == .increment ? value + step : value - step
            change(roundToStep(wanted, range: range, step: step))
        }
    }
}

/// A number that can be clicked and typed over.
struct NumberBox: View {
    var name: String
    var number: Double?
    /// What to show while nobody is typing, such as the number with its unit.
    var shownText: String
    var alignment = TextAlignment.trailing
    var height = scaled(20.0)
    var change: (Double) -> Void
    @State private var text = ""
    @State private var isHovered = false
    @FocusState private var isFocused: Bool
    @Environment(\.isBehindDialog) private var isBehindDialog

    /// Up to six digits, without zeros at the end.
    private var editedText: String {
        guard let number else {
            return ""
        }
        return String(format: "%g", number)
    }

    /// Uses what was typed. Anything that isn't a number is thrown away.
    private func finish() {
        if text != editedText, let typed = Double(text), typed.isFinite {
            change(typed)
        }
        text = shownText
    }

    var body: some View {
        TextField(name, text: $text)
            .textFieldStyle(.plain)
            .labelsHidden()
            .multilineTextAlignment(alignment)
            .padding(.horizontal, scaled(3))
            .frame(height: height)
            .background(isHovered || isFocused ? Theme.field : Color.clear)
            .clipShape(RoundedRectangle(cornerRadius: scaled(3)))
            .onHover { isHovered = $0 }
            .disabled(number == nil || isBehindDialog)
            .focused($isFocused)
            .onAppear { text = shownText }
            .onChange(of: shownText) {
                if !isFocused {
                    text = shownText
                }
            }
            .onChange(of: isFocused) {
                if isFocused {
                    text = editedText
                } else {
                    finish()
                }
            }
            .onSubmit { isFocused = false }
    }
}

/// Three number boxes for X, Y and Z.
struct NumberRow: View {
    var label: String
    var numbers: [Double]?
    var change: ([Double]) -> Void

    private static let axisNames = ["X", "Y", "Z"]

    var body: some View {
        AxisRow(label: label) { axis in
            NumberBox(name: "\(label) \(NumberRow.axisNames[axis])", number: numbers?[axis], shownText: shownText(axis)) { newNumber in
                guard var changed = numbers else {
                    return
                }
                changed[axis] = newNumber
                change(changed)
            }
        }
    }

    private func shownText(_ axis: Int) -> String {
        guard let numbers else {
            return ""
        }
        return String(format: "%.3f", numbers[axis])
    }
}

/// A name, and then something for each of X, Y and Z in equal columns.
struct AxisRow<Cell: View>: View {
    var label: String
    @ViewBuilder var cell: (Int) -> Cell

    var body: some View {
        HStack(spacing: scaled(4)) {
            Text(label).foregroundStyle(Theme.muted).frame(width: scaled(62), alignment: .leading)
            ForEach(0..<3, id: \.self) { axis in
                cell(axis).frame(maxWidth: .infinity, alignment: .trailing)
            }
        }
        .frame(height: scaled(22))
    }
}

// MARK: Sections

/// A titled part of the right panel, with a line above it. `actions` go beside
/// the title.
struct PanelSection<Actions: View, Content: View>: View {
    var title: String
    @ViewBuilder var actions: Actions
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            SectionTitle(title: title) { actions }.padding(.bottom, scaled(6))
            content
        }
        .sectionFrame()
    }
}

extension PanelSection where Actions == EmptyView {
    init(title: String, @ViewBuilder content: () -> Content) {
        self.init(title: title, actions: { EmptyView() }, content: content)
    }
}

struct SectionTitle<Actions: View>: View {
    var title: String
    @ViewBuilder var actions: Actions

    var body: some View {
        HStack(spacing: scaled(14)) {
            Text(title).font(Theme.titleFont).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
            actions
        }
    }
}

extension View {
    /// The space and the line around each section of the right panel.
    func sectionFrame() -> some View {
        frame(maxWidth: .infinity, alignment: .leading)
            .padding(.top, scaled(12))
            .padding(.bottom, scaled(13))
            .overlay(alignment: .top) { Theme.line.frame(height: 1) }
    }
}

/// A name on the left and a control on the right.
struct LabelledRow<Content: View>: View {
    var label: String
    @ViewBuilder var content: Content

    var body: some View {
        HStack(spacing: scaled(12)) {
            Text(label).foregroundStyle(Theme.muted).lineLimit(1).fixedSize()
            Spacer(minLength: 0)
            content
        }
        .frame(height: Theme.smallControlHeight)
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
            Text(value)
        }
        .frame(height: scaled(20))
    }
}

struct PanelToggle: View {
    var label: String
    var isOn: Bool
    var change: (Bool) -> Void

    var body: some View {
        Toggle(label, isOn: Binding(get: { isOn }, set: change))
            .toggleStyle(.checkbox)
            .tint(Theme.accent)
            .frame(maxWidth: .infinity, minHeight: scaled(22), alignment: .leading)
    }
}

/// A row of round buttons where one is chosen.
struct RadioButtons<Value: Hashable>: View {
    /// Read aloud by VoiceOver, because the row itself doesn't show it.
    var label: String
    var choices: [(value: Value, label: String)]
    var chosen: Value
    var choose: (Value) -> Void

    var body: some View {
        Picker(label, selection: Binding(get: { chosen }, set: choose)) {
            ForEach(choices, id: \.value) { choice in
                Text(choice.label).padding(.trailing, scaled(10)).tag(choice.value)
            }
        }
        .pickerStyle(.radioGroup)
        .horizontalRadioGroupLayout()
        .labelsHidden()
        .tint(Theme.accent)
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

func formatPercent(_ share: Double) -> String {
    return "\(Int((share * 100).rounded()))%"
}

func formatCount(_ count: Int) -> String {
    return count.formatted(.number)
}
