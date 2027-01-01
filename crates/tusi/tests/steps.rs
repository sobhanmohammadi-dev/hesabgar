//! Integration tests for step-by-step solving traces.

use tusi::MathError;
use tusi::symbolic::{
    CancelToken, ChangedRegion, Condition, Context, Equation, EquationSide, ExplanationLevel,
    FinalVerification, IdentityId, MathState, MathematicalRule, Operation, RegionNodeId, RuleId,
    SolutionSet, SolveRequest, SolveResult, Span, Step, StepId, Symbol, Verification,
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
    assert_eq!(result.steps.len(), 4);
    for pair in result.steps.windows(2) {
        assert_eq!(pair[1].before, pair[0].after);
    }

    let first = &result.steps[0];
    assert_eq!(first.step_id.as_str(), "step-1");
    assert_eq!(first.sequence_number, 1);
    assert_eq!(
        first.before.serialized,
        format!("{} = {}", equation.lhs(), equation.rhs())
    );
    assert_eq!(first.before.display.to_string(), "5 + 2*x = 15");
    assert_eq!(first.after.serialized, "2*x = 10");
    assert_eq!(first.after.display.to_string(), "2*x = 15 - 5");
    assert_eq!(
        first.operation,
        Operation::SubtractBothSides {
            value: ctx.integer(5)
        }
    );
    assert_eq!(first.verification, Verification::Equivalent);
    assert_eq!(first.conditions.len(), 0);
    assert!(!first.changed_region.node_ids.is_empty());
    assert_eq!(
        first.changed_region.spans,
        vec![Span::new(0, 7).unwrap(), Span::new(10, 12).unwrap()]
    );
    assert_eq!(first.before.equation.lhs_span(), Span::new(0, 7));
    assert_eq!(first.before.equation.rhs_span(), Span::new(10, 12));
    assert_eq!(
        result.steps[1].changed_region.spans,
        vec![Span::new(10, 12).unwrap()]
    );
    assert_eq!(
        result.steps[2].changed_region.spans,
        vec![Span::new(0, 7).unwrap(), Span::new(10, 12).unwrap()]
    );
    assert_eq!(
        result.steps[3].changed_region.spans,
        vec![Span::new(10, 12).unwrap()]
    );
    assert!(!first.mathematical_rule.id.as_str().is_empty());
    assert!(!first.mathematical_rule.statement.is_empty());
    assert!(!first.explanation.is_empty());
    assert!(!first.is_final);

    let second = &result.steps[1];
    assert_eq!(second.step_id.as_str(), "step-2");
    assert_eq!(second.sequence_number, 2);
    assert_eq!(second.before.display.to_string(), "2*x = 15 - 5");
    assert_eq!(second.after.display.to_string(), "2*x = 10");
    assert_eq!(second.after.serialized, "2*x = 10");
    match &second.operation {
        Operation::EvaluateArithmetic { target } => {
            assert_eq!(target.description, "15 - 5");
            assert_eq!(target.node_ids, vec![second.after.right_root_id()]);
        }
        other => panic!("expected EvaluateArithmetic, got {other:?}"),
    }
    assert_eq!(second.verification, Verification::Equivalent);
    assert!(second.conditions.is_empty());
    assert!(!second.is_final);

    let third = &result.steps[2];
    assert_eq!(third.step_id.as_str(), "step-3");
    assert_eq!(third.sequence_number, 3);
    assert_eq!(third.before, second.after);
    assert_eq!(third.after.serialized, "x = 5");
    assert_eq!(third.after.display.to_string(), "x = 10 / 2");
    assert_eq!(
        third.operation,
        Operation::DivideBothSides {
            value: ctx.integer(2),
            nonzero_reason: "the coefficient of the target variable is nonzero".to_string(),
        }
    );
    assert_eq!(third.verification, Verification::SolutionPreserving);
    assert_eq!(
        third.conditions,
        vec![Condition {
            expression: ctx.integer(2),
            requirement: "nonzero".to_string(),
        }]
    );
    assert!(!third.changed_region.node_ids.is_empty());
    assert!(!third.is_final);

    let fourth = &result.steps[3];
    assert_eq!(fourth.step_id.as_str(), "step-4");
    assert_eq!(fourth.sequence_number, 4);
    assert_eq!(fourth.before, third.after);
    assert_eq!(fourth.after.display.to_string(), "x = 5");
    assert_eq!(fourth.after.serialized, "x = 5");
    match &fourth.operation {
        Operation::EvaluateArithmetic { target } => {
            assert_eq!(target.description, "10 / 2");
            assert_eq!(target.node_ids, vec![fourth.after.right_root_id()]);
        }
        other => panic!("expected EvaluateArithmetic, got {other:?}"),
    }
    assert_eq!(fourth.verification, Verification::Equivalent);
    assert!(fourth.is_final);

    let repeated = ctx.solve_with_steps(&equation, &x).unwrap();
    assert_eq!(repeated, result);
}

#[test]
fn golden_four_step_trace_keeps_deferred_arithmetic() {
    let ctx = Context::new();
    let equation = ctx.parse_equation("2*x + 5 = 15").unwrap();
    let x = Symbol::new("x").unwrap();
    let result = ctx.solve_with_steps(&equation, &x).unwrap();

    let before: Vec<String> = result
        .steps
        .iter()
        .map(|step| step.before.display.to_string())
        .collect();
    assert_eq!(
        before,
        vec!["5 + 2*x = 15", "2*x = 15 - 5", "2*x = 10", "x = 10 / 2"]
    );
    let after: Vec<String> = result
        .steps
        .iter()
        .map(|step| step.after.display.to_string())
        .collect();
    assert_eq!(
        after,
        vec!["2*x = 15 - 5", "2*x = 10", "x = 10 / 2", "x = 5"]
    );
    let explanations: Vec<&str> = result
        .steps
        .iter()
        .map(|step| step.explanation.as_str())
        .collect();
    assert_eq!(
        explanations,
        vec![
            "Subtract 5 from both sides.",
            "Evaluate 15 - 5 on the right side.",
            "Divide both sides by 2.",
            "Evaluate 10 / 2 on the right side."
        ]
    );
    let rules: Vec<&str> = result
        .steps
        .iter()
        .map(|step| step.mathematical_rule.id.as_str())
        .collect();
    assert_eq!(
        rules,
        vec![
            "equality-subtract-both-sides",
            "evaluate-arithmetic",
            "equality-divide-both-sides",
            "evaluate-arithmetic"
        ]
    );
    assert_eq!(result.display_solution, "x = 5");
    assert_eq!(
        result.exact_solution,
        SolutionSet::Finite(vec![ctx.integer(5)])
    );
    assert_eq!(
        result.verification,
        FinalVerification::VerifiedAgainstOriginal
    );
    assert_eq!(result.steps[3].changed_region.description, "10 / 2");
    assert_eq!(result.steps[1].changed_region.description, "15 - 5");
    assert!(result.steps[3].is_final);
    assert!(result.steps[..3].iter().all(|step| !step.is_final));
}

#[test]
fn changed_region_ids_stay_unique_when_both_sides_change() {
    let ctx = Context::new();
    let equation = ctx.parse_equation("2*x + 5 = 15").unwrap();
    let x = Symbol::new("x").unwrap();
    let result = ctx.solve_with_steps(&equation, &x).unwrap();

    for step in [&result.steps[0], &result.steps[2]] {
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
    for step in [&result.steps[1], &result.steps[3]] {
        assert_eq!(step.changed_region.node_ids.len(), 1);
        let right = step.changed_region.node_ids[0];
        assert_eq!(right.side, EquationSide::Right);
        assert_eq!(right, step.after.right_root_id());
        assert_eq!(step.after.node(right), Some(step.after.equation.rhs()));
        assert_eq!(right.to_string(), "rhs:1");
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
    let third = &result.steps[2];
    assert_eq!(
        third
            .after
            .node(third.changed_region.node_ids[0])
            .map(ToString::to_string),
        Some("x".to_string())
    );
    assert_eq!(
        third
            .after
            .node(third.changed_region.node_ids[1])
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
    assert_eq!(result.steps.len(), 4);
    assert_eq!(
        result.steps[0].operation,
        Operation::AddBothSides {
            value: ctx.integer(6)
        }
    );
    assert_eq!(result.steps[0].after.serialized, "3*x = 15");
    assert_eq!(result.steps[0].after.display.to_string(), "3*x = 9 + 6");
    assert_eq!(result.steps[1].after.display.to_string(), "3*x = 15");
    assert_eq!(
        result.steps[2].operation,
        Operation::DivideBothSides {
            value: ctx.integer(3),
            nonzero_reason: "the coefficient of the target variable is nonzero".to_string(),
        }
    );
    assert_eq!(result.steps[2].after.display.to_string(), "x = 15 / 3");
    assert_eq!(result.steps[3].after.serialized, "x = 5");
    assert_eq!(result.steps[3].after.display.to_string(), "x = 5");
    assert!(result.steps[3].is_final);

    let equation = ctx.parse_equation("-x + 2 = 5").unwrap();
    let result = ctx.solve_with_steps(&equation, &x).unwrap();
    assert_eq!(result.display_solution, "x = -3");
    assert_eq!(result.steps.len(), 4);
    assert_eq!(result.steps[0].after.serialized, "-x = 3");
    assert_eq!(result.steps[0].after.display.to_string(), "-x = 5 - 2");
    assert_eq!(result.steps[2].after.display.to_string(), "x = 3 / -1");
    assert_eq!(
        result.steps[2].operation,
        Operation::DivideBothSides {
            value: ctx.integer(-1),
            nonzero_reason: "the coefficient of the target variable is nonzero".to_string(),
        }
    );
    assert_eq!(result.steps[3].after.display.to_string(), "x = -3");
    assert!(result.steps[3].is_final);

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
fn non_linear_trace_factors_and_checks_candidates() {
    let ctx = Context::new();
    let x = Symbol::new("x").unwrap();

    let equation = ctx.parse_equation("x^2 = 4").unwrap();
    let result = ctx.solve_with_steps(&equation, &x).unwrap();
    assert_eq!(
        result.exact_solution,
        SolutionSet::Finite(vec![ctx.integer(-2), ctx.integer(2)])
    );
    assert_eq!(result.display_solution, "x = -2 or x = 2");
    assert_eq!(
        result.verification,
        FinalVerification::VerifiedAgainstOriginal
    );
    assert_eq!(result.steps.len(), 4);
    assert_eq!(
        result.steps[0].operation,
        Operation::SubtractBothSides {
            value: ctx.integer(4)
        }
    );
    assert_eq!(result.steps[0].after.serialized, "-4 + x^2 = 0");
    assert!(matches!(
        result.steps[1].operation,
        Operation::Factor { .. }
    ));
    assert_eq!(
        result.steps[1].mathematical_rule.id.as_str(),
        "polynomial-factorization"
    );
    assert_eq!(result.steps[1].before, result.steps[0].after);
    let factored = result.steps[1].after.serialized.clone();
    assert!(factored.contains('*'));
    assert!(factored.ends_with(" = 0"));

    let first_candidate = &result.steps[2];
    assert_eq!(first_candidate.after.serialized, "x = -2");
    assert_eq!(
        first_candidate.operation,
        Operation::CandidateSolution {
            value: ctx.integer(-2)
        }
    );
    assert!(matches!(
        first_candidate.verification,
        Verification::CandidateNeedsCheck { .. }
    ));
    assert_eq!(
        first_candidate.mathematical_rule.id.as_str(),
        "zero-product-property"
    );
    assert_eq!(first_candidate.before, result.steps[1].after);
    assert!(first_candidate.explanation.contains("2 + x"));

    let second_candidate = &result.steps[3];
    assert_eq!(second_candidate.after.serialized, "x = 2");
    assert_eq!(
        second_candidate.operation,
        Operation::CandidateSolution {
            value: ctx.integer(2)
        }
    );
    assert_eq!(second_candidate.before, result.steps[1].after);
    assert!(second_candidate.explanation.contains("-2 + x"));
    assert!(second_candidate.is_final);
    assert!(!first_candidate.is_final);

    let restored = ctx.deserialize_solve_result(&result.serialize()).unwrap();
    assert_eq!(restored, result);

    let cubic = ctx.parse_equation("x^3 = x").unwrap();
    let result = ctx.solve_with_steps(&cubic, &x).unwrap();
    assert_eq!(result.display_solution, "x = -1 or x = 0 or x = 1");
    assert_eq!(
        result.verification,
        FinalVerification::VerifiedAgainstOriginal
    );
    assert_eq!(
        result
            .steps
            .iter()
            .filter(|step| matches!(step.operation, Operation::CandidateSolution { .. }))
            .count(),
        3
    );

    let repeated = ctx.parse_equation("x^2 - 2*x + 1 = 0").unwrap();
    let result = ctx.solve_with_steps(&repeated, &x).unwrap();
    assert_eq!(result.display_solution, "x = 1");
    assert_eq!(
        result.exact_solution,
        SolutionSet::Finite(vec![ctx.integer(1)])
    );
    assert_eq!(
        result.verification,
        FinalVerification::VerifiedAgainstOriginal
    );
    assert_eq!(
        result
            .steps
            .iter()
            .filter(|step| matches!(step.operation, Operation::CandidateSolution { .. }))
            .count(),
        1
    );
}

#[test]
fn irrational_quadratic_trace_uses_formula_and_checks_candidates() {
    let ctx = Context::new();
    let x = Symbol::new("x").unwrap();
    let equation = ctx.parse_equation("x^2 = 2").unwrap();
    let result = ctx.solve_with_steps(&equation, &x).unwrap();

    assert_eq!(result.display_solution, "x = -sqrt(2) or x = sqrt(2)");
    assert_eq!(
        result.verification,
        FinalVerification::VerifiedAgainstOriginal
    );
    assert_eq!(result.steps.len(), 3);
    assert_eq!(result.steps[0].after.serialized, "-2 + x^2 = 0");
    assert_eq!(result.steps[1].before, result.steps[0].after);
    assert_eq!(result.steps[2].before, result.steps[0].after);
    for step in [&result.steps[1], &result.steps[2]] {
        assert!(matches!(
            step.operation,
            Operation::CandidateSolution { .. }
        ));
        assert!(matches!(
            step.verification,
            Verification::CandidateNeedsCheck { .. }
        ));
        assert_eq!(step.mathematical_rule.id.as_str(), "quadratic-formula");
    }
    let restored = ctx.deserialize_solve_result(&result.serialize()).unwrap();
    assert_eq!(restored, result);

    let scaled = ctx.parse_equation("x^2 = 8").unwrap();
    let result = ctx.solve_with_steps(&scaled, &x).unwrap();
    assert_eq!(result.display_solution, "x = -2*sqrt(2) or x = 2*sqrt(2)");
    assert_eq!(
        result.verification,
        FinalVerification::VerifiedAgainstOriginal
    );
    assert_eq!(
        ctx.simplify(&ctx.parse("(2*sqrt(2))^2").unwrap()),
        ctx.integer(8)
    );
}

#[test]
fn parsed_equation_spans_use_original_bytes() {
    let ctx = Context::new();
    let equation = ctx.parse_equation("  x + 1 = ۵  ").unwrap();
    assert_eq!(equation.lhs_span(), Span::new(2, 7));
    assert_eq!(equation.rhs_span(), Span::new(10, 12));

    let unspanned = Equation::new(ctx.parse("x").unwrap(), ctx.integer(1));
    assert_eq!(unspanned.lhs_span(), None);
    assert_eq!(unspanned.rhs_span(), None);
}

#[test]
fn cross_step_shared_nodes_link_unchanged_subtrees() {
    let ctx = Context::new();
    let equation = ctx.parse_equation("2*x + 5 = 15").unwrap();
    let x = Symbol::new("x").unwrap();
    let result = ctx.solve_with_steps(&equation, &x).unwrap();

    for step in [&result.steps[1], &result.steps[3]] {
        let shared = step.shared_nodes();
        let expected = step.before.lhs_node_ids.len() + step.before.rhs_node_ids.len();
        assert_eq!(shared.len(), expected);
        for link in &shared {
            assert_eq!(link.before, link.after);
            match link.side {
                EquationSide::Left => assert_eq!(
                    step.before.lhs_node_ids.path(link.before),
                    Some(link.path.as_slice())
                ),
                EquationSide::Right => assert_eq!(
                    step.before.rhs_node_ids.path(link.before),
                    Some(link.path.as_slice())
                ),
            }
        }
    }
    assert_eq!(
        result.steps[1].shared_nodes(),
        result.steps[1].shared_nodes()
    );
    assert!(result.steps[0].shared_nodes().is_empty());
}

#[test]
fn step_and_result_serialization_round_trip() {
    let ctx = Context::new();
    let equation = ctx.parse_equation("2*x + 5 = 15").unwrap();
    let x = Symbol::new("x").unwrap();
    let result = ctx.solve_with_steps(&equation, &x).unwrap();

    for step in &result.steps {
        let text = step.serialize();
        assert!(text.starts_with("tusi-step-v1:"));
        let restored = ctx.deserialize_step(&text).unwrap();
        assert_eq!(&restored, step);
    }
    let text = result.serialize();
    assert!(text.starts_with("tusi-step-v1:"));
    let restored = ctx.deserialize_solve_result(&text).unwrap();
    assert_eq!(restored, result);
    assert_eq!(restored.serialize(), text);
    assert_eq!(restored.steps[0].after.display.to_string(), "2*x = 15 - 5");
    assert_eq!(restored.steps[2].after.display.to_string(), "x = 10 / 2");
}

#[test]
fn step_serialization_covers_all_operation_fields_and_spans() {
    let ctx = Context::new();
    let before = MathState::new(Equation::new(ctx.parse("x^2 - 1").unwrap(), ctx.integer(0)));
    let after = MathState::new(Equation::new(
        ctx.parse("(-1 + x)*(1 + x)").unwrap(),
        ctx.integer(0),
    ));
    let span = Span::new(0, 5).unwrap();
    let target = ChangedRegion {
        node_ids: vec![RegionNodeId {
            side: EquationSide::Left,
            node_id: before.lhs_node_ids.id_at(&[0]).unwrap(),
        }],
        spans: vec![span],
        description: "left side".to_string(),
    };
    let step = Step {
        step_id: StepId::new("custom-step"),
        sequence_number: 7,
        before: before.clone(),
        changed_region: target.clone(),
        operation: Operation::ApplyIdentity {
            identity: IdentityId::DifferenceOfSquares,
            target,
        },
        mathematical_rule: MathematicalRule {
            id: RuleId::new("difference-of-squares"),
            statement: "a^2 - b^2 = (a - b)*(a + b)".to_string(),
        },
        after,
        explanation: "Factor the difference of squares.".to_string(),
        conditions: vec![Condition {
            expression: ctx.integer(2),
            requirement: "nonzero".to_string(),
        }],
        verification: Verification::CandidateNeedsCheck {
            reason: "check candidate".to_string(),
        },
        is_final: true,
    };
    let text = step.serialize();
    let restored = ctx.deserialize_step(&text).unwrap();
    assert_eq!(restored, step);
    assert_eq!(restored.changed_region.spans, vec![span]);
    assert_eq!(restored.sequence_number, 7);

    let result = SolveResult {
        exact_solution: SolutionSet::Finite(vec![ctx.integer(-1), ctx.integer(1)]),
        display_solution: "x = -1 or x = 1".to_string(),
        steps: vec![step],
        verification: FinalVerification::PartiallyVerified {
            reason: "candidate check".to_string(),
        },
        error: None,
    };
    let restored = ctx.deserialize_solve_result(&result.serialize()).unwrap();
    assert_eq!(restored, result);
}

#[test]
fn step_serialization_rejects_bad_documents() {
    let ctx = Context::new();
    let equation = ctx.parse_equation("2*x + 5 = 15").unwrap();
    let x = Symbol::new("x").unwrap();
    let result = ctx.solve_with_steps(&equation, &x).unwrap();
    let text = result.serialize();

    assert!(ctx.deserialize_step("tusi-expr-v1:x").is_err());
    assert!(
        ctx.deserialize_solve_result(&text[..text.len() - 1])
            .is_err()
    );
    let tampered = text.replace("\"step-1\"", "\"step-9\"");
    assert!(
        ctx.deserialize_step(&tampered.replace("is_final\":false", "is_final\":true"))
            .is_err()
    );
    let unknown = text.replace("{\"after\"", "{\"extra\":1,\"after\"");
    assert!(ctx.deserialize_solve_result(&unknown).is_err());
    let bad_prefix = text.replace("tusi-step-v1:", "tusi-step-v9:");
    assert!(ctx.deserialize_solve_result(&bad_prefix).is_err());
}

#[test]
fn solve_request_supports_explanation_levels_and_errors() {
    let ctx = Context::new();
    let equation = ctx.parse_equation("2*x + 5 = 15").unwrap();
    let x = Symbol::new("x").unwrap();
    let problem = MathState::new(equation.clone());

    let compact_request = SolveRequest::new(problem, x.clone());
    let compact = ctx.solve_request(&compact_request);
    assert_eq!(compact, ctx.solve_with_steps(&equation, &x).unwrap());

    let detailed = ctx.solve_request(
        &compact_request
            .clone()
            .with_explanation_level(ExplanationLevel::Detailed),
    );
    assert_eq!(detailed.steps.len(), compact.steps.len());
    assert_eq!(detailed.display_solution, compact.display_solution);
    assert_eq!(detailed.exact_solution, compact.exact_solution);
    for (short, long) in compact.steps.iter().zip(&detailed.steps) {
        assert!(long.explanation.starts_with(&short.explanation));
        assert!(long.explanation.contains(&long.mathematical_rule.statement));
        assert_ne!(long.explanation, short.explanation);
        assert_eq!(long.changed_region, short.changed_region);
    }

    let token = CancelToken::new();
    let cancellation_request = SolveRequest::new(MathState::new(equation.clone()), x.clone())
        .with_cancellation(token.clone());
    let cancelled_before = ctx.solve_request(&cancellation_request);
    assert_eq!(cancelled_before.error, None);
    assert_eq!(cancelled_before.display_solution, "x = 5");
    token.cancel();
    let cancelled = ctx.solve_request(&cancellation_request);
    assert_eq!(cancelled.error, Some(MathError::Cancelled));
    assert!(cancelled.steps.is_empty());
    assert_eq!(
        cancelled.verification,
        FinalVerification::Unavailable {
            reason: "operation cancelled".to_string()
        }
    );

    let failed_equation = ctx.parse_equation("x^3 = 8").unwrap();
    let failed = ctx.solve_request(&SolveRequest::new(MathState::new(failed_equation), x));
    assert!(matches!(
        failed.error,
        Some(MathError::Unsupported {
            operation: "Context::solve_with_steps"
        })
    ));
    assert!(failed.steps.is_empty());
    assert_eq!(failed.display_solution, "");
    assert_eq!(
        failed.verification,
        FinalVerification::Unavailable {
            reason: "unsupported operation: Context::solve_with_steps".to_string()
        }
    );
}

#[test]
fn step_trace_rejects_unsupported_equations() {
    let ctx = Context::new();
    let x = Symbol::new("x").unwrap();

    for text in [
        "x^2 + x - 1 = 0",
        "x^2 + 1 = 0",
        "x^3 = 8",
        "x + y = 5",
        "2*x = 2*x",
    ] {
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
