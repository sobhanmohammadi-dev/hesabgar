//! Configurable display precision and decimal rounding.
//!
//! Exact rational values stay exact in memory. A [`DisplayPolicy`] controls
//! only the text that is shown to the user. Formatting returns a
//! [`FormattedNumber`] that carries both the text and an `exact` flag. The
//! flag is `false` when rounding discarded information or when the source
//! value was an approximation.

use core::cmp::Ordering;

use super::Float;
use crate::{BigInt, BigRational, MathError};

/// Decimal rounding rule for display formatting.
///
/// The rules apply to the magnitude of the value.
///
/// - [`RoundingMode::HalfEven`] rounds a tie to the nearest even digit.
/// - [`RoundingMode::HalfUp`] rounds a tie away from zero.
/// - [`RoundingMode::TowardZero`] truncates toward zero.
/// - [`RoundingMode::Floor`] rounds toward negative infinity.
/// - [`RoundingMode::Ceiling`] rounds toward positive infinity.
///
/// # Examples
///
/// ```
/// use tusi::numeric::RoundingMode;
///
/// let mode = RoundingMode::default();
/// assert_eq!(mode, RoundingMode::HalfEven);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RoundingMode {
    /// Round to the nearest digit and use an even digit to break ties.
    #[default]
    HalfEven,
    /// Round to the nearest digit and move ties away from zero.
    HalfUp,
    /// Truncate extra digits toward zero.
    TowardZero,
    /// Round toward negative infinity.
    Floor,
    /// Round toward positive infinity.
    Ceiling,
}

/// The result of formatting a value for display.
///
/// `exact` is `true` only when `text` represents the exact input value
/// without rounding loss. Exact values that need rounding report `false`.
/// Approximate values always report `false`.
///
/// # Examples
///
/// ```
/// use tusi::{BigInt, BigRational, DisplayPolicy};
///
/// let value = BigRational::new(BigInt::from_i128(1), BigInt::from_i128(3)).unwrap();
/// let policy = DisplayPolicy::new(3, Default::default(), true).unwrap();
/// let formatted = policy.format_rational(&value);
/// assert_eq!(formatted.text, "0.333");
/// assert!(!formatted.exact);
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FormattedNumber {
    /// The display text.
    pub text: String,
    /// `true` when the text is an exact representation of the input value.
    pub exact: bool,
}

/// Precision and rounding settings for displaying numbers.
///
/// # Purpose
///
/// Gives an application one policy for showing exact and approximate
/// numbers. Internal exact values keep their full precision.
///
/// # Defaults
///
/// - `decimal_places = 6`
/// - `rounding_mode = HalfEven`
/// - `trim_trailing_zeros = true`
///
/// # Behavior
///
/// Rational formatting uses exact integer arithmetic to scale the value by
/// `10^decimal_places`, so recurring decimals are rounded correctly. The
/// formatter never shows more than `decimal_places` digits after the
/// decimal point.
///
/// # Errors
///
/// [`DisplayPolicy::new`] returns [`MathError::Domain`] when
/// `decimal_places` is greater than [`DisplayPolicy::MAX_DECIMAL_PLACES`].
///
/// # Examples
///
/// ```
/// use tusi::numeric::{DisplayPolicy, RoundingMode};
///
/// let policy = DisplayPolicy::new(4, RoundingMode::HalfEven, true).unwrap();
/// assert_eq!(policy.decimal_places(), 4);
/// assert_eq!(DisplayPolicy::default().decimal_places(), 6);
/// assert!(DisplayPolicy::new(101, RoundingMode::HalfEven, true).is_err());
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DisplayPolicy {
    decimal_places: usize,
    rounding_mode: RoundingMode,
    trim_trailing_zeros: bool,
}

impl DisplayPolicy {
    /// Default display policy: 6 decimal places, half-even rounding, trimmed.
    pub const DEFAULT: Self = Self {
        decimal_places: 6,
        rounding_mode: RoundingMode::HalfEven,
        trim_trailing_zeros: true,
    };

    /// Maximum accepted number of decimal places.
    pub const MAX_DECIMAL_PLACES: usize = 100;

    /// Creates a validated display policy.
    ///
    /// # Errors
    ///
    /// Returns [`MathError::Domain`] when `decimal_places` is greater than
    /// [`DisplayPolicy::MAX_DECIMAL_PLACES`].
    pub const fn new(
        decimal_places: usize,
        rounding_mode: RoundingMode,
        trim_trailing_zeros: bool,
    ) -> Result<Self, MathError> {
        if decimal_places > Self::MAX_DECIMAL_PLACES {
            return Err(MathError::Domain {
                operation: "DisplayPolicy::new",
                detail: "decimal places exceed maximum",
            });
        }
        Ok(Self {
            decimal_places,
            rounding_mode,
            trim_trailing_zeros,
        })
    }

    /// Returns the number of digits shown after the decimal point.
    ///
    /// Cost: `O(1)`.
    pub const fn decimal_places(self) -> usize {
        self.decimal_places
    }

    /// Returns the rounding rule.
    ///
    /// Cost: `O(1)`.
    pub const fn rounding_mode(self) -> RoundingMode {
        self.rounding_mode
    }

    /// Returns `true` when trailing fractional zeros are removed.
    ///
    /// Cost: `O(1)`.
    pub const fn trim_trailing_zeros(self) -> bool {
        self.trim_trailing_zeros
    }

    /// Formats an exact rational value with this policy.
    ///
    /// The rounding decision uses exact integer arithmetic. A negative
    /// result that rounds to zero is shown as `"0"`, not `"-0"`.
    ///
    /// # Examples
    ///
    /// ```
    /// use tusi::{BigInt, BigRational, DisplayPolicy, RoundingMode};
    ///
    /// let value = BigRational::new(BigInt::from_i128(2), BigInt::from_i128(3)).unwrap();
    /// let policy = DisplayPolicy::new(4, RoundingMode::HalfEven, true).unwrap();
    /// let formatted = policy.format_rational(&value);
    /// assert_eq!(formatted.text, "0.6667");
    /// assert!(!formatted.exact);
    /// ```
    pub fn format_rational(self, value: &BigRational) -> FormattedNumber {
        let negative = value.numerator().is_negative();
        let numerator = value.numerator().abs();
        let denominator = value.denominator().clone();
        let scale = BigInt::from_i128(10).pow(self.decimal_places as u32);
        let scaled = numerator * scale;
        let quotient = scaled.checked_div(&denominator).unwrap_or(BigInt::ZERO);
        let remainder = scaled.checked_rem(&denominator).unwrap_or(BigInt::ZERO);
        let exact = remainder.is_zero();
        let round_up = if exact {
            false
        } else {
            self.should_round_up(&quotient, &remainder, &denominator, negative)
        };
        let rounded = if round_up {
            quotient + BigInt::ONE
        } else {
            quotient
        };
        FormattedNumber {
            text: self.render(rounded, negative),
            exact,
        }
    }

    /// Formats an approximate finite value with this policy.
    ///
    /// The binary64 value is converted to its exact rational value before
    /// decimal rounding. The result always reports `exact = false` because
    /// the input value is an approximation.
    ///
    /// # Examples
    ///
    /// ```
    /// use tusi::{DisplayPolicy, Float};
    ///
    /// let policy = DisplayPolicy::default();
    /// let formatted = policy.format_float(Float::new(0.1).unwrap());
    /// assert_eq!(formatted.text, "0.1");
    /// assert!(!formatted.exact);
    /// ```
    pub fn format_float(self, value: Float) -> FormattedNumber {
        match f64_to_rational(value.to_f64()) {
            Ok(exact_value) => {
                let mut formatted = self.format_rational(&exact_value);
                formatted.exact = false;
                formatted
            }
            Err(_) => FormattedNumber {
                text: value.to_f64().to_string(),
                exact: false,
            },
        }
    }

    fn should_round_up(
        self,
        quotient: &BigInt,
        remainder: &BigInt,
        denominator: &BigInt,
        negative: bool,
    ) -> bool {
        match self.rounding_mode {
            RoundingMode::TowardZero => false,
            RoundingMode::Floor => negative,
            RoundingMode::Ceiling => !negative,
            RoundingMode::HalfUp => {
                let twice = remainder.clone() + remainder.clone();
                twice >= denominator.clone()
            }
            RoundingMode::HalfEven => {
                let twice = remainder.clone() + remainder.clone();
                match twice.cmp(denominator) {
                    Ordering::Less => false,
                    Ordering::Greater => true,
                    Ordering::Equal => {
                        let two = BigInt::from_i128(2);
                        let parity = quotient.checked_rem(&two).unwrap_or(BigInt::ZERO);
                        !parity.is_zero()
                    }
                }
            }
        }
    }

    fn render(self, rounded: BigInt, negative: bool) -> String {
        let digits = rounded.to_string();
        let sign = negative && !rounded.is_zero();
        if self.decimal_places == 0 {
            return if sign { format!("-{digits}") } else { digits };
        }
        let padded = if digits.len() <= self.decimal_places {
            format!("{:0>width$}", digits, width = self.decimal_places + 1)
        } else {
            digits
        };
        let split = padded.len() - self.decimal_places;
        let integer_part = &padded[..split];
        let fractional_part = &padded[split..];
        let fractional_part = if self.trim_trailing_zeros {
            fractional_part.trim_end_matches('0')
        } else {
            fractional_part
        };
        let mut text = String::new();
        if sign {
            text.push('-');
        }
        text.push_str(integer_part);
        if !fractional_part.is_empty() {
            text.push('.');
            text.push_str(fractional_part);
        }
        text
    }
}

impl Default for DisplayPolicy {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Converts a finite binary64 value to the exact rational it represents.
fn f64_to_rational(value: f64) -> Result<BigRational, MathError> {
    let bits = value.to_bits();
    let negative = (bits >> 63) != 0;
    let exponent_bits = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & ((1_u64 << 52) - 1);
    if exponent_bits == 0x7ff {
        return Err(MathError::Domain {
            operation: "DisplayPolicy::format_float",
            detail: "value must be finite",
        });
    }
    let (mantissa, exponent) = if exponent_bits == 0 {
        (fraction, 1 - 1023 - 52)
    } else {
        (fraction | (1_u64 << 52), exponent_bits - 1023 - 52)
    };
    if mantissa == 0 {
        return Ok(BigRational::ZERO);
    }
    let mut numerator = BigInt::from_i128(i128::from(mantissa));
    if negative {
        numerator = -numerator;
    }
    if exponent >= 0 {
        let factor = BigInt::from_i128(2).pow(exponent as u32);
        BigRational::new(numerator * factor, BigInt::ONE).map_err(|_| MathError::Domain {
            operation: "DisplayPolicy::format_float",
            detail: "invalid binary value",
        })
    } else {
        let denominator = BigInt::from_i128(2).pow((-exponent) as u32);
        BigRational::new(numerator, denominator).map_err(|_| MathError::Domain {
            operation: "DisplayPolicy::format_float",
            detail: "invalid binary value",
        })
    }
}
