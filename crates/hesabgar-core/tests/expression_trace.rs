//! Integration tests for step-by-step expression traces.

use hesabgar_core::{Service, ServiceErrorKind};

#[test]
fn expression_trace_records_engine_simplification_steps() {
    let service = Service::new();
    let result = service
        .trace_expression("2*x + 3*x + 4 - 2")
        .expect("expression trace succeeds");
    let trace = result.trace;
    assert_eq!(trace.input, "2*x + 3*x + 4 - 2");
    assert!(!trace.steps.is_empty());
    assert_eq!(trace.steps.last().unwrap().after, trace.result);
    assert!(trace.steps.last().unwrap().is_final);
    let mut previous_after: Option<&str> = None;
    for (index, step) in trace.steps.iter().enumerate() {
        assert_eq!(step.sequence_number as usize, index + 1);
        assert_eq!(step.step_id, format!("expr-step-{}", index + 1));
        assert_ne!(step.before, step.after);
        assert_eq!(step.verification, "equivalent");
        assert!(step.explanation.contains(&step.rule_statement));
        assert!(!step.operation.is_empty());
        if let Some(previous) = previous_after {
            assert_eq!(step.before, previous);
        }
        previous_after = Some(step.after.as_str());
    }
    assert_eq!(trace.steps[0].before, trace.input);
    assert_eq!(trace.result, "2 + 5*x");
    assert_eq!(trace.steps.len(), 1);
    assert_eq!(trace.steps[0].rule_id, "parse-normalize");
}

#[test]
fn expression_trace_records_simplification_passes() {
    let service = Service::new();
    let result = service
        .trace_expression("sqrt(8)")
        .expect("radical trace succeeds");
    let trace = result.trace;
    assert_eq!(trace.result, "2*sqrt(2)");
    assert!(
        trace
            .steps
            .iter()
            .any(|step| step.rule_id == "guarded-simplification")
    );
    assert_eq!(trace.steps.last().unwrap().after, "2*sqrt(2)");
    assert!(trace.steps.last().unwrap().is_final);
}

#[test]
fn expression_trace_handles_stable_input_diagnostics_and_errors() {
    let service = Service::new();
    let stable = service
        .trace_expression("1 + x")
        .expect("stable expression succeeds");
    assert_eq!(stable.trace.result, "1 + x");
    assert!(stable.trace.steps.is_empty());

    let diagnostic = service
        .trace_expression("sqrt(-4) + x")
        .expect("diagnostic expression still parses");
    assert!(
        diagnostic
            .diagnostics
            .iter()
            .any(|item| item.code == "E003")
    );

    for bad in ["", "   ", "x +"] {
        let error = service
            .trace_expression(bad)
            .expect_err("invalid expression must fail");
        assert_eq!(error.kind, ServiceErrorKind::Parse);
    }
}
