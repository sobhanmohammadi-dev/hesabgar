# Feature implementation matrix

- Status: updated for hesabgar v0.6.0 branch / Tusi 0.4.0 / hesabgar-core 0.5.0 / hesabgar-workspace 0.6.0 / hesabgar-desktop 0.6.0
- Date: 2027-01-01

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
| M14 | Sets | Implemented within finite-set scope: canonical `Set` of symbolic expressions, set literals `{...}`, duplicate removal and canonical order, equality, `cardinality`/`len`, `is_empty`, `{}`/`∅`, `Context::parse_set`, `tusi-set-v1:` serialization; no sets of sets, infinite sets, complement, symmetric difference, or set-builder notation | `tests/sets.rs`, set properties in `tests/properties.rs` | Normalization, duplicates, empty/singleton, serialization, errors, limits tested | `set::parse`, `set::union`, `set::intersection`, `set::difference`, `set::membership`, `set::subset`, `set::serialize_roundtrip` | Yes (`MATHEMATICAL_SEMANTICS.md`, `INPUT_GRAMMAR.md`) | Implemented within documented scope |
| M15 | Set difference | Implemented: `Set::difference` and parser `\`/`-` with left-associative precedence and intersection binding tighter; difference is subset of the left set and disjoint from the right set in property tests | `tests/sets.rs`, `finite_set_operations_are_canonical` | API, parser precedence, laws tested | `set::difference` | Yes | Implemented within documented scope |
| M16 | Intersection and union | Implemented: `Set::union`, `Set::intersection`, parser `∪`/`∩` with intersection higher precedence than union; commutativity and idempotence property-tested | `tests/sets.rs`, set properties | API, parser precedence, laws tested | `set::union`, `set::intersection` | Yes | Implemented within documented scope |
| M17 | Subset relationships | Implemented: `Set::is_subset`, `is_proper_subset`, `is_superset`, `is_proper_superset`; `Context::evaluate_set_relation` supports `⊆`, `⊂`, `⊇`, `⊃`, `=`, `!=`, `≠` between sets; relation results agree with methods in property tests | `tests/sets.rs`, `finite_set_relations_match_operations` | API and parser relation forms tested | `set::subset` benchmark covers subset check with union | Yes | Implemented within documented scope |
| M18 | Membership | Implemented: `Set::contains` and `Context::evaluate_set_relation` for `∈` and `∉` between an expression and a set; non-membership is the negation of canonical membership | `tests/sets.rs`, set relation property test | API and parser membership/non-membership tested | `set::membership` | Yes | Implemented within documented scope |

## Cross-cutting requirements

| Area | State | Evidence |
| --- | --- | --- |
| Exact vs approximate separation | Implemented | `ExactScalar`/`ApproximateScalar`, `Float` not `Field`, `Value` exact/approximate; tests |
| Internal precision vs display precision | Implemented | `DisplayPolicy` formats exact rationals and approximate floats without changing exact internal values; `Value::format` and `FormattedNumber { text, exact }` separate exact results from rounded display results |
| Numeric display defaults (6 places, HalfEven, trim zeros) | Implemented | `DisplayPolicy::DEFAULT` uses 6 decimal places, `HalfEven`, and trailing-zero trimming; tests in `tests/display.rs` |
| Input normalization / Unicode / Persian-Arabic digits | Implemented with documented rule set | Normalizes Persian/Arabic-Indic digits, `٫`, `×`/`·`/`⋅`, `÷`, `−`, `≠`/`≤`/`≥`, superscripts, `π` to `pi`, and `√`; errors keep original byte positions; tests in `tests/symbolic.rs` |
| Implicit multiplication | Implemented with documented rule | `2x`, `2(x + 1)`, `(x + 1)(x - 1)`, `2sin(x)`, and `2root(8, 3)`; adjacent numbers rejected; `x(x + 1)` stays a function call |
| Equation syntax in parser | Partial | `Context::parse_relation` and `parse_equation` parse single relations/equations; `Context::parse` remains expression-only; no chained relations |
| Set syntax in parser | Implemented within documented scope | `Context::parse_set` parses finite set literals/expressions (`{}`, `∅`, `∪`, `∩`, `\`, `-`); `Context::evaluate_set_relation` parses `∈`, `∉`, `=`, `!=`/`≠`, `⊆`, `⊂`, `⊇`, `⊃`; `Context::parse` remains expression-only and rejects set notation with a message naming the set entry points |
| Operator precedence | Implemented | `tests/symbolic.rs` precedence tests |
| Function argument validation | Partial | Built-in arity enforced at parse; user functions accept any >=1 argument |
| Semantic/domain validation stage | Partial | Standalone `Context::validate*` checks known domain errors, division by known zero, built-in arity, unsupported user functions, and undefined symbols in scope mode; validation is conservative and has no complete type/operand model or AST spans |
| Resource limits | Implemented | Input length, tokens, depth, nodes, expansion terms, simplify passes, set literal elements, and per-step `CancelToken` cancellation; tests |
| Structured diagnostics | Partial | `Diagnostic`, `DiagnosticCode` (`E001`–`E007`), `DiagnosticSeverity`, `Span`, and suggestion support for validation/scope; `ParseError` still uses position/reason without codes, end spans, or suggestions; validator diagnostics are not span-attached yet |
| Step-by-step solving API | Implemented within documented scope | v0.3.0 adds `Step`, `StepId`, `RuleId`, `ChangedRegion`, `Operation`, `MathematicalRule`, `Condition`, `Verification`, `FinalVerification`, `MathState`, `SolveResult`, `SharedNode`, `CancelToken`, and `Context::solve_with_steps` for rational linear and supported nonlinear equations in one target symbol; step/result serialization using `tusi-step-v1:` JSON with span round-trips; `SolveRequest` with `ExplanationLevel`, limits, and cancellation via `Context::solve_request`; deferred-arithmetic display state gives the four-step `2*x + 5 = 15` trace; nonlinear traces factor rational-linear polynomials, emit `CandidateSolution` steps with `CandidateNeedsCheck`, verify roots against the original equation (`x^2 = 4`, `x^3 = x`), handle repeated roots, and support verifiable irrational quadratic roots via `quadratic-formula` (`x^2 = 2`, `x^2 = 8`); moved-node cross-step identity, irreducible quadratics with a linear term, and no-real-solution traces remain missing |
| AST node IDs / changed regions | Partial | `Expr::node_ids()` returns deterministic state-local `NodeIdMap` with pre-order `NodeId`s, child paths, subtrees, and lookups; step traces include `ChangedRegion` with side-qualified `RegionNodeId` values (`lhs:1`, `rhs:1`) for changed after-state roots and parsed original-byte spans carried through derived states; `Step::shared_nodes` links unchanged subtrees across a step by side, path, and canonical value; moved nodes are not linked yet |
| Display-state arithmetic | Partial | `DisplayEquation`, `DisplayExpr`, and `DisplayOp` keep one deferred binary arithmetic operation for numeric operands; serialization round-trips the display state; no general deferred expression simplification |
| Equation solution verification against original | Partial | Denominator root filtering in `Context::solve` plus linear and nonlinear trace verification by substitution into the original equation in `Context::solve_with_steps`, including verifiable irrational quadratic candidates; general irrational/higher-degree trace verification is still missing |
| Finite set operations | Implemented within documented scope | `Set` at `tusi::Set` / `tusi::set` with canonical `Expr` elements, equality, cardinality, membership, union, intersection, difference, subset/superset methods, `Context::parse_set`, `Context::evaluate_set_relation`, and `tusi-set-v1:` serialization; no infinite sets, sets of sets, complement, symmetric difference, or set-builder notation |
| Symbolic serialization | Implemented | `tusi-expr-v1:` prefix with round-trip tests; `tusi-set-v1:` set serialization round-trips through `Context::deserialize_set` |
| Step/result serialization | Partial | `Step::serialize`, `SolveResult::serialize`, `Context::deserialize_step`, `Context::deserialize_solve_result`, and `STEP_SERIALIZATION_PREFIX` (`tusi-step-v1:`) use compact JSON with round-trip tests including state side spans; `hesabgar-core` solve responses expose per-step and full-result `tusi-step-v1:` documents; non-null `MathError` payloads cannot be deserialized |
| Application services | Implemented within documented scope | `hesabgar-core` 0.5.0 provides typed `ServiceRequest`/`ServiceResponse`/`ServiceResult`, `Service` execution for evaluate/expression/solve/set/set-relation requests, Tusi public-API-only integration, diagnostics mapping, stable error kinds, `hesabgar-service-v1:` strict JSON contracts, `execute_serialized`, and embedded Tusi serialization; tests in `crates/hesabgar-core/tests/service.rs` (8) and `contract_properties.rs` (1 property test, 64 cases); validator diagnostics currently have `null` spans; desktop workspace previews consume the service through the workspace crate |
| Workspace document serialization | Implemented within documented scope | `hesabgar-workspace` 0.6.0 provides `Workspace`, `WorkspaceObject`, stable monotonic `ObjectId`, kinds expression/equation/set/note, position/size/z-order, bounds and limits, structural `validate`, and strict versioned `hesabgar-workspace-v1:` JSON serialization with schema and invariant validation on load; tests in `crates/hesabgar-workspace/tests/workspace.rs` and 2 property tests in `workspace_properties.rs` |
| Desktop application | Partial: implemented foundation, GUI not visually run | `apps/hesabgar-desktop` 0.6.0 uses `egui`/`eframe` 0.32.3 (ADR-0011) with toolbar, toolbox/palette, grid canvas, inspector, and status bar; object add/select/drag/snap/front/delete, pan, wheel zoom, expression composition, title/content editing, validation previews, and fixed-file Save/Load exist; app compiles, 2 unit tests and portable workspace tests pass, but visual rendering and pointer/keyboard/wheel interaction were not exercised in the headless cloud environment; no wires, undo/redo, animations, accessibility, or native file dialog yet |
| Cross-platform core | Implemented | `tusi`, `hesabgar-core`, and `hesabgar-workspace` use only portable Rust/std with no UI/OS deps and no `unsafe`; desktop GUI dependencies are confined to `apps/hesabgar-desktop`; local Linux x86_64 checks passed with Rust 1.101.0 and `cargo +1.85.0 check`; GUI not launched
| Fuzz testing | Partial | `fuzz/` has `cargo-fuzz` targets for expression parsing, relation parsing, and deserialization; excluded from workspace and not executed yet because cargo-fuzz/nightly were unavailable; token-soup parser property test passes |
| Differential testing | Missing | SymPy/SymEngine script is benchmark-only |
| Golden transformation tests | Partial | Linear trace, four-step unevaluated arithmetic `2*x + 5 = 15`, nonlinear `x^2 = 4` candidate trace, irrational `x^2 = 2` and `x^2 = 8` formula traces, source spans, cancellation, cross-step shared-node, and serialization tests exist in `tests/steps.rs`; broader polynomial golden cases are still missing |
| Benchmarks | Partial | 4 custom benchmark binaries; archived v0.4.0 data, local v0.0.1, v0.0.2, and v0.2.0 symbolic runs; v0.4.0 adds `sets` benchmark cases (parse, union, intersection, difference, membership, subset, serialize round-trip); no step/result benchmarks |
| CI | Configuration complete in v0.0.1 | Workflows at root for main/v0.* and MSRV 1.85; not executed by Actions in this session |
| Security | Good baseline | No `unsafe` in workspace crate sources; `tusi`, `hesabgar-core`, and `hesabgar-workspace` have no external runtime deps beyond path crates; desktop app pins eframe 0.32.3 with an MSRV-compatible lockfile; RustSec `cargo audit` not run locally |

## Summary

Tusi 0.4.0 with the v0.1.0 through v0.3.0 changes has a solid exact-arithmetic
and refined symbolic foundation. Real nth roots, rational-exponent evaluation, display
precision/rounding, the parser/normalization layer, scope/validation
diagnostics, and state-local node identity are implemented and tested.
`v0.2.0`, `v0.3.0`, `v0.4.0`, `v0.5.0`, and `v0.6.0` are complete: seven
reusable algebraic identity rules apply in both directions, checked
factorization extracts content, multivariate common monomials, and rational
linear factors, bounded radical extraction, rationalization, and products are
implemented, the step API emits linear, nonlinear, repeated-root, and
verifiable irrational quadratic traces with source spans, serialization,
cancellation, and original-equation verification, finite sets support
canonical literals, membership, equality, cardinality, union, intersection,
difference, subset/superset relations, and versioned serialization,
`hesabgar-core` provides the public-API-only application service boundary
with typed requests/responses, diagnostics integration, embedded Tusi
transformation serialization, and versioned `hesabgar-service-v1:` contracts,
and `hesabgar-workspace` plus `apps/hesabgar-desktop` provide the visual
workspace foundation with stable object IDs, a separate versioned
`hesabgar-workspace-v1:` document, viewport/grid layout, toolbox and
expression composition, canvas drag/pan/zoom, inspector previews, and
Save/Load. The project is not yet a complete mathematical assistant:
infinite sets, sets of sets, universal and complement operations,
moved-node cross-step identity, irreducible quadratics with a linear term,
no-real-solution traces, root-multiplicity reporting, complete
type/operand validation, unexecuted fuzz targets, input declaration/assignment
syntax, general symbolic radical simplification, full multivariate and
higher-degree irreducible factorization, validator diagnostic spans, visual
connection wires, automatic graph layout, undo/redo, animations,
accessibility, native file dialogs, and visual desktop GUI verification are
still missing. The v0.0.1 exponent simplification defect is fixed and
covered by regression tests.
