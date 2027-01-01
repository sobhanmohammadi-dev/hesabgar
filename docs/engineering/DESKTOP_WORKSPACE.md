# Desktop workspace foundation (v0.6.0)

- Status: implemented on branch `v0.6.0`
- Crates: `hesabgar-workspace` 0.6.0 and `apps/hesabgar-desktop` 0.6.0
- Framework decision: [ADR-0011](../adr/0011-desktop-framework-egui-eframe.md)
- Engine boundary: `hesabgar-core` 0.5.0 only

## 1. Layering

```text
tusi 0.4.0 (math core, no runtime deps, no UI/OS)
        |
        v
hesabgar-core 0.5.0 (typed service requests, diagnostics, versioned contracts)
        |
        v
hesabgar-workspace 0.6.0 (visual document, layout, previews, file format)
        |
        v
apps/hesabgar-desktop 0.6.0 (egui/eframe shell, panels, canvas, input)
```

Dependency rules:

- `hesabgar-workspace` depends only on `hesabgar-core` at runtime, has no UI
  or OS dependency, and forbids `unsafe`.
- `hesabgar-desktop` contains no mathematical rules and no AST types. It calls
  `hesabgar-workspace` and `hesabgar-core` public APIs only.
- Only `apps/hesabgar-desktop` depends on `egui`/`eframe`. It forbids
  `unsafe` in its own source and is marked `publish = false`.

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

The desktop canvas uses the viewport for the grid, cards, hit testing, drag,
pan, and wheel zoom. The layout helpers have no UI dependency and are tested
headlessly.

## 4. Main window layout

```text
+-----------------------------------------------------------------------+
| Toolbar: New | Save | Load | Reset view | Zoom - | Zoom + | counts     |
+----------------------+--------------------------------+---------------+
| Object toolbox       |                                | Inspector     |
| - Add Expression     |      Mathematical canvas       | - title       |
| - Add Equation       |      grid + object cards       | - content     |
| - Add Set            |      drag to move              | - position    |
| - Add Note           |      pan empty/middle drag     | - size        |
|                      |      wheel zoom at pointer     | - front/delete|
| Expression palette   |                                | - validation  |
| + - * / ^ ( ) ...    |                                | - diagnostics |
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
  snaps to the grid and validates workspace bounds.
- **Pan:** primary drag on empty canvas space or middle-button drag pans the
  viewport.
- **Zoom:** mouse wheel over the canvas zooms around the pointer; toolbar
  buttons change zoom by 1.25 steps; Reset view returns to pan zero and zoom
  1.0.
- **Inspector:** edits title and mathematical content, shows position and
  size, brings to front, deletes, and shows validation output.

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

Equation previews use target symbol `x` for this milestone. Interactive
solving, step navigation, and animation belong to v0.7.0.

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

## 7. Desktop shell details

`apps/hesabgar-desktop` uses `eframe` 0.32.3 with `default-features = false`
and features `default_fonts`, `glow`, `wayland`, and `x11`. The window uses
the light theme.

- Save writes `hesabgar-workspace.hesab` in the current working directory.
- Load reads the same file, validates it, and replaces the workspace only on
  success.
- Save/Load use direct file I/O instead of a native dialog crate.
- The app holds cached `ObjectPreview` values keyed by `ObjectId`; previews
  refresh when content changes and after load.

## 8. Known limits

- The GUI was compiled and its pure helpers were tested in the headless cloud
  environment, but it was not launched or visually inspected. Mouse, wheel,
  keyboard, panel sizing, and rendering behavior still need a desktop check.
- No visual connection wires between objects, graph layout, automatic
  arrangement, or expression drag-and-drop composition exist yet.
- No undo/redo, animations, reduced-motion support, accessibility features,
  or native file dialogs exist yet.
- Object dragging snaps to the grid; arbitrary free positioning is not kept.
- The workspace file does not store viewport camera, selection, or preview
  caches.
- Package/security audit (`cargo audit`) for the desktop dependency tree is
  not run in this environment.
