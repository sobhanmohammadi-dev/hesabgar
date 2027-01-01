# Changelog

All notable changes to `hesabgar-workspace` are recorded in this file.
Workspace and Tusi changes are recorded in the repository
[`CHANGELOG.md`](../../CHANGELOG.md).

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
The crate follows the workspace policy: stay in the `0.x.y` series and do not
create `1.0.0`.

## [0.6.0] - 2027-01-01

### Added

- New `hesabgar-workspace` crate at version 0.6.0 with no UI or OS dependency
  and runtime dependency only on `hesabgar-core` 0.5.0.
- Visual document model: `Workspace`, `WorkspaceObject`, stable `ObjectId`,
  `ObjectKind` (`Expression`, `Equation`, `Set`, `Note`), `Point`, `Size`,
  and `ObjectPreview`.
- Object operations with bounds and limits: add, remove, move, resize, set
  title, set content, bring to front, hit test, and structural `validate`.
- Layout helpers: `Viewport` world/screen transforms, pan, clamped zoom,
  zoom around a screen anchor, reset, `snap_to_grid`, and `snap_point`.
- Versioned strict JSON document format `hesabgar-workspace-v1:` with
  serialization, deserialization, schema checks, and validation on load.
- Service-backed previews: expressions validate through simplify, equations
  through solve with target symbol `x`, sets through set parsing, and notes
  stay plain text.
- Tests: 7 integration tests in `tests/workspace.rs` and 2 property tests in
  `tests/workspace_properties.rs`.
