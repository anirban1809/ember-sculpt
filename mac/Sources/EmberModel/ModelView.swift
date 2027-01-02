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
    /// Where a drag began, so it keeps going to the same view.
    private var dragRegion: ViewRegion?
    /// Receives key presses, wherever in the window the last click was.
    private var keyMonitor: Any?
    private var lastFrameTime = 0.0
    /// The versions of everything in the last picture.
    private var drawnVersions: [UInt32] = []

    private static let shiftKey: UInt32 = 1
    private static let controlKey: UInt32 = 2
    private static let optionKey: UInt32 = 4

    init(model: AppModel) {
        self.model = model
        super.init(frame: .zero, device: model.renderer.device)
        prepareForDrawing()
        registerForDraggedTypes([.fileURL])
        setAccessibilityLabel("3D view of the model")
    }

    required init(coder: NSCoder) {
        fatalError("This view is only made in code.")
    }

    // MARK: Drawing

    private func readRegions() -> [ViewRegion] {
        let regions = makeViewRegions(size: bounds.size, workspace: model.state.workspace)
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
    /// if the turn isn't finished. Also updates the navigation ball and the
    /// numbers of a gizmo drag, which change with the picture.
    private func continueMovement() {
        // The time since the last picture is long when nothing was moving.
        let longestStep = 1.0 / 30
        let now = CACurrentMediaTime()
        let isTurning = model.engine.stepCamera(seconds: min(now - lastFrameTime, longestStep))
        lastFrameTime = now

        let axes = model.engine.readAxesOnScreen()
        let hasTurned = axes != model.viewDirection.axes
        let drag = model.engine.readDrag()
        // Asking for another picture has no effect while this one is being drawn.
        DispatchQueue.main.async { [self] in
            if hasTurned {
                model.viewDirection.axes = axes
            }
            model.dragReadout.show(drag)
            if isTurning {
                needsDisplay = true
            }
        }
    }

    override func draw(_ dirtyRect: NSRect) {
        continueMovement()
        let pixelsPerPoint = drawableSize.width / max(bounds.width, 1)
        model.renderer.draw(in: self, regions: readRegions(), options: model.drawingOptions, scale: pixelsPerPoint)
        redrawSideViewsAfterChange()
    }

    /// The side views don't turn with the camera, so they are only drawn again
    /// when the model itself looks different.
    private func redrawSideViewsAfterChange() {
        let versions = model.engine.readItems().map(\.version)
        if versions != drawnVersions {
            drawnVersions = versions
            model.sideViews?.needsDisplay = true
        }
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
            let mustDraw = model.engine.pointerMove(point, keys: readHeldKeys(event))
            if !mustDraw {
                return
            }
        }
        // The panels are updated when the drag ends. Doing it for every
        // movement would make the view lag behind the mouse.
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
        if model.isDialogOpen {
            // macOS reports moves even when something else covers this view.
            return
        }
        let mustDraw: Bool
        if let region = findRegion(at: event), region.isMainView {
            mustDraw = model.engine.pointerMove(place(of: event, in: region), keys: readHeldKeys(event))
        } else {
            mustDraw = model.engine.pointerLeave()
        }
        if mustDraw {
            needsDisplay = true
        }
    }

    override func mouseExited(with event: NSEvent) {
        if model.engine.pointerLeave() {
            needsDisplay = true
        }
    }

    // MARK: Files dropped on the view

    /// The files of a drag that can be imported. Others, such as the materials
    /// beside an OBJ file, are left out. The import finds those by itself.
    private func findModels(in drag: NSDraggingInfo) -> [URL] {
        if model.isDialogOpen {
            return []
        }
        let found = drag.draggingPasteboard.readObjects(
            forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]
        )
        let addresses = found as? [URL] ?? []
        return addresses.filter { model.canImport($0) }
    }

    override func draggingEntered(_ drag: NSDraggingInfo) -> NSDragOperation {
        let hasModels = !findModels(in: drag).isEmpty
        model.showModelOverView(hasModels)
        return hasModels ? .copy : []
    }

    override func draggingExited(_ drag: NSDraggingInfo?) {
        model.showModelOverView(false)
    }

    override func draggingEnded(_ drag: NSDraggingInfo) {
        model.showModelOverView(false)
    }

    override func performDragOperation(_ drag: NSDraggingInfo) -> Bool {
        let addresses = findModels(in: drag)
        if addresses.isEmpty {
            return false
        }
        // Finder waits until this function ends, and a big model takes a while.
        DispatchQueue.main.async { [self] in
            model.addModels(at: addresses)
        }
        return true
    }

    // MARK: Zooming

    /// A negative amount moves closer.
    private func zoom(_ amount: Double, at event: NSEvent) {
        if model.isDialogOpen {
            return
        }
        let factor = exp(amount * model.preferences.zoomSpeed)
        let region = findRegion(at: event)
        var pointer: CGPoint?
        if let region, model.preferences.zoomsToPointer {
            pointer = place(of: event, in: region)
        }
        if region?.kind == .uvLayout {
            model.engine.uvZoom(factor, toward: pointer)
        } else {
            model.engine.zoom(factor, toward: pointer)
        }
        needsDisplay = true
    }

    override func scrollWheel(with event: NSEvent) {
        // A trackpad sends many small steps. A mouse wheel sends a few big ones.
        let speed = event.hasPreciseScrollingDeltas ? 0.004 : 0.05
        let direction = model.preferences.reversesScroll ? 1.0 : -1.0
        zoom(direction * event.scrollingDeltaY * speed, at: event)
    }

    override func magnify(with event: NSEvent) {
        zoom(-event.magnification, at: event)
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
        guard let window, event.window === window, !model.isDialogOpen, !model.menus.isOpen else {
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
