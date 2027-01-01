//! Integration tests for v0.8 workspace features: expression sessions, wires,
//! auto layout, and session persistence.

use std::collections::BTreeMap;

use hesabgar_core::Service;
use hesabgar_workspace::{
    ExpressionSession, MAX_SESSION_TEXT_LEN, ObjectId, ObjectKind, Point,
    SESSION_SERIALIZATION_PREFIX, Size, Workspace, WorkspaceErrorKind, WorkspaceSession,
};

fn expression_session(
    content: &str,
) -> Result<ExpressionSession, hesabgar_workspace::ExpressionSessionError> {
    let service = Service::new();
    let mut workspace = Workspace::new();
    let id = workspace
        .add_object(ObjectKind::Expression, Point::new(120.0, 96.0))
        .unwrap();
    workspace.set_content(id, content).unwrap();
    let object = workspace.object(id).unwrap().clone();
    ExpressionSession::start(id, &object, &service)
}

#[test]
fn expression_session_navigates_engine_steps_and_highlights() {
    let mut session = expression_session("2*x + 3*x + 4 - 2").expect("expression starts");
    assert_eq!(session.current_step_index(), 0);
    assert_eq!(session.step_count(), 1);
    assert_eq!(session.current_display(), "2*x + 3*x + 4 - 2");
    assert!(!session.can_previous());
    assert!(session.can_next());
    assert!(session.current_step().is_none());
    assert!(session.current_highlights().is_empty());
    assert_eq!(session.display_result(), "2 + 5*x");

    assert!(session.next_step());
    assert_eq!(session.current_step_index(), 1);
    assert!(session.is_at_end());
    assert_eq!(session.current_display(), "2 + 5*x");
    let step = session.current_step().expect("step exists");
    assert_eq!(step.sequence_number, 1);
    assert_eq!(step.rule_id, "parse-normalize");
    assert_eq!(step.verification, "equivalent");
    assert!(step.explanation.contains(&step.rule_statement));
    let highlights = session.current_highlights();
    assert_eq!(highlights.len(), 1);
    assert!(highlights[0].end > highlights[0].start);
    assert_eq!(
        &session.current_display()[highlights[0].start..highlights[0].end],
        highlights[0].text
    );

    assert!(!session.next_step());
    assert!(session.previous_step());
    assert_eq!(session.current_step_index(), 0);
    assert!(session.go_to_step(99));
    assert_eq!(session.current_step_index(), 1);
    assert!(!session.go_to_step(1));
    assert!(session.reset_to_start());
    assert!(!session.reset_to_start());
    assert!(session.go_to_end());

    session.set_animation_duration_ms(200.0);
    assert!(session.previous_step());
    assert!(session.next_step());
    assert!(session.active_animation().is_some());
    assert!(session.advance_animation(100.0));
    assert_eq!(session.current_display(), "2 + 5*x");
    assert!(!session.advance_animation(200.0));
    assert!(session.active_animation().is_none());
    session.set_reduced_motion(true);
    assert!(session.previous_step());
    assert!(session.active_animation().is_none());
    assert!(session.next_step());
    assert!(session.active_animation().is_none());
    assert_eq!(session.current_display(), "2 + 5*x");
}

#[test]
fn expression_session_reports_clear_errors() {
    let service = Service::new();
    let mut workspace = Workspace::new();
    let id = workspace
        .add_object(ObjectKind::Note, Point::new(0.0, 0.0))
        .unwrap();
    let note = workspace.object(id).unwrap().clone();
    let error = ExpressionSession::start(id, &note, &service).expect_err("notes do not trace");
    assert!(error.error.message.contains("only expression"));

    let empty = expression_session("   ").expect_err("empty expression fails");
    assert!(empty.error.message.contains("empty"));
    let syntax = expression_session("x +").expect_err("bad syntax fails");
    assert!(syntax.error.position.is_some());
}

#[test]
fn wires_validate_clean_up_and_round_trip() {
    let mut workspace = Workspace::new();
    let first = workspace
        .add_object(ObjectKind::Expression, Point::new(0.0, 0.0))
        .unwrap();
    let second = workspace
        .add_object(ObjectKind::Equation, Point::new(336.0, 0.0))
        .unwrap();
    let note = workspace
        .add_object(ObjectKind::Note, Point::new(672.0, 0.0))
        .unwrap();

    assert!(workspace.add_wire(first, second).unwrap());
    assert!(!workspace.add_wire(first, second).unwrap());
    assert!(workspace.has_wire(first, second));
    assert_eq!(workspace.wires().len(), 1);
    assert_eq!(workspace.wires()[0].from(), first);
    assert_eq!(workspace.wires()[0].to(), second);
    assert_eq!(
        workspace.add_wire(first, first).unwrap_err().kind,
        WorkspaceErrorKind::Validation
    );
    assert_eq!(
        workspace
            .add_wire(first, ObjectId::new(99))
            .unwrap_err()
            .kind,
        WorkspaceErrorKind::UnknownObject
    );

    let wire = workspace.serialize().unwrap();
    assert!(wire.contains("\"wires\""));
    let loaded = Workspace::deserialize(&wire).unwrap();
    assert_eq!(loaded, workspace);
    assert_eq!(loaded.serialize().unwrap(), wire);

    assert!(workspace.remove_wire(first, second));
    assert!(!workspace.remove_wire(first, second));
    assert!(workspace.wires().is_empty());
    assert!(workspace.add_wire(first, note).unwrap());
    assert!(workspace.add_wire(second, note).unwrap());
    workspace.remove_object(note);
    assert!(workspace.wires().is_empty());
    workspace.validate().unwrap();

    let legacy = "hesabgar-workspace-v1:{\"next_id\":2,\"objects\":[{\"id\":1,\"kind\":\"note\",\"title\":\"n\",\"content\":\"n\",\"x\":0,\"y\":0,\"width\":240,\"height\":120}]}";
    let legacy_workspace = Workspace::deserialize(legacy).unwrap();
    assert!(legacy_workspace.wires().is_empty());

    let prefix = hesabgar_workspace::WORKSPACE_SERIALIZATION_PREFIX;
    let bad_wire_documents = [
        format!(
            "{prefix}{{\"next_id\":2,\"objects\":[{{\"id\":1,\"kind\":\"note\",\"title\":\"n\",\"content\":\"n\",\"x\":0,\"y\":0,\"width\":240,\"height\":120}}],\"wires\":[{{\"from\":1,\"to\":1}}]}}"
        ),
        format!(
            "{prefix}{{\"next_id\":2,\"objects\":[{{\"id\":1,\"kind\":\"note\",\"title\":\"n\",\"content\":\"n\",\"x\":0,\"y\":0,\"width\":240,\"height\":120}}],\"wires\":[{{\"from\":1,\"to\":2}}]}}"
        ),
        format!(
            "{prefix}{{\"next_id\":3,\"objects\":[{{\"id\":1,\"kind\":\"note\",\"title\":\"n\",\"content\":\"n\",\"x\":0,\"y\":0,\"width\":240,\"height\":120}},{{\"id\":2,\"kind\":\"note\",\"title\":\"n\",\"content\":\"n\",\"x\":0,\"y\":120,\"width\":240,\"height\":120}}],\"wires\":[{{\"from\":1,\"to\":2}},{{\"from\":1,\"to\":2}}]}}"
        ),
        format!(
            "{prefix}{{\"next_id\":3,\"objects\":[{{\"id\":1,\"kind\":\"note\",\"title\":\"n\",\"content\":\"n\",\"x\":0,\"y\":0,\"width\":240,\"height\":120}},{{\"id\":2,\"kind\":\"note\",\"title\":\"n\",\"content\":\"n\",\"x\":0,\"y\":120,\"width\":240,\"height\":120}}],\"wires\":[{{\"from\":1,\"to\":2,\"extra\":true}}]}}"
        ),
    ];
    for text in bad_wire_documents {
        assert!(Workspace::deserialize(&text).is_err(), "{text}");
    }
}

#[test]
fn auto_layout_arranges_objects_without_overlap() {
    let mut workspace = Workspace::new();
    for index in 0..5 {
        workspace
            .add_object(ObjectKind::Expression, Point::new(index as f64 * 5.0, 0.0))
            .unwrap();
    }
    let objects = workspace.objects().to_vec();
    assert!(workspace.auto_layout());
    assert!(!workspace.auto_layout());
    workspace.validate().unwrap();
    for (index, object) in workspace.objects().iter().enumerate() {
        for other in workspace.objects().iter().skip(index + 1) {
            let left = object.position();
            let right = other.position();
            let overlap_x =
                left.x < right.x + other.size().width && right.x < left.x + object.size().width;
            let overlap_y =
                left.y < right.y + other.size().height && right.y < left.y + object.size().height;
            assert!(!(overlap_x && overlap_y), "objects overlap");
        }
    }
    assert!(
        objects
            .iter()
            .zip(workspace.objects())
            .any(|(old, new)| old.position() != new.position())
    );
    assert!(!Workspace::new().auto_layout());
    assert_eq!(workspace.objects()[0].size(), Size::new(240.0, 120.0));
}

#[test]
fn session_document_round_trips_and_validates() {
    let mut solve_steps = BTreeMap::new();
    solve_steps.insert(1, 2);
    let mut expression_steps = BTreeMap::new();
    expression_steps.insert(2, 1);
    let session = WorkspaceSession {
        pan: Point::new(120.0, -48.0),
        zoom: 1.5,
        selected: Some(ObjectId::new(2)),
        reduced_motion: true,
        follow_system_motion: false,
        language: "fa".to_string(),
        solve_symbol: "y".to_string(),
        solve_steps,
        expression_steps,
    };
    let wire = session.serialize().unwrap();
    assert!(wire.starts_with(SESSION_SERIALIZATION_PREFIX));
    let loaded = WorkspaceSession::deserialize(&wire).unwrap();
    assert_eq!(loaded, session);
    assert_eq!(loaded.serialize().unwrap(), wire);
    assert_eq!(
        WorkspaceSession::deserialize("wrong").unwrap_err().kind,
        WorkspaceErrorKind::Serialization
    );
    assert_eq!(
        WorkspaceSession::deserialize(&format!(
            "{SESSION_SERIALIZATION_PREFIX}{{\"pan_x\":0,\"pan_y\":0,\"zoom\":1,\"selected\":null,\"reduced_motion\":false,\"follow_system_motion\":true,\"language\":\"en\",\"solve_symbol\":\"x\",\"solve_steps\":[],\"expression_steps\":[]}} trailing"
        ))
        .unwrap_err()
        .kind,
        WorkspaceErrorKind::Serialization
    );
    let bad_zoom = WorkspaceSession {
        zoom: 100.0,
        ..session.clone()
    };
    assert_eq!(
        bad_zoom.validate().unwrap_err().kind,
        WorkspaceErrorKind::Validation
    );
    let bad_language = WorkspaceSession {
        language: "x".repeat(MAX_SESSION_TEXT_LEN + 1),
        ..session
    };
    assert_eq!(
        bad_language.validate().unwrap_err().kind,
        WorkspaceErrorKind::Limit
    );
}
