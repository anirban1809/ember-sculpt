//! Reads and writes the formats that only Assimp knows. Not in the web app.

use super::part_builder::{first_real_name, Corner, PartBuilder};
use super::export_options::ExportOptions;
use super::scenes::{self, short_name, EMBER_SPACE, MILLIMETRE_SPACE, Y_UP_SPACE};
use super::has_ending;
use crate::document::{Document, Material};
use crate::vector::{vec3, Vec3};
use asset_importer::exporter::ExportBuilder;
use asset_importer::io::MemoryFileSystem;
use asset_importer::math::multiply_matrix4;
use asset_importer::node::Node;
use asset_importer::postprocess::PostProcessSteps;
use asset_importer::{Importer, Matrix4x4, Scene};
use baozi::SceneSpace;

/// Assimp turns most files so that Y points up. It leaves these as they are, and
/// in them Z points up.
const ENDINGS_WITH_Z_UP: &[&str] = 
    &["amf", "blend", "bsp", "cob", "hmp", "off", "pk3", "raw", "scn", "smd", "ter"];

// ----- Reading -----

struct OpenFile<'a> {
    scene: &'a Scene,
    /// Names the parts that have no name of their own.
    name: &'a str,
    is_z_up: bool,
}

pub fn read(path: &str) -> Result<Document, String> {
    let scene = Importer::new()
        .read_file(path)
        // Brings files that count in centimetres or inches to metres.
        .with_post_process(PostProcessSteps::GLOBAL_SCALE)
        .import()
        .map_err(|problem| explain(path, problem.to_string()))?;
    let Some(root) = scene.root_node() else {
        return Err("it is empty.".to_string());
    };
    let file = OpenFile {
        scene: &scene,
        name: short_name(path),
        is_z_up: ENDINGS_WITH_Z_UP.iter().any(|ending| has_ending(path, ending)),
    };
    let mut document = Document::default();
    add_node(&mut document, &file, &root, &Matrix4x4::IDENTITY)?;
    if document.parts.is_empty() {
        return Err("there are no faces in it.".to_string());
    }
    Ok(document)
}

/// Turns a problem into something more useful, where that is possible.
/// Assimp can't read the newer kinds of Blender file, and its own message doesn't
/// say so.
pub fn explain(path: &str, problem: String) -> String {
    if has_ending(path, "blend") {
        return "only older Blender files can be read. In Blender, export it as glTF, FBX or USD, \
                and import that instead."
            .to_string();
    }
    problem
}

/// Adds the meshes of a node, and then those of the nodes inside it.
fn add_node(document: &mut Document, file: &OpenFile, node: &Node, parent: &Matrix4x4) -> Result<(), String> {
    let transform = multiply_matrix4(*parent, node.transformation());
    for index in node.mesh_indices_iter() {
        let Some(mesh) = file.scene.mesh(index) else {
            continue;
        };
        let found = file.scene.material(mesh.material_index());
        let material = found.map_or(Document::new_material(), |found| read_material(&found));
        let (node_name, mesh_name) = (node.name(), mesh.name());
        let name = first_real_name(&[&node_name, &mesh_name], file.name);
        let mut builder = PartBuilder::new();
        add_mesh(&mut builder, &mesh, &transform, file.is_z_up)?;
        builder.finish(document, name, material);
    }
    for child in node.children() {
        add_node(document, file, &child, &transform)?;
    }
    Ok(())
}

fn add_mesh(
    builder: &mut PartBuilder,
    mesh: &asset_importer::mesh::Mesh,
    transform: &Matrix4x4,
    is_z_up: bool,
) -> Result<(), String> {
    let positions: Vec<Vec3> = mesh
        .vertices_iter()
        .map(|point| {
            let place = transform.transform_point3(point);
            if is_z_up {
                vec3(place.x, place.y, place.z)
            } else {
                vec3(place.x, -place.z, place.y)
            }
        })
        .collect();
    let uvs = mesh.texture_coords2(0);
    let is_mirrored = is_mirrored(transform);
    for face in mesh.faces_iter() {
        let mut corners: Vec<Corner> = Vec::with_capacity(face.num_indices());
        for index in face.indices() {
            let index = *index as usize;
            let Some(position) = positions.get(index) else {
                return Err("a face uses a point that doesn't exist.".to_string());
            };
            let uv = uvs.as_ref().and_then(|uvs| uvs.get(index)).map(|uv| [uv.x, uv.y]);
            corners.push(Corner { position: *position, uv });
        }
        // A mirrored part has its faces inside out, unless their order is turned around.
        if is_mirrored {
            corners.reverse();
        }
        builder.add_face(&corners)?;
    }
    Ok(())
}

fn is_mirrored(transform: &Matrix4x4) -> bool {
    let [x, y, z, _] = transform.to_cols_array_2d();
    let x = vec3(x[0], x[1], x[2]);
    let y = vec3(y[0], y[1], y[2]);
    let z = vec3(z[0], z[1], z[2]);
    x.cross(y).dot(z) < 0.0
}

fn read_material(found: &asset_importer::Material) -> Material {
    let mut material = Document::new_material();
    let base = found.base_color().map(|color| [color.x, color.y, color.z]);
    let diffuse = found.diffuse_color().map(|color| [color.x, color.y, color.z]);
    if let Some(light) = base.or(diffuse) {
        material.color = scenes::color_from_light(light);
    }
    if let Some(roughness) = found.roughness_factor() {
        material.shine = (1.0 - roughness).clamp(0.0, 1.0);
    }
    material
}

// ----- Writing -----

/// How Assimp writes a format.
struct Writer {
    ending: &'static str,
    /// Assimp's own name for the format, and for the kind that holds plain text.
    id: &'static str,
    text_id: &'static str,
    space: SceneSpace,
    /// STEP faces must be perfectly flat, which only triangles always are.
    needs_triangles: bool,
}

/// Assimp marks every FBX file as being in centimetres, so give it centimetres.
const Y_UP_IN_CENTIMETRES: SceneSpace = SceneSpace { unit_scale_to_meters: Some(0.01), ..Y_UP_SPACE };

/// 3DS and STEP files have Z pointing up. Assimp marks STEP files as millimetres.
const WRITERS: &[Writer] = &[
    Writer { ending: "fbx", id: "fbx", text_id: "fbxa", space: Y_UP_IN_CENTIMETRES, needs_triangles: false },
    Writer { ending: "dae", id: "collada", text_id: "collada", space: Y_UP_SPACE, needs_triangles: false },
    Writer { ending: "3ds", id: "3ds", text_id: "3ds", space: EMBER_SPACE, needs_triangles: false },
    Writer { ending: "x3d", id: "x3d", text_id: "x3d", space: Y_UP_SPACE, needs_triangles: false },
    Writer { ending: "x", id: "x", text_id: "x", space: Y_UP_SPACE, needs_triangles: false },
    Writer { ending: "stp", id: "stp", text_id: "stp", space: MILLIMETRE_SPACE, needs_triangles: true },
];

/// Assimp can only write a model that it has read before. So the document is
/// first written as an OBJ file in memory, which keeps the four-sided faces, and
/// Assimp turns that into the format that was asked for.
pub fn write(document: &Document, ending: &str, options: &ExportOptions) -> Result<Vec<u8>, String> {
    let Some(writer) = WRITERS.iter().find(|writer| writer.ending == ending) else {
        return Err("this format can't be written.".to_string());
    };
    let writer_unit = writer.space.unit_scale_to_meters.unwrap_or(1.0);
    let space = SceneSpace { unit_scale_to_meters: Some(writer_unit * options.unit_in_metres), ..writer.space };
    let must_be_triangles = writer.needs_triangles || options.has_only_triangles;
    let mut folder = MemoryFileSystem::new();
    for file in scenes::write_in_space(document, "model.obj", options, space, must_be_triangles)? {
        folder.add_file(file.name, file.bytes);
    }
    let scene = Importer::new()
        .read_file("model.obj")
        .with_file_system(folder)
        .with_post_process(PostProcessSteps::JOIN_IDENTICAL_VERTICES)
        .import()
        .map_err(|problem| problem.to_string())?;
    let id = if options.is_text { writer.text_id } else { writer.id };
    let written = ExportBuilder::new(id).export_to_blob(&scene).map_err(|problem| problem.to_string())?;
    Ok(written.data().to_vec())
}
