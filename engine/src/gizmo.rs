//! The handles for moving, turning and scaling, usually called a gizmo.
//!
//! This file knows where the handles are, which one is under the pointer, how
//! to draw them, and what change a drag on one of them asks for. app.rs then
//! makes that change to the part or the selected faces.

use crate::camera::{Camera, Ray};
use crate::scene_colors::SceneColors;
use crate::vector::{vec3, Vec3};
use std::f32::consts::{PI, TAU};

// Sizes on screen, in points. The gizmo stays this big at every zoom level.
const AXIS_LENGTH: f32 = 92.0;
/// The gap between the middle and the start of each arrow.
const AXIS_START: f32 = 14.0;
const TIP_LENGTH: f32 = 18.0;
const TIP_RADIUS: f32 = 6.0;
const BOX_HALF_SIZE: f32 = 5.5;
const MIDDLE_RADIUS: f32 = 7.0;
const SQUARE_NEAR: f32 = 26.0;
const SQUARE_FAR: f32 = 44.0;
const RING_RADIUS: f32 = 84.0;
const VIEW_RING_RADIUS: f32 = 102.0;
const LINE_WIDTH: f32 = 3.0;
const GUIDE_WIDTH: f32 = 1.2;
const GUIDE_LENGTH: f32 = 900.0;
/// How close the pointer must be to a handle.
const GRAB_DISTANCE: f32 = 8.0;

const RING_STEPS: usize = 72;
/// An arrow pointing this straight at the viewer can't be dragged sensibly.
const TOO_STRAIGHT_ON: f32 = 0.97;
/// A square seen this much from the side can't be dragged sensibly either.
const TOO_SIDEWAYS: f32 = 0.15;
/// Rings seen more from the side than this follow the pointer along the ring's
/// edge, because the angle under the pointer would jump around.
const RING_TOO_SIDEWAYS: f32 = 0.25;

/// The even steps used while the snap key is held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapSteps {
    /// In meters.
    pub distance: f32,
    pub degrees: f32,
    /// A share of the size, so 0.1 is 10%.
    pub scale: f32,
}

impl Default for SnapSteps {
    fn default() -> SnapSteps {
        SnapSteps { distance: 0.1, degrees: 15.0, scale: 0.1 }
    }
}

const AXIS_NAMES: [&str; 3] = ["X", "Y", "Z"];
const AXIS_COLORS: [[f32; 3]; 3] = [[0.86, 0.33, 0.33], [0.48, 0.73, 0.32], [0.33, 0.57, 0.93]];

// How see-through each piece is. 0 is solid and 1 is invisible.
const SOLID: f32 = 0.0;
const SQUARE_CLEARNESS: f32 = 0.45;
const FAINT: f32 = 0.78;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GizmoKind {
    Move,
    Rotate,
    Scale,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Handle {
    /// An arrow, a ring or a scaling box. 0 is X, 1 is Y and 2 is Z.
    Axis(usize),
    /// Moves along two axes at once. The number is the axis that stays put.
    Square(usize),
    /// Moves freely, or scales evenly.
    Middle,
    /// The outer ring, which turns around the direction you look in.
    ViewRing,
}

/// What a drag has asked for so far, measured from where it began.
#[derive(Clone, Copy, Debug)]
pub enum Change {
    Move(Vec3),
    Turn { axis: Vec3, radians: f32 },
    /// Scaling along one axis. The number says which of the gizmo's axes.
    Stretch { axis: usize, factor: f32 },
    Resize(f32),
}

impl Change {
    /// True when the drag hasn't had any effect yet.
    pub fn is_nothing(&self) -> bool {
        match self {
            Change::Move(movement) => *movement == Vec3::ZERO,
            Change::Turn { radians, .. } => *radians == 0.0,
            Change::Stretch { factor, .. } | Change::Resize(factor) => *factor == 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Gizmo {
    pub kind: GizmoKind,
    /// The middle of the gizmo, which stays still while turning and scaling.
    pub pivot: Vec3,
    pub axes: [Vec3; 3],
}

/// A drag on one of the handles.
#[derive(Clone, Debug)]
pub struct GizmoDrag {
    /// The gizmo as it was when the drag began.
    pub start: Gizmo,
    pub handle: Handle,
    pub change: Change,
    start_pointer: (f32, f32),
    /// The size of one screen point in the scene, when the drag began.
    point_size: f32,
    /// Where the pointer first touched the line or plane being dragged along.
    start_place: Vec3,
    turning: Turning,
}

/// What is needed to follow the pointer around a ring.
#[derive(Clone, Copy, Debug)]
struct Turning {
    axis: Vec3,
    /// From the middle toward the place where the ring was grabbed.
    start_direction: Vec3,
    /// How many radians each point of pointer movement adds. Only used for
    /// rings seen from the side.
    sideways: Option<(f32, f32)>,
    last_radians: f32,
    /// Can go past a full turn.
    total_radians: f32,
}

impl Gizmo {
    /// The size of one screen point at the gizmo.
    fn point_size(&self, camera: &Camera) -> f32 {
        camera.scene_size_of_point(self.pivot)
    }

    fn is_axis_usable(&self, axis: usize, camera: &Camera) -> bool {
        self.axes[axis].dot(self.toward_viewer(camera)).abs() < TOO_STRAIGHT_ON
    }

    fn is_square_usable(&self, axis: usize, camera: &Camera) -> bool {
        self.axes[axis].dot(self.toward_viewer(camera)).abs() > TOO_SIDEWAYS
    }

    fn toward_viewer(&self, camera: &Camera) -> Vec3 {
        (camera.eye() - self.pivot).normalized()
    }

    /// The four corners of the small square between two arrows.
    fn square_corners(&self, axis: usize, point_size: f32) -> [Vec3; 4] {
        let first = self.axes[(axis + 1) % 3];
        let second = self.axes[(axis + 2) % 3];
        let near = SQUARE_NEAR * point_size;
        let far = SQUARE_FAR * point_size;
        [
            self.pivot + first * near + second * near,
            self.pivot + first * far + second * near,
            self.pivot + first * far + second * far,
            self.pivot + first * near + second * far,
        ]
    }

    /// Finds the handle under a point on screen.
    pub fn handle_at(&self, camera: &Camera, x: f32, y: f32) -> Option<Handle> {
        let pivot_on_screen = camera.project(self.pivot)?;
        let pointer = (x, y);
        if self.kind == GizmoKind::Rotate {
            return self.ring_at(camera, pointer);
        }
        if distance_between(pointer, pivot_on_screen) < MIDDLE_RADIUS + 3.0 {
            return Some(Handle::Middle);
        }

        let point_size = self.point_size(camera);
        let mut nearest: Option<(f32, Handle)> = None;
        for axis in 0..3 {
            if !self.is_axis_usable(axis, camera) {
                continue;
            }
            let start = camera.project(self.pivot + self.axes[axis] * (AXIS_START * point_size))?;
            let end = camera.project(self.pivot + self.axes[axis] * (AXIS_LENGTH * point_size))?;
            keep_nearest(&mut nearest, distance_to_line(pointer, start, end), Handle::Axis(axis));
        }
        if let Some((_, handle)) = nearest {
            return Some(handle);
        }

        if self.kind == GizmoKind::Move {
            for axis in 0..3 {
                if self.is_square_usable(axis, camera) && self.is_over_square(camera, axis, pointer) {
                    return Some(Handle::Square(axis));
                }
            }
        }
        None
    }

    fn is_over_square(&self, camera: &Camera, axis: usize, pointer: (f32, f32)) -> bool {
        let normal = self.axes[axis];
        let Some(place) = place_on_plane(&camera.ray_through(pointer.0, pointer.1), self.pivot, normal) else {
            return false;
        };
        let point_size = self.point_size(camera);
        let from_pivot = place - self.pivot;
        let across = from_pivot.dot(self.axes[(axis + 1) % 3]) / point_size;
        let along = from_pivot.dot(self.axes[(axis + 2) % 3]) / point_size;
        let range = SQUARE_NEAR..=SQUARE_FAR;
        range.contains(&across) && range.contains(&along)
    }

    fn ring_at(&self, camera: &Camera, pointer: (f32, f32)) -> Option<Handle> {
        let mut nearest: Option<(f32, Handle)> = None;
        for handle in [Handle::Axis(0), Handle::Axis(1), Handle::Axis(2), Handle::ViewRing] {
            let ring = self.ring_points(camera, handle);
            for step in 0..ring.len() {
                let from = ring[step];
                let to = ring[(step + 1) % ring.len()];
                if !self.is_front_of_ring(camera, handle, from) {
                    continue;
                }
                let distance = distance_to_line(pointer, camera.project(from)?, camera.project(to)?);
                keep_nearest(&mut nearest, distance, handle);
            }
        }
        nearest.map(|(_, handle)| handle)
    }

    fn ring_axis(&self, camera: &Camera, handle: Handle) -> Vec3 {
        match handle {
            Handle::Axis(axis) => self.axes[axis],
            _ => self.toward_viewer(camera),
        }
    }

    fn ring_points(&self, camera: &Camera, handle: Handle) -> Vec<Vec3> {
        let radius = if handle == Handle::ViewRing { VIEW_RING_RADIUS } else { RING_RADIUS };
        let axis = self.ring_axis(camera, handle);
        let start = axis.any_perpendicular() * (radius * self.point_size(camera));
        let mut points = Vec::with_capacity(RING_STEPS);
        for step in 0..RING_STEPS {
            let angle = TAU * step as f32 / RING_STEPS as f32;
            points.push(self.pivot + start.rotated_around(axis, angle));
        }
        points
    }

    /// The far half of each ring is only drawn faintly, and can't be grabbed.
    fn is_front_of_ring(&self, camera: &Camera, handle: Handle, point: Vec3) -> bool {
        const A_LITTLE_BEHIND: f32 = -0.02;
        let direction = (point - self.pivot).normalized();
        handle == Handle::ViewRing || direction.dot(self.toward_viewer(camera)) > A_LITTLE_BEHIND
    }

    // ----- Dragging -----

    /// Returns nothing if the handle can't be dragged from this angle.
    pub fn start_drag(&self, camera: &Camera, handle: Handle, x: f32, y: f32) -> Option<GizmoDrag> {
        let turning = self.start_turning(camera, handle, x, y)?;
        let ray = camera.ray_through(x, y);
        let start_place = match (self.kind, handle) {
            (GizmoKind::Rotate, _) | (_, Handle::Middle | Handle::ViewRing) => self.pivot,
            (_, Handle::Axis(axis)) => place_on_line(&ray, self.pivot, self.axes[axis])?,
            (_, Handle::Square(axis)) => place_on_plane(&ray, self.pivot, self.axes[axis])?,
        };
        Some(GizmoDrag {
            start: *self,
            handle,
            change: Change::Move(Vec3::ZERO),
            start_pointer: (x, y),
            point_size: self.point_size(camera),
            start_place,
            turning,
        })
    }

    fn start_turning(&self, camera: &Camera, handle: Handle, x: f32, y: f32) -> Option<Turning> {
        let axis = self.ring_axis(camera, handle);
        let mut turning = Turning {
            axis,
            start_direction: axis.any_perpendicular(),
            sideways: None,
            last_radians: 0.0,
            total_radians: 0.0,
        };
        if self.kind != GizmoKind::Rotate {
            return Some(turning);
        }

        let is_sideways = axis.dot(self.toward_viewer(camera)).abs() < RING_TOO_SIDEWAYS;
        if !is_sideways {
            let place = place_on_plane(&camera.ray_through(x, y), self.pivot, axis)?;
            turning.start_direction = (place - self.pivot).normalized();
            return Some(turning);
        }

        // Find the grabbed place on the ring, then see which way it would move
        // on screen when the ring turns a little.
        let mut grabbed = self.pivot;
        let mut nearest_distance = f32::MAX;
        for point in self.ring_points(camera, handle) {
            let distance = distance_between((x, y), camera.project(point)?);
            if distance < nearest_distance && self.is_front_of_ring(camera, handle, point) {
                nearest_distance = distance;
                grabbed = point;
            }
        }
        const SMALL_TURN: f32 = 0.02;
        let turned = self.pivot + (grabbed - self.pivot).rotated_around(axis, SMALL_TURN);
        let before = camera.project(grabbed)?;
        let after = camera.project(turned)?;
        let step = (after.0 - before.0, after.1 - before.1);
        let length_squared = (step.0 * step.0 + step.1 * step.1).max(1e-6);
        turning.start_direction = (grabbed - self.pivot).normalized();
        turning.sideways = Some((step.0 / length_squared * SMALL_TURN, step.1 / length_squared * SMALL_TURN));
        Some(turning)
    }
}

impl GizmoDrag {
    /// Works out the change for a new pointer place. `steps` is given while the
    /// snap key is held.
    pub fn follow(&mut self, camera: &Camera, x: f32, y: f32, steps: Option<SnapSteps>) {
        let ray = camera.ray_through(x, y);
        let across = x - self.start_pointer.0;
        let down = y - self.start_pointer.1;
        let gizmo = self.start;

        match gizmo.kind {
            GizmoKind::Move => {
                let movement = match self.handle {
                    Handle::Axis(axis) => {
                        place_on_line(&ray, gizmo.pivot, gizmo.axes[axis]).map(|place| place - self.start_place)
                    }
                    Handle::Square(axis) => {
                        place_on_plane(&ray, gizmo.pivot, gizmo.axes[axis]).map(|place| place - self.start_place)
                    }
                    _ => Some(camera.screen_move_to_scene(across, down, gizmo.pivot)),
                };
                // The pointer can leave the plane, for example above the
                // horizon. The part then waits where it was.
                let Some(movement) = movement else {
                    return;
                };
                self.change = Change::Move(match steps {
                    Some(steps) => snap_movement(movement, &gizmo.axes, steps.distance),
                    None => movement,
                });
            }
            GizmoKind::Rotate => self.follow_ring(&ray, across, down, steps),
            GizmoKind::Scale => {
                let factor = match self.handle {
                    Handle::Axis(axis) => {
                        let Some(place) = place_on_line(&ray, gizmo.pivot, gizmo.axes[axis]) else {
                            return;
                        };
                        let dragged = (place - self.start_place).dot(gizmo.axes[axis]);
                        1.0 + dragged / (AXIS_LENGTH * self.point_size)
                    }
                    // Dragging right or up makes things bigger.
                    _ => {
                        const POINTS_TO_DOUBLE: f32 = 120.0;
                        2.0f32.powf((across - down) / POINTS_TO_DOUBLE)
                    }
                };
                let factor = match steps {
                    Some(steps) => round_to(factor, steps.scale),
                    None => factor,
                };
                // A size of zero or less would turn the part inside out.
                const SMALLEST_FACTOR: f32 = 0.01;
                let factor = factor.max(SMALLEST_FACTOR);
                self.change = match self.handle {
                    Handle::Axis(axis) => Change::Stretch { axis, factor },
                    _ => Change::Resize(factor),
                };
            }
        }
    }

    fn follow_ring(&mut self, ray: &Ray, across: f32, down: f32, steps: Option<SnapSteps>) {
        let turning = &mut self.turning;
        if let Some((radians_across, radians_down)) = turning.sideways {
            turning.total_radians = across * radians_across + down * radians_down;
        } else {
            let Some(place) = place_on_plane(ray, self.start.pivot, turning.axis) else {
                return;
            };
            let direction = place - self.start.pivot;
            let sine = turning.start_direction.cross(direction).dot(turning.axis);
            let cosine = turning.start_direction.dot(direction);
            let radians = sine.atan2(cosine);
            // The angle jumps from half a turn to minus half a turn. Adding up
            // small steps instead allows for more than one full turn.
            let mut step = radians - turning.last_radians;
            if step > PI {
                step -= TAU;
            } else if step < -PI {
                step += TAU;
            }
            turning.total_radians += step;
            turning.last_radians = radians;
        }
        let mut radians = turning.total_radians;
        if let Some(steps) = steps {
            radians = round_to(radians.to_degrees(), steps.degrees).to_radians();
        }
        self.change = Change::Turn { axis: turning.axis, radians };
    }

    /// The gizmo to draw during the drag. It travels along when moving.
    fn current(&self) -> Gizmo {
        let mut gizmo = self.start;
        if let Change::Move(movement) = self.change {
            gizmo.pivot = gizmo.pivot + movement;
        }
        gizmo
    }

    /// A short text such as "Move X 0.250", shown while dragging.
    pub fn describe(&self) -> String {
        let axis_name = match self.handle {
            Handle::Axis(axis) => AXIS_NAMES[axis],
            _ => "",
        };
        let text = match self.change {
            Change::Move(movement) => match self.handle {
                Handle::Axis(axis) => format!("Move {axis_name} {:.3}", movement.dot(self.start.axes[axis])),
                _ => format!("Move X {:.3}  Y {:.3}  Z {:.3}", movement.x, movement.y, movement.z),
            },
            Change::Turn { radians, .. } => format!("Rotate {axis_name} {:.1}\u{b0}", radians.to_degrees()),
            Change::Stretch { factor, .. } => format!("Scale {axis_name} {factor:.3}"),
            Change::Resize(factor) => format!("Scale {factor:.3}"),
        };
        // Handles without a letter would leave two spaces in a row.
        text.replace("Rotate  ", "Rotate ").replace("-0.000", "0.000")
    }
}

// ----- Drawing -----

/// Collects coloured triangles that always face the viewer.
struct Painter<'a> {
    points: &'a mut Vec<f32>,
    toward_viewer: Vec3,
    /// The size of one screen point in the scene.
    point_size: f32,
    color_in_use: [f32; 3],
}

impl Painter<'_> {
    fn triangle(&mut self, corners: [Vec3; 3], color: [f32; 3], clearness: f32) {
        for corner in corners {
            self.points.extend_from_slice(&corner.to_array());
            self.points.extend_from_slice(&[0.0, 0.0, 1.0, 0.0, 0.0]);
            self.points.extend_from_slice(&color);
            // Lines and handles use the twelfth number for how see-through they are.
            self.points.push(clearness);
        }
    }

    fn four_corners(&mut self, corners: [Vec3; 4], color: [f32; 3], clearness: f32) {
        self.triangle([corners[0], corners[1], corners[2]], color, clearness);
        self.triangle([corners[0], corners[2], corners[3]], color, clearness);
    }

    /// Graphics cards draw thin lines, so a thick one is made from a flat strip.
    fn thick_line(&mut self, from: Vec3, to: Vec3, width: f32, color: [f32; 3], clearness: f32) {
        let side = (to - from).cross(self.toward_viewer).normalized() * (width * 0.5 * self.point_size);
        self.four_corners([from - side, to - side, to + side, from + side], color, clearness);
    }

    /// Draws a triangle of a solid shape, darker where it faces away. The
    /// triangles at the back are left out, so the front ones aren't covered.
    fn solid_triangle(&mut self, corners: [Vec3; 3], color: [f32; 3]) {
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalized();
        let facing = normal.dot(self.toward_viewer);
        if facing <= 0.0 {
            return;
        }
        let light = 0.62 + 0.38 * facing;
        self.triangle(corners, color.map(|channel| channel * light), SOLID);
    }

    fn arrow_tip(&mut self, base: Vec3, direction: Vec3, color: [f32; 3]) {
        const SIDES: usize = 16;
        let tip = base + direction * (TIP_LENGTH * self.point_size);
        let side = direction.any_perpendicular() * (TIP_RADIUS * self.point_size);
        for step in 0..SIDES {
            let from = base + side.rotated_around(direction, TAU * step as f32 / SIDES as f32);
            let to = base + side.rotated_around(direction, TAU * (step + 1) as f32 / SIDES as f32);
            self.solid_triangle([from, to, tip], color);
            self.solid_triangle([to, from, base], color);
        }
    }

    fn small_box(&mut self, center: Vec3, axes: &[Vec3; 3], color: [f32; 3]) {
        let half = BOX_HALF_SIZE * self.point_size;
        for axis in 0..3 {
            for direction in [half, -half] {
                let out = axes[axis] * direction;
                let first = axes[(axis + 1) % 3] * half;
                // Swapping the side on the back keeps every face pointing outward.
                let second = axes[(axis + 2) % 3] * direction;
                let middle = center + out;
                let corners = [
                    middle - first - second,
                    middle + first - second,
                    middle + first + second,
                    middle - first + second,
                ];
                self.solid_triangle([corners[0], corners[1], corners[2]], color);
                self.solid_triangle([corners[0], corners[2], corners[3]], color);
            }
        }
    }

    fn disc(&mut self, center: Vec3, radius: f32, color: [f32; 3]) {
        const SIDES: usize = 24;
        let start = self.toward_viewer.any_perpendicular() * (radius * self.point_size);
        for step in 0..SIDES {
            let from = start.rotated_around(self.toward_viewer, TAU * step as f32 / SIDES as f32);
            let to = start.rotated_around(self.toward_viewer, TAU * (step + 1) as f32 / SIDES as f32);
            self.triangle([center, center + from, center + to], color, SOLID);
        }
    }
}

/// Fills `points` with triangles for the gizmo. During a drag only the handle
/// in use is drawn, with a guide that shows what it does.
pub fn draw(
    points: &mut Vec<f32>,
    camera: &Camera,
    colors: &SceneColors,
    gizmo: &Gizmo,
    hovered: Option<Handle>,
    drag: Option<&GizmoDrag>,
) {
    let gizmo = drag.map_or(*gizmo, GizmoDrag::current);
    let mut painter = Painter {
        points,
        toward_viewer: gizmo.toward_viewer(camera),
        point_size: gizmo.point_size(camera),
        color_in_use: colors.gizmo_in_use,
    };
    if let Some(drag) = drag {
        draw_guide(&mut painter, camera, &gizmo, drag);
    }

    let is_shown = |handle: Handle| drag.is_none_or(|drag| drag.handle == handle);
    let color_of = |handle: Handle| {
        let is_in_use = drag.is_some() || hovered == Some(handle);
        match handle {
            _ if is_in_use => colors.gizmo_in_use,
            Handle::Axis(axis) | Handle::Square(axis) => AXIS_COLORS[axis],
            Handle::Middle | Handle::ViewRing => colors.gizmo_middle,
        }
    };

    if gizmo.kind == GizmoKind::Rotate {
        for handle in [Handle::ViewRing, Handle::Axis(0), Handle::Axis(1), Handle::Axis(2)] {
            if is_shown(handle) {
                draw_ring(&mut painter, camera, &gizmo, handle, color_of(handle));
            }
        }
        return;
    }

    if gizmo.kind == GizmoKind::Move {
        for axis in 0..3 {
            let handle = Handle::Square(axis);
            if is_shown(handle) && gizmo.is_square_usable(axis, camera) {
                let corners = gizmo.square_corners(axis, painter.point_size);
                painter.four_corners(corners, color_of(handle), SQUARE_CLEARNESS);
                for side in 0..4 {
                    painter.thick_line(corners[side], corners[(side + 1) % 4], GUIDE_WIDTH, color_of(handle), SOLID);
                }
            }
        }
    }

    // The arrows furthest away are drawn first, so nearer ones cover them.
    let mut far_to_near = [0, 1, 2];
    let toward_viewer = painter.toward_viewer;
    far_to_near.sort_by(|a, b| gizmo.axes[*a].dot(toward_viewer).total_cmp(&gizmo.axes[*b].dot(toward_viewer)));
    for axis in far_to_near {
        let handle = Handle::Axis(axis);
        if !is_shown(handle) || !gizmo.is_axis_usable(axis, camera) {
            continue;
        }
        let direction = gizmo.axes[axis];
        let color = color_of(handle);
        let start = gizmo.pivot + direction * (AXIS_START * painter.point_size);
        let tip_start = gizmo.pivot + direction * ((AXIS_LENGTH - TIP_LENGTH) * painter.point_size);
        let end = gizmo.pivot + direction * (AXIS_LENGTH * painter.point_size);
        if gizmo.kind == GizmoKind::Move {
            painter.thick_line(start, tip_start, LINE_WIDTH, color, SOLID);
            painter.arrow_tip(tip_start, direction, color);
        } else {
            painter.thick_line(start, end, LINE_WIDTH, color, SOLID);
            painter.small_box(end, &gizmo.axes, color);
        }
    }

    if is_shown(Handle::Middle) {
        if gizmo.kind == GizmoKind::Move {
            painter.disc(gizmo.pivot, MIDDLE_RADIUS, color_of(Handle::Middle));
        } else {
            painter.small_box(gizmo.pivot, &gizmo.axes, color_of(Handle::Middle));
        }
    }
}

fn draw_ring(painter: &mut Painter, camera: &Camera, gizmo: &Gizmo, handle: Handle, color: [f32; 3]) {
    let ring = gizmo.ring_points(camera, handle);
    for step in 0..ring.len() {
        let is_in_front = gizmo.is_front_of_ring(camera, handle, ring[step]);
        let clearness = if is_in_front { SOLID } else { FAINT };
        let width = if handle == Handle::ViewRing { LINE_WIDTH * 0.6 } else { LINE_WIDTH };
        painter.thick_line(ring[step], ring[(step + 1) % ring.len()], width, color, clearness);
    }
}

fn draw_guide(painter: &mut Painter, camera: &Camera, gizmo: &Gizmo, drag: &GizmoDrag) {
    if let Change::Turn { axis, radians } = drag.change {
        draw_turned_slice(painter, camera, gizmo, drag, axis, radians);
        return;
    }
    if let Handle::Axis(axis) = drag.handle {
        // Shorter than the distance to the viewer, or it would pass behind them.
        let to_viewer = (camera.eye() - gizmo.pivot).length();
        let reach = (GUIDE_LENGTH * painter.point_size).min(to_viewer * 0.8);
        let end = gizmo.axes[axis] * reach;
        painter.thick_line(gizmo.pivot - end, gizmo.pivot + end, GUIDE_WIDTH, AXIS_COLORS[axis], SQUARE_CLEARNESS);
    }
}

/// Fills the part of the ring that has been turned through.
fn draw_turned_slice(
    painter: &mut Painter,
    camera: &Camera,
    gizmo: &Gizmo,
    drag: &GizmoDrag,
    axis: Vec3,
    radians: f32,
) {
    const RADIANS_PER_STEP: f32 = 0.08;
    let color = painter.color_in_use;
    let radius = if drag.handle == Handle::ViewRing { VIEW_RING_RADIUS } else { RING_RADIUS };
    let start = drag.turning.start_direction * (radius * gizmo.point_size(camera));
    // More than one full turn would only cover the same place again.
    let shown_radians = radians.clamp(-TAU, TAU);
    let steps = (shown_radians.abs() / RADIANS_PER_STEP).ceil().max(1.0) as usize;
    for step in 0..steps {
        let from = start.rotated_around(axis, shown_radians * step as f32 / steps as f32);
        let to = start.rotated_around(axis, shown_radians * (step + 1) as f32 / steps as f32);
        painter.triangle([gizmo.pivot, gizmo.pivot + from, gizmo.pivot + to], color, FAINT);
    }
    let end = start.rotated_around(axis, shown_radians);
    painter.thick_line(gizmo.pivot, gizmo.pivot + start, GUIDE_WIDTH, color, SQUARE_CLEARNESS);
    painter.thick_line(gizmo.pivot, gizmo.pivot + end, GUIDE_WIDTH, color, SOLID);
}

// ----- Small geometry helpers -----

fn keep_nearest(nearest: &mut Option<(f32, Handle)>, distance: f32, handle: Handle) {
    let is_nearer = nearest.is_none_or(|(best, _)| distance < best);
    if distance < GRAB_DISTANCE && is_nearer {
        *nearest = Some((distance, handle));
    }
}

fn distance_between(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// How far a point on screen is from the line between two others.
fn distance_to_line(point: (f32, f32), from: (f32, f32), to: (f32, f32)) -> f32 {
    let line = (to.0 - from.0, to.1 - from.1);
    let length_squared = line.0 * line.0 + line.1 * line.1;
    if length_squared < 1e-6 {
        return distance_between(point, from);
    }
    let share = ((point.0 - from.0) * line.0 + (point.1 - from.1) * line.1) / length_squared;
    let share = share.clamp(0.0, 1.0);
    distance_between(point, (from.0 + line.0 * share, from.1 + line.1 * share))
}

/// The place on an endless line that is nearest to the pointer's ray.
fn place_on_line(ray: &Ray, start: Vec3, direction: Vec3) -> Option<Vec3> {
    let to_start = start - ray.origin;
    let alignment = direction.dot(ray.direction);
    let spread = 1.0 - alignment * alignment;
    if spread < 1e-4 {
        return None;
    }
    let along_line = (alignment * to_start.dot(ray.direction) - to_start.dot(direction)) / spread;
    let along_ray = to_start.dot(ray.direction) + along_line * alignment;
    let is_behind_viewer = along_ray <= 0.0;
    if is_behind_viewer {
        return None;
    }
    Some(start + direction * along_line)
}

/// The place where the pointer's ray meets a flat plane.
fn place_on_plane(ray: &Ray, center: Vec3, normal: Vec3) -> Option<Vec3> {
    let approach = ray.direction.dot(normal);
    if approach.abs() < 1e-4 {
        return None;
    }
    let distance = (center - ray.origin).dot(normal) / approach;
    if distance <= 0.0 {
        return None;
    }
    Some(ray.origin + ray.direction * distance)
}

fn round_to(value: f32, step: f32) -> f32 {
    (value / step).round() * step
}

/// Rounds a movement along each of the gizmo's axes.
fn snap_movement(movement: Vec3, axes: &[Vec3; 3], distance: f32) -> Vec3 {
    let mut snapped = vec3(0.0, 0.0, 0.0);
    for axis in axes {
        snapped = snapped + *axis * round_to(movement.dot(*axis), distance);
    }
    snapped
}
