//! Flattens a mesh into UV islands so a texture can be painted on it.
//!
//! 1. Group faces that point in roughly the same direction into islands.
//! 2. Flatten each island and let it spread until its edges keep their length.
//! 3. Pack all islands into one square.

use crate::mesh::{Mesh, UvMap};
use crate::vector::Vec3;
use std::collections::{HashMap, VecDeque};

const NO_ISLAND: u32 = u32::MAX;
const SPREAD_PASSES: usize = 120;

/// One island before packing.
struct Island {
    faces: Vec<usize>,
    /// The flat position of each mesh point used by this island.
    flat_points: HashMap<u32, [f32; 2]>,
    width: f32,
    height: f32,
}

/// `angle_limit_degrees` decides how far faces may lean away from the middle
/// of their island. Small angles give more islands with less stretch.
/// `margin` is the gap between islands, as a share of the whole square.
pub fn unwrap(mesh: &Mesh, angle_limit_degrees: f32, margin: f32) -> UvMap {
    let mut face_islands = group_faces(mesh, angle_limit_degrees);
    join_small_islands(mesh, &mut face_islands);
    let island_count = renumber(&mut face_islands);

    let mut faces_of_islands: Vec<Vec<usize>> = vec![Vec::new(); island_count];
    for (face, island) in face_islands.iter().enumerate() {
        faces_of_islands[*island as usize].push(face);
    }
    let mut islands = Vec::new();
    for faces in faces_of_islands {
        islands.push(flatten(mesh, faces));
    }

    let (scale, offsets) = pack(&islands, margin);
    let mut corner_positions = vec![[0.0; 2]; mesh.corners.len()];
    for (island, offset) in islands.iter().zip(&offsets) {
        for face in &island.faces {
            for corner in mesh.corner_range(*face) {
                let flat = island.flat_points[&mesh.corners[corner]];
                corner_positions[corner] = [flat[0] * scale + offset[0], flat[1] * scale + offset[1]];
            }
        }
    }
    UvMap { corner_positions, face_islands, island_count }
}

/// Makes a UV map from flat positions that came from a file. Files don't say
/// which faces form an island, so look for faces that are joined on the layout.
pub fn find_islands(mesh: &Mesh, corner_positions: Vec<[f32; 2]>) -> UvMap {
    const NOT_FOUND_YET: u32 = u32::MAX;
    let flat_position = |face: usize, point: u32| {
        let corner = mesh.corner_range(face).find(|corner| mesh.corners[*corner] == point);
        corner.map(|corner| corner_positions[corner])
    };
    let faces_by_edge = mesh.faces_by_edge();
    let mut face_islands = vec![NOT_FOUND_YET; mesh.face_count()];
    for first_face in 0..mesh.face_count() {
        if face_islands[first_face] != NOT_FOUND_YET {
            continue;
        }
        // Face numbers are all different, so they can name islands for now.
        let island = first_face as u32;
        face_islands[first_face] = island;
        let mut waiting = vec![first_face];
        while let Some(face) = waiting.pop() {
            let points = mesh.face(face);
            for index in 0..points.len() {
                let from = points[index];
                let to = points[(index + 1) % points.len()];
                let Some(neighbour) = faces_by_edge.get(&(to, from)) else {
                    continue;
                };
                let is_joined = flat_position(face, from) == flat_position(*neighbour, from)
                    && flat_position(face, to) == flat_position(*neighbour, to);
                if is_joined && face_islands[*neighbour] == NOT_FOUND_YET {
                    face_islands[*neighbour] = island;
                    waiting.push(*neighbour);
                }
            }
        }
    }
    let island_count = renumber(&mut face_islands);
    UvMap { corner_positions, face_islands, island_count }
}

/// Lists the faces that share an edge with each face.
fn face_neighbours(mesh: &Mesh) -> Vec<Vec<usize>> {
    let faces_by_edge = mesh.faces_by_edge();
    let mut neighbours = Vec::with_capacity(mesh.face_count());
    for face in 0..mesh.face_count() {
        let points = mesh.face(face);
        let mut around = Vec::new();
        for index in 0..points.len() {
            let from = points[index];
            let to = points[(index + 1) % points.len()];
            if let Some(neighbour) = faces_by_edge.get(&(to, from)) {
                around.push(*neighbour);
            }
        }
        neighbours.push(around);
    }
    neighbours
}

fn group_faces(mesh: &Mesh, angle_limit_degrees: f32) -> Vec<u32> {
    let neighbours = face_neighbours(mesh);
    let smallest_match = angle_limit_degrees.to_radians().cos();
    let mut islands = vec![NO_ISLAND; mesh.face_count()];

    // Start with the biggest faces, because they are the most reliable guides.
    let mut starting_order: Vec<usize> = (0..mesh.face_count()).collect();
    starting_order.sort_by(|a, b| mesh.face_area(*b).total_cmp(&mesh.face_area(*a)));

    let mut next_island = 0;
    for start in starting_order {
        if islands[start] != NO_ISLAND {
            continue;
        }
        let mut direction_sum = mesh.face_direction(start);
        let mut waiting = VecDeque::from([start]);
        islands[start] = next_island;
        while let Some(face) = waiting.pop_front() {
            for neighbour in &neighbours[face] {
                if islands[*neighbour] != NO_ISLAND {
                    continue;
                }
                let matches = mesh.face_normal(*neighbour).dot(direction_sum.normalized());
                if matches < smallest_match {
                    continue;
                }
                islands[*neighbour] = next_island;
                direction_sum = direction_sum + mesh.face_direction(*neighbour);
                waiting.push_back(*neighbour);
            }
        }
        next_island += 1;
    }
    islands
}

/// Joins tiny islands to the neighbour they share the longest border with.
fn join_small_islands(mesh: &Mesh, islands: &mut [u32]) {
    const PASSES: usize = 4;
    // So few faces can't fold over badly, so they may join any neighbour.
    const TINY_SIZE: usize = 3;
    let small_size = (mesh.face_count() / 60).max(4);
    let neighbours = face_neighbours(mesh);

    for _ in 0..PASSES {
        let mut sizes: HashMap<u32, usize> = HashMap::new();
        let mut directions: HashMap<u32, Vec3> = HashMap::new();
        for face in 0..mesh.face_count() {
            *sizes.entry(islands[face]).or_insert(0) += 1;
            let direction = directions.entry(islands[face]).or_insert(Vec3::ZERO);
            *direction = *direction + mesh.face_direction(face);
        }

        let mut shared_borders: HashMap<(u32, u32), usize> = HashMap::new();
        for face in 0..mesh.face_count() {
            for neighbour in &neighbours[face] {
                let pair = (islands[face], islands[*neighbour]);
                if pair.0 != pair.1 && sizes[&pair.0] < small_size {
                    *shared_borders.entry(pair).or_insert(0) += 1;
                }
            }
        }

        let mut best_hosts: HashMap<u32, (usize, u32)> = HashMap::new();
        for ((island, host), length) in shared_borders {
            // Facing opposite ways, the two would overlap when flattened.
            let faces_same_way = directions[&island].dot(directions[&host]) > 0.0;
            let is_bigger = sizes[&host] > sizes[&island];
            let is_tiny = sizes[&island] <= TINY_SIZE;
            if !is_bigger || !(faces_same_way || is_tiny) {
                continue;
            }
            let best = best_hosts.entry(island).or_insert((length, host));
            if (length, host) > *best {
                *best = (length, host);
            }
        }
        if best_hosts.is_empty() {
            return;
        }
        for island in islands.iter_mut() {
            if let Some((_, host)) = best_hosts.get(island) {
                *island = *host;
            }
        }
    }
}

/// Gives the islands the numbers 0, 1, 2 and so on, largest first.
fn renumber(islands: &mut [u32]) -> usize {
    let mut sizes: HashMap<u32, usize> = HashMap::new();
    for island in islands.iter() {
        *sizes.entry(*island).or_insert(0) += 1;
    }
    let mut order: Vec<(usize, u32)> = sizes.into_iter().map(|(island, size)| (size, island)).collect();
    order.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut new_numbers = HashMap::new();
    for (number, (_, island)) in order.iter().enumerate() {
        new_numbers.insert(*island, number as u32);
    }
    for island in islands.iter_mut() {
        *island = new_numbers[island];
    }
    order.len()
}

fn flatten(mesh: &Mesh, faces: Vec<usize>) -> Island {
    let mut direction = Vec3::ZERO;
    for face in &faces {
        direction = direction + mesh.face_direction(*face);
    }
    let direction = direction.normalized();
    let across = direction.any_perpendicular();
    let up = direction.cross(across);

    let mut points: Vec<u32> = Vec::new();
    let mut places: HashMap<u32, usize> = HashMap::new();
    let mut flat: Vec<[f32; 2]> = Vec::new();
    for face in &faces {
        for point in mesh.face(*face) {
            if places.contains_key(point) {
                continue;
            }
            places.insert(*point, points.len());
            points.push(*point);
            let position = mesh.positions[*point as usize];
            flat.push([position.dot(across), position.dot(up)]);
        }
    }

    let links = length_links(mesh, &faces, &places);
    spread(&mut flat, &links);
    turn_to_smallest_box(&mut flat);

    let mut width: f32 = 0.0;
    let mut height: f32 = 0.0;
    let mut flat_points = HashMap::with_capacity(points.len());
    for (point, position) in points.iter().zip(&flat) {
        width = width.max(position[0]);
        height = height.max(position[1]);
        flat_points.insert(*point, *position);
    }
    Island { faces, flat_points, width, height }
}

/// For each point, the other points in its faces and the real distance to them.
/// Diagonals count too, which stops square faces from leaning over.
fn length_links(mesh: &Mesh, faces: &[usize], places: &HashMap<u32, usize>) -> Vec<Vec<(usize, f32)>> {
    let mut links: Vec<Vec<(usize, f32)>> = vec![Vec::new(); places.len()];
    for face in faces {
        let points = mesh.face(*face);
        for from in points {
            for to in points {
                if from == to {
                    continue;
                }
                let length = (mesh.positions[*from as usize] - mesh.positions[*to as usize]).length();
                links[places[from]].push((places[to], length));
            }
        }
    }
    links
}

/// Moves the points a little at a time until distances match the real mesh.
fn spread(flat: &mut [[f32; 2]], links: &[Vec<(usize, f32)>]) {
    for _ in 0..SPREAD_PASSES {
        let before = flat.to_owned();
        for (point, linked) in links.iter().enumerate() {
            if linked.is_empty() {
                continue;
            }
            let here = before[point];
            let mut sum = [0.0f32; 2];
            for (other, wanted_length) in linked {
                let there = before[*other];
                let away = [here[0] - there[0], here[1] - there[1]];
                let length = (away[0] * away[0] + away[1] * away[1]).sqrt().max(1e-6);
                sum[0] += there[0] + away[0] / length * wanted_length;
                sum[1] += there[1] + away[1] / length * wanted_length;
            }
            let count = linked.len() as f32;
            flat[point] = [sum[0] / count, sum[1] / count];
        }
    }
}

/// Turns the island so it fits in the smallest upright box, starting at 0, 0.
fn turn_to_smallest_box(flat: &mut [[f32; 2]]) {
    const ANGLES_TO_TRY: usize = 30;
    let mut best_angle = 0.0;
    let mut best_area = f32::MAX;
    for step in 0..ANGLES_TO_TRY {
        let angle = (step as f32 / ANGLES_TO_TRY as f32) * std::f32::consts::FRAC_PI_2;
        let (low, high) = turned_box(flat, angle);
        let area = (high[0] - low[0]) * (high[1] - low[1]);
        if area < best_area {
            best_area = area;
            best_angle = angle;
        }
    }
    // Standing islands upright fills the rows of the packing better.
    let (low, high) = turned_box(flat, best_angle);
    if high[0] - low[0] > high[1] - low[1] {
        best_angle += std::f32::consts::FRAC_PI_2;
    }
    let (low, _) = turned_box(flat, best_angle);
    for position in flat.iter_mut() {
        let turned = turn(*position, best_angle);
        *position = [turned[0] - low[0], turned[1] - low[1]];
    }
}

fn turn(position: [f32; 2], angle: f32) -> [f32; 2] {
    let (sine, cosine) = angle.sin_cos();
    [position[0] * cosine - position[1] * sine, position[0] * sine + position[1] * cosine]
}

fn turned_box(flat: &[[f32; 2]], angle: f32) -> ([f32; 2], [f32; 2]) {
    let mut low = [f32::MAX; 2];
    let mut high = [f32::MIN; 2];
    for position in flat {
        let turned = turn(*position, angle);
        for side in 0..2 {
            low[side] = low[side].min(turned[side]);
            high[side] = high[side].max(turned[side]);
        }
    }
    (low, high)
}

/// Finds the largest scale at which all islands fit in the square.
fn pack(islands: &[Island], margin: f32) -> (f32, Vec<[f32; 2]>) {
    const SEARCH_STEPS: usize = 40;
    let mut tallest_first: Vec<usize> = (0..islands.len()).collect();
    tallest_first.sort_by(|a, b| islands[*b].height.total_cmp(&islands[*a].height));

    let mut total_area = 0.0;
    for island in islands {
        total_area += island.width * island.height;
    }
    let mut too_big = 2.0 / total_area.max(1e-9).sqrt();
    let mut fits = 0.0;
    let mut best_offsets = vec![[0.0; 2]; islands.len()];
    for _ in 0..SEARCH_STEPS {
        let scale = (fits + too_big) * 0.5;
        match place_in_rows(islands, &tallest_first, scale, margin) {
            Some(offsets) => {
                fits = scale;
                best_offsets = offsets;
            }
            None => too_big = scale,
        }
    }
    (fits, best_offsets)
}

fn place_in_rows(islands: &[Island], order: &[usize], scale: f32, margin: f32) -> Option<Vec<[f32; 2]>> {
    let mut offsets = vec![[0.0; 2]; islands.len()];
    let mut across = margin;
    let mut row_bottom = margin;
    let mut row_height: f32 = 0.0;
    for number in order {
        let width = islands[*number].width * scale;
        let height = islands[*number].height * scale;
        if across + width + margin > 1.0 {
            row_bottom += row_height + margin;
            across = margin;
            row_height = 0.0;
        }
        let is_too_wide = across + width + margin > 1.0;
        let is_too_high = row_bottom + height + margin > 1.0;
        if is_too_wide || is_too_high {
            return None;
        }
        offsets[*number] = [across, row_bottom];
        across += width + margin;
        row_height = row_height.max(height);
    }
    Some(offsets)
}

/// The area of a face in the flat layout.
pub fn flat_area(mesh: &Mesh, uv_map: &UvMap, face: usize) -> f32 {
    let positions = &uv_map.corner_positions[mesh.corner_range(face)];
    let mut sum = 0.0;
    for index in 0..positions.len() {
        let here = positions[index];
        let next = positions[(index + 1) % positions.len()];
        sum += here[0] * next[1] - next[0] * here[1];
    }
    sum * 0.5
}

/// How stretched each face is. 1 means its size matches the average.
/// 2 means it is twice as big or twice as small as it should be.
pub fn stretch_of_faces(mesh: &Mesh, uv_map: &UvMap) -> Vec<f32> {
    const MOST_STRETCH: f32 = 10.0;
    let mut flat_total = 0.0;
    for face in 0..mesh.face_count() {
        flat_total += flat_area(mesh, uv_map, face).abs();
    }
    let average = flat_total / mesh.surface_area().max(1e-12);
    let mut stretch = Vec::with_capacity(mesh.face_count());
    for face in 0..mesh.face_count() {
        let expected = mesh.face_area(face) * average;
        let ratio = (flat_area(mesh, uv_map, face).abs() / expected.max(1e-12)).max(1e-6);
        stretch.push(ratio.max(1.0 / ratio).min(MOST_STRETCH));
    }
    stretch
}
