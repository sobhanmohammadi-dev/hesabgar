//! Integration tests for the symbolic computation engine.

use tusi::numeric::Float;
use tusi::symbolic::{
    Assignment, Context, Equation, Expr, LimitPoint, LimitResult, Limits, LinearSystemSolution,
    ParseError, Polynomial, RelationOperator, SolutionSet, Symbol, SymbolAssumptions, Value,
};
use tusi::{BigInt, BigRational, MathError};

fn symbol(name: &str) -> Symbol {
    Symbol::new(name).expect("valid symbol")
}

fn rational(num: i128, den: i128) -> BigRational {
    BigRational::new(BigInt::from_i128(num), BigInt::from_i128(den)).expect("nonzero denominator")
}

fn parse(ctx: &Context, text: &str) -> Expr {
    ctx.parse(text).expect("valid expression")
}

#[test]
fn parser_precedence_and_round_trip() {
    let ctx = Context::new();
    let a = parse(&ctx, "2*x^2");
    let b = parse(&ctx, "2*(x*x)");
    let c = parse(&ctx, "2*x*x");
    assert_eq!(a, b);
    assert_eq!(a, c);
    assert_ne!(a, parse(&ctx, "(2*x)^2"));
    assert_eq!(parse(&ctx, "-x^2"), parse(&ctx, "-(x^2)"));
    assert_eq!(parse(&ctx, "2^-1"), Expr::rational(1, 2).unwrap());
    assert_eq!(parse(&ctx, "0.25"), Expr::rational(1, 4).unwrap());

    let cases = [
        "x + x + 1",
        "1/2 + 3*x^2",
        "sin(2*x) + cos(x)",
        "(x + 1)^3",
        "-x^2 + 2*x - 1",
        "f(x, 2) + g(y)",
        "sqrt(x^2 + 1)",
        "root(x^2 + 1, 3)",
        "x^(-3) + x^3",
    ];
    for text in cases {
        let expr = parse(&ctx, text);
        let printed = expr.to_string();
        let reparsed = parse(&ctx, &printed);
        assert_eq!(expr, reparsed, "round trip failed for {text} -> {printed}");
        let serialized = expr.serialize();
        assert!(serialized.starts_with("tusi-expr-v1:"));
        assert_eq!(ctx.deserialize(&serialized).unwrap(), expr);
    }
}

#[test]
fn implicit_multiplication_and_unicode_input() {
    let ctx = Context::new();

    assert_eq!(parse(&ctx, "2x"), parse(&ctx, "2*x"));
    assert_eq!(parse(&ctx, "2(x + 1)"), parse(&ctx, "2*(x + 1)"));
    assert_eq!(
        parse(&ctx, "(x + 1)(x - 1)"),
        parse(&ctx, "(x + 1)*(x - 1)")
    );
    assert_eq!(parse(&ctx, "2x^2"), parse(&ctx, "2*x^2"));
    assert_eq!(parse(&ctx, "-2x"), parse(&ctx, "-2*x"));
    assert_eq!(parse(&ctx, "2sin(x)"), parse(&ctx, "2*sin(x)"));
    assert_eq!(parse(&ctx, "2root(8, 3)"), parse(&ctx, "2*root(8, 3)"));
    assert_eq!(parse(&ctx, "1/2x"), parse(&ctx, "1/2*x"));
    assert_eq!(parse(&ctx, "(x + 1)2"), parse(&ctx, "2*(x + 1)"));
    assert_ne!(parse(&ctx, "x(x + 1)"), parse(&ctx, "x*(x + 1)"));
    assert!(matches!(ctx.parse("2 3"), Err(ParseError::Syntax { .. })));
    assert!(matches!(
        ctx.parse("1 2 + x"),
        Err(ParseError::Syntax { .. })
    ));

    assert_eq!(parse(&ctx, "۲x + ۴"), parse(&ctx, "4 + 2*x"));
    assert_eq!(parse(&ctx, "٣٫٥"), Expr::from_big_rational(rational(7, 2)));
    assert_eq!(parse(&ctx, "x−1"), parse(&ctx, "x - 1"));
    assert_eq!(parse(&ctx, "۲×x÷۴"), parse(&ctx, "2*x/4"));
    assert_eq!(parse(&ctx, "2·x + 3⋅x"), parse(&ctx, "5*x"));
    assert_eq!(parse(&ctx, "x² + 3x"), parse(&ctx, "x^2 + 3*x"));
    assert_eq!(parse(&ctx, "x⁻¹"), parse(&ctx, "x^-1"));
    assert_eq!(parse(&ctx, "√x"), parse(&ctx, "sqrt(x)"));
    assert_eq!(
        parse(&ctx, "√x + √(x + 1)"),
        parse(&ctx, "sqrt(x) + sqrt(x + 1)")
    );
    assert_eq!(parse(&ctx, "2π"), parse(&ctx, "2*pi"));
    assert_eq!(parse(&ctx, "x\u{00a0}+\u{2009}1"), parse(&ctx, "1 + x"));
    for input in ["۲x + ۴", "x² + 3x", "√x + √(x + 1)", "2π"] {
        let expr = parse(&ctx, input);
        let printed = expr.to_string();
        assert_eq!(parse(&ctx, &printed), expr, "round trip failed for {input}");
    }

    assert!(matches!(
        ctx.parse("۲ + @"),
        Err(ParseError::Syntax { position: 5, .. })
    ));
}

#[test]
fn relations_and_equations_parse() {
    let ctx = Context::new();
    let x = symbol("x");
    let relation = ctx.parse_relation("x + 1 = 5").unwrap();
    assert_eq!(relation.operator(), RelationOperator::Equal);
    assert!(relation.is_equation());
    assert_eq!(relation.lhs().to_string(), "1 + x");
    assert_eq!(relation.rhs().to_string(), "5");
    assert_eq!(relation.to_string(), "1 + x = 5");

    let equation = relation.into_equation().unwrap();
    assert_eq!(
        ctx.solve(&equation, &x).unwrap(),
        SolutionSet::Finite(vec![Expr::integer(4)])
    );
    let parsed_equation = ctx.parse_equation("x = 5").unwrap();
    assert_eq!(
        ctx.solve(&parsed_equation, &x).unwrap(),
        SolutionSet::Finite(vec![Expr::integer(5)])
    );
    assert_eq!(parsed_equation.lhs(), &Expr::symbol(x.clone()));
    assert_eq!(parsed_equation.rhs(), &Expr::integer(5));

    let cases = [
        ("x != 1", RelationOperator::NotEqual),
        ("x ≠ 1", RelationOperator::NotEqual),
        ("x < 1", RelationOperator::Less),
        ("x <= 1", RelationOperator::LessEqual),
        ("x ≤ 1", RelationOperator::LessEqual),
        ("x > 1", RelationOperator::Greater),
        ("x >= 1", RelationOperator::GreaterEqual),
        ("x ≥ 1", RelationOperator::GreaterEqual),
    ];
    for (text, operator) in cases {
        let parsed = ctx.parse_relation(text).unwrap();
        assert_eq!(parsed.operator(), operator, "wrong operator for {text}");
        assert_eq!(parsed.operator().to_string(), operator.symbol());
        assert!(!parsed.is_equation());
        assert!(parsed.into_equation().is_none());
    }
    let inequality = ctx.parse_relation("2x < 6").unwrap();
    assert_eq!(inequality.lhs(), &parse(&ctx, "2*x"));
    assert_eq!(inequality.rhs(), &Expr::integer(6));

    assert!(matches!(
        ctx.parse_relation("x + 1"),
        Err(ParseError::Syntax { .. })
    ));
    assert!(matches!(
        ctx.parse_relation("x < 1 < 2"),
        Err(ParseError::Syntax { .. })
    ));
    assert!(matches!(
        ctx.parse_equation("x < 5"),
        Err(ParseError::Syntax { position: 2, .. })
    ));
    assert!(matches!(
        ctx.parse_equation("x + 1"),
        Err(ParseError::Syntax { .. })
    ));
    assert!(matches!(
        ctx.parse("x = 5"),
        Err(ParseError::Syntax { reason, .. }) if reason.contains("parse_relation")
    ));
    assert!(matches!(
        ctx.parse("{1, 2}"),
        Err(ParseError::Syntax { reason, .. }) if reason.contains("set notation")
    ));
    assert!(matches!(
        ctx.parse("x ∈ y"),
        Err(ParseError::Syntax { reason, .. }) if reason.contains("set notation")
    ));
}

#[test]
fn canonicalization_combines_terms_and_powers() {
    let ctx = Context::new();
    assert_eq!(parse(&ctx, "x*2 + 3*x + 1"), parse(&ctx, "1 + 5*x"));
    assert_eq!(parse(&ctx, "x*x*x"), parse(&ctx, "x^3"));
    assert_eq!(parse(&ctx, "x*x^-1"), Expr::one());
    assert_eq!(parse(&ctx, "2^10"), Expr::integer(1024));
    assert_eq!(parse(&ctx, "1/2"), Expr::rational(1, 2).unwrap());
    assert_eq!(parse(&ctx, "x^0"), Expr::one());
    assert_eq!(parse(&ctx, "0^3"), Expr::zero());
    assert_eq!(parse(&ctx, "0^0"), Expr::one());
    assert_eq!(parse(&ctx, "1^x"), Expr::one());
    assert_eq!(parse(&ctx, "x + x + 1").to_string(), "1 + 2*x");
}

#[test]
fn parser_errors_and_limits() {
    let ctx = Context::new();
    assert!(matches!(ctx.parse("x +"), Err(ParseError::Syntax { .. })));
    assert!(matches!(ctx.parse("1/0"), Err(ParseError::Syntax { .. })));
    assert!(matches!(
        ctx.parse("1/2, x"),
        Err(ParseError::Syntax { .. })
    ));
    assert!(matches!(ctx.parse("x^"), Err(ParseError::Syntax { .. })));
    assert!(matches!(ctx.parse("x @ y"), Err(ParseError::Syntax { .. })));
    assert!(matches!(ctx.parse("f()"), Err(ParseError::Syntax { .. })));
    assert!(matches!(
        ctx.parse("sin(x, y)"),
        Err(ParseError::Syntax { .. })
    ));
    assert!(matches!(ctx.parse("0^-1"), Err(ParseError::Syntax { .. })));
    for text in [
        "root(8, 1)",
        "root(8, 0)",
        "root(8, 2.5)",
        "root(8, x)",
        "root(8)",
        "root(8, 3, 4)",
        "root(8, 4097)",
        "cbrt()",
        "cbrt(8, 3)",
    ] {
        assert!(
            matches!(ctx.parse(text), Err(ParseError::Syntax { .. })),
            "expected syntax error for {text}"
        );
    }

    let shallow = Context::with_limits(Limits {
        max_depth: 4,
        ..Limits::default()
    });
    let nested = format!("{}x{}", "(".repeat(10), ")".repeat(10));
    assert!(matches!(
        shallow.parse(&nested),
        Err(ParseError::Limit {
            limit: "expression depth",
            ..
        })
    ));

    let short = Context::with_limits(Limits {
        max_input_len: 4,
        ..Limits::default()
    });
    assert!(matches!(
        short.parse("x + 1000"),
        Err(ParseError::Limit {
            limit: "input length",
            ..
        })
    ));

    let few_tokens = Context::with_limits(Limits {
        max_tokens: 3,
        ..Limits::default()
    });
    assert!(matches!(
        few_tokens.parse("x + y + 1"),
        Err(ParseError::Limit {
            limit: "token count",
            ..
        })
    ));

    let few_nodes = Context::with_limits(Limits {
        max_nodes: 2,
        ..Limits::default()
    });
    assert!(matches!(
        few_nodes.parse("x + y + 1"),
        Err(ParseError::Limit {
            limit: "expression nodes",
            ..
        })
    ));
}

#[test]
fn serialization_requires_version_prefix() {
    let ctx = Context::new();
    let expr = parse(&ctx, "x + 2");
    let missing = expr.to_string();
    assert!(matches!(
        ctx.deserialize(&missing),
        Err(ParseError::Syntax { .. })
    ));
    assert!(matches!(
        ctx.deserialize("tusi-expr-v2:x"),
        Err(ParseError::Syntax { .. })
    ));
}

#[test]
fn assumptions_guard_simplification_rules() {
    let unknown = Context::new();
    let x = symbol("x");
    let y = symbol("y");

    assert_eq!(
        unknown.simplify(&parse(&unknown, "abs(x)")).to_string(),
        "abs(x)"
    );
    assert_eq!(
        unknown.simplify(&parse(&unknown, "sqrt(x^2)")).to_string(),
        "sqrt(x^2)"
    );
    assert_eq!(
        unknown
            .simplify(&parse(&unknown, "log(exp(x))"))
            .to_string(),
        "log(exp(x))"
    );

    let positive =
        Context::new().with_assumptions(x.clone(), SymbolAssumptions::new().with_positive());
    assert_eq!(
        positive.simplify(&parse(&positive, "abs(x)")).to_string(),
        "x"
    );
    assert_eq!(
        positive
            .simplify(&parse(&positive, "sqrt(x^2)"))
            .to_string(),
        "x"
    );
    assert_eq!(
        positive
            .simplify(&parse(&positive, "exp(log(x))"))
            .to_string(),
        "x"
    );
    assert_eq!(
        positive.simplify(&parse(&positive, "log(x^3)")).to_string(),
        "3*log(x)"
    );

    let negative =
        Context::new().with_assumptions(x.clone(), SymbolAssumptions::new().with_negative());
    assert_eq!(
        negative.simplify(&parse(&negative, "abs(x)")).to_string(),
        "-x"
    );
    assert_eq!(
        negative
            .simplify(&parse(&negative, "sqrt(x^2)"))
            .to_string(),
        "-x"
    );

    let real = Context::new().with_assumptions(x.clone(), SymbolAssumptions::new().with_real());
    assert_eq!(
        real.simplify(&parse(&real, "sqrt(x^2)")).to_string(),
        "abs(x)"
    );
    assert_eq!(real.simplify(&parse(&real, "log(exp(x))")).to_string(), "x");

    let both_positive = Context::new()
        .with_assumptions(x.clone(), SymbolAssumptions::new().with_positive())
        .with_assumptions(y.clone(), SymbolAssumptions::new().with_positive());
    assert_eq!(
        both_positive
            .simplify(&parse(&both_positive, "log(x*y)"))
            .to_string(),
        "log(x) + log(y)"
    );

    let basic = parse(
        &unknown,
        "sin(0) + cos(0) + exp(0) + log(1) + sqrt(4) + abs(-3)",
    );
    assert_eq!(unknown.simplify(&basic), Expr::integer(7));
    let idempotent_source = parse(&unknown, "sin(-x) + (x + 1)*(x - 1)");
    let once = unknown.simplify(&idempotent_source);
    assert_eq!(unknown.simplify(&once), once);
}

#[test]
fn nested_power_identity_is_domain_guarded() {
    let unknown = Context::new();
    let x = symbol("x");

    let sqrt_square = parse(&unknown, "(x^2)^(1/2)");
    assert_eq!(unknown.simplify(&sqrt_square).to_string(), "(x^2)^(1/2)");
    assert_ne!(unknown.simplify(&sqrt_square), parse(&unknown, "x"));
    assert_eq!(
        unknown
            .simplify(&parse(&unknown, "(x^2)^(3/2)"))
            .to_string(),
        "(x^2)^(3/2)"
    );
    assert_eq!(
        unknown
            .simplify(&parse(&unknown, "(x^(1/2))^2"))
            .to_string(),
        "(x^(1/2))^2"
    );
    assert_eq!(
        unknown.simplify(&parse(&unknown, "(x^2)^3")).to_string(),
        "x^6"
    );

    let positive =
        Context::new().with_assumptions(x.clone(), SymbolAssumptions::new().with_positive());
    assert_eq!(
        positive
            .simplify(&parse(&positive, "(x^2)^(1/2)"))
            .to_string(),
        "x"
    );
    assert_eq!(
        positive
            .simplify(&parse(&positive, "(x^(1/2))^2"))
            .to_string(),
        "x"
    );

    let real = Context::new().with_assumptions(x, SymbolAssumptions::new().with_real());
    assert_eq!(
        real.simplify(&parse(&real, "(x^2)^(1/2)")).to_string(),
        "(x^2)^(1/2)"
    );
}

#[test]
fn general_roots_parse_and_evaluate() {
    let ctx = Context::new();
    let x = symbol("x");
    let cube = parse(&ctx, "root(8, 3)");
    assert_eq!(cube.to_string(), "root(8, 3)");
    assert_eq!(parse(&ctx, "cbrt(8)"), cube);
    assert_eq!(parse(&ctx, "root(8, 2)"), parse(&ctx, "sqrt(8)"));
    assert_eq!(
        parse(&ctx, "root(x^2 + 1, 3)").to_string(),
        "root(1 + x^2, 3)"
    );
    assert_eq!(cube.serialize(), format!("tusi-expr-v1:{cube}"));

    let empty = Assignment::new();
    assert_eq!(
        ctx.eval_exact(&cube, &empty).unwrap(),
        BigRational::from_integer(2)
    );
    assert_eq!(
        ctx.eval_exact(&parse(&ctx, "root(-27, 3)"), &empty)
            .unwrap(),
        BigRational::from_integer(-3)
    );
    assert_eq!(
        ctx.eval_exact(&parse(&ctx, "root(16, 4)"), &empty).unwrap(),
        BigRational::from_integer(2)
    );
    assert_eq!(
        ctx.eval_exact(&parse(&ctx, "root(1/64, 3)"), &empty)
            .unwrap(),
        rational(1, 4)
    );
    assert!(matches!(
        ctx.eval_exact(&parse(&ctx, "root(2, 3)"), &empty),
        Err(MathError::Unsupported { .. })
    ));
    assert!(matches!(
        ctx.eval_exact(&parse(&ctx, "root(-4, 4)"), &empty),
        Err(MathError::Domain { .. })
    ));
    assert!(matches!(
        ctx.eval_exact(&parse(&ctx, "sqrt(-4)"), &empty),
        Err(MathError::Domain { .. })
    ));

    let two = Assignment::new().with_exact(x.clone(), rational(2, 1));
    let (value, bound) = ctx.eval_approx(&parse(&ctx, "root(x, 3)"), &two).unwrap();
    assert!(bound.contains(value.to_f64(), 2.0_f64.cbrt()));
    let (value, bound) = ctx
        .eval_approx(&parse(&ctx, "root(-8, 3)"), &empty)
        .unwrap();
    assert_eq!(value.to_f64(), -2.0);
    assert!(bound.contains(value.to_f64(), -2.0));
    assert!(matches!(
        ctx.eval_approx(&parse(&ctx, "root(-4, 4)"), &empty),
        Err(MathError::Domain { .. })
    ));

    assert_eq!(ctx.simplify(&parse(&ctx, "root(8, 3)")), Expr::integer(2));
    assert_eq!(ctx.simplify(&parse(&ctx, "root(-8, 3)")), Expr::integer(-2));
    assert_eq!(ctx.simplify(&parse(&ctx, "root(16, 4)")), Expr::integer(2));
    assert_eq!(
        ctx.simplify(&parse(&ctx, "root(2, 3)")).to_string(),
        "root(2, 3)"
    );
    assert_eq!(ctx.simplify(&parse(&ctx, "root(x^3, 3)")).to_string(), "x");
    let real = Context::new().with_assumptions(x.clone(), SymbolAssumptions::new().with_real());
    assert_eq!(
        real.simplify(&parse(&real, "root(x^4, 4)")).to_string(),
        "abs(x)"
    );
    let positive = Context::new().with_assumptions(x, SymbolAssumptions::new().with_positive());
    assert_eq!(
        positive
            .simplify(&parse(&positive, "root(x^4, 4)"))
            .to_string(),
        "x"
    );
}

#[test]
fn partial_radical_extraction() {
    let ctx = Context::new();
    assert_eq!(
        ctx.simplify(&parse(&ctx, "sqrt(8)")).to_string(),
        "2*sqrt(2)"
    );
    assert_eq!(
        ctx.simplify(&parse(&ctx, "sqrt(12)")).to_string(),
        "2*sqrt(3)"
    );
    assert_eq!(
        ctx.simplify(&parse(&ctx, "sqrt(32)")).to_string(),
        "4*sqrt(2)"
    );
    assert_eq!(
        ctx.simplify(&parse(&ctx, "sqrt(72)")).to_string(),
        "6*sqrt(2)"
    );
    assert_eq!(
        ctx.simplify(&parse(&ctx, "sqrt(8/9)")).to_string(),
        "2/3*sqrt(2)"
    );
    assert_eq!(
        ctx.simplify(&parse(&ctx, "root(72, 3)")).to_string(),
        "2*root(9, 3)"
    );
    assert_eq!(
        ctx.simplify(&parse(&ctx, "root(-16, 3)")).to_string(),
        "-2*root(2, 3)"
    );
    assert_eq!(ctx.simplify(&parse(&ctx, "sqrt(2)")).to_string(), "sqrt(2)");
    assert_eq!(
        ctx.simplify(&parse(&ctx, "root(2, 3)")).to_string(),
        "root(2, 3)"
    );
    assert_eq!(
        ctx.simplify(&parse(&ctx, "sqrt(-8)")).to_string(),
        "sqrt(-8)"
    );
    assert_eq!(ctx.simplify(&parse(&ctx, "sqrt(16)")), Expr::integer(4));
    assert_eq!(ctx.simplify(&parse(&ctx, "root(16, 4)")), Expr::integer(2));
    let simplified = ctx.simplify(&parse(&ctx, "sqrt(72)"));
    assert_eq!(ctx.simplify(&simplified), simplified);
}

#[test]
fn radical_rationalization_and_products() {
    let ctx = Context::new();
    let cases = [
        ("sqrt(2/3)", "1/3*sqrt(6)"),
        ("sqrt(3/2)", "1/2*sqrt(6)"),
        ("sqrt(8/3)", "2/3*sqrt(6)"),
        ("1/sqrt(2)", "1/2*sqrt(2)"),
        ("1/sqrt(8)", "1/4*sqrt(2)"),
        ("sqrt(2)*sqrt(3)", "sqrt(6)"),
        ("sqrt(2)*sqrt(8)", "4"),
        ("sqrt(2)*sqrt(3)*sqrt(6)", "6"),
        ("2*sqrt(2)*sqrt(3)", "2*sqrt(6)"),
        ("sqrt(2)/sqrt(3)", "1/3*sqrt(6)"),
        ("sqrt(2)/sqrt(8)", "1/2"),
    ];
    for (input, expected) in cases {
        let expr = parse(&ctx, input);
        let simplified = ctx.simplify(&expr);
        assert_eq!(simplified.to_string(), expected, "input: {input}");
        assert_eq!(
            ctx.simplify(&simplified),
            simplified,
            "idempotence: {input}"
        );
    }
    let negative_product = parse(&ctx, "sqrt(-2)*sqrt(3)");
    assert_eq!(ctx.simplify(&negative_product), negative_product);
    let large_denominator = parse(&ctx, "sqrt(2/999999937)");
    assert_eq!(ctx.simplify(&large_denominator), large_denominator);
}

#[test]
fn conjugate_radical_rationalization() {
    let ctx = Context::new();
    let cases = [
        ("1/(1 + sqrt(2))", "-1 + sqrt(2)"),
        ("1/(sqrt(3) - sqrt(2))", "sqrt(2) + sqrt(3)"),
        ("1/(2*sqrt(2) + 1)", "-1/7 + 2/7*sqrt(2)"),
        ("1/(sqrt(2) + sqrt(3))", "-sqrt(2) + sqrt(3)"),
    ];
    for (input, expected) in cases {
        let expr = parse(&ctx, input);
        let simplified = ctx.simplify(&expr);
        assert_eq!(simplified.to_string(), expected, "input: {input}");
        assert_eq!(
            ctx.simplify(&simplified),
            simplified,
            "idempotence: {input}"
        );
    }
    let symbolic = parse(&ctx, "1/(x + sqrt(2))");
    assert_eq!(ctx.simplify(&symbolic), symbolic);
}

#[test]
fn rational_exponents_evaluate() {
    let ctx = Context::new();
    let x = symbol("x");
    let empty = Assignment::new();
    let exact = |text: &str| ctx.eval_exact(&parse(&ctx, text), &empty);

    assert_eq!(exact("8^(1/3)").unwrap(), BigRational::from_integer(2));
    assert_eq!(exact("8^(2/3)").unwrap(), BigRational::from_integer(4));
    assert_eq!(exact("8^(-1/3)").unwrap(), rational(1, 2));
    assert_eq!(exact("(-8)^(1/3)").unwrap(), BigRational::from_integer(-2));
    assert_eq!(exact("(-8)^(2/3)").unwrap(), BigRational::from_integer(4));
    assert_eq!(exact("(-8)^(-2/3)").unwrap(), rational(1, 4));
    assert_eq!(exact("4^(1/2)").unwrap(), BigRational::from_integer(2));
    assert_eq!(exact("(16/81)^(3/4)").unwrap(), rational(8, 27));
    assert_eq!(exact("0^(3/2)").unwrap(), BigRational::ZERO);
    assert!(matches!(
        exact("2^(1/3)"),
        Err(MathError::Unsupported { .. })
    ));
    assert!(matches!(exact("(-4)^(1/2)"), Err(MathError::Domain { .. })));

    assert_eq!(ctx.simplify(&parse(&ctx, "8^(1/3)")), Expr::integer(2));
    assert_eq!(ctx.simplify(&parse(&ctx, "(-8)^(1/3)")), Expr::integer(-2));
    assert_eq!(ctx.simplify(&parse(&ctx, "16^(3/4)")), Expr::integer(8));
    assert_eq!(
        ctx.simplify(&parse(&ctx, "(-4)^(1/2)")).to_string(),
        "(-4)^(1/2)"
    );

    let two = Assignment::new().with_exact(x.clone(), rational(2, 1));
    let (value, bound) = ctx.eval_approx(&parse(&ctx, "x^(1/3)"), &two).unwrap();
    assert!(bound.contains(value.to_f64(), 2.0_f64.cbrt()));
    let (value, bound) = ctx.eval_approx(&parse(&ctx, "(-8)^(1/3)"), &empty).unwrap();
    assert!(bound.contains(value.to_f64(), -2.0));
    let (value, bound) = ctx.eval_approx(&parse(&ctx, "(-8)^(2/3)"), &empty).unwrap();
    assert!(bound.contains(value.to_f64(), 4.0));
    let thirty_two = Assignment::new().with_exact(x.clone(), rational(32, 1));
    let (value, bound) = ctx
        .eval_approx(&parse(&ctx, "x^(2/5)"), &thirty_two)
        .unwrap();
    assert!(bound.contains(value.to_f64(), 4.0));
    assert!(matches!(
        ctx.eval_approx(&parse(&ctx, "(-4)^(1/2)"), &empty),
        Err(MathError::Domain { .. })
    ));
}

#[test]
fn exact_and_approximate_evaluation() {
    let ctx = Context::new();
    let x = symbol("x");
    let y = symbol("y");
    let expression = parse(&ctx, "(x^2 + 2*x + 1)/3");
    let assignment = Assignment::new().with_exact(x.clone(), rational(1, 2));
    assert_eq!(
        ctx.eval(&expression, &assignment).unwrap(),
        Value::Exact(rational(9, 4) / BigRational::from_integer(3))
    );
    assert!(matches!(
        ctx.eval(&parse(&ctx, "z"), &assignment),
        Err(MathError::Domain { .. })
    ));

    let power = Assignment::new()
        .with_exact(x.clone(), rational(2, 1))
        .with_exact(y.clone(), rational(5, 1));
    assert_eq!(
        ctx.eval_exact(&parse(&ctx, "x^y"), &power).unwrap(),
        BigRational::from_integer(32)
    );
    assert_eq!(
        ctx.eval_exact(&parse(&ctx, "sqrt(9) + abs(-4)"), &Assignment::new())
            .unwrap(),
        BigRational::from_integer(7)
    );
    assert_eq!(
        ctx.eval_exact(
            &parse(&ctx, "sin(0) + cos(0) + exp(0) + log(1)"),
            &Assignment::new()
        )
        .unwrap(),
        BigRational::from_integer(2)
    );
    assert!(matches!(
        ctx.eval_exact(&parse(&ctx, "x^(1/2)"), &power),
        Err(MathError::Unsupported { .. })
    ));
    assert!(matches!(
        ctx.eval_exact(&parse(&ctx, "1/(x - 2)"), &power),
        Err(MathError::DivisionByZero)
    ));

    let approximate_mix = parse(&ctx, "sin(x) + cos(x)");
    let approx_assignment = Assignment::new().with_exact(x.clone(), rational(1, 2));
    let (value, bound) = ctx
        .eval_approx(&approximate_mix, &approx_assignment)
        .unwrap();
    let expected = 0.5_f64.sin() + 0.5_f64.cos();
    assert!(bound.absolute() > 0.0);
    assert!(bound.contains(value.to_f64(), expected));

    let float_assignment = Assignment::new().with_approx(x.clone(), Float::new(0.5).unwrap());
    let evaluated = ctx.eval(&parse(&ctx, "x^2"), &float_assignment).unwrap();
    assert!(matches!(evaluated, Value::Approximate { .. }));
    let (value, bound) = evaluated.approximate().unwrap();
    assert_eq!(value.to_f64(), 0.25);
    assert!(bound.contains(value.to_f64(), 0.25));

    let negative = Assignment::new().with_exact(x.clone(), rational(-1, 1));
    assert!(matches!(
        ctx.eval_approx(&parse(&ctx, "log(x)"), &negative),
        Err(MathError::Domain { .. })
    ));
    assert!(matches!(
        ctx.eval_approx(&parse(&ctx, "sqrt(x)"), &negative),
        Err(MathError::Domain { .. })
    ));
    let zero = Assignment::new().with_exact(x.clone(), rational(0, 1));
    assert!(matches!(
        ctx.eval_approx(&parse(&ctx, "1/x"), &zero),
        Err(MathError::DivisionByZero)
    ));
}

#[test]
fn polynomial_expansion_and_ring_laws() {
    let ctx = Context::new();
    assert_eq!(
        ctx.expand(&parse(&ctx, "(x + 1)*(x - 1)")).unwrap(),
        parse(&ctx, "x^2 - 1")
    );
    assert_eq!(
        ctx.expand(&parse(&ctx, "(x + y)^2")).unwrap(),
        parse(&ctx, "x^2 + 2*x*y + y^2")
    );

    let x = symbol("x");
    let y = symbol("y");
    let p = Polynomial::from_expr(&parse(&ctx, "x^2 + 2*x + 1")).unwrap();
    let q = Polynomial::from_expr(&parse(&ctx, "x - 1")).unwrap();
    let r = Polynomial::from_expr(&parse(&ctx, "2*x + y")).unwrap();
    assert_eq!(p.degree(), Some(2));
    assert_eq!(p.degree_in(&x), Some(2));
    assert_eq!(p.degree_in(&y), Some(0));
    assert_eq!(p.constant_term(), BigRational::ONE);
    assert_eq!(p.variables(), std::slice::from_ref(&x));
    assert_eq!(
        (p.clone() + q.clone()) + r.clone(),
        p.clone() + (q.clone() + r.clone())
    );
    assert_eq!(p.clone() * q.clone(), q.clone() * p.clone());
    assert_eq!(
        p.clone() * (q.clone() + r.clone()),
        p.clone() * q.clone() + p.clone() * r.clone()
    );
    assert_eq!(p.clone() - p.clone(), Polynomial::zero());
    assert_eq!(p.to_expr(), parse(&ctx, "x^2 + 2*x + 1"));

    let product = Polynomial::from_expr(&parse(&ctx, "(x + y)^3")).unwrap();
    assert_eq!(product.term_count(), 4);

    let limited = Context::with_limits(Limits {
        max_expansion_terms: 5,
        ..Limits::default()
    });
    assert!(matches!(
        limited.expand(&parse(&limited, "(x + 1)^10")),
        Err(MathError::Unsupported {
            operation: "Context::expand"
        })
    ));
}

#[test]
fn polynomial_gcd_factor_and_rational_roots() {
    let ctx = Context::new();
    let first = Polynomial::from_expr(&parse(&ctx, "x^2 - 1")).unwrap();
    let second = Polynomial::from_expr(&parse(&ctx, "x^2 - 2*x + 1")).unwrap();
    let gcd = first.gcd(&second).unwrap();
    assert_eq!(gcd, Polynomial::from_expr(&parse(&ctx, "x - 1")).unwrap());
    assert_eq!(
        first.gcd(&Polynomial::from_expr(&parse(&ctx, "x^2 + 1")).unwrap()),
        Ok(Polynomial::constant(BigRational::ONE))
    );
    let multivariate = Polynomial::from_expr(&parse(&ctx, "x + y")).unwrap();
    assert!(matches!(
        multivariate.gcd(&first),
        Err(MathError::Unsupported { .. })
    ));

    let quotient = first
        .div_exact(&Polynomial::from_expr(&parse(&ctx, "x - 1")).unwrap())
        .unwrap();
    assert_eq!(
        quotient,
        Polynomial::from_expr(&parse(&ctx, "x + 1")).unwrap()
    );
    assert!(matches!(
        first.div_exact(&Polynomial::from_expr(&parse(&ctx, "x - 2")).unwrap()),
        Err(MathError::Unsupported { .. })
    ));

    let cubic = Polynomial::from_expr(&parse(&ctx, "x^3 - 6*x^2 + 11*x - 6")).unwrap();
    let roots = cubic.rational_roots().unwrap();
    assert_eq!(
        roots,
        vec![
            BigRational::from_integer(1),
            BigRational::from_integer(2),
            BigRational::from_integer(3)
        ]
    );

    let factors = first.factor().unwrap();
    assert_eq!(factors.len(), 2);
    let product = factors
        .iter()
        .fold(Polynomial::constant(BigRational::ONE), |acc, factor| {
            acc * factor.clone()
        });
    assert_eq!(product, first);

    let repeated = Polynomial::from_expr(&parse(&ctx, "x^3 - x^2")).unwrap();
    let factors = repeated.factor().unwrap();
    assert_eq!(factors.len(), 3);
    let product = factors
        .iter()
        .fold(Polynomial::constant(BigRational::ONE), |acc, factor| {
            acc * factor.clone()
        });
    assert_eq!(product, repeated);
    let factors = multivariate.factor().unwrap();
    assert_eq!(factors, vec![multivariate.clone()]);
}

#[test]
fn differentiation_rules() {
    let ctx = Context::new();
    let x = symbol("x");
    let y = symbol("y");
    assert_eq!(
        ctx.differentiate(&parse(&ctx, "x^3"), &x).unwrap(),
        parse(&ctx, "3*x^2")
    );
    assert_eq!(
        ctx.differentiate(&parse(&ctx, "5"), &x).unwrap(),
        Expr::zero()
    );
    assert_eq!(
        ctx.differentiate(&parse(&ctx, "x*y"), &x).unwrap(),
        parse(&ctx, "y")
    );
    assert_eq!(
        ctx.differentiate(&parse(&ctx, "x*sin(x)"), &x).unwrap(),
        parse(&ctx, "sin(x) + x*cos(x)")
    );
    assert_eq!(
        ctx.differentiate(&parse(&ctx, "sin(2*x)"), &x).unwrap(),
        parse(&ctx, "2*cos(2*x)")
    );
    assert_eq!(
        ctx.differentiate(&parse(&ctx, "exp(x^2)"), &x).unwrap(),
        parse(&ctx, "2*x*exp(x^2)")
    );
    assert_eq!(
        ctx.differentiate(&parse(&ctx, "log(x)"), &x).unwrap(),
        parse(&ctx, "1/x")
    );
    assert_eq!(
        ctx.differentiate(&parse(&ctx, "sqrt(x)"), &x).unwrap(),
        parse(&ctx, "1/2*sqrt(x)^(-1)")
    );
    assert_eq!(
        ctx.differentiate(&parse(&ctx, "root(x, 3)"), &x).unwrap(),
        parse(&ctx, "1/3*root(x, 3)^(-2)")
    );
    assert_eq!(
        ctx.differentiate(&parse(&ctx, "x^y"), &x).unwrap(),
        parse(&ctx, "y*x^(-1 + y)")
    );
    assert_eq!(
        ctx.differentiate(&parse(&ctx, "2^x"), &x).unwrap(),
        parse(&ctx, "2^x*log(2)")
    );
    let positive_x =
        Context::new().with_assumptions(x.clone(), SymbolAssumptions::new().with_positive());
    let derivative = positive_x
        .differentiate(&parse(&positive_x, "x^x"), &x)
        .unwrap();
    assert_eq!(derivative, parse(&positive_x, "x^x*(log(x) + 1)"));
    assert_eq!(
        ctx.differentiate(&parse(&ctx, "abs(3)"), &x).unwrap(),
        Expr::zero()
    );
    assert!(matches!(
        ctx.differentiate(&parse(&ctx, "abs(x)"), &x),
        Err(MathError::Unsupported { .. })
    ));
    assert!(matches!(
        ctx.differentiate(&parse(&ctx, "f(x)"), &x),
        Err(MathError::Unsupported { .. })
    ));
    assert!(matches!(
        ctx.differentiate(&parse(&ctx, "x^y"), &y),
        Err(MathError::Domain { .. })
    ));
}

#[test]
fn substitution_and_integration() {
    let ctx = Context::new();
    let x = symbol("x");
    assert_eq!(
        ctx.substitute(&parse(&ctx, "x^2 + y"), &x, &Expr::integer(3)),
        parse(&ctx, "9 + y")
    );
    assert_eq!(
        ctx.integrate(&parse(&ctx, "3*x^2"), &x).unwrap(),
        parse(&ctx, "x^3")
    );
    assert_eq!(
        ctx.integrate(&parse(&ctx, "1/x"), &x).unwrap(),
        parse(&ctx, "log(x)")
    );
    assert_eq!(
        ctx.integrate(&parse(&ctx, "sin(2*x)"), &x).unwrap(),
        parse(&ctx, "-1/2*cos(2*x)")
    );
    assert_eq!(
        ctx.integrate(&parse(&ctx, "exp(3*x + 1)"), &x).unwrap(),
        parse(&ctx, "1/3*exp(1 + 3*x)")
    );
    assert_eq!(
        ctx.integrate(&parse(&ctx, "log(x)"), &x).unwrap(),
        parse(&ctx, "-x + x*log(x)")
    );
    assert_eq!(
        ctx.integrate(&parse(&ctx, "sqrt(x)"), &x).unwrap(),
        parse(&ctx, "2/3*x^(3/2)")
    );
    assert_eq!(
        ctx.integrate(&parse(&ctx, "root(x, 3)"), &x).unwrap(),
        parse(&ctx, "3/4*x^(4/3)")
    );
    for integrand in ["3*x^2 + 2*x + 1", "sin(2*x)", "exp(x) + 1/x", "(2*x + 1)^3"] {
        let source = parse(&ctx, integrand);
        let integral = ctx.integrate(&source, &x).unwrap();
        let derivative = ctx.differentiate(&integral, &x).unwrap();
        assert_eq!(
            derivative, source,
            "derivative of integral did not match for {integrand}: {integral}"
        );
    }
    assert!(matches!(
        ctx.integrate(&parse(&ctx, "sin(x^2)"), &x),
        Err(MathError::Unsupported { .. })
    ));
    assert!(matches!(
        ctx.integrate(&parse(&ctx, "f(x)"), &x),
        Err(MathError::Unsupported { .. })
    ));
}

#[test]
fn limits_at_finite_points_and_infinity() {
    let ctx = Context::new();
    let x = symbol("x");
    let finite = |value: i128| LimitPoint::Finite(BigRational::from_integer(value));
    assert_eq!(
        ctx.limit(&parse(&ctx, "x^2 + 1"), &x, &finite(2)).unwrap(),
        LimitResult::Finite(Expr::integer(5))
    );
    assert_eq!(
        ctx.limit(&parse(&ctx, "(x^2 - 1)/(x - 1)"), &x, &finite(1))
            .unwrap(),
        LimitResult::Finite(Expr::integer(2))
    );
    assert_eq!(
        ctx.limit(&parse(&ctx, "1/x"), &x, &finite(0)).unwrap(),
        LimitResult::DoesNotExist
    );
    assert_eq!(
        ctx.limit(&parse(&ctx, "1/x^2"), &x, &finite(0)).unwrap(),
        LimitResult::PositiveInfinity
    );
    assert_eq!(
        ctx.limit(&parse(&ctx, "-1/x^2"), &x, &finite(0)).unwrap(),
        LimitResult::NegativeInfinity
    );
    assert_eq!(
        ctx.limit(&parse(&ctx, "1/x"), &x, &LimitPoint::PositiveInfinity)
            .unwrap(),
        LimitResult::Finite(Expr::zero())
    );
    assert_eq!(
        ctx.limit(
            &parse(&ctx, "(2*x^2 + 1)/(x^2 - 3)"),
            &x,
            &LimitPoint::NegativeInfinity
        )
        .unwrap(),
        LimitResult::Finite(Expr::integer(2))
    );
    assert_eq!(
        ctx.limit(
            &parse(&ctx, "(x^3 + 1)/x^2"),
            &x,
            &LimitPoint::PositiveInfinity
        )
        .unwrap(),
        LimitResult::PositiveInfinity
    );
    assert_eq!(
        ctx.limit(
            &parse(&ctx, "(x^3 + 1)/x^2"),
            &x,
            &LimitPoint::NegativeInfinity
        )
        .unwrap(),
        LimitResult::NegativeInfinity
    );
    assert_eq!(
        ctx.limit(&parse(&ctx, "sin(x)/x"), &x, &finite(0)).unwrap(),
        LimitResult::Finite(Expr::one())
    );
    assert_eq!(
        ctx.limit(&parse(&ctx, "(1 - cos(x))/x^2"), &x, &finite(0))
            .unwrap(),
        LimitResult::Finite(Expr::rational(1, 2).unwrap())
    );
    assert_eq!(
        ctx.limit(&parse(&ctx, "sin(2)"), &x, &finite(0)).unwrap(),
        LimitResult::Finite(parse(&ctx, "sin(2)"))
    );
    assert!(matches!(
        ctx.limit(&parse(&ctx, "sin(1/x)"), &x, &finite(0)),
        Err(MathError::Unsupported { .. })
    ));
}

#[test]
fn polynomial_and_rational_equations() {
    let ctx = Context::new();
    let x = symbol("x");
    let solve_text = |text: &str| ctx.solve(&Equation::new(parse(&ctx, text), ctx.integer(0)), &x);

    assert_eq!(
        solve_text("2*x + 3 - 7").unwrap(),
        SolutionSet::Finite(vec![Expr::integer(2)])
    );
    assert_eq!(
        solve_text("x^2 + 2*x + 1").unwrap(),
        SolutionSet::Finite(vec![Expr::integer(-1)])
    );
    assert_eq!(
        solve_text("x^2 - 4").unwrap(),
        SolutionSet::Finite(vec![Expr::integer(-2), Expr::integer(2)])
    );
    assert_eq!(solve_text("x^2 + 1").unwrap(), SolutionSet::Empty);
    assert_eq!(
        solve_text("x^3 - 6*x^2 + 11*x - 6").unwrap(),
        SolutionSet::Finite(vec![Expr::integer(1), Expr::integer(2), Expr::integer(3)])
    );
    assert_eq!(
        solve_text("x^2 - 1/4").unwrap(),
        SolutionSet::Finite(vec![
            Expr::from_big_rational(rational(-1, 2)),
            Expr::from_big_rational(rational(1, 2))
        ])
    );

    let irrational = solve_text("x^2 - 2").unwrap();
    let SolutionSet::Finite(roots) = irrational else {
        panic!("expected finite roots");
    };
    assert_eq!(roots.len(), 2);
    let first = ctx
        .eval_approx(&roots[0], &Assignment::new())
        .unwrap()
        .0
        .to_f64();
    let second = ctx
        .eval_approx(&roots[1], &Assignment::new())
        .unwrap()
        .0
        .to_f64();
    assert!((first + 2.0_f64.sqrt()).abs() < 1e-12);
    assert!((second - 2.0_f64.sqrt()).abs() < 1e-12);

    assert!(matches!(
        solve_text("x^3 - 2"),
        Err(MathError::Unsupported { .. })
    ));
    assert!(matches!(
        solve_text("sin(x)"),
        Err(MathError::Unsupported { .. })
    ));

    let rational_equation = Equation::new(parse(&ctx, "1/x"), ctx.integer(2));
    assert_eq!(
        ctx.solve(&rational_equation, &x).unwrap(),
        SolutionSet::Finite(vec![Expr::from_big_rational(rational(1, 2))])
    );

    let canceled = Equation::new(parse(&ctx, "(x^2 - 1)/(x - 1)"), ctx.integer(2));
    assert_eq!(ctx.solve(&canceled, &x).unwrap(), SolutionSet::Empty);

    let identity = Equation::new(parse(&ctx, "(x + 1)/x"), parse(&ctx, "1 + 1/x"));
    assert_eq!(
        ctx.solve(&identity, &x).unwrap(),
        SolutionSet::AllRealsExcept(vec![Expr::zero()])
    );
}

#[test]
fn linear_system_solver() {
    let ctx = Context::new();
    let x = symbol("x");
    let y = symbol("y");
    let first = Equation::new(parse(&ctx, "2*x + y"), ctx.integer(5));
    let second = Equation::new(parse(&ctx, "x - y"), ctx.integer(1));
    let solution = ctx
        .solve_linear_system(&[first.clone(), second.clone()], &[x.clone(), y.clone()])
        .unwrap();
    let LinearSystemSolution::Unique(values) = solution else {
        panic!("expected unique solution");
    };
    assert_eq!(values.get(&x), Some(&Expr::integer(2)));
    assert_eq!(values.get(&y), Some(&Expr::integer(1)));

    let parallel = Equation::new(parse(&ctx, "4*x + 2*y"), ctx.integer(10));
    assert_eq!(
        ctx.solve_linear_system(&[first.clone(), parallel], &[x.clone(), y.clone()])
            .unwrap(),
        LinearSystemSolution::Infinite
    );
    let inconsistent = Equation::new(parse(&ctx, "2*x + y"), ctx.integer(7));
    assert_eq!(
        ctx.solve_linear_system(&[first, inconsistent], &[x.clone(), y.clone()])
            .unwrap(),
        LinearSystemSolution::Empty
    );
    let nonlinear = Equation::new(parse(&ctx, "x*y"), ctx.integer(1));
    assert!(matches!(
        ctx.solve_linear_system(&[nonlinear], &[x, y]),
        Err(MathError::Unsupported { .. })
    ));
}
