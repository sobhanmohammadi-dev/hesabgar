# hesabgar

hesabgar is an interactive mathematical assistant. Its mathematical core is
the [Tusi](crates/tusi/README.md) library, a pure-Rust library for exact
and approximate arithmetic and symbolic computation.

## Current status

- Project milestone: **v0.8.0 complete** on branch `v0.8.0` — testable
  desktop workflows, expression step-by-step, Persian UI, wires/layout,
  session persistence, and accessibility (`v0.0.2` through `v0.7.0` are
  complete on their branches).
- Crates and app: **tusi 0.4.0** mathematical library, **hesabgar-core 0.8.0**
  application services with solve and expression trace views,
  **hesabgar-workspace 0.8.0** visual workspace model with headless solve/
  expression sessions, wires, session state, and history, and
  **hesabgar-desktop 0.8.0** desktop shell with a headless controller, English/
  Persian UI, guided examples, and full workflow tests.
- The desktop shell now integrates engine-backed step solving and expression
  simplification, highlighting, animation, reduced motion, viewport focus,
  undo/redo, wires, auto layout, safe file/session persistence, keyboard
  shortcuts, AccessKit, and result copy/export/insert. Its GUI was exercised
  with headless egui frames but not visually inspected in a real display.
- The project stays in the `0.x.y` series. Versions at or above `1.0.0` are
  not allowed by the version policy.
- Tusi is not published to crates.io. Do not add a registry dependency for
  it yet.

## Workspace layout

```text
.
├── Cargo.toml                 virtual workspace
├── Cargo.lock                 workspace lockfile
├── .cargo/config.toml         MSRV-aware dependency resolver policy
├── .github/                   CI, security, issue and PR templates
├── docs/adr/                  workspace architecture decision records
├── docs/engineering/          audit, architecture, semantics, grammar,
│                              service API, step API, desktop workspace,
│                              interactive solving, testing, benchmarks,
│                              roadmap, feature matrix
├── crates/tusi/               mathematical library (version 0.4.0)
│   ├── src/
│   ├── tests/
│   ├── benches/
│   ├── examples/
│   ├── docs/                  Tusi design docs, ADRs, release notes
│   └── archives/              earlier benchmark and release archives
├── crates/hesabgar-core/      application services (version 0.8.0)
│   ├── src/
│   └── tests/
├── crates/hesabgar-workspace/ visual document, solving, history (version 0.8.0)
│   ├── src/
│   └── tests/
└── apps/hesabgar-desktop/     egui/eframe desktop shell (version 0.8.0)
    ├── assets/fonts/          bundled Vazirmatn Persian font and license
    ├── scripts/               manual real-display smoke script
    ├── src/
    └── tests/
```

## Build and check

Rust 1.85 or newer is required (edition 2024). From the repository root:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo build --workspace --examples --benches
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features
bash crates/tusi/scripts/check-version.sh
cargo +1.85.0 check --workspace --all-targets --locked
```

Tusi has no runtime dependencies. Its dev-dependencies are pinned test and
benchmark tools (`proptest`, `num-rational`, `nalgebra`). `hesabgar-core`
depends only on `tusi` at runtime, and `hesabgar-workspace` depends only on
`hesabgar-core` at runtime. Both forbid `unsafe`. Only
`apps/hesabgar-desktop` uses GUI crates (`egui`/`eframe` 0.32.3).
`.cargo/config.toml` keeps transitive dependencies compatible with Rust
1.85.

## Current mathematical scope

Implemented and tested:

- exact `BigInt`, `Rational`, `BigRational`, numeric `Complex<Rational>`;
- checked finite `Float`, outward-rounded `Interval`, `PrecisionPolicy`,
  `ErrorBound`, and display `DisplayPolicy`/`RoundingMode` with exact and
  approximate result marking;
- static and dynamic vectors and matrices, CPU backend trait layer;
- canonical symbolic expressions, bounded parser, assumptions, exact and
  approximate evaluation, guarded simplification, sparse polynomial
  algebra, univariate GCD/rational roots/partial factorization,
  differentiation, basic integration, finite/infinite rational limits,
  polynomial/rational equations over the reals, and exact linear systems;
- general real nth roots (`root(radicand, index)` and `cbrt`) with domain
  rules, and exact or bounded-approximate rational-exponent evaluation;
- parser input normalization (Unicode symbols, Persian/Arabic digits,
  superscripts, `√`, `π` as symbol `pi` with no built-in numeric
  approximation), implicit multiplication, and relation/equation parsing
  with `Context::parse_relation` and `Context::parse_equation`;
- variable scope API (`Scope`) with declarations, assumptions, validated
  assignments, and conflict checks; semantic validation through
  `Context::validate*` returning structured `Diagnostic` codes, severity,
  optional spans, and suggestions; parser property tests;
- state-local AST node identity through `Expr::node_ids()`, `NodeId`, and
  `NodeIdMap`, with deterministic pre-order IDs and child-path lookup;
- reusable algebraic identity rules for square/cube sums and differences,
  difference of squares, and sum/difference of cubes in expand and factor
  directions, with whole-expression and recursive bottom-up application;
  checked polynomial factorization with leading-coefficient content,
  rational linear factors, and multivariate common monomials, plus
  `Context::factor`; partial numeric radical extraction (`sqrt(8) ->
  2*sqrt(2)`), bounded square-root rationalization (`sqrt(2/3) ->
  1/3*sqrt(6)`, `1/sqrt(2) -> 1/2*sqrt(2)`), square-root product
  combination (`sqrt(2)*sqrt(3) -> sqrt(6)`), and numeric conjugate
  rationalization (`1/(1 + sqrt(2)) -> -1 + sqrt(2)`) for rational
  radicands up to `  1_000_000_000`; the `v0.3.0` slices add the step data
  model, a deterministic linear solving trace through
  `Context::solve_with_steps`, side-qualified changed-region node IDs,
  deferred-arithmetic display state with the four-step golden trace,
  nonlinear candidate traces (rational factors and verifiable irrational
  quadratic roots), repeated-root candidates, parsed side source spans,
  cross-step shared-node links, versioned step/result serialization, and
  solve requests with explanation levels and cancellation;
- finite sets in `tusi::Set` / `tusi::set`: canonical expression elements,
  duplicate removal, set literals via `Context::parse_set`, `{}`/`∅` empty
  set, equality, `cardinality`/`len`, membership `contains`, union,
  intersection, difference, subset/proper subset/superset methods,
  `Context::evaluate_set_relation` for `∈`, `∉`, `=`, `!=`, `⊆`, `⊂`, `⊇`,
  `⊃`, and `tusi-set-v1:` serialization;
- application services in `hesabgar-core` 0.8.0: one typed
  `ServiceRequest`/`ServiceResponse` model for evaluation, expression
  operations, equation solving with serialized transformation documents,
  finite sets, and set relations; Tusi diagnostics mapped into serializable
  `ServiceDiagnostic`; stable error kinds; strict versioned
  `hesabgar-service-v1:` JSON contracts; `Service::execute_serialized` for
  safe serialized execution; additive typed read-only solve trace views
  through `SolveOutput::trace()` (display/canonical states, changed node IDs,
  target texts, source spans, operations, rules, explanations, conditions,
  verification) decoded from the embedded result document through public
  Tusi API (see [SERVICE_API.md](docs/engineering/SERVICE_API.md));
- desktop workspace and workflows in `hesabgar-workspace` 0.8.0 and
  `apps/hesabgar-desktop` 0.8.0: stable object IDs and z-order, expression/
  equation/set/note cards, grid snapping, viewport pan/zoom and focus,
  expression composition palette, inspector validation previews, strict
  versioned `hesabgar-workspace-v1:` save/load with optional wires and
  validation on load, engine-backed `SolveSession` and `ExpressionSession`
  step navigation with exact display states and highlighted changed regions,
  presentation-only `StepAnimation` with reduced-motion support,
  `WorkspaceHistory` snapshot undo/redo, guided examples, wire add/remove and
  auto layout, safe atomic workspace/session/export writes with size limits,
  `hesabgar-session-v1:` sidecar restore, symbol selector and localized error
  guidance, result copy/copy-steps/export/insert actions, keyboard shortcuts,
  AccessKit plus accessibility summary, automatic reduced motion, and
  English/Persian UI with bundled Vazirmatn font. The desktop logic is a
  headless `DesktopController` covered by 10 workflow tests plus 5 unit tests
  (see [V08_APPLICATION_WORKFLOWS.md](docs/engineering/V08_APPLICATION_WORKFLOWS.md),
  [DESKTOP_WORKSPACE.md](docs/engineering/DESKTOP_WORKSPACE.md),
  [INTERACTIVE_SOLVING.md](docs/engineering/INTERACTIVE_SOLVING.md), and
  [ADR-0011](docs/adr/0011-desktop-framework-egui-eframe.md)).

Not implemented yet (see [feature matrix](docs/engineering/FEATURE_MATRIX.md)):

- infinite sets, sets of sets, universal/complement operations, symmetric
  difference, set-builder notation, and equation solving over sets;
- complete type/operand validation, AST spans on validator diagnostics, and
  migration of `ParseError` to the structured diagnostic model;
- variable declarations/assignments as input-text statements (scope is a
  Rust API only);
- moved-node cross-step identity for the step API;
- execution of the `cargo-fuzz` parser targets (targets exist under `fuzz/`
  but were not run in this offline session);
- general symbolic radical simplification beyond numeric rational
  perfect-power extraction, bounded square-root rationalization and product
  combination (odd-root rationalization, symbolic conjugate denominators,
  and multi-term denominators are missing); full multivariate or
  higher-degree irreducible factorization; custom identity rules;
- complete step-by-step transformation API beyond the v0.3.0 scope (linear,
  rational-factor, repeated-root, and verifiable irrational quadratic traces,
  parsed source spans, deferred arithmetic display, serialization, solve
  requests with cancellation, and unchanged-subtree shared nodes exist;
  moved-node identity, irreducible quadratics with a linear term, and
  no-real-solution traces are missing);
- native file dialogs, full bidi/Arabic-script shaping in egui, real-display
  visual verification, real screen-reader verification, general moved-node
  identity, and mid-trace concurrent cancellation;
  the desktop GUI was only exercised through headless egui frames, not a real
  window. Solve highlights fall back to the whole changed side when canonical
  after-state text is absent from a deferred display; service validator
  diagnostics have no source spans yet because Tusi validation does not
  attach them, and exact evaluation falls back to approximate evaluation
  only for unsupported exact operations.

The v0.0.1 audit defect `(x^2)^(1/2) -> x` is fixed on branch `v0.0.2`
with regression tests. See
[REPOSITORY_AUDIT.md](docs/engineering/REPOSITORY_AUDIT.md) and
[MATHEMATICAL_SEMANTICS.md](docs/engineering/MATHEMATICAL_SEMANTICS.md).

## Documentation

- [Repository audit](docs/engineering/REPOSITORY_AUDIT.md)
- [Architecture](docs/engineering/ARCHITECTURE.md)
- [Mathematical semantics](docs/engineering/MATHEMATICAL_SEMANTICS.md)
- [Input grammar](docs/engineering/INPUT_GRAMMAR.md)
- [Step API specification](docs/engineering/STEP_API.md)
- [Application service API](docs/engineering/SERVICE_API.md)
- [Desktop workspace and interactive solving](docs/engineering/DESKTOP_WORKSPACE.md)
- [Interactive solving, highlighting, animation, focus, and history](docs/engineering/INTERACTIVE_SOLVING.md)
- [v0.8.0 application workflows, expression steps, and Persian UI](docs/engineering/V08_APPLICATION_WORKFLOWS.md)
- [ADR-0011: Desktop framework](docs/adr/0011-desktop-framework-egui-eframe.md)
- [Testing](docs/engineering/TESTING.md)
- [Benchmarks](docs/engineering/BENCHMARKS.md)
- [Roadmap](docs/engineering/ROADMAP.md)
- [Feature matrix](docs/engineering/FEATURE_MATRIX.md)
- [Changelog](CHANGELOG.md)
- [Tusi README](crates/tusi/README.md)
- [hesabgar-core README](crates/hesabgar-core/README.md)
- [hesabgar-core changelog](crates/hesabgar-core/CHANGELOG.md)
- [hesabgar-workspace README](crates/hesabgar-workspace/README.md)
- [hesabgar-workspace changelog](crates/hesabgar-workspace/CHANGELOG.md)
- [hesabgar-desktop README](apps/hesabgar-desktop/README.md)
- [hesabgar-desktop changelog](apps/hesabgar-desktop/CHANGELOG.md)

## Versioning and branches

Pre-1.0 development follows `v0.0.x` for fixes and small packaging changes
and `v0.x.0` for milestones. Create the next version branch only after the
previous milestone passes its completion gate. Do not create a `1.0.0`
branch or tag.

## License

The repository root is licensed under Apache-2.0 (see `LICENSE`). The Tusi
crate is dual licensed `MIT OR Apache-2.0` (see
`crates/tusi/LICENSE-MIT` and `crates/tusi/LICENSE-APACHE`). License
consistency is recorded as technical debt in the audit.
