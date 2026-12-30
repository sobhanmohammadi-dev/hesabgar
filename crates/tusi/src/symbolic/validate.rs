//! Semantic validation for expressions, relations, and equations.

use std::collections::BTreeSet;

use crate::symbolic::Context;
use crate::symbolic::diagnostics::{Diagnostic, DiagnosticCode, DiagnosticSeverity};
use crate::symbolic::eval::Value;
use crate::symbolic::expr::{Expr, ExprKind, Function, Symbol};
use crate::symbolic::parse::Relation;
use crate::symbolic::scope::Scope;
use crate::symbolic::solve::Equation;
use crate::{BigInt, BigRational};

struct Validator<'a> {
    ctx: &'a Context,
    scope: Option<&'a Scope>,
    check_undefined: bool,
    diagnostics: Vec<Diagnostic>,
    reported_undefined: BTreeSet<Symbol>,
}

impl<'a> Validator<'a> {
    fn new(ctx: &'a Context, scope: Option<&'a Scope>, check_undefined: bool) -> Self {
        Self {
            ctx,
            scope,
            check_undefined,
            diagnostics: Vec::new(),
            reported_undefined: BTreeSet::new(),
        }
    }

    fn known(&self, symbol: &Symbol) -> bool {
        self.ctx.has_assumptions(symbol) || self.scope.is_some_and(|scope| scope.contains(symbol))
    }

    fn exact_number(&self, expr: &Expr) -> Option<BigRational> {
        if let Some(value) = expr.as_number() {
            return Some(value);
        }
        let symbol = expr.as_symbol()?;
        let scope = self.scope?;
        match scope.value(symbol) {
            Some(Value::Exact(value)) => Some(value.clone()),
            _ => None,
        }
    }

    fn push(&mut self, code: DiagnosticCode, message: impl Into<String>) {
        self.diagnostics
            .push(Diagnostic::new(code, DiagnosticSeverity::Error, message));
    }

    fn visit(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Integer(_) | ExprKind::Rational(_) => {}
            ExprKind::Symbol(symbol) => {
                if self.check_undefined
                    && !self.known(symbol)
                    && self.reported_undefined.insert(symbol.clone())
                {
                    self.diagnostics.push(
                        Diagnostic::new(
                            DiagnosticCode::UndefinedSymbol,
                            DiagnosticSeverity::Error,
                            format!("undefined symbol '{symbol}'"),
                        )
                        .with_suggestion(format!(
                            "declare '{symbol}' in the scope or add assumptions in the context"
                        )),
                    );
                }
            }
            ExprKind::Add(terms) | ExprKind::Mul(terms) => {
                for term in terms {
                    self.visit(term);
                }
            }
            ExprKind::Pow(base, exponent) => {
                self.visit(base);
                self.visit(exponent);
                if let Some(exponent_value) = self.exact_number(exponent) {
                    if exponent_value.numerator().is_negative()
                        && matches!(self.exact_number(base), Some(base_value) if base_value.numerator().is_zero())
                    {
                        self.push(DiagnosticCode::DivisionByZero, "division by zero");
                    }
                    let even_denominator = matches!(
                        exponent_value
                            .denominator()
                            .checked_rem(&BigInt::from_i128(2)),
                        Ok(remainder) if remainder.is_zero()
                    );
                    if !exponent_value.is_integer()
                        && even_denominator
                        && matches!(self.exact_number(base), Some(base_value) if base_value.numerator().is_negative())
                    {
                        self.push(DiagnosticCode::DomainError, "even root of a negative base");
                    }
                }
            }
            ExprKind::Root { radicand, index } => {
                self.visit(radicand);
                if index % 2 == 0
                    && matches!(self.exact_number(radicand), Some(value) if value.numerator().is_negative())
                {
                    self.push(DiagnosticCode::DomainError, "even root of a negative value");
                }
            }
            ExprKind::Function(function, args) => {
                for arg in args {
                    self.visit(arg);
                }
                match function {
                    Function::Other(name) => {
                        if args.is_empty() {
                            self.push(
                                DiagnosticCode::FunctionArity,
                                format!("function '{name}' requires at least one argument"),
                            );
                        } else {
                            self.diagnostics.push(
                                Diagnostic::new(
                                    DiagnosticCode::UnsupportedFunction,
                                    DiagnosticSeverity::Error,
                                    format!(
                                        "function '{name}' is not supported by evaluation"
                                    ),
                                )
                                .with_suggestion(
                                    "use a built-in function or evaluate after defining it in an application layer",
                                ),
                            );
                        }
                    }
                    _ => {
                        if args.len() != 1 {
                            self.push(
                                DiagnosticCode::FunctionArity,
                                format!(
                                    "built-in function '{}' expects one argument",
                                    function.name()
                                ),
                            );
                        } else {
                            let arg = &args[0];
                            match function {
                                Function::Sqrt => {
                                    if matches!(self.exact_number(arg), Some(value) if value.numerator().is_negative())
                                    {
                                        self.push(
                                            DiagnosticCode::DomainError,
                                            "square root of a negative value",
                                        );
                                    }
                                }
                                Function::Log => {
                                    if matches!(self.exact_number(arg), Some(value) if value.numerator().is_negative() || value.numerator().is_zero())
                                    {
                                        self.push(
                                            DiagnosticCode::DomainError,
                                            "logarithm of a non-positive value",
                                        );
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        }
    }
}

pub(crate) fn validate(
    expr: &Expr,
    ctx: &Context,
    scope: Option<&Scope>,
    check_undefined: bool,
) -> Vec<Diagnostic> {
    let mut validator = Validator::new(ctx, scope, check_undefined);
    validator.visit(expr);
    validator.diagnostics
}

pub(crate) fn validate_relation(
    relation: &Relation,
    ctx: &Context,
    scope: Option<&Scope>,
    check_undefined: bool,
) -> Vec<Diagnostic> {
    let mut validator = Validator::new(ctx, scope, check_undefined);
    validator.visit(relation.lhs());
    validator.visit(relation.rhs());
    validator.diagnostics
}

pub(crate) fn validate_equation(
    equation: &Equation,
    ctx: &Context,
    scope: Option<&Scope>,
    check_undefined: bool,
) -> Vec<Diagnostic> {
    let mut validator = Validator::new(ctx, scope, check_undefined);
    validator.visit(equation.lhs());
    validator.visit(equation.rhs());
    validator.diagnostics
}
