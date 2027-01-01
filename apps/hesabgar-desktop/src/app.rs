//! egui/eframe desktop shell for the hesabgar workspace and interactive solving.

use std::sync::Arc;

use eframe::egui::{
    self, Align, Color32, FontData, FontDefinitions, FontFamily, FontId, Layout, Pos2, Rect,
    Stroke, StrokeKind, Vec2,
};
use hesabgar_core::SolveStep;
use hesabgar_workspace::{
    ExpressionSession, GRID_SIZE, MAX_ZOOM, MIN_ZOOM, ObjectId, ObjectKind, ObjectPreview, Point,
    Size, SolveSession, TextHighlight, highlight_segments,
};

use crate::controller::{
    DesktopController, EXAMPLES, MotionPreference, PALETTE, Shortcut, SolveCommand,
};
use crate::i18n::{Language, fmt, tr};

const PERSIAN_FONT: &[u8] = include_bytes!("../assets/fonts/Vazirmatn-Regular.ttf");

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
const COLOR_WIRE: Color32 = Color32::from_rgb(100, 116, 139);

/// Desktop application shell over the window-free controller.
#[derive(Default)]
pub struct HesabgarApp {
    controller: DesktopController,
}

impl HesabgarApp {
    /// Creates the desktop application with a light theme and Persian font.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::light());
        install_persian_font(&cc.egui_ctx);
        Self::default()
    }

    /// Creates the application around an existing window-free controller.
    pub fn from_controller(controller: DesktopController) -> Self {
        Self { controller }
    }

    /// Returns the window-free controller.
    pub fn controller(&self) -> &DesktopController {
        &self.controller
    }

    /// Returns the mutable window-free controller.
    pub fn controller_mut(&mut self) -> &mut DesktopController {
        &mut self.controller
    }

    fn language(&self) -> Language {
        self.controller.language()
    }

    fn show_toolbar(&mut self, ctx: &egui::Context) {
        let language = self.language();
        let rtl = language.is_rtl();
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            with_panel_layout(ui, rtl, |ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.heading(tr(language, "app.tagline"));
                    ui.separator();
                    if ui.button(tr(language, "toolbar.new")).clicked() {
                        self.controller.new_workspace();
                    }
                    if ui.button(tr(language, "toolbar.save")).clicked() {
                        self.controller.save_workspace();
                    }
                    if ui.button(tr(language, "toolbar.load")).clicked() {
                        self.controller.load_workspace();
                    }
                    ui.separator();
                    if ui
                        .add_enabled(
                            self.controller.history().can_undo(),
                            egui::Button::new(tr(language, "toolbar.undo")),
                        )
                        .clicked()
                    {
                        self.controller.undo();
                    }
                    if ui
                        .add_enabled(
                            self.controller.history().can_redo(),
                            egui::Button::new(tr(language, "toolbar.redo")),
                        )
                        .clicked()
                    {
                        self.controller.redo();
                    }
                    ui.separator();
                    if ui.button(tr(language, "toolbar.reset_view")).clicked() {
                        self.controller.reset_viewport();
                    }
                    if ui.button(tr(language, "toolbar.zoom_out")).clicked() {
                        let zoom = self.controller.viewport().zoom() / 1.25;
                        self.controller.set_zoom(zoom);
                    }
                    if ui.button(tr(language, "toolbar.zoom_in")).clicked() {
                        let zoom = self.controller.viewport().zoom() * 1.25;
                        self.controller.set_zoom(zoom);
                    }
                    ui.separator();
                    if ui.button(tr(language, "toolbar.auto_layout")).clicked() {
                        self.controller.auto_layout();
                    }
                    ui.separator();
                    let mut reduced = self.controller.reduced_motion();
                    if ui
                        .checkbox(&mut reduced, tr(language, "toolbar.reduce_motion"))
                        .changed()
                    {
                        self.controller.set_reduced_motion(reduced);
                    }
                    let mut follow = self.controller.motion_preference() == MotionPreference::Auto;
                    if ui
                        .checkbox(&mut follow, tr(language, "toolbar.follow_system"))
                        .changed()
                    {
                        self.controller.set_follow_system_motion(follow);
                    }
                    ui.separator();
                    ui.label(tr(language, "toolbar.language"));
                    let mut selected = language;
                    egui::ComboBox::from_id_salt("language-selector")
                        .selected_text(tr(
                            language,
                            match selected {
                                Language::English => "language.english",
                                Language::Persian => "language.persian",
                            },
                        ))
                        .show_ui(ui, |ui| {
                            for option in [Language::English, Language::Persian] {
                                let label = tr(
                                    language,
                                    match option {
                                        Language::English => "language.english",
                                        Language::Persian => "language.persian",
                                    },
                                );
                                if ui.selectable_value(&mut selected, option, label).clicked() {
                                    // Applied after the closure below.
                                }
                            }
                        });
                    if selected != language {
                        self.controller.set_language(selected);
                    }
                    ui.separator();
                    ui.label(fmt(
                        language,
                        "toolbar.objects",
                        &[&self.controller.workspace().len().to_string()],
                    ));
                    ui.label(fmt(
                        language,
                        "toolbar.zoom",
                        &[&format!("{:.0}", self.controller.viewport().zoom() * 100.0)],
                    ));
                });
                ui.add_space(4.0);
            });
        });
    }

    fn show_status(&mut self, ctx: &egui::Context) {
        let language = self.language();
        let rtl = language.is_rtl();
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            with_panel_layout(ui, rtl, |ui| {
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(self.controller.status());
                    ui.separator();
                    let name = self
                        .controller
                        .workspace_path()
                        .file_name()
                        .map(|value| value.to_string_lossy().into_owned())
                        .unwrap_or_else(|| self.controller.workspace_path().display().to_string());
                    ui.label(name);
                });
                ui.add_space(2.0);
            });
        });
    }

    fn show_toolbox(&mut self, ctx: &egui::Context) {
        let language = self.language();
        let rtl = language.is_rtl();
        egui::SidePanel::left("toolbox")
            .resizable(true)
            .default_width(220.0)
            .show(ctx, |ui| {
                with_panel_layout(ui, rtl, |ui| {
                    ui.add_space(6.0);
                    ui.heading(tr(language, "toolbox.heading"));
                    ui.label(tr(language, "toolbox.hint"));
                    ui.add_space(6.0);
                    for kind in ObjectKind::ALL {
                        let label =
                            fmt(language, "toolbox.add", &[self.controller.kind_label(kind)]);
                        if ui
                            .add_sized([ui.available_width(), 32.0], egui::Button::new(label))
                            .clicked()
                        {
                            self.controller.add_object(kind);
                        }
                    }
                    ui.separator();
                    ui.heading(tr(language, "toolbox.palette_heading"));
                    let can_compose = self.controller.selected().is_some_and(|id| {
                        self.controller
                            .workspace()
                            .object(id)
                            .is_some_and(|object| object.kind().is_math())
                    });
                    ui.label(tr(language, "toolbox.palette_hint"));
                    ui.horizontal_wrapped(|ui| {
                        for token in PALETTE {
                            if ui
                                .add_enabled(can_compose, egui::Button::new(token))
                                .clicked()
                            {
                                self.controller.insert_token(token);
                            }
                        }
                    });
                    ui.separator();
                    ui.heading(tr(language, "examples.heading"));
                    for (index, info) in EXAMPLES.iter().enumerate() {
                        let title = tr(language, info.title_key);
                        let description = tr(language, info.description_key);
                        if ui
                            .add_sized(
                                [ui.available_width(), 30.0],
                                egui::Button::new(title).selected(false),
                            )
                            .on_hover_text(description)
                            .clicked()
                        {
                            self.controller.load_example(index);
                        }
                    }
                    ui.separator();
                    ui.heading(tr(language, "toolbox.wires_heading"));
                    ui.label(tr(language, "toolbox.wires_hint"));
                    if ui.button(tr(language, "toolbox.connect_next")).clicked() {
                        self.controller.connect_selected_to_next();
                    }
                    if ui.button(tr(language, "toolbox.remove_wires")).clicked() {
                        self.controller.remove_selected_wires();
                    }
                    ui.separator();
                    ui.label(tr(language, "toolbox.controls_heading"));
                    ui.label(tr(language, "toolbox.control_drag"));
                    ui.label(tr(language, "toolbox.control_pan"));
                    ui.label(tr(language, "toolbox.control_zoom"));
                    ui.label(tr(language, "toolbox.control_solve"));
                    ui.label(tr(language, "toolbox.control_expression"));
                    ui.label(tr(language, "toolbox.control_undo"));
                    ui.label(fmt(
                        language,
                        "toolbox.grid",
                        &[
                            &format!("{GRID_SIZE:.0}"),
                            &format!("{:.0}", MIN_ZOOM * 100.0),
                            &format!("{:.0}", MAX_ZOOM * 100.0),
                        ],
                    ));
                });
            });
    }

    fn show_inspector(&mut self, ctx: &egui::Context) {
        let language = self.language();
        let rtl = language.is_rtl();
        egui::SidePanel::right("inspector")
            .resizable(true)
            .default_width(380.0)
            .show(ctx, |ui| {
                with_panel_layout(ui, rtl, |ui| {
                    ui.add_space(6.0);
                    ui.heading(tr(language, "inspector.heading"));
                    let Some(id) = self.controller.selected() else {
                        ui.label(tr(language, "inspector.select"));
                        return;
                    };
                    let Some(object) = self.controller.workspace().object(id).cloned() else {
                        self.controller.set_selected(None);
                        ui.label(tr(language, "inspector.select"));
                        return;
                    };
                    let kind = object.kind();
                    let position = object.position();
                    let size = object.size();
                    let mut title = object.title().to_string();
                    let mut content = object.content().to_string();

                    ui.label(format!("{} #{}", self.controller.kind_label(kind), id));
                    ui.label(tr(language, "inspector.title"));
                    let title_edit = ui
                        .add(
                            egui::TextEdit::singleline(&mut title)
                                .desired_width(f32::INFINITY)
                                .hint_text(tr(language, "inspector.title")),
                        )
                        .changed();
                    if title_edit {
                        self.controller.set_title(id, title);
                    }
                    ui.label(tr(language, "inspector.content"));
                    let edit = ui.add_enabled(
                        kind.is_math(),
                        egui::TextEdit::multiline(&mut content)
                            .desired_rows(3)
                            .desired_width(f32::INFINITY)
                            .font(egui::TextStyle::Monospace),
                    );
                    if edit.changed() {
                        self.controller.set_content(id, content);
                    }
                    ui.label(fmt(
                        language,
                        "inspector.position",
                        &[
                            &format!("{:.0}", position.x),
                            &format!("{:.0}", position.y),
                            &format!("{:.0}", size.width),
                            &format!("{:.0}", size.height),
                        ],
                    ));
                    ui.horizontal(|ui| {
                        if ui.button(tr(language, "inspector.bring_front")).clicked() {
                            self.controller.bring_to_front(id);
                        }
                        if ui.button(tr(language, "inspector.delete")).clicked() {
                            self.controller.delete_object(id);
                        }
                    });
                    ui.separator();
                    ui.heading(tr(language, "inspector.wires_heading"));
                    let wires: Vec<(ObjectId, ObjectId)> = self
                        .controller
                        .workspace()
                        .wires()
                        .iter()
                        .filter(|wire| wire.from() == id || wire.to() == id)
                        .map(|wire| (wire.from(), wire.to()))
                        .collect();
                    if wires.is_empty() {
                        ui.label(tr(language, "inspector.wires_none"));
                    } else {
                        for (from, to) in wires {
                            ui.label(fmt(
                                language,
                                "inspector.wire",
                                &[&from.to_string(), &to.to_string()],
                            ));
                        }
                    }
                    ui.separator();
                    ui.heading(tr(language, "validation.heading"));
                    let preview = self.controller.previews().get(&id).cloned();
                    match preview {
                        Some(ObjectPreview::Plain) => {
                            ui.colored_label(COLOR_MUTED, tr(language, "validation.plain"));
                        }
                        Some(ObjectPreview::Valid {
                            display,
                            diagnostics,
                        }) => {
                            if diagnostics.is_empty() {
                                ui.colored_label(COLOR_OK, tr(language, "validation.valid"));
                            } else {
                                ui.colored_label(
                                    COLOR_WARN,
                                    tr(language, "validation.valid_diagnostics"),
                                );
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
                                    ui.label(fmt(
                                        language,
                                        "validation.help",
                                        &[suggestion.as_str()],
                                    ));
                                }
                            }
                        }
                        Some(ObjectPreview::Invalid { error, diagnostics }) => {
                            ui.colored_label(
                                COLOR_ERROR,
                                fmt(language, "validation.invalid", &[&error.message]),
                            );
                            if let Some(position) = error.position {
                                ui.label(fmt(
                                    language,
                                    "validation.error_position",
                                    &[&position.to_string()],
                                ));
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
                            ui.label(tr(language, "validation.none"));
                        }
                    }
                    if kind == ObjectKind::Equation {
                        self.show_solve_section(ui, id);
                    } else if kind == ObjectKind::Expression {
                        self.show_expression_section(ui, id);
                    }
                });
            });
    }

    fn show_solve_section(&mut self, ui: &mut egui::Ui, id: ObjectId) {
        let language = self.language();
        ui.separator();
        ui.heading(tr(language, "solve.heading"));
        ui.label(tr(language, "solve.hint"));
        let mut symbol = self.controller.solve_symbol().to_string();
        ui.horizontal(|ui| {
            ui.label(tr(language, "solve.symbol"));
            let response = ui.add(
                egui::TextEdit::singleline(&mut symbol)
                    .desired_width(80.0)
                    .hint_text("x"),
            );
            if response.changed() {
                self.controller.set_solve_symbol(symbol);
            }
        });
        if ui
            .add_sized(
                [ui.available_width(), 30.0],
                egui::Button::new(tr(language, "solve.start")),
            )
            .clicked()
        {
            self.controller.start_solve(id);
        }
        if let Some(error) = self.controller.solve_error(id).map(str::to_string) {
            ui.colored_label(COLOR_ERROR, error);
        }
        if let Some(hint) = self.controller.solve_hint(id).map(str::to_string) {
            ui.label(fmt(language, "solve.guidance", &[&hint]));
        }
        let Some(view) = SolveView::capture(self.controller.solve_session(id)) else {
            ui.label(tr(language, "solve.no_session"));
            return;
        };
        let mut command = None;
        let mut go_to = None;
        let mut clipboard_text = None;
        let mut exported = false;
        let mut insert_result = false;

        ui.label(fmt(
            language,
            "solve.step",
            &[&view.index.to_string(), &view.count.to_string()],
        ));
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    view.can_previous,
                    egui::Button::new(tr(language, "solve.previous")),
                )
                .clicked()
            {
                command = Some(SolveCommand::Previous);
            }
            if ui
                .add_enabled(view.can_next, egui::Button::new(tr(language, "solve.next")))
                .clicked()
            {
                command = Some(SolveCommand::Next);
            }
            if ui
                .add_enabled(
                    !view.is_start,
                    egui::Button::new(tr(language, "solve.reset")),
                )
                .clicked()
            {
                command = Some(SolveCommand::Reset);
            }
            if ui
                .add_enabled(
                    !view.is_end,
                    egui::Button::new(tr(language, "solve.finish")),
                )
                .clicked()
            {
                command = Some(SolveCommand::Finish);
            }
        });

        let segments = highlight_segments(&view.display, &view.highlights);
        let highlight_fill = blend_color(
            COLOR_HIGHLIGHT_START,
            COLOR_HIGHLIGHT_END,
            view.progress.unwrap_or(1.0) as f32,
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
        if let Some(progress) = view.progress {
            ui.add(egui::ProgressBar::new(progress as f32).desired_width(ui.available_width()));
        }
        if let Some(step) = &view.step {
            ui.add_space(4.0);
            ui.label(fmt(language, "solve.operation", &[&step.operation]));
            ui.label(&step.explanation);
            ui.label(fmt(
                language,
                "solve.rule",
                &[&step.rule_statement, &step.rule_id],
            ));
            let verification_color = if step.verification.starts_with("candidate_needs_check")
                || step.verification.starts_with("not_verified")
            {
                COLOR_WARN
            } else {
                COLOR_OK
            };
            ui.colored_label(
                verification_color,
                fmt(language, "solve.verification", &[&step.verification]),
            );
            for condition in &step.conditions {
                ui.label(fmt(
                    language,
                    "solve.condition",
                    &[&condition.expression, &condition.requirement],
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
                ui.label(fmt(language, "solve.changed_nodes", &[&targets.join(", ")]));
            }
            if !step.changed_region.spans.is_empty() {
                let spans: Vec<String> = step
                    .changed_region
                    .spans
                    .iter()
                    .map(|span| format!("{}..{}", span.start, span.end))
                    .collect();
                ui.label(fmt(language, "solve.source_spans", &[&spans.join(", ")]));
            }
            ui.label(fmt(language, "solve.before", &[&step.before_display]));
            ui.label(fmt(language, "solve.after", &[&step.after_display]));
        } else {
            ui.add_space(4.0);
            ui.label(tr(language, "solve.initial"));
        }
        if view.is_end {
            ui.separator();
            ui.colored_label(COLOR_OK, fmt(language, "solve.solution", &[&view.solution]));
            ui.label(fmt(
                language,
                "solve.final_verification",
                &[&view.verification],
            ));
        }
        ui.separator();
        ui.heading(tr(language, "solve.steps_heading"));
        egui::ScrollArea::vertical()
            .id_salt("solve-step-list")
            .max_height(180.0)
            .show(ui, |ui| {
                if ui
                    .selectable_label(view.index == 0, tr(language, "steps.initial"))
                    .clicked()
                {
                    go_to = Some(0);
                }
                for (offset, step) in view.steps.iter().enumerate() {
                    let index = offset + 1;
                    let label = format!("#{} {}", step.sequence_number, step.operation);
                    if ui.selectable_label(view.index == index, label).clicked() {
                        go_to = Some(index);
                    }
                }
            });
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr(language, "solve.copy_result")).clicked() {
                clipboard_text = self.controller.copy_result_text();
            }
            if ui.button(tr(language, "solve.copy_steps")).clicked() {
                clipboard_text = self.controller.copy_steps_text();
            }
            if ui.button(tr(language, "solve.export_steps")).clicked() {
                exported = true;
            }
            if ui.button(tr(language, "solve.insert_result")).clicked() {
                insert_result = true;
            }
        });
        for diagnostic in &view.diagnostics {
            ui.colored_label(
                COLOR_WARN,
                format!(
                    "{} {}: {}",
                    diagnostic.severity, diagnostic.code, diagnostic.message
                ),
            );
        }
        if let Some(command) = command {
            self.controller.apply_solve_command(id, command);
        }
        if let Some(index) = go_to {
            self.controller.go_to_solve_step(id, index);
        }
        if let Some(text) = clipboard_text {
            ui.ctx().copy_text(text);
            self.controller.report_copied(true);
        }
        if exported {
            let _ = self.controller.export_steps();
        }
        if insert_result {
            self.controller.insert_result_card();
        }
    }

    fn show_expression_section(&mut self, ui: &mut egui::Ui, id: ObjectId) {
        let language = self.language();
        ui.separator();
        ui.heading(tr(language, "expression.heading"));
        ui.label(tr(language, "expression.hint"));
        if ui
            .add_sized(
                [ui.available_width(), 30.0],
                egui::Button::new(tr(language, "expression.start")),
            )
            .clicked()
        {
            self.controller.start_expression(id);
        }
        if let Some(error) = self.controller.expression_error(id).map(str::to_string) {
            ui.colored_label(COLOR_ERROR, error);
        }
        if let Some(hint) = self.controller.expression_hint(id).map(str::to_string) {
            ui.label(fmt(language, "solve.guidance", &[&hint]));
        }
        let Some(view) = ExpressionView::capture(self.controller.expression_session(id)) else {
            ui.label(tr(language, "expression.no_session"));
            return;
        };
        let mut command = None;
        let mut go_to = None;
        let mut clipboard_text = None;
        let mut exported = false;
        let mut insert_result = false;

        ui.label(fmt(
            language,
            "expression.step",
            &[&view.index.to_string(), &view.count.to_string()],
        ));
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    view.can_previous,
                    egui::Button::new(tr(language, "expression.previous")),
                )
                .clicked()
            {
                command = Some(SolveCommand::Previous);
            }
            if ui
                .add_enabled(
                    view.can_next,
                    egui::Button::new(tr(language, "expression.next")),
                )
                .clicked()
            {
                command = Some(SolveCommand::Next);
            }
            if ui
                .add_enabled(
                    !view.is_start,
                    egui::Button::new(tr(language, "expression.reset")),
                )
                .clicked()
            {
                command = Some(SolveCommand::Reset);
            }
            if ui
                .add_enabled(
                    !view.is_end,
                    egui::Button::new(tr(language, "expression.finish")),
                )
                .clicked()
            {
                command = Some(SolveCommand::Finish);
            }
        });
        let segments = highlight_segments(&view.display, &view.highlights);
        let highlight_fill = blend_color(
            COLOR_HIGHLIGHT_START,
            COLOR_HIGHLIGHT_END,
            view.progress.unwrap_or(1.0) as f32,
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
        if let Some(progress) = view.progress {
            ui.add(egui::ProgressBar::new(progress as f32).desired_width(ui.available_width()));
        }
        if let Some(step) = &view.step {
            ui.add_space(4.0);
            ui.label(fmt(language, "expression.operation", &[&step.operation]));
            ui.label(&step.explanation);
            ui.label(fmt(
                language,
                "expression.rule",
                &[&step.rule_statement, &step.rule_id],
            ));
            ui.label(fmt(language, "expression.before", &[&step.before]));
            ui.label(fmt(language, "expression.after", &[&step.after]));
        } else {
            ui.add_space(4.0);
            ui.label(tr(language, "expression.initial"));
        }
        if view.is_end {
            ui.separator();
            ui.colored_label(
                COLOR_OK,
                fmt(language, "expression.result", &[&view.result]),
            );
        }
        ui.separator();
        ui.heading(tr(language, "expression.steps_heading"));
        egui::ScrollArea::vertical()
            .id_salt("expression-step-list")
            .max_height(180.0)
            .show(ui, |ui| {
                if ui
                    .selectable_label(view.index == 0, tr(language, "steps.initial"))
                    .clicked()
                {
                    go_to = Some(0);
                }
                for (offset, step) in view.steps.iter().enumerate() {
                    let index = offset + 1;
                    let label = format!("#{} {}", step.sequence_number, step.operation);
                    if ui.selectable_label(view.index == index, label).clicked() {
                        go_to = Some(index);
                    }
                }
            });
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr(language, "expression.copy_result")).clicked() {
                clipboard_text = self.controller.copy_result_text();
            }
            if ui.button(tr(language, "expression.copy_steps")).clicked() {
                clipboard_text = self.controller.copy_steps_text();
            }
            if ui.button(tr(language, "expression.export_steps")).clicked() {
                exported = true;
            }
            if ui
                .button(tr(language, "expression.insert_result"))
                .clicked()
            {
                insert_result = true;
            }
        });
        for diagnostic in &view.diagnostics {
            ui.colored_label(
                COLOR_WARN,
                format!(
                    "{} {}: {}",
                    diagnostic.severity, diagnostic.code, diagnostic.message
                ),
            );
        }
        if let Some(command) = command {
            self.controller.apply_expression_command(id, command);
        }
        if let Some(index) = go_to {
            self.controller.go_to_expression_step(id, index);
        }
        if let Some(text) = clipboard_text {
            ui.ctx().copy_text(text);
            self.controller.report_copied(true);
        }
        if exported {
            let _ = self.controller.export_steps();
        }
        if insert_result {
            self.controller.insert_result_card();
        }
    }

    fn show_canvas(&mut self, ui: &mut egui::Ui) {
        let available = ui.available_size();
        self.controller.set_canvas_size(Size::new(
            f64::from(available.x.max(1.0)),
            f64::from(available.y.max(1.0)),
        ));
        let (response, painter) = ui.allocate_painter(available, egui::Sense::click_and_drag());
        let canvas_rect = response.rect;
        painter.rect_filled(canvas_rect, egui::CornerRadius::ZERO, COLOR_CANVAS);

        let pointer_screen = ui.input(|input| input.pointer.interact_pos());
        let pointer_world = pointer_screen.map(|position| {
            let relative = position - canvas_rect.min;
            self.controller
                .viewport()
                .screen_to_world(Point::new(f64::from(relative.x), f64::from(relative.y)))
        });

        if response.hovered() {
            let scroll = ui.input(|input| input.smooth_scroll_delta.y);
            if scroll.abs() > 0.0 {
                if let Some(screen) = pointer_screen {
                    let relative = screen - canvas_rect.min;
                    let factor = (f64::from(scroll) * 0.0015).exp();
                    self.controller.zoom_at(
                        Point::new(f64::from(relative.x), f64::from(relative.y)),
                        factor,
                    );
                }
            }
        }

        if response.drag_started_by(egui::PointerButton::Primary) {
            if let Some(world) = pointer_world {
                self.controller.start_drag(world);
            }
        }
        if response.dragged_by(egui::PointerButton::Primary) {
            if self.controller.drag().is_some() {
                if let Some(world) = pointer_world {
                    self.controller.update_drag(world);
                }
            } else {
                let delta = response.drag_delta();
                self.controller
                    .pan_by_screen(Point::new(f64::from(delta.x), f64::from(delta.y)));
            }
        }
        if response.dragged_by(egui::PointerButton::Middle) {
            let delta = response.drag_delta();
            self.controller
                .pan_by_screen(Point::new(f64::from(delta.x), f64::from(delta.y)));
        }
        if response.drag_stopped_by(egui::PointerButton::Primary) {
            self.controller.finish_drag();
        }
        if response.clicked_by(egui::PointerButton::Primary) {
            if let Some(world) = pointer_world {
                self.controller.select_at(world);
            }
        }

        self.draw_grid(&painter, canvas_rect);
        self.draw_wires(&painter, canvas_rect);
        self.draw_objects(&painter, canvas_rect);

        if self.controller.workspace().is_empty() {
            let language = self.language();
            painter.text(
                canvas_rect.center(),
                egui::Align2::CENTER_CENTER,
                tr(language, "toolbox.hint"),
                FontId::proportional(18.0),
                COLOR_MUTED,
            );
        }
    }

    fn draw_grid(&self, painter: &egui::Painter, canvas_rect: Rect) {
        let viewport = self.controller.viewport();
        let top_left = viewport.screen_to_world(Point::new(0.0, 0.0));
        let bottom_right = viewport.screen_to_world(Point::new(
            f64::from(canvas_rect.width()),
            f64::from(canvas_rect.height()),
        ));
        let start_x = (top_left.x / GRID_SIZE).floor() as i64;
        let end_x = (bottom_right.x / GRID_SIZE).ceil() as i64;
        let start_y = (top_left.y / GRID_SIZE).floor() as i64;
        let end_y = (bottom_right.y / GRID_SIZE).ceil() as i64;
        let stroke = Stroke::new(1.0_f32, COLOR_GRID);
        for index in start_x..=end_x {
            let screen_x = viewport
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
            let screen_y = viewport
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

    fn draw_wires(&self, painter: &egui::Painter, canvas_rect: Rect) {
        let viewport = self.controller.viewport();
        let workspace = self.controller.workspace();
        for wire in workspace.wires() {
            let Some(from) = workspace.object(wire.from()) else {
                continue;
            };
            let Some(to) = workspace.object(wire.to()) else {
                continue;
            };
            let from_center = Point::new(
                from.position().x + from.size().width / 2.0,
                from.position().y + from.size().height / 2.0,
            );
            let to_center = Point::new(
                to.position().x + to.size().width / 2.0,
                to.position().y + to.size().height / 2.0,
            );
            let from_screen = viewport.world_to_screen(from_center);
            let to_screen = viewport.world_to_screen(to_center);
            let start = canvas_rect.min + Vec2::new(from_screen.x as f32, from_screen.y as f32);
            let end = canvas_rect.min + Vec2::new(to_screen.x as f32, to_screen.y as f32);
            painter.line_segment([start, end], Stroke::new(2.0_f32, COLOR_WIRE));
            painter.circle_filled(end, 4.0, COLOR_WIRE);
        }
    }

    fn draw_objects(&self, painter: &egui::Painter, canvas_rect: Rect) {
        let viewport = self.controller.viewport();
        let language = self.language();
        let zoom = viewport.zoom();
        for object in self.controller.workspace().objects() {
            let position = self
                .controller
                .drag()
                .filter(|drag| drag.id == object.id())
                .map(|drag| drag.preview)
                .unwrap_or_else(|| object.position());
            let screen = viewport.world_to_screen(position);
            let min = canvas_rect.min + Vec2::new(screen.x as f32, screen.y as f32);
            let size = object.size();
            let rect = Rect::from_min_size(
                min,
                Vec2::new((size.width * zoom) as f32, (size.height * zoom) as f32),
            );
            if !canvas_rect.intersects(rect) {
                continue;
            }
            let selected = self.controller.selected() == Some(object.id());
            let solve_session = self
                .controller
                .solve_session(object.id())
                .filter(|_| selected);
            let expression_session = self
                .controller
                .expression_session(object.id())
                .filter(|_| selected);
            painter.rect_filled(rect, egui::CornerRadius::same(8), card_color(object.kind()));
            let progress = solve_session
                .and_then(SolveSession::animation_progress)
                .or_else(|| expression_session.and_then(ExpressionSession::animation_progress));
            let border = if selected {
                Stroke::new(
                    2.5_f32,
                    blend_color(
                        COLOR_HIGHLIGHT_END,
                        COLOR_ACCENT,
                        progress.unwrap_or(1.0) as f32,
                    ),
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
                let content = solve_session
                    .map(|session| session.current_display())
                    .or_else(|| expression_session.map(|session| session.current_display()))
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
            let preview = if let Some(session) = solve_session {
                Some(if session.is_at_end() {
                    (
                        fmt(language, "solve.solution", &[session.display_solution()]),
                        COLOR_OK,
                    )
                } else {
                    (
                        format!(
                            "{} {} / {} | {}",
                            tr(language, "solve.step"),
                            session.current_step_index(),
                            session.step_count(),
                            session
                                .current_step()
                                .map(|step| step.operation.as_str())
                                .unwrap_or("ready")
                        ),
                        COLOR_ACCENT,
                    )
                })
            } else if let Some(session) = expression_session {
                Some(if session.is_at_end() {
                    (
                        fmt(language, "expression.result", &[session.display_result()]),
                        COLOR_OK,
                    )
                } else {
                    (
                        format!(
                            "{} {} / {}",
                            tr(language, "expression.step"),
                            session.current_step_index(),
                            session.step_count()
                        ),
                        COLOR_ACCENT,
                    )
                })
            } else {
                self.controller
                    .previews()
                    .get(&object.id())
                    .map(|preview| preview_label(preview, language))
            };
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

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let editing = ctx.memory(|memory| memory.focused().is_some());
        let mut actions = Vec::new();
        ctx.input(|input| {
            let command = input.modifiers.command || input.modifiers.ctrl;
            if command && input.key_pressed(egui::Key::Z) {
                actions.push(if input.modifiers.shift {
                    Shortcut::Redo
                } else {
                    Shortcut::Undo
                });
            }
            if command && input.key_pressed(egui::Key::Y) {
                actions.push(Shortcut::Redo);
            }
            if command && input.key_pressed(egui::Key::S) {
                actions.push(Shortcut::Save);
            }
            if command && input.key_pressed(egui::Key::O) {
                actions.push(Shortcut::Load);
            }
            if command && input.key_pressed(egui::Key::N) {
                actions.push(Shortcut::New);
            }
            if !editing {
                if input.key_pressed(egui::Key::ArrowRight)
                    || input.key_pressed(egui::Key::ArrowDown)
                    || input.key_pressed(egui::Key::PageDown)
                {
                    actions.push(Shortcut::NextStep);
                }
                if input.key_pressed(egui::Key::ArrowLeft)
                    || input.key_pressed(egui::Key::ArrowUp)
                    || input.key_pressed(egui::Key::PageUp)
                {
                    actions.push(Shortcut::PreviousStep);
                }
                if input.key_pressed(egui::Key::End) {
                    actions.push(Shortcut::FinishSteps);
                }
                if input.key_pressed(egui::Key::Home) {
                    actions.push(Shortcut::ResetSteps);
                }
                if input.key_pressed(egui::Key::A) && command {
                    actions.push(Shortcut::AutoLayout);
                }
            }
            if input.key_pressed(egui::Key::Escape) {
                actions.push(Shortcut::Escape);
            }
        });
        for action in actions {
            self.controller.handle_shortcut(action);
        }
    }

    /// Renders one frame of the desktop interface.
    pub fn render(&mut self, ctx: &egui::Context) {
        let delta_ms = f64::from(ctx.input(|input| input.stable_dt)) * 1000.0;
        if self.controller.advance_animations(delta_ms) {
            ctx.request_repaint();
        }
        self.handle_shortcuts(ctx);
        self.show_toolbar(ctx);
        self.show_status(ctx);
        self.show_toolbox(ctx);
        self.show_inspector(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| self.show_canvas(ui));
    }
}

impl eframe::App for HesabgarApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render(ctx);
    }
}

/// Installs the bundled Vazirmatn font for Persian interface text.
pub fn install_persian_font(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "vazirmatn".to_string(),
        Arc::new(FontData::from_static(PERSIAN_FONT)),
    );
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        if let Some(family_fonts) = fonts.families.get_mut(&family) {
            family_fonts.push("vazirmatn".to_string());
        }
    }
    ctx.set_fonts(fonts);
}

fn with_panel_layout<R>(
    ui: &mut egui::Ui,
    rtl: bool,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    if rtl {
        ui.with_layout(Layout::top_down(Align::RIGHT), add_contents)
            .inner
    } else {
        add_contents(ui)
    }
}

struct SolveView {
    index: usize,
    count: usize,
    can_previous: bool,
    can_next: bool,
    is_start: bool,
    is_end: bool,
    display: String,
    highlights: Vec<TextHighlight>,
    progress: Option<f64>,
    step: Option<SolveStep>,
    steps: Vec<SolveStep>,
    solution: String,
    verification: String,
    diagnostics: Vec<hesabgar_core::ServiceDiagnostic>,
}

impl SolveView {
    fn capture(session: Option<&SolveSession>) -> Option<Self> {
        let session = session?;
        Some(Self {
            index: session.current_step_index(),
            count: session.step_count(),
            can_previous: session.can_previous(),
            can_next: session.can_next(),
            is_start: session.is_at_start(),
            is_end: session.is_at_end(),
            display: session.current_display().to_string(),
            highlights: session.current_highlights(),
            progress: session.animation_progress(),
            step: session.current_step().cloned(),
            steps: session.trace().steps.clone(),
            solution: session.display_solution().to_string(),
            verification: session.verification().to_string(),
            diagnostics: session.diagnostics().to_vec(),
        })
    }
}

struct ExpressionView {
    index: usize,
    count: usize,
    can_previous: bool,
    can_next: bool,
    is_start: bool,
    is_end: bool,
    display: String,
    highlights: Vec<TextHighlight>,
    progress: Option<f64>,
    step: Option<hesabgar_core::ExpressionStep>,
    steps: Vec<hesabgar_core::ExpressionStep>,
    result: String,
    diagnostics: Vec<hesabgar_core::ServiceDiagnostic>,
}

impl ExpressionView {
    fn capture(session: Option<&ExpressionSession>) -> Option<Self> {
        let session = session?;
        Some(Self {
            index: session.current_step_index(),
            count: session.step_count(),
            can_previous: session.can_previous(),
            can_next: session.can_next(),
            is_start: session.is_at_start(),
            is_end: session.is_at_end(),
            display: session.current_display().to_string(),
            highlights: session.current_highlights(),
            progress: session.animation_progress(),
            step: session.current_step().cloned(),
            steps: session.trace().steps.clone(),
            result: session.display_result().to_string(),
            diagnostics: session.diagnostics().to_vec(),
        })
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

fn preview_label(preview: &ObjectPreview, language: Language) -> (String, Color32) {
    match preview {
        ObjectPreview::Plain => (tr(language, "validation.plain").to_string(), COLOR_MUTED),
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
    use super::{blend_color, truncate_for_card, truncate_single_line};
    use crate::controller::{
        DesktopController, expression_error_guidance, expression_error_message,
        solve_error_guidance, solve_error_message,
    };
    use crate::i18n::{Language, tr};
    use hesabgar_core::{ServiceDiagnostic, ServiceError, ServiceErrorKind};
    use hesabgar_workspace::{ExpressionSessionError, SolveSessionError};

    fn solve_error() -> SolveSessionError {
        SolveSessionError {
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
        }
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
    fn solve_error_format_includes_diagnostics_and_guidance() {
        let error = solve_error();
        let message = solve_error_message(&error, Language::English);
        assert!(message.contains("Solve failed"));
        assert!(message.contains("warning E003: domain warning"));
        assert!(solve_error_guidance(&error, Language::English).contains("trace scope"));
        assert!(solve_error_guidance(&error, Language::Persian).contains("دامنه"));
    }

    #[test]
    fn expression_error_format_includes_guidance() {
        let error = ExpressionSessionError {
            error: ServiceError {
                kind: ServiceErrorKind::Parse,
                message: "bad expression".to_string(),
                position: Some(2),
            },
            diagnostics: Vec::new(),
        };
        assert!(expression_error_message(&error, Language::English).contains("bad expression"));
        assert!(expression_error_guidance(&error, Language::English).contains("syntax"));
    }

    #[test]
    fn persian_translations_are_available() {
        assert_eq!(tr(Language::Persian, "toolbar.save"), "ذخیره");
        assert_eq!(tr(Language::Persian, "solve.heading"), "حل تعاملی");
        assert!(tr(Language::English, "toolbar.save").eq("Save"));
        let controller = DesktopController::with_workspace_path("test.hesab");
        assert_eq!(controller.language(), Language::English);
    }
}
