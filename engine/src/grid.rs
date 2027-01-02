//! The grid on the floor under the model.
//!
//! Scene lengths are in meters, so each grid unit is a number of meters. The
//! grid either stops a set number of lines from the middle of the scene, or
//! carries on to the horizon around wherever the camera is looking.

use crate::scene_colors::SceneColors;
use crate::vector::{vec3, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GridUnit {
    Millimeter,
    Centimeter,
    Meter,
    Inch,
    Foot,
}

/// Each unit's short name, as commands and the state write it.
pub const GRID_UNIT_NAMES: [(&str, GridUnit); 5] = [
    ("mm", GridUnit::Millimeter),
    ("cm", GridUnit::Centimeter),
    ("m", GridUnit::Meter),
    ("in", GridUnit::Inch),
    ("ft", GridUnit::Foot),
];

impl GridUnit {
    pub fn meters(self) -> f32 {
        match self {
            GridUnit::Millimeter => 0.001,
            GridUnit::Centimeter => 0.01,
            GridUnit::Meter => 1.0,
            GridUnit::Inch => 0.0254,
            GridUnit::Foot => 0.3048,
        }
    }

    pub fn name(self) -> &'static str {
        GRID_UNIT_NAMES.iter().find(|(_, unit)| *unit == self).map_or("m", |(name, _)| name)
    }

    pub fn from_name(name: &str) -> Option<GridUnit> {
        GRID_UNIT_NAMES.iter().find(|(known, _)| *known == name).map(|(_, unit)| *unit)
    }
}

/// The smallest and largest gaps between lines, in meters.
const SMALLEST_STEP: f32 = 0.0001;
const LARGEST_STEP: f32 = 1000.0;
pub const MOST_LINES_EACH_SIDE: u32 = 100;

#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    pub unit: GridUnit,
    /// The gap between lines, in `unit`.
    pub spacing: f32,
    /// How many lines there are on each side of the middle, when the grid isn't infinite.
    pub lines_each_side: u32,
    pub is_infinite: bool,
}

impl Default for Grid {
    fn default() -> Grid {
        Grid { unit: GridUnit::Meter, spacing: 0.5, lines_each_side: 10, is_infinite: false }
    }
}

impl Grid {
    /// The gap between lines in the scene, in meters.
    pub fn step(&self) -> f32 {
        self.spacing * self.unit.meters()
    }

    /// `spacing` is in the grid's own unit.
    pub fn set_spacing(&mut self, spacing: f32) -> Result<(), String> {
        let meters = self.unit.meters();
        if !(SMALLEST_STEP..=LARGEST_STEP).contains(&(spacing * meters)) {
            let lowest = round_to_digits(SMALLEST_STEP / meters, 3);
            let highest = round_to_digits(LARGEST_STEP / meters, 3);
            return Err(format!("The grid spacing must be between {lowest} and {highest} {}.", self.unit.name()));
        }
        self.spacing = spacing;
        Ok(())
    }

    /// Keeps the same gap between lines, written in the new unit.
    pub fn set_unit(&mut self, unit: GridUnit) {
        let meters = unit.meters();
        let spacing = round_to_digits(self.step() / meters, 3);
        self.unit = unit;
        self.spacing = spacing.clamp(SMALLEST_STEP / meters, LARGEST_STEP / meters);
    }

    pub fn set_lines_each_side(&mut self, count: usize) -> Result<(), String> {
        if !(1..=MOST_LINES_EACH_SIDE as usize).contains(&count) {
            return Err(format!("The grid size must be between 1 and {MOST_LINES_EACH_SIDE} lines on each side."));
        }
        self.lines_each_side = count as u32;
        Ok(())
    }
}

/// Rounds to a number of significant digits, so 0.5 m becomes 19.7 in.
fn round_to_digits(value: f32, digits: i32) -> f32 {
    if value == 0.0 || !value.is_finite() {
        return value;
    }
    let magnitude = (value.abs() as f64).log10().floor() as i32;
    let factor = 10f64.powi(digits - 1 - magnitude);
    ((value as f64 * factor).round() / factor) as f32
}

/// What the floor needs to know about the main camera.
pub struct FloorView {
    pub target: Vec3,
    pub eye: Vec3,
    pub distance: f32,
    /// Nothing further from the eye than this is drawn.
    pub far: f32,
}

/// Each line is cut into pieces so it can fade along its length.
const MOST_PIECES_PER_LINE: usize = 40;
/// An infinite grid never has lines closer together than this share of the
/// camera's distance, because they would blur into a flat colour.
const MOST_CELLS_ACROSS_VIEW: f32 = 150.0;
/// An infinite grid is drawn as rings of ever wider cells: fine ones near the
/// middle of the view, ten times wider ones further out.
const CELLS_PER_RING: f32 = 40.0;
const MOST_RINGS: usize = 6;
const PIECES_PER_RING_LINE: usize = 16;
const PIECES_PER_AXIS: usize = 48;

/// The floor lines at `height`, as points for the line drawing program. Each
/// point carries how see-through it is, so the floor fades out at its edge.
pub fn floor_lines(grid: &Grid, height: f32, view: &FloorView, colors: &SceneColors) -> Vec<f32> {
    let mut points = Vec::new();
    if grid.is_infinite {
        add_infinite_lines(grid, height, view, colors, &mut points);
    } else {
        add_finite_lines(grid, height, colors, &mut points);
    }
    points
}

/// A square of lines around the middle of the scene, with a red X line and a green Y line.
fn add_finite_lines(grid: &Grid, height: f32, colors: &SceneColors, points: &mut Vec<f32>) {
    let step = grid.step();
    let count = grid.lines_each_side as i32;
    let reach = count as f32 * step;
    let pieces = (2 * count as usize).min(MOST_PIECES_PER_LINE);
    let clearness = |place: Vec3| smoothstep(0.3, 1.0, place.x.hypot(place.y) / reach);
    for line in -count..=count {
        let offset = line as f32 * step;
        let (along_y, along_x) = if line == 0 { (colors.grid_y_axis, colors.grid_x_axis) } else { (colors.grid, colors.grid) };
        let from = vec3(offset, -reach, height);
        add_fading_line(points, from, vec3(offset, reach, height), pieces, along_y, &clearness);
        let from = vec3(-reach, offset, height);
        add_fading_line(points, from, vec3(reach, offset, height), pieces, along_x, &clearness);
    }
}

/// Lines out to the horizon around the point the camera looks at.
fn add_infinite_lines(grid: &Grid, height: f32, view: &FloorView, colors: &SceneColors, points: &mut Vec<f32>) {
    let reach = view.far;
    let middle = vec3(view.target.x, view.target.y, height);
    let fade_with_distance = |place: Vec3| smoothstep(0.3, 1.0, (place - view.eye).length() / reach);

    let mut step = grid.step();
    let finest = view.distance / MOST_CELLS_ACROSS_VIEW;
    while step < finest {
        step *= 10.0;
    }
    for ring in 0..MOST_RINGS {
        let is_last = ring == MOST_RINGS - 1 || step * CELLS_PER_RING >= reach;
        let radius = if is_last { reach.min(step * CELLS_PER_RING) } else { step * CELLS_PER_RING };
        // Rings fade out at their edge, where the next, wider ring takes over.
        let clearness = |place: Vec3| {
            let edge = if is_last { 0.0 } else { smoothstep(0.55, 1.0, (place - middle).length() / radius) };
            1.0 - (1.0 - edge) * (1.0 - fade_with_distance(place))
        };
        for is_along_y in [true, false] {
            let center = if is_along_y { middle.x } else { middle.y };
            let first = ((center - radius) / step).ceil() as i64;
            let last = ((center + radius) / step).floor() as i64;
            for index in first..=last {
                // The axes are drawn on their own, in colour.
                if index == 0 {
                    continue;
                }
                let offset = index as f32 * step;
                // Lines stop at a circle, so the ring has no corners.
                let half = (radius * radius - (offset - center).powi(2)).max(0.0).sqrt();
                let (from, to) = if is_along_y {
                    (vec3(offset, middle.y - half, height), vec3(offset, middle.y + half, height))
                } else {
                    (vec3(middle.x - half, offset, height), vec3(middle.x + half, offset, height))
                };
                add_fading_line(points, from, to, PIECES_PER_RING_LINE, colors.grid, &clearness);
            }
        }
        if is_last {
            break;
        }
        step *= 10.0;
    }

    // The X and Y axes, as far as anything is drawn.
    if middle.x.abs() < reach {
        let half = (reach * reach - middle.x * middle.x).sqrt();
        let from = vec3(0.0, middle.y - half, height);
        add_fading_line(points, from, vec3(0.0, middle.y + half, height), PIECES_PER_AXIS, colors.grid_y_axis, &fade_with_distance);
    }
    if middle.y.abs() < reach {
        let half = (reach * reach - middle.y * middle.y).sqrt();
        let from = vec3(middle.x - half, 0.0, height);
        add_fading_line(points, from, vec3(middle.x + half, 0.0, height), PIECES_PER_AXIS, colors.grid_x_axis, &fade_with_distance);
    }
}

/// Adds a line cut into `pieces`. `clearness` says how see-through each place
/// on it is, from 0 for solid to 1 for invisible.
fn add_fading_line(
    points: &mut Vec<f32>,
    from: Vec3,
    to: Vec3,
    pieces: usize,
    color: [f32; 3],
    clearness: &dyn Fn(Vec3) -> f32,
) {
    let pieces = pieces.max(1);
    let mut start = from;
    let mut start_clearness = clearness(start);
    for piece in 1..=pieces {
        let end = from.toward(to, piece as f32 / pieces as f32);
        let end_clearness = clearness(end);
        // Pieces that can't be seen are left out.
        if start_clearness < 1.0 || end_clearness < 1.0 {
            add_point(points, start, color, start_clearness);
            add_point(points, end, color, end_clearness);
        }
        start = end;
        start_clearness = end_clearness;
    }
}

fn add_point(points: &mut Vec<f32>, place: Vec3, color: [f32; 3], clearness: f32) {
    points.extend_from_slice(&place.to_array());
    points.extend_from_slice(&[0.0, 0.0, 1.0, 0.0, 0.0]);
    points.extend_from_slice(&color);
    points.push(clearness);
}

fn smoothstep(low: f32, high: f32, value: f32) -> f32 {
    let share = ((value - low) / (high - low)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}
