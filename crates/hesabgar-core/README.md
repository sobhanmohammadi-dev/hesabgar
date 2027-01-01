# hesabgar-core

Application services and versioned request/response contracts for hesabgar.

`hesabgar-core` 0.8.0 is a small service boundary over the public API of
[Tusi](../tusi/README.md) 0.4.0. It gives frontends one typed request model for
evaluation, expression operations, equation solving, finite sets, and set
relations. It collects Tusi validation diagnostics, embeds Tusi's
versioned expression, set, and transformation serialization, and exposes
additive typed read-only solve trace views through `SolveOutput::trace()`
and expression simplification traces through `Service::trace_expression()`
without changing the `hesabgar-service-v1:` contract.

## Properties

- Runtime dependencies: `tusi` only.
- No `unsafe` code.
- All mathematics runs through Tusi's public API.
- Serialized requests and responses start with `hesabgar-service-v1:`.
- Invalid request documents return a serialized error response instead of
  panicking.

## Example

```rust
use hesabgar_core::{Service, ServiceRequest, ServiceResponse, ServiceResult};

let service = Service::new();
let request = ServiceRequest::evaluate_with("x^2 + 1", "x", "3");
let response = service.execute(&request);

let Some(ServiceResult::Value(value)) = response.result() else {
    panic!("expected a value result");
};
assert_eq!(value.canonical, "10");

let wire = response.serialize();
assert!(wire.starts_with("hesabgar-service-v1:"));
let decoded = ServiceResponse::deserialize(&wire).expect("valid response");
assert_eq!(decoded, response);
```

## Request kinds

- `Evaluate`: exact evaluation with optional exact assignments, with an
  approximate fallback only when Tusi reports exact evaluation unsupported.
- `Expression`: simplify, expand, factor, differentiate, integrate, or
  substitute.
- `Solve`: equation solving with compact or detailed transformation traces
  serialized as `tusi-step-v1:` documents; `SolveOutput::trace()` returns
  typed `SolveTrace`/`SolveStep`/`SolveRegion` views with display and
  canonical states, changed node IDs, target texts, source spans, rules,
  explanations, conditions, and verification.
- `Service::trace_expression`: additive read-only expression simplification
  trace (`ExpressionTrace`, `ExpressionStep`, `ExpressionTraceResult`) over
  public Tusi `simplify_once` passes, with before/after text, changed display
  range, rule text, final result, and diagnostics.
- `Set`: parse and normalize finite set literals and set operations.
- `SetRelation`: membership, equality, or inclusion relation evaluation.

See [SERVICE_API.md](../../docs/engineering/SERVICE_API.md) for the full
contract, JSON fields, diagnostics, and error mapping.

## Build and test

From the repository root:

```bash
cargo test -p hesabgar-core
cargo clippy -p hesabgar-core --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc -p hesabgar-core --no-deps
```

The crate is not published to crates.io. The workspace stays in the
`0.x.y` series; versions at or above `1.0.0` are not allowed.
