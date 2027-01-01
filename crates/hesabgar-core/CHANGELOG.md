# Changelog

All notable changes to `hesabgar-core` are recorded in this file. Workspace
and Tusi changes are recorded in the repository [`CHANGELOG.md`](../../CHANGELOG.md).

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
The crate follows the workspace policy: stay in the `0.x.y` series and do
not create `1.0.0`.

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
