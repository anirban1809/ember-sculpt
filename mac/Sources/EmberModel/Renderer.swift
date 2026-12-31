import MetalKit

/// The values the drawing programs need. This must match DrawingSettings in
/// DrawingPrograms.swift.
struct DrawingSettings {
    var viewMatrix = matrix_identity_float4x4
    var eye = SIMD4<Float>(0, 0, 1, 1)
    var fixedColor = SIMD4<Float>(0, 0, 0, 1)
    var shading: Int32 = 0
    var showsChecker: Int32 = 0
    var isFlat: Int32 = 0
    var usesFixedColor: Int32 = 0
    var fadeDistance: Float = 0
}

/// What to show, chosen in the panels.
struct DrawingOptions {
    var shading: Shading
    var showsWires: Bool
    var showsChecker: Bool
    var showsUvChecker: Bool
    var showsSeams: Bool
    var changeCount: Int
    /// How far across the main view the split line is, from 0 to 1.
    var splitShare: Double
    /// The index of the part to highlight as selected, or nil for none.
    var selectedPart: Int?
}

/// Draws the model with Metal, the graphics system built into macOS.
/// The web app has its own version of this file, written for WebGL.
final class Renderer {
    static let colorFormat = MTLPixelFormat.bgra8Unorm
    static let depthFormat = MTLPixelFormat.depth32Float
    static let samplesPerPixel = 4

    private static let bytesPerPoint = 48
    private static let bytesPerIndex = 4
    private static let background = SIMD4<Float>(0.262, 0.266, 0.277, 1)
    private static let uvBackground = SIMD4<Float>(0.125, 0.129, 0.137, 1)
    /// Light sky blue (#87CEFA), for whatever is selected.
    private static let selectionColor = SIMD3<Float>(0.53, 0.81, 0.98)
    /// The selected part gets a light wash, so its own colours still show.
    private static let selectedPartColor = SIMD4<Float>(selectionColor, 0.25)
    private static let selectedFacesColor = SIMD4<Float>(selectionColor, 0.55)
    private static let selectedIslandColor = SIMD4<Float>(selectionColor, 0.45)

    /// The graphics card's copy of one item.
    private final class StoredItem {
        var version: Int = -1
        var layoutVersion: UInt32?
        var points: MTLBuffer?
        var pointCount = 0
        var indexes: [EngineList: MTLBuffer] = [:]
    }

    private let engine: Engine
    private let device: MTLDevice
    private let queue: MTLCommandQueue
    private let surfacePipeline: MTLRenderPipelineState
    private let depthOnlyPipeline: MTLRenderPipelineState
    private let linePipeline: MTLRenderPipelineState
    private let backgroundPipeline: MTLRenderPipelineState
    private let surfaceDepth: MTLDepthStencilState
    private let lineDepth: MTLDepthStencilState
    private let noDepth: MTLDepthStencilState

    private var storedItems: [UInt32: StoredItem] = [:]
    private let uvItem = StoredItem()
    private let uvFrameItem = StoredItem()
    private let floorItem = StoredItem()
    private let circleItem = StoredItem()
    private let gizmoItem = StoredItem()

    init(engine: Engine, device: MTLDevice) throws {
        guard let queue = device.makeCommandQueue() else {
            throw RendererError.noGraphics
        }
        self.engine = engine
        self.device = device
        self.queue = queue

        let library = try device.makeLibrary(source: drawingPrograms, options: nil)
        func makePipeline(_ place: String, _ color: String, isVisible: Bool = true) throws -> MTLRenderPipelineState {
            let description = MTLRenderPipelineDescriptor()
            description.vertexFunction = library.makeFunction(name: place)
            description.fragmentFunction = library.makeFunction(name: color)
            description.rasterSampleCount = Renderer.samplesPerPixel
            description.depthAttachmentPixelFormat = Renderer.depthFormat
            if let target = description.colorAttachments[0] {
                target.pixelFormat = Renderer.colorFormat
                target.isBlendingEnabled = true
                target.sourceRGBBlendFactor = .sourceAlpha
                target.destinationRGBBlendFactor = .oneMinusSourceAlpha
                target.sourceAlphaBlendFactor = .one
                target.destinationAlphaBlendFactor = .oneMinusSourceAlpha
                if !isVisible {
                    target.writeMask = []
                }
            }
            return try device.makeRenderPipelineState(descriptor: description)
        }
        surfacePipeline = try makePipeline("placeSurface", "colorSurface")
        depthOnlyPipeline = try makePipeline("placeSurface", "colorSurface", isVisible: false)
        linePipeline = try makePipeline("placeLine", "colorLine")
        backgroundPipeline = try makePipeline("placeBackground", "colorBackground")

        func makeDepth(_ comparison: MTLCompareFunction, isStored: Bool) throws -> MTLDepthStencilState {
            let description = MTLDepthStencilDescriptor()
            description.depthCompareFunction = comparison
            description.isDepthWriteEnabled = isStored
            guard let state = device.makeDepthStencilState(descriptor: description) else {
                throw RendererError.noGraphics
            }
            return state
        }
        surfaceDepth = try makeDepth(.less, isStored: true)
        // The highlight lies exactly on the surface, so equal depth must pass.
        lineDepth = try makeDepth(.lessEqual, isStored: true)
        noDepth = try makeDepth(.always, isStored: false)
    }

    // MARK: Copying lists to the graphics card

    private func makeBuffer(_ list: EngineList) -> MTLBuffer? {
        let bytes = engine.readList(list)
        // Metal can't make an empty buffer.
        guard let start = bytes.baseAddress, bytes.count > 0 else {
            return nil
        }
        return device.makeBuffer(bytes: start, length: bytes.count)
    }

    private func storePoints(_ stored: StoredItem, _ list: EngineList) {
        stored.points = makeBuffer(list)
        stored.pointCount = (stored.points?.length ?? 0) / Renderer.bytesPerPoint
    }

    private func storeIndexes(_ stored: StoredItem, _ lists: [EngineList]) {
        for list in lists {
            stored.indexes[list] = makeBuffer(list)
        }
    }

    /// Copies every changed item, and forgets deleted ones.
    private func updateItems(_ items: [DrawnItem]) {
        for item in items {
            let stored = storedItems[item.id] ?? StoredItem()
            storedItems[item.id] = stored
            if item.side == .hidden || stored.version == Int(item.version) {
                continue
            }
            let layoutVersion = engine.buildItem(item.index)
            storePoints(stored, .points)
            storeIndexes(stored, [.highlight])
            if stored.layoutVersion != layoutVersion {
                storeIndexes(stored, [.triangles, .lines, .seams])
            }
            stored.version = Int(item.version)
            stored.layoutVersion = layoutVersion
        }

        let idsInUse = Set(items.map(\.id))
        for id in Array(storedItems.keys) where !idsInUse.contains(id) {
            storedItems[id] = nil
        }
    }

    // MARK: Drawing

    /// Draws every region into the view. `scale` is the pixels per point.
    func draw(in view: MTKView, regions: [ViewRegion], options: DrawingOptions, scale: Double) {
        guard let pass = view.currentRenderPassDescriptor,
              let drawable = view.currentDrawable,
              let commands = queue.makeCommandBuffer(),
              let encoder = commands.makeRenderCommandEncoder(descriptor: pass) else {
            return
        }

        let items = engine.readItems()
        updateItems(items)
        engine.buildFloor()
        storePoints(floorItem, .linePoints)
        engine.buildBrushCircle()
        storePoints(circleItem, .linePoints)
        engine.buildGizmo()
        storePoints(gizmoItem, .linePoints)

        encoder.setFrontFacing(.counterClockwise)
        for region in regions {
            let box = makePixelBox(region.frame, scale: scale, limit: view.drawableSize)
            if box.width == 0 || box.height == 0 {
                continue
            }
            if region.kind == .uvLayout {
                drawUvRegion(encoder, box, options)
            } else {
                drawSceneRegion(encoder, box, region.view, items, options)
            }
        }
        encoder.endEncoding()
        commands.present(drawable)
        commands.commit()
    }

    /// Turns a frame in points into whole pixels that stay inside the picture.
    private func makePixelBox(_ frame: CGRect, scale: Double, limit: CGSize) -> MTLScissorRect {
        let left = min(max(frame.minX * scale, 0), limit.width).rounded()
        let right = min(max(frame.maxX * scale, 0), limit.width).rounded()
        let top = min(max(frame.minY * scale, 0), limit.height).rounded()
        let bottom = min(max(frame.maxY * scale, 0), limit.height).rounded()
        return MTLScissorRect(x: Int(left), y: Int(top), width: Int(right - left), height: Int(bottom - top))
    }

    private func startRegion(_ encoder: MTLRenderCommandEncoder, _ box: MTLScissorRect, _ color: SIMD4<Float>) {
        encoder.setViewport(MTLViewport(
            originX: Double(box.x), originY: Double(box.y),
            width: Double(box.width), height: Double(box.height), znear: 0, zfar: 1
        ))
        encoder.setScissorRect(box)
        encoder.setRenderPipelineState(backgroundPipeline)
        encoder.setDepthStencilState(noDepth)
        var settings = DrawingSettings()
        settings.fixedColor = color
        use(settings, encoder)
        encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
    }

    private func use(_ settings: DrawingSettings, _ encoder: MTLRenderCommandEncoder) {
        var copy = settings
        let length = MemoryLayout<DrawingSettings>.stride
        encoder.setVertexBytes(&copy, length: length, index: 1)
        encoder.setFragmentBytes(&copy, length: length, index: 1)
    }

    private func drawSceneRegion(
        _ encoder: MTLRenderCommandEncoder, _ box: MTLScissorRect, _ view: Int,
        _ items: [DrawnItem], _ options: DrawingOptions
    ) {
        let isMainView = view == 0
        startRegion(encoder, box, Renderer.background)

        var base = DrawingSettings()
        base.viewMatrix = engine.readViewMatrix(view: view, aspect: Float(box.width) / Float(box.height))
        base.eye = SIMD4<Float>(engine.readViewEye(view: view), 1)

        if isMainView {
            // The engine fades the floor out toward its edge, point by point.
            drawLines(encoder, floorItem, base, fadeDistance: 0, depth: lineDepth)
        }
        for item in items {
            guard item.side != .hidden, let stored = storedItems[item.id] else {
                continue
            }
            if !isMainView && item.side == .left {
                // Side views have no split, so they only show the new cage.
                continue
            }
            limitToSide(encoder, box, isMainView ? item.side : .both, splitShare: options.splitShare)

            var surface = base
            surface.shading = options.shading.rawValue
            surface.showsChecker = options.showsChecker && item.isActive ? 1 : 0
            drawSurface(encoder, stored, surface, isDepthOnly: options.shading == .wire, depth: surfaceDepth)

            if options.shading == .wire {
                drawIndexed(encoder, stored, .lines, base, SIMD4<Float>(0.75, 0.80, 0.86, 0.7), lineDepth)
            } else if options.showsWires && item.isActive {
                let strength: Float = isMainView ? 0.55 : 0.28
                drawIndexed(encoder, stored, .lines, base, SIMD4<Float>(0.03, 0.03, 0.04, strength), lineDepth)
            }
            if options.showsSeams && item.isActive {
                drawIndexed(encoder, stored, .seams, base, SIMD4<Float>(0.95, 0.36, 0.32, 1), lineDepth)
            }
            if stored.indexes[.highlight] != nil {
                drawIndexed(encoder, stored, .highlight, base, Renderer.selectedFacesColor, lineDepth)
            } else if item.index == options.selectedPart {
                // Selected faces already show which part is selected.
                drawIndexed(encoder, stored, .triangles, base, Renderer.selectedPartColor, lineDepth)
            }
        }
        limitToSide(encoder, box, .both, splitShare: options.splitShare)
        if isMainView {
            drawLines(encoder, circleItem, base, fadeDistance: 0, depth: lineDepth)
            // The gizmo stays visible, even when its middle is inside the model.
            drawLines(encoder, gizmoItem, base, fadeDistance: 0, depth: noDepth, kind: .triangle)
        }
    }

    /// Limits drawing to one side of the split line, for comparing cages.
    private func limitToSide(
        _ encoder: MTLRenderCommandEncoder, _ box: MTLScissorRect, _ side: ViewSide, splitShare: Double
    ) {
        var limited = box
        let leftWidth = Int((Double(box.width) * splitShare).rounded())
        if side == .left {
            limited.width = leftWidth
        } else if side == .right {
            limited.x = box.x + leftWidth
            limited.width = box.width - leftWidth
        }
        encoder.setScissorRect(limited)
    }

    private func drawUvRegion(_ encoder: MTLRenderCommandEncoder, _ box: MTLScissorRect, _ options: DrawingOptions) {
        startRegion(encoder, box, Renderer.uvBackground)
        if uvItem.version != options.changeCount {
            engine.buildUv()
            storePoints(uvItem, .points)
            storeIndexes(uvItem, [.triangles, .lines, .highlight, .seams])
            uvItem.version = options.changeCount
        }
        engine.buildUvFrame()
        storePoints(uvFrameItem, .linePoints)

        var base = DrawingSettings()
        base.viewMatrix = engine.readUvMatrix()
        drawLines(encoder, uvFrameItem, base, fadeDistance: 0, depth: noDepth)
        var surface = base
        surface.isFlat = 1
        surface.showsChecker = options.showsUvChecker ? 1 : 0
        drawSurface(encoder, uvItem, surface, isDepthOnly: false, depth: noDepth)
        drawIndexed(encoder, uvItem, .highlight, base, Renderer.selectedIslandColor, noDepth)
        drawIndexed(encoder, uvItem, .lines, base, SIMD4<Float>(0.05, 0.07, 0.10, 0.45), noDepth)
        drawIndexed(encoder, uvItem, .seams, base, SIMD4<Float>(0.88, 0.93, 0.98, 0.9), noDepth)
    }

    private func drawSurface(
        _ encoder: MTLRenderCommandEncoder, _ stored: StoredItem, _ settings: DrawingSettings,
        isDepthOnly: Bool, depth: MTLDepthStencilState
    ) {
        encoder.setRenderPipelineState(isDepthOnly ? depthOnlyPipeline : surfacePipeline)
        encoder.setDepthStencilState(depth)
        use(settings, encoder)
        // Pushes surfaces back slightly, so the lines on them stay visible.
        encoder.setDepthBias(2, slopeScale: 1.5, clamp: 0)
        drawIndexes(encoder, stored, .triangles, .triangle)
        encoder.setDepthBias(0, slopeScale: 0, clamp: 0)
    }

    /// Draws one of an item's index lists in a single colour.
    private func drawIndexed(
        _ encoder: MTLRenderCommandEncoder, _ stored: StoredItem, _ list: EngineList,
        _ base: DrawingSettings, _ color: SIMD4<Float>, _ depth: MTLDepthStencilState
    ) {
        var settings = base
        settings.usesFixedColor = 1
        settings.fixedColor = color
        encoder.setRenderPipelineState(linePipeline)
        encoder.setDepthStencilState(depth)
        use(settings, encoder)
        let drawsTriangles = list == .highlight || list == .triangles
        drawIndexes(encoder, stored, list, drawsTriangles ? .triangle : .line)
    }

    private func drawIndexes(
        _ encoder: MTLRenderCommandEncoder, _ stored: StoredItem, _ list: EngineList, _ kind: MTLPrimitiveType
    ) {
        guard let points = stored.points, let indexes = stored.indexes[list] else {
            return
        }
        encoder.setVertexBuffer(points, offset: 0, index: 0)
        encoder.drawIndexedPrimitives(
            type: kind, indexCount: indexes.length / Renderer.bytesPerIndex,
            indexType: .uint32, indexBuffer: indexes, indexBufferOffset: 0
        )
    }

    /// Draws lines or triangles that carry their own colours, such as the floor.
    private func drawLines(
        _ encoder: MTLRenderCommandEncoder, _ stored: StoredItem, _ base: DrawingSettings,
        fadeDistance: Float, depth: MTLDepthStencilState, kind: MTLPrimitiveType = .line
    ) {
        guard let points = stored.points else {
            return
        }
        var settings = base
        settings.fadeDistance = fadeDistance
        encoder.setRenderPipelineState(linePipeline)
        encoder.setDepthStencilState(depth)
        use(settings, encoder)
        encoder.setVertexBuffer(points, offset: 0, index: 0)
        encoder.drawPrimitives(type: kind, vertexStart: 0, vertexCount: stored.pointCount)
    }
}

enum RendererError: LocalizedError {
    case noGraphics

    var errorDescription: String? {
        return "This Mac can't draw 3D graphics with Metal."
    }
}
