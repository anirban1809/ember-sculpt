//! Importing and exporting the file formats of other 3D tools.
//!
//! Two libraries do the reading and writing:
//! - baozi handles the common formats, in both the Mac app and the web app.
//! - Assimp adds many more, but only in the Mac app. See `assimp.rs`.

#[cfg(not(target_family = "wasm"))]
mod assimp;
pub mod export_options;
mod part_builder;
mod scenes;
#[cfg(not(target_family = "wasm"))]
pub mod separate_reader;

use crate::document::Document;
use export_options::{ExportOptions, PartChoice};
use std::panic::{catch_unwind, AssertUnwindSafe};

/// Where a format can be used.
#[derive(Clone, Copy, PartialEq)]
enum Support {
    Everywhere,
    /// Needs Assimp, so not in the web app.
    NotOnWeb,
    Nowhere,
}

impl Support {
    fn is_here(self) -> bool {
        match self {
            Support::Everywhere => true,
            Support::NotOnWeb => cfg!(not(target_family = "wasm")),
            Support::Nowhere => false,
        }
    }
}

pub struct MeshFormat {
    pub name: &'static str,
    /// The file endings, in small letters. Exported files get the first one.
    pub endings: &'static [&'static str],
    import: Support,
    export: Support,
}

impl MeshFormat {
    pub fn can_import(&self) -> bool {
        self.import.is_here()
    }

    pub fn can_export(&self) -> bool {
        self.export.is_here()
    }
}

const fn format(
    name: &'static str,
    endings: &'static [&'static str],
    import: Support,
    export: Support,
) -> MeshFormat {
    MeshFormat { name, endings, import, export }
}

/// Every format, with the most used ones first. The apps show them in this order.
pub const FORMATS: &[MeshFormat] = {
    use Support::{Everywhere, NotOnWeb, Nowhere};
    &[
        format("OBJ", &["obj"], Everywhere, Everywhere),
        format("FBX", &["fbx"], Everywhere, NotOnWeb),
        format("glTF Binary", &["glb"], Everywhere, Everywhere),
        format("glTF", &["gltf"], Everywhere, Everywhere),
        format("STL", &["stl"], Everywhere, Everywhere),
        format("PLY", &["ply"], Everywhere, Everywhere),
        format("3MF", &["3mf"], Everywhere, Everywhere),
        format("USDZ", &["usdz"], Everywhere, Everywhere),
        format("USD Binary", &["usdc", "usd"], Everywhere, Everywhere),
        format("USD Text", &["usda"], Everywhere, Everywhere),
        format("Collada", &["dae"], Everywhere, NotOnWeb),
        format("Collada Archive", &["zae"], NotOnWeb, Nowhere),
        format("3D Studio", &["3ds", "prj"], NotOnWeb, NotOnWeb),
        format("X3D", &["x3d", "x3db"], NotOnWeb, NotOnWeb),
        format("DirectX", &["x"], NotOnWeb, NotOnWeb),
        format("STEP", &["stp"], Nowhere, NotOnWeb),
        format("Blender", &["blend"], NotOnWeb, Nowhere),
        format("3ds Max Text", &["ase", "ask"], NotOnWeb, Nowhere),
        format("LightWave", &["lwo", "lws"], NotOnWeb, Nowhere),
        format("Modo", &["lxo"], NotOnWeb, Nowhere),
        format("AutoCAD DXF", &["dxf"], NotOnWeb, Nowhere),
        format("IFC", &["ifc", "ifczip"], NotOnWeb, Nowhere),
        format("AMF", &["amf"], NotOnWeb, Nowhere),
        format("OFF", &["off"], NotOnWeb, Nowhere),
        format("AC3D", &["ac", "ac3d", "acc"], NotOnWeb, Nowhere),
        format("TrueSpace", &["cob", "scn"], NotOnWeb, Nowhere),
        format("Silo", &["sib"], NotOnWeb, Nowhere),
        format("Nendo", &["ndo"], NotOnWeb, Nowhere),
        format("XGL", &["xgl", "zgl"], NotOnWeb, Nowhere),
        format("OpenGEX", &["ogex"], NotOnWeb, Nowhere),
        format("Ogre", &["mesh", "mesh.xml"], NotOnWeb, Nowhere),
        format("Blitz3D", &["b3d"], NotOnWeb, Nowhere),
        format("MilkShape 3D", &["ms3d"], NotOnWeb, Nowhere),
        format("Irrlicht", &["irr", "irrmesh"], NotOnWeb, Nowhere),
        format("MikuMikuDance", &["pmx"], NotOnWeb, Nowhere),
        format("Inter-Quake Model", &["iqm"], NotOnWeb, Nowhere),
        format("Quake", &["mdl", "md2", "md3", "mdc", "md5mesh"], NotOnWeb, Nowhere),
        format("Quake Map", &["bsp", "pk3"], NotOnWeb, Nowhere),
        format("Half-Life", &["smd"], NotOnWeb, Nowhere),
        format("Unreal", &["3d", "uc"], NotOnWeb, Nowhere),
        format("3D GameStudio", &["hmp"], NotOnWeb, Nowhere),
        format("Quick3D", &["q3o", "q3s"], NotOnWeb, Nowhere),
        format("Terragen", &["ter"], NotOnWeb, Nowhere),
        format("Neutral File Format", &["nff", "enff"], NotOnWeb, Nowhere),
        format("Raw Triangles", &["raw"], NotOnWeb, Nowhere),
    ]
};

/// Files that a model can need beside it, such as the materials of an OBJ file.
pub const COMPANION_ENDINGS: &[&str] = &["mtl", "bin"];

/// A file that was handed over by the app, because a web page can't look for it.
pub struct GivenFile {
    pub name: String,
    pub bytes: Vec<u8>,
}

fn has_ending(file_name: &str, ending: &str) -> bool {
    file_name.to_lowercase().ends_with(&format!(".{ending}"))
}

/// Finds the format that a file's name stands for, if it can be imported here.
fn import_format(file_name: &str) -> Option<&'static MeshFormat> {
    FORMATS.iter().find(|format| {
        format.can_import() && format.endings.iter().any(|ending| has_ending(file_name, ending))
    })
}

fn export_format(ending: &str) -> Option<&'static MeshFormat> {
    FORMATS.iter().find(|format| format.can_export() && format.endings[0] == ending)
}

/// Imports every model among the files. The other files are only used if one of
/// the models asks for them.
pub fn import_given(files: &[GivenFile]) -> Result<Document, String> {
    let mut all_parts = Document::default();
    for file in files {
        if import_format(&file.name).is_none() {
            continue;
        }
        let document = without_crashing(|| scenes::read_given(&file.name, files))
            .map_err(|problem| format!("{}: {problem}", file.name))?;
        all_parts.take_parts(document);
    }
    if all_parts.parts.is_empty() {
        return Err("None of these files is a 3D model that can be imported here.".to_string());
    }
    Ok(all_parts)
}

/// Imports a file from the disk, with any files it needs from the same folder.
///
/// `reader_program` is the program that runs Assimp, so that a crash there can't
/// close this one. Without it, Assimp runs here. See `separate_reader.rs`.
#[cfg(not(target_family = "wasm"))]
pub fn import_path(path: &str, reader_program: Option<&str>) -> Result<Document, String> {
    let file_name = match std::path::Path::new(path).file_name() {
        Some(name) => name.to_string_lossy().to_string(),
        None => return Err("No file was chosen.".to_string()),
    };
    let Some(format) = import_format(&file_name) else {
        return Err(format!("{file_name} is not a 3D format that can be imported."));
    };
    let read_with_assimp = || match reader_program {
        Some(program) => separate_reader::read(program, path),
        None => without_crashing(|| assimp::read(path)),
    };
    let with_name = |problem: String| format!("{file_name}: {problem}");
    if format.import == Support::NotOnWeb {
        return read_with_assimp().map_err(with_name);
    }
    let first_try = without_crashing(|| scenes::read_path(path));
    let Err(problem) = first_try else {
        return first_try;
    };
    // Assimp knows some older versions of the common formats, such as early FBX.
    // If it fails too, the first problem is the better explanation.
    read_with_assimp().map_err(|_| with_name(problem))
}

/// A file that an export made.
pub struct ExportedFile {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// Turns the document into files of the format with this ending.
///
/// The model comes first. Some options add a file that must be saved beside it,
/// and the model refers to that file by name. That is why `name`, the model's own
/// name without its ending, is needed here. For `options`, see `export_options.rs`.
pub fn export(document: &Document, ending: &str, name: &str, options: &str) -> Result<Vec<ExportedFile>, String> {
    let Some(format) = export_format(ending) else {
        return Err(format!("Ember Model can't export .{ending} files here."));
    };
    if document.parts.is_empty() {
        return Err("There is nothing to export yet. Add a part first.".to_string());
    }
    let options = ExportOptions::read(ending, options)?;
    let document = choose_parts(document, &options)?;
    let file_name = format!("{}.{ending}", tidy_file_name(name));
    let with_format = |problem: String| format!("{}: {problem}", format.name);
    #[cfg(not(target_family = "wasm"))]
    if format.export == Support::NotOnWeb {
        let bytes = without_crashing(|| assimp::write(&document, ending, &options)).map_err(with_format)?;
        return Ok(vec![ExportedFile { name: file_name, bytes }]);
    }
    without_crashing(|| scenes::write(&document, ending, &file_name, &options)).map_err(with_format)
}

/// Makes a copy that has only the chosen parts, at the chosen scale.
fn choose_parts(document: &Document, options: &ExportOptions) -> Result<Document, String> {
    let mut chosen = Document { parts: Vec::new(), ..document.clone() };
    for (index, part) in document.parts.iter().enumerate() {
        let is_chosen = match options.parts {
            PartChoice::All => true,
            PartChoice::Visible => part.is_visible,
            PartChoice::Active => index == document.active_part,
        };
        if !is_chosen {
            continue;
        }
        let mut part = part.clone();
        part.placement.position = part.placement.position * options.scale;
        part.placement.scale = part.placement.scale * options.scale;
        chosen.parts.push(part);
    }
    if chosen.parts.is_empty() {
        return Err("Every part is hidden. Show one, or export all parts.".to_string());
    }
    Ok(chosen)
}

/// Replaces the characters that can't be part of a file's name.
fn tidy_file_name(name: &str) -> String {
    let mut tidy = String::new();
    for letter in name.trim().chars() {
        let is_allowed = !letter.is_control() && !"/\\:*?\"<>|".contains(letter);
        tidy.push(if is_allowed { letter } else { '-' });
    }
    if tidy.is_empty() {
        return "model".to_string();
    }
    tidy
}

/// Runs a reader or writer. A damaged file can make one of the libraries panic,
/// and that must not close the app while there is unsaved work.
fn without_crashing<T>(action: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    match catch_unwind(AssertUnwindSafe(action)) {
        Ok(result) => result,
        Err(_) => Err("it is damaged, or uses something that isn't supported.".to_string()),
    }
}
