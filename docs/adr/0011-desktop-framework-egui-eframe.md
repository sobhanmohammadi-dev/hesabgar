# ADR-0011: egui and eframe for the desktop workspace foundation

- Status: Accepted
- Date: 2027-01-01
- Milestone: v0.6.0

## Context

v0.6.0 introduces the first desktop frontend for hesabgar. The desktop app
needs a main window, panels, a grid canvas, object cards, mouse drag, panning,
wheel zoom, a toolbox, an inspector, and text editing. It must stay a native
Rust application, keep the math core free of UI and OS dependencies, and run
with the project's Rust 1.85 minimum toolchain.

The workspace already has two portable crates:

- `tusi` 0.4.0: mathematical core with no runtime dependencies.
- `hesabgar-core` 0.5.0: application service and versioned service contracts.

The v0.6.0 model must remain separate from the Tusi AST, so a new portable
`hesabgar-workspace` crate is also needed. The framework choice must not pull
GUI dependencies into that crate or either existing crate.

## Options considered

1. **egui with eframe.**
   Pure-Rust immediate-mode GUI with a custom paint API, built-in text input
   and layout panels, and native window/input integration through `winit`,
   `glutin`, and `glow`. The canvas is drawn directly with lines, rectangles,
   and text, which fits a mathematical workspace. It has no JavaScript,
   webview, or C++ build step. Version 0.32.3 supports Rust 1.85.
2. **iced.**
   Pure-Rust retained-mode framework with an Elm-style update loop. It fits
   general applications, but a freeform canvas with hit testing, cards, and
   immediate drag state needs more message and state plumbing than this
   milestone needs.
3. **Slint.**
   Declarative UI language with a build-time compiler. It adds a DSL and code
   generation step, and custom canvas and drag behavior would still need
   lower-level hooks. The team would maintain two languages for the UI.
4. **Tauri or another webview shell.**
   Adds a system webview dependency and a web frontend stack. That makes
   packaging and runtime behavior depend on platform webviews, and it splits
   the workspace state between Rust and JavaScript. It is heavier than needed
   for a single-window mathematical canvas.
5. **GTK, Qt, or direct platform APIs.**
   Requires system libraries and bindings, adds platform packaging work, and
   in some cases introduces unsafe FFI or C/C++ toolchains. That conflicts
   with the current no-`unsafe` workspace crate policy and the small
   dependency goal.
6. **Custom windowing and OpenGL layer.**
   Maximum control, but substantial platform-specific window, input, and
   rendering code. It is not justified for the first workspace shell.

## Decision

- Use **egui with eframe 0.32.3**, pinned exactly, for
  `apps/hesabgar-desktop`.
- Use `default-features = false` with only `default_fonts`, `glow`, `wayland`,
  and `x11` features. This avoids optional web, accessibility, and alternate
  renderer stacks in the foundation build. `accesskit` can be added later if
  accessibility work needs it.
- Keep all GUI dependencies inside `apps/hesabgar-desktop`, which is marked
  `publish = false` and forbids `unsafe` code in its own source. The
  `hesabgar-workspace` crate stays pure Rust with no UI or OS dependency and
  runtime dependency only on `hesabgar-core`.
- Put the visual document model, stable object IDs, viewport transforms, grid
  snapping, validation previews, and versioned file format in
  `crates/hesabgar-workspace`, not in the UI crate.
- Keep the math engine behind the public `hesabgar-core` service API. The
  desktop app contains no AST types and no mathematical rules.
- Pin the dependency to the Rust 1.85-compatible release and configure
  `.cargo/config.toml` with `incompatible-rust-versions = "fallback"` so
  transitive desktop dependencies stay compatible with the workspace minimum
  toolchain. Verify the locked workspace with `cargo +1.85.0 check`.

## Consequences

Positive:

- One Rust codebase for the window, canvas, and model.
- Immediate-mode painting makes grid lines, cards, selection outlines, and
  drag feedback straightforward.
- The portable model and service layers can be tested headlessly without a
  display server.
- GUI dependencies stay isolated from Tusi and the service contract crates.

Costs and limits:

- Desktop builds compile a substantial transitive dependency graph on first
  build. `Cargo.lock` pins it, and the MSRV resolver avoids incompatible
  versions.
- Immediate-mode UI repaints each frame; the canvas is small, so this is
  acceptable for the foundation. Performance measurement is deferred.
- The foundation disables `accesskit` and uses default fonts only.
- Save and Load use a fixed workspace file instead of a native file dialog.
  Adding a dialog crate needs its own review.
- The cloud verification environment is headless. v0.6.0 compiles the app
  and tests the portable model and pure UI helpers, but visual rendering and
  pointer interaction were not inspected in a real desktop session.
- Third-party GUI crates may contain internal `unsafe` code. The workspace's
  own crates still forbid `unsafe`.
