//! Checks importing and exporting the formats of other 3D tools.

use ember_engine::app::App;
use ember_engine::commands::run;
use ember_engine::document::{Document, Part};
use ember_engine::exchange::export_options::{controls_for, ControlKind, ExportControl};
use ember_engine::exchange::{import_given, import_path, ExportedFile, GivenFile, FORMATS};
use ember_engine::files;
use ember_engine::vector::{vec3, Vec3};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_FILE_NUMBER: AtomicUsize = AtomicUsize::new(1);

const SAMPLE: &str = include_str!("../../sample/drake-head.ember");

/// A model where a wrong axis, unit or face order can't go unnoticed: a red,
/// stretched and turned box above a blue cone.
fn lopsided_model() -> Document {
    let mut app = App::default();
    for command in [
        "part add box", "place position 1 2 3", "place rotation 0 0 30", "place scale 1 2 0.5", "uv unwrap 66 0.01",
        "part add cone", "uv unwrap 66 0.01",
    ] {
        run(&mut app, command).unwrap();
    }
    app.document.parts[0].material.color = [0.8, 0.1, 0.1];
    app.document.parts[1].material.color = [0.1, 0.2, 0.9];
    app.document
}

/// Exports with the given choices, and returns every file.
fn export_files(document: &Document, ending: &str, options: &str) -> Vec<ExportedFile> {
    ember_engine::exchange::export(document, ending, "model", options)
        .unwrap_or_else(|problem| panic!("{ending} with \"{options}\": {problem}"))
}

/// Exports with the normal choices, and returns only the model.
fn export(document: &Document, ending: &str) -> Vec<u8> {
    export_files(document, ending, "").remove(0).bytes
}

/// The space inside a part. Negative if its faces point inward.
fn volume(part: &Part) -> f32 {
    let converter = part.placement.converter();
    let place = |point: u32| converter.point_to_scene(part.mesh.positions[point as usize]);
    let mut total = 0.0;
    for face in 0..part.mesh.face_count() {
        let points = part.mesh.face(face);
        for index in 1..points.len() - 1 {
            total += place(points[0]).dot(place(points[index]).cross(place(points[index + 1]))) / 6.0;
        }
    }
    total
}

fn is_closed(part: &Part) -> bool {
    let faces = part.mesh.faces_by_edge();
    faces.keys().all(|(from, to)| faces.contains_key(&(*to, *from)))
}

fn assert_near(actual: Vec3, expected: Vec3, what: &str) {
    let allowed = 0.002;
    assert!((actual - expected).length() < allowed, "{what}: {actual:?} should be {expected:?}");
}

/// Reads a file the way the web app does.
fn read_back(bytes: Vec<u8>, ending: &str) -> Document {
    let name = format!("model.{ending}");
    import_given(&[GivenFile { name, bytes }]).unwrap_or_else(|problem| panic!("{ending}: {problem}"))
}

/// Reads a file the way the Mac app does.
fn read_back_from_disk(bytes: &[u8], ending: &str) -> Document {
    let folder = std::env::temp_dir().join(format!("ember-exchange-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    // The tests run at the same time, so each call needs a file of its own.
    let number = NEXT_FILE_NUMBER.fetch_add(1, Ordering::Relaxed);
    let path = folder.join(format!("round-trip-{number}.{ending}"));
    std::fs::write(&path, bytes).unwrap();
    let document = import_path(path.to_str().unwrap(), None);
    std::fs::remove_file(&path).unwrap();
    document.unwrap_or_else(|problem| panic!("{ending}: {problem}"))
}

/// What a format can't store, so what must not be expected back.
#[derive(Default)]
struct Limits {
    joins_parts: bool,
    has_no_colors: bool,
    has_no_uvs: bool,
    has_only_triangles: bool,
    has_no_names: bool,
}

fn limits_of(ending: &str) -> Limits {
    match ending {
        "stl" => Limits { joins_parts: true, has_no_colors: true, has_no_uvs: true, has_only_triangles: true, ..Limits::default() },
        "ply" => Limits { joins_parts: true, has_no_colors: true, ..Limits::default() },
        // The colours of an OBJ file are in a second file, which these tests leave out.
        "obj" => Limits { has_no_colors: true, ..Limits::default() },
        "3mf" => Limits { has_no_uvs: true, has_only_triangles: true, ..Limits::default() },
        "glb" | "gltf" | "3ds" => Limits { has_only_triangles: true, ..Limits::default() },
        // Assimp writes every DirectX part in white, and doesn't read X3D names.
        "x" => Limits { has_no_colors: true, ..Limits::default() },
        "x3d" => Limits { has_no_names: true, ..Limits::default() },
        _ => Limits::default(),
    }
}

fn assert_same_model(copy: &Document, original: &Document, ending: &str) {
    let limits = limits_of(ending);
    let (low, high) = original.bounds();
    let (copy_low, copy_high) = copy.bounds();
    assert_near(copy_low, low, ending);
    assert_near(copy_high, high, ending);

    let total = |document: &Document| document.parts.iter().map(volume).sum::<f32>();
    let difference = (total(copy) - total(original)).abs();
    assert!(difference < 0.002, "{ending}: the volume is {} and should be {}", total(copy), total(original));
    for part in &copy.parts {
        assert!(is_closed(part), "{ending}: {} came apart", part.name);
        assert_eq!(part.mesh.uv_map.is_some(), !limits.has_no_uvs, "{ending}: UV map of {}", part.name);
    }

    if limits.joins_parts {
        assert_eq!(copy.parts.len(), 1, "{ending}");
        return;
    }
    assert_eq!(copy.parts.len(), original.parts.len(), "{ending}");
    for (part, expected) in copy.parts.iter().zip(&original.parts) {
        if !limits.has_no_names {
            assert!(part.name.contains(&expected.name), "{ending}: {} should be {}", part.name, expected.name);
        }
        if !limits.has_only_triangles {
            assert_eq!(part.mesh.face_count(), expected.mesh.face_count(), "{ending}: faces of {}", part.name);
        }
        if let (Some(uv_map), Some(expected_map)) = (&part.mesh.uv_map, &expected.mesh.uv_map) {
            assert_eq!(uv_map.island_count, expected_map.island_count, "{ending}: islands of {}", part.name);
        }
        if !limits.has_no_colors {
            for channel in 0..3 {
                let difference = (part.material.color[channel] - expected.material.color[channel]).abs();
                assert!(difference < 0.02, "{ending}: {:?} should be {:?}", part.material.color, expected.material.color);
            }
        }
    }
}

fn check_round_trip(ending: &str) {
    let original = lopsided_model();
    let bytes = export(&original, ending);
    assert_same_model(&read_back_from_disk(&bytes, ending), &original, ending);
}

macro_rules! round_trips {
    ($($name:ident: $ending:literal),* $(,)?) => {
        $(#[test] fn $name() { check_round_trip($ending); })*
        /// Fails when a new format is added without a test.
        #[test]
        fn every_exported_format_is_tested() {
            let tested = [$($ending),*, "stp"];
            for format in FORMATS.iter().filter(|format| format.can_export()) {
                assert!(tested.contains(&format.endings[0]), "{} has no test", format.name);
            }
        }
    };
}

round_trips! {
    obj_survives: "obj", fbx_survives: "fbx", glb_survives: "glb", gltf_survives: "gltf", stl_survives: "stl",
    ply_survives: "ply", three_mf_survives: "3mf", usdz_survives: "usdz", usdc_survives: "usdc",
    usda_survives: "usda", collada_survives: "dae", three_ds_survives: "3ds", x3d_survives: "x3d",
    directx_survives: "x",
}

#[test]
fn step_files_have_every_face() {
    // No library here can read STEP surfaces back, so look at the text.
    let original = lopsided_model();
    let text = String::from_utf8(export(&original, "stp")).unwrap();
    assert!(text.starts_with("ISO-10303-21;"));
    assert!(text.trim_end().ends_with("END-ISO-10303-21;"));
    assert!(text.contains("SI_UNIT(.MILLI.,.METRE.)"));
    assert!(text.matches("=FACE_SURFACE(").count() >= original.parts.iter().map(|part| part.mesh.face_count()).sum());
}

/// The web app has only one of the two libraries, so it must manage without the other.
#[test]
fn the_web_app_can_read_what_the_mac_app_writes() {
    let original = lopsided_model();
    for format in FORMATS.iter().filter(|format| format.can_export()) {
        let ending = format.endings[0];
        if ["3ds", "x3d", "x", "stp"].contains(&ending) {
            continue;
        }
        assert_same_model(&read_back(export(&original, ending), ending), &original, ending);
    }
}

#[test]
fn the_sample_survives_as_fbx_and_glb() {
    let original = files::read_ember(SAMPLE).unwrap();
    for ending in ["fbx", "glb"] {
        let copy = read_back(export(&original, ending), ending);
        assert_eq!(copy.parts.len(), original.parts.len(), "{ending}");
        assert_near(copy.bounds().0, original.bounds().0, ending);
        assert_near(copy.bounds().1, original.bounds().1, ending);
    }
}

#[test]
fn obj_materials_come_from_the_file_beside_it() {
    let obj = "mtllib paint.mtl\nusemtl Red\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1 2 3 4\n";
    let mtl = "newmtl Red\nKd 1 0 0\n";
    let given = |name: &str, text: &str| GivenFile { name: name.to_string(), bytes: text.as_bytes().to_vec() };
    let document = import_given(&[given("paint.mtl", mtl), given("square.obj", obj)]).unwrap();
    assert_eq!(document.parts.len(), 1);
    assert_eq!(document.parts[0].mesh.face_count(), 1);
    assert_eq!(document.parts[0].material.color, [1.0, 0.0, 0.0]);

    // Without it, the shape still comes in.
    let document = import_given(&[given("square.obj", obj)]).unwrap();
    assert_eq!(document.parts[0].mesh.positions[2], vec3(1.0, 0.0, 1.0));
}

#[test]
fn rare_formats_stand_upright() {
    // A flat square with one corner raised by 5, in two formats where Z is up.
    let off = "OFF\n4 1 0\n0 0 0\n1 0 0\n1 1 5\n0 1 0\n4 0 1 2 3\n";
    let raw = "0 0 0 1 0 0 1 1 5\n0 0 0 1 1 5 0 1 0\n";
    for (ending, text) in [("off", off), ("raw", raw)] {
        let (low, high) = read_back_from_disk(text.as_bytes(), ending).bounds();
        assert_near(high - low, vec3(1.0, 1.0, 5.0), ending);
    }
}

#[test]
fn several_models_can_be_imported_together() {
    let bytes = export(&lopsided_model(), "stl");
    let first = GivenFile { name: "Left.stl".to_string(), bytes: bytes.clone() };
    let second = GivenFile { name: "Right.STL".to_string(), bytes };
    let document = import_given(&[first, second]).unwrap();
    // STL files have no names inside, so the parts are named after the files.
    let names: Vec<&str> = document.parts.iter().map(|part| part.name.as_str()).collect();
    assert_eq!(names, ["Left", "Right"]);
}

#[test]
fn importing_is_one_step_that_can_be_undone() {
    let mut app = App::default();
    run(&mut app, "part add box").unwrap();
    app.add_imported(read_back(export(&lopsided_model(), "glb"), "glb"));
    assert_eq!(app.document.parts.len(), 3);
    run(&mut app, "undo").unwrap();
    assert_eq!(app.document.parts.len(), 1);
}

/// Every value that a control can have, apart from the one it starts with.
fn other_values(control: &ExportControl) -> Vec<&'static str> {
    match &control.kind {
        ControlKind::Choice(choices) => {
            choices.iter().map(|(value, _)| *value).filter(|value| *value != control.start).collect()
        }
        ControlKind::Switch if control.start == "yes" => vec!["no"],
        ControlKind::Switch => vec!["yes"],
        ControlKind::Number { .. } => vec!["2.5"],
    }
}

/// A control that does nothing would be a lie, so look for a difference in the files.
#[test]
fn every_export_control_changes_the_files() {
    let mut original = lopsided_model();
    original.parts[0].is_visible = false;
    for format in FORMATS.iter().filter(|format| format.can_export()) {
        let ending = format.endings[0];
        let normal_files = export_files(&original, ending, "");
        let controls = controls_for(ending);
        assert!(!controls.is_empty(), "{} has no controls", format.name);
        for control in controls {
            for value in other_values(&control) {
                let option = format!("{} {value}", control.id);
                let files = export_files(&original, ending, &option);
                assert!(!files[0].bytes.is_empty());
                assert!(files[0].bytes != normal_files[0].bytes, "{ending}: \"{option}\" changes nothing");
            }
        }
    }
}

/// Files that say their unit and which way is up must come back the same, and the
/// others must change in exactly the way that was asked for.
#[test]
fn export_choices_do_what_they_say() {
    let original = lopsided_model();
    let (low, high) = original.bounds();
    let size = high - low;
    for format in FORMATS.iter().filter(|format| format.can_export() && format.can_import()) {
        let ending = format.endings[0];
        let has = |id: &str| controls_for(ending).iter().any(|control| control.id == id);
        let copy_with = |options: &str| read_back_from_disk(&export_files(&original, ending, options)[0].bytes, ending);
        let assert_size = |options: &str, expected: Vec3| {
            let (copy_low, copy_high) = copy_with(options).bounds();
            let what = format!("{ending} with \"{options}\"");
            assert_near((copy_high - copy_low) * (size.x / expected.x), expected * (size.x / expected.x), &what);
        };
        assert_size("scale 2", size * 2.0);
        if has("unit") {
            assert_size("unit cm", size * 100.0);
        }
        if ["usda", "usdc", "usdz"].contains(&ending) {
            assert_size("up y", size);
        }
        if ending == "stl" || ending == "ply" {
            // Z becomes Y, and Y becomes the other way along Z.
            assert_size("up y", vec3(size.x, size.z, size.y));
        }
        if ending == "obj" {
            assert_size("up z", vec3(size.x, size.z, size.y));
        }
        if ending == "stl" {
            // Text keeps the parts apart, and the normal binary file joins them.
            assert_eq!(copy_with("contents text").parts.len(), original.parts.len());
            assert_size("contents text", size);
        } else if has("contents") {
            assert_same_model(&copy_with("contents text"), &original, ending);
        }
        if has("triangles") {
            let copy = copy_with("triangles yes");
            for part in &copy.parts {
                assert!((0..part.mesh.face_count()).all(|face| part.mesh.face(face).len() == 3), "{ending}");
            }
        }
        if has("uvs") {
            assert!(copy_with("uvs no").parts.iter().all(|part| part.mesh.uv_map.is_none()), "{ending}");
        }
        if has("normals") {
            assert_size("normals no", size);
        }
        if has("colors") {
            let plain = copy_with("colors no").parts[0].material.color;
            let red = original.parts[0].material.color;
            assert!((plain[0] - red[0]).abs() > 0.02 || (plain[1] - red[1]).abs() > 0.02, "{ending}: {plain:?}");
        }
        let active = copy_with("parts active");
        assert_eq!(active.parts.len(), 1, "{ending}");
    }
}

#[test]
fn files_beside_the_model_are_found_again() {
    let original = lopsided_model();
    for (ending, options, companion) in [("obj", "", "My_model__2_.mtl"), ("gltf", "buffer beside", "My_model__2_.bin")] {
        let files = ember_engine::exchange::export(&original, ending, "My model (2)", options).unwrap();
        let names: Vec<&str> = files.iter().map(|file| file.name.as_str()).collect();
        assert_eq!(names, [format!("My model (2).{ending}").as_str(), companion]);
        let mut given = Vec::new();
        for file in files {
            given.push(GivenFile { name: file.name, bytes: file.bytes });
        }
        let copy = import_given(&given).unwrap();
        for (part, expected) in copy.parts.iter().zip(&original.parts) {
            for channel in 0..3 {
                let difference = (part.material.color[channel] - expected.material.color[channel]).abs();
                assert!(difference < 0.02, "{ending}: {:?}", part.material.color);
            }
        }
    }
    let files = export_files(&original, "obj", "colors no");
    assert_eq!(files.len(), 1);
    let named = ember_engine::exchange::export(&original, "stl", "a/b:c", "").unwrap();
    assert_eq!(named[0].name, "a-b-c.stl");
}

#[test]
fn hidden_parts_can_be_left_out() {
    let mut document = lopsided_model();
    document.parts[0].is_visible = false;
    let count = |options: &str| read_back(export_files(&document, "glb", options).remove(0).bytes, "glb").parts.len();
    assert_eq!(count("parts all"), 2);
    assert_eq!(count("parts visible"), 1);
    document.parts[1].is_visible = false;
    assert!(ember_engine::exchange::export(&document, "glb", "model", "parts visible").is_err());
}

/// Uses small scripts in place of a second copy of the app.
#[cfg(unix)]
#[test]
fn a_crash_while_reading_only_fails_the_import() {
    use std::os::unix::fs::PermissionsExt;
    let folder = std::env::temp_dir().join(format!("ember-reader-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let import_with = |script: &str| {
        let program = folder.join("reader.sh");
        std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        import_path("model.off", program.to_str())
    };
    let crashed = import_with("kill -SEGV $$").err().unwrap();
    assert!(crashed.contains("model.off: it is damaged"), "{crashed}");
    let refused = import_with("echo 'no faces' >&2; exit 1").err().unwrap();
    assert_eq!(refused, "model.off: no faces");

    let saved = folder.join("saved.ember");
    std::fs::write(&saved, files::write_ember(&lopsided_model())).unwrap();
    let document = import_with(&format!("cat '{}'", saved.display())).unwrap();
    assert_eq!(document.parts.len(), lopsided_model().parts.len());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn damaged_files_are_refused_with_a_reason() {
    for format in FORMATS.iter().filter(|format| format.can_import()) {
        let name = format!("bad.{}", format.endings[0]);
        // These formats have no fixed start, so nearly anything can be read as one.
        if ["Raw Triangles", "Neutral File Format"].contains(&format.name) {
            continue;
        }
        let folder = std::env::temp_dir().join(format!("ember-damaged-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(&name);
        std::fs::write(&path, b"this is not a model").unwrap();
        let problem = import_path(path.to_str().unwrap(), None).err();
        std::fs::remove_file(&path).unwrap();
        assert!(problem.is_some_and(|text| text.contains(&name)), "{name} should have been refused");
    }
    let half = export(&lopsided_model(), "glb");
    let cut_short = GivenFile { name: "half.glb".to_string(), bytes: half[..half.len() / 2].to_vec() };
    assert!(import_given(&[cut_short]).is_err());
    assert!(import_given(&[GivenFile { name: "notes.txt".to_string(), bytes: Vec::new() }]).is_err());
    let refuses = |document: &Document, ending: &str, options: &str| {
        ember_engine::exchange::export(document, ending, "model", options).is_err()
    };
    assert!(refuses(&Document::default(), "glb", ""));
    assert!(refuses(&lopsided_model(), "txt", ""));
    for options in ["size 2", "scale zero", "scale 0", "scale NaN", "unit mile", "uvs maybe", "uvs"] {
        assert!(refuses(&lopsided_model(), "obj", options), "{options} should have been refused");
    }
}
