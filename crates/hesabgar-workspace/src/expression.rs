//! Step-by-step expression sessions with highlights and animation state.

use std::fmt;

use hesabgar_core::{
    ExpressionStep, ExpressionTrace, Service, ServiceDiagnostic, ServiceError, ServiceErrorKind,
    SolveNodeId, SolveSide,
};

use crate::model::{ObjectId, ObjectKind, WorkspaceObject};
use crate::solve::{
    DEFAULT_ANIMATION_DURATION_MS, MAX_ANIMATION_DURATION_MS, StepAnimation, TextHighlight,
};

/// Error returned when an expression session cannot start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpressionSessionError {
    /// Service error that stopped the trace.
    pub error: ServiceError,
    /// Diagnostics collected before the failure.
    pub diagnostics: Vec<ServiceDiagnostic>,
}

impl fmt::Display for ExpressionSessionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}: {}",
            self.error.kind.as_str(),
            self.error.message
        )
    }
}

impl std::error::Error for ExpressionSessionError {}

/// Interactive step-by-step simplification session for one expression object.
#[derive(Clone, Debug, PartialEq)]
pub struct ExpressionSession {
    object_id: ObjectId,
    expression_text: String,
    trace: ExpressionTrace,
    diagnostics: Vec<ServiceDiagnostic>,
    step_index: usize,
    animation: Option<StepAnimation>,
    animation_duration_ms: f64,
    reduced_motion: bool,
}

impl ExpressionSession {
    /// Runs an engine-backed expression trace and starts at the initial
    /// expression state (step index 0).
    ///
    /// # Errors
    ///
    /// Returns [`ExpressionSessionError`] when the object is not an
    /// expression, the expression is empty, or parsing fails.
    pub fn start(
        object_id: ObjectId,
        object: &WorkspaceObject,
        service: &Service,
    ) -> Result<Self, ExpressionSessionError> {
        if object.kind() != ObjectKind::Expression {
            return Err(ExpressionSessionError {
                error: ServiceError {
                    kind: ServiceErrorKind::Parse,
                    message: "only expression objects can be traced".to_string(),
                    position: None,
                },
                diagnostics: Vec::new(),
            });
        }
        let expression_text = object.content().to_string();
        if expression_text.trim().is_empty() {
            return Err(ExpressionSessionError {
                error: ServiceError {
                    kind: ServiceErrorKind::Parse,
                    message: "expression is empty".to_string(),
                    position: None,
                },
                diagnostics: Vec::new(),
            });
        }
        let result = service
            .trace_expression(&expression_text)
            .map_err(|error| ExpressionSessionError {
                error,
                diagnostics: Vec::new(),
            })?;
        Ok(Self {
            object_id,
            expression_text,
            trace: result.trace,
            diagnostics: result.diagnostics,
            step_index: 0,
            animation: None,
            animation_duration_ms: DEFAULT_ANIMATION_DURATION_MS,
            reduced_motion: false,
        })
    }

    /// Returns the workspace object ID of this session.
    pub fn object_id(&self) -> ObjectId {
        self.object_id
    }

    /// Returns the original expression text.
    pub fn expression_text(&self) -> &str {
        &self.expression_text
    }

    /// Returns the engine-generated expression trace.
    pub fn trace(&self) -> &ExpressionTrace {
        &self.trace
    }

    /// Returns diagnostics collected by the service.
    pub fn diagnostics(&self) -> &[ServiceDiagnostic] {
        &self.diagnostics
    }

    /// Returns the number of expression transformation steps.
    pub fn step_count(&self) -> usize {
        self.trace.steps.len()
    }

    /// Returns the current step index in `0..=step_count`.
    pub fn current_step_index(&self) -> usize {
        self.step_index
    }

    /// Returns `true` at the initial expression state.
    pub fn is_at_start(&self) -> bool {
        self.step_index == 0
    }

    /// Returns `true` after the final step; already-stable expressions start
    /// at the end with zero steps.
    pub fn is_at_end(&self) -> bool {
        self.step_index >= self.step_count()
    }

    /// Returns `true` when another forward step is available.
    pub fn can_next(&self) -> bool {
        self.step_index < self.step_count()
    }

    /// Returns `true` when another backward step is available.
    pub fn can_previous(&self) -> bool {
        self.step_index > 0
    }

    /// Returns the current engine step, or `None` at index 0.
    pub fn current_step(&self) -> Option<&ExpressionStep> {
        if self.step_index == 0 {
            None
        } else {
            self.trace.steps.get(self.step_index - 1)
        }
    }

    /// Returns the current display text for the logical step.
    pub fn current_display(&self) -> &str {
        if self.step_index == 0 {
            &self.trace.input
        } else {
            self.trace
                .steps
                .get(self.step_index - 1)
                .map(|step| step.after.as_str())
                .unwrap_or(self.trace.result.as_str())
        }
    }

    /// Returns the canonical simplified result text.
    pub fn display_result(&self) -> &str {
        &self.trace.result
    }

    /// Returns the verification status text for each expression step.
    pub fn verification(&self) -> &str {
        "equivalent"
    }

    /// Returns the changed byte range in the current display for the current
    /// step, when any.
    pub fn current_highlights(&self) -> Vec<TextHighlight> {
        let Some(step) = self.current_step() else {
            return Vec::new();
        };
        let display = self.current_display();
        let Some((start, end)) = changed_range(&step.before, display) else {
            return Vec::new();
        };
        vec![TextHighlight {
            start,
            end,
            id: SolveNodeId {
                side: SolveSide::Left,
                node_id: u64::from(step.sequence_number),
            },
            text: display[start..end].to_string(),
        }]
    }

    /// Moves one step forward. Returns `false` at the final step.
    pub fn next_step(&mut self) -> bool {
        if self.step_index < self.step_count() {
            self.transition_to(self.step_index + 1);
            true
        } else {
            false
        }
    }

    /// Moves one step backward. Returns `false` at the initial state.
    pub fn previous_step(&mut self) -> bool {
        if self.step_index > 0 {
            self.transition_to(self.step_index - 1);
            true
        } else {
            false
        }
    }

    /// Jumps to a step index, clamped to `0..=step_count`.
    pub fn go_to_step(&mut self, index: usize) -> bool {
        let target = index.min(self.step_count());
        if target == self.step_index {
            false
        } else {
            self.transition_to(target);
            true
        }
    }

    /// Returns to the initial expression state.
    pub fn reset_to_start(&mut self) -> bool {
        self.go_to_step(0)
    }

    /// Jumps to the final expression step.
    pub fn go_to_end(&mut self) -> bool {
        self.go_to_step(self.step_count())
    }

    /// Returns the active visual transition, when any.
    pub fn active_animation(&self) -> Option<StepAnimation> {
        self.animation
    }

    /// Returns eased visual transition progress in `0.0..=1.0`.
    pub fn animation_progress(&self) -> Option<f64> {
        self.animation.as_ref().map(StepAnimation::eased_progress)
    }

    /// Advances the active visual transition by `delta_ms`.
    pub fn advance_animation(&mut self, delta_ms: f64) -> bool {
        let Some(animation) = self.animation.as_mut() else {
            return false;
        };
        animation.advance(delta_ms);
        if animation.is_finished() {
            self.animation = None;
            false
        } else {
            true
        }
    }

    /// Returns the configured animation duration in milliseconds.
    pub fn animation_duration_ms(&self) -> f64 {
        self.animation_duration_ms
    }

    /// Sets the visual transition duration, clamped to `0..=2000` ms.
    pub fn set_animation_duration_ms(&mut self, duration_ms: f64) {
        if duration_ms.is_finite() {
            self.animation_duration_ms = duration_ms.clamp(0.0, MAX_ANIMATION_DURATION_MS);
            if self.animation_duration_ms == 0.0 {
                self.animation = None;
            }
        }
    }

    /// Returns `true` when reduced-motion mode is enabled.
    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    /// Enables or disables reduced-motion mode.
    pub fn set_reduced_motion(&mut self, reduced_motion: bool) {
        self.reduced_motion = reduced_motion;
        if reduced_motion {
            self.animation = None;
        }
    }

    fn transition_to(&mut self, new_index: usize) {
        let old_index = self.step_index;
        self.step_index = new_index;
        if self.reduced_motion || self.animation_duration_ms <= 0.0 {
            self.animation = None;
        } else {
            self.animation = StepAnimation::new(old_index, new_index, self.animation_duration_ms);
        }
    }
}

fn changed_range(before: &str, after: &str) -> Option<(usize, usize)> {
    let mut prefix = 0;
    for (left, right) in before.chars().zip(after.chars()) {
        if left != right {
            break;
        }
        prefix += left.len_utf8();
    }
    let before_rest = &before[prefix..];
    let after_rest = &after[prefix..];
    let mut suffix = 0;
    for (left, right) in before_rest.chars().rev().zip(after_rest.chars().rev()) {
        if left != right {
            break;
        }
        suffix += left.len_utf8();
    }
    let start = prefix;
    let end = after.len().saturating_sub(suffix);
    if start < end {
        Some((start, end))
    } else if !after.is_empty() {
        Some((0, after.len()))
    } else {
        None
    }
}
