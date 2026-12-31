//! Describes the app's state as JSON text, which both Swift and JavaScript can
//! read without extra packages. The apps use it to fill in their panels.

use crate::app::{App, Compare, Tool, Workspace};
use crate::mesh::Mesh;
use crate::render::{face_quality, island_color, seam_edges, ColorBy};
use crate::sculpt::BRUSH_NAMES;
use crate::unwrap;
use crate::vector::Vec3;

const HISTORY_ROWS: usize = 6;
const QUALITY_BARS: usize = 12;

/// Builds one JSON object, one named value at a time.
struct JsonObject {
    text: String,
}

impl JsonObject {
    fn new() -> JsonObject {
        JsonObject { text: String::from("{") }
    }

    /// Adds a value that is already written as JSON.
    fn add(&mut self, name: &str, json_value: &str) {
        if self.text.len() > 1 {
            self.text.push(',');
        }
        self.text.push_str(&format!("\"{name}\":{json_value}"));
    }

    fn add_text(&mut self, name: &str, value: &str) {
        self.add(name, &quoted(value));
    }

    fn finish(mut self) -> String {
        self.text.push('}');
        self.text
    }
}

fn quoted(text: &str) -> String {
    let mut result = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' => result.push_str("\\\""),
            '\\' => result.push_str("\\\\"),
            letter if (letter as u32) < 32 => result.push(' '),
            letter => result.push(letter),
        }
    }
    result.push('"');
    result
}

fn list(items: Vec<String>) -> String {
    format!("[{}]", items.join(","))
}

fn numbers(point: Vec3) -> String {
    format!("[{},{},{}]", point.x, point.y, point.z)
}

pub fn describe(app: &App) -> String {
    let mut json = JsonObject::new();
    json.add_text("documentName", &app.document.name);
    json.add_text("message", &app.message);
    json.add("changeCount", &app.change_count.to_string());
    json.add("editCount", &app.history.edit_count.to_string());
    json.add_text(
        "workspace",
        match app.workspace {
            Workspace::Model => "model",
            Workspace::Sculpt => "sculpt",
            Workspace::Topology => "topology",
            Workspace::Uv => "uv",
        },
    );
    json.add_text(
        "tool",
        match app.tool {
            Tool::Select => "select",
            Tool::Move => "move",
            Tool::Rotate => "rotate",
            Tool::Scale => "scale",
        },
    );
    json.add_text(
        "colorBy",
        match app.color_by {
            ColorBy::Material => "material",
            ColorBy::Density => "density",
            ColorBy::Quality => "quality",
            ColorBy::Islands => "islands",
            ColorBy::Stretch => "stretch",
        },
    );
    json.add_text(
        "compare",
        match app.compare {
            Compare::Old => "old",
            Compare::Split => "split",
            Compare::New => "new",
        },
    );
    json.add_text("axes", if app.uses_part_axes { "local" } else { "global" });
    json.add_text("dragDescription", &app.drag_description());
    json.add("isSelectingFaces", &app.is_selecting_faces.to_string());
    json.add("selectedFaceCount", &app.selected_face_count().to_string());
    json.add("canUndo", &app.history.can_undo().to_string());
    json.add("canRedo", &app.history.can_redo().to_string());
    let history = app.history.recent_names(HISTORY_ROWS).into_iter().map(quoted).collect();
    json.add("history", &list(history));
    json.add("activePart", &app.document.active_part.to_string());
    json.add("isPartSelected", &app.is_part_selected.to_string());
    json.add("parts", &describe_parts(app));
    json.add("brush", &describe_brush(app));
    json.add("grid", &describe_grid(app));

    if app.workspace == Workspace::Topology {
        if let Some(part) = app.document.active() {
            json.add("cage", &describe_faces(&part.mesh));
        }
        if let Some(cage) = &app.new_cage {
            json.add("newCage", &describe_faces(&cage.mesh));
        }
    }
    if app.workspace == Workspace::Uv {
        if let Some(part) = app.document.active() {
            if part.mesh.uv_map.is_some() {
                json.add("uv", &describe_uv(app, &part.mesh));
            }
        }
    }
    json.finish()
}

fn describe_parts(app: &App) -> String {
    let mut parts = Vec::new();
    for part in &app.document.parts {
        let mut json = JsonObject::new();
        json.add("id", &part.id.to_string());
        json.add_text("name", &part.name);
        json.add("isVisible", &part.is_visible.to_string());
        json.add("faces", &part.mesh.face_count().to_string());
        json.add("points", &part.mesh.positions.len().to_string());
        json.add("position", &numbers(part.placement.position));
        json.add("rotation", &numbers(part.placement.rotation_degrees));
        json.add("scale", &numbers(part.placement.scale));
        parts.push(json.finish());
    }
    list(parts)
}

fn describe_grid(app: &App) -> String {
    let grid = &app.grid;
    let mut json = JsonObject::new();
    json.add_text("unit", grid.unit.name());
    json.add("spacing", &grid.spacing.to_string());
    json.add("linesEachSide", &grid.lines_each_side.to_string());
    json.add("isInfinite", &grid.is_infinite.to_string());
    json.finish()
}

fn describe_brush(app: &App) -> String {
    let brush = &app.brush;
    let mut json = JsonObject::new();
    for (name, kind) in BRUSH_NAMES {
        if kind == brush.kind {
            json.add_text("type", name);
        }
    }
    json.add("size", &brush.size_points.to_string());
    json.add("strength", &brush.strength.to_string());
    json.add("hardness", &brush.hardness.to_string());
    json.add("smoothing", &brush.smoothing.to_string());
    json.add("isCarving", &brush.is_carving.to_string());
    json.add("isMirrored", &brush.is_mirrored.to_string());
    json.finish()
}

fn describe_faces(mesh: &Mesh) -> String {
    let mut four_sided = 0;
    let mut quality_sum = 0.0;
    let mut bars = [0usize; QUALITY_BARS];
    for face in 0..mesh.face_count() {
        if mesh.face(face).len() == 4 {
            four_sided += 1;
        }
        let quality = face_quality(mesh, face);
        quality_sum += quality;
        let bar = (quality * QUALITY_BARS as f32) as usize;
        bars[bar.min(QUALITY_BARS - 1)] += 1;
    }
    let mut json = JsonObject::new();
    json.add("faces", &mesh.face_count().to_string());
    json.add("fourSided", &four_sided.to_string());
    json.add("averageQuality", &(quality_sum / mesh.face_count().max(1) as f32).to_string());
    json.add("qualityBars", &list(bars.iter().map(usize::to_string).collect()));
    json.finish()
}

fn describe_uv(app: &App, mesh: &Mesh) -> String {
    let mut json = JsonObject::new();
    let Some(uv_map) = &mesh.uv_map else {
        return json.finish();
    };
    let mut face_counts = vec![0usize; uv_map.island_count];
    let mut used_area = 0.0;
    for face in 0..mesh.face_count() {
        face_counts[uv_map.face_islands[face] as usize] += 1;
        used_area += unwrap::flat_area(mesh, uv_map, face).abs();
    }
    // Bigger faces count for more, so tiny faces don't skew the average.
    let stretch = unwrap::stretch_of_faces(mesh, uv_map);
    let mut stretch_sum = 0.0;
    let mut area_sum = 0.0;
    for (face, amount) in stretch.iter().enumerate() {
        let area = mesh.face_area(face);
        stretch_sum += amount * area;
        area_sum += area;
    }

    let mut islands = Vec::new();
    for (island, faces) in face_counts.iter().enumerate() {
        let [red, green, blue] = island_color(island as u32);
        let mut row = JsonObject::new();
        row.add("faces", &faces.to_string());
        row.add("color", &format!("[{red},{green},{blue}]"));
        islands.push(row.finish());
    }
    json.add("islands", &list(islands));
    json.add("usedShare", &used_area.to_string());
    json.add("averageStretch", &(stretch_sum / area_sum.max(1e-12)).to_string());
    json.add("seamEdges", &seam_edges(mesh).len().to_string());
    let selected = app.selected_island.map_or(-1, |island| island as i64);
    json.add("selectedIsland", &selected.to_string());
    json.finish()
}
