//! Window-free desktop application controller.
//!
//! The controller owns all desktop workflow state and calls only
//! `hesabgar-core` and `hesabgar-workspace` public APIs. The egui shell in
//! `app.rs` renders this state and sends user actions to it. Tests exercise
//! solving, expression steps, undo/redo, dragging, save/load, wires, layout,
//! examples, clipboard text, and keyboard shortcuts without a window.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use hesabgar_core::{Service, ServiceDiagnostic, ServiceError, ServiceErrorKind};
use hesabgar_workspace::{
    ExpressionSession, ExpressionSessionError, GRID_SIZE, ObjectId, ObjectKind, ObjectPreview,
    Point, Size, SolveSession, SolveSessionError, Viewport, WORLD_LIMIT, Workspace, WorkspaceError,
    WorkspaceHistory, WorkspaceSession, preview_object, snap_to_grid,
};

use crate::i18n::{Language, fmt, tr};

/// Default workspace file name in the current working directory.
pub const DEFAULT_WORKSPACE_FILE: &str = "hesabgar-workspace.hesab";

/// Maximum workspace file size accepted on load or write.
pub const MAX_WORKSPACE_FILE_BYTES: u64 = 8 * 1024 * 1024;

/// Maximum session sidecar size accepted on load or write.
pub const MAX_SESSION_FILE_BYTES: u64 = 1024 * 1024;

/// Maximum solve symbol length in bytes.
pub const MAX_SYMBOL_LEN: usize = 32;

/// Palette tokens inserted into selected mathematical objects.
pub const PALETTE: [&str; 18] = [
    "x", "y", "0", "1", "+", "-", "*", "/", "^", "√", "(", ")", "{", "}", ",", "=", "∪", "∈",
];

/// Active drag preview state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragState {
    /// Dragged object.
    pub id: ObjectId,
    /// Pointer offset from the object top-left corner in world units.
    pub offset: Point,
    /// Current snapped preview position.
    pub preview: Point,
}

/// Step navigation command for equation and expression sessions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolveCommand {
    /// Move one step backward.
    Previous,
    /// Move one step forward.
    Next,
    /// Return to the initial state.
    Reset,
    /// Jump to the final step.
    Finish,
}

/// Motion preference. `Auto` follows the environment reduced-motion flag.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MotionPreference {
    /// Follow the system/environment preference.
    #[default]
    Auto,
    /// Always reduce motion.
    Reduce,
    /// Always allow animation.
    Full,
}

/// Keyboard actions handled by the controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    /// Create a new workspace.
    New,
    /// Save to the active workspace path and session sidecar.
    Save,
    /// Load from the active workspace path.
    Load,
    /// Undo one workspace edit.
    Undo,
    /// Redo one workspace edit.
    Redo,
    /// Move to the next solve/expression step.
    NextStep,
    /// Move to the previous solve/expression step.
    PreviousStep,
    /// Jump to the final solve/expression step.
    FinishSteps,
    /// Return to the initial solve/expression state.
    ResetSteps,
    /// Cancel an active drag.
    Escape,
    /// Arrange objects automatically.
    AutoLayout,
}

/// Guided example metadata.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExampleInfo {
    /// Stable example id.
    pub id: &'static str,
    /// Localization key for the example title.
    pub title_key: &'static str,
    /// Localization key for the example description.
    pub description_key: &'static str,
}

/// Built-in guided examples.
pub const EXAMPLES: [ExampleInfo; 4] = [
    ExampleInfo {
        id: "linear",
        title_key: "example.linear.title",
        description_key: "example.linear.description",
    },
    ExampleInfo {
        id: "quadratic",
        title_key: "example.quadratic.title",
        description_key: "example.quadratic.description",
    },
    ExampleInfo {
        id: "expression",
        title_key: "example.expression.title",
        description_key: "example.expression.description",
    },
    ExampleInfo {
        id: "wires",
        title_key: "example.wires.title",
        description_key: "example.wires.description",
    },
];

/// Window-free desktop application state and workflow methods.
#[derive(Clone, Debug)]
pub struct DesktopController {
    service: Service,
    history: WorkspaceHistory,
    viewport: Viewport,
    selected: Option<ObjectId>,
    drag: Option<DragState>,
    previews: HashMap<ObjectId, ObjectPreview>,
    solve_sessions: HashMap<ObjectId, SolveSession>,
    solve_errors: HashMap<ObjectId, String>,
    solve_hints: HashMap<ObjectId, String>,
    expression_sessions: HashMap<ObjectId, ExpressionSession>,
    expression_errors: HashMap<ObjectId, String>,
    expression_hints: HashMap<ObjectId, String>,
    reduced_motion: bool,
    motion_preference: MotionPreference,
    language: Language,
    solve_symbol: String,
    status: String,
    canvas_size: Size,
    workspace_path: PathBuf,
}

impl Default for DesktopController {
    fn default() -> Self {
        let path = std::env::var("HESABGAR_WORKSPACE_FILE")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_WORKSPACE_FILE));
        Self::with_workspace_path(path)
    }
}

impl DesktopController {
    /// Creates a controller with the default workspace file path.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a controller with an explicit workspace path.
    pub fn with_workspace_path(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let language = Language::English;
        let motion_preference = MotionPreference::Auto;
        let reduced_motion = match motion_preference {
            MotionPreference::Auto => system_prefers_reduced_motion(),
            MotionPreference::Reduce => true,
            MotionPreference::Full => false,
        };
        Self {
            service: Service::new(),
            history: WorkspaceHistory::new(Workspace::new()),
            viewport: Viewport::new(),
            selected: None,
            drag: None,
            previews: HashMap::new(),
            solve_sessions: HashMap::new(),
            solve_errors: HashMap::new(),
            solve_hints: HashMap::new(),
            expression_sessions: HashMap::new(),
            expression_errors: HashMap::new(),
            expression_hints: HashMap::new(),
            reduced_motion,
            motion_preference,
            language,
            solve_symbol: "x".to_string(),
            status: tr(language, "status.ready").to_string(),
            canvas_size: Size::new(900.0, 600.0),
            workspace_path: path,
        }
    }

    /// Returns the current workspace document.
    pub fn workspace(&self) -> &Workspace {
        self.history.present()
    }

    /// Returns the workspace history.
    pub fn history(&self) -> &WorkspaceHistory {
        &self.history
    }

    /// Returns the viewport.
    pub fn viewport(&self) -> &Viewport {
        &self.viewport
    }

    /// Returns the selected object ID.
    pub fn selected(&self) -> Option<ObjectId> {
        self.selected
    }

    /// Returns the active drag preview.
    pub fn drag(&self) -> Option<DragState> {
        self.drag
    }

    /// Returns cached previews.
    pub fn previews(&self) -> &HashMap<ObjectId, ObjectPreview> {
        &self.previews
    }

    /// Returns the solve session for an object.
    pub fn solve_session(&self, id: ObjectId) -> Option<&SolveSession> {
        self.solve_sessions.get(&id)
    }

    /// Returns the expression session for an object.
    pub fn expression_session(&self, id: ObjectId) -> Option<&ExpressionSession> {
        self.expression_sessions.get(&id)
    }

    /// Returns the solve error message for an object.
    pub fn solve_error(&self, id: ObjectId) -> Option<&str> {
        self.solve_errors.get(&id).map(String::as_str)
    }

    /// Returns the localized solve error guidance for an object.
    pub fn solve_hint(&self, id: ObjectId) -> Option<&str> {
        self.solve_hints.get(&id).map(String::as_str)
    }

    /// Returns the expression error message for an object.
    pub fn expression_error(&self, id: ObjectId) -> Option<&str> {
        self.expression_errors.get(&id).map(String::as_str)
    }

    /// Returns the localized expression error guidance for an object.
    pub fn expression_hint(&self, id: ObjectId) -> Option<&str> {
        self.expression_hints.get(&id).map(String::as_str)
    }

    /// Returns the effective reduced-motion state.
    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    /// Returns the motion preference.
    pub fn motion_preference(&self) -> MotionPreference {
        self.motion_preference
    }

    /// Returns the interface language.
    pub fn language(&self) -> Language {
        self.language
    }

    /// Returns the solve symbol.
    pub fn solve_symbol(&self) -> &str {
        &self.solve_symbol
    }

    /// Returns the latest status message.
    pub fn status(&self) -> &str {
        &self.status
    }

    /// Returns the canvas size used for viewport math.
    pub fn canvas_size(&self) -> Size {
        self.canvas_size
    }

    /// Returns the active workspace file path.
    pub fn workspace_path(&self) -> &Path {
        &self.workspace_path
    }

    /// Returns the session sidecar path for a workspace path.
    pub fn session_path(path: &Path) -> PathBuf {
        let mut os = path.as_os_str().to_os_string();
        os.push(".session");
        PathBuf::from(os)
    }

    /// Returns the active session sidecar path.
    pub fn session_file_path(&self) -> PathBuf {
        Self::session_path(&self.workspace_path)
    }

    /// Returns the default steps export path.
    pub fn steps_export_path(&self) -> PathBuf {
        let stem = self
            .workspace_path
            .file_stem()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_else(|| "hesabgar-workspace".to_string());
        let mut path = self
            .workspace_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        path.push(format!("{stem}.steps.txt"));
        path
    }

    /// Returns the localized label for an object kind.
    pub fn kind_label(&self, kind: ObjectKind) -> &'static str {
        tr(self.language, kind_key(kind))
    }

    /// Returns the localized motion preference label.
    pub fn motion_label(&self, preference: MotionPreference) -> &'static str {
        match preference {
            MotionPreference::Auto => tr(self.language, "toolbar.follow_system"),
            MotionPreference::Reduce => tr(self.language, "toolbar.reduce_motion"),
            MotionPreference::Full => match self.language {
                Language::English => "Full motion",
                Language::Persian => "حرکت کامل",
            },
        }
    }

    /// Returns a localized description of the workspace for accessibility.
    pub fn accessibility_summary(&self) -> String {
        let workspace = self.workspace();
        let Some(id) = self.selected else {
            return fmt(
                self.language,
                "accessibility.empty",
                &[&workspace.len().to_string()],
            );
        };
        let Some(object) = workspace.object(id) else {
            return fmt(
                self.language,
                "accessibility.empty",
                &[&workspace.len().to_string()],
            );
        };
        let validation = match self.previews.get(&id) {
            Some(ObjectPreview::Plain) => tr(self.language, "validation.plain"),
            Some(ObjectPreview::Valid { diagnostics, .. }) => {
                if diagnostics.is_empty() {
                    tr(self.language, "validation.valid")
                } else {
                    tr(self.language, "validation.valid_diagnostics")
                }
            }
            Some(ObjectPreview::Invalid { .. }) => match self.language {
                Language::English => "Invalid content",
                Language::Persian => "محتوای نامعتبر",
            },
            None => tr(self.language, "validation.none"),
        };
        let session = if let Some(session) = self.solve_sessions.get(&id) {
            fmt(
                self.language,
                "accessibility.solve_step",
                &[
                    &session.current_step_index().to_string(),
                    &session.step_count().to_string(),
                ],
            )
        } else if let Some(session) = self.expression_sessions.get(&id) {
            fmt(
                self.language,
                "accessibility.expression_step",
                &[
                    &session.current_step_index().to_string(),
                    &session.step_count().to_string(),
                ],
            )
        } else {
            String::new()
        };
        let detail = format!("{validation} {session}");
        fmt(
            self.language,
            "accessibility.object",
            &[
                self.kind_label(object.kind()),
                &id.to_string(),
                object.title(),
                detail.trim(),
            ],
        )
    }

    fn message(&self, key: &str, args: &[&str]) -> String {
        fmt(self.language, key, args)
    }

    fn set_status(&mut self, key: &str, args: &[&str]) {
        self.status = self.message(key, args);
    }

    fn apply_edit<F>(&mut self, coalesce: Option<&str>, edit: F) -> Result<bool, WorkspaceError>
    where
        F: FnOnce(&mut Workspace) -> Result<(), WorkspaceError>,
    {
        let mut next = self.history.present().clone();
        edit(&mut next)?;
        self.history.commit(next, coalesce)
    }

    fn replace_workspace(&mut self, workspace: Workspace) {
        self.history.reset(workspace);
        self.viewport.reset();
        self.selected = None;
        self.drag = None;
        self.previews.clear();
        self.solve_sessions.clear();
        self.solve_errors.clear();
        self.solve_hints.clear();
        self.expression_sessions.clear();
        self.expression_errors.clear();
        self.expression_hints.clear();
    }

    /// Starts a new empty workspace.
    pub fn new_workspace(&mut self) {
        self.replace_workspace(Workspace::new());
        self.set_status("status.new", &[]);
    }

    /// Saves the workspace and session sidecar to the active path.
    pub fn save_workspace(&mut self) {
        let path = self.workspace_path.clone();
        match self.save_to_path(&path) {
            Ok(()) => {
                let name = path
                    .file_name()
                    .map(|value| value.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                self.set_status("status.saved", &[&name]);
            }
            Err(error) => self.set_status("status.save_failed", &[&error]),
        }
    }

    /// Atomically saves the workspace and session sidecar to `path`.
    ///
    /// The workspace is serialized and validated first. It is written to a
    /// temporary file in the same directory, flushed, and renamed over the
    /// target. The session sidecar is written the same way.
    pub fn save_to_path(&mut self, path: &Path) -> Result<(), String> {
        self.workspace_path = path.to_path_buf();
        let wire = self
            .workspace()
            .serialize()
            .map_err(|error| error.to_string())?;
        atomic_write(path, wire.as_bytes(), MAX_WORKSPACE_FILE_BYTES)?;
        let session = self.session_state();
        let session_wire = session.serialize().map_err(|error| error.to_string())?;
        atomic_write(
            &Self::session_path(path),
            session_wire.as_bytes(),
            MAX_SESSION_FILE_BYTES,
        )?;
        Ok(())
    }

    /// Loads the workspace and optional session sidecar from the active path.
    pub fn load_workspace(&mut self) {
        let path = self.workspace_path.clone();
        self.load_from_path(&path);
    }

    /// Loads a workspace from `path`. On failure, the current state stays.
    pub fn load_from_path(&mut self, path: &Path) -> bool {
        let name = path
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        let loaded = read_limited(path, MAX_WORKSPACE_FILE_BYTES)
            .and_then(|text| Workspace::deserialize(&text).map_err(|error| error.to_string()));
        match loaded {
            Ok(workspace) => {
                let count = workspace.len();
                self.replace_workspace(workspace);
                self.workspace_path = path.to_path_buf();
                self.refresh_all_previews();
                let session_path = Self::session_path(path);
                if session_path.exists() {
                    let session =
                        read_limited(&session_path, MAX_SESSION_FILE_BYTES).and_then(|text| {
                            WorkspaceSession::deserialize(&text).map_err(|error| error.to_string())
                        });
                    match session {
                        Ok(session) => {
                            self.apply_session_state(&session);
                            self.set_status("status.loaded", &[&name, &count.to_string()]);
                        }
                        Err(error) => {
                            self.set_status(
                                "status.sidecar_warning",
                                &[&name, &count.to_string(), &error],
                            );
                        }
                    }
                } else {
                    self.set_status("status.loaded", &[&name, &count.to_string()]);
                }
                true
            }
            Err(error) => {
                self.set_status("status.load_failed", &[&error]);
                false
            }
        }
    }

    /// Captures viewport, selection, preferences, and step state.
    pub fn session_state(&self) -> WorkspaceSession {
        let mut solve_steps = std::collections::BTreeMap::new();
        for (id, session) in &self.solve_sessions {
            if session.current_step_index() > 0 {
                solve_steps.insert(id.get(), session.current_step_index());
            }
        }
        let mut expression_steps = std::collections::BTreeMap::new();
        for (id, session) in &self.expression_sessions {
            if session.current_step_index() > 0 {
                expression_steps.insert(id.get(), session.current_step_index());
            }
        }
        WorkspaceSession {
            pan: self.viewport.pan(),
            zoom: self.viewport.zoom(),
            selected: self.selected,
            reduced_motion: self.reduced_motion,
            follow_system_motion: self.motion_preference == MotionPreference::Auto,
            language: self.language.code().to_string(),
            solve_symbol: self.solve_symbol.clone(),
            solve_steps,
            expression_steps,
        }
    }

    /// Applies persisted session state after a workspace load.
    pub fn apply_session_state(&mut self, session: &WorkspaceSession) {
        self.viewport.set_pan(session.pan);
        self.viewport.set_zoom(session.zoom);
        self.language = Language::from_code(&session.language);
        if !session.solve_symbol.trim().is_empty() && session.solve_symbol.len() <= MAX_SYMBOL_LEN {
            self.solve_symbol = session.solve_symbol.trim().to_string();
        }
        self.motion_preference = if session.follow_system_motion {
            MotionPreference::Auto
        } else if session.reduced_motion {
            MotionPreference::Reduce
        } else {
            MotionPreference::Full
        };
        self.reduced_motion = match self.motion_preference {
            MotionPreference::Auto => system_prefers_reduced_motion(),
            MotionPreference::Reduce => true,
            MotionPreference::Full => false,
        };
        self.selected = session
            .selected
            .filter(|id| self.workspace().object(*id).is_some());
        let equation_ids: Vec<ObjectId> = self
            .workspace()
            .objects()
            .iter()
            .filter(|object| object.kind() == ObjectKind::Equation)
            .map(|object| object.id())
            .collect();
        for id in equation_ids {
            let Some(step) = session.solve_steps.get(&id.get()).copied() else {
                continue;
            };
            let Some(object) = self.workspace().object(id).cloned() else {
                continue;
            };
            if let Ok(mut solve) =
                SolveSession::start(id, &object, &self.solve_symbol, &self.service)
            {
                solve.set_reduced_motion(true);
                solve.go_to_step(step);
                solve.set_reduced_motion(self.reduced_motion);
                self.solve_sessions.insert(id, solve);
            }
        }
        let expression_ids: Vec<ObjectId> = self
            .workspace()
            .objects()
            .iter()
            .filter(|object| object.kind() == ObjectKind::Expression)
            .map(|object| object.id())
            .collect();
        for id in expression_ids {
            let Some(step) = session.expression_steps.get(&id.get()).copied() else {
                continue;
            };
            let Some(object) = self.workspace().object(id).cloned() else {
                continue;
            };
            if let Ok(mut expression) = ExpressionSession::start(id, &object, &self.service) {
                expression.set_reduced_motion(true);
                expression.go_to_step(step);
                expression.set_reduced_motion(self.reduced_motion);
                self.expression_sessions.insert(id, expression);
            }
        }
        self.apply_motion_preference();
    }

    /// Sets the interface language.
    pub fn set_language(&mut self, language: Language) {
        if self.language != language {
            self.language = language;
            self.status = tr(language, "status.ready").to_string();
        }
    }

    /// Sets the motion preference and applies it to all active sessions.
    pub fn set_motion_preference(&mut self, preference: MotionPreference) {
        self.motion_preference = preference;
        self.reduced_motion = match preference {
            MotionPreference::Auto => system_prefers_reduced_motion(),
            MotionPreference::Reduce => true,
            MotionPreference::Full => false,
        };
        self.apply_motion_preference();
    }

    /// Enables or disables reduced motion explicitly.
    pub fn set_reduced_motion(&mut self, reduced_motion: bool) {
        self.set_motion_preference(if reduced_motion {
            MotionPreference::Reduce
        } else {
            MotionPreference::Full
        });
    }

    /// Enables or disables automatic reduced motion.
    pub fn set_follow_system_motion(&mut self, follow: bool) {
        if follow {
            self.set_motion_preference(MotionPreference::Auto);
        } else {
            self.set_motion_preference(if self.reduced_motion {
                MotionPreference::Reduce
            } else {
                MotionPreference::Full
            });
        }
    }

    fn apply_motion_preference(&mut self) {
        for session in self.solve_sessions.values_mut() {
            session.set_reduced_motion(self.reduced_motion);
        }
        for session in self.expression_sessions.values_mut() {
            session.set_reduced_motion(self.reduced_motion);
        }
    }

    /// Updates the solve target symbol.
    pub fn set_solve_symbol(&mut self, symbol: impl Into<String>) -> bool {
        let symbol = symbol.into();
        let trimmed = symbol.trim();
        if trimmed.is_empty() || trimmed.len() > MAX_SYMBOL_LEN {
            self.set_status("status.invalid_symbol", &[]);
            return false;
        }
        self.solve_symbol = trimmed.to_string();
        true
    }

    /// Updates the canvas size used by viewport math.
    pub fn set_canvas_size(&mut self, size: Size) {
        if size.width > 0.0 && size.height > 0.0 && size.is_finite() {
            self.canvas_size = size;
        }
    }

    /// Advances all active animations by `delta_ms`.
    pub fn advance_animations(&mut self, delta_ms: f64) -> bool {
        let mut animating = false;
        for session in self.solve_sessions.values_mut() {
            if session.advance_animation(delta_ms) {
                animating = true;
            }
        }
        for session in self.expression_sessions.values_mut() {
            if session.advance_animation(delta_ms) {
                animating = true;
            }
        }
        animating
    }

    /// Selects an object, or clears the selection with `None`.
    pub fn set_selected(&mut self, selected: Option<ObjectId>) {
        let selected = selected.filter(|id| self.workspace().object(*id).is_some());
        if selected != self.selected {
            self.history.seal();
            self.selected = selected;
        }
    }

    /// Selects the topmost object under a world point.
    pub fn select_at(&mut self, world: Point) -> Option<ObjectId> {
        let hit = self.workspace().hit_test(world);
        self.set_selected(hit);
        hit
    }

    /// Adds an object near the canvas center.
    pub fn add_object(&mut self, kind: ObjectKind) -> Option<ObjectId> {
        let screen_center = Point::new(
            self.canvas_size.width.max(1.0) / 2.0,
            self.canvas_size.height.max(1.0) / 2.0,
        );
        let world_center = self.viewport.screen_to_world(screen_center);
        let size = kind.default_size();
        let cascade = (self.workspace().len() % 8) as f64 * GRID_SIZE / 2.0;
        let raw = Point::new(
            world_center.x - size.width / 2.0 + cascade,
            world_center.y - size.height / 2.0 + cascade,
        );
        let snapped = snap_to_grid(raw);
        let position = Point::new(
            snapped.x.clamp(-WORLD_LIMIT, WORLD_LIMIT),
            snapped.y.clamp(-WORLD_LIMIT, WORLD_LIMIT),
        );
        let mut created = None;
        let result = self.apply_edit(None, |workspace| {
            let id = workspace.add_object(kind, position)?;
            created = Some(id);
            Ok(())
        });
        match (result, created) {
            (Ok(_), Some(id)) => {
                let label = self.kind_label(kind);
                self.selected = Some(id);
                self.refresh_preview(id);
                self.set_status("status.added", &[label, &id.to_string()]);
                Some(id)
            }
            (Err(error), _) => {
                let error = error.to_string();
                self.set_status("status.cannot_add", &[&error]);
                None
            }
            _ => None,
        }
    }

    /// Appends a palette token to the selected mathematical object.
    pub fn insert_token(&mut self, token: &str) -> bool {
        let Some(id) = self.selected else {
            self.set_status("status.select_math", &[]);
            return false;
        };
        let Some(object) = self.workspace().object(id) else {
            self.selected = None;
            return false;
        };
        if !object.kind().is_math() {
            self.set_status("status.notes_no_tokens", &[]);
            return false;
        }
        let next = append_token(object.content(), token);
        let key = format!("content:{id}");
        match self.apply_edit(Some(&key), |workspace| workspace.set_content(id, next)) {
            Ok(true) => {
                self.invalidate_sessions(id);
                self.refresh_preview(id);
                self.set_status("status.inserted_token", &[token, &id.to_string()]);
                true
            }
            Ok(false) => false,
            Err(error) => {
                let error = error.to_string();
                self.set_status("status.cannot_edit_content", &[&error]);
                false
            }
        }
    }

    /// Sets the title of an object and coalesces consecutive title edits.
    pub fn set_title(&mut self, id: ObjectId, title: impl Into<String>) -> bool {
        let key = format!("title:{id}");
        match self.apply_edit(Some(&key), |workspace| workspace.set_title(id, title)) {
            Ok(true) => true,
            Ok(false) => false,
            Err(error) => {
                let error = error.to_string();
                self.set_status("status.cannot_set_title", &[&error]);
                false
            }
        }
    }

    /// Sets the content of an object, invalidates sessions, and refreshes its
    /// preview. Consecutive content edits coalesce into one undo entry.
    pub fn set_content(&mut self, id: ObjectId, content: impl Into<String>) -> bool {
        let key = format!("content:{id}");
        match self.apply_edit(Some(&key), |workspace| workspace.set_content(id, content)) {
            Ok(true) => {
                self.invalidate_sessions(id);
                self.refresh_preview(id);
                true
            }
            Ok(false) => false,
            Err(error) => {
                let error = error.to_string();
                self.set_status("status.cannot_set_content", &[&error]);
                false
            }
        }
    }

    /// Brings an object to the front of the z-order.
    pub fn bring_to_front(&mut self, id: ObjectId) -> bool {
        match self.apply_edit(None, |workspace| {
            let _ = workspace.bring_to_front(id);
            Ok(())
        }) {
            Ok(changed) => changed,
            Err(error) => {
                let error = error.to_string();
                self.set_status("status.cannot_move", &[&error]);
                false
            }
        }
    }

    /// Deletes an object and its wires, and clears its sessions.
    pub fn delete_object(&mut self, id: ObjectId) -> bool {
        match self.apply_edit(None, |workspace| {
            workspace.remove_object(id);
            Ok(())
        }) {
            Ok(_) => {
                if self.selected == Some(id) {
                    self.selected = None;
                }
                if self.drag.is_some_and(|drag| drag.id == id) {
                    self.drag = None;
                }
                self.previews.remove(&id);
                self.invalidate_sessions(id);
                self.set_status("status.deleted", &[&id.to_string()]);
                true
            }
            Err(error) => {
                let error = error.to_string();
                self.set_status("status.cannot_delete", &[&error]);
                false
            }
        }
    }

    /// Deletes the selected object.
    pub fn delete_selected(&mut self) -> bool {
        match self.selected {
            Some(id) => self.delete_object(id),
            None => false,
        }
    }

    fn invalidate_sessions(&mut self, id: ObjectId) {
        self.solve_sessions.remove(&id);
        self.solve_errors.remove(&id);
        self.solve_hints.remove(&id);
        self.expression_sessions.remove(&id);
        self.expression_errors.remove(&id);
        self.expression_hints.remove(&id);
    }

    fn invalidate_solve(&mut self, id: ObjectId) {
        self.solve_sessions.remove(&id);
        self.solve_errors.remove(&id);
        self.solve_hints.remove(&id);
    }

    fn refresh_preview(&mut self, id: ObjectId) {
        if let Some(preview) = self.workspace().preview(id, &self.service) {
            self.previews.insert(id, preview);
        } else {
            self.previews.remove(&id);
        }
    }

    fn refresh_all_previews(&mut self) {
        self.previews = self
            .workspace()
            .objects()
            .iter()
            .map(|object| (object.id(), preview_object(object, &self.service)))
            .collect();
    }

    fn retain_valid_sessions(&mut self) {
        let invalid_solve: Vec<ObjectId> = self
            .solve_sessions
            .iter()
            .filter_map(|(id, session)| match self.workspace().object(*id) {
                Some(object)
                    if object.kind() == ObjectKind::Equation
                        && object.content() == session.equation_text() =>
                {
                    None
                }
                _ => Some(*id),
            })
            .collect();
        for id in invalid_solve {
            self.invalidate_solve(id);
        }
        let invalid_expression: Vec<ObjectId> = self
            .expression_sessions
            .iter()
            .filter_map(|(id, session)| match self.workspace().object(*id) {
                Some(object)
                    if object.kind() == ObjectKind::Expression
                        && object.content() == session.expression_text() =>
                {
                    None
                }
                _ => Some(*id),
            })
            .collect();
        for id in invalid_expression {
            self.expression_sessions.remove(&id);
            self.expression_errors.remove(&id);
            self.expression_hints.remove(&id);
        }
        for id in self.solve_errors.keys().copied().collect::<Vec<_>>() {
            if self.workspace().object(id).is_none() {
                self.invalidate_solve(id);
            }
        }
        for id in self.expression_errors.keys().copied().collect::<Vec<_>>() {
            if self.workspace().object(id).is_none() {
                self.invalidate_sessions(id);
            }
        }
    }

    /// Undoes one workspace edit.
    pub fn undo(&mut self) -> bool {
        if self.history.undo() {
            self.after_history_change("status.undo");
            true
        } else {
            self.set_status("status.nothing_undo", &[]);
            false
        }
    }

    /// Redoes one workspace edit.
    pub fn redo(&mut self) -> bool {
        if self.history.redo() {
            self.after_history_change("status.redo");
            true
        } else {
            self.set_status("status.nothing_redo", &[]);
            false
        }
    }

    fn after_history_change(&mut self, status_key: &str) {
        self.drag = None;
        self.history.seal();
        if let Some(id) = self.selected {
            if self.workspace().object(id).is_none() {
                self.selected = None;
            }
        }
        self.retain_valid_sessions();
        self.refresh_all_previews();
        self.set_status(status_key, &[]);
    }

    /// Starts dragging the topmost object at `world`, or clears selection.
    pub fn start_drag(&mut self, world: Point) -> bool {
        let Some(id) = self.workspace().hit_test(world) else {
            self.set_selected(None);
            self.drag = None;
            return false;
        };
        let position = self
            .workspace()
            .object(id)
            .map(|object| object.position())
            .unwrap_or(world);
        self.set_selected(Some(id));
        self.drag = Some(DragState {
            id,
            offset: Point::new(world.x - position.x, world.y - position.y),
            preview: position,
        });
        true
    }

    /// Updates the drag preview with a snapped, clamped position.
    pub fn update_drag(&mut self, world: Point) -> bool {
        let Some(drag) = self.drag.as_mut() else {
            return false;
        };
        let raw = Point::new(world.x - drag.offset.x, world.y - drag.offset.y);
        let target = snap_to_grid(raw);
        drag.preview = Point::new(
            target.x.clamp(-WORLD_LIMIT, WORLD_LIMIT),
            target.y.clamp(-WORLD_LIMIT, WORLD_LIMIT),
        );
        true
    }

    /// Commits the drag preview as one undo entry.
    pub fn finish_drag(&mut self) -> bool {
        let Some(drag) = self.drag.take() else {
            return false;
        };
        match self.apply_edit(None, |workspace| {
            workspace.move_object(drag.id, drag.preview)
        }) {
            Ok(true) => {
                self.set_status("status.moved", &[&drag.id.to_string()]);
                true
            }
            Ok(false) => false,
            Err(error) => {
                let error = error.to_string();
                self.set_status("status.cannot_move", &[&error]);
                false
            }
        }
    }

    /// Cancels an active drag without changing the workspace.
    pub fn cancel_drag(&mut self) {
        self.drag = None;
    }

    /// Pans the viewport by a screen-space delta.
    pub fn pan_by_screen(&mut self, delta: Point) {
        self.viewport.pan_by_screen(delta);
    }

    /// Zooms the viewport around a screen-space anchor.
    pub fn zoom_at(&mut self, anchor: Point, factor: f64) {
        self.viewport.zoom_at(anchor, factor);
    }

    /// Sets the viewport zoom directly.
    pub fn set_zoom(&mut self, zoom: f64) {
        self.viewport.set_zoom(zoom);
    }

    /// Resets the viewport to pan zero and zoom 1.0.
    pub fn reset_viewport(&mut self) {
        self.viewport.reset();
    }

    /// Frames an object with the viewport focus margin.
    pub fn focus_object(&mut self, position: Point, size: Size) -> bool {
        self.viewport
            .focus_rect(position, size, self.canvas_size, 0.16)
    }

    /// Starts a detailed solve session for an equation object.
    pub fn start_solve(&mut self, id: ObjectId) -> bool {
        let Some(object) = self.workspace().object(id).cloned() else {
            return false;
        };
        let symbol = self.solve_symbol.trim().to_string();
        if symbol.is_empty() {
            self.set_status("status.solve_symbol_empty", &[]);
            return false;
        }
        match SolveSession::start(id, &object, &symbol, &self.service) {
            Ok(mut session) => {
                session.set_reduced_motion(self.reduced_motion);
                let count = session.step_count();
                self.solve_errors.remove(&id);
                self.solve_hints.remove(&id);
                self.solve_sessions.insert(id, session);
                self.focus_object(object.position(), object.size());
                self.set_status("status.solve_ready", &[&id.to_string(), &count.to_string()]);
                true
            }
            Err(error) => {
                let message = solve_error_message(&error, self.language);
                let hint = solve_error_guidance(&error, self.language);
                self.solve_sessions.remove(&id);
                self.solve_errors.insert(id, message.clone());
                self.solve_hints.insert(id, hint);
                self.status = message;
                false
            }
        }
    }

    /// Applies a navigation command to an equation solve session.
    pub fn apply_solve_command(&mut self, id: ObjectId, command: SolveCommand) -> bool {
        let Some(object) = self.workspace().object(id).cloned() else {
            return false;
        };
        let mut moved = false;
        let mut index = 0;
        let mut count = 0;
        let mut display = String::new();
        if let Some(session) = self.solve_sessions.get_mut(&id) {
            moved = match command {
                SolveCommand::Previous => session.previous_step(),
                SolveCommand::Next => session.next_step(),
                SolveCommand::Reset => session.reset_to_start(),
                SolveCommand::Finish => session.go_to_end(),
            };
            index = session.current_step_index();
            count = session.step_count();
            display = session.current_display().to_string();
        }
        if moved {
            self.focus_object(object.position(), object.size());
            self.set_status(
                "status.solve_step",
                &[&index.to_string(), &count.to_string(), &display],
            );
        }
        moved
    }

    /// Jumps to an equation solve step and focuses the card.
    pub fn go_to_solve_step(&mut self, id: ObjectId, index: usize) -> bool {
        let Some(object) = self.workspace().object(id).cloned() else {
            return false;
        };
        let mut moved = false;
        let mut current = 0;
        let mut count = 0;
        let mut display = String::new();
        if let Some(session) = self.solve_sessions.get_mut(&id) {
            moved = session.go_to_step(index);
            current = session.current_step_index();
            count = session.step_count();
            display = session.current_display().to_string();
        }
        if moved {
            self.focus_object(object.position(), object.size());
            self.set_status(
                "status.solve_step",
                &[&current.to_string(), &count.to_string(), &display],
            );
        }
        moved
    }

    /// Jumps to an expression step and focuses the card.
    pub fn go_to_expression_step(&mut self, id: ObjectId, index: usize) -> bool {
        let Some(object) = self.workspace().object(id).cloned() else {
            return false;
        };
        let mut moved = false;
        let mut current = 0;
        let mut count = 0;
        let mut display = String::new();
        if let Some(session) = self.expression_sessions.get_mut(&id) {
            moved = session.go_to_step(index);
            current = session.current_step_index();
            count = session.step_count();
            display = session.current_display().to_string();
        }
        if moved {
            self.focus_object(object.position(), object.size());
            self.set_status(
                "status.expression_step",
                &[&current.to_string(), &count.to_string(), &display],
            );
        }
        moved
    }

    /// Starts a step-by-step expression session.
    pub fn start_expression(&mut self, id: ObjectId) -> bool {
        let Some(object) = self.workspace().object(id).cloned() else {
            return false;
        };
        match ExpressionSession::start(id, &object, &self.service) {
            Ok(mut session) => {
                session.set_reduced_motion(self.reduced_motion);
                let count = session.step_count();
                self.expression_errors.remove(&id);
                self.expression_hints.remove(&id);
                self.expression_sessions.insert(id, session);
                self.focus_object(object.position(), object.size());
                self.set_status(
                    "status.expression_ready",
                    &[&id.to_string(), &count.to_string()],
                );
                true
            }
            Err(error) => {
                let message = expression_error_message(&error, self.language);
                let hint = expression_error_guidance(&error, self.language);
                self.expression_sessions.remove(&id);
                self.expression_errors.insert(id, message.clone());
                self.expression_hints.insert(id, hint);
                self.status = message;
                false
            }
        }
    }

    /// Applies a navigation command to an expression session.
    pub fn apply_expression_command(&mut self, id: ObjectId, command: SolveCommand) -> bool {
        let Some(object) = self.workspace().object(id).cloned() else {
            return false;
        };
        let mut moved = false;
        let mut index = 0;
        let mut count = 0;
        let mut display = String::new();
        if let Some(session) = self.expression_sessions.get_mut(&id) {
            moved = match command {
                SolveCommand::Previous => session.previous_step(),
                SolveCommand::Next => session.next_step(),
                SolveCommand::Reset => session.reset_to_start(),
                SolveCommand::Finish => session.go_to_end(),
            };
            index = session.current_step_index();
            count = session.step_count();
            display = session.current_display().to_string();
        }
        if moved {
            self.focus_object(object.position(), object.size());
            self.set_status(
                "status.expression_step",
                &[&index.to_string(), &count.to_string(), &display],
            );
        }
        moved
    }

    /// Sends a step command to the selected equation or expression session.
    pub fn step_selected(&mut self, command: SolveCommand) -> bool {
        let Some(id) = self.selected else {
            return false;
        };
        if self.solve_sessions.contains_key(&id) {
            self.apply_solve_command(id, command)
        } else if self.expression_sessions.contains_key(&id) {
            self.apply_expression_command(id, command)
        } else {
            false
        }
    }

    /// Brings the selected object to the front of the z-order.
    pub fn front_selected(&mut self) -> bool {
        match self.selected {
            Some(id) => self.bring_to_front(id),
            None => false,
        }
    }

    /// Connects the selected object to the next object in workspace order.
    pub fn connect_selected_to_next(&mut self) -> bool {
        let Some(id) = self.selected else {
            self.set_status("status.no_next_wire", &[]);
            return false;
        };
        let objects = self.workspace().objects();
        let Some(index) = objects.iter().position(|object| object.id() == id) else {
            return false;
        };
        let Some(next) = objects.get(index + 1).map(|object| object.id()) else {
            self.set_status("status.no_next_wire", &[]);
            return false;
        };
        match self.apply_edit(None, |workspace| {
            workspace.add_wire(id, next)?;
            Ok(())
        }) {
            Ok(_) => {
                self.set_status("status.wire_added", &[&id.to_string(), &next.to_string()]);
                true
            }
            Err(error) => {
                let error = error.to_string();
                self.set_status("status.wire_failed", &[&error]);
                false
            }
        }
    }

    /// Removes all wires touching the selected object.
    pub fn remove_selected_wires(&mut self) -> bool {
        let Some(id) = self.selected else {
            return false;
        };
        match self.apply_edit(None, |workspace| {
            let endpoints: Vec<(ObjectId, ObjectId)> = workspace
                .wires()
                .iter()
                .filter(|wire| wire.from() == id || wire.to() == id)
                .map(|wire| (wire.from(), wire.to()))
                .collect();
            for (from, to) in endpoints {
                workspace.remove_wire(from, to);
            }
            Ok(())
        }) {
            Ok(changed) => {
                if changed {
                    self.set_status("status.wire_removed", &[]);
                }
                changed
            }
            Err(error) => {
                let error = error.to_string();
                self.set_status("status.wire_failed", &[&error]);
                false
            }
        }
    }

    /// Arranges all objects in a non-overlapping grid.
    pub fn auto_layout(&mut self) -> bool {
        match self.apply_edit(None, |workspace| {
            let _ = workspace.auto_layout();
            Ok(())
        }) {
            Ok(changed) => {
                if changed {
                    self.set_status("status.layout", &[]);
                }
                changed
            }
            Err(error) => {
                let error = error.to_string();
                self.set_status("status.layout_failed", &[&error]);
                false
            }
        }
    }

    /// Loads a guided example by index.
    pub fn load_example(&mut self, index: usize) -> bool {
        let Some(info) = EXAMPLES.get(index).copied() else {
            return false;
        };
        let language = self.language;
        let mut workspace = Workspace::new();
        match info.id {
            "linear" => {
                if let Ok(id) = workspace.add_object(ObjectKind::Equation, Point::new(120.0, 96.0))
                {
                    let _ = workspace.set_content(id, "2*x + 5 = 15");
                    let _ = workspace.set_title(id, tr(language, "example.linear.title"));
                }
            }
            "quadratic" => {
                if let Ok(id) = workspace.add_object(ObjectKind::Equation, Point::new(120.0, 96.0))
                {
                    let _ = workspace.set_content(id, "x^2 = 4");
                    let _ = workspace.set_title(id, tr(language, "example.quadratic.title"));
                }
            }
            "expression" => {
                if let Ok(id) =
                    workspace.add_object(ObjectKind::Expression, Point::new(120.0, 96.0))
                {
                    let _ = workspace.set_content(id, "2*x + 3*x + 4 - 2");
                    let _ = workspace.set_title(id, tr(language, "example.expression.title"));
                }
            }
            "wires" => {
                if let Ok(expression) =
                    workspace.add_object(ObjectKind::Expression, Point::new(72.0, 96.0))
                {
                    let _ = workspace.set_content(expression, "x + x");
                    let _ = workspace.set_title(expression, tr(language, "kind.expression"));
                }
                if let Ok(equation) =
                    workspace.add_object(ObjectKind::Equation, Point::new(432.0, 96.0))
                {
                    let _ = workspace.set_content(equation, "2*x + 5 = 15");
                    let _ = workspace.set_title(equation, tr(language, "kind.equation"));
                }
                let _ = workspace.add_wire(ObjectId::new(1), ObjectId::new(2));
            }
            _ => return false,
        }
        self.replace_workspace(workspace);
        self.selected = self.workspace().objects().first().map(|object| object.id());
        self.refresh_all_previews();
        let title = tr(self.language, info.title_key);
        self.set_status("status.example_loaded", &[title]);
        true
    }

    /// Sets a status message after a copy action.
    pub fn report_copied(&mut self, copied: bool) {
        if copied {
            self.set_status("status.copied", &[]);
        } else {
            self.set_status("status.nothing_to_copy", &[]);
        }
    }

    /// Returns the result text for the selected active session.
    pub fn copy_result_text(&self) -> Option<String> {
        let id = self.selected?;
        if let Some(session) = self.solve_sessions.get(&id) {
            return Some(session.display_solution().to_string());
        }
        self.expression_sessions
            .get(&id)
            .map(|session| session.display_result().to_string())
    }

    /// Returns a plain-text export of all steps and the result for the
    /// selected active session.
    pub fn copy_steps_text(&self) -> Option<String> {
        let id = self.selected?;
        if let Some(session) = self.solve_sessions.get(&id) {
            let mut out = String::new();
            out.push_str(session.equation_text().trim());
            out.push('\n');
            for step in &session.trace().steps {
                out.push_str(&format!(
                    "{}. {} -> {} ({})\n",
                    step.sequence_number, step.before_display, step.after_display, step.operation
                ));
            }
            out.push_str(&format!("Result: {}\n", session.display_solution()));
            return Some(out);
        }
        if let Some(session) = self.expression_sessions.get(&id) {
            let mut out = String::new();
            out.push_str(session.expression_text().trim());
            out.push('\n');
            for step in &session.trace().steps {
                out.push_str(&format!(
                    "{}. {} -> {} ({})\n",
                    step.sequence_number, step.before, step.after, step.operation
                ));
            }
            out.push_str(&format!("Result: {}\n", session.display_result()));
            return Some(out);
        }
        None
    }

    /// Exports the selected session steps to the default steps path.
    pub fn export_steps(&mut self) -> Result<PathBuf, String> {
        let path = self.steps_export_path();
        self.export_steps_to_path(&path)?;
        Ok(path)
    }

    /// Exports the selected session steps to `path` atomically.
    pub fn export_steps_to_path(&mut self, path: &Path) -> Result<(), String> {
        let Some(text) = self.copy_steps_text() else {
            let error = tr(self.language, "status.nothing_to_copy").to_string();
            self.set_status("status.export_failed", &[&error]);
            return Err(error);
        };
        match atomic_write(path, text.as_bytes(), MAX_WORKSPACE_FILE_BYTES) {
            Ok(()) => {
                let name = path.display().to_string();
                self.set_status("status.exported", &[&name]);
                Ok(())
            }
            Err(error) => {
                self.status = self.message("status.export_failed", &[&error]);
                Err(error)
            }
        }
    }

    /// Inserts the selected session result as a new card and links it with a
    /// wire when the source card exists.
    pub fn insert_result_card(&mut self) -> Option<ObjectId> {
        let id = self.selected?;
        let source = self.workspace().object(id)?.clone();
        let result = if let Some(session) = self.solve_sessions.get(&id) {
            session.display_solution().to_string()
        } else {
            let session = self.expression_sessions.get(&id)?;
            session.display_result().to_string()
        };
        let kind = source.kind();
        let raw = Point::new(
            source.position().x + source.size().width + GRID_SIZE * 2.0,
            source.position().y,
        );
        let snapped = snap_to_grid(raw);
        let position = Point::new(
            snapped.x.clamp(-WORLD_LIMIT, WORLD_LIMIT),
            snapped.y.clamp(-WORLD_LIMIT, WORLD_LIMIT),
        );
        let title = match self.language {
            Language::English => "Result",
            Language::Persian => "نتیجه",
        };
        let mut created = None;
        let result_wire = result.clone();
        let edit = self.apply_edit(None, |workspace| {
            let new_id = workspace.add_object(kind, position)?;
            workspace.set_title(new_id, title)?;
            workspace.set_content(new_id, result_wire)?;
            let _ = workspace.add_wire(id, new_id);
            created = Some(new_id);
            Ok(())
        });
        match edit {
            Ok(_) => {
                let new_id = created?;
                self.set_selected(Some(new_id));
                self.refresh_preview(new_id);
                self.set_status("status.inserted_result", &[&new_id.to_string()]);
                Some(new_id)
            }
            Err(error) => {
                let error = error.to_string();
                self.set_status("status.cannot_insert_result", &[&error]);
                None
            }
        }
    }

    /// Runs a keyboard shortcut action.
    pub fn handle_shortcut(&mut self, shortcut: Shortcut) -> bool {
        match shortcut {
            Shortcut::New => {
                self.new_workspace();
                true
            }
            Shortcut::Save => {
                self.save_workspace();
                true
            }
            Shortcut::Load => {
                self.load_workspace();
                true
            }
            Shortcut::Undo => self.undo(),
            Shortcut::Redo => self.redo(),
            Shortcut::NextStep => self.step_selected(SolveCommand::Next),
            Shortcut::PreviousStep => self.step_selected(SolveCommand::Previous),
            Shortcut::FinishSteps => self.step_selected(SolveCommand::Finish),
            Shortcut::ResetSteps => self.step_selected(SolveCommand::Reset),
            Shortcut::Escape => {
                let had_drag = self.drag.is_some();
                self.cancel_drag();
                had_drag
            }
            Shortcut::AutoLayout => self.auto_layout(),
        }
    }
}

fn kind_key(kind: ObjectKind) -> &'static str {
    match kind {
        ObjectKind::Expression => "kind.expression",
        ObjectKind::Equation => "kind.equation",
        ObjectKind::Set => "kind.set",
        ObjectKind::Note => "kind.note",
    }
}

/// Parses the `HESABGAR_REDUCE_MOTION` environment value.
///
/// `Some(true)` means reduced motion is requested, `Some(false)` explicitly
/// allows motion, and `None` means no decision.
pub fn parse_motion_flag(value: Option<&str>) -> Option<bool> {
    match value.map(str::trim).map(str::to_ascii_lowercase).as_deref() {
        Some("1" | "true" | "yes" | "on") => Some(true),
        Some("0" | "false" | "no" | "off") => Some(false),
        _ => None,
    }
}

/// Returns `true` when the environment requests reduced motion.
pub fn system_prefers_reduced_motion() -> bool {
    parse_motion_flag(std::env::var("HESABGAR_REDUCE_MOTION").ok().as_deref()).unwrap_or(false)
}

fn append_token(content: &str, token: &str) -> String {
    let mut next = content.to_string();
    next.push_str(token);
    next
}

/// Formats a solve error for display.
pub fn solve_error_message(error: &SolveSessionError, language: Language) -> String {
    let base = format_error_with_diagnostics(&error.error, &error.diagnostics);
    fmt(language, "status.solve_failed", &[&base])
}

/// Returns localized guidance for a failed solve.
pub fn solve_error_guidance(error: &SolveSessionError, language: Language) -> String {
    let key = match error.error.kind {
        ServiceErrorKind::Parse | ServiceErrorKind::Limit | ServiceErrorKind::Serialization => {
            "error.parse_hint"
        }
        ServiceErrorKind::Unsupported => "error.unsupported_hint",
        ServiceErrorKind::Domain
        | ServiceErrorKind::DivisionByZero
        | ServiceErrorKind::Overflow => "error.domain_hint",
        ServiceErrorKind::Cancelled => "error.default_hint",
    };
    tr(language, key).to_string()
}

/// Formats an expression trace error for display.
pub fn expression_error_message(error: &ExpressionSessionError, language: Language) -> String {
    let base = format_error_with_diagnostics(&error.error, &error.diagnostics);
    fmt(language, "status.expression_failed", &[&base])
}

/// Returns localized guidance for a failed expression trace.
pub fn expression_error_guidance(error: &ExpressionSessionError, language: Language) -> String {
    let key = match error.error.kind {
        ServiceErrorKind::Parse | ServiceErrorKind::Limit | ServiceErrorKind::Serialization => {
            "error.parse_hint"
        }
        ServiceErrorKind::Unsupported => "error.unsupported_hint",
        ServiceErrorKind::Domain
        | ServiceErrorKind::DivisionByZero
        | ServiceErrorKind::Overflow => "error.domain_hint",
        ServiceErrorKind::Cancelled => "error.default_hint",
    };
    tr(language, key).to_string()
}

fn format_error_with_diagnostics(
    error: &ServiceError,
    diagnostics: &[ServiceDiagnostic],
) -> String {
    let mut message = format!("{}: {}", error.kind.as_str(), error.message);
    for diagnostic in diagnostics {
        message.push_str(&format!(
            " | {} {}: {}",
            diagnostic.severity, diagnostic.code, diagnostic.message
        ));
    }
    message
}

fn read_limited(path: &Path, max_bytes: u64) -> Result<String, String> {
    let metadata = fs::metadata(path).map_err(|error| error.to_string())?;
    if metadata.len() > max_bytes {
        return Err(format!(
            "file is {} bytes; limit is {max_bytes} bytes",
            metadata.len()
        ));
    }
    fs::read_to_string(path).map_err(|error| error.to_string())
}

fn atomic_write(path: &Path, bytes: &[u8], max_bytes: u64) -> Result<(), String> {
    if bytes.len() as u64 > max_bytes {
        return Err(format!(
            "data is {} bytes; limit is {max_bytes} bytes",
            bytes.len()
        ));
    }
    let file_name = path
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .ok_or_else(|| "target path has no file name".to_string())?;
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty());
    let temp_name = format!(".{file_name}.tmp-{}", std::process::id());
    let temp_path = match directory {
        Some(directory) => directory.join(temp_name),
        None => PathBuf::from(temp_name),
    };
    let write_result = (|| -> Result<(), String> {
        let mut file = File::create(&temp_path).map_err(|error| error.to_string())?;
        file.write_all(bytes).map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        drop(file);
        fs::rename(&temp_path, path).map_err(|error| error.to_string())?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    write_result
}
