//! Reusable algebraic identity rules with recognition and application.

use crate::symbolic::eval::{exact_nth_root, exact_sqrt};
use crate::symbolic::expr::{Expr, ExprKind, make_add, make_mul, make_pow, negate_expr};

/// Identifier of a supported algebraic identity.
///
/// Each identity has a factored side and an expanded side. The rule can be
/// applied in the [`IdentityDirection::Expand`] direction or the
/// [`IdentityDirection::Factor`] direction.
///
/// # Examples
///
/// ```
/// use tusi::symbolic::IdentityId;
///
/// assert_eq!(IdentityId::SquareOfSum.name(), "square-of-sum");
/// assert_eq!(IdentityId::ALL.len(), 7);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum IdentityId {
    /// `(a + b)^2 = a^2 + 2*a*b + b^2`.
    SquareOfSum,
    /// `(a - b)^2 = a^2 - 2*a*b + b^2`.
    SquareOfDifference,
    /// `(a + b)*(a - b) = a^2 - b^2`.
    DifferenceOfSquares,
    /// `(a + b)^3 = a^3 + 3*a^2*b + 3*a*b^2 + b^3`.
    CubeOfSum,
    /// `(a - b)^3 = a^3 - 3*a^2*b + 3*a*b^2 - b^3`.
    CubeOfDifference,
    /// `(a + b)*(a^2 - a*b + b^2) = a^3 + b^3`.
    SumOfCubes,
    /// `(a - b)*(a^2 + a*b + b^2) = a^3 - b^3`.
    DifferenceOfCubes,
}

impl IdentityId {
    /// All supported identity identifiers.
    pub const ALL: [Self; 7] = [
        Self::SquareOfSum,
        Self::SquareOfDifference,
        Self::DifferenceOfSquares,
        Self::CubeOfSum,
        Self::CubeOfDifference,
        Self::SumOfCubes,
        Self::DifferenceOfCubes,
    ];

    /// Returns the stable kebab-case name.
    ///
    /// Cost: `O(1)`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::SquareOfSum => "square-of-sum",
            Self::SquareOfDifference => "square-of-difference",
            Self::DifferenceOfSquares => "difference-of-squares",
            Self::CubeOfSum => "cube-of-sum",
            Self::CubeOfDifference => "cube-of-difference",
            Self::SumOfCubes => "sum-of-cubes",
            Self::DifferenceOfCubes => "difference-of-cubes",
        }
    }

    /// Returns the mathematical statement in ASCII form.
    ///
    /// Cost: `O(1)`.
    pub const fn statement(self) -> &'static str {
        match self {
            Self::SquareOfSum => "(a + b)^2 = a^2 + 2*a*b + b^2",
            Self::SquareOfDifference => "(a - b)^2 = a^2 - 2*a*b + b^2",
            Self::DifferenceOfSquares => "(a + b)*(a - b) = a^2 - b^2",
            Self::CubeOfSum => "(a + b)^3 = a^3 + 3*a^2*b + 3*a*b^2 + b^3",
            Self::CubeOfDifference => "(a - b)^3 = a^3 - 3*a^2*b + 3*a*b^2 - b^3",
            Self::SumOfCubes => "(a + b)*(a^2 - a*b + b^2) = a^3 + b^3",
            Self::DifferenceOfCubes => "(a - b)*(a^2 + a*b + b^2) = a^3 - b^3",
        }
    }

    /// Creates a rule for this identity in the given direction.
    pub const fn rule(self, direction: IdentityDirection) -> IdentityRule {
        IdentityRule::new(self, direction)
    }
}

/// Direction in which an identity rule is applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IdentityDirection {
    /// Rewrite the factored side to the expanded side.
    Expand,
    /// Rewrite the expanded side to the factored side.
    Factor,
}

impl IdentityDirection {
    /// Returns the direction name.
    ///
    /// Cost: `O(1)`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Expand => "expand",
            Self::Factor => "factor",
        }
    }
}

/// A reusable rule pairing an identity with a rewrite direction.
///
/// A rule matches a whole expression; it does not search subexpressions.
/// Matching is exact on canonical expressions and does not use symbol
/// assumptions because the polynomial identities hold for all commuting
/// values. Outcomes are deterministic.
///
/// # Examples
///
/// ```
/// use tusi::symbolic::{Context, IdentityDirection, IdentityId};
///
/// let ctx = Context::new();
/// let rule = IdentityId::SquareOfSum.rule(IdentityDirection::Expand);
/// let expr = ctx.parse("(x + 1)^2").unwrap();
/// let matched = rule.recognize(&expr).unwrap();
/// assert_eq!(matched.identity(), IdentityId::SquareOfSum);
/// assert_eq!(matched.replacement().to_string(), "1 + 2*x + x^2");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct IdentityRule {
    identity: IdentityId,
    direction: IdentityDirection,
}

impl IdentityRule {
    /// Creates a rule for an identity and direction.
    pub const fn new(identity: IdentityId, direction: IdentityDirection) -> Self {
        Self {
            identity,
            direction,
        }
    }

    /// Returns the identity identifier.
    ///
    /// Cost: `O(1)`.
    pub const fn identity(self) -> IdentityId {
        self.identity
    }

    /// Returns the rewrite direction.
    ///
    /// Cost: `O(1)`.
    pub const fn direction(self) -> IdentityDirection {
        self.direction
    }

    /// Tries to match the whole expression and build a replacement.
    ///
    /// Returns `None` when the expression does not match this rule.
    pub fn recognize(self, expr: &Expr) -> Option<IdentityMatch> {
        let replacement = match (self.direction, self.identity) {
            (IdentityDirection::Expand, IdentityId::SquareOfSum) => {
                recognize_square_expand(expr, false)
            }
            (IdentityDirection::Expand, IdentityId::SquareOfDifference) => {
                recognize_square_expand(expr, true)
            }
            (IdentityDirection::Expand, IdentityId::DifferenceOfSquares) => {
                recognize_difference_of_squares_expand(expr)
            }
            (IdentityDirection::Expand, IdentityId::CubeOfSum) => {
                recognize_cube_expand(expr, false)
            }
            (IdentityDirection::Expand, IdentityId::CubeOfDifference) => {
                recognize_cube_expand(expr, true)
            }
            (IdentityDirection::Expand, IdentityId::SumOfCubes) => {
                recognize_sum_or_difference_of_cubes_expand(expr, false)
            }
            (IdentityDirection::Expand, IdentityId::DifferenceOfCubes) => {
                recognize_sum_or_difference_of_cubes_expand(expr, true)
            }
            (IdentityDirection::Factor, IdentityId::SquareOfSum) => {
                recognize_square_factor(expr, false)
            }
            (IdentityDirection::Factor, IdentityId::SquareOfDifference) => {
                recognize_square_factor(expr, true)
            }
            (IdentityDirection::Factor, IdentityId::DifferenceOfSquares) => {
                recognize_difference_of_squares_factor(expr)
            }
            (IdentityDirection::Factor, IdentityId::CubeOfSum) => {
                recognize_cube_factor(expr, false)
            }
            (IdentityDirection::Factor, IdentityId::CubeOfDifference) => {
                recognize_cube_factor(expr, true)
            }
            (IdentityDirection::Factor, IdentityId::SumOfCubes) => {
                recognize_sum_or_difference_of_cubes_factor(expr, false)
            }
            (IdentityDirection::Factor, IdentityId::DifferenceOfCubes) => {
                recognize_sum_or_difference_of_cubes_factor(expr, true)
            }
        }?;
        Some(IdentityMatch {
            identity: self.identity,
            direction: self.direction,
            input: expr.clone(),
            replacement,
        })
    }

    /// Applies the rule to a matching whole expression.
    pub fn apply(self, expr: &Expr) -> Option<Expr> {
        self.recognize(expr).map(|matched| matched.replacement)
    }

    /// Applies the rule bottom-up across subexpressions and repeats until
    /// stable or `max_passes` is reached.
    ///
    /// The rule is applied after its children are rewritten. This can factor
    /// nested forms such as `x^4 - y^4` or expand every matching subexpression
    /// in one call. The result is deterministic and bounded by `max_passes`.
    ///
    /// # Examples
    ///
    /// ```
    /// use tusi::symbolic::{Context, IdentityDirection, IdentityId};
    ///
    /// let ctx = Context::new();
    /// let expr = ctx.parse("x^4 - 1").unwrap();
    /// let rewritten = IdentityId::DifferenceOfSquares
    ///     .rule(IdentityDirection::Factor)
    ///     .rewrite(&expr, 8);
    /// assert_eq!(ctx.expand(&rewritten).unwrap(), expr);
    /// assert_ne!(rewritten, expr);
    /// ```
    pub fn rewrite(self, expr: &Expr, max_passes: usize) -> Expr {
        let mut current = expr.clone();
        for _ in 0..max_passes {
            let next = rewrite_node(&current, self);
            if next == current {
                break;
            }
            current = next;
        }
        current
    }
}

fn rewrite_node(expr: &Expr, rule: IdentityRule) -> Expr {
    let rebuilt = match &expr.kind {
        ExprKind::Integer(_) | ExprKind::Rational(_) | ExprKind::Symbol(_) => expr.clone(),
        ExprKind::Add(terms) => {
            make_add(terms.iter().map(|term| rewrite_node(term, rule)).collect())
        }
        ExprKind::Mul(factors) => make_mul(
            factors
                .iter()
                .map(|factor| rewrite_node(factor, rule))
                .collect(),
        ),
        ExprKind::Pow(base, exponent) => {
            make_pow(rewrite_node(base, rule), rewrite_node(exponent, rule))
        }
        ExprKind::Root { radicand, index } => Expr::root(rewrite_node(radicand, rule), *index),
        ExprKind::Function(function, args) => Expr::function(
            function.clone(),
            args.iter().map(|arg| rewrite_node(arg, rule)).collect(),
        ),
    };
    rule.apply(&rebuilt).unwrap_or(rebuilt)
}

/// One successful identity recognition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityMatch {
    identity: IdentityId,
    direction: IdentityDirection,
    input: Expr,
    replacement: Expr,
}

impl IdentityMatch {
    /// Returns the matched identity.
    pub fn identity(&self) -> IdentityId {
        self.identity
    }

    /// Returns the rewrite direction.
    pub fn direction(&self) -> IdentityDirection {
        self.direction
    }

    /// Returns the matched input expression.
    pub fn input(&self) -> &Expr {
        &self.input
    }

    /// Returns the replacement expression.
    pub fn replacement(&self) -> &Expr {
        &self.replacement
    }

    /// Consumes the match and returns the replacement expression.
    pub fn into_replacement(self) -> Expr {
        self.replacement
    }
}

/// Tries every supported identity in both directions on the whole expression.
pub(crate) fn recognize_all(expr: &Expr) -> Vec<IdentityMatch> {
    let mut matches = Vec::new();
    for identity in IdentityId::ALL {
        for direction in [IdentityDirection::Expand, IdentityDirection::Factor] {
            if let Some(matched) = identity.rule(direction).recognize(expr) {
                matches.push(matched);
            }
        }
    }
    matches
}

fn pow2(expr: Expr) -> Expr {
    make_pow(expr, Expr::integer(2))
}

fn pow3(expr: Expr) -> Expr {
    make_pow(expr, Expr::integer(3))
}

fn square_sum(a: &Expr, b: &Expr) -> Expr {
    make_add(vec![
        pow2(a.clone()),
        make_mul(vec![Expr::integer(2), a.clone(), b.clone()]),
        pow2(b.clone()),
    ])
}

fn square_difference(a: &Expr, b: &Expr) -> Expr {
    make_add(vec![
        pow2(a.clone()),
        make_mul(vec![Expr::integer(-2), a.clone(), b.clone()]),
        pow2(b.clone()),
    ])
}

fn cube_sum(a: &Expr, b: &Expr) -> Expr {
    make_add(vec![
        pow3(a.clone()),
        make_mul(vec![Expr::integer(3), pow2(a.clone()), b.clone()]),
        make_mul(vec![Expr::integer(3), a.clone(), pow2(b.clone())]),
        pow3(b.clone()),
    ])
}

fn cube_difference(a: &Expr, b: &Expr) -> Expr {
    make_add(vec![
        pow3(a.clone()),
        make_mul(vec![Expr::integer(-3), pow2(a.clone()), b.clone()]),
        make_mul(vec![Expr::integer(3), a.clone(), pow2(b.clone())]),
        negate_expr(pow3(b.clone())),
    ])
}

fn difference_of_squares_factored(a: &Expr, b: &Expr) -> Expr {
    make_mul(vec![
        make_add(vec![a.clone(), negate_expr(b.clone())]),
        make_add(vec![a.clone(), b.clone()]),
    ])
}

fn sum_of_cubes_quadratic(a: &Expr, b: &Expr, difference: bool) -> Expr {
    let cross = make_mul(vec![a.clone(), b.clone()]);
    if difference {
        make_add(vec![pow2(a.clone()), cross, pow2(b.clone())])
    } else {
        make_add(vec![pow2(a.clone()), negate_expr(cross), pow2(b.clone())])
    }
}

fn sum_or_difference_of_cubes_factored(a: &Expr, b: &Expr, difference: bool) -> Expr {
    let linear = if difference {
        make_add(vec![a.clone(), negate_expr(b.clone())])
    } else {
        make_add(vec![a.clone(), b.clone()])
    };
    make_mul(vec![linear, sum_of_cubes_quadratic(a, b, difference)])
}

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

fn split_sign(expr: &Expr) -> (bool, Expr) {
    match strip_negative(expr) {
        Some(magnitude) => (true, magnitude),
        None => (false, expr.clone()),
    }
}

fn two_terms(expr: &Expr) -> Option<(Expr, Expr)> {
    let ExprKind::Add(terms) = &expr.kind else {
        return None;
    };
    if terms.len() != 2 {
        return None;
    }
    Some((terms[0].clone(), terms[1].clone()))
}

fn as_perfect_square(expr: &Expr) -> Option<Expr> {
    if strip_negative(expr).is_some() {
        return None;
    }
    match &expr.kind {
        ExprKind::Integer(_) | ExprKind::Rational(_) => {
            let value = expr.as_number()?;
            if value.numerator().is_negative() {
                return None;
            }
            let root = exact_sqrt(&value)?;
            Some(Expr::from_big_rational(root))
        }
        ExprKind::Pow(base, exponent) => {
            let exponent = exponent.as_integer()?.to_i128()?;
            if exponent > 0 && exponent % 2 == 0 {
                Some(make_pow((**base).clone(), Expr::integer(exponent / 2)))
            } else {
                None
            }
        }
        ExprKind::Mul(factors) => {
            if factors.is_empty() {
                return None;
            }
            let mut roots = Vec::with_capacity(factors.len());
            for factor in factors {
                roots.push(as_perfect_square(factor)?);
            }
            Some(make_mul(roots))
        }
        _ => None,
    }
}

fn signed_perfect_cube(expr: &Expr) -> Option<Expr> {
    if let Some(magnitude) = strip_negative(expr) {
        return signed_perfect_cube(&magnitude).map(negate_expr);
    }
    match &expr.kind {
        ExprKind::Integer(_) | ExprKind::Rational(_) => {
            let value = expr.as_number()?;
            let root = exact_nth_root(&value, 3)?;
            Some(Expr::from_big_rational(root))
        }
        ExprKind::Pow(base, exponent) => {
            let exponent = exponent.as_integer()?.to_i128()?;
            if exponent > 0 && exponent % 3 == 0 {
                Some(make_pow((**base).clone(), Expr::integer(exponent / 3)))
            } else {
                None
            }
        }
        ExprKind::Mul(factors) => {
            if factors.is_empty() {
                return None;
            }
            let mut roots = Vec::with_capacity(factors.len());
            for factor in factors {
                roots.push(signed_perfect_cube(factor)?);
            }
            Some(make_mul(roots))
        }
        _ => None,
    }
}

fn recognize_square_expand(expr: &Expr, want_difference: bool) -> Option<Expr> {
    let ExprKind::Pow(base, exponent) = &expr.kind else {
        return None;
    };
    if exponent.as_integer()?.to_i128()? != 2 {
        return None;
    }
    let (term_a, term_b) = two_terms(base)?;
    let (negative_a, magnitude_a) = split_sign(&term_a);
    let (negative_b, magnitude_b) = split_sign(&term_b);
    let (a, b, difference) = match (negative_a, negative_b) {
        (false, false) => (magnitude_a, magnitude_b, false),
        (true, true) => (magnitude_a, magnitude_b, false),
        (false, true) | (true, false) => {
            let (positive, negative) = if negative_a {
                (magnitude_b, magnitude_a)
            } else {
                (magnitude_a, magnitude_b)
            };
            (positive, negative, true)
        }
    };
    if difference != want_difference {
        return None;
    }
    Some(if difference {
        square_difference(&a, &b)
    } else {
        square_sum(&a, &b)
    })
}

fn recognize_cube_expand(expr: &Expr, want_difference: bool) -> Option<Expr> {
    let ExprKind::Pow(base, exponent) = &expr.kind else {
        return None;
    };
    if exponent.as_integer()?.to_i128()? != 3 {
        return None;
    }
    let (term_a, term_b) = two_terms(base)?;
    let (negative_a, magnitude_a) = split_sign(&term_a);
    let (negative_b, magnitude_b) = split_sign(&term_b);
    let (a, b, difference) = match (negative_a, negative_b) {
        (false, false) => (magnitude_a, magnitude_b, false),
        (true, true) => (term_a, term_b, false),
        (false, true) | (true, false) => {
            let (positive, negative) = if negative_a {
                (magnitude_b, magnitude_a)
            } else {
                (magnitude_a, magnitude_b)
            };
            (positive, negative, true)
        }
    };
    if difference != want_difference {
        return None;
    }
    Some(if difference {
        cube_difference(&a, &b)
    } else {
        cube_sum(&a, &b)
    })
}

fn classify_add2(expr: &Expr) -> Option<(Expr, Expr, bool)> {
    let (term_a, term_b) = two_terms(expr)?;
    let (negative_a, magnitude_a) = split_sign(&term_a);
    let (negative_b, magnitude_b) = split_sign(&term_b);
    match (negative_a, negative_b) {
        (false, false) => Some((magnitude_a, magnitude_b, false)),
        (false, true) => Some((magnitude_a, magnitude_b, true)),
        (true, false) => Some((magnitude_b, magnitude_a, true)),
        (true, true) => None,
    }
}

fn recognize_difference_of_squares_expand(expr: &Expr) -> Option<Expr> {
    let ExprKind::Mul(factors) = &expr.kind else {
        return None;
    };
    if factors.len() != 2 {
        return None;
    }
    let first = classify_add2(&factors[0])?;
    let second = classify_add2(&factors[1])?;
    let ((sum_a, sum_b, sum_diff), (other_a, other_b, other_diff)) = if !first.2 && second.2 {
        (first, second)
    } else if first.2 && !second.2 {
        (second, first)
    } else {
        return None;
    };
    let (a, b) = if other_a == sum_a && other_b == sum_b {
        (sum_a, sum_b)
    } else if other_a == sum_b && other_b == sum_a {
        (sum_b, sum_a)
    } else {
        return None;
    };
    debug_assert!(!sum_diff && other_diff);
    Some(make_add(vec![pow2(a.clone()), negate_expr(pow2(b))]))
}

fn recognize_sum_or_difference_of_cubes_expand(expr: &Expr, want_difference: bool) -> Option<Expr> {
    let ExprKind::Mul(factors) = &expr.kind else {
        return None;
    };
    if factors.len() != 2 {
        return None;
    }
    for index in 0..2 {
        let linear = &factors[index];
        let quadratic = &factors[1 - index];
        let Some((a, b, difference)) = classify_add2(linear) else {
            continue;
        };
        if difference != want_difference {
            continue;
        }
        let expected_quadratic = sum_of_cubes_quadratic(&a, &b, difference);
        if quadratic != &expected_quadratic {
            continue;
        }
        return Some(if difference {
            make_add(vec![pow3(a), negate_expr(pow3(b))])
        } else {
            make_add(vec![pow3(a), pow3(b)])
        });
    }
    None
}

fn recognize_square_factor(expr: &Expr, want_difference: bool) -> Option<Expr> {
    let ExprKind::Add(terms) = &expr.kind else {
        return None;
    };
    if terms.len() != 3 {
        return None;
    }
    for first in 0..3 {
        for second in 0..3 {
            if first == second {
                continue;
            }
            let third = 3 - first - second;
            let Some(a) = as_perfect_square(&terms[first]) else {
                continue;
            };
            let Some(b) = as_perfect_square(&terms[second]) else {
                continue;
            };
            let middle = make_mul(vec![Expr::integer(2), a.clone(), b.clone()]);
            if !want_difference && terms[third] == middle {
                return Some(make_pow(make_add(vec![a, b]), Expr::integer(2)));
            }
            if want_difference {
                let negative_middle = negate_expr(middle);
                if terms[third] == negative_middle {
                    let base = make_add(vec![a, negate_expr(b)]);
                    return Some(make_pow(base, Expr::integer(2)));
                }
            }
        }
    }
    None
}

fn base_is_difference(base: &Expr) -> bool {
    let Some((term_a, term_b)) = two_terms(base) else {
        return false;
    };
    split_sign(&term_a).0 != split_sign(&term_b).0
}

fn recognize_cube_factor(expr: &Expr, want_difference: bool) -> Option<Expr> {
    let ExprKind::Add(terms) = &expr.kind else {
        return None;
    };
    if terms.len() != 4 {
        return None;
    }
    for first in 0..4 {
        for second in 0..4 {
            if first == second {
                continue;
            }
            let Some(a) = signed_perfect_cube(&terms[first]) else {
                continue;
            };
            let Some(b) = signed_perfect_cube(&terms[second]) else {
                continue;
            };
            let remaining: Vec<usize> = (0..4)
                .filter(|index| *index != first && *index != second)
                .collect();
            let expected_one = make_mul(vec![Expr::integer(3), pow2(a.clone()), b.clone()]);
            let expected_two = make_mul(vec![Expr::integer(3), a.clone(), pow2(b.clone())]);
            let left = &terms[remaining[0]];
            let right = &terms[remaining[1]];
            let matched = (left == &expected_one && right == &expected_two)
                || (left == &expected_two && right == &expected_one);
            if !matched {
                continue;
            }
            let base = make_add(vec![a, b]);
            if base_is_difference(&base) == want_difference {
                return Some(make_pow(base, Expr::integer(3)));
            }
        }
    }
    None
}

fn recognize_difference_of_squares_factor(expr: &Expr) -> Option<Expr> {
    let (term_a, term_b) = two_terms(expr)?;
    let (negative_a, magnitude_a) = split_sign(&term_a);
    let (negative_b, magnitude_b) = split_sign(&term_b);
    if negative_a == negative_b {
        return None;
    }
    let (positive, negative) = if negative_a {
        (magnitude_b, magnitude_a)
    } else {
        (magnitude_a, magnitude_b)
    };
    let a = as_perfect_square(&positive)?;
    let b = as_perfect_square(&negative)?;
    Some(difference_of_squares_factored(&a, &b))
}

fn recognize_sum_or_difference_of_cubes_factor(expr: &Expr, want_difference: bool) -> Option<Expr> {
    let (term_a, term_b) = two_terms(expr)?;
    let (negative_a, magnitude_a) = split_sign(&term_a);
    let (negative_b, magnitude_b) = split_sign(&term_b);
    match (negative_a, negative_b) {
        (false, false) if !want_difference => {
            let a = signed_perfect_cube(&magnitude_a)?;
            let b = signed_perfect_cube(&magnitude_b)?;
            Some(sum_or_difference_of_cubes_factored(&a, &b, false))
        }
        (false, true) | (true, false) if want_difference => {
            let (positive, negative) = if negative_a {
                (magnitude_b, magnitude_a)
            } else {
                (magnitude_a, magnitude_b)
            };
            let a = signed_perfect_cube(&positive)?;
            let b = signed_perfect_cube(&negative)?;
            Some(sum_or_difference_of_cubes_factored(&a, &b, true))
        }
        _ => None,
    }
}
