//! Interactive solve sessions, step navigation, highlights, and animation state.

use std::fmt;

use hesabgar_core::{
    Explanation, Service, ServiceDiagnostic, ServiceError, ServiceErrorKind, ServiceOutcome,
    ServiceRequest, ServiceResponse, ServiceResult, SolveNodeId, SolveSide, SolveStep, SolveTrace,
};

use crate::model::{ObjectId, ObjectKind, WorkspaceObject};

/// Default visual transition duration in milliseconds.
pub const DEFAULT_ANIMATION_DURATION_MS: f64 = 240.0;

/// Maximum visual transition duration in milliseconds.
pub const MAX_ANIMATION_DURATION_MS: f64 = 2000.0;

/// Error returned when a solve session cannot start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SolveSessionError {
    /// Service error that stopped the solve.
    pub error: ServiceError,
    /// Diagnostics collected before the failure.
    pub diagnostics: Vec<ServiceDiagnostic>,
}

impl fmt::Display for SolveSessionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}: {}",
            self.error.kind.as_str(),
            self.error.message
        )
    }
}

impl std::error::Error for SolveSessionError {}

/// Visual transition state for one step change.
///
/// The animation is presentation state only. The session changes its logical
/// step index immediately; animation progress never changes mathematical
/// state, step text, highlights, or verification data.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepAnimation {
    /// Step index before the transition.
    pub from_step: usize,
    /// Step index after the transition.
    pub to_step: usize,
    /// Elapsed animation time in milliseconds.
    pub elapsed_ms: f64,
    /// Total animation duration in milliseconds.
    pub duration_ms: f64,
}

impl StepAnimation {
    /// Creates a transition when the duration is finite and positive.
    pub fn new(from_step: usize, to_step: usize, duration_ms: f64) -> Option<Self> {
        if !duration_ms.is_finite() || duration_ms <= 0.0 {
            return None;
        }
        Some(Self {
            from_step,
            to_step,
            elapsed_ms: 0.0,
            duration_ms: duration_ms.min(MAX_ANIMATION_DURATION_MS),
        })
    }

    /// Returns linear progress in `0.0..=1.0`.
    pub fn progress(&self) -> f64 {
        if self.duration_ms <= 0.0 {
            1.0
        } else {
            (self.elapsed_ms / self.duration_ms).clamp(0.0, 1.0)
        }
    }

    /// Returns smoothstep-eased progress in `0.0..=1.0`.
    pub fn eased_progress(&self) -> f64 {
        let progress = self.progress();
        progress * progress * (3.0 - 2.0 * progress)
    }

    /// Advances elapsed time, ignoring non-finite or non-positive deltas.
    pub fn advance(&mut self, delta_ms: f64) {
        if delta_ms.is_finite() && delta_ms > 0.0 {
            self.elapsed_ms = (self.elapsed_ms + delta_ms).min(self.duration_ms);
        }
    }

    /// Returns `true` when elapsed time reached the duration.
    pub fn is_finished(&self) -> bool {
        self.elapsed_ms >= self.duration_ms
    }
}

/// Byte range in the current equation display tied to one engine node ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextHighlight {
    /// Inclusive start byte offset in the current display text.
    pub start: usize,
    /// Exclusive end byte offset in the current display text.
    pub end: usize,
    /// Engine node ID from the step changed region.
    pub id: SolveNodeId,
    /// Highlighted substring text.
    pub text: String,
}

/// One contiguous text segment with a highlight flag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextSegment {
    /// Segment text.
    pub text: String,
    /// `true` when this segment is inside a highlight range.
    pub highlighted: bool,
}

/// Splits text into plain and highlighted segments.
///
/// Invalid, out-of-range, and non-char-boundary ranges are ignored. Overlapping
/// ranges merge. The returned segments concatenate back to the input text.
pub fn highlight_segments(text: &str, highlights: &[TextHighlight]) -> Vec<TextSegment> {
    let mut ranges: Vec<(usize, usize)> = highlights
        .iter()
        .filter_map(|highlight| {
            if highlight.start < highlight.end
                && highlight.end <= text.len()
                && text.is_char_boundary(highlight.start)
                && text.is_char_boundary(highlight.end)
            {
                Some((highlight.start, highlight.end))
            } else {
                None
            }
        })
        .collect();
    ranges.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (start, end) in ranges {
        if let Some(last) = merged.last_mut() {
            if start <= last.1 {
                last.1 = last.1.max(end);
                continue;
            }
        }
        merged.push((start, end));
    }
    let mut segments = Vec::new();
    let mut cursor = 0;
    for (start, end) in merged {
        if start > cursor {
            segments.push(TextSegment {
                text: text[cursor..start].to_string(),
                highlighted: false,
            });
        }
        segments.push(TextSegment {
            text: text[start..end].to_string(),
            highlighted: true,
        });
        cursor = end;
    }
    if cursor < text.len() {
        segments.push(TextSegment {
            text: text[cursor..].to_string(),
            highlighted: false,
        });
    }
    segments
}

/// Interactive step-by-step solve session for one equation object.
#[derive(Clone, Debug, PartialEq)]
pub struct SolveSession {
    object_id: ObjectId,
    equation_text: String,
    symbol: String,
    trace: SolveTrace,
    diagnostics: Vec<ServiceDiagnostic>,
    initial_display: String,
    step_index: usize,
    animation: Option<StepAnimation>,
    animation_duration_ms: f64,
    reduced_motion: bool,
}

impl SolveSession {
    /// Runs a detailed solve through `hesabgar-core` and starts at the initial
    /// equation state (step index 0).
    ///
    /// # Errors
    ///
    /// Returns [`SolveSessionError`] when the object is not an equation, the
    /// equation is empty, the service fails, or the embedded trace document is
    /// invalid.
    pub fn start(
        object_id: ObjectId,
        object: &WorkspaceObject,
        symbol: &str,
        service: &Service,
    ) -> Result<Self, SolveSessionError> {
        if object.kind() != ObjectKind::Equation {
            return Err(SolveSessionError {
                error: ServiceError {
                    kind: ServiceErrorKind::Parse,
                    message: "only equation objects can be solved".to_string(),
                    position: None,
                },
                diagnostics: Vec::new(),
            });
        }
        let equation_text = object.content().to_string();
        if equation_text.trim().is_empty() {
            return Err(SolveSessionError {
                error: ServiceError {
                    kind: ServiceErrorKind::Parse,
                    message: "equation is empty".to_string(),
                    position: None,
                },
                diagnostics: Vec::new(),
            });
        }
        let request = ServiceRequest::Solve {
            equation: equation_text.trim().to_string(),
            symbol: symbol.to_string(),
            explanation: Explanation::Detailed,
        };
        let ServiceResponse {
            outcome,
            diagnostics,
        } = service.execute(&request);
        match outcome {
            ServiceOutcome::Success(ServiceResult::Solve(output)) => {
                let trace = output.trace().map_err(|error| SolveSessionError {
                    error,
                    diagnostics: diagnostics.clone(),
                })?;
                let initial_display = trace
                    .steps
                    .first()
                    .map(|step| step.before_display.clone())
                    .unwrap_or_else(|| equation_text.clone());
                Ok(Self {
                    object_id,
                    equation_text,
                    symbol: symbol.to_string(),
                    trace,
                    diagnostics,
                    initial_display,
                    step_index: 0,
                    animation: None,
                    animation_duration_ms: DEFAULT_ANIMATION_DURATION_MS,
                    reduced_motion: false,
                })
            }
            ServiceOutcome::Success(_) => Err(SolveSessionError {
                error: ServiceError::serialization("service returned an unexpected result kind"),
                diagnostics,
            }),
            ServiceOutcome::Failure(error) => Err(SolveSessionError { error, diagnostics }),
        }
    }

    /// Returns the workspace object ID of this session.
    pub fn object_id(&self) -> ObjectId {
        self.object_id
    }

    /// Returns the original equation text.
    pub fn equation_text(&self) -> &str {
        &self.equation_text
    }

    /// Returns the target symbol used for solving.
    pub fn symbol(&self) -> &str {
        &self.symbol
    }

    /// Returns the parsed engine trace.
    pub fn trace(&self) -> &SolveTrace {
        &self.trace
    }

    /// Returns diagnostics collected by the service.
    pub fn diagnostics(&self) -> &[ServiceDiagnostic] {
        &self.diagnostics
    }

    /// Returns the number of engine transformation steps.
    pub fn step_count(&self) -> usize {
        self.trace.steps.len()
    }

    /// Returns the current step index in `0..=step_count`.
    ///
    /// Index 0 is the initial equation state before any step.
    pub fn current_step_index(&self) -> usize {
        self.step_index
    }

    /// Returns `true` at the initial equation state.
    pub fn is_at_start(&self) -> bool {
        self.step_index == 0
    }

    /// Returns `true` after the final engine step.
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
    pub fn current_step(&self) -> Option<&SolveStep> {
        if self.step_index == 0 {
            None
        } else {
            self.trace.steps.get(self.step_index - 1)
        }
    }

    /// Returns the exact display equation for the current logical step.
    pub fn current_display(&self) -> &str {
        if self.step_index == 0 {
            &self.initial_display
        } else {
            self.trace
                .steps
                .get(self.step_index - 1)
                .map(|step| step.after_display.as_str())
                .unwrap_or(&self.initial_display)
        }
    }

    /// Returns the final display solution text from the engine.
    pub fn display_solution(&self) -> &str {
        &self.trace.display_solution
    }

    /// Returns the final verification status text from the engine.
    pub fn verification(&self) -> &str {
        &self.trace.verification
    }

    /// Returns highlight byte ranges for the current step in
    /// [`SolveSession::current_display`].
    pub fn current_highlights(&self) -> Vec<TextHighlight> {
        self.current_step()
            .map(|step| highlights_for_step(step, self.current_display()))
            .unwrap_or_default()
    }

    /// Moves one step forward.
    ///
    /// Returns `false` at the final step.
    pub fn next_step(&mut self) -> bool {
        if self.step_index < self.step_count() {
            self.transition_to(self.step_index + 1);
            true
        } else {
            false
        }
    }

    /// Moves one step backward.
    ///
    /// Returns `false` at the initial state.
    pub fn previous_step(&mut self) -> bool {
        if self.step_index > 0 {
            self.transition_to(self.step_index - 1);
            true
        } else {
            false
        }
    }

    /// Jumps to a step index, clamped to `0..=step_count`.
    ///
    /// Returns `false` when the clamped index equals the current index.
    pub fn go_to_step(&mut self, index: usize) -> bool {
        let target = index.min(self.step_count());
        if target == self.step_index {
            false
        } else {
            self.transition_to(target);
            true
        }
    }

    /// Returns to the initial equation state.
    pub fn reset_to_start(&mut self) -> bool {
        self.go_to_step(0)
    }

    /// Jumps to the final engine step.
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
    ///
    /// Returns `true` while an animation is still running. The logical step
    /// state never depends on animation progress.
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
    ///
    /// Non-finite values are ignored. A duration of zero disables animation.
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
    ///
    /// Enabling it cancels any active visual transition. Step navigation and
    /// highlights still work exactly the same.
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

fn highlights_for_step(step: &SolveStep, display: &str) -> Vec<TextHighlight> {
    let Some(equals) = display.find('=') else {
        return Vec::new();
    };
    let lhs = trim_range(display, 0..equals);
    let rhs = trim_range(display, (equals + 1)..display.len());
    let mut highlights = Vec::new();
    for target in &step.changed_region.targets {
        let side_range = match target.id.side {
            SolveSide::Left => lhs.clone(),
            SolveSide::Right => rhs.clone(),
        };
        let found = if target.text.is_empty() {
            None
        } else {
            display[side_range.clone()]
                .find(&target.text)
                .map(|offset| {
                    let start = side_range.start + offset;
                    start..(start + target.text.len())
                })
        };
        let range = found.unwrap_or(side_range);
        if range.start >= range.end
            || range.end > display.len()
            || !display.is_char_boundary(range.start)
            || !display.is_char_boundary(range.end)
        {
            continue;
        }
        if highlights.iter().any(|highlight: &TextHighlight| {
            highlight.start == range.start && highlight.end == range.end
        }) {
            continue;
        }
        highlights.push(TextHighlight {
            start: range.start,
            end: range.end,
            id: target.id,
            text: display[range].to_string(),
        });
    }
    highlights.sort_by_key(|highlight| (highlight.start, highlight.end));
    highlights
}

fn trim_range(text: &str, range: std::ops::Range<usize>) -> std::ops::Range<usize> {
    let slice = &text[range.clone()];
    let trimmed_start = slice.trim_start();
    let start = range.start + (slice.len() - trimmed_start.len());
    let end = start + trimmed_start.trim_end().len();
    start..end
}
