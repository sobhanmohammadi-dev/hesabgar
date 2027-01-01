# Testing strategy and current results

- Status: local verification on hesabgar v0.8.0 branch / Tusi 0.4.0 /
  hesabgar-core 0.8.0 / hesabgar-workspace 0.8.0 / hesabgar-desktop 0.8.0
- Date: 2027-01-01
- Environment: Linux 4.19.0-gvisor x86_64, 2 vCPU, 4 GiB RAM,
  rustc 1.101.0, cargo 1.101.0, and rustc 1.85.0 for the MSRV check

## 1. Quality workflow

From the repository root:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --locked
cargo build --workspace --examples --benches --locked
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
| Tests | `cargo test --workspace --locked` | pass: 156 Tusi + 14 core + 23 workspace + 10 desktop workflow integration tests, 5 desktop unit tests, and 159 doc tests; 0 failed |
| Examples | `cargo build --workspace --examples --benches --locked` | pass in completion gate |
| Documentation | `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features` | pass in completion gate |
| MSRV | `cargo +1.85.0 check --workspace --all-targets --locked` | pass in completion gate with Rust 1.85.0 |
| Version policy | `bash crates/tusi/scripts/check-version.sh` | pass: tusi 0.4.0, hesabgar-core 0.8.0, hesabgar-workspace 0.8.0, hesabgar-desktop 0.8.0 < 1.0.0 |
| Package | full `cargo package --no-verify` for `crates/tusi` and `crates/hesabgar-core`; `cargo package --no-verify --list` for `crates/hesabgar-workspace` | checked in completion gate; workspace full packaging waits for published internal dependency; desktop is `publish = false` |
| Benchmarks | not re-run for v0.8.0; no benchmark changes; v0.4.0 `sets` output remains at `docs/engineering/benchmarks/v0.4.0-local.txt` | not measured this milestone |
| GUI launch | not run; cloud environment is headless | unverified; headless egui frames and controller workflows tested |

## 3. Current test inventory

Tusi integration tests (`crates/tusi/tests/`):

| File | Count | Covers |
| --- | ---: | --- |
| `about_tusi.rs` | 4 | biography content and stability |
| `algebra.rs` | 6 | identities, recursive rewrite, factorization |
| `backend.rs` | 4 | CPU backend operations and mismatch errors |
| `bignum.rs` | 16 | BigInt/BigRational arithmetic, parsing, limits |
| `display.rs` | 4 | display policy, rounding, exact/approx formatting |
| `dynamic_linear.rs` | 6 | DVector/DMatrix operations and shape errors |
| `foundation.rs` | 6 | trait laws and error messages |
| `linear.rs` | 10 | static vector/matrix operations |
| `node_ids.rs` | 3 | deterministic node IDs, paths, lookups |
| `number.rs` | 12 | rational/complex arithmetic, overflow, errors |
| `numeric.rs` | 13 | float, interval, precision, error bounds |
| `properties.rs` | 23 | proptest properties for numeric, symbolic, set, and algebra laws |
| `sets.rs` | 9 | finite sets, relations, serialization, errors, limits |
| `steps.rs` | 13 | linear/nonlinear/repeated-root/irrational solve traces, serialization, requests, cancellation |
| `symbolic.rs` | 21 | parser, normalization, eval, roots, radicals, calculus, solving |
| `trace_coverage.rs` | 2 | public `simplify_once` pass/stability and broader linear/nonlinear/repeated/irrational solve trace fields with serialization round-trips |
| `validation.rs` | 4 | diagnostics, scope, conflict policy |

hesabgar-core integration tests (`crates/hesabgar-core/tests/`):

| File | Count | Covers |
| --- | ---: | --- |
| `service.rs` | 8 | requests, operations, diagnostics, contracts, serialized execution |
| `contract_properties.rs` | 1 property test (64 cases) | request/response serialization round-trips |
| `trace.rs` | 2 | typed solve trace views and corrupted embedded document rejection |
| `expression_trace.rs` | 3 | `trace_expression` steps, normalization/simplification, stable input, canonical result, diagnostics, parse errors |

hesabgar-workspace integration tests (`crates/hesabgar-workspace/tests/`):

| File | Count | Covers |
| --- | ---: | --- |
| `workspace.rs` | 7 | IDs, z-order, bounds, viewport, snapping, serialization, previews |
| `workspace_properties.rs` | 2 property tests (64 cases each) | document round-trip and viewport/zoom invariants |
| `solve.rs` | 6 | solve sessions, highlights, animation/reduced motion, errors, nonlinear traces, focus |
| `history.rs` | 3 | undo/redo, coalescing, limits, reset, redo clearing |
| `v08.rs` | 5 | `ExpressionSession` navigation/highlights/errors, wires validation/cleanup/round-trip, auto layout, legacy workspace loading, `WorkspaceSession` round-trip/validation |

Desktop tests (`apps/hesabgar-desktop/`):

- `src/app.rs`: 5 unit tests for palette token append, card truncation,
  highlight blending, solve error formatting/guidance, and expression error
  guidance.
- `tests/workflows.rs`: 10 headless workflow tests covering solve stepping,
  expression steps, undo/redo, dragging, save/load and session restore,
  invalid/oversized files, symbol selector and guidance, copy/export/insert
  result, examples/wires/layout, shortcut/accessibility/motion, and real
  headless egui frames in English and Persian.

Doc tests: 159 (157 Tusi + 1 core + 1 workspace). Total integration tests:
156 Tusi + 14 core + 23 workspace + 10 desktop workflow = 203; plus 5 desktop
unit tests and 159 doc tests.

Other:

- 5 Tusi examples and one desktop binary.
- Fuzz targets exist under `fuzz/` for expression parsing, relation parsing,
  and deserialization, but they are excluded from the workspace and were not
  executed because `cargo-fuzz` and nightly were unavailable.
- No differential test harness and no real-display GUI interaction test.

## 4. Coverage against verification methods

| Method | Current state |
| --- | --- |
| Unit testing | 5 pure UI/helper tests in `apps/hesabgar-desktop/src/app.rs`; all other tests are integration, property, or documentation tests |
| Integration testing | Tusi parser/symbolic/sets/steps/trace coverage; core service/trace/expression trace; workspace document/viewport/solve/expression/wires/session/history; desktop headless controller workflows including headless egui frames in both languages |
| Property-based testing | 26 proptest tests: 23 Tusi, 1 core request/response serialization (64 cases), 2 workspace document/viewport invariants (64 cases each); no solver property tests yet |
| Differential testing | Not implemented as tests; benchmark comparison script only |
| Golden tests | Four-step deferred arithmetic `2*x + 5 = 15`, nonlinear/repeated/irrational solve traces, expression normalization/simplification traces, and serialization round-trips; broader nonlinear golden cases are still missing |
| Regression testing | Present for fixed bugs in earlier Tusi releases, including the v0.0.2 nested-power guard |
| Fuzz testing | Targets exist under `fuzz/`; not executed because cargo-fuzz/nightly were unavailable; token-soup parser property test passes |

## 5. Properties currently checked

The property suite verifies, among others:

- rational/interval/matrix/vector/BigInt/BigRational/error-bound laws;
- polynomial ring laws, derivative linearity/product rule, and symbolic
  simplification idempotence;
- expression parse/print/reparse equality, serialization prefix, implicit
  multiplication equivalence, Persian-digit equivalence, relation round-trip,
  and token-soup parser safety;
- identity expansion preservation, partial-radical value preservation,
  rationalized-radical value preservation, and checked factorization
  preservation;
- finite set operation laws and set relation agreement;
- service request/response serialization round-trips (64 cases);
- workspace document round-trips and viewport/zoom-anchor invariants (64 cases
  each).

Properties apply only under stated preconditions. Further properties for
solving correctness remain to be added.

## 6. Known untested or unverified areas

- The v0.8.0 GUI was not launched in a real display session. Headless egui
  frames verify shape generation in English and Persian, not pixel layout,
  OpenGL output, pointer/wheel input, fonts, or Persian shaping/bidi.
  `apps/hesabgar-desktop/scripts/smoke-real-display.sh` is a manual desktop
  check and was not run headlessly.
- Desktop file dialogs are still absent (fixed default paths); AccessKit is
  compiled in and an accessibility summary exists, but no real screen-reader
  session was run.
- Undo history remains in memory and is not stored in the session sidecar.
  Deferred-arithmetic highlights fall back to the changed side when canonical
  target text is absent from display.
- Tusi solver trace scope remains limited as documented in `STEP_API.md`;
  general irreducible quadratics with a linear term, no-real-solution traces,
  degeneration, root multiplicity, and moved-node identity remain open.
  Mid-trace concurrent cancellation is not tested.
- Semantic validation and diagnostics gaps remain: validator spans are
  unavailable, `ParseError` has not migrated to `Diagnostic`, and input has no
  declaration/assignment syntax.
- Radical simplification/factorization limits, set limits, and parser fuzz
  targets remain as documented in earlier milestones.
- `cargo audit` was not available; no RustSec advisory scan was executed
  locally. Other operating systems and GitHub Actions were not run.

## 7. Test-reporting rule

Report what actually ran. Do not describe a check as passed unless it ran
and returned success. Do not weaken assertions to make a failing check
pass; fix the cause and add a regression test where appropriate.
