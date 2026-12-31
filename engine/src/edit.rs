//! The modelling tools that change faces: extrude, inset, subdivide and so on.
//! Each tool takes a mesh and gives back a new one.

use crate::mesh::{Mesh, Neighbours};
use crate::vector::{vec3, Vec3};
use std::collections::HashMap;
use std::f32::consts::TAU;

/// Pushes the selected faces outward and builds walls around them.
/// The selected faces keep their numbers, so the selection stays valid.
pub fn extrude(mesh: &Mesh, selected: &[bool], distance: f32) -> Mesh {
    let directions = selected_normals(mesh, selected);
    lift_selected(mesh, selected, |point| mesh.positions[point] + directions[point] * distance)
}

/// Shrinks the selected faces inward and builds a border around them.
pub fn inset(mesh: &Mesh, selected: &[bool], amount: f32) -> Mesh {
    let normals = selected_normals(mesh, selected);
    let mut inward = vec![Vec3::ZERO; mesh.positions.len()];
    for (from, to) in border_edges(mesh, selected) {
        let along = mesh.positions[to as usize] - mesh.positions[from as usize];
        let direction = normals[from as usize].cross(along).normalized();
        inward[from as usize] = inward[from as usize] + direction;
        inward[to as usize] = inward[to as usize] + direction;
    }
    lift_selected(mesh, selected, |point| mesh.positions[point] + inward[point].normalized() * amount)
}

/// Replaces the selected faces with moved copies, joined to the rest by walls.
fn lift_selected(mesh: &Mesh, selected: &[bool], new_position: impl Fn(usize) -> Vec3) -> Mesh {
    let mut result = Mesh::from_points(mesh.positions.clone());
    let mut copies: HashMap<u32, u32> = HashMap::new();

    for face in 0..mesh.face_count() {
        if !selected[face] {
            result.add_face(mesh.face(face));
            continue;
        }
        let mut points = Vec::new();
        for point in mesh.face(face) {
            let copy = match copies.get(point) {
                Some(copy) => *copy,
                None => {
                    let copy = result.add_point(new_position(*point as usize));
                    copies.insert(*point, copy);
                    copy
                }
            };
            points.push(copy);
        }
        result.add_face(&points);
    }

    for (from, to) in border_edges(mesh, selected) {
        result.add_face(&[from, to, copies[&to], copies[&from]]);
    }
    result.without_unused_points()
}

/// The edges between selected faces and everything else.
fn border_edges(mesh: &Mesh, selected: &[bool]) -> Vec<(u32, u32)> {
    let faces_by_edge = mesh.faces_by_edge();
    let mut border = Vec::new();
    for face in 0..mesh.face_count() {
        if !selected[face] {
            continue;
        }
        let points = mesh.face(face);
        for index in 0..points.len() {
            let from = points[index];
            let to = points[(index + 1) % points.len()];
            let has_selected_neighbour = match faces_by_edge.get(&(to, from)) {
                Some(neighbour) => selected[*neighbour],
                None => false,
            };
            if !has_selected_neighbour {
                border.push((from, to));
            }
        }
    }
    border
}

/// Outward directions that only take the selected faces into account.
fn selected_normals(mesh: &Mesh, selected: &[bool]) -> Vec<Vec3> {
    let mut sums = vec![Vec3::ZERO; mesh.positions.len()];
    for face in 0..mesh.face_count() {
        if !selected[face] {
            continue;
        }
        let direction = mesh.face_direction(face);
        for point in mesh.face(face) {
            sums[*point as usize] = sums[*point as usize] + direction;
        }
    }
    for sum in sums.iter_mut() {
        *sum = sum.normalized();
    }
    sums
}

pub fn delete_faces(mesh: &Mesh, selected: &[bool]) -> Mesh {
    let mut result = Mesh::from_points(mesh.positions.clone());
    for face in 0..mesh.face_count() {
        if !selected[face] {
            result.add_face(mesh.face(face));
        }
    }
    result.without_unused_points()
}

/// Splits every face into smaller four-sided faces.
/// With `smooth` on, it also rounds the shape using the Catmull-Clark method,
/// the standard way modelling tools turn a rough cage into a smooth surface.
pub fn subdivide(mesh: &Mesh, smooth: bool) -> Mesh {
    let point_count = mesh.positions.len();
    let edges = mesh.edges();
    let mut result = Mesh::from_points(mesh.positions.clone());

    let first_center = point_count as u32;
    for face in 0..mesh.face_count() {
        result.add_point(mesh.face_center(face));
    }

    let first_middle = result.positions.len() as u32;
    let mut middle_numbers = HashMap::with_capacity(edges.len());
    for (index, edge) in edges.iter().enumerate() {
        middle_numbers.insert(*edge, first_middle + index as u32);
        let middle = mesh.positions[edge.0 as usize].toward(mesh.positions[edge.1 as usize], 0.5);
        result.add_point(middle);
    }

    for face in 0..mesh.face_count() {
        let points = mesh.face(face);
        for index in 0..points.len() {
            let previous = points[(index + points.len() - 1) % points.len()];
            let point = points[index];
            let next = points[(index + 1) % points.len()];
            let middle_after = middle_numbers[&(point.min(next), point.max(next))];
            let middle_before = middle_numbers[&(point.min(previous), point.max(previous))];
            result.add_face(&[point, middle_after, first_center + face as u32, middle_before]);
        }
    }

    if smooth {
        move_to_smooth_positions(mesh, &edges, &mut result, first_center, first_middle);
    }

    let mut result = result.finish();
    for face in 0..mesh.face_count() {
        let points = mesh.face(face);
        let mut sum = 0.0;
        for point in points {
            sum += mesh.mask[*point as usize];
        }
        result.mask[first_center as usize + face] = sum / points.len() as f32;
    }
    for (index, (from, to)) in edges.iter().enumerate() {
        let average = (mesh.mask[*from as usize] + mesh.mask[*to as usize]) * 0.5;
        result.mask[first_middle as usize + index] = average;
    }
    result.mask[..point_count].copy_from_slice(&mesh.mask);
    result
}

fn move_to_smooth_positions(mesh: &Mesh, edges: &[(u32, u32)], result: &mut Mesh, first_center: u32, first_middle: u32) {
    let point_count = mesh.positions.len();
    let faces_by_edge = mesh.faces_by_edge();

    let mut center_sums = vec![Vec3::ZERO; point_count];
    let mut face_counts = vec![0.0f32; point_count];
    for face in 0..mesh.face_count() {
        let center = result.positions[first_center as usize + face];
        for point in mesh.face(face) {
            center_sums[*point as usize] = center_sums[*point as usize] + center;
            face_counts[*point as usize] += 1.0;
        }
    }

    let mut middle_sums = vec![Vec3::ZERO; point_count];
    let mut edge_counts = vec![0.0f32; point_count];
    let mut open_sums = vec![Vec3::ZERO; point_count];
    let mut open_counts = vec![0.0f32; point_count];
    for (index, (from, to)) in edges.iter().enumerate() {
        let middle_number = first_middle as usize + index;
        let middle = result.positions[middle_number];
        let one_side = faces_by_edge.get(&(*from, *to));
        let other_side = faces_by_edge.get(&(*to, *from));
        for point in [*from as usize, *to as usize] {
            middle_sums[point] = middle_sums[point] + middle;
            edge_counts[point] += 1.0;
        }
        match (one_side, other_side) {
            (Some(first), Some(second)) => {
                let first_face = result.positions[first_center as usize + first];
                let second_face = result.positions[first_center as usize + second];
                result.positions[middle_number] = middle * 0.5 + (first_face + second_face) * 0.25;
            }
            // An edge with a face on only one side is the rim of an open mesh.
            _ => {
                for point in [*from as usize, *to as usize] {
                    open_sums[point] = open_sums[point] + middle;
                    open_counts[point] += 1.0;
                }
            }
        }
    }

    for point in 0..point_count {
        let position = mesh.positions[point];
        if open_counts[point] > 0.0 {
            let rim_middle = open_sums[point] * (1.0 / open_counts[point]);
            result.positions[point] = position.toward(rim_middle, 0.5);
            continue;
        }
        let count = face_counts[point];
        if count == 0.0 {
            continue;
        }
        let average_center = center_sums[point] * (1.0 / count);
        let average_middle = middle_sums[point] * (1.0 / edge_counts[point]);
        let weighted = average_center + average_middle * 2.0 + position * (count - 3.0);
        result.positions[point] = weighted * (1.0 / count);
    }
}

/// Evens out the points without changing the faces.
pub fn relax(mesh: &mut Mesh, only_these_points: Option<&[bool]>, passes: usize) {
    let neighbours = Neighbours::of_mesh(mesh);
    for _ in 0..passes {
        let before = mesh.positions.clone();
        for point in 0..before.len() {
            if let Some(allowed) = only_these_points {
                if !allowed[point] {
                    continue;
                }
            }
            mesh.positions[point] = before[point].toward(neighbours.average_position(point, &before), 0.5);
        }
    }
    mesh.update_normals();
}

/// Adds a mirror image across the part's own X axis and joins the middle.
pub fn mirror(mesh: &Mesh) -> Mesh {
    const JOIN_DISTANCE: f32 = 1e-4;
    let mut result = Mesh::default();
    result.append(mesh);
    let first_new_point = result.positions.len() as u32;
    for position in &mesh.positions {
        result.add_point(position.mirrored_x());
    }
    for face in 0..mesh.face_count() {
        // A mirrored face must list its points backwards to keep facing outward.
        let mut points = Vec::new();
        for point in mesh.face(face).iter().rev() {
            points.push(point + first_new_point);
        }
        result.add_face(&points);
    }
    join_matching_points(&result, JOIN_DISTANCE)
}

/// Repeats the mesh in a ring around the scene's vertical axis.
/// `offset` is where the mesh sits compared with the middle of the ring.
pub fn repeat_around(mesh: &Mesh, copies: usize, offset: Vec3) -> Mesh {
    let mut result = Mesh::default();
    let vertical = vec3(0.0, 0.0, 1.0);
    for copy in 0..copies {
        let angle = TAU * copy as f32 / copies as f32;
        let mut turned = mesh.clone();
        for position in turned.positions.iter_mut() {
            *position = (*position + offset).rotated_around(vertical, angle) - offset;
        }
        result.append(&turned);
    }
    result.finish()
}

/// Joins points that sit in the same place into one point.
pub fn join_matching_points(mesh: &Mesh, distance: f32) -> Mesh {
    let mut result = Mesh::default();
    let mut numbers_by_place: HashMap<(i32, i32, i32), u32> = HashMap::new();
    let mut new_numbers = Vec::with_capacity(mesh.positions.len());
    for position in &mesh.positions {
        let place = (
            (position.x / distance).round() as i32,
            (position.y / distance).round() as i32,
            (position.z / distance).round() as i32,
        );
        let number = match numbers_by_place.get(&place) {
            Some(number) => *number,
            None => {
                let number = result.add_point(*position);
                numbers_by_place.insert(place, number);
                number
            }
        };
        new_numbers.push(number);
    }
    for face in 0..mesh.face_count() {
        let mut points: Vec<u32> = Vec::new();
        for point in mesh.face(face) {
            let number = new_numbers[*point as usize];
            if points.last() != Some(&number) {
                points.push(number);
            }
        }
        if points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        // A face that collapsed to a line or a point is dropped.
        if points.len() >= 3 {
            result.add_face(&points);
        }
    }
    result.finish()
}
