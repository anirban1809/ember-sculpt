//! Turns parts into the plain lists of numbers a graphics card can draw.

use crate::document::Part;
use crate::mesh::Mesh;
use crate::unwrap;
use crate::vector::{vec3, Vec3};

/// Each drawn point is 12 numbers:
/// position (3), outward direction (3), UV position (2), colour (3), shine (1).
pub const NUMBERS_PER_POINT: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColorBy {
    Material,
    Density,
    Quality,
    Islands,
    Stretch,
}

#[derive(Default)]
pub struct Buffers {
    pub points: Vec<f32>,
    pub triangles: Vec<u32>,
    /// Pairs of points to join with a thin line.
    pub lines: Vec<u32>,
    /// Triangles of the selected faces.
    pub highlight: Vec<u32>,
    /// Pairs of points along the UV seams.
    pub seams: Vec<u32>,
}

/// How a mesh was split up for drawing. It only changes when the faces do, so
/// it is kept between frames while sculpting.
pub struct Layout {
    pub structure_id: u64,
    pub is_split: bool,
    pub version: u32,
    /// For each drawn point: its mesh point, its face and its corner.
    sources: Vec<Source>,
    /// The first drawn point of each corner's face, matching `Mesh::corners`.
    drawn_corners: Vec<u32>,
}

#[derive(Clone, Copy)]
struct Source {
    point: u32,
    face: u32,
    corner: u32,
    /// Smooth points use the averaged direction. Sharp ones use the face's own.
    is_smooth: bool,
}

/// Faces that lean further than this from a point's average direction are
/// drawn with a sharp edge.
const SHARPEST_SMOOTH_DEGREES: f32 = 42.0;

pub fn needs_split(color_by: ColorBy) -> bool {
    color_by != ColorBy::Material
}

pub fn make_layout(mesh: &Mesh, is_split: bool, version: u32) -> Layout {
    let smallest_match = SHARPEST_SMOOTH_DEGREES.to_radians().cos();
    let mut is_smooth = vec![true; mesh.positions.len()];
    for face in 0..mesh.face_count() {
        let normal = mesh.face_normal(face);
        for point in mesh.face(face) {
            if mesh.normals[*point as usize].dot(normal) < smallest_match {
                is_smooth[*point as usize] = false;
            }
        }
    }

    const NOT_DRAWN_YET: u32 = u32::MAX;
    let mut shared_numbers = vec![NOT_DRAWN_YET; mesh.positions.len()];
    let mut sources: Vec<Source> = Vec::new();
    let mut drawn_corners = Vec::with_capacity(mesh.corners.len());
    let has_uv_map = mesh.uv_map.is_some();
    for face in 0..mesh.face_count() {
        for corner in mesh.corner_range(face) {
            let point = mesh.corners[corner];
            let smooth = is_smooth[point as usize];
            // A point can only be shared between faces if everything about it
            // is the same in each of them.
            let can_share = smooth && !is_split && !has_uv_map;
            if can_share && shared_numbers[point as usize] != NOT_DRAWN_YET {
                drawn_corners.push(shared_numbers[point as usize]);
                continue;
            }
            let number = sources.len() as u32;
            sources.push(Source { point, face: face as u32, corner: corner as u32, is_smooth: smooth });
            if can_share {
                shared_numbers[point as usize] = number;
            }
            drawn_corners.push(number);
        }
    }
    Layout { structure_id: mesh.structure_id, is_split, version, sources, drawn_corners }
}

/// The outward direction at each corner of each face, in the part's own space.
/// Exported files use these, so edges look as sharp elsewhere as they do here.
pub fn corner_normals(mesh: &Mesh) -> Vec<[f32; 3]> {
    let layout = make_layout(mesh, false, 0);
    let mut normals = Vec::with_capacity(mesh.corners.len());
    for drawn_point in &layout.drawn_corners {
        let source = layout.sources[*drawn_point as usize];
        let normal = drawn_normal(mesh, &source);
        // A face without any area has no direction, but files need one.
        let has_direction = normal.length() > 0.5;
        normals.push(if has_direction { normal.to_array() } else { [0.0, 0.0, 1.0] });
    }
    normals
}

fn drawn_normal(mesh: &Mesh, source: &Source) -> Vec3 {
    if source.is_smooth {
        mesh.normals[source.point as usize]
    } else {
        mesh.face_normal(source.face as usize)
    }
}

/// Fills the list of drawn points.
pub fn fill_points(part: &Part, layout: &Layout, color_by: ColorBy, buffers: &mut Buffers) {
    let mesh = &part.mesh;
    let converter = part.placement.converter();
    let face_colors = face_colors(mesh, color_by);

    buffers.points.clear();
    buffers.points.reserve(layout.sources.len() * NUMBERS_PER_POINT);
    for source in &layout.sources {
        let index = source.point as usize;
        let position = converter.point_to_scene(mesh.positions[index]);
        let normal = converter.normal_to_scene(drawn_normal(mesh, source));
        let uv = match &mesh.uv_map {
            Some(uv_map) => uv_map.corner_positions[source.corner as usize],
            None => [0.0, 0.0],
        };
        let (mut color, shine) = match &face_colors {
            Some(colors) => (colors[source.face as usize], 0.2),
            None => (part.material.color, part.material.shine),
        };
        // Protected areas are drawn darker.
        const DARKEST_MASK: f32 = 0.62;
        let brightness = 1.0 - mesh.mask[index] * DARKEST_MASK;
        for channel in color.iter_mut() {
            *channel *= brightness;
        }
        buffers.points.extend_from_slice(&position.to_array());
        buffers.points.extend_from_slice(&normal.to_array());
        buffers.points.extend_from_slice(&uv);
        buffers.points.extend_from_slice(&color);
        buffers.points.push(shine);
    }
}

/// Fills the triangles of the selected faces.
pub fn fill_highlight(mesh: &Mesh, layout: &Layout, selected: Option<&[bool]>, buffers: &mut Buffers) {
    buffers.highlight.clear();
    let Some(selected) = selected else {
        return;
    };
    for face in 0..mesh.face_count() {
        if selected[face] {
            add_triangles(&layout.drawn_corners[mesh.corner_range(face)], &mut buffers.highlight);
        }
    }
}

/// Fills the lists that only change together with the layout.
pub fn fill_layout_lists(mesh: &Mesh, layout: &Layout, buffers: &mut Buffers) {
    buffers.triangles.clear();
    for face in 0..mesh.face_count() {
        add_triangles(&layout.drawn_corners[mesh.corner_range(face)], &mut buffers.triangles);
    }

    buffers.lines.clear();
    let mut drawn_numbers = vec![0u32; mesh.positions.len()];
    for (number, source) in layout.sources.iter().enumerate() {
        drawn_numbers[source.point as usize] = number as u32;
    }
    for (from, to) in mesh.edges() {
        buffers.lines.push(drawn_numbers[from as usize]);
        buffers.lines.push(drawn_numbers[to as usize]);
    }

    buffers.seams.clear();
    for (from, to) in seam_edges(mesh) {
        buffers.seams.push(drawn_numbers[from as usize]);
        buffers.seams.push(drawn_numbers[to as usize]);
    }
}

fn add_triangles(corners: &[u32], triangles: &mut Vec<u32>) {
    for index in 1..corners.len() - 1 {
        triangles.extend_from_slice(&[corners[0], corners[index], corners[index + 1]]);
    }
}

/// The edges where the surface is cut open to lie flat.
pub fn seam_edges(mesh: &Mesh) -> Vec<(u32, u32)> {
    let Some(uv_map) = &mesh.uv_map else {
        return Vec::new();
    };
    let faces_by_edge = mesh.faces_by_edge();
    let mut seams = Vec::new();
    for (edge, face) in &faces_by_edge {
        let Some(neighbour) = faces_by_edge.get(&(edge.1, edge.0)) else {
            continue;
        };
        // Each edge appears once in each direction, so keep only one of them.
        if edge.0 < edge.1 && uv_map.face_islands[*face] != uv_map.face_islands[*neighbour] {
            seams.push(*edge);
        }
    }
    seams
}

fn face_colors(mesh: &Mesh, color_by: ColorBy) -> Option<Vec<[f32; 3]>> {
    let count = mesh.face_count();
    match color_by {
        ColorBy::Material => None,
        ColorBy::Density => {
            let average = mesh.surface_area() / count.max(1) as f32;
            let color = |face: usize| {
                // Each doubling or halving of the face size is one step.
                let steps = (average / mesh.face_area(face).max(1e-12)).log2();
                blue_scale(0.5 + steps * 0.2)
            };
            Some((0..count).map(color).collect())
        }
        ColorBy::Quality => Some((0..count).map(|face| blue_scale(face_quality(mesh, face))).collect()),
        ColorBy::Islands => {
            let uv_map = mesh.uv_map.as_ref()?;
            Some(uv_map.face_islands.iter().map(|island| island_color(*island)).collect())
        }
        ColorBy::Stretch => {
            let uv_map = mesh.uv_map.as_ref()?;
            let stretch = unwrap::stretch_of_faces(mesh, uv_map);
            Some(stretch.iter().map(|amount| blue_scale((amount - 1.0) / 1.2)).collect())
        }
    }
}

/// 1 when every corner is a right angle, lower when the face is squashed.
pub fn face_quality(mesh: &Mesh, face: usize) -> f32 {
    let points = mesh.face(face);
    let count = points.len();
    let ideal_degrees = 180.0 * (count as f32 - 2.0) / count as f32;
    let mut worst: f32 = 0.0;
    for index in 0..count {
        let here = mesh.positions[points[index] as usize];
        let next = mesh.positions[points[(index + 1) % count] as usize];
        let previous = mesh.positions[points[(index + count - 1) % count] as usize];
        let cosine = (next - here).normalized().dot((previous - here).normalized());
        let angle = cosine.clamp(-1.0, 1.0).acos().to_degrees();
        worst = worst.max((angle - ideal_degrees).abs());
    }
    (1.0 - worst / 90.0).max(0.0)
}

/// Dark blue for 0, through mid blue, to near white for 1.
fn blue_scale(share: f32) -> [f32; 3] {
    let share = share.clamp(0.0, 1.0);
    let dark = vec3(0.08, 0.17, 0.29);
    let middle = vec3(0.24, 0.50, 0.75);
    let light = vec3(0.90, 0.95, 0.99);
    let color = if share < 0.5 { dark.toward(middle, share * 2.0) } else { middle.toward(light, share * 2.0 - 1.0) };
    color.to_array()
}

pub fn island_color(island: u32) -> [f32; 3] {
    const COLORS: [[f32; 3]; 8] = [
        [0.31, 0.56, 0.80],
        [0.74, 0.64, 0.38],
        [0.38, 0.63, 0.60],
        [0.70, 0.45, 0.43],
        [0.52, 0.52, 0.74],
        [0.55, 0.66, 0.42],
        [0.72, 0.50, 0.63],
        [0.56, 0.60, 0.65],
    ];
    COLORS[island as usize % COLORS.len()]
}

/// The flat view of the UV layout, drawn with the same code as the 3D view.
pub fn fill_uv_buffers(mesh: &Mesh, selected_island: Option<u32>, color_by: ColorBy, buffers: &mut Buffers) {
    buffers.points.clear();
    buffers.triangles.clear();
    buffers.lines.clear();
    buffers.highlight.clear();
    buffers.seams.clear();
    let Some(uv_map) = &mesh.uv_map else {
        return;
    };
    let shown_colors = if color_by == ColorBy::Stretch { ColorBy::Stretch } else { ColorBy::Islands };
    let colors = face_colors(mesh, shown_colors).unwrap_or_default();
    let faces_by_edge = mesh.faces_by_edge();
    let toward_viewer = vec3(0.0, 0.0, 1.0);

    for face in 0..mesh.face_count() {
        let island = uv_map.face_islands[face];
        let corners: Vec<u32> = mesh.corner_range(face).map(|corner| corner as u32).collect();
        for corner in mesh.corner_range(face) {
            let [u, v] = uv_map.corner_positions[corner];
            buffers.points.extend_from_slice(&[u, v, 0.0]);
            buffers.points.extend_from_slice(&toward_viewer.to_array());
            buffers.points.extend_from_slice(&[u, v]);
            buffers.points.extend_from_slice(&colors[face]);
            buffers.points.push(0.0);
        }
        add_triangles(&corners, &mut buffers.triangles);
        if selected_island == Some(island) {
            add_triangles(&corners, &mut buffers.highlight);
        }

        for index in 0..corners.len() {
            let next = (index + 1) % corners.len();
            let from = mesh.corners[corners[index] as usize];
            let to = mesh.corners[corners[next] as usize];
            let is_inside_island = match faces_by_edge.get(&(to, from)) {
                Some(neighbour) => uv_map.face_islands[*neighbour] == island,
                None => false,
            };
            let list = if is_inside_island { &mut buffers.lines } else { &mut buffers.seams };
            list.extend_from_slice(&[corners[index], corners[next]]);
        }
    }
}

/// Adds one coloured line to a list of drawn points.
pub fn add_line(points: &mut Vec<f32>, from: Vec3, to: Vec3, color: [f32; 3]) {
    for end in [from, to] {
        points.extend_from_slice(&end.to_array());
        points.extend_from_slice(&[0.0, 0.0, 1.0, 0.0, 0.0]);
        points.extend_from_slice(&color);
        points.push(0.0);
    }
}

/// A circle lying on the surface, showing the size of the brush.
pub fn add_circle(points: &mut Vec<f32>, center: Vec3, normal: Vec3, radius: f32, color: [f32; 3]) {
    const STEPS: usize = 64;
    let across = normal.any_perpendicular();
    let up = normal.cross(across);
    let place = |step: usize| {
        let angle = std::f32::consts::TAU * step as f32 / STEPS as f32;
        center + across * (radius * angle.cos()) + up * (radius * angle.sin())
    };
    for step in 0..STEPS {
        add_line(points, place(step), place(step + 1), color);
    }
}
