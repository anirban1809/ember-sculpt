//! Reading and writing files.
//!
//! Documents are saved as .siri files. Older documents used the .ember
//! ending; both hold the same plain text, with one item per line:
//!   part Head            starts a new part
//!   material r g b s     its colour and shine
//!   place x y z ...      position, rotation in degrees, scale
//!   v x y z              a point
//!   f 0 1 2 3            a face, using point numbers that start at 0
//!   t 2 u v u v u v u v  the island and flat position of the matching face
//!
//! OBJ is the common format most 3D tools can read.

use crate::document::{Document, Material};
use crate::mesh::{Mesh, UvMap};
use crate::vector::{vec3, Placement};
use std::fmt::Write;

const FORMAT_VERSION: &str = "1";

/// A part that is still being read.
struct PartReader {
    name: String,
    mesh: Mesh,
    uv_map: UvMap,
    material: Material,
    placement: Placement,
}

impl PartReader {
    fn new(name: &str) -> PartReader {
        PartReader {
            name: name.to_string(),
            mesh: Mesh::default(),
            uv_map: UvMap { corner_positions: Vec::new(), face_islands: Vec::new(), island_count: 0 },
            material: Material { color: [0.62, 0.63, 0.64], shine: 0.25 },
            placement: Placement::default(),
        }
    }

    fn add_to(self, document: &mut Document) {
        if self.mesh.face_count() == 0 {
            return;
        }
        let mut mesh = self.mesh.finish();
        // Only keep the UV map if every face has one.
        let has_full_uv_map = self.uv_map.corner_positions.len() == mesh.corners.len()
            && self.uv_map.face_islands.len() == mesh.face_count();
        if has_full_uv_map {
            mesh.uv_map = Some(self.uv_map);
        }
        let index = document.add_part(&self.name, mesh);
        document.parts[index].material = self.material;
        document.parts[index].placement = self.placement;
    }
}

pub fn read_ember(text: &str) -> Result<Document, String> {
    let mut lines = text.lines();
    let first_line = lines.next().unwrap_or("").trim();
    if first_line != format!("ember {FORMAT_VERSION}") {
        return Err("This is not an Ember Model file, or it was made by a newer version.".to_string());
    }

    let mut document = Document { name: "Untitled".to_string(), ..Document::default() };
    let mut current: Option<PartReader> = None;
    for (index, line) in lines.enumerate() {
        // The first line was already read, and people count lines from 1.
        let line_number = index + 2;
        let (kind, rest) = line.split_once(' ').unwrap_or((line, ""));
        if kind.is_empty() {
            continue;
        }
        if kind == "name" {
            document.name = rest.trim().to_string();
            continue;
        }
        if kind == "part" {
            if let Some(finished) = current.take() {
                finished.add_to(&mut document);
            }
            current = Some(PartReader::new(rest.trim()));
            continue;
        }
        let Some(part) = current.as_mut() else {
            return Err(format!("Line {line_number} comes before the first part."));
        };
        let numbers = read_numbers(rest).ok_or(format!("Line {line_number} has a number that can't be read."))?;
        read_part_line(part, kind, &numbers).map_err(|problem| format!("Line {line_number}: {problem}"))?;
    }
    if let Some(finished) = current.take() {
        finished.add_to(&mut document);
    }
    document.active_part = 0;
    Ok(document)
}

fn read_part_line(part: &mut PartReader, kind: &str, numbers: &[f32]) -> Result<(), String> {
    match kind {
        "v" => {
            if numbers.len() != 3 {
                return Err("a point needs three numbers.".to_string());
            }
            part.mesh.add_point(vec3(numbers[0], numbers[1], numbers[2]));
        }
        "f" => {
            let points: Vec<u32> = numbers.iter().map(|number| *number as u32).collect();
            add_checked_face(&mut part.mesh, &points)?;
        }
        "t" => {
            if numbers.len() < 7 || numbers.len() % 2 == 0 {
                return Err("a flat face needs an island number and two numbers per point.".to_string());
            }
            let island = numbers[0] as u32;
            part.uv_map.face_islands.push(island);
            part.uv_map.island_count = part.uv_map.island_count.max(island as usize + 1);
            for pair in numbers[1..].chunks(2) {
                part.uv_map.corner_positions.push([pair[0], pair[1]]);
            }
        }
        "material" => {
            if numbers.len() != 4 {
                return Err("a material needs four numbers.".to_string());
            }
            part.material = Material { color: [numbers[0], numbers[1], numbers[2]], shine: numbers[3] };
        }
        "place" => {
            if numbers.len() != 9 {
                return Err("a placement needs nine numbers.".to_string());
            }
            part.placement = Placement {
                position: vec3(numbers[0], numbers[1], numbers[2]),
                rotation_degrees: vec3(numbers[3], numbers[4], numbers[5]),
                scale: vec3(numbers[6], numbers[7], numbers[8]),
            };
        }
        _ => return Err(format!("\"{kind}\" is not something this version knows.")),
    }
    Ok(())
}

/// Broken files can point at things that don't exist, so check before adding.
fn add_checked_face(mesh: &mut Mesh, points: &[u32]) -> Result<(), String> {
    if points.len() < 3 {
        return Err("a face needs at least three points.".to_string());
    }
    for point in points {
        if *point as usize >= mesh.positions.len() {
            return Err(format!("a face uses point {point}, which doesn't exist."));
        }
    }
    mesh.add_face(points);
    Ok(())
}

fn read_numbers(text: &str) -> Option<Vec<f32>> {
    let mut numbers = Vec::new();
    for word in text.split_whitespace() {
        let number: f32 = word.parse().ok()?;
        if !number.is_finite() {
            return None;
        }
        numbers.push(number);
    }
    Some(numbers)
}

pub fn write_ember(document: &Document) -> String {
    let mut text = String::new();
    // Writing into a String cannot fail, so the results below are ignored.
    let _ = writeln!(text, "ember {FORMAT_VERSION}\nname {}", document.name);
    for part in &document.parts {
        let mesh = &part.mesh;
        let color = part.material.color;
        let position = part.placement.position;
        let rotation = part.placement.rotation_degrees;
        let scale = part.placement.scale;
        let _ = writeln!(text, "part {}", part.name);
        let _ = writeln!(text, "material {} {} {} {}", color[0], color[1], color[2], part.material.shine);
        let _ = writeln!(
            text,
            "place {} {} {} {} {} {} {} {} {}",
            position.x, position.y, position.z, rotation.x, rotation.y, rotation.z, scale.x, scale.y, scale.z
        );
        for point in &mesh.positions {
            let _ = writeln!(text, "v {} {} {}", point.x, point.y, point.z);
        }
        for face in 0..mesh.face_count() {
            text.push('f');
            for point in mesh.face(face) {
                let _ = write!(text, " {point}");
            }
            text.push('\n');
            if let Some(uv_map) = &mesh.uv_map {
                let _ = write!(text, "t {}", uv_map.face_islands[face]);
                for corner in mesh.corner_range(face) {
                    let [u, v] = uv_map.corner_positions[corner];
                    let _ = write!(text, " {u} {v}");
                }
                text.push('\n');
            }
        }
    }
    text
}

pub fn read_obj(text: &str, name: &str) -> Result<Document, String> {
    let mut document = Document { name: name.to_string(), ..Document::default() };
    // OBJ numbers its points across the whole file, not per part. Each part
    // starts with all of them, and the unused ones are dropped at the end.
    let mut points = Mesh::default();
    let mut parts: Vec<(String, Vec<Vec<u32>>)> = Vec::new();

    for (index, line) in text.lines().enumerate() {
        let line_number = index + 1;
        let (kind, rest) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        match kind {
            "v" => {
                let numbers = read_numbers(rest).ok_or(format!("Line {line_number} has a number that can't be read."))?;
                if numbers.len() < 3 {
                    return Err(format!("Line {line_number}: a point needs three numbers."));
                }
                // OBJ files usually have Y pointing up. Ember Model uses Z.
                points.add_point(vec3(numbers[0], -numbers[2], numbers[1]));
            }
            "o" | "g" => parts.push((rest.trim().to_string(), Vec::new())),
            "f" => {
                let face = read_obj_face(rest, points.positions.len())
                    .ok_or(format!("Line {line_number} has a face that can't be read."))?;
                if parts.is_empty() {
                    parts.push((name.to_string(), Vec::new()));
                }
                let last = parts.len() - 1;
                parts[last].1.push(face);
            }
            // Materials and other extras are not used yet.
            _ => {}
        }
    }

    for (part_name, faces) in parts {
        if faces.is_empty() {
            continue;
        }
        let mut mesh = Mesh::from_points(points.positions.clone());
        for face in faces {
            mesh.add_face(&face);
        }
        let part_name = document.unused_name(&part_name);
        document.add_part(&part_name, mesh.without_unused_points());
    }
    if document.parts.is_empty() {
        return Err("There are no faces in this OBJ file.".to_string());
    }
    document.active_part = 0;
    Ok(document)
}

/// Reads a face such as "1/1/1 2/2/1 3/3/1" and keeps only the point numbers.
fn read_obj_face(text: &str, point_count: usize) -> Option<Vec<u32>> {
    let mut points = Vec::new();
    for word in text.split_whitespace() {
        let number: i64 = word.split('/').next()?.parse().ok()?;
        // Negative numbers count back from the latest point.
        let index = if number < 0 { point_count as i64 + number } else { number - 1 };
        if index < 0 || index >= point_count as i64 {
            return None;
        }
        points.push(index as u32);
    }
    if points.len() < 3 {
        return None;
    }
    Some(points)
}

pub fn write_obj(document: &Document) -> String {
    let mut text = String::from("# Made with Ember Model\n");
    let mut points_so_far = 1;
    let mut flat_points_so_far = 1;
    for part in &document.parts {
        let mesh = &part.mesh;
        let converter = part.placement.converter();
        let _ = writeln!(text, "o {}", part.name);
        for position in &mesh.positions {
            let point = converter.point_to_scene(*position);
            let _ = writeln!(text, "v {} {} {}", point.x, point.z, -point.y);
        }
        if let Some(uv_map) = &mesh.uv_map {
            for [u, v] in &uv_map.corner_positions {
                let _ = writeln!(text, "vt {u} {v}");
            }
        }
        for face in 0..mesh.face_count() {
            text.push('f');
            for corner in mesh.corner_range(face) {
                let point = mesh.corners[corner] as usize + points_so_far;
                if mesh.uv_map.is_some() {
                    let _ = write!(text, " {point}/{}", corner + flat_points_so_far);
                } else {
                    let _ = write!(text, " {point}");
                }
            }
            text.push('\n');
        }
        points_so_far += mesh.positions.len();
        if mesh.uv_map.is_some() {
            flat_points_so_far += mesh.corners.len();
        }
    }
    text
}
