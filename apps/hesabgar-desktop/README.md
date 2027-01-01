# hesabgar-desktop

Desktop workspace foundation for hesabgar, built with `egui` and `eframe`
0.32.3.

The app is a thin native shell over two portable Rust crates:

- `hesabgar-core` 0.5.0 provides the mathematical service API.
- `hesabgar-workspace` 0.6.0 provides the visual document model, layout
  helpers, validation previews, and versioned workspace file format.

No mathematical rules or AST types are stored in the app. All validation
goes through the public `hesabgar-core` service API.

## Layout

- Top toolbar: New, Save, Load, Reset view, zoom buttons, object count, zoom
  percentage.
- Left object toolbox: add Expression, Equation, Set, or Note objects.
- Expression composition palette: insert variables, operators, brackets,
  sets, and relation symbols into the selected mathematical object.
- Center canvas: grid, object cards, drag-to-move, background pan, and
  wheel zoom around the pointer.
- Right inspector: edit title and content, view position and size, bring to
  front, delete, and show validation preview and diagnostics.
- Bottom status bar: latest action and workspace file name.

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
test environment is headless, so the app was compiled and model-tested
there but not visually inspected.

See [DESKTOP_WORKSPACE.md](../../docs/engineering/DESKTOP_WORKSPACE.md) and
[ADR-0011](../../docs/adr/0011-desktop-framework-egui-eframe.md).

The app is not published to crates.io. The workspace stays in the `0.x.y`
series; versions at or above `1.0.0` are not allowed.
