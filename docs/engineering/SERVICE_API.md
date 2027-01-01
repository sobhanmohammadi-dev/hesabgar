# Application service API (v0.5.0, extended in v0.7.0 and v0.8.0)

- Status: implemented in `crates/hesabgar-core` 0.8.0; contract unchanged
- Contract version: `hesabgar-service-v1`
- Serialization prefix: `hesabgar-service-v1:`
- Mathematical engine: `tusi` 0.4.0 public API only

`hesabgar-core` is the application-service boundary between a frontend and
the Tusi mathematical core. It has no runtime dependencies beyond Tusi, uses
no `unsafe` code, and adds no mathematical rules of its own.

## 1. Typed service API

- `Service::new`, `Service::with_limits`, `Service::with_context`, and
  `Service::context`.
- `Service::execute(&ServiceRequest) -> ServiceResponse`.
- `Service::execute_serialized(&str) -> String`.
- `ServiceRequest` is one enum for all application requests:
  - `Evaluate { expression, assignments }`
  - `Expression { expression, operation }`
  - `Solve { equation, symbol, explanation }`
  - `Set { expression }`
  - `SetRelation { relation }`
- `ExpressionOperation` covers `Simplify`, `Expand`, `Factor`,
  `Differentiate { symbol }`, `Integrate { symbol }`, and
  `Substitute { symbol, replacement }`.
- `Explanation` covers `Compact` and `Detailed` solve traces.
- Request constructors: `ServiceRequest::evaluate`, `evaluate_with`,
  `expression`, `solve`, `set`, and `set_relation`.

`ServiceResponse` contains one `ServiceOutcome` and zero or more
`ServiceDiagnostic` items. `ServiceOutcome` is either
`Success(ServiceResult)` or `Failure(ServiceError)`. `ServiceResult` is typed
for evaluation (`Value`), expression operations (`Expression`), solving
(`Solve`), sets (`Set`), and set relations (`SetRelation`).

## 2. Mathematical routing

| Request | Tusi public calls | Response payload |
| --- | --- | --- |
| `Evaluate` | `Context::parse`, `validate`, `eval_exact` for assignment values, `eval`; falls back to `eval_approx` only when exact evaluation returns `Unsupported` | `ValueOutput { exact, canonical, display, display_exact }` |
| `Expression` | `Context::parse`, `validate`, then `simplify`, `expand`, `factor`, `differentiate`, `integrate`, or `substitute` | `ExpressionOutput { canonical, serialized }` |
| `Solve` | `Context::parse_equation`, `validate_equation`, `solve_request` with `SolveRequest` / `MathState` / `ExplanationLevel` | `SolveOutput` with exact/display solution, step count, verification, per-step documents, and result document |
| `Set` | `Context::parse_set` and element `validate` | `SetOutput { canonical, cardinality, serialized }` |
| `SetRelation` | `Context::evaluate_set_relation` | `bool` |

Evaluation uses exact rational arithmetic when Tusi can produce an exact
value. When all assignment values are exact but Tusi reports that exact
evaluation is unsupported for the expression (for example `sqrt(2)`), the
service asks `Context::eval_approx` and returns an approximate value marked
with `exact: false`. Domain, division-by-zero, overflow, and other
`MathError` values are never hidden by this fallback.

Solve responses embed Tusi's transformation serialization:

- `step_documents`: one `tusi-step-v1:` document per step, from
  `Step::serialize`.
- `result_document`: one `tusi-step-v1:` document from
  `SolveResult::serialize`, readable with
  `Context::deserialize_solve_result`.

Expression responses embed `Expr::serialize` (`tusi-expr-v1:`); set responses
embed `Set::serialize` (`tusi-set-v1:`). The service does not duplicate those
formats.

### Typed solve trace view (additive, v0.7.0)

`SolveOutput::trace()` parses `result_document` through the public Tusi
decoder (`Context::deserialize_solve_result`) and returns a read-only typed
`SolveTrace` view. It does not change the serialized response contract or
add fields to the service JSON.

- `SolveTrace`: `display_solution`, `exact_solution`, `verification`, and
  `steps`.
- `SolveStep`: `step_id`, `sequence_number`, display and canonical before/
  after equation text, `changed_region`, `operation`, `rule_id`,
  `rule_statement`, `explanation`, `conditions`, `verification`, and
  `is_final`.
- `SolveRegion`: `node_ids`, `targets`, `spans`, and `description`.
- `SolveNodeId`: side (`lhs` or `rhs`) and state-local node numeric ID.
- `SolveRegionTarget`: node ID plus canonical after-state target text.
- `SolveSpan`: original-input byte `start` and `end`.
- `SolveCondition`: `expression` and `requirement`.
- `SolveTrace::final_verification_text()` formats the final verification
  status as text.

A corrupted or malformed embedded result document returns
`ServiceErrorKind::Serialization` from `trace()`. A service failure has no
`SolveOutput` to inspect; callers handle the `ServiceError` and diagnostics as
before. Tests are in `crates/hesabgar-core/tests/trace.rs` (2 tests), in
addition to the existing service and property tests.

### Expression trace (additive, v0.8.0)

`Service::trace_expression(&self, expression: &str) -> Result<ExpressionTraceResult, ServiceError>`
runs Tusi public `Context::parse`, `validate`, and repeated
`Context::simplify_once` until stable or a bounded pass limit is reached. It
returns `ExpressionTraceResult { trace, diagnostics }`; `ExpressionTrace` has
`input`, `result` (canonical final text), and `steps`. Each `ExpressionStep`
has `step_id`, `sequence_number`, `before`, `after`, `operation`, `rule_id`,
`rule_statement`, `explanation`, `verification` (`"equivalent"`), and
`is_final`. The trace records an input-normalization step when parsing changes
the text, then one step per changing simplification pass.

Stable input returns zero steps and a result equal to the canonical input.
Empty/invalid input returns a parse `ServiceError`; validation diagnostics are
returned with the trace. This API does not change `ServiceRequest`,
`ServiceResponse`, or the service JSON contract. Tests are in
`crates/hesabgar-core/tests/expression_trace.rs` (3 tests).

## 3. Diagnostics and errors

`ServiceDiagnostic` maps each Tusi `Diagnostic` without losing fields:

- `code`: short code such as `E003`
- `name`: stable kebab-case name such as `domain-error`
- `severity`: diagnostic severity text
- `message`
- `span_start`, `span_end`: optional byte range, `null` when Tusi has no
  span
- `suggestion`: optional help text, `null` when absent

Validation runs before evaluation, expression operations, solving, and set
element handling. A request can succeed while carrying non-empty diagnostics
(for example `sqrt(-4) + x` simplifies while reporting domain diagnostic
`E003`). Failure responses also keep the diagnostics collected before the
failure. Tusi validation currently does not attach AST spans, so these
fields are `null` for validator diagnostics until Tusi adds them.

`ServiceError` contains `kind`, `message`, and optional byte `position`.
Kinds are stable strings: `parse`, `limit`, `domain`, `division_by_zero`,
`overflow`, `unsupported`, `cancelled`, and `serialization`.

Mapping rules:

- `ParseError::Syntax` becomes `parse` with its byte position.
- `ParseError::Limit` becomes `limit` with its byte position.
- `MathError` maps one-to-one to `domain`, `division_by_zero`, `overflow`,
  `unsupported`, or `cancelled`.
- Missing/wrong version prefix, malformed JSON, schema errors, unknown field
  names, missing fields, wrong types, and unknown enum strings become
  `serialization` errors.

## 4. Versioned JSON contract

Every serialized request and response starts with
`hesabgar-service-v1:`. The JSON after the prefix uses UTF-8 strings, objects,
arrays, booleans, nonnegative integers, and `null`. Object fields are
rejected when unknown, and every required field is checked on load. This is
a strict contract, not a permissive parser.

### Request documents

```json
{"kind":"evaluate","expression":"x^2 + 1","assignments":{"x":"3"}}
{"kind":"expression","expression":"x + x","operation":"simplify"}
{"kind":"expression","expression":"x^2","operation":"differentiate","symbol":"x"}
{"kind":"expression","expression":"x^2","operation":"substitute","symbol":"x","replacement":"x + 1"}
{"kind":"solve","equation":"2*x + 5 = 15","symbol":"x","explanation":"detailed"}
{"kind":"set","expression":"{2, 1, 2} ∪ {3}"}
{"kind":"set_relation","relation":"2 ∈ {1, 2}"}
```

Expression operations are `simplify`, `expand`, `factor`, `differentiate`,
`integrate`, and `substitute`. `symbol` is required for `differentiate`,
`integrate`, and `substitute`; `replacement` is required for `substitute`.
Solve `explanation` is `compact` (default when omitted) or `detailed`.

### Response documents

Successful value response:

```json
{"ok":true,"result":{"kind":"value","exact":true,"canonical":"10","display":"10","display_exact":true},"diagnostics":[]}
```

Successful expression response:

```json
{"ok":true,"result":{"kind":"expression","canonical":"2*x","serialized":"tusi-expr-v1:..."},"diagnostics":[]}
```

Successful solve response fields: `kind` (`solve`), `display_solution`,
`exact_solution`, `step_count`, `verification`, `step_documents`,
`result_document`.

Successful set response fields: `kind` (`set`), `canonical`, `cardinality`,
`serialized`. Successful set relation response fields: `kind`
(`set_relation`), `holds`.

Failure response:

```json
{"ok":false,"error":{"kind":"parse","message":"expected operand","position":3},"diagnostics":[]}
```

Every response includes `diagnostics`. Diagnostic objects contain `code`,
`name`, `severity`, `message`, `span_start`, `span_end`, and `suggestion`.
Failure error objects contain `kind`, `message`, and `position` (`null` when
unknown).

### Guarantees

- `ServiceRequest::serialize` and `ServiceResponse::serialize` always emit
  the prefix and canonical field order.
- `deserialize` rejects a wrong prefix, malformed JSON, duplicate keys,
  unknown fields, missing fields, wrong value types, and trailing data with
  `ServiceErrorKind::Serialization`.
- `execute_serialized` returns a failed serialized response for an invalid
  request document instead of panicking.
- A valid serialized document round-trips to an equal typed value and the
  same canonical text.

## 5. Limits and independence

`Service::with_limits` passes Tusi `Limits` to the context, including parser
input/token limits, work limits, and `max_set_elements`. The service invokes
only public Tusi APIs and does not depend on desktop or operating-system
code. Its integration tests and property tests run with workspace commands;
see [TESTING.md](TESTING.md) for counts and commands.
