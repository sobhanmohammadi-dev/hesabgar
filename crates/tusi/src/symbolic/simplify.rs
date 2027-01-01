//! Guarded canonical simplification rules.

use crate::symbolic::Context;
use crate::symbolic::eval::{exact_nth_root, exact_sqrt, try_exact_rational_power};
use crate::symbolic::expr::{Expr, ExprKind, Function, make_add, make_mul, make_pow, negate_expr};
use crate::{BigInt, BigRational, Zero};

pub(crate) fn simplify(expr: &Expr, ctx: &Context, max_passes: usize) -> Expr {
    let mut current = expr.clone();
    for _ in 0..max_passes {
        let next = simplify_node(&current, ctx);
        if next == current {
            break;
        }
        current = next;
    }
    current
}

fn simplify_node(expr: &Expr, ctx: &Context) -> Expr {
    match &expr.kind {
        ExprKind::Integer(_) | ExprKind::Rational(_) | ExprKind::Symbol(_) => expr.clone(),
        ExprKind::Add(terms) => {
            make_add(terms.iter().map(|term| simplify_node(term, ctx)).collect())
        }
        ExprKind::Mul(factors) => simplify_mul(
            factors
                .iter()
                .map(|factor| simplify_node(factor, ctx))
                .collect(),
            ctx,
        ),
        ExprKind::Pow(base, exponent) => {
            let base = simplify_node(base, ctx);
            let exponent = simplify_node(exponent, ctx);
            simplify_pow(base, exponent, ctx)
        }
        ExprKind::Root { radicand, index } => {
            let radicand = simplify_node(radicand, ctx);
            simplify_root(radicand, *index, ctx)
        }
        ExprKind::Function(function, args) => {
            let args: Vec<Expr> = args.iter().map(|arg| simplify_node(arg, ctx)).collect();
            simplify_function(function, args, ctx)
        }
    }
}

const RADICAL_FACTOR_LIMIT: u64 = 1_000_000_000;

fn bigint_positive_u64(value: &BigInt, limit: u64) -> Option<u64> {
    let small = value.to_i128()?;
    if small <= 0 {
        return None;
    }
    let magnitude = small as u128;
    if magnitude > limit as u128 {
        return None;
    }
    Some(magnitude as u64)
}

/// Splits `value` into `root^index * rest` using prime factorization.
fn extract_index_power(mut value: u64, index: u32) -> (u64, u64) {
    if value <= 1 {
        return (1, value);
    }
    let mut root_part = 1_u64;
    let mut rest_part = 1_u64;
    let mut divisor = 2_u64;
    while divisor.saturating_mul(divisor) <= value {
        if value % divisor == 0 {
            let mut exponent = 0_u32;
            while value % divisor == 0 {
                value /= divisor;
                exponent += 1;
            }
            let groups = exponent / index;
            if groups > 0 {
                root_part = root_part.saturating_mul(divisor.pow(groups));
            }
            let leftover = exponent % index;
            if leftover > 0 {
                rest_part = rest_part.saturating_mul(divisor.pow(leftover));
            }
        }
        divisor = if divisor == 2 {
            3
        } else {
            divisor.saturating_add(2)
        };
    }
    if value > 1 {
        rest_part = rest_part.saturating_mul(value);
    }
    (root_part, rest_part)
}

fn within_radical_limit(value: &BigRational) -> bool {
    !value.numerator().is_negative()
        && bigint_positive_u64(value.numerator(), RADICAL_FACTOR_LIMIT).is_some()
        && bigint_positive_u64(value.denominator(), RADICAL_FACTOR_LIMIT).is_some()
}

fn numeric_sqrt_radicand(expr: &Expr) -> Option<BigRational> {
    let ExprKind::Function(Function::Sqrt, args) = &expr.kind else {
        return None;
    };
    if args.len() != 1 {
        return None;
    }
    let radicand = args[0].as_number()?;
    if radicand.numerator().is_positive() {
        Some(radicand)
    } else {
        None
    }
}

/// Combines numeric square roots in a product.
fn simplify_mul(simplified: Vec<Expr>, ctx: &Context) -> Expr {
    let multiplied = make_mul(simplified);
    let ExprKind::Mul(factors) = &multiplied.kind else {
        return multiplied;
    };
    let mut kept = Vec::new();
    let mut radical_product: Option<BigRational> = None;
    let mut radical_count = 0_usize;
    let mut single_radical = None;
    for factor in factors {
        if let Some(radicand) = numeric_sqrt_radicand(factor) {
            let candidate = match &radical_product {
                Some(current) => current.clone() * radicand,
                None => radicand,
            };
            if within_radical_limit(&candidate) {
                if radical_count == 0 {
                    single_radical = Some(factor.clone());
                }
                radical_product = Some(candidate);
                radical_count += 1;
                continue;
            }
        }
        kept.push(factor.clone());
    }
    if let Some(product) = radical_product {
        if radical_count == 1 {
            if let Some(original) = single_radical {
                kept.push(original);
            }
        } else {
            kept.push(simplify_root(Expr::from_big_rational(product), 2, ctx));
        }
    }
    make_mul(kept)
}

/// Extracts an exact rational coefficient from a numeric radical.
///
/// Perfect `index`-th power factors are removed from numerator and denominator.
/// For square roots, a remaining denominator is rationalized by multiplying
/// numerator and denominator by it when the product stays in bounds. Other
/// indices are not rationalized.
fn simplify_numeric_root(radicand: &BigRational, index: u32) -> Option<Expr> {
    if index < 2 || radicand.is_zero() {
        return None;
    }
    let negative = radicand.numerator().is_negative();
    if negative && index % 2 == 0 {
        return None;
    }
    let positive = if negative {
        BigRational::new(
            -radicand.numerator().clone(),
            radicand.denominator().clone(),
        )
        .ok()?
    } else {
        radicand.clone()
    };
    let numerator = bigint_positive_u64(positive.numerator(), RADICAL_FACTOR_LIMIT)?;
    let denominator = bigint_positive_u64(positive.denominator(), RADICAL_FACTOR_LIMIT)?;
    let (numerator_root, numerator_rest) = extract_index_power(numerator, index);
    let (denominator_root, denominator_rest) = extract_index_power(denominator, index);
    let extracted = numerator_root != 1 || denominator_root != 1;
    let mut coefficient_denominator = denominator_root;
    let mut remaining_numerator = numerator_rest;
    let mut remaining_denominator = denominator_rest;
    let mut rationalized = false;
    if index == 2 && denominator_rest > 1 {
        if let Some(product) = numerator_rest.checked_mul(denominator_rest) {
            if product <= RADICAL_FACTOR_LIMIT {
                if let Some(scaled_denominator) = denominator_root.checked_mul(denominator_rest) {
                    coefficient_denominator = scaled_denominator;
                    remaining_numerator = product;
                    remaining_denominator = 1;
                    rationalized = true;
                }
            }
        }
    }
    if !extracted && !rationalized {
        return None;
    }
    let coefficient = BigRational::new(
        BigInt::from_i128(numerator_root as i128),
        BigInt::from_i128(coefficient_denominator as i128),
    )
    .ok()?;
    let remaining = BigRational::new(
        BigInt::from_i128(remaining_numerator as i128),
        BigInt::from_i128(remaining_denominator as i128),
    )
    .ok()?;
    let mut result = if remaining == BigRational::ONE {
        Expr::from_big_rational(coefficient)
    } else {
        let radicand_expr = Expr::from_big_rational(remaining);
        let radical = if index == 2 {
            Expr::function(Function::Sqrt, vec![radicand_expr])
        } else {
            Expr::root(radicand_expr, index)
        };
        make_mul(vec![Expr::from_big_rational(coefficient), radical])
    };
    if negative {
        result = negate_expr(result);
    }
    Some(result)
}

fn simplify_root(radicand: Expr, index: u32, ctx: &Context) -> Expr {
    if index < 2 || radicand.is_zero() || radicand.is_one() {
        return radicand;
    }
    if let Some(value) = radicand.as_number() {
        if let Some(root) = exact_nth_root(&value, index) {
            return Expr::from_big_rational(root);
        }
        if let Some(simplified) = simplify_numeric_root(&value, index) {
            return simplified;
        }
        return Expr::root(radicand, index);
    }
    if let ExprKind::Pow(base, exponent) = &radicand.kind {
        if let Some(exp_int) = exponent.as_integer().and_then(|value| value.to_i128()) {
            if exp_int > 0 && exp_int % i128::from(index) == 0 {
                if let Some(quotient) = exp_int.checked_div(i128::from(index)) {
                    if index % 2 == 1 {
                        return make_pow((**base).clone(), Expr::integer(quotient));
                    }
                    if let ExprKind::Symbol(symbol) = &base.kind {
                        let assumptions = ctx.assumptions(symbol);
                        if assumptions.is_positive() {
                            return make_pow((**base).clone(), Expr::integer(quotient));
                        }
                        if assumptions.is_negative() {
                            return make_pow(
                                negate_expr((**base).clone()),
                                Expr::integer(quotient),
                            );
                        }
                        if assumptions.is_real() {
                            let absolute = Expr::function(Function::Abs, vec![(**base).clone()]);
                            return make_pow(absolute, Expr::integer(quotient));
                        }
                    }
                }
            }
        }
    }
    Expr::root(radicand, index)
}

fn is_positive_number(expr: &Expr) -> bool {
    matches!(expr.as_number(), Some(value) if value.numerator().is_positive())
}

fn is_nonnegative_number(expr: &Expr) -> bool {
    matches!(expr.as_number(), Some(value) if !value.numerator().is_negative())
}

fn known_real(expr: &Expr, ctx: &Context) -> bool {
    match &expr.kind {
        ExprKind::Integer(_) | ExprKind::Rational(_) => true,
        ExprKind::Symbol(symbol) => ctx.assumptions(symbol).is_real(),
        _ => false,
    }
}

fn known_positive(expr: &Expr, ctx: &Context) -> bool {
    match &expr.kind {
        ExprKind::Integer(_) | ExprKind::Rational(_) => is_positive_number(expr),
        ExprKind::Symbol(symbol) => ctx.assumptions(symbol).is_positive(),
        ExprKind::Mul(factors) => {
            !factors.is_empty() && factors.iter().all(|factor| known_positive(factor, ctx))
        }
        ExprKind::Function(Function::Exp, args) if args.len() == 1 => known_real(&args[0], ctx),
        _ => false,
    }
}

pub(crate) fn known_real_expr(expr: &Expr, ctx: &Context) -> bool {
    known_real(expr, ctx)
}

/// Returns the positive form of a term when the term has a negative sign.
fn strip_negative(expr: &Expr) -> Option<Expr> {
    match &expr.kind {
        ExprKind::Integer(n) if n.is_negative() => Some(Expr::big_integer(-n.clone())),
        ExprKind::Rational(r) if r.numerator().is_negative() => {
            Some(Expr::from_big_rational(-r.clone()))
        }
        ExprKind::Mul(factors) => {
            let first = factors.first()?;
            let value = first.as_number()?;
            if !value.numerator().is_negative() {
                return None;
            }
            let mut rest = factors.clone();
            rest[0] = Expr::from_big_rational(-value);
            Some(make_mul(rest))
        }
        _ => None,
    }
}

fn split_coefficient_and_sqrt(expr: &Expr) -> Option<(BigRational, Expr, BigRational)> {
    if let Some(radicand) = numeric_sqrt_radicand(expr) {
        return Some((BigRational::ONE, expr.clone(), radicand));
    }
    let ExprKind::Mul(factors) = &expr.kind else {
        return None;
    };
    let mut coefficient: Option<BigRational> = None;
    let mut radical: Option<(Expr, BigRational)> = None;
    for factor in factors {
        if let Some(number) = factor.as_number() {
            if coefficient.replace(number).is_some() {
                return None;
            }
            continue;
        }
        let radicand = numeric_sqrt_radicand(factor)?;
        if radical.replace((factor.clone(), radicand)).is_some() {
            return None;
        }
    }
    let coefficient = coefficient?;
    if coefficient.is_zero() {
        return None;
    }
    let (radical_expr, radicand) = radical?;
    Some((coefficient, radical_expr, radicand))
}

enum NumericDenominatorTerm {
    Rational(BigRational),
    Radical {
        coefficient: BigRational,
        radicand: BigRational,
    },
}

fn numeric_denominator_term(expr: &Expr) -> Option<NumericDenominatorTerm> {
    if let Some(value) = expr.as_number() {
        return Some(NumericDenominatorTerm::Rational(value));
    }
    let (coefficient, _, radicand) = split_coefficient_and_sqrt(expr)?;
    Some(NumericDenominatorTerm::Radical {
        coefficient,
        radicand,
    })
}

impl NumericDenominatorTerm {
    fn square(&self) -> BigRational {
        match self {
            Self::Rational(value) => value.clone() * value.clone(),
            Self::Radical {
                coefficient,
                radicand,
            } => coefficient.clone() * coefficient.clone() * radicand.clone(),
        }
    }

    fn is_radical(&self) -> bool {
        matches!(self, Self::Radical { .. })
    }
}

fn conjugate_reciprocal(base: &Expr) -> Option<Expr> {
    let ExprKind::Add(terms) = &base.kind else {
        return None;
    };
    if terms.len() != 2 {
        return None;
    }
    let left = numeric_denominator_term(&terms[0])?;
    let right = numeric_denominator_term(&terms[1])?;
    if !left.is_radical() && !right.is_radical() {
        return None;
    }
    let denominator = left.square() - right.square();
    if denominator.is_zero() {
        return None;
    }
    let inverse = denominator.reciprocal().ok()?;
    let left_term = make_mul(vec![
        Expr::from_big_rational(inverse.clone()),
        terms[0].clone(),
    ]);
    let right_term = make_mul(vec![Expr::from_big_rational(-inverse), terms[1].clone()]);
    Some(make_add(vec![left_term, right_term]))
}

fn simplify_pow(base: Expr, exponent: Expr, ctx: &Context) -> Expr {
    if let ExprKind::Pow(inner_base, inner_exponent) = &base.kind {
        if inner_exponent.is_number() && exponent.is_number() {
            let outer_integer = exponent.as_number().is_some_and(|value| value.is_integer());
            let inner_integer = inner_exponent
                .as_number()
                .is_some_and(|value| value.is_integer());
            let positive_base = known_positive(inner_base, ctx);
            // (a^b)^c = a^(b*c) holds for all bases when b and c are
            // integers, and for positive bases with numeric exponents.
            // Without those conditions the rewrite is not valid: for
            // example (x^2)^(1/2) is abs(x) for real x, not x.
            if positive_base || (outer_integer && inner_integer) {
                let combined = make_mul(vec![(**inner_exponent).clone(), exponent.clone()]);
                return make_pow((**inner_base).clone(), combined);
            }
        }
    }
    if let ExprKind::Function(Function::Sqrt, args) = &base.kind {
        if let Some(arg) = args.first() {
            if matches!(exponent.as_integer(), Some(value) if value == &BigInt::from_i128(2))
                && (known_positive(arg, ctx) || is_nonnegative_number(arg))
            {
                return arg.clone();
            }
        }
    }
    if let Some(exp_int) = exponent.as_integer() {
        if !exp_int.is_negative() {
            if let ExprKind::Mul(factors) = &base.kind {
                if factors.iter().all(|factor| {
                    factor.as_number().is_some() || numeric_sqrt_radicand(factor).is_some()
                }) {
                    let powered = factors
                        .iter()
                        .map(|factor| simplify_pow(factor.clone(), exponent.clone(), ctx))
                        .collect();
                    return simplify_mul(powered, ctx);
                }
            }
        }
    }
    if let (Some(value), Some(exp_value)) = (base.as_number(), exponent.as_number()) {
        if !exp_value.is_integer() {
            if let Some(result) = try_exact_rational_power(&value, &exp_value) {
                return Expr::from_big_rational(result);
            }
        }
    }
    if matches!(exponent.as_integer(), Some(value) if *value == BigInt::from_i128(-1)) {
        if let Some((coefficient, radical, radicand)) = split_coefficient_and_sqrt(&base) {
            let denominator = coefficient * radicand;
            if let Ok(inverse) = denominator.reciprocal() {
                return make_mul(vec![Expr::from_big_rational(inverse), radical]);
            }
        }
        if let Some(rationalized) = conjugate_reciprocal(&base) {
            return rationalized;
        }
    }
    make_pow(base, exponent)
}

fn simplify_function(function: &Function, args: Vec<Expr>, ctx: &Context) -> Expr {
    if matches!(function, Function::Other(_)) {
        return Expr::function(function.clone(), args);
    }
    let Some(arg) = args.first().cloned() else {
        return Expr::function(function.clone(), args);
    };
    if args.len() != 1 {
        return Expr::function(function.clone(), args);
    }
    match function {
        Function::Sin => {
            if arg.is_zero() {
                return Expr::zero();
            }
            if let Some(positive) = strip_negative(&arg) {
                let inner = Expr::function(function.clone(), vec![positive]);
                return negate_expr(inner);
            }
        }
        Function::Cos => {
            if arg.is_zero() {
                return Expr::one();
            }
            if let Some(positive) = strip_negative(&arg) {
                return Expr::function(function.clone(), vec![positive]);
            }
        }
        Function::Tan => {
            if arg.is_zero() {
                return Expr::zero();
            }
            if let Some(positive) = strip_negative(&arg) {
                let inner = Expr::function(function.clone(), vec![positive]);
                return negate_expr(inner);
            }
        }
        Function::Exp => {
            if arg.is_zero() {
                return Expr::one();
            }
            if let ExprKind::Function(Function::Log, inner) = &arg.kind {
                if inner.len() == 1 && known_positive(&inner[0], ctx) {
                    return inner[0].clone();
                }
            }
        }
        Function::Log => {
            if arg.is_one() {
                return Expr::zero();
            }
            if let ExprKind::Function(Function::Exp, inner) = &arg.kind {
                if inner.len() == 1 && known_real(&inner[0], ctx) {
                    return inner[0].clone();
                }
            }
            if let ExprKind::Pow(base, exponent) = &arg.kind {
                if known_positive(base, ctx) && exponent.is_number() {
                    let log_base = Expr::function(function.clone(), vec![(**base).clone()]);
                    return make_mul(vec![(**exponent).clone(), log_base]);
                }
            }
            if let ExprKind::Mul(factors) = &arg.kind {
                if !factors.is_empty() && factors.iter().all(|f| known_positive(f, ctx)) {
                    let logs = factors
                        .iter()
                        .map(|factor| Expr::function(function.clone(), vec![factor.clone()]))
                        .collect();
                    return make_add(logs);
                }
            }
        }
        Function::Sqrt => {
            if let Some(value) = arg.as_number() {
                if let Some(root) = exact_sqrt(&value) {
                    return Expr::from_big_rational(root);
                }
                if let Some(simplified) = simplify_numeric_root(&value, 2) {
                    return simplified;
                }
            }
            if let ExprKind::Pow(base, exponent) = &arg.kind {
                if let Some(exp_int) = exponent.as_integer().and_then(|value| value.to_i128()) {
                    if exp_int > 0 && exp_int % 2 == 0 {
                        if let Some(half) = exp_int.checked_div(2) {
                            let inner = (**base).clone();
                            if let ExprKind::Symbol(symbol) = &inner.kind {
                                let assumptions = ctx.assumptions(symbol);
                                if assumptions.is_positive() {
                                    return make_pow(inner, Expr::integer(half));
                                }
                                if assumptions.is_negative() {
                                    let positive = negate_expr(inner);
                                    return make_pow(positive, Expr::integer(half));
                                }
                                if assumptions.is_real() {
                                    let absolute = Expr::function(Function::Abs, vec![inner]);
                                    return make_pow(absolute, Expr::integer(half));
                                }
                            }
                        }
                    }
                }
            }
        }
        Function::Abs => {
            if let Some(value) = arg.as_number() {
                let absolute = if value.numerator().is_negative() {
                    -value
                } else {
                    value
                };
                return Expr::from_big_rational(absolute);
            }
            if let Some(positive) = strip_negative(&arg) {
                return Expr::function(function.clone(), vec![positive]);
            }
            if matches!(arg.kind, ExprKind::Function(Function::Abs, _)) {
                return arg;
            }
            if let ExprKind::Symbol(symbol) = &arg.kind {
                let assumptions = ctx.assumptions(symbol);
                if assumptions.is_positive() {
                    return arg;
                }
                if assumptions.is_negative() {
                    return negate_expr(arg);
                }
            }
        }
        Function::Other(_) => {}
    }
    Expr::function(function.clone(), vec![arg])
}
