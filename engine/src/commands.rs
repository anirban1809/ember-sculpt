//! Every button and menu item runs one short text command, such as
//! "part add box" or "face extrude 0.1". Both apps send the same commands, and
//! the tests can too.

use crate::app::{App, Compare, Tool, Workspace, SMALLEST_SCALE};
use crate::document::{Document, Part};
use crate::edit;
use crate::grid::{Grid, GridUnit};
use crate::mesh::Mesh;
use crate::render::ColorBy;
use crate::scene_colors;
use crate::sculpt::BRUSH_NAMES;
use crate::shapes::make_shape;
use crate::unwrap::unwrap;
use crate::vector::{vec3, Placement, Vec3};
use crate::voxel::{self, Combine};
use std::rc::Rc;

/// More faces than this makes the web app slow to respond.
const MOST_FACES: usize = 400_000;
const NO_PART: &str = "Add or select a part first.";
const NO_FACES: &str = "Select some faces first. Switch Select to Face, then click the model.";

type Outcome = Result<(), String>;

/// The words of a command, read one at a time.
struct Words<'a> {
    remaining: std::str::SplitWhitespace<'a>,
}

impl<'a> Words<'a> {
    fn word(&mut self) -> Result<&'a str, String> {
        self.remaining.next().ok_or("The command is missing a word.".to_string())
    }

    fn number(&mut self) -> Result<f32, String> {
        let word = self.word()?;
        match word.parse::<f32>() {
            Ok(number) if number.is_finite() => Ok(number),
            _ => Err(format!("\"{word}\" is not a number.")),
        }
    }

    fn number_between(&mut self, lowest: f32, highest: f32) -> Result<f32, String> {
        let number = self.number()?;
        if !(lowest..=highest).contains(&number) {
            return Err(format!("{number} must be between {lowest} and {highest}."));
        }
        Ok(number)
    }

    fn whole_number(&mut self) -> Result<usize, String> {
        Ok(self.number()?.max(0.0).round() as usize)
    }

    fn is_on(&mut self) -> Result<bool, String> {
        Ok(self.number()? != 0.0)
    }

    /// Reads 0, 1 or the word "toggle", which switches to the other value.
    fn is_on_or_toggled(&mut self, is_on_now: bool) -> Result<bool, String> {
        if self.remaining.clone().next() == Some("toggle") {
            return Ok(!is_on_now);
        }
        self.is_on()
    }

    fn point(&mut self) -> Result<Vec3, String> {
        Ok(vec3(self.number()?, self.number()?, self.number()?))
    }

    /// Reads the places of parts in the list, up to the end of the command.
    fn part_indexes(&mut self, app: &App) -> Result<Vec<usize>, String> {
        let mut indexes = Vec::new();
        while self.remaining.clone().next().is_some() {
            let index = self.whole_number()?;
            check_part(app, index)?;
            indexes.push(index);
        }
        Ok(indexes)
    }

    fn rest(self) -> String {
        self.remaining.collect::<Vec<&str>>().join(" ")
    }
}

pub fn run(app: &mut App, command: &str) -> Outcome {
    app.message.clear();
    app.finish_drag();
    let mut words = Words { remaining: command.split_whitespace() };
    match words.word()? {
        "workspace" => set_workspace(app, words.word()?),
        "tool" => set_tool(app, words.word()?),
        "axes" => set_axes(app, words.word()?),
        "select" => select(app, words),
        "part" => part_command(app, words),
        "parts" => parts_command(app, words),
        "group" => group_command(app, words),
        "place" => place_command(app, words),
        "face" => face_command(app, words),
        "mesh" => mesh_command(app, words),
        "repeat" => repeat_around(app, words.whole_number()?, words.word()?),
        "combine" => combine(app, words.word()?, words.whole_number()?, words.whole_number()?),
        "brush" => brush_command(app, words),
        "mask" => mask_command(app, words.word()?),
        "cage" => cage_command(app, words),
        "color" => set_color(app, words.word()?),
        "uv" => uv_command(app, words),
        "view" => view_command(app, words.word()?),
        "grid" => grid_command(app, words),
        "theme" => set_theme(app, words.word()?),
        "prefer" => set_preference(app, words),
        "new" => {
            app.open(Document { name: "Untitled".to_string(), ..Document::default() });
            Ok(())
        }
        "name" => {
            app.document.name = words.rest();
            Ok(())
        }
        "undo" => step_history(app, true),
        "redo" => step_history(app, false),
        other => Err(format!("\"{other}\" is not a command.")),
    }
}

/// "grid infinite 1", "grid size 10", "grid spacing 0.5", "grid unit cm" or "grid reset".
/// The spacing is in the grid's unit, and the size is the lines on each side.
fn grid_command(app: &mut App, mut words: Words) -> Outcome {
    match words.word()? {
        "infinite" => app.grid.is_infinite = words.is_on_or_toggled(app.grid.is_infinite)?,
        "size" => app.grid.set_lines_each_side(words.whole_number()?)?,
        "spacing" => app.grid.set_spacing(words.number()?)?,
        "unit" => {
            let name = words.word()?;
            let unit = GridUnit::from_name(name);
            app.grid.set_unit(unit.ok_or(format!("\"{name}\" is not a unit. Use mm, cm, m, in or ft."))?);
        }
        "reset" => app.grid = Grid::default(),
        other => return Err(format!("\"grid {other}\" is not a command.")),
    }
    Ok(())
}

fn step_history(app: &mut App, is_undo: bool) -> Outcome {
    let name = if is_undo { app.history.undo(&mut app.document) } else { app.history.redo(&mut app.document) };
    match name {
        Some(name) => app.message = if is_undo { format!("Undid {name}") } else { format!("Redid {name}") },
        None => app.message = if is_undo { "Nothing to undo".into() } else { "Nothing to redo".into() },
    }
    app.new_cage = None;
    app.keep_active_part_picked();
    app.clear_selection();
    app.redraw_everything();
    Ok(())
}

fn active_part(app: &App) -> Result<&Part, String> {
    app.document.active().ok_or(NO_PART.to_string())
}

fn active_mesh(app: &App) -> Result<Rc<Mesh>, String> {
    Ok(active_part(app)?.mesh.clone())
}

fn check_part(app: &App, index: usize) -> Outcome {
    if index >= app.document.parts.len() {
        return Err("That part no longer exists.".to_string());
    }
    Ok(())
}

fn set_workspace(app: &mut App, name: &str) -> Outcome {
    app.workspace = match name {
        "model" => Workspace::Model,
        "sculpt" => Workspace::Sculpt,
        "topology" => Workspace::Topology,
        "uv" => Workspace::Uv,
        "next" => match app.workspace {
            Workspace::Model => Workspace::Sculpt,
            Workspace::Sculpt => Workspace::Topology,
            Workspace::Topology => Workspace::Uv,
            Workspace::Uv => Workspace::Model,
        },
        _ => return Err(format!("There is no \"{name}\" workspace.")),
    };
    app.color_by = ColorBy::Material;
    if app.workspace != Workspace::Topology {
        app.new_cage = None;
    }
    app.clear_selection();
    app.redraw_everything();
    Ok(())
}

fn set_tool(app: &mut App, name: &str) -> Outcome {
    app.tool = match name {
        "select" => Tool::Select,
        "move" => Tool::Move,
        "rotate" => Tool::Rotate,
        "scale" => Tool::Scale,
        _ => return Err(format!("There is no \"{name}\" tool.")),
    };
    Ok(())
}

/// Chooses line colours that stand out from a dark or a light background.
fn set_theme(app: &mut App, name: &str) -> Outcome {
    app.scene_colors = match name {
        "dark" => scene_colors::DARK,
        "light" => scene_colors::LIGHT,
        _ => return Err(format!("\"theme {name}\" is not a command.")),
    };
    Ok(())
}

/// Choices from the apps' Preferences window, such as "prefer orbit-speed 1.5".
/// The apps remember them, and send them again each time they start.
fn set_preference(app: &mut App, mut words: Words) -> Outcome {
    let name = words.word()?;
    match name {
        "orbit-speed" => app.camera.orbit_speed = words.number_between(0.1, 10.0)?,
        "smooth-turns" => app.camera.turns_smoothly = words.is_on()?,
        // In meters, degrees, and a share of the size.
        "move-step" => app.snap_steps.distance = words.number_between(0.0001, 1000.0)?,
        "turn-step" => app.snap_steps.degrees = words.number_between(0.1, 180.0)?,
        "scale-step" => app.snap_steps.scale = words.number_between(0.001, 1.0)?,
        _ => return Err(format!("There is no \"{name}\" preference.")),
    }
    Ok(())
}

/// Chooses whether the gizmo lines up with the scene or with the part.
fn set_axes(app: &mut App, name: &str) -> Outcome {
    app.uses_part_axes = match name {
        "global" => false,
        "local" => true,
        "toggle" => !app.uses_part_axes,
        _ => return Err(format!("\"axes {name}\" is not a command.")),
    };
    Ok(())
}

fn select(app: &mut App, mut words: Words) -> Outcome {
    match words.word()? {
        "part" => {
            let index = words.whole_number()?;
            check_part(app, index)?;
            app.pick_part(index);
        }
        // The first one becomes the active part.
        "parts" => {
            let indexes = words.part_indexes(app)?;
            let Some(first) = indexes.first() else {
                return Err("Choose at least one part.".to_string());
            };
            app.choose_part(*first);
            app.picked_parts = indexes.iter().map(|index| app.document.parts[*index].id).collect();
        }
        "mode" => {
            app.is_selecting_faces = match words.word()? {
                "toggle" => !app.is_selecting_faces,
                mode => mode == "face",
            };
            app.clear_selection();
        }
        "none" => {
            app.picked_parts.clear();
            app.clear_selection();
        }
        "all" => {
            app.is_selecting_faces = true;
            app.selected_faces.fill(true);
        }
        "invert" => {
            for is_selected in app.selected_faces.iter_mut() {
                *is_selected = !*is_selected;
            }
        }
        "grow" => grow_selection(app)?,
        other => return Err(format!("\"select {other}\" is not a command.")),
    }
    app.redraw_active();
    Ok(())
}

/// Adds every face that touches the selection.
fn grow_selection(app: &mut App) -> Outcome {
    let mesh = active_mesh(app)?;
    let mut is_touched = vec![false; mesh.positions.len()];
    for face in 0..mesh.face_count() {
        if app.selected_faces[face] {
            for point in mesh.face(face) {
                is_touched[*point as usize] = true;
            }
        }
    }
    for face in 0..mesh.face_count() {
        if mesh.face(face).iter().any(|point| is_touched[*point as usize]) {
            app.selected_faces[face] = true;
        }
    }
    Ok(())
}

fn part_command(app: &mut App, mut words: Words) -> Outcome {
    match words.word()? {
        "add" => {
            let shape = words.word()?;
            let mesh = make_shape(shape).ok_or(format!("There is no \"{shape}\" shape."))?;
            app.history.record(&format!("Add {shape}"), &app.document);
            let name = app.document.unused_name(&with_capital(shape));
            let index = app.document.add_part(&name, mesh);
            if !app.picked_parts.is_empty() {
                app.pick_part(index);
            }
            app.document.parts[index].placement.position = app.camera.target;
            let is_first_part = app.document.parts.len() == 1;
            if is_first_part {
                app.document.parts[index].placement.position = Vec3::ZERO;
                app.frame_everything();
            }
        }
        "delete" => {
            active_part(app)?;
            delete_parts(app);
        }
        "duplicate" => {
            active_part(app)?;
            duplicate_parts(app);
        }
        "show" => {
            let index = words.whole_number()?;
            check_part(app, index)?;
            app.document.parts[index].is_visible = words.is_on()?;
        }
        "rename" => {
            let index = words.whole_number()?;
            check_part(app, index)?;
            let name = words.rest();
            if name.is_empty() {
                return Err("A part needs a name.".to_string());
            }
            app.history.record("Rename", &app.document);
            app.document.parts[index].name = name;
            app.change_count += 1;
            return Ok(());
        }
        "color" => {
            let color = words.point()?;
            let shine = words.number()?;
            app.history.record("Material", &app.document);
            let part = app.document.active_mut().ok_or(NO_PART)?;
            part.material.color = color.to_array();
            part.material.shine = shine.clamp(0.0, 1.0);
        }
        other => return Err(format!("\"part {other}\" is not a command.")),
    }
    app.new_cage = None;
    app.clear_selection();
    app.redraw_everything();
    Ok(())
}

/// Deletes every picked part, or the active part when none is picked.
fn delete_parts(app: &mut App) {
    let indexes = app.parts_to_change();
    let step_name = if indexes.len() == 1 { "Delete part" } else { "Delete parts" };
    app.history.record(step_name, &app.document);
    let deleted_ids: Vec<u32> = indexes.iter().map(|index| app.document.parts[*index].id).collect();
    app.document.parts.retain(|part| !deleted_ids.contains(&part.id));
    app.document.remove_empty_groups();
    // The part before the first deleted one becomes active. It wasn't picked.
    app.document.active_part = indexes[0].saturating_sub(1);
    app.picked_parts.clear();
}

/// Copies every picked part, or the active part when none is picked. The copies
/// stay in the same groups. They are picked instead of the originals, if those were.
fn duplicate_parts(app: &mut App) {
    let indexes = app.parts_to_change();
    let active_id = app.document.active().map(|part| part.id);
    app.history.record("Duplicate", &app.document);
    // All copies move by the same amount, so they keep their arrangement.
    let (low, high) = bounds_of_parts(&app.document, &indexes);
    let step_aside = (high.x - low.x) * 0.25;

    let mut copy_ids = Vec::new();
    let mut active_copy = 0;
    for index in indexes {
        let original = app.document.parts[index].clone();
        let name = app.document.unused_name(&original.name);
        let copy_index = app.document.add_part(&name, Mesh::default());
        let copy = &mut app.document.parts[copy_index];
        copy.mesh = original.mesh;
        copy.material = original.material;
        copy.placement = original.placement;
        copy.group_id = original.group_id;
        // Moved aside, or the copy would be hidden inside the original.
        copy.placement.position.x += step_aside;
        copy_ids.push(copy.id);
        if Some(original.id) == active_id {
            active_copy = copy_index;
        }
    }
    app.document.active_part = active_copy;
    if !app.picked_parts.is_empty() {
        app.picked_parts = copy_ids;
    }
}

fn bounds_of_parts(document: &Document, indexes: &[usize]) -> (Vec3, Vec3) {
    let (mut low, mut high) = document.parts[indexes[0]].scene_bounds();
    for index in &indexes[1..] {
        let (part_low, part_high) = document.parts[*index].scene_bounds();
        low = low.min(part_low);
        high = high.max(part_high);
    }
    (low, high)
}

/// "parts show 0 3 4 5" hides three parts, and "parts show 1 3 4 5" shows them.
fn parts_command(app: &mut App, mut words: Words) -> Outcome {
    match words.word()? {
        "show" => {
            let is_visible = words.is_on()?;
            for index in words.part_indexes(app)? {
                app.document.parts[index].is_visible = is_visible;
            }
        }
        other => return Err(format!("\"parts {other}\" is not a command.")),
    }
    app.redraw_everything();
    Ok(())
}

/// "group make", "group add ID" and "group leave" change which group the picked
/// parts are in. "group rename ID NAME" and "group remove ID" change a group.
/// Removing a group keeps its parts.
fn group_command(app: &mut App, mut words: Words) -> Outcome {
    match words.word()? {
        "make" => {
            active_part(app)?;
            let mut wanted_name = words.rest();
            if wanted_name.is_empty() {
                wanted_name = "Group".to_string();
            }
            app.history.record("Group", &app.document);
            let name = app.document.unused_group_name(&wanted_name);
            let id = app.document.add_group(&name);
            move_to_group(app, Some(id));
        }
        "add" => {
            active_part(app)?;
            let id = read_group_id(app, &mut words)?;
            app.history.record("Move to group", &app.document);
            move_to_group(app, Some(id));
        }
        "leave" => {
            active_part(app)?;
            app.history.record("Leave group", &app.document);
            move_to_group(app, None);
        }
        "rename" => {
            let id = read_group_id(app, &mut words)?;
            let name = words.rest();
            if name.is_empty() {
                return Err("A group needs a name.".to_string());
            }
            app.history.record("Rename group", &app.document);
            if let Some(group) = app.document.group_mut(id) {
                group.name = name;
            }
        }
        "remove" => {
            let id = read_group_id(app, &mut words)?;
            app.history.record("Ungroup", &app.document);
            for part in app.document.parts.iter_mut() {
                if part.group_id == Some(id) {
                    part.group_id = None;
                }
            }
            app.document.remove_empty_groups();
        }
        other => return Err(format!("\"group {other}\" is not a command.")),
    }
    app.change_count += 1;
    Ok(())
}

fn read_group_id(app: &App, words: &mut Words) -> Result<u32, String> {
    let id = words.whole_number()? as u32;
    let exists = app.document.groups.iter().any(|group| group.id == id);
    if !exists {
        return Err("That group no longer exists.".to_string());
    }
    Ok(id)
}

fn move_to_group(app: &mut App, group_id: Option<u32>) {
    for index in app.parts_to_change() {
        app.document.parts[index].group_id = group_id;
    }
    app.document.remove_empty_groups();
}

fn with_capital(word: &str) -> String {
    let mut letters = word.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().collect::<String>() + letters.as_str(),
        None => String::new(),
    }
}

fn place_command(app: &mut App, mut words: Words) -> Outcome {
    let what = words.word()?;
    let numbers = words.point()?;
    active_part(app)?;
    app.history.record("Transform", &app.document);
    let part = app.document.active_mut().ok_or(NO_PART)?;
    match what {
        "position" => part.placement.position = numbers,
        "rotation" => part.placement.rotation_degrees = numbers,
        "scale" => part.placement.scale = numbers.max(vec3(SMALLEST_SCALE, SMALLEST_SCALE, SMALLEST_SCALE)),
        other => return Err(format!("\"place {other}\" is not a command.")),
    }
    app.redraw_active();
    Ok(())
}

fn face_command(app: &mut App, mut words: Words) -> Outcome {
    let mesh = active_mesh(app)?;
    if app.selected_face_count() == 0 {
        return Err(NO_FACES.to_string());
    }
    let what = words.word()?;
    let (name, result) = match what {
        "extrude" => ("Extrude", edit::extrude(&mesh, &app.selected_faces, words.number()?)),
        "inset" => ("Inset", edit::inset(&mesh, &app.selected_faces, words.number()?)),
        "delete" => {
            if app.selected_face_count() == mesh.face_count() {
                return Err("That would delete every face. Delete the part instead.".to_string());
            }
            ("Delete faces", edit::delete_faces(&mesh, &app.selected_faces))
        }
        other => return Err(format!("\"face {other}\" is not a command.")),
    };
    app.history.record(name, &app.document);
    let selection = std::mem::take(&mut app.selected_faces);
    let face_count = result.face_count();
    app.replace_active_mesh(result);
    app.clear_selection();
    if what != "delete" {
        // The moved faces keep their numbers, so they can stay selected.
        app.selected_faces = selection;
        app.selected_faces.resize(face_count, false);
    }
    Ok(())
}

fn mesh_command(app: &mut App, mut words: Words) -> Outcome {
    let mesh = active_mesh(app)?;
    let (name, result) = match words.word()? {
        "subdivide" => {
            if mesh.corners.len() > MOST_FACES {
                return Err(format!("This would make more than {MOST_FACES} faces, which is the limit for now."));
            }
            ("Subdivide", edit::subdivide(&mesh, true))
        }
        "relax" => {
            let mut relaxed = (*mesh).clone();
            const PASSES: usize = 3;
            if app.selected_face_count() == 0 {
                edit::relax(&mut relaxed, None, PASSES);
            } else {
                let mut allowed = vec![false; mesh.positions.len()];
                for face in 0..mesh.face_count() {
                    if app.selected_faces[face] {
                        for point in mesh.face(face) {
                            allowed[*point as usize] = true;
                        }
                    }
                }
                edit::relax(&mut relaxed, Some(&allowed), PASSES);
            }
            ("Relax", relaxed)
        }
        "mirror" => ("Mirror", edit::mirror(&mesh)),
        other => return Err(format!("\"mesh {other}\" is not a command.")),
    };
    let keeps_faces = result.face_count() == mesh.face_count();
    app.history.record(name, &app.document);
    app.replace_active_mesh(result);
    if !keeps_faces {
        app.clear_selection();
    }
    Ok(())
}

/// A copy of the part's mesh with its position, rotation and scale built in.
fn mesh_in_scene(part: &Part) -> Mesh {
    let converter = part.placement.converter();
    let mut mesh = (*part.mesh).clone();
    for position in mesh.positions.iter_mut() {
        *position = converter.point_to_scene(*position);
    }
    mesh.update_normals();
    mesh
}

fn repeat_around(app: &mut App, copies: usize, center: &str) -> Outcome {
    const MOST_COPIES: usize = 200;
    if !(2..=MOST_COPIES).contains(&copies) {
        return Err(format!("Choose between 2 and {MOST_COPIES} copies."));
    }
    let part = active_part(app)?;
    if part.mesh.face_count() * copies > MOST_FACES {
        return Err(format!("This would make more than {MOST_FACES} faces, which is the limit for now."));
    }
    // The middle is either the scene's own, or another part's.
    let middle = if center == "scene" {
        Vec3::ZERO
    } else {
        let index: usize = center.parse().map_err(|_| "Choose what to repeat around.".to_string())?;
        check_part(app, index)?;
        let (low, high) = app.document.parts[index].scene_bounds();
        (low + high) * 0.5
    };
    let mesh = edit::repeat_around(&mesh_in_scene(part), copies, -middle);
    app.history.record("Repeat around", &app.document);
    if let Some(part) = app.document.active_mut() {
        part.placement = Placement::default();
    }
    app.replace_active_mesh(mesh);
    app.clear_selection();
    Ok(())
}

fn combine(app: &mut App, how: &str, other: usize, detail: usize) -> Outcome {
    let how = match how {
        "join" => Combine::Join,
        "cut" => Combine::Cut,
        "overlap" => Combine::Overlap,
        _ => return Err(format!("\"combine {how}\" is not a command.")),
    };
    check_part(app, other)?;
    if other == app.document.active_part {
        return Err("Choose a different part to combine with.".to_string());
    }
    let first = mesh_in_scene(active_part(app)?);
    let second = mesh_in_scene(&app.document.parts[other]);
    let result = voxel::combine(&first, &second, how, detail.clamp(32, 320))?;

    app.history.record("Combine parts", &app.document);
    app.message = format!("Combined into {} faces", result.face_count());
    if let Some(part) = app.document.active_mut() {
        part.placement = Placement::default();
    }
    app.replace_active_mesh(result);
    app.document.parts.remove(other);
    if other < app.document.active_part {
        app.document.active_part -= 1;
    }
    app.document.remove_empty_groups();
    app.keep_active_part_picked();
    app.clear_selection();
    app.redraw_everything();
    Ok(())
}

fn brush_command(app: &mut App, mut words: Words) -> Outcome {
    const SMALLEST_SIZE: f32 = 4.0;
    const BIGGEST_SIZE: f32 = 400.0;
    const SIZE_STEP: f32 = 1.15;
    let brush = &mut app.brush;
    match words.word()? {
        "type" => {
            let name = words.word()?;
            let found = BRUSH_NAMES.iter().find(|(brush_name, _)| *brush_name == name);
            brush.kind = found.ok_or(format!("There is no \"{name}\" brush."))?.1;
        }
        "size" => brush.size_points = words.number()?.clamp(SMALLEST_SIZE, BIGGEST_SIZE),
        "strength" => brush.strength = words.number()?.clamp(0.0, 1.0),
        "hardness" => brush.hardness = words.number()?.clamp(0.0, 1.0),
        "smoothing" => brush.smoothing = words.number()?.clamp(0.0, 1.0),
        "bigger" => brush.size_points = (brush.size_points * SIZE_STEP).min(BIGGEST_SIZE),
        "smaller" => brush.size_points = (brush.size_points / SIZE_STEP).max(SMALLEST_SIZE),
        "carve" => brush.is_carving = words.is_on_or_toggled(brush.is_carving)?,
        "mirror" => brush.is_mirrored = words.is_on_or_toggled(brush.is_mirrored)?,
        other => return Err(format!("\"brush {other}\" is not a command.")),
    }
    Ok(())
}

fn mask_command(app: &mut App, what: &str) -> Outcome {
    active_part(app)?;
    app.history.record("Mask", &app.document);
    let part = app.document.active_mut().ok_or(NO_PART)?;
    let mesh = Rc::make_mut(&mut part.mesh);
    match what {
        "clear" => mesh.mask.fill(0.0),
        "invert" => {
            for mask in mesh.mask.iter_mut() {
                *mask = 1.0 - *mask;
            }
        }
        other => return Err(format!("\"mask {other}\" is not a command.")),
    }
    app.redraw_active();
    Ok(())
}

fn cage_command(app: &mut App, mut words: Words) -> Outcome {
    match words.word()? {
        "build" => {
            const MOST_CAGE_FACES: usize = 120_000;
            let target_faces = words.whole_number()?.clamp(100, MOST_CAGE_FACES);
            let smoothing_passes = words.whole_number()?.min(40);
            let mut cage = active_part(app)?.clone();
            let mesh = voxel::rebuild(&cage.mesh, target_faces, smoothing_passes)?;
            app.message = format!("New cage has {} faces", mesh.face_count());
            cage.mesh = Rc::new(mesh);
            app.new_cage = Some(cage);
        }
        "replace" => {
            let cage = app.new_cage.take().ok_or("Build a new cage first.")?;
            app.history.record("Replace cage", &app.document);
            if let Some(part) = app.document.active_mut() {
                part.mesh = cage.mesh;
            }
            app.clear_selection();
        }
        "discard" => app.new_cage = None,
        "compare" => {
            app.compare = match words.word()? {
                "old" => Compare::Old,
                "split" => Compare::Split,
                "new" => Compare::New,
                other => return Err(format!("There is no \"{other}\" view.")),
            };
            return Ok(());
        }
        other => return Err(format!("\"cage {other}\" is not a command.")),
    }
    app.redraw_everything();
    Ok(())
}

fn set_color(app: &mut App, name: &str) -> Outcome {
    app.color_by = match name {
        "material" => ColorBy::Material,
        "density" => ColorBy::Density,
        "quality" => ColorBy::Quality,
        "islands" => ColorBy::Islands,
        "stretch" => ColorBy::Stretch,
        _ => return Err(format!("There is no \"{name}\" colouring.")),
    };
    app.redraw_everything();
    Ok(())
}

fn uv_command(app: &mut App, mut words: Words) -> Outcome {
    match words.word()? {
        "unwrap" => {
            let angle_limit = words.number()?.clamp(20.0, 85.0);
            let margin = words.number()?.clamp(0.0, 0.05);
            let mesh = active_mesh(app)?;
            const MOST_UNWRAP_FACES: usize = 60_000;
            if mesh.face_count() > MOST_UNWRAP_FACES {
                return Err(format!(
                    "Unwrap works on up to {MOST_UNWRAP_FACES} faces. Build a lighter cage in Topology first."
                ));
            }
            let uv_map = unwrap(&mesh, angle_limit, margin);
            app.message = format!("Unwrapped into {} islands", uv_map.island_count);
            app.history.record("Unwrap", &app.document);
            // Built as a new mesh, so the drawn points are split along the seams.
            let mut unwrapped = (*mesh).clone().finish();
            unwrapped.uv_map = Some(uv_map);
            app.replace_active_mesh(unwrapped);
            app.selected_island = None;
            app.frame_uv();
        }
        "select" => {
            app.selected_island = Some(words.whole_number()? as u32);
            app.redraw_active();
        }
        "rotate" => {
            let (sine, cosine) = words.number()?.to_radians().sin_cos();
            record_island_change(app, "Rotate island")?;
            app.change_island(|position, middle| {
                let across = position[0] - middle[0];
                let up = position[1] - middle[1];
                [middle[0] + across * cosine - up * sine, middle[1] + across * sine + up * cosine]
            });
        }
        "scale" => {
            let factor = words.number()?.clamp(0.05, 20.0);
            record_island_change(app, "Scale island")?;
            app.change_island(|position, middle| {
                [middle[0] + (position[0] - middle[0]) * factor, middle[1] + (position[1] - middle[1]) * factor]
            });
        }
        "frame" => app.frame_uv(),
        other => return Err(format!("\"uv {other}\" is not a command.")),
    }
    Ok(())
}

fn record_island_change(app: &mut App, name: &str) -> Outcome {
    if app.selected_island.is_none() {
        return Err("Select an island first.".to_string());
    }
    app.history.record(name, &app.document);
    Ok(())
}

fn view_command(app: &mut App, name: &str) -> Outcome {
    let (turn, tilt) = match name {
        "frame" => {
            app.frame_everything();
            return Ok(());
        }
        "focus" => {
            let (low, high) = active_part(app)?.scene_bounds();
            app.camera.look_at_box(low, high);
            return Ok(());
        }
        "home" => (37.0, 10.0),
        "front" => (0.0, 0.0),
        "right" => (90.0, 0.0),
        "back" => (180.0, 0.0),
        "left" => (270.0, 0.0),
        "top" => (0.0, 90.0),
        "bottom" => (0.0, -90.0),
        "opposite" => {
            app.camera.turn_to_opposite();
            return Ok(());
        }
        _ => return Err(format!("There is no \"{name}\" view.")),
    };
    app.camera.turn_toward(turn, tilt);
    Ok(())
}
