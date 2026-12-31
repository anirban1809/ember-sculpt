//! The starting shapes in the Add part list.

use crate::mesh::Mesh;
use crate::vector::vec3;
use std::f32::consts::{PI, TAU};

pub const SHAPE_NAMES: [&str; 6] = ["box", "sphere", "cylinder", "cone", "torus", "plane"];

/// How many steps go around the round shapes.
const ROUND_STEPS: usize = 32;

pub fn make_shape(name: &str) -> Option<Mesh> {
    match name {
        "box" => Some(make_box()),
        "sphere" => Some(make_sphere()),
        "cylinder" => Some(make_cylinder(0.5)),
        "cone" => Some(make_cylinder(0.0)),
        "torus" => Some(make_torus()),
        "plane" => Some(make_plane()),
        _ => None,
    }
}

/// A cube with 4 by 4 faces on each side, so it is ready to bend and sculpt.
fn make_box() -> Mesh {
    const STEPS: u32 = 4;
    let mut mesh = Mesh::default();
    let sides = [
        (vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0)),
        (vec3(-1.0, 0.0, 0.0), vec3(0.0, -1.0, 0.0)),
        (vec3(0.0, 1.0, 0.0), vec3(-1.0, 0.0, 0.0)),
        (vec3(0.0, -1.0, 0.0), vec3(1.0, 0.0, 0.0)),
        (vec3(0.0, 0.0, 1.0), vec3(1.0, 0.0, 0.0)),
        (vec3(0.0, 0.0, -1.0), vec3(-1.0, 0.0, 0.0)),
    ];
    for (outward, across) in sides {
        let up = outward.cross(across);
        let first = mesh.positions.len() as u32;
        for row in 0..=STEPS {
            for column in 0..=STEPS {
                let sideways = column as f32 / STEPS as f32 - 0.5;
                let upward = row as f32 / STEPS as f32 - 0.5;
                mesh.add_point(outward * 0.5 + across * sideways + up * upward);
            }
        }
        for row in 0..STEPS {
            for column in 0..STEPS {
                let corner = first + row * (STEPS + 1) + column;
                mesh.add_face(&[corner, corner + 1, corner + STEPS + 2, corner + STEPS + 1]);
            }
        }
    }
    crate::edit::join_matching_points(&mesh, 1e-4)
}

/// A box rounded into a ball. Its faces are all four-sided and close to the
/// same size, which sculpts better than a globe with pinched poles.
fn make_sphere() -> Mesh {
    let mut mesh = crate::edit::subdivide(&crate::edit::subdivide(&make_box(), false), false);
    for position in mesh.positions.iter_mut() {
        *position = position.normalized() * 0.5;
    }
    mesh.update_normals();
    mesh
}

/// A cylinder, or a cone when the top radius is zero.
fn make_cylinder(top_radius: f32) -> Mesh {
    const BOTTOM_RADIUS: f32 = 0.5;
    const HEIGHT_STEPS: usize = 4;
    let steps = ROUND_STEPS as u32;
    let is_cone = top_radius == 0.0;
    let mut mesh = Mesh::default();

    let ring_count = if is_cone { HEIGHT_STEPS } else { HEIGHT_STEPS + 1 };
    for ring in 0..ring_count {
        let share = ring as f32 / HEIGHT_STEPS as f32;
        let radius = BOTTOM_RADIUS + (top_radius - BOTTOM_RADIUS) * share;
        for step in 0..ROUND_STEPS {
            let angle = TAU * step as f32 / ROUND_STEPS as f32;
            mesh.add_point(vec3(radius * angle.cos(), radius * angle.sin(), share - 0.5));
        }
    }
    for ring in 0..ring_count as u32 - 1 {
        for step in 0..steps {
            let next = (step + 1) % steps;
            let below = ring * steps;
            let above = below + steps;
            mesh.add_face(&[below + step, below + next, above + next, above + step]);
        }
    }

    let bottom: Vec<u32> = (0..steps).rev().collect();
    mesh.add_face(&bottom);
    let last_ring = (ring_count as u32 - 1) * steps;
    if is_cone {
        let tip = mesh.add_point(vec3(0.0, 0.0, 0.5));
        for step in 0..steps {
            mesh.add_face(&[last_ring + step, last_ring + (step + 1) % steps, tip]);
        }
    } else {
        let top: Vec<u32> = (last_ring..last_ring + steps).collect();
        mesh.add_face(&top);
    }
    mesh.finish()
}

fn make_torus() -> Mesh {
    const TUBE_STEPS: usize = 16;
    const RING_RADIUS: f32 = 0.5;
    const TUBE_RADIUS: f32 = 0.16;
    let mut mesh = Mesh::default();
    for step in 0..ROUND_STEPS {
        let angle = TAU * step as f32 / ROUND_STEPS as f32;
        for tube_step in 0..TUBE_STEPS {
            let tube_angle = 2.0 * PI * tube_step as f32 / TUBE_STEPS as f32;
            let radius = RING_RADIUS + TUBE_RADIUS * tube_angle.cos();
            mesh.add_point(vec3(radius * angle.cos(), radius * angle.sin(), TUBE_RADIUS * tube_angle.sin()));
        }
    }
    let tube = TUBE_STEPS as u32;
    for step in 0..ROUND_STEPS as u32 {
        let this_ring = step * tube;
        let next_ring = (step + 1) % ROUND_STEPS as u32 * tube;
        for tube_step in 0..tube {
            let next = (tube_step + 1) % tube;
            mesh.add_face(&[this_ring + tube_step, next_ring + tube_step, next_ring + next, this_ring + next]);
        }
    }
    mesh.finish()
}

fn make_plane() -> Mesh {
    const STEPS: u32 = 8;
    let mut mesh = Mesh::default();
    for row in 0..=STEPS {
        for column in 0..=STEPS {
            let x = column as f32 / STEPS as f32 - 0.5;
            let y = row as f32 / STEPS as f32 - 0.5;
            mesh.add_point(vec3(x, y, 0.0));
        }
    }
    for row in 0..STEPS {
        for column in 0..STEPS {
            let corner = row * (STEPS + 1) + column;
            mesh.add_face(&[corner, corner + 1, corner + STEPS + 2, corner + STEPS + 1]);
        }
    }
    mesh.finish()
}
