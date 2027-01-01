# Changelog

All notable changes to `hesabgar-desktop` are recorded in this file.
Workspace changes are recorded in the repository
[`CHANGELOG.md`](../../CHANGELOG.md).

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
The crate follows the workspace policy: stay in the `0.x.y` series and do not
create `1.0.0`.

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
