//! Integration tests for interactive solve sessions, highlights, animation, and focus.

use hesabgar_core::{Service, ServiceErrorKind, SolveSide};
use hesabgar_workspace::{
    ObjectKind, Point, Size, SolveSession, TextHighlight, Viewport, Workspace, highlight_segments,
};

fn start_session(
    content: &str,
    kind: ObjectKind,
) -> Result<SolveSession, hesabgar_workspace::SolveSessionError> {
    let service = Service::new();
    let mut workspace = Workspace::new();
    let id = workspace.add_object(kind, Point::new(120.0, 96.0)).unwrap();
    workspace.set_content(id, content).unwrap();
    let object = workspace.object(id).unwrap().clone();
    SolveSession::start(id, &object, "x", &service)
}

fn linear_session() -> SolveSession {
    start_session("2*x + 5 = 15", ObjectKind::Equation).expect("linear equation solves")
}

#[test]
fn step_navigation_exposes_engine_transformations_and_highlights() {
    let mut session = linear_session();
    assert_eq!(session.current_step_index(), 0);
    assert_eq!(session.step_count(), 4);
    assert_eq!(session.current_display(), "5 + 2*x = 15");
    assert!(!session.can_previous());
    assert!(session.can_next());
    assert!(session.current_step().is_none());
    assert!(session.current_highlights().is_empty());
    assert_eq!(session.display_solution(), "x = 5");
    assert_eq!(session.verification(), "verified_against_original");

    assert!(session.next_step());
    assert_eq!(session.current_step_index(), 1);
    assert_eq!(session.current_display(), "2*x = 15 - 5");
    let first = session.current_step().expect("step 1 exists");
    assert_eq!(first.sequence_number, 1);
    assert_eq!(first.after_display, "2*x = 15 - 5");
    assert_eq!(first.after, "2*x = 10");
    assert!(first.operation.contains("subtract 5 from both sides"));
    assert_eq!(first.rule_id, "equality-subtract-both-sides");
    assert!(first.explanation.contains(&first.rule_statement));
    assert_eq!(first.verification, "equivalent");
    assert!(!first.is_final);
    assert!(!first.changed_region.node_ids.is_empty());
    assert_eq!(first.changed_region.spans.len(), 2);
    assert!(
        first
            .changed_region
            .targets
            .iter()
            .any(|target| target.text == "2*x")
    );

    let highlights = session.current_highlights();
    assert_eq!(highlights.len(), 2);
    assert_eq!(highlights[0].side(), SolveSide::Left);
    assert_eq!(highlights[0].text, "2*x");
    assert_eq!(highlights[1].side(), SolveSide::Right);
    assert_eq!(highlights[1].text, "15 - 5");
    let segments = highlight_segments(session.current_display(), &highlights);
    assert_eq!(
        segments
            .iter()
            .map(|segment| segment.text.as_str())
            .collect::<String>(),
        "2*x = 15 - 5"
    );
    assert_eq!(
        segments
            .iter()
            .filter(|segment| segment.highlighted)
            .map(|segment| segment.text.as_str())
            .collect::<Vec<_>>(),
        vec!["2*x", "15 - 5"]
    );

    assert!(session.next_step());
    assert_eq!(session.current_display(), "2*x = 10");
    let second = session.current_step().expect("step 2 exists");
    assert!(second.operation.contains("evaluate arithmetic"));
    assert!(
        session
            .current_highlights()
            .iter()
            .any(|highlight| highlight.text == "10")
    );
    assert!(
        highlight_segments(session.current_display(), &session.current_highlights())
            .iter()
            .any(|segment| segment.highlighted && segment.text == "10")
    );

    assert!(session.next_step());
    assert_eq!(session.current_display(), "x = 10 / 2");
    let third = session.current_step().expect("step 3 exists");
    assert_eq!(third.verification, "solution_preserving");
    assert_eq!(third.conditions.len(), 1);
    assert_eq!(third.conditions[0].expression, "2");
    assert_eq!(third.conditions[0].requirement, "nonzero");
    let third_highlights = session.current_highlights();
    assert!(
        third_highlights
            .iter()
            .any(|highlight| highlight.text == "x")
    );
    assert!(
        third_highlights
            .iter()
            .any(|highlight| highlight.text == "10 / 2")
    );

    assert!(session.next_step());
    assert_eq!(session.current_step_index(), 4);
    assert_eq!(session.current_display(), "x = 5");
    assert!(session.is_at_end());
    assert!(!session.can_next());
    assert!(!session.next_step());
    let final_step = session.current_step().expect("step 4 exists");
    assert!(final_step.is_final);
    assert!(final_step.operation.contains("evaluate arithmetic"));
    assert!(
        session
            .current_highlights()
            .iter()
            .any(|highlight| highlight.text == "5")
    );

    assert!(session.previous_step());
    assert_eq!(session.current_step_index(), 3);
    assert!(session.go_to_step(1));
    assert_eq!(session.current_step_index(), 1);
    assert!(session.go_to_step(99));
    assert_eq!(session.current_step_index(), 4);
    assert!(!session.go_to_step(4));
    assert!(session.reset_to_start());
    assert_eq!(session.current_step_index(), 0);
    assert_eq!(session.current_display(), "5 + 2*x = 15");
    assert!(!session.reset_to_start());
    assert!(session.go_to_end());
    assert_eq!(session.current_step_index(), 4);
}

trait HighlightSide {
    fn side(&self) -> SolveSide;
}

impl HighlightSide for TextHighlight {
    fn side(&self) -> SolveSide {
        self.id.side
    }
}

#[test]
fn animation_is_presentation_only_and_reduced_motion_skips_it() {
    let mut animated = linear_session();
    animated.set_animation_duration_ms(200.0);
    assert!(animated.next_step());
    assert_eq!(animated.current_step_index(), 1);
    let logical_display = animated.current_display().to_string();
    let logical_highlights = animated.current_highlights();
    assert_eq!(logical_display, "2*x = 15 - 5");
    let animation = animated.active_animation().expect("transition is active");
    assert_eq!(animation.from_step, 0);
    assert_eq!(animation.to_step, 1);
    assert_eq!(animation.progress(), 0.0);
    assert_eq!(animated.animation_progress(), Some(0.0));

    assert!(animated.advance_animation(100.0));
    assert!((animated.animation_progress().unwrap() - 0.5).abs() < 1e-9);
    assert_eq!(animated.current_display(), logical_display);
    assert_eq!(animated.current_highlights(), logical_highlights);
    assert_eq!(animated.current_step().unwrap().sequence_number, 1);
    assert!(!animated.advance_animation(200.0));
    assert!(animated.active_animation().is_none());
    assert!(animated.animation_progress().is_none());
    assert_eq!(animated.current_display(), logical_display);
    assert_eq!(animated.current_highlights(), logical_highlights);

    let mut reduced = linear_session();
    reduced.set_reduced_motion(true);
    reduced.set_animation_duration_ms(200.0);
    assert!(reduced.next_step());
    assert!(reduced.active_animation().is_none());
    assert!(reduced.animation_progress().is_none());
    assert_eq!(reduced.current_display(), animated.current_display());
    assert_eq!(reduced.current_highlights(), animated.current_highlights());
    assert_eq!(reduced.current_step(), animated.current_step());

    assert!(reduced.previous_step());
    reduced.set_reduced_motion(false);
    assert!(reduced.next_step());
    assert!(reduced.active_animation().is_some());
    reduced.set_reduced_motion(true);
    assert!(reduced.active_animation().is_none());
    reduced.set_reduced_motion(false);
    reduced.set_animation_duration_ms(0.0);
    assert!(reduced.next_step());
    assert!(reduced.active_animation().is_none());
    reduced.set_animation_duration_ms(99_999.0);
    assert_eq!(reduced.animation_duration_ms(), 2000.0);
    reduced.set_animation_duration_ms(f64::NAN);
    assert_eq!(reduced.animation_duration_ms(), 2000.0);
    reduced.set_animation_duration_ms(-5.0);
    assert_eq!(reduced.animation_duration_ms(), 0.0);
}

#[test]
fn solve_errors_are_clear_and_do_not_create_sessions() {
    let note_error = start_session("text", ObjectKind::Note).expect_err("notes do not solve");
    assert_eq!(note_error.error.kind, ServiceErrorKind::Parse);
    assert!(note_error.error.message.contains("only equation objects"));
    assert!(note_error.diagnostics.is_empty());

    let empty_error = start_session("   ", ObjectKind::Equation).expect_err("empty equation fails");
    assert_eq!(empty_error.error.kind, ServiceErrorKind::Parse);
    assert!(empty_error.error.message.contains("empty"));

    let syntax_error =
        start_session("2*x + = 15", ObjectKind::Equation).expect_err("bad syntax fails");
    assert_eq!(syntax_error.error.kind, ServiceErrorKind::Parse);
    assert!(syntax_error.error.position.is_some());

    let unsupported = start_session("x^2 + x - 1 = 0", ObjectKind::Equation)
        .expect_err("irreducible quadratic with linear term is unsupported");
    assert_eq!(unsupported.error.kind, ServiceErrorKind::Unsupported);
}

#[test]
fn nonlinear_solve_session_navigates_candidates_to_end() {
    let mut session = start_session("x^2 = 4", ObjectKind::Equation).expect("quadratic solves");
    assert!(session.step_count() > 0);
    assert_eq!(session.current_step_index(), 0);
    while session.next_step() {}
    assert!(session.is_at_end());
    assert_eq!(session.current_step_index(), session.step_count());
    let final_step = session.current_step().expect("final step exists");
    assert!(final_step.is_final);
    assert_eq!(session.verification(), "verified_against_original");
    assert!(session.display_solution().contains("-2"));
    assert!(session.display_solution().contains('2'));
    assert!(session.trace().steps.iter().any(|step| {
        step.verification.starts_with("candidate_needs_check")
            && step.operation.contains("candidate solution")
    }));
    assert!(
        session
            .trace()
            .steps
            .iter()
            .any(|step| !step.explanation.trim().is_empty())
    );
}

#[test]
fn viewport_focus_frames_the_solve_object() {
    let mut viewport = Viewport::new();
    let position = Point::new(240.0, 120.0);
    let size = Size::new(288.0, 144.0);
    let canvas = Size::new(900.0, 600.0);
    assert!(viewport.focus_rect(position, size, canvas, 0.1));

    let top_left = viewport.world_to_screen(position);
    let bottom_right = viewport.world_to_screen(Point::new(
        position.x + size.width,
        position.y + size.height,
    ));
    let center_x = (top_left.x + bottom_right.x) / 2.0;
    let center_y = (top_left.y + bottom_right.y) / 2.0;
    assert!((center_x - canvas.width / 2.0).abs() < 1e-6);
    assert!((center_y - canvas.height / 2.0).abs() < 1e-6);
    assert!(top_left.x >= canvas.width * 0.1 - 1e-6);
    assert!(top_left.y >= canvas.height * 0.1 - 1e-6);
    assert!(bottom_right.x <= canvas.width * 0.9 + 1e-6);
    assert!(bottom_right.y <= canvas.height * 0.9 + 1e-6);

    let before = viewport;
    assert!(!viewport.focus_rect(position, size, canvas, 0.5));
    assert!(!viewport.focus_rect(Point::new(f64::NAN, 0.0), size, canvas, 0.1));
    assert!(!viewport.focus_rect(position, Size::new(0.0, 10.0), canvas, 0.1));
    assert_eq!(viewport, before);

    assert!(viewport.focus_rect(
        Point::new(0.0, 0.0),
        Size::new(288.0, 144.0),
        Size::new(50.0, 50.0),
        0.0
    ));
    assert_eq!(viewport.zoom(), hesabgar_workspace::MIN_ZOOM);
    assert!(viewport.focus_rect(
        Point::new(0.0, 0.0),
        Size::new(144.0, 96.0),
        Size::new(4000.0, 3000.0),
        0.0
    ));
    assert_eq!(viewport.zoom(), hesabgar_workspace::MAX_ZOOM);
}

#[test]
fn highlight_segments_ignores_invalid_ranges_and_merges_overlaps() {
    let text = "a=b";
    let invalid = [
        TextHighlight {
            start: 0,
            end: 0,
            id: hesabgar_core::SolveNodeId {
                side: SolveSide::Left,
                node_id: 1,
            },
            text: String::new(),
        },
        TextHighlight {
            start: 0,
            end: 99,
            id: hesabgar_core::SolveNodeId {
                side: SolveSide::Left,
                node_id: 1,
            },
            text: "out of range".to_string(),
        },
        TextHighlight {
            start: 2,
            end: 1,
            id: hesabgar_core::SolveNodeId {
                side: SolveSide::Right,
                node_id: 1,
            },
            text: "reversed".to_string(),
        },
    ];
    let segments = highlight_segments(text, &invalid);
    assert_eq!(segments.len(), 1);
    assert_eq!(segments[0].text, text);
    assert!(!segments[0].highlighted);

    let overlapping = [
        TextHighlight {
            start: 0,
            end: 2,
            id: hesabgar_core::SolveNodeId {
                side: SolveSide::Left,
                node_id: 1,
            },
            text: "a=".to_string(),
        },
        TextHighlight {
            start: 1,
            end: 3,
            id: hesabgar_core::SolveNodeId {
                side: SolveSide::Right,
                node_id: 1,
            },
            text: "=b".to_string(),
        },
    ];
    let merged = highlight_segments(text, &overlapping);
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].text, "a=b");
    assert!(merged[0].highlighted);
    assert!(highlight_segments("", &invalid).is_empty());
    assert!(
        highlight_segments(
            "abc",
            &[TextHighlight {
                start: 1,
                end: 2,
                id: hesabgar_core::SolveNodeId {
                    side: SolveSide::Left,
                    node_id: 1,
                },
                text: "b".to_string(),
            }]
        )
        .iter()
        .any(|segment| segment.text == "b" && segment.highlighted)
    );
}
