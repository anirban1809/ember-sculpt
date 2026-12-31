//! Checks the engine the same way the apps use it: mostly through commands.

use ember_engine::app::App;
use ember_engine::commands::run;
use ember_engine::gizmo::Handle;
use ember_engine::files;
use ember_engine::mesh::Mesh;
use ember_engine::state::describe;
use ember_engine::unwrap::flat_area;
use ember_engine::vector::{vec3, Placement, Vec3};

const SAMPLE: &str = include_str!("../../sample/drake-head.ember");

fn app_with(shape: &str) -> App {
    let mut app = App::default();
    app.camera.view_width = 800.0;
    app.camera.view_height = 600.0;
    run(&mut app, &format!("part add {shape}")).unwrap();
    app
}

fn active_mesh(app: &App) -> &Mesh {
    &app.document.active().unwrap().mesh
}

/// The space inside a closed mesh. Negative if its faces point inward.
fn volume(mesh: &Mesh) -> f32 {
    let mut total = 0.0;
    for face in 0..mesh.face_count() {
        let points = mesh.face(face);
        let a = mesh.positions[points[0] as usize];
        for index in 1..points.len() - 1 {
            let b = mesh.positions[points[index] as usize];
            let c = mesh.positions[points[index + 1] as usize];
            total += a.dot(b.cross(c)) / 6.0;
        }
    }
    total
}

/// A mesh is closed when every edge has a face on both sides.
fn is_closed(mesh: &Mesh) -> bool {
    let faces = mesh.faces_by_edge();
    faces.keys().all(|(from, to)| faces.contains_key(&(*to, *from)))
}

/// Drags the pointer across the main view in small steps.
fn drag(app: &mut App, from: (f32, f32), to: (f32, f32), keys: u32) {
    const STEPS: usize = 12;
    app.pointer_down(from.0, from.1, true, keys);
    for step in 1..=STEPS {
        let share = step as f32 / STEPS as f32;
        app.pointer_move(from.0 + (to.0 - from.0) * share, from.1 + (to.1 - from.1) * share, keys);
    }
    app.pointer_up();
}

#[test]
fn solid_shapes_are_closed_and_face_outward() {
    for shape in ["box", "sphere", "cylinder", "cone", "torus"] {
        let app = app_with(shape);
        assert!(is_closed(active_mesh(&app)), "{shape} has a hole");
        assert!(volume(active_mesh(&app)) > 0.0, "{shape} is inside out");
    }
}

#[test]
fn sample_parts_are_closed_and_face_outward() {
    let document = files::read_ember(SAMPLE).unwrap();
    assert_eq!(document.parts.len(), 8);
    for part in &document.parts {
        // The pupils are thin patches lying on the eyes, so they are open.
        if part.name == "Pupils" {
            continue;
        }
        assert!(is_closed(&part.mesh), "{} has a hole", part.name);
        assert!(volume(&part.mesh) > 0.0, "{} is inside out", part.name);
    }
}

#[test]
fn extrude_adds_volume_and_can_be_undone() {
    let mut app = app_with("box");
    let before = active_mesh(&app).clone();
    run(&mut app, "select mode face").unwrap();
    // The first 16 faces of the box are one whole side.
    app.selected_faces[..16].fill(true);
    run(&mut app, "face extrude 0.5").unwrap();
    assert!(is_closed(active_mesh(&app)));
    assert!((volume(active_mesh(&app)) - 1.5).abs() < 0.05);
    assert_eq!(app.selected_face_count(), 16);

    run(&mut app, "undo").unwrap();
    assert_eq!(active_mesh(&app).face_count(), before.face_count());
    run(&mut app, "redo").unwrap();
    assert!((volume(active_mesh(&app)) - 1.5).abs() < 0.05);
}

#[test]
fn inset_keeps_the_shape() {
    let mut app = app_with("box");
    run(&mut app, "select mode face").unwrap();
    app.selected_faces[..16].fill(true);
    run(&mut app, "face inset 0.05").unwrap();
    assert!(is_closed(active_mesh(&app)));
    assert!((volume(active_mesh(&app)) - 1.0).abs() < 0.001);
}

#[test]
fn face_tools_explain_when_nothing_is_selected() {
    let mut app = app_with("box");
    let problem = run(&mut app, "face extrude 0.5").unwrap_err();
    assert!(problem.contains("Select some faces first"));
}

#[test]
fn subdivide_makes_four_faces_from_each() {
    let mut app = app_with("box");
    let before = active_mesh(&app).face_count();
    run(&mut app, "mesh subdivide").unwrap();
    assert_eq!(active_mesh(&app).face_count(), before * 4);
    assert!(is_closed(active_mesh(&app)));
}

#[test]
fn every_brush_changes_the_model_and_undo_restores_it() {
    let brushes =
        ["clay", "blob", "move", "nudge", "twist", "smooth", "flatten", "crease", "pinch", "inflate", "scales", "mask"];
    for brush in brushes {
        let mut app = app_with("torus");
        run(&mut app, "mesh subdivide").unwrap();
        run(&mut app, "workspace sculpt").unwrap();
        run(&mut app, "brush size 80").unwrap();
        run(&mut app, &format!("brush type {brush}")).unwrap();
        let before = active_mesh(&app).clone();
        drag(&mut app, (370.0, 350.0), (440.0, 350.0), 0);
        let after = active_mesh(&app);
        let has_moved = before.positions != after.positions;
        let has_masked = before.mask != after.mask;
        assert!(has_moved || has_masked, "{brush} did nothing");
        assert!(after.positions.iter().all(|point| point.length().is_finite()), "{brush} broke the mesh");
        run(&mut app, "undo").unwrap();
        assert_eq!(before.positions, active_mesh(&app).positions, "{brush} was not undone");
    }
}

#[test]
fn mirrored_strokes_stay_symmetrical() {
    let mut app = app_with("sphere");
    run(&mut app, "view front").unwrap();
    run(&mut app, "workspace sculpt").unwrap();
    run(&mut app, "brush type blob").unwrap();
    drag(&mut app, (470.0, 260.0), (500.0, 330.0), 0);
    let mesh = active_mesh(&app);
    let (low, high) = mesh.bounds();
    assert!((low.x + high.x).abs() < 0.002, "left {} right {}", low.x, high.x);
}

#[test]
fn masked_points_do_not_move() {
    let mut app = app_with("sphere");
    run(&mut app, "workspace sculpt").unwrap();
    run(&mut app, "mask invert").unwrap();
    let before = active_mesh(&app).positions.clone();
    run(&mut app, "brush type blob").unwrap();
    drag(&mut app, (390.0, 300.0), (430.0, 320.0), 0);
    assert_eq!(before, active_mesh(&app).positions);
}

#[test]
fn dragging_empty_space_turns_the_view() {
    let mut app = app_with("sphere");
    run(&mut app, "workspace sculpt").unwrap();
    let before = app.camera.turn_degrees;
    drag(&mut app, (5.0, 5.0), (60.0, 5.0), 0);
    assert_ne!(before, app.camera.turn_degrees);
}

#[test]
fn new_cage_is_even_closed_and_near_the_target() {
    let mut app = App::default();
    app.open(files::read_ember(SAMPLE).unwrap());
    run(&mut app, "workspace topology").unwrap();
    let old_volume = volume(active_mesh(&app));
    run(&mut app, "cage build 8000 6").unwrap();
    run(&mut app, "cage replace").unwrap();
    let mesh = active_mesh(&app);
    let face_count = mesh.face_count();
    assert!((6000..10000).contains(&face_count), "got {face_count} faces");
    assert!((0..face_count).all(|face| mesh.face(face).len() == 4));
    assert!(is_closed(mesh));
    let change = (volume(mesh) - old_volume).abs() / old_volume;
    assert!(change < 0.03, "volume changed by {change}");
}

#[test]
fn cut_join_and_overlap_give_the_right_volume() {
    // Two boxes of size 1, overlapping by half.
    for (how, expected) in [("join", 1.5), ("cut", 0.5), ("overlap", 0.5)] {
        let mut app = app_with("box");
        run(&mut app, "part add box").unwrap();
        run(&mut app, "place position 0.5 0 0").unwrap();
        run(&mut app, "select part 0").unwrap();
        run(&mut app, &format!("combine {how} 1 64")).unwrap();
        assert_eq!(app.document.parts.len(), 1);
        let result = volume(active_mesh(&app));
        assert!((result - expected).abs() < 0.06, "{how} gave {result}");
    }
}

#[test]
fn repeat_around_makes_a_ring() {
    let mut app = app_with("box");
    run(&mut app, "place position 3 0 0").unwrap();
    run(&mut app, "repeat 6 scene").unwrap();
    let (low, high) = active_mesh(&app).bounds();
    assert_eq!(active_mesh(&app).face_count(), 96 * 6);
    assert!((low.x + high.x).abs() < 0.001 && high.x > 3.0);
}

#[test]
fn unwrap_covers_the_square_without_leaving_it() {
    let mut app = App::default();
    app.open(files::read_ember(SAMPLE).unwrap());
    run(&mut app, "workspace uv").unwrap();
    run(&mut app, "uv unwrap 66 0.01").unwrap();
    let mesh = active_mesh(&app);
    let uv_map = mesh.uv_map.as_ref().unwrap();
    assert!(uv_map.corner_positions.iter().flatten().all(|value| (0.0..=1.0).contains(value)));
    let used: f32 = (0..mesh.face_count()).map(|face| flat_area(mesh, uv_map, face)).sum();
    assert!(used > 0.3, "only {used} of the square is used");
    println!("{} islands, {used} used, {}", uv_map.island_count, describe(&app));
}

#[test]
fn files_survive_a_round_trip() {
    let mut app = App::default();
    app.open(files::read_ember(SAMPLE).unwrap());
    run(&mut app, "place position 1 2 3").unwrap();
    run(&mut app, "uv unwrap 66 0.01").unwrap();
    let text = files::write_ember(&app.document);
    let again = files::read_ember(&text).unwrap();
    assert_eq!(files::write_ember(&again), text);
    assert!(again.parts[0].mesh.uv_map.is_some());

    let obj = files::write_obj(&app.document);
    let imported = files::read_obj(&obj, "Test").unwrap();
    assert_eq!(imported.parts.len(), app.document.parts.len());
    assert_eq!(imported.parts[0].mesh.face_count(), app.document.parts[0].mesh.face_count());
    assert!(volume(&imported.parts[0].mesh) > 0.0);
}

#[test]
fn broken_files_are_refused_with_a_reason() {
    assert!(files::read_ember("hello").unwrap_err().contains("not an Ember Model file"));
    let missing_point = "ember 1\npart A\nv 0 0 0\nf 0 1 2\n";
    assert!(files::read_ember(missing_point).unwrap_err().contains("Line 4"));
    assert!(files::read_ember("ember 1\npart A\nv 0 0 nan\n").is_err());
    assert!(files::read_obj("f 1 2 9\n", "A").is_err());
}

#[test]
fn commands_with_no_parts_fail_politely() {
    let commands = [
        "part delete", "part duplicate", "face extrude 1", "mesh subdivide", "mesh mirror", "mask clear",
        "cage build 1000 2", "cage replace", "uv unwrap 60 0.01", "view focus", "repeat 4 scene",
        "combine cut 1 64", "select part 3", "part show 9 1", "place position 0 0 0",
    ];
    for command in commands {
        let mut app = App::default();
        assert!(run(&mut app, command).is_err(), "{command} should have failed");
    }
    let mut app = App::default();
    for command in ["undo", "redo", "select all", "select grow", "view frame", "color density", ""] {
        let _ = run(&mut app, command);
        let _ = describe(&app);
    }
}

// ----- Gizmos -----

const CONTROL_KEY: u32 = 2;

/// A turned, moved and stretched box, with one of the gizmo tools chosen.
fn app_with_gizmo(tool: &str) -> App {
    let mut app = app_with("box");
    run(&mut app, "place position 0.3 -0.2 0.4").unwrap();
    run(&mut app, &format!("tool {tool}")).unwrap();
    app
}

/// Where a place near the gizmo is on screen. The offset is in screen points
/// along the gizmo's own axes.
fn gizmo_place(app: &App, offset: Vec3) -> (f32, f32) {
    let gizmo = app.gizmo().unwrap();
    let size = app.camera.scene_size_of_point(gizmo.pivot);
    let place = gizmo.axes[0] * offset.x + gizmo.axes[1] * offset.y + gizmo.axes[2] * offset.z;
    app.camera.project(gizmo.pivot + place * size).unwrap()
}

fn placement(app: &App) -> Placement {
    app.document.active().unwrap().placement
}

fn assert_near(actual: Vec3, expected: Vec3) {
    assert!((actual - expected).length() < 0.002, "{actual:?} should be {expected:?}");
}

/// The middle of the active part in the scene.
fn middle(app: &App) -> Vec3 {
    let (low, high) = active_mesh(app).bounds();
    placement(app).converter().point_to_scene((low + high) * 0.5)
}

#[test]
fn places_on_screen_match_the_pointer_rays() {
    let app = app_with("box");
    let place = vec3(0.4, -0.3, 0.2);
    let (x, y) = app.camera.project(place).unwrap();
    let ray = app.camera.ray_through(x, y);
    let distance = (place - ray.origin).length();
    assert_near(ray.origin + ray.direction * distance, place);
}

#[test]
fn move_arrows_only_move_along_their_own_axis() {
    for (axis, direction) in [vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0), vec3(0.0, 0.0, 1.0)].into_iter().enumerate() {
        let mut app = app_with_gizmo("move");
        let before = placement(&app).position;
        let from = gizmo_place(&app, direction * 60.0);
        let to = gizmo_place(&app, direction * 130.0);
        assert_eq!(app.gizmo().unwrap().handle_at(&app.camera, from.0, from.1), Some(Handle::Axis(axis)));
        let expected = before + direction * (70.0 * app.camera.scene_size_of_point(before));
        drag(&mut app, from, to, 0);
        assert_near(placement(&app).position, expected);

        run(&mut app, "undo").unwrap();
        assert_near(placement(&app).position, before);
    }
}

#[test]
fn move_squares_keep_one_axis_still() {
    let mut app = app_with_gizmo("move");
    run(&mut app, "view home").unwrap();
    app.camera.finish_turning();
    app.camera.orbit(0.0, 60.0);
    let before = placement(&app).position;
    let from = gizmo_place(&app, vec3(35.0, 35.0, 0.0));
    assert_eq!(app.gizmo().unwrap().handle_at(&app.camera, from.0, from.1), Some(Handle::Square(2)));
    drag(&mut app, from, (from.0 + 40.0, from.1 + 25.0), 0);
    let after = placement(&app).position;
    assert!((after.z - before.z).abs() < 0.0001);
    assert!((after.x - before.x).abs() > 0.01 && (after.y - before.y).abs() > 0.01);
}

#[test]
fn rings_turn_the_part_around_its_middle() {
    let mut app = app_with_gizmo("rotate");
    app.camera.orbit(0.0, 120.0);
    let middle_before = middle(&app);
    // A quarter turn around Z, from the X side to the Y side of the ring.
    // Starting a little off the X axis avoids the place where two rings cross.
    let start_angle = -0.9f32;
    let mut points = Vec::new();
    for step in 0..=30 {
        let angle = start_angle + std::f32::consts::FRAC_PI_2 * step as f32 / 30.0;
        points.push(gizmo_place(&app, vec3(angle.cos(), angle.sin(), 0.0) * 84.0));
    }
    assert_eq!(app.gizmo().unwrap().handle_at(&app.camera, points[0].0, points[0].1), Some(Handle::Axis(2)));
    app.pointer_down(points[0].0, points[0].1, true, 0);
    for point in &points {
        app.pointer_move(point.0, point.1, 0);
    }
    assert!(describe(&app).contains("Rotate Z 90.0"));
    app.pointer_up();
    assert!((placement(&app).rotation_degrees - vec3(0.0, 0.0, 90.0)).length() < 0.05);
    assert_near(middle(&app), middle_before);
}

#[test]
fn a_ring_seen_from_the_side_can_be_turned() {
    let mut app = app_with_gizmo("rotate");
    run(&mut app, "view front").unwrap();
    app.camera.finish_turning();
    // From the front, the Z ring is a flat line across the middle.
    let from = gizmo_place(&app, vec3(15.0, -82.0, 0.0));
    drag(&mut app, from, (from.0 + 60.0, from.1), 0);
    let rotation = placement(&app).rotation_degrees;
    assert!(rotation.z > 20.0 && rotation.z < 70.0, "turned by {rotation:?}");
    assert!(rotation.x.abs() < 0.01 && rotation.y.abs() < 0.01);
}

#[test]
fn scale_boxes_stretch_one_axis_and_keep_the_middle() {
    let mut app = app_with_gizmo("scale");
    run(&mut app, "place rotation 0 0 30").unwrap();
    let middle_before = middle(&app);
    let from = gizmo_place(&app, vec3(0.0, 0.0, 92.0));
    let to = gizmo_place(&app, vec3(0.0, 0.0, 138.0));
    drag(&mut app, from, to, 0);
    assert_near(placement(&app).scale, vec3(1.0, 1.0, 1.5));
    assert_near(middle(&app), middle_before);

    let center = gizmo_place(&app, Vec3::ZERO);
    drag(&mut app, center, (center.0 + 120.0, center.1), 0);
    assert_near(placement(&app).scale, vec3(2.0, 2.0, 3.0));
}

#[test]
fn control_snaps_to_even_steps() {
    let mut app = app_with_gizmo("move");
    let before = placement(&app).position;
    let from = gizmo_place(&app, vec3(0.0, 0.0, 60.0));
    app.pointer_down(from.0, from.1, true, 0);
    app.pointer_move(from.0, from.1 - 47.0, CONTROL_KEY);
    app.pointer_up();
    let steps = (placement(&app).position.z - before.z) / 0.1;
    assert!(steps > 0.5 && (steps - steps.round()).abs() < 0.001, "moved {steps} steps");
}

#[test]
fn gizmo_moves_selected_faces_and_leaves_the_part_in_place() {
    let mut app = app_with_gizmo("move");
    run(&mut app, "select mode face").unwrap();
    app.selected_faces[..16].fill(true);
    let placement_before = placement(&app);
    let from = gizmo_place(&app, vec3(0.0, 0.0, 60.0));
    drag(&mut app, from, (from.0, from.1 - 50.0), 0);
    assert_eq!(placement(&app), placement_before);
    assert_eq!(app.selected_face_count(), 16);
    let (low, high) = active_mesh(&app).bounds();
    assert!(high.z - low.z > 1.05);
}

#[test]
fn the_gizmo_can_follow_the_part() {
    let mut app = app_with_gizmo("move");
    run(&mut app, "place rotation 0 0 90").unwrap();
    assert_near(app.gizmo().unwrap().axes[0], vec3(1.0, 0.0, 0.0));
    run(&mut app, "axes local").unwrap();
    assert_near(app.gizmo().unwrap().axes[0], vec3(0.0, 1.0, 0.0));
}

#[test]
fn any_turn_can_be_stored_as_a_rotation() {
    let start = Placement { rotation_degrees: vec3(20.0, 50.0, -70.0), ..Placement::default() };
    for axis in [vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0), vec3(0.0, 0.0, 1.0), vec3(1.0, 1.0, -1.0).normalized()] {
        for step in 0..12 {
            let radians = step as f32 * 0.55;
            let turned = start.turned_around(Vec3::ZERO, axis, radians);
            for (before, after) in start.axes().into_iter().zip(turned.axes()) {
                assert_near(after, before.rotated_around(axis, radians));
            }
        }
    }
    // Pointing straight up is a special case.
    let upright = Placement::default().turned_around(Vec3::ZERO, vec3(0.0, 1.0, 0.0), -std::f32::consts::FRAC_PI_2);
    assert_near(upright.axes()[0], vec3(0.0, 0.0, 1.0));
}

#[test]
fn clicks_select_but_drags_beside_the_gizmo_only_orbit() {
    let mut app = app_with_gizmo("move");
    run(&mut app, "select mode face").unwrap();
    app.selected_faces[..16].fill(true);
    let edits = app.history.edit_count;

    drag(&mut app, (10.0, 10.0), (60.0, 20.0), 0);
    assert_eq!(app.selected_face_count(), 16);
    assert_eq!(app.history.edit_count, edits);

    let middle_of_box = app.camera.project(middle(&app)).unwrap();
    app.pointer_down(middle_of_box.0 - 25.0, middle_of_box.1 + 25.0, true, 0);
    app.pointer_up();
    assert_eq!(app.selected_face_count(), 1);
}

#[test]
fn undo_in_the_middle_of_a_drag_stays_undone() {
    let mut app = app_with_gizmo("move");
    let before = placement(&app).position;
    let from = gizmo_place(&app, vec3(0.0, 0.0, 60.0));
    app.pointer_down(from.0, from.1, true, 0);
    app.pointer_move(from.0, from.1 - 30.0, 0);
    run(&mut app, "undo").unwrap();
    app.pointer_move(from.0, from.1 - 60.0, 0);
    app.pointer_up();
    assert_near(placement(&app).position, before);
}

#[test]
fn the_gizmo_is_only_drawn_when_it_can_be_used() {
    let mut app = app_with_gizmo("rotate");
    app.build_gizmo();
    assert!(!app.line_points.is_empty());
    for command in ["tool select", "workspace sculpt"] {
        let mut app = app_with_gizmo("rotate");
        run(&mut app, command).unwrap();
        app.build_gizmo();
        assert!(app.line_points.is_empty(), "still drawn after \"{command}\"");
    }
}

#[test]
fn faces_can_be_selected_from_both_sides() {
    let mut app = app_with("plane");
    run(&mut app, "select mode face").unwrap();
    for view in ["top", "bottom"] {
        run(&mut app, "select none").unwrap();
        run(&mut app, &format!("view {view}")).unwrap();
        app.camera.finish_turning();
        let (x, y) = app.camera.project(middle(&app) + vec3(0.05, 0.05, 0.0)).unwrap();
        app.pointer_down(x, y, true, 0);
        app.pointer_up();
        assert_eq!(app.selected_face_count(), 1, "nothing selected from the {view}");
    }
}

#[test]
fn the_nearest_side_is_selected_inside_an_open_part() {
    // A box without its top, seen from above: the click lands on the inside of
    // the bottom, which faces away from the viewer.
    let mut app = app_with("box");
    run(&mut app, "select mode face").unwrap();
    let mesh = active_mesh(&app).clone();
    for face in 0..mesh.face_count() {
        app.selected_faces[face] = mesh.face_normal(face).z > 0.9;
    }
    run(&mut app, "face delete").unwrap();
    run(&mut app, "view top").unwrap();
    app.camera.finish_turning();
    let (x, y) = app.camera.project(middle(&app) + vec3(0.05, 0.05, 0.0)).unwrap();
    app.pointer_down(x, y, true, 0);
    app.pointer_up();
    let selected = app.selected_faces.iter().position(|is_selected| *is_selected).unwrap();
    assert!(active_mesh(&app).face_normal(selected).z < -0.9);
}

// ----- The camera -----

#[test]
fn views_turn_the_camera_smoothly_and_the_short_way() {
    let mut app = app_with("box");
    app.camera.turn_degrees = 350.0;
    run(&mut app, "view front").unwrap();
    assert!(app.camera.step(0.02));
    assert!(app.camera.turn_degrees < 0.0 && app.camera.turn_degrees > -10.0);
    while app.camera.step(0.02) {}
    assert_eq!((app.camera.turn_degrees, app.camera.tilt_degrees), (0.0, 0.0));

    // Each view looks straight along one axis.
    for (view, axis, toward) in
        [("right", 0, 1.0), ("left", 0, -1.0), ("back", 1, 1.0), ("front", 1, -1.0), ("top", 2, 1.0), ("bottom", 2, -1.0)]
    {
        run(&mut app, &format!("view {view}")).unwrap();
        app.camera.finish_turning();
        assert!((app.camera.axes_on_screen()[axis].z - toward).abs() < 0.0001, "{view} is wrong");
        run(&mut app, "view opposite").unwrap();
        app.camera.finish_turning();
        assert!((app.camera.axes_on_screen()[axis].z + toward).abs() < 0.0001, "opposite of {view} is wrong");
    }
}

#[test]
fn toggles_switch_back_and_forth() {
    let mut app = app_with("box");
    let was_mirrored = app.brush.is_mirrored;
    run(&mut app, "brush mirror toggle").unwrap();
    assert_ne!(app.brush.is_mirrored, was_mirrored);
    run(&mut app, "brush mirror 1").unwrap();
    assert!(app.brush.is_mirrored);
    run(&mut app, "select mode toggle").unwrap();
    assert!(app.is_selecting_faces);
}
