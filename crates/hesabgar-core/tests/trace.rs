//! Integration tests for typed solve trace views.

use hesabgar_core::{
    Explanation, Service, ServiceErrorKind, ServiceRequest, ServiceResult, SolveOutput,
};

fn solve_output(equation: &str, explanation: Explanation) -> SolveOutput {
    let service = Service::new();
    let response = service.execute(&ServiceRequest::Solve {
        equation: equation.to_string(),
        symbol: "x".to_string(),
        explanation,
    });
    assert!(response.is_ok(), "solve failed: {response:?}");
    let ServiceResult::Solve(output) = response.result().expect("successful response has a result")
    else {
        panic!("expected solve result");
    };
    output.clone()
}

#[test]
fn trace_exposes_engine_steps_regions_explanations_and_verification() {
    let output = solve_output("2*x + 5 = 15", Explanation::Detailed);
    let trace = output.trace().expect("valid embedded result document");
    assert_eq!(trace.display_solution, "x = 5");
    assert_eq!(trace.exact_solution, "5");
    assert_eq!(trace.verification, "verified_against_original");
    assert_eq!(trace.steps.len(), 4);

    let first = &trace.steps[0];
    assert_eq!(first.step_id, "step-1");
    assert_eq!(first.sequence_number, 1);
    assert_eq!(first.before_display, "5 + 2*x = 15");
    assert_eq!(first.after_display, "2*x = 15 - 5");
    assert_eq!(first.after, "2*x = 10");
    assert!(first.operation.contains("subtract 5 from both sides"));
    assert_eq!(first.rule_id, "equality-subtract-both-sides");
    assert!(!first.rule_statement.is_empty());
    assert!(first.explanation.contains(&first.rule_statement));
    assert_eq!(first.changed_region.node_ids.len(), 2);
    assert!(
        first
            .changed_region
            .targets
            .iter()
            .any(|target| target.text == "2*x")
    );
    assert!(
        first
            .changed_region
            .targets
            .iter()
            .any(|target| target.text == "10")
    );
    assert_eq!(
        first.changed_region.spans,
        vec![
            hesabgar_core::SolveSpan { start: 0, end: 7 },
            hesabgar_core::SolveSpan { start: 10, end: 12 },
        ]
    );
    assert_eq!(first.verification, "equivalent");
    assert!(!first.is_final);
    assert!(first.conditions.is_empty());

    let divide = &trace.steps[2];
    assert_eq!(divide.after_display, "x = 10 / 2");
    assert_eq!(divide.verification, "solution_preserving");
    assert_eq!(divide.conditions.len(), 1);
    assert_eq!(divide.conditions[0].expression, "2");
    assert_eq!(divide.conditions[0].requirement, "nonzero");
    assert!(divide.operation.contains("divide both sides by 2"));

    let last = &trace.steps[3];
    assert!(last.is_final);
    assert_eq!(last.after_display, "x = 5");
    assert!(last.operation.contains("evaluate arithmetic"));

    let compact = solve_output("x^2 = 4", Explanation::Compact);
    let compact_trace = compact.trace().expect("valid compact trace");
    assert!(compact_trace.display_solution.contains('x'));
    assert!(!compact_trace.steps.is_empty());
    assert!(
        compact_trace
            .steps
            .iter()
            .any(|step| step.operation.contains("candidate solution"))
    );
}

#[test]
fn trace_rejects_a_bad_embedded_result_document() {
    let mut output = solve_output("2*x + 5 = 15", Explanation::Compact);
    output.result_document = "tusi-step-v1:not-json".to_string();
    let error = output.trace().expect_err("bad document must fail");
    assert_eq!(error.kind, ServiceErrorKind::Serialization);
    assert!(error.message.contains("invalid solve trace"));
}
