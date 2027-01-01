//! Integration tests for the application service and its contracts.

use std::collections::BTreeMap;

use hesabgar_core::{
    Explanation, ExpressionOperation, SERVICE_CONTRACT_VERSION, SERVICE_SERIALIZATION_PREFIX,
    Service, ServiceError, ServiceErrorKind, ServiceRequest, ServiceResponse, ServiceResult,
};
use tusi::MathError;
use tusi::symbolic::{Context, FinalVerification, Limits, Symbol};

fn expect_result(response: &ServiceResponse) -> &ServiceResult {
    assert!(response.is_ok(), "expected success, got {response:?}");
    assert!(response.error().is_none());
    response.result().expect("successful response has a result")
}

fn expect_error(response: &ServiceResponse) -> &ServiceError {
    assert!(!response.is_ok(), "expected failure, got {response:?}");
    assert!(response.result().is_none());
    response.error().expect("failed response has an error")
}

#[test]
fn evaluates_exact_and_approximate_values() {
    let service = Service::new();

    let exact = service.execute(&ServiceRequest::Evaluate {
        expression: "x^2 + 1".to_string(),
        assignments: BTreeMap::from([("x".to_string(), "3".to_string())]),
    });
    assert!(exact.diagnostics.is_empty());
    let ServiceResult::Value(value) = expect_result(&exact) else {
        panic!("expected value result");
    };
    assert!(value.exact);
    assert_eq!(value.canonical, "10");
    assert_eq!(value.display, "10");
    assert!(value.display_exact);

    let rounded = service.execute(&ServiceRequest::evaluate("1/3"));
    let ServiceResult::Value(value) = expect_result(&rounded) else {
        panic!("expected value result");
    };
    assert!(value.exact);
    assert_eq!(value.canonical, "1/3");
    assert!(!value.display_exact);
    assert_ne!(value.display, "1/3");

    let irrational = service.execute(&ServiceRequest::evaluate("sqrt(2)"));
    let ServiceResult::Value(value) = expect_result(&irrational) else {
        panic!("expected value result");
    };
    assert!(!value.exact);
    assert!(!value.display_exact);
    assert!(!value.canonical.is_empty());
    assert!(!value.display.is_empty());
}

#[test]
fn routes_every_expression_operation_through_tusi() {
    let service = Service::new();
    let ctx = Context::new();
    let x = Symbol::new("x").unwrap();

    let simplify_expr = ctx.parse("x + x").unwrap();
    let expand_expr = ctx.parse("(x + 1)^2").unwrap();
    let factor_expr = ctx.parse("x^2 - 1").unwrap();
    let differentiate_expr = ctx.parse("x^3").unwrap();
    let integrate_expr = ctx.parse("x^2").unwrap();
    let substitute_expr = ctx.parse("x^2").unwrap();
    let replacement = ctx.parse("x + 1").unwrap();

    let cases = [
        (
            ExpressionOperation::Simplify,
            "x + x",
            ctx.simplify(&simplify_expr).serialize(),
        ),
        (
            ExpressionOperation::Expand,
            "(x + 1)^2",
            ctx.expand(&expand_expr).unwrap().serialize(),
        ),
        (
            ExpressionOperation::Factor,
            "x^2 - 1",
            ctx.factor(&factor_expr).unwrap().serialize(),
        ),
        (
            ExpressionOperation::Differentiate {
                symbol: "x".to_string(),
            },
            "x^3",
            ctx.differentiate(&differentiate_expr, &x)
                .unwrap()
                .serialize(),
        ),
        (
            ExpressionOperation::Integrate {
                symbol: "x".to_string(),
            },
            "x^2",
            ctx.integrate(&integrate_expr, &x).unwrap().serialize(),
        ),
        (
            ExpressionOperation::Substitute {
                symbol: "x".to_string(),
                replacement: "x + 1".to_string(),
            },
            "x^2",
            ctx.substitute(&substitute_expr, &x, &replacement)
                .serialize(),
        ),
    ];

    for (operation, expression, expected_serialized) in cases {
        let request = ServiceRequest::expression(expression, operation);
        let response = service.execute(&request);
        assert!(
            response.diagnostics.is_empty(),
            "unexpected diagnostics for {expression}: {:?}",
            response.diagnostics
        );
        let ServiceResult::Expression(output) = expect_result(&response) else {
            panic!("expected expression result for {expression}");
        };
        assert_eq!(output.serialized, expected_serialized);
        assert!(output.serialized.starts_with("tusi-expr-v1:"));
        assert!(!output.canonical.is_empty());
        assert!(ctx.parse(&output.canonical).is_ok());
    }

    let expanded = service.execute(&ServiceRequest::expression(
        "(x + 1)^2",
        ExpressionOperation::Expand,
    ));
    let ServiceResult::Expression(output) = expect_result(&expanded) else {
        panic!("expected expression result");
    };
    assert_eq!(output.canonical, "1 + 2*x + x^2");

    let differentiated = service.execute(&ServiceRequest::expression(
        "x^3",
        ExpressionOperation::Differentiate {
            symbol: "x".to_string(),
        },
    ));
    let ServiceResult::Expression(output) = expect_result(&differentiated) else {
        panic!("expected expression result");
    };
    assert_eq!(output.canonical, "3*x^2");
}

#[test]
fn collects_and_serializes_structured_diagnostics() {
    let service = Service::new();
    let response = service.execute(&ServiceRequest::expression(
        "sqrt(-4) + x",
        ExpressionOperation::Simplify,
    ));
    assert!(response.is_ok());
    assert!(!response.diagnostics.is_empty());
    let diagnostic = response
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E003")
        .expect("domain diagnostic");
    assert_eq!(diagnostic.name, "domain-error");
    assert_eq!(diagnostic.severity, "error");
    assert!(!diagnostic.message.is_empty());
    assert!(diagnostic.span_start.is_none());
    assert!(diagnostic.span_end.is_none());

    let wire = response.serialize();
    let decoded = ServiceResponse::deserialize(&wire).unwrap();
    assert_eq!(decoded, response);
    assert_eq!(decoded.serialize(), wire);
}

#[test]
fn solves_equations_with_serialized_transformations() {
    let service = Service::new();
    let request = ServiceRequest::solve("2*x + 5 = 15", "x");
    let response = service.execute(&request);
    assert!(response.diagnostics.is_empty());
    let ServiceResult::Solve(output) = expect_result(&response) else {
        panic!("expected solve result");
    };
    assert_eq!(output.exact_solution, "5");
    assert_eq!(output.display_solution, "x = 5");
    assert_eq!(output.step_count, 4);
    assert_eq!(output.verification, "verified_against_original");
    assert!(output.result_document.starts_with("tusi-step-v1:"));
    assert_eq!(output.step_documents.len(), output.step_count);
    for document in &output.step_documents {
        assert!(document.starts_with("tusi-step-v1:"));
    }
    let restored = service
        .context()
        .deserialize_solve_result(&output.result_document)
        .expect("valid solve result document");
    assert_eq!(restored.display_solution, output.display_solution);
    assert_eq!(restored.steps.len(), output.step_count);
    assert!(matches!(
        restored.verification,
        FinalVerification::VerifiedAgainstOriginal
    ));
    for (document, step) in output.step_documents.iter().zip(&restored.steps) {
        assert_eq!(document, &step.serialize());
    }

    let quadratic = service.execute(&ServiceRequest::solve("x^2 = 4", "x"));
    let ServiceResult::Solve(output) = expect_result(&quadratic) else {
        panic!("expected solve result");
    };
    assert!(output.exact_solution.contains("-2"));
    assert!(output.exact_solution.contains("2"));
    assert!(output.display_solution.contains("x ="));
    assert_eq!(
        output.verification, "verified_against_original",
        "quadratic trace verification"
    );

    let mut detailed = ServiceRequest::solve("2*x + 5 = 15", "x");
    if let ServiceRequest::Solve { explanation, .. } = &mut detailed {
        *explanation = Explanation::Detailed;
    }
    let detailed_wire = detailed.serialize();
    assert!(detailed_wire.contains("\"explanation\":\"detailed\""));
    let detailed_response = service.execute(&detailed);
    let ServiceResult::Solve(detailed_output) = expect_result(&detailed_response) else {
        panic!("expected solve result");
    };
    assert_eq!(detailed_output.exact_solution, "5");
    assert_eq!(detailed_output.step_count, 4);
}

#[test]
fn normalizes_sets_and_evaluates_relations() {
    let service = Service::new();
    let response = service.execute(&ServiceRequest::set("{2, 1, 2} ∪ {3}"));
    assert!(response.diagnostics.is_empty());
    let ServiceResult::Set(output) = expect_result(&response) else {
        panic!("expected set result");
    };
    assert_eq!(output.canonical, "{1, 2, 3}");
    assert_eq!(output.cardinality, 3);
    assert!(output.serialized.starts_with("tusi-set-v1:"));
    let direct = service.context().parse_set("{2, 1, 2} ∪ {3}").unwrap();
    assert_eq!(output.serialized, direct.serialize());

    let relation_cases = [
        ("2 ∈ {1, 2}", true),
        ("3 ∈ {1, 2}", false),
        ("{1} ⊂ {1, 2}", true),
        ("{1, 3} ⊆ {1, 2}", false),
        ("{1, 2} = {2, 1}", true),
    ];
    for (relation, expected) in relation_cases {
        let response = service.execute(&ServiceRequest::set_relation(relation));
        assert!(response.diagnostics.is_empty());
        let ServiceResult::SetRelation(holds) = expect_result(&response) else {
            panic!("expected set relation result");
        };
        assert_eq!(*holds, expected, "relation {relation}");
    }
}

#[test]
fn maps_parse_limit_and_math_failures_to_stable_errors() {
    let service = Service::new();

    let syntax = service.execute(&ServiceRequest::evaluate("x +"));
    let error = expect_error(&syntax);
    assert_eq!(error.kind, ServiceErrorKind::Parse);
    assert!(error.position.is_some());
    assert!(!error.message.is_empty());
    let decoded = ServiceResponse::deserialize(&syntax.serialize()).unwrap();
    assert_eq!(decoded, syntax);

    let limited = Service::with_limits(Limits {
        max_input_len: 4,
        ..Limits::default()
    })
    .execute(&ServiceRequest::evaluate("x + 1"));
    assert_eq!(expect_error(&limited).kind, ServiceErrorKind::Limit);

    let domain = service.execute(&ServiceRequest::evaluate("sqrt(-4)"));
    let error = expect_error(&domain);
    assert_eq!(error.kind, ServiceErrorKind::Domain);
    assert!(
        domain
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E003")
    );

    let division = service.execute(&ServiceRequest::Evaluate {
        expression: "1/(x - 1)".to_string(),
        assignments: BTreeMap::from([("x".to_string(), "1".to_string())]),
    });
    assert_eq!(
        expect_error(&division).kind,
        ServiceErrorKind::DivisionByZero
    );

    let unsupported_solve = service.execute(&ServiceRequest::solve("x^3 - 2 = 0", "x"));
    assert_eq!(
        expect_error(&unsupported_solve).kind,
        ServiceErrorKind::Unsupported
    );

    let unsupported_integral = service.execute(&ServiceRequest::expression(
        "sin(x^2)",
        ExpressionOperation::Integrate {
            symbol: "x".to_string(),
        },
    ));
    assert_eq!(
        expect_error(&unsupported_integral).kind,
        ServiceErrorKind::Unsupported
    );

    let bad_set = service.execute(&ServiceRequest::set("{1,}"));
    assert_eq!(expect_error(&bad_set).kind, ServiceErrorKind::Parse);

    let bad_relation = service.execute(&ServiceRequest::set_relation("{1} ⊆"));
    assert_eq!(expect_error(&bad_relation).kind, ServiceErrorKind::Parse);

    assert_eq!(
        ServiceError::from_math(MathError::Overflow).kind,
        ServiceErrorKind::Overflow
    );
    assert_eq!(
        ServiceError::from_math(MathError::Cancelled).kind,
        ServiceErrorKind::Cancelled
    );
}

#[test]
fn versioned_contract_round_trips_every_request_kind() {
    let requests = [
        ServiceRequest::evaluate_with("x + 1", "x", "2"),
        ServiceRequest::expression("x + x", ExpressionOperation::Simplify),
        ServiceRequest::expression("(x + 1)^2", ExpressionOperation::Expand),
        ServiceRequest::expression("x^2 - 1", ExpressionOperation::Factor),
        ServiceRequest::expression(
            "x^2",
            ExpressionOperation::Differentiate {
                symbol: "x".to_string(),
            },
        ),
        ServiceRequest::expression(
            "x^2",
            ExpressionOperation::Integrate {
                symbol: "x".to_string(),
            },
        ),
        ServiceRequest::expression(
            "x^2",
            ExpressionOperation::Substitute {
                symbol: "x".to_string(),
                replacement: "x + 1".to_string(),
            },
        ),
        ServiceRequest::solve("2*x + 5 = 15", "x"),
        ServiceRequest::set("{1, 2}"),
        ServiceRequest::set_relation("2 ∈ {1, 2}"),
    ];
    assert_eq!(SERVICE_CONTRACT_VERSION, "hesabgar-service-v1");
    assert!(SERVICE_SERIALIZATION_PREFIX.starts_with(SERVICE_CONTRACT_VERSION));
    let service = Service::new();
    for request in requests {
        let wire = request.serialize();
        assert!(wire.starts_with(SERVICE_SERIALIZATION_PREFIX));
        let decoded = ServiceRequest::deserialize(&wire).unwrap();
        assert_eq!(decoded, request);
        assert_eq!(decoded.serialize(), wire);

        let response = service.execute(&request);
        let response_wire = response.serialize();
        assert!(response_wire.starts_with(SERVICE_SERIALIZATION_PREFIX));
        let decoded_response = ServiceResponse::deserialize(&response_wire).unwrap();
        assert_eq!(decoded_response, response);
        assert_eq!(decoded_response.serialize(), response_wire);
    }
}

#[test]
fn serialized_execution_and_invalid_documents_are_safe() {
    let service = Service::new();
    let request = ServiceRequest::evaluate_with("x^2 + 1", "x", "3");
    let response_wire = service.execute_serialized(&request.serialize());
    let response = ServiceResponse::deserialize(&response_wire).unwrap();
    let ServiceResult::Value(value) = expect_result(&response) else {
        panic!("expected value result");
    };
    assert_eq!(value.canonical, "10");

    let invalid = service.execute_serialized("not-a-service-request");
    let response = ServiceResponse::deserialize(&invalid).unwrap();
    assert_eq!(
        expect_error(&response).kind,
        ServiceErrorKind::Serialization
    );
    assert!(response.diagnostics.is_empty());

    let invalid_cases = [
        "not-a-request",
        "tusi-set-v1:{\"kind\":\"set\"}",
        "hesabgar-service-v1:{",
        "hesabgar-service-v1:{\"kind\":\"unknown\"}",
        "hesabgar-service-v1:{\"kind\":\"evaluate\",\"expression\":\"1\"}",
        "hesabgar-service-v1:{\"kind\":\"set\",\"expression\":\"{1}\",\"extra\":1}",
        "hesabgar-service-v1:{\"kind\":\"expression\",\"expression\":\"x\",\"operation\":\"simplify\",\"symbol\":\"x\"}",
        "hesabgar-service-v1:{\"kind\":\"solve\",\"equation\":\"x = 1\",\"symbol\":\"x\",\"explanation\":\"verbose\"}",
        "hesabgar-service-v1:{\"kind\":\"evaluate\",\"expression\":\"1\",\"assignments\":{\"x\":1}}",
    ];
    for text in invalid_cases {
        let error =
            ServiceRequest::deserialize(text).expect_err(&format!("document must fail: {text}"));
        assert_eq!(error.kind, ServiceErrorKind::Serialization, "{text}");
    }

    let invalid_responses = [
        "hesabgar-service-v1:{\"ok\":true,\"result\":{\"kind\":\"set_relation\",\"holds\":\"yes\"},\"diagnostics\":[]}",
        "hesabgar-service-v1:{\"ok\":true,\"result\":{\"kind\":\"set_relation\",\"holds\":true},\"error\":null,\"diagnostics\":[]}",
        "hesabgar-service-v1:{\"ok\":false,\"error\":{\"kind\":\"unknown\",\"message\":\"x\",\"position\":null},\"diagnostics\":[]}",
        "hesabgar-service-v1:{\"ok\":true,\"result\":{\"kind\":\"value\",\"exact\":true,\"canonical\":\"1\",\"display\":\"1\",\"display_exact\":true,\"extra\":1},\"diagnostics\":[]}",
    ];
    for text in invalid_responses {
        let error =
            ServiceResponse::deserialize(text).expect_err(&format!("response must fail: {text}"));
        assert_eq!(error.kind, ServiceErrorKind::Serialization, "{text}");
    }
}
