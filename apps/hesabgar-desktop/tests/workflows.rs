//! Headless full-workflow tests for the desktop controller and egui shell.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use eframe::egui;
use hesabgar_desktop::app::{HesabgarApp, install_persian_font};
use hesabgar_desktop::controller::{
    DEFAULT_WORKSPACE_FILE, DesktopController, EXAMPLES, MAX_WORKSPACE_FILE_BYTES,
    MotionPreference, Shortcut, SolveCommand, parse_motion_flag,
};
use hesabgar_desktop::i18n::Language;
use hesabgar_workspace::{ObjectId, ObjectKind, Point, Workspace};

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

fn temp_workspace(name: &str) -> PathBuf {
    let counter = NEXT_TEMP.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("hesabgar-v08-{}-{}", std::process::id(), counter));
    fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn cleanup(path: &Path) {
    if let Some(parent) = path.parent() {
        let _ = fs::remove_dir_all(parent);
    }
}

fn controller(name: &str) -> DesktopController {
    DesktopController::with_workspace_path(temp_workspace(name))
}

fn add_equation(controller: &mut DesktopController, content: &str) -> ObjectId {
    let id = controller.add_object(ObjectKind::Equation).unwrap();
    assert!(controller.set_content(id, content));
    id
}

fn add_expression(controller: &mut DesktopController, content: &str) -> ObjectId {
    let id = controller.add_object(ObjectKind::Expression).unwrap();
    assert!(controller.set_content(id, content));
    id
}

#[test]
fn full_equation_solving_and_stepping_workflow() {
    let mut app = controller("solve.hesab");
    let id = add_equation(&mut app, "2*x + 5 = 15");
    assert_eq!(app.selected(), Some(id));
    assert!(app.start_solve(id));
    let session = app.solve_session(id).unwrap();
    assert_eq!(session.current_step_index(), 0);
    assert_eq!(session.step_count(), 4);
    assert_eq!(session.current_display(), "5 + 2*x = 15");
    assert!(app.status().contains("Solve ready"));

    assert!(app.handle_shortcut(Shortcut::NextStep));
    assert_eq!(
        app.solve_session(id).unwrap().current_display(),
        "2*x = 15 - 5"
    );
    assert!(app.handle_shortcut(Shortcut::NextStep));
    assert_eq!(app.solve_session(id).unwrap().current_display(), "2*x = 10");
    assert!(app.go_to_solve_step(id, 3));
    assert_eq!(
        app.solve_session(id).unwrap().current_display(),
        "x = 10 / 2"
    );
    assert!(app.handle_shortcut(Shortcut::PreviousStep));
    assert_eq!(app.solve_session(id).unwrap().current_step_index(), 2);
    assert!(app.handle_shortcut(Shortcut::FinishSteps));
    let session = app.solve_session(id).unwrap();
    assert!(session.is_at_end());
    assert_eq!(session.current_display(), "x = 5");
    assert_eq!(session.display_solution(), "x = 5");
    assert_eq!(session.verification(), "verified_against_original");
    assert!(app.handle_shortcut(Shortcut::ResetSteps));
    assert_eq!(app.solve_session(id).unwrap().current_step_index(), 0);
    assert!(!app.handle_shortcut(Shortcut::PreviousStep));

    assert_eq!(app.copy_result_text().as_deref(), Some("x = 5"));
    let steps = app.copy_steps_text().unwrap();
    assert!(steps.contains("2*x = 15 - 5"));
    assert!(steps.contains("Result: x = 5"));
    assert!(app.accessibility_summary().contains("Equation #"));
    assert!(app.accessibility_summary().contains("step 0 of 4"));
    cleanup(app.workspace_path());
}

#[test]
fn symbol_selector_and_error_guidance_work_without_a_window() {
    let mut app = controller("symbol.hesab");
    let id = add_equation(&mut app, "y + 1 = 3");
    assert!(app.set_solve_symbol("y"));
    assert!(app.start_solve(id));
    assert!(app.apply_solve_command(id, SolveCommand::Finish));
    assert_eq!(app.solve_session(id).unwrap().display_solution(), "y = 2");
    assert!(!app.set_solve_symbol("   "));
    assert!(app.status().contains("symbol"));

    assert!(app.set_solve_symbol("x"));
    assert!(app.set_content(id, "x^2 + x - 1 = 0"));
    assert!(!app.start_solve(id));
    assert!(app.solve_session(id).is_none());
    assert!(app.solve_error(id).unwrap().contains("Solve failed"));
    assert!(app.solve_hint(id).unwrap().contains("trace scope"));

    app.set_language(Language::Persian);
    assert!(!app.start_solve(id));
    assert!(app.solve_error(id).unwrap().contains("ناموفق"));
    assert!(app.solve_hint(id).unwrap().contains("دامنه"));
    cleanup(app.workspace_path());
}

#[test]
fn expression_step_workflow_copy_export_and_insert_result() {
    let mut app = controller("expression.hesab");
    let id = add_expression(&mut app, "2*x + 3*x + 4 - 2");
    assert!(app.start_expression(id));
    let session = app.expression_session(id).unwrap();
    assert_eq!(session.current_display(), "2*x + 3*x + 4 - 2");
    assert_eq!(session.step_count(), 1);
    assert!(app.handle_shortcut(Shortcut::NextStep));
    let session = app.expression_session(id).unwrap();
    assert!(session.is_at_end());
    assert_eq!(session.current_display(), "2 + 5*x");
    assert_eq!(session.display_result(), "2 + 5*x");
    assert!(!session.current_highlights().is_empty());
    assert_eq!(app.copy_result_text().as_deref(), Some("2 + 5*x"));
    let steps = app.copy_steps_text().unwrap();
    assert!(steps.contains("1. 2*x + 3*x + 4 - 2 -> 2 + 5*x"));
    assert!(steps.contains("Result: 2 + 5*x"));

    let export_path = temp_workspace("steps.txt");
    app.export_steps_to_path(&export_path).unwrap();
    let exported = fs::read_to_string(&export_path).unwrap();
    assert!(exported.contains("Result: 2 + 5*x"));
    assert!(app.status().contains("Exported steps"));
    cleanup(&export_path);

    let result_id = app.insert_result_card().expect("result card inserted");
    assert_eq!(result_id, ObjectId::new(2));
    let card = app.workspace().object(result_id).unwrap();
    assert_eq!(card.kind(), ObjectKind::Expression);
    assert_eq!(card.content(), "2 + 5*x");
    assert!(app.workspace().has_wire(id, result_id));
    assert_eq!(app.selected(), Some(result_id));

    assert!(app.undo());
    assert!(app.workspace().object(result_id).is_none());
    assert!(app.workspace().wires().is_empty());
    assert!(app.redo());
    assert_eq!(
        app.workspace().object(result_id).unwrap().content(),
        "2 + 5*x"
    );

    let bad = add_expression(&mut app, "x +");
    assert!(!app.start_expression(bad));
    assert!(app.expression_error(bad).unwrap().contains("failed"));
    assert!(app.expression_hint(bad).unwrap().contains("syntax"));
    cleanup(app.workspace_path());
}

#[test]
fn undo_redo_and_drag_workflow_commits_one_move() {
    let mut app = controller("history.hesab");
    let id = add_expression(&mut app, "x + x");
    assert!(app.history().can_undo());
    assert!(app.set_content(id, "x + 2*x"));
    assert!(app.set_content(id, "x + 3*x"));
    assert_eq!(app.history().undo_len(), 2, "content edits coalesce");
    assert!(app.undo());
    assert_eq!(app.workspace().object(id).unwrap().content(), "x + 1");
    assert!(app.redo());
    assert_eq!(app.workspace().object(id).unwrap().content(), "x + 3*x");

    let position = app.workspace().object(id).unwrap().position();
    assert!(app.start_drag(Point::new(position.x + 10.0, position.y + 10.0)));
    assert_eq!(app.selected(), Some(id));
    assert!(app.update_drag(Point::new(
        position.x + 10.0 + 96.0,
        position.y + 10.0 + 48.0
    )));
    assert_eq!(
        app.drag().unwrap().preview,
        Point::new(position.x + 96.0, position.y + 48.0)
    );
    let undo_before_move = app.history().undo_len();
    assert!(app.finish_drag());
    assert_eq!(
        app.workspace().object(id).unwrap().position(),
        Point::new(position.x + 96.0, position.y + 48.0)
    );
    assert_eq!(app.history().undo_len(), undo_before_move + 1);
    assert!(app.drag().is_none());

    assert!(app.undo());
    assert_eq!(app.workspace().object(id).unwrap().position(), position);
    assert!(app.redo());
    assert_eq!(
        app.workspace().object(id).unwrap().position(),
        Point::new(position.x + 96.0, position.y + 48.0)
    );

    let moved = app.workspace().object(id).unwrap().position();
    assert!(app.start_drag(Point::new(moved.x + 10.0, moved.y + 10.0)));
    assert!(app.update_drag(Point::new(moved.x + 200.0, moved.y + 200.0)));
    let history_before_cancel = app.history().undo_len();
    assert!(app.handle_shortcut(Shortcut::Escape));
    assert!(app.drag().is_none());
    assert_eq!(app.history().undo_len(), history_before_cancel);
    assert!(!app.start_drag(Point::new(-9999.0, -9999.0)));
    assert_eq!(app.selected(), None);

    assert!(app.delete_object(id));
    assert!(app.workspace().object(id).is_none());
    assert!(app.undo());
    assert!(app.workspace().object(id).is_some());
    cleanup(app.workspace_path());
}

#[test]
fn save_load_round_trips_workspace_session_and_keeps_state_on_error() {
    let path = temp_workspace("roundtrip.hesab");
    let mut app = DesktopController::with_workspace_path(&path);
    let equation = add_equation(&mut app, "2*x + 5 = 15");
    let expression = add_expression(&mut app, "2*x + 3*x + 4 - 2");
    let note = app.add_object(ObjectKind::Note).unwrap();
    app.set_selected(Some(expression));
    assert!(app.connect_selected_to_next());
    assert!(app.workspace().has_wire(expression, note));
    assert!(app.set_solve_symbol("y"));
    assert!(app.set_solve_symbol("x"));
    app.set_language(Language::Persian);
    app.set_motion_preference(MotionPreference::Full);
    assert!(!app.reduced_motion());
    assert!(app.start_solve(equation));
    assert!(app.go_to_solve_step(equation, 2));
    assert!(app.start_expression(expression));
    assert!(app.handle_shortcut(Shortcut::NextStep));
    assert_eq!(
        app.expression_session(expression)
            .unwrap()
            .current_step_index(),
        1
    );
    app.set_selected(Some(expression));
    app.set_zoom(1.5);
    app.pan_by_screen(Point::new(-30.0, -20.0));
    let pan = app.viewport().pan();
    let zoom = app.viewport().zoom();
    let expected = app.workspace().clone();

    app.save_workspace();
    assert!(path.exists());
    assert!(DesktopController::session_path(&path).exists());
    assert!(app.status().contains("ذخیره"));
    let wire = fs::read_to_string(&path).unwrap();
    assert!(wire.contains("\"wires\""));

    let saved_session = app.session_state();
    assert_eq!(saved_session.language, "fa");
    assert_eq!(saved_session.solve_steps.get(&1), Some(&2));
    assert_eq!(saved_session.expression_steps.get(&2), Some(&1));

    let mut loaded = DesktopController::with_workspace_path(&path);
    assert!(loaded.load_from_path(&path));
    assert_eq!(loaded.workspace(), &expected);
    assert_eq!(loaded.language(), Language::Persian);
    assert_eq!(loaded.solve_symbol(), "x");
    assert_eq!(loaded.motion_preference(), MotionPreference::Full);
    assert!(!loaded.reduced_motion());
    assert_eq!(loaded.selected(), Some(expression));
    assert!((loaded.viewport().pan().x - pan.x).abs() < 1e-9);
    assert!((loaded.viewport().pan().y - pan.y).abs() < 1e-9);
    assert!((loaded.viewport().zoom() - zoom).abs() < 1e-9);
    assert_eq!(
        loaded.solve_session(equation).unwrap().current_step_index(),
        2
    );
    assert_eq!(
        loaded
            .expression_session(expression)
            .unwrap()
            .current_step_index(),
        1
    );
    assert!(loaded.workspace().has_wire(expression, note));
    assert!(loaded.status().contains("بارگذاری"));

    let before_failed_load = loaded.workspace().clone();
    let bad_path = temp_workspace("bad.hesab");
    fs::write(&bad_path, "not a workspace").unwrap();
    assert!(!loaded.load_from_path(&bad_path));
    assert_eq!(loaded.workspace(), &before_failed_load);
    assert!(loaded.status().contains("ناموفق"));

    let too_big = temp_workspace("big.hesab");
    let oversized = vec![b'x'; (MAX_WORKSPACE_FILE_BYTES + 1) as usize];
    fs::write(&too_big, oversized).unwrap();
    assert!(!loaded.load_from_path(&too_big));
    assert_eq!(loaded.workspace(), &before_failed_load);
    cleanup(&bad_path);
    cleanup(&too_big);
    cleanup(&path);
}

#[test]
fn legacy_workspace_and_bad_session_sidecar_are_handled_safely() {
    let path = temp_workspace("legacy.hesab");
    fs::write(
        &path,
        "hesabgar-workspace-v1:{\"next_id\":2,\"objects\":[{\"id\":1,\"kind\":\"note\",\"title\":\"n\",\"content\":\"n\",\"x\":0,\"y\":0,\"width\":240,\"height\":120}]}",
    )
    .unwrap();
    fs::write(DesktopController::session_path(&path), "bad session").unwrap();
    let mut app = DesktopController::with_workspace_path(&path);
    assert!(app.load_from_path(&path));
    assert_eq!(app.workspace().len(), 1);
    assert!(app.status().contains("ignored"));
    assert_eq!(app.selected(), None);
    assert_eq!(app.language(), Language::English);
    cleanup(&path);
}

#[test]
fn wires_auto_layout_examples_and_shortcuts_work() {
    let mut app = controller("examples.hesab");
    assert_eq!(EXAMPLES.len(), 4);
    for index in 0..EXAMPLES.len() {
        assert!(app.load_example(index));
        assert!(!app.workspace().is_empty());
        assert!(app.status().contains("Loaded example"));
    }
    assert!(!app.load_example(99));

    assert!(app.load_example(3));
    assert_eq!(app.workspace().len(), 2);
    assert!(app.workspace().has_wire(ObjectId::new(1), ObjectId::new(2)));
    app.set_selected(Some(ObjectId::new(1)));
    assert!(app.connect_selected_to_next());
    assert!(app.remove_selected_wires());
    assert!(app.workspace().wires().is_empty());
    assert!(app.connect_selected_to_next());
    assert!(app.workspace().has_wire(ObjectId::new(1), ObjectId::new(2)));
    app.set_selected(Some(ObjectId::new(2)));
    assert!(!app.connect_selected_to_next());
    assert!(app.status().contains("next object"));
    app.set_selected(None);
    assert!(!app.connect_selected_to_next());

    assert!(app.load_example(3));
    assert!(app.auto_layout());
    assert_eq!(
        app.workspace().objects()[0].position(),
        Point::new(0.0, 0.0)
    );
    assert!(app.undo());
    assert_eq!(
        app.workspace().objects()[0].position(),
        Point::new(72.0, 96.0)
    );
    assert!(app.redo());
    assert!(app.undo());

    assert!(app.load_example(2));
    let id = app.workspace().objects()[0].id();
    assert!(app.start_expression(id));
    assert!(app.handle_shortcut(Shortcut::NextStep));
    assert!(app.expression_session(id).unwrap().is_at_end());
    assert!(app.handle_shortcut(Shortcut::AutoLayout));
    assert_eq!(
        app.workspace().objects()[0].position(),
        Point::new(0.0, 0.0)
    );
    assert!(app.handle_shortcut(Shortcut::Undo));
    assert_eq!(
        app.workspace().objects()[0].position(),
        Point::new(120.0, 96.0)
    );
    assert!(app.handle_shortcut(Shortcut::Redo));
    assert_eq!(
        app.workspace().objects()[0].position(),
        Point::new(0.0, 0.0)
    );

    let save_path = app.workspace_path().to_path_buf();
    assert!(app.handle_shortcut(Shortcut::Save));
    assert!(save_path.exists());
    assert!(app.handle_shortcut(Shortcut::New));
    assert!(app.workspace().is_empty());
    assert!(app.handle_shortcut(Shortcut::Load));
    assert_eq!(app.workspace().len(), 1);
    assert!(!app.history().can_undo(), "load resets undo history");
    cleanup(&save_path);
}

#[test]
fn persian_localization_motion_preferences_and_accessibility_work() {
    assert_eq!(parse_motion_flag(Some("true")), Some(true));
    assert_eq!(parse_motion_flag(Some("off")), Some(false));
    assert_eq!(parse_motion_flag(Some("maybe")), None);
    assert_eq!(parse_motion_flag(None), None);

    let mut app = controller("persian.hesab");
    assert_eq!(app.language(), Language::English);
    app.set_language(Language::Persian);
    assert_eq!(app.language(), Language::Persian);
    assert!(app.language().is_rtl());
    assert_eq!(app.kind_label(ObjectKind::Equation), "معادله");
    assert!(app.status().contains("آماده"));
    let id = add_equation(&mut app, "2*x + 5 = 15");
    assert!(app.start_solve(id));
    assert!(app.handle_shortcut(Shortcut::NextStep));
    let summary = app.accessibility_summary();
    assert!(summary.contains("معادله #"));
    assert!(summary.contains("گام معادله 1 از 4"));
    assert!(app.status().contains("گام حل 1/4"));

    assert_eq!(app.motion_preference(), MotionPreference::Auto);
    app.set_motion_preference(MotionPreference::Reduce);
    assert!(app.reduced_motion());
    assert!(app.solve_session(id).unwrap().reduced_motion());
    assert!(app.solve_session(id).unwrap().active_animation().is_none());
    app.set_motion_preference(MotionPreference::Full);
    assert!(!app.reduced_motion());
    app.set_follow_system_motion(true);
    assert_eq!(app.motion_preference(), MotionPreference::Auto);
    app.set_motion_preference(MotionPreference::Full);
    app.set_reduced_motion(true);
    assert!(app.reduced_motion());
    assert_eq!(app.motion_preference(), MotionPreference::Reduce);

    assert_eq!(DEFAULT_WORKSPACE_FILE, "hesabgar-workspace.hesab");
    cleanup(app.workspace_path());
}

#[test]
fn workspace_path_and_session_file_helpers_are_safe() {
    let path = temp_workspace("custom-name.hesab");
    let app = DesktopController::with_workspace_path(&path);
    assert_eq!(app.workspace_path(), path.as_path());
    assert_eq!(
        DesktopController::session_path(&path),
        path.with_file_name("custom-name.hesab.session")
    );
    assert_eq!(
        app.steps_export_path(),
        path.with_file_name("custom-name.steps.txt")
    );
    let invalid = path.parent().unwrap().join("missing").join("file.hesab");
    let mut app = DesktopController::with_workspace_path(&invalid);
    assert!(app.save_to_path(&invalid).is_err());
    cleanup(&path);
}

#[test]
fn headless_egui_frames_render_english_and_persian_shells() {
    let mut controller = controller("render.hesab");
    let equation = add_equation(&mut controller, "2*x + 5 = 15");
    assert!(controller.start_solve(equation));
    assert!(controller.handle_shortcut(Shortcut::NextStep));
    let expression = add_expression(&mut controller, "2*x + 3*x + 4 - 2");
    assert!(controller.start_expression(expression));
    let mut app = HesabgarApp::from_controller(controller);

    let ctx = egui::Context::default();
    install_persian_font(&ctx);
    ctx.set_visuals(egui::Visuals::light());
    let raw_input = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 800.0),
        )),
        ..Default::default()
    };
    let first = ctx.run(raw_input(), |ctx| app.render(ctx));
    let second = ctx.run(raw_input(), |ctx| app.render(ctx));
    assert!(!first.shapes.is_empty());
    assert!(second.shapes.len() > 50, "English shell must draw widgets");

    app.controller_mut().set_language(Language::Persian);
    let third = ctx.run(raw_input(), |ctx| app.render(ctx));
    let fourth = ctx.run(raw_input(), |ctx| app.render(ctx));
    assert!(!third.shapes.is_empty());
    assert!(fourth.shapes.len() > 50, "Persian shell must draw widgets");
    let workspace = app.controller().workspace().clone();
    cleanup(app.controller().workspace_path());
    assert_eq!(workspace.len(), 2);
    assert_eq!(
        Workspace::deserialize(&workspace.serialize().unwrap()).unwrap(),
        workspace
    );
}
