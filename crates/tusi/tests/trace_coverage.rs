//! Broader trace coverage for single-pass simplification and equation traces.

use tusi::symbolic::{
    Context, ExplanationLevel, MathState, Operation, SolveRequest, Symbol, Verification,
};

#[test]
fn simplify_once_exposes_each_engine_pass() {
    let ctx = Context::new();
    let current = ctx.parse("sqrt(8)").unwrap();
    let first = ctx.simplify_once(&current);
    assert_eq!(first.to_string(), "2*sqrt(2)");
    let second = ctx.simplify_once(&first);
    assert_eq!(second, first, "second pass is stable");
    assert_eq!(ctx.simplify(&current), first);
    let stable = ctx.parse("1 + x").unwrap();
    assert_eq!(ctx.simplify_once(&stable), stable);
}

#[test]
fn linear_and_nonlinear_traces_record_rules_conditions_and_verification() {
    let ctx = Context::new();
    let cases = [
        ("2*x - 4 = 0", &["2"][..]),
        ("x^2 - 5*x + 6 = 0", &["2", "3"][..]),
        ("x^2 + 2*x + 1 = 0", &["-1"][..]),
        ("x^3 - x = 0", &["-1", "0", "1"][..]),
        ("x^2 = 2", &["sqrt(2)"][..]),
    ];
    for (equation_text, expected_parts) in cases {
        let equation = ctx.parse_equation(equation_text).unwrap();
        let x = Symbol::new("x").unwrap();
        let result = ctx
            .solve_with_steps(&equation, &x)
            .unwrap_or_else(|error| panic!("{equation_text} failed: {error}"));
        assert!(!result.steps.is_empty(), "{equation_text} has steps");
        assert!(result.steps.last().unwrap().is_final, "{equation_text}");
        assert_eq!(result.error, None);
        for expected in expected_parts {
            assert!(
                result.display_solution.contains(expected),
                "{equation_text} solution '{}' lacks '{expected}'",
                result.display_solution
            );
        }
        for step in &result.steps {
            assert!(!step.mathematical_rule.id.as_str().is_empty());
            assert!(!step.mathematical_rule.statement.is_empty());
            assert!(!step.explanation.is_empty());
            assert!(matches!(
                step.verification,
                Verification::Equivalent
                    | Verification::SolutionPreserving
                    | Verification::CandidateNeedsCheck { .. }
                    | Verification::NotVerified { .. }
            ));
            assert!(
                !step.changed_region.node_ids.is_empty()
                    || !step.changed_region.spans.is_empty()
                    || matches!(step.operation, Operation::CandidateSolution { .. }),
                "step records a changed region or candidate operation"
            );
        }
        let request = SolveRequest::new(MathState::new(equation), x)
            .with_explanation_level(ExplanationLevel::Detailed);
        let detailed = ctx.solve_request(&request);
        assert_eq!(detailed.display_solution, result.display_solution);
        let serialized = result.serialize();
        let restored = ctx.deserialize_solve_result(&serialized).unwrap();
        assert_eq!(restored, result);
    }
}
