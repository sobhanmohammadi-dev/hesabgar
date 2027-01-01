# Architecture

- Status: current state for v0.8.0 branch, with planned boundaries marked
- Date: 2027-01-01
- Scope: hesabgar workspace, Tusi, service and workspace crates, and desktop app

## 1. Product boundary

hesabgar is an interactive mathematical assistant. Its mathematical core is
the `tusi` crate. The core must stay independent of desktop, mobile, web,
graphics, and operating-system APIs. Tusi has no runtime dependencies and
forbids `unsafe` code.

Current workspace:

```text
hesabgar/
├── Cargo.toml                  virtual workspace, resolver 2
├── Cargo.lock                  workspace lockfile
├── .cargo/config.toml          MSRV-aware dependency resolver policy
├── .github/                    CI, security, issue and PR templates
├── docs/adr/                   workspace-level architecture decisions
├── docs/engineering/           project engineering documents
├── fuzz/                       cargo-fuzz targets (excluded from workspace)
├── crates/tusi/                mathematical library (version 0.4.0)
├── crates/hesabgar-core/       application services and contracts (0.8.0)
├── crates/hesabgar-workspace/  visual workspace model, wires, sessions (0.8.0)
└── apps/hesabgar-desktop/      egui/eframe desktop shell and headless controller (0.8.0)
```

The workspace root is a virtual workspace and has no package version. Tusi
keeps its own crate version (`0.4.0`), and `hesabgar-core`,
`hesabgar-workspace`, and `hesabgar-desktop` are at `0.8.0`. The hesabgar
project milestone is `v0.8.0`. All crates stay in the `0.x.y` series;
versions at or above `1.0.0` are forbidden by the version policy.

## 2. Current Tusi architecture (implemented)

```text
tusi (lib.rs public façade)
├── biography              about_tusi()
├── error                  MathError
├── foundation             Zero, One, additive/multiplicative traits,
│                          Ring, Field, ExactScalar, ApproximateScalar
├── number                 Rational, Complex<T>, BigInt, BigRational
├── numeric                Float, Interval, PrecisionPolicy, ErrorBound,
│                          DisplayPolicy, RoundingMode, FormattedNumber
├── linear                 Vector, Matrix, DVector, DMatrix
├── backend                CpuBackend<T>, ScalarBackend
├── set                    Set (finite canonical sets of Expr), serialization
└── symbolic
    ├── expr               Expr (including Root), Symbol, SymbolAssumptions, Function
    ├── parse              Unicode normalization, tokenizer, bounded parser,
    │                      Relation/Equation and finite Set parsing/relations
    ├── diagnostics        Diagnostic, DiagnosticCode, DiagnosticSeverity, Span
    ├── scope              Scope, VariableDeclaration, assumption checks
    ├── validate           standalone expression/relation/equation checks
    ├── identities         IdentityRule, IdentityId, identity matching
    ├── node_id            NodeId, NodeIdMap, deterministic overlay traversal
    ├── eval               Value, Assignment, exact/approximate evaluation
    ├── simplify           guarded canonical rewriting
    ├── poly               sparse multivariate Polynomial over BigRational,
    │                      Factorization with content and verification
    ├── calculus           differentiate, integrate, substitute, limits
    └── solve              Equation, SolutionSet, linear systems
```

Dependency rules in the current implementation:

1. Tusi depends on the Rust standard library only. No UI, OS, or third-party
   runtime dependency is imported into any module.
2. `error` and `foundation` are the lowest layers. `number`, `numeric`,
   `linear`, `backend`, `set`, and `symbolic` depend downward; `set` uses
   `symbolic::Expr` for canonical elements, and `symbolic::parse` uses `set`
   for literal parsing; there are no runtime or module-initialization cycles.
3. Exact and approximate arithmetic are separate concepts. `ExactScalar`
   and `ApproximateScalar` are distinct markers; `f64` does not implement
   `Field`.
4. Symbolic expressions are canonical and their internal variants are
   private. Public constructors and the parser preserve invariants.
5. Fallible operations return `Result<T, MathError>`; parsing returns
   `Result<Expr, ParseError>` with position information.
6. Resource limits are passed through `Context`/`Limits` for parse,
   expansion, and simplification work.

## 3. Public API principles

- Public modules are re-exported at the crate root where they are part of
  the main API, including `DisplayPolicy`, `RoundingMode`, and
  `FormattedNumber`.
- Symbolic types are re-exported from `tusi::symbolic` and, for the main
  types, from the crate root.
- Expression serialization is versioned with `tusi-expr-v1:`.
- Internal implementation modules (`symbolic::parse`, `diagnostics`,
  `scope`, `validate`, `eval`, `simplify`, `poly`, `calculus`, `solve`,
  `expr`) are private; public types are re-exported at `tusi::symbolic`.
- The public validation/scope API is `Context::validate`,
  `validate_with_scope`, `validate_relation`, `validate_equation`, `Scope`,
  `VariableDeclaration`, `Diagnostic`, `DiagnosticCode`,
  `DiagnosticSeverity`, and `Span`. Node identity uses `Expr::node_ids()`,
  `NodeId`, and `NodeIdMap` as a separate state-local overlay. Algebra rules
  use `IdentityId`, `IdentityDirection`, `IdentityRule`, `IdentityMatch`,
  `Factorization`, `Polynomial::factor_with_content`, and `Context::factor`.
- No API in Tusi accepts a window, canvas, or UI event type.

## 4. Service, workspace, and desktop layers

The dependency flow is strictly one-way: `tusi` -> `hesabgar-core` ->
`hesabgar-workspace` -> `apps/hesabgar-desktop` (the desktop app also calls
`hesabgar-core` directly). Only the desktop app depends on GUI crates.

The v0.5.0 service boundary is implemented in `crates/hesabgar-core`
(version 0.7.0 added additive typed solve trace views; 0.8.0 adds
`Service::trace_expression` expression traces):

```text
frontend or future desktop app
        |  ServiceRequest (typed or hesabgar-service-v1: JSON)
        v
hesabgar-core Service
        |  public Tusi API only
        v
tusi Context / Expr / SolveRequest / Set / validate
        |
        v
ServiceResponse { outcome: ServiceResult | ServiceError, diagnostics }
        |  embedded tusi-expr-v1:, tusi-set-v1:, tusi-step-v1: documents
        v
frontend or serialized hesabgar-service-v1: response
```

`hesabgar-core` depends only on `tusi`, owns no mathematical rules, maps Tusi
validation diagnostics to serializable `ServiceDiagnostic` values, and
encodes/decode requests and responses with a strict versioned JSON contract.
`SolveOutput::trace()` (v0.7.0) returns typed read-only trace views by
decoding the embedded `tusi-step-v1:` result document through the public
Tusi decoder; `Service::trace_expression` (v0.8.0) returns expression
simplification steps over public Tusi `Context::simplify_once`. Both leave
the service JSON contract unchanged. See `SERVICE_API.md` for fields, error
mapping, and guarantees.

The v0.6.0 visual layer is extended by the v0.7.0 interactive layer and
v0.8.0 application workflows outside the engine:

- `hesabgar-workspace` 0.8.0 stores the visual document (`Workspace`,
  `WorkspaceObject`, stable `ObjectId`, kinds, titles, text content, world
  positions, card sizes, z-order, optional `Wire` records), viewport
  transforms (including `Viewport::focus_rect`), grid snapping,
  `auto_layout`, structural validation, legacy-compatible
  `hesabgar-workspace-v1:` file format, and service-backed `ObjectPreview`
  validation. It also owns headless presentation state: `SolveSession` and
  `ExpressionSession` (engine trace, step navigation, display highlights),
  `StepAnimation` (presentation-only progress and reduced-motion behavior),
  `TextHighlight` and `highlight_segments`, `WorkspaceSession` sidecar
  (`hesabgar-session-v1:` viewport, selection, language, motion, symbol, and
  step indices), and `WorkspaceHistory` (snapshot undo/redo with coalescing).
  It has no AST type and no UI/OS dependency.
- `apps/hesabgar-desktop` 0.8.0 is a library plus `egui`/`eframe` 0.32.3 shell
  (ADR-0011). `DesktopController` owns all logic headlessly; `app.rs` renders
  toolbar (language selector, Undo/Redo, Reduce motion), toolbox/examples/
  wires/layout, palette, grid canvas, solve/expression inspector, and status
  bar, forwards keyboard shortcuts, and calls only portable public APIs.
  AccessKit is enabled through eframe; English/Persian strings and the
  bundled Vazirmatn font are confined to the desktop crate. See
  `V08_APPLICATION_WORKFLOWS.md` for controller workflows, tests, and limits.
- See `DESKTOP_WORKSPACE.md` for the model, layout formulas, window layout,
  file schema, and interaction rules; see `INTERACTIVE_SOLVING.md` for the
  trace view, solve session, highlighting, animation, focus, and undo/redo
  contract.

The engine stays a pure Rust component. New mathematical functionality should
be added to Tusi while it fits the existing math-core boundary, and moved to
a new crate only when a real boundary appears (see
`crates/tusi/docs/adr/0002`).

Planned pipeline for hesabgar:

```text
user input / visual workspace document
        |
        v
normalization -> lexer -> parser -> AST (canonical Expr / SetExpr / Equation)
        |
        v
semantic and domain validation (structured diagnostics)
        |
        v
operations:
  evaluate  |  simplify  |  expand  |  factor  |  solve  |  set operations
        |
        v
transformation trace / steps (before, changed node IDs/spans, rule,
after, explanation, conditions, verification)
        |
        v
serializable result shared by desktop, mobile, or web frontend
        |
        v
presentation layer decides layout, camera, highlight, and animation timing
```

Planned responsibility boundaries:

| Layer | Responsibility | Planned crate/module |
| --- | --- | --- |
| Number semantics | exact integers/rationals, decimals, radicals, approximate values, display formatting | `tusi::number`, `tusi::numeric`, later formatting module |
| Syntax | tokens, grammar, AST, canonical printing, serialization | `tusi::symbolic` (expanded) |
| Validation | syntax + semantic + domain diagnostics with spans | `tusi::symbolic` validation module or `tusi::input` |
| Algebra | simplification, identities, expansion, factorization | `tusi::symbolic::poly`, `simplify`, new rules module |
| Solving and tracing | equation solving, candidate verification, step generation with stable node IDs | new `tusi::solve`/`tusi::steps` modules |
| Sets | finite set model and operations | implemented in `tusi::set` (`Set`) |
| Application services | request/response model, orchestration, diagnostics, versioned contracts, typed solve and expression trace views | implemented in `crates/hesabgar-core` 0.8.0 |
| Desktop workspace | visual document, wires, auto layout, toolbox, examples, canvas, input handling, solve/expression presentation, animation, focus, history, session sidecar, i18n, accessibility, headless controller | implemented in `crates/hesabgar-workspace` 0.8.0 and `apps/hesabgar-desktop` 0.8.0; real-display visual check, native dialogs, and full Persian shaping remain for later work |

Decisions recorded for this milestone:

- Desktop framework selected in ADR-0011: `egui`/`eframe` 0.32.3 with the
  glow renderer, confined to `apps/hesabgar-desktop`; portable crates keep
  zero GUI/OS dependencies.
- Keep the visual workspace document separate from the mathematical AST.
  The document model will reference AST nodes by stable IDs and will have
  its own versioned serialization.
- The engine reports changed AST node identifiers, target texts, and spans;
  it does not compute screen coordinates or animation timing.
- Animation is presentation state only (v0.7.0). Step navigation changes the
  logical step once engine state is available, while `StepAnimation`
  controls only visual transition progress. Reduced motion cancels and skips
  transitions without changing displays, highlights, or explanations.
- Undo/redo history snapshots the workspace document only. Viewport camera,
  selection, solve sessions, and animation state are not workspace edits.
- Keep mathematical rules in Tusi; `hesabgar-core` is an application boundary
  that calls only public Tusi APIs and adds no runtime dependency to Tusi.

## 5. Data and serialization boundaries

Implemented:

- `Expr::serialize()` emits `tusi-expr-v1:<canonical text>`;
  `Context::deserialize` requires and validates the prefix.
- `Set::serialize()` emits `tusi-set-v1:<canonical set text>`;
  `Context::deserialize_set` requires and validates the prefix.
- `hesabgar-core` serializes service requests and responses with the strict
  `hesabgar-service-v1:` JSON contract; responses embed Tusi's
  `tusi-expr-v1:`, `tusi-set-v1:`, and `tusi-step-v1:` documents.
- `hesabgar-workspace` serializes visual documents with the strict
  `hesabgar-workspace-v1:` JSON contract and validates schema and structural
  invariants on load. Wires are an optional `"wires"` field, so legacy
  documents still load. Math content is validated through service previews,
  not stored as AST. A separate `hesabgar-session-v1:` sidecar stores
  viewport, selection, language, motion preference, solve symbol, and step
  indices; undo history stays in memory.
- `hesabgar-core` exposes typed read-only solve trace views by decoding the
  embedded `tusi-step-v1:` result document and expression traces through
  `Service::trace_expression`; no new serialized format is added in v0.7.0 or
  v0.8.0.
- `Expr` and related types derive `Clone`, `Debug`, `PartialEq`, `Eq`,
  `Hash`, and `Ord` as appropriate; they are not wired to a serialization
  crate yet because Tusi has no runtime dependencies.
- `Equation`, `SolutionSet`, `LinearSystemSolution`, `Value`, `Assignment`,
  `ParseError`, `Limits`, `Scope`, `VariableDeclaration`, `Diagnostic`,
  `Span`, `NodeId`, `NodeIdMap`, `IdentityRule`, `IdentityMatch`, and
  `Factorization` are public Rust data types.

Implemented in v0.8.0: connection wires, automatic grid layout, keyboard
shortcuts, session sidecar persistence, guided examples, result actions,
localized English/Persian UI, AccessKit, and headless workflow tests. Planned:
real-display verification, native dialogs, full bidi/shaping, real
screen-reader checks, and pre-release hardening (v0.9.0). Never trust imported
documents without validation.

## 6. Cross-platform policy

- Tusi uses only portable Rust and standard library operations. There are
  no OS-specific APIs, no file-system or network access, and no unsafe
  code in the crate. `hesabgar-core` and `hesabgar-workspace` preserve the
  no-UI/no-OS boundary.
- The desktop app is the only crate with GUI dependencies (`egui`/`eframe`)
  and local file I/O. Future platform integrations (Android/iOS/WebAssembly)
  must use adapter layers around the same public APIs.
- No global mutable state: `Context` is explicit and passed by the caller.
- The numeric layer is deterministic; `Float` is finite IEEE 754 binary64
  with checked operations, and `Interval` widening is deterministic.

## 7. Current gaps relevant to architecture

See `FEATURE_MATRIX.md` and `REPOSITORY_AUDIT.md` for details. The main
architectural gaps are:

- step traces and unchanged-subtree cross-step links exist, but moved-node
  reconciliation is missing; `NodeIdMap` remains state-local; finite sets
  exist, but infinite sets and sets of sets are missing;
- validation is conservative and returned diagnostics have no AST spans;
  `ParseError` still uses its own syntax/limit model instead of
  `Diagnostic`;
- relations, equations, and finite sets parse through dedicated APIs;
  `Context::parse` remains expression-only;
- `Scope` exists as a Rust API, but input text has no declaration or
  assignment statements;
- parser fuzz targets exist under `fuzz/` but were not executed yet;
- the v0.6.0 desktop foundation, v0.7.0 interactive solve layer, and v0.8.0
  controller/expression/i18n/wires/session workflows exist and are tested
  headlessly, including real egui frames in English and Persian, but the
  window was not visually checked in a real display; egui lacks full
  Arabic-script shaping/bidi; native file dialogs and real screen-reader
  end-to-end checks are still missing;
- radical simplification extracts numeric rational perfect-power factors,
  rationalizes numeric square-root denominators and numeric two-term
  square-root conjugates, and combines numeric square-root products within
  `1_000_000_000` bounds; odd-root rationalization, symbolic conjugate
  denominators, and general symbolic radical extraction are not implemented;
  display precision and rounding are
  provided by `DisplayPolicy`, and the v0.0.1 exponent simplification defect
  is fixed on branch `v0.0.2`;
- identity rules are built-in whole-expression/recursive rules without a
  custom rule builder, and partial factorization extracts leading-coefficient
  content, rational linear/x factors, and multivariate common monomial
  factors; a remaining reducible multivariate or higher-degree factor stays
  whole.
