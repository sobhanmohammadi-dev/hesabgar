# Desktop workspace and interactive solving (v0.7.0, extended in v0.8.0)

- Status: implemented on branch `v0.7.0`; extended on branch `v0.8.0`
- Crates: `hesabgar-workspace` 0.8.0 and `apps/hesabgar-desktop` 0.8.0
- Framework decision: [ADR-0011](../adr/0011-desktop-framework-egui-eframe.md)
- Engine boundary: `hesabgar-core` 0.8.0 only
- v0.8 workflows: [V08_APPLICATION_WORKFLOWS.md](V08_APPLICATION_WORKFLOWS.md)
- Interactive solving contract: [INTERACTIVE_SOLVING.md](INTERACTIVE_SOLVING.md)

## 1. Layering

```text
tusi 0.4.0 (math core, no runtime deps, no UI/OS)
        |
        v
hesabgar-core 0.7.0 (service requests, diagnostics, contracts, typed solve trace)
        |
        v
hesabgar-workspace 0.7.0 (document, layout, previews, file format,
                          solve sessions, highlighting, animation, history)
        |
        v
apps/hesabgar-desktop 0.7.0 (egui/eframe shell, panels, canvas, input,
                            solve panel, undo/redo, focus)
```

Dependency rules:

- `hesabgar-workspace` depends only on `hesabgar-core` at runtime, has no UI
  or OS dependency, and forbids `unsafe`.
- `hesabgar-desktop` contains no mathematical rules and no AST types. It calls
  `hesabgar-workspace` and `hesabgar-core` public APIs only.
- Only `apps/hesabgar-desktop` depends on `egui`/`eframe`. It forbids
  `unsafe` in its own source and is marked `publish = false`. Workspace
  animation timing is presentation state and uses no clock or GUI type.

## 2. Visual document model

`Workspace` is a visual document, not an expression tree. It stores:

- `next_id`: the next numeric ID to assign.
- `objects`: a back-to-front list (z-order) of `WorkspaceObject` values.

Each `WorkspaceObject` stores:

| Field | Meaning |
| --- | --- |
| `id` | Stable `ObjectId`, starting at 1; never reused in the workspace |
| `kind` | `expression`, `equation`, `set`, or `note` |
| `title` | Display title, up to 120 bytes |
| `content` | Expression/equation/set text or note text, up to 2048 bytes |
| `position` | Top-left world coordinate, finite and within `±100000` |
| `size` | Card width and height in world units |

Object kinds and defaults:

| Kind | Default title | Default content | Default size |
| --- | --- | --- | --- |
| Expression | `Expression` | `x + 1` | 240 x 120 |
| Equation | `Equation` | `x^2 = 4` | 288 x 144 |
| Set | `Set` | `{1, 2}` | 240 x 120 |
| Note | `Note` | `Write a note.` | 240 x 120 |

Limits:

- Card width: 144 to 720 world units.
- Card height: 96 to 480 world units.
- Maximum objects: 512.
- Grid spacing: 24 world units.
- World position and viewport pan limit: `±100000`.

Model operations:

- `Workspace::new`, `add_object`, `remove_object`, `move_object`,
  `resize_object`, `set_title`, `set_content`, `bring_to_front`, `hit_test`,
  `object`, `objects`, `len`, `is_empty`, `next_id`, and `validate`.
- Adding an object validates the position, checks the object limit, assigns
  the next unused ID, and increments `next_id`.
- `hit_test` checks cards from front to back and returns the topmost ID.
- Invalid mutations return `WorkspaceError` with kind `Limit`, `Validation`,
  `UnknownObject`, or `Serialization`, and do not change the object.
- `validate` checks ID positivity, `id < next_id`, duplicate IDs, text
  lengths, position bounds, and size bounds.

`WorkspaceHistory` (v0.7.0) wraps validated workspace snapshots for undo and
redo. It stores up to 64 entries by default (`with_limit` configures another
limit; zero becomes one), validates every committed workspace before changing
history, coalesces consecutive commits with the same key (used for typing),
clears redo entries on a new commit, and exposes `commit`, `undo`, `redo`,
`reset`, `seal`, `can_undo`, `can_redo`, and stack lengths. It is in-memory
only and is not part of the `hesabgar-workspace-v1:` document.

## 3. Layout and viewport

`Viewport` stores a world-space `pan` and a `zoom` factor. Screen coordinates
are relative to the canvas top-left corner.

```text
screen = (world - pan) * zoom
world  = screen / zoom + pan
```

- Zoom is clamped to 0.25 to 4.0. Default zoom is 1.0.
- `pan_by_screen(delta)` subtracts `delta / zoom` from `pan`, so content follows
  the pointer drag.
- `zoom_at(screen_anchor, factor)` changes zoom while keeping the world point
  under the anchor fixed.
- Non-finite input and non-positive zoom factors are ignored.
- `snap_to_grid(point)` rounds both coordinates to the nearest multiple of 24.
  `snap_point(point, grid)` accepts another positive grid size.
- `focus_rect(position, size, canvas_size, margin)` (v0.7.0) frames a world
  rectangle in the canvas: zoom is clamped to `0.25..=4.0` to fit the
  rectangle with margin, and pan centers it. Non-finite values, non-positive
  sizes, and margins outside `0.0..0.5` leave the viewport unchanged.

The desktop canvas uses the viewport for the grid, cards, hit testing, drag,
pan, wheel zoom, and solve focus. The layout helpers have no UI dependency
and are tested headlessly.

## 4. Main window layout

```text
+-----------------------------------------------------------------------+
| Toolbar: New | Save | Load | Undo | Redo | Reduce motion | Reset view |
|          Zoom - | Zoom + | counts                                        |
+----------------------+--------------------------------+---------------+
| Object toolbox       |                                | Inspector     |
| - Add Expression     |      Mathematical canvas       | - title       |
| - Add Equation       |      grid + object cards       | - content     |
| - Add Set            |      drag to move              | - position    |
| - Add Note           |      pan empty/middle drag     | - size        |
|                      |      wheel zoom at pointer     | - front/delete|
| Expression palette   |      selected solve card shows | - validation  |
| + - * / ^ ( ) ...    |      current engine step       | - diagnostics |
|                      |                                | - solving     |
+----------------------+--------------------------------+---------------+
| Status: last action | workspace file name                              |
+-----------------------------------------------------------------------+
```

Window defaults: 1280 x 800 with minimum 960 x 600.

### Interactions

- **Toolbox:** click a kind to add an object near the canvas center, with a
  small cascade offset and grid snapping. The new object is selected and
  validated.
- **Expression composition:** select an expression, equation, or set object
  and click palette tokens (`x`, `y`, `0`, `1`, `+`, `-`, `*`, `/`, `^`, `√`,
  `(`, `)`, `{`, `}`, `,`, `=`, `∪`, `∈`). Tokens append to the content and
  refresh the preview. Notes reject tokens.
- **Canvas selection and drag:** primary press on a card selects it, brings it
  to the front, and starts a drag with the pointer offset preserved. Movement
  shows a snapped live preview that validates workspace bounds; releasing the
  pointer commits the move once to undo history.
- **Pan:** primary drag on empty canvas space or middle-button drag pans the
  viewport.
- **Zoom:** mouse wheel over the canvas zooms around the pointer; toolbar
  buttons change zoom by 1.25 steps; Reset view returns to pan zero and zoom
  1.0.
- **Inspector:** edits title and mathematical content, shows position and
  size, brings to front, deletes, shows validation output, and provides the
  Interactive solving section for equation objects.
- **Interactive solving:** click Solve step by step on a selected equation.
  The panel sends a detailed `Solve` request for target symbol `x`, shows
  step `0` (the initial equation), and enables Previous, Next, Reset, and
  Finish controls over indices `0..=step_count`. The current engine display
  equation uses highlighted byte segments for changed node targets; the
  panel also prints changed node IDs, target texts, source spans, operation,
  explanation, rule, conditions, verification, before/after display text,
  final solution, final verification, and diagnostics. Step changes update
  the logical step immediately and start a presentation-only transition.
- **Animation and reduced motion:** transitions blend the highlight
  background between yellow and blue and show a progress bar (and blended
  selected-card border) for 240 ms by default. The toolbar Reduce motion
  checkbox cancels active transitions and skips new ones for all sessions;
  step state, display text, and highlights stay identical.
- **Viewport focus:** starting a solve and moving to another step frame the
  solved equation card in the canvas with `focus_rect` and margin 0.16.
- **Undo/redo:** toolbar Undo/Redo step through workspace edits only.
  Add, delete, bring-to-front, and drag release create separate entries;
  title, content, and palette edits coalesce per object while typing.
  Viewport, selection, solve navigation, and reduced motion are not recorded.

## 5. Validation previews

The workspace document does not parse math on load. Math validation is a
service-backed preview computed from content text:

| Object kind | Service request | Valid preview |
| --- | --- | --- |
| Expression | `Expression` with `Simplify` | Canonical simplified text |
| Equation | `Solve` with target symbol `x` | Display solution, such as `x = 5` |
| Set | `Set` | Canonical set text and cardinality |
| Note | none | Plain note, no math validation |

Empty mathematical content returns an invalid preview with parse error
`content is empty`. A successful service response with diagnostics still
shows the canonical result and lists the diagnostics. Invalid responses show
the service error and any collected diagnostics.

Equation previews use target symbol `x`. Interactive solving reuses the
service solve path with detailed explanations and the typed trace view in
`hesabgar-core` 0.7.0; see [INTERACTIVE_SOLVING.md](INTERACTIVE_SOLVING.md)
for step navigation, highlighting, animation, focus, and undo/redo details.

## 6. Workspace document format

Serialized documents use the strict prefix `hesabgar-workspace-v1:`. JSON
fields are checked strictly: unknown fields, missing fields, wrong types,
duplicate keys, trailing text, non-finite numbers, and malformed JSON are
rejected.

Example:

```text
hesabgar-workspace-v1:{"next_id":2,"objects":[{"content":"x + x","height":120,"id":1,"kind":"expression","title":"Expression","width":240,"x":120,"y":96}]}
```

Root fields:

- `next_id`: nonnegative integer; must be greater than zero and greater than
  every object ID.
- `objects`: array of object records in z-order.

Object record fields:

- `id`: positive integer, unique in the document.
- `kind`: `expression`, `equation`, `set`, or `note`.
- `title`: string within the title limit.
- `content`: string within the content limit.
- `x`, `y`: finite numbers within `±100000`.
- `width`, `height`: finite numbers within the card size limits.

Loading:

1. Check the version prefix.
2. Parse strict JSON.
3. Check the root and object schemas.
4. Rebuild the workspace and run `Workspace::validate`.
5. Reject the document if any check fails; the app keeps the current
   workspace and shows the error in the status bar.

Schema failures use `WorkspaceErrorKind::Serialization`; structural
violations use `Validation` or `Limit`.

Solve sessions, animation state, reduced-motion preference, preview caches,
selection, viewport camera, and undo history are not stored in the document.

## 7. Desktop shell details

`apps/hesabgar-desktop` uses `eframe` 0.32.3 with `default-features = false`
and features `default_fonts`, `glow`, `wayland`, and `x11`. The window uses
the light theme.

- Save writes `hesabgar-workspace.hesab` in the current working directory.
- Load reads the same file, validates it, and replaces the workspace only on
  success; undo history and solve sessions reset on load.
- Save/Load use direct file I/O instead of a native dialog crate.
- The app holds cached `ObjectPreview` values keyed by `ObjectId`; previews
  refresh when content changes and after load.
- `WorkspaceHistory` holds workspace snapshots for Undo/Redo. An interrupted
  drag, content/title edits coalesced per object, and palette token insertion
  go through this history. Undo/redo clears cached previews and discards
  solve sessions whose equation text no longer matches the workspace object.
- `solve_sessions: HashMap<ObjectId, SolveSession>` stores per-equation
  engine traces and presentation state. Solves are started lazily from the
  inspector; editing an equation's content invalidates its session and
  error. `solve_errors` keeps formatted failure diagnostics for display.
- A single `reduced_motion` flag applies to all solve sessions when toggled.
- Each frame advances active animations by the stable frame delta using
  `StepAnimation::advance_animation`; the panel requests repaint while a
  transition is active.
- Starting a solve and every step navigation call `Viewport::focus_rect` on
  the selected equation card with margin 0.16.
- A selected equation with a solve session displays the current engine
  display equation on its card plus a step or solution label. Animation
  progress only changes highlight/border colors and the progress bar; it
  never changes the displayed equation text.

## 8. Known limits

- The GUI was compiled and its pure helpers were tested in the headless cloud
  environment, but it was not launched or visually inspected. Mouse, wheel,
  keyboard, panel sizing, rendering, solve panel controls, highlighted text,
  animation, focus behavior, and toolbar Undo/Redo/Reduce motion still need a
  desktop check.
- The desktop solve panel uses target symbol `x`. Other symbols work through
  `SolveSession::start`, but there is no symbol selector in the UI.
- Unsupported equations show a service error in the solve panel; trace scope
  follows Tusi's documented solver coverage.
- When canonical after-state target text is absent from a deferred display,
  the affected equation side is highlighted as a whole. Original-input spans
  are shown as metadata and are not re-based to display coordinates.
- No visual connection wires between objects, graph layout, automatic
  arrangement, keyboard step shortcuts, accessibility features, or native
  file dialogs exist yet.
- Object dragging snaps to the grid; arbitrary free positioning is not kept.
- The workspace file does not store viewport camera, selection, preview
  caches, solve sessions, reduced-motion preference, or undo history.

## 9. v0.8.0 additions (current limits supersede section 8)

- `DesktopController` in `apps/hesabgar-desktop/src/controller.rs` owns all
  app state and workflows without a window; `app.rs` only renders and forwards
  input. The app is both a library and binary.
- Workspace documents gained optional `wires` (`Wire` with stable ID,
  source/target objects, optional labels); legacy workspaces without wires
  still load. `auto_layout` arranges cards without overlap. Desktop wire/
  layout edits go through undo/redo.
- `ExpressionSession` mirrors solve sessions for expression simplification
  through `Service::trace_expression` and Tusi `Context::simplify_once`.
  The inspector and canvas expose expression step navigation, highlights,
  before/after text, rules, and results.
- Session sidecar `hesabgar-session-v1:` stores viewport, selection,
  language, motion preference, solve symbol, and solve/expression step
  indices. Workspace and session files use size limits and atomic
  temp-file/sync/rename writes; failed loads keep current state.
- English/Persian localization with a toolbar selector, right-aligned Iranian
  layout, and bundled Vazirmatn Regular font/OFL license. `egui` still lacks
  full Arabic-script shaping/bidi.
- Guided examples, solve symbol selector, localized error guidance, result
  copy/copy-steps/export/insert, keyboard shortcuts, AccessKit, accessibility
  summary, and automatic reduced motion from `HESABGAR_REDUCE_MOTION`.
- Verification: 10 desktop workflow tests in `tests/workflows.rs` and 5 unit
  tests in `app.rs`, including headless egui frames in both languages. The
  GUI still was not visually inspected in a real display; use
  `apps/hesabgar-desktop/scripts/smoke-real-display.sh` on a desktop machine.
  No native file dialogs, full Persian shaping, or real screen-reader
  end-to-end verification yet. History remains in-memory; session sidecar
  does not store undo stacks. Highlights still fall back to the changed side
  when canonical target text is absent from deferred display.
- Package/security audit (`cargo audit`) for the desktop dependency tree is
  not run in this environment.
