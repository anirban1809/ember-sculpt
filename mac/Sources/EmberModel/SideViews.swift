import MetalKit
import SwiftUI

/// The model from the front, the right and the top. Clicking one turns the main
/// view the same way.
struct SideViewsSection: View {
    @ObservedObject var model: AppModel

    private let pictureHeight = scaled(112.0)

    var body: some View {
        PanelSection(title: "Side views", actions: {
            WordButton(label: model.showsSideViews ? "Hide" : "Show") { model.toggleSideViews() }
                .help(model.shortcuts.label("Show or hide side views", "side-views"))
        }, content: {
            if model.showsSideViews {
                ZStack(alignment: .top) {
                    SideViewsPicture(model: model).frame(height: pictureHeight)
                    HStack(spacing: SideView.gap) {
                        ForEach(SideView.allCases, id: \.self) { side in
                            button(for: side)
                        }
                    }
                }
            }
        })
    }

    /// Covers the picture of one view, with the view's name below it.
    private func button(for side: SideView) -> some View {
        Button {
            model.run("view \(side.label.lowercased())")
        } label: {
            VStack(spacing: scaled(4)) {
                Color.clear.frame(height: pictureHeight)
                Text(side.label).font(Theme.smallFont).foregroundStyle(Theme.muted)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help("Look from the \(side.label.lowercased())")
    }
}

/// Puts the Metal view of the side views inside SwiftUI.
private struct SideViewsPicture: NSViewRepresentable {
    @ObservedObject var model: AppModel

    func makeNSView(context: Context) -> SideViewsDrawing {
        return SideViewsDrawing(model: model)
    }

    // SwiftUI calls this after every change to the model.
    func updateNSView(_ view: SideViewsDrawing, context: Context) {
        view.needsDisplay = true
    }
}

/// Draws all three side views in one picture.
final class SideViewsDrawing: MTKView {
    private let model: AppModel

    init(model: AppModel) {
        self.model = model
        super.init(frame: .zero, device: model.renderer.device)
        prepareForDrawing()
        model.sideViews = self
        setAccessibilityElement(false)
    }

    required init(coder: NSCoder) {
        fatalError("This view is only made in code.")
    }

    override func draw(_ dirtyRect: NSRect) {
        let pixelsPerPoint = drawableSize.width / max(bounds.width, 1)
        model.renderer.draw(
            in: self, regions: makeSideViewRegions(size: bounds.size), options: model.drawingOptions, scale: pixelsPerPoint
        )
    }

    override func setFrameSize(_ newSize: NSSize) {
        super.setFrameSize(newSize)
        needsDisplay = true
    }

    // Clicks belong to the buttons that lie on top.
    override func hitTest(_ point: NSPoint) -> NSView? {
        return nil
    }
}

extension MTKView {
    /// Settings that every view drawn by Renderer needs.
    func prepareForDrawing() {
        colorPixelFormat = Renderer.colorFormat
        depthStencilPixelFormat = Renderer.depthFormat
        sampleCount = Renderer.samplesPerPixel
        // The panels use these colours too, so both must mean the same thing.
        colorspace = CGColorSpace(name: CGColorSpace.sRGB)
        // Draw only after a change, instead of 60 times a second.
        isPaused = true
        enableSetNeedsDisplay = true
    }
}
