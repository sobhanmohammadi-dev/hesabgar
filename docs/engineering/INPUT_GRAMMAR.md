# Input grammar and validation specification

- Status: actual grammar implemented by Tusi 0.4.0 at hesabgar v0.0.2
- Date: 2026-12-30
- Parser entry point: `Context::parse(&str) -> Result<Expr, ParseError>`
- Deserialization entry point: `Context::deserialize(&str)` requires prefix
  `tusi-expr-v1:`

This document describes the parser that exists. It does not claim support
for syntax listed under "Not supported".

## 1. Pipeline

Implemented stages:

1. input length check (`max_input_len`);
2. byte-level tokenizer;
3. token count check (`max_tokens`);
4. recursive-descent parse with depth check (`max_depth`);
5. canonical AST construction;
6. node count check (`max_nodes`) after parsing.

There is no separate semantic-validation stage, no domain-validation stage
before evaluation, no suggestion engine, and no stable numeric error code.
Evaluation performs domain checks later (`MathError`).

## 2. Lexical rules

- Whitespace: ASCII whitespace (`' '`, `'\t'`, `'\n'`, `'\r'`, and other
  `char::is_ascii_whitespace()` bytes) is skipped between tokens. It cannot
  appear inside a number or identifier.
- Integer literal: one or more ASCII digits `0-9`.
- Decimal literal: ASCII digits, then `.`, then one or more ASCII digits.
  `1.` and `.5` are not accepted. Input is parsed as an exact rational
  `digits / 10^fraction_len` and reduced.
- Identifier/symbol: starts with ASCII letter `a-z`/`A-Z` or `_`, followed
  by ASCII letters, ASCII digits, or `_`. Names are case-sensitive.
- Function call: an identifier immediately followed (whitespace allowed)
  by `(` starts a function call; otherwise the identifier is a symbol.
  Built-in names are `sin`, `cos`, `tan`, `exp`, `log`, `sqrt`, `abs`.
  `root` and `cbrt` have dedicated root syntax; other names are
  user-defined `Function::Other` symbols.
- Operators and punctuation: `+`, `-`, `*`, `/`, `^`, `(`, `)`, `,`.
- End of input is an explicit end token.

Not recognized as tokens: `=`, `!=`, `<`, `>`, `<=`, `>=`, `{`, `}`, `[`,
`]`, `|x|` bar notation, `√`, `π`, Unicode superscripts, Persian/Arabic
digits, `%`, `!` (other than as part of invalid input), `1e3` scientific
notation, `.5`, `1.`, `∞`, and any non-ASCII character.

## 3. Grammar

The implemented grammar in EBNF:

```ebnf
input      ::= expression EOF ;
expression ::= term { ("+" | "-") term } ;
term       ::= unary { ("*" | "/") unary } ;
unary      ::= "+" unary
             | "-" unary
             | power ;
power      ::= primary [ "^" unary ] ;
primary    ::= NUMBER
             | root_call
             | cbrt_call
             | IDENT
             | IDENT "(" arguments ")"
             | "(" expression ")" ;
root_call  ::= "root" "(" expression "," INTEGER ")" ;
cbrt_call  ::= "cbrt" "(" expression ")" ;
arguments  ::= expression { "," expression } ;
```

Precedence from lowest to highest:

1. `+`, `-` (binary, left-associative);
2. `*`, `/` (left-associative; `/` is represented as multiplication by the
   reciprocal power);
3. unary `+`, unary `-`;
4. `^` (right-associative in the exponent position; the exponent is a
   `unary`, so `2^-1` is valid and `a^b^c` parses as `a^(b^c)`);
5. function calls and parenthesized expressions.

Examples of implemented precedence:

- `-x^2` parses as `-(x^2)`, not `(-x)^2`.
- `2*x^2` parses as `2*(x^2)`.
- `2^-1` parses as `2^(-1) = 1/2`.
- `a^b^c` parses as `a^(b^c)`.
- `2*(x+1)` is accepted; `2(x+1)` is rejected (no implicit multiplication).

`root(radicand, index)` requires an integer literal index from 2 to 4096;
index 2 canonicalizes to `sqrt(radicand)`. `cbrt(radicand)` canonicalizes to
`root(radicand, 3)`. Canonical printing always uses `root(radicand, index)`
for index 3 and above.

Canonical printing produced by `Expr::to_string()` always uses explicit `*`
and accepted syntax, and `Context::parse(&expr.to_string())` round-trips for
the covered canonical cases.

## 4. Function rules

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

## 5. Semantic checks performed during parsing

- Division by a literal zero right operand is rejected: `1/0` and `0^-1`
  produce `ParseError::Syntax` (reason `division by zero`).
- Division by a symbolic expression is allowed and represented as a power
  with exponent `-1`; division by zero is detected later during evaluation
  or solving when the denominator is known.
- Unmatched parentheses, missing operands (`x +`, `x^`), trailing tokens
  (`1/2, x`), empty function arguments (`f()`), built-in arity mismatch,
  and unexpected characters are syntax errors with byte positions.
- Unknown symbols are valid expressions. They are not rejected at parse
  time; evaluation returns `MathError::Domain` if no assignment is given,
  which is intentional so symbolic expressions can contain free variables.

## 6. Resource limits

`Limits::default()`:

| Field | Default | Meaning |
| --- | ---: | --- |
| `max_input_len` | 4096 | maximum input byte length |
| `max_tokens` | 2048 | maximum token count, including end token |
| `max_depth` | 64 | maximum nesting depth for expressions, parentheses, power exponents, unary minus, function arguments |
| `max_nodes` | 4096 | maximum canonical AST node count after parsing |
| `max_expansion_terms` | 4096 | maximum polynomial terms during `Context::expand` |
| `max_simplify_passes` | 16 | simplification pass limit |

Exceeding a parse limit returns `ParseError::Limit { position, limit }` with
the limit name. Expansion term overflow returns
`MathError::Unsupported { operation: "Context::expand" }`.

Note: unary `+` recursion does not increment the depth counter (unary `-`
does). Token count and input length still bound the input.

## 7. Diagnostics

`ParseError` variants:

- `Syntax { position: usize, reason: String }`: byte offset and short
  reason;
- `Limit { position: usize, limit: &'static str }`: byte offset and limit
  name.

Methods: `position()`, `reason()`, `Display`, `std::error::Error`.
`Context::deserialize` offsets positions by the prefix length and reports a
syntax error at position 0 when the prefix is missing.

No suggestion text, multi-span diagnostics, error code numbers, or
source-range end positions are implemented yet.

## 8. Not supported (do not claim otherwise)

- Implicit multiplication: `2x`, `3(x + 1)`, `(x + 1)(x - 1)` fail.
- Equality/relations: `=`, `!=`, `<`, `>`, `<=`, `>=` fail. Equations must
  be built with `Equation::new(lhs, rhs)` in Rust.
- Set literals/notation: `{1, 2}` fails. No sets module exists.
- Partial radical extraction (for example `sqrt(8) -> 2*sqrt(2)`) and
  general symbolic radical simplification beyond guarded power rules.
- Unicode operators, `√`, `π`, superscripts, multiplication dot `·`/`×`,
  division sign `÷`, and Persian/Arabic-Indic digits.
- Scientific notation and leading/trailing decimal points.
- Absolute-value bars `|x|` (use `abs(x)`).
- Variable declarations or assignments in input text.
- Comments, units, matrices, vectors, or multi-line expressions in parser
  input.

## 9. Validation test coverage

Existing tests cover precedence, canonical round trips, parser errors,
resource limits, serialization prefix checks, function arity, `root` and
`cbrt` parsing, rational exponents, and domain errors in
`crates/tusi/tests/symbolic.rs`. Display precision and rounding tests are
in `crates/tusi/tests/display.rs`. Tests for the unsupported syntax above
are intentionally absent because the features do not exist; later
milestones will add them together with their tests.
