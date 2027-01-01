//! Typed, read-only views of engine-generated solve traces.

use std::fmt;

use tusi::symbolic::{
    ChangedRegion, Context, EquationSide, FinalVerification, MathState, Operation, Step,
    Verification,
};

use crate::model::{ServiceError, ServiceErrorKind, SolveOutput};

/// Side of an equation in a solve trace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SolveSide {
    /// Left-hand side.
    Left,
    /// Right-hand side.
    Right,
}

impl SolveSide {
    /// Returns the stable side label.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Left => "lhs",
            Self::Right => "rhs",
        }
    }
}

impl fmt::Display for SolveSide {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

fn side_from_tusi(side: EquationSide) -> SolveSide {
    match side {
        EquationSide::Left => SolveSide::Left,
        EquationSide::Right => SolveSide::Right,
    }
}

/// Side-qualified engine node identifier in a changed region.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SolveNodeId {
    /// Equation side containing the node.
    pub side: SolveSide,
    /// State-local node number on that side.
    pub node_id: u64,
}

impl fmt::Display for SolveNodeId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}", self.side.as_str(), self.node_id)
    }
}

/// Original-input byte span recorded by the engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SolveSpan {
    /// Inclusive start byte offset.
    pub start: usize,
    /// Exclusive end byte offset.
    pub end: usize,
}

/// One changed expression node with its canonical after-state text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SolveRegionTarget {
    /// Side-qualified node identifier.
    pub id: SolveNodeId,
    /// Canonical text of the node in the after state.
    pub text: String,
}

/// Machine-readable region changed by one solve step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SolveRegion {
    /// Side-qualified node identifiers in the after state.
    pub node_ids: Vec<SolveNodeId>,
    /// Node identifiers paired with their after-state canonical text.
    pub targets: Vec<SolveRegionTarget>,
    /// Original-input byte spans recorded for the region.
    pub spans: Vec<SolveSpan>,
    /// Human-readable region description.
    pub description: String,
}

/// A condition required by a solve step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SolveCondition {
    /// Condition expression text.
    pub expression: String,
    /// Requirement such as `nonzero`.
    pub requirement: String,
}

/// One engine-generated transformation step in a frontend-safe form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SolveStep {
    /// Stable step identifier.
    pub step_id: String,
    /// One-based trace position.
    pub sequence_number: u32,
    /// Canonical before-state equation text.
    pub before: String,
    /// Display before-state equation text, including deferred arithmetic.
    pub before_display: String,
    /// Canonical after-state equation text.
    pub after: String,
    /// Display after-state equation text, including deferred arithmetic.
    pub after_display: String,
    /// Changed region with node IDs, target texts, and source spans.
    pub changed_region: SolveRegion,
    /// Human-readable description of the structured operation.
    pub operation: String,
    /// Stable mathematical rule identifier.
    pub rule_id: String,
    /// Mathematical rule statement.
    pub rule_statement: String,
    /// Engine explanation; detailed requests include the rule statement.
    pub explanation: String,
    /// Required conditions for the step.
    pub conditions: Vec<SolveCondition>,
    /// Step verification status text.
    pub verification: String,
    /// `true` for the final step of the trace.
    pub is_final: bool,
}

/// Engine-generated solve trace for one equation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SolveTrace {
    /// Display solution text.
    pub display_solution: String,
    /// Canonical exact solution text.
    pub exact_solution: String,
    /// Final verification status text.
    pub verification: String,
    /// Ordered transformation steps.
    pub steps: Vec<SolveStep>,
}

impl SolveOutput {
    /// Parses the embedded engine result document into typed trace views.
    ///
    /// This is an additive v0.7.0 helper. The serialized
    /// `hesabgar-service-v1:` response and `tusi-step-v1:` document formats do
    /// not change.
    ///
    /// # Errors
    ///
    /// Returns a [`ServiceErrorKind::Serialization`] error when the embedded
    /// result document cannot be parsed.
    pub fn trace(&self) -> Result<SolveTrace, ServiceError> {
        let context = Context::new();
        let result = context
            .deserialize_solve_result(&self.result_document)
            .map_err(|error| ServiceError {
                kind: ServiceErrorKind::Serialization,
                message: format!("invalid solve trace: {error}"),
                position: None,
            })?;
        Ok(SolveTrace {
            display_solution: self.display_solution.clone(),
            exact_solution: self.exact_solution.clone(),
            verification: self.verification.clone(),
            steps: result.steps.iter().map(step_view).collect(),
        })
    }
}

fn step_view(step: &Step) -> SolveStep {
    SolveStep {
        step_id: step.step_id.as_str().to_string(),
        sequence_number: step.sequence_number,
        before: step.before.serialized.clone(),
        before_display: step.before.display.to_string(),
        after: step.after.serialized.clone(),
        after_display: step.after.display.to_string(),
        changed_region: region_view(&step.after, &step.changed_region),
        operation: operation_text(&step.operation),
        rule_id: step.mathematical_rule.id.as_str().to_string(),
        rule_statement: step.mathematical_rule.statement.clone(),
        explanation: step.explanation.clone(),
        conditions: step
            .conditions
            .iter()
            .map(|condition| SolveCondition {
                expression: condition.expression.to_string(),
                requirement: condition.requirement.clone(),
            })
            .collect(),
        verification: verification_text(&step.verification),
        is_final: step.is_final,
    }
}

fn region_view(state: &MathState, region: &ChangedRegion) -> SolveRegion {
    let mut node_ids = Vec::new();
    let mut targets = Vec::new();
    for region_id in &region.node_ids {
        let side = side_from_tusi(region_id.side);
        let id = SolveNodeId {
            side,
            node_id: region_id.node_id.value(),
        };
        let text = state
            .node(*region_id)
            .map(ToString::to_string)
            .unwrap_or_default();
        node_ids.push(id);
        targets.push(SolveRegionTarget { id, text });
    }
    SolveRegion {
        node_ids,
        targets,
        spans: region
            .spans
            .iter()
            .map(|span| SolveSpan {
                start: span.start(),
                end: span.end(),
            })
            .collect(),
        description: region.description.clone(),
    }
}

fn operation_text(operation: &Operation) -> String {
    match operation {
        Operation::SubtractBothSides { value } => {
            format!("subtract {value} from both sides")
        }
        Operation::AddBothSides { value } => format!("add {value} to both sides"),
        Operation::MultiplyBothSides { value } => {
            format!("multiply both sides by {value}")
        }
        Operation::DivideBothSides {
            value,
            nonzero_reason,
        } => format!("divide both sides by {value} ({nonzero_reason})"),
        Operation::EvaluateArithmetic { target } => {
            format!("evaluate arithmetic: {}", target.description)
        }
        Operation::CollectLikeTerms { target } => {
            format!("collect like terms: {}", target.description)
        }
        Operation::Factor { target } => format!("factor: {}", target.description),
        Operation::Expand { target } => format!("expand: {}", target.description),
        Operation::Substitute {
            symbol,
            replacement,
        } => {
            format!("substitute {symbol} with {replacement}")
        }
        Operation::ApplyIdentity { target, .. } => {
            format!("apply identity: {}", target.description)
        }
        Operation::Rewrite { target } => format!("rewrite: {}", target.description),
        Operation::CandidateSolution { value } => format!("candidate solution {value}"),
    }
}

fn verification_text(verification: &Verification) -> String {
    match verification {
        Verification::Equivalent => "equivalent".to_string(),
        Verification::SolutionPreserving => "solution_preserving".to_string(),
        Verification::CandidateNeedsCheck { reason } => {
            format!("candidate_needs_check: {reason}")
        }
        Verification::NotVerified { reason } => format!("not_verified: {reason}"),
    }
}

/// Final verification status text for a solve result.
pub fn final_verification_text(verification: &FinalVerification) -> String {
    match verification {
        FinalVerification::VerifiedAgainstOriginal => "verified_against_original".to_string(),
        FinalVerification::PartiallyVerified { reason } => {
            format!("partially_verified: {reason}")
        }
        FinalVerification::Unavailable { reason } => format!("unavailable: {reason}"),
    }
}
