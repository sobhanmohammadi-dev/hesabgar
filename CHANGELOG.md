# Changelog

All notable changes to the hesabgar workspace and application are recorded
in this file. Tusi crate changes are recorded separately in
[`crates/tusi/CHANGELOG.md`](crates/tusi/CHANGELOG.md),
`hesabgar-core` changes in
[`crates/hesabgar-core/CHANGELOG.md`](crates/hesabgar-core/CHANGELOG.md),
`hesabgar-workspace` changes in
[`crates/hesabgar-workspace/CHANGELOG.md`](crates/hesabgar-workspace/CHANGELOG.md),
and `hesabgar-desktop` changes in
[`apps/hesabgar-desktop/CHANGELOG.md`](apps/hesabgar-desktop/CHANGELOG.md).

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
The project follows Semantic Versioning within the `0.x.y` series; versions
at or above `1.0.0` are not permitted during this roadmap.

## [0.8.0] - 2027-01-01

### Added

- `v0.8.0` testable desktop workflows and expression step-by-step:
  Tusi 0.4.0 adds public `Context::simplify_once`; `hesabgar-core` 0.8.0
  adds `Service::trace_expression` with `ExpressionTrace`, `ExpressionStep`,
  and `ExpressionTraceResult` (tests in `tests/expression_trace.rs`, 3);
  `hesabgar-workspace` 0.8.0 adds `ExpressionSession` and error types,
  optional `Wire` records, wire add/remove/validation/cleanup, `auto_layout`,
  `WorkspaceSession` (`hesabgar-session-v1:`) with viewport/selection/
  language/motion/symbol/step persistence and validation, and optional
  `"wires"` workspace JSON that still loads legacy documents (tests in
  `tests/v08.rs`, 5).
- `apps/hesabgar-desktop` 0.8.0 is split into a library and binary. All
  application state and workflows live in headless `DesktopController`
  (`controller.rs`); `app.rs` only renders and forwards input. Added
  English/Persian localization (`i18n.rs`) using the bundled Vazirmatn
  Regular font and OFL license, right-aligned Persian panels, a language
  selector, AccessKit via eframe feature, accessibility summary, keyboard
  shortcuts, automatic reduced motion from `HESABGAR_REDUCE_MOTION`, solve
  symbol selector, localized error guidance, four guided examples, wire/
  layout controls, result copy/copy-steps/export/insert, bounded atomic
  workspace/session/export writes (8 MiB workspace, 1 MiB session), and
  session sidecar restore that keeps state on load failure. Tests: 5 unit
  tests in `app.rs` and 10 full workflow tests in `tests/workflows.rs`
  covering solving, stepping, expression steps, undo/redo, dragging,
  save/load, symbols, copy/export/insert, examples/wires/layout, shortcuts/
  accessibility/motion, and headless egui frames in both languages.
- Tusi trace coverage test `crates/tusi/tests/trace_coverage.rs` (2 tests)
  for `simplify_once` and linear/nonlinear/repeated-root/irrational traces.
- New `docs/engineering/V08_APPLICATION_WORKFLOWS.md`; manual real-display
  smoke script `apps/hesabgar-desktop/scripts/smoke-real-display.sh`; updated
  service/step/desktop/architecture/testing/roadmap/feature-matrix docs,
  READMEs, and changelogs.

### Limits

- The GUI was rendered with headless egui frames and tested through the
  headless controller, but not visually inspected in a real display. Persian
  text is translated and right-aligned; egui lacks full Arabic-script shaping/
  bidi. Native file dialogs and real screen-reader end-to-end checks remain
  later work. Deferred-arithmetic highlights still fall back to the changed
  side when canonical target text is absent from the display.

## [Unreleased]

### Added

- General real nth roots: `root(radicand, index)` for index 2 to 4096 and
  `cbrt(x)` alias. Exact perfect rational roots, odd/even root domain rules,
  assumption-guarded root simplification, and differentiation/integration
  support for roots.
- Exact and bounded approximate evaluation of rational exponents such as
  `8^(1/3)`, `8^(2/3)`, and `(-8)^(1/3)`, with domain errors for excluded
  even roots of negative bases.
- Configurable display precision and rounding: `DisplayPolicy`,
  `RoundingMode` (`HalfEven`, `HalfUp`, `TowardZero`, `Floor`, `Ceiling`),
  `FormattedNumber { text, exact }`, and `Value::format`. Defaults are 6
  decimal places, half-even rounding, and trailing-zero trimming.
- Tests for roots, rational exponents, and display formatting; benchmark
  cases for nth-root evaluation, rational powers, and rational display
  formatting. Local benchmark output archived at
  `docs/engineering/benchmarks/v0.0.2-local.txt`.
- Unicode input normalization with original-byte error positions:
  Persian/Arabic-Indic digits, decimal separator, arithmetic and relation
  symbols, superscripts, `π` -> `pi`, and `√` radical prefix.
- Implicit multiplication (`2x`, `2(x + 1)`, `(x + 1)(x - 1)`, `2sin(x)`),
  with adjacent-number errors and the documented function-call rule for
  `x(x + 1)`.
- Relation and equation parsing: `Relation`, `RelationOperator`,
  `Context::parse_relation`, and `Context::parse_equation` for single
  relations; set-token lexer groundwork with clear unsupported errors
  (extended to finite set parsing in v0.4.0).
- Variable scope API: `Scope` and `VariableDeclaration` with declared
  assumptions, validated assignments, inferred assumptions from values,
  compatible-assumption merging, conflict diagnostics, and export to
  `Assignment`.
- Standardized semantic validation: `Context::validate`,
  `validate_with_scope`, `validate_relation`, and `validate_equation` check
  known domain errors, division by known zero, built-in arity, unsupported
  user functions, and undefined symbols in scope mode.
- Structured diagnostics: `Diagnostic`, `DiagnosticCode` (`E001`–`E007`),
  `DiagnosticSeverity`, `Span`, and optional suggestion text.
- Parser property tests for expression round-trip, implicit multiplication,
  Persian/Arabic-Indic digit normalization, and relation round-trip; scope
  and validation integration tests in `tests/validation.rs`.
- Constants policy documented: `π`/`pi` is an ordinary symbol with no
  built-in numeric approximation yet.
- AST node identity overlay: `NodeId`, `NodeIdMap`, and `Expr::node_ids()`
  provide deterministic pre-order IDs, child paths, subtrees, and lookups
  for a single expression state without changing expression semantics.
- Parser fuzz targets under `fuzz/` for expression parsing, relation
  parsing, and deserialization (`cargo-fuzz`; excluded from the workspace; not
  executed in this session).
- Token-soup parser property test and node-ID integration tests.
- Reusable algebraic identity rules (`IdentityId`, `IdentityDirection`,
  `IdentityRule`, `IdentityMatch`) for square of sum, square of difference,
  difference of squares, cube of sum, cube of difference, sum of cubes, and
  difference of cubes in expand and factor directions; `Context` recognition
  and application methods.
- Checked polynomial factorization with content: `Factorization`,
  `Polynomial::factor_with_content`, `product`, `verify`, `to_expr`, and
  `Context::factor`; honest `Unsupported` for multivariate and
  non-polynomial inputs.
- Identity and factorization benchmark cases and archived local v0.2.0
  symbolic benchmark run.
- Recursive bottom-up identity application: `IdentityRule::rewrite` and
  `Context::apply_identity_recursive`, bounded by a pass limit.
- Partial numeric radical extraction in `Context::simplify`: perfect
  `index`-th power factors move outside radicals, for example
  `sqrt(8) -> 2*sqrt(2)`, `sqrt(8/9) -> 2/3*sqrt(2)`, and
  `root(72, 3) -> 2*root(9, 3)`; odd roots handle negative radicands.
- Multivariate common-factor extraction in checked factorization:
  `Polynomial::factor_with_content` and `Polynomial::factor` extract common
  monomial factors and recursively factor a remaining univariate factor;
  factorization preservation proptest and algebra tests cover the change.
- Bounded numeric square-root rationalization and product combination in
  simplification: `sqrt(2/3) -> 1/3*sqrt(6)`, `1/sqrt(2) -> 1/2*sqrt(2)`,
  `sqrt(2)*sqrt(3) -> sqrt(6)`, and `sqrt(2)/sqrt(3) -> 1/3*sqrt(6)`;
  rationalized-radical value-preservation proptest covers the change.
- Bounded numeric conjugate rationalization for two-term denominators of
  rationals and positive numeric square roots: `1/(1 + sqrt(2)) ->
  -1 + sqrt(2)`, `1/(sqrt(3) - sqrt(2)) -> sqrt(2) + sqrt(3)`, and
  `1/(2*sqrt(2) + 1) -> -1/7 + 2/7*sqrt(2)`. Symbolic denominators stay
  unchanged.
- First `v0.3.0` step-trace slice: `Step`, `StepId`, `RuleId`,
  `ChangedRegion`, `Operation`, `MathematicalRule`, `Condition`,
  `Verification`, `FinalVerification`, `MathState`, `SolveResult`, and
  `Context::solve_with_steps` for rational linear equations in one target
  symbol. Steps include required fields, state-local changed-side node IDs,
  division conditions, rule statements, and original-equation verification;
  changed-region IDs are side-qualified (`EquationSide`, `RegionNodeId`) so
  the two sides cannot collide; steps and results serialize to the versioned
  `tusi-step-v1:` JSON format and parse back through `Context`;
  `SolveRequest` and `ExplanationLevel` (`Compact`, `Detailed`) drive
  `Context::solve_request`; deferred-arithmetic display state
  (`DisplayEquation`, `DisplayExpr`, `DisplayOp`) gives the four-step
  `2*x + 5 = 15` golden trace; nonlinear polynomial traces factor into
  rational linear factors and emit `CandidateSolution` steps with
  `CandidateNeedsCheck` and original-equation verification; repeated-root
  traces emit one deduplicated candidate; irreducible quadratic factors use
  `quadratic-formula` candidate steps when simplified roots verify by
  substitution (`x^2 = 2`, `x^2 = 8`); `Step::shared_nodes` and `SharedNode`
  link unchanged subtrees across a step; parsed equation sides expose
  original-byte `lhs_span()`/`rhs_span()` spans that propagate to trace
  states and changed regions and round-trip through serialization;
  `CancelToken` and `SolveRequest::with_cancellation` stop `Context::solve_request`
  before a step or candidate with `MathError::Cancelled`; simplification
  distributes nonnegative integer powers over numeric and numeric square-root
  products so `(2*sqrt(2))^2 -> 8`; tests are in `tests/steps.rs`.
- `v0.4.0` finite sets: `Set` at `tusi::Set` / `tusi::set` with canonical
  `Expr` elements, duplicate removal, equality, `len`/`cardinality`,
  `is_empty`, `contains`, `insert`/`extend`, `iter`/`elements`, `union`,
  `intersection`, `difference`, `is_subset`, `is_proper_subset`,
  `is_superset`, and `is_proper_superset`; `Context::parse_set` parses set
  literals `{1, 2}`, `{}`/`∅`, and union/intersection/difference expressions
  (`∪`, `∩`, `\`, `-`) with precedence and normalization;
  `Context::evaluate_set_relation` evaluates membership/non-membership
  (`∈`, `∉`) and set relations (`=`, `!=`/`≠`, `⊆`, `⊂`, `⊇`, `⊃`);
  `SET_SERIALIZATION_PREFIX` (`tusi-set-v1:`), `Set::serialize`, and
  `Context::deserialize_set` support versioned round-trips;
  `Limits::max_set_elements` limits literal size; tests in `tests/sets.rs`,
  set properties in `tests/properties.rs`, and the `sets` benchmark with
  archived local output at `docs/engineering/benchmarks/v0.4.0-local.txt`.
- `v0.5.0` application services: new workspace crate
  `crates/hesabgar-core` 0.5.0 depends only on `tusi` 0.4.0, uses no
  `unsafe`, and calls only Tusi's public API. It provides typed
  `ServiceRequest`/`ServiceResponse`/`ServiceOutcome`/`ServiceResult`
  models for evaluate, expression operations, solve, set, and set-relation
  requests; `Service` execution with exact assignments and approximate
  fallback only for unsupported exact evaluation; compact/detailed solve
  traces; Tusi validation diagnostics mapped to `ServiceDiagnostic`;
  stable `ServiceErrorKind` mapping; strict JSON contracts prefixed with
  `hesabgar-service-v1:` with `ServiceRequest::serialize`/`deserialize`,
  `ServiceResponse::serialize`/`deserialize`, and `Service::execute_serialized`;
  solve responses embedding per-step and full-result `tusi-step-v1:`
  documents, plus `tusi-expr-v1:` and `tusi-set-v1:` payloads; eight
  integration tests in `crates/hesabgar-core/tests/service.rs`, one property
  test in `crates/hesabgar-core/tests/contract_properties.rs`, one doc test,
  and the contract specification in `docs/engineering/SERVICE_API.md`.
- `v0.6.0` desktop workspace foundation: new workspace-level ADR
  `docs/adr/0011-desktop-framework-egui-eframe.md` selects `egui`/`eframe`
  0.32.3 with the glow renderer for a native Rust desktop shell. New
  portable crate `crates/hesabgar-workspace` 0.6.0 (runtime dependency only
  on `hesabgar-core`, no UI/OS dependency, no `unsafe`) provides `Workspace`,
  `WorkspaceObject`, stable monotonic `ObjectId`, expression/equation/set/
  note kinds, title/content/position/size/z-order, add/remove/move/resize/
  front/hit-test operations, bounds and limits, structural validation,
  `Viewport` world/screen transforms, pan, clamped zoom, zoom around a screen
  anchor, grid snapping, strict versioned `hesabgar-workspace-v1:` document
  serialization with validation on load, and service-backed `ObjectPreview`
  validation. New desktop shell `apps/hesabgar-desktop` 0.6.0 provides the
  main window layout (toolbar, object toolbox and expression composition
  palette, grid canvas, inspector, status bar), object creation, selection,
  drag-to-move with grid snapping, bring-to-front, delete, canvas pan, wheel
  zoom, title/content editing, validation previews and diagnostics, and
  fixed-file `hesabgar-workspace.hesab` Save/Load. Tests: 7 integration and
  2 property tests plus 1 doc test in `hesabgar-workspace`, and 2 desktop
  unit tests. `.cargo/config.toml` keeps dependencies compatible with Rust
  1.85; `cargo +1.85.0 check --workspace --all-targets --locked` passes.
  Documentation: `DESKTOP_WORKSPACE.md`, updated architecture, feature
  matrix, testing, README, CONTRIBUTING, changelogs, CI, and version check.
  Limit: the GUI was compiled and helper/model tests passed, but the headless
  cloud environment did not launch or visually inspect the window; wires,
  undo/redo, animations, accessibility, and native file dialogs are still
  missing.
- `v0.7.0` interactive solving and animation: `hesabgar-core` 0.7.0 adds
  additive typed read-only solve trace views via `SolveOutput::trace()`
  (`SolveTrace`, `SolveStep`, `SolveRegion`, `SolveNodeId`,
  `SolveRegionTarget`, `SolveSpan`, `SolveCondition`), decoding the embedded
  `tusi-step-v1:` result document through public Tusi API without changing
  `hesabgar-service-v1:` or the step format; tests in
  `crates/hesabgar-core/tests/trace.rs`. `hesabgar-workspace` 0.7.0 adds
  `SolveSession` (detailed solve, step index `0..=step_count`, exact engine
  display states, navigation, solution/verification, diagnostics), engine
  changed-region highlighting (`TextHighlight`, `highlight_segments`, node
  ID/target/span metadata, whole-side fallback), presentation-only
  `StepAnimation` with smoothstep easing, progress, 240 ms default and
  2000 ms cap, and reduced-motion cancellation/skipping, `Viewport::focus_rect`
  framing with margin and clamped zoom, and `WorkspaceHistory` validated
  snapshot undo/redo with coalescing keys, 64-entry default limit, seal,
  reset, and redo clearing; tests in `tests/solve.rs` (6) and
  `tests/history.rs` (3). `apps/hesabgar-desktop` 0.7.0 integrates an
  inspector Interactive solving section with highlighted equation segments,
  node IDs/targets/spans, explanations, rules, conditions, verification,
  step controls, progress bar, and errors; canvas current-step display and
  animation-linked border color; toolbar Undo/Redo and Reduce motion;
  viewport focus on solve start and step navigation; drag release commits
  one history entry; 4 desktop unit tests. New
  `docs/engineering/INTERACTIVE_SOLVING.md`; updated service API, step API,
  desktop workspace, architecture, roadmap, feature matrix, testing, README,
  and changelogs. Limit: the headless environment compiled and tested the
  GUI/model layers but did not visually inspect the solve panel, highlighted
  text, animation, focus, or toolbar; desktop solve target symbol is fixed
  to `x`.
- Version check script now validates `tusi` 0.4.0, `hesabgar-core` 0.8.0,
  `hesabgar-workspace` 0.8.0, and `hesabgar-desktop` 0.8.0 against the
  `< 1.0.0` policy and `Cargo.lock`.

### Fixed

- `Context::simplify` no longer combines nested powers to `a^(b*c)`
  unless both exponents are integers or the inner base is known positive.
  `(x^2)^(1/2)` now stays unchanged without a positivity assumption.
  Regression tests added in `crates/tusi/tests/symbolic.rs`.

## [0.0.1] - 2026-12-30

Repository audit and Tusi packaging milestone.

### Added

- Root virtual Cargo workspace (`Cargo.toml`, resolver 2) containing
  `crates/tusi`.
- Workspace-level `.gitignore` and root `Cargo.lock`.
- Engineering documentation: repository audit, architecture, mathematical
  semantics, input grammar, step API specification, testing strategy,
  benchmark report, roadmap, and feature implementation matrix.
- Root `README.md`, `CHANGELOG.md`, and `CONTRIBUTING.md`.
- GitHub CI and security workflows at the repository root, covering format,
  clippy, tests, example/benchmark build, docs, version policy, package
  check, RustSec audit, unsafe scan, and unfinished-marker scan.
- Local v0.0.1 release benchmark output archived at
  `docs/engineering/benchmarks/v0.0.1-local.txt`.

### Changed

- Moved CI workflows, issue templates, and pull request template from
  `crates/tusi/.github/` to the repository root so GitHub Actions can read
  them.
- CI branch filters now target `main` and `v0.*`; workflows run workspace
  commands from the root.
- Moved `Cargo.lock` from the member crate to the workspace root.
- `crates/tusi/scripts/check-version.sh` now resolves the crate manifest
  and workspace lockfile from its own location and works from the
  repository root or crate directory.
- Updated Tusi package metadata: repository URL points to the hesabgar
  repository; package includes `docs/**`.
- Corrected Tusi README installation text to state that the crate is not
  published to crates.io yet.
- Updated pull request template commands for the workspace root.

### Fixed

- Renamed root `cargo.toml` to `Cargo.toml` so Cargo discovers the
  workspace from the repository root.
- CI no longer runs benchmark binaries in debug mode during the test job;
  tests use `cargo test --workspace` and benchmarks are compiled separately.

### Known limitations

- Tusi 0.4.0 has no sets, step API, equation/set input syntax, variable
  declarations, display precision/rounding policy, general nth roots, or
  desktop application.
- Critical correctness defect found in audit and deferred to v0.0.2:
  `Context::simplify` rewrites `(x^2)^(1/2)` to `x` without a sign
  condition.
- Stray `crates/tusi/Commit` file remains pending owner review; it is not
  included in the crate package.
- GitHub Actions workflows were added but not executed in this session;
  local checks passed.
- `cargo audit` was not run locally because the tool was unavailable.
