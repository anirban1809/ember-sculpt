import MetalKit
import SwiftUI

/// Puts the Metal view inside SwiftUI.
struct ModelView: NSViewRepresentable {
    @ObservedObject var model: AppModel

    func makeNSView(context: Context) -> DrawingView {
        return DrawingView(model: model)
    }

    // SwiftUI calls this after every change to the model.
    func updateNSView(_ view: DrawingView, context: Context) {
        view.needsDisplay = true
    }
}

/// Draws the views, and passes the mouse, trackpad and keyboard to the engine.
final class DrawingView: MTKView {
    private let model: AppModel
    private var renderer: Renderer?
    /// Where a drag began, so it keeps going to the same view.
    private var dragRegion: ViewRegion?
    /// Receives key presses, wherever in the window the last click was.
    private var keyMonitor: Any?
    private var lastFrameTime = 0.0

    private static let shiftKey: UInt32 = 1
    private static let controlKey: UInt32 = 2
    private static let optionKey: UInt32 = 4

    init(model: AppModel) {
        self.model = model
        super.init(frame: .zero, device: MTLCreateSystemDefaultDevice())
        colorPixelFormat = Renderer.colorFormat
        depthStencilPixelFormat = Renderer.depthFormat
        sampleCount = Renderer.samplesPerPixel
        // This colour shows in the thin gaps between the views.
        clearColor = MTLClearColor(red: 0.09, green: 0.094, blue: 0.102, alpha: 1)
        // Draw only after a change, instead of 60 times a second.
        isPaused = true
        enableSetNeedsDisplay = true
        do {
            guard let device else {
                throw RendererError.noGraphics
            }
            renderer = try Renderer(engine: model.engine, device: device)
        } catch {
            fatalError("Ember Model could not start drawing. \(error.localizedDescription)")
        }
        setAccessibilityLabel("3D view of the model")
    }

    required init(coder: NSCoder) {
        fatalError("This view is only made in code.")
    }

    // MARK: Drawing

    private func readRegions() -> [ViewRegion] {
        let regions = makeViewRegions(
            size: bounds.size, workspace: model.state.workspace, wantsSideViews: model.showsSideViews
        )
        for region in regions {
            if region.isMainView {
                model.engine.setViewSize(region.frame.size)
            } else if region.kind == .uvLayout {
                model.engine.setUvViewSize(region.frame.size)
            }
        }
        return regions
    }

    /// Moves a turning camera a little further, and asks for the next picture
    /// if the turn isn't finished.
    private func continueCameraTurn() {
        // The time since the last picture is long when nothing was moving.
        let longestStep = 1.0 / 30
        let now = CACurrentMediaTime()
        let isTurning = model.engine.stepCamera(seconds: min(now - lastFrameTime, longestStep))
        lastFrameTime = now

        let axes = model.engine.readAxesOnScreen()
        let hasTurned = axes != model.viewDirection.axes
        // Asking for another picture has no effect while this one is being drawn.
        DispatchQueue.main.async { [self] in
            if hasTurned {
                model.viewDirection.axes = axes
            }
            if isTurning {
                needsDisplay = true
            }
        }
    }

    override func draw(_ dirtyRect: NSRect) {
        continueCameraTurn()
        let state = model.state
        let settings = model.settings
        let isUvWorkspace = state.workspace == .uv
        let options = DrawingOptions(
            shading: settings.shading,
            showsWires: settings.showsWires,
            showsChecker: isUvWorkspace && settings.showsChecker && state.uv != nil && state.colorBy == "material",
            showsUvChecker: settings.showsUvChecker,
            showsSeams: isUvWorkspace && settings.showsSeams,
            changeCount: state.changeCount,
            splitShare: settings.splitShare,
            // Parts are only picked in the Model workspace. The others work on the active part.
            selectedPart: state.workspace == .model && state.hasParts && state.isPartSelected ? state.activePart : nil
        )
        let pixelsPerPoint = drawableSize.width / max(bounds.width, 1)
        renderer?.draw(in: self, regions: readRegions(), options: options, scale: pixelsPerPoint)
    }

    override func setFrameSize(_ newSize: NSSize) {
        super.setFrameSize(newSize)
        needsDisplay = true
    }

    // MARK: Mouse

    override var acceptsFirstResponder: Bool {
        return true
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        model.drawingView = self
        window?.makeFirstResponder(self)
        listenForKeys()
    }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        for area in trackingAreas {
            removeTrackingArea(area)
        }
        let options: NSTrackingArea.Options = [.mouseMoved, .mouseEnteredAndExited, .activeInKeyWindow, .inVisibleRect]
        addTrackingArea(NSTrackingArea(rect: .zero, options: options, owner: self))
    }

    /// Where the mouse is, measured from the top left as the engine expects.
    private func place(of event: NSEvent) -> CGPoint {
        let fromBottom = convert(event.locationInWindow, from: nil)
        return CGPoint(x: fromBottom.x, y: bounds.height - fromBottom.y)
    }

    private func place(of event: NSEvent, in region: ViewRegion) -> CGPoint {
        let point = place(of: event)
        return CGPoint(x: point.x - region.frame.minX, y: point.y - region.frame.minY)
    }

    private func findRegion(at event: NSEvent) -> ViewRegion? {
        let point = place(of: event)
        return readRegions().first { $0.frame.contains(point) }
    }

    private func readHeldKeys(_ event: NSEvent) -> UInt32 {
        var keys: UInt32 = 0
        if event.modifierFlags.contains(.shift) {
            keys += DrawingView.shiftKey
        }
        if event.modifierFlags.contains(.control) {
            keys += DrawingView.controlKey
        }
        if event.modifierFlags.contains(.option) {
            keys += DrawingView.optionKey
        }
        return keys
    }

    private func startDrag(_ event: NSEvent) {
        window?.makeFirstResponder(self)
        guard let region = findRegion(at: event) else {
            return
        }
        if region.kind == .scene && !region.isMainView {
            model.run("view \(region.label.lowercased())")
            return
        }
        dragRegion = region
        let point = place(of: event, in: region)
        // macOS reports Control with a click as a right click. It should still
        // carve while sculpting, so look at which button was really pressed.
        let isMainButton = event.type == .leftMouseDown
        if region.kind == .uvLayout {
            model.engine.uvPointerDown(point, isMainButton: isMainButton)
        } else {
            model.engine.pointerDown(point, isMainButton: isMainButton, keys: readHeldKeys(event))
        }
        model.refresh()
    }

    private func continueDrag(_ event: NSEvent) {
        guard let region = dragRegion else {
            return
        }
        let point = place(of: event, in: region)
        if region.kind == .uvLayout {
            model.engine.uvPointerMove(point)
            // The layout is redrawn only when the state's change count goes up.
            model.refresh()
        } else {
            model.engine.pointerMove(point, keys: readHeldKeys(event))
            let mayBeUsingGizmo = model.state.workspace == .model && model.state.tool != "select"
            if mayBeUsingGizmo {
                // Keeps the numbers in the panel and below the model up to date.
                model.refresh()
            }
        }
        needsDisplay = true
    }

    private func endDrag() {
        guard let region = dragRegion else {
            return
        }
        if region.kind == .uvLayout {
            model.engine.uvPointerUp()
        } else {
            model.engine.pointerUp()
        }
        dragRegion = nil
        model.refresh()
    }

    override func mouseDown(with event: NSEvent) { startDrag(event) }
    override func mouseDragged(with event: NSEvent) { continueDrag(event) }
    override func mouseUp(with event: NSEvent) { endDrag() }
    override func rightMouseDown(with event: NSEvent) { startDrag(event) }
    override func rightMouseDragged(with event: NSEvent) { continueDrag(event) }
    override func rightMouseUp(with event: NSEvent) { endDrag() }
    override func otherMouseDown(with event: NSEvent) { startDrag(event) }
    override func otherMouseDragged(with event: NSEvent) { continueDrag(event) }
    override func otherMouseUp(with event: NSEvent) { endDrag() }

    override func mouseMoved(with event: NSEvent) {
        if let region = findRegion(at: event), region.isMainView {
            model.engine.pointerMove(place(of: event, in: region), keys: readHeldKeys(event))
        } else {
            model.engine.pointerLeave()
        }
        needsDisplay = true
    }

    override func mouseExited(with event: NSEvent) {
        model.engine.pointerLeave()
        needsDisplay = true
    }

    // MARK: Zooming

    private func zoom(_ factor: Double, at event: NSEvent) {
        if findRegion(at: event)?.kind == .uvLayout {
            model.engine.uvZoom(factor)
        } else {
            model.engine.zoom(factor)
        }
        needsDisplay = true
    }

    override func scrollWheel(with event: NSEvent) {
        // A trackpad sends many small steps. A mouse wheel sends a few big ones.
        let speed = event.hasPreciseScrollingDeltas ? 0.004 : 0.05
        zoom(exp(-event.scrollingDeltaY * speed), at: event)
    }

    override func magnify(with event: NSEvent) {
        zoom(exp(-event.magnification), at: event)
    }

    // MARK: Keyboard

    private func listenForKeys() {
        if let keyMonitor {
            NSEvent.removeMonitor(keyMonitor)
        }
        keyMonitor = nil
        if window == nil {
            return
        }
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
            let wasUsed = self?.useShortcut(event) ?? false
            return wasUsed ? nil : event
        }
    }

    /// Returns false if the key press should go on to where it was headed.
    private func useShortcut(_ event: NSEvent) -> Bool {
        guard let window, event.window === window, window.attachedSheet == nil else {
            return false
        }
        let isTyping = window.firstResponder is NSTextView
        guard !isTyping, let keys = readKeys(event) else {
            return false
        }
        let isInView = window.firstResponder === self
        if keysUsedByControls.contains(keys) && !isInView {
            return false
        }
        guard let action = model.shortcuts.findAction(keys: keys, workspace: model.state.workspace) else {
            return false
        }
        model.perform(action)
        return true
    }
}
