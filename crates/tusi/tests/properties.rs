//! Property-based tests with proptest for numeric and dynamic linear types.

use proptest::prelude::*;

use tusi::numeric::{ErrorBound, Interval};
use tusi::symbolic::{Assignment, Context, Polynomial, Symbol};
use tusi::{BigInt, BigRational, DMatrix, DVector, Rational, Set, Zero};

fn rational_strategy() -> impl Strategy<Value = Rational> {
    (-1000_i128..=1000, 1_i128..=100)
        .prop_map(|(n, d)| Rational::new(n, d).expect("valid rational"))
}

fn interval_strategy(lo: f64, hi: f64) -> impl Strategy<Value = Interval> {
    (lo..hi, lo..hi).prop_map(|(a, b)| {
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        Interval::new(a, b).expect("valid interval")
    })
}

fn bigint_strategy() -> impl Strategy<Value = BigInt> {
    (any::<bool>(), prop::collection::vec(0..=9_u8, 1..=45)).prop_map(|(negative, digits)| {
        let mut text = String::new();
        if negative {
            text.push('-');
        }
        for digit in digits {
            text.push((b'0' + digit) as char);
        }
        text.parse().expect("valid decimal digits")
    })
}

fn bigrational_strategy() -> impl Strategy<Value = BigRational> {
    (bigint_strategy(), bigint_strategy()).prop_map(|(num, den)| {
        let den = if den.is_zero() { BigInt::ONE } else { den };
        BigRational::new(num, den).expect("nonzero denominator")
    })
}

fn matrix_strategy(n: usize) -> impl Strategy<Value = DMatrix<Rational>> {
    prop::collection::vec(rational_strategy(), n * n)
        .prop_map(move |data| DMatrix::from_row_major(n, n, data).expect("correct length"))
}

proptest! {
    #[test]
    fn rational_addition_is_commutative_and_associative(
        a in rational_strategy(),
        b in rational_strategy(),
        c in rational_strategy(),
    ) {
        prop_assert_eq!(a + b, b + a);
        prop_assert_eq!((a + b) + c, a + (b + c));
        prop_assert_eq!(a * (b + c), a * b + a * c);
        if !b.is_zero() {
            let q = a / b;
            prop_assert_eq!(q * b, a);
        }
    }

    #[test]
    fn interval_add_encloses_midpoints(
        a in interval_strategy(-1e6, 1e6),
        b in interval_strategy(-1e6, 1e6),
    ) {
        let sum = a.checked_add(b).unwrap();
        let x = a.midpoint();
        let y = b.midpoint();
        prop_assert!(sum.lo() <= x + y);
        prop_assert!(sum.hi() >= x + y);
        prop_assert!(sum.lo() <= a.lo() + b.lo());
        prop_assert!(sum.hi() >= a.hi() + b.hi());
        prop_assert_eq!(sum.width() >= 0.0, true);
    }

    #[test]
    fn interval_mul_encloses_corners(
        a in interval_strategy(-1e6, 1e6),
        b in interval_strategy(-1e6, 1e6),
    ) {
        let prod = a.checked_mul(b).unwrap();
        for &x in &[a.lo(), a.hi(), a.midpoint()] {
            for &y in &[b.lo(), b.hi(), b.midpoint()] {
                let exact_rounded = x * y;
                prop_assert!(prod.lo() <= exact_rounded);
                prop_assert!(prod.hi() >= exact_rounded);
            }
        }
    }

    #[test]
    fn interval_div_encloses_corners(
        a in interval_strategy(-1e3, 1e3),
        b in interval_strategy(1e-3, 1e3),
    ) {
        let quot = a.checked_div(b).unwrap();
        for &x in &[a.lo(), a.hi(), a.midpoint()] {
            for &y in &[b.lo(), b.hi(), b.midpoint()] {
                let value = x / y;
                prop_assert!(quot.lo() <= value);
                prop_assert!(quot.hi() >= value);
            }
        }
    }

    #[test]
    fn interval_sub_encloses_differences(
        a in interval_strategy(-1e6, 1e6),
        b in interval_strategy(-1e6, 1e6),
    ) {
        let diff = a.checked_sub(b).unwrap();
        let x = a.midpoint();
        let y = b.midpoint();
        prop_assert!(diff.lo() <= x - y);
        prop_assert!(diff.hi() >= x - y);
    }

    #[test]
    fn dynamic_matrix_identity_and_associativity(
        n in 1_usize..=3,
        a in matrix_strategy(3),
        b in matrix_strategy(3),
        c in matrix_strategy(3),
    ) {
        let a = small_square(&a, n);
        let b = small_square(&b, n);
        let c = small_square(&c, n);
        let identity = DMatrix::<Rational>::identity(n);
        prop_assert_eq!(a.try_mul(&identity).unwrap(), a.clone());
        prop_assert_eq!(identity.try_mul(&a).unwrap(), a.clone());
        let left = a.try_mul(&b).unwrap().try_mul(&c).unwrap();
        let right = a.try_mul(&b.try_mul(&c).unwrap()).unwrap();
        prop_assert_eq!(left, right);
        prop_assert_eq!(a.transpose().transpose(), a);
    }

    #[test]
    fn dynamic_vector_dot_and_add(
        data in prop::collection::vec(rational_strategy(), 1..=8),
        other in prop::collection::vec(rational_strategy(), 1..=8),
    ) {
        let a = DVector::from_vec(data);
        let b = DVector::from_vec(other);
        prop_assert_eq!(a.try_add(&b).is_ok(), a.len() == b.len());
        if a.len() == b.len() {
            prop_assert_eq!(a.dot(&b).unwrap(), b.dot(&a).unwrap());
            let sum = a.try_add(&b).unwrap();
            let diff = sum.try_sub(&b).unwrap();
            prop_assert_eq!(diff, a);
        }
    }

    #[test]
    fn bigint_ring_and_euclidean_division(
        a in bigint_strategy(),
        b in bigint_strategy(),
        c in bigint_strategy(),
    ) {
        prop_assert_eq!(a.clone() + b.clone(), b.clone() + a.clone());
        prop_assert_eq!(
            (a.clone() + b.clone()) + c.clone(),
            a.clone() + (b.clone() + c.clone())
        );
        prop_assert_eq!(
            a.clone() * (b.clone() + c.clone()),
            a.clone() * b.clone() + a.clone() * c.clone()
        );
        prop_assert_eq!((a.clone() - b.clone()) + b.clone(), a.clone());
        if !b.is_zero() {
            let q = a.checked_div(&b).unwrap();
            let r = a.checked_rem(&b).unwrap();
            prop_assert_eq!(q * b.clone() + r.clone(), a);
            prop_assert!(r.abs() < b.abs());
        }
    }

    #[test]
    fn bigrational_field_laws(
        a in bigrational_strategy(),
        b in bigrational_strategy(),
        c in bigrational_strategy(),
    ) {
        prop_assert_eq!(a.clone() + b.clone(), b.clone() + a.clone());
        prop_assert_eq!(a.clone() * b.clone(), b.clone() * a.clone());
        prop_assert_eq!(
            (a.clone() + b.clone()) + c.clone(),
            a.clone() + (b.clone() + c.clone())
        );
        prop_assert_eq!(
            a.clone() * (b.clone() + c.clone()),
            a.clone() * b.clone() + a.clone() * c
        );
        prop_assert_eq!(a.clone() + (-a.clone()), BigRational::ZERO);
        if !b.is_zero() {
            let q = a.checked_div(&b).unwrap();
            prop_assert_eq!(q * b, a);
        }
    }

    #[test]
    fn error_bound_contains_its_approximation(
        exact in -1e6_f64..1e6,
        delta in -1e3_f64..1e3,
        margin in 0.0_f64..1e3,
    ) {
        let approx = exact + delta;
        let bound = ErrorBound::new((approx - exact).abs() + margin).unwrap();
        prop_assert!(bound.contains(approx, exact));
    }
}

fn symbolic_poly_strategy() -> impl Strategy<Value = Polynomial> {
    (-4_i32..=4, -4_i32..=4, -4_i32..=4, -4_i32..=4).prop_map(|(a, b, c, d)| {
        let ctx = Context::new();
        let text = format!("({a}) + ({b})*x + ({c})*x^2 + ({d})*y");
        Polynomial::from_expr(&ctx.parse(&text).expect("valid polynomial")).expect("polynomial")
    })
}

proptest! {
    #[test]
    fn polynomial_ring_laws(
        a in symbolic_poly_strategy(),
        b in symbolic_poly_strategy(),
        c in symbolic_poly_strategy(),
    ) {
        prop_assert_eq!(a.clone() + b.clone(), b.clone() + a.clone());
        prop_assert_eq!(a.clone() * b.clone(), b.clone() * a.clone());
        prop_assert_eq!(
            (a.clone() + b.clone()) + c.clone(),
            a.clone() + (b.clone() + c.clone())
        );
        prop_assert_eq!(
            a.clone() * (b.clone() + c.clone()),
            a.clone() * b.clone() + a.clone() * c.clone()
        );
        prop_assert_eq!(a.clone() - a.clone(), Polynomial::zero());
        prop_assert_eq!(
            a.clone() * Polynomial::constant(BigRational::ONE),
            a.clone()
        );
    }

    #[test]
    fn symbolic_parse_print_round_trip(
        a in -20_i32..=20,
        b in -20_i32..=20,
        c in 1_u32..=5,
        d in -20_i32..=20,
    ) {
        let ctx = Context::new();
        let text = format!("({a})*x^{c} + ({b})*x + ({d})");
        let expr = ctx.parse(&text).expect("valid polynomial");
        let printed = expr.to_string();
        let reparsed = ctx.parse(&printed).expect("printed expression parses");
        prop_assert_eq!(reparsed.clone(), expr);
        prop_assert_eq!(reparsed.serialize(), format!("tusi-expr-v1:{reparsed}"));
    }

    #[test]
    fn implicit_multiplication_matches_explicit(
        a in -20_i32..=20,
        b in -20_i32..=20,
        c in 1_u32..=4,
    ) {
        let ctx = Context::new();
        let implicit = ctx
            .parse(&format!("{a}x^{c} + {b}"))
            .expect("valid implicit expression");
        let explicit = ctx
            .parse(&format!("({a})*x^{c} + ({b})"))
            .expect("valid explicit expression");
        prop_assert_eq!(implicit, explicit);
    }

    #[test]
    fn persian_digits_match_ascii(
        a in 0_i32..=999,
        b in 1_i32..=999,
    ) {
        let ctx = Context::new();
        let persian = "۰۱۲۳۴۵۶۷۸۹";
        let to_persian = |value: i32| {
            value
                .to_string()
                .chars()
                .map(|ch| {
                    persian
                        .chars()
                        .nth(ch.to_digit(10).expect("digit") as usize)
                        .expect("digit entry")
                })
                .collect::<String>()
        };
        let ascii = ctx
            .parse(&format!("{a} + {b}"))
            .expect("valid ASCII expression");
        let unicode = ctx
            .parse(&format!("{}+{}", to_persian(a), to_persian(b)))
            .expect("valid Persian-digit expression");
        prop_assert_eq!(unicode, ascii);
    }

    #[test]
    fn relation_parse_print_round_trip(
        a in -20_i32..=20,
        b in -20_i32..=20,
        operator in 0_usize..6,
    ) {
        let ctx = Context::new();
        let symbols = ["=", "!=", "<", "<=", ">", ">="];
        let text = format!("{a}*x + {b} {} {b}", symbols[operator]);
        let relation = ctx.parse_relation(&text).expect("valid relation");
        let printed = relation.to_string();
        let reparsed = ctx.parse_relation(&printed).expect("relation reprints");
        prop_assert_eq!(reparsed, relation);
    }

    #[test]
    fn parser_token_soup_is_safe_and_round_trips(
        tokens in prop::collection::vec(
            prop::sample::select(vec![
                "x", "y", "f", "sin", "sqrt", "root", "1", "2.5", "0", "+", "-", "*",
                "/", "^", "(", ")", ",", "π", "√", "≠", "<", "=", "²", "۰", " ",
            ]),
            0..24,
        ),
    ) {
        let text = tokens.concat();
        let ctx = Context::new();
        if let Ok(expr) = ctx.parse(&text) {
            let printed = expr.to_string();
            let reparsed = ctx
                .parse(&printed)
                .expect("canonical printed expression must parse");
            prop_assert_eq!(reparsed.clone(), expr.clone());
            prop_assert_eq!(reparsed.serialize(), expr.serialize());
            let map = expr.node_ids();
            prop_assert_eq!(map.len(), expr.node_count());
            prop_assert_eq!(map.root_id().value(), 1);
            for id in map.ids() {
                prop_assert!(map.node(id).is_some());
                prop_assert!(map.path(id).is_some());
            }
            let diagnostics = ctx.validate(&expr);
            prop_assert_eq!(diagnostics.len(), ctx.validate(&reparsed).len());
        }
        if let Ok(relation) = ctx.parse_relation(&text) {
            let printed = relation.to_string();
            let reparsed = ctx
                .parse_relation(&printed)
                .expect("canonical relation text must parse");
            prop_assert_eq!(reparsed, relation);
        }
        let _ = ctx.parse_equation(&text);
        let _ = ctx.deserialize(&text);
    }

    #[test]
    fn identity_rules_preserve_polynomial_expansion(k in 1_i32..=8) {
        let ctx = Context::new();
        let cases = [
            format!("(x + {k})^2"),
            format!("(x - {k})^2"),
            format!("(x + {k})^3"),
            format!("(x - {k})^3"),
            format!("x^2 - {}", k * k),
            format!("x^3 + {}", k * k * k),
            format!("x^3 - {}", k * k * k),
            format!("(x + {k})*(x - {k})"),
        ];
        for text in cases {
            let expr = ctx.parse(&text).expect("valid identity expression");
            let expanded = ctx.expand(&expr).expect("polynomial");
            for matched in ctx.recognize_identities(&expr) {
                let replacement_expanded = ctx
                    .expand(matched.replacement())
                    .expect("identity replacement is polynomial");
                prop_assert_eq!(
                    replacement_expanded,
                    expanded.clone(),
                    "identity {:?} in direction {:?} for {}",
                    matched.identity(),
                    matched.direction(),
                    text
                );
            }
            let factor_rule = tusi::symbolic::IdentityId::DifferenceOfSquares
                .rule(tusi::symbolic::IdentityDirection::Factor);
            if let Some(replacement) = factor_rule.apply(&expr) {
                prop_assert_eq!(
                    ctx.expand(&replacement).expect("factored replacement"),
                    expanded
                );
            }
        }
    }

    #[test]
    fn partial_radical_extraction_preserves_numeric_value(n in 1_i32..=400) {
        let ctx = Context::new();
        let empty = Assignment::new();
        let expr = ctx.parse(&format!("sqrt({n})")).expect("valid sqrt");
        let simplified = ctx.simplify(&expr);
        let (original_value, _) = ctx.eval_approx(&expr, &empty).expect("evaluable");
        let (simplified_value, _) = ctx
            .eval_approx(&simplified, &empty)
            .expect("evaluable");
        prop_assert!((original_value.to_f64() - simplified_value.to_f64()).abs() < 1e-9);
        prop_assert_eq!(ctx.simplify(&simplified), simplified);
    }

    #[test]
    fn rationalized_radicals_preserve_numeric_value(p in 1_i32..=100, q in 1_i32..=100) {
        let ctx = Context::new();
        let empty = Assignment::new();
        for text in [
            format!("sqrt({p}/{q})"),
            format!("1/sqrt({p})"),
            format!("sqrt({p})*sqrt({q})"),
            format!("1/(1 + sqrt({p}))"),
            format!("1/(sqrt({p}) + sqrt({q}))"),
        ] {
            let expr = ctx.parse(&text).expect("valid radical");
            let simplified = ctx.simplify(&expr);
            let (original_value, _) = ctx.eval_approx(&expr, &empty).expect("evaluable");
            let (simplified_value, _) = ctx
                .eval_approx(&simplified, &empty)
                .expect("evaluable");
            prop_assert!((original_value.to_f64() - simplified_value.to_f64()).abs() < 1e-9);
            prop_assert_eq!(ctx.simplify(&simplified), simplified);
        }
    }

    #[test]
    fn checked_factorization_preserves_polynomial(
        a in -5_i32..=5,
        b in -5_i32..=5,
        c in -5_i32..=5,
        d in -5_i32..=5,
        e in -5_i32..=5,
        f in -5_i32..=5,
    ) {
        if [a, b, c, d, e, f].iter().all(|coeff| *coeff == 0) {
            return Ok(());
        }
        let ctx = Context::new();
        let text = format!(
            "{a}*x^2*y + {b}*x*y^2 + {c}*x^2 + {d}*x*y + {e}*y^2 + {f}*y"
        );
        let expr = ctx.parse(&text).expect("valid polynomial");
        let poly = Polynomial::from_expr(&expr).expect("polynomial");
        let factorization = poly.factor_with_content().expect("bounded factorization");
        prop_assert!(factorization.verify(&poly));
        prop_assert_eq!(factorization.product(), poly.clone());
        prop_assert_eq!(
            ctx.expand(&factorization.to_expr()).expect("expandable"),
            poly.to_expr()
        );
        prop_assert_eq!(
            ctx.factor(&expr).expect("factorable"),
            factorization.to_expr()
        );
    }

    #[test]
    fn derivative_linearity_and_product_rule(
        a in -5_i32..=5,
        b in -5_i32..=5,
        c in -5_i32..=5,
        d in -5_i32..=5,
        e in -5_i32..=5,
    ) {
        let ctx = Context::new();
        let x = Symbol::new("x").expect("valid symbol");
        let p = ctx
            .parse(&format!("{a} + ({b})*x + ({c})*x^2"))
            .expect("valid p");
        let q = ctx
            .parse(&format!("{d} + ({e})*x^3"))
            .expect("valid q");
        let dp = ctx.differentiate(&p, &x).expect("differentiable");
        let dq = ctx.differentiate(&q, &x).expect("differentiable");
        let sum = ctx
            .parse(&format!("({p}) + ({q})"))
            .expect("valid sum");
        let expected_sum = ctx
            .parse(&format!("({dp}) + ({dq})"))
            .expect("valid derivative sum");
        prop_assert_eq!(
            ctx.differentiate(&sum, &x).expect("differentiable"),
            ctx.simplify(&expected_sum)
        );
        let product = ctx.parse(&format!("({p}) * ({q})")).expect("valid product");
        let expected_product = ctx
            .parse(&format!("({dp}) * ({q}) + ({p}) * ({dq})"))
            .expect("valid product rule");
        prop_assert_eq!(
            ctx.differentiate(&product, &x).expect("differentiable"),
            ctx.simplify(&expected_product)
        );
        prop_assert_eq!(
            ctx.simplify(&sum),
            ctx.simplify(&ctx.simplify(&sum))
        );
    }

    #[test]
    fn finite_set_operations_are_canonical(
        values in prop::collection::vec(-20_i32..=20, 0..16),
        other in prop::collection::vec(-20_i32..=20, 0..16),
    ) {
        let ctx = Context::new();
        let a = Set::from_elements(values.iter().map(|value| ctx.integer(*value as i128)));
        let b = Set::from_elements(other.iter().map(|value| ctx.integer(*value as i128)));
        prop_assert_eq!(a.union(&b), b.union(&a));
        prop_assert_eq!(a.intersection(&b), b.intersection(&a));
        prop_assert_eq!(a.union(&a), a.clone());
        prop_assert_eq!(a.intersection(&a), a.clone());
        prop_assert!(a.intersection(&b).is_subset(&a));
        prop_assert!(a.intersection(&b).is_subset(&b));
        prop_assert!(a.difference(&b).is_subset(&a));
        prop_assert!(a.difference(&b).intersection(&b).is_empty());
        prop_assert_eq!(
            a.difference(&b).union(&a.intersection(&b)),
            a.clone()
        );
        prop_assert_eq!(a.cardinality(), a.elements().len());
        prop_assert_eq!(
            a.elements(),
            Set::from_elements(a.elements()).elements()
        );
        let text = a.to_string();
        prop_assert_eq!(ctx.parse_set(&text).expect("set reparses"), a.clone());
        prop_assert_eq!(ctx.deserialize_set(&a.serialize()).expect("set deserializes"), a);
    }

    #[test]
    fn finite_set_relations_match_operations(
        values in prop::collection::vec(-10_i32..=10, 0..12),
        other in prop::collection::vec(-10_i32..=10, 0..12),
    ) {
        let ctx = Context::new();
        let a = Set::from_elements(values.iter().map(|value| ctx.integer(*value as i128)));
        let b = Set::from_elements(other.iter().map(|value| ctx.integer(*value as i128)));
        prop_assert_eq!(
            ctx.evaluate_set_relation(&format!("{a} ⊆ {b}")).expect("valid subset"),
            a.is_subset(&b)
        );
        prop_assert_eq!(
            ctx.evaluate_set_relation(&format!("{a} ⊂ {b}")).expect("valid proper subset"),
            a.is_proper_subset(&b)
        );
        prop_assert_eq!(
            ctx.evaluate_set_relation(&format!("{a} ⊇ {b}")).expect("valid superset"),
            a.is_superset(&b)
        );
        prop_assert_eq!(
            ctx.evaluate_set_relation(&format!("{a} = {b}")).expect("valid equality"),
            a == b
        );
        let element = a
            .elements()
            .into_iter()
            .next()
            .unwrap_or_else(|| ctx.integer(0));
        prop_assert_eq!(
            ctx.evaluate_set_relation(&format!("{element} ∈ {a}")).expect("valid membership"),
            a.contains(&element)
        );
        prop_assert_eq!(
            ctx.evaluate_set_relation(&format!("{element} ∉ {a}")).expect("valid non-membership"),
            !a.contains(&element)
        );
    }
}

fn small_square(m: &DMatrix<Rational>, n: usize) -> DMatrix<Rational> {
    let mut data = Vec::with_capacity(n * n);
    for r in 0..n {
        for c in 0..n {
            data.push(*m.get(r, c).expect("in range"));
        }
    }
    DMatrix::from_row_major(n, n, data).expect("correct length")
}
