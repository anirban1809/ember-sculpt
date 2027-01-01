import SwiftUI

/// Where the scene's axes point on screen. Kept apart from AppModel, so turning
/// the camera redraws the ball and not every panel.
@MainActor
final class ViewDirection: ObservableObject {
    /// For X, Y and Z: how far right, how far up, and how far toward the viewer.
    @Published var axes = [SIMD3<Float>(1, 0, 0), SIMD3<Float>(0, 1, 0), SIMD3<Float>(0, 0, 1)]
}

/// The small ball in the corner of the main view. Drag it to orbit, or click an
/// axis to look straight along it.
struct NavigationBall: View {
    static var size: Double { scaled(92.0) }

    @ObservedObject var direction: ViewDirection
    /// Given how far the pointer moved.
    var orbit: (CGSize) -> Void
    /// Given the name of a view.
    var look: (String) -> Void

    @State private var hoveredEnd: String?
    @State private var isHovered = false
    @State private var lastDrag = CGSize.zero
    @State private var isDragging = false

    private static var middle: Double { size / 2 }
    private static var reach: Double { scaled(33.0) }
    private static var endRadius: Double { scaled(8.0) }
    /// The far ends are small rings until the pointer is on them.
    private static var plainEndRadius: Double { scaled(4.5) }
    /// Moving less than this still counts as a click.
    private static let longestClick = 3.0
    /// An axis this close to pointing at the viewer is already looked along.
    private static let straightOn: Float = 0.999

    private struct AxisEnd {
        var label: String
        var axis: Int
        var side: Float
        var view: String
    }

    private struct PlacedEnd {
        var end: AxisEnd
        var place: CGPoint
        var nearness: Float
    }

    private static let ends = [
        AxisEnd(label: "X", axis: 0, side: 1, view: "right"),
        AxisEnd(label: "Y", axis: 1, side: 1, view: "back"),
        AxisEnd(label: "Z", axis: 2, side: 1, view: "top"),
        AxisEnd(label: "-X", axis: 0, side: -1, view: "left"),
        AxisEnd(label: "-Y", axis: 1, side: -1, view: "front"),
        AxisEnd(label: "-Z", axis: 2, side: -1, view: "bottom"),
    ]

    var body: some View {
        Canvas { context, _ in
            draw(context)
        }
        .frame(width: NavigationBall.size, height: NavigationBall.size)
        .contentShape(Circle())
        .onContinuousHover { phase in
            switch phase {
            case .active(let place):
                isHovered = true
                hoveredEnd = findEnd(at: place)?.end.label
            case .ended:
                isHovered = false
                hoveredEnd = nil
            }
        }
        .gesture(DragGesture(minimumDistance: 0).onChanged(continueDrag).onEnded(endDrag))
        .help("Drag to orbit. Click an axis to look along it.")
        .accessibilityElement()
        .accessibilityLabel("Direction of the axes. The View menu has the same views.")
    }

    /// Far ends first, so that near ones cover them.
    private var placedEnds: [PlacedEnd] {
        let placed = NavigationBall.ends.map { end in
            let pointing = direction.axes[end.axis] * end.side
            let place = CGPoint(
                x: NavigationBall.middle + Double(pointing.x) * NavigationBall.reach,
                y: NavigationBall.middle - Double(pointing.y) * NavigationBall.reach
            )
            return PlacedEnd(end: end, place: place, nearness: pointing.z)
        }
        return placed.sorted { $0.nearness < $1.nearness }
    }

    private func findEnd(at place: CGPoint) -> PlacedEnd? {
        return placedEnds.last { placed in
            hypot(placed.place.x - place.x, placed.place.y - place.y) <= NavigationBall.endRadius + 1
        }
    }

    // MARK: Drawing

    private func circle(at center: CGPoint, radius: Double) -> Path {
        return Path(ellipseIn: CGRect(x: center.x - radius, y: center.y - radius, width: radius * 2, height: radius * 2))
    }

    private func draw(_ context: GraphicsContext) {
        let middle = CGPoint(x: NavigationBall.middle, y: NavigationBall.middle)
        if isHovered {
            context.fill(circle(at: middle, radius: NavigationBall.middle - 1), with: .color(Theme.text.opacity(0.1)))
        }
        for placed in placedEnds {
            var faded = context
            faded.opacity = 0.8 + 0.2 * Double(placed.nearness)
            drawEnd(faded, placed, middle)
        }
    }

    private func drawEnd(_ context: GraphicsContext, _ placed: PlacedEnd, _ middle: CGPoint) {
        let color = Theme.axes[placed.end.axis]
        let isPositive = placed.end.side > 0
        let isEndHovered = hoveredEnd == placed.end.label
        if isPositive {
            var line = Path()
            line.move(to: middle)
            line.addLine(to: placed.place)
            context.stroke(line, with: .color(color), lineWidth: scaled(2))
        }
        let isBig = isPositive || isEndHovered
        let shape = circle(at: placed.place, radius: isBig ? NavigationBall.endRadius : NavigationBall.plainEndRadius)
        if isBig {
            context.fill(shape, with: .color(color))
        }
        context.stroke(shape, with: .color(isEndHovered ? Theme.text : color), lineWidth: scaled(1.5))
        if isBig {
            let letter = Text(placed.end.label)
                .font(.system(size: scaled(10), weight: .bold))
                .foregroundColor(Theme.onAxis)
            context.draw(letter, at: placed.place)
        }
    }

    // MARK: Dragging

    private func continueDrag(_ drag: DragGesture.Value) {
        let distance = hypot(drag.translation.width, drag.translation.height)
        if !isDragging && distance < NavigationBall.longestClick {
            return
        }
        isDragging = true
        orbit(CGSize(
            width: drag.translation.width - lastDrag.width,
            height: drag.translation.height - lastDrag.height
        ))
        lastDrag = drag.translation
    }

    private func endDrag(_ drag: DragGesture.Value) {
        let wasClick = !isDragging
        isDragging = false
        lastDrag = .zero
        guard wasClick, let clicked = findEnd(at: drag.startLocation) else {
            return
        }
        let isAlreadyThere = clicked.nearness > NavigationBall.straightOn
        look(isAlreadyThere ? "opposite" : clicked.end.view)
    }
}
