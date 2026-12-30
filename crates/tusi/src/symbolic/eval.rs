//! Exact and interval-bounded approximate evaluation of symbolic expressions.

use std::collections::BTreeMap;

use crate::numeric::{DisplayPolicy, ErrorBound, Float, FormattedNumber};
use crate::symbolic::expr::{Expr, ExprKind, Function, MAX_ROOT_INDEX, Symbol};
use crate::{BigInt, BigRational, MathError, Zero};

/// A value produced by evaluating a symbolic expression.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// An exact rational value.
    Exact(BigRational),
    /// An approximate value with a conservative absolute error bound.
    Approximate {
        /// The approximate value.
        value: Float,
        /// Upper bound on the absolute error of `value`.
        bound: ErrorBound,
    },
}

impl Value {
    /// Returns the exact value when this value is exact.
    pub fn exact(&self) -> Option<&BigRational> {
        match self {
            Self::Exact(value) => Some(value),
            Self::Approximate { .. } => None,
        }
    }

    /// Returns the approximate value and its error bound when approximate.
    pub fn approximate(&self) -> Option<(Float, ErrorBound)> {
        match self {
            Self::Exact(_) => None,
            Self::Approximate { value, bound } => Some((*value, *bound)),
        }
    }

    /// Formats this value with the given display policy.
    ///
    /// Exact values use exact decimal rounding of the rational value.
    /// Approximate values are formatted from their binary64 value and
    /// always report `exact = false`.
    pub fn format(&self, policy: &DisplayPolicy) -> FormattedNumber {
        match self {
            Self::Exact(value) => policy.format_rational(value),
            Self::Approximate { value, .. } => policy.format_float(*value),
        }
    }

    /// Returns `true` when this value is exact.
    pub fn is_exact(&self) -> bool {
        matches!(self, Self::Exact(_))
    }
}

/// Values assigned to symbols for evaluation.
///
/// # Examples
///
/// ```
/// use tusi::symbolic::{Assignment, Context, Symbol, Value};
/// use tusi::BigRational;
///
/// let ctx = Context::new();
/// let x = Symbol::new("x").unwrap();
/// let expr = ctx.parse("x^2 + 1").unwrap();
/// let assignment = Assignment::new().with_exact(x, BigRational::from_integer(3));
/// assert_eq!(ctx.eval(&expr, &assignment).unwrap(), Value::Exact(BigRational::from_integer(10)));
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Assignment {
    values: BTreeMap<Symbol, Value>,
}

impl Assignment {
    /// Creates an empty assignment.
    pub fn new() -> Self {
        Self {
            values: BTreeMap::new(),
        }
    }

    /// Inserts a value for a symbol.
    pub fn insert(&mut self, symbol: Symbol, value: Value) -> Option<Value> {
        self.values.insert(symbol, value)
    }

    /// Inserts a value for a symbol and returns the assignment.
    pub fn with(mut self, symbol: Symbol, value: Value) -> Self {
        self.values.insert(symbol, value);
        self
    }

    /// Inserts an exact rational value and returns the assignment.
    pub fn with_exact(mut self, symbol: Symbol, value: BigRational) -> Self {
        self.values.insert(symbol, Value::Exact(value));
        self
    }

    /// Inserts an approximate value with zero initial error bound.
    pub fn with_approx(mut self, symbol: Symbol, value: Float) -> Self {
        self.values.insert(
            symbol,
            Value::Approximate {
                value,
                bound: ErrorBound::ZERO,
            },
        );
        self
    }

    /// Returns the assigned value of a symbol.
    pub fn get(&self, symbol: &Symbol) -> Option<&Value> {
        self.values.get(symbol)
    }

    /// Returns `true` when the assignment has a value for `symbol`.
    pub fn contains(&self, symbol: &Symbol) -> bool {
        self.values.contains_key(symbol)
    }

    /// Returns the number of assigned symbols.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Returns `true` when no symbol is assigned.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub(crate) fn all_exact(&self) -> bool {
        self.values
            .values()
            .all(|value| matches!(value, Value::Exact(_)))
    }
}

const MAX_EXACT_EXPONENT: u128 = 4096;

/// Computes the floor of the `index`-th root of a positive `BigInt`.
fn integer_nth_root_floor(value: &BigInt, index: u32) -> BigInt {
    debug_assert!(index >= 2);
    if value.is_zero() || value == &BigInt::ONE {
        return value.clone();
    }
    let bits = value.bit_length();
    let shift = bits.div_ceil(index as usize);
    let mut estimate = BigInt::from_i128(2).pow(shift as u32);
    let index_big = BigInt::from_i128(index as i128);
    let index_minus_one = index_big.clone() - BigInt::ONE;
    loop {
        let denominator = estimate.pow(index - 1);
        let quotient = value.clone() / denominator;
        let next = (estimate.clone() * index_minus_one.clone() + quotient) / index_big.clone();
        if next >= estimate {
            return estimate;
        }
        estimate = next;
    }
}

/// Returns the exact `index`-th root of a rational when it exists.
///
/// Even roots of negative values have no real result and return `None`.
pub(crate) fn exact_nth_root(value: &BigRational, index: u32) -> Option<BigRational> {
    if index < 2 {
        return None;
    }
    if value.is_zero() {
        return Some(BigRational::ZERO);
    }
    let negative = value.numerator().is_negative();
    if negative && index % 2 == 0 {
        return None;
    }
    let numerator = value.numerator().abs();
    let numerator_root = integer_nth_root_floor(&numerator, index);
    if numerator_root.pow(index) != numerator {
        return None;
    }
    let denominator = value.denominator().clone();
    let denominator_root = integer_nth_root_floor(&denominator, index);
    if denominator_root.pow(index) != denominator {
        return None;
    }
    let signed = if negative {
        -numerator_root
    } else {
        numerator_root
    };
    BigRational::new(signed, denominator_root).ok()
}

/// Returns the exact square root of a non-negative rational when it exists.
pub(crate) fn exact_sqrt(value: &BigRational) -> Option<BigRational> {
    exact_nth_root(value, 2)
}

pub(crate) fn eval_exact(expr: &Expr, assignment: &Assignment) -> Result<BigRational, MathError> {
    match &expr.kind {
        ExprKind::Integer(n) => Ok(BigRational::from_big_integer(n.clone())),
        ExprKind::Rational(r) => Ok(r.clone()),
        ExprKind::Symbol(symbol) => match assignment.get(symbol) {
            Some(Value::Exact(value)) => Ok(value.clone()),
            Some(Value::Approximate { .. }) => Err(MathError::Domain {
                operation: "Context::eval_exact",
                detail: "approximate value assigned to symbol",
            }),
            None => Err(MathError::Domain {
                operation: "Context::eval_exact",
                detail: "symbol has no assigned value",
            }),
        },
        ExprKind::Add(terms) => {
            let mut acc = BigRational::ZERO;
            for term in terms {
                acc = acc + eval_exact(term, assignment)?;
            }
            Ok(acc)
        }
        ExprKind::Mul(factors) => {
            let mut acc = BigRational::ONE;
            for factor in factors {
                acc = acc * eval_exact(factor, assignment)?;
            }
            Ok(acc)
        }
        ExprKind::Pow(base, exponent) => {
            let base_value = eval_exact(base, assignment)?;
            let exponent_value = eval_exact(exponent, assignment)?;
            rational_pow(&base_value, &exponent_value)
        }
        ExprKind::Root { radicand, index } => {
            let value = eval_exact(radicand, assignment)?;
            if value.numerator().is_negative() && index % 2 == 0 {
                return Err(MathError::Domain {
                    operation: "Context::eval_exact",
                    detail: "even root of a negative value",
                });
            }
            exact_nth_root(&value, *index).ok_or(MathError::Unsupported {
                operation: "Context::eval_exact",
            })
        }
        ExprKind::Function(function, args) => eval_exact_function(function, args, assignment),
    }
}

fn integer_power(base: &BigRational, exponent: i128) -> Result<BigRational, MathError> {
    let magnitude = exponent.unsigned_abs() as u32;
    let (num, den) = if exponent >= 0 {
        (
            base.numerator().pow(magnitude),
            base.denominator().pow(magnitude),
        )
    } else {
        (
            base.denominator().pow(magnitude),
            base.numerator().pow(magnitude),
        )
    };
    BigRational::new(num, den).map_err(|_| MathError::DivisionByZero)
}

fn rational_pow(base: &BigRational, exponent: &BigRational) -> Result<BigRational, MathError> {
    if base.is_zero() {
        if exponent.is_zero() {
            return Ok(BigRational::ONE);
        }
        if exponent.numerator().is_negative() {
            return Err(MathError::DivisionByZero);
        }
        return Ok(BigRational::ZERO);
    }
    if exponent.is_integer() {
        let Some(e) = exponent.numerator().to_i128() else {
            return Err(MathError::Overflow);
        };
        if e.unsigned_abs() > MAX_EXACT_EXPONENT {
            return Err(MathError::Unsupported {
                operation: "Context::eval_exact",
            });
        }
        return integer_power(base, e);
    }
    let Some(denominator) = exponent.denominator().to_i128() else {
        return Err(MathError::Unsupported {
            operation: "Context::eval_exact",
        });
    };
    let Ok(index) = u32::try_from(denominator) else {
        return Err(MathError::Unsupported {
            operation: "Context::eval_exact",
        });
    };
    if !(2..=MAX_ROOT_INDEX).contains(&index) {
        return Err(MathError::Unsupported {
            operation: "Context::eval_exact",
        });
    }
    let Some(power) = exponent.numerator().to_i128() else {
        return Err(MathError::Overflow);
    };
    if power.unsigned_abs() > MAX_EXACT_EXPONENT {
        return Err(MathError::Unsupported {
            operation: "Context::eval_exact",
        });
    }
    if base.numerator().is_negative() && index % 2 == 0 {
        return Err(MathError::Domain {
            operation: "Context::eval_exact",
            detail: "even root of a negative base",
        });
    }
    let root = exact_nth_root(base, index).ok_or(MathError::Unsupported {
        operation: "Context::eval_exact",
    })?;
    integer_power(&root, power)
}

/// Returns the exact value of a rational power when it exists.
pub(crate) fn try_exact_rational_power(
    base: &BigRational,
    exponent: &BigRational,
) -> Option<BigRational> {
    rational_pow(base, exponent).ok()
}

fn eval_exact_function(
    function: &Function,
    args: &[Expr],
    assignment: &Assignment,
) -> Result<BigRational, MathError> {
    if function.is_builtin() && args.len() != 1 {
        return Err(MathError::Domain {
            operation: "Context::eval_exact",
            detail: "built-in function expects one argument",
        });
    }
    if args.is_empty() {
        return Err(MathError::Domain {
            operation: "Context::eval_exact",
            detail: "function expects arguments",
        });
    }
    if matches!(function, Function::Other(_)) {
        return Err(MathError::Unsupported {
            operation: "Context::eval_exact",
        });
    }
    let arg = eval_exact(&args[0], assignment)?;
    match function {
        Function::Abs => Ok(if arg.numerator().is_negative() {
            -arg
        } else {
            arg
        }),
        Function::Sqrt => {
            if arg.numerator().is_negative() {
                return Err(MathError::Domain {
                    operation: "Context::eval_exact",
                    detail: "square root of a negative value",
                });
            }
            exact_nth_root(&arg, 2).ok_or(MathError::Unsupported {
                operation: "Context::eval_exact",
            })
        }
        Function::Exp => {
            if arg.is_zero() {
                Ok(BigRational::ONE)
            } else {
                Err(MathError::Unsupported {
                    operation: "Context::eval_exact",
                })
            }
        }
        Function::Log => {
            if arg == BigRational::ONE {
                Ok(BigRational::ZERO)
            } else {
                Err(MathError::Unsupported {
                    operation: "Context::eval_exact",
                })
            }
        }
        Function::Sin | Function::Tan => {
            if arg.is_zero() {
                Ok(BigRational::ZERO)
            } else {
                Err(MathError::Unsupported {
                    operation: "Context::eval_exact",
                })
            }
        }
        Function::Cos => {
            if arg.is_zero() {
                Ok(BigRational::ONE)
            } else {
                Err(MathError::Unsupported {
                    operation: "Context::eval_exact",
                })
            }
        }
        Function::Other(_) => unreachable!(),
    }
}

type Approx = (Float, ErrorBound);

pub(crate) fn eval_approx(expr: &Expr, assignment: &Assignment) -> Result<Approx, MathError> {
    match &expr.kind {
        ExprKind::Integer(n) => rational_to_approx(&BigRational::from_big_integer(n.clone())),
        ExprKind::Rational(r) => rational_to_approx(r),
        ExprKind::Symbol(symbol) => match assignment.get(symbol) {
            Some(Value::Exact(value)) => rational_to_approx(value),
            Some(Value::Approximate { value, bound }) => Ok((*value, *bound)),
            None => Err(MathError::Domain {
                operation: "Context::eval_approx",
                detail: "symbol has no assigned value",
            }),
        },
        ExprKind::Add(terms) => {
            let mut acc = (Float::ZERO, ErrorBound::ZERO);
            for term in terms {
                acc = add_approx(acc, eval_approx(term, assignment)?)?;
            }
            Ok(acc)
        }
        ExprKind::Mul(factors) => {
            let mut acc = (Float::ONE, ErrorBound::ZERO);
            for factor in factors {
                acc = mul_approx(acc, eval_approx(factor, assignment)?)?;
            }
            Ok(acc)
        }
        ExprKind::Pow(base, exponent) => {
            let base_approx = eval_approx(base, assignment)?;
            let exponent_value =
                eval_exact(exponent, assignment).map_err(|_| MathError::Unsupported {
                    operation: "Context::eval_approx",
                })?;
            let Some(e) = exponent_value.numerator().to_i128() else {
                return Err(MathError::Overflow);
            };
            if exponent_value.is_integer() {
                if e.unsigned_abs() > MAX_EXACT_EXPONENT {
                    return Err(MathError::Unsupported {
                        operation: "Context::eval_approx",
                    });
                }
                return pow_approx(base_approx, e < 0, e.unsigned_abs() as u32);
            }
            approx_rational_pow(base_approx, &exponent_value)
        }
        ExprKind::Root { radicand, index } => {
            let input = eval_approx(radicand, assignment)?;
            approx_nth_root(input, *index)
        }
        ExprKind::Function(function, args) => eval_approx_function(function, args, assignment),
    }
}

fn bigint_to_f64(value: &BigInt) -> Result<f64, MathError> {
    if let Some(small) = value.to_i128() {
        return Ok(small as f64);
    }
    match value.to_string().parse::<f64>() {
        Ok(converted) if converted.is_finite() => Ok(converted),
        _ => Err(MathError::Overflow),
    }
}

fn rational_to_approx(value: &BigRational) -> Result<Approx, MathError> {
    let num = bigint_to_f64(value.numerator())?;
    let den = bigint_to_f64(value.denominator())?;
    if den == 0.0 {
        return Err(MathError::Overflow);
    }
    let raw = num / den;
    let float = finite_float(raw)?;
    let magnitude = float.to_f64().abs();
    let amount = magnitude * 8.0 * f64::EPSILON + f64::MIN_POSITIVE;
    if !amount.is_finite() {
        return Err(MathError::Overflow);
    }
    Ok((float, ErrorBound::new(amount)?))
}

fn finite_float(raw: f64) -> Result<Float, MathError> {
    if raw.is_nan() {
        return Err(MathError::Domain {
            operation: "Context::eval_approx",
            detail: "result is not a number",
        });
    }
    if !raw.is_finite() {
        return Err(MathError::Overflow);
    }
    Float::new(raw)
}

fn rounding_bound(value: Float) -> Result<ErrorBound, MathError> {
    let magnitude = value.to_f64().abs();
    if magnitude == 0.0 {
        return Ok(ErrorBound::ZERO);
    }
    let amount = magnitude * 8.0 * f64::EPSILON + f64::MIN_POSITIVE;
    if !amount.is_finite() {
        return Err(MathError::Overflow);
    }
    ErrorBound::new(amount)
}

fn with_rounding(bound: ErrorBound, value: Float) -> Result<ErrorBound, MathError> {
    bound.checked_add(rounding_bound(value)?)
}

fn add_approx(left: Approx, right: Approx) -> Result<Approx, MathError> {
    let value = left.0.checked_add(right.0)?;
    let bound = left.1.checked_add(right.1)?;
    let bound = with_rounding(bound, value)?;
    Ok((value, bound))
}

fn mul_approx(left: Approx, right: Approx) -> Result<Approx, MathError> {
    let value = left.0.checked_mul(right.0)?;
    let term1 = left.1.checked_mul_scalar(right.0.to_f64().abs())?;
    let term2 = right.1.checked_mul_scalar(left.0.to_f64().abs())?;
    let term3 = left.1.checked_mul_scalar(right.1.absolute())?;
    let bound = term1.checked_add(term2)?.checked_add(term3)?;
    let bound = with_rounding(bound, value)?;
    Ok((value, bound))
}

fn pow_approx(base: Approx, negative: bool, mut exponent: u32) -> Result<Approx, MathError> {
    let base = if negative {
        if base.0.is_zero() {
            return Err(MathError::DivisionByZero);
        }
        let inverse = Float::ONE.checked_div(base.0)?;
        let scale = inverse.to_f64().abs();
        let scale_squared = scale * scale;
        if !scale_squared.is_finite() {
            return Err(MathError::Overflow);
        }
        let bound = base.1.checked_mul_scalar(scale_squared)?;
        let bound = bound.checked_mul_scalar(2.0)?;
        let bound = with_rounding(bound, inverse)?;
        (inverse, bound)
    } else {
        base
    };
    if exponent == 0 {
        return Ok((Float::ONE, ErrorBound::ZERO));
    }
    let mut result = (Float::ONE, ErrorBound::ZERO);
    let mut factor = base;
    while exponent > 0 {
        if exponent & 1 == 1 {
            result = mul_approx(result, factor)?;
        }
        exponent >>= 1;
        if exponent > 0 {
            factor = mul_approx(factor, factor)?;
        }
    }
    Ok(result)
}

fn approx_rational_pow(base: Approx, exponent: &BigRational) -> Result<Approx, MathError> {
    let Some(denominator) = exponent.denominator().to_i128() else {
        return Err(MathError::Unsupported {
            operation: "Context::eval_approx",
        });
    };
    let Ok(index) = u32::try_from(denominator) else {
        return Err(MathError::Unsupported {
            operation: "Context::eval_approx",
        });
    };
    if !(2..=MAX_ROOT_INDEX).contains(&index) {
        return Err(MathError::Unsupported {
            operation: "Context::eval_approx",
        });
    }
    let Some(power) = exponent.numerator().to_i128() else {
        return Err(MathError::Overflow);
    };
    if power.unsigned_abs() > MAX_EXACT_EXPONENT {
        return Err(MathError::Unsupported {
            operation: "Context::eval_approx",
        });
    }
    let (base_value, input_bound) = base;
    let raw = base_value.to_f64();
    if raw == 0.0 {
        if power < 0 {
            return Err(MathError::DivisionByZero);
        }
        if !input_bound.is_zero() {
            return Err(MathError::Domain {
                operation: "Context::eval_approx",
                detail: "power error bound near zero",
            });
        }
        let value = Float::ZERO;
        let bound = with_rounding(ErrorBound::ZERO, value)?;
        return Ok((value, bound));
    }
    if raw < 0.0 && index % 2 == 0 {
        return Err(MathError::Domain {
            operation: "Context::eval_approx",
            detail: "even root of a negative base",
        });
    }
    let negative = raw < 0.0;
    let magnitude = raw.abs();
    let magnitude_result = magnitude.powf(power as f64 / index as f64);
    if !magnitude_result.is_finite() {
        return Err(MathError::Overflow);
    }
    let underflowed = magnitude_result == 0.0;
    let sign_negative = negative && power % 2 != 0;
    let signed_result = if sign_negative {
        -magnitude_result
    } else {
        magnitude_result
    };
    let value = finite_float(signed_result)?;
    let derivative = (power as f64 / index as f64).abs() * magnitude_result / magnitude;
    if !derivative.is_finite() {
        return Err(MathError::Overflow);
    }
    let mut bound = input_bound.checked_mul_scalar(derivative)?;
    if underflowed {
        let underflow_floor = ErrorBound::new(f64::MIN_POSITIVE)?;
        bound = bound.checked_add(underflow_floor)?;
    }
    let bound = with_rounding(bound, value)?;
    Ok((value, bound))
}

fn approx_nth_root(input: Approx, index: u32) -> Result<Approx, MathError> {
    let (input_value, input_bound) = input;
    let raw = input_value.to_f64();
    if raw < 0.0 && index % 2 == 0 {
        return Err(MathError::Domain {
            operation: "Context::eval_approx",
            detail: "even root of a negative value",
        });
    }
    let negative = raw < 0.0;
    let magnitude = raw.abs();
    if magnitude == 0.0 {
        if !input_bound.is_zero() {
            return Err(MathError::Domain {
                operation: "Context::eval_approx",
                detail: "root error bound near zero",
            });
        }
        let value = Float::ZERO;
        let bound = with_rounding(ErrorBound::ZERO, value)?;
        return Ok((value, bound));
    }
    let root_magnitude = magnitude.powf(1.0 / index as f64);
    let value = finite_float(if negative {
        -root_magnitude
    } else {
        root_magnitude
    })?;
    let derivative = root_magnitude / (index as f64 * magnitude);
    if !derivative.is_finite() {
        return Err(MathError::Overflow);
    }
    let bound = input_bound.checked_mul_scalar(derivative.abs())?;
    let bound = with_rounding(bound, value)?;
    Ok((value, bound))
}

fn eval_approx_function(
    function: &Function,
    args: &[Expr],
    assignment: &Assignment,
) -> Result<Approx, MathError> {
    if function.is_builtin() && args.len() != 1 {
        return Err(MathError::Domain {
            operation: "Context::eval_approx",
            detail: "built-in function expects one argument",
        });
    }
    if matches!(function, Function::Other(_)) || args.is_empty() {
        return Err(MathError::Unsupported {
            operation: "Context::eval_approx",
        });
    }
    let (input, input_bound) = eval_approx(&args[0], assignment)?;
    let raw = input.to_f64();
    match function {
        Function::Sin => {
            let value = finite_float(raw.sin())?;
            let bound = with_rounding(input_bound, value)?;
            Ok((value, bound))
        }
        Function::Cos => {
            let value = finite_float(raw.cos())?;
            let bound = with_rounding(input_bound, value)?;
            Ok((value, bound))
        }
        Function::Tan => {
            let value = finite_float(raw.tan())?;
            let tan = value.to_f64();
            let sec_squared = 1.0 + tan * tan;
            if !sec_squared.is_finite() {
                return Err(MathError::Overflow);
            }
            let bound = input_bound.checked_mul_scalar(sec_squared)?;
            let bound = with_rounding(bound, value)?;
            Ok((value, bound))
        }
        Function::Exp => {
            let value = finite_float(raw.exp())?;
            let bound = input_bound.checked_mul_scalar(value.to_f64().abs())?;
            let bound = with_rounding(bound, value)?;
            Ok((value, bound))
        }
        Function::Log => {
            if raw <= 0.0 {
                return Err(MathError::Domain {
                    operation: "Context::eval_approx",
                    detail: "logarithm of non-positive value",
                });
            }
            let value = finite_float(raw.ln())?;
            let inverse = 1.0 / raw;
            if !inverse.is_finite() {
                return Err(MathError::Overflow);
            }
            let bound = input_bound.checked_mul_scalar(inverse.abs())?;
            let bound = with_rounding(bound, value)?;
            Ok((value, bound))
        }
        Function::Sqrt => {
            if raw < 0.0 {
                return Err(MathError::Domain {
                    operation: "Context::eval_approx",
                    detail: "square root of negative value",
                });
            }
            let root = raw.sqrt();
            let value = finite_float(root)?;
            if root == 0.0 {
                if !input_bound.is_zero() {
                    return Err(MathError::Domain {
                        operation: "Context::eval_approx",
                        detail: "square root error bound near zero",
                    });
                }
                let bound = with_rounding(ErrorBound::ZERO, value)?;
                return Ok((value, bound));
            }
            let derivative = 1.0 / (2.0 * root);
            if !derivative.is_finite() {
                return Err(MathError::Overflow);
            }
            let bound = input_bound.checked_mul_scalar(derivative.abs())?;
            let bound = with_rounding(bound, value)?;
            Ok((value, bound))
        }
        Function::Abs => {
            let value = finite_float(raw.abs())?;
            let bound = with_rounding(input_bound, value)?;
            Ok((value, bound))
        }
        Function::Other(_) => unreachable!(),
    }
}
