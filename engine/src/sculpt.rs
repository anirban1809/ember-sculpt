//! The sculpting brushes. A stroke is made of many "dabs": each dab changes
//! the points inside a ball around the place the pointer touches.

use crate::mesh::{Mesh, Neighbours};
use crate::vector::{vec3, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BrushKind {
    Clay,
    Blob,
    Move,
    Nudge,
    Twist,
    Smooth,
    Flatten,
    Crease,
    Pinch,
    Inflate,
    Scales,
    Mask,
}

/// The names used in commands and in both apps.
pub const BRUSH_NAMES: [(&str, BrushKind); 12] = [
    ("clay", BrushKind::Clay),
    ("blob", BrushKind::Blob),
    ("move", BrushKind::Move),
    ("nudge", BrushKind::Nudge),
    ("twist", BrushKind::Twist),
    ("smooth", BrushKind::Smooth),
    ("flatten", BrushKind::Flatten),
    ("crease", BrushKind::Crease),
    ("pinch", BrushKind::Pinch),
    ("inflate", BrushKind::Inflate),
    ("scales", BrushKind::Scales),
    ("mask", BrushKind::Mask),
];

#[derive(Clone, Debug)]
pub struct Brush {
    pub kind: BrushKind,
    /// The distance from the middle to the edge, in screen points.
    pub size_points: f32,
    pub strength: f32,
    /// 0 fades out from the middle. 1 stays full almost to the edge.
    pub hardness: f32,
    /// How much each dab also evens out the surface.
    pub smoothing: f32,
    pub is_carving: bool,
    pub is_mirrored: bool,
}

impl Default for Brush {
    fn default() -> Brush {
        Brush {
            kind: BrushKind::Clay,
            size_points: 48.0,
            strength: 0.5,
            hardness: 0.3,
            smoothing: 0.15,
            is_carving: false,
            is_mirrored: true,
        }
    }
}

/// One touch of the brush, in the part's own space.
#[derive(Clone, Copy)]
pub struct Dab {
    pub center: Vec3,
    pub normal: Vec3,
    pub radius: f32,
    /// How far the pointer moved since the last dab.
    pub movement: Vec3,
    pub twist_radians: f32,
}

impl Dab {
    pub fn mirrored(&self) -> Dab {
        Dab {
            center: self.center.mirrored_x(),
            normal: self.normal.mirrored_x(),
            radius: self.radius,
            movement: self.movement.mirrored_x(),
            twist_radians: -self.twist_radians,
        }
    }
}

/// How strongly the brush acts at a distance. `share` is 0 at the middle, 1 at the edge.
fn fade(share: f32, hardness: f32) -> f32 {
    const WIDEST_FULL_AREA: f32 = 0.85;
    let full_until = hardness * WIDEST_FULL_AREA;
    if share <= full_until {
        return 1.0;
    }
    if share >= 1.0 {
        return 0.0;
    }
    let along = 1.0 - (share - full_until) / (1.0 - full_until);
    along * along * (3.0 - 2.0 * along)
}

/// The points inside the brush, each with how strongly it is affected.
fn points_in_reach(mesh: &Mesh, brush: &Brush, dab: &Dab) -> Vec<(usize, f32)> {
    // Points facing away belong to the far side of a thin shape, so leave them.
    const FACING_AWAY: f32 = -0.2;
    let mut points = Vec::new();
    for (index, position) in mesh.positions.iter().enumerate() {
        let distance = (*position - dab.center).length();
        if distance >= dab.radius {
            continue;
        }
        if mesh.normals[index].dot(dab.normal) < FACING_AWAY {
            continue;
        }
        let mut weight = fade(distance / dab.radius, brush.hardness);
        if brush.kind != BrushKind::Mask {
            weight *= 1.0 - mesh.mask[index];
        }
        if weight > 0.0 {
            points.push((index, weight));
        }
    }
    points
}

/// Applies one dab. The caller updates the normals afterwards.
pub fn apply_dab(mesh: &mut Mesh, neighbours: &Neighbours, brush: &Brush, dab: &Dab) {
    let points = points_in_reach(mesh, brush, dab);
    if points.is_empty() {
        return;
    }

    let mut center = Vec3::ZERO;
    let mut normal = Vec3::ZERO;
    let mut total_weight = 0.0;
    for (point, weight) in &points {
        center = center + mesh.positions[*point] * *weight;
        normal = normal + mesh.normals[*point] * *weight;
        total_weight += weight;
    }
    center = center * (1.0 / total_weight);
    normal = normal.normalized();

    let strength = brush.strength;
    let sign = if brush.is_carving { -1.0 } else { 1.0 };
    let radius = dab.radius;
    let before = if brush.kind == BrushKind::Smooth { mesh.positions.clone() } else { Vec::new() };

    for (point, weight) in &points {
        let index = *point;
        let weight = *weight;
        let position = mesh.positions[index];
        let from_center = position - dab.center;
        // The part of the offset that runs along the surface, not in or out.
        let sideways = from_center - normal * from_center.dot(normal);

        let moved = match brush.kind {
            BrushKind::Clay => {
                // Fills up to a flat layer a little above the surface.
                const LAYER_HEIGHT: f32 = 0.14;
                let layer = center + normal * (radius * LAYER_HEIGHT * sign);
                let gap = (layer - position).dot(normal);
                if gap * sign > 0.0 {
                    position + normal * (gap * weight * strength * 0.6)
                } else {
                    position
                }
            }
            BrushKind::Blob => position + normal * (radius * 0.12 * weight * strength * sign),
            BrushKind::Inflate => position + mesh.normals[index] * (radius * 0.08 * weight * strength * sign),
            BrushKind::Smooth => position.toward(neighbours.average_position(index, &before), weight * strength),
            BrushKind::Flatten => {
                let gap = (center - position).dot(normal);
                position + normal * (gap * weight * strength * 0.5)
            }
            BrushKind::Crease => {
                let inward = normal * (-radius * 0.10 * weight * weight * strength * sign);
                position + inward - sideways * (0.12 * weight * strength)
            }
            BrushKind::Pinch => position - sideways * (0.22 * weight * strength * sign),
            BrushKind::Nudge => {
                let along_surface = dab.movement - normal * dab.movement.dot(normal);
                position + along_surface * (weight * strength)
            }
            BrushKind::Twist => {
                let turned = from_center.rotated_around(dab.normal, dab.twist_radians * weight * sign);
                dab.center + turned
            }
            BrushKind::Scales => {
                let height = scale_height(position, radius * 0.42);
                position + mesh.normals[index] * (radius * 0.05 * height * weight * strength * sign)
            }
            BrushKind::Mask => {
                let mask = mesh.mask[index] + weight * strength * 0.5 * sign;
                mesh.mask[index] = mask.clamp(0.0, 1.0);
                position
            }
            // Move is handled by Grab, because it follows the pointer exactly.
            BrushKind::Move => position,
        };
        mesh.positions[index] = moved;
    }

    let already_smooths = brush.kind == BrushKind::Smooth;
    let keeps_shape = brush.kind == BrushKind::Mask;
    if brush.smoothing > 0.0 && !already_smooths && !keeps_shape {
        smooth_points(mesh, neighbours, &points, brush.smoothing * 0.5);
    }
}

fn smooth_points(mesh: &mut Mesh, neighbours: &Neighbours, points: &[(usize, f32)], amount: f32) {
    let mut averages = Vec::with_capacity(points.len());
    for (point, _) in points {
        averages.push(neighbours.average_position(*point, &mesh.positions));
    }
    for (order, (point, weight)) in points.iter().enumerate() {
        mesh.positions[*point] = mesh.positions[*point].toward(averages[order], weight * amount);
    }
}

/// A raised, cracked pattern: high in the middle of each scale, low between
/// them. Space is split into cubes with one random seed point in each. Points
/// that are about as close to two seeds lie on the crack between two scales.
fn scale_height(position: Vec3, scale_size: f32) -> f32 {
    const CRACK_WIDTH: f32 = 0.22;
    let place = position * (1.0 / scale_size);
    let cube = [place.x.floor() as i32, place.y.floor() as i32, place.z.floor() as i32];
    let mut nearest = f32::MAX;
    let mut second_nearest = f32::MAX;
    for x in cube[0] - 1..=cube[0] + 1 {
        for y in cube[1] - 1..=cube[1] + 1 {
            for z in cube[2] - 1..=cube[2] + 1 {
                let offset = vec3(random_share(x, y, z, 1), random_share(x, y, z, 2), random_share(x, y, z, 3));
                let seed = vec3(x as f32, y as f32, z as f32) + offset;
                let distance = (seed - place).length();
                if distance < nearest {
                    second_nearest = nearest;
                    nearest = distance;
                } else if distance < second_nearest {
                    second_nearest = distance;
                }
            }
        }
    }
    let from_crack = ((second_nearest - nearest) / CRACK_WIDTH).min(1.0);
    from_crack * 1.6 - 0.8
}

/// A number from 0 to 1 that looks random but is always the same for the same input.
fn random_share(x: i32, y: i32, z: i32, salt: i32) -> f32 {
    // The multipliers are large primes, which spread nearby inputs far apart.
    let mut value = x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663) ^ z.wrapping_mul(83_492_791);
    value = value.wrapping_add(salt.wrapping_mul(374_761_393));
    value = (value ^ (value >> 13)).wrapping_mul(1_274_126_177);
    let positive = (value ^ (value >> 16)) & 0xffff;
    positive as f32 / 65_535.0
}

/// The Move brush. It remembers where the points started, so the surface
/// follows the pointer and goes back if the pointer does.
pub struct Grab {
    points: Vec<GrabbedPoint>,
}

struct GrabbedPoint {
    index: usize,
    start: Vec3,
    weight: f32,
    mirrored_weight: f32,
}

impl Grab {
    pub fn start(mesh: &Mesh, brush: &Brush, dab: &Dab) -> Grab {
        let mut points: Vec<GrabbedPoint> = Vec::new();
        for (index, weight) in points_in_reach(mesh, brush, dab) {
            points.push(GrabbedPoint { index, start: mesh.positions[index], weight, mirrored_weight: 0.0 });
        }
        if brush.is_mirrored {
            // Both lists are in point order, so a search finds shared points fast.
            let direct_count = points.len();
            for (index, weight) in points_in_reach(mesh, brush, &dab.mirrored()) {
                match points[..direct_count].binary_search_by_key(&index, |point| point.index) {
                    Ok(place) => points[place].mirrored_weight = weight,
                    Err(_) => points.push(GrabbedPoint {
                        index,
                        start: mesh.positions[index],
                        weight: 0.0,
                        mirrored_weight: weight,
                    }),
                }
            }
        }
        Grab { points }
    }

    pub fn move_to(&self, mesh: &mut Mesh, total_movement: Vec3) {
        for point in &self.points {
            // Near the middle both sides pull, so share the pull between them.
            let share = 1.0 / (point.weight + point.mirrored_weight).max(1.0);
            let movement = total_movement * (point.weight * share)
                + total_movement.mirrored_x() * (point.mirrored_weight * share);
            mesh.positions[point.index] = point.start + movement;
        }
    }
}
