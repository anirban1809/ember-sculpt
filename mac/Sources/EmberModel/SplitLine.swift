import AppKit
import SwiftUI

/// The line between the original faces on the left and the projected faces on
/// the right. It can be dragged sideways.
struct SplitLine: View {
    var frame: CGRect
    /// How far across the main view the line is, from 0 to 1.
    var share: Double
    var originalFaces: Int
    var projectedFaces: Int
    var move: (Double) -> Void

    @State private var isHovered = false

    /// Wider than the line itself, so it is easy to grab.
    private static var grabWidth: Double { scaled(13.0) }
    private static var labelGap: Double { scaled(10.0) }
    private static var labelWidth: Double { scaled(200.0) }
    private static var labelHeight: Double { scaled(22.0) }
    private static var labelBottom: Double { scaled(12.0) }
    private static let keyStep = 0.02
    static let coordinateSpace = "views"

    var body: some View {
        let lineX = frame.minX + frame.width * share
        let labelY = frame.maxY - SplitLine.labelBottom - SplitLine.labelHeight
        ZStack(alignment: .topLeading) {
            ViewLabel(text: "Original · \(formatCount(originalFaces)) faces")
                .frame(width: SplitLine.labelWidth, height: SplitLine.labelHeight, alignment: .trailing)
                .offset(x: lineX - SplitLine.labelGap - SplitLine.labelWidth, y: labelY)
            ViewLabel(text: "Projected · \(formatCount(projectedFaces)) faces")
                .frame(width: SplitLine.labelWidth, height: SplitLine.labelHeight, alignment: .leading)
                .offset(x: lineX + SplitLine.labelGap, y: labelY)
            line.offset(x: lineX - SplitLine.grabWidth / 2)
        }
    }

    private var line: some View {
        let color = isHovered ? Theme.accent : Theme.splitLine
        return ZStack {
            color.frame(width: 1)
            Capsule().fill(color).frame(width: scaled(5), height: scaled(36))
        }
        .frame(width: SplitLine.grabWidth, height: frame.height)
        .contentShape(Rectangle())
        .onHover { isInside in
            isHovered = isInside
            let cursor = isInside ? NSCursor.resizeLeftRight : NSCursor.arrow
            cursor.set()
        }
        .gesture(
            DragGesture(minimumDistance: 0, coordinateSpace: .named(SplitLine.coordinateSpace)).onChanged { drag in
                move((drag.location.x - frame.minX) / frame.width)
            }
        )
        .accessibilityElement()
        .accessibilityLabel("Line between the original and projected faces")
        .accessibilityValue(formatPercent(share))
        .accessibilityAdjustableAction { direction in
            move(direction == .increment ? share + SplitLine.keyStep : share - SplitLine.keyStep)
        }
    }
}
