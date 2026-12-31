import EmberEngine
import Foundation
import simd

/// The lists the engine can fill in. The numbers match engine/src/interface.rs.
enum EngineList: UInt32 {
    case points = 0
    case triangles = 1
    case lines = 2
    case highlight = 3
    case seams = 4
    case linePoints = 5
}

enum FileFormat: UInt32 {
    case ember = 0
    case obj = 1
}

/// Which side of the split line something is drawn on.
enum ViewSide: UInt32 {
    case both = 0
    case left = 1
    case right = 2
    case hidden = 3
}

/// Something to draw: a part, or the new cage being compared with it.
struct DrawnItem {
    var index: Int
    var id: UInt32
    var version: UInt32
    var side: ViewSide
    var isActive: Bool
}

/// Wraps the Rust engine, so the rest of the app never has to deal with memory
/// addresses. Use it only from the main thread.
final class Engine {
    private let app: OpaquePointer

    init() {
        app = ember_new()
    }

    deinit {
        ember_free(app)
    }

    // MARK: Commands, state and files

    /// Returns true if the command worked. If not, the state's message says why.
    @discardableResult
    func run(_ command: String) -> Bool {
        let bytes = Array(command.utf8)
        return ember_run(app, bytes, bytes.count) == 0
    }

    func open(_ text: String, format: FileFormat, isAppend: Bool) -> Bool {
        let bytes = Array(text.utf8)
        return ember_open(app, bytes, bytes.count, format.rawValue, isAppend) == 0
    }

    func write(format: FileFormat) -> Data {
        let length = ember_write(app, format.rawValue)
        return Data(bytes: ember_text(app), count: length)
    }

    func readState() -> EngineState {
        let length = ember_describe(app)
        let json = Data(bytes: ember_text(app), count: length)
        do {
            return try JSONDecoder().decode(EngineState.self, from: json)
        } catch {
            // Only possible if EngineState.swift no longer matches state.rs.
            fatalError("The engine's state could not be read: \(error)")
        }
    }

    // MARK: Drawing

    func readItems() -> [DrawnItem] {
        var items: [DrawnItem] = []
        for index in 0..<ember_item_count(app) {
            let side = ViewSide(rawValue: ember_item_side(app, index))
            items.append(DrawnItem(
                index: index,
                id: ember_item_id(app, index),
                version: ember_item_version(app, index),
                side: side ?? .hidden,
                isActive: ember_item_is_active(app, index)
            ))
        }
        return items
    }

    /// Fills the lists for one item. Returns a number that changes only when
    /// the item's faces are connected differently.
    func buildItem(_ index: Int) -> UInt32 {
        ember_build_item(app, index)
        return ember_item_layout_version(app, index)
    }

    func buildUv() {
        ember_build_uv(app)
    }

    func buildFloor() {
        ember_build_floor(app)
    }

    func buildUvFrame() {
        ember_build_uv_frame(app)
    }

    func buildBrushCircle() {
        ember_build_brush_circle(app)
    }

    /// The move, rotate or scale handles, as triangles.
    func buildGizmo() {
        ember_build_gizmo(app)
    }

    /// The returned memory belongs to the engine. Copy it before calling the
    /// engine again.
    func readList(_ list: EngineList) -> UnsafeRawBufferPointer {
        let bytesPerNumber = 4
        let length = ember_list_length(app, list.rawValue)
        return UnsafeRawBufferPointer(start: ember_list(app, list.rawValue), count: length * bytesPerNumber)
    }

    func readViewMatrix(view: Int, aspect: Float) -> simd_float4x4 {
        // Metal counts depth from 0 to 1, while WebGL counts from -1 to 1.
        return makeMatrix(ember_view_matrix(app, UInt32(view), aspect, true))
    }

    func readUvMatrix() -> simd_float4x4 {
        return makeMatrix(ember_uv_matrix(app))
    }

    func readViewEye(view: Int) -> SIMD3<Float> {
        guard let numbers = ember_view_eye(app, UInt32(view)) else {
            return SIMD3<Float>(0, 0, 0)
        }
        return SIMD3<Float>(numbers[0], numbers[1], numbers[2])
    }

    /// Continues a smooth camera turn. Returns true while there is more to do.
    func stepCamera(seconds: Double) -> Bool {
        return ember_step_camera(app, Float(seconds))
    }

    /// For the X, Y and Z axes: how far right, up and toward the viewer they point.
    func readAxesOnScreen() -> [SIMD3<Float>] {
        guard let numbers = ember_axes_on_screen(app) else {
            return []
        }
        return (0..<3).map { axis in
            SIMD3<Float>(numbers[axis * 3], numbers[axis * 3 + 1], numbers[axis * 3 + 2])
        }
    }

    private func makeMatrix(_ numbers: UnsafePointer<Float>?) -> simd_float4x4 {
        guard let numbers else {
            return matrix_identity_float4x4
        }
        var matrix = simd_float4x4()
        for column in 0..<4 {
            for row in 0..<4 {
                matrix[column][row] = numbers[column * 4 + row]
            }
        }
        return matrix
    }

    // MARK: The pointer

    func setViewSize(_ size: CGSize) {
        ember_set_view_size(app, Float(size.width), Float(size.height))
    }

    func pointerDown(_ place: CGPoint, isMainButton: Bool, keys: UInt32) {
        ember_pointer_down(app, Float(place.x), Float(place.y), isMainButton, keys)
    }

    func pointerMove(_ place: CGPoint, keys: UInt32) {
        ember_pointer_move(app, Float(place.x), Float(place.y), keys)
    }

    func pointerUp() {
        ember_pointer_up(app)
    }

    func pointerLeave() {
        ember_pointer_leave(app)
    }

    func orbit(_ movement: CGSize) {
        ember_orbit(app, Float(movement.width), Float(movement.height))
    }

    func zoom(_ factor: Double) {
        ember_zoom(app, Float(factor))
    }

    func setUvViewSize(_ size: CGSize) {
        ember_set_uv_view_size(app, Float(size.width), Float(size.height))
    }

    func uvPointerDown(_ place: CGPoint, isMainButton: Bool) {
        ember_uv_pointer_down(app, Float(place.x), Float(place.y), isMainButton)
    }

    func uvPointerMove(_ place: CGPoint) {
        ember_uv_pointer_move(app, Float(place.x), Float(place.y))
    }

    func uvPointerUp() {
        ember_uv_pointer_up(app)
    }

    func uvZoom(_ factor: Double) {
        ember_uv_zoom(app, Float(factor))
    }
}
