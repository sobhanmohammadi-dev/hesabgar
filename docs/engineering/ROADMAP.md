# Development roadmap

- Status: repository-specific roadmap derived from the 2026-12-30 audit
- Current milestone: v0.8.0 (complete on branch `v0.8.0`; v0.9.0 not started)
- Current crate baselines: `tusi` 0.4.0, `hesabgar-core` 0.8.0, `hesabgar-workspace` 0.8.0, `hesabgar-desktop` 0.8.0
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

## v0.1.0 — Expression language and symbolic AST (completed and pushed)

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

Landed identity and fuzz slice (pushed as `50ee36a`):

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

## v0.2.0 — Algebra and symbolic manipulation (completed and pushed)

Status: branch `v0.2.0` started from pushed `v0.1.0` (`50ee36a`) and is
complete. The completion gate passed on 2026-12-31: formatting, clippy with
`-D warnings`, 130 integration tests, 145 doc tests, docs build,
examples/benches build, version check, package listing, and the archived
symbolic benchmark all pass. Latest pushed code commit is `a4ea428`. The
remaining items below are documented scope limits, not gate failures.

Landed identity and factorization slice (`2d6597e`, pushed), a recursive
identity and radical slice (`fcaaeab`, pushed), a multivariate common-factor
slice (`7d03c36`, pushed), a radical rationalization and product slice
(`a368fad`, pushed), plus a conjugate rationalization slice (`a4ea428`,
pushed):

- Identity rules: `IdentityId`, `IdentityDirection`, `IdentityRule`, and
  `IdentityMatch`. Seven identities are supported in both expand and factor
  directions: square of sum, square of difference, difference of squares,
  cube of sum, cube of difference, sum of cubes, and difference of cubes.
  `Context::recognize_identities` tries every rule on the whole expression;
  `Context::apply_identity` applies one rule. Matching is exact on canonical
  expressions and does not use assumptions because the polynomial identities
  hold for all commuting values. Tests and an expansion-preservation
  property cover the rules.
- Factorization with content: `Factorization` carries the leading
  coefficient as content and monic factors repeated for multiplicity;
  `Polynomial::factor_with_content` checks its product by polynomial
  multiplication before returning, and `Factorization` exposes `product`,
  `verify`, and `to_expr`.   `Context::factor` returns a canonical factored
  expression. Existing `Polynomial::factor` behavior is preserved. Zero
  polynomials return `Domain`; multivariate inputs extract common monomials
  with a univariate remainder factored recursively; non-polynomial inputs,
  root-search bounds, and failed verification return `Unsupported`.
- Recursive identity application: `IdentityRule::rewrite` rewrites matching
  subexpressions bottom-up and repeats until stable or `max_passes`;
  `Context::apply_identity_recursive` uses `max_simplify_passes`. Whole
  expression `recognize`/`apply` remain available.
- Partial radical extraction in `Context::simplify`: numeric rational
  radicands with numerator and denominator up to `1_000_000_000` have
  perfect `index`-th power factors extracted by prime factorization. For
  example `sqrt(8) -> 2*sqrt(2)`, `sqrt(8/9) -> 2/3*sqrt(2)`,
  `root(72, 3) -> 2*root(9, 3)`, and `root(-16, 3) -> -2*root(2, 3)`. Odd
  roots handle negative radicands; even roots of negatives stay unchanged;
  odd roots are not rationalized, and symbolic radicand extraction is not
  implemented.
- Radical rationalization and products: numeric square-root denominators
  are rationalized (`sqrt(2/3) -> 1/3*sqrt(6)`, `sqrt(3/2) -> 1/2*sqrt(6)`),
  reciprocal numeric square roots are rationalized (`1/sqrt(2) ->
  1/2*sqrt(2)`, `1/sqrt(8) -> 1/4*sqrt(2)`), and numeric square-root products
  combine when the product stays within bounds (`sqrt(2)*sqrt(3) ->
  sqrt(6)`, `sqrt(2)/sqrt(3) -> 1/3*sqrt(6)`). Odd roots still only extract
  perfect factors; negative square roots are not combined; symbolic
  radicands are not implemented.
- Conjugate rationalization: a reciprocal of a numeric two-term denominator
  whose terms are rational numbers or rational multiples of positive numeric
  square roots is rationalized. Examples: `1/(1 + sqrt(2)) -> -1 + sqrt(2)`,
  `1/(sqrt(3) - sqrt(2)) -> sqrt(2) + sqrt(3)`, and `1/(2*sqrt(2) + 1) ->
  -1/7 + 2/7*sqrt(2)`. Denominators with symbols stay unchanged to preserve
  their domain; multi-term denominators and odd-root conjugates are not
  implemented.
- Tests for recursive rewriting, partial radicals, rationalization,
  products, and numeric conjugate rationalization; value-preservation
  properties for `sqrt(n)` over `1..=400` and rationalized radicals
  including conjugate denominators over `1..=100`.
- Multivariate common-factor extraction: `Polynomial::factor_with_content`
  and `Polynomial::factor` extract common monomial factors from multivariate
  polynomials (for example `2*x^2*y + 2*x*y^2 = 2*x*y*(x + y)`), and factor
  a remaining univariate factor recursively. A remaining multivariate
  factor of degree two or more stays whole. Content remains the leading
  coefficient. Factorization product verification and a proptest property
  cover these cases.
- Benchmarks: added `symbolic::identity_apply` and `symbolic::poly_factor`.
  Refreshed local release run archived at
  `docs/engineering/benchmarks/v0.2.0-local.txt`
  (`23,077.1 ns/op` and `89,068.9 ns/op` in the latest single run).

Documented limits carried forward (not gate failures):

- Factorization beyond rational linear factors is still partial: a remaining
  factor of degree two or more is returned as one factor, content is the
  leading coefficient rather than a general rational or multivariate
  content factor, and a reducible multivariate remainder is not split.
- General symbolic radical simplification beyond bounded numeric
  perfect-power extraction, square-root rationalization (including numeric
  two-term conjugates), and product combination; odd-root rationalization,
  symbolic radicands or conjugate denominators, multi-term denominators, and
  larger radicands remain unimplemented.
- Further guarded simplification and symbolic-power rules with explicit
  preconditions as new use cases arise.

Exit criteria status for the declared v0.2.0 slice (all met):

| Criterion | Evidence |
| --- | --- |
| Supported algebraic transformations verified | Seven identity rules tested in both directions; recursive rewrite and expansion-preservation properties pass; partial radical simplification preserves values in property tests |
| Expansion and factorization tests pass | `tests/algebra.rs`, existing `tests/symbolic.rs` polynomial tests, and factorization verification by product |
| Domain restrictions respected | Identity rules carry no assumptions because they are polynomial identities; existing guarded simplification unchanged; factorization returns verified partial factors and honest `Unsupported` for non-polynomial inputs, root-search bounds, or failed verification |
| Performance baselines recorded | `docs/engineering/benchmarks/v0.2.0-local.txt` includes simplify, expand, identity, and factorization cases |

The milestone is closed. Work continues on branch `v0.3.0`.

## v0.3.0 — Equations and solving engine (completed and pushed)

Status: branch `v0.3.0` is complete. The completion gate passed on
2027-01-01: formatting, clippy with `-D warnings`, 143 integration tests,
151 doc tests, docs build, examples/benches build, version check, package
listing, and version policy (`tusi` 0.4.0 < 1.0.0). `v0.3.0` is pushed to
`origin/v0.3.0`. Landed slices:

- Step data model (`Step`, `StepId`, `RuleId`, `ChangedRegion`, `Operation`,
  `MathematicalRule`, `Condition`, `Verification`, `FinalVerification`,
  `MathState`, `SolveResult`) and deterministic linear trace through
  `Context::solve_with_steps`. The trace supports rational linear equations
  in one target symbol, records required fields, side-qualified state-local
  node IDs (`EquationSide`, `RegionNodeId`) for changed sides, conditions
  for division, and verifies the root by substitution into the original
  equation.
- Step and solve-result serialization (`STEP_SERIALIZATION_PREFIX`,
  `Step::serialize`, `SolveResult::serialize`,
  `Context::deserialize_step`, `Context::deserialize_solve_result`) with
  compact JSON documents and round-trip tests.
- `SolveRequest` and `ExplanationLevel` (`Compact`, `Detailed`) with
  `Context::solve_request`, request limits, rule-statement detail for
  detailed explanations, and error reporting in `SolveResult::error`.
- Deferred-arithmetic display state (`DisplayEquation`, `DisplayExpr`,
  `DisplayOp`) on `MathState`, with `EvaluateArithmetic` steps. The golden
  four-step trace for `2*x + 5 = 15` now shows `2*x = 15 - 5`, `2*x = 10`,
  `x = 10 / 2`, and `x = 5` while the canonical equation stays exact.
- Nonlinear polynomial traces for equations whose difference factors into
  rational linear factors: normalize to `P(x) = 0`, factor, emit
  `CandidateSolution` steps with `CandidateNeedsCheck`, and verify all roots
  by substitution into the original equation (`x^2 = 4`, `x^3 = x`).
- Cross-step node identity through `Step::shared_nodes` and `SharedNode` for
  unchanged subtrees matched by side, path, and canonical value.
- Source spans for parsed equation sides: `Equation::lhs_span()` and
  `rhs_span()` store original-byte spans, derived trace states keep them,
  changed regions include them, and state serialization round-trips them.
- Irrational quadratic traces: degree-two equations with an irreducible
  quadratic factor use `quadratic-formula` candidate steps when each
  simplified root verifies by substitution (`x^2 = 2`, `x^2 = 8`).
- Repeated-root traces emit one deduplicated candidate per root; the final
  verification checks it against the original equation.
- Cancellation: `CancelToken` on `SolveRequest` via `with_cancellation`;
  `Context::solve_request` checks it before each step and candidate and
  returns `MathError::Cancelled` with no steps when cancelled.
- Candidate-verification support: simplification distributes nonnegative
  integer powers over products of numeric and numeric square-root factors,
  so `(2*sqrt(2))^2` simplifies to `8` for exact substitution checks.

Documented limits carried forward (not gate failures):

- Irreducible quadratics with a linear term (`x^2 + x - 1 = 0`), equations
  with no real solutions, non-polynomial nonlinear equations, and
  higher-degree irreducible factors return `Unsupported` from
  `solve_with_steps`. Root multiplicity is still deduplicated, not reported
  as a count.
- Cross-step links cover unchanged subtrees only; moved-node identity and
  validator-diagnostic spans remain unimplemented. Parser fuzz targets still
  require `cargo-fuzz` and nightly.

Exit criteria status (all met for the documented scope):

| Criterion | Evidence |
| --- | --- |
| Solving API produces complete mathematical traces | Linear, rational-linear nonlinear, repeated-root, and verifiable irrational quadratic traces are emitted deterministically through `Context::solve_with_steps` |
| Every transformation has a defined justification | Each step carries an operation, stable rule ID and statement with no fabricated steps; conditions are recorded for division |
| Representative solutions are verified against original equations | Final verification substitutes candidates into the original equation; supported nonlinear candidates must verify before a trace is returned |
| Golden tests pass | Four-step `2*x + 5 = 15` golden sequence, `x^2 = 4` candidate trace, irrational `x^2 = 2` and `x^2 = 8` traces, source spans, cancellation, and serialization round-trips are covered in `tests/steps.rs` |

- Equation parsing and representation; solving over declared domains.
- Linear and quadratic solving; supported higher-degree reduction;
  domain-aware root extraction; repeated-root handling in traces (candidates
  are deduplicated; multiplicity reporting remains a documented limit);
  candidate verification by substitution into the original equation.
- Step-by-step transformation API from `STEP_API.md`: required fields,
  stable node IDs/spans, operation/rule/explanation/conditions/verification,
  deterministic output, serialization, exact/display results separated.
- Golden transformation tests, including `2x + 5 = 15 -> x = 5` target
  sequence; regression tests for every bug.

Exit criteria: solving API produces complete mathematical traces; every
transformation has a defined justification; representative solutions are
verified against original equations; golden tests pass.

## v0.4.0 — Sets and mathematical collections (completed on branch `v0.4.0`)

Status: branch `v0.4.0` is complete. The completion gate passed on
2027-01-01: formatting, clippy with `-D warnings`, 154 integration tests,
156 doc tests, docs build, examples/benches build, version check, package
listing, version policy (`tusi` 0.4.0 < 1.0.0), and the set benchmark run
archived at `docs/engineering/benchmarks/v0.4.0-local.txt`.

Landed:

- Finite `Set` type at the crate root (`tusi::Set`, `tusi::set`): canonical
  storage of symbolic-expression elements, duplicate removal, canonical
  ordering/display (`{1, 2}`), equality, `len`/`cardinality`, `is_empty`,
  membership `contains`, `insert`/`extend`, mutation-safe canonical order,
  and iteration/element access.
- Set literals and expressions in `Context::parse_set`: `{1, 2}`,
  duplicate normalization, `{}`/`∅` empty set, union `∪`, intersection `∩`,
  difference `\` or `-`, with intersection higher precedence than union and
  difference and left-associative difference.
- Membership and non-membership through `Set::contains` and
  `Context::evaluate_set_relation` (`∈`, `∉`).
- Set relations through `Context::evaluate_set_relation`: set equality and
  inequality (`=`, `!=`, `≠`), subset (`⊆`), proper subset (`⊂`), superset
  (`⊇`), and proper superset (`⊃`), plus the matching `Set` methods.
- Set operations: `union`, `intersection`, `difference`, `is_subset`,
  `is_proper_subset`, `is_superset`, `is_proper_superset`.
- Versioned set serialization: `SET_SERIALIZATION_PREFIX` (`tusi-set-v1:`),
  `Set::serialize`, and `Context::deserialize_set`.
- Resource limit `Limits::max_set_elements` with tests.
- Tests in `tests/sets.rs` (9 tests), property tests in `tests/properties.rs`
  (23 total, including set operation laws and relation agreement), and a
  new `sets` benchmark with `set::parse`, `set::union`, `set::intersection`,
  `set::difference`, `set::membership`, `set::subset`, and
  `set::serialize_roundtrip` cases.

Documented limits carried forward (not gate failures):

- Elements are canonical symbolic expressions only. Sets of sets, infinite
  sets, universal/complement operations, symmetric difference, and
  set-builder notation are not implemented.
- Set operations return results directly; no set step-trace record was added
  because the operations are atomic. The equation step API from v0.3.0 is
  unchanged.
- Set literals are parsed by `Context::parse_set`; `Context::parse` remains
  expression-only and rejects set notation with a message that names the set
  entry points.

Exit criteria status (all met for the documented finite-set scope):

| Criterion | Evidence |
| --- | --- |
| M14–M18 work within documented finite-set scope | Finite sets, set literals/empty set, cardinality, membership/non-membership, union/intersection/difference, subset/proper subset/superset, equality, normalization, and serialization are implemented |
| Semantics are tested | `tests/sets.rs` covers parsing, normalization, membership, operations, relations, errors, serialization, and limits; two proptests cover set operation laws and relation agreement |
| Integrated with common API | `Set` and `SET_SERIALIZATION_PREFIX` are crate-root re-exports; `Context::parse_set`, `Context::evaluate_set_relation`, and `Context::deserialize_set` use `Limits` and `ParseError`; set benchmark output is archived |

## v0.5.0 — Mathematical application services (complete on branch `v0.5.0`)

- Added workspace crate `crates/hesabgar-core` at version 0.5.0. It depends
  only on `tusi` 0.4.0, has no runtime dependencies beyond Tusi, uses no
  `unsafe` code, and calls only Tusi's public API.
- Unified typed request/response model: `ServiceRequest`, `ServiceResponse`,
  `ServiceOutcome`, `ServiceResult`, output types for value/expression/
  solve/set/set-relation results, `ExpressionOperation`, and `Explanation`.
- `Service` executes evaluation with exact assignments (with an approximate
  fallback only when Tusi reports exact evaluation unsupported), expression
  simplify/expand/factor/differentiate/integrate/substitute, equation
  solving with compact or detailed traces, finite set parsing and
  normalization, and set relation evaluation.
- Transformation serialization: solve responses carry per-step and full
  result `tusi-step-v1:` documents, readable with
  `Context::deserialize_solve_result`; expression and set responses embed
  `tusi-expr-v1:` and `tusi-set-v1:` serialization.
- Diagnostics integration: Tusi `Diagnostic` values map to
  `ServiceDiagnostic` with code, name, severity, message, optional span, and
  suggestion; diagnostics are kept on both successful and failed responses.
- Versioned API contracts: every serialized request and response starts with
  `hesabgar-service-v1:`; strict JSON serialization/deserialization rejects
  wrong prefixes, malformed JSON, missing/unknown fields, and wrong types;
  `Service::execute_serialized` returns a failed serialized response for an
  invalid request document.
- Stable error mapping: Tusi parse, limit, and mathematical errors map to
  `ServiceErrorKind`; serialization/schema failures use
  `ServiceErrorKind::Serialization`.
- Tests: `crates/hesabgar-core/tests/service.rs` (8 tests),
  `crates/hesabgar-core/tests/contract_properties.rs` (1 property test), and
  one `hesabgar-core` doc test. Contract specification is in
  `docs/engineering/SERVICE_API.md`.

Documented limits carried forward (not gate failures):

- Evaluation falls back to approximate evaluation only for
  `MathError::Unsupported`; domain, division-by-zero, overflow, and other
  errors remain failures.
- Validator diagnostics have `span_start`/`span_end` as `null` because the
  public Tusi validation API does not attach source spans yet.
- At v0.5.0 no desktop or frontend consumed the service yet. v0.6.0 adds
  the workspace preview consumer; broader application integration and UI
  remain in later milestones.

Exit criteria status (all met for the documented service scope):

| Criterion | Evidence |
| --- | --- |
| Service layer uses Tusi public API only | `hesabgar-core` declares only `tusi` as a runtime dependency and imports public types/methods; `Cargo.toml` and tests |
| Frontend needs no mathematical logic | Typed `ServiceRequest`/`ServiceResponse` route evaluate, expression, solve, set, and set-relation work; responses carry results, diagnostics, errors, and serialized transformations |
| Step API documented and independently testable | `STEP_API.md` and `SERVICE_API.md` document the contracts; `tests/service.rs` verifies solve trace documents deserialize through Tusi and contract round-trips; `contract_properties.rs` property-tests serialization |
| Versioned API contracts | `hesabgar-service-v1:` prefix, strict JSON codec, typed round-trips, invalid-document tests, and `execute_serialized` |
| Diagnostics integration | Tusi diagnostics are mapped into `ServiceDiagnostic` and serialized; tests cover a successful response with `E003` and a failing domain request |
| Transformation serialization | Solve responses expose `step_documents` and `result_document`; expression/set responses expose Tusi serialization prefixes |

## v0.6.0 — Desktop workspace foundation (complete on branch `v0.6.0`)

- Framework decision record: `docs/adr/0011-desktop-framework-egui-eframe.md`
  selects `egui`/`eframe` 0.32.3 with the glow renderer for
  `apps/hesabgar-desktop`. GUI dependencies stay in that app crate only.
  `.cargo/config.toml` sets the resolver to prefer Rust 1.85 compatible
  dependency versions, and the lockfile passes `cargo +1.85.0 check`.
- New portable crate `crates/hesabgar-workspace` 0.6.0 (runtime dependency
  only on `hesabgar-core`, no UI/OS dependency, no `unsafe`):
  - visual document model with `Workspace`, `WorkspaceObject`, stable
    monotonic `ObjectId` values, `ObjectKind` (`Expression`, `Equation`,
    `Set`, `Note`), position, size, z-order, add/remove/move/resize/title/
    content/front/hit-test operations, bounds and limits, and structural
    validation;
  - layout helpers: `Viewport` world/screen transforms, pan, clamped zoom,
    zoom around a screen anchor, reset, grid snapping (`snap_to_grid`,
    `snap_point`);
  - strict versioned workspace document format `hesabgar-workspace-v1:`
    with schema checks and validation on load;
  - service-backed `ObjectPreview` validation for expressions, equations,
    sets, and notes.
- New desktop shell `apps/hesabgar-desktop` 0.6.0:
  - main window 1280 x 800 with toolbar, left object toolbox and expression
    palette, center grid canvas, right inspector, and bottom status bar;
  - add expression/equation/set/note objects, select, drag with grid
    snapping, bring to front, delete, pan by empty-space or middle-button
    drag, wheel zoom around the pointer, zoom buttons, and reset view;
  - expression composition palette inserts variables, operators, brackets,
    set symbols, and relation symbols into the selected math object;
  - inspector edits title/content and shows position, size, validation
    preview, and diagnostics;
  - Save/Load uses `hesabgar-workspace.hesab` and keeps the current
    workspace when loading fails.
- Tests: `crates/hesabgar-workspace/tests/workspace.rs` (7 tests),
  `crates/hesabgar-workspace/tests/workspace_properties.rs` (2 property
  tests), one `hesabgar-workspace` doc test, and two `hesabgar-desktop`
  unit tests for palette token append and card text truncation.
- Documentation: `docs/adr/0011-desktop-framework-egui-eframe.md` and
  `docs/engineering/DESKTOP_WORKSPACE.md`, plus updated architecture,
  feature matrix, testing, README, changelogs, version check, CI, and
  contributing guide.

Documented limits carried forward (not gate failures):

- The cloud environment is headless. The desktop app compiles and its pure
  helpers and workspace layer are tested, but the GUI was not launched or
  visually inspected. Pointer, keyboard, wheel, panel, and rendering checks
  need a desktop session.
- No connection wires, automatic graph layout, undo/redo, animations,
  reduced-motion mode, accessibility support (`accesskit` is disabled in the
  foundation feature set), or native file dialog exist yet.
- Save/Load uses a fixed file in the current working directory rather than a
  user-selected path.
- Workspace load validates structure only; mathematical content is checked
  through service previews. Equation previews use target symbol `x` and are
  validation previews, not the v0.7.0 interactive step interface.

Exit criteria status (met for the documented v0.6.0 scope):

| Criterion | Evidence |
| --- | --- |
| Users can create and arrange basic mathematical objects | Toolbox adds four object kinds; canvas hit testing, selection, drag-to-move with grid snapping, bring-to-front, delete, inspector editing, pan, and zoom are implemented; `tests/workspace.rs` verifies IDs, z-order, movement, resizing, limits, and snapping. GUI interaction was not visually run in the headless environment. |
| Workspace model is separate from engine AST | `hesabgar-workspace` stores IDs, kind, text, position, and size only; it depends only on `hesabgar-core` 0.5.0 public service API and has no UI/OS dependency; `hesabgar-desktop` stores no AST. |
| Basic expressions can be constructed and validated | Palette token append and content editing are implemented; `preview_object` validates expressions, equations, sets, and notes through the service; `tests/workspace.rs::previews_validate_objects_through_the_service` covers valid, invalid, diagnostic, empty, equation, set, and note cases. |
| Framework selection decision record | `docs/adr/0011-desktop-framework-egui-eframe.md` records options, decision, and consequences. |
| Versioned workspace document model with stable IDs and validation on load | `hesabgar-workspace-v1:` strict JSON codec; `tests/workspace.rs::document_loading_rejects_bad_schema_and_invalid_workspaces` covers schema, duplicate/zero/out-of-range IDs, next_id errors, bounds, sizes, and text limits; property test covers valid round-trips. |

## v0.7.0 — Interactive solving and animation (complete on branch `v0.7.0`)

- `hesabgar-core` 0.7.0 adds an additive typed, read-only trace view:
  `SolveOutput::trace()` parses the embedded `tusi-step-v1:` result document
  through the public Tusi decoder and returns `SolveTrace`, `SolveStep`,
  `SolveRegion`, `SolveNodeId`, `SolveRegionTarget`, `SolveSpan`,
  `SolveCondition`, and verification text. It exposes display equations,
  changed node IDs, target texts, original-input spans, operations, rules,
  detailed explanations, conditions, and verification. Serialized service
  and step contracts are unchanged. Tests: `crates/hesabgar-core/tests/trace.rs`
  (2 tests).
- `hesabgar-workspace` 0.7.0 adds interactive presentation state:
  - `SolveSession` executes a detailed solve for an equation object through
    `hesabgar-core`, starts at step index `0`, and navigates `0..=step_count`
    with `next_step`, `previous_step`, `go_to_step`, `reset_to_start`, and
    `go_to_end`;
  - current display text, step metadata, final solution, verification, and
    service diagnostics come from the engine trace;
  - `TextHighlight` and `highlight_segments` map changed engine node targets
    into byte ranges of the current equation display and split plain and
    highlighted text segments;
  - `StepAnimation` keeps transition progress presentation-only with
    smoothstep easing, a 240 ms default, 2000 ms maximum, zero to disable,
    and progress advance that never changes the logical step, display text,
    highlights, or verification;
  - `SolveSession::set_reduced_motion` cancels active animations and skips new
    ones while keeping navigation and highlights identical;
  - `Viewport::focus_rect` frames the equation object in the canvas with a
    margin and clamped zoom;
  - `WorkspaceHistory` provides validated snapshot undo/redo with a 64-entry
    default limit, coalescing keys for typing, redo clearing, seal, and reset.
  - Tests: `crates/hesabgar-workspace/tests/solve.rs` (6 tests) and
    `crates/hesabgar-workspace/tests/history.rs` (3 tests).
- `apps/hesabgar-desktop` 0.7.0 adds:
  - an inspector Interactive solving section with Solve step by step,
    Previous/Next/Reset/Finish navigation, highlighted equation display,
    transition progress bar, operation, explanation, rule, verification,
    conditions, changed node targets, source spans, before/after display
    text, final solution/verification, solve errors, and diagnostics;
  - canvas display of the selected equation's current engine step and
    solution label, plus animation-linked border color;
  - toolbar Undo/Redo buttons and a Reduce motion checkbox applied to all
    active solve sessions;
  - viewport focus on the solved equation when solving starts and when step
    navigation changes the step;
  - drag-move commits one undo entry on release while showing a live preview.
  - Tests: 4 desktop unit tests for palette insertion, card truncation,
    highlight color blending, and solve error formatting.
- Documentation: new `docs/engineering/INTERACTIVE_SOLVING.md`; updated
  service API, step API, desktop workspace, architecture, feature matrix,
  testing, README, changelogs, and version check.

Documented limits carried forward (not gate failures):

- The cloud environment is headless. The GUI compiles and all model/helper
  tests pass, but the interactive solve panel, highlighted text, animation,
  focus behavior, and toolbar were not visually inspected in a desktop
  session.
- The desktop UI solves for target symbol `x`; the API accepts other symbols
  but the UI has no symbol selector yet.
- Unsupported equations return a service error because trace coverage follows
  Tusi's documented solver scope.
- Highlights fall back to the whole changed side when canonical after-state
  target text is not present in a deferred display. Original-input spans are
  shown as metadata, not mapped to display coordinates.
- No keyboard shortcuts for step navigation, no connection wires, no
  automatic graph layout, no accessibility support, and no native file
  dialogs yet. Undo history and solve sessions are not saved.

Exit criteria status (met for the documented v0.7.0 scope):

| Criterion | Evidence |
| --- | --- |
| UI displays actual engine-generated transformations | `SolveOutput::trace()` consumes the engine result document through public Tusi API; `SolveSession` exposes exact engine display texts and step metadata; workspace tests verify `2*x + 5 = 15` and `x^2 = 4` traces; inspector renders the current step, explanation, rule, verification, and display text. GUI rendering was not visually inspected in the headless environment. |
| Viewport follows relevant region | `Viewport::focus_rect` centers and fits the object with margin and clamped zoom; `tests/solve.rs::viewport_focus_frames_the_solve_object` verifies framing; the app calls focus on solve start and every step change. GUI camera movement was not visually inspected. |
| Users can inspect and navigate steps | `SolveSession` provides next/previous/go-to/reset/end navigation; tests walk the full linear and nonlinear traces and verify boundaries; inspector buttons call these methods. GUI controls were not clicked in a desktop session. |
| Animations do not affect mathematical correctness | Animation state is separate from step index and engine display; test compares animated and reduced-motion sessions at the same step for equal display, highlights, and step data, and checks progress never changes display/highlights; reduced motion cancels and skips animations. |
| Engine integration through public API | `hesabgar-core` calls only public Tusi APIs and exposes typed views; `hesabgar-workspace` and the desktop app contain no AST or math rules. |
| Undo/redo where appropriate | `WorkspaceHistory` tests cover commit, undo, redo, coalescing, redo clearing, limits, and reset; desktop toolbar exposes Undo/Redo for workspace edits. |
| Expression region highlighting using engine node IDs/spans | `SolveRegion` carries side-qualified node IDs, target texts, and spans; `TextHighlight`/`highlight_segments` map node targets into current display ranges; inspector shows highlighted segments plus node IDs, targets, and spans. GUI appearance was not visually inspected. |

## v0.8.0 — Application integration and usability (complete on branch `v0.8.0`)

- `tusi` stays at 0.4.0 and adds public `Context::simplify_once` plus broader
  trace coverage tests (`tests/trace_coverage.rs`, 2).
- `hesabgar-core` 0.8.0 adds additive `Service::trace_expression` and
  `ExpressionTrace`/`ExpressionStep` views without changing the
  `hesabgar-service-v1:` contract; tests in `tests/expression_trace.rs` (3).
- `hesabgar-workspace` 0.8.0 adds `ExpressionSession`, optional `Wire`
  connections with validation/cleanup and legacy-compatible JSON,
  `auto_layout`, and `WorkspaceSession` (`hesabgar-session-v1:`); tests in
  `tests/v08.rs` (5).
- `apps/hesabgar-desktop` 0.8.0 is a library plus binary with all logic in
  headless `DesktopController`; adds expression step-by-step inspector,
  Persian localization with bundled Vazirmatn font and right-aligned panels,
  guided examples, solve symbol selector, localized error guidance, result
  copy/copy-steps/export/insert, bounded atomic file/session/export writes,
  session sidecar restore, wires/auto-layout controls, keyboard shortcuts,
  AccessKit, accessibility summary, automatic `HESABGAR_REDUCE_MOTION`, and
  10 full headless workflow tests plus 5 unit tests. Headless egui frames in
  both languages verify shape generation, not pixels.
- Documentation: `V08_APPLICATION_WORKFLOWS.md`; updated service, step,
  desktop, interactive solving, architecture, feature matrix, testing,
  README, changelogs, and version check. Manual real-display smoke script
  `apps/hesabgar-desktop/scripts/smoke-real-display.sh`.

Exit criteria status (met for the documented v0.8.0 scope):

| Criterion | Evidence |
| --- | --- |
| Principal workflows operate together | Headless controller integration tests cover solve/expression stepping, undo/redo, drag, save/load/session, wires/layout, examples, symbol selection, result actions, shortcuts, and localization; `cargo test --workspace --locked` passes (203 integration, 5 desktop unit, 159 doc tests). |
| Malformed input is handled safely | Workspace/session deserialization validates strictly; file limits 8 MiB workspace and 1 MiB session; atomic writes; failed loads keep current state; localized errors; tests cover oversized/invalid files and invalid sessions. |
| Desktop logic testable without a window | `DesktopController` owns all logic with no egui/window dependency; only `app.rs` renders; workflow and unit tests run headless, including real egui frame runs in English and Persian. |
| Desktop integration adds no platform dependencies to Tusi | `tusi`, `hesabgar-core`, and `hesabgar-workspace` remain portable with no GUI/OS runtime dependency and no `unsafe`; desktop GUI deps are confined to `apps/hesabgar-desktop`. |
| Requested usability additions | Expression step-by-step, Persian UI, wires/auto layout, session persistence, examples, result actions, shortcuts, accessibility summary/AccessKit, automatic reduced motion, and safer file workflow are implemented and tested headlessly. |

Documented limits carried forward: real-display GUI visual check, full
Persian shaping/bidi, native dialogs, real screen-reader end-to-end check,
undo-history persistence, moved-node identity, and mid-trace concurrent
cancellation remain open.

## v0.9.0 — Pre-release hardening

- Full regression suite, extended property-based tests, fuzzing review,
  performance review, dependency audit, documentation review,
  cross-platform validation, API/serialization compatibility review, final
  known-limitations report.

Exit criteria: all declared capabilities pass completion gates; critical
known issues resolved or documented; builds reproducible; prepared for
future stabilization without claiming 1.0 readiness.

## Immediate next task

v0.8.0 is complete on branch `v0.8.0`; push it and start branch `v0.9.0`
for pre-release hardening. `v0.1.0` through `v0.7.0` are complete. A real
 desktop visual check of the v0.8.0 shell (including Persian shaping),
native dialogs, real screen-reader check, fuzz execution, and remaining
v0.1.0 optional hardening remain open maintenance items.
