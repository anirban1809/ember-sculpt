//! A mesh: points in space, and faces that join them up.

use crate::vector::{vec3, Vec3};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

/// Every new face structure gets its own number. Other code uses it to tell
/// whether something it worked out earlier still fits this mesh.
static NEXT_STRUCTURE_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug)]
pub struct Mesh {
    pub positions: Vec<Vec3>,
    /// The outward direction at each point, averaged from the faces around it.
    pub normals: Vec<Vec3>,
    /// How protected each point is from sculpting. 0 is free, 1 is locked.
    pub mask: Vec<f32>,
    /// The point numbers of every face, one face after another.
    pub corners: Vec<u32>,
    /// Where each face starts in `corners`, plus one last entry for the end.
    face_starts: Vec<u32>,
    pub uv_map: Option<UvMap>,
    pub structure_id: u64,
}

/// The flat layout of a mesh, used for painting textures.
#[derive(Clone, Debug)]
pub struct UvMap {
    /// One flat position for every entry in `Mesh::corners`.
    pub corner_positions: Vec<[f32; 2]>,
    /// Which island each face belongs to.
    pub face_islands: Vec<u32>,
    pub island_count: usize,
}

/// Where a ray met a mesh.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub distance: f32,
    pub face: usize,
    pub point: Vec3,
    pub normal: Vec3,
}

impl Default for Mesh {
    fn default() -> Mesh {
        Mesh {
            positions: Vec::new(),
            normals: Vec::new(),
            mask: Vec::new(),
            corners: Vec::new(),
            face_starts: vec![0],
            uv_map: None,
            structure_id: 0,
        }
    }
}

impl Mesh {
    /// A mesh with points but no faces yet.
    pub fn from_points(positions: Vec<Vec3>) -> Mesh {
        Mesh { positions, ..Mesh::default() }
    }

    pub fn add_point(&mut self, position: Vec3) -> u32 {
        self.positions.push(position);
        (self.positions.len() - 1) as u32
    }

    pub fn add_face(&mut self, points: &[u32]) {
        self.corners.extend_from_slice(points);
        self.face_starts.push(self.corners.len() as u32);
    }

    /// Call this once after adding points and faces.
    pub fn finish(mut self) -> Mesh {
        self.mask.resize(self.positions.len(), 0.0);
        self.structure_id = NEXT_STRUCTURE_ID.fetch_add(1, Ordering::Relaxed);
        self.update_normals();
        self
    }

    pub fn face_count(&self) -> usize {
        self.face_starts.len() - 1
    }

    pub fn face(&self, face: usize) -> &[u32] {
        &self.corners[self.corner_range(face)]
    }

    /// The part of `corners` that belongs to one face.
    pub fn corner_range(&self, face: usize) -> std::ops::Range<usize> {
        self.face_starts[face] as usize..self.face_starts[face + 1] as usize
    }

    /// The face's outward direction, with a length of twice its area.
    pub fn face_direction(&self, face: usize) -> Vec3 {
        let points = self.face(face);
        let first = self.positions[points[0] as usize];
        let mut sum = Vec3::ZERO;
        for index in 1..points.len() - 1 {
            let second = self.positions[points[index] as usize];
            let third = self.positions[points[index + 1] as usize];
            sum = sum + (second - first).cross(third - first);
        }
        sum
    }

    pub fn face_normal(&self, face: usize) -> Vec3 {
        self.face_direction(face).normalized()
    }

    pub fn face_area(&self, face: usize) -> f32 {
        self.face_direction(face).length() * 0.5
    }

    pub fn face_center(&self, face: usize) -> Vec3 {
        let points = self.face(face);
        let mut sum = Vec3::ZERO;
        for point in points {
            sum = sum + self.positions[*point as usize];
        }
        sum * (1.0 / points.len() as f32)
    }

    pub fn surface_area(&self) -> f32 {
        let mut total = 0.0;
        for face in 0..self.face_count() {
            total += self.face_area(face);
        }
        total
    }

    pub fn update_normals(&mut self) {
        let mut sums = vec![Vec3::ZERO; self.positions.len()];
        for face in 0..self.face_count() {
            let direction = self.face_direction(face);
            for point in self.face(face) {
                let index = *point as usize;
                sums[index] = sums[index] + direction;
            }
        }
        for sum in sums.iter_mut() {
            *sum = sum.normalized();
        }
        self.normals = sums;
    }

    /// The smallest box that holds the mesh, as its lowest and highest corner.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut low = vec3(f32::MAX, f32::MAX, f32::MAX);
        let mut high = vec3(f32::MIN, f32::MIN, f32::MIN);
        for position in &self.positions {
            low = low.min(*position);
            high = high.max(*position);
        }
        (low, high)
    }

    /// Every edge once, as a pair of point numbers.
    pub fn edges(&self) -> Vec<(u32, u32)> {
        let mut edges = Vec::with_capacity(self.corners.len());
        for face in 0..self.face_count() {
            let points = self.face(face);
            for index in 0..points.len() {
                let from = points[index];
                let to = points[(index + 1) % points.len()];
                edges.push((from.min(to), from.max(to)));
            }
        }
        edges.sort_unstable();
        edges.dedup();
        edges
    }

    /// For each directed edge, the face it belongs to. The neighbour across an
    /// edge is found by looking up the same edge in the other direction.
    pub fn faces_by_edge(&self) -> HashMap<(u32, u32), usize> {
        let mut faces = HashMap::with_capacity(self.corners.len());
        for face in 0..self.face_count() {
            let points = self.face(face);
            for index in 0..points.len() {
                let from = points[index];
                let to = points[(index + 1) % points.len()];
                faces.insert((from, to), face);
            }
        }
        faces
    }

    /// Finds the nearest face that a ray hits.
    pub fn hit_by_ray(&self, origin: Vec3, direction: Vec3, sides: HitSides) -> Option<Hit> {
        if self.positions.is_empty() || !self.ray_meets_bounds(origin, direction) {
            return None;
        }
        let mut nearest: Option<Hit> = None;
        for face in 0..self.face_count() {
            let points = self.face(face);
            let first = self.positions[points[0] as usize];
            for index in 1..points.len() - 1 {
                let second = self.positions[points[index] as usize];
                let third = self.positions[points[index + 1] as usize];
                let Some(distance) = ray_meets_triangle(origin, direction, [first, second, third], sides) else {
                    continue;
                };
                let is_nearer = match nearest {
                    Some(hit) => distance < hit.distance,
                    None => true,
                };
                if is_nearer {
                    let normal = (second - first).cross(third - first).normalized();
                    let point = origin + direction * distance;
                    nearest = Some(Hit { distance, face, point, normal });
                }
            }
        }
        nearest
    }

    fn ray_meets_bounds(&self, origin: Vec3, direction: Vec3) -> bool {
        let (low, high) = self.bounds();
        let low = low.to_array();
        let high = high.to_array();
        let origin = origin.to_array();
        let direction = direction.to_array();
        let mut enter = f32::MIN;
        let mut leave = f32::MAX;
        for axis in 0..3 {
            let first = (low[axis] - origin[axis]) / direction[axis];
            let second = (high[axis] - origin[axis]) / direction[axis];
            // f32::min and max ignore "not a number", which appears when the
            // ray runs exactly along a side of the box.
            enter = enter.max(first.min(second));
            leave = leave.min(first.max(second));
        }
        enter <= leave && leave >= 0.0
    }

    /// Adds a copy of another mesh to this one. The result has no UV map.
    pub fn append(&mut self, other: &Mesh) {
        let first_new_point = self.positions.len() as u32;
        self.positions.extend_from_slice(&other.positions);
        for face in 0..other.face_count() {
            let mut points = Vec::new();
            for point in other.face(face) {
                points.push(point + first_new_point);
            }
            self.add_face(&points);
        }
        self.uv_map = None;
    }

    /// Copies the mesh without the points that no face uses.
    pub fn without_unused_points(&self) -> Mesh {
        let mut result = Mesh::default();
        let mut new_numbers: Vec<Option<u32>> = vec![None; self.positions.len()];
        for face in 0..self.face_count() {
            let mut points = Vec::new();
            for point in self.face(face) {
                let old_number = *point as usize;
                let new_number = match new_numbers[old_number] {
                    Some(number) => number,
                    None => {
                        let number = result.add_point(self.positions[old_number]);
                        new_numbers[old_number] = Some(number);
                        number
                    }
                };
                points.push(new_number);
            }
            result.add_face(&points);
        }
        result.finish()
    }
}

/// Lists which points are joined to each point by an edge.
pub struct Neighbours {
    pub structure_id: u64,
    starts: Vec<u32>,
    points: Vec<u32>,
}

impl Neighbours {
    pub fn of_mesh(mesh: &Mesh) -> Neighbours {
        let edges = mesh.edges();
        let point_count = mesh.positions.len();

        let mut counts = vec![0u32; point_count];
        for (from, to) in &edges {
            counts[*from as usize] += 1;
            counts[*to as usize] += 1;
        }

        let mut starts = Vec::with_capacity(point_count + 1);
        let mut total = 0;
        starts.push(0);
        for count in &counts {
            total += count;
            starts.push(total);
        }

        let mut next_free = starts.clone();
        let mut points = vec![0u32; total as usize];
        for (from, to) in edges {
            points[next_free[from as usize] as usize] = to;
            next_free[from as usize] += 1;
            points[next_free[to as usize] as usize] = from;
            next_free[to as usize] += 1;
        }
        Neighbours { structure_id: mesh.structure_id, starts, points }
    }

    pub fn around(&self, point: usize) -> &[u32] {
        &self.points[self.starts[point] as usize..self.starts[point + 1] as usize]
    }

    /// The middle of the points around one point.
    pub fn average_position(&self, point: usize, positions: &[Vec3]) -> Vec3 {
        let around = self.around(point);
        if around.is_empty() {
            return positions[point];
        }
        let mut sum = Vec3::ZERO;
        for neighbour in around {
            sum = sum + positions[*neighbour as usize];
        }
        sum * (1.0 / around.len() as f32)
    }
}

/// Which sides of a face a ray can hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HitSides {
    FrontOnly,
    Both,
}

/// Returns how far along the ray the triangle is, if the ray hits it.
fn ray_meets_triangle(origin: Vec3, direction: Vec3, corners: [Vec3; 3], sides: HitSides) -> Option<f32> {
    const RUNS_ALONG_TRIANGLE: f32 = 1e-12;
    let [a, b, c] = corners;
    let side_one = b - a;
    let side_two = c - a;
    let across = direction.cross(side_two);
    let facing = side_one.dot(across);
    if facing.abs() <= RUNS_ALONG_TRIANGLE {
        return None;
    }
    let hits_back = facing < 0.0;
    if hits_back && sides == HitSides::FrontOnly {
        return None;
    }
    let from_a = origin - a;
    let first_share = from_a.dot(across) / facing;
    if !(0.0..=1.0).contains(&first_share) {
        return None;
    }
    let other = from_a.cross(side_one);
    let second_share = direction.dot(other) / facing;
    if second_share < 0.0 || first_share + second_share > 1.0 {
        return None;
    }
    let distance = side_two.dot(other) / facing;
    if distance <= 0.0 {
        return None;
    }
    Some(distance)
}

/// The point on a triangle that is nearest to another point.
pub fn nearest_point_on_triangle(point: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let normal = (b - a).cross(c - a);
    let area = normal.dot(normal);
    if area > 1e-20 {
        let share_a = (c - b).cross(point - b).dot(normal) / area;
        let share_b = (a - c).cross(point - c).dot(normal) / area;
        let share_c = 1.0 - share_a - share_b;
        if share_a >= 0.0 && share_b >= 0.0 && share_c >= 0.0 {
            return a * share_a + b * share_b + c * share_c;
        }
    }
    // The nearest point is not inside, so it must be on one of the three sides.
    let mut best = nearest_point_on_segment(point, a, b);
    for candidate in [nearest_point_on_segment(point, b, c), nearest_point_on_segment(point, c, a)] {
        if (candidate - point).length() < (best - point).length() {
            best = candidate;
        }
    }
    best
}

fn nearest_point_on_segment(point: Vec3, start: Vec3, end: Vec3) -> Vec3 {
    let along = end - start;
    let length_squared = along.dot(along);
    if length_squared < 1e-20 {
        return start;
    }
    let share = (point - start).dot(along) / length_squared;
    start + along * share.clamp(0.0, 1.0)
}
