//! Integration tests for semantic validation, diagnostics, and scopes.

use tusi::numeric::Float;
use tusi::symbolic::{
    Context, Diagnostic, DiagnosticCode, DiagnosticSeverity, Scope, Span, Symbol,
    SymbolAssumptions, Value,
};
use tusi::{BigInt, BigRational, ErrorBound};

fn symbol(name: &str) -> Symbol {
    Symbol::new(name).expect("valid symbol")
}

fn rational(num: i128, den: i128) -> BigRational {
    BigRational::new(BigInt::from_i128(num), BigInt::from_i128(den)).expect("nonzero denominator")
}

#[test]
fn diagnostic_codes_spans_and_display() {
    assert_eq!(DiagnosticCode::UndefinedSymbol.code(), "E001");
    assert_eq!(DiagnosticCode::DivisionByZero.code(), "E002");
    assert_eq!(DiagnosticCode::DomainError.code(), "E003");
    assert_eq!(DiagnosticCode::FunctionArity.code(), "E004");
    assert_eq!(DiagnosticCode::UnsupportedFunction.code(), "E005");
    assert_eq!(DiagnosticCode::DeclarationConflict.code(), "E006");
    assert_eq!(DiagnosticCode::EquationStructure.code(), "E007");
    assert_eq!(DiagnosticCode::DomainError.name(), "domain-error");
    assert_eq!(DiagnosticCode::DomainError.to_string(), "E003");

    assert_eq!(DiagnosticSeverity::Error.to_string(), "error");
    assert_eq!(DiagnosticSeverity::Warning.to_string(), "warning");
    assert_eq!(DiagnosticSeverity::Info.to_string(), "info");

    let span = Span::new(2, 5).unwrap();
    assert_eq!(span.start(), 2);
    assert_eq!(span.end(), 5);
    assert_eq!(span.len(), 3);
    assert!(!span.is_empty());
    assert!(Span::new(2, 2).unwrap().is_empty());
    assert!(Span::new(5, 2).is_none());

    let diagnostic = Diagnostic::new(
        DiagnosticCode::UndefinedSymbol,
        DiagnosticSeverity::Error,
        "undefined symbol 'x'",
    )
    .with_span(span)
    .with_suggestion("declare 'x' in the scope");
    assert_eq!(diagnostic.code(), DiagnosticCode::UndefinedSymbol);
    assert_eq!(diagnostic.severity(), DiagnosticSeverity::Error);
    assert_eq!(diagnostic.message(), "undefined symbol 'x'");
    assert_eq!(diagnostic.span(), Some(span));
    assert_eq!(diagnostic.suggestion(), Some("declare 'x' in the scope"));
    assert!(diagnostic.is_error());
    assert_eq!(
        diagnostic.to_string(),
        "error[E001] undefined symbol 'x' at bytes 2..5; help: declare 'x' in the scope"
    );
    let warning = Diagnostic::new(
        DiagnosticCode::UnsupportedFunction,
        DiagnosticSeverity::Warning,
        "not supported",
    );
    assert!(!warning.is_error());
    assert_eq!(warning.span(), None);
}

#[test]
fn semantic_validation_reports_domain_and_function_issues() {
    let ctx = Context::new();
    assert!(
        ctx.validate(&ctx.parse("x + sqrt(4) + log(1) + root(8, 3)").unwrap())
            .is_empty()
    );
    assert!(
        ctx.validate(&ctx.parse("root(-8, 3) + (-8)^(1/3)").unwrap())
            .is_empty()
    );

    let cases = [
        ("sqrt(-4)", DiagnosticCode::DomainError),
        ("root(-4, 4)", DiagnosticCode::DomainError),
        ("log(0)", DiagnosticCode::DomainError),
        ("log(-1)", DiagnosticCode::DomainError),
        ("(-4)^(1/2)", DiagnosticCode::DomainError),
        ("f(x)", DiagnosticCode::UnsupportedFunction),
    ];
    for (text, expected) in cases {
        let expr = ctx.parse(text).unwrap();
        let diagnostics = ctx.validate(&expr);
        assert!(
            diagnostics.iter().any(|item| item.code() == expected),
            "expected {expected:?} for {text}, got {diagnostics:?}"
        );
        assert!(diagnostics.iter().all(Diagnostic::is_error));
    }

    let relation = ctx.parse_relation("sqrt(-4) = x").unwrap();
    let relation_diagnostics = ctx.validate_relation(&relation);
    assert!(
        relation_diagnostics
            .iter()
            .any(|item| item.code() == DiagnosticCode::DomainError)
    );
    assert!(
        ctx.validate_relation(&ctx.parse_relation("sqrt(4) = x").unwrap())
            .is_empty()
    );

    let equation = ctx.parse_equation("x + 1 = 5").unwrap();
    assert!(ctx.validate_equation(&equation).is_empty());
    let bad_equation = ctx.parse_equation("log(0) = x").unwrap();
    let equation_diagnostics = ctx.validate_equation(&bad_equation);
    assert!(
        equation_diagnostics
            .iter()
            .any(|item| item.code() == DiagnosticCode::DomainError)
    );
}

#[test]
fn scope_and_undefined_symbol_policy() {
    let ctx = Context::new();
    let x = symbol("x");
    let expression = ctx.parse("x + x + y").unwrap();

    assert!(ctx.validate(&expression).is_empty());

    let empty_scope = Scope::new();
    let diagnostics = ctx.validate_with_scope(&expression, &empty_scope);
    assert_eq!(diagnostics.len(), 2);
    assert!(
        diagnostics
            .iter()
            .all(|item| item.code() == DiagnosticCode::UndefinedSymbol)
    );
    assert!(
        diagnostics
            .iter()
            .any(|item| item.message().contains("'x'"))
    );
    assert!(
        diagnostics
            .iter()
            .any(|item| item.message().contains("'y'"))
    );
    assert!(diagnostics.iter().all(|item| item.suggestion().is_some()));

    let mut scope = Scope::new();
    scope
        .declare(x.clone(), SymbolAssumptions::new().with_integer())
        .unwrap();
    assert_eq!(scope.len(), 1);
    assert_eq!(scope.symbols(), vec![x.clone()]);
    let remaining = ctx.validate_with_scope(&expression, &scope);
    assert_eq!(remaining.len(), 1);
    assert!(remaining[0].message().contains("'y'"));

    let positive_context =
        Context::new().with_assumptions(x.clone(), SymbolAssumptions::new().with_positive());
    let positive_scope = Scope::new();
    assert!(
        positive_context
            .validate_with_scope(&positive_context.parse("x^2 + 1").unwrap(), &positive_scope)
            .is_empty()
    );
}

#[test]
fn scope_declarations_assignments_and_conflicts() {
    let ctx = Context::new();
    let x = symbol("x");
    let y = symbol("y");
    let z = symbol("z");

    let mut scope = Scope::new();
    assert!(scope.is_empty());
    scope
        .declare(x.clone(), SymbolAssumptions::new().with_integer())
        .unwrap();
    assert!(scope.contains(&x));
    assert!(!scope.is_assigned(&x));
    assert_eq!(scope.value(&x), None);
    let declaration = scope.declaration(&x).unwrap();
    assert!(declaration.assumptions().is_integer());
    assert!(!declaration.is_assigned());

    scope
        .declare(x.clone(), SymbolAssumptions::new().with_positive())
        .unwrap();
    let assumptions = scope.assumptions(&x).unwrap();
    assert!(assumptions.is_integer());
    assert!(assumptions.is_positive());
    assert!(assumptions.is_nonzero());

    let conflict = scope
        .declare(x.clone(), SymbolAssumptions::new().with_negative())
        .unwrap_err();
    assert_eq!(conflict.code(), DiagnosticCode::DeclarationConflict);
    assert!(scope.assumptions(&x).unwrap().is_positive());

    let non_integer = scope
        .assign(x.clone(), Value::Exact(rational(3, 2)))
        .unwrap_err();
    assert_eq!(non_integer.code(), DiagnosticCode::DeclarationConflict);
    let negative = scope
        .assign(x.clone(), Value::Exact(BigRational::from_integer(-3)))
        .unwrap_err();
    assert_eq!(negative.code(), DiagnosticCode::DeclarationConflict);
    assert!(!scope.is_assigned(&x));

    scope
        .assign(x.clone(), Value::Exact(BigRational::from_integer(5)))
        .unwrap();
    assert!(scope.is_assigned(&x));
    let assignment = scope.assignment();
    assert_eq!(
        ctx.eval_exact(&ctx.parse("x + 1").unwrap(), &assignment)
            .unwrap(),
        BigRational::from_integer(6)
    );

    let mut inferred = Scope::new();
    inferred
        .assign(y.clone(), Value::Exact(rational(-1, 2)))
        .unwrap();
    let y_assumptions = inferred.assumptions(&y).unwrap();
    assert!(y_assumptions.is_rational());
    assert!(y_assumptions.is_real());
    assert!(y_assumptions.is_negative());
    assert!(y_assumptions.is_nonzero());
    assert!(!y_assumptions.is_integer());

    let mut approximate = Scope::new();
    approximate
        .assign(
            z.clone(),
            Value::Approximate {
                value: Float::new(2.5).unwrap(),
                bound: ErrorBound::new(0.1).unwrap(),
            },
        )
        .unwrap();
    assert!(approximate.assumptions(&z).unwrap().is_positive());
    assert!(approximate.assumptions(&z).unwrap().is_real());
    let approximate_assignment = approximate.assignment();
    let Value::Approximate { bound, .. } = approximate_assignment.get(&z).unwrap() else {
        panic!("expected approximate value");
    };
    assert!((bound.absolute() - 0.1).abs() < 1e-15);
}
