//! Step-by-step expression simplification traces over the Tusi public API.

use crate::model::{ServiceDiagnostic, ServiceError};
use crate::service::Service;

/// One engine-generated expression transformation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpressionStep {
    /// Stable step identifier such as `expr-step-1`.
    pub step_id: String,
    /// One-based trace position.
    pub sequence_number: u32,
    /// Expression text before the step.
    pub before: String,
    /// Expression text after the step.
    pub after: String,
    /// Human-readable operation.
    pub operation: String,
    /// Stable rule identifier.
    pub rule_id: String,
    /// Mathematical rule statement.
    pub rule_statement: String,
    /// Detailed explanation including the rule statement.
    pub explanation: String,
    /// Step verification status text.
    pub verification: String,
    /// `true` for the final step of the trace.
    pub is_final: bool,
}

/// Engine-generated expression simplification trace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpressionTrace {
    /// Trimmed input expression text.
    pub input: String,
    /// Canonical simplified result text.
    pub result: String,
    /// Ordered transformation steps.
    pub steps: Vec<ExpressionStep>,
}

/// Expression trace together with validation diagnostics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpressionTraceResult {
    /// Typed expression trace.
    pub trace: ExpressionTrace,
    /// Diagnostics collected while parsing and validating the input.
    pub diagnostics: Vec<ServiceDiagnostic>,
}

impl Service {
    /// Runs a step-by-step expression simplification through the public Tusi
    /// API and returns each observed expression change.
    ///
    /// The trace records input normalization when parsing changes the text,
    /// then records each single-pass guarded simplification that changes the
    /// canonical expression. The final step always has `after == result`.
    /// Expressions that are already canonical and stable return no steps.
    ///
    /// # Errors
    ///
    /// Returns a parse error for empty or invalid expression text.
    pub fn trace_expression(
        &self,
        expression: &str,
    ) -> Result<ExpressionTraceResult, ServiceError> {
        let parsed = self
            .context()
            .parse(expression)
            .map_err(ServiceError::from_parse)?;
        let mut diagnostics = Vec::new();
        for diagnostic in self.context().validate(&parsed) {
            diagnostics.push(ServiceDiagnostic::from_tusi(&diagnostic));
        }
        let input = expression.trim().to_string();
        let canonical_input = parsed.to_string();
        let mut steps = Vec::new();
        if input != canonical_input {
            push_step(
                &mut steps,
                input.clone(),
                canonical_input.clone(),
                "normalize expression",
                "parse-normalize",
                "Canonical form sorts terms and folds numeric coefficients.",
            );
        }
        let mut current = parsed;
        let max_passes = self.context().limits().max_simplify_passes.max(1);
        for _ in 0..max_passes {
            let next = self.context().simplify_once(&current);
            if next == current {
                break;
            }
            push_step(
                &mut steps,
                current.to_string(),
                next.to_string(),
                "simplify expression",
                "guarded-simplification",
                "Apply guarded algebraic simplification rules.",
            );
            current = next;
        }
        let result = current.to_string();
        if let Some(last) = steps.last_mut() {
            last.is_final = true;
        }
        Ok(ExpressionTraceResult {
            trace: ExpressionTrace {
                input,
                result,
                steps,
            },
            diagnostics,
        })
    }
}

fn push_step(
    steps: &mut Vec<ExpressionStep>,
    before: String,
    after: String,
    operation: &str,
    rule_id: &str,
    rule_statement: &str,
) {
    let sequence_number = steps.len() as u32 + 1;
    steps.push(ExpressionStep {
        step_id: format!("expr-step-{sequence_number}"),
        sequence_number,
        before: before.clone(),
        after: after.clone(),
        operation: operation.to_string(),
        rule_id: rule_id.to_string(),
        rule_statement: rule_statement.to_string(),
        explanation: format!("{operation}: {before} = {after}. {rule_statement}"),
        verification: "equivalent".to_string(),
        is_final: false,
    });
}
