//! egui/eframe desktop shell for the hesabgar workspace and interactive solving.

use std::collections::HashMap;

use eframe::egui::{self, Color32, FontId, Pos2, Rect, Stroke, StrokeKind, Vec2};
use hesabgar_core::Service;
use hesabgar_workspace::{
    GRID_SIZE, MAX_ZOOM, MIN_ZOOM, ObjectId, ObjectKind, ObjectPreview, Point, Size, SolveSession,
    SolveSessionError, Viewport, WORLD_LIMIT, Workspace, WorkspaceError, WorkspaceHistory,
    highlight_segments, preview_object, snap_to_grid,
};

const WORKSPACE_FILE: &str = "hesabgar-workspace.hesab";

const PALETTE: [&str; 18] = [
    "x", "y", "0", "1", "+", "-", "*", "/", "^", "√", "(", ")", "{", "}", ",", "=", "∪", "∈",
];

const COLOR_CANVAS: Color32 = Color32::from_rgb(247, 248, 250);
const COLOR_GRID: Color32 = Color32::from_rgb(226, 230, 236);
const COLOR_ACCENT: Color32 = Color32::from_rgb(37, 99, 235);
const COLOR_BORDER: Color32 = Color32::from_rgb(176, 186, 200);
const COLOR_TEXT: Color32 = Color32::from_rgb(28, 35, 45);
const COLOR_MUTED: Color32 = Color32::from_rgb(92, 103, 118);
const COLOR_OK: Color32 = Color32::from_rgb(22, 101, 52);
const COLOR_WARN: Color32 = Color32::from_rgb(161, 98, 7);
const COLOR_ERROR: Color32 = Color32::from_rgb(185, 28, 28);
const COLOR_HIGHLIGHT_START: Color32 = Color32::from_rgb(254, 240, 138);
const COLOR_HIGHLIGHT_END: Color32 = Color32::from_rgb(191, 219, 254);

#[derive(Clone, Copy, Debug)]
struct DragState {
    id: ObjectId,
    offset: Point,
    preview: Point,
}

#[derive(Clone, Copy, Debug)]
enum SolveCommand {
    Previous,
    Next,
    Reset,
    Finish,
}

/// Desktop application state for the workspace and interactive solving.
pub struct HesabgarApp {
    service: Service,
    history: WorkspaceHistory,
    viewport: Viewport,
    selected: Option<ObjectId>,
    drag: Option<DragState>,
    previews: HashMap<ObjectId, ObjectPreview>,
    solve_sessions: HashMap<ObjectId, SolveSession>,
    solve_errors: HashMap<ObjectId, String>,
    reduced_motion: bool,
    status: String,
    canvas_size: Size,
}

impl Default for HesabgarApp {
    fn default() -> Self {
        Self {
            service: Service::new(),
            history: WorkspaceHistory::new(Workspace::new()),
            viewport: Viewport::new(),
            selected: None,
            drag: None,
            previews: HashMap::new(),
            solve_sessions: HashMap::new(),
            solve_errors: HashMap::new(),
            reduced_motion: false,
            status: "Ready. Add an object from the toolbox.".to_string(),
            canvas_size: Size::new(900.0, 600.0),
        }
    }
}

impl HesabgarApp {
    /// Creates the desktop application with a light theme.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::light());
        Self::default()
    }

    fn workspace(&self) -> &Workspace {
        self.history.present()
    }

    fn apply_edit<F>(&mut self, coalesce: Option<&str>, edit: F) -> Result<bool, WorkspaceError>
    where
        F: FnOnce(&mut Workspace) -> Result<(), WorkspaceError>,
    {
        let mut next = self.history.present().clone();
        edit(&mut next)?;
        self.history.commit(next, coalesce)
    }

    fn new_workspace(&mut self) {
        self.history.reset(Workspace::new());
        self.viewport.reset();
        self.selected = None;
        self.drag = None;
        self.previews.clear();
        self.solve_sessions.clear();
        self.solve_errors.clear();
        self.status = "New workspace.".to_string();
    }

    fn save_workspace(&mut self) {
        let result = self.history.present().serialize().and_then(|wire| {
            std::fs::write(WORKSPACE_FILE, wire).map_err(|error| {
                WorkspaceError::validation(format!("cannot write {WORKSPACE_FILE}: {error}"))
            })
        });
        match result {
            Ok(()) => self.status = format!("Saved {WORKSPACE_FILE}."),
            Err(error) => self.status = format!("Save failed: {error}"),
        }
    }

    fn load_workspace(&mut self) {
        let loaded = std::fs::read_to_string(WORKSPACE_FILE)
            .map_err(|error| {
                WorkspaceError::validation(format!("cannot read {WORKSPACE_FILE}: {error}"))
            })
            .and_then(|text| Workspace::deserialize(&text));
        match loaded {
            Ok(workspace) => {
                let count = workspace.len();
                self.history.reset(workspace);
                self.selected = None;
                self.drag = None;
                self.solve_sessions.clear();
                self.solve_errors.clear();
                self.refresh_all_previews();
                self.status = format!("Loaded {WORKSPACE_FILE} with {count} object(s).");
            }
            Err(error) => self.status = format!("Load failed: {error}"),
        }
    }

    fn undo(&mut self) {
        if self.history.undo() {
            self.after_history_change("Undo");
        } else {
            self.status = "Nothing to undo.".to_string();
        }
    }

    fn redo(&mut self) {
        if self.history.redo() {
            self.after_history_change("Redo");
        } else {
            self.status = "Nothing to redo.".to_string();
        }
    }

    fn after_history_change(&mut self, label: &str) {
        self.drag = None;
        self.history.seal();
        if let Some(id) = self.selected {
            if self.workspace().object(id).is_none() {
                self.selected = None;
            }
        }
        self.retain_valid_sessions();
        self.refresh_all_previews();
        self.status = format!("{label}: workspace restored.");
    }

    fn invalidate_solve(&mut self, id: ObjectId) {
        self.solve_sessions.remove(&id);
        self.solve_errors.remove(&id);
    }

    fn retain_valid_sessions(&mut self) {
        let invalid: Vec<ObjectId> = self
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
        for id in invalid {
            self.solve_sessions.remove(&id);
        }
        let stale_errors: Vec<ObjectId> = self
            .solve_errors
            .keys()
            .filter(|id| self.workspace().object(**id).is_none())
            .copied()
            .collect();
        for id in stale_errors {
            self.solve_errors.remove(&id);
        }
    }

    fn add_object(&mut self, kind: ObjectKind) {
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
                self.selected = Some(id);
                self.refresh_preview(id);
                self.status = format!("Added {} #{id}.", kind.label());
            }
            (Err(error), _) => self.status = format!("Cannot add object: {error}"),
            _ => {}
        }
    }

    fn insert_token(&mut self, token: &str) {
        let Some(id) = self.selected else {
            self.status = "Select a mathematical object first.".to_string();
            return;
        };
        let Some(object) = self.workspace().object(id) else {
            self.selected = None;
            return;
        };
        if !object.kind().is_math() {
            self.status = "Notes do not accept expression tokens.".to_string();
            return;
        }
        let next = append_token(object.content(), token);
        let key = format!("content:{id}");
        match self.apply_edit(Some(&key), |workspace| workspace.set_content(id, next)) {
            Ok(true) => {
                self.invalidate_solve(id);
                self.refresh_preview(id);
                self.status = format!("Inserted '{token}' into object #{id}.");
            }
            Ok(false) => {}
            Err(error) => self.status = format!("Cannot edit content: {error}"),
        }
    }

    fn refresh_preview(&mut self, id: ObjectId) {
        if let Some(preview) = self.workspace().preview(id, &self.service) {
            self.previews.insert(id, preview);
        } else {
            self.previews.remove(&id);
        }
    }

    fn refresh_all_previews(&mut self) {
        let previews = self
            .workspace()
            .objects()
            .iter()
            .map(|object| (object.id(), preview_object(object, &self.service)))
            .collect();
        self.previews = previews;
    }

    fn apply_motion_preference(&mut self) {
        for session in self.solve_sessions.values_mut() {
            session.set_reduced_motion(self.reduced_motion);
        }
    }

    fn focus_object(&mut self, position: Point, size: Size) {
        let _ = self
            .viewport
            .focus_rect(position, size, self.canvas_size, 0.16);
    }

    fn start_solve(&mut self, id: ObjectId) {
        let Some(object) = self.workspace().object(id).cloned() else {
            return;
        };
        match SolveSession::start(id, &object, "x", &self.service) {
            Ok(mut session) => {
                session.set_reduced_motion(self.reduced_motion);
                let count = session.step_count();
                self.solve_errors.remove(&id);
                self.solve_sessions.insert(id, session);
                self.focus_object(object.position(), object.size());
                self.status = format!("Solve ready for object #{id}: {count} engine step(s).");
            }
            Err(error) => {
                let message = format_solve_error(&error);
                self.solve_sessions.remove(&id);
                self.solve_errors.insert(id, message.clone());
                self.status = message;
            }
        }
    }

    fn apply_solve_command(&mut self, id: ObjectId, command: SolveCommand) {
        let Some(object) = self.workspace().object(id).cloned() else {
            return;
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
            self.status = format!("Solve step {index}/{count}: {display}");
        }
    }

    fn set_selected(&mut self, selected: Option<ObjectId>) {
        if selected != self.selected {
            self.history.seal();
            self.selected = selected;
        }
    }

    fn show_toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.heading("hesabgar");
                ui.separator();
                if ui.button("New").clicked() {
                    self.new_workspace();
                }
                if ui.button("Save").clicked() {
                    self.save_workspace();
                }
                if ui.button("Load").clicked() {
                    self.load_workspace();
                }
                ui.separator();
                if ui
                    .add_enabled(self.history.can_undo(), egui::Button::new("Undo"))
                    .clicked()
                {
                    self.undo();
                }
                if ui
                    .add_enabled(self.history.can_redo(), egui::Button::new("Redo"))
                    .clicked()
                {
                    self.redo();
                }
                ui.separator();
                if ui.button("Reset view").clicked() {
                    self.viewport.reset();
                }
                if ui.button("Zoom -").clicked() {
                    self.viewport.set_zoom(self.viewport.zoom() / 1.25);
                }
                if ui.button("Zoom +").clicked() {
                    self.viewport.set_zoom(self.viewport.zoom() * 1.25);
                }
                ui.separator();
                if ui
                    .checkbox(&mut self.reduced_motion, "Reduce motion")
                    .changed()
                {
                    self.apply_motion_preference();
                }
                ui.separator();
                ui.label(format!("Objects: {}", self.workspace().len()));
                ui.label(format!("Zoom: {:.0}%", self.viewport.zoom() * 100.0));
            });
            ui.add_space(4.0);
        });
    }

    fn show_toolbox(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("toolbox")
            .resizable(true)
            .default_width(220.0)
            .show(ctx, |ui| {
                ui.add_space(6.0);
                ui.heading("Object toolbox");
                ui.label("Add objects at the view center, then drag them on the canvas.");
                ui.add_space(6.0);
                for kind in ObjectKind::ALL {
                    if ui
                        .add_sized(
                            [ui.available_width(), 32.0],
                            egui::Button::new(format!("Add {}", kind.label())),
                        )
                        .clicked()
                    {
                        self.add_object(kind);
                    }
                }
                ui.separator();
                ui.heading("Expression composition");
                let can_compose = self.selected.is_some_and(|id| {
                    self.workspace()
                        .object(id)
                        .is_some_and(|object| object.kind().is_math())
                });
                ui.label("Select an expression, equation, or set, then insert:");
                ui.horizontal_wrapped(|ui| {
                    for token in PALETTE {
                        if ui
                            .add_enabled(can_compose, egui::Button::new(token))
                            .clicked()
                        {
                            self.insert_token(token);
                        }
                    }
                });
                ui.separator();
                ui.label("Canvas controls:");
                ui.label("Drag objects to move them.");
                ui.label("Drag empty space or use the middle button to pan.");
                ui.label("Use the mouse wheel to zoom around the pointer.");
                ui.label("Select an equation and use Solve step by step.");
                ui.label("Undo and Redo cover workspace edits.");
                ui.label(format!(
                    "Grid: {GRID_SIZE:.0} units; zoom: {:.0}% to {:.0}%.",
                    MIN_ZOOM * 100.0,
                    MAX_ZOOM * 100.0
                ));
            });
    }

    fn show_inspector(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("inspector")
            .resizable(true)
            .default_width(360.0)
            .show(ctx, |ui| {
                ui.add_space(6.0);
                ui.heading("Inspector");
                let Some(id) = self.selected else {
                    ui.label("Select an object on the canvas.");
                    return;
                };
                let Some(object) = self.workspace().object(id) else {
                    self.selected = None;
                    ui.label("Select an object on the canvas.");
                    return;
                };
                let kind = object.kind();
                let position = object.position();
                let size = object.size();
                let mut title = object.title().to_string();
                let mut content = object.content().to_string();

                ui.label(format!("{} #{}", kind.label(), id));
                ui.label("Title");
                let title_edit = ui
                    .add(egui::TextEdit::singleline(&mut title).desired_width(f32::INFINITY))
                    .changed();
                if title_edit {
                    let key = format!("title:{id}");
                    match self.apply_edit(Some(&key), |workspace| workspace.set_title(id, title)) {
                        Ok(_) => {}
                        Err(error) => self.status = format!("Cannot set title: {error}"),
                    }
                }
                ui.label("Content");
                let edit = ui.add_enabled(
                    kind.is_math(),
                    egui::TextEdit::multiline(&mut content)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace),
                );
                if edit.changed() {
                    let key = format!("content:{id}");
                    match self
                        .apply_edit(Some(&key), |workspace| workspace.set_content(id, content))
                    {
                        Ok(true) => {
                            self.invalidate_solve(id);
                            self.refresh_preview(id);
                        }
                        Ok(false) => {}
                        Err(error) => self.status = format!("Cannot set content: {error}"),
                    }
                }
                ui.label(format!(
                    "Position: ({:.0}, {:.0}) | Size: {:.0} x {:.0}",
                    position.x, position.y, size.width, size.height
                ));
                ui.horizontal(|ui| {
                    if ui.button("Bring to front").clicked() {
                        let result = self.apply_edit(None, |workspace| {
                            let _ = workspace.bring_to_front(id);
                            Ok(())
                        });
                        if let Err(error) = result {
                            self.status = format!("Cannot move object: {error}");
                        }
                    }
                    if ui.button("Delete").clicked() {
                        match self.apply_edit(None, |workspace| {
                            workspace.remove_object(id);
                            Ok(())
                        }) {
                            Ok(_) => {
                                self.selected = None;
                                self.drag = None;
                                self.previews.remove(&id);
                                self.invalidate_solve(id);
                                self.status = format!("Deleted object #{id}.");
                            }
                            Err(error) => self.status = format!("Cannot delete object: {error}"),
                        }
                    }
                });
                ui.separator();
                ui.heading("Validation");
                match self.previews.get(&id) {
                    Some(ObjectPreview::Plain) => {
                        ui.colored_label(COLOR_MUTED, "Plain note (no math validation).");
                    }
                    Some(ObjectPreview::Valid {
                        display,
                        diagnostics,
                    }) => {
                        if diagnostics.is_empty() {
                            ui.colored_label(COLOR_OK, "Valid");
                        } else {
                            ui.colored_label(COLOR_WARN, "Valid with diagnostics");
                        }
                        ui.monospace(display);
                        for diagnostic in diagnostics {
                            ui.colored_label(
                                COLOR_WARN,
                                format!(
                                    "{} {}: {}",
                                    diagnostic.severity, diagnostic.code, diagnostic.message
                                ),
                            );
                            if let Some(suggestion) = &diagnostic.suggestion {
                                ui.label(format!("Help: {suggestion}"));
                            }
                        }
                    }
                    Some(ObjectPreview::Invalid { error, diagnostics }) => {
                        ui.colored_label(COLOR_ERROR, format!("Invalid: {}", error.message));
                        if let Some(position) = error.position {
                            ui.label(format!("Error byte position: {position}"));
                        }
                        for diagnostic in diagnostics {
                            ui.colored_label(
                                COLOR_WARN,
                                format!(
                                    "{} {}: {}",
                                    diagnostic.severity, diagnostic.code, diagnostic.message
                                ),
                            );
                        }
                    }
                    None => {
                        ui.label("No validation preview yet.");
                    }
                }
                self.show_solve_section(ui, id);
            });
    }

    fn show_solve_section(&mut self, ui: &mut egui::Ui, id: ObjectId) {
        let is_equation = self
            .workspace()
            .object(id)
            .is_some_and(|object| object.kind() == ObjectKind::Equation);
        if !is_equation {
            return;
        }
        ui.separator();
        ui.heading("Interactive solving");
        ui.label("Solve for symbol x using detailed engine explanations.");
        if ui
            .add_sized(
                [ui.available_width(), 30.0],
                egui::Button::new("Solve step by step"),
            )
            .clicked()
        {
            self.start_solve(id);
        }
        if let Some(error) = self.solve_errors.get(&id).cloned() {
            ui.colored_label(COLOR_ERROR, error);
        }
        let mut command = None;
        let Some(session) = self.solve_sessions.get_mut(&id) else {
            ui.label("No solve session yet.");
            return;
        };
        let index = session.current_step_index();
        let count = session.step_count();
        ui.label(format!("Step {index} of {count}"));
        ui.horizontal(|ui| {
            if ui
                .add_enabled(session.can_previous(), egui::Button::new("Previous"))
                .clicked()
            {
                command = Some(SolveCommand::Previous);
            }
            if ui
                .add_enabled(session.can_next(), egui::Button::new("Next"))
                .clicked()
            {
                command = Some(SolveCommand::Next);
            }
            if ui
                .add_enabled(!session.is_at_start(), egui::Button::new("Reset"))
                .clicked()
            {
                command = Some(SolveCommand::Reset);
            }
            if ui
                .add_enabled(!session.is_at_end(), egui::Button::new("Finish"))
                .clicked()
            {
                command = Some(SolveCommand::Finish);
            }
        });

        let display = session.current_display().to_string();
        let highlights = session.current_highlights();
        let segments = highlight_segments(&display, &highlights);
        let progress = session.animation_progress();
        let highlight_fill = blend_color(
            COLOR_HIGHLIGHT_START,
            COLOR_HIGHLIGHT_END,
            progress.unwrap_or(1.0) as f32,
        );
        ui.add_space(2.0);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.horizontal_wrapped(|ui| {
                for segment in segments {
                    if segment.text.is_empty() {
                        continue;
                    }
                    let text = egui::RichText::new(segment.text)
                        .monospace()
                        .size(15.0)
                        .color(COLOR_TEXT);
                    if segment.highlighted {
                        ui.label(text.background_color(highlight_fill));
                    } else {
                        ui.label(text);
                    }
                }
            });
        });
        if let Some(progress) = progress {
            ui.add(egui::ProgressBar::new(progress as f32).desired_width(ui.available_width()));
        }
        if let Some(step) = session.current_step() {
            ui.add_space(4.0);
            ui.label(format!("Operation: {}", step.operation));
            ui.label(&step.explanation);
            ui.label(format!("Rule: {} ({})", step.rule_statement, step.rule_id));
            let verification_color = if step.verification.starts_with("candidate_needs_check")
                || step.verification.starts_with("not_verified")
            {
                COLOR_WARN
            } else {
                COLOR_OK
            };
            ui.colored_label(
                verification_color,
                format!("Verification: {}", step.verification),
            );
            for condition in &step.conditions {
                ui.label(format!(
                    "Condition: {} ({})",
                    condition.expression, condition.requirement
                ));
            }
            if !step.changed_region.targets.is_empty() {
                let targets: Vec<String> = step
                    .changed_region
                    .targets
                    .iter()
                    .map(|target| {
                        if target.text.is_empty() {
                            target.id.to_string()
                        } else {
                            format!("{} = {}", target.id, target.text)
                        }
                    })
                    .collect();
                ui.label(format!("Changed nodes: {}", targets.join(", ")));
            }
            if !step.changed_region.spans.is_empty() {
                let spans: Vec<String> = step
                    .changed_region
                    .spans
                    .iter()
                    .map(|span| format!("{}..{}", span.start, span.end))
                    .collect();
                ui.label(format!("Source spans: {}", spans.join(", ")));
            }
            ui.label(format!("Before: {}", step.before_display));
            ui.label(format!("After: {}", step.after_display));
        } else {
            ui.add_space(4.0);
            ui.label("Initial equation state. Use Next to apply engine step 1.");
        }
        if session.is_at_end() {
            ui.separator();
            ui.colored_label(
                COLOR_OK,
                format!("Solution: {}", session.display_solution()),
            );
            ui.label(format!("Final verification: {}", session.verification()));
        }
        for diagnostic in session.diagnostics() {
            ui.colored_label(
                COLOR_WARN,
                format!(
                    "{} {}: {}",
                    diagnostic.severity, diagnostic.code, diagnostic.message
                ),
            );
        }
        if let Some(command) = command {
            self.apply_solve_command(id, command);
        }
    }

    fn show_status(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label(&self.status);
                ui.separator();
                ui.label(format!("Workspace file: {WORKSPACE_FILE}"));
            });
            ui.add_space(2.0);
        });
    }

    fn show_canvas(&mut self, ui: &mut egui::Ui) {
        let available = ui.available_size();
        self.canvas_size = Size::new(
            f64::from(available.x.max(1.0)),
            f64::from(available.y.max(1.0)),
        );
        let (response, painter) = ui.allocate_painter(available, egui::Sense::click_and_drag());
        let canvas_rect = response.rect;
        painter.rect_filled(canvas_rect, egui::CornerRadius::ZERO, COLOR_CANVAS);

        let pointer_screen = ui.input(|input| input.pointer.interact_pos());
        let pointer_world = pointer_screen.map(|position| {
            let relative = position - canvas_rect.min;
            self.viewport
                .screen_to_world(Point::new(f64::from(relative.x), f64::from(relative.y)))
        });

        if response.hovered() {
            let scroll = ui.input(|input| input.smooth_scroll_delta.y);
            if scroll.abs() > 0.0 {
                if let Some(screen) = pointer_screen {
                    let relative = screen - canvas_rect.min;
                    let factor = (f64::from(scroll) * 0.0015).exp();
                    self.viewport.zoom_at(
                        Point::new(f64::from(relative.x), f64::from(relative.y)),
                        factor,
                    );
                }
            }
        }

        if response.drag_started_by(egui::PointerButton::Primary) {
            if let Some(world) = pointer_world {
                if let Some(id) = self.workspace().hit_test(world) {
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
                } else {
                    self.set_selected(None);
                    self.drag = None;
                }
            }
        }

        if response.dragged_by(egui::PointerButton::Primary) {
            if let Some(drag) = self.drag.as_mut() {
                if let Some(world) = pointer_world {
                    let raw = Point::new(world.x - drag.offset.x, world.y - drag.offset.y);
                    let target = snap_to_grid(raw);
                    drag.preview = Point::new(
                        target.x.clamp(-WORLD_LIMIT, WORLD_LIMIT),
                        target.y.clamp(-WORLD_LIMIT, WORLD_LIMIT),
                    );
                }
            } else {
                let delta = response.drag_delta();
                self.viewport
                    .pan_by_screen(Point::new(f64::from(delta.x), f64::from(delta.y)));
            }
        }
        if response.dragged_by(egui::PointerButton::Middle) {
            let delta = response.drag_delta();
            self.viewport
                .pan_by_screen(Point::new(f64::from(delta.x), f64::from(delta.y)));
        }
        if response.drag_stopped_by(egui::PointerButton::Primary) {
            if let Some(drag) = self.drag.take() {
                match self.apply_edit(None, |workspace| {
                    workspace.move_object(drag.id, drag.preview)
                }) {
                    Ok(true) => {
                        self.status = format!("Moved object #{}.", drag.id);
                    }
                    Ok(false) => {}
                    Err(error) => self.status = format!("Cannot move object: {error}"),
                }
            }
        }
        if response.clicked_by(egui::PointerButton::Primary) {
            if let Some(world) = pointer_world {
                let hit = self.workspace().hit_test(world);
                self.set_selected(hit);
            }
        }

        self.draw_grid(&painter, canvas_rect);
        self.draw_objects(&painter, canvas_rect);

        if self.workspace().is_empty() {
            painter.text(
                canvas_rect.center(),
                egui::Align2::CENTER_CENTER,
                "Use the Object toolbox to add a mathematical object.",
                FontId::proportional(18.0),
                COLOR_MUTED,
            );
        }
    }

    fn draw_grid(&self, painter: &egui::Painter, canvas_rect: Rect) {
        let top_left = self.viewport.screen_to_world(Point::new(0.0, 0.0));
        let bottom_right = self.viewport.screen_to_world(Point::new(
            f64::from(canvas_rect.width()),
            f64::from(canvas_rect.height()),
        ));
        let start_x = (top_left.x / GRID_SIZE).floor() as i64;
        let end_x = (bottom_right.x / GRID_SIZE).ceil() as i64;
        let start_y = (top_left.y / GRID_SIZE).floor() as i64;
        let end_y = (bottom_right.y / GRID_SIZE).ceil() as i64;
        let stroke = Stroke::new(1.0_f32, COLOR_GRID);
        for index in start_x..=end_x {
            let screen_x = self
                .viewport
                .world_to_screen(Point::new(index as f64 * GRID_SIZE, 0.0))
                .x;
            let x = canvas_rect.left() + screen_x as f32;
            if x >= canvas_rect.left() && x <= canvas_rect.right() {
                painter.line_segment(
                    [
                        Pos2::new(x, canvas_rect.top()),
                        Pos2::new(x, canvas_rect.bottom()),
                    ],
                    stroke,
                );
            }
        }
        for index in start_y..=end_y {
            let screen_y = self
                .viewport
                .world_to_screen(Point::new(0.0, index as f64 * GRID_SIZE))
                .y;
            let y = canvas_rect.top() + screen_y as f32;
            if y >= canvas_rect.top() && y <= canvas_rect.bottom() {
                painter.line_segment(
                    [
                        Pos2::new(canvas_rect.left(), y),
                        Pos2::new(canvas_rect.right(), y),
                    ],
                    stroke,
                );
            }
        }
    }

    fn draw_objects(&self, painter: &egui::Painter, canvas_rect: Rect) {
        let zoom = self.viewport.zoom();
        for object in self.workspace().objects() {
            let position = self
                .drag
                .filter(|drag| drag.id == object.id())
                .map(|drag| drag.preview)
                .unwrap_or_else(|| object.position());
            let screen = self.viewport.world_to_screen(position);
            let min = canvas_rect.min + Vec2::new(screen.x as f32, screen.y as f32);
            let size = object.size();
            let rect = Rect::from_min_size(
                min,
                Vec2::new((size.width * zoom) as f32, (size.height * zoom) as f32),
            );
            if !canvas_rect.intersects(rect) {
                continue;
            }
            let selected = self.selected == Some(object.id());
            let active_solve = self.solve_sessions.get(&object.id()).filter(|_| selected);
            painter.rect_filled(rect, egui::CornerRadius::same(8), card_color(object.kind()));
            let border = if selected {
                let progress = active_solve
                    .and_then(SolveSession::animation_progress)
                    .unwrap_or(1.0) as f32;
                Stroke::new(
                    2.5_f32,
                    blend_color(COLOR_HIGHLIGHT_END, COLOR_ACCENT, progress),
                )
            } else {
                Stroke::new(1.0_f32, COLOR_BORDER)
            };
            painter.rect_stroke(
                rect,
                egui::CornerRadius::same(8),
                border,
                StrokeKind::Inside,
            );

            let scale = zoom as f32;
            let title_size = (15.0 * scale).clamp(9.0, 20.0);
            let body_size = (13.0 * scale).clamp(9.0, 17.0);
            let padding = (12.0 * scale).clamp(6.0, 14.0);
            painter.text(
                rect.min + Vec2::new(padding, 7.0 * scale),
                egui::Align2::LEFT_TOP,
                truncate_single_line(object.title(), 28),
                FontId::proportional(title_size),
                COLOR_TEXT,
            );
            let title_offset = 30.0 * scale;
            if rect.height() > title_offset + body_size * 2.0 {
                let max_chars = ((rect.width() / (body_size * 0.62)).max(4.0)) as usize;
                let content = active_solve
                    .map(|session| session.current_display())
                    .unwrap_or_else(|| object.content());
                let content = truncate_for_card(content, max_chars, 2);
                painter.text(
                    rect.min + Vec2::new(padding, title_offset),
                    egui::Align2::LEFT_TOP,
                    content,
                    FontId::monospace(body_size),
                    COLOR_MUTED,
                );
            }
            let preview = active_solve
                .map(|session| {
                    if session.is_at_end() {
                        (
                            format!("Solution: {}", session.display_solution()),
                            COLOR_OK,
                        )
                    } else {
                        (
                            format!(
                                "Step {} / {} | {}",
                                session.current_step_index(),
                                session.step_count(),
                                session
                                    .current_step()
                                    .map(|step| step.operation.as_str())
                                    .unwrap_or("ready")
                            ),
                            COLOR_ACCENT,
                        )
                    }
                })
                .or_else(|| self.previews.get(&object.id()).map(preview_label));
            if let Some((label, color)) = preview {
                if rect.height() > 58.0 * scale {
                    painter.text(
                        rect.min + Vec2::new(padding, rect.height() - 6.0 * scale),
                        egui::Align2::LEFT_BOTTOM,
                        truncate_single_line(&label, 38),
                        FontId::proportional((11.0 * scale).clamp(8.0, 14.0)),
                        color,
                    );
                }
            }
        }
    }
}

impl eframe::App for HesabgarApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let delta_ms = f64::from(ctx.input(|input| input.stable_dt)) * 1000.0;
        let mut animating = false;
        for session in self.solve_sessions.values_mut() {
            if session.advance_animation(delta_ms) {
                animating = true;
            }
        }
        if animating {
            ctx.request_repaint();
        }
        self.show_toolbar(ctx);
        self.show_status(ctx);
        self.show_toolbox(ctx);
        self.show_inspector(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| self.show_canvas(ui));
    }
}

fn card_color(kind: ObjectKind) -> Color32 {
    match kind {
        ObjectKind::Expression => Color32::from_rgb(239, 246, 255),
        ObjectKind::Equation => Color32::from_rgb(240, 253, 244),
        ObjectKind::Set => Color32::from_rgb(254, 249, 235),
        ObjectKind::Note => Color32::from_rgb(245, 243, 255),
    }
}

fn preview_label(preview: &ObjectPreview) -> (String, Color32) {
    match preview {
        ObjectPreview::Plain => ("Plain note".to_string(), COLOR_MUTED),
        ObjectPreview::Valid {
            display,
            diagnostics,
        } => {
            if diagnostics.is_empty() {
                (format!("OK: {display}"), COLOR_OK)
            } else {
                (format!("WARN: {display}"), COLOR_WARN)
            }
        }
        ObjectPreview::Invalid { error, .. } => (format!("ERR: {}", error.message), COLOR_ERROR),
    }
}

fn format_solve_error(error: &SolveSessionError) -> String {
    let mut message = format!("Solve failed: {}", error);
    for diagnostic in &error.diagnostics {
        message.push_str(&format!(
            " | {} {}: {}",
            diagnostic.severity, diagnostic.code, diagnostic.message
        ));
    }
    message
}

fn blend_color(start: Color32, end: Color32, progress: f32) -> Color32 {
    let progress = progress.clamp(0.0, 1.0);
    let blend = |left: u8, right: u8| -> u8 {
        let left = f32::from(left);
        let right = f32::from(right);
        (left + (right - left) * progress).round() as u8
    };
    Color32::from_rgb(
        blend(start.r(), end.r()),
        blend(start.g(), end.g()),
        blend(start.b(), end.b()),
    )
}

fn append_token(content: &str, token: &str) -> String {
    let mut next = content.to_string();
    next.push_str(token);
    next
}

fn truncate_single_line(text: &str, max_chars: usize) -> String {
    let first_line = text.lines().next().unwrap_or("");
    if first_line.chars().count() <= max_chars {
        first_line.to_string()
    } else {
        let mut out: String = first_line
            .chars()
            .take(max_chars.saturating_sub(1))
            .collect();
        out.push('~');
        out
    }
}

fn truncate_for_card(text: &str, max_chars_per_line: usize, max_lines: usize) -> String {
    let mut out = String::new();
    for (index, line) in text.lines().take(max_lines).enumerate() {
        if index > 0 {
            out.push('\n');
        }
        if line.chars().count() > max_chars_per_line {
            out.extend(line.chars().take(max_chars_per_line));
            out.push('~');
        } else {
            out.push_str(line);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{
        append_token, blend_color, format_solve_error, truncate_for_card, truncate_single_line,
    };
    use hesabgar_core::{ServiceDiagnostic, ServiceError, ServiceErrorKind};
    use hesabgar_workspace::SolveSessionError;

    #[test]
    fn palette_tokens_append_to_content() {
        assert_eq!(append_token("x", "+"), "x+");
        assert_eq!(append_token("", "√"), "√");
        assert_eq!(append_token("x +", " 1"), "x + 1");
    }

    #[test]
    fn card_text_truncates_long_lines() {
        assert_eq!(truncate_single_line("short", 10), "short");
        assert_eq!(truncate_single_line("line one\nline two", 20), "line one");
        assert_eq!(truncate_single_line("abcdefghij", 5), "abcd~");
        assert_eq!(truncate_for_card("abcdef", 4, 2), "abcd~");
        assert_eq!(truncate_for_card("abcdef\ngh", 4, 2), "abcd~\ngh");
        assert_eq!(truncate_for_card("one\ntwo\nthree", 10, 2), "one\ntwo");
    }

    #[test]
    fn highlight_helpers_blend_colors() {
        assert_eq!(
            blend_color(
                super::COLOR_HIGHLIGHT_START,
                super::COLOR_HIGHLIGHT_END,
                0.0
            ),
            super::COLOR_HIGHLIGHT_START
        );
        assert_eq!(
            blend_color(
                super::COLOR_HIGHLIGHT_START,
                super::COLOR_HIGHLIGHT_END,
                1.0
            ),
            super::COLOR_HIGHLIGHT_END
        );
    }

    #[test]
    fn solve_error_format_includes_diagnostics() {
        let error = SolveSessionError {
            error: ServiceError {
                kind: ServiceErrorKind::Unsupported,
                message: "unsupported equation".to_string(),
                position: None,
            },
            diagnostics: vec![ServiceDiagnostic {
                code: "E003".to_string(),
                name: "domain-error".to_string(),
                severity: "warning".to_string(),
                message: "domain warning".to_string(),
                span_start: None,
                span_end: None,
                suggestion: None,
            }],
        };
        let message = format_solve_error(&error);
        assert!(message.contains("Solve failed"));
        assert!(message.contains("warning E003: domain warning"));
    }
}
