# Feature implementation matrix

- Status: updated for hesabgar v0.3.0 branch / Tusi 0.4.0
- Date: 2026-12-31

Legend:

- **Missing**: no implementation.
- **Partial**: some implementation exists, with documented gaps.
- **Implemented**: implementation exists and is tested for its documented
  scope; not a claim of universal correctness.
- **Verified**: supported by tests under stated preconditions.
- **Benchmarked**: included in a benchmark suite.
- **Documented**: behavior and limits are documented.

A capability is not marked complete merely because a function exists.

## Mandatory capabilities M01–M18

| ID | Capability | Implementation | Tests | Verified | Benchmarked | Documented | Overall |
| --- | --- | --- | --- | --- | --- | --- | --- |
| M01 | Number systems and numeric types | Partial: BigInt, Rational, BigRational, Float, Interval, ErrorBound, Complex<Rational>; exact decimal input via parser; no separate natural/whole types; no complex symbolic; irrationals only as symbolic expressions/`sqrt` | Yes (`number`, `bignum`, `numeric`, `properties`) | Exact arithmetic and interval enclosure properties tested | Rational/BigInt/BigRational/Float/Interval benchmarked | Yes (`MATHEMATICAL_SEMANTICS.md`) | Partial |
| M02 | Four fundamental arithmetic operations | Implemented for integer/rational/approx/symbolic; division by zero checked; decimal input exact; symbolic formal cancellation documented | Yes | Checked rational/complex/bigint/bigrational properties | Yes | Yes | Implemented within documented domain |
| M03 | Radicals and nth roots | Implemented in real scope: `sqrt`, `root(radicand, index)` for index 2–4096, `cbrt`; exact perfect rational roots; odd/even and negative-radicand domain rules; guarded symbolic power-root simplification and assumptions; partial numeric radical extraction (`sqrt(8) -> 2*sqrt(2)`) for rational numerator/denominator up to `1_000_000_000`; numeric square-root denominator rationalization (`sqrt(2/3) -> 1/3*sqrt(6)`, `1/sqrt(2) -> 1/2*sqrt(2)`), numeric square-root product combination (`sqrt(2)*sqrt(3) -> sqrt(6)`), and numeric two-term conjugate rationalization (`1/(1 + sqrt(2)) -> -1 + sqrt(2)`) within bounds; no odd-root rationalization, symbolic radical extraction or symbolic conjugate denominators, multi-term denominators, or complex symbolic roots | `tests/symbolic.rs` root tests, assumptions, partial radicals, rationalization/products/conjugates, and value properties | Exact/approx evaluation, domain errors, round-trip, partial extraction, rationalization, products, conjugates, and simplification tested | `symbolic::eval_nth_root` | Yes (`MATHEMATICAL_SEMANTICS.md`, `INPUT_GRAMMAR.md`) | Implemented within documented scope |
| M04 | Exponents and powers | Implemented in real scope: integer power folding up to 64; exact evaluation for integer exponents up to 4096 and reduced rational exponents with exact rational root; bounded approximate rational powers; 0^0 convention; negative exponents; nested-power combination guarded by positivity/integer conditions (fixed in v0.0.2) | Power/precedence, rational-exponent, and nested-power tests | Integer and rational power laws, domain errors, and nested-power guard tested | `symbolic::eval_rational_power` and parse/simplify/expand | Yes (`MATHEMATICAL_SEMANTICS.md`) | Implemented within documented scope |
| M05 | Absolute value | Partial: numeric exact/approx, symbolic abs, negative argument stripping, idempotence, symbol sign assumptions; no product/sum sign reasoning | Yes (symbolic assumptions) | Assumption cases tested | No dedicated benchmark | Yes | Partial |
| M06 | Positive and negative values | Implemented: unary +/-, negative representation, precedence; parser depth asymmetry for unary `+` noted | Precedence and sign tests | Yes | Yes via expressions | Yes | Implemented |
| M07 | Variables and assignments | Partial: Symbol type, eval `Assignment`, and `Scope`/`VariableDeclaration` for declared assumptions, validated assignments, inferred value assumptions, compatible merging, and conflict diagnostics; no declaration/assignment statement syntax in input text | Evaluation and scope tests (`tests/validation.rs`, `tests/symbolic.rs`) | Assignment validation, conflict, and scope-to-assignment export tested | Yes via eval benchmark | Yes, limitations stated | Partial |
| M08 | Known and unknown variables | Partial: symbol assumptions, `Scope` declarations, undefined-symbol diagnostics in scope validation; solve takes a target variable; unassigned symbols fail eval with Domain; no domain-constrained solving | Assumption, scope, and validation tests | Assumption-guarded simplification and scope validation tested | No dedicated benchmark | Yes | Partial |
| M09 | Expressions and mathematical problems | Partial: canonical `Expr`, `Relation`/`RelationOperator`, `Equation`, `SolutionSet`, `AllReals`/`AllRealsExcept`; `Context::parse_relation` and `parse_equation` read single relations; `parse` stays expression-only; no structured `Problem`; no multi-object/constraint/objective model | Parser/relation/solver tests | Relation parsing and equation solving tested for supported cases | Solve benchmarked (quadratic) | Yes | Partial |
| M10 | Algebraic expressions and identities | Partial: like-term collection, canonical folding, distributive expansion via `expand`, substitution, basic simplify, whole-expression identity rules via `IdentityRule`, and `Context::factor`; no automatic recursive identity traversal | Expansion, ring laws, algebra, derivative properties | Polynomial ring laws and identity expansion preservation tested | Expand/poly/identity benchmarked | Yes | Partial |
| M11 | Multiple algebraic identities | Partial: seven named identities (square/difference of squares, cube sum/difference, sum/difference of cubes) recognized/applied in both directions on whole expressions and recursively bottom-up through `IdentityRule::rewrite`/`Context::apply_identity_recursive`; no custom rule builder | `tests/algebra.rs` and identity property | All seven rules tested in both directions; recursive rewrite and replacement expansion properties tested | `symbolic::identity_apply` | Yes | Partial |
| M12 | Factorization | Partial: `Polynomial::factor_with_content` and `Factorization` return leading-coefficient content and factors with leading coefficient one, repeated for multiplicity, with product verification and `Context::factor`; multivariate inputs extract common monomial factors and factor a remaining univariate factor recursively; a remaining multivariate or degree-two-or-more factor stays whole; no general multivariate content or irreducible higher-degree factorization | `tests/algebra.rs`, existing polynomial tests, and factorization proptest | Content, repeated factors, negative leading coefficient, constants, multivariate common monomials, recursive univariate remainder, product verification, and Unsupported cases tested | `symbolic::poly_factor` | Yes, limitations stated | Partial |
| M13 | Root finding | Partial: rational roots, quadratic exact rational/sqrt roots, higher degree via rational-root reduction; real roots only; repeated roots deduplicated (multiplicity not reported); trace verification by substitution for supported linear/nonlinear cases, denominator filtering in core `solve` | Solver, rational-root, and step-trace tests | Supported cases tested | Quadratic solve benchmarked | Yes | Partial |
| M14 | Sets | Missing entirely | None | None | None | Documented missing | Missing |
| M15 | Set difference | Missing entirely | None | None | None | Documented missing | Missing |
| M16 | Intersection and union | Missing entirely | None | None | None | Documented missing | Missing |
| M17 | Subset relationships | Missing entirely | None | None | None | Documented missing | Missing |
| M18 | Membership | Missing entirely | None | None | None | Documented missing | Missing |

## Cross-cutting requirements

| Area | State | Evidence |
| --- | --- | --- |
| Exact vs approximate separation | Implemented | `ExactScalar`/`ApproximateScalar`, `Float` not `Field`, `Value` exact/approximate; tests |
| Internal precision vs display precision | Implemented | `DisplayPolicy` formats exact rationals and approximate floats without changing exact internal values; `Value::format` and `FormattedNumber { text, exact }` separate exact results from rounded display results |
| Numeric display defaults (6 places, HalfEven, trim zeros) | Implemented | `DisplayPolicy::DEFAULT` uses 6 decimal places, `HalfEven`, and trailing-zero trimming; tests in `tests/display.rs` |
| Input normalization / Unicode / Persian-Arabic digits | Implemented with documented rule set | Normalizes Persian/Arabic-Indic digits, `٫`, `×`/`·`/`⋅`, `÷`, `−`, `≠`/`≤`/`≥`, superscripts, `π` to `pi`, and `√`; errors keep original byte positions; tests in `tests/symbolic.rs` |
| Implicit multiplication | Implemented with documented rule | `2x`, `2(x + 1)`, `(x + 1)(x - 1)`, `2sin(x)`, and `2root(8, 3)`; adjacent numbers rejected; `x(x + 1)` stays a function call |
| Equation syntax in parser | Partial | `Context::parse_relation` and `parse_equation` parse single relations/equations; `Context::parse` remains expression-only; no chained relations |
| Set syntax in parser | Missing (lexer groundwork only) | Set characters are tokenized but the parser returns `set notation is not supported yet`; no sets module |
| Operator precedence | Implemented | `tests/symbolic.rs` precedence tests |
| Function argument validation | Partial | Built-in arity enforced at parse; user functions accept any >=1 argument |
| Semantic/domain validation stage | Partial | Standalone `Context::validate*` checks known domain errors, division by known zero, built-in arity, unsupported user functions, and undefined symbols in scope mode; validation is conservative and has no complete type/operand model or AST spans |
| Resource limits | Implemented | Input length, tokens, depth, nodes, expansion terms, simplify passes, and per-step `CancelToken` cancellation; tests |
| Structured diagnostics | Partial | `Diagnostic`, `DiagnosticCode` (`E001`–`E007`), `DiagnosticSeverity`, `Span`, and suggestion support for validation/scope; `ParseError` still uses position/reason without codes, end spans, or suggestions; validator diagnostics are not span-attached yet |
| Step-by-step solving API | Implemented within documented scope | v0.3.0 adds `Step`, `StepId`, `RuleId`, `ChangedRegion`, `Operation`, `MathematicalRule`, `Condition`, `Verification`, `FinalVerification`, `MathState`, `SolveResult`, `SharedNode`, `CancelToken`, and `Context::solve_with_steps` for rational linear and supported nonlinear equations in one target symbol; step/result serialization using `tusi-step-v1:` JSON with span round-trips; `SolveRequest` with `ExplanationLevel`, limits, and cancellation via `Context::solve_request`; deferred-arithmetic display state gives the four-step `2*x + 5 = 15` trace; nonlinear traces factor rational-linear polynomials, emit `CandidateSolution` steps with `CandidateNeedsCheck`, verify roots against the original equation (`x^2 = 4`, `x^3 = x`), handle repeated roots, and support verifiable irrational quadratic roots via `quadratic-formula` (`x^2 = 2`, `x^2 = 8`); moved-node cross-step identity, irreducible quadratics with a linear term, and no-real-solution traces remain missing |
| AST node IDs / changed regions | Partial | `Expr::node_ids()` returns deterministic state-local `NodeIdMap` with pre-order `NodeId`s, child paths, subtrees, and lookups; step traces include `ChangedRegion` with side-qualified `RegionNodeId` values (`lhs:1`, `rhs:1`) for changed after-state roots and parsed original-byte spans carried through derived states; `Step::shared_nodes` links unchanged subtrees across a step by side, path, and canonical value; moved nodes are not linked yet |
| Display-state arithmetic | Partial | `DisplayEquation`, `DisplayExpr`, and `DisplayOp` keep one deferred binary arithmetic operation for numeric operands; serialization round-trips the display state; no general deferred expression simplification |
| Equation solution verification against original | Partial | Denominator root filtering in `Context::solve` plus linear and nonlinear trace verification by substitution into the original equation in `Context::solve_with_steps`, including verifiable irrational quadratic candidates; general irrational/higher-degree trace verification is still missing |
| Finite set operations | Missing | No set module |
| Symbolic serialization | Implemented | `tusi-expr-v1:` prefix with round-trip tests |
| Step/result serialization | Partial | `Step::serialize`, `SolveResult::serialize`, `Context::deserialize_step`, `Context::deserialize_solve_result`, and `STEP_SERIALIZATION_PREFIX` (`tusi-step-v1:`) use compact JSON with round-trip tests including state side spans; non-null `MathError` payloads cannot be deserialized |
| Workspace document serialization | Missing | No desktop workspace |
| Desktop application | Missing | No UI code or framework choice yet |
| Cross-platform core | Implemented | Pure Rust std, no OS/UI deps, no unsafe; only Linux x86_64 run locally |
| Fuzz testing | Partial | `fuzz/` has `cargo-fuzz` targets for expression parsing, relation parsing, and deserialization; excluded from workspace and not executed yet because cargo-fuzz/nightly were unavailable; token-soup parser property test passes |
| Differential testing | Missing | SymPy/SymEngine script is benchmark-only |
| Golden transformation tests | Partial | Linear trace, four-step unevaluated arithmetic `2*x + 5 = 15`, nonlinear `x^2 = 4` candidate trace, irrational `x^2 = 2` and `x^2 = 8` formula traces, source spans, cancellation, cross-step shared-node, and serialization tests exist in `tests/steps.rs`; broader polynomial golden cases are still missing |
| Benchmarks | Partial | 3 custom benchmark binaries; archived v0.4.0 data, local v0.0.1, v0.0.2, and v0.2.0 symbolic runs; v0.2.0 adds identity-apply and polynomial-factorization cases; no set/step/serialization benchmarks |
| CI | Configuration complete in v0.0.1 | Workflows at root for main/v0.* and MSRV 1.85; not executed by Actions in this session |
| Security | Good baseline | No unsafe, no unresolved TODO markers, no runtime deps; RustSec `cargo audit` not run locally |

## Summary

Tusi 0.4.0 with the v0.1.0 through v0.3.0 changes has a solid exact-arithmetic
and refined symbolic foundation. Real nth roots, rational-exponent evaluation, display
precision/rounding, the parser/normalization layer, scope/validation
diagnostics, and state-local node identity are implemented and tested.
`v0.2.0` and `v0.3.0` are complete: seven reusable algebraic identity rules
apply in both directions, checked factorization extracts content, multivariate
common monomials, and rational linear factors, bounded radical extraction,
rationalization, and products are implemented, and the step API emits
linear, nonlinear, repeated-root, and verifiable irrational quadratic traces
with source spans, serialization, cancellation, and original-equation
verification. The project is not yet a complete mathematical assistant: sets,
moved-node cross-step identity, irreducible quadratics with a linear term,
no-real-solution traces, root-multiplicity reporting, complete type/operand
validation, unexecuted fuzz targets, input declaration/assignment syntax,
general symbolic radical simplification, full multivariate and higher-degree
irreducible factorization, and the desktop workspace are still missing. The
v0.0.1 exponent simplification defect is fixed and covered by regression
tests.
