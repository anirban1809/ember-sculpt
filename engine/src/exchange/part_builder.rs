//! Builds a part from the loose faces that an imported file gives.

use crate::document::{Document, Material};
use crate::mesh::Mesh;
use crate::unwrap;
use crate::vector::Vec3;
use std::collections::HashMap;

/// One corner of a face, already in scene space.
#[derive(Clone, Copy)]
pub struct Corner {
    pub position: Vec3,
    /// The place on the flat UV layout, with V pointing up.
    pub uv: Option<[f32; 2]>,
}

pub struct PartBuilder {
    mesh: Mesh,
    /// The number of the point at each position.
    ///
    /// Most formats repeat a point for every face that uses it. The modelling
    /// tools need faces that share their points, so equal positions are joined.
    numbers: HashMap<[u32; 3], u32>,
    corner_uvs: Vec<[f32; 2]>,
    has_every_uv: bool,
}

impl PartBuilder {
    pub fn new() -> PartBuilder {
        PartBuilder {
            mesh: Mesh::default(),
            numbers: HashMap::new(),
            corner_uvs: Vec::new(),
            has_every_uv: true,
        }
    }

    pub fn add_face(&mut self, corners: &[Corner]) -> Result<(), String> {
        let mut points: Vec<u32> = Vec::with_capacity(corners.len());
        let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(corners.len());
        for corner in corners {
            let number = self.number_of_point(corner.position)?;
            // Joining points can squash a very thin face, so skip repeats.
            if points.contains(&number) {
                continue;
            }
            points.push(number);
            match corner.uv {
                Some(uv) if uv[0].is_finite() && uv[1].is_finite() => uvs.push(uv),
                _ => {
                    self.has_every_uv = false;
                    uvs.push([0.0, 0.0]);
                }
            }
        }
        if points.len() >= 3 {
            self.mesh.add_face(&points);
            self.corner_uvs.extend_from_slice(&uvs);
        }
        Ok(())
    }

    fn number_of_point(&mut self, position: Vec3) -> Result<u32, String> {
        let numbers = position.to_array();
        if !numbers.iter().all(|number| number.is_finite()) {
            return Err("it has a point without a proper position.".to_string());
        }
        // Adding zero turns -0 into 0, which would otherwise not match.
        let key = numbers.map(|number| (number + 0.0).to_bits());
        if let Some(number) = self.numbers.get(&key) {
            return Ok(*number);
        }
        let number = self.mesh.add_point(position);
        self.numbers.insert(key, number);
        Ok(number)
    }

    /// Adds the part to the document, unless it has no faces.
    pub fn finish(self, document: &mut Document, name: &str, material: Material) {
        if self.mesh.face_count() == 0 {
            return;
        }
        // Skipped faces can leave points behind that nothing uses.
        let mut mesh = self.mesh.without_unused_points();
        if self.has_every_uv {
            mesh.uv_map = Some(unwrap::find_islands(&mesh, self.corner_uvs));
        }
        let index = document.add_part(&tidy_name(name), mesh);
        document.parts[index].material = material;
    }
}

/// Returns the first real name. The libraries make up names such as
/// "<STL_BINARY>" for things that have none, and those are skipped.
pub fn first_real_name<'a>(names: &[&'a str], file_name: &'a str) -> &'a str {
    for name in names {
        let is_made_up = name.starts_with('<') && name.ends_with('>');
        if !name.is_empty() && !is_made_up {
            return name;
        }
    }
    file_name
}

/// Part names must fit on one line, because that is how .siri files store them.
fn tidy_name(name: &str) -> String {
    let one_line: String = name.chars().map(|letter| if letter.is_control() { ' ' } else { letter }).collect();
    let trimmed = one_line.trim();
    if trimmed.is_empty() {
        return "Imported".to_string();
    }
    trimmed.to_string()
}
