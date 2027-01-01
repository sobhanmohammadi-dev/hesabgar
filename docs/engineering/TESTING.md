# Testing strategy and current results

- Status: local verification on hesabgar v0.7.0 branch / Tusi 0.4.0 / hesabgar-core 0.7.0 / hesabgar-workspace 0.7.0 / hesabgar-desktop 0.7.0
- Date: 2027-01-01
- Environment: Linux 4.19.0-gvisor x86_64, 2 vCPU, 4 GiB RAM,
  rustc 1.101.0, cargo 1.101.0, and rustc 1.85.0 for the MSRV check

## 1. Quality workflow

From the repository root:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo build --workspace --examples --benches
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features
bash crates/tusi/scripts/check-version.sh
cargo package --manifest-path crates/tusi/Cargo.toml --allow-dirty --no-verify
cargo package --manifest-path crates/hesabgar-core/Cargo.toml --allow-dirty --no-verify
cargo package --manifest-path crates/hesabgar-workspace/Cargo.toml --allow-dirty --no-verify --list
cargo +1.85.0 check --workspace --all-targets --locked
```

`.cargo/config.toml` sets `resolver.incompatible-rust-versions = "fallback"`
so the lockfile keeps desktop transitive dependencies compatible with Rust
1.85. `hesabgar-desktop` is `publish = false` and is not packaged.

`cargo test --workspace` does not execute the `harness = false` benchmarks.
Use `cargo bench --workspace` only for performance work; do not use
`cargo test --all-targets` for timing because it runs benchmark binaries in
debug mode.

CI workflows at `.github/workflows/ci.yml` and `security.yml` run the
format, clippy, test, example/benchmark build, documentation, package check,
version check, and security scans on `main` and `v0.*`. They also target
MSRV 1.85 and stable. The workflows were **not executed by GitHub Actions
in this session**; the commands were executed locally.

## 2. Results in this session

| Check | Command | Result |
| --- | --- | --- |
| Format | `cargo fmt --all --check` | pass |
| Lint | `cargo clippy --workspace --all-targets --all-features -- -D warnings` | pass, no warnings |
| Tests | `cargo test --workspace --locked` | pass: 183 integration + 4 desktop unit + 158 doc tests, 0 failed |
| Examples | `cargo build --workspace --examples --benches` | pass |
| Example runs | not re-run in this slice; examples build and the desktop binary builds | build pass |
| Documentation | `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features` | pass |
| MSRV | `cargo +1.85.0 check --workspace --all-targets --locked` | pass with Rust 1.85.0 |
| Version policy | `bash crates/tusi/scripts/check-version.sh` | pass: tusi 0.4.0, hesabgar-core 0.7.0, hesabgar-workspace 0.7.0, hesabgar-desktop 0.7.0 < 1.0.0 |
| Package | full `cargo package --no-verify` for `crates/tusi` and `crates/hesabgar-core`; `cargo package --no-verify --list` for `crates/hesabgar-workspace` | pass; workspace full packaging waits until its internal `hesabgar-core` dependency is published; desktop is `publish = false` |
| Benchmarks | not re-run for v0.7.0; no benchmark changes were added; v0.4.0 `sets` release output remains at `docs/engineering/benchmarks/v0.4.0-local.txt` (symbolic archive v0.2.0-local.txt retained) |
| GUI launch | not run; cloud environment is headless | unverified |

The initial baseline run before packaging fixes was executed inside
`crates/tusi` because the root manifest was misnamed; after fixes the same
checks passed from the workspace root.

## 3. Current test inventory

Integration tests (`crates/tusi/tests/`):

| File | Count | Covers |
| --- | ---: | --- |
| `about_tusi.rs` | 4 | biography content and stability |
| `algebra.rs` | 6 | identity metadata/application, seven identities in both directions, recursive rewrite, coefficient/sign/non-match cases, factorization with content, multivariate common monomials, and verification |
| `backend.rs` | 4 | CPU backend operations and mismatch errors |
| `bignum.rs` | 16 | BigInt/BigRational arithmetic, parsing, limits |
| `display.rs` | 4 | display policy defaults, rounding modes, exact/approximate formatting |
| `dynamic_linear.rs` | 6 | DVector/DMatrix operations and shape errors |
| `foundation.rs` | 6 | trait laws and error messages |
| `linear.rs` | 10 | static vector/matrix operations |
| `number.rs` | 12 | rational/complex arithmetic, overflow, errors |
| `numeric.rs` | 13 | float, interval, precision, error bounds |
| `node_ids.rs` | 3 | deterministic pre-order node IDs, child paths, lookup, composite/root/function coverage |
| `properties.rs` | 23 | proptest properties (rational, interval, bigint, bigrational, matrix, error bound, polynomial, derivative, symbolic parse/print round-trip, implicit multiplication, Persian digits, relation round-trip, token-soup parser safety, identity expansion preservation, partial-radical value preservation, rationalized-radical value preservation, checked factorization preservation, finite set operation laws, finite set relation agreement) |
| `sets.rs` | 9 | finite set literals, canonical normalization and duplicate removal, empty set/singleton, membership/non-membership, union/intersection/difference and parser precedence, subset/proper subset/superset and equality relations, mutation/iteration, `tusi-set-v1:` serialization, clear parser errors, set element limits |
| `steps.rs` | 13 | deterministic linear step traces, golden four-step deferred-arithmetic trace, nonlinear factorization and candidate-check traces (`x^2 = 4`, `x^3 = x`), repeated-root trace, irrational quadratic formula traces (`x^2 = 2`, `x^2 = 8`), parsed source spans, cross-step shared-node links, before/after states, operations, conditions, side-qualified changed-region node IDs when both sides change, final verification, repeated-call stability, step/result serialization round-trips, malformed serialization rejection, solve requests, explanation levels, cancellation, unsupported equations |
| `symbolic.rs` | 21 | parser, normalization, implicit multiplication, relations/equations, canonicalization, assumptions, eval, roots, partial radicals, radical rationalization/products/conjugates, rational exponents, polynomial, calculus, limits, solving, linear systems, nested-power guard |
| `validation.rs` | 4 | diagnostic codes/spans/display, semantic domain/function checks, undefined-symbol policy, scope declarations/assignments/conflicts |

Integration tests (`crates/hesabgar-core/tests/`):

| File | Count | Covers |
| --- | ---: | --- |
| `service.rs` | 8 | exact/approximate evaluation and display metadata, all six expression operations through Tusi, diagnostic mapping/serialization, solve traces and `tusi-step-v1:` documents plus `Context::deserialize_solve_result`, set normalization/relations, parse/limit/math error mapping, versioned request/response round-trips for every request kind, safe `execute_serialized`, invalid request/response document rejection |
| `contract_properties.rs` | 1 property test (64 cases) | arbitrary request serialization round-trip, service response serialization round-trip, prefix checks, and canonical re-serialization for all request kinds |
| `trace.rs` | 2 | typed solve trace view fields, display and canonical equation texts, side-qualified node IDs, target texts, source spans, operations, rule statements, detailed explanations, conditions, verification, solution text, nonlinear candidate trace, and rejection of a corrupted embedded result document |

Integration tests (`crates/hesabgar-workspace/tests/`):

| File | Count | Covers |
| --- | ---: | --- |
| `workspace.rs` | 7 | stable IDs and z-order, mutation bounds/size/text/object limits, viewport transforms/pan/zoom anchor/clamping, grid snapping and invalid grids, serialization round-trip for all object kinds and special strings, schema and validation failures on load, service-backed previews (valid, invalid, diagnostics, empty, equation, set, note) |
| `workspace_properties.rs` | 2 property tests (64 cases each) | arbitrary workspace document serialization round-trip and canonical re-serialization; viewport world/screen round-trip and zoom-anchor preservation |
| `solve.rs` | 6 | engine-backed solve session step navigation and display texts (`2*x + 5 = 15`), highlights from engine changed-node targets and whole-side fallback, animation/reduced-motion equivalence and progress independence from mathematical state, service solve errors, nonlinear candidate session navigation (`x^2 = 4`), viewport focus framing and invalid-input handling, and highlight segment splitting/overlap/invalid-range handling |
| `history.rs` | 3 | workspace snapshot undo/redo, coalescing keys, limits, reset, redo clearing, validation on commit, and boundary behavior |

Desktop unit tests (`apps/hesabgar-desktop/src/app.rs`): 4 tests for palette token append, card text truncation, highlight color blending, and solve error formatting with diagnostics.

Total: 183 integration tests, 4 desktop unit tests, and 158 doc tests (154 Tusi + 11 hesabgar-core + 18 hesabgar-workspace integration; 156 Tusi + 1 hesabgar-core + 1 hesabgar-workspace doc).

Other:

- 158 doctests on public items, including all major types and APIs.
- 4 unit tests in the desktop binary for pure UI helpers; no other unit
  tests inside `src/`.
- 5 Tusi examples: `about_tusi`, `stage2`, `stage3`, `stage3_complete`,
  `stage4`. One desktop binary: `hesabgar-desktop`.
- Fuzz targets exist under `fuzz/` for expression parsing, relation parsing,
  and deserialization, but they are excluded from the workspace and were not
  executed because `cargo-fuzz` and nightly were unavailable. No differential
  test harness and no GUI interaction tests.

## 4. Coverage against verification methods

| Method | Current state |
| --- | --- |
| Unit testing | 4 pure-helper unit tests in `apps/hesabgar-desktop/src/app.rs` (palette append, card text truncation, highlight color blending, solve error formatting); all other tests are integration or documentation based |
| Integration testing | Present: parse -> AST -> transform -> evaluate/solve flows, Unicode normalization, implicit multiplication, and relations in `tests/symbolic.rs`; finite set literals, normalization, membership, operations, relations, and serialization in `tests/sets.rs`; linear and nonlinear step traces, irrational quadratic formula traces, source spans, cancellation, candidate checks, shared-node links, and verification in `tests/steps.rs`; display rounding in `tests/display.rs`; validation, diagnostics, and scope in `tests/validation.rs`; node-ID overlay in `tests/node_ids.rs`; service requests/diagnostics/contracts in `hesabgar-core/tests/service.rs`; typed solve trace views and corrupted embedded result rejection in `hesabgar-core/tests/trace.rs`; workspace IDs, layout, snapping, versioned load/save, loads rejected on bad schema/invariants, and service-backed previews in `hesabgar-workspace/tests/workspace.rs`; engine-backed solve sessions, step navigation, highlights, animation/reduced-motion equivalence, errors, focus, and highlight segmentation in `hesabgar-workspace/tests/solve.rs`; workspace undo/redo, coalescing, limits, and reset in `hesabgar-workspace/tests/history.rs` |
| Property-based testing | 26 proptest tests: 23 in Tusi (rational/interval/BigInt/BigRational/dynamic matrix/error bound/polynomial/derivative plus symbolic parse/print round-trip, implicit multiplication, Persian digits, relation round-trip, token-soup parser safety, identity expansion preservation, partial-radical value preservation, rationalized-radical value preservation, checked factorization preservation, finite set operation laws, and finite set relation agreement), 1 in hesabgar-core for arbitrary service request/response serialization round-trips (64 cases), and 2 in hesabgar-workspace for document round-trips and viewport/zoom-anchor invariants (64 cases each); no solver properties yet |
| Differential testing | Not implemented as tests. `scripts/benchmark_symbolic.py` is a benchmark comparison only and is not run in CI |
| Golden tests | Linear trace, four-step deferred-arithmetic golden sequence for `2*x + 5 = 15`, nonlinear `x^2 = 4` candidate trace, irrational `x^2 = 2` and `x^2 = 8` traces, source-span checks, and serialization round-trip tests exist in `tests/steps.rs`; broader nonlinear golden cases are missing |
| Regression testing | Present for fixed bugs in earlier Tusi releases; regression test `nested_power_identity_is_domain_guarded` added on v0.0.2 for the `(x^2)^(1/2) -> x` defect |
| Fuzz testing | Targets added under `fuzz/` using `cargo-fuzz`; not executed because cargo-fuzz/nightly were unavailable; token-soup parser property test passes |

## 5. Properties currently checked

The property suite verifies, among others:

- rational addition/multiplication commutativity and associativity,
  distributivity, and `a / b * b = a` for nonzero `b`;
- interval add/mul/div/sub enclosure of corner values and midpoints;
- dynamic matrix identity, associativity, transpose involution;
- dynamic vector dot commutativity and add/sub inverse;
- BigInt ring laws and Euclidean division identity with remainder
  magnitude;
- BigRational field laws;
- error-bound containment;
- polynomial ring laws and `a * 1 = a`;
- derivative linearity and product rule;
- symbolic simplification idempotence;
- symbolic expression parse/print/reparse equality and serialization prefix;
- implicit multiplication equivalence with explicit `*`;
- Persian-digit and ASCII expression equivalence;
- relation parse/print/reparse equality across all six relation operators;
- token-soup input safety: accepted expressions round-trip through printing,
  serialization, node-ID mapping, and validation; accepted relations
  round-trip through printing;
- identity expansion preservation: every recognized identity replacement
  expands to the same polynomial as its input for small numeric parameters;
- partial radical value preservation: simplified `sqrt(n)` stays numerically
  equivalent and idempotent for `n` in `1..=400`;
- rationalized-radical value preservation: `sqrt(p/q)`, `1/sqrt(p)`,
  `sqrt(p)*sqrt(q)`, `1/(1 + sqrt(p))`, and `1/(sqrt(p) + sqrt(q))` stay
  numerically equivalent and idempotent for `p`, `q` in `1..=100`;
- checked factorization preservation: for small bivariate degree-two
  polynomials, content times factors equals the original polynomial, the
  factorization expands to the original expression, and `Context::factor`
  matches it.
- finite set operation laws: union commutativity/idempotence, intersection
  commutativity/idempotence, intersection and difference are subsets,
  difference is disjoint from the right operand, and
  `(a \ b) ∪ (a ∩ b) = a`; canonical display/parse round-trips and set
  deserialization round-trip.
- finite set relation agreement: parser-evaluated `⊆`, `⊂`, `⊇`, `=`, `∈`,
  and `∉` match the corresponding `Set` method results.
- service contract round-trips: arbitrary typed requests serialize to
  `hesabgar-service-v1:`, deserialize to equal requests, and re-serialize
  identically; service responses for those requests serialize and
  deserialize to equal responses; the property runs 64 cases.
- workspace document round-trips: arbitrary valid workspaces with 0 to 5
  objects serialize to `hesabgar-workspace-v1:`, deserialize to equal
  workspaces, re-serialize identically, and validate; 64 cases.
- viewport layout invariants: world->screen->world round-trips within
  tolerance and `zoom_at` keeps the anchored world point fixed for random
  pan, zoom, point, anchor, and zoom factors; 64 cases.

Properties are only applied under stated preconditions (for example nonzero
denominator). Further properties for solving correctness remain to be added.

## 6. Known untested or unverified areas

- The v0.0.1 audit defect `(x^2)^(1/2) -> x` is fixed on branch v0.0.2
  and covered by `nested_power_identity_is_domain_guarded`; other nested
  power combinations with negative or unknown bases are intentionally left
  unchanged until domain-aware rules are extended.
- Numeric radical extraction, rationalization, and product combination are
  bounded to rational radicands with numerator and denominator up to
  `1_000_000_000`; for square roots, rationalization requires the remaining
  numerator times denominator to stay within that limit. Conjugate
  rationalization applies only to numeric two-term denominators whose terms
  are rational numbers or rational multiples of positive numeric square
  roots. Odd-root rationalization, symbolic radicand extraction, symbolic
  conjugate denominators, multi-term denominators, and larger radicands are
  not tested or implemented.
- Display precision beyond 100 decimal places is rejected by policy; no
  test covers every value of `decimal_places` from 0 to 100.
- Factorization with non-unit leading coefficient is tested for content
  preservation in `tests/algebra.rs` and the factorization proptest;
  factorization with larger coefficients or irrational factors is not
  tested.
- Repeated-root multiplicity in solving.
- Approximate symbolic error-bound soundness across compositions.
- Chained relations and numeric constant evaluation for `pi` are not
  implemented.
- Semantic validation is conservative (literals and exact scope-assigned
  symbols); it does not fold arbitrary constant expressions or infer
  composite domains. Validator diagnostics have no AST source spans yet,
  and `ParseError` has not migrated to `Diagnostic`.
- Input text has no variable declaration or assignment statement syntax;
  scopes are a Rust API only.
- `NodeIdMap` is state-local; step changed regions use side-qualified IDs.
  `Step::shared_nodes` links unchanged subtrees by side, path, and value,
  and parsed equation sides carry original-byte spans through derived states,
  but moved-node reconciliation and validator-diagnostic spans are not
  implemented yet. Step/result serialization round-trips successful results
  including state spans; non-null `MathError` payloads cannot be deserialized.
- Step traces cover rational linear equations, nonlinear polynomials that
  factor into rational linear factors, repeated roots, and quadratic
  equations with verifiable irrational roots. General irreducible quadratics
  with a linear term (`x^2 + x - 1 = 0`), no-real-solution traces,
  degenerate/identity equations, root-multiplicity reporting, and generalized
  deferred arithmetic beyond numeric binary operations are not implemented or
  tested yet. Cancellation is covered by a pre-cancelled token test; mid-trace
  cancellation is only checked at step boundaries and is not tested with a
  concurrent canceller.
- Identity rules are built-in and support whole-expression and recursive
  rewriting; no custom rule builder or general algebraic search is
  implemented.
- Factorization returns a remaining multivariate or degree-two-or-more
  factor as one factor; reducible multivariate remainders and irreducible
  higher-degree factorization are not implemented or tested.
- Parser fuzz targets exist but have not been executed. Span-attached
  validator diagnostics and further regression cases remain open.
- Sets are limited to finite sets of canonical symbolic expressions. Sets of
  sets, infinite sets, universal set and complement, symmetric difference,
  set-builder notation, and solving over sets are not implemented or tested.
  Set operations return results directly; no set step-trace records are
  tested. Set benchmark comparisons are local single-run timings, not
  cross-platform guarantees.
- Application services cover the documented v0.5.0 requests and the additive
  v0.7.0 typed read-only trace view only. Validator
  diagnostics carry `null` spans because Tusi validation has no spans yet;
  evaluation falls back to approximate evaluation only for
  `MathError::Unsupported`; serialized solve documents are tested for valid
  and malformed service-level responses, while detailed cross-field
  tampering of embedded `tusi-step-v1:` documents is left to Tusi's own
  decoder tests. Goldens and package metadata were not checked by external
  publishing. Full `cargo package` for `hesabgar-workspace` fails while its
  internal `hesabgar-core` dependency is unpublished, so CI checks its
  package file list only.
- Desktop workspace: the GUI was not launched in the headless environment.
  Pointer drag, middle-button pan, wheel zoom, inspector editing, Save/Load
  through the fixed file, panel resizing, fonts/glyphs, and rendering need a
  real desktop check. The pure workspace model, viewport, snapping, file
  format, load validation, previews, typed trace views, solve sessions,
  step navigation, highlights, animation/reduced-motion equivalence, focus,
  workspace undo/redo, and four app helpers are tested headlessly. No
  visual wire interactions, keyboard step shortcuts, accessibility, or
  native file dialogs exist yet. The desktop solve panel target symbol is
  fixed to `x`; solve sessions, animation state, reduced-motion preference,
  undo history, camera, selection, and preview caches are not stored in the
  workspace file.
- Cross-platform/CI execution: local `x86_64-unknown-linux-gnu` checks ran
  with Rust 1.101.0 and `cargo +1.85.0 check --workspace --all-targets
  --locked` passed with Rust 1.85.0. Other operating systems and a desktop
  display session were not run. GitHub Actions workflows were not executed.
  The desktop dependency tree was not checked with `cargo audit`.
- `cargo audit` was not available; no RustSec advisory scan was executed
  locally.

## 7. Test-reporting rule

Report what actually ran. Do not describe a check as passed unless it ran
and returned success. Do not weaken assertions to make a failing check
pass; fix the cause and add a regression test where appropriate.
