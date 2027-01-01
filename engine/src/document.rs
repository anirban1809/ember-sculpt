//! The document: a named list of parts, plus undo.

use crate::mesh::Mesh;
use crate::vector::{vec3, Placement, Vec3};
use std::collections::{HashMap, HashSet};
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
    /// The group this part is listed in, if any.
    pub group_id: Option<u32>,
}

/// A named set of parts. It only keeps the list of parts tidy, so it has no
/// position of its own. A group without parts is removed.
#[derive(Clone, Debug)]
pub struct Group {
    /// Stays the same for as long as the group exists.
    pub id: u32,
    pub name: String,
}

#[derive(Clone, Debug, Default)]
pub struct Document {
    pub name: String,
    pub parts: Vec<Part>,
    pub active_part: usize,
    pub next_part_id: u32,
    pub groups: Vec<Group>,
    pub next_group_id: u32,
}

impl Document {
    /// What a part looks like until someone changes it.
    pub fn new_material() -> Material {
        Material { color: [0.62, 0.63, 0.64], shine: 0.25 }
    }

    /// Moves all the parts and groups of another document into this one. Names
    /// that are already in use get a number.
    pub fn take_parts(&mut self, other: Document) {
        // The other document counted its groups separately, so they get new ids.
        let mut new_group_ids: HashMap<u32, u32> = HashMap::new();
        for group in &other.groups {
            let name = self.unused_group_name(&group.name);
            new_group_ids.insert(group.id, self.add_group(&name));
        }
        for part in other.parts {
            self.next_part_id += 1;
            let name = self.unused_name(&part.name);
            let group_id = part.group_id.and_then(|old_id| new_group_ids.get(&old_id).copied());
            self.parts.push(Part { id: self.next_part_id, name, group_id, ..part });
            self.active_part = self.parts.len() - 1;
        }
    }

    pub fn add_part(&mut self, name: &str, mesh: Mesh) -> usize {
        self.next_part_id += 1;
        self.parts.push(Part {
            id: self.next_part_id,
            name: name.to_string(),
            mesh: Rc::new(mesh),
            placement: Placement::default(),
            material: Document::new_material(),
            is_visible: true,
            group_id: None,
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

    /// Picks a part name that is not in use, such as "Box 2".
    pub fn unused_name(&self, wanted: &str) -> String {
        let taken = self.parts.iter().map(|part| part.name.as_str()).collect();
        name_outside(&taken, wanted)
    }

    /// Picks a group name that is not in use, such as "Group 2".
    pub fn unused_group_name(&self, wanted: &str) -> String {
        let taken = self.groups.iter().map(|group| group.name.as_str()).collect();
        name_outside(&taken, wanted)
    }

    /// Adds an empty group and returns its id.
    pub fn add_group(&mut self, name: &str) -> u32 {
        self.next_group_id += 1;
        self.groups.push(Group { id: self.next_group_id, name: name.to_string() });
        self.next_group_id
    }

    pub fn group_mut(&mut self, id: u32) -> Option<&mut Group> {
        self.groups.iter_mut().find(|group| group.id == id)
    }

    /// Call this after parts were deleted or left their group.
    pub fn remove_empty_groups(&mut self) {
        let used_ids: HashSet<u32> = self.parts.iter().filter_map(|part| part.group_id).collect();
        self.groups.retain(|group| used_ids.contains(&group.id));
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

/// Adds a number to a name if it is already taken.
fn name_outside(taken: &HashSet<&str>, wanted: &str) -> String {
    if !taken.contains(wanted) {
        return wanted.to_string();
    }
    let mut number = 2;
    loop {
        let name = format!("{wanted} {number}");
        if !taken.contains(name.as_str()) {
            return name;
        }
        number += 1;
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

    /// How many steps can be undone.
    pub fn step_count(&self) -> usize {
        self.done.len()
    }

    /// The names of the latest steps, newest first.
    pub fn recent_names(&self, count: usize) -> Vec<&str> {
        self.done.iter().rev().take(count).map(|step| step.name.as_str()).collect()
    }
}
