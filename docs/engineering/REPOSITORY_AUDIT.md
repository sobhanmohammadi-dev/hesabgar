# Repository audit: hesabgar and Tusi

- Audit date: 2026-12-30
- Branch audited: `v0.0.1` (fast-forwarded to `main` at `f749a86`)
- Audited crate: `tusi` 0.4.0
- Audit scope: complete repository, crate manifest, all Rust source files,
  tests, examples, benchmarks, design documents, ADRs, CI, scripts, and Git
  history
- Method: direct file inspection, `cargo` commands from a clean checkout,
  targeted probes through the public API, and inspection of archived
  benchmark data

This audit records what exists, what partially exists, what is incorrect,
and what is missing. It does not treat requested functionality as present
until the implementation and tests show it.

## 1. Repository overview

At the start of the audit the repository contained one source deliverable:
the `tusi` library crate in `crates/tusi`, added by commit
`f749a86 feat(tusi): add tusi library crate to workspace` on `main`.

Observed repository state before the v0.0.1 fixes:

- Root `cargo.toml` had a lowercase file name. Cargo requires `Cargo.toml`,
  so `cargo metadata` and `cargo test --workspace` failed from the repository
  root with:
  `error: could not find Cargo.toml ... but found cargo.toml`.
- The only workspace member was `crates/tusi`.
- `crates/tusi/Cargo.lock` was stored inside the member crate instead of at
  the workspace root.
- CI, issue templates, and the pull request template were under
  `crates/tusi/.github/`, where GitHub Actions does not read them. The root
  `.github/workflows/` directory was empty.
- The workflow triggers used `master`, while the remote default branch is
  `main`.
- `scripts/check-version.sh` assumed the current directory was the crate
  directory and looked for `Cargo.lock` there.
- `crates/tusi/Cargo.toml` pointed `repository` and `CITATION.cff` to a
  separate `sobhanmohammadi-dev/tusi` repository.
- `crates/tusi/README.md` showed `tusi = "0.4"` as an installation method
  even though no crates.io publication exists and publication has not been
  authorized.
- `crates/tusi/Commit` contains an unrelated 40-character hash that is not
  present in this repository history; it is excluded from the crate package.
- The root `LICENSE` is Apache-2.0. The crate is dual licensed
  `MIT OR Apache-2.0` with its own `LICENSE-MIT` and `LICENSE-APACHE`.
- There is no desktop application, no application-service crate, no sets
  module, and no step-by-step transformation API.
- Git history contained two commits before the Tusi import: `1854589`
  (initial commit) and `0d74edb` (license update). No tags exist locally.

The v0.0.1 work in this branch corrects the workspace manifest name, moves
the lockfile and GitHub metadata to the repository root, updates CI paths and
branch names, makes the version script path-independent, updates crate
metadata and package contents, and adds the engineering documentation.

## 2. Existing architecture

Tusi is a single crate with a layered internal structure. There are no
runtime dependencies. Module dependencies are acyclic and flow downward:

```text
tusi
├── biography     about_tusi() biography text; no internal dependencies
├── error         MathError; no internal dependencies
├── foundation    Zero/One/Additive*/Multiplicative*/Ring/Field/markers
├── number        Rational, Complex<T>, BigInt, BigRational
├── numeric       Float, Interval, PrecisionPolicy, ErrorBound
├── linear        Vector, Matrix, DVector, DMatrix
├── backend       CpuBackend<T>, ScalarBackend
└── symbolic      Expr, Symbol, assumptions, parser, eval, simplify,
                  Polynomial, calculus, solvers, Context, Limits
```

Key architectural choices already implemented:

- `MathError` separates mathematical exceptions from implementation bugs.
  Variants: `DivisionByZero`, `Domain { operation, detail }`, `Overflow`,
  `Unsupported { operation }`. It is `Copy`, `Eq`, and implements
  `std::error::Error`.
- `ExactScalar` and `ApproximateScalar` are separate marker traits. `f64`
  does not implement `Field`; `Float` is an explicit finite wrapper.
- Exact arithmetic is separated from approximate arithmetic:
  `BigInt`, `BigRational`, and `Rational` are exact; `Float` and `Interval`
  are approximate and checked.
- The symbolic expression variants are private. Callers construct
  expressions through parsing or public constructors, so canonical-form
  invariants cannot be bypassed.
- `Context` owns symbol assumptions and resource limits (`Limits`).
- Parsing, simplification, expansion, and polynomial conversion have
  bounded limits: input length, token count, expression depth, node count,
  expansion terms, simplification passes.
- `#![forbid(unsafe_code)]` is set at crate root and `#![warn(missing_docs)]`
  is enabled.
- Symbolic serialization uses a version prefix `tusi-expr-v1:`.

Public API surface at crate root:

- Modules: `backend`, `linear`, `number`, `numeric`, `symbolic`.
- Re-exports: `about_tusi`, `MathError`, foundation traits, `DMatrix`,
  `DVector`, `Matrix`, `Vector`, `BigInt`, `BigRational`, `Complex`,
  `ParseBigIntError`, `Rational`, `ErrorBound`, `Float`, `Interval`,
  `PrecisionPolicy`, and the symbolic types `Assignment`, `Context`,
  `Equation`, `Expr`, `Function`, `LimitPoint`, `LimitResult`,
  `LinearSystemSolution`, `ParseError`, `Polynomial`, `SolutionSet`,
  `Symbol`, `SymbolAssumptions`, `Value`.

## 3. Current crate and package structure

After the v0.0.1 packaging fixes:

- Repository root: virtual Cargo workspace (`Cargo.toml`, resolver 2),
  shared `Cargo.lock`, root `.gitignore`, root CI and security workflows,
  root README, project changelog, contributing guide, and
  `docs/engineering/`.
- Member crate `crates/tusi`:
  - `Cargo.toml`: package `tusi`, version `0.4.0`, edition 2024,
    `rust-version = "1.85"`, license `MIT OR Apache-2.0`, no runtime
    dependencies, no optional Cargo features.
  - Dev-dependencies: `proptest = "=1.6.0"`,
    `num-rational = "=0.4.2"` (benchmark comparison only),
    `nalgebra = "=0.33.2"` (benchmark comparison only).
  - `src/`: 24 Rust source files, 9,876 lines.
  - `tests/`: 10 integration test files, 96 test cases.
  - `benches/`: 3 custom `harness = false` benchmarks.
  - `examples/`: 5 examples (`about_tusi`, `stage2`, `stage3`,
    `stage3_complete`, `stage4`).
  - `docs/adr/`: 10 ADRs; `docs/design/`, `docs/releases/`,
    `docs/architecture/`, `docs/history/`.
  - `archives/`: benchmark and release archives for v0.2.0–v0.4.0.
  - `scripts/`: version check and Python SymPy/SymEngine benchmark helper.

The crate package includes source, tests, examples, benches, docs, both
license files, changelog, README, and toolchain file. The crate package does
not include `archives/` or `scripts/`.

## 4. Tusi implementation analysis

### Strengths

- Correct exact arithmetic foundations: canonical `Rational` over `i128`
  with checked operations, arbitrary-precision `BigInt` (inline small
  representation plus base-`2^32` limbs), and exact `BigRational`.
- Clear separation of exact and approximate arithmetic. `Float` rejects
  NaN and infinity and returns checked errors. `Interval` widens computed
  endpoints outward conservatively.
- Symbolic expression model is canonical: sums/products are flattened and
  sorted, like terms are combined, numeric coefficients are folded, powers
  of the same base are combined, and the internal AST variants are private.
- Parser is bounded and recursive descent with explicit precedence. It
  rejects division by a literal zero, enforces one argument for built-in
  functions, and reports byte positions in `ParseError`.
- Resource limits exist for parsing and expansion, and simplification has a
  pass limit.
- Documentation, doctests, integration tests, property tests, examples, and
  benchmark archives are unusually complete for a 0.4.0 library.
- No `unsafe` code and no `TODO`/`FIXME`/`unimplemented!` markers in source.

### Weaknesses and incorrect behavior

- **Critical exponent-law correctness defect.** `Context::simplify`
  rewrites `(x^2)^(1/2)` to `x` and `(x^2)^(3/2)` to `x^3` when both
  exponents are numeric, without checking that the base is non-negative or
  that the inner exponent is even and the outer exponent has an integer
  result. Verified probe: `simplify("(x^2)^(1/2)") == x`; at `x = -2` the
  left side is `2` (in real arithmetic) while `x` is `-2`. This violates
  the documented guarded-simplification contract. It is recorded here and
  scheduled for v0.0.2 with a regression test. **Status update (v0.0.2):**
  fixed on branch `v0.0.2` with regression tests in `tests/symbolic.rs`.
  Branch v0.0.2 also adds general nth roots, rational-exponent evaluation,
  and the display precision/rounding policy; see `ROADMAP.md` and
  `MATHEMATICAL_SEMANTICS.md` for the current state.
- `Context::simplify` does not simplify `(2*x)^2` (returns `(2*x)^2`);
  expansion is a separate call. It does not simplify `sqrt(8)` to
  `2*sqrt(2)`, `sqrt(x^2 + 2*x + 1)` to `abs(x + 1)` (no polynomial
  factoring under radical), or `abs(x*y)` with assumptions.
- `Polynomial::factor` normalizes to monic form and drops the leading
  coefficient: `factor(2*x^2 - 2)` returns `[1 + x, -1 + x]`, whose product
  is `x^2 - 1`, not `2*x^2 - 2`. This is documented as "monic form" in the
  method doc, but it is not a complete factorization API for the original
  polynomial, and the API performs no expansion check.
- Factorization only extracts powers of `x` and rational linear factors from
  univariate polynomials over the rationals. Multivariate factorization and
  irreducible higher-degree factorization are unsupported.
- Parser limitations confirmed by probes:
  - `2x` and `2(x+1)` are rejected (no implicit multiplication).
  - `x = 5`, `x != 5`, `x < 5`, and `2x + 5 = 15` are rejected
    (`=`/`!`/`<` not in the token set).
  - `{1, 2}` is rejected (no set syntax).
  - `cbrt(8)` parses as a user-defined function, not a root operation;
    evaluation and differentiation reject it as unsupported.
  - `x^(1/3)` parses as a symbolic power but exact and approximate
    evaluation both return `Unsupported` (non-integer exponent rejected).
  - `pi` parses as a symbol, not a constant.
  - Persian/Arabic digits and Unicode operators are rejected (`123۴`
    fails at byte 3).
- Tokenizer accepts ASCII whitespace only, ASCII letters/digits/underscore
  identifiers, integer literals, and `digits.digits` decimals. There is no
  scientific notation (`1e3`), no leading/trailing decimal point (`.5`,
  `1.`), and no relation operators.
- Parser depth limit does not increment for unary `+` recursion (unary `-`
  does increment). Token count and input length still bound the input, but
  this is a small asymmetry in the safety checks.
- There is no semantic validation phase separate from parsing/evaluation.
  Unknown symbols are accepted in expressions and only fail on evaluation
  with `MathError::Domain`. Function arity is checked for built-ins at parse
  time and for user-defined functions only "at least one argument".
- `eval_approx` only accepts integer exponents and evaluates exponent
  expressions via `eval_exact`; approximate evaluation of variable exponents
  or rational exponents is unsupported.
- Approximate error bounds are explicit and conservatively widened, but the
  bounds for symbolic `sin`/`cos`/`exp`/`log`/`sqrt`/pow are heuristic
  first-order derivative bounds with rounding margins. They are tested for a
  few cases and interval enclosure properties are tested, but no formal
  proof or broad differential validation of every symbolic bound exists.
- No display-precision policy, rounding modes, decimal formatting, or
  exact-versus-approximate display formatting exists. `Value` keeps exact
  and approximate values separate, but `Float`/`Display` uses default `f64`
  formatting.
- No variable declaration, assignment statement, scope, or known/unknown
  variable declaration API. `Assignment` only maps symbols to evaluation
  values.
- No `Problem` model. `Equation` exists but can only be constructed through
  the Rust API; the parser cannot read `lhs = rhs`.
- Solution sets cover real roots only. Repeated roots are deduplicated;
  multiplicity is not reported. Linear systems return `Empty`, `Unique`, or
  `Infinite`, with no parametric description for infinite systems.
- `solve` verifies candidates only against the original denominator, not by
  substitution into both sides of the original equation as a general rule.
- No sets module, no set operations, no membership/subset APIs.
- No step-by-step transformation API, no AST node identifiers, no
  `changed_region`, no transformation trace, no verification metadata.
- No desktop application or application-service layer.

## 5. Existing mathematical capabilities

Implemented and tested in Tusi 0.4.0:

- Algebraic trait hierarchy and laws for `Wrapping<i64>`, `Wrapping<u64>`,
  `Rational`, `BigRational`, `BigInt`, `Complex<Rational>`, and `Wrapping`
  ring behavior.
- Exact `i128` rationals: canonical form, checked add/sub/mul/div/neg,
  reciprocal, `Field`, exact `Display`, `Hash`, ordering through tests.
- Arbitrary-precision signed integers: decimal parse/format, add/sub/mul,
  division/remainder truncating toward zero, GCD, powers, comparisons,
  conversions, `Ring`, `ExactScalar`.
- Exact `BigRational`: normalized arithmetic, ordering, checked conversion
  to `Rational`, `Field`.
- Exact `Complex<Rational>`: add/sub/mul/div/inv, conjugate, norm squared,
  `Field`; generic `Complex<T>` arithmetic over additive/multiplicative
  types.
- Static `Vector<T, N>` and `Matrix<T, R, C>`: componentwise ops, dot
  product, scaling, matrix multiplication, matrix-vector multiplication,
  transpose, trace, 2x2/3x3 determinants, identity, zero.
- Dynamic `DVector<T>` and `DMatrix<T>`: checked shape operations, transpose,
  identity, zeros, matrix-vector multiplication, backend operations.
- Approximate numerics: finite `Float` checked add/sub/mul/div/sqrt/neg;
  `Interval` closed intervals with outward-one-step widening for add/sub/
  mul/div; `PrecisionPolicy`; `ErrorBound`.
- CPU backend trait layer with `ScalarBackend` reference implementation.
- Symbolic expressions: canonical exact integers/rationals/symbols, sums,
  products, powers, built-in and user-defined functions, canonical ordering,
  `Display`, `serialize`/deserialize with `tusi-expr-v1:` prefix, node
  count, symbol containment.
- Symbol assumptions: complex, real, rational, integer, positive, negative,
  nonzero, with implication rules.
- Symbolic parser: integers, exact decimals, symbols, `+ - * / ^`, unary
  `+`/`-`, parentheses, function calls, built-in arity checks, limits,
  syntax diagnostics with byte positions.
- Exact evaluation over `BigRational`; approximate evaluation over `Float`
  with `ErrorBound`; special exact values for `sin(0)`, `cos(0)`, `tan(0)`,
  `exp(0)`, `log(1)`, exact `sqrt` of perfect rational squares, integer
  `abs`.
- Guarded simplification rules for absolute value, negative-stripping in
  trig functions, `exp(log(x))`, `log(exp(x))`, `log(x^n)`, `log(x*y)`,
  `sqrt(x^2)` by assumption, exact `sqrt` and `sqrt(x^2)` handling.
- Sparse multivariate polynomial ring over `BigRational`: add/sub/mul/neg,
  degree, degree in a variable, constant term, expansion from expressions,
  conversion back to canonical expressions, term limits.
- Univariate polynomial algorithms: exact division, monic GCD, rational root
  theorem with coefficient/candidate bounds, synthetic division by a linear
  factor, partial factorization by rational linear factors.
- Calculus: symbolic differentiation for sums, products, powers, quotient
  via negative exponent, `sin`, `cos`, `tan`, `exp`, `log`, `sqrt`, `abs` of
  constants; substitution; basic integration for polynomials, powers of
  linear expressions, `1/x`, and `sin`, `cos`, `exp`, `log`, `sqrt` of linear
  expressions; finite and infinite limits of rational functions and finite
  `0/0` forms by L'Hopital up to 8 steps; exact constants.
- Equation solving: real polynomial and rational equations over one symbol;
  exact rational roots; exact quadratic roots including symbolic `sqrt` for
  positive non-square discriminants; all-reals/all-reals-except identities;
  linear systems by exact rational Gauss-Jordan elimination.
- Biography text function `about_tusi()`.

## 6. Missing mathematical capabilities

Missing or incomplete relative to the requested feature matrix (M01–M18):

- M01: separate natural/whole types and a first-class decimal type; complex
  symbolic arithmetic; broad representation of irrational values beyond
  `sqrt` expressions.
- M03: general nth-root functions (`cbrt`, `root`), negative radicand rules
  for odd roots, exact radical simplification (`sqrt(8) -> 2*sqrt(2)`),
  rational-exponent evaluation.
- M04: safe exponent simplification under domain preconditions; evaluation
  of rational exponents; `(x*y)^n` style valid simplifications; the
  `(x^2)^(1/2)` defect must be fixed.
- M07/M08: explicit variable declarations, assignment statements, scope,
  known/unknown declarations, variable domain constraints used by solving,
  explicit undefined-variable diagnostics in a semantic validation pass.
- M09: equation parsing (`lhs = rhs`), structured `Problem` model,
  constraints/objectives, validation of equation semantics.
- M10/M11: reusable identity rules, identity recognition/application,
  difference of squares, sum/difference of cubes, perfect-square trinomials
  as named rules, verified equivalence after each transformation.
- M12: common-factor extraction with content, multivariate factorization,
  complete factorization within a stated domain, verification by expansion
  in the API.
- M13: general root extraction and verification by substitution, repeated
  root multiplicity, domain-aware root filtering beyond "over the reals".
- M14–M18: all set capabilities (sets, literals, membership, equality,
  cardinality, empty set, finite set operations, difference, union,
  intersection, subset/proper subset/superset).
- Step-by-step solving and transformation API with `step_id`,
  `sequence_number`, `before`, `changed_region` (AST node identifiers or
  spans), `operation`, `mathematical_rule`, `after`, `explanation`,
  `conditions`, `verification`, `is_final`.
- Configurable display precision and rounding modes (HalfEven, HalfUp,
  TowardZero, Floor, Ceiling), trailing-zero policy, exact/approximate
  formatting metadata.
- Input validation pipeline stages beyond lexer/parser: semantic validation,
  domain validation, typo suggestions, structured error codes.
- Desktop workspace, visual object model, serialization of workspace
  documents, animation contract.

## 7. Existing test coverage

Commands run from a clean workspace after the v0.0.1 fixes:

- `cargo fmt --all --check`: pass.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`:
  pass.
- `cargo test --workspace --locked`: 96 integration tests plus 125 doc
  tests, all pass, 0 failed.
- `cargo build --workspace --examples --benches`: pass.
- `cargo doc --workspace --no-deps --all-features` with
  `RUSTDOCFLAGS="-D warnings"`: pass.
- `cargo package --manifest-path crates/tusi/Cargo.toml --allow-dirty
  --no-verify --list`: pass.
- All five examples run successfully.
- `bash crates/tusi/scripts/check-version.sh`: pass (`tusi 0.4.0 < 1.0.0`).

Test inventory (`tests/`):

| File | Tests | Focus |
| --- | ---: | --- |
| `about_tusi.rs` | 4 | biography content and stability |
| `backend.rs` | 4 | CPU backend operations and mismatch errors |
| `bignum.rs` | 16 | `BigInt`, `BigRational` arithmetic, parsing, limits |
| `dynamic_linear.rs` | 6 | `DVector`, `DMatrix` operations and shape errors |
| `foundation.rs` | 6 | trait laws, `MathError` messages |
| `linear.rs` | 10 | static vector/matrix operations |
| `number.rs` | 12 | rational/complex arithmetic, overflow, errors |
| `numeric.rs` | 13 | float, interval, precision policy, error bounds |
| `properties.rs` | 12 | proptest properties for rational/interval/bigint/ bigrational/matrix/error bound/polynomial/derivative |
| `symbolic.rs` | 13 | parser, canonicalization, assumptions, eval, polynomial, calculus, limits, solving, linear systems |

Total: 96 integration tests, 125 doctests, 0 unit tests in `src/`. The 12
property tests are split across two `proptest!` blocks in `properties.rs`.
There is no fuzz target, no differential test harness (the SymPy/SymEngine
script is a benchmark comparison only), no golden transformation sequence
tests (no step API exists), and no tests for sets or desktop application.

Known untested or weakly tested areas:

- The exponent-law simplification defect is not covered by any test.
- Parser edge cases: unary `+` nesting depth, implicit multiplication
  (unsupported), equation/set/Unicode syntax (unsupported).
- Approximate symbolic error-bound soundness across functions and
  compositions.
- Factorization of polynomials with non-unit leading coefficients (the
  existing test uses monic polynomials only).
- Multiplicity of repeated roots.
- Non-rational or multivariate equation solving.
- Cross-platform builds (only `x86_64-unknown-linux-gnu` on Rust 1.101.0
  was run in this environment; MSRV 1.85 and other targets were not run).

CI workflows are now at the repository root and target `main`/`v0.*`, but
they were not executed by GitHub Actions in this session. Local execution
of the same commands passed.

## 8. Existing benchmarks

Three custom benchmarks exist under `crates/tusi/benches/`, with
`harness = false` and no third-party benchmark dependency:

- `baseline.rs`: rational new/add/mul/div, complex mul/div, static 4x4 and
  8x8 matrix multiplication, vector dot, 2x2/3x3 determinant, float
  add/mul/div, interval add/mul/div, dynamic 8x8 matrix multiplication,
  `BigInt` add/mul/div, `BigRational` add/mul, sparse-zero matrix
  multiplication.
- `comparison.rs`: Tusi rational arithmetic versus `num-rational 0.4.2`,
  and static 4x4/8x8 matrix multiplication versus `nalgebra 0.33.2`.
- `symbolic.rs`: parse, print, simplify, exact evaluation, differentiate,
  integrate, expand, polynomial multiplication, polynomial GCD, quadratic
  solving.

Archived data exists for v0.2.0, v0.3.0, v0.3.1, and v0.4.0 under
`crates/tusi/archives/benchmarks/`, including five-run medians and
environment records. A fresh v0.0.1 local release run is stored in
`docs/engineering/benchmarks/v0.0.1-local.txt`. All benchmark runs in this
session exited 0. There are no benchmarks for factorization, sets,
serialization, step generation, or desktop workloads because those features
do not exist yet.

## 9. Dependency and security assessment

- Runtime dependencies: none.
- Dev-dependencies: `proptest` 1.6.0 (pinned for MSRV 1.85),
  `num-rational` 0.4.2, `nalgebra` 0.33.2 (the last two are benchmark-only).
  All are standard, maintained crates; `cargo audit` was not available in
  this sandbox, so no RustSec advisory database check was executed.
- Python script `scripts/benchmark_symbolic.py` is an external comparison
  tool; SymPy/SymEngine are not crate dependencies.
- `#![forbid(unsafe_code)]` is present in `src/lib.rs`. No `unsafe` block,
  no `eval`, no dynamic code execution, and no network I/O exist in the
  crate.
- Error handling is Result-based for fallible mathematical operations;
  operator panics on `Rational`, `BigInt`, `BigRational`, and `Complex`
  are documented. Parser evaluation does not panic on malformed user input
  under tested limits.
- Resource limits exist for input size, token count, parse depth, node
  count, expansion terms, and simplification passes. `BigInt` size and
  symbolic simplification intermediate growth are bounded only indirectly
  by those limits; a dedicated resource limit for arbitrary-precision
  growth is not implemented.
- Serialization currently only covers single expressions with a version
  prefix. There is no workspace document serialization.

## 10. Performance observations

Release-mode local run (`docs/engineering/benchmarks/v0.0.1-local.txt`):

- Shared 2-vCPU gVisor cloud VM, 4 GiB RAM, Linux 4.19.0-gvisor x86_64,
  Rust 1.101.0, release profile, single run.
- Representative medians/observations: `rational::mul` about 104.9 ns/op,
  `rational::div` about 109.1 ns/op, `matrix8x8::mul` about 49.8 us/op,
  `float::add` about 1.6 ns/op, `interval::add` about 5.0 ns/op,
  `bigint::div` about 6.67 us/op, `bigrational::add` about 16.9 us/op,
  symbolic parse about 20.3 us/op, simplify about 22.5 us/op, exact eval
  about 12.8 us/op, expand about 1.31 ms/op, quadratic solve about
  83.7 us/op.
- These are single-run cloud VM values with no confidence interval. The
  existing v0.4.0 archive reports five-run medians on similar hardware and
  shows large spread on some cases (for example parse 21.4 us/op,
  expand 1.24 ms/op, quadratic solve 83.3 us/op in that archive).
- Benchmark methodology is simple `Instant` timing with checksums, not
  Criterion; no statistical analysis or allocation measurement. Results
  are useful as regression baselines only under the same environment.
- No optimization is claimed in v0.0.1. The known performance-sensitive
  areas for later work are symbolic expansion, polynomial multiplication,
  BigInt division (bitwise shift-subtract), and repeated parsing.

## 11. Architectural problems

1. **Monolithic symbolic layer.** `Expr`, parser, evaluation,
   simplification, polynomial algebra, calculus, and solving all live in
   one module tree. This is acceptable at current size, but the step API
   needs a stable node identity layer, and the desktop application must not
   reach into internals.
2. **No transformation trace layer.** Current APIs return a final value
   only (`simplify -> Expr`, `solve -> SolutionSet`, `expand -> Expr`).
   There is no place to attach `before`/`after` state, changed AST node
   identities, operation, rule, assumptions, or verification. This is the
   largest gap for the interactive product.
3. **No semantic validation or variable declaration layer.** The parser
   accepts any valid identifier as a symbol. There is no distinction
   between declared variables, assigned values, unknown variables, and
   symbols with assumptions, and no equation/set/problem syntax.
4. **No set domain.** M14–M18 are entirely absent.
5. **Precision policy is numeric-only.** `PrecisionPolicy` compares finite
   `f64` values; it does not format exact/approximate symbolic results for
   display, does not implement rounding modes, and does not separate exact
   value from display value in the public result model (only `Value`
   distinguishes exact/approximate internally).
6. **Project versioning is not yet aligned with Tusi's independent
   versioning.** The hesabgar project milestone is v0.0.1 while the Tusi
   crate is 0.4.0. This must stay explicit in documentation and release
   checks; the workspace root is virtual and has no version.
7. **Crate packaging and repository metadata were inconsistent.** Fixed in
   this milestone: root manifest, lockfile location, CI location and branch
   filters, version script path assumptions, repository URL, README
   installation claim, package include list.
8. **No application crate or desktop framework decision.** Per policy, no
   desktop framework is selected yet; the repository has no frontend code.
   The audit recommends keeping the current single Tusi crate for v0.0.x
   and introducing new crates only when a real boundary appears, per
   ADR-0002.
9. **`README.md` and docs still describe Tusi as a standalone repository.**
   Links and docs.rs URLs remain Tusi-specific. This is documentation debt
   to update as the project grows.
10. **`crates/tusi/Commit` stray file.** It is not referenced, not included
    in the package, and not present in Git history. Confirm and remove in a
    later cleanup commit; do not silently discard without owner review.

## 12. Technical debt

- `(x^2)^(1/2) -> x` exponent simplification defect (critical).
- `factor()` drops scalar content and only factors univariate rational
  linear factors; no API-level expansion verification.
- Parser unary `+` recursion lacks an explicit depth check.
- No semantic validator or error code taxonomy beyond `ParseError` syntax/
  limit variants.
- No fuzz targets, no differential tests, no golden step tests.
- Approximate symbolic error bounds need wider validation; `eval_approx`
  rejects non-integer exponents.
- No display precision/rounding configuration or decimal formatting.
- No workspace document serialization versioning; only expression
  serialization exists.
- Tusi docs reference a separate repository/URL and claim crates.io
  installation text in places corrected only in README; `CITATION.cff` and
  repository links need consistency review.
- `scripts/check-version.sh` validates only Tusi's version, not hesabgar
  milestone branch/tag policy.
- `cargo test --all-targets` executes `harness = false` benchmarks in debug
  mode; CI should use `cargo test --workspace` plus `cargo build --benches`
  (fixed in the new workflow). Developers should avoid using
  `--all-targets` for timing.
- No CI execution evidence from GitHub Actions; all checks were local.
- License inconsistency: root Apache-2.0 vs crate dual MIT/Apache-2.0.

## 13. Compatibility risks

- Rust 2024 edition and MSRV 1.85. Crates using older toolchains cannot
  build this crate. Dependencies are pinned for MSRV 1.85, and CI includes
  1.85, but only Rust 1.101.0 was run locally in this environment.
- Public API is pre-1.0 and may change. Breaking changes must be documented
  in `CHANGELOG.md`.
- Serialization is versioned only for single expressions
  (`tusi-expr-v1:`). Do not assume future step or workspace serialization
  formats will be compatible without versioning.
- The workspace lockfile move can affect scripts or developer commands that
  assume `crates/tusi/Cargo.lock`; the version script was updated to resolve
  the workspace root. External callers using a path dependency are
  unaffected by the lockfile move.
- `BigInt` and `BigRational` are `Clone`, not `Copy`; current linear algebra
  bounds require `Copy`, so big-number scalars are not supported in
  `Vector`/`Matrix`/`DVector`/`DMatrix` yet. `DMatrix` does not implement
  determinant or inverse.
- Changing simplification rules to fix the exponent defect may change
  output text for expressions that were previously simplified incorrectly;
  this is a correctness fix and must be documented as a behavior change.
- The project is far from a stable 1.0 API; no 1.0 branch or tag may be
  created.

## 14. Recommended architecture

Keep the mathematical core independent of any UI and operating-system API.
The recommended near-term workspace shape is:

```text
hesabgar/
├── Cargo.toml                  virtual workspace
├── crates/
│   ├── tusi/                   mathematical core (existing crate)
│   └── (later) hesabgar-core/  application services and request/response
│                               contracts (v0.5.0)
└── apps/
    └── (later) hesabgar-desktop/  desktop workspace (v0.6.0+)
```

Do not split Tusi into multiple crates yet; ADR-0002 says a module becomes
a crate only when a real boundary justifies it. Inside Tusi, extend the
existing architecture rather than rewriting it:

```text
input pipeline:
  normalize -> lex -> parse -> AST -> validate -> evaluate/transform/solve
                                                     |
                                             transformation trace
                                                     |
                                            serializable steps
                                                     |
                                   desktop/mobile/web presentation
```

Proposed engine responsibilities for upcoming milestones:

- **Syntax layer:** keep `Expr` canonical; add implicit multiplication,
  equation parsing (`=`), relation/set tokens as scoped, Unicode and
  Persian/Arabic digit normalization, semantic validation with structured
  codes and spans. Add stable node identity support to the AST or generate
  stable node IDs during transformation tracing.
- **Numeric layer:** keep exact rational/BigInt semantics; add a general
  radical representation (`Root { index, radicand }`) and safe rational
  exponent evaluation; add display formatter with configurable decimal
  places and rounding modes, keeping exact values internal.
- **Algebra layer:** identity rule objects with preconditions and
  verification; fix exponent laws; radical simplification; factorization
  with content and verification.
- **Solving layer:** equation solving with a step trace that records actual
  AST changes; verify candidate solutions against the original equation;
  preserve `SolutionSet` semantics and add domain requirements.
- **Sets layer:** finite set representation with canonical normalization,
  membership, equality, cardinality, union, intersection, difference,
  subset/proper subset/superset, and optional step records.
- **Application services (v0.5.0):** typed request model, evaluation/
  expression/solve/set services, versioned serialization, diagnostics.
- **Desktop workspace (v0.6.0+):** separate visual document model with
  stable object IDs, layout independent of AST, engine called through public
  API only, animation driven by engine node IDs/spans. Pick a framework
  only after a documented decision (Phase 8).

## 15. Prioritized implementation roadmap

Repository-specific priorities, preserving the requested milestone
sequence and adjusting for existing Tusi work:

1. **v0.0.1 — Audit and packaging (this milestone).**
   Complete audit report, package/workspace cleanup, CI at repository root,
   baseline checks and release benchmark archive, engineering docs.
   Exit criteria: workspace builds/tests from root; functionality documented;
   no known critical packaging problems; baseline tests and benchmarks
   recorded.
2. **v0.0.2 — Mathematical foundations.**
   Fix exponent-law defect with regression tests; add general nth-root
   representation/evaluation; add display precision/rounding policy; verify
   exact/approximate separation tests and fundamental benchmarks. Keep
   supported domains documented.
3. **v0.1.0 — Expression language and symbolic AST.**
   Implicit multiplication, equation and relation parsing, Unicode and
   Persian/Arabic digit support, semantic validation, variable
   declaration/assignment/scope, known/unknown variables, structured
   diagnostics, parser fuzz/property tests, documented grammar.
4. **v0.2.0 — Algebra and symbolic manipulation.**
   Safe exponent/radical simplification, identity rule objects and
   recognition (M11), verified factorization with content (M12), expansion
   and simplification benchmarks.
5. **v0.3.0 — Equations and solving engine.**
   Equation parsing, linear/quadratic solving, domain-aware root extraction
   and candidate verification, repeated-root reporting, step-by-step
   transformation API with stable node IDs, golden step tests, serialized
   step contract.
6. **v0.4.0 — Sets and mathematical collections.**
   Implement M14–M18 with finite set semantics, normalization, tests,
   benchmarks, and step records where appropriate.
7. **v0.5.0 — Application services.**
   Unified request/response model, evaluation/expression/solve/set services,
   versioned contracts, diagnostic integration.
8. **v0.6.0 — Desktop workspace foundation.**
   Framework decision record, window/layout, interactive canvas, toolbox,
   drag-and-drop, visual document model, expression composition.
9. **v0.7.0 — Interactive solving and animation.**
   Engine step integration, highlighting by node IDs/spans, viewport focus,
   transformation animation, step navigation, explanations, reduced-motion
   support, undo/redo.
10. **v0.8.0 — Application integration and usability.**
    Workflow integration, workspace serialization, error presentation,
    keyboard support, measured performance work, cross-platform validation.
11. **v0.9.0 — Pre-release hardening.**
    Extended property/fuzz tests, differential checks, dependency audit,
    documentation/API/serialization review, cross-platform validation,
    known-limitations report. No 1.0.0 release.

Immediate next task after this milestone: create branch `v0.0.2` from
`v0.0.1` and start with the exponent-law fix and regression test, then add
general nth-root and display-precision foundations.
