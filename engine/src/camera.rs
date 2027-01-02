//! The main camera, and the small fixed views beside it.
//! Up is the Z axis. The model's front faces toward negative Y.

use crate::vector::{vec3, Matrix, Vec3};

/// The main view's height, as an angle.
const VIEW_ANGLE_DEGREES: f32 = 27.0;
/// Stops the camera from flipping over the top.
const STEEPEST_TILT_DEGREES: f32 = 90.0;
const ORBIT_DEGREES_PER_POINT: f32 = 0.35;
/// How close to its target the camera can be, and how far from it.
const NEAREST_DISTANCE: f32 = 0.05;
const FURTHEST_DISTANCE: f32 = 500.0;

/// Which picture is being drawn.
pub const VIEW_MAIN: u32 = 0;
pub const VIEW_FRONT: u32 = 1;
pub const VIEW_RIGHT: u32 = 2;
pub const VIEW_TOP: u32 = 3;

#[derive(Clone, Debug)]
pub struct Camera {
    pub target: Vec3,
    pub distance: f32,
    /// The direction around the model. 0 looks from the front.
    pub turn_degrees: f32,
    /// How far above the model the camera is.
    pub tilt_degrees: f32,
    /// The size of the main view in screen points.
    pub view_width: f32,
    pub view_height: f32,
    /// How quickly dragging turns the view. 1 is the normal speed.
    pub orbit_speed: f32,
    /// False makes the camera jump to a new view instead of turning to it.
    pub turns_smoothly: bool,
    /// The turn and tilt the camera is smoothly moving to, if any.
    goal: Option<(f32, f32)>,
}

pub struct Ray {
    pub origin: Vec3,
    pub direction: Vec3,
}

/// The directions a camera uses to place things on screen.
struct Directions {
    right: Vec3,
    up: Vec3,
    /// From the model toward the camera.
    backward: Vec3,
}

impl Default for Camera {
    fn default() -> Camera {
        Camera {
            target: vec3(0.0, 0.0, 0.0),
            distance: 5.0,
            turn_degrees: 37.0,
            tilt_degrees: 10.0,
            view_width: 800.0,
            view_height: 600.0,
            orbit_speed: 1.0,
            turns_smoothly: true,
            goal: None,
        }
    }
}

impl Camera {
    fn directions(&self) -> Directions {
        let turn = self.turn_degrees.to_radians();
        let tilt = self.tilt_degrees.to_radians();
        let backward = vec3(turn.sin() * tilt.cos(), -turn.cos() * tilt.cos(), tilt.sin());
        let right = vec3(turn.cos(), turn.sin(), 0.0);
        Directions { right, up: backward.cross(right), backward }
    }

    fn aspect(&self) -> f32 {
        self.view_width / self.view_height
    }

    pub fn eye(&self) -> Vec3 {
        self.target + self.directions().backward * self.distance
    }

    /// Starts a smooth turn to a new direction. `step` does the turning.
    pub fn turn_toward(&mut self, turn_degrees: f32, tilt_degrees: f32) {
        // Start less than half a turn away, so the camera takes the short way.
        let difference = self.turn_degrees - turn_degrees;
        self.turn_degrees -= (difference / 360.0).round() * 360.0;
        self.goal = Some((turn_degrees, tilt_degrees));
        if !self.turns_smoothly {
            self.finish_turning();
        }
    }

    /// Continues a smooth turn. Returns true while there is more to do.
    pub fn step(&mut self, seconds: f32) -> bool {
        const SPEED: f32 = 16.0;
        const CLOSE_ENOUGH_DEGREES: f32 = 0.1;
        let Some((turn, tilt)) = self.goal else {
            return false;
        };
        // Fast at first, then slower as it arrives.
        let share_left = (-SPEED * seconds.max(0.0)).exp();
        self.turn_degrees = turn + (self.turn_degrees - turn) * share_left;
        self.tilt_degrees = tilt + (self.tilt_degrees - tilt) * share_left;
        let turn_left = (self.turn_degrees - turn).abs();
        let tilt_left = (self.tilt_degrees - tilt).abs();
        if turn_left.max(tilt_left) < CLOSE_ENOUGH_DEGREES {
            self.finish_turning();
        }
        self.goal.is_some()
    }

    /// Jumps to the end of a smooth turn.
    pub fn finish_turning(&mut self) {
        if let Some((turn, tilt)) = self.goal.take() {
            self.turn_degrees = turn;
            self.tilt_degrees = tilt;
        }
    }

    /// Turns to look from the other side.
    pub fn turn_to_opposite(&mut self) {
        self.finish_turning();
        let is_looking_straight_down_or_up = self.tilt_degrees.abs() > STEEPEST_TILT_DEGREES - 0.1;
        let turn = if is_looking_straight_down_or_up { self.turn_degrees } else { self.turn_degrees + 180.0 };
        self.turn_toward(turn, -self.tilt_degrees);
    }

    /// Where the scene's X, Y and Z axes point on screen. For each one: how far
    /// right, how far up, and how far toward the viewer.
    pub fn axes_on_screen(&self) -> [Vec3; 3] {
        let directions = self.directions();
        [vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0), vec3(0.0, 0.0, 1.0)]
            .map(|axis| vec3(axis.dot(directions.right), axis.dot(directions.up), axis.dot(directions.backward)))
    }

    pub fn orbit(&mut self, move_x: f32, move_y: f32) {
        self.goal = None;
        let degrees_per_point = ORBIT_DEGREES_PER_POINT * self.orbit_speed;
        self.turn_degrees -= move_x * degrees_per_point;
        let tilt = self.tilt_degrees + move_y * degrees_per_point;
        self.tilt_degrees = tilt.clamp(-STEEPEST_TILT_DEGREES, STEEPEST_TILT_DEGREES);
    }

    pub fn pan(&mut self, move_x: f32, move_y: f32) {
        self.target = self.target - self.screen_move_to_scene(move_x, move_y, self.target);
    }

    pub fn zoom(&mut self, factor: f32) {
        self.distance = (self.distance * factor).clamp(NEAREST_DISTANCE, FURTHEST_DISTANCE);
    }

    /// Zooms while `place` stays at the same point on screen.
    pub fn zoom_toward(&mut self, place: Vec3, factor: f32) {
        let old_distance = self.distance;
        self.zoom(factor);
        // The distance has limits, so the real change can be smaller than asked.
        let real_factor = self.distance / old_distance;
        // The target moves by the same share as the camera. That keeps the
        // direction of the view, and later turns go around what was zoomed to.
        self.target = place + (self.target - place) * real_factor;
    }

    /// The place under a point on screen that is as far away as the target.
    pub fn place_at_target_depth(&self, x: f32, y: f32) -> Vec3 {
        let across = x - self.view_width * 0.5;
        let down = y - self.view_height * 0.5;
        self.target + self.screen_move_to_scene(across, down, self.target)
    }

    /// How much of the scene one screen point covers at a given place.
    pub fn scene_size_of_point(&self, place: Vec3) -> f32 {
        let depth = (self.eye() - place).dot(self.directions().backward).max(0.001);
        2.0 * depth * half_height_at_one(self.aspect()) / self.view_height
    }

    /// Turns a movement on screen into the matching movement at a given place.
    pub fn screen_move_to_scene(&self, move_x: f32, move_y: f32, place: Vec3) -> Vec3 {
        let directions = self.directions();
        let size = self.scene_size_of_point(place);
        directions.right * (move_x * size) - directions.up * (move_y * size)
    }

    /// The line from the camera through a point on screen.
    pub fn ray_through(&self, x: f32, y: f32) -> Ray {
        let directions = self.directions();
        let aspect = self.aspect();
        let tangent = half_height_at_one(aspect);
        let across = (x / self.view_width * 2.0 - 1.0) * tangent * aspect;
        let upward = (1.0 - y / self.view_height * 2.0) * tangent;
        let direction = directions.right * across + directions.up * upward - directions.backward;
        Ray { origin: self.eye(), direction: direction.normalized() }
    }

    /// Where a place in the scene appears on screen. Nothing if it is behind
    /// the camera.
    pub fn project(&self, place: Vec3) -> Option<(f32, f32)> {
        const NEAREST_DEPTH: f32 = 0.001;
        let directions = self.directions();
        let from_eye = place - self.eye();
        let depth = -from_eye.dot(directions.backward);
        if depth < NEAREST_DEPTH {
            return None;
        }
        let aspect = self.aspect();
        let half_height = depth * half_height_at_one(aspect);
        let across = from_eye.dot(directions.right) / (half_height * aspect);
        let upward = from_eye.dot(directions.up) / half_height;
        Some(((across + 1.0) * 0.5 * self.view_width, (1.0 - upward) * 0.5 * self.view_height))
    }

    /// Moves the camera so a box fills the view.
    pub fn look_at_box(&mut self, low: Vec3, high: Vec3) {
        const ROOM_AROUND: f32 = 1.02;
        const WIDE_ASPECT: f32 = 1.5;
        self.target = (low + high) * 0.5;
        let radius = (high - low).length() * 0.5;
        self.distance = (radius * ROOM_AROUND / half_height_at_one(WIDE_ASPECT)).max(0.1);
    }

    /// How far from the eye the main view still draws things.
    pub fn far_distance(&self) -> f32 {
        self.distance * 4.0 + 60.0
    }

    /// The matrix that places the scene on screen.
    /// `depth_starts_at_zero` is true for Metal and false for WebGL, because
    /// the two measure depth in different ranges.
    pub fn view_matrix(&self, view: u32, aspect: f32, depth_starts_at_zero: bool, low: Vec3, high: Vec3) -> Matrix {
        if view == VIEW_MAIN {
            let near = (self.distance * 0.02).max(0.005);
            let projection = perspective(aspect, near, self.far_distance(), depth_starts_at_zero);
            return projection.multiply(&look_from(self.eye(), &self.directions()));
        }

        let directions = fixed_view_directions(view);
        let size = high - low;
        let center = (low + high) * 0.5;
        let width = size.dot(absolute(directions.right));
        let height = size.dot(absolute(directions.up));
        let depth = size.length().max(0.1) * 2.0;
        const ROOM_AROUND: f32 = 1.12;
        let half_height = (height.max(width / aspect) * 0.5 * ROOM_AROUND).max(0.05);
        let eye = center + directions.backward * depth;
        let projection = flat_projection(half_height * aspect, half_height, depth * 2.0, depth_starts_at_zero);
        projection.multiply(&look_from(eye, &directions))
    }

    pub fn view_eye(&self, view: u32) -> Vec3 {
        if view == VIEW_MAIN {
            return self.eye();
        }
        const FAR_AWAY: f32 = 1000.0;
        fixed_view_directions(view).backward * FAR_AWAY
    }
}

/// Half the view's height at a distance of 1. Narrow views see more from top to
/// bottom, so the model still fits from side to side.
fn half_height_at_one(aspect: f32) -> f32 {
    const NARROWEST_NORMAL_ASPECT: f32 = 1.25;
    let widening = (NARROWEST_NORMAL_ASPECT / aspect).max(1.0);
    (VIEW_ANGLE_DEGREES.to_radians() * 0.5).tan() * widening
}

fn absolute(vector: Vec3) -> Vec3 {
    vec3(vector.x.abs(), vector.y.abs(), vector.z.abs())
}

fn fixed_view_directions(view: u32) -> Directions {
    let x = vec3(1.0, 0.0, 0.0);
    let y = vec3(0.0, 1.0, 0.0);
    let z = vec3(0.0, 0.0, 1.0);
    match view {
        VIEW_RIGHT => Directions { right: y, up: z, backward: x },
        VIEW_TOP => Directions { right: x, up: y, backward: z },
        _ => Directions { right: x, up: z, backward: -y },
    }
}

fn look_from(eye: Vec3, directions: &Directions) -> Matrix {
    let right = directions.right;
    let up = directions.up;
    let backward = directions.backward;
    Matrix::from_columns(
        vec3(right.x, up.x, backward.x),
        vec3(right.y, up.y, backward.y),
        vec3(right.z, up.z, backward.z),
        vec3(-right.dot(eye), -up.dot(eye), -backward.dot(eye)),
    )
}

fn perspective(aspect: f32, near: f32, far: f32, depth_starts_at_zero: bool) -> Matrix {
    let tangent = half_height_at_one(aspect);
    let mut values = [0.0; 16];
    values[0] = 1.0 / (tangent * aspect);
    values[5] = 1.0 / tangent;
    values[11] = -1.0;
    if depth_starts_at_zero {
        values[10] = far / (near - far);
        values[14] = near * far / (near - far);
    } else {
        values[10] = (far + near) / (near - far);
        values[14] = 2.0 * near * far / (near - far);
    }
    Matrix { values }
}

/// A projection without perspective, used by the side views.
fn flat_projection(half_width: f32, half_height: f32, depth: f32, depth_starts_at_zero: bool) -> Matrix {
    let mut values = [0.0; 16];
    values[0] = 1.0 / half_width;
    values[5] = 1.0 / half_height;
    values[15] = 1.0;
    if depth_starts_at_zero {
        values[10] = -1.0 / depth;
    } else {
        values[10] = -2.0 / depth;
        values[14] = -1.0;
    }
    Matrix { values }
}
