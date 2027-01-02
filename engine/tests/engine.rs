//! Checks the engine the same way the apps use it: mostly through commands.

use ember_engine::app::App;
use ember_engine::commands::run;
use ember_engine::gizmo::Handle;
use ember_engine::files;
use ember_engine::mesh::Mesh;
use ember_engine::scene_colors;
use ember_engine::state::{describe, describe_drag};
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
    let island_count = uv_map.island_count;
    println!("{island_count} islands, {used} used, {}", describe(&mut app));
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
}

#[test]
fn broken_files_are_refused_with_a_reason() {
    assert!(files::read_ember("hello").unwrap_err().contains("not an Ember Model file"));
    let missing_point = "ember 1\npart A\nv 0 0 0\nf 0 1 2\n";
    assert!(files::read_ember(missing_point).unwrap_err().contains("Line 4"));
    assert!(files::read_ember("ember 1\npart A\nv 0 0 nan\n").is_err());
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
        let _ = describe(&mut app);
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
    assert!(describe_drag(&app).contains("Rotate Z 90.0"));
    app.pointer_up();
    assert!(describe_drag(&app).is_empty());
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
fn the_size_of_even_steps_can_be_chosen() {
    let mut app = app_with_gizmo("move");
    run(&mut app, "prefer move-step 0.25").unwrap();
    let before = placement(&app).position;
    let from = gizmo_place(&app, vec3(0.0, 0.0, 60.0));
    app.pointer_down(from.0, from.1, true, 0);
    app.pointer_move(from.0, from.1 - 80.0, CONTROL_KEY);
    app.pointer_up();
    let steps = (placement(&app).position.z - before.z) / 0.25;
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

/// The lists for drawing the active part, as an app would hold them.
fn drawn_lists(app: &mut App) -> (Vec<f32>, Vec<u32>, Vec<u32>) {
    app.build_item(app.document.active_part, 0);
    (app.buffers.points.clone(), app.buffers.triangles.clone(), app.buffers.lines.clone())
}

#[test]
fn moving_a_part_keeps_its_triangle_and_line_lists() {
    let mut app = app_with_gizmo("move");
    let (points_before, triangles_before, lines_before) = drawn_lists(&mut app);
    let layout_version = app.item_layout_version(0);

    let from = gizmo_place(&app, vec3(0.0, 0.0, 60.0));
    drag(&mut app, from, (from.0, from.1 - 40.0), 0);
    app.build_item(0, layout_version);
    assert_eq!(app.item_layout_version(0), layout_version);
    assert_ne!(app.buffers.points, points_before);

    // Building everything again gives the same lists that were kept.
    let (_, triangles, lines) = drawn_lists(&mut app);
    assert_eq!((triangles, lines), (triangles_before, lines_before));
}

#[test]
fn moving_faces_works_out_sharp_edges_when_the_drag_ends() {
    let mut app = app_with_gizmo("move");
    run(&mut app, "select mode face").unwrap();
    app.selected_faces[..16].fill(true);
    app.build_item(0, 0);
    let version_before = app.item_layout_version(0);

    let from = gizmo_place(&app, vec3(0.0, 0.0, 60.0));
    app.pointer_down(from.0, from.1, true, 0);
    app.pointer_move(from.0, from.1 - 50.0, 0);
    app.build_item(0, version_before);
    assert_eq!(app.item_layout_version(0), version_before);

    app.pointer_up();
    app.build_item(0, version_before);
    assert_ne!(app.item_layout_version(0), version_before);
}

#[test]
fn hovering_only_asks_for_a_new_picture_when_the_highlight_changes() {
    let mut app = app_with_gizmo("move");
    let (x, y) = gizmo_place(&app, vec3(0.0, 0.0, 60.0));
    assert!(!app.pointer_move(5.0, 5.0, 0));
    assert!(app.pointer_move(x, y, 0));
    assert!(!app.pointer_move(x, y - 1.0, 0));
    assert!(app.pointer_move(5.0, 5.0, 0));
    assert!(!app.clear_hover());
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

fn assert_same_point(actual: (f32, f32), expected: (f32, f32)) {
    let distance = (actual.0 - expected.0).hypot(actual.1 - expected.1);
    assert!(distance < 0.1, "{actual:?} should be {expected:?}");
}

#[test]
fn zooming_keeps_the_surface_under_the_pointer_in_place() {
    let mut app = app_with("box");
    let pointer = (360.0, 330.0);
    let place_under_pointer = |app: &App| {
        let (index, hit) = app.find_part_at(pointer.0, pointer.1).expect("the pointer should be on the box");
        app.document.parts[index].placement.converter().point_to_scene(hit.point)
    };
    let place = place_under_pointer(&app);
    let old_depth = (app.camera.eye() - place).length();
    for factor in [0.9, 0.5, 0.7, 1.3] {
        app.zoom_at(factor, pointer.0, pointer.1);
        assert_same_point(app.camera.project(place).unwrap(), pointer);
        assert_near(place_under_pointer(&app), place);
    }
    let new_depth = (app.camera.eye() - place).length();
    assert!((new_depth / old_depth - 0.9 * 0.5 * 0.7 * 1.3).abs() < 0.001);
}

#[test]
fn zooming_over_empty_space_keeps_the_place_there() {
    let mut app = app_with("box");
    let pointer = (20.0, 30.0);
    assert!(app.find_part_at(pointer.0, pointer.1).is_none());
    let place = app.camera.place_at_target_depth(pointer.0, pointer.1);
    assert_same_point(app.camera.project(place).unwrap(), pointer);
    app.zoom_at(0.6, pointer.0, pointer.1);
    assert_same_point(app.camera.project(place).unwrap(), pointer);
}

#[test]
fn zooming_stops_at_the_nearest_distance_without_sliding() {
    let mut app = app_with("box");
    for _ in 0..200 {
        app.zoom_at(0.8, 360.0, 330.0);
    }
    let target = app.camera.target;
    app.zoom_at(0.8, 360.0, 330.0);
    assert_near(app.camera.target, target);
    assert!(app.camera.distance > 0.0);
}

#[test]
fn zooming_the_layout_keeps_the_place_under_the_pointer() {
    let mut app = app_with("box");
    // At the start, 600 points show a height of 1.12 around the middle.
    let place_at = |app: &App, x: f32, y: f32| {
        let size = app.uv_view.height / app.uv_view.height_points;
        (app.uv_view.center[0] + (x - 300.0) * size, app.uv_view.center[1] - (y - 300.0) * size)
    };
    let before = place_at(&app, 120.0, 450.0);
    app.uv_zoom_at(0.5, 120.0, 450.0);
    let after = place_at(&app, 120.0, 450.0);
    assert_eq!(app.uv_view.height, 0.56);
    assert!((before.0 - after.0).abs() < 0.0001 && (before.1 - after.1).abs() < 0.0001);
}

#[test]
fn preferences_change_how_the_camera_turns() {
    let mut app = app_with("box");
    let start = app.camera.turn_degrees;
    app.camera.orbit(10.0, 0.0);
    let normal_turn = app.camera.turn_degrees - start;
    run(&mut app, "prefer orbit-speed 2").unwrap();
    app.camera.orbit(10.0, 0.0);
    let fast_turn = app.camera.turn_degrees - start - normal_turn;
    assert!((fast_turn - normal_turn * 2.0).abs() < 0.001);

    run(&mut app, "prefer smooth-turns 0").unwrap();
    run(&mut app, "view top").unwrap();
    assert_eq!(app.camera.tilt_degrees, 90.0);
    assert!(!app.camera.step(0.02));
}

#[test]
fn the_grid_can_be_reset() {
    let mut app = app_with("box");
    let normal_grid = app.grid.clone();
    run(&mut app, "grid unit cm").unwrap();
    run(&mut app, "grid infinite 1").unwrap();
    assert_ne!(app.grid, normal_grid);
    run(&mut app, "grid reset").unwrap();
    assert_eq!(app.grid, normal_grid);
}

#[test]
fn preferences_outside_their_limits_are_refused() {
    let mut app = app_with("box");
    for command in ["prefer orbit-speed 0", "prefer move-step -1", "prefer turn-step", "prefer tea 1"] {
        assert!(run(&mut app, command).is_err(), "{command} should be refused");
    }
    assert_eq!(app.camera.orbit_speed, 1.0);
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

// ----- Groups, and picking several parts -----

fn app_with_sample() -> App {
    let mut app = App::default();
    app.camera.view_width = 800.0;
    app.camera.view_height = 600.0;
    app.open(files::read_ember(SAMPLE).unwrap());
    app
}

#[test]
fn several_parts_can_be_picked_hidden_copied_and_deleted() {
    let mut app = app_with_sample();
    run(&mut app, "select parts 4 1 2").unwrap();
    assert_eq!(app.document.active_part, 4);
    assert_eq!(app.picked_indexes(), [1, 2, 4]);

    run(&mut app, "parts show 0 1 2 4").unwrap();
    assert!(!app.document.parts[1].is_visible);
    assert!(app.document.parts[3].is_visible);

    run(&mut app, "part duplicate").unwrap();
    assert_eq!(app.picked_indexes(), [8, 9, 10]);
    assert!(app.is_part_selected());

    run(&mut app, "part delete").unwrap();
    assert_eq!(app.document.parts.len(), 8);
    assert!(app.picked_parts.is_empty());

    run(&mut app, "undo").unwrap();
    assert_eq!(app.document.parts.len(), 11);
    assert!(run(&mut app, "select parts").is_err());
    assert!(run(&mut app, "select parts 99").is_err());
    assert!(run(&mut app, "parts show 0 99").is_err());
}

#[test]
fn shift_and_click_picks_more_parts_or_lets_go() {
    let mut app = app_with("box");
    run(&mut app, "part add sphere").unwrap();
    run(&mut app, "place position 3 0 0").unwrap();
    run(&mut app, "view front").unwrap();
    run(&mut app, "view frame").unwrap();
    app.camera.finish_turning();
    let places: Vec<(f32, f32)> = app
        .document
        .parts
        .iter()
        .map(|part| {
            let (low, high) = part.scene_bounds();
            app.camera.project((low + high) * 0.5).unwrap()
        })
        .collect();
    let click = |app: &mut App, place: (f32, f32), keys: u32| {
        app.pointer_down(place.0, place.1, true, keys);
        app.pointer_up();
    };

    click(&mut app, places[0], 0);
    assert_eq!(app.picked_indexes(), [0]);
    click(&mut app, places[1], 1);
    assert_eq!(app.picked_indexes(), [0, 1]);
    assert_eq!(app.document.active_part, 1);
    // Letting go of the active part makes another picked part active.
    click(&mut app, places[1], 1);
    assert_eq!(app.picked_indexes(), [0]);
    assert_eq!(app.document.active_part, 0);
}

#[test]
fn a_gizmo_moves_every_picked_part() {
    let mut app = app_with_gizmo("move");
    run(&mut app, "part add sphere").unwrap();
    run(&mut app, "select parts 0 1").unwrap();
    let before: Vec<Vec3> = app.document.parts.iter().map(|part| part.placement.position).collect();
    let start = gizmo_place(&app, vec3(50.0, 0.0, 0.0));
    drag(&mut app, start, (start.0 + 60.0, start.1), 0);
    let first_move = app.document.parts[0].placement.position - before[0];
    let second_move = app.document.parts[1].placement.position - before[1];
    assert!(first_move.length() > 0.05);
    assert_near(first_move, second_move);
}

#[test]
fn groups_hold_parts_until_they_are_empty() {
    let mut app = app_with_sample();
    run(&mut app, "select parts 2 3").unwrap();
    run(&mut app, "group make Eyes").unwrap();
    let group = app.document.groups[0].id;
    assert_eq!(app.document.parts[2].group_id, Some(group));
    assert_eq!(app.document.parts[3].group_id, Some(group));
    assert_eq!(app.document.parts[0].group_id, None);

    run(&mut app, "select part 0").unwrap();
    run(&mut app, &format!("group add {group}")).unwrap();
    run(&mut app, &format!("group rename {group} Face parts")).unwrap();
    assert_eq!(app.document.parts[0].group_id, Some(group));
    assert_eq!(app.document.groups[0].name, "Face parts");

    run(&mut app, "group leave").unwrap();
    assert_eq!(app.document.parts[0].group_id, None);

    // The group goes when its last part does, and Undo brings it back.
    run(&mut app, "select parts 2 3").unwrap();
    run(&mut app, "part delete").unwrap();
    assert!(app.document.groups.is_empty());
    run(&mut app, "undo").unwrap();
    assert_eq!(app.document.groups.len(), 1);

    run(&mut app, &format!("group remove {group}")).unwrap();
    assert!(app.document.groups.is_empty());
    assert_eq!(app.document.parts.len(), 8);
    assert!(run(&mut app, "group add 50").is_err());
}

#[test]
fn groups_are_saved_and_survive_appending() {
    let mut app = app_with_sample();
    assert!(files::write_ember(&app.document).starts_with("ember 1\n"));
    run(&mut app, "select parts 4").unwrap();
    run(&mut app, "group make Mouth").unwrap();
    run(&mut app, "select parts 1 7").unwrap();
    run(&mut app, "group make All horns").unwrap();
    let text = files::write_ember(&app.document);
    assert!(text.starts_with("ember 2\n"));

    let copy = files::read_ember(&text).unwrap();
    let group_names = |parts: &[usize], document: &ember_engine::document::Document| -> Vec<String> {
        parts
            .iter()
            .map(|index| {
                let id = document.parts[*index].group_id.unwrap();
                document.groups.iter().find(|group| group.id == id).unwrap().name.clone()
            })
            .collect()
    };
    assert_eq!(group_names(&[4, 1, 7], &copy), ["Mouth", "All horns", "All horns"]);

    app.append(copy, "Append");
    assert_eq!(app.document.groups.len(), 4);
    assert_eq!(group_names(&[1, 12, 15], &app.document), ["All horns", "Mouth 2", "All horns 2"]);
}

#[test]
fn the_state_lists_groups_picked_parts_and_face_quality() {
    let mut app = app_with("box");
    run(&mut app, "part add sphere").unwrap();
    run(&mut app, "select parts 0 1").unwrap();
    run(&mut app, "group make Shapes").unwrap();
    run(&mut app, "place scale 2 1 1").unwrap();
    let state = describe(&mut app);
    assert!(state.contains("\"selectedParts\":[0,1]"));
    assert!(state.contains("\"groups\":[{\"id\":1,\"name\":\"Shapes\"}]"));
    assert!(state.contains("\"group\":1"));
    assert!(state.contains("\"activeDetails\":{\"size\":["));
}

// ----- The theme -----

#[test]
fn the_light_theme_changes_the_line_colors_and_nothing_else() {
    let mut app = app_with("box");
    let change_count = app.change_count;
    app.build_floor();
    let dark_lines = app.line_points.clone();

    run(&mut app, "theme light").unwrap();
    app.build_floor();
    assert_eq!(app.line_points.len(), dark_lines.len());
    assert_ne!(app.line_points, dark_lines);
    assert_eq!(app.change_count, change_count, "the document has not changed");

    run(&mut app, "new").unwrap();
    assert_eq!(app.scene_colors, scene_colors::LIGHT, "a new document keeps the theme");

    run(&mut app, "theme dark").unwrap();
    assert_eq!(app.scene_colors, scene_colors::DARK);
    assert!(run(&mut app, "theme purple").is_err());
}
