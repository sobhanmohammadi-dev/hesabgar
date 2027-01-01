# hesabgar-desktop

Desktop workspace and interactive solving shell for hesabgar, built with
`egui` and `eframe` 0.32.3.

The app is a thin native shell over two portable Rust crates:

- `hesabgar-core` 0.7.0 provides the mathematical service API and typed
  read-only solve trace views.
- `hesabgar-workspace` 0.7.0 provides the visual document model, layout
  helpers, validation previews, solve sessions, highlighting, animation
  state, viewport focus, undo/redo history, and versioned workspace file
  format.

No mathematical rules or AST types are stored in the app. All validation and
solving go through the public `hesabgar-core` service API and workspace
crates.

## Layout

- Top toolbar: New, Save, Load, Undo, Redo, Reduce motion, Reset view, zoom
  buttons, object count, zoom percentage.
- Left object toolbox: add Expression, Equation, Set, or Note objects.
- Expression composition palette: insert variables, operators, brackets,
  sets, and relation symbols into the selected mathematical object.
- Center canvas: grid, object cards, drag-to-move with live preview and one
  undo entry on release, background pan, wheel zoom around the pointer, and
  current engine step/solution text on a selected solved equation card.
- Right inspector: edit title and content, view position and size, bring to
  front, delete, show validation preview and diagnostics, and open the
  Interactive solving section for equations.
- Interactive solving section: Solve step by step for target symbol `x`,
  step counter, Previous/Next/Reset/Finish controls, highlighted current
  engine display equation, progress bar during transitions, operation,
  explanation, rule, conditions, verification, changed node IDs, target
  texts, source spans, before/after display text, final solution and
  verification, diagnostics, and solve errors. Starting a solve and changing
  steps focus the viewport on the equation card.
- Bottom status bar: latest action and workspace file name.

Animations are presentation-only and never change displayed mathematics.
The Reduce motion checkbox cancels active transitions and skips new ones
for all active solve sessions. Undo/Redo records workspace edits only, not
viewport, selection, solve step navigation, or reduced-motion preference.

## Workspace file

Save and Load use `hesabgar-workspace.hesab` in the current working
directory. The file starts with `hesabgar-workspace-v1:` and is validated
strictly on load. The app keeps the current workspace if loading fails and
shows the error in the status bar.

## Run and check

From the repository root:

```bash
cargo check -p hesabgar-desktop
cargo test -p hesabgar-desktop
cargo run -p hesabgar-desktop
```

The GUI needs a desktop session with OpenGL and a window system. The cloud
test environment is headless, so the app was compiled and model/helper
tested there but not visually inspected.

Limits: the solve panel uses target symbol `x`; unsupported equations show
a service error; highlights fall back to the whole changed side when
canonical after-state text is absent from a deferred display; keyboard step
shortcuts, wires, graph layout, accessibility, native dialogs, and
persistence of undo history/solve sessions are not implemented.

See [DESKTOP_WORKSPACE.md](../../docs/engineering/DESKTOP_WORKSPACE.md),
[INTERACTIVE_SOLVING.md](../../docs/engineering/INTERACTIVE_SOLVING.md), and
[ADR-0011](../../docs/adr/0011-desktop-framework-egui-eframe.md).

The app is not published to crates.io. The workspace stays in the `0.x.y`
series; versions at or above `1.0.0` are not allowed.
