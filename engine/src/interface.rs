//! The functions that Swift and JavaScript call.
//!
//! They use only plain numbers and memory addresses, because that is what every
//! language can pass. Text and lists are handed over as an address and a length.
//! An address stays valid only until the next call to the engine, so callers
//! must copy or use the data straight away.
//!
//! Safety, for every function here: `app` must come from `ember_new` and must
//! not have been passed to `ember_free`. Text must be an address with at least
//! `length` readable bytes. Only one thread may call the engine.
#![allow(clippy::missing_safety_doc)]

use crate::app::{App, Side};
use crate::commands;
use crate::exchange;
use crate::files;
use crate::state;

const SUCCESS: i32 = 0;
const FAILURE: i32 = 1;

/// The lists that can be read after `ember_build_item` or `ember_build_uv`.
const LIST_POINTS: u32 = 0;
const LIST_TRIANGLES: u32 = 1;
const LIST_LINES: u32 = 2;
const LIST_HIGHLIGHT: u32 = 3;
const LIST_SEAMS: u32 = 4;
/// The coloured lines from `ember_build_floor`, `ember_build_uv_frame` or
/// `ember_build_brush_circle`, or the triangles from `ember_build_gizmo`.
const LIST_LINE_POINTS: u32 = 5;

// ----- Starting up and memory -----

#[no_mangle]
pub extern "C" fn ember_new() -> *mut App {
    Box::into_raw(Box::default())
}

#[no_mangle]
pub unsafe extern "C" fn ember_free(app: *mut App) {
    drop(Box::from_raw(app));
}

/// Reserves memory inside the engine. JavaScript needs this to pass text in,
/// because WebAssembly can only read its own memory.
#[no_mangle]
pub extern "C" fn ember_reserve(length: usize) -> *mut u8 {
    let mut bytes = vec![0u8; length].into_boxed_slice();
    let address = bytes.as_mut_ptr();
    std::mem::forget(bytes);
    address
}

/// Gives back memory from `ember_reserve`. The length must be the same.
#[no_mangle]
pub unsafe extern "C" fn ember_release(address: *mut u8, length: usize) {
    drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(address, length)));
}

unsafe fn read_text(address: *const u8, length: usize) -> Result<String, String> {
    let bytes = std::slice::from_raw_parts(address, length);
    match std::str::from_utf8(bytes) {
        Ok(text) => Ok(text.to_string()),
        Err(_) => Err("This file is not plain text, so it can't be opened.".to_string()),
    }
}

/// Stores the message for the user, and returns whether it worked.
fn report(app: &mut App, outcome: Result<(), String>) -> i32 {
    match outcome {
        Ok(()) => SUCCESS,
        Err(problem) => {
            app.message = problem;
            FAILURE
        }
    }
}

// ----- Commands, state and files -----

/// Runs a text command. If it fails, the state's message says why.
#[no_mangle]
pub unsafe extern "C" fn ember_run(app: *mut App, text: *const u8, length: usize) -> i32 {
    let app = &mut *app;
    let outcome = read_text(text, length).and_then(|command| commands::run(app, &command));
    report(app, outcome)
}

/// Opens an Ember Model document, or adds its parts to the open one.
#[no_mangle]
pub unsafe extern "C" fn ember_open(app: *mut App, text: *const u8, length: usize, is_append: bool) -> i32 {
    let app = &mut *app;
    app.message.clear();
    let document = read_text(text, length).and_then(|text| files::read_ember(&text));
    let outcome = document.map(|document| {
        if is_append {
            app.append(document, "Append");
        } else {
            app.open(document);
        }
    });
    report(app, outcome)
}

/// Writes the document as text. Returns the length. Read it with `ember_text`.
#[no_mangle]
pub unsafe extern "C" fn ember_write(app: *mut App) -> usize {
    let app = &mut *app;
    app.text = files::write_ember(&app.document);
    app.text.len()
}

/// Lists the formats that can be imported and exported here, as JSON.
/// Returns the length. Read it with `ember_text`.
#[no_mangle]
pub unsafe extern "C" fn ember_describe_formats(app: *mut App) -> usize {
    let app = &mut *app;
    app.text = state::describe_formats();
    app.text.len()
}

/// Imports a model from the disk and adds its parts to the document. `reader` is
/// the path of a program that passes its `--read-model` argument on to
/// `ember_read_model`. It can be empty, but then a bad file can crash this program.
#[cfg(not(target_family = "wasm"))]
#[no_mangle]
pub unsafe extern "C" fn ember_import_path(
    app: *mut App,
    path: *const u8,
    length: usize,
    reader: *const u8,
    reader_length: usize,
) -> i32 {
    let app = &mut *app;
    app.message.clear();
    let imported = read_text(path, length).and_then(|path| {
        let reader = read_text(reader, reader_length)?;
        let reader_program = if reader.is_empty() { None } else { Some(reader.as_str()) };
        exchange::import_path(&path, reader_program)
    });
    let outcome = imported.map(|imported| app.add_imported(imported));
    report(app, outcome)
}

/// Reads a model and prints it, for another copy of this program that is waiting
/// for it. Returns the number that this program must end with.
#[cfg(not(target_family = "wasm"))]
#[no_mangle]
pub unsafe extern "C" fn ember_read_model(path: *const u8, length: usize) -> i32 {
    match read_text(path, length) {
        Ok(path) => exchange::separate_reader::answer(&path),
        Err(_) => 1,
    }
}

/// Hands over a file for `ember_import_given`. A web page can't read the disk, so
/// it must pass the model and every file that the model needs.
#[no_mangle]
pub unsafe extern "C" fn ember_give_file(
    app: *mut App,
    name: *const u8,
    name_length: usize,
    bytes: *const u8,
    length: usize,
) -> i32 {
    let app = &mut *app;
    let bytes = std::slice::from_raw_parts(bytes, length).to_vec();
    let outcome = read_text(name, name_length).map(|name| app.given_files.push(exchange::GivenFile { name, bytes }));
    report(app, outcome)
}

/// Imports every model among the files from `ember_give_file`, and then forgets
/// the files.
#[no_mangle]
pub unsafe extern "C" fn ember_import_given(app: *mut App) -> i32 {
    let app = &mut *app;
    app.message.clear();
    let given_files = std::mem::take(&mut app.given_files);
    let outcome = exchange::import_given(&given_files).map(|imported| app.add_imported(imported));
    report(app, outcome)
}

/// Exports the model. The request has the ending of the format on its first line,
/// such as "fbx", and the file's name without its ending on the second. Each line
/// after that is a choice, such as "unit mm". `ember_describe_formats` lists them.
///
/// This can make several files. Read them with the functions below. The first is
/// the model, and the others must be saved beside it.
#[no_mangle]
pub unsafe extern "C" fn ember_export(app: *mut App, request: *const u8, length: usize) -> i32 {
    let app = &mut *app;
    app.message.clear();
    app.exported.clear();
    let outcome = read_text(request, length).and_then(|request| {
        let mut lines = request.splitn(3, '\n');
        let ending = lines.next().unwrap_or("");
        let name = lines.next().unwrap_or("");
        let options = lines.next().unwrap_or("");
        app.exported = exchange::export(&app.document, ending, name, options)?;
        Ok(())
    });
    report(app, outcome)
}

#[no_mangle]
pub unsafe extern "C" fn ember_exported_count(app: *const App) -> usize {
    (*app).exported.len()
}

/// Returns the length of an exported file's name. Read it with `ember_text`.
#[no_mangle]
pub unsafe extern "C" fn ember_exported_name(app: *mut App, index: usize) -> usize {
    let app = &mut *app;
    app.text = app.exported[index].name.clone();
    app.text.len()
}

#[no_mangle]
pub unsafe extern "C" fn ember_exported(app: *const App, index: usize) -> *const u8 {
    let app = &*app;
    app.exported[index].bytes.as_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn ember_exported_length(app: *const App, index: usize) -> usize {
    let app = &*app;
    app.exported[index].bytes.len()
}

/// Describes the state as JSON. Returns the length. Read it with `ember_text`.
#[no_mangle]
pub unsafe extern "C" fn ember_describe(app: *mut App) -> usize {
    let app = &mut *app;
    app.text = state::describe(app);
    app.text.len()
}

/// Describes a gizmo drag as JSON: what it has done, and where the part is now.
/// Much quicker than `ember_describe`, so it can be used for every picture.
/// Returns the length, or 0 when nothing is being dragged.
#[no_mangle]
pub unsafe extern "C" fn ember_describe_drag(app: *mut App) -> usize {
    let app = &mut *app;
    app.text = state::describe_drag(app);
    app.text.len()
}

#[no_mangle]
pub unsafe extern "C" fn ember_text(app: *const App) -> *const u8 {
    (*app).text.as_ptr()
}

// ----- Drawing -----

#[no_mangle]
pub unsafe extern "C" fn ember_item_count(app: *const App) -> usize {
    (*app).item_count()
}

#[no_mangle]
pub unsafe extern "C" fn ember_item_id(app: *const App, item: usize) -> u32 {
    (*app).item_id(item)
}

#[no_mangle]
pub unsafe extern "C" fn ember_item_version(app: *const App, item: usize) -> u32 {
    (*app).item_version(item)
}

#[no_mangle]
pub unsafe extern "C" fn ember_item_layout_version(app: *const App, item: usize) -> u32 {
    (*app).item_layout_version(item)
}

/// 0 is both sides of the split view, 1 is left, 2 is right, 3 is hidden.
#[no_mangle]
pub unsafe extern "C" fn ember_item_side(app: *const App, item: usize) -> u32 {
    match (*app).item_side(item) {
        Side::Both => 0,
        Side::Left => 1,
        Side::Right => 2,
        Side::Hidden => 3,
    }
}

#[no_mangle]
pub unsafe extern "C" fn ember_item_is_active(app: *const App, item: usize) -> bool {
    (*app).item_is_active(item)
}

/// `known_layout_version` is the layout version this item had when its triangle,
/// line and seam lists were last read, or 0. Those lists are only filled again if
/// the version has changed since.
#[no_mangle]
pub unsafe extern "C" fn ember_build_item(app: *mut App, item: usize, known_layout_version: u32) {
    (*app).build_item(item, known_layout_version);
}

#[no_mangle]
pub unsafe extern "C" fn ember_build_uv(app: *mut App) {
    (*app).build_uv();
}

#[no_mangle]
pub unsafe extern "C" fn ember_build_floor(app: *mut App) {
    (*app).build_floor();
}

#[no_mangle]
pub unsafe extern "C" fn ember_build_uv_frame(app: *mut App) {
    (*app).build_uv_frame();
}

#[no_mangle]
pub unsafe extern "C" fn ember_build_brush_circle(app: *mut App) {
    (*app).build_brush_circle();
}

/// Draw these as triangles, on top of everything else in the main view.
#[no_mangle]
pub unsafe extern "C" fn ember_build_gizmo(app: *mut App) {
    (*app).build_gizmo();
}

#[no_mangle]
pub unsafe extern "C" fn ember_list(app: *const App, list: u32) -> *const u8 {
    let app = &*app;
    match list {
        LIST_POINTS => app.buffers.points.as_ptr().cast(),
        LIST_TRIANGLES => app.buffers.triangles.as_ptr().cast(),
        LIST_LINES => app.buffers.lines.as_ptr().cast(),
        LIST_HIGHLIGHT => app.buffers.highlight.as_ptr().cast(),
        LIST_SEAMS => app.buffers.seams.as_ptr().cast(),
        LIST_LINE_POINTS => app.line_points.as_ptr().cast(),
        _ => std::ptr::null(),
    }
}

/// How many numbers are in a list. Every number takes 4 bytes.
#[no_mangle]
pub unsafe extern "C" fn ember_list_length(app: *const App, list: u32) -> usize {
    let app = &*app;
    match list {
        LIST_POINTS => app.buffers.points.len(),
        LIST_TRIANGLES => app.buffers.triangles.len(),
        LIST_LINES => app.buffers.lines.len(),
        LIST_HIGHLIGHT => app.buffers.highlight.len(),
        LIST_SEAMS => app.buffers.seams.len(),
        LIST_LINE_POINTS => app.line_points.len(),
        _ => 0,
    }
}

/// Returns 16 numbers that place the scene on screen for one of the views.
/// 0 is the main view, 1 is front, 2 is right, 3 is top.
#[no_mangle]
pub unsafe extern "C" fn ember_view_matrix(app: *mut App, view: u32, aspect: f32, depth_starts_at_zero: bool) -> *const f32 {
    let app = &mut *app;
    app.build_view_matrix(view, aspect, depth_starts_at_zero);
    app.matrix.as_ptr()
}

/// Returns 3 numbers: where the camera of a view is.
#[no_mangle]
pub unsafe extern "C" fn ember_view_eye(app: *mut App, view: u32) -> *const f32 {
    let app = &mut *app;
    let eye = app.camera.view_eye(view).to_array();
    app.matrix[..3].copy_from_slice(&eye);
    app.matrix.as_ptr()
}

/// Returns 9 numbers: where the X, Y and Z axes point on screen. For each one:
/// how far right, how far up, and how far toward the viewer.
#[no_mangle]
pub unsafe extern "C" fn ember_axes_on_screen(app: *mut App) -> *const f32 {
    let app = &mut *app;
    for (index, axis) in app.camera.axes_on_screen().iter().enumerate() {
        app.matrix[index * 3..index * 3 + 3].copy_from_slice(&axis.to_array());
    }
    app.matrix.as_ptr()
}

/// Continues a smooth camera turn. Call it before each picture, and draw again
/// while it returns true.
#[no_mangle]
pub unsafe extern "C" fn ember_step_camera(app: *mut App, seconds: f32) -> bool {
    (*app).camera.step(seconds)
}

#[no_mangle]
pub unsafe extern "C" fn ember_uv_matrix(app: *mut App) -> *const f32 {
    let app = &mut *app;
    app.build_uv_matrix();
    app.matrix.as_ptr()
}

// ----- The pointer and camera -----

/// Tells the engine how big the main view is. All pointer places use the same
/// units, measured from the top left.
#[no_mangle]
pub unsafe extern "C" fn ember_set_view_size(app: *mut App, width: f32, height: f32) {
    let camera = &mut (*app).camera;
    camera.view_width = width.max(1.0);
    camera.view_height = height.max(1.0);
}

/// `keys` adds up the keys held down: 1 for Shift, 2 for Control, 4 for Option.
#[no_mangle]
pub unsafe extern "C" fn ember_pointer_down(app: *mut App, x: f32, y: f32, is_main_button: bool, keys: u32) {
    (*app).pointer_down(x, y, is_main_button, keys);
}

/// Returns true if the views must be drawn again.
#[no_mangle]
pub unsafe extern "C" fn ember_pointer_move(app: *mut App, x: f32, y: f32, keys: u32) -> bool {
    (*app).pointer_move(x, y, keys)
}

#[no_mangle]
pub unsafe extern "C" fn ember_pointer_up(app: *mut App) {
    (*app).pointer_up();
}

/// Returns true if the views must be drawn again.
#[no_mangle]
pub unsafe extern "C" fn ember_pointer_leave(app: *mut App) -> bool {
    (*app).clear_hover()
}

#[no_mangle]
pub unsafe extern "C" fn ember_orbit(app: *mut App, x: f32, y: f32) {
    (*app).camera.orbit(x, y);
}

#[no_mangle]
pub unsafe extern "C" fn ember_pan(app: *mut App, x: f32, y: f32) {
    (*app).camera.pan(x, y);
}

/// A factor below 1 moves closer, above 1 moves away.
#[no_mangle]
pub unsafe extern "C" fn ember_zoom(app: *mut App, factor: f32) {
    (*app).camera.zoom(factor);
}

/// Like `ember_zoom`, but what is under the given point stays under it.
#[no_mangle]
pub unsafe extern "C" fn ember_zoom_at(app: *mut App, factor: f32, x: f32, y: f32) {
    (*app).zoom_at(factor, x, y);
}

#[no_mangle]
pub unsafe extern "C" fn ember_set_uv_view_size(app: *mut App, width: f32, height: f32) {
    let view = &mut (*app).uv_view;
    view.width_points = width.max(1.0);
    view.height_points = height.max(1.0);
}

#[no_mangle]
pub unsafe extern "C" fn ember_uv_pointer_down(app: *mut App, x: f32, y: f32, is_main_button: bool) {
    (*app).uv_pointer_down(x, y, is_main_button);
}

#[no_mangle]
pub unsafe extern "C" fn ember_uv_pointer_move(app: *mut App, x: f32, y: f32) {
    (*app).uv_pointer_move(x, y);
}

#[no_mangle]
pub unsafe extern "C" fn ember_uv_pointer_up(app: *mut App) {
    (*app).uv_pointer_up();
}

#[no_mangle]
pub unsafe extern "C" fn ember_uv_zoom(app: *mut App, factor: f32) {
    (*app).uv_zoom(factor);
}

/// Like `ember_uv_zoom`, but what is under the given point stays under it.
#[no_mangle]
pub unsafe extern "C" fn ember_uv_zoom_at(app: *mut App, factor: f32, x: f32, y: f32) {
    (*app).uv_zoom_at(factor, x, y);
}
