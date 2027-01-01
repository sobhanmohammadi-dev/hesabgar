# hesabgar-workspace

Visual workspace document model, layout helpers, and versioned serialization
for hesabgar.

`hesabgar-workspace` 0.6.0 keeps the desktop visual document separate from
the Tusi mathematical AST. Objects store stable IDs, titles, expression text,
world positions, and card sizes. The crate has no UI or OS dependency and
depends only on the public `hesabgar-core` 0.5.0 service API for validation
previews.

## Features

- `Workspace` and `WorkspaceObject` with stable monotonic `ObjectId` values
  that are never reused.
- Object kinds: expression, equation, set, and note.
- Add, remove, move, resize, retitle, edit content, bring to front, and
  hit-test operations with bounds and size limits.
- `Viewport` world/screen transforms, pan, clamped zoom, and zoom around a
  screen anchor.
- Grid snapping with `snap_to_grid` and `snap_point`.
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
the model, layout, document schema, and validation rules.

The crate is not published to crates.io. The workspace stays in the `0.x.y`
series; versions at or above `1.0.0` are not allowed.
