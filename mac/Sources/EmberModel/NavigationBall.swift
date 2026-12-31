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
    static let size = 92.0

    @ObservedObject var direction: ViewDirection
    /// Given how far the pointer moved.
    var orbit: (CGSize) -> Void
    /// Given the name of a view.
    var look: (String) -> Void

    @State private var hoveredEnd: String?
    @State private var isHovered = false
    @State private var lastDrag = CGSize.zero
    @State private var isDragging = false

    private static let middle = size / 2
    private static let reach = 33.0
    private static let endRadius = 9.0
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
    private static let colors = [
        Color(red: 0.878, green: 0.337, blue: 0.357),
        Color(red: 0.514, green: 0.722, blue: 0.247),
        Color(red: 0.310, green: 0.561, blue: 0.902),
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
            context.fill(circle(at: middle, radius: NavigationBall.middle - 1), with: .color(.white.opacity(0.14)))
        }
        for placed in placedEnds {
            var faded = context
            faded.opacity = 0.8 + 0.2 * Double(placed.nearness)
            drawEnd(faded, placed, middle)
        }
    }

    private func drawEnd(_ context: GraphicsContext, _ placed: PlacedEnd, _ middle: CGPoint) {
        let color = NavigationBall.colors[placed.end.axis]
        let isPositive = placed.end.side > 0
        let isEndHovered = hoveredEnd == placed.end.label
        if isPositive {
            var line = Path()
            line.move(to: middle)
            line.addLine(to: placed.place)
            context.stroke(line, with: .color(color), lineWidth: 2.5)
        }
        let shape = circle(at: placed.place, radius: NavigationBall.endRadius)
        context.fill(shape, with: .color(color.opacity(isPositive ? 1 : 0.22)))
        context.stroke(shape, with: .color(color), lineWidth: 1.5)
        // The far ends only show their letter under the pointer.
        if isPositive || isEndHovered {
            let letter = Text(placed.end.label)
                .font(.system(size: 11, weight: .bold))
                .foregroundColor(isEndHovered ? .white : Theme.edge)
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
