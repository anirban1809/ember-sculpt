// Loads the Rust engine and wraps its functions, so the rest of the web app
// never has to deal with memory addresses.

const NUMBERS_IN_A_MATRIX = 16;

// These match the list numbers in engine/src/interface.rs.
export const LISTS = { points: 0, triangles: 1, lines: 2, highlight: 3, seams: 4, linePoints: 5 };
export const SIDES = { both: 0, left: 1, right: 2, hidden: 3 };

export async function loadEngine(address) {
  const response = await fetch(address);
  if (!response.ok) {
    throw new Error("The engine file could not be loaded. Run the build script again.");
  }
  const bytes = await response.arrayBuffer();
  const result = await WebAssembly.instantiate(bytes, {});
  return new Engine(result.instance.exports);
}

class Engine {
  constructor(functions) {
    this.functions = functions;
    this.app = functions.ember_new();
  }

  // Copies text into the engine's memory, and cleans up after using it.
  withText(text, useText) {
    return this.withBytes(new TextEncoder().encode(text), useText);
  }

  withBytes(bytes, useBytes) {
    // The engine can't reserve zero bytes, so an empty file still gets one.
    const reservedLength = Math.max(bytes.length, 1);
    const address = this.functions.ember_reserve(reservedLength);
    new Uint8Array(this.functions.memory.buffer, address, bytes.length).set(bytes);
    const result = useBytes(address, bytes.length);
    this.functions.ember_release(address, reservedLength);
    return result;
  }

  readText(length) {
    const address = this.functions.ember_text(this.app);
    const bytes = new Uint8Array(this.functions.memory.buffer, address, length);
    return new TextDecoder().decode(bytes);
  }

  // Returns true if the command worked. If not, the state's message says why.
  run(command) {
    const status = this.withText(command, (address, length) => {
      return this.functions.ember_run(this.app, address, length);
    });
    return status === 0;
  }

  open(text, isAppend) {
    const status = this.withText(text, (address, length) => {
      return this.functions.ember_open(this.app, address, length, isAppend);
    });
    return status === 0;
  }

  write() {
    return this.readText(this.functions.ember_write(this.app));
  }

  // The formats of other 3D tools: { formats, companionEndings }.
  readFormats() {
    return JSON.parse(this.readText(this.functions.ember_describe_formats(this.app)));
  }

  // Imports every model among the files. Each file is { name, bytes }. The others
  // are only used if a model needs them, such as the materials of an OBJ file.
  // Throws an error if a file is so damaged that the engine had to give up on it.
  importFiles(files) {
    for (const file of files) {
      this.withText(file.name, (name, nameLength) => {
        return this.withBytes(file.bytes, (address, length) => {
          return this.functions.ember_give_file(this.app, name, nameLength, address, length);
        });
      });
    }
    return this.functions.ember_import_given(this.app) === 0;
  }

  // Returns a list of { name, bytes }: the model, followed by any files that
  // belong beside it. Returns null if it failed. The state's message says why.
  // `choices` has the value of each control, by the control's id.
  exportFiles(ending, name, choices) {
    const lines = [ending, name];
    for (const [id, value] of Object.entries(choices)) {
      lines.push(`${id} ${value}`);
    }
    const status = this.withText(lines.join("\n"), (address, length) => {
      return this.functions.ember_export(this.app, address, length);
    });
    if (status !== 0) {
      return null;
    }
    const files = [];
    const count = this.functions.ember_exported_count(this.app);
    for (let index = 0; index < count; index += 1) {
      const fileName = this.readText(this.functions.ember_exported_name(this.app, index));
      const address = this.functions.ember_exported(this.app, index);
      const length = this.functions.ember_exported_length(this.app, index);
      // A copy, because the engine's memory may move.
      const bytes = new Uint8Array(this.functions.memory.buffer, address, length).slice();
      files.push({ name: fileName, bytes: bytes });
    }
    return files;
  }

  readState() {
    return JSON.parse(this.readText(this.functions.ember_describe(this.app)));
  }

  // What the gizmo drag in progress has done, or null when there is none.
  // Quick enough to use for every picture, unlike readState.
  readDrag() {
    const length = this.functions.ember_describe_drag(this.app);
    if (length === 0) {
      return null;
    }
    return JSON.parse(this.readText(length));
  }

  // ----- Drawing -----

  readItems() {
    const items = [];
    const count = this.functions.ember_item_count(this.app);
    for (let index = 0; index < count; index += 1) {
      items.push({
        index: index,
        id: this.functions.ember_item_id(this.app, index),
        version: this.functions.ember_item_version(this.app, index),
        side: this.functions.ember_item_side(this.app, index),
        isActive: this.functions.ember_item_is_active(this.app, index) !== 0,
      });
    }
    return items;
  }

  buildItem(index, knownLayoutVersion) {
    this.functions.ember_build_item(this.app, index, knownLayoutVersion);
    return this.functions.ember_item_layout_version(this.app, index);
  }

  buildUv() {
    this.functions.ember_build_uv(this.app);
  }

  buildFloor() {
    this.functions.ember_build_floor(this.app);
  }

  buildUvFrame() {
    this.functions.ember_build_uv_frame(this.app);
  }

  buildGizmo() {
    this.functions.ember_build_gizmo(this.app);
  }

  buildBrushCircle() {
    this.functions.ember_build_brush_circle(this.app);
  }

  // The returned list looks straight into the engine's memory. Use it before
  // calling the engine again, because the memory may move.
  readList(list) {
    const address = this.functions.ember_list(this.app, list);
    const length = this.functions.ember_list_length(this.app, list);
    const holdsDecimals = list === LISTS.points || list === LISTS.linePoints;
    if (holdsDecimals) {
      return new Float32Array(this.functions.memory.buffer, address, length);
    }
    return new Uint32Array(this.functions.memory.buffer, address, length);
  }

  copyNumbers(address, count) {
    return new Float32Array(this.functions.memory.buffer, address, count).slice();
  }

  readViewMatrix(view, aspect) {
    const address = this.functions.ember_view_matrix(this.app, view, aspect, false);
    return this.copyNumbers(address, NUMBERS_IN_A_MATRIX);
  }

  readViewEye(view) {
    return this.copyNumbers(this.functions.ember_view_eye(this.app, view), 3);
  }

  readUvMatrix() {
    return this.copyNumbers(this.functions.ember_uv_matrix(this.app), NUMBERS_IN_A_MATRIX);
  }

  // ----- The pointer -----

  setViewSize(width, height) {
    this.functions.ember_set_view_size(this.app, width, height);
  }

  pointerDown(x, y, isMainButton, keys) {
    this.functions.ember_pointer_down(this.app, x, y, isMainButton, keys);
  }

  // Returns true if the views must be drawn again.
  pointerMove(x, y, keys) {
    return this.functions.ember_pointer_move(this.app, x, y, keys) !== 0;
  }

  pointerUp() {
    this.functions.ember_pointer_up(this.app);
  }

  // Returns true if the views must be drawn again.
  pointerLeave() {
    return this.functions.ember_pointer_leave(this.app) !== 0;
  }

  orbit(across, down) {
    this.functions.ember_orbit(this.app, across, down);
  }

  // Continues a smooth camera turn. Returns true while there is more to do.
  stepCamera(seconds) {
    return this.functions.ember_step_camera(this.app, seconds) !== 0;
  }

  // For the X, Y and Z axes: how far right, up and toward the viewer they point.
  readAxesOnScreen() {
    const numbers = Array.from(this.copyNumbers(this.functions.ember_axes_on_screen(this.app), 9));
    return [numbers.slice(0, 3), numbers.slice(3, 6), numbers.slice(6, 9)];
  }

  // Keeps what is at `place` where it is on screen. If `place` is null, this
  // zooms toward the middle of the view.
  zoom(factor, place) {
    if (place === null) {
      this.functions.ember_zoom(this.app, factor);
    } else {
      this.functions.ember_zoom_at(this.app, factor, place.x, place.y);
    }
  }

  setUvViewSize(width, height) {
    this.functions.ember_set_uv_view_size(this.app, width, height);
  }

  uvPointerDown(x, y, isMainButton) {
    this.functions.ember_uv_pointer_down(this.app, x, y, isMainButton);
  }

  uvPointerMove(x, y) {
    this.functions.ember_uv_pointer_move(this.app, x, y);
  }

  uvPointerUp() {
    this.functions.ember_uv_pointer_up(this.app);
  }

  // Works like zoom().
  uvZoom(factor, place) {
    if (place === null) {
      this.functions.ember_uv_zoom(this.app, factor);
    } else {
      this.functions.ember_uv_zoom_at(this.app, factor, place.x, place.y);
    }
  }
}
