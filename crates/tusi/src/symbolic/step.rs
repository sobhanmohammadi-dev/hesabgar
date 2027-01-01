//! Step-by-step transformation records for equation solving.

use core::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::symbolic::Context;
use crate::symbolic::IdentityId;
use crate::symbolic::Limits;
use crate::symbolic::calculus::substitute;
use crate::symbolic::diagnostics::Span;
use crate::symbolic::display_state::{DisplayEquation, DisplayExpr, DisplayOp};
use crate::symbolic::expr::{Expr, Symbol, make_add, make_mul, negate_expr};
use crate::symbolic::node_id::{NodeId, NodeIdMap};
use crate::symbolic::poly::Polynomial;
use crate::symbolic::solve::{Equation, SolutionSet, rational_function, solve as solve_equation};
use crate::{BigRational, MathError, Zero};

/// Stable identifier of one transformation step.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StepId(String);

impl StepId {
    /// Creates a step identifier from text.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Returns the identifier text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for StepId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Stable identifier of a mathematical rule or justification.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RuleId(String);

impl RuleId {
    /// Creates a rule identifier from text.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Returns the identifier text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RuleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Side of an equation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EquationSide {
    /// Left side of the equation.
    Left,
    /// Right side of the equation.
    Right,
}

/// Node identifier qualified by its equation side.
///
/// Each side has its own state-local [`NodeIdMap`], so the same raw [`NodeId`]
/// value can occur on both sides. The side makes identifiers in a
/// [`ChangedRegion`] unique across the equation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RegionNodeId {
    /// Side of the equation that contains the node.
    pub side: EquationSide,
    /// State-local node identifier on that side.
    pub node_id: NodeId,
}

impl fmt::Display for RegionNodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.side {
            EquationSide::Left => write!(f, "lhs:{}", self.node_id.value()),
            EquationSide::Right => write!(f, "rhs:{}", self.node_id.value()),
        }
    }
}

/// Machine-readable description of the part of a state that changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangedRegion {
    /// Side-qualified node identifiers in the after state for changed
    /// subexpressions.
    pub node_ids: Vec<RegionNodeId>,
    /// Source spans in the input text when available.
    pub spans: Vec<Span>,
    /// Human-readable description of the changed region.
    pub description: String,
}

/// Structured operation performed by one step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Subtracts `value` from both sides.
    SubtractBothSides {
        /// Value subtracted from each side.
        value: Expr,
    },
    /// Adds `value` to both sides.
    AddBothSides {
        /// Value added to each side.
        value: Expr,
    },
    /// Multiplies both sides by `value`.
    MultiplyBothSides {
        /// Multiplier for each side.
        value: Expr,
    },
    /// Divides both sides by `value`.
    DivideBothSides {
        /// Nonzero divisor for each side.
        value: Expr,
        /// Why the divisor is known to be nonzero.
        nonzero_reason: String,
    },
    /// Evaluates arithmetic in the target region.
    EvaluateArithmetic {
        /// Region whose arithmetic was evaluated.
        target: ChangedRegion,
    },
    /// Collects like terms in the target region.
    CollectLikeTerms {
        /// Region whose terms were collected.
        target: ChangedRegion,
    },
    /// Factors the target expression.
    Factor {
        /// Region that was factored.
        target: ChangedRegion,
    },
    /// Expands the target expression.
    Expand {
        /// Region that was expanded.
        target: ChangedRegion,
    },
    /// Substitutes a symbol by a replacement expression.
    Substitute {
        /// Symbol replaced.
        symbol: Symbol,
        /// Replacement expression.
        replacement: Expr,
    },
    /// Applies a named algebraic identity.
    ApplyIdentity {
        /// Applied identity.
        identity: IdentityId,
        /// Region where the identity was applied.
        target: ChangedRegion,
    },
    /// Applies a bounded rewrite in the target region.
    Rewrite {
        /// Region that was rewritten.
        target: ChangedRegion,
    },
    /// Records a candidate solution from a branch such as a zero-product
    /// factor. The candidate still needs a check in the original equation.
    CandidateSolution {
        /// Candidate value for the target symbol.
        value: Expr,
    },
}

/// A rule or mathematical justification for one step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MathematicalRule {
    /// Stable rule identifier.
    pub id: RuleId,
    /// Human-readable mathematical statement of the rule.
    pub statement: String,
}

/// An assumption required for a step to stay valid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Condition {
    /// Expression that must satisfy the requirement.
    pub expression: Expr,
    /// Requirement such as `nonzero` or `real`.
    pub requirement: String,
}

/// Verification status for one transformation step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verification {
    /// The before and after states are mathematically equivalent.
    Equivalent,
    /// The step preserves the solution set of the equation.
    SolutionPreserving,
    /// A candidate solution still needs a check.
    CandidateNeedsCheck {
        /// Why the candidate check is still required.
        reason: String,
    },
    /// The step was not verified.
    NotVerified {
        /// Why verification was not completed.
        reason: String,
    },
}

/// Complete mathematical state before or after one transformation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MathState {
    /// Equation represented by this state.
    pub equation: Equation,
    /// State-local node identifiers for the left side.
    pub lhs_node_ids: NodeIdMap,
    /// State-local node identifiers for the right side.
    pub rhs_node_ids: NodeIdMap,
    /// Canonical text representation of the equation.
    pub serialized: String,
    /// Display form of the equation; keeps deferred arithmetic when available.
    pub display: DisplayEquation,
}

impl MathState {
    /// Creates a state and assigns state-local node identifiers.
    pub fn new(equation: Equation) -> Self {
        let display = DisplayEquation::canonical(&equation);
        Self::with_display(equation, display)
    }

    /// Creates a state with explicit display expressions for its sides.
    ///
    /// The canonical equation determines node IDs and `serialized`; the
    /// display expressions are presentation only and may keep arithmetic
    /// unevaluated.
    pub fn with_display(equation: Equation, display: DisplayEquation) -> Self {
        let lhs_node_ids = equation.lhs().node_ids();
        let rhs_node_ids = equation.rhs().node_ids();
        let serialized = format!("{} = {}", equation.lhs(), equation.rhs());
        Self {
            equation,
            lhs_node_ids,
            rhs_node_ids,
            serialized,
            display,
        }
    }

    /// Returns the side-qualified identifier of the left-side root node.
    pub fn left_root_id(&self) -> RegionNodeId {
        RegionNodeId {
            side: EquationSide::Left,
            node_id: self.lhs_node_ids.root_id(),
        }
    }

    /// Returns the side-qualified identifier of the right-side root node.
    pub fn right_root_id(&self) -> RegionNodeId {
        RegionNodeId {
            side: EquationSide::Right,
            node_id: self.rhs_node_ids.root_id(),
        }
    }

    /// Returns the subtree addressed by a side-qualified node identifier.
    ///
    /// Returns `None` when the raw identifier does not belong to the node
    /// map for that side.
    pub fn node(&self, id: RegionNodeId) -> Option<&Expr> {
        match id.side {
            EquationSide::Left => self.lhs_node_ids.node(id.node_id),
            EquationSide::Right => self.rhs_node_ids.node(id.node_id),
        }
    }
}

/// A node that keeps its identity across one transformation step.
///
/// Matching uses the equation side, child-index path, and canonical subtree
/// value. Nodes that move to another path or side are not linked yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedNode {
    /// Equation side containing the node.
    pub side: EquationSide,
    /// Node identifier in the before state.
    pub before: NodeId,
    /// Node identifier in the after state.
    pub after: NodeId,
    /// Child-index path from the side root.
    pub path: Vec<usize>,
}

/// One complete mathematical transformation step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// Stable identifier of this step.
    pub step_id: StepId,
    /// One-based position in the trace.
    pub sequence_number: u32,
    /// State before the transformation.
    pub before: MathState,
    /// Machine-readable region changed by the step.
    pub changed_region: ChangedRegion,
    /// Structured operation performed.
    pub operation: Operation,
    /// Mathematical rule that justifies the step.
    pub mathematical_rule: MathematicalRule,
    /// State after the transformation.
    pub after: MathState,
    /// Explanation of the transformation.
    pub explanation: String,
    /// Required conditions for the step.
    pub conditions: Vec<Condition>,
    /// Verification result for the step.
    pub verification: Verification,
    /// Whether this is the final step of the trace.
    pub is_final: bool,
}

impl Step {
    /// Returns node links for subtrees that stay the same across this step.
    ///
    /// Two nodes share identity when they have the same equation side, the
    /// same child-index path, and an equal canonical subtree in the before
    /// and after states. The result is deterministic and ordered by left
    /// side first, then pre-order within each side.
    pub fn shared_nodes(&self) -> Vec<SharedNode> {
        let mut shared = Vec::new();
        shared_side_nodes(
            EquationSide::Left,
            &self.before.lhs_node_ids,
            &self.after.lhs_node_ids,
            &mut shared,
        );
        shared_side_nodes(
            EquationSide::Right,
            &self.before.rhs_node_ids,
            &self.after.rhs_node_ids,
            &mut shared,
        );
        shared
    }
}

fn shared_side_nodes(
    side: EquationSide,
    before: &NodeIdMap,
    after: &NodeIdMap,
    shared: &mut Vec<SharedNode>,
) {
    for before_id in before.ids() {
        let Some(path) = before.path(before_id) else {
            continue;
        };
        let Some(after_id) = after.id_at(path) else {
            continue;
        };
        if before.node(before_id) == after.node(after_id) {
            shared.push(SharedNode {
                side,
                before: before_id,
                after: after_id,
                path: path.to_vec(),
            });
        }
    }
}

/// Verification status for the final solution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FinalVerification {
    /// The solution was checked against the original equation.
    VerifiedAgainstOriginal,
    /// Only part of the verification was possible.
    PartiallyVerified {
        /// Why verification is partial.
        reason: String,
    },
    /// Verification was not available.
    Unavailable {
        /// Why verification was not available.
        reason: String,
    },
}

/// Level of detail for step explanations.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExplanationLevel {
    /// Keep only the operation sentence for each step.
    #[default]
    Compact,
    /// Append the mathematical rule statement to each step explanation.
    Detailed,
}

/// Thread-safe cancellation flag for a solve request.
#[derive(Clone, Debug, Default)]
pub struct CancelToken {
    cancelled: Arc<AtomicBool>,
}

impl PartialEq for CancelToken {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.cancelled, &other.cancelled)
    }
}

impl Eq for CancelToken {}

impl CancelToken {
    /// Creates a new token that is not cancelled.
    pub fn new() -> Self {
        Self::default()
    }

    /// Requests cancellation. The solve stops at the next safe checkpoint.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Returns `true` after [`CancelToken::cancel`] was called.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// Request for solving an equation with a transformation trace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SolveRequest {
    /// Initial equation state.
    pub problem: MathState,
    /// Target variable to solve for.
    pub target_variable: Symbol,
    /// Requested explanation detail.
    pub explanation_level: ExplanationLevel,
    /// Resource limits used for the solve.
    pub limits: Limits,
    /// Optional cancellation flag checked before each step.
    pub cancel: Option<CancelToken>,
}

impl SolveRequest {
    /// Creates a request with compact explanations and default limits.
    pub fn new(problem: MathState, target_variable: Symbol) -> Self {
        Self {
            problem,
            target_variable,
            explanation_level: ExplanationLevel::Compact,
            limits: Limits::default(),
            cancel: None,
        }
    }

    /// Sets the explanation level and returns the request.
    pub fn with_explanation_level(mut self, level: ExplanationLevel) -> Self {
        self.explanation_level = level;
        self
    }

    /// Sets the resource limits and returns the request.
    pub fn with_limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// Sets a cancellation token and returns the request.
    pub fn with_cancellation(mut self, token: CancelToken) -> Self {
        self.cancel = Some(token);
        self
    }
}

/// Result of solving an equation with a transformation trace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SolveResult {
    /// Exact internal solution set.
    pub exact_solution: SolutionSet,
    /// Canonical display text for the solution.
    pub display_solution: String,
    /// Deterministic transformation steps.
    pub steps: Vec<Step>,
    /// Final verification status.
    pub verification: FinalVerification,
    /// Error reported in the result, when present.
    pub error: Option<MathError>,
}

fn linear_coefficients(
    expr: &Expr,
    symbol: &Symbol,
    operation: &'static str,
) -> Result<(BigRational, BigRational), MathError> {
    let (numerator, denominator) = rational_function(expr, symbol, operation)?;
    if !denominator.is_constant_polynomial() {
        return Err(MathError::Unsupported { operation });
    }
    let denominator_value = denominator.constant_term();
    if denominator_value.is_zero() {
        return Err(MathError::Domain {
            operation,
            detail: "equation denominator is zero",
        });
    }
    let inverse = denominator_value.reciprocal()?;
    let scaled = numerator * Polynomial::constant(inverse);
    if scaled.variables().iter().any(|variable| variable != symbol) {
        return Err(MathError::Unsupported { operation });
    }
    let (_, coefficients) = scaled.to_dense_univariate(operation)?;
    match coefficients.len() {
        0 => Ok((BigRational::ZERO, BigRational::ZERO)),
        1 => Ok((BigRational::ZERO, coefficients[0].clone())),
        2 => Ok((coefficients[1].clone(), coefficients[0].clone())),
        _ => Err(MathError::Unsupported { operation }),
    }
}

struct StepDetails {
    operation: Operation,
    mathematical_rule: MathematicalRule,
    explanation: String,
    conditions: Vec<Condition>,
    verification: Verification,
    changed_region: Option<ChangedRegion>,
}

fn push_span(spans: &mut Vec<Span>, span: Option<Span>) {
    if let Some(span) = span {
        if !spans.contains(&span) {
            spans.push(span);
        }
    }
}

fn equation_with_spans(lhs: Expr, rhs: Expr, source: &Equation) -> Equation {
    Equation::with_spans(lhs, rhs, source.lhs_span(), source.rhs_span())
}

fn check_cancel(cancel: Option<&CancelToken>) -> Result<(), MathError> {
    match cancel {
        Some(token) if token.is_cancelled() => Err(MathError::Cancelled),
        _ => Ok(()),
    }
}

fn record_step(sequence: u32, before: MathState, after: MathState, details: StepDetails) -> Step {
    let changed_region = match details.changed_region {
        Some(region) => region,
        None => {
            let mut node_ids = Vec::new();
            let mut spans = Vec::new();
            if before.equation.lhs() != after.equation.lhs() {
                node_ids.push(after.left_root_id());
                push_span(&mut spans, after.equation.lhs_span());
            }
            if before.equation.rhs() != after.equation.rhs() {
                node_ids.push(after.right_root_id());
                push_span(&mut spans, after.equation.rhs_span());
            }
            ChangedRegion {
                node_ids,
                spans,
                description: details.explanation.clone(),
            }
        }
    };
    Step {
        step_id: StepId::new(format!("step-{sequence}")),
        sequence_number: sequence,
        before,
        changed_region,
        operation: details.operation,
        mathematical_rule: details.mathematical_rule,
        after,
        explanation: details.explanation,
        conditions: details.conditions,
        verification: details.verification,
        is_final: false,
    }
}

fn evaluation_step(
    sequence: u32,
    equation: &Equation,
    before_display: DisplayEquation,
    deferred: &DisplayExpr,
    side: EquationSide,
) -> Step {
    let before = MathState::with_display(equation.clone(), before_display);
    let after_display = DisplayEquation::canonical(equation);
    let after = MathState::with_display(equation.clone(), after_display);
    let deferred_text = deferred.to_string();
    let node_id = match side {
        EquationSide::Left => after.left_root_id(),
        EquationSide::Right => after.right_root_id(),
    };
    let mut target_spans = Vec::new();
    let span = match side {
        EquationSide::Left => after.equation.lhs_span(),
        EquationSide::Right => after.equation.rhs_span(),
    };
    push_span(&mut target_spans, span);
    let target = ChangedRegion {
        node_ids: vec![node_id],
        spans: target_spans,
        description: deferred_text.clone(),
    };
    let side_name = match side {
        EquationSide::Left => "left",
        EquationSide::Right => "right",
    };
    record_step(
        sequence,
        before,
        after,
        StepDetails {
            operation: Operation::EvaluateArithmetic {
                target: target.clone(),
            },
            mathematical_rule: evaluate_rule(),
            explanation: format!("Evaluate {deferred_text} on the {side_name} side."),
            conditions: Vec::new(),
            verification: Verification::Equivalent,
            changed_region: Some(target),
        },
    )
}

fn deferred_display(
    before_side: &Expr,
    after_side: &Expr,
    op: DisplayOp,
    value: &Expr,
) -> (DisplayExpr, Option<DisplayExpr>) {
    if before_side.is_number() && value.is_number() {
        let deferred = DisplayExpr::binary(
            op,
            DisplayExpr::canonical(before_side.clone()),
            DisplayExpr::canonical(value.clone()),
        );
        (deferred.clone(), Some(deferred))
    } else {
        (DisplayExpr::canonical(after_side.clone()), None)
    }
}

fn evaluate_rule() -> MathematicalRule {
    MathematicalRule {
        id: RuleId::new("evaluate-arithmetic"),
        statement: "Evaluating arithmetic replaces an expression with its exact value.".to_string(),
    }
}

fn factorization_rule() -> MathematicalRule {
    MathematicalRule {
        id: RuleId::new("polynomial-factorization"),
        statement:
            "Factoring a polynomial replaces it with a product equal to the original polynomial."
                .to_string(),
    }
}

fn candidate_rule() -> MathematicalRule {
    MathematicalRule {
        id: RuleId::new("zero-product-property"),
        statement: "If a product is zero, then at least one factor is zero.".to_string(),
    }
}

fn quadratic_formula_rule() -> MathematicalRule {
    MathematicalRule {
        id: RuleId::new("quadratic-formula"),
        statement: "The quadratic formula gives the real roots of a*x^2 + b*x + c = 0 as x = (-b ± sqrt(b^2 - 4*a*c)) / (2*a).".to_string(),
    }
}

fn subtract_rule() -> MathematicalRule {
    MathematicalRule {
        id: RuleId::new("equality-subtract-both-sides"),
        statement: "Subtracting the same value from both sides preserves the solution set."
            .to_string(),
    }
}

fn add_rule() -> MathematicalRule {
    MathematicalRule {
        id: RuleId::new("equality-add-both-sides"),
        statement: "Adding the same value to both sides preserves the solution set.".to_string(),
    }
}

fn divide_rule() -> MathematicalRule {
    MathematicalRule {
        id: RuleId::new("equality-divide-both-sides"),
        statement: "Dividing both sides by a nonzero value preserves the solution set.".to_string(),
    }
}

pub(crate) fn solve_with_steps(
    equation: &Equation,
    symbol: &Symbol,
    ctx: &Context,
) -> Result<SolveResult, MathError> {
    solve_with_steps_cancellable(equation, symbol, ctx, None)
}

pub(crate) fn solve_with_steps_cancellable(
    equation: &Equation,
    symbol: &Symbol,
    ctx: &Context,
    cancel: Option<&CancelToken>,
) -> Result<SolveResult, MathError> {
    check_cancel(cancel)?;
    match linear_solve_with_steps(equation, symbol, ctx, cancel) {
        Ok(result) => Ok(result),
        Err(MathError::Unsupported {
            operation: "Context::solve_with_steps",
        }) => non_linear_solve_with_steps(equation, symbol, ctx, cancel),
        Err(other) => Err(other),
    }
}

fn linear_factor_for_root(
    factors: &[Polynomial],
    root: &Expr,
    operation: &'static str,
) -> Option<String> {
    for factor in factors {
        let Ok((_, coefficients)) = factor.to_dense_univariate(operation) else {
            continue;
        };
        if coefficients.len() == 2 {
            let candidate = -coefficients[0].clone() / coefficients[1].clone();
            if Expr::from_big_rational(candidate) == *root {
                return Some(factor.to_expr().to_string());
            }
        }
    }
    None
}

fn verify_candidate(equation: &Equation, symbol: &Symbol, root: &Expr, ctx: &Context) -> bool {
    let substituted = substitute(&equation.difference(), symbol, root);
    ctx.simplify(&substituted).is_zero()
}

fn non_linear_solve_with_steps(
    equation: &Equation,
    symbol: &Symbol,
    ctx: &Context,
    cancel: Option<&CancelToken>,
) -> Result<SolveResult, MathError> {
    check_cancel(cancel)?;
    let operation = "Context::solve_with_steps";
    let difference = equation.difference();
    let polynomial = Polynomial::from_expr_bounded(&difference, ctx.limits().max_expansion_terms)
        .map_err(|_| MathError::Unsupported { operation })?;
    if polynomial
        .variables()
        .iter()
        .any(|variable| variable != symbol)
    {
        return Err(MathError::Unsupported { operation });
    }
    let Some(degree) = polynomial.degree() else {
        return Err(MathError::Unsupported { operation });
    };
    if degree < 2 {
        return Err(MathError::Unsupported { operation });
    }
    let factorization = polynomial
        .factor_with_content()
        .map_err(|_| MathError::Unsupported { operation })?;
    if factorization.factors().is_empty() {
        return Err(MathError::Unsupported { operation });
    }
    let has_non_linear_factor = factorization
        .factors()
        .iter()
        .any(|factor| factor.degree().unwrap_or(0) > 1);
    if has_non_linear_factor && degree != 2 {
        return Err(MathError::Unsupported { operation });
    }
    let solution = solve_equation(equation, symbol, ctx)?;
    let SolutionSet::Finite(mut candidates) = solution else {
        return Err(MathError::Unsupported { operation });
    };
    if candidates.is_empty() {
        return Err(MathError::Unsupported { operation });
    }
    if has_non_linear_factor {
        candidates = candidates
            .iter()
            .map(|candidate| ctx.simplify(candidate))
            .collect();
        candidates.sort();
        candidates.dedup();
        if candidates
            .iter()
            .any(|candidate| !verify_candidate(equation, symbol, candidate, ctx))
        {
            return Err(MathError::Unsupported { operation });
        }
    }

    let variable = Expr::symbol(symbol.clone());
    let mut current = equation.clone();
    let mut current_display = DisplayEquation::canonical(&current);
    let mut steps = Vec::new();
    let mut sequence = 1_u32;

    if !equation.rhs().is_zero() {
        check_cancel(cancel)?;
        let after = equation_with_spans(difference.clone(), Expr::zero(), equation);
        let after_display = DisplayEquation::canonical(&after);
        let before = MathState::with_display(current.clone(), current_display.clone());
        let after_state = MathState::with_display(after.clone(), after_display.clone());
        steps.push(record_step(
            sequence,
            before,
            after_state,
            StepDetails {
                operation: Operation::SubtractBothSides {
                    value: equation.rhs().clone(),
                },
                mathematical_rule: subtract_rule(),
                explanation: format!("Subtract {} from both sides.", equation.rhs()),
                conditions: Vec::new(),
                verification: Verification::Equivalent,
                changed_region: None,
            },
        ));
        current = after;
        current_display = after_display;
        sequence += 1;
    }

    let factored_expr = factorization.to_expr();
    if !has_non_linear_factor && (*current.lhs() != factored_expr || !current.rhs().is_zero()) {
        check_cancel(cancel)?;
        let after = equation_with_spans(factored_expr.clone(), Expr::zero(), &current);
        let after_display = DisplayEquation::canonical(&after);
        let after_state = MathState::with_display(after.clone(), after_display.clone());
        let explanation = format!("Factor the left side as {factored_expr}.");
        let mut target_spans = Vec::new();
        push_span(&mut target_spans, after_state.equation.lhs_span());
        let target = ChangedRegion {
            node_ids: vec![after_state.left_root_id()],
            spans: target_spans,
            description: explanation.clone(),
        };
        let before = MathState::with_display(current.clone(), current_display.clone());
        steps.push(record_step(
            sequence,
            before,
            after_state,
            StepDetails {
                operation: Operation::Factor {
                    target: target.clone(),
                },
                mathematical_rule: factorization_rule(),
                explanation,
                conditions: Vec::new(),
                verification: Verification::Equivalent,
                changed_region: Some(target),
            },
        ));
        current = after;
        current_display = after_display;
        sequence += 1;
    }

    let branch_before = MathState::with_display(current.clone(), current_display.clone());
    for root in &candidates {
        check_cancel(cancel)?;
        let (rule, explanation) = if has_non_linear_factor {
            (
                quadratic_formula_rule(),
                format!(
                    "Apply the quadratic formula to get candidate {} = {root}.",
                    symbol.name()
                ),
            )
        } else {
            let factor_text = linear_factor_for_root(factorization.factors(), root, operation);
            let explanation = match factor_text {
                Some(factor) => format!(
                    "Set {factor} = 0 to get candidate {} = {root}.",
                    symbol.name()
                ),
                None => format!(
                    "The zero-product property gives candidate {} = {root}.",
                    symbol.name()
                ),
            };
            (candidate_rule(), explanation)
        };
        let after_equation = equation_with_spans(variable.clone(), root.clone(), &current);
        let after_display = DisplayEquation::canonical(&after_equation);
        let after_state = MathState::with_display(after_equation, after_display);
        steps.push(record_step(
            sequence,
            branch_before.clone(),
            after_state,
            StepDetails {
                operation: Operation::CandidateSolution {
                    value: root.clone(),
                },
                mathematical_rule: rule,
                explanation,
                conditions: Vec::new(),
                verification: Verification::CandidateNeedsCheck {
                    reason: "the candidate must be checked in the original equation".to_string(),
                },
                changed_region: None,
            },
        ));
        sequence += 1;
    }

    if let Some(last) = steps.last_mut() {
        last.is_final = true;
    }

    let all_verified = candidates
        .iter()
        .all(|root| verify_candidate(equation, symbol, root, ctx));
    let verification = if all_verified {
        FinalVerification::VerifiedAgainstOriginal
    } else {
        FinalVerification::PartiallyVerified {
            reason: "one or more candidates did not simplify to zero in the original equation"
                .to_string(),
        }
    };
    let solutions_text = candidates
        .iter()
        .map(|root| format!("{} = {root}", symbol.name()))
        .collect::<Vec<_>>()
        .join(" or ");
    Ok(SolveResult {
        exact_solution: SolutionSet::Finite(candidates),
        display_solution: solutions_text,
        steps,
        verification,
        error: None,
    })
}

fn linear_solve_with_steps(
    equation: &Equation,
    symbol: &Symbol,
    ctx: &Context,
    cancel: Option<&CancelToken>,
) -> Result<SolveResult, MathError> {
    check_cancel(cancel)?;
    let operation = "Context::solve_with_steps";
    let (left_coefficient, left_constant) = linear_coefficients(equation.lhs(), symbol, operation)?;
    let (right_coefficient, right_constant) =
        linear_coefficients(equation.rhs(), symbol, operation)?;
    let coefficient = left_coefficient - right_coefficient.clone();
    if coefficient.is_zero() {
        return Err(MathError::Unsupported { operation });
    }
    let constant = left_constant.clone() - right_constant;
    let root = -constant / coefficient.clone();
    let root_expr = Expr::from_big_rational(root);
    let substituted = substitute(&equation.difference(), symbol, &root_expr);
    let verified = ctx.simplify(&substituted).is_zero();

    let variable = Expr::symbol(symbol.clone());
    let mut current = equation.clone();
    let mut current_display = DisplayEquation::canonical(&current);
    let mut steps = Vec::new();
    let mut sequence = 1_u32;

    if !right_coefficient.is_zero() {
        check_cancel(cancel)?;
        let value = make_mul(vec![
            Expr::from_big_rational(right_coefficient.clone()),
            variable.clone(),
        ]);
        let after = equation_with_spans(
            make_add(vec![current.lhs().clone(), negate_expr(value.clone())]),
            make_add(vec![current.rhs().clone(), negate_expr(value.clone())]),
            &current,
        );
        let after_display = DisplayEquation::canonical(&after);
        let before = MathState::with_display(current.clone(), current_display.clone());
        let after_state = MathState::with_display(after.clone(), after_display.clone());
        steps.push(record_step(
            sequence,
            before,
            after_state,
            StepDetails {
                operation: Operation::SubtractBothSides {
                    value: value.clone(),
                },
                mathematical_rule: subtract_rule(),
                explanation: format!("Subtract {value} from both sides."),
                conditions: Vec::new(),
                verification: Verification::Equivalent,
                changed_region: None,
            },
        ));
        current = after;
        current_display = after_display;
        sequence += 1;
    }

    if !left_constant.is_zero() {
        check_cancel(cancel)?;
        let positive = !left_constant.numerator().is_negative();
        let magnitude = if positive {
            left_constant.clone()
        } else {
            -left_constant.clone()
        };
        let value = Expr::from_big_rational(magnitude);
        let after = if positive {
            equation_with_spans(
                make_add(vec![current.lhs().clone(), negate_expr(value.clone())]),
                make_add(vec![current.rhs().clone(), negate_expr(value.clone())]),
                &current,
            )
        } else {
            equation_with_spans(
                make_add(vec![current.lhs().clone(), value.clone()]),
                make_add(vec![current.rhs().clone(), value.clone()]),
                &current,
            )
        };
        let (operation_step, rule, explanation) = if positive {
            (
                Operation::SubtractBothSides {
                    value: value.clone(),
                },
                subtract_rule(),
                format!("Subtract {value} from both sides."),
            )
        } else {
            (
                Operation::AddBothSides {
                    value: value.clone(),
                },
                add_rule(),
                format!("Add {value} to both sides."),
            )
        };
        let display_op = if positive {
            DisplayOp::Subtract
        } else {
            DisplayOp::Add
        };
        let (deferred_rhs, deferred) =
            deferred_display(current.rhs(), after.rhs(), display_op, &value);
        let after_display =
            DisplayEquation::new(DisplayExpr::canonical(after.lhs().clone()), deferred_rhs);
        let before = MathState::with_display(current.clone(), current_display.clone());
        let after_state = MathState::with_display(after.clone(), after_display.clone());
        steps.push(record_step(
            sequence,
            before,
            after_state,
            StepDetails {
                operation: operation_step,
                mathematical_rule: rule,
                explanation,
                conditions: Vec::new(),
                verification: Verification::Equivalent,
                changed_region: None,
            },
        ));
        current = after;
        sequence += 1;
        if let Some(deferred_expr) = deferred {
            steps.push(evaluation_step(
                sequence,
                &current,
                after_display,
                &deferred_expr,
                EquationSide::Right,
            ));
            current_display = DisplayEquation::canonical(&current);
            sequence += 1;
        } else {
            current_display = after_display;
        }
    }

    if coefficient != BigRational::ONE {
        check_cancel(cancel)?;
        let value = Expr::from_big_rational(coefficient.clone());
        let inverse = coefficient.reciprocal()?;
        let inverse_expr = Expr::from_big_rational(inverse);
        let after = equation_with_spans(
            make_mul(vec![current.lhs().clone(), inverse_expr.clone()]),
            make_mul(vec![current.rhs().clone(), inverse_expr]),
            &current,
        );
        let (deferred_rhs, deferred) =
            deferred_display(current.rhs(), after.rhs(), DisplayOp::Divide, &value);
        let after_display =
            DisplayEquation::new(DisplayExpr::canonical(after.lhs().clone()), deferred_rhs);
        let before = MathState::with_display(current.clone(), current_display.clone());
        let after_state = MathState::with_display(after.clone(), after_display.clone());
        steps.push(record_step(
            sequence,
            before,
            after_state,
            StepDetails {
                operation: Operation::DivideBothSides {
                    value: value.clone(),
                    nonzero_reason: "the coefficient of the target variable is nonzero".to_string(),
                },
                mathematical_rule: divide_rule(),
                explanation: format!("Divide both sides by {value}."),
                conditions: vec![Condition {
                    expression: value,
                    requirement: "nonzero".to_string(),
                }],
                verification: Verification::SolutionPreserving,
                changed_region: None,
            },
        ));
        current = after;
        if let Some(deferred_expr) = deferred {
            steps.push(evaluation_step(
                sequence + 1,
                &current,
                after_display,
                &deferred_expr,
                EquationSide::Right,
            ));
        }
    }

    if let Some(last) = steps.last_mut() {
        last.is_final = true;
    }

    let verification = if verified {
        FinalVerification::VerifiedAgainstOriginal
    } else {
        FinalVerification::PartiallyVerified {
            reason: "substitution into the original equation did not simplify to zero".to_string(),
        }
    };
    Ok(SolveResult {
        exact_solution: SolutionSet::Finite(vec![root_expr.clone()]),
        display_solution: format!("{} = {root_expr}", symbol.name()),
        steps,
        verification,
        error: None,
    })
}
