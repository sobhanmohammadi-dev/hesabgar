//! Step-by-step transformation records for equation solving.

use core::fmt;

use crate::symbolic::Context;
use crate::symbolic::IdentityId;
use crate::symbolic::Limits;
use crate::symbolic::calculus::substitute;
use crate::symbolic::diagnostics::Span;
use crate::symbolic::expr::{Expr, Symbol, make_add, make_mul, negate_expr};
use crate::symbolic::node_id::{NodeId, NodeIdMap};
use crate::symbolic::poly::Polynomial;
use crate::symbolic::solve::{Equation, SolutionSet, rational_function};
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
}

impl MathState {
    /// Creates a state and assigns state-local node identifiers.
    pub fn new(equation: Equation) -> Self {
        let lhs_node_ids = equation.lhs().node_ids();
        let rhs_node_ids = equation.rhs().node_ids();
        let serialized = format!("{} = {}", equation.lhs(), equation.rhs());
        Self {
            equation,
            lhs_node_ids,
            rhs_node_ids,
            serialized,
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
}

impl SolveRequest {
    /// Creates a request with compact explanations and default limits.
    pub fn new(problem: MathState, target_variable: Symbol) -> Self {
        Self {
            problem,
            target_variable,
            explanation_level: ExplanationLevel::Compact,
            limits: Limits::default(),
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
}

fn record_step(sequence: u32, before: &Equation, after: Equation, details: StepDetails) -> Step {
    let before_state = MathState::new(before.clone());
    let after_state = MathState::new(after);
    let mut node_ids = Vec::new();
    if before.lhs() != after_state.equation.lhs() {
        node_ids.push(after_state.left_root_id());
    }
    if before.rhs() != after_state.equation.rhs() {
        node_ids.push(after_state.right_root_id());
    }
    let changed_region = ChangedRegion {
        node_ids,
        spans: Vec::new(),
        description: details.explanation.clone(),
    };
    Step {
        step_id: StepId::new(format!("step-{sequence}")),
        sequence_number: sequence,
        before: before_state,
        changed_region,
        operation: details.operation,
        mathematical_rule: details.mathematical_rule,
        after: after_state,
        explanation: details.explanation,
        conditions: details.conditions,
        verification: details.verification,
        is_final: false,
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
    let mut current = Equation::new(equation.lhs().clone(), equation.rhs().clone());
    let mut steps = Vec::new();
    let mut sequence = 1_u32;

    if !right_coefficient.is_zero() {
        let value = make_mul(vec![
            Expr::from_big_rational(right_coefficient.clone()),
            variable.clone(),
        ]);
        let after = Equation::new(
            make_add(vec![current.lhs().clone(), negate_expr(value.clone())]),
            make_add(vec![current.rhs().clone(), negate_expr(value.clone())]),
        );
        steps.push(record_step(
            sequence,
            &current,
            after.clone(),
            StepDetails {
                operation: Operation::SubtractBothSides {
                    value: value.clone(),
                },
                mathematical_rule: subtract_rule(),
                explanation: format!("Subtract {value} from both sides."),
                conditions: Vec::new(),
                verification: Verification::Equivalent,
            },
        ));
        current = after;
        sequence += 1;
    }

    if !left_constant.is_zero() {
        let positive = !left_constant.numerator().is_negative();
        let magnitude = if positive {
            left_constant.clone()
        } else {
            -left_constant.clone()
        };
        let value = Expr::from_big_rational(magnitude);
        let after = if positive {
            Equation::new(
                make_add(vec![current.lhs().clone(), negate_expr(value.clone())]),
                make_add(vec![current.rhs().clone(), negate_expr(value.clone())]),
            )
        } else {
            Equation::new(
                make_add(vec![current.lhs().clone(), value.clone()]),
                make_add(vec![current.rhs().clone(), value.clone()]),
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
        steps.push(record_step(
            sequence,
            &current,
            after.clone(),
            StepDetails {
                operation: operation_step,
                mathematical_rule: rule,
                explanation,
                conditions: Vec::new(),
                verification: Verification::Equivalent,
            },
        ));
        current = after;
        sequence += 1;
    }

    if coefficient != BigRational::ONE {
        let value = Expr::from_big_rational(coefficient.clone());
        let inverse = coefficient.reciprocal()?;
        let inverse_expr = Expr::from_big_rational(inverse);
        let after = Equation::new(
            make_mul(vec![current.lhs().clone(), inverse_expr.clone()]),
            make_mul(vec![current.rhs().clone(), inverse_expr]),
        );
        steps.push(record_step(
            sequence,
            &current,
            after.clone(),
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
            },
        ));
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
