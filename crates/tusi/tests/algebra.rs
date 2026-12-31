//! Integration tests for algebraic identity rules and factorization.

use tusi::symbolic::{Context, IdentityDirection, IdentityId, IdentityRule, Polynomial};
use tusi::{BigRational, MathError};

#[test]
fn identity_metadata_and_application() {
    assert_eq!(IdentityId::ALL.len(), 7);
    assert_eq!(IdentityId::SquareOfSum.name(), "square-of-sum");
    assert_eq!(
        IdentityId::SquareOfSum.statement(),
        "(a + b)^2 = a^2 + 2*a*b + b^2"
    );
    assert_eq!(IdentityDirection::Expand.name(), "expand");
    assert_eq!(IdentityDirection::Factor.name(), "factor");
    assert_eq!(
        IdentityId::SquareOfSum
            .rule(IdentityDirection::Expand)
            .identity(),
        IdentityId::SquareOfSum
    );
    assert_eq!(
        IdentityId::SquareOfSum
            .rule(IdentityDirection::Expand)
            .direction(),
        IdentityDirection::Expand
    );
    assert_eq!(
        IdentityRule::new(IdentityId::SumOfCubes, IdentityDirection::Factor).identity(),
        IdentityId::SumOfCubes
    );

    let ctx = Context::new();
    let expr = ctx.parse("(x + 1)^2").unwrap();
    let rule = IdentityScore::square_expand();
    let matched = rule.recognize(&expr).unwrap();
    assert_eq!(matched.identity(), IdentityId::SquareOfSum);
    assert_eq!(matched.direction(), IdentityDirection::Expand);
    assert_eq!(matched.input(), &expr);
    assert_eq!(matched.replacement().to_string(), "1 + 2*x + x^2");
    assert_eq!(
        ctx.apply_identity(&expr, rule).unwrap(),
        matched.into_replacement()
    );
    assert!(
        ctx.apply_identity(
            &expr,
            IdentityId::SumOfCubes.rule(IdentityDirection::Factor)
        )
        .is_none()
    );
    assert!(
        ctx.recognize_identities(&ctx.parse("x + 1").unwrap())
            .is_empty()
    );
}

// Helper kept local to this test module.
struct IdentityScore;

impl IdentityScore {
    fn square_expand() -> IdentityRule {
        IdentityId::SquareOfSum.rule(IdentityDirection::Expand)
    }
}

#[test]
fn all_identities_apply_in_both_directions() {
    let ctx = Context::new();
    let cases = [
        (IdentityId::SquareOfSum, "(x + 1)^2"),
        (IdentityId::SquareOfDifference, "(x - 1)^2"),
        (IdentityId::DifferenceOfSquares, "(x + 1)*(x - 1)"),
        (IdentityId::CubeOfSum, "(x + 1)^3"),
        (IdentityId::CubeOfDifference, "(x - 1)^3"),
        (IdentityId::SumOfCubes, "(x + 1)*(x^2 - x + 1)"),
        (IdentityId::DifferenceOfCubes, "(x - 1)*(x^2 + x + 1)"),
    ];
    for (identity, text) in cases {
        let factored = ctx.parse(text).unwrap();
        let expanded = ctx.expand(&factored).unwrap();

        let expand_rule = identity.rule(IdentityDirection::Expand);
        let expand_match = expand_rule.recognize(&factored).unwrap_or_else(|| {
            panic!("expected expand match for {identity:?} on {text}");
        });
        assert_eq!(expand_match.identity(), identity);
        assert_eq!(expand_match.direction(), IdentityDirection::Expand);
        assert_eq!(expand_match.input(), &factored);
        assert_eq!(
            ctx.expand(expand_match.replacement()).unwrap(),
            expanded,
            "expand replacement mismatch for {text}"
        );
        assert_eq!(
            expand_rule.apply(&factored),
            Some(expand_match.into_replacement())
        );

        let factor_rule = identity.rule(IdentityDirection::Factor);
        let factor_match = factor_rule.recognize(&expanded).unwrap_or_else(|| {
            panic!("expected factor match for {identity:?} from {text}");
        });
        assert_eq!(factor_match.identity(), identity);
        assert_eq!(factor_match.direction(), IdentityDirection::Factor);
        assert_eq!(factor_match.input(), &expanded);
        assert_eq!(
            ctx.expand(factor_match.replacement()).unwrap(),
            expanded,
            "factor replacement mismatch for {text}"
        );
        assert_eq!(
            factor_rule.apply(&expanded),
            Some(factor_match.into_replacement())
        );

        let matches = ctx.recognize_identities(&factored);
        assert!(matches.iter().any(
            |item| item.identity() == identity && item.direction() == IdentityDirection::Expand
        ));
        let matches = ctx.recognize_identities(&expanded);
        assert!(matches.iter().any(
            |item| item.identity() == identity && item.direction() == IdentityDirection::Factor
        ));
    }
}

#[test]
fn identity_rules_handle_coefficients_signs_and_non_matches() {
    let ctx = Context::new();

    let difference = ctx.parse("4*x^2 - 9").unwrap();
    let matched = IdentityId::DifferenceOfSquares
        .rule(IdentityDirection::Factor)
        .recognize(&difference)
        .unwrap();
    assert_eq!(matched.identity(), IdentityId::DifferenceOfSquares);
    assert_eq!(ctx.expand(matched.replacement()).unwrap(), difference);

    let cubes = ctx.parse("8*x^3 + 27").unwrap();
    let matched = IdentityId::SumOfCubes
        .rule(IdentityDirection::Factor)
        .recognize(&cubes)
        .unwrap();
    assert_eq!(matched.identity(), IdentityId::SumOfCubes);
    assert_eq!(ctx.expand(matched.replacement()).unwrap(), cubes);

    let difference_cubes = ctx.parse("x^3 - 8").unwrap();
    let matched = IdentityId::DifferenceOfCubes
        .rule(IdentityDirection::Factor)
        .recognize(&difference_cubes)
        .unwrap();
    assert_eq!(matched.identity(), IdentityId::DifferenceOfCubes);
    assert_eq!(ctx.expand(matched.replacement()).unwrap(), difference_cubes);

    let both_negative = ctx.parse("(-x - 1)^2").unwrap();
    let matched = IdentityId::SquareOfSum
        .rule(IdentityDirection::Expand)
        .recognize(&both_negative)
        .unwrap();
    assert_eq!(
        ctx.expand(matched.replacement()).unwrap(),
        ctx.expand(&both_negative).unwrap()
    );

    for text in [
        "x^2 + y^2",
        "x^2 + 1",
        "(x + y + 1)^2",
        "2*(x + 1)*(x - 1)",
        "(x + 1)/(x - 1)",
    ] {
        let expr = ctx.parse(text).unwrap();
        assert!(
            ctx.recognize_identities(&expr).is_empty(),
            "unexpected identity match for {text}"
        );
    }
}

#[test]
fn identity_rules_apply_recursively() {
    let ctx = Context::new();
    let expanded = ctx.parse("x^4 - 1").unwrap();
    let factor_rule = IdentityId::DifferenceOfSquares.rule(IdentityDirection::Factor);
    let factored = factor_rule.rewrite(&expanded, 8);
    assert_ne!(factored, expanded);
    assert_eq!(ctx.expand(&factored).unwrap(), expanded);
    assert_eq!(
        ctx.apply_identity_recursive(&expanded, factor_rule),
        factored
    );
    assert_eq!(factor_rule.rewrite(&expanded, 0), expanded);

    let sum_square = ctx.parse("(x + 1)^2 + 3").unwrap();
    let expanded_square = ctx.apply_identity_recursive(
        &sum_square,
        IdentityId::SquareOfSum.rule(IdentityDirection::Expand),
    );
    assert_eq!(expanded_square, ctx.expand(&sum_square).unwrap());

    let nested = ctx.parse("(x + 1)^2 + (y + 1)^2").unwrap();
    let rewritten = ctx.apply_identity_recursive(
        &nested,
        IdentityId::SquareOfSum.rule(IdentityDirection::Expand),
    );
    assert_eq!(rewritten, ctx.expand(&nested).unwrap());
}

#[test]
fn multivariate_factorization_extracts_common_monomials() {
    let ctx = Context::new();

    let common = ctx.parse("2*x^2*y + 2*x*y^2").unwrap();
    let poly = Polynomial::from_expr(&common).unwrap();
    let factorization = poly.factor_with_content().unwrap();
    assert_eq!(factorization.content(), &BigRational::from_integer(2));
    assert_eq!(factorization.factors().len(), 3);
    assert!(factorization.verify(&poly));
    let factored = factorization.to_expr();
    assert_eq!(ctx.expand(&factored).unwrap(), common);
    assert_eq!(ctx.factor(&common).unwrap(), factored);

    let reducible_remainder = ctx.parse("x^3*y - x*y").unwrap();
    let poly = Polynomial::from_expr(&reducible_remainder).unwrap();
    let factorization = poly.factor_with_content().unwrap();
    assert_eq!(factorization.content(), &BigRational::ONE);
    assert_eq!(factorization.factors().len(), 4);
    assert!(factorization.verify(&poly));
    assert_eq!(
        ctx.expand(&factorization.to_expr()).unwrap(),
        reducible_remainder
    );

    let no_common = ctx.parse("2*x^2 + 4*y").unwrap();
    let poly = Polynomial::from_expr(&no_common).unwrap();
    let factorization = poly.factor_with_content().unwrap();
    assert_eq!(factorization.content(), &BigRational::from_integer(2));
    assert_eq!(factorization.factors().len(), 1);
    assert!(factorization.verify(&poly));
    assert_eq!(ctx.expand(&factorization.to_expr()).unwrap(), no_common);

    let sum_of_squares = ctx.parse("x^2 + y^2").unwrap();
    let poly = Polynomial::from_expr(&sum_of_squares).unwrap();
    let factorization = poly.factor_with_content().unwrap();
    assert_eq!(factorization.content(), &BigRational::ONE);
    assert_eq!(factorization.factors().len(), 1);
    assert!(factorization.verify(&poly));
}

#[test]
fn factorization_with_content_and_context_factor() {
    let ctx = Context::new();
    let poly = Polynomial::from_expr(&ctx.parse("2*x^2 - 2").unwrap()).unwrap();
    let factorization = poly.factor_with_content().unwrap();
    assert_eq!(factorization.content(), &BigRational::from_integer(2));
    assert_eq!(factorization.factors().len(), 2);
    assert!(factorization.factors().iter().all(|factor| {
        factor
            .terms()
            .last()
            .is_some_and(|(_, coeff)| coeff == &BigRational::ONE)
    }));
    assert_eq!(factorization.product(), poly);
    assert!(factorization.verify(&poly));
    assert_eq!(factorization.to_expr().to_string(), "2*(-1 + x)*(1 + x)");
    assert_eq!(
        ctx.expand(&factorization.to_expr()).unwrap(),
        poly.to_expr()
    );
    assert_eq!(
        ctx.factor(&ctx.parse("2*x^2 - 2").unwrap()).unwrap(),
        factorization.to_expr()
    );

    let repeated = Polynomial::from_expr(&ctx.parse("6*x^2 + 12*x + 6").unwrap()).unwrap();
    let factorization = repeated.factor_with_content().unwrap();
    assert_eq!(factorization.content(), &BigRational::from_integer(6));
    assert_eq!(factorization.factors().len(), 2);
    assert!(factorization.verify(&repeated));
    let factored = factorization.to_expr();
    assert_eq!(ctx.expand(&factored).unwrap(), repeated.to_expr());

    let negative_leading = Polynomial::from_expr(&ctx.parse("-3*x^3 + 3*x^2").unwrap()).unwrap();
    let factorization = negative_leading.factor_with_content().unwrap();
    assert_eq!(factorization.content(), &BigRational::from_integer(-3));
    assert!(factorization.verify(&negative_leading));
    assert_eq!(
        ctx.expand(&factorization.to_expr()).unwrap(),
        negative_leading.to_expr()
    );

    let constant = Polynomial::constant(BigRational::from_integer(5));
    let factorization = constant.factor_with_content().unwrap();
    assert_eq!(factorization.content(), &BigRational::from_integer(5));
    assert!(factorization.factors().is_empty());
    assert!(factorization.verify(&constant));
    assert_eq!(factorization.to_expr().to_string(), "5");
    assert_eq!(
        Polynomial::constant(BigRational::from_integer(5))
            .factor()
            .unwrap(),
        vec![Polynomial::constant(BigRational::ONE)]
    );

    assert!(matches!(
        Polynomial::zero().factor_with_content(),
        Err(MathError::Domain { .. })
    ));
    let multivariate = Polynomial::from_expr(&ctx.parse("x + y").unwrap()).unwrap();
    let factorization = multivariate.factor_with_content().unwrap();
    assert_eq!(factorization.content(), &BigRational::ONE);
    assert_eq!(factorization.factors().len(), 1);
    assert!(factorization.verify(&multivariate));
    assert_eq!(factorization.to_expr().to_string(), "x + y");
    assert!(matches!(
        ctx.factor(&ctx.parse("sin(x)").unwrap()),
        Err(MathError::Unsupported {
            operation: "Context::factor"
        })
    ));
    assert_eq!(
        ctx.factor(&ctx.parse("5").unwrap()).unwrap(),
        ctx.parse("5").unwrap()
    );
}
