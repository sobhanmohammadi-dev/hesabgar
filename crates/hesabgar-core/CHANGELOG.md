# Changelog

All notable changes to `hesabgar-core` are recorded in this file. Workspace
and Tusi changes are recorded in the repository [`CHANGELOG.md`](../../CHANGELOG.md).

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
The crate follows the workspace policy: stay in the `0.x.y` series and do
not create `1.0.0`.

## [0.8.0] - 2027-01-01

### Added

- Additive `Service::trace_expression(expression)` returning
  `ExpressionTraceResult { trace, diagnostics }` with `ExpressionTrace`
  (`input`, `result`, `steps`) and `ExpressionStep` (`step_id`,
  `sequence_number`, `before`, `after`, `operation`, `rule_id`,
  `rule_statement`, `explanation`, `verification`, `is_final`). It records
  input normalization when needed and one step per changing pass, uses only
  public Tusi API (`Context::simplify_once`), and leaves the
  `hesabgar-service-v1:` contract unchanged.
- Three integration tests in `tests/expression_trace.rs` covering multi-pass
  simplification, stable input, step fields, canonical/display result, and
  parse/validation errors.

### Limits

- Expression traces follow Tusi simplification passes and do not add new
  algebraic rules. Stable expressions report no steps.

## [0.7.0] - 2027-01-01

### Added

- Additive typed read-only solve trace view through `SolveOutput::trace()`,
  decoded from the embedded `tusi-step-v1:` result document with the public
  `Context::deserialize_solve_result` API.
- View types `SolveTrace`, `SolveStep`, `SolveSide`, `SolveNodeId`,
  `SolveSpan`, `SolveRegionTarget`, `SolveRegion`, `SolveCondition`,
  `SolveStepVerification`, plus `SolveTrace::final_verification_text()` and
  display/canonical before/after equation text on steps.
- Two integration tests in `tests/trace.rs` covering linear and nonlinear
  traces, changed node IDs, target texts, source spans, rule statements,
  detailed explanations, conditions, verification, and rejection of a
  corrupted embedded result document.

### Limits

- The service JSON contract `hesabgar-service-v1:` and step serialization
  contract `tusi-step-v1:` are unchanged. Trace views are read-only and
  derived from the result document; they do not expose AST mutation.
- A failure response has no `SolveOutput`; callers handle `ServiceError` and
  diagnostics as before.

## [0.5.0] - 2027-01-01

### Added

- New `hesabgar-core` workspace crate at version 0.5.0 using only the public
  `tusi` 0.4.0 API, with no runtime dependencies beyond Tusi and no `unsafe`
  code.
- Unified typed model: `ServiceRequest`, `ServiceResponse`,
  `ServiceOutcome`, `ServiceResult`, `ValueOutput`, `ExpressionOutput`,
  `SolveOutput`, `SetOutput`, `ExpressionOperation`, and `Explanation`.
- `Service` execution for evaluation (with exact assignments and an
  approximate fallback only when Tusi reports exact evaluation
  unsupported), expression simplify/expand/factor/differentiate/integrate/
  substitute, equation solving with compact or detailed traces, finite set
  parsing/normalization, and set relation evaluation.
- Diagnostics integration: Tusi validation diagnostics map to
  `ServiceDiagnostic` fields (`code`, `name`, `severity`, `message`,
  optional span, suggestion) and stay attached to successful and failed
  responses.
- Stable error boundary: `ServiceError` and `ServiceErrorKind` map Tusi
  parse, limit, and mathematical errors plus serialization/schema failures.
- Versioned contract `hesabgar-service-v1:` with strict JSON serialization
  and deserialization for requests and responses, plus
  `Service::execute_serialized` for safe serialized execution.
- Solve responses embed per-step and full-result `tusi-step-v1:` documents;
  expression and set responses embed `tusi-expr-v1:` and `tusi-set-v1:`
  serialization.
- Eight integration tests in `tests/service.rs`, one property test in
  `tests/contract_properties.rs`, one doc test, and contract documentation
  in `docs/engineering/SERVICE_API.md`.

### Limits

- Evaluation fallback is limited to `MathError::Unsupported`; domain,
  division-by-zero, overflow, and other errors are returned as failures.
- Validator diagnostics have no source spans because Tusi's public
  validation API does not attach them yet.
- At v0.5.0 no desktop frontend existed yet; later workspace milestones
  consume the service through the workspace crate.
