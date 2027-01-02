//! Reading and writing Ember Model documents.
//!
//! Documents are saved as .siri files. Older documents used the .ember
//! ending; both hold the same plain text, with one item per line:
//!   group Rivets         a group of parts, before the first part
//!   part Head            starts a new part
//!   in 0                 the part's group, where 0 is the first one above
//!   material r g b s     its colour and shine
//!   place x y z ...      position, rotation in degrees, scale
//!   v x y z              a point
//!   f 0 1 2 3            a face, using point numbers that start at 0
//!   t 2 u v u v u v u v  the island and flat position of the matching face
//!
//! For the formats of other 3D tools, see `exchange.rs`.

use crate::document::{Document, Material};
use crate::mesh::{Mesh, UvMap};
use crate::vector::{vec3, Placement};
use std::fmt::Write;

const FORMAT_VERSION: &str = "1";
/// Documents with groups get a higher number. Without it, an older Ember Model
/// would say that the file is broken instead of too new.
const FORMAT_VERSION_WITH_GROUPS: &str = "2";

/// A part that is still being read.
struct PartReader {
    name: String,
    mesh: Mesh,
    uv_map: UvMap,
    material: Material,
    placement: Placement,
    group_number: Option<usize>,
}

impl PartReader {
    fn new(name: &str) -> PartReader {
        PartReader {
            name: name.to_string(),
            mesh: Mesh::default(),
            uv_map: UvMap { corner_positions: Vec::new(), face_islands: Vec::new(), island_count: 0 },
            material: Document::new_material(),
            placement: Placement::default(),
            group_number: None,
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
        let group = self.group_number.and_then(|number| document.groups.get(number));
        document.parts[index].group_id = group.map(|group| group.id);
    }
}

pub fn read_ember(text: &str) -> Result<Document, String> {
    let mut lines = text.lines();
    let first_line = lines.next().unwrap_or("").trim();
    let is_known_version = [FORMAT_VERSION, FORMAT_VERSION_WITH_GROUPS]
        .iter()
        .any(|version| first_line == format!("ember {version}"));
    if !is_known_version {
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
        if kind == "group" {
            document.add_group(rest.trim());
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
    document.remove_empty_groups();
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
        "in" => {
            if numbers.len() != 1 {
                return Err("a part can only be in one group.".to_string());
            }
            part.group_number = Some(numbers[0] as usize);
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
    let version = if document.groups.is_empty() { FORMAT_VERSION } else { FORMAT_VERSION_WITH_GROUPS };
    let _ = writeln!(text, "ember {version}\nname {}", document.name);
    for group in &document.groups {
        let _ = writeln!(text, "group {}", group.name);
    }
    for part in &document.parts {
        let mesh = &part.mesh;
        let color = part.material.color;
        let position = part.placement.position;
        let rotation = part.placement.rotation_degrees;
        let scale = part.placement.scale;
        let _ = writeln!(text, "part {}", part.name);
        let group_number = document.groups.iter().position(|group| Some(group.id) == part.group_id);
        if let Some(number) = group_number {
            let _ = writeln!(text, "in {number}");
        }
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
