//! Display-only expression and equation state with deferred arithmetic.
//!
//! Canonical [`Expr`] values fold numeric arithmetic immediately. A
//! [`DisplayExpr`] can keep one binary arithmetic operation unevaluated so a
//! step trace can show `15 - 5` or `10 / 2` before showing the result. The
//! display state never changes the canonical mathematical equation stored in
//! a step state.

use core::fmt;

use crate::symbolic::expr::{Expr, ExprKind};
use crate::symbolic::solve::Equation;

/// Arithmetic operator in a deferred display expression.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DisplayOp {
    /// Addition: `+`.
    Add,
    /// Subtraction: `-`.
    Subtract,
    /// Multiplication: `*`.
    Multiply,
    /// Division: `/`.
    Divide,
}

impl DisplayOp {
    /// Returns the stable name used in serialization.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Subtract => "subtract",
            Self::Multiply => "multiply",
            Self::Divide => "divide",
        }
    }

    /// Returns the printed operator with spacing.
    pub const fn text(self) -> &'static str {
        match self {
            Self::Add => " + ",
            Self::Subtract => " - ",
            Self::Multiply => "*",
            Self::Divide => " / ",
        }
    }

    const fn precedence(self) -> u8 {
        match self {
            Self::Add | Self::Subtract => 1,
            Self::Multiply | Self::Divide => 2,
        }
    }
}

/// Display-only expression that can keep arithmetic unevaluated.
///
/// # Examples
///
/// ```
/// use tusi::symbolic::{DisplayExpr, DisplayOp};
///
/// let fifteen = DisplayExpr::canonical(tusi::symbolic::Expr::integer(15));
/// let five = DisplayExpr::canonical(tusi::symbolic::Expr::integer(5));
/// let deferred = DisplayExpr::binary(DisplayOp::Subtract, fifteen, five);
/// assert_eq!(deferred.to_string(), "15 - 5");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DisplayExpr {
    /// A canonical expression shown with its normal printing.
    Canonical(Expr),
    /// A binary arithmetic expression shown without evaluation.
    Binary {
        /// Displayed operator.
        op: DisplayOp,
        /// Left operand.
        left: Box<DisplayExpr>,
        /// Right operand.
        right: Box<DisplayExpr>,
    },
}

impl DisplayExpr {
    /// Wraps a canonical expression for display.
    pub fn canonical(expr: Expr) -> Self {
        Self::Canonical(expr)
    }

    /// Creates an unevaluated binary display expression.
    pub fn binary(op: DisplayOp, left: DisplayExpr, right: DisplayExpr) -> Self {
        Self::Binary {
            op,
            left: Box::new(left),
            right: Box::new(right),
        }
    }

    fn write_prec(&self, parent_prec: u8, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Canonical(expr) => {
                let parens = expr_precedence(expr) < parent_prec
                    || (parent_prec > 2 && matches!(expr.kind, ExprKind::Rational(_)));
                if parens {
                    write!(f, "({expr})")
                } else {
                    write!(f, "{expr}")
                }
            }
            Self::Binary { op, left, right } => {
                let prec = op.precedence();
                let parens = prec < parent_prec;
                if parens {
                    f.write_str("(")?;
                }
                left.write_prec(prec, f)?;
                f.write_str(op.text())?;
                let right_prec = match op {
                    DisplayOp::Subtract | DisplayOp::Divide => prec + 1,
                    DisplayOp::Add | DisplayOp::Multiply => prec,
                };
                right.write_prec(right_prec, f)?;
                if parens {
                    f.write_str(")")?;
                }
                Ok(())
            }
        }
    }
}

fn expr_precedence(expr: &Expr) -> u8 {
    match &expr.kind {
        ExprKind::Integer(_)
        | ExprKind::Rational(_)
        | ExprKind::Symbol(_)
        | ExprKind::Root { .. }
        | ExprKind::Function(_, _) => 4,
        ExprKind::Pow(_, _) => 3,
        ExprKind::Mul(_) => 2,
        ExprKind::Add(_) => 1,
    }
}

impl fmt::Display for DisplayExpr {
    /// Formats the display expression with precedence-based parentheses.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write_prec(0, f)
    }
}

/// Display-only equation with one display expression for each side.
///
/// # Examples
///
/// ```
/// use tusi::symbolic::{Context, DisplayEquation};
///
/// let ctx = Context::new();
/// let equation = ctx.parse_equation("2*x + 5 = 15").unwrap();
/// let display = DisplayEquation::canonical(&equation);
/// assert_eq!(display.to_string(), "5 + 2*x = 15");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayEquation {
    /// Display expression for the left side.
    pub lhs: DisplayExpr,
    /// Display expression for the right side.
    pub rhs: DisplayExpr,
}

impl DisplayEquation {
    /// Creates a display equation from its two sides.
    pub fn new(lhs: DisplayExpr, rhs: DisplayExpr) -> Self {
        Self { lhs, rhs }
    }

    /// Creates a display equation from canonical equation sides.
    pub fn canonical(equation: &Equation) -> Self {
        Self {
            lhs: DisplayExpr::canonical(equation.lhs().clone()),
            rhs: DisplayExpr::canonical(equation.rhs().clone()),
        }
    }
}

impl fmt::Display for DisplayEquation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} = {}", self.lhs, self.rhs)
    }
}
