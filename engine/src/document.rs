//! The document: a named list of parts, plus undo.

use crate::mesh::Mesh;
use crate::vector::{vec3, Placement, Vec3};
use std::rc::Rc;

/// Older steps are dropped after this many, to keep memory use in check.
const MOST_UNDO_STEPS: usize = 40;

#[derive(Clone, Debug)]
pub struct Material {
    pub color: [f32; 3],
    /// 0 is dull clay, 1 is polished metal.
    pub shine: f32,
}

#[derive(Clone, Debug)]
pub struct Part {
    /// Stays the same for as long as the part exists.
    pub id: u32,
    pub name: String,
    /// Shared with the undo history, so an unchanged mesh is only stored once.
    pub mesh: Rc<Mesh>,
    pub placement: Placement,
    pub material: Material,
    pub is_visible: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Document {
    pub name: String,
    pub parts: Vec<Part>,
    pub active_part: usize,
    pub next_part_id: u32,
}

impl Document {
    pub fn add_part(&mut self, name: &str, mesh: Mesh) -> usize {
        self.next_part_id += 1;
        self.parts.push(Part {
            id: self.next_part_id,
            name: name.to_string(),
            mesh: Rc::new(mesh),
            placement: Placement::default(),
            material: Material { color: [0.62, 0.63, 0.64], shine: 0.25 },
            is_visible: true,
        });
        self.active_part = self.parts.len() - 1;
        self.active_part
    }

    pub fn active(&self) -> Option<&Part> {
        self.parts.get(self.active_part)
    }

    pub fn active_mut(&mut self) -> Option<&mut Part> {
        self.parts.get_mut(self.active_part)
    }

    /// Picks a name that is not in use, such as "Box 2".
    pub fn unused_name(&self, wanted: &str) -> String {
        let is_taken = |name: &str| self.parts.iter().any(|part| part.name == name);
        if !is_taken(wanted) {
            return wanted.to_string();
        }
        let mut number = 2;
        loop {
            let name = format!("{wanted} {number}");
            if !is_taken(&name) {
                return name;
            }
            number += 1;
        }
    }

    /// The box around every visible part.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut low = vec3(f32::MAX, f32::MAX, f32::MAX);
        let mut high = vec3(f32::MIN, f32::MIN, f32::MIN);
        for part in &self.parts {
            if !part.is_visible {
                continue;
            }
            let (part_low, part_high) = part.scene_bounds();
            low = low.min(part_low);
            high = high.max(part_high);
        }
        if low.x > high.x {
            return (vec3(-1.0, -1.0, -1.0), vec3(1.0, 1.0, 1.0));
        }
        (low, high)
    }
}

impl Part {
    pub fn scene_bounds(&self) -> (Vec3, Vec3) {
        let converter = self.placement.converter();
        let mut low = vec3(f32::MAX, f32::MAX, f32::MAX);
        let mut high = vec3(f32::MIN, f32::MIN, f32::MIN);
        for position in &self.mesh.positions {
            let point = converter.point_to_scene(*position);
            low = low.min(point);
            high = high.max(point);
        }
        (low, high)
    }
}

/// One thing the user did, with the document as it was before.
struct Step {
    name: String,
    before: Document,
}

#[derive(Default)]
pub struct History {
    done: Vec<Step>,
    undone: Vec<Step>,
    /// Goes up with every edit, undo and redo. The apps compare it with the
    /// number from the last save to tell whether there is anything to save.
    pub edit_count: u32,
}

impl History {
    /// Call this just before changing the document.
    pub fn record(&mut self, name: &str, document: &Document) {
        self.edit_count += 1;
        self.undone.clear();
        self.done.push(Step { name: name.to_string(), before: document.clone() });
        if self.done.len() > MOST_UNDO_STEPS {
            self.done.remove(0);
        }
    }

    pub fn undo(&mut self, document: &mut Document) -> Option<String> {
        let step = self.done.pop()?;
        self.edit_count += 1;
        let after = std::mem::replace(document, step.before);
        self.undone.push(Step { name: step.name.clone(), before: after });
        Some(step.name)
    }

    pub fn redo(&mut self, document: &mut Document) -> Option<String> {
        let step = self.undone.pop()?;
        self.edit_count += 1;
        let before = std::mem::replace(document, step.before);
        self.done.push(Step { name: step.name.clone(), before });
        Some(step.name)
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// The names of the latest steps, newest first.
    pub fn recent_names(&self, count: usize) -> Vec<&str> {
        self.done.iter().rev().take(count).map(|step| step.name.as_str()).collect()
    }
}
