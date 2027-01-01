# Mathematical semantics

- Status: actual behavior in Tusi 0.4.0 at hesabgar v0.4.0 branch
- Date: 2027-01-01

This document describes what the current engine does. Capabilities listed as
missing are not implemented. Do not treat planned behavior as present.

## 1. Number systems and numeric representation

| Concept | Representation | Status |
| --- | --- | --- |
| Natural / whole numbers | No separate type; use `BigInt` or `i128` with non-negative values | Partial: not a distinct type |
| Integers | `BigInt` (arbitrary precision), `i128` in some APIs | Implemented |
| Rationals | `Rational` (`i128` numerator/denominator) and `BigRational` (arbitrary precision) | Implemented |
| Exact fractions | Canonical `p/q`, `q > 0`, `gcd(|p|, q) = 1`, zero is `0/1` | Implemented |
| Decimal literals | Parsed as exact rationals: `0.25 -> 1/4`, `digits.digits` only | Implemented |
| Real numbers | Symbolic expressions only; no dedicated real-number type | Partial |
| Irrational values | Symbolic `sqrt` and `root(radicand, index)`; exact when the radicand is a perfect rational power; bounded approximate real roots | Implemented in real scope |
| Approximate values | `Float` (finite IEEE 754 binary64), `Interval` (closed, outward widened), `ErrorBound` | Implemented |
| Complex numbers | `Complex<T>` numeric type; `Complex<Rational>` is exact and a `Field` | Numeric only; no complex symbolic domain |

Behavior details:

- `Rational` and `BigRational` operators (`+`, `-`, `*`, `/`, `-x`) panic on
  the documented error cases (overflow or division by zero). Use the
  checked methods for `MathError` results. `BigInt` and `BigRational`
  arithmetic cannot overflow; `/` and `%` panic only on a zero divisor.
- `Float::new` rejects NaN and infinity with `MathError::Domain`.
  Arithmetic returns `MathError::DivisionByZero` for division by zero and
  `MathError::Overflow` for non-finite results. `Float` is
  `ApproximateScalar` only and does not implement `Ring` or `Field`.
- `Interval` endpoints are finite with `lo <= hi`. Add/sub/mul/div widen
  each computed bound by one representable value outward. Division by an
  interval containing zero returns `MathError::DivisionByZero`.
- `PrecisionPolicy` validates relative tolerance in `[0, 1]` and
  non-negative absolute tolerance, and implements approximate equality of
  finite `f64` values.
- `DisplayPolicy` controls display only. It stores decimal places
  (default 6, maximum 100), a `RoundingMode`, and a trailing-zero flag
  (default trimmed). `format_rational` uses exact integer arithmetic to
  round `p/q`; `format_float` converts the binary64 value to its exact
  rational value before rounding. Both return
  `FormattedNumber { text, exact }`; `exact` is false after any rounding
  loss and always false for approximate inputs.
- Decimal input in the symbolic parser is exact: after Unicode
  normalization (Persian/Arabic-Indic digits, `٫` decimal separator), the
  tokenizer converts `digits.digits` to an integer numerator over
  `10^fraction_len` and reduces it through `BigRational`.
- **Constants policy:** `π` normalizes to the ordinary symbol `pi`. There
  is no built-in numeric approximation or constant evaluation for `pi`;
  `pi` obeys the same symbol, assignment, and assumption rules as any other
  symbol.
- There is no silent conversion of exact values to approximate values in
  symbolic evaluation: `Context::eval` uses exact mode when the assignment
  is empty or contains only exact values, and approximate mode only when an
  approximate assignment is present. Callers can call `eval_exact` or
  `eval_approx` explicitly.

## 2. Arithmetic and canonical expressions

`Expr` is canonical:

- numeric literals are exact `BigInt` or non-integer `BigRational`;
- sums are flattened, like terms are combined, zero terms removed, terms
  sorted by total structural order;
- products are flattened, numeric coefficients folded and placed first,
  powers of the same base combined, factors sorted;
- `x^0 -> 1`, `x^1 -> x`, `0^0 -> 1` by documented algebraic convention,
  `0^n -> 0` for positive numeric exponents;
- a literal division by zero (`1/0`, `0^-1`) is rejected by the parser as a
  syntax error;
- formal power cancellation in products (`x * x^-1 -> 1`) is performed by
  canonicalization. The documented contract is equivalence where all
  divisions and functions are defined; evaluating at a zero base with a
  negative exponent returns `MathError::DivisionByZero`.

Arithmetic operations on expressions are structural and exact; no floating
point is used in symbolic canonicalization. Polynomial coefficients are
`BigRational`.

Domain limits:

- Canonical numeric power folding is limited to integer exponents with
  absolute value at most 64 and values convertible to `i128`.
- Exact evaluation allows integer exponents with absolute value at most
  4096, and reduced rational exponents `p/q` with `2 <= q <= 4096` and
  `|p| <= 4096` when an exact rational `q`-th root exists. Non-perfect
  exact roots return `MathError::Unsupported`; even roots of negative values
  return `MathError::Domain` (see section 4).
- Approximate evaluation accepts integer exponents up to 4096 and reduced
  rational exponents `p/q` with `2 <= q <= 4096` and `|p| <= 4096`, using
  real odd roots for negative bases with odd `q`.
- `Polynomial::from_expr` accepts non-negative integer exponents up to
  100,000 and bounded term counts during `Context::expand`.

## 3. Unary signs, absolute value, and precedence

- Unary `+` is identity; unary `-` negates. Precedence follows the grammar:
  `-x^2` means `-(x^2)`, `^` is right-associative, and `2^-1` means
  `2^(-1) = 1/2`.
- `abs` is a built-in function. Exact numeric `abs` is evaluated.
  Simplification strips a leading negative from its argument, makes
  `abs` idempotent, and uses symbol assumptions:
  - positive symbol -> `abs(x) -> x`;
  - negative symbol -> `abs(x) -> -x`;
  - otherwise `abs(x)` stays unevaluated.
- `abs` of a product or sum is not simplified by sign reasoning, and
  `abs(x*y)` remains unevaluated even with assumptions.
- Differentiation of `abs` is supported only when its argument is constant;
  otherwise it returns `MathError::Unsupported`.

## 4. Radicals and powers

Implemented:

- `sqrt` is the square-root form; `root(radicand, index)` is the general
  real-root form with integer literal index `2..=4096`. `cbrt(x)` is an
  alias for `root(x, 3)`, and `root(x, 2)` canonicalizes to `sqrt(x)`.
- `root` prints as `root(radicand, index)` and round-trips through the
  parser and the `tusi-expr-v1:` serialization prefix.
- Exact roots are evaluated when the radicand is a perfect rational
  `index`-th power: `root(8, 3) -> 2`, `root(-27, 3) -> -3`, and
  `root(1/64, 3) -> 1/4`. `sqrt` and even-index roots of negative numbers
  return `MathError::Domain` in exact and approximate evaluation. Odd-index
  roots allow negative radicands.
- A non-perfect root remains symbolic and exact evaluation returns
  `MathError::Unsupported`. Approximate evaluation computes a real root
  with a derivative-based error bound `root / (index * x)` and rejects a
  nonzero input bound at zero.
- Simplification evaluates exact numeric roots; `root(0, n) -> 0` and
  `root(1, n) -> 1`; `root(x^k, n) -> x^(k/n)` for odd `n` when `k` is a
  positive multiple of `n`; even `n` uses assumptions (`positive -> x^(k/n)`,
  `negative -> (-x)^(k/n)`, `real -> abs(x)^(k/n)`, unknown unchanged).
  `sqrt(x^2)` keeps its assumption-aware rule.
- Partial numeric radical extraction runs during simplification for a
  rational radicand whose positive numerator and denominator are at most
  `1_000_000_000`. Prime factorization extracts perfect `index`-th power
  factors from numerator and denominator independently and places the exact
  rational coefficient outside the radical. Examples: `sqrt(8) -> 2*sqrt(2)`,
  `sqrt(72) -> 6*sqrt(2)`, `sqrt(8/9) -> 2/3*sqrt(2)`,
  `root(72, 3) -> 2*root(9, 3)`, and `root(-16, 3) -> -2*root(2, 3)`.
  Negative radicands are simplified only for odd indices; even roots of
  negatives stay unchanged.
- Numeric square roots also rationalize and combine within the same bound.
  When the remaining denominator after extraction is greater than one and
  `numerator * denominator <= 1_000_000_000`, simplification multiplies
  numerator and denominator by it: `sqrt(2/3) -> 1/3*sqrt(6)` and
  `sqrt(3/2) -> 1/2*sqrt(6)`. A reciprocal of a positive numeric square-root
  factor is rationalized: `1/sqrt(2) -> 1/2*sqrt(2)` and `1/sqrt(8) ->
  1/4*sqrt(2)`. In a product, positive numeric square-root factors combine
  as `sqrt(a)*sqrt(b) = sqrt(a*b)` while the product stays in bounds:
  `sqrt(2)*sqrt(3) -> sqrt(6)` and `sqrt(2)/sqrt(3) -> 1/3*sqrt(6)`.
  Negative square roots are not combined and odd roots are not rationalized.
- A reciprocal of a numeric two-term denominator is rationalized by its
  conjugate when each term is a rational number or a rational multiple of a
  positive numeric square root: `(a + b) * (a - b) = a^2 - b^2` removes the
  radicals. Examples: `1/(1 + sqrt(2)) -> -1 + sqrt(2)`,
  `1/(sqrt(3) - sqrt(2)) -> sqrt(2) + sqrt(3)`, and `1/(2*sqrt(2) + 1) ->
  -1/7 + 2/7*sqrt(2)`. Denominators with symbols stay unchanged because
  multiplying by a conjugate could add excluded values to the domain.
  Multi-term denominators, odd-root conjugates, symbolic radicand
  extraction, and larger radicands stay unchanged.
- Exact rational-exponent evaluation uses the reduced exponent `p/q` with
  `2 <= q <= 4096` and `|p| <= 4096`. It computes the exact rational
  `q`-th root when one exists and raises that root to `p`. Examples:
  `8^(1/3) -> 2`, `8^(2/3) -> 4`, `(-8)^(1/3) -> -2`, and
  `(-8)^(2/3) -> 4`. A negative base with even `q` returns
  `MathError::Domain`; a positive base without an exact root returns
  `MathError::Unsupported` in exact mode.
- Approximate evaluation of rational exponents works for positive bases
  and for negative bases with odd `q` (real odd root); it returns a value
  with a derivative-based error bound. `(-4)^(1/2)` returns
  `MathError::Domain`. Simplification replaces numeric rational powers by
  their exact rational value when it exists.
- `0^0` is `1` by the documented algebraic convention. `0` to a negative
  numeric exponent is rejected by the parser; evaluation returns
  `MathError::DivisionByZero` for a zero base with negative exponent.
  `0^(3/2) -> 0`.
- **Guarded nested powers (fixed in v0.0.2):** `simplify_pow` combines
  nested numeric exponents `(a^b)^c -> a^(b*c)` only when both exponents
  are integers or when the inner base is known positive. `(x^2)^(1/2)`
  now stays unchanged for an unknown or merely real `x`; it becomes `x`
  only when `x` is known positive. `sqrt(x^2)` still uses the separate
  assumption-aware rule. Regression tests are in `tests/symbolic.rs`.
- **Identity rules (v0.2.0 slice):** `IdentityId` names seven polynomial
  identities: square of sum, square of difference, difference of squares,
  cube of sum, cube of difference, sum of cubes, and difference of cubes.
  `IdentityRule` pairs an identity with `IdentityDirection::Expand` or
  `IdentityDirection::Factor`. `IdentityRule::recognize` returns an
  `IdentityMatch` with `input` and `replacement`; `apply` returns the
  replacement.   `Context::recognize_identities` tries every rule in both
  directions on the whole expression, and `Context::apply_identity` applies
  one rule. `IdentityRule::rewrite` applies one rule bottom-up across
  subexpressions and repeats until stable or `max_passes`; the result is
  deterministic and bounded. `Context::apply_identity_recursive` uses
  `max_simplify_passes`. For example, factoring `x^4 - 1` recursively with
  the difference-of-squares rule produces linear and quadratic factors.
  Matching is exact on canonical expressions. The identities hold for all
  commuting values, so no symbol assumptions are needed. Common coefficients
  that are exact squares or cubes are recognized, for example `4*x^2 - 9`
  and `8*x^3 + 27`. `Context::simplify` does not automatically apply these
  identity rules.
- `Polynomial::from_expr` and equation solving reject `root` expressions
  with `MathError::Unsupported`; differentiation and basic integration
  support `root` via the power rule.

## 5. Variables, assumptions, and assignments

- A `Symbol` name starts with an ASCII letter or `_` and continues with
  ASCII letters, digits, or `_`. Names are case-sensitive.
- A `SymbolAssumptions` value records known predicates: complex, real,
  rational, integer, positive, negative, nonzero. Unknown predicates are
  `false`, meaning "not known", not "false". Each builder adds implications
  (for example positive implies real, complex, and nonzero; integer implies
  rational, real, and complex). Positive/negative builders clear the
  opposite sign.
- `Assignment` maps symbols to `Value::Exact(BigRational)` or
  `Value::Approximate { value: Float, bound: ErrorBound }`. It supports
  insert, get, contains, len, is_empty, and builder helpers.
- Unassigned symbols in evaluation return `MathError::Domain`.
- Expressions may contain unassigned symbols; they remain symbolic until
  evaluation, substitution, or solving.
- `Scope` stores declarations for symbols: a `VariableDeclaration` has
  `SymbolAssumptions` and an optional `Value`. `declare` adds compatible
  assumptions or returns a `Diagnostic` with code `DeclarationConflict`
  when signs contradict or a new assumption conflicts with an assigned
  value. `assign` validates the value against declared assumptions; if the
  symbol is undeclared, it infers assumptions from the value. `Scope`
  exposes `declaration`, `assumptions`, `value`, `contains`, `is_assigned`,
  `len`, `is_empty`, `symbols`, and `assignment()`. Its `Assignment` export
  preserves exact and approximate values, including error bounds.
- Inferred assumptions: exact nonzero values imply rational (or integer
  when integral), real, complex, and their sign; zero implies rational,
  real, and complex; approximate values imply real and a sign only when the
  value is larger than its error bound, and never imply rational or
  integer. Approximate values cannot be assigned when rational or integer
  assumptions are declared.
- There is no variable declaration or assignment statement in input text;
  scopes are a Rust API. Solving takes a target `Symbol` and treats other
  symbols as unsupported in the current solver.

### Semantic validation and diagnostics

- `Context::validate(&expr)` checks known domain errors, division by a
  known zero value, built-in arity, and unsupported user-defined functions
  while allowing free symbols. It returns `Vec<Diagnostic>`; an empty
  vector means no problem was found.
- `Context::validate_with_scope(&expr, &scope)` additionally reports
  undefined symbols: a symbol is known when it is declared in the scope or
  has assumptions in the context. Each undefined symbol is reported once.
- `Context::validate_relation` and `Context::validate_equation` validate
  both sides of a parsed relation/equation. Relation structure rules are
  enforced by the parser.
- Known domain checks use exact literals and exact values assigned in the
  scope for `sqrt`/even-root radicands, `log` arguments, rational-power
  bases with even denominator, and division by a zero base. Validation is
  conservative and does not fold arbitrary constant expressions or infer
  domains of composite expressions.
- `Diagnostic` carries a `DiagnosticCode` (`E001`–`E007`), severity,
  message, optional `Span`, and optional suggestion. The validator is
  standalone and does not replace evaluation's `MathError` checks.

## 6. Expressions, equations, and problems

- `Expr` is a mathematical expression without an equality relation.
- `Expr::node_ids()` returns a `NodeIdMap` that assigns deterministic
  pre-order `NodeId` values from `1` to a single expression state. Child
  paths use zero-based indices in canonical child order: sorted sum terms
  or product factors, `[base, exponent]` for powers, `[radicand]` for
  roots, and stored arguments for functions. The map exposes root ID, all
  IDs, path lookup, subtree lookup, and ID-at-path lookup. It is an
  overlay: expression equality, hashing, printing, and serialization do not
  change. IDs are state-local and do not yet track nodes across steps.
- `Equation::new(lhs, rhs)` stores two expressions and exposes `lhs()`,
  `rhs()`, optional original-byte `lhs_span()`/`rhs_span()` from text
  parsing, and `difference()` (`lhs - rhs`).
- `Context::parse_relation` parses one relation into `Relation { lhs,
  operator, rhs }` with operators `=`, `!=`, `<`, `<=`, `>`, `>=` and their
  ASCII/Unicode forms. `Context::parse_equation` requires `=` and returns
  an `Equation`. Chained relations are not supported. `Context::parse`
  remains expression-only and rejects relation operators.
- Set notation is not implemented. The lexer recognizes set characters and
  returns `set notation is not supported yet` from the parser.
- `SolutionSet` is `Empty`, `Finite(Vec<Expr>)`, `AllReals`, or
  `AllRealsExcept(Vec<Expr>)`. Solving is currently over the real numbers
  and returns exact rational roots or symbolic quadratic `sqrt` roots.
- There is no structured `Problem` type for multiple objects, constraints,
  assumptions, and objectives.
- An equation is never reduced by  evaluating each side independently and
  discarding the relation; solving computes `lhs - rhs` as a rational
  function and solves the resulting numerator while excluding denominator
  roots.

## 7. Simplification, identities, expansion, and factorization

- `Context::simplify` runs guarded bottom-up rewriting with a pass limit
  (default 16). Implemented rules: basic canonical folding; `sin`/`cos`/
  `tan` zero values and odd symmetry; `exp(0)`, `log(1)`; `exp(log(x))` for
  positive argument; `log(exp(x))` for real argument; `log(x^n)` for
  positive base and numeric exponent; `log(x*y)` for positive factors;
  exact `sqrt`; exact numeric `root`; `root(x^k, n)` by parity and
  assumption rules; `sqrt(x^2)` by assumption; guarded nested-power
  combination (section 4); exact numeric rational powers; `abs` rules in
  section 3.
- Rules requiring an unknown assumption are not applied.
- There are no reusable identity objects and no identity recognition API.
  Expansion computes polynomials; it does not report that a specific named
  identity was applied.
- `Context::expand` converts to `Polynomial` and back to canonical `Expr`.
  It supports polynomial expressions with non-negative integer exponents
  and bounded terms. Non-polynomial expressions (functions, negative or
  non-integer exponents) return `MathError::Unsupported`.
- `Polynomial` supports sparse multivariate add/sub/mul/neg, degree,
  degree_in, constant_term, term_count, variables, from_expr, to_expr.
- Univariate only: monic `gcd`, exact `div_exact`, rational roots bound by
  coefficient magnitudes up to 10^9 and 50,000 candidates, division by
  `x - root`, and `factor`.
- `Polynomial::factor` returns factors with leading coefficient one for a
  univariate polynomial: powers of `x`, all rational linear factors, and one
  remaining factor of degree two or more. The product of the returned
  factors equals the monic form, not necessarily the original polynomial;
  the leading coefficient (content) is not returned. For example
  `factor(2*x^2 - 2)` returns `[x + 1, x - 1]`. For a multivariate
  polynomial it extracts common monomial factors, then factors a remaining
  univariate factor recursively; a remaining multivariate factor stays
  whole.
- `Polynomial::factor_with_content` returns a `Factorization` with an
  explicit content (the leading coefficient), factors with leading
  coefficient one repeated for multiplicity, and an empty factor list for a
  nonzero constant. It checks `content * product(factors) == self` by
  polynomial multiplication before returning. `Factorization::product`,
  `verify`, and `to_expr` expose the checked result. For example
  `2*x^2 - 2` has content `2` and two linear factors; `6*x^2 + 12*x + 6`
  has content `6` and two `x + 1` factors; `2*x^2*y + 2*x*y^2` has content
  `2` and factors `x`, `y`, and `x + y`; `x^3*y - x*y` factors into `x`, `y`,
  `x - 1`, and `x + 1`. `Context::factor` converts a polynomial expression
  to a canonical factored expression and returns `MathError::Unsupported`
  for non-polynomial inputs, root-search bounds, or failed verification. A
  remaining factor of degree two or more stays as one factor; further
  irreducible factorization is not implemented. The zero polynomial returns
  `MathError::Domain`.

## 8. Evaluation

- Exact evaluation (`eval_exact`) returns `BigRational`.
  - Symbols must be assigned exact values.
  - Integer powers up to absolute value 4096 and exact rational powers
    with the limits in section 4 are computed exactly.
  - Built-in functions have only special exact values: `abs` of any exact
    argument, `sqrt` of a perfect rational square, `sin(0)`, `tan(0)`,
    `cos(0)`, `exp(0)`, `log(1)`; other exact function values return
    `MathError::Unsupported`.
  - `root` is exact when the radicand is a perfect rational power;
    otherwise it returns `MathError::Unsupported`, or `MathError::Domain`
    for an even root of a negative value.
  - User-defined functions return `MathError::Unsupported`.
- Approximate evaluation (`eval_approx`) returns `(Float, ErrorBound)`.
  - Exact assignments and literals are converted to `f64` with a
    conservative absolute rounding bound.
  - Arithmetic propagates bounds with interval-style products and upward
    rounding margins.
  - Functions use derivative-based bounds with rounding margins:
    `sin`/`cos` (|cos|, |sin| <= 1), `tan` (sec^2), `exp` (exp),
    `log` (1/x, positive domain), `sqrt` (1/(2*sqrt(x)), non-negative
    domain; rejects nonzero input bound at zero), `root` (real odd/even
    domain; derivative `root / (index * x)`), rational powers
    (`|p/q| * |x|^(p/q) / |x|`), `abs`.
  - `sqrt`, `root`, rational powers with excluded negative bases, or `log`
    of a disallowed value return `MathError::Domain`; division by zero
    returns `MathError::DivisionByZero`.
  - Bounds are conservative in intent but are not formally verified by a
    proof assistant. Tests cover selected cases and general interval
    enclosure properties.
- Differentiation: sums, products, powers with constant exponent,
  exponential rules when a variable exponent has a positive base and real
  context, chain rule for `sin`, `cos`, `tan`, `exp`, `log`, `sqrt`,
  and `root`; `abs` only for constant argument. Other functions and
  `abs(x)` return `MathError::Unsupported`. User-defined functions
  unsupported.
- Integration: constants, powers of linear expressions, `1/x`, and `sin`,
  `cos`, `exp`, `log`, `sqrt`, `root` of linear expressions. Other
  integrands return `MathError::Unsupported`. Integration is a basic rule
  engine, not a general integration algorithm.
- Limits: constants; rational functions at finite points and at infinity;
  pole side determination by testing 60 dyadic offsets; finite `0/0`
  quotients by L'Hopital up to 8 steps. One-sided limits, series methods,
  and non-rational transcendental limits beyond L'Hopital cases return
  `MathError::Unsupported`. Result is `Finite(Expr)`,
  `PositiveInfinity`, `NegativeInfinity`, or `DoesNotExist`.

## 9. Equation and root solving

- `Context::solve(equation, symbol)` works over the reals for polynomial
  and rational equations in one variable.
- It forms `lhs - rhs`, converts to a rational function, requires nonzero
  denominator, multiplies out, cancels the GCD of numerator and denominator,
  and solves the reduced numerator.
- A zero numerator yields `AllReals` or `AllRealsExcept` roots of the
  original denominator.
- Graphically:
  - degree 1 -> one rational root;
  - degree 2 -> exact rational roots, one repeated root, or two symbolic
    roots `(-b +/- sqrt(D)) / (2a)` when `D > 0` is not a perfect rational
    square; `D < 0` -> `Empty` (no real roots);
  - degree > 2 -> extract rational roots and divide by linear factors; if
    the remaining polynomial has degree <= 2, solve it; otherwise return
    `MathError::Unsupported`.
- Rational roots are deduplicated; root multiplicity is not reported.
- Core `Context::solve` candidate roots are filtered against the original
  denominator. `Context::solve_with_steps` additionally verifies every
  emitted linear, rational-factor, repeated-root, and verifiable irrational
  quadratic candidate by substitution into the original equation; supported
  irrational quadratic traces are returned only when each simplified root
  verifies.
- `Context::solve_linear_system` uses exact rational Gauss-Jordan
  elimination. Each equation must be linear in the given symbols (degree at
  most 1) with no other symbols. Result is `Empty`, `Unique(map)`, or
  `Infinite`; infinite systems do not include a parametric solution.
- `Polynomial::rational_roots` returns all distinct rational roots of a
  univariate polynomial within the stated coefficient bounds.

## 10. Sets

Implemented in v0.4.0 within finite-set scope:

- `Set` (re-exported at the crate root and in `tusi::set`) stores a finite
  `BTreeSet` of canonical `Expr` elements. Canonical expression equality
  removes duplicates after normalization, and elements are stored and
  displayed in canonical expression order. Two sets are equal when their
  canonical elements are equal. The empty set displays as `{}`.
- Set literals `{expr, ...}` are parsed by `Context::parse_set`. `{}` and
  `∅` both produce the empty set. A literal cannot contain a nested set
  because elements are expressions only.
- Set expressions combine set atoms with union `∪`, intersection `∩`, and
  difference `\` or `-`. Intersection has higher precedence than union and
  difference; union and difference are left-associative. Results are
  canonical literal sets, so display prints the normalized result.
- `Set::len` and `Set::cardinality` return the element count;
  `Set::is_empty` tests the empty set; `Set::contains` tests membership.
  `Context::evaluate_set_relation` parses and evaluates `expr ∈ set` and
  `expr ∉ set`; the result is membership or its negation.
- Set equality and inclusion: `Set::is_subset`, `is_proper_subset`,
  `is_superset`, and `is_proper_superset` compare canonical elements.
  `Context::evaluate_set_relation` parses and evaluates `=`, `!=`/`≠`,
  `⊆`, `⊂`, `⊇`, and `⊃` between two sets.
- `Set::union`, `Set::intersection`, and `Set::difference` implement M15 and
  M16. `Set::insert` and `Set::extend` preserve canonical order and ignore
  duplicates.
- Set serialization uses `SET_SERIALIZATION_PREFIX` (`tusi-set-v1:`) plus
  canonical set text. `Set::serialize` writes it and
  `Context::deserialize_set` parses it back with the context limits.
- `Limits::max_set_elements` limits the number of parsed literal elements
  before duplicates are removed; exceeding it returns
  `ParseError::Limit { limit: "set elements" }`.

Documented limits: elements are symbolic expressions, not sets. Sets of sets,
infinite sets, universal set and complement, symmetric difference,
set-builder notation, and equation-solving over sets are not implemented.
Set operations return results directly; they do not emit step traces.

## 11. Precision, rounding, and display

Implemented:

- Internal arithmetic is exact when using `BigInt`/`BigRational`/
  `Rational`; approximate when using `Float`/`Interval`.
- `Value` distinguishes `Exact(BigRational)` from
  `Approximate { value, bound }`.
- `DisplayPolicy` (re-exported at the crate root and in `tusi::numeric`)
  stores `decimal_places`, `rounding_mode`, and `trim_trailing_zeros`.
  `DisplayPolicy::DEFAULT` uses 6 decimal places, `RoundingMode::HalfEven`,
  and `trim_trailing_zeros = true`. `DisplayPolicy::MAX_DECIMAL_PLACES` is
  100; `DisplayPolicy::new` rejects larger values with `MathError::Domain`.
- `RoundingMode` has `HalfEven`, `HalfUp` (ties away from zero),
  `TowardZero`, `Floor`, and `Ceiling`.
- `DisplayPolicy::format_rational(&BigRational)` uses exact integer
  arithmetic. It scales the rational by `10^decimal_places`, applies the
  chosen rounding rule to the quotient and remainder, trims trailing zeros
  when requested, and shows `0` rather than `-0` when rounding a negative
  value to zero. Recurring decimals are rounded correctly without binary
  floating-point error.
- `DisplayPolicy::format_float(Float)` converts the finite binary64 value
  to its exact rational value, formats it with the same policy, and always
  reports `exact = false`.
- Both formatters return `FormattedNumber { text, exact }`. `exact` is
  true only when the displayed text represents the exact input value with
  no rounding loss. Exact inputs that are rounded report `exact = false`.
- `Value::format(&DisplayPolicy)` formats an evaluated value and separates
  exact results from display-formatted results: exact values use exact
  rational rounding; approximate values always report `exact = false`.
- Symbolic expressions keep their canonical exact form (`p/q`, symbolic
  roots, and powers). Display formatting does not change internal values
  and does not round intermediate exact arithmetic.
- `Float` and `Rational` `Display` use default formatting; symbolic
  `BigRational` prints as `p/q`.

## 12. Error model

| Condition | Result |
| --- | --- |
| Syntax error in expression | `ParseError::Syntax { position, reason }` |
| Limit exceeded in parser | `ParseError::Limit { position, limit }` |
| Division by literal zero in parser | `ParseError::Syntax` |
| Division by zero in evaluation/operations | `MathError::DivisionByZero` |
| Out-of-range or non-finite arithmetic | `MathError::Overflow` |
| Domain violation (e.g. log of non-positive, sqrt or even root of negative, excluded rational-power base, unassigned symbol, invalid display places) | `MathError::Domain { operation, detail }` |
| Valid mathematics outside implemented subset | `MathError::Unsupported { operation }` |
| Operation stopped by caller cancellation | `MathError::Cancelled` |
| Unknown predicate in simplification | rule is not applied; expression remains unchanged |
| Semantic validation findings | `Diagnostic` with `DiagnosticCode`, severity, message, optional `Span`, optional suggestion |
| Scope conflict or invalid assignment | `Diagnostic` with code `DeclarationConflict` |
| Unsupported identity match | `IdentityRule::recognize` returns `None` |
| Unsupported factorization case | `MathError::Unsupported` for non-polynomial inputs, root-search bounds, or failed verification; `Domain` for zero polynomial; remaining multivariate or higher-degree factor stays whole |

Error payloads contain static operation names and short static details;
`ParseError` carries a byte position and a reason string. `Diagnostic`
provides the stable code taxonomy (`E001`–`E007`), severity, optional span,
and optional suggestion for validation and scope operations; `ParseError`
has not yet migrated to that model.
