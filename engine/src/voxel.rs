//! Rebuilding a mesh with even, four-sided faces, and joining or cutting parts.
//!
//! Both work the same way. The shape is first turned into a grid of numbers:
//! the distance to the surface, negative inside and positive outside. A new
//! surface is then built where the numbers change sign.

use crate::mesh::{nearest_point_on_triangle, Mesh, Neighbours};
use crate::vector::{vec3, Vec3};

/// Larger grids would use too much memory in a browser tab.
const MOST_GRID_POINTS: usize = 14_000_000;
const NO_TRIANGLE: u32 = u32::MAX;
const NO_POINT: u32 = u32::MAX;
/// Exact distances are only worked out this many cells from the surface.
const EXACT_REACH_CELLS: f32 = 2.0;

type Triangle = [Vec3; 3];

#[derive(Clone, Copy, PartialEq)]
pub enum Combine {
    Join,
    Cut,
    Overlap,
}

/// The shape of the grid, shared by every part being combined.
#[derive(Clone)]
struct Grid {
    low: Vec3,
    cell_size: f32,
    counts: [usize; 3],
}

/// The distance numbers, and which triangle each one was measured to.
struct Field {
    distances: Vec<f32>,
    nearest_triangles: Vec<u32>,
}

impl Grid {
    fn around(low: Vec3, high: Vec3, wanted_cell_size: f32) -> Grid {
        const ROOM_AROUND_CELLS: f32 = 3.0;
        let mut cell_size = wanted_cell_size;
        loop {
            let room = vec3(1.0, 1.0, 1.0) * (cell_size * ROOM_AROUND_CELLS);
            let size = high - low + room * 2.0;
            let count = |length: f32| (length / cell_size).ceil() as usize + 1;
            let counts = [count(size.x), count(size.y), count(size.z)];
            if counts[0] * counts[1] * counts[2] <= MOST_GRID_POINTS {
                return Grid { low: low - room, cell_size, counts };
            }
            cell_size *= 1.1;
        }
    }

    fn point_count(&self) -> usize {
        self.counts[0] * self.counts[1] * self.counts[2]
    }

    fn index(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.counts[1] + y) * self.counts[0] + x
    }

    fn position(&self, x: usize, y: usize, z: usize) -> Vec3 {
        self.low + vec3(x as f32, y as f32, z as f32) * self.cell_size
    }

    /// The range of grid lines between two values along one axis.
    fn lines_between(&self, axis: usize, low: f32, high: f32) -> std::ops::Range<usize> {
        let start = self.low.to_array()[axis];
        let first = ((low - start) / self.cell_size).ceil().max(0.0) as usize;
        let last = ((high - start) / self.cell_size).floor() + 1.0;
        first..(last.max(0.0) as usize).min(self.counts[axis])
    }
}

/// Rebuilds a mesh with about `target_faces` even faces.
pub fn rebuild(mesh: &Mesh, target_faces: usize, smoothing_passes: usize) -> Result<Mesh, String> {
    // A surface tilted at random crosses about 1.5 grid edges per cell-sized
    // patch, and each crossing becomes one face.
    const FACES_PER_CELL_AREA: f32 = 1.5;
    let cell_size = (mesh.surface_area() * FACES_PER_CELL_AREA / target_faces.max(50) as f32).sqrt();
    let triangles = triangles_of(mesh);
    let (low, high) = mesh.bounds();
    let grid = Grid::around(low, high, cell_size);
    let field = measure(&grid, &triangles, 0);
    build_surface(&grid, &field, &triangles, smoothing_passes)
}

/// Joins two meshes, cuts one with the other, or keeps only their overlap.
/// Both meshes must already be in the same space.
pub fn combine(first: &Mesh, second: &Mesh, how: Combine, detail: usize) -> Result<Mesh, String> {
    const SMOOTHING_PASSES: usize = 2;
    let (first_low, first_high) = first.bounds();
    let (second_low, second_high) = second.bounds();
    let (low, high) = match how {
        Combine::Join => (first_low.min(second_low), first_high.max(second_high)),
        Combine::Cut | Combine::Overlap => (first_low, first_high),
    };
    let size = high - low;
    let longest_side = size.x.max(size.y).max(size.z);
    let grid = Grid::around(low, high, longest_side / detail as f32);

    let mut triangles = triangles_of(first);
    let first_field = measure(&grid, &triangles, 0);
    let second_triangles = triangles_of(second);
    let second_field = measure(&grid, &second_triangles, triangles.len() as u32);
    triangles.extend(second_triangles);

    let mut result = first_field;
    for index in 0..grid.point_count() {
        let a = result.distances[index];
        let b = second_field.distances[index];
        let (use_second, distance) = match how {
            Combine::Join => (b < a, a.min(b)),
            Combine::Cut => (-b > a, a.max(-b)),
            Combine::Overlap => (b > a, a.max(b)),
        };
        result.distances[index] = distance;
        if use_second {
            result.nearest_triangles[index] = second_field.nearest_triangles[index];
        }
    }
    build_surface(&grid, &result, &triangles, SMOOTHING_PASSES)
}

fn triangles_of(mesh: &Mesh) -> Vec<Triangle> {
    let mut triangles = Vec::new();
    for face in 0..mesh.face_count() {
        let points = mesh.face(face);
        for index in 1..points.len() - 1 {
            triangles.push([
                mesh.positions[points[0] as usize],
                mesh.positions[points[index] as usize],
                mesh.positions[points[index + 1] as usize],
            ]);
        }
    }
    triangles
}

/// Works out the distance from every grid point to the surface.
fn measure(grid: &Grid, triangles: &[Triangle], first_triangle_number: u32) -> Field {
    let reach = grid.cell_size * EXACT_REACH_CELLS;
    let mut field = Field {
        distances: vec![reach; grid.point_count()],
        nearest_triangles: vec![NO_TRIANGLE; grid.point_count()],
    };
    for (number, [a, b, c]) in triangles.iter().enumerate() {
        let low = a.min(*b).min(*c).to_array();
        let high = a.max(*b).max(*c).to_array();
        for z in grid.lines_between(2, low[2] - reach, high[2] + reach) {
            for y in grid.lines_between(1, low[1] - reach, high[1] + reach) {
                for x in grid.lines_between(0, low[0] - reach, high[0] + reach) {
                    let position = grid.position(x, y, z);
                    let distance = (nearest_point_on_triangle(position, *a, *b, *c) - position).length();
                    let index = grid.index(x, y, z);
                    if distance < field.distances[index] {
                        field.distances[index] = distance;
                        field.nearest_triangles[index] = first_triangle_number + number as u32;
                    }
                }
            }
        }
    }

    let inside_votes = count_inside_votes(grid, triangles);
    for (distance, votes) in field.distances.iter_mut().zip(inside_votes) {
        if votes > 0 {
            *distance = -*distance;
        }
    }
    field
}

/// Decides which grid points are inside the shape.
///
/// It follows straight lines through the grid and counts how often each one
/// goes in and out of the surface. Lines run in all three directions and the
/// majority wins, so a small hole in the mesh doesn't spoil the result.
fn count_inside_votes(grid: &Grid, triangles: &[Triangle]) -> Vec<i8> {
    let mut votes = vec![0i8; grid.point_count()];
    let low = grid.low.to_array();
    // Lines are shifted by a tiny uneven amount, so they don't run exactly
    // through the edge between two triangles and count both.
    let shift_across = grid.cell_size * 0.000_37;
    let shift_up = grid.cell_size * 0.000_71;

    for axis in 0..3 {
        let across_axis = (axis + 1) % 3;
        let up_axis = (axis + 2) % 3;
        let mut crossings: Vec<Vec<(f32, i32)>> = vec![Vec::new(); grid.counts[across_axis] * grid.counts[up_axis]];

        for triangle in triangles {
            let corners = [triangle[0].to_array(), triangle[1].to_array(), triangle[2].to_array()];
            let flat = corners.map(|corner| [corner[across_axis], corner[up_axis]]);
            let area = turn_area(flat[0], flat[1], flat[2]);
            if area == 0.0 {
                continue;
            }
            let lowest = |side: usize| flat[0][side].min(flat[1][side]).min(flat[2][side]);
            let highest = |side: usize| flat[0][side].max(flat[1][side]).max(flat[2][side]);
            for up in grid.lines_between(up_axis, lowest(1) - grid.cell_size, highest(1)) {
                for across in grid.lines_between(across_axis, lowest(0) - grid.cell_size, highest(0)) {
                    let place = [
                        low[across_axis] + across as f32 * grid.cell_size + shift_across,
                        low[up_axis] + up as f32 * grid.cell_size + shift_up,
                    ];
                    let share_a = turn_area(flat[1], flat[2], place) / area;
                    let share_b = turn_area(flat[2], flat[0], place) / area;
                    let share_c = 1.0 - share_a - share_b;
                    if share_a < 0.0 || share_b < 0.0 || share_c < 0.0 {
                        continue;
                    }
                    let depth = share_a * corners[0][axis] + share_b * corners[1][axis] + share_c * corners[2][axis];
                    // The face looks along the line when the line is leaving.
                    let change = if area > 0.0 { -1 } else { 1 };
                    crossings[up * grid.counts[across_axis] + across].push((depth, change));
                }
            }
        }

        for up in 0..grid.counts[up_axis] {
            for across in 0..grid.counts[across_axis] {
                let line = &mut crossings[up * grid.counts[across_axis] + across];
                let total: i32 = line.iter().map(|crossing| crossing.1).sum();
                // A line that goes in but never comes out passed through a hole.
                if total != 0 {
                    continue;
                }
                line.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut next = 0;
                let mut layers = 0;
                for along in 0..grid.counts[axis] {
                    let depth = low[axis] + along as f32 * grid.cell_size;
                    while next < line.len() && line[next].0 <= depth {
                        layers += line[next].1;
                        next += 1;
                    }
                    let mut place = [0; 3];
                    place[axis] = along;
                    place[across_axis] = across;
                    place[up_axis] = up;
                    let vote = if layers > 0 { 1 } else { -1 };
                    votes[grid.index(place[0], place[1], place[2])] += vote;
                }
            }
        }
    }
    votes
}

/// Twice the area of a flat triangle. Positive when its corners run anticlockwise.
fn turn_area(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Builds one point in every grid cell the surface passes through, then joins
/// the points of neighbouring cells. This is known as "surface nets".
fn build_surface(grid: &Grid, field: &Field, triangles: &[Triangle], smoothing_passes: usize) -> Result<Mesh, String> {
    let mut mesh = Mesh::default();
    let mut cell_points = vec![NO_POINT; grid.point_count()];
    let is_inside = |index: usize| field.distances[index] < 0.0;

    for z in 0..grid.counts[2] - 1 {
        for y in 0..grid.counts[1] - 1 {
            for x in 0..grid.counts[0] - 1 {
                if let Some(position) = surface_point_in_cell(grid, field, x, y, z) {
                    cell_points[grid.index(x, y, z)] = mesh.add_point(position);
                }
            }
        }
    }

    for z in 1..grid.counts[2] - 1 {
        for y in 1..grid.counts[1] - 1 {
            for x in 1..grid.counts[0] - 1 {
                let here = is_inside(grid.index(x, y, z));
                let cell = |back_x: usize, back_y: usize, back_z: usize| {
                    cell_points[grid.index(x - back_x, y - back_y, z - back_z)]
                };
                // Each edge that crosses the surface is surrounded by 4 cells.
                let edges = [
                    (grid.index(x + 1, y, z), [cell(0, 1, 1), cell(0, 0, 1), cell(0, 0, 0), cell(0, 1, 0)]),
                    (grid.index(x, y + 1, z), [cell(1, 0, 1), cell(1, 0, 0), cell(0, 0, 0), cell(0, 0, 1)]),
                    (grid.index(x, y, z + 1), [cell(1, 1, 0), cell(0, 1, 0), cell(0, 0, 0), cell(1, 0, 0)]),
                ];
                for (other_end, mut face) in edges {
                    if here == is_inside(other_end) {
                        continue;
                    }
                    if !here {
                        face.reverse();
                    }
                    mesh.add_face(&face);
                }
            }
        }
    }

    if mesh.face_count() == 0 {
        return Err("Nothing was left. Check that the part is closed and that the parts overlap.".to_string());
    }
    let mut mesh = mesh.finish();
    settle_onto_surface(grid, field, triangles, &mut mesh, smoothing_passes);
    Ok(mesh)
}

/// The middle of the places where the surface crosses the edges of a cell.
fn surface_point_in_cell(grid: &Grid, field: &Field, x: usize, y: usize, z: usize) -> Option<Vec3> {
    // The 12 edges of a cube, as pairs of corners. Corner 5 is x + 1, z + 1.
    const EDGES: [(usize, usize); 12] = [
        (0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7),
    ];
    let corners = cell_corners(x, y, z);
    let distances = corners.map(|[cx, cy, cz]| field.distances[grid.index(cx, cy, cz)]);
    let mut sum = Vec3::ZERO;
    let mut crossing_count = 0.0;
    for (from, to) in EDGES {
        if (distances[from] < 0.0) == (distances[to] < 0.0) {
            continue;
        }
        let share = distances[from] / (distances[from] - distances[to]);
        let start = grid.position(corners[from][0], corners[from][1], corners[from][2]);
        let end = grid.position(corners[to][0], corners[to][1], corners[to][2]);
        sum = sum + start.toward(end, share);
        crossing_count += 1.0;
    }
    if crossing_count == 0.0 {
        return None;
    }
    Some(sum * (1.0 / crossing_count))
}

fn cell_corners(x: usize, y: usize, z: usize) -> [[usize; 3]; 8] {
    [
        [x, y, z],
        [x + 1, y, z],
        [x, y + 1, z],
        [x + 1, y + 1, z],
        [x, y, z + 1],
        [x + 1, y, z + 1],
        [x, y + 1, z + 1],
        [x + 1, y + 1, z + 1],
    ]
}

/// Evens out the new faces, then puts each point back on the original surface.
fn settle_onto_surface(grid: &Grid, field: &Field, triangles: &[Triangle], mesh: &mut Mesh, passes: usize) {
    let neighbours = Neighbours::of_mesh(mesh);
    for _ in 0..passes {
        let before = mesh.positions.clone();
        for point in 0..before.len() {
            let evened = before[point].toward(neighbours.average_position(point, &before), 0.5);
            mesh.positions[point] = nearest_surface_point(grid, field, triangles, evened);
        }
    }
    mesh.update_normals();
}

fn nearest_surface_point(grid: &Grid, field: &Field, triangles: &[Triangle], position: Vec3) -> Vec3 {
    let place = (position - grid.low) * (1.0 / grid.cell_size);
    let cell = |value: f32, count: usize| (value.max(0.0) as usize).min(count - 2);
    let x = cell(place.x, grid.counts[0]);
    let y = cell(place.y, grid.counts[1]);
    let z = cell(place.z, grid.counts[2]);

    let mut best = position;
    let mut best_distance = f32::MAX;
    for [cx, cy, cz] in cell_corners(x, y, z) {
        let number = field.nearest_triangles[grid.index(cx, cy, cz)];
        if number == NO_TRIANGLE {
            continue;
        }
        let [a, b, c] = triangles[number as usize];
        let candidate = nearest_point_on_triangle(position, a, b, c);
        let distance = (candidate - position).length();
        if distance < best_distance {
            best_distance = distance;
            best = candidate;
        }
    }
    best
}
