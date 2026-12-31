# Development roadmap

- Status: repository-specific roadmap derived from the 2026-12-30 audit
- Current milestone: v0.1.0 (in progress on branch `v0.1.0`; v0.0.2 is
  completed and pushed)
- Current crate baseline: `tusi` 0.4.0
- Version policy: stay below 1.0.0; patch versions `0.0.x` for fixes/small
  changes, minor versions `0.x.0` for milestones. Never create `1.0.0`.
- Branch policy: version branch per milestone (`v0.0.1`, `v0.0.2`,
  `v0.1.0`, ...), based on the latest completed milestone. Do not tag or
  treat a branch as complete before its completion gate passes.

The requested roadmap was written assuming Tusi still needed to be built
from scratch. The audit showed that Tusi 0.4.0 already implements most of
the numeric, linear-algebra, and basic symbolic foundation. This roadmap
keeps the requested milestone order and exit criteria, but avoids rebuilding
what already works and records the actual gaps found in the audit.

## v0.0.1 — Repository audit and Tusi packaging (current, complete in this branch)

Scope:

- Complete repository and Tusi architecture audit.
- Package and workspace restructuring.
- Cargo manifest cleanup and workspace lockfile.
- Public API review.
- Initial engineering documentation (audit, architecture, semantics, input
  grammar, step API specification, testing, benchmarks, roadmap, feature
  matrix, project changelog).
- Baseline test suite execution.
- Baseline benchmark execution and archive.
- CI configuration at the repository root.

Exit criteria status:

| Criterion | Evidence |
| --- | --- |
| Tusi builds as a properly structured package | Workspace `Cargo.toml`, crate build/test/clippy/doc/package checks pass |
| Existing functionality is understood and documented | `REPOSITORY_AUDIT.md`, `MATHEMATICAL_SEMANTICS.md`, `INPUT_GRAMMAR.md`, `FEATURE_MATRIX.md` |
| No known critical packaging problems remain | Root manifest, lockfile, CI location/branch, version script path, repository metadata, README install text corrected. Stray `Commit` file remains intentionally pending owner review; it is excluded from package contents |
| Baseline tests and benchmarks are available | 96 integration + 125 doc tests pass; 12 property tests; release benchmark output archived at `docs/engineering/benchmarks/v0.0.1-local.txt` |

Known non-packaging defect carried into v0.0.2:

- `Context::simplify` rewrites `(x^2)^(1/2)` to `x` without a domain
  condition (confirmed; see `REPOSITORY_AUDIT.md`).

## v0.0.2 — Mathematical foundations (completed and pushed)

Status: branch `v0.0.2` is complete and pushed to GitHub. The local
completion gate passes.

Import existing Tusi numeric work; close the numeric foundation gaps:

- Fix exponent-law simplification defect with domain guards and regression
  tests. **Landed.**
- Add general radical representation (root index and radicand), including
  domain rules for even/odd roots and negative radicands, and exact
  simplification where possible. **Landed:** `root(radicand, index)`,
  `cbrt`, exact perfect rational roots, and guarded power-root rules.
- Allow evaluation of rational exponents (exact when exact result exists,
  approximate with error bound when not) or explicitly document the domain
  restriction if deferred. **Landed:** exact reduced rational roots and
  bounded approximate evaluation.
- Add display precision and rounding policy (decimal places, rounding modes
  HalfEven/HalfUp/TowardZero/Floor/Ceiling, trailing-zero policy) separate
  from internal exact representation. **Landed:** `DisplayPolicy`,
  `RoundingMode`, and `FormattedNumber` with an `exact` flag.
- Verify distinct numeric classes and document what remains unsupported
  (separate natural/whole types, complex symbolic). **Documented:** no
  separate natural/whole types; complex arithmetic is numeric only.
- Complete tests for exact integer/rational/decimal/radical arithmetic and
  domain errors; benchmark fundamental operations. **Landed:** 103
  integration tests and 130 doc tests pass; benchmark cases for nth roots,
  rational powers, and display formatting; raw run archived at
  `docs/engineering/benchmarks/v0.0.2-local.txt`.

Exit criteria status:

| Criterion | Evidence |
| --- | --- |
| Core numeric semantics documented | `MATHEMATICAL_SEMANTICS.md`, `INPUT_GRAMMAR.md`, `FEATURE_MATRIX.md` updated for v0.0.2 |
| Exact arithmetic tests pass | `cargo test --workspace --locked`: 103 integration tests and 130 doc tests pass |
| Domain errors are handled | Even roots of negatives return `Domain`; non-perfect exact roots return `Unsupported`; display validation returns `Domain`; tests cover both |
| Benchmarks cover fundamental operations | `cargo bench --workspace` passes; new nth-root, rational-power, and display-format cases archived |

## v0.1.0 — Expression language and symbolic AST (in progress)

Status: branch `v0.1.0` started from pushed `v0.0.2`. Landed parser slice
(pushed as `cd06eb3`):

- Unicode input normalization with original-byte error positions:
  Persian/Arabic-Indic digits, decimal separator, multiplication/division/
  minus signs, relation signs, `π` -> `pi`, superscripts, and `√` radical
  prefix.
- Implicit multiplication: `2x`, `2(x + 1)`, `(x + 1)(x - 1)`, `2sin(x)`,
  and `2root(8, 3)`. Adjacent numbers are rejected. `x(x + 1)` remains a
  function call and is documented.
- Relation and equation parsing: `Relation`, `RelationOperator`,
  `Context::parse_relation`, and `Context::parse_equation`; ASCII and
  Unicode forms; single relations only. `Context::parse` remains
  expression-only.
- Set lexer groundwork: `{`, `}`, membership, union, intersection, and
  subset/superset tokens produce a clear unsupported error.
- Parser tests and updated grammar documentation.

Landed semantic slice (pushed as `030ed2f`):

- Constants policy documented: `π` maps to the ordinary symbol `pi` with
  no built-in numeric approximation; users may assign or constrain `pi`
  like any other symbol.
- Variable scope API: `Scope` and `VariableDeclaration` support declared
  assumptions, assignment, inferred assumptions from exact/approximate
  values, compatible assumption merging, conflict diagnostics, and export
  to `Assignment`.
- Semantic validator: `Context::validate`, `validate_with_scope`,
  `validate_relation`, and `validate_equation` check known domain errors
  (even roots and square roots of negatives, `log` of non-positive values,
  even roots in rational powers), division by known zero, built-in arity,
  unsupported user functions, and undefined symbols in scope mode.
- Structured diagnostics: `Diagnostic`, `DiagnosticCode` (`E001`–`E007`),
  `DiagnosticSeverity`, `Span`, and optional suggestion text.
- Parser property tests: print/parse round-trip, implicit versus explicit
  multiplication, Persian-digit normalization, and relation round-trip.
- Tests in `tests/validation.rs` and expanded `tests/properties.rs`.

Landed identity and fuzz slice (local branch, pending push):

- AST node identity overlay: `NodeId`, `NodeIdMap`, and
  `Expr::node_ids()` assign deterministic pre-order IDs starting at `1`
  without changing expression equality, printing, or serialization. The
  map exposes root ID, IDs, child-index paths, subtrees, ID lookup, and
  path lookup. IDs are state-local; cross-step reconciliation belongs to
  the future step trace layer.
- Parser fuzz targets under `fuzz/` for expression parsing, relation
  parsing, and deserialization. They use `cargo-fuzz` and stay outside the
  workspace; they were created but not executed because `cargo-fuzz` and a
  nightly toolchain are not available in this session.
- Parser token-soup property test: accepted input round-trips through
  printing, serialization, and node-ID mapping; relation output round-trips.
- Tests in `tests/node_ids.rs`.

Remaining for v0.1.0:

- Optional hardening only: attach AST-independent spans to validator
  diagnostics, and migrate `ParseError` to the structured diagnostic model
  or a shared code taxonomy. Input declaration/assignment statement syntax
  is still not implemented; scopes are a Rust API only.
- Run the new fuzz targets in an environment with `cargo-fuzz` and nightly.

Exit criteria: documented grammar implemented; parser has comprehensive
positive/negative tests; AST represents all declared expression features;
validator returns structured diagnostics. All four exit criteria are met
within the documented scope; the optional hardening items above remain.

## v0.2.0 — Algebra and symbolic manipulation

- Safe expression simplification with documented domains.
- Reusable identity rules and recognition/application for square of sum,
  square of difference, difference of squares, cube of sum/difference, sum
  and difference of cubes, and other supported identities.
- Factorization: common-factor extraction with content, univariate
  factorization with verification by expansion, honest `Unsupported` for
  multivariate/unavailable cases.
- Radical simplification; symbolic powers; transformation rules with
  explicit preconditions.
- Expansion/simplification/factorization benchmarks.

Exit criteria: supported algebraic transformations verified; expansion and
factorization tests pass; domain restrictions respected; performance
baselines recorded.

## v0.3.0 — Equations and solving engine

- Equation parsing and representation; solving over declared domains.
- Linear and quadratic solving; supported higher-degree reduction;
  domain-aware root extraction; repeated-root reporting; candidate
  verification by substitution into the original equation.
- Step-by-step transformation API from `STEP_API.md`: required fields,
  stable node IDs/spans, operation/rule/explanation/conditions/verification,
  deterministic output, serialization, exact/display results separated.
- Golden transformation tests, including `2x + 5 = 15 -> x = 5` target
  sequence; regression tests for every bug.

Exit criteria: solving API produces complete mathematical traces; every
transformation has a defined justification; representative solutions are
verified against original equations; golden tests pass.

## v0.4.0 — Sets and mathematical collections

- Finite set representation and set literals; equality, membership,
  non-membership, cardinality, empty set.
- Union, intersection, difference, subset/proper subset/superset.
- Canonical normalization and duplicate handling.
- Tests, property tests, benchmarks, step records where appropriate.

Exit criteria: M14–M18 work within documented finite-set scope; semantics
tested; integrated with common API.

## v0.5.0 — Mathematical application services

- Unified request/response model for evaluate, expression operations,
  equation solving, set operations.
- Transformation serialization, diagnostics integration, versioned API
  contracts.
- Application services crate (for example `crates/hesabgar-core`) using
  Tusi's public API only.

Exit criteria: service layer uses Tusi public API; frontend needs no
mathematical logic; step API documented and independently testable.

## v0.6.0 — Desktop workspace foundation

- Framework selection decision record.
- Main window/layout, mathematical workspace, object toolbox,
  drag-and-drop, visual object model, expression composition.
- Versioned workspace document model separate from AST, with stable object
  IDs and validation on load.

Exit criteria: users can create and arrange basic mathematical objects;
workspace model is separate from engine AST; basic expressions can be
constructed and validated.

## v0.7.0 — Interactive solving and animation

- Engine integration through public API; step-by-step solving interface.
- Expression region highlighting using engine node IDs/spans; viewport
  focus; transformation animations; step navigation; explanations;
  reduced-motion support; undo/redo where appropriate.

Exit criteria: UI displays actual engine-generated transformations;
viewport follows relevant region; users can inspect/navigate steps;
animations do not affect mathematical correctness.

## v0.8.0 — Application integration and usability

- Unified workflows, workspace serialization, error presentation, keyboard
  interaction, usability and measured performance work, cross-platform
  desktop validation.

Exit criteria: principal workflows operate together; malformed input is
handled safely; desktop integration does not add platform dependencies to
Tusi.

## v0.9.0 — Pre-release hardening

- Full regression suite, extended property-based tests, fuzzing review,
  performance review, dependency audit, documentation review,
  cross-platform validation, API/serialization compatibility review, final
  known-limitations report.

Exit criteria: all declared capabilities pass completion gates; critical
known issues resolved or documented; builds reproducible; prepared for
future stabilization without claiming 1.0 readiness.

## Immediate next task

The `v0.1.0` scope is implemented on the branch, with optional hardening
and fuzz execution still open. Push the identity/fuzz slice, then either
finish the optional hardening or start `v0.2.0` (algebra and symbolic
manipulation) after the milestone branch is accepted and pushed.
