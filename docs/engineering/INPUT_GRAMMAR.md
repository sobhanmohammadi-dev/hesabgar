# Input grammar and validation specification

- Status: parser and semantic validation implemented through hesabgar `v0.4.0` branch / Tusi 0.4.0
- Date: 2027-01-01
- Expression entry point: `Context::parse(&str) -> Result<Expr, ParseError>`
- Relation entry point: `Context::parse_relation(&str) -> Result<Relation, ParseError>`
- Equation entry point: `Context::parse_equation(&str) -> Result<Equation, ParseError>`
- Set entry points: `Context::parse_set(&str) -> Result<Set, ParseError>` and
  `Context::evaluate_set_relation(&str) -> Result<bool, ParseError>`
- Validation entry points: `Context::validate`, `validate_with_scope`,
  `validate_relation`, `validate_equation` return `Vec<Diagnostic>`
- Scope API: `Scope` declares symbols with `SymbolAssumptions`, assigns
  values, and exports an `Assignment`
- Deserialization entry points: `Context::deserialize(&str)` requires prefix
  `tusi-expr-v1:`; `Context::deserialize_set(&str)` requires
  `tusi-set-v1:`

This document describes the parser that exists. It does not claim support
for syntax listed under "Not supported".

## 1. Pipeline

Implemented stages:

1. input length check (`max_input_len`) on the original input bytes;
2. Unicode normalization to ASCII parser syntax with a byte-offset map back
   to the original input;
3. tokenizer;
4. token count check (`max_tokens`);
5. recursive-descent parse with depth check (`max_depth`);
6. canonical AST construction;
7. node count check (`max_nodes`) after parsing.

Parsing does not run semantic validation. Call `Context::validate*`
separately when structured diagnostics are needed; evaluation still
performs its own domain checks and returns `MathError`. `ParseError`
positions refer to byte offsets in the original input, even when
normalization changes the byte length. Structured validation diagnostics
exist, but the validator currently does not attach source spans because the
AST has no spans; callers may attach a `Span` to a `Diagnostic` manually.

## 2. Input normalization

Normalization runs before tokenization:

- Persian digits `۰`–`۹` (U+06F0–U+06F9) and Arabic-Indic digits `٠`–`٩`
  (U+0660–U+0669) become ASCII digits `0`–`9`.
- The Arabic decimal separator `٫` (U+066B) becomes `.`.
- Multiplication signs `×` (U+00D7), `·` (U+00B7), and `⋅` (U+22C5)
  become `*`; division sign `÷` (U+00F7) becomes `/`; minus sign `−`
  (U+2212) becomes `-`.
- `≠` becomes `!=`, `≤` becomes `<=`, and `≥` becomes `>=`.
- `π` (U+03C0) becomes the identifier `pi`. `pi` is an ordinary symbol; it
  has no built-in numeric approximation yet.
- Superscript digits `⁰`–`⁹` and superscript minus `⁻` become `^` followed
  by ASCII digits or `-`. For example, `x²` becomes `x^2` and `x⁻¹` becomes
  `x^-1`.
- `√` (U+221A) becomes a radical prefix token. It applies to the next
  primary: `√x` is `sqrt(x)`, `√(x + 1)` is `sqrt(x + 1)`, and `√x^2` is
  `(sqrt(x))^2`. Use parentheses for a larger radicand: `√(2*x)`.
- Unicode whitespace becomes ASCII space. A leading BOM (U+FEFF) is ignored.
- Set characters `∈`, `∉`, `∪`, `∩`, `⊆`, `⊂`, `⊇`, `⊃`, and `∅` are
  tokenized for set parsing, and `\` is the ASCII set-difference operator.
  `Context::parse` remains expression-only and rejects set notation with a
  message that names `Context::parse_set` or `Context::evaluate_set_relation`.

Other non-ASCII characters are rejected as unexpected characters. Unicode
letters are not accepted in identifiers.

## 3. Lexical rules

- Whitespace: ASCII whitespace (and normalized Unicode whitespace) is
  skipped between tokens. It cannot appear inside a number or identifier.
- Integer literal: one or more ASCII digits `0-9` after normalization.
- Decimal literal: ASCII digits, then `.`, then one or more ASCII digits.
  `1.` and `.5` are not accepted. Input is parsed as an exact rational
  `digits / 10^fraction_len` and reduced.
- Identifier/symbol: starts with ASCII letter `a-z`/`A-Z` or `_`, followed
  by ASCII letters, ASCII digits, or `_`. Names are case-sensitive.
- Function call: an identifier followed (whitespace allowed) by `(` starts a
  function call; otherwise the identifier is a symbol. Built-in names are
  `sin`, `cos`, `tan`, `exp`, `log`, `sqrt`, `abs`. `root` and `cbrt` have
  dedicated root syntax; other names are user-defined `Function::Other`
  symbols.
- Operators and punctuation: `+`, `-`, `*`, `/`, `^`, `(`, `)`, `,`,
  `=`, `!=`, `<`, `<=`, `>`, `>=`.
- Set tokens: `{`, `}`, `∈`, `∉`, `∪`, `∩`, `\`, `⊆`, `⊂`, `⊇`, `⊃`,
  and `∅` are recognized by the tokenizer for `Context::parse_set` and
  `Context::evaluate_set_relation`.
- End of input is an explicit end token.

Not recognized as tokens: `[`, `]`, `|x|` bar notation, `%`, bare `!`
(other than as part of `!=`), `1e3` scientific notation, `.5`, `1.`,
`∞`, `±`, and any other non-ASCII character outside the normalization rules
above.

## 4. Grammar

The implemented grammar in EBNF:

```ebnf
input      ::= expression EOF ;
relation   ::= expression REL_OP expression EOF ;
equation   ::= expression "=" expression EOF ;
expression ::= term { ("+" | "-") term } ;
term       ::= unary { ("*" | "/") unary | unary } ;
unary      ::= "+" unary
             | "-" unary
             | power ;
power      ::= primary [ "^" unary ] ;
primary    ::= NUMBER
             | root_call
             | cbrt_call
             | radical
             | IDENT
             | IDENT "(" arguments ")"
             | "(" expression ")" ;
radical    ::= "√" primary ;
root_call  ::= "root" "(" expression "," INTEGER ")" ;
cbrt_call  ::= "cbrt" "(" expression ")" ;
arguments  ::= expression { "," expression } ;
REL_OP     ::= "=" | "!=" | "<" | "<=" | ">" | ">=" ;

set_input     ::= set_expression EOF ;
set_relation  ::= set_expression SET_REL_OP set_expression EOF
                | expression ("∈" | "∉") set_expression EOF ;
set_expression ::= set_intersection { ("∪" | "\\" | "-") set_intersection } ;
set_intersection ::= set_atom { "∩" set_atom } ;
set_atom      ::= "{" [ expression { "," expression } ] "}"
                | "∅" ;
SET_REL_OP    ::= "=" | "!=" | "≠" | "⊆" | "⊂" | "⊇" | "⊃" ;
```

The second `unary` alternative in `term` is implicit multiplication. It is
accepted when the next token can start a primary (a number, identifier,
`(`, or `√`) and is not a second adjacent number. Adjacent numbers such as
`2 3` are a syntax error: `missing operator between numbers`.

Precedence from lowest to highest:

1. `+`, `-` (binary, left-associative);
2. `*`, `/`, and implicit multiplication (all left-associative; `/` is
   represented as multiplication by the reciprocal power);
3. unary `+`, unary `-`;
4. `^` (right-associative in the exponent position; the exponent is a
   `unary`, so `2^-1` is valid and `a^b^c` parses as `a^(b^c)`);
5. function calls, radicals, and parenthesized expressions.

Examples of implemented precedence and normalization:

- `-x^2` parses as `-(x^2)`, not `(-x)^2`.
- `2*x^2` parses as `2*(x^2)`.
- `2^-1` parses as `2^(-1) = 1/2`.
- `a^b^c` parses as `a^(b^c)`.
- `2x` parses as `2*x`; `2x^2` parses as `2*(x^2)`.
- `2(x + 1)` parses as `2*(x + 1)`.
- `(x + 1)(x - 1)` parses as `(x + 1)*(x - 1)`.
- `1/2x` parses as `(1/2)*x` because implicit multiplication has the same
  precedence as explicit `*` and `/`.
- `2sin(x)` parses as `2*sin(x)` and `2root(8, 3)` as `2*root(8, 3)`.
- `x(x + 1)` is still a user-defined function call because an identifier
  followed by `(` is a call. Write `x*(x + 1)` for multiplication by a
  parenthesized expression after a symbol.
- `۲x + ۴` normalizes to `2x + 4`; `٣٫٥` normalizes to `3.5` (`7/2`).
- `۲×x÷۴` normalizes to `2*x/4`; `x−1` normalizes to `x-1`.
- `x² + 3x` normalizes to `x^2 + 3x`; `x⁻¹` normalizes to `x^-1`.
- `√x + √(x + 1)` parses as `sqrt(x) + sqrt(x + 1)`.
- `2π` normalizes to `2pi` and parses as `2*pi`.

`root(radicand, index)` requires an integer literal index from 2 to 4096;
index 2 canonicalizes to `sqrt(radicand)`. `cbrt(radicand)` canonicalizes to
`root(radicand, 3)`. Canonical printing always uses `root(radicand, index)`
for index 3 and above.

Canonical printing produced by `Expr::to_string()` always uses explicit `*`
and accepted ASCII syntax, and `Context::parse(&expr.to_string())`
round-trips for the covered canonical cases.

## 5. Relations and equations

- `Context::parse_relation` parses one relation:
  `expression REL_OP expression EOF`.
  Supported operators are `=`, `!=`, `<`, `<=`, `>`, `>=` and their
  normalized Unicode forms `≠`, `≤`, `≥`.
- A parsed relation exposes `lhs()`, `operator()`, `rhs()`, `is_equation()`,
  `into_equation()`, and `Display` in canonical ASCII form with spaces,
  such as `1 + x = 5`.
- `Context::parse_equation` requires `=` and returns an `Equation`. Using
  another relation operator returns a syntax error at the operator position:
  `expected '=' for equation`.
- Chained relations such as `x < 1 < 2` are rejected:
  `chained relations are not supported`.
- `Context::parse` remains the expression-only API. If a relation operator
  appears, it returns a syntax error whose reason names
  `Context::parse_relation` and `Context::parse_equation`.
- `Context::parse_set` parses finite set literals and finite set expressions
  with union (`∪`), intersection (`∩`), and difference (`\` or `-`).
  Intersection has higher precedence than union and difference, and union and
  difference are left-associative. Elements are canonical expressions, so
  duplicates are removed and display order is canonical.
- `Context::evaluate_set_relation` parses membership `expr ∈ set` and
  non-membership `expr ∉ set`, and set relations `=`, `!=`/`≠`, `⊆`, `⊂`,
  `⊇`, and `⊃` between two sets.
- Set notation in `Context::parse`, `Context::parse_relation`, and
  `Context::parse_equation` is rejected with a syntax error that names
  `Context::parse_set` or `Context::evaluate_set_relation`.

## 6. Function rules

- Built-in functions (`sin`, `cos`, `tan`, `exp`, `log`, `sqrt`, `abs`)
  take exactly one argument. Any other arity is a syntax error:
  `function 'sin' takes exactly one argument`.
- `root` takes exactly two arguments: a radicand expression and an integer
  literal index from 2 to 4096. Bad arity, a non-integer index, or an index
  outside that range is a syntax error.
- `cbrt` takes exactly one argument. Its canonical form is `root(x, 3)`.
- A function call with no arguments (`f()`) is a syntax error.
- User-defined functions (`f(x)`, `g(x, y)`) accept one or more arguments.
  Two or more arguments are stored and printed, but evaluation,
  differentiation, simplification beyond reconstruction, and integration of
  user-defined functions are unsupported.
- Other unknown function names are not distinguished from user-defined
  functions at parse time and later fail with `MathError::Unsupported` on
  evaluation.
- Function names are not reserved separately from symbols: `sin` without
  parentheses is a symbol, while `sin(x)` is the built-in function; the
  same applies to `root` and `cbrt` without parentheses.

## 7. Semantic checks during parsing and validation

Checks during parsing:

- Division by a literal zero right operand is rejected: `1/0` and `0^-1`
  produce `ParseError::Syntax` (reason `division by zero`).
- Division by a symbolic expression is allowed and represented as a power
  with exponent `-1`; division by known zero is reported by validation or
  later during evaluation or solving when the denominator is known.
- Unmatched parentheses, missing operands (`x +`, `x^`), trailing tokens
  (`1/2, x`), empty function arguments (`f()`), built-in arity mismatch,
  missing operator between adjacent numbers (`2 3`), non-relation input to a
  relation API, chained relations, and unexpected characters are syntax
  errors with original byte positions.
- Unknown symbols are valid expressions. They are not rejected at parse
  time; evaluation returns `MathError::Domain` if no assignment is given,
  which is intentional so symbolic expressions can contain free variables.

Standalone validation (`Context::validate*`):

- `Context::validate(&expr)` allows free symbols and checks known domain
  problems: `sqrt` or even-index `root` of a negative exact literal (or a
  scope symbol assigned an exact negative value), `log` of a non-positive
  exact value, even roots of negative bases in rational powers, division by
  a known-zero base with a negative exponent, built-in arity, and
  unsupported user-defined functions.
- `Context::validate_with_scope(&expr, &scope)` also reports every symbol
  that is neither declared in the scope nor given assumptions in the
  context. Each undefined symbol is reported once.
- `Context::validate_relation` and `Context::validate_equation` validate
  both sides and share the undefined-symbol deduplication inside one
  expression/relation call. Relation structure restrictions (single
  relation, `=` for equations) are enforced by the parser.
- Validation is conservative: it uses literals and exact scope-assigned
  symbols, not arbitrary constant folding. It does not infer domains of
  composite expressions.
- Constants policy: `π` normalizes to the ordinary symbol `pi`. There is no
  built-in numeric approximation or constant evaluation for `pi`; assign a
  value or assumptions in the context/scope if needed.

## 8. Resource limits

`Limits::default()`:

| Field | Default | Meaning |
| --- | ---: | --- |
| `max_input_len` | 4096 | maximum original input byte length |
| `max_tokens` | 2048 | maximum token count, including end token |
| `max_depth` | 64 | maximum nesting depth for expressions, parentheses, power exponents, unary minus, function arguments, radicals |
| `max_nodes` | 4096 | maximum canonical AST node count after parsing |
| `max_expansion_terms` | 4096 | maximum polynomial terms during `Context::expand` |
| `max_simplify_passes` | 16 | simplification pass limit |
| `max_set_elements` | 1024 | maximum elements parsed in one set literal before duplicate removal |

Exceeding a parse limit returns `ParseError::Limit { position, limit }` with
the limit name. Expansion term overflow returns
`MathError::Unsupported { operation: "Context::expand" }`.

Note: unary `+` recursion does not increment the depth counter (unary `-`
does). Token count and input length still bound the input.

## 9. Diagnostics

Structured semantic/scope diagnostics (`tusi::symbolic`):

- `Diagnostic` has a `DiagnosticCode`, `DiagnosticSeverity` (`Error`,
  `Warning`, `Info`), message, optional `Span`, and optional suggestion.
  It implements `Display` and `std::error::Error`.
- Codes and names: `E001` `undefined-symbol`, `E002` `division-by-zero`,
  `E003` `domain-error`, `E004` `function-arity`, `E005`
  `unsupported-function`, `E006` `declaration-conflict`, `E007`
  `equation-structure` (reserved; relation structure is currently enforced
  by the parser).
- `Span` is a half-open original-input byte range. It validates `start <=
  end`. Validator diagnostics currently have no span; scope diagnostics do
  not refer to input text. `Diagnostic::with_span` and `with_suggestion`
  allow callers to attach them.
- `Display` format: `severity[code] message`, then optional
  ` at bytes start..end`, then optional `; help: suggestion`.

Parser diagnostics remain `ParseError` variants:

- `Syntax { position: usize, reason: String }`: original input byte offset
  and short reason;
- `Limit { position: usize, limit: &'static str }`: original input byte
  offset and limit name.

`ParseError` methods: `position()`, `reason()`, `Display`,
`std::error::Error`. `Context::deserialize` offsets positions by the prefix
length and reports a syntax error at position 0 when the prefix is missing.
`ParseError` does not yet use `DiagnosticCode`, suggestions, or end spans,
and there are no multi-span diagnostics. The normalization offset map
preserves original byte offsets for parse errors.

## 10. Not supported (do not claim otherwise)

- Nested sets, sets of sets, infinite sets, universal set and complement,
  symmetric difference, set-builder notation, and equation solving over sets:
  `Context::parse_set` accepts finite literals and set expressions only.
  `Context::parse` remains expression-only.
- Chained relations such as `1 < x < 2`.
- Multiplication by a parenthesized expression immediately after a symbol
  without `*`: `x(x + 1)` is a function call, not multiplication.
- Numeric constant evaluation for `π`/`pi`; `pi` is an ordinary symbol.
- General symbolic radical simplification beyond exact numeric
  perfect-power extraction, bounded numeric square-root rationalization
  (including two-term numeric conjugates) and product combination, and
  guarded power rules (odd-root rationalization, symbolic radicands, and
  multi-term denominators are not implemented).
- Scientific notation, leading/trailing decimal points, and bar notation
  `|x|` (use `abs(x)`).
- Variable declarations or assignments in input text.
- Comments, units, matrices, vectors, or multi-line expressions in parser
  input.
- Unicode operators or characters outside the normalization rules in
  section 2.

## 11. Validation test coverage

Existing tests cover precedence, canonical round trips, parser errors,
resource limits, serialization prefix checks, function arity, `root` and
`cbrt` parsing, rational exponents, domain errors, implicit multiplication,
Unicode and Persian/Arabic digit normalization, original-byte error
positions, relations, equations, and set-token rejection in
`crates/tusi/tests/symbolic.rs`. Display precision and rounding tests are in
`crates/tusi/tests/display.rs`. Validation, scope, and structured diagnostic
tests are in `crates/tusi/tests/validation.rs`. Parser property tests for
round-trip, implicit multiplication, Persian digits, relations, and
arbitrary token sequences, identity expansion preservation, and partial
radical value preservation are in `crates/tusi/tests/properties.rs`.
Algebra tests, including recursive identity rewriting and factorization with
content and multivariate common monomials, are in
`crates/tusi/tests/algebra.rs`. Node-ID
overlay tests are in `crates/tusi/tests/node_ids.rs`. Fuzz targets for
expression parsing, relation parsing, and deserialization exist under
`fuzz/` (excluded from the workspace); they were not executed because
`cargo-fuzz` and nightly were unavailable. Span-attached validator
diagnostics remain unimplemented.
