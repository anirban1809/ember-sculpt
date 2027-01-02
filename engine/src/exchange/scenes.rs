//! Turns documents into baozi scenes and back, for the common formats.

use super::part_builder::{first_real_name, Corner, PartBuilder};
use super::export_options::ExportOptions;
use super::{ExportedFile, GivenFile};
use crate::document::{Document, Material, Part};
use crate::render;
use crate::vector::vec3;
use baozi::export::formats::{GltfBufferLayout, PlyEncoding, StlEncoding};
use baozi::formats::obj::ObjOptions;
use baozi::io::MemoryAssetIo;
use baozi::scene::{
    AttributeDomain, AuthoredTransform, LogicalMesh, Mat4, MaterialId, Node, PbrMetallicRoughness, Primitive, Scene,
    SceneSpace, TexcoordChannel, TexcoordValues, TopologyKind, TypedAttribute, UvOrigin,
};
use baozi::{AssetPath, Exporter, ImageLoadPolicy, Importer, Pipeline, PostProcessFlags};

/// Ember Model and Blender agree: Z points up, and one unit is a metre.
pub const EMBER_SPACE: SceneSpace = SceneSpace::BLENDER;

/// The usual space of formats where Y points up. Turning a model into it and back
/// leaves its front facing the same way.
pub const Y_UP_SPACE: SceneSpace = SceneSpace { uv_origin: Some(UvOrigin::BottomLeft), ..SceneSpace::GLTF };
/// Ember Model's space, but counted in millimetres, for 3D printing and CAD.
pub const MILLIMETRE_SPACE: SceneSpace = SceneSpace { unit_scale_to_meters: Some(0.001), ..EMBER_SPACE };

/// These can only store triangles. They must be made before writing, because the
/// 3MF writer leaves out every other face without saying so.
const ENDINGS_WITH_ONLY_TRIANGLES: &[&str] = &["3mf", "glb", "gltf", "stl"];

/// Screens show colours with this curve, while 3D files store plain amounts of light.
const SCREEN_CURVE: f32 = 2.2;

// ----- Reading -----

fn importer() -> Importer {
    Importer::default()
        // There are no textures yet, so a missing picture must not stop an import.
        .with_image_load_policy(ImageLoadPolicy::Skip)
        // OBJ files don't say which way is up. Nearly all tools write Y up.
        .with_option(ObjOptions::default().with_source_space(Y_UP_SPACE))
}

/// Reads a file that the app handed over, together with the files it needs.
pub fn read_given(name: &str, files: &[GivenFile]) -> Result<Document, String> {
    let mut folder = MemoryAssetIo::new();
    for file in files {
        folder.insert(asset_path(&file.name)?, file.bytes.clone());
    }
    let report = importer().read_asset(&folder, &asset_path(name)?).map_err(|problem| problem.to_string())?;
    document_from_scene(report.scene, name)
}

fn asset_path(name: &str) -> Result<AssetPath, String> {
    AssetPath::new(name).map_err(|problem| problem.to_string())
}

#[cfg(not(target_family = "wasm"))]
pub fn read_path(path: &str) -> Result<Document, String> {
    let report = importer().read_file(path).map_err(|problem| problem.to_string())?;
    document_from_scene(report.scene, path)
}

fn document_from_scene(mut scene: Scene, file_name: &str) -> Result<Document, String> {
    Pipeline::new().with_target_space(EMBER_SPACE).run(&mut scene).map_err(|problem| problem.to_string())?;

    let mut document = Document::default();
    let world_transforms = scene.compute_world_transforms();
    for placed in scene.placements(&world_transforms) {
        let mesh = &scene[placed.mesh];
        let node_name = placed.node.and_then(|node| scene[node].name.as_deref()).unwrap_or("");
        let mesh_name = mesh.name.as_deref().unwrap_or("");
        let name = first_real_name(&[node_name, mesh_name], short_name(file_name));
        // A part has one material, so a mesh with several becomes several parts.
        let mut materials_done: Vec<Option<MaterialId>> = Vec::new();
        for primitive in &mesh.primitives {
            if materials_done.contains(&primitive.material) {
                continue;
            }
            materials_done.push(primitive.material);
            let mut builder = PartBuilder::new();
            for other in &mesh.primitives {
                if other.material == primitive.material {
                    add_primitive(&mut builder, other, &placed.transform)?;
                }
            }
            let material = primitive.material.map_or(Document::new_material(), |id| read_material(&scene[id]));
            builder.finish(&mut document, name, material);
        }
    }
    if document.parts.is_empty() {
        return Err("there are no faces in it.".to_string());
    }
    Ok(document)
}

/// The name of a file without its folder and ending.
pub fn short_name(file_name: &str) -> &str {
    let last = file_name.rsplit(['/', '\\']).next().unwrap_or(file_name);
    last.split('.').next().unwrap_or(last)
}

fn add_primitive(builder: &mut PartBuilder, primitive: &Primitive, transform: &Mat4) -> Result<(), String> {
    // A mirrored part has its faces inside out, unless their order is turned around.
    let is_mirrored = transform.determinant3x3_f64() < 0.0;
    let flat_places = primitive.texcoord(0);
    let read_corner = |corner: usize| {
        let point = primitive.vertex_index(corner);
        let [x, y, z] = primitive.positions.get_f32(point);
        let place = transform.transform_point3(baozi::Vec3::new(x, y, z)).to_array();
        let uv = flat_places.and_then(|channel| {
            let index = match channel.domain {
                AttributeDomain::Corner => corner,
                _ => point,
            };
            match &channel.values {
                TexcoordValues::Vec2(values) => values.get(index).copied(),
                TexcoordValues::Vec3(values) => values.get(index).map(|[u, v, _]| [*u, *v]),
                _ => None,
            }
        });
        Corner { position: vec3(place[0], place[1], place[2]), uv }
    };

    let mut first_corner = 0;
    for face in 0..primitive.face_count() {
        let mut corners: Vec<Corner> = Vec::new();
        if let Some(sizes) = &primitive.polygon_face_sizes {
            let size = sizes[face] as usize;
            corners.extend((first_corner..first_corner + size).map(read_corner));
            first_corner += size;
        } else if let Some(triangle) = primitive.triangle_corners(face) {
            corners.extend(triangle.map(read_corner));
        } else {
            // Loose points and lines are not part of a surface.
            return Ok(());
        }
        if is_mirrored {
            corners.reverse();
        }
        builder.add_face(&corners)?;
    }
    Ok(())
}

fn read_material(material: &baozi::scene::Material) -> Material {
    let (light, shine) = if let Some(surface) = &material.pbr_metallic_roughness {
        ([surface.base_color[0], surface.base_color[1], surface.base_color[2]], 1.0 - surface.roughness)
    } else if let Some(surface) = &material.pbr_specular_glossiness {
        ([surface.diffuse[0], surface.diffuse[1], surface.diffuse[2]], surface.glossiness)
    } else if let Some(surface) = &material.legacy {
        (surface.diffuse, Document::new_material().shine)
    } else {
        return Document::new_material();
    };
    Material { color: color_from_light(light), shine }
}

pub fn color_from_light(light: [f32; 3]) -> [f32; 3] {
    light.map(|amount| amount.clamp(0.0, 1.0).powf(1.0 / SCREEN_CURVE))
}

fn light_from_color(color: [f32; 3]) -> [f32; 3] {
    color.map(|amount| amount.clamp(0.0, 1.0).powf(SCREEN_CURVE))
}

// ----- Writing -----

pub fn write(
    document: &Document,
    ending: &str,
    file_name: &str,
    options: &ExportOptions,
) -> Result<Vec<ExportedFile>, String> {
    let space = match ending {
        // Some slicers ignore the unit in the file and expect millimetres.
        "3mf" => MILLIMETRE_SPACE,
        // glTF has its own fixed space, and the writer takes care of it.
        "glb" | "gltf" => EMBER_SPACE,
        _ => chosen_space(options),
    };
    let must_be_triangles = options.has_only_triangles || ENDINGS_WITH_ONLY_TRIANGLES.contains(&ending);
    write_in_space(document, file_name, options, space, must_be_triangles)
}

fn chosen_space(options: &ExportOptions) -> SceneSpace {
    let space = if options.is_y_up { Y_UP_SPACE } else { EMBER_SPACE };
    SceneSpace { unit_scale_to_meters: Some(options.unit_in_metres), ..space }
}

/// Writes a file, and the files that belong beside it, in the given space.
pub fn write_in_space(
    document: &Document,
    file_name: &str,
    options: &ExportOptions,
    space: SceneSpace,
    must_be_triangles: bool,
) -> Result<Vec<ExportedFile>, String> {
    let mut scene = scene_from_document(document, options, space)?;
    if must_be_triangles {
        let triangulate = Pipeline::from_flags(PostProcessFlags::TRIANGULATE);
        triangulate.run(&mut scene).map_err(|problem| problem.to_string())?;
    }
    let stl_contents = if options.is_text { StlEncoding::Ascii } else { StlEncoding::Binary };
    let ply_contents = if options.is_text { PlyEncoding::Ascii } else { PlyEncoding::BinaryLittleEndian };
    let gltf_buffer = if options.has_separate_buffer { GltfBufferLayout::Separate } else { GltfBufferLayout::Embedded };
    // Each writer only looks at the option that is meant for it.
    let exporter =
        Exporter::default().with_option(stl_contents).with_option(ply_contents).with_option(gltf_buffer);
    let (files, _report) = exporter.export_to_memory(file_name, &scene).map_err(|problem| problem.to_string())?;
    let (_name, model, companions) = files.into_parts();

    let mut exported = vec![ExportedFile { name: file_name.to_string(), bytes: model }];
    for (name, bytes) in companions {
        exported.push(ExportedFile { name, bytes });
    }
    Ok(exported)
}

fn scene_from_document(document: &Document, options: &ExportOptions, space: SceneSpace) -> Result<Scene, String> {
    let mut scene = Scene::new();
    scene.space = EMBER_SPACE;
    for part in &document.parts {
        let mut primitive = primitive_from_part(part, options);
        if options.has_colors {
            primitive.material = Some(scene.add_material(material_from_part(part)));
        }
        let mut mesh = LogicalMesh::new(vec![primitive]);
        mesh.name = Some(part.name.clone());
        let mesh_id = scene.add_mesh(mesh);

        let mut node = Node::new();
        node.name = Some(part.name.clone());
        node.transform = AuthoredTransform::Matrix(Mat4::from_cols_array_2d(part.placement.matrix_columns()));
        let node_id = scene.add_root_node(node);
        scene.add_mesh_instance(node_id, mesh_id).map_err(|problem| problem.to_string())?;
    }
    Pipeline::new().with_target_space(space).run(&mut scene).map_err(|problem| problem.to_string())?;
    Ok(scene)
}

fn material_from_part(part: &Part) -> baozi::scene::Material {
    let mut surface = PbrMetallicRoughness::default();
    let [red, green, blue] = light_from_color(part.material.color);
    surface.base_color = [red, green, blue, 1.0];
    surface.metallic = 0.0;
    surface.roughness = (1.0 - part.material.shine).clamp(0.0, 1.0);
    let mut material = baozi::scene::Material::pbr_metallic_roughness(surface);
    material.name = Some(part.name.clone());
    material
}

fn primitive_from_part(part: &Part, options: &ExportOptions) -> Primitive {
    let mesh = &part.mesh;
    let positions: Vec<[f32; 3]> = mesh.positions.iter().map(|position| position.to_array()).collect();
    let mut primitive = Primitive::new(TopologyKind::Polygons, positions.into());
    primitive.indices = Some(mesh.corners.clone());
    primitive.polygon_face_sizes = Some((0..mesh.face_count()).map(|face| mesh.face(face).len() as u32).collect());
    if options.has_normals {
        primitive.normals = Some(TypedAttribute::new(AttributeDomain::Corner, render::corner_normals(mesh)));
    }
    if let (true, Some(uv_map)) = (options.has_uvs, &mesh.uv_map) {
        let values = TexcoordValues::Vec2(uv_map.corner_positions.clone());
        primitive.texcoords.push(TexcoordChannel::new(AttributeDomain::Corner, values));
    }
    primitive
}
