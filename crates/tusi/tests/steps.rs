//! Integration tests for step-by-step solving traces.

use tusi::MathError;
use tusi::symbolic::{
    Condition, Context, EquationSide, FinalVerification, Operation, SolutionSet, Symbol,
    Verification,
};

#[test]
fn linear_trace_isolates_variable_and_verifies() {
    let ctx = Context::new();
    let equation = ctx.parse_equation("2*x + 5 = 15").unwrap();
    let x = Symbol::new("x").unwrap();
    let result = ctx.solve_with_steps(&equation, &x).unwrap();

    assert_eq!(
        result.exact_solution,
        SolutionSet::Finite(vec![ctx.integer(5)])
    );
    assert_eq!(result.display_solution, "x = 5");
    assert_eq!(
        result.verification,
        FinalVerification::VerifiedAgainstOriginal
    );
    assert_eq!(result.error, None);
    assert_eq!(result.steps.len(), 2);

    let first = &result.steps[0];
    assert_eq!(first.step_id.as_str(), "step-1");
    assert_eq!(first.sequence_number, 1);
    assert_eq!(
        first.before.serialized,
        format!("{} = {}", equation.lhs(), equation.rhs())
    );
    assert_eq!(first.after.serialized, "2*x = 10");
    assert_eq!(
        first.operation,
        Operation::SubtractBothSides {
            value: ctx.integer(5)
        }
    );
    assert_eq!(first.verification, Verification::Equivalent);
    assert_eq!(first.conditions.len(), 0);
    assert!(!first.changed_region.node_ids.is_empty());
    assert!(first.changed_region.spans.is_empty());
    assert!(!first.mathematical_rule.id.as_str().is_empty());
    assert!(!first.mathematical_rule.statement.is_empty());
    assert!(!first.explanation.is_empty());
    assert!(!first.is_final);

    let second = &result.steps[1];
    assert_eq!(second.step_id.as_str(), "step-2");
    assert_eq!(second.sequence_number, 2);
    assert_eq!(second.before, first.after);
    assert_eq!(second.after.serialized, "x = 5");
    assert_eq!(
        second.operation,
        Operation::DivideBothSides {
            value: ctx.integer(2),
            nonzero_reason: "the coefficient of the target variable is nonzero".to_string(),
        }
    );
    assert_eq!(second.verification, Verification::SolutionPreserving);
    assert_eq!(
        second.conditions,
        vec![Condition {
            expression: ctx.integer(2),
            requirement: "nonzero".to_string(),
        }]
    );
    assert!(!second.changed_region.node_ids.is_empty());
    assert!(second.is_final);

    let repeated = ctx.solve_with_steps(&equation, &x).unwrap();
    assert_eq!(repeated, result);
}

#[test]
fn changed_region_ids_stay_unique_when_both_sides_change() {
    let ctx = Context::new();
    let equation = ctx.parse_equation("2*x + 5 = 15").unwrap();
    let x = Symbol::new("x").unwrap();
    let result = ctx.solve_with_steps(&equation, &x).unwrap();

    for step in &result.steps {
        assert_eq!(step.changed_region.node_ids.len(), 2);
        let left = step.changed_region.node_ids[0];
        let right = step.changed_region.node_ids[1];
        assert_eq!(left.side, EquationSide::Left);
        assert_eq!(right.side, EquationSide::Right);
        assert_ne!(left, right);
        assert_eq!(left.node_id, step.after.lhs_node_ids.root_id());
        assert_eq!(right.node_id, step.after.rhs_node_ids.root_id());
        assert_eq!(left, step.after.left_root_id());
        assert_eq!(right, step.after.right_root_id());
        assert_eq!(step.after.node(left), Some(step.after.equation.lhs()));
        assert_eq!(step.after.node(right), Some(step.after.equation.rhs()));
        assert_eq!(left.to_string(), "lhs:1");
        assert_eq!(right.to_string(), "rhs:1");

        let mut seen = step.changed_region.node_ids.clone();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), step.changed_region.node_ids.len());
    }

    let first = &result.steps[0];
    assert_eq!(
        first
            .after
            .node(first.changed_region.node_ids[0])
            .map(ToString::to_string),
        Some("2*x".to_string())
    );
    assert_eq!(
        first
            .after
            .node(first.changed_region.node_ids[1])
            .map(ToString::to_string),
        Some("10".to_string())
    );
    let second = &result.steps[1];
    assert_eq!(
        second
            .after
            .node(second.changed_region.node_ids[0])
            .map(ToString::to_string),
        Some("x".to_string())
    );
    assert_eq!(
        second
            .after
            .node(second.changed_region.node_ids[1])
            .map(ToString::to_string),
        Some("5".to_string())
    );
}

#[test]
fn linear_trace_handles_addition_and_negative_coefficients() {
    let ctx = Context::new();
    let x = Symbol::new("x").unwrap();

    let equation = ctx.parse_equation("3*x - 6 = 9").unwrap();
    let result = ctx.solve_with_steps(&equation, &x).unwrap();
    assert_eq!(result.display_solution, "x = 5");
    assert_eq!(result.steps.len(), 2);
    assert_eq!(
        result.steps[0].operation,
        Operation::AddBothSides {
            value: ctx.integer(6)
        }
    );
    assert_eq!(result.steps[0].after.serialized, "3*x = 15");
    assert_eq!(result.steps[1].after.serialized, "x = 5");
    assert!(result.steps[1].is_final);

    let equation = ctx.parse_equation("-x + 2 = 5").unwrap();
    let result = ctx.solve_with_steps(&equation, &x).unwrap();
    assert_eq!(result.display_solution, "x = -3");
    assert_eq!(result.steps.len(), 2);
    assert_eq!(result.steps[0].after.serialized, "-x = 3");
    assert_eq!(
        result.steps[1].operation,
        Operation::DivideBothSides {
            value: ctx.integer(-1),
            nonzero_reason: "the coefficient of the target variable is nonzero".to_string(),
        }
    );

    let already_solved = ctx.parse_equation("x = 5").unwrap();
    let result = ctx.solve_with_steps(&already_solved, &x).unwrap();
    assert_eq!(result.display_solution, "x = 5");
    assert!(result.steps.is_empty());
    assert_eq!(
        result.verification,
        FinalVerification::VerifiedAgainstOriginal
    );
}

#[test]
fn step_trace_rejects_unsupported_equations() {
    let ctx = Context::new();
    let x = Symbol::new("x").unwrap();

    for text in ["x^2 = 4", "x + y = 5", "2*x = 2*x"] {
        let equation = ctx.parse_equation(text).unwrap();
        assert!(
            matches!(
                ctx.solve_with_steps(&equation, &x),
                Err(MathError::Unsupported {
                    operation: "Context::solve_with_steps"
                })
            ),
            "expected Unsupported for {text}"
        );
    }
}
