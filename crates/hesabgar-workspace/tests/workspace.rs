//! Integration tests for the visual workspace model, layout, and previews.

use hesabgar_core::{Service, ServiceErrorKind};
use hesabgar_workspace::{
    MAX_CONTENT_LEN, MAX_OBJECTS, MAX_TITLE_LEN, ObjectKind, ObjectPreview, Point, Size, Viewport,
    WORKSPACE_SERIALIZATION_PREFIX, Workspace, WorkspaceErrorKind, snap_point, snap_to_grid,
};

fn close(left: f64, right: f64) {
    assert!((left - right).abs() < 1e-9, "expected {right}, got {left}");
}

fn close_point(left: Point, right: Point) {
    close(left.x, right.x);
    close(left.y, right.y);
}

#[test]
fn objects_keep_stable_ids_and_z_order() {
    let mut workspace = Workspace::new();
    assert!(workspace.is_empty());
    assert_eq!(workspace.next_id(), 1);

    let expression = workspace
        .add_object(ObjectKind::Expression, Point::new(0.0, 0.0))
        .unwrap();
    let equation = workspace
        .add_object(ObjectKind::Equation, Point::new(312.0, 0.0))
        .unwrap();
    let set = workspace
        .add_object(ObjectKind::Set, Point::new(0.0, 216.0))
        .unwrap();
    let note = workspace
        .add_object(ObjectKind::Note, Point::new(0.0, 0.0))
        .unwrap();

    assert_eq!(expression.get(), 1);
    assert_eq!(equation.get(), 2);
    assert_eq!(set.get(), 3);
    assert_eq!(note.get(), 4);
    assert_eq!(workspace.next_id(), 5);
    assert_eq!(workspace.len(), 4);
    assert!(workspace.validate().is_ok());
    assert_eq!(workspace.hit_test(Point::new(12.0, 12.0)), Some(note));
    assert_eq!(workspace.hit_test(Point::new(324.0, 24.0)), Some(equation));
    assert_eq!(workspace.hit_test(Point::new(-10.0, -10.0)), None);

    assert!(workspace.bring_to_front(expression));
    assert_eq!(workspace.hit_test(Point::new(12.0, 12.0)), Some(expression));

    assert_eq!(
        workspace.remove_object(equation).map(|object| object.id()),
        Some(equation)
    );
    assert_eq!(workspace.len(), 3);
    let replacement = workspace
        .add_object(ObjectKind::Expression, Point::new(24.0, 24.0))
        .unwrap();
    assert_eq!(replacement.get(), 5);
    assert_eq!(
        workspace.object(expression).map(|object| object.id()),
        Some(expression)
    );
    assert!(workspace.object(equation).is_none());
    assert!(workspace.validate().is_ok());
}

#[test]
fn mutations_enforce_bounds_and_limits() {
    let mut workspace = Workspace::new();
    let id = workspace
        .add_object(ObjectKind::Expression, Point::new(120.0, 96.0))
        .unwrap();

    workspace.set_title(id, "Sum").unwrap();
    workspace.set_content(id, "x + 2").unwrap();
    workspace.move_object(id, Point::new(240.0, 192.0)).unwrap();
    workspace
        .resize_object(id, Size::new(288.0, 144.0))
        .unwrap();
    let object = workspace.object(id).unwrap();
    assert_eq!(object.title(), "Sum");
    assert_eq!(object.content(), "x + 2");
    assert_eq!(object.position(), Point::new(240.0, 192.0));
    assert_eq!(object.size(), Size::new(288.0, 144.0));
    assert!(object.contains(Point::new(250.0, 200.0)));

    let missing = hesabgar_workspace::ObjectId::new(99);
    assert_eq!(
        workspace
            .move_object(missing, Point::new(0.0, 0.0))
            .unwrap_err()
            .kind,
        WorkspaceErrorKind::UnknownObject
    );
    assert_eq!(
        workspace.set_title(missing, "Missing").unwrap_err().kind,
        WorkspaceErrorKind::UnknownObject
    );
    assert_eq!(
        workspace
            .move_object(id, Point::new(f64::NAN, 0.0))
            .unwrap_err()
            .kind,
        WorkspaceErrorKind::Validation
    );
    assert_eq!(
        workspace
            .move_object(id, Point::new(200_000.0, 0.0))
            .unwrap_err()
            .kind,
        WorkspaceErrorKind::Validation
    );
    assert_eq!(
        workspace
            .resize_object(id, Size::new(10.0, 120.0))
            .unwrap_err()
            .kind,
        WorkspaceErrorKind::Validation
    );
    assert_eq!(
        workspace
            .resize_object(id, Size::new(240.0, 10_000.0))
            .unwrap_err()
            .kind,
        WorkspaceErrorKind::Validation
    );
    let long_title = "t".repeat(MAX_TITLE_LEN + 1);
    assert_eq!(
        workspace.set_title(id, long_title).unwrap_err().kind,
        WorkspaceErrorKind::Limit
    );
    let long_content = "x".repeat(MAX_CONTENT_LEN + 1);
    assert_eq!(
        workspace.set_content(id, long_content).unwrap_err().kind,
        WorkspaceErrorKind::Limit
    );
    let object = workspace.object(id).unwrap();
    assert_eq!(object.title(), "Sum");
    assert_eq!(object.content(), "x + 2");
    assert_eq!(object.position(), Point::new(240.0, 192.0));

    let mut full = Workspace::new();
    for _ in 0..MAX_OBJECTS {
        full.add_object(ObjectKind::Note, Point::new(0.0, 0.0))
            .unwrap();
    }
    let error = full
        .add_object(ObjectKind::Note, Point::new(0.0, 0.0))
        .unwrap_err();
    assert_eq!(error.kind, WorkspaceErrorKind::Limit);
}

#[test]
fn viewport_transforms_and_zoom_anchor() {
    let mut viewport = Viewport::new();
    assert_eq!(viewport.pan(), Point::new(0.0, 0.0));
    close(viewport.zoom(), 1.0);
    let worlds = [
        Point::new(0.0, 0.0),
        Point::new(240.0, -96.0),
        Point::new(-1_200.5, 345.25),
    ];
    for world in worlds {
        close_point(
            viewport.screen_to_world(viewport.world_to_screen(world)),
            world,
        );
    }

    viewport.set_pan(Point::new(120.0, 96.0));
    viewport.set_zoom(2.0);
    close_point(
        viewport.world_to_screen(Point::new(240.0, 192.0)),
        Point::new(240.0, 192.0),
    );
    viewport.pan_by_screen(Point::new(40.0, -20.0));
    close_point(viewport.pan(), Point::new(100.0, 106.0));
    assert_eq!(
        viewport.world_to_screen(Point::new(240.0, 192.0)),
        Point::new(280.0, 172.0)
    );

    viewport.reset();
    viewport.set_pan(Point::new(100.0, 50.0));
    let anchor = Point::new(200.0, 100.0);
    let before = viewport.screen_to_world(anchor);
    viewport.zoom_at(anchor, 2.0);
    close(viewport.zoom(), 2.0);
    close_point(viewport.screen_to_world(anchor), before);

    viewport.set_zoom(100.0);
    close(viewport.zoom(), 4.0);
    viewport.set_zoom(0.001);
    close(viewport.zoom(), 0.25);
    let zoom_before = viewport.zoom();
    viewport.zoom_at(anchor, -2.0);
    close(viewport.zoom(), zoom_before);
    viewport.zoom_at(Point::new(f64::NAN, 0.0), 2.0);
    close(viewport.zoom(), zoom_before);
    viewport.set_pan(Point::new(500_000.0, -500_000.0));
    close_point(viewport.pan(), Point::new(100_000.0, -100_000.0));
    viewport.reset();
    assert_eq!(viewport.pan(), Point::new(0.0, 0.0));
    close(viewport.zoom(), 1.0);
}

#[test]
fn grid_snapping_handles_signs_and_invalid_grids() {
    assert_eq!(snap_to_grid(Point::new(0.0, 0.0)), Point::new(0.0, 0.0));
    assert_eq!(snap_to_grid(Point::new(13.0, 13.0)), Point::new(24.0, 24.0));
    assert_eq!(snap_to_grid(Point::new(37.0, 11.0)), Point::new(48.0, 0.0));
    assert_eq!(
        snap_to_grid(Point::new(-13.0, -37.0)),
        Point::new(-24.0, -48.0)
    );
    assert_eq!(
        snap_point(Point::new(14.0, 15.0), 10.0),
        Point::new(10.0, 20.0)
    );
    let point = Point::new(17.0, -19.0);
    assert_eq!(snap_point(point, 0.0), point);
    assert_eq!(snap_point(point, -5.0), point);
    assert_eq!(snap_point(point, f64::NAN), point);
    let nonfinite = Point::new(f64::INFINITY, 0.0);
    assert_eq!(snap_point(nonfinite, 10.0), nonfinite);
}

#[test]
fn workspace_serialization_round_trips_all_object_kinds() {
    let mut workspace = Workspace::new();
    let expression = workspace
        .add_object(ObjectKind::Expression, Point::new(-48.0, 24.0))
        .unwrap();
    workspace
        .set_title(expression, "Quoted \"title\"\nline")
        .unwrap();
    workspace
        .set_content(expression, "x + \"text\" \\ y\n√x")
        .unwrap();
    let equation = workspace
        .add_object(ObjectKind::Equation, Point::new(312.0, 0.0))
        .unwrap();
    workspace.set_content(equation, "x^2 = 4").unwrap();
    let set = workspace
        .add_object(ObjectKind::Set, Point::new(0.0, 216.0))
        .unwrap();
    workspace.set_content(set, "{2, 1}").unwrap();
    workspace
        .add_object(ObjectKind::Note, Point::new(24.0, 24.0))
        .unwrap();
    workspace
        .resize_object(equation, Size::new(336.0, 168.0))
        .unwrap();

    let wire = workspace.serialize().unwrap();
    assert!(wire.starts_with(WORKSPACE_SERIALIZATION_PREFIX));
    let loaded = Workspace::deserialize(&wire).unwrap();
    assert_eq!(loaded, workspace);
    assert_eq!(loaded.serialize().unwrap(), wire);
    assert!(loaded.validate().is_ok());

    let empty = Workspace::new();
    let empty_wire = empty.serialize().unwrap();
    assert_eq!(Workspace::deserialize(&empty_wire).unwrap(), empty);

    let mut invalid_content = Workspace::new();
    let id = invalid_content
        .add_object(ObjectKind::Expression, Point::new(0.0, 0.0))
        .unwrap();
    invalid_content.set_content(id, "x +").unwrap();
    let invalid_wire = invalid_content.serialize().unwrap();
    assert_eq!(
        Workspace::deserialize(&invalid_wire).unwrap(),
        invalid_content,
        "structural loading does not parse mathematical text"
    );
}

#[test]
fn document_loading_rejects_bad_schema_and_invalid_workspaces() {
    assert_eq!(
        Workspace::deserialize("wrong").unwrap_err().kind,
        WorkspaceErrorKind::Serialization
    );
    let prefix = WORKSPACE_SERIALIZATION_PREFIX;
    let schema_failures = [
        "tusi-set-v1:{\"next_id\":1,\"objects\":[]}".to_string(),
        format!("{prefix}{{"),
        format!("{prefix}{{\"next_id\":1,\"objects\":[]}} trailing"),
        format!("{prefix}{{\"next_id\":1,\"objects\":[],\"extra\":1}}"),
        format!("{prefix}{{\"next_id\":\"1\",\"objects\":[]}}"),
        format!("{prefix}{{\"next_id\":1}}"),
        format!("{prefix}{{\"next_id\":1,\"objects\":[{{\"id\":1}}]}}"),
        format!(
            "{prefix}{{\"next_id\":2,\"objects\":[{{\"id\":1,\"kind\":\"bogus\",\"title\":\"t\",\"content\":\"x\",\"x\":0,\"y\":0,\"width\":240,\"height\":120}}]}}"
        ),
        format!(
            "{prefix}{{\"next_id\":2,\"objects\":[{{\"id\":1,\"kind\":\"expression\",\"title\":\"t\",\"content\":\"x\",\"x\":1e999,\"y\":0,\"width\":240,\"height\":120}}]}}"
        ),
    ];
    for text in schema_failures {
        let error = Workspace::deserialize(&text).expect_err("schema must fail");
        assert_eq!(error.kind, WorkspaceErrorKind::Serialization, "{text}");
    }

    let validation_failures = [
        (
            format!(
                "{prefix}{{\"next_id\":2,\"objects\":[{{\"id\":1,\"kind\":\"expression\",\"title\":\"t\",\"content\":\"x\",\"x\":0,\"y\":0,\"width\":240,\"height\":120}},{{\"id\":1,\"kind\":\"note\",\"title\":\"n\",\"content\":\"n\",\"x\":0,\"y\":0,\"width\":240,\"height\":120}}]}}"
            ),
            WorkspaceErrorKind::Validation,
        ),
        (
            format!(
                "{prefix}{{\"next_id\":1,\"objects\":[{{\"id\":1,\"kind\":\"expression\",\"title\":\"t\",\"content\":\"x\",\"x\":0,\"y\":0,\"width\":240,\"height\":120}}]}}"
            ),
            WorkspaceErrorKind::Validation,
        ),
        (
            format!(
                "{prefix}{{\"next_id\":2,\"objects\":[{{\"id\":0,\"kind\":\"expression\",\"title\":\"t\",\"content\":\"x\",\"x\":0,\"y\":0,\"width\":240,\"height\":120}}]}}"
            ),
            WorkspaceErrorKind::Validation,
        ),
        (
            format!(
                "{prefix}{{\"next_id\":2,\"objects\":[{{\"id\":1,\"kind\":\"expression\",\"title\":\"t\",\"content\":\"x\",\"x\":200000,\"y\":0,\"width\":240,\"height\":120}}]}}"
            ),
            WorkspaceErrorKind::Validation,
        ),
        (
            format!(
                "{prefix}{{\"next_id\":2,\"objects\":[{{\"id\":1,\"kind\":\"expression\",\"title\":\"t\",\"content\":\"x\",\"x\":0,\"y\":0,\"width\":10,\"height\":120}}]}}"
            ),
            WorkspaceErrorKind::Validation,
        ),
        (
            format!("{prefix}{{\"next_id\":0,\"objects\":[]}}"),
            WorkspaceErrorKind::Validation,
        ),
        (
            format!(
                "{prefix}{{\"next_id\":2,\"objects\":[{{\"id\":1,\"kind\":\"expression\",\"title\":\"{}\",\"content\":\"x\",\"x\":0,\"y\":0,\"width\":240,\"height\":120}}]}}",
                "t".repeat(MAX_TITLE_LEN + 1)
            ),
            WorkspaceErrorKind::Limit,
        ),
        (
            format!(
                "{prefix}{{\"next_id\":2,\"objects\":[{{\"id\":1,\"kind\":\"expression\",\"title\":\"t\",\"content\":\"{}\",\"x\":0,\"y\":0,\"width\":240,\"height\":120}}]}}",
                "x".repeat(MAX_CONTENT_LEN + 1)
            ),
            WorkspaceErrorKind::Limit,
        ),
    ];
    for (text, expected_kind) in validation_failures {
        let error = Workspace::deserialize(&text).expect_err("workspace must fail validation");
        assert_eq!(error.kind, expected_kind, "{text}");
    }
}

#[test]
fn previews_validate_objects_through_the_service() {
    let service = Service::new();
    let mut workspace = Workspace::new();

    let expression = workspace
        .add_object(ObjectKind::Expression, Point::new(0.0, 0.0))
        .unwrap();
    workspace.set_content(expression, "x + x").unwrap();
    let preview = workspace.preview(expression, &service).unwrap();
    assert_eq!(preview.display(), Some("2*x"));
    assert!(!preview.is_invalid());

    workspace.set_content(expression, "x +").unwrap();
    let preview = workspace.preview(expression, &service).unwrap();
    assert!(preview.is_invalid());
    let ObjectPreview::Invalid { error, .. } = &preview else {
        panic!("expected invalid preview");
    };
    assert_eq!(error.kind, ServiceErrorKind::Parse);

    workspace.set_content(expression, "sqrt(-4) + x").unwrap();
    let preview = workspace.preview(expression, &service).unwrap();
    assert!(!preview.is_invalid());
    assert!(
        preview
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "E003")
    );

    workspace.set_content(expression, "   ").unwrap();
    let preview = workspace.preview(expression, &service).unwrap();
    assert!(preview.is_invalid());

    let equation = workspace
        .add_object(ObjectKind::Equation, Point::new(0.0, 168.0))
        .unwrap();
    workspace.set_content(equation, "2*x + 5 = 15").unwrap();
    let preview = workspace.preview(equation, &service).unwrap();
    assert_eq!(preview.display(), Some("x = 5"));

    let set = workspace
        .add_object(ObjectKind::Set, Point::new(0.0, 336.0))
        .unwrap();
    workspace.set_content(set, "{2, 1, 2} ∪ {3}").unwrap();
    let preview = workspace.preview(set, &service).unwrap();
    assert_eq!(preview.display(), Some("{1, 2, 3} (cardinality 3)"));

    let note = workspace
        .add_object(ObjectKind::Note, Point::new(0.0, 504.0))
        .unwrap();
    let preview = workspace.preview(note, &service).unwrap();
    assert!(preview.is_plain());
    assert_eq!(preview.display(), None);
    assert!(preview.diagnostics().is_empty());

    assert!(
        workspace
            .preview(hesabgar_workspace::ObjectId::new(99), &service)
            .is_none()
    );
}
