# Interactive solving, highlighting, and animation (v0.7.0, extended in v0.8.0)

- Status: implemented on branch `v0.7.0`; extended with expression steps
  and desktop workflows on branch `v0.8.0`
- Crates: `hesabgar-core` 0.8.0, `hesabgar-workspace` 0.8.0,
  `apps/hesabgar-desktop` 0.8.0
- Engine boundary: `tusi` 0.4.0 public API through `hesabgar-core`
- Serialized contracts: `hesabgar-service-v1:` and `tusi-step-v1:` unchanged

## 1. Data flow

```text
equation object text
        |
        v
ServiceRequest::Solve { explanation: Detailed }
        |
        v
hesabgar-core Service -> Tusi Context::solve_request -> SolveOutput
        |  embedded tusi-step-v1 result document
        v
SolveOutput::trace() -> SolveTrace / SolveStep / SolveRegion
        |  typed read-only view (node IDs, targets, spans, rules, explanations)
        v
hesabgar-workspace SolveSession
        |  step index, current display equation, highlights, animation state
        v
hesabgar-desktop inspector + canvas
```

`SolveOutput::trace()` parses the embedded result document with the public
Tusi decoder through `Context::deserialize_solve_result`. It adds no fields to
the service JSON contract and does not expose `Expr` or AST mutation to the
workspace or UI. A malformed embedded document returns a
`ServiceErrorKind::Serialization` error.

## 2. Typed trace view (`hesabgar-core` 0.7.0)

Public view types:

- `SolveTrace`: `display_solution`, `exact_solution`, `verification`, `steps`.
- `SolveStep`: `step_id`, `sequence_number`, `before`, `before_display`,
  `after`, `after_display`, `changed_region`, `operation`, `rule_id`,
  `rule_statement`, `explanation`, `conditions`, `verification`, `is_final`.
- `SolveRegion`: `node_ids`, `targets`, `spans`, `description`.
- `SolveNodeId`: `side` (`lhs` or `rhs`) and state-local `node_id`.
- `SolveRegionTarget`: `SolveNodeId` plus canonical after-state `text`.
- `SolveSpan`: original-input byte `start` and `end`.
- `SolveCondition`: `expression` and `requirement`.

Display strings come from engine display states, so deferred arithmetic such as
`2*x = 15 - 5` and `x = 10 / 2` is preserved. Detailed requests include the
mathematical rule statement in each step explanation.

## 3. Solve session (`hesabgar-workspace` 0.7.0)

`SolveSession::start(object_id, object, symbol, service)`:

- accepts only `ObjectKind::Equation` objects with non-empty content;
- executes `ServiceRequest::Solve` with `Explanation::Detailed`;
- stores the typed trace and service diagnostics;
- starts at step index `0`, the initial equation state before any step.

Step indices run from `0` to `step_count()`:

| Index | Meaning |
| --- | --- |
| `0` | Initial equation state before any engine step |
| `i` from `1` to `step_count()` | State after engine step `i` |

Methods:

- `current_step_index`, `step_count`, `is_at_start`, `is_at_end`,
  `can_next`, `can_previous`.
- `current_display`: exact engine display equation for the current index.
- `current_step`: `None` at index `0`; otherwise the typed `SolveStep`.
- `current_highlights`: highlight byte ranges in `current_display`.
- `next_step`, `previous_step`, `go_to_step`, `reset_to_start`, `go_to_end`.
- `display_solution`, `verification`, `trace`, `diagnostics`.
- `object_id`, `equation_text`, `symbol`.

Errors return `SolveSessionError { error, diagnostics }` and do not create a
session. The service failure categories stay unchanged: parse errors for
syntax and empty input, unsupported errors for equations outside Tusi's trace
scope, and diagnostics collected before a failure.

## 4. Expression region highlighting

Each engine step carries a `ChangedRegion` with:

- side-qualified `node_ids` in the after state;
- canonical after-state target text for each node;
- original-input byte spans when available;
- a human-readable description.

`SolveSession::current_highlights` maps targets into byte ranges of the current
display equation:

1. Split the display at `=` into trimmed left and right ranges.
2. For each target, search its side for the target text.
3. Use the found range; when the canonical after-state text is not present in
   a deferred display, highlight the whole changed side instead.
4. Drop duplicate ranges and sort by byte offset.

`TextHighlight` stores `start`, `end`, `SolveNodeId id`, and highlighted
`text`. `highlight_segments(text, highlights)` splits any text into plain and
highlighted `TextSegment` values. It ignores invalid, reversed, out-of-range,
and non-char-boundary ranges, merges overlaps, and always concatenates back to
the input text.

The desktop solve panel renders these segments inline with a highlight
background. It also shows changed node IDs, target texts, and original-input
spans as text metadata. Source spans are recorded against the original input
and are not re-based to the display text.

## 5. Animation contract

Animation is presentation state only:

- Navigation changes the logical step index immediately.
- `current_display`, `current_step`, `current_highlights`, `display_solution`,
  and `verification` never depend on animation progress.
- `StepAnimation` stores `from_step`, `to_step`, `elapsed_ms`, and
  `duration_ms`.
- `progress()` is linear `0.0..=1.0`; `eased_progress()` uses smoothstep.
- Default duration is 240 ms; the maximum is 2000 ms; zero disables animation.
- `advance_animation(delta_ms)` ignores non-finite or non-positive deltas and
  clears the transition when finished.
- The desktop panel blends the highlight background between yellow and blue
  as progress advances and shows a progress bar while a transition is active.
  The selected canvas card border uses the same blend.
- No interpolated equation text is ever shown. The engine-generated current
  display equation is always exact.

Reduced motion:

- `SolveSession::set_reduced_motion(true)` cancels any active transition and
  skips new transitions.
- Step navigation, highlights, explanations, and solution text behave the
  same with reduced motion on.
- The desktop toolbar has a "Reduce motion" checkbox that applies to every
  active solve session.

Tests verify that an animated session and a reduced-motion session at the same
step have equal display text, highlights, and step data, and that animation
progress never changes the display or highlights.

## 6. Viewport focus

`Viewport::focus_rect(position, size, canvas_size, margin)`:

1. Rejects non-finite values, non-positive sizes, and margins outside
   `0.0..0.5` without changing the viewport.
2. Computes a zoom that fits the object inside the canvas with the margin,
   clamped to `0.25..=4.0`.
3. Centers the object and sets pan so the object rectangle is framed.

The desktop app calls focus with margin `0.16` when a solve starts and when
the user moves to another step. The focused object is the solved equation
card. Focus frames the whole equation card; it does not zoom to individual
subexpressions.

## 7. Undo and redo

`WorkspaceHistory` stores validated workspace snapshots:

- `MAX_HISTORY_ENTRIES` is 64; `with_limit` accepts an explicit limit and
  treats zero as one.
- `commit(next, coalesce_key)` validates `next` before changing history. An
  identical snapshot returns `Ok(false)` and records nothing. A non-identical
  commit clears redo entries.
- Consecutive commits with the same `Some(key)` coalesce into one undo entry,
  so continued text edits create one undo step. `seal()` ends the current
  group.
- `undo` and `redo` move one snapshot and return `false` when the stack is
  empty. `reset` replaces the document and clears both stacks.

Desktop edit behavior:

- Add, delete, bring-to-front, and drag release are recorded as separate
  undo entries. Dragging shows a live preview and commits the move once on
  release.
- Content and title edits coalesce per object key while editing continues.
- Palette token insertion coalesces with content edits for that object.
- Viewport pan/zoom/focus, selection, solve step navigation, and reduced
  motion are not workspace edits and are not in undo history.
- Undo/redo refreshes previews and discards any solve session whose equation
  text no longer matches the workspace object.

## 8. Desktop interface additions

- Toolbar: Undo, Redo, and Reduce motion checkbox.
- Inspector for an equation: "Solve step by step" button, step counter,
  Previous/Next/Reset/Finish controls, highlighted current equation, progress
  bar during transitions, operation, explanation, rule, verification,
  conditions, changed node targets, source spans, before/after display text,
  solution and final verification at the end, service diagnostics, and solve
  errors.
- Canvas: a selected equation with a solve session shows the current engine
  display equation and a step or solution label; the selected border blends
  with animation progress. Other cards keep their normal content.

## 9. Tests

- `crates/hesabgar-core/tests/trace.rs` (2 tests): typed trace fields, node
  IDs, targets, spans, detailed explanations, conditions, verification,
  nonlinear candidate trace, and rejection of a corrupted embedded document.
- `crates/hesabgar-workspace/tests/solve.rs` (6 tests): linear step navigation
  and highlights, animation/reduced-motion equivalence, solve errors, nonlinear
  candidate navigation, viewport focus, and highlight segment handling.
- `crates/hesabgar-workspace/tests/history.rs` (3 tests): undo/redo,
  coalescing, limits, reset, and redo clearing.
- `apps/hesabgar-desktop/src/app.rs` (4 unit tests): palette insertion, card
  truncation, highlight color blending, and solve error formatting.
- Existing workspace, service, Tusi, and property tests continue to run.

## 10. Limits (v0.7.0 baseline; see section 11 for v0.8.0 changes)

- The cloud environment is headless. The GUI compiled and all pure model and
  helper tests passed, but the inspector solve panel, highlighted text,
  animation, focus behavior, and toolbar were not visually inspected.
- The desktop solve panel uses target symbol `x`. `SolveSession::start` accepts
  any symbol for callers and tests, but the UI does not expose a symbol field
  yet.
- Equation solving support is limited to Tusi's documented trace scope.
  Unsupported equations show a service error instead of a trace.
- Highlights fall back to a whole changed side when the canonical after-state
  target text is absent from a deferred display. Original-input spans are
  shown as metadata, not mapped into display coordinates.
- The UI has no keyboard shortcuts for step navigation yet.
- Undo history and solve sessions are in-memory only and are not saved in the
  workspace document. Viewport camera, selection, and preview caches are also
  not saved.
- Connection wires, automatic graph layout, accessibility, native file
  dialogs, and a desktop GUI visual check remain for later work.

## 11. v0.8.0 additions

- **Expression step-by-step.** `hesabgar-core` 0.8.0 exposes
  `Service::trace_expression` over Tusi public `Context::simplify_once`.
  `hesabgar-workspace` 0.8.0 mirrors `SolveSession` with
  `ExpressionSession`: index `0..=step_count`, current display, highlight
  segments, next/previous/go-to/reset/end, final result, and clear errors.
  The desktop expression inspector and canvas show the same controls,
  before/after text, rule text, copy/export/insert result, animation, focus,
  and error guidance as solving.
- **Controller and headless tests.** All desktop state and actions moved to
  `DesktopController`; `app.rs` is a rendering shell. Ten workflow tests in
  `apps/hesabgar-desktop/tests/workflows.rs` cover solving, stepping,
  expression steps, undo/redo, dragging, save/load, symbols, guidance,
  result actions, examples, wires/layout, shortcuts, accessibility, motion,
  and headless egui frames in English and Persian. A manual real-display
  smoke script exists at
  `apps/hesabgar-desktop/scripts/smoke-real-display.sh` (not run headlessly).
- **Solve symbol selection and guidance.** The inspector exposes a solve
  target-symbol field; errors show localized diagnostics and actionable
  guidance (for example unsupported equation or missing/unknown symbol).
- **Result actions and full step list.** Solve and expression panels list
  all steps with before/after display text and provide copy result, copy
  steps, export steps to a text file, and insert result card.
- **Shortcuts, accessibility, motion.** Keyboard step/undo/save/load/new/
  auto-layout/escape shortcuts, AccessKit via eframe feature, text
  accessibility summary, toolbar motion preference, and automatic initial
  reduced motion from `HESABGAR_REDUCE_MOTION`.
- **Persistence.** Separate `hesabgar-session-v1:` sidecar stores viewport,
  selection, language, motion preference, solve symbol, and solve/expression
  step indices; workspace writes are bounded and atomic.
- **Still limited.** Headless rendering and controller tests do not replace a
  real display check. Persian text is translated and right-aligned without
  full Arabic-script shaping/bidi. Highlights still fall back to the exact
  changed side when canonical target text is absent from a deferred display.
  Native dialogs, screen-reader end-to-end validation, and moved-node identity
  remain later work.
