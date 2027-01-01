# v0.8.0 application workflows, expression steps, and Persian UI

- Status: implemented on branch `v0.8.0`
- Crates and app: `hesabgar-core` 0.8.0, `hesabgar-workspace` 0.8.0,
  `hesabgar-desktop` 0.8.0; `tusi` stays at 0.4.0
- Existing contracts: `hesabgar-workspace-v1:`, `hesabgar-service-v1:`,
  `tusi-step-v1:`, and `tusi-expr-v1:` are unchanged

## 1. Testable desktop controller

`apps/hesabgar-desktop` is now both a library and a binary. All application
logic lives in `src/controller.rs` as `DesktopController`, with no window,
renderer, clock, or egui type in its API. `src/app.rs` is a thin egui shell
that draws controller state and forwards input. A headless caller can:

- create, select, move, drag, resize, delete, edit, and wire objects;
- run solve and expression sessions, step navigation, undo/redo, and viewport
  focus/pan/zoom;
- save and load workspace and session files with bounded, atomic I/O;
- change language and reduced-motion preference;
- request copy, export, and insert-result text;
- handle keyboard shortcuts through `Shortcut`/`handle_shortcut`;
- read `accessibility_summary()` for a text summary of the current state.

The existing visible layout, controls, defaults, and workflow are preserved;
the v0.8 additions appear in the same toolbar, toolbox, canvas, and inspector.

## 2. Full workflow tests

`apps/hesabgar-desktop/tests/workflows.rs` (10 tests) covers, without a
window:

- solving an equation and stepping through the full trace, including direct
  step jumps, start/end, and final verification;
- expression step-by-step simplification through `trace_expression`;
- undo/redo across add, title/content edits, coalescing, drag release, and
  wire/layout edits, with stale sessions discarded;
- dragging, grid snapping, cancel, and one history commit on release;
- save/load round-trips, session sidecar restore, oversized files, invalid
  workspace/session files, and state kept on failure;
- symbol selection for solve and localized error guidance;
- copy result, copy steps, export steps, and insert result card;
- all four guided examples, wires, wire validation/removal, and auto layout;
- keyboard shortcuts, accessibility summary, motion preference parsing, and
  automatic reduced motion from the environment;
- headless egui frames rendered in English and Persian through
  `egui::Context::run` with bundled Vazirmatn font; the test asserts shapes
  are produced, not pixel appearance.

The same crate keeps 5 unit tests in `app.rs`. The desktop test executable
does not open a window or require OpenGL.

## 3. Expression step-by-step

- Tusi adds public `Context::simplify_once(&Expr) -> Expr`, exposing one
  simplification pass. `Context::simplify` remains the stable multi-pass
  result.
- `hesabgar-core` 0.8.0 adds `Service::trace_expression(expression)`
  returning `Result<ExpressionTraceResult, ServiceError>` with `ExpressionTrace`
  (`input`, `result`, `steps`) and `ExpressionStep` (`step_id`,
  `sequence_number`, `before`, `after`, `operation`, `rule_id`,
  `rule_statement`, `explanation`, `verification`, `is_final`). It records an
  input-normalization step when parsing changes the text and one step per
  changing simplification pass. It calls only public Tusi API and adds no
  fields to `hesabgar-service-v1:`.
- `hesabgar-workspace` 0.8.0 adds `ExpressionSession` and
  `ExpressionSessionError`. It mirrors `SolveSession`: index `0..=step_count`,
  `current_display`, `current_highlights`, next/previous/go-to/reset/end,
  display result, original input, and clear errors. Highlights map the
  changed display range; stable input with no change reports that no step is
  needed.
- The desktop inspector for an expression shows a step-by-step control with
  highlighted current expression, before/after text, step counter,
  Previous/Next/Reset/Finish, rule/explanation text, final result,
  copy/copy-steps/export and insert-result actions. `ExpressionSession`
  computes the changed display byte range for the current step. Keyboard
  shortcuts and animation/reduced motion follow the solve behavior. Editing
  content invalidates the session.

## 4. Persian localization

- `src/i18n.rs` defines `Language` (`English`, `Persian`) and translated
  strings. The toolbar language selector switches immediately; default is
  English.
- Persian uses right-aligned panel layout (`Layout::top_down(Align::RIGHT)`
  and right-aligned labels/rows). The app bundles
  `assets/fonts/Vazirmatn-Regular.ttf` (SIL OFL, license alongside) and
  installs it for both proportional and monospace families.
- Persian labels cover toolbar, toolbox, palette, inspector, solving,
  expressions, wires/layout, examples, status messages, guidance, shortcuts,
  and accessibility summary.
- Limit: `egui` 0.32.3 has no full bidi/shaping layout engine. Persian text is
  translated and right-aligned, but Arabic-script letter joining and mixed
  direction ordering are not shaped by egui itself. A real-display check of
  Persian typography is still required.

## 5. Wires and layout

- `Workspace` stores optional `wires: Vec<Wire>`. `Wire` has a stable numeric
  ID, source and target `ObjectId` (different objects), and zero or more
  optional labels; invalid/duplicate/self wires are rejected and removed
  wires clean up consistently. Removing an object removes connected wires.
- Serialization adds an optional `"wires"` field to the workspace JSON.
  Legacy `hesabgar-workspace-v1:` documents without wires still load.
- `Workspace::auto_layout` arranges objects on a non-overlapping grid with
  spacing. Desktop controls add a wire from the selected object to the next
  object, remove selected object wires, and run auto layout; these are
  undoable edits.
- Desktop canvas draws wires behind cards with arrow heads and optional
  labels.

## 6. Session state and safe files

- `WorkspaceSession` (format `hesabgar-session-v1:`) stores viewport camera,
  selection, language, motion preference, solve symbol, and solve/expression
  step indices. It is a separate sidecar file next to the workspace file
  (`hesabgar-workspace.hesab.session`), so the workspace document format
  stays compatible.
- Workspace load restores the sidecar when valid and reports a localized
  warning if the sidecar is invalid. Load failure keeps the current workspace
  and session state.
- Workspace files are limited to 8 MiB; session files to 1 MiB. Loading checks
  the limit before reading, and writes use temp file, flush/sync, and rename
  in the same directory to avoid partial files.
- Step export writes a text report to `hesabgar-steps.txt` (or a caller
  supplied path), also using bounded atomic writes.

## 7. Guided examples and result actions

- Four built-in examples are available from the toolbox: linear solve,
  quadratic solve, expression simplification, and a wired two-object example.
  Loading replaces the current workspace (via history/reset) and selects the
  first object.
- Solve and expression panels can copy the current result, copy the full
  step list, export steps to a text file, and insert the result as a new
  note/expression card. Insert validates the result through the service and
  shows localized guidance on failure.

## 8. Keyboard, accessibility, and motion

- Shortcuts: `Ctrl/Cmd+Z` undo, `Ctrl/Cmd+Y` or `Ctrl/Cmd+Shift+Z` redo,
  `Ctrl/Cmd+S` save, `Ctrl/Cmd+O` load, `Ctrl/Cmd+N` new workspace,
  `Ctrl/Cmd+A` auto layout (when no text field has focus), arrow/Page keys
  step forward/back when a solve or expression session is active, `Home`
  resets steps, `End` finishes steps, and `Escape` cancels an active drag.
  Step keys are ignored while a text field has focus. The controller exposes
  the same actions through `Shortcut` without a window.
- Accessibility: eframe/egui is built with the `accesskit` feature, controls
  have text labels and hover help, and `accessibility_summary()` gives a
  screen-reader-style summary of selection, workspace counts, solve/expression
  state, and status. A real screen reader session was not run.
- Reduced motion: reduce-motion preference is available in the toolbar and
  session state; `HESABGAR_REDUCE_MOTION` (`1/true/on/yes` or
  `0/false/off/no`) sets the initial automatic preference. Active animations
  are cancelled and new ones skip when enabled.

## 9. Safe file and session details

Local file helpers use size limits and atomic replacement. Unexpected I/O
errors keep the current in-memory state and show a localized status message.
The default workspace path is `hesabgar-workspace.hesab` in the current
working directory; native file picker dialogs are still not used.

## 10. Verification and limits

Checks run on this branch are recorded in [TESTING.md](TESTING.md). The
headless egui test renders real frames in both languages and verifies that
shapes exist, but it cannot verify visual layout, window chrome, pointer
interaction, OpenGL rendering, or Persian shaping. The manual real-display
smoke script `apps/hesabgar-desktop/scripts/smoke-real-display.sh` requires a
desktop session and was not run in the headless environment. Solve/expression
trace coverage still follows Tusi's documented solver/simplifier scope;
deferred-arithmetic highlights fall back to the exact changed side when the
canonical target text is not present; native dialogs, full bidi shaping, and
screen-reader end-to-end validation remain later work.
