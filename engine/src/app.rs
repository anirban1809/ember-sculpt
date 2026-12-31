//! The running app: the open document, the chosen tools, and what the pointer
//! is doing. Both the Mac app and the web app hold exactly one of these.

use crate::camera::{Camera, Ray, VIEW_MAIN};
use crate::document::{Document, History, Part};
use crate::gizmo::{self, Change, Gizmo, GizmoDrag, GizmoKind, Handle};
use crate::grid::{self, FloorView, Grid};
use crate::mesh::{Hit, HitSides, Mesh, Neighbours, UvMap};
use crate::render::{self, Buffers, ColorBy, Layout};
use crate::sculpt::{apply_dab, Brush, BrushKind, Dab, Grab};
use crate::vector::{vec3, Placement, Vec3};
use std::collections::HashMap;
use std::rc::Rc;

/// Parts can't be squashed completely flat, because that can't be undone by scaling.
pub const SMALLEST_SCALE: f32 = 0.001;
/// The new cage is drawn like a part, but has a number no real part uses.
const NEW_CAGE_ID: u32 = u32::MAX;

/// Keys held down during a click. They are added together, so 3 is Shift and Control.
const SHIFT_KEY: u32 = 1;
const CONTROL_KEY: u32 = 2;
const OPTION_KEY: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Workspace {
    Model,
    Sculpt,
    Topology,
    Uv,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tool {
    Select,
    Move,
    Rotate,
    Scale,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Compare {
    Old,
    Split,
    New,
}

/// Which side of the split view an item is drawn on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Both,
    Left,
    Right,
    Hidden,
}

/// What a drag with the pointer is doing right now.
enum Drag {
    Orbit,
    Pan,
    Stroke(Stroke),
    Gizmo { drag: GizmoDrag, target: GizmoTarget },
}

struct Stroke {
    brush: Brush,
    last_dab: (f32, f32),
    last_place: Vec3,
    grab: Option<Grab>,
}

/// What a gizmo changes, and how it was before the drag.
enum GizmoTarget {
    Part { start: Placement, center: Vec3 },
    Faces { points: Vec<usize>, starts: Vec<Vec3> },
}

/// The pan and zoom of the flat UV view.
pub struct UvView {
    pub center: [f32; 2],
    /// How much of the layout fits from bottom to top.
    pub height: f32,
    pub width_points: f32,
    pub height_points: f32,
    pub is_dragging_island: bool,
    pub last_pointer: (f32, f32),
}

#[derive(Clone, Copy, Default)]
struct Versions {
    shape: u32,
}

pub struct App {
    pub document: Document,
    pub history: History,
    pub camera: Camera,
    pub workspace: Workspace,
    pub tool: Tool,
    /// True when the gizmo follows the part's own axes instead of the scene's.
    pub uses_part_axes: bool,
    pub is_selecting_faces: bool,
    /// True once the user has picked the active part. There is always an
    /// active part to work on, but it only shows as selected after a pick.
    pub is_part_selected: bool,
    /// One entry per face of the active part.
    pub selected_faces: Vec<bool>,
    pub brush: Brush,
    pub color_by: ColorBy,
    pub new_cage: Option<Part>,
    pub compare: Compare,
    pub selected_island: Option<u32>,
    pub uv_view: UvView,
    /// The floor grid. It belongs to the screen, so it isn't saved or undone.
    pub grid: Grid,
    pub message: String,
    /// Goes up with every change, so the apps know when to save or refresh.
    pub change_count: u32,

    drag: Option<Drag>,
    /// The name of a drag that has started but hasn't changed anything yet.
    /// A plain click must not add an undo step.
    unrecorded_drag: Option<&'static str>,
    /// Set by a press that selects something if it turns out to be a click and
    /// not a drag. Holds whether Shift was down.
    pending_click: Option<bool>,
    hovered_handle: Option<Handle>,
    pointer_start: (f32, f32),
    pointer_last: (f32, f32),
    hover: Option<(Hit, f32)>,
    neighbours: Option<Neighbours>,
    versions: HashMap<u32, Versions>,
    next_version: u32,
    layouts: HashMap<u32, Layout>,

    pub buffers: Buffers,
    pub line_points: Vec<f32>,
    pub matrix: [f32; 16],
    pub text: String,
}

impl Default for App {
    fn default() -> App {
        App {
            document: Document { name: "Untitled".to_string(), ..Document::default() },
            history: History::default(),
            camera: Camera::default(),
            workspace: Workspace::Model,
            tool: Tool::Select,
            uses_part_axes: false,
            is_selecting_faces: false,
            is_part_selected: false,
            selected_faces: Vec::new(),
            brush: Brush::default(),
            color_by: ColorBy::Material,
            new_cage: None,
            compare: Compare::Split,
            selected_island: None,
            uv_view: UvView {
                center: [0.5, 0.5],
                height: 1.12,
                width_points: 600.0,
                height_points: 600.0,
                is_dragging_island: false,
                last_pointer: (0.0, 0.0),
            },
            grid: Grid::default(),
            message: String::new(),
            change_count: 0,
            drag: None,
            unrecorded_drag: None,
            pending_click: None,
            hovered_handle: None,
            pointer_start: (0.0, 0.0),
            pointer_last: (0.0, 0.0),
            hover: None,
            neighbours: None,
            versions: HashMap::new(),
            next_version: 1,
            layouts: HashMap::new(),
            buffers: Buffers::default(),
            line_points: Vec::new(),
            matrix: [0.0; 16],
            text: String::new(),
        }
    }
}

impl App {
    // ----- Opening and changing the document -----

    pub fn open(&mut self, document: Document) {
        self.document = document;
        self.history = History::default();
        self.new_cage = None;
        self.color_by = ColorBy::Material;
        self.is_part_selected = false;
        self.clear_selection();
        self.frame_everything();
        self.redraw_everything();
    }

    /// Adds the parts of another document to this one.
    pub fn append(&mut self, other: Document) {
        self.history.record("Append", &self.document);
        for part in other.parts {
            let name = self.document.unused_name(&part.name);
            let index = self.document.add_part(&name, Mesh::default());
            let added = &mut self.document.parts[index];
            added.mesh = part.mesh;
            added.placement = part.placement;
            added.material = part.material;
            added.is_visible = part.is_visible;
        }
        self.clear_selection();
        self.redraw_everything();
    }

    pub fn frame_everything(&mut self) {
        let (low, high) = self.document.bounds();
        self.camera.look_at_box(low, high);
    }

    pub fn clear_selection(&mut self) {
        let face_count = self.document.active().map_or(0, |part| part.mesh.face_count());
        self.selected_faces = vec![false; face_count];
        self.selected_island = None;
        self.hover = None;
    }

    pub fn selected_face_count(&self) -> usize {
        self.selected_faces.iter().filter(|is_selected| **is_selected).count()
    }

    pub fn choose_part(&mut self, index: usize) {
        if index >= self.document.parts.len() || index == self.document.active_part {
            return;
        }
        self.document.active_part = index;
        // A new cage belongs to the part it was built from.
        self.new_cage = None;
        self.clear_selection();
        self.redraw_everything();
    }

    /// Swaps the active part's mesh for a new one.
    pub fn replace_active_mesh(&mut self, mesh: Mesh) {
        if let Some(part) = self.document.active_mut() {
            part.mesh = Rc::new(mesh);
        }
        self.redraw_active();
    }

    pub fn redraw_everything(&mut self) {
        let mut ids: Vec<u32> = self.document.parts.iter().map(|part| part.id).collect();
        ids.push(NEW_CAGE_ID);
        for id in ids {
            self.mark_changed(id);
        }
        self.change_count += 1;
    }

    pub fn redraw_active(&mut self) {
        if let Some(part) = self.document.active() {
            let id = part.id;
            self.mark_changed(id);
        }
        self.change_count += 1;
    }

    fn mark_changed(&mut self, id: u32) {
        let version = self.take_version();
        self.versions.insert(id, Versions { shape: version });
    }

    fn take_version(&mut self) -> u32 {
        self.next_version += 1;
        self.next_version
    }

    // ----- Items to draw: every part, then the new cage if there is one -----

    pub fn item_count(&self) -> usize {
        self.document.parts.len() + usize::from(self.new_cage.is_some())
    }

    fn item(&self, index: usize) -> Option<&Part> {
        if index == self.document.parts.len() {
            return self.new_cage.as_ref();
        }
        self.document.parts.get(index)
    }

    pub fn item_id(&self, index: usize) -> u32 {
        if index == self.document.parts.len() {
            return NEW_CAGE_ID;
        }
        self.item(index).map_or(0, |part| part.id)
    }

    /// Changes whenever the item must be sent to the graphics card again.
    pub fn item_version(&self, index: usize) -> u32 {
        self.versions.get(&self.item_id(index)).map_or(0, |versions| versions.shape)
    }

    /// Changes only when the item's triangle and line lists change.
    pub fn item_layout_version(&self, index: usize) -> u32 {
        self.layouts.get(&self.item_id(index)).map_or(0, |layout| layout.version)
    }

    pub fn item_side(&self, index: usize) -> Side {
        let is_new_cage = index == self.document.parts.len();
        if is_new_cage {
            return match self.compare {
                Compare::Old => Side::Hidden,
                Compare::Split => Side::Right,
                Compare::New => Side::Both,
            };
        }
        let Some(part) = self.item(index) else {
            return Side::Hidden;
        };
        if !part.is_visible {
            return Side::Hidden;
        }
        let is_being_replaced = self.new_cage.is_some() && index == self.document.active_part;
        if !is_being_replaced {
            return Side::Both;
        }
        match self.compare {
            Compare::Old => Side::Both,
            Compare::Split => Side::Left,
            Compare::New => Side::Hidden,
        }
    }

    pub fn item_is_active(&self, index: usize) -> bool {
        index == self.document.active_part || index == self.document.parts.len()
    }

    /// Fills `buffers` with everything needed to draw one item.
    pub fn build_item(&mut self, index: usize) {
        let id = self.item_id(index);
        let is_active_part = index == self.document.active_part;
        let is_new_cage = index == self.document.parts.len();
        // Special colours are only about the part being worked on.
        let color_by = if is_active_part || is_new_cage { self.color_by } else { ColorBy::Material };
        let Some(part) = self.item(index).cloned() else {
            return;
        };

        let is_split = render::needs_split(color_by);
        let can_reuse_layout = match self.layouts.get(&id) {
            Some(layout) => layout.structure_id == part.mesh.structure_id && layout.is_split == is_split,
            None => false,
        };
        if !can_reuse_layout {
            let version = self.take_version();
            self.layouts.insert(id, render::make_layout(&part.mesh, is_split, version));
        }

        let shows_selection = is_active_part && self.selected_faces.len() == part.mesh.face_count();
        let selected = if shows_selection { Some(self.selected_faces.as_slice()) } else { None };
        render::fill_buffers(&part, &self.layouts[&id], color_by, selected, &mut self.buffers);
    }

    pub fn build_uv(&mut self) {
        let Some(part) = self.document.active() else {
            self.buffers = Buffers::default();
            return;
        };
        let mesh = part.mesh.clone();
        render::fill_uv_buffers(&mesh, self.selected_island, self.color_by, &mut self.buffers);
    }

    pub fn build_floor(&mut self) {
        let (low, _) = self.document.bounds();
        let view = FloorView {
            target: self.camera.target,
            eye: self.camera.eye(),
            distance: self.camera.distance,
            far: self.camera.far_distance(),
        };
        self.line_points = grid::floor_lines(&self.grid, low.z - 0.005, &view);
    }

    /// The brush circle, and its mirror image when mirroring is on.
    pub fn build_brush_circle(&mut self) {
        const MAIN_COLOR: [f32; 3] = [0.92, 0.95, 1.0];
        const MIRROR_COLOR: [f32; 3] = [0.45, 0.62, 0.80];
        self.line_points.clear();
        if self.workspace != Workspace::Sculpt {
            return;
        }
        let (Some((hit, radius)), Some(part)) = (self.hover, self.document.active()) else {
            return;
        };
        // Lifted slightly, so the surface doesn't hide it.
        let lift = radius * 0.04;
        let converter = part.placement.converter();
        let mut add = |point: Vec3, normal: Vec3, color: [f32; 3]| {
            let normal = converter.normal_to_scene(normal);
            let center = converter.point_to_scene(point) + normal * lift;
            render::add_circle(&mut self.line_points, center, normal, radius, color);
        };
        if self.brush.is_mirrored {
            add(hit.point.mirrored_x(), hit.normal.mirrored_x(), MIRROR_COLOR);
        }
        add(hit.point, hit.normal, MAIN_COLOR);
    }

    /// The move, rotate or scale handles, as triangles.
    pub fn build_gizmo(&mut self) {
        self.line_points.clear();
        let Some(gizmo) = self.gizmo() else {
            return;
        };
        let drag = match &self.drag {
            Some(Drag::Gizmo { drag, .. }) => Some(drag),
            _ => None,
        };
        gizmo::draw(&mut self.line_points, &self.camera, &gizmo, self.hovered_handle, drag);
    }

    /// The outline of the UV square, with fainter lines at every quarter.
    pub fn build_uv_frame(&mut self) {
        const OUTLINE: [f32; 3] = [0.55, 0.57, 0.61];
        const FAINT: [f32; 3] = [0.21, 0.215, 0.23];
        self.line_points.clear();
        for (quarter, color) in [(1, FAINT), (2, FAINT), (3, FAINT), (0, OUTLINE), (4, OUTLINE)] {
            let offset = quarter as f32 * 0.25;
            render::add_line(&mut self.line_points, vec3(offset, 0.0, 0.0), vec3(offset, 1.0, 0.0), color);
            render::add_line(&mut self.line_points, vec3(0.0, offset, 0.0), vec3(1.0, offset, 0.0), color);
        }
    }

    /// Fits the whole UV square in its view.
    pub fn frame_uv(&mut self) {
        const ROOM_AROUND: f32 = 1.12;
        let view = &mut self.uv_view;
        view.center = [0.5, 0.5];
        view.height = ROOM_AROUND * (view.height_points / view.width_points).max(1.0);
    }

    pub fn build_view_matrix(&mut self, view: u32, aspect: f32, depth_starts_at_zero: bool) {
        let (low, high) = if view == VIEW_MAIN { (Vec3::ZERO, Vec3::ZERO) } else { self.document.bounds() };
        self.matrix = self.camera.view_matrix(view, aspect, depth_starts_at_zero, low, high).values;
    }

    /// Places the UV square on screen. It is flat, so depth doesn't matter.
    pub fn build_uv_matrix(&mut self) {
        let view = &self.uv_view;
        let across = 2.0 / (view.height * view.width_points / view.height_points);
        let up = 2.0 / view.height;
        self.matrix = [0.0; 16];
        self.matrix[0] = across;
        self.matrix[5] = up;
        self.matrix[12] = -view.center[0] * across;
        self.matrix[13] = -view.center[1] * up;
        self.matrix[14] = 0.5;
        self.matrix[15] = 1.0;
    }

    // ----- The pointer in the main 3D view -----

    /// `is_main_button` is false for the middle and right mouse buttons.
    pub fn pointer_down(&mut self, x: f32, y: f32, is_main_button: bool, keys: u32) {
        self.finish_drag();
        self.camera.finish_turning();
        self.pointer_start = (x, y);
        self.pointer_last = (x, y);
        let has_shift = keys & SHIFT_KEY != 0;
        let has_control = keys & CONTROL_KEY != 0;
        let has_option = keys & OPTION_KEY != 0;

        if !is_main_button || has_option {
            self.drag = Some(if has_shift { Drag::Pan } else { Drag::Orbit });
            return;
        }
        let started = match self.workspace {
            Workspace::Sculpt => self.start_stroke(x, y, has_shift, has_control),
            Workspace::Model => {
                let gizmo_drag = self.start_gizmo_drag(x, y);
                if gizmo_drag.is_none() {
                    self.pending_click = Some(has_shift);
                }
                gizmo_drag
            }
            Workspace::Topology | Workspace::Uv => None,
        };
        // Dragging with nothing else to do turns the view, which suits trackpads.
        self.drag = Some(started.unwrap_or(Drag::Orbit));
    }

    /// `keys` works as in `pointer_down`, so snapping can start during a drag.
    pub fn pointer_move(&mut self, x: f32, y: f32, keys: u32) {
        let step = (x - self.pointer_last.0, y - self.pointer_last.1);
        self.pointer_last = (x, y);
        // Taken out while it is used, so the rest of the app can be changed.
        let Some(mut drag) = self.drag.take() else {
            self.update_hover(x, y);
            return;
        };
        match &mut drag {
            Drag::Orbit => self.camera.orbit(step.0, step.1),
            Drag::Pan => self.camera.pan(step.0, step.1),
            Drag::Stroke(stroke) => self.continue_stroke(stroke, x, y),
            Drag::Gizmo { drag, target } => {
                drag.follow(&self.camera, x, y, keys & CONTROL_KEY != 0);
                self.apply_gizmo(drag, target);
            }
        }
        self.drag = Some(drag);
    }

    pub fn pointer_up(&mut self) {
        let (across, down) = self.drag_distance(self.pointer_last.0, self.pointer_last.1);
        let was_click = across.hypot(down) < LONGEST_CLICK_POINTS;
        if let (Some(has_shift), true) = (self.pending_click, was_click) {
            self.select_at(self.pointer_start.0, self.pointer_start.1, has_shift);
        }
        self.finish_drag();
    }

    /// Ends a drag where it is. Commands do this first, so that Undo in the
    /// middle of a drag can't be overwritten by the next pointer movement.
    pub fn finish_drag(&mut self) {
        if let Some(Drag::Stroke(_)) = self.drag {
            // Sculpting can turn smooth areas sharp, so work out the edges again.
            if let Some(part) = self.document.active() {
                let id = part.id;
                self.layouts.remove(&id);
            }
            self.redraw_active();
        }
        self.drag = None;
        self.unrecorded_drag = None;
        self.pending_click = None;
    }

    fn part_hit(&self, part: &Part, ray: &Ray, sides: HitSides) -> Option<Hit> {
        let converter = part.placement.converter();
        let origin = converter.point_to_part(ray.origin);
        let direction = converter.direction_to_part(ray.direction);
        part.mesh.hit_by_ray(origin, direction, sides)
    }

    /// The nearest visible part under a point on screen. The backs of faces
    /// count too, because they are also drawn.
    pub fn find_part_at(&self, x: f32, y: f32) -> Option<(usize, Hit)> {
        let ray = self.camera.ray_through(x, y);
        let mut nearest: Option<(usize, Hit)> = None;
        for (index, part) in self.document.parts.iter().enumerate() {
            if !part.is_visible {
                continue;
            }
            let Some(hit) = self.part_hit(part, &ray, HitSides::Both) else {
                continue;
            };
            let is_nearer = nearest.is_none_or(|(_, best)| hit.distance < best.distance);
            if is_nearer {
                nearest = Some((index, hit));
            }
        }
        nearest
    }

    fn select_at(&mut self, x: f32, y: f32, keep_others: bool) {
        let Some((index, hit)) = self.find_part_at(x, y) else {
            // A click on empty space lets go of the part, unless Shift adds to the selection.
            if !keep_others {
                self.is_part_selected = false;
            }
            return;
        };
        self.choose_part(index);
        self.is_part_selected = true;
        if !self.is_selecting_faces {
            return;
        }
        let was_selected = self.selected_faces[hit.face];
        if !keep_others {
            self.clear_selection();
        }
        self.selected_faces[hit.face] = !(was_selected && keep_others);
        self.redraw_active();
    }

    // ----- Moving, turning and scaling -----

    /// The gizmo for the current tool and selection, if there should be one.
    pub fn gizmo(&self) -> Option<Gizmo> {
        let kind = match self.tool {
            Tool::Select => return None,
            Tool::Move => GizmoKind::Move,
            Tool::Rotate => GizmoKind::Rotate,
            Tool::Scale => GizmoKind::Scale,
        };
        let part = self.document.active()?;
        if self.workspace != Workspace::Model || !part.is_visible {
            return None;
        }
        // Stretching a turned part along the scene's axes would slant it, and a
        // part's scale can't store that.
        let must_use_part_axes = kind == GizmoKind::Scale && !self.is_changing_faces();
        let uses_part_axes = self.uses_part_axes || must_use_part_axes;
        let axes = if uses_part_axes { part.placement.axes() } else { Placement::default().axes() };
        let pivot = part.placement.converter().point_to_scene(self.selection_center(part));
        Some(Gizmo { kind, pivot, axes })
    }

    /// False when the tools change the whole part.
    fn is_changing_faces(&self) -> bool {
        self.is_selecting_faces && self.selected_face_count() > 0
    }

    /// Every point of the selected faces, once each.
    fn selected_points(&self, mesh: &Mesh) -> Vec<usize> {
        let mut points: Vec<usize> = Vec::new();
        for face in 0..mesh.face_count() {
            if self.selected_faces[face] {
                points.extend(mesh.face(face).iter().map(|point| *point as usize));
            }
        }
        points.sort_unstable();
        points.dedup();
        points
    }

    /// The middle of whatever the tools would change, in the part's own space.
    fn selection_center(&self, part: &Part) -> Vec3 {
        if !self.is_changing_faces() {
            let (low, high) = part.mesh.bounds();
            return (low + high) * 0.5;
        }
        let points = self.selected_points(&part.mesh);
        let mut sum = Vec3::ZERO;
        for point in &points {
            sum = sum + part.mesh.positions[*point];
        }
        sum * (1.0 / points.len() as f32)
    }

    fn start_gizmo_drag(&mut self, x: f32, y: f32) -> Option<Drag> {
        let gizmo = self.gizmo()?;
        let handle = gizmo.handle_at(&self.camera, x, y)?;
        let drag = gizmo.start_drag(&self.camera, handle, x, y)?;
        let part = self.document.active()?;
        let target = if self.is_changing_faces() {
            let points = self.selected_points(&part.mesh);
            let starts = points.iter().map(|point| part.mesh.positions[*point]).collect();
            GizmoTarget::Faces { points, starts }
        } else {
            GizmoTarget::Part { start: part.placement, center: self.selection_center(part) }
        };
        self.unrecorded_drag = Some(match gizmo.kind {
            GizmoKind::Move => "Move",
            GizmoKind::Rotate => "Rotate",
            GizmoKind::Scale => "Scale",
        });
        Some(Drag::Gizmo { drag, target })
    }

    /// Describes the gizmo drag in progress. Empty when there is none.
    pub fn drag_description(&self) -> String {
        match &self.drag {
            Some(Drag::Gizmo { drag, .. }) if self.unrecorded_drag.is_none() => drag.describe(),
            _ => String::new(),
        }
    }

    /// Adds the undo step for a drag, just before its first change.
    fn record_drag(&mut self) {
        if let Some(name) = self.unrecorded_drag.take() {
            self.history.record(name, &self.document);
        }
    }

    /// How far the pointer has gone since the button was pressed.
    fn drag_distance(&self, x: f32, y: f32) -> (f32, f32) {
        (x - self.pointer_start.0, y - self.pointer_start.1)
    }

    fn apply_gizmo(&mut self, drag: &GizmoDrag, target: &GizmoTarget) {
        let has_changed_nothing = self.unrecorded_drag.is_some() && drag.change.is_nothing();
        if has_changed_nothing {
            return;
        }
        self.record_drag();
        let Some(part) = self.document.active_mut() else {
            return;
        };
        match target {
            GizmoTarget::Part { start, center } => {
                part.placement = changed_placement(start, *center, &drag.start, &drag.change);
            }
            GizmoTarget::Faces { points, starts } => {
                let converter = part.placement.converter();
                let mesh = Rc::make_mut(&mut part.mesh);
                for (point, start) in points.iter().zip(starts) {
                    let moved = changed_point(converter.point_to_scene(*start), &drag.start, &drag.change);
                    mesh.positions[*point] = converter.point_to_part(moved);
                }
                mesh.update_normals();
                let id = part.id;
                self.layouts.remove(&id);
            }
        }
        self.redraw_active();
    }

    // ----- Sculpting -----

    fn active_hit(&self, x: f32, y: f32) -> Option<Hit> {
        let part = self.document.active()?;
        if !part.is_visible {
            return None;
        }
        // Brushes push along the front of the surface, so they ignore backs.
        self.part_hit(part, &self.camera.ray_through(x, y), HitSides::FrontOnly)
    }

    /// The brush size in the scene, which depends on how far away the surface is.
    fn brush_radius_at(&self, hit: &Hit, size_points: f32) -> f32 {
        let place = self.document.active().map_or(hit.point, |part| part.placement.converter().point_to_scene(hit.point));
        self.camera.scene_size_of_point(place) * size_points
    }

    pub fn update_hover(&mut self, x: f32, y: f32) {
        self.hovered_handle = self.gizmo().and_then(|gizmo| gizmo.handle_at(&self.camera, x, y));
        if self.workspace != Workspace::Sculpt {
            self.hover = None;
            return;
        }
        self.hover = self.active_hit(x, y).map(|hit| (hit, self.brush_radius_at(&hit, self.brush.size_points)));
    }

    pub fn clear_hover(&mut self) {
        self.hover = None;
        self.hovered_handle = None;
    }

    fn start_stroke(&mut self, x: f32, y: f32, has_shift: bool, has_control: bool) -> Option<Drag> {
        let hit = self.active_hit(x, y)?;
        let mut brush = self.brush.clone();
        if has_shift {
            brush.kind = BrushKind::Smooth;
        }
        if has_control {
            brush.is_carving = !brush.is_carving;
        }
        self.history.record(&brush_title(brush.kind), &self.document);

        let part = self.document.active()?;
        let scale = part.placement.average_scale();
        let mesh = part.mesh.clone();
        let has_neighbours = self.neighbours.as_ref().is_some_and(|known| known.structure_id == mesh.structure_id);
        if !has_neighbours {
            self.neighbours = Some(Neighbours::of_mesh(&mesh));
        }

        let radius = self.brush_radius_at(&hit, brush.size_points) / scale;
        let dab = Dab { center: hit.point, normal: hit.normal, radius, movement: Vec3::ZERO, twist_radians: 0.0 };
        let grab = if brush.kind == BrushKind::Move { Some(Grab::start(&mesh, &brush, &dab)) } else { None };
        let stroke = Stroke { brush, last_dab: (x, y), last_place: hit.point, grab };
        self.press(&stroke, dab);
        self.update_hover(x, y);
        Some(Drag::Stroke(stroke))
    }

    fn continue_stroke(&mut self, stroke: &mut Stroke, x: f32, y: f32) {
        if let Some(grab) = &stroke.grab {
            let (across, down) = self.drag_distance(x, y);
            let Some(part) = self.document.active_mut() else {
                return;
            };
            let converter = part.placement.converter();
            let place = converter.point_to_scene(stroke.last_place);
            let movement = converter.direction_to_part(self.camera.screen_move_to_scene(across, down, place));
            let mesh = Rc::make_mut(&mut part.mesh);
            grab.move_to(mesh, movement);
            mesh.update_normals();
            self.hover = None;
            self.redraw_active();
            return;
        }

        // Dabs are spread evenly along the stroke, however fast the pointer
        // moves. A very fast move uses fewer dabs so the app keeps up.
        const SPACING: f32 = 0.18;
        const MOST_DABS_PER_MOVE: f32 = 10.0;
        let across = x - stroke.last_dab.0;
        let down = y - stroke.last_dab.1;
        let distance = (across * across + down * down).sqrt();
        let spacing = (stroke.brush.size_points * SPACING).max(1.0);
        if distance < spacing {
            return;
        }
        let dab_count = (distance / spacing).floor().min(MOST_DABS_PER_MOVE);
        let start = stroke.last_dab;
        for step in 1..=dab_count as usize {
            let share = step as f32 / dab_count;
            let place = (start.0 + across * share, start.1 + down * share);
            let Some(hit) = self.active_hit(place.0, place.1) else {
                continue;
            };
            let scale = self.document.active().map_or(1.0, |part| part.placement.average_scale());
            let dab = Dab {
                center: hit.point,
                normal: hit.normal,
                radius: self.brush_radius_at(&hit, stroke.brush.size_points) / scale,
                movement: hit.point - stroke.last_place,
                twist_radians: (across / dab_count) * TWIST_RADIANS_PER_POINT,
            };
            stroke.last_place = hit.point;
            self.press(stroke, dab);
        }
        stroke.last_dab = (x, y);
        self.update_hover(x, y);
    }

    /// Applies one dab, and its mirror image when mirroring is on.
    fn press(&mut self, stroke: &Stroke, dab: Dab) {
        if stroke.grab.is_some() {
            return;
        }
        let (Some(part), Some(neighbours)) = (self.document.active_mut(), self.neighbours.as_ref()) else {
            return;
        };
        // The undo history may still hold this mesh. If so, this makes a copy.
        let mesh = Rc::make_mut(&mut part.mesh);
        apply_dab(mesh, neighbours, &stroke.brush, &dab);
        if stroke.brush.is_mirrored {
            apply_dab(mesh, neighbours, &stroke.brush, &dab.mirrored());
        }
        mesh.update_normals();
        self.redraw_active();
    }

    // ----- The flat UV view -----

    fn uv_place(&self, x: f32, y: f32) -> [f32; 2] {
        let view = &self.uv_view;
        let size = view.height / view.height_points;
        [
            view.center[0] + (x - view.width_points * 0.5) * size,
            view.center[1] - (y - view.height_points * 0.5) * size,
        ]
    }

    pub fn uv_pointer_down(&mut self, x: f32, y: f32, is_main_button: bool) {
        self.uv_view.last_pointer = (x, y);
        self.uv_view.is_dragging_island = false;
        if !is_main_button {
            return;
        }
        let place = self.uv_place(x, y);
        let island = self.document.active().and_then(|part| island_at(&part.mesh, place));
        self.selected_island = island;
        if island.is_some() {
            self.unrecorded_drag = Some("Move island");
            self.uv_view.is_dragging_island = true;
        }
        self.redraw_active();
    }

    pub fn uv_pointer_move(&mut self, x: f32, y: f32) {
        let size = self.uv_view.height / self.uv_view.height_points;
        let across = (x - self.uv_view.last_pointer.0) * size;
        let up = -(y - self.uv_view.last_pointer.1) * size;
        self.uv_view.last_pointer = (x, y);
        if self.uv_view.is_dragging_island {
            self.record_drag();
            self.change_island(|position, _| [position[0] + across, position[1] + up]);
        } else {
            self.uv_view.center[0] -= across;
            self.uv_view.center[1] -= up;
        }
    }

    pub fn uv_pointer_up(&mut self) {
        self.uv_view.is_dragging_island = false;
        self.unrecorded_drag = None;
    }

    pub fn uv_zoom(&mut self, factor: f32) {
        self.uv_view.height = (self.uv_view.height * factor).clamp(0.02, 6.0);
    }

    /// Moves every corner of the selected island. The change is given each
    /// corner's position and the middle of the island.
    pub fn change_island(&mut self, change: impl Fn([f32; 2], [f32; 2]) -> [f32; 2]) {
        let (Some(island), Some(part)) = (self.selected_island, self.document.active_mut()) else {
            return;
        };
        let mesh = Rc::make_mut(&mut part.mesh);
        let Some(mut uv_map) = mesh.uv_map.take() else {
            return;
        };
        let corners = island_corners(mesh, &uv_map, island);
        let mut low = [f32::MAX; 2];
        let mut high = [f32::MIN; 2];
        for corner in &corners {
            let position = uv_map.corner_positions[*corner];
            for side in 0..2 {
                low[side] = low[side].min(position[side]);
                high[side] = high[side].max(position[side]);
            }
        }
        let middle = [(low[0] + high[0]) * 0.5, (low[1] + high[1]) * 0.5];
        for corner in corners {
            uv_map.corner_positions[corner] = change(uv_map.corner_positions[corner], middle);
        }
        mesh.uv_map = Some(uv_map);
        self.redraw_active();
    }
}

/// A press that moves further than this is a drag and not a click.
const LONGEST_CLICK_POINTS: f32 = 4.0;
const TWIST_RADIANS_PER_POINT: f32 = 0.012;

/// Changes a whole part. `center` is the pivot in the part's own space.
fn changed_placement(start: &Placement, center: Vec3, gizmo: &Gizmo, change: &Change) -> Placement {
    let mut placement = *start;
    match change {
        Change::Move(movement) => {
            placement.position = start.position + *movement;
            return placement;
        }
        Change::Turn { axis, radians } => return start.turned_around(gizmo.pivot, *axis, *radians),
        Change::Stretch { axis: 0, factor } => placement.scale.x *= factor,
        Change::Stretch { axis: 1, factor } => placement.scale.y *= factor,
        Change::Stretch { factor, .. } => placement.scale.z *= factor,
        Change::Resize(factor) => placement.scale = placement.scale * *factor,
    }
    placement.scale = placement.scale.max(vec3(SMALLEST_SCALE, SMALLEST_SCALE, SMALLEST_SCALE));
    // Scaling happens around the part's origin. Shift it back, so the middle of
    // the gizmo stays where it was.
    let moved_pivot = placement.converter().point_to_scene(center);
    placement.position = placement.position + gizmo.pivot - moved_pivot;
    placement
}

/// Changes one point in the scene, for tools that work on selected faces.
fn changed_point(point: Vec3, gizmo: &Gizmo, change: &Change) -> Vec3 {
    let from_pivot = point - gizmo.pivot;
    match change {
        Change::Move(movement) => point + *movement,
        Change::Turn { axis, radians } => gizmo.pivot + from_pivot.rotated_around(*axis, *radians),
        Change::Stretch { axis, factor } => {
            let direction = gizmo.axes[*axis];
            point + direction * (from_pivot.dot(direction) * (factor - 1.0))
        }
        Change::Resize(factor) => gizmo.pivot + from_pivot * *factor,
    }
}

fn brush_title(kind: BrushKind) -> String {
    format!("{kind:?}")
}

fn island_corners(mesh: &Mesh, uv_map: &UvMap, island: u32) -> Vec<usize> {
    let mut corners = Vec::new();
    for face in 0..mesh.face_count() {
        if uv_map.face_islands[face] == island {
            corners.extend(mesh.corner_range(face));
        }
    }
    corners
}

fn island_at(mesh: &Mesh, place: [f32; 2]) -> Option<u32> {
    let uv_map = mesh.uv_map.as_ref()?;
    for face in 0..mesh.face_count() {
        if is_inside_outline(&uv_map.corner_positions[mesh.corner_range(face)], place) {
            return Some(uv_map.face_islands[face]);
        }
    }
    None
}

/// Counts how many sides a line to the right crosses. Odd means inside.
fn is_inside_outline(outline: &[[f32; 2]], place: [f32; 2]) -> bool {
    let mut is_inside = false;
    for index in 0..outline.len() {
        let from = outline[index];
        let to = outline[(index + 1) % outline.len()];
        if (from[1] > place[1]) == (to[1] > place[1]) {
            continue;
        }
        let crossing = from[0] + (place[1] - from[1]) / (to[1] - from[1]) * (to[0] - from[0]);
        if place[0] < crossing {
            is_inside = !is_inside;
        }
    }
    is_inside
}
