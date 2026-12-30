//! Integration tests for display precision and rounding.

use tusi::symbolic::{Assignment, Context, Value};
use tusi::{BigInt, BigRational, DisplayPolicy, Float, RoundingMode, Symbol};

fn rational(num: i128, den: i128) -> BigRational {
    BigRational::new(BigInt::from_i128(num), BigInt::from_i128(den)).expect("nonzero denominator")
}

fn policy(decimal_places: usize, mode: RoundingMode) -> DisplayPolicy {
    DisplayPolicy::new(decimal_places, mode, true).expect("valid display policy")
}

#[test]
fn display_policy_defaults_and_limits() {
    let default = DisplayPolicy::default();
    assert_eq!(default, DisplayPolicy::DEFAULT);
    assert_eq!(default.decimal_places(), 6);
    assert_eq!(default.rounding_mode(), RoundingMode::HalfEven);
    assert!(default.trim_trailing_zeros());
    assert!(DisplayPolicy::new(100, RoundingMode::HalfEven, true).is_ok());
    assert!(DisplayPolicy::new(101, RoundingMode::HalfEven, true).is_err());
}

#[test]
fn exact_and_recurring_rational_display() {
    let recurring = policy(4, RoundingMode::HalfEven);
    let third = recurring.format_rational(&rational(1, 3));
    assert_eq!(third.text, "0.3333");
    assert!(!third.exact);
    let two_thirds = recurring.format_rational(&rational(2, 3));
    assert_eq!(two_thirds.text, "0.6667");
    assert!(!two_thirds.exact);

    let terminating = policy(3, RoundingMode::HalfEven);
    let eighth = terminating.format_rational(&rational(1, 8));
    assert_eq!(eighth.text, "0.125");
    assert!(eighth.exact);

    let padded = DisplayPolicy::new(6, RoundingMode::HalfEven, false).unwrap();
    let eighth_padded = padded.format_rational(&rational(1, 8));
    assert_eq!(eighth_padded.text, "0.125000");
    assert!(eighth_padded.exact);

    let integer = terminating.format_rational(&BigRational::from_integer(5));
    assert_eq!(integer.text, "5");
    assert!(integer.exact);

    let negative = terminating.format_rational(&rational(-1, 2));
    assert_eq!(negative.text, "-0.5");
    assert!(negative.exact);

    let too_large = terminating.format_rational(&rational(1, 1024));
    assert_eq!(too_large.text, "0.001");
    assert!(!too_large.exact);

    let exact_integer_scale = terminating.format_rational(&rational(1000, 3));
    assert_eq!(exact_integer_scale.text, "333.333");
    assert!(!exact_integer_scale.exact);

    let tie_even = policy(2, RoundingMode::HalfEven).format_rational(&rational(201, 200));
    assert_eq!(tie_even.text, "1");
    assert!(!tie_even.exact);
    let tie_even_padded = DisplayPolicy::new(2, RoundingMode::HalfEven, false)
        .unwrap()
        .format_rational(&rational(201, 200));
    assert_eq!(tie_even_padded.text, "1.00");
    let tie_up = policy(2, RoundingMode::HalfUp).format_rational(&rational(201, 200));
    assert_eq!(tie_up.text, "1.01");
}

#[test]
fn rounding_modes_round_rationals() {
    let format = |mode: RoundingMode, num: i128, den: i128| {
        policy(0, mode).format_rational(&rational(num, den))
    };

    assert_eq!(format(RoundingMode::HalfEven, 1, 2).text, "0");
    assert_eq!(format(RoundingMode::HalfEven, 3, 2).text, "2");
    assert_eq!(format(RoundingMode::HalfEven, 5, 2).text, "2");
    assert_eq!(format(RoundingMode::HalfEven, -1, 2).text, "0");
    assert_eq!(format(RoundingMode::HalfEven, -3, 2).text, "-2");
    assert_eq!(format(RoundingMode::HalfEven, -5, 2).text, "-2");

    assert_eq!(format(RoundingMode::HalfUp, 1, 2).text, "1");
    assert_eq!(format(RoundingMode::HalfUp, 3, 2).text, "2");
    assert_eq!(format(RoundingMode::HalfUp, -1, 2).text, "-1");
    assert_eq!(format(RoundingMode::HalfUp, -3, 2).text, "-2");

    assert_eq!(format(RoundingMode::TowardZero, 19, 10).text, "1");
    assert_eq!(format(RoundingMode::TowardZero, -19, 10).text, "-1");
    assert_eq!(format(RoundingMode::TowardZero, -1, 2).text, "0");

    assert_eq!(format(RoundingMode::Floor, 19, 10).text, "1");
    assert_eq!(format(RoundingMode::Floor, -11, 10).text, "-2");
    assert_eq!(format(RoundingMode::Floor, -1, 10).text, "-1");

    assert_eq!(format(RoundingMode::Ceiling, 11, 10).text, "2");
    assert_eq!(format(RoundingMode::Ceiling, -19, 10).text, "-1");
    assert_eq!(format(RoundingMode::Ceiling, 1, 10).text, "1");
}

#[test]
fn approximate_values_are_marked_and_formatted() {
    let display = DisplayPolicy::default();
    let approximate = display.format_float(Float::new(0.1).unwrap());
    assert_eq!(approximate.text, "0.1");
    assert!(!approximate.exact);

    let exact = display.format_rational(&rational(1, 10));
    assert_eq!(exact.text, "0.1");
    assert!(exact.exact);

    let third_float = display.format_float(Float::new(1.0 / 3.0).unwrap());
    assert_eq!(third_float.text, "0.333333");
    assert!(!third_float.exact);

    let ctx = Context::new();
    let exact_value = ctx
        .eval(&ctx.parse("1/3").unwrap(), &Assignment::new())
        .unwrap();
    let exact_formatted = exact_value.format(&policy(4, RoundingMode::HalfEven));
    assert_eq!(exact_formatted.text, "0.3333");
    assert!(!exact_formatted.exact);

    let x = Symbol::new("x").unwrap();
    let assignment = Assignment::new().with_approx(x, Float::new(0.1).unwrap());
    let approximate_value = ctx.eval(&ctx.parse("x").unwrap(), &assignment).unwrap();
    assert!(matches!(approximate_value, Value::Approximate { .. }));
    let approximate_formatted = approximate_value.format(&display);
    assert_eq!(approximate_formatted.text, "0.1");
    assert!(!approximate_formatted.exact);
}
