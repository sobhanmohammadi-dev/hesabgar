# Changelog

All notable changes to `hesabgar-desktop` are recorded in this file.
Workspace changes are recorded in the repository
[`CHANGELOG.md`](../../CHANGELOG.md).

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
The crate follows the workspace policy: stay in the `0.x.y` series and do not
create `1.0.0`.

## [0.8.0] - 2027-01-01

### Added

- Library crate split (`src/lib.rs`); `DesktopController` in `controller.rs`
  holds all app logic without a window or egui types, and `app.rs` renders
  and forwards input while keeping the existing layout and behavior.
- Full headless workflow tests in `tests/workflows.rs` (10 tests): solving,
  stepping, expression step-by-step, undo/redo, dragging, save/load and
  session restore, error handling, symbol selection, guidance, copy/export/
  insert result, examples, wires/layout, shortcuts, accessibility, motion,
  and headless egui frames in English and Persian.
- English/Persian localization with `Language`, translated strings, toolbar
  selector, right-aligned Persian panels, and bundled Vazirmatn Regular TTF
  plus OFL license.
- Expression step-by-step inspector and controller session, matching solve
  navigation/highlight/animation behavior.
- Guided examples, wire add/remove, auto layout, step export, insert-result
  card, copy result/copy steps, solve target-symbol selector, and localized
  error guidance.
- Safe file workflow: 8 MiB workspace and 1 MiB session limits, temp-file +
  sync + rename writes, load failure keeps current state, session sidecar
  `hesabgar-session-v1:` restore.
- Keyboard shortcuts, AccessKit feature, accessibility summary, automatic
  reduced motion from `HESABGAR_REDUCE_MOTION`, and manual real-display smoke
  script.

### Limits

- GUI was exercised only through headless egui frames and not visually
  inspected; Persian shaping/bidi remains an egui limitation. Native file
  dialogs and real screen-reader checks are still missing.

## [0.7.0] - 2027-01-01

### Added

- Inspector Interactive solving section for equation objects: Solve step by
  step button using detailed `SolveSession` traces, step counter `0..=steps`,
  Previous/Next/Reset/Finish controls, highlighted display equation segments,
  animation progress bar, operation, explanation, rule, conditions,
  verification, changed node IDs, target texts, source spans, before/after
  display text, final solution/verification, diagnostics, and formatted solve
  errors.
- Canvas selected equation shows the current engine step display and a step
  or solution label, with an animation-linked selected border color.
- Toolbar Undo/Redo using `WorkspaceHistory` and a Reduce motion checkbox
  applied to every active solve session.
- Viewport focus with `Viewport::focus_rect` when a solve starts and on step
  navigation.
- Drag-move live preview that records one undo entry on pointer release;
  title/content/palette edits coalesce per object.
- Solve errors are cleared on content edit or solve restart; undo/redo
  discards solve sessions whose equation text no longer matches.
- Four unit tests for palette token append, card text truncation, highlight
  color blending, and solve error formatting with diagnostics.

### Limits

- The GUI was not launched or visually inspected in the headless cloud
  environment; compile, clippy, and pure helper tests passed.
- The solve panel uses target symbol `x`; there is no symbol selector yet.
- Unsupported equations show a service error; no fallback solver exists.
- Highlight fallback uses the whole changed side when canonical after-state
  target text is absent from a deferred display.
- No keyboard step shortcuts, connection wires, automatic graph layout,
  accessibility, native file dialogs, or persistence of undo history, solve
  sessions, or reduced-motion preference.

## [0.6.0] - 2027-01-01

### Added

- New native desktop workspace shell at `apps/hesabgar-desktop`, version
  0.6.0, using `egui`/`eframe` 0.32.3 with the glow renderer.
- Main window layout: top toolbar, left object toolbox with expression
  composition palette, center grid canvas, right inspector, and bottom
  status bar.
- Object creation for expression, equation, set, and note objects; selection;
  drag-to-move with grid snapping; background and middle-button panning;
  wheel zoom around the pointer; reset view; bring to front; delete.
- Inspector title and content editing, position/size display, and
  service-backed validation previews with diagnostics.
- Workspace Save and Load through `hesabgar-workspace.hesab` using the
  versioned `hesabgar-workspace-v1:` format, with strict validation on load.
- Two unit tests for palette token appending and card text truncation.

### Limits

- The GUI was not launched in the headless cloud environment; it was
  compiled and its pure helpers were tested.
- Save and Load use a fixed file in the current working directory instead of
  a native file dialog.
- Visual connection wires, undo/redo, animations, and interactive solve-step
  navigation belong to later milestones.
