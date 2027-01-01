# hesabgar-desktop

Desktop workspace, interactive solving, and expression simplification shell
for hesabgar, built with `egui` and `eframe` 0.32.3.

The app is a thin native shell over two portable Rust crates:

- `hesabgar-core` 0.8.0 provides the mathematical service API plus typed
  read-only solve and expression trace views.
- `hesabgar-workspace` 0.8.0 provides the visual document model, wires,
  auto layout, validation previews, solve and expression sessions,
  highlighting, animation state, viewport focus, session sidecar state,
  undo/redo history, and versioned workspace file format.

No mathematical rules or AST types are stored in the app. All validation and
tracing go through the public `hesabgar-core` service API and workspace
crates. Application logic is in headless `DesktopController`
(`src/controller.rs`); `src/app.rs` only renders and forwards input.

## Layout

- Top toolbar: language selector (English/Persian), New, Save, Load, Undo,
  Redo, Reduce motion, Reset view, zoom buttons, object count, zoom
  percentage.
- Left toolbox: add Expression, Equation, Set, or Note objects, load one of
  four guided examples, connect the selected object to the next one, remove
  selected object wires, and auto layout.
- Expression composition palette: insert variables, operators, brackets,
  sets, and relation symbols into the selected mathematical object.
- Center canvas: grid, cards, wires with labels/arrow heads, drag-to-move
  with live preview and one undo entry on release, background pan, wheel
  zoom around the pointer, and current engine step/solution text on a
  selected solved equation or expression card.
- Right inspector: edit title and content, view position and size, bring to
  front, delete, show validation preview and diagnostics, and open the
  solve or expression step-by-step section.
- Solve section: solve symbol selector, Solve step by step, step
  navigation, highlighted current display equation, before/after text,
  rule/explanation/conditions/verification, solution, copy result, copy
  steps, export steps, insert result card, diagnostics, and localized error
  guidance.
- Expression section: Simplify step by step, step navigation, highlighted
  current expression, before/after text, rule, final result, and the same
  copy/export/insert actions.
- Bottom status bar: latest action and workspace file name.

Animations are presentation-only and never change displayed mathematics.
Reduce motion cancels active transitions and skips new ones; initial setting
comes from `HESABGAR_REDUCE_MOTION` when set. Undo/Redo records workspace
edits only, not viewport, selection, step navigation, language, or
reduced-motion preference.

## Files and session state

Save and Load use `hesabgar-workspace.hesab` in the current working
directory by default. Workspace JSON starts with `hesabgar-workspace-v1:`;
wires are an optional `"wires"` field, so older files still load. Session
state (viewport, selection, language, motion preference, solve symbol, and
step indices) is stored in the sidecar `hesabgar-workspace.hesab.session`
with prefix `hesabgar-session-v1:`. Step export uses `hesabgar-steps.txt`.

Workspace files are limited to 8 MiB and session files to 1 MiB. Writes use
a temporary file, sync, and rename in the same directory. A failed load keeps
the current workspace and session state and shows a localized error.

## Keyboard and accessibility

Shortcuts: `Ctrl/Cmd+Z` undo, `Ctrl/Cmd+Y` or `Ctrl/Cmd+Shift+Z` redo,
`Ctrl/Cmd+S` save, `Ctrl/Cmd+O` load, `Ctrl/Cmd+N` new, `Ctrl/Cmd+A` auto
layout when no text field has focus, arrow/Page keys step forward/back,
`Home` resets steps, `End` finishes steps, and `Escape` cancels a drag.

Accessibility: eframe is built with the `accesskit` feature, controls use
text labels and hover help, and `DesktopController::accessibility_summary`
provides a text state summary. Persian is translated with right-aligned
panels and the bundled Vazirmatn Regular font; egui 0.32.3 does not provide
full Arabic-script shaping or bidi.

## Run and check

From the repository root:

```bash
cargo check -p hesabgar-desktop
cargo test -p hesabgar-desktop
cargo run -p hesabgar-desktop
```

The GUI needs a desktop session with OpenGL and a window system. In the
headless cloud environment, the controller workflows and real egui frames in
English and Persian are tested without a window, but the window was not
visually inspected. On a desktop machine, a manual smoke check is:

```bash
apps/hesabgar-desktop/scripts/smoke-real-display.sh
```

Limits: unsupported equations/expressions show localized errors; highlights
fall back to the changed side when canonical target text is absent from a
deferred display; native file dialogs and real screen-reader/shaping checks
remain later work.

See
[V08_APPLICATION_WORKFLOWS.md](../../docs/engineering/V08_APPLICATION_WORKFLOWS.md),
[DESKTOP_WORKSPACE.md](../../docs/engineering/DESKTOP_WORKSPACE.md),
[INTERACTIVE_SOLVING.md](../../docs/engineering/INTERACTIVE_SOLVING.md), and
[ADR-0011](../../docs/adr/0011-desktop-framework-egui-eframe.md).

The app is not published to crates.io. The workspace stays in the `0.x.y`
series; versions at or above `1.0.0` are not allowed.
