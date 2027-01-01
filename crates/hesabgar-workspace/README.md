# hesabgar-workspace

Visual workspace document model, layout helpers, interactive solve
presentation state, undo history, and versioned serialization for hesabgar.

`hesabgar-workspace` 0.8.0 keeps the desktop visual document separate from
the Tusi mathematical AST. Objects store stable IDs, titles, expression text,
world positions, and card sizes. The crate has no UI or OS dependency and
depends only on the public `hesabgar-core` 0.8.0 service API for validation
previews, solve traces, and expression traces.

## Features

- `Workspace` and `WorkspaceObject` with stable monotonic `ObjectId` values
  that are never reused.
- Object kinds: expression, equation, set, and note.
- Add, remove, move, resize, retitle, edit content, bring to front, and
  hit-test operations with bounds and size limits.
- `Viewport` world/screen transforms, pan, clamped zoom, zoom around a
  screen anchor, and `focus_rect` framing for a world rectangle.
- Grid snapping with `snap_to_grid` and `snap_point`.
- Headless interactive solving: `SolveSession` step navigation over detailed
  engine traces, exact current display equation, final solution and
  verification, diagnostics/errors, `TextHighlight`/`highlight_segments`
  display highlighting with whole-side fallback, and presentation-only
  `StepAnimation` with smoothstep easing, default 240 ms duration, 2000 ms
  maximum, and reduced-motion cancellation/skipping.
- `ExpressionSession` headless expression step navigation over
  `hesabgar-core` expression traces, with current display, highlights,
  next/previous/go-to/reset/end, result access, and clear errors.
- Optional `Wire` connections between objects with validation, add/remove,
  cleanup on object removal, and legacy-compatible optional `"wires"` JSON.
- `Workspace::auto_layout` for non-overlapping grid arrangement.
- `WorkspaceSession` (`hesabgar-session-v1:`) storing viewport, selection,
  language, motion preference, solve symbol, and solve/expression step
  indices as a sidecar document.
- `WorkspaceHistory` validated snapshot undo/redo with coalescing keys,
  64-entry default limit, seal, reset, and redo clearing.
- Strict versioned document serialization with the
  `hesabgar-workspace-v1:` prefix and validation on load.
- `ObjectPreview` validation through `hesabgar-core` for expressions,
  equations, sets, and notes.

## Example

```rust
use hesabgar_workspace::{ObjectKind, Point, Workspace};

let mut workspace = Workspace::new();
let id = workspace
    .add_object(ObjectKind::Expression, Point::new(120.0, 96.0))
    .unwrap();
workspace.set_content(id, "x + x").unwrap();
let wire = workspace.serialize().unwrap();
assert!(wire.starts_with("hesabgar-workspace-v1:"));
let loaded = Workspace::deserialize(&wire).unwrap();
assert_eq!(loaded, workspace);
```

See [DESKTOP_WORKSPACE.md](../../docs/engineering/DESKTOP_WORKSPACE.md) for
the model, layout, document schema, and validation rules, and
[INTERACTIVE_SOLVING.md](../../docs/engineering/INTERACTIVE_SOLVING.md) for
the solve session, highlighting, animation, focus, and undo/redo contract.

The crate is not published to crates.io. The workspace stays in the `0.x.y`
series; versions at or above `1.0.0` are not allowed.
