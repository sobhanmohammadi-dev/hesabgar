//! Symbolic computation engine.
//!
//! # Purpose
//!
//! This module provides canonical symbolic expressions, a bounded parser,
//! exact and approximate evaluation, guarded simplification, sparse
//! multivariate polynomials, differentiation, basic integration, basic
//! limits, equation solvers, and linear-system solvers.
//!
//! The engine has no runtime dependencies. It uses [`BigInt`](crate::BigInt)
//! and [`BigRational`] for exact arithmetic and
//! [`Float`] with [`ErrorBound`] for approximate evaluation.
//!
//! # Representation
//!
//! Expressions are canonical. Sums and products are flattened and sorted,
//! like terms are combined, numeric coefficients are folded, and powers of
//! the same base are combined. The internal expression variants are
//! private, so callers cannot build non-canonical expressions.
//!
//! # Examples
//!
//! ```
//! use tusi::symbolic::{Context, Equation, LimitPoint, LimitResult, Symbol};
//! use tusi::BigRational;
//!
//! let ctx = Context::new();
//! let x = Symbol::new("x").unwrap();
//!
//! let expr = ctx.parse("x^2 + 2*x + 1").unwrap();
//! let derivative = ctx.differentiate(&expr, &x).unwrap();
//! assert_eq!(derivative.to_string(), "2 + 2*x");
//!
//! let equation = Equation::new(ctx.parse("x^2 - 1").unwrap(), ctx.integer(0));
//! let solutions = ctx.solve(&equation, &x).unwrap();
//! assert_eq!(solutions.solutions().unwrap().len(), 2);
//!
//! let limit = ctx
//!     .limit(&ctx.parse("1/x").unwrap(), &x, &LimitPoint::PositiveInfinity)
//!     .unwrap();
//! assert_eq!(limit, LimitResult::Finite(tusi::symbolic::Expr::zero()));
//!
//! let value = ctx
//!     .eval(&ctx.parse("x^2").unwrap(), &tusi::symbolic::Assignment::new()
//!         .with_exact(x, BigRational::from_integer(3)))
//!     .unwrap();
//! assert_eq!(value.exact(), Some(&BigRational::from_integer(9)));
//! ```

mod calculus;
mod diagnostics;
mod display_state;
mod eval;
mod expr;
mod identities;
mod node_id;
mod parse;
mod poly;
mod scope;
mod simplify;
mod solve;
mod step;
mod step_codec;
mod validate;

use std::collections::BTreeMap;

use crate::numeric::{ErrorBound, Float};
use crate::set::{SET_SERIALIZATION_PREFIX, Set};
use crate::{BigRational, MathError};

pub use calculus::{LimitPoint, LimitResult};
pub use diagnostics::{Diagnostic, DiagnosticCode, DiagnosticSeverity, Span};
pub use display_state::{DisplayEquation, DisplayExpr, DisplayOp};
pub use eval::{Assignment, Value};
pub use expr::{Expr, Function, Symbol, SymbolAssumptions};
pub use identities::{IdentityDirection, IdentityId, IdentityMatch, IdentityRule};
pub use node_id::{NodeId, NodeIdMap};
pub use parse::{ParseError, Relation, RelationOperator};
pub use poly::{Factorization, Polynomial};
pub use scope::{Scope, VariableDeclaration};
pub use solve::{Equation, LinearSystemSolution, SolutionSet};
pub use step::{
    CancelToken, ChangedRegion, Condition, EquationSide, ExplanationLevel, FinalVerification,
    MathState, MathematicalRule, Operation, RegionNodeId, RuleId, SharedNode, SolveRequest,
    SolveResult, Step, StepId, Verification,
};
pub use step_codec::STEP_SERIALIZATION_PREFIX;

/// Prefix of the versioned expression serialization.
pub const SERIALIZATION_PREFIX: &str = "tusi-expr-v1:";

/// Resource limits for parsing, simplification, and expansion.
///
/// # Examples
///
/// ```
/// use tusi::symbolic::Limits;
///
/// let limits = Limits { max_depth: 8, ..Limits::default() };
/// assert_eq!(limits.max_depth, 8);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Maximum input length in bytes for the parser.
    pub max_input_len: usize,
    /// Maximum token count for the parser.
    pub max_tokens: usize,
    /// Maximum nesting depth for the parser.
    pub max_depth: usize,
    /// Maximum number of expression nodes after parsing.
    pub max_nodes: usize,
    /// Maximum number of polynomial terms during expansion.
    pub max_expansion_terms: usize,
    /// Maximum number of simplification passes.
    pub max_simplify_passes: usize,
    /// Maximum number of elements in one set literal.
    pub max_set_elements: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_input_len: 4096,
            max_tokens: 2048,
            max_depth: 64,
            max_nodes: 4096,
            max_expansion_terms: 4096,
            max_simplify_passes: 16,
            max_set_elements: 1024,
        }
    }
}

/// A symbolic computation context.
///
/// A context holds symbol assumptions and resource limits. Parsing,
/// simplification, evaluation, calculus, and solving use the context.
///
/// # Examples
///
/// ```
/// use tusi::symbolic::{Context, SymbolAssumptions};
/// use tusi::Symbol;
///
/// let ctx = Context::new().with_assumptions(
///     Symbol::new("x").unwrap(),
///     SymbolAssumptions::new().with_positive(),
/// );
/// let simplified = ctx.simplify(&ctx.parse("sqrt(x^2)").unwrap());
/// assert_eq!(simplified.to_string(), "x");
/// ```
#[derive(Clone, Debug)]
pub struct Context {
    assumptions: BTreeMap<Symbol, SymbolAssumptions>,
    limits: Limits,
}

impl Default for Context {
    fn default() -> Self {
        Self::new()
    }
}

impl Context {
    /// Creates a context with no assumptions and default limits.
    pub fn new() -> Self {
        Self {
            assumptions: BTreeMap::new(),
            limits: Limits::default(),
        }
    }

    /// Creates a context with the given resource limits.
    pub fn with_limits(limits: Limits) -> Self {
        Self {
            assumptions: BTreeMap::new(),
            limits,
        }
    }

    /// Returns the resource limits.
    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// Adds or replaces the assumptions for a symbol.
    pub fn set_assumptions(&mut self, symbol: Symbol, assumptions: SymbolAssumptions) {
        self.assumptions.insert(symbol, assumptions);
    }

    /// Adds or replaces assumptions and returns the context.
    pub fn with_assumptions(mut self, symbol: Symbol, assumptions: SymbolAssumptions) -> Self {
        self.set_assumptions(symbol, assumptions);
        self
    }

    pub(crate) fn has_assumptions(&self, symbol: &Symbol) -> bool {
        self.assumptions.contains_key(symbol)
    }

    /// Returns the assumptions for a symbol.
    ///
    /// A symbol without recorded assumptions returns
    /// [`SymbolAssumptions::new`].
    pub fn assumptions(&self, symbol: &Symbol) -> SymbolAssumptions {
        self.assumptions.get(symbol).copied().unwrap_or_default()
    }

    /// Creates a symbol expression from a name.
    ///
    /// # Errors
    ///
    /// Returns [`MathError::Domain`] when the name is not a valid symbol.
    pub fn symbol(&self, name: &str) -> Result<Expr, MathError> {
        Ok(Expr::symbol(Symbol::new(name)?))
    }

    /// Creates an integer expression.
    pub fn integer(&self, value: i128) -> Expr {
        Expr::integer(value)
    }

    /// Parses expression text with the context limits.
    ///
    /// # Errors
    ///
    /// Returns [`ParseError`] for syntax errors and exceeded limits.
    pub fn parse(&self, input: &str) -> Result<Expr, ParseError> {
        parse::parse(input, &self.limits)
    }

    /// Parses a relation such as `x + 1 = 5` or `x <= 2`.
    ///
    /// A relation has one left expression, one operator (`=`, `!=`, `<`,
    /// `<=`, `>`, or `>=`), and one right expression. Chained relations are
    /// not supported. Unicode operators are normalized before parsing.
    ///
    /// # Errors
    ///
    /// Returns [`ParseError`] for syntax errors, missing relation
    /// operators, chained relations, or exceeded limits.
    pub fn parse_relation(&self, input: &str) -> Result<Relation, ParseError> {
        parse::parse_relation(input, &self.limits)
    }

    /// Parses an equality such as `x + 1 = 5` into an [`Equation`].
    ///
    /// # Errors
    ///
    /// Returns [`ParseError`] when the input is not an equality relation or
    /// has invalid expression syntax.
    pub fn parse_equation(&self, input: &str) -> Result<Equation, ParseError> {
        parse::parse_equation(input, &self.limits)
    }

    /// Parses a finite set literal or finite set expression.
    ///
    /// Set literals use braces, such as `{1, 2}`. `{}` and `∅` are the empty
    /// set. Elements are expression values and are normalized and deduplicated.
    /// Union (`∪`), intersection (`∩`), and difference (`\` or `-`) combine
    /// set literals; intersection has higher precedence than union and
    /// difference, and subtraction is left-associative.
    ///
    /// # Errors
    ///
    /// Returns [`ParseError`] for invalid set syntax, nested set literals, or
    /// exceeded limits.
    ///
    /// # Examples
    ///
    /// ```
    /// use tusi::Context;
    ///
    /// let ctx = Context::new();
    /// let set = ctx.parse_set("{2, 1, 2} ∪ {3}").unwrap();
    /// assert_eq!(set.to_string(), "{1, 2, 3}");
    /// assert_eq!(ctx.parse_set("∅").unwrap().cardinality(), 0);
    /// ```
    pub fn parse_set(&self, input: &str) -> Result<Set, ParseError> {
        parse::parse_set(input, &self.limits)
    }

    /// Evaluates a finite set relation.
    ///
    /// Membership uses `∈` or `∉` between an expression and a set. Set
    /// relations use `=`, `!=`, `⊆`, `⊂`, `⊇`, or `⊃` between two sets.
    ///
    /// # Errors
    ///
    /// Returns [`ParseError`] for invalid syntax or exceeded limits.
    ///
    /// # Examples
    ///
    /// ```
    /// use tusi::Context;
    ///
    /// let ctx = Context::new();
    /// assert!(ctx.evaluate_set_relation("2 ∈ {1, 2}").unwrap());
    /// assert!(ctx.evaluate_set_relation("{1} ⊂ {1, 2}").unwrap());
    /// assert!(!ctx.evaluate_set_relation("{1, 2} ⊆ {2, 3}").unwrap());
    /// ```
    pub fn evaluate_set_relation(&self, input: &str) -> Result<bool, ParseError> {
        parse::evaluate_set_relation(input, &self.limits)
    }

    /// Parses a versioned serialized set.
    ///
    /// # Errors
    ///
    /// Returns [`ParseError`] when the version prefix is missing or the
    /// remaining text is not a valid set.
    pub fn deserialize_set(&self, text: &str) -> Result<Set, ParseError> {
        let Some(rest) = text.strip_prefix(SET_SERIALIZATION_PREFIX) else {
            return Err(ParseError::Syntax {
                position: 0,
                reason: "missing serialization version prefix 'tusi-set-v1:'".to_string(),
            });
        };
        parse::parse_set(rest, &self.limits)
            .map_err(|err| err.offset(SET_SERIALIZATION_PREFIX.len()))
    }

    /// Validates an expression and returns structured diagnostics.
    ///
    /// Free symbols are allowed. The validator checks known domain errors
    /// (square roots and even roots of negative values, logarithms of
    /// non-positive values, even roots of negative bases in rational powers),
    /// division by a known zero value, built-in function arity, and
    /// unsupported user-defined functions. It returns an empty vector when
    /// no problem is found.
    pub fn validate(&self, expr: &Expr) -> Vec<Diagnostic> {
        validate::validate(expr, self, None, false)
    }

    /// Validates an expression with a variable scope.
    ///
    /// This also reports every symbol that is neither declared in `scope`
    /// nor given assumptions in this context. Each undefined symbol is
    /// reported at most once.
    pub fn validate_with_scope(&self, expr: &Expr, scope: &Scope) -> Vec<Diagnostic> {
        validate::validate(expr, self, Some(scope), true)
    }

    /// Validates both sides of a relation.
    ///
    /// Free symbols are allowed; undefined symbols in a scope are handled
    /// by validating the two sides with [`Context::validate_with_scope`].
    pub fn validate_relation(&self, relation: &Relation) -> Vec<Diagnostic> {
        validate::validate_relation(relation, self, None, false)
    }

    /// Validates both sides of an equation.
    ///
    /// Free symbols are allowed; undefined symbols in a scope are handled
    /// by validating the two sides with [`Context::validate_with_scope`].
    pub fn validate_equation(&self, equation: &Equation) -> Vec<Diagnostic> {
        validate::validate_equation(equation, self, None, false)
    }

    /// Parses a versioned serialized expression.
    ///
    /// # Errors
    ///
    /// Returns [`ParseError`] when the version prefix is missing or the
    /// remaining text is not a valid expression.
    pub fn deserialize(&self, text: &str) -> Result<Expr, ParseError> {
        let Some(rest) = text.strip_prefix(SERIALIZATION_PREFIX) else {
            return Err(ParseError::Syntax {
                position: 0,
                reason: "missing serialization version prefix 'tusi-expr-v1:'".to_string(),
            });
        };
        parse::parse(rest, &self.limits).map_err(|err| err.offset(SERIALIZATION_PREFIX.len()))
    }

    /// Evaluates an expression.
    ///
    /// Exact mode is used when the assignment contains only exact values or
    /// is empty. Otherwise approximate mode is used and the result carries
    /// an error bound.
    ///
    /// # Errors
    ///
    /// Returns [`MathError::Domain`] for an unassigned symbol or a domain
    /// error, [`MathError::DivisionByZero`] for division by zero, and
    /// [`MathError::Unsupported`] for unsupported exact function values.
    pub fn eval(&self, expr: &Expr, assignment: &Assignment) -> Result<Value, MathError> {
        if assignment.all_exact() {
            eval::eval_exact(expr, assignment).map(Value::Exact)
        } else {
            let (value, bound) = eval::eval_approx(expr, assignment)?;
            Ok(Value::Approximate { value, bound })
        }
    }

    /// Evaluates an expression in exact rational mode.
    ///
    /// # Errors
    ///
    /// Returns [`MathError`] when a symbol has no exact value, a function
    /// value is not supported exactly, or division by zero occurs.
    pub fn eval_exact(
        &self,
        expr: &Expr,
        assignment: &Assignment,
    ) -> Result<BigRational, MathError> {
        eval::eval_exact(expr, assignment)
    }

    /// Evaluates an expression in approximate mode with an error bound.
    ///
    /// # Errors
    ///
    /// Returns [`MathError`] for unassigned symbols, domain errors, overflow,
    /// or unsupported operations.
    pub fn eval_approx(
        &self,
        expr: &Expr,
        assignment: &Assignment,
    ) -> Result<(Float, ErrorBound), MathError> {
        eval::eval_approx(expr, assignment)
    }

    /// Simplifies an expression with guarded canonical rules.
    ///
    /// The result is equivalent on the declared domain where all divisions
    /// and functions are defined. Rules that need an unknown assumption are
    /// not applied.
    pub fn simplify(&self, expr: &Expr) -> Expr {
        simplify::simplify(expr, self, self.limits.max_simplify_passes)
    }

    /// Applies one guarded simplification pass.
    ///
    /// A pass simplifies each subexpression once. Repeated calls reach the
    /// same result as [`Context::simplify`] up to the pass limit. This helper
    /// lets callers record each engine-generated expression change as a
    /// separate step without exposing internal rewrite details.
    ///
    /// # Examples
    ///
    /// ```
    /// use tusi::symbolic::Context;
    ///
    /// let ctx = Context::new();
    /// let expr = ctx.parse("sqrt(8)").unwrap();
    /// assert_eq!(ctx.simplify_once(&expr).to_string(), "2*sqrt(2)");
    /// ```
    pub fn simplify_once(&self, expr: &Expr) -> Expr {
        simplify::simplify(expr, self, 1)
    }

    /// Expands an expression as a polynomial.
    ///
    /// # Errors
    ///
    /// Returns [`MathError::Unsupported`] when the expression is not a
    /// polynomial or the term limit is exceeded.
    pub fn expand(&self, expr: &Expr) -> Result<Expr, MathError> {
        let poly = Polynomial::from_expr_bounded(expr, self.limits.max_expansion_terms).map_err(
            |err| match err {
                MathError::Unsupported { .. } => MathError::Unsupported {
                    operation: "Context::expand",
                },
                other => other,
            },
        )?;
        Ok(poly.to_expr())
    }

    /// Factors an expression as a polynomial.
    ///
    /// Extracts the leading-coefficient content and factors with leading
    /// coefficient one. Univariate inputs extract rational linear factors;
    /// multivariate inputs extract common monomial factors and factor a
    /// remaining univariate factor recursively. A remaining factor of degree
    /// two or more stays as one factor. The result is a canonical expression
    /// whose expansion equals the input polynomial.
    ///
    /// # Errors
    ///
    /// Returns [`MathError::Unsupported`] for non-polynomial inputs,
    /// root-search bounds, or failed verification, and [`MathError::Domain`]
    /// for the zero polynomial.
    pub fn factor(&self, expr: &Expr) -> Result<Expr, MathError> {
        let poly = Polynomial::from_expr_bounded(expr, self.limits.max_expansion_terms).map_err(
            |err| match err {
                MathError::Unsupported { .. } => MathError::Unsupported {
                    operation: "Context::factor",
                },
                other => other,
            },
        )?;
        let factorization = poly.factor_with_content().map_err(|err| match err {
            MathError::Unsupported { .. } => MathError::Unsupported {
                operation: "Context::factor",
            },
            other => other,
        })?;
        Ok(factorization.to_expr())
    }

    /// Tries every supported algebraic identity in both directions on the
    /// whole expression and returns all matches.
    pub fn recognize_identities(&self, expr: &Expr) -> Vec<IdentityMatch> {
        identities::recognize_all(expr)
    }

    /// Applies an identity rule to the whole expression.
    ///
    /// Returns `None` when the expression does not match the rule.
    pub fn apply_identity(&self, expr: &Expr, rule: IdentityRule) -> Option<Expr> {
        rule.apply(expr)
    }

    /// Applies an identity rule bottom-up across subexpressions and repeats
    /// until stable or the simplify pass limit is reached.
    ///
    /// This can expand or factor nested occurrences in one call. The result
    /// is deterministic and bounded by [`Limits::max_simplify_passes`].
    pub fn apply_identity_recursive(&self, expr: &Expr, rule: IdentityRule) -> Expr {
        rule.rewrite(expr, self.limits.max_simplify_passes)
    }

    /// Replaces a symbol by another expression.
    pub fn substitute(&self, expr: &Expr, symbol: &Symbol, replacement: &Expr) -> Expr {
        calculus::substitute(expr, symbol, replacement)
    }

    /// Differentiates an expression with respect to a symbol.
    ///
    /// # Errors
    ///
    /// Returns [`MathError::Unsupported`] for user-defined functions and
    /// `abs` with a non-constant argument, and [`MathError::Domain`] for a
    /// variable exponent with a non-positive base.
    pub fn differentiate(&self, expr: &Expr, symbol: &Symbol) -> Result<Expr, MathError> {
        calculus::differentiate(expr, symbol, self)
    }

    /// Integrates an expression with respect to a symbol.
    ///
    /// This implements basic rules: polynomials, powers of linear
    /// expressions, `1/x`, `sin`, `cos`, `exp`, `log`, and `sqrt` of linear
    /// expressions.
    ///
    /// # Errors
    ///
    /// Returns [`MathError::Unsupported`] when no implemented rule applies.
    pub fn integrate(&self, expr: &Expr, symbol: &Symbol) -> Result<Expr, MathError> {
        calculus::integrate(expr, symbol, self)
    }

    /// Computes a basic limit.
    ///
    /// Rational functions are handled at finite points and at infinity.
    /// Finite `0/0` forms of quotients are handled by L'Hopital's rule up to
    /// a fixed number of steps. Other limits return
    /// [`MathError::Unsupported`].
    ///
    /// # Errors
    ///
    /// Returns [`MathError`] for domain errors, division by zero, or
    /// unsupported expressions.
    pub fn limit(
        &self,
        expr: &Expr,
        symbol: &Symbol,
        point: &LimitPoint,
    ) -> Result<LimitResult, MathError> {
        calculus::limit(expr, symbol, point, self)
    }

    /// Solves an equation for one symbol over the real numbers.
    ///
    /// Polynomial and rational equations are supported. Exact rational roots
    /// and quadratic irrational roots are returned. Equations that cannot be
    /// solved completely return [`MathError::Unsupported`].
    ///
    /// # Errors
    ///
    /// Returns [`MathError::Unsupported`] for unsupported equations or
    /// symbols, and [`MathError::Domain`] for an undefined equation.
    pub fn solve(&self, equation: &Equation, symbol: &Symbol) -> Result<SolutionSet, MathError> {
        solve::solve(equation, symbol, self)
    }

    /// Solves an equation and returns a deterministic step trace.
    ///
    /// The trace supports rational linear equations, nonlinear polynomial
    /// equations that factor into rational linear factors, repeated roots,
    /// and quadratic equations whose simplified irrational roots verify by
    /// substitution. Nonlinear traces record factorization or
    /// `quadratic-formula` candidate steps, mark candidates with
    /// [`Verification::CandidateNeedsCheck`], and verify candidates by
    /// substitution into the original equation. Each step records its before
    /// and after states, state-local node identifiers for changed sides,
    /// parsed source spans, operation, rule, explanation, conditions, and
    /// verification. Display states keep deferred arithmetic such as
    /// `15 - 5` before an evaluation step. The exact solution and display
    /// text are separate. Other nonlinear and degenerate equations return
    /// [`MathError::Unsupported`].
    ///
    /// # Examples
    ///
    /// ```
    /// use tusi::symbolic::{Context, Symbol};
    ///
    /// let ctx = Context::new();
    /// let equation = ctx.parse_equation("2*x + 5 = 15").unwrap();
    /// let x = Symbol::new("x").unwrap();
    /// let result = ctx.solve_with_steps(&equation, &x).unwrap();
    /// assert_eq!(result.steps.len(), 4);
    /// assert_eq!(result.steps[0].after.display.to_string(), "2*x = 15 - 5");
    /// assert_eq!(result.display_solution, "x = 5");
    /// ```
    pub fn solve_with_steps(
        &self,
        equation: &Equation,
        symbol: &Symbol,
    ) -> Result<SolveResult, MathError> {
        step::solve_with_steps(equation, symbol, self)
    }

    /// Solves a [`SolveRequest`] and returns a deterministic step trace.
    ///
    /// The request carries the initial equation state, target symbol,
    /// explanation level, resource limits, and an optional cancellation
    /// token. [`ExplanationLevel::Compact`] keeps the operation sentence for
    /// each step; [`ExplanationLevel::Detailed`] appends the rule statement.
    /// A cancelled solve returns [`MathError::Cancelled`] with no steps. A
    /// failed solve returns an empty step list, an
    /// [`FinalVerification::Unavailable`] status, and the error in
    /// [`SolveResult::error`].
    ///
    /// # Examples
    ///
    /// ```
    /// use tusi::symbolic::{Context, ExplanationLevel, MathState, SolveRequest, Symbol};
    ///
    /// let ctx = Context::new();
    /// let equation = ctx.parse_equation("2*x + 5 = 15").unwrap();
    /// let x = Symbol::new("x").unwrap();
    /// let request = SolveRequest::new(MathState::new(equation), x)
    ///     .with_explanation_level(ExplanationLevel::Detailed);
    /// let result = ctx.solve_request(&request);
    /// assert_eq!(result.display_solution, "x = 5");
    /// assert!(result.steps[0].explanation.contains(&result.steps[0].mathematical_rule.statement));
    /// ```
    pub fn solve_request(&self, request: &SolveRequest) -> SolveResult {
        let context = Context {
            assumptions: self.assumptions.clone(),
            limits: request.limits,
        };
        let mut result = match step::solve_with_steps_cancellable(
            &request.problem.equation,
            &request.target_variable,
            &context,
            request.cancel.as_ref(),
        ) {
            Ok(result) => result,
            Err(error) => {
                return SolveResult {
                    exact_solution: SolutionSet::Empty,
                    display_solution: String::new(),
                    steps: Vec::new(),
                    verification: FinalVerification::Unavailable {
                        reason: error.to_string(),
                    },
                    error: Some(error),
                };
            }
        };
        if request.explanation_level == ExplanationLevel::Detailed {
            for step in &mut result.steps {
                let statement = &step.mathematical_rule.statement;
                if !statement.is_empty() && !step.explanation.contains(statement) {
                    step.explanation = format!("{} {statement}", step.explanation);
                }
            }
        }
        result
    }

    /// Solves a linear system over the rationals.
    ///
    /// # Errors
    ///
    /// Returns [`MathError::Unsupported`] when an equation is not linear in
    /// the given symbols.
    pub fn solve_linear_system(
        &self,
        equations: &[Equation],
        symbols: &[Symbol],
    ) -> Result<LinearSystemSolution, MathError> {
        solve::solve_linear_system(equations, symbols)
    }
}
