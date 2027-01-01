//! Versioned persistence for viewport, selection, preferences, and step state.

use std::collections::BTreeMap;

use crate::model::{MAX_ZOOM, MIN_ZOOM, ObjectId, Point, WORLD_LIMIT, WorkspaceError};

/// Prefix of serialized application session documents.
pub const SESSION_SERIALIZATION_PREFIX: &str = "hesabgar-session-v1:";

/// Maximum number of persisted step indices per session map.
pub const MAX_SESSION_STEPS: usize = 512;

/// Maximum length of the persisted language code and solve symbol.
pub const MAX_SESSION_TEXT_LEN: usize = 32;

/// Persisted application session state that is separate from the workspace
/// document.
///
/// The session stores presentation and preference state only. It never stores
/// mathematical results. Step maps record the current step index for objects
/// that had an active solve or expression session.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkspaceSession {
    /// Viewport pan at the canvas top-left corner.
    pub pan: Point,
    /// Viewport zoom factor.
    pub zoom: f64,
    /// Selected object ID, when the selected object still exists.
    pub selected: Option<ObjectId>,
    /// Effective reduced-motion flag.
    pub reduced_motion: bool,
    /// `true` when reduced motion follows the system preference.
    pub follow_system_motion: bool,
    /// Language code such as `en` or `fa`.
    pub language: String,
    /// Target symbol for equation solving.
    pub solve_symbol: String,
    /// Current step index by object ID for equation solve sessions.
    pub solve_steps: BTreeMap<u64, usize>,
    /// Current step index by object ID for expression sessions.
    pub expression_steps: BTreeMap<u64, usize>,
}

impl Default for WorkspaceSession {
    fn default() -> Self {
        Self {
            pan: Point::new(0.0, 0.0),
            zoom: 1.0,
            selected: None,
            reduced_motion: false,
            follow_system_motion: true,
            language: "en".to_string(),
            solve_symbol: "x".to_string(),
            solve_steps: BTreeMap::new(),
            expression_steps: BTreeMap::new(),
        }
    }
}

impl WorkspaceSession {
    /// Validates all session invariants.
    pub fn validate(&self) -> Result<(), WorkspaceError> {
        if !self.pan.is_finite()
            || !(-WORLD_LIMIT..=WORLD_LIMIT).contains(&self.pan.x)
            || !(-WORLD_LIMIT..=WORLD_LIMIT).contains(&self.pan.y)
        {
            return Err(WorkspaceError::validation(
                "session viewport pan is outside the workspace bounds",
            ));
        }
        if !self.zoom.is_finite() || !(MIN_ZOOM..=MAX_ZOOM).contains(&self.zoom) {
            return Err(WorkspaceError::validation(
                "session viewport zoom is outside the allowed range",
            ));
        }
        if self.selected.is_some_and(|id| id.get() == 0) {
            return Err(WorkspaceError::validation(
                "session selected object ID must be greater than zero",
            ));
        }
        validate_text("language", &self.language)?;
        validate_text("solve_symbol", &self.solve_symbol)?;
        if self.solve_steps.len() > MAX_SESSION_STEPS
            || self.expression_steps.len() > MAX_SESSION_STEPS
        {
            return Err(WorkspaceError::limit(format!(
                "session step map exceeds {MAX_SESSION_STEPS} entries"
            )));
        }
        for (name, map) in [
            ("solve_steps", &self.solve_steps),
            ("expression_steps", &self.expression_steps),
        ] {
            for (id, step) in map {
                if *id == 0 {
                    return Err(WorkspaceError::validation(format!(
                        "session {name} object ID must be greater than zero"
                    )));
                }
                if *step > 100_000 {
                    return Err(WorkspaceError::limit(format!(
                        "session {name} step index exceeds 100000"
                    )));
                }
            }
        }
        Ok(())
    }

    /// Serializes the session with the `hesabgar-session-v1:` prefix.
    pub fn serialize(&self) -> Result<String, WorkspaceError> {
        crate::codec::serialize_session(self)
    }

    /// Parses and validates a versioned session document.
    pub fn deserialize(text: &str) -> Result<Self, WorkspaceError> {
        crate::codec::deserialize_session(text)
    }
}

fn validate_text(name: &str, value: &str) -> Result<(), WorkspaceError> {
    if value.trim().is_empty() {
        return Err(WorkspaceError::validation(format!(
            "session {name} must not be empty"
        )));
    }
    if value.len() > MAX_SESSION_TEXT_LEN {
        return Err(WorkspaceError::limit(format!(
            "session {name} exceeds {MAX_SESSION_TEXT_LEN} bytes"
        )));
    }
    Ok(())
}
