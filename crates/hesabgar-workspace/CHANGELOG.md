# Changelog

All notable changes to `hesabgar-workspace` are recorded in this file.
Workspace and Tusi changes are recorded in the repository
[`CHANGELOG.md`](../../CHANGELOG.md).

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
The crate follows the workspace policy: stay in the `0.x.y` series and do not
create `1.0.0`.

## [0.8.0] - 2027-01-01

### Added

- `ExpressionSession` and `ExpressionSessionError` in `expression.rs`,
  mirroring solve-session navigation and highlighting for expression
  simplification traces.
- Optional `Wire` records with stable IDs, optional labels, endpoint
  validation, add/remove methods, object-removal cleanup, and workspace
  validation; workspace JSON gains an optional `"wires"` field while
  legacy documents still load.
- `Workspace::auto_layout` non-overlapping arrangement.
- `WorkspaceSession` in `session.rs` with `hesabgar-session-v1:`
  serialization/deserialization and validation of viewport, selection,
  language, motion preference, solve symbol, and step indices.
- Five integration tests in `tests/v08.rs` for expression sessions, wires,
  auto layout, and session documents.

### Limits

- Wires do not evaluate or pass values between objects; auto layout is a
  simple grid. Session state is a separate sidecar file, not part of
  `hesabgar-workspace-v1:`. Highlights still fall back to the changed side
  when canonical target text is absent from deferred display.

## [0.7.0] - 2027-01-01

### Added

- `SolveSession` (in `solve.rs`) wrapping a detailed `hesabgar-core` solve
  trace: step index `0..=step_count`, `current_display`, `current_step`,
  `current_highlights`, `next_step`, `previous_step`, `go_to_step`,
  `reset_to_start`, `go_to_end`, solution/verification/diagnostics access,
  and `SolveSessionError` with diagnostics.
- `TextHighlight`, `TextSegment`, and `highlight_segments` mapping changed
  engine node targets to display byte ranges with whole-side fallback and
  safe segment splitting.
- `StepAnimation` presentation-only transition state with smoothstep easing,
  240 ms default duration, 2000 ms maximum, zero to disable, advance, and
  reduced-motion cancellation/skipping through `SolveSession`.
- `Viewport::focus_rect` to fit and center a world rectangle in the canvas
  with margin and clamped zoom, leaving the viewport unchanged for invalid
  inputs.
- `WorkspaceHistory` validated workspace snapshot undo/redo with coalescing
  keys, 64-entry default limit, `with_limit`, `commit`, `undo`, `redo`,
  `seal`, `reset`, and stack queries. Exported from the crate root.
- Tests: 6 integration tests in `tests/solve.rs` and 3 integration tests in
  `tests/history.rs`.

### Limits

- Solve sessions, animation state, and history are in-memory only and are not
  part of `hesabgar-workspace-v1:` serialization.
- Highlight ranges map canonical after-state target text into the current
  display text; when that text is absent from a deferred display, the whole
  changed side is highlighted. Original-input spans are metadata only.
- Animation has no wall-clock dependency; callers pass elapsed milliseconds.
- Target symbol and detailed explanation level are chosen by the caller;
  the workspace crate adds no solver rules.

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
