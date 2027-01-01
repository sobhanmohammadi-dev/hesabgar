# Step-by-step solving and transformation API

- Status: implemented on the v0.3.0 branch; completion gate passed; frontend consumption added in v0.7.0; expression step traces added in v0.8.0
- Target milestone: v0.3.0 (Equations and Solving Engine, complete)
- Date: 2027-01-01

## 1. Current state (v0.3.0 slices)

Earlier APIs return only final results:

- `Context::simplify(&Expr) -> Expr`
- `Context::expand(&Expr) -> Result<Expr, MathError>`
- `Context::differentiate(&Expr, &Symbol) -> Result<Expr, MathError>`
- `Context::integrate(&Expr, &Symbol) -> Result<Expr, MathError>`
- `Context::limit(...) -> Result<LimitResult, MathError>`
- `Context::solve(&Equation, &Symbol) -> Result<SolutionSet, MathError>`

The v0.3.0 API includes `Context::solve_with_steps` for rational linear and
supported nonlinear equations in one target symbol plus public types `Step`,
`StepId`, `RuleId`, `ChangedRegion`, `Operation`, `MathematicalRule`,
`Condition`, `Verification`, `FinalVerification`, `MathState`, `EquationSide`,
`RegionNodeId`, `DisplayEquation`, `DisplayExpr`, `DisplayOp`, `SharedNode`,
`CancelToken`, and `SolveResult`. Every step carries the required fields, a
canonical before/after equation state with state-local node ID maps,
changed-side node IDs qualified by equation side so IDs never collide across
the two sides, operation data, a rule identifier and statement, explanation,
conditions (nonzero divisor for division), verification, and `is_final`.
Parsed equation sides store original-byte spans in `Equation::lhs_span()` and
`rhs_span()`; derived trace states keep these spans, and changed regions
include them. Each `MathState` also has a display equation that can keep one
arithmetic operation unevaluated. The final root is checked by substitution
into the original equation. Tests are in `tests/steps.rs`.

Steps and solve results serialize to `STEP_SERIALIZATION_PREFIX`
(`tusi-step-v1:`) followed by compact JSON. `Step::serialize` and
`SolveResult::serialize` produce the text; `Context::deserialize_step` and
`Context::deserialize_solve_result` parse it back. The document stores
canonical expression text, changed-region IDs with side and span data,
operation data, rules, conditions, verification, and solution sets. Node ID
maps are not stored because they are derived from canonical equation sides.

`SolveRequest` carries the initial `MathState`, target symbol, explanation
level (`ExplanationLevel::Compact` or `ExplanationLevel::Detailed`), resource
limits, and an optional `CancelToken`. `Context::solve_request` runs the same
engine and returns a `SolveResult`; detailed explanations append the rule
statement, errors are returned in `SolveResult::error` with an `Unavailable`
verification, and a cancelled request returns `MathError::Cancelled` with no
steps.

The linear trace now produces the four-step target sequence for
`2*x + 5 = 15`: `2*x = 15 - 5`, then `2*x = 10`, then `x = 10 / 2`, then
`x = 5`. The canonical equation in each state stays exact while the display
equation keeps the arithmetic unevaluated until an `EvaluateArithmetic`
step. The initial display uses canonical expression order, so the first
before state prints `5 + 2*x = 15`.

Nonlinear polynomial traces move all terms to `P(x) = 0`, factor the left
side into rational linear factors, and emit one `CandidateSolution` step per
root. Repeated roots are deduplicated to one candidate. Candidate steps use
`Verification::CandidateNeedsCheck`; the final verification substitutes every
root into the original equation. Irreducible quadratic factors use
`quadratic-formula` candidate steps when each simplified root verifies by
substitution (`x^2 = 2`, `x^2 = 8`). Nonlinear candidates branch from the
normalized or factored state, so candidate steps share the same `before`
state.

`Step::shared_nodes` returns `SharedNode` links for subtrees with the same
equation side, child-index path, and canonical value in the before and after
states. This gives cross-step node identity for unchanged subtrees.

Limits of the current slices:

- Deferred arithmetic is created when an addition, subtraction, or division
  step has a numeric value on both sides of the operation. Other display
  states use canonical text.
- Nonlinear traces support rational-linear factorization, repeated roots, and
  quadratic equations whose simplified irrational roots verify by
  substitution. General irreducible quadratics with a linear term
  (`x^2 + x - 1 = 0`), equations with no real solutions, non-polynomial
  nonlinear equations, and higher-degree irreducible factors return
  `Unsupported` from `solve_with_steps`. Root multiplicity is not reported.
  Candidate steps share a branch point, so `steps[i + 1].before` equals
  `steps[i].after` only for linear traces and for the path before branching.
- Node IDs are state-local. Changed-region IDs use `RegionNodeId { side,
  node_id }`, so the left and right sides cannot collide. Cross-step links
  cover unchanged subtrees only; moved or changed nodes get state-local IDs.
- Source spans are stored for parsed equation sides and propagated through
  derived trace states. States built from `Equation::new` have no spans, and
  validator-diagnostic spans are not implemented yet.
- Deserializing a non-null `error` payload is rejected because `MathError`
  carries static strings; all successful results round-trip, including state
  side spans.
- Cancellation is checked before each step and candidate. A cancelled request
  returns `MathError::Cancelled` with no steps. A failed `solve_request`
  reports `SolutionSet::Empty` with the error populated; callers must check
  the error before using `exact_solution`.

### Frontend consumption (v0.7.0)

`hesabgar-core` 0.7.0 exposes an additive typed read-only view of the
embedded `tusi-step-v1:` result document through `SolveOutput::trace()`,
using `Context::deserialize_solve_result`. `hesabgar-workspace` 0.7.0
`SolveSession` uses that view for step navigation, current engine display
text, highlights, explanations, conditions, verification, and solution text;
`apps/hesabgar-desktop` 0.7.0 renders the solve panel, highlighted segments,
node IDs/spans, and animation progress for the selected equation. The trace
view does not change the step serialization format, node IDs, spans, or
solver scope described here. See
[INTERACTIVE_SOLVING.md](INTERACTIVE_SOLVING.md).

### Expression step traces (v0.8.0)

Tusi 0.4.0 adds public `Context::simplify_once(&Expr) -> Expr`, one
simplification pass. `hesabgar-core` 0.8.0 builds an additive read-only
`ExpressionTrace`/`ExpressionStep` view with `Service::trace_expression`:
input normalization when needed, one step per changing simplification pass,
before/after canonical text, operation, rule ID/statement, explanation,
verification text, final flag, result, and diagnostics.
`hesabgar-workspace` 0.8.0 wraps it in `ExpressionSession` with step
navigation and display highlights computed by `ExpressionSession`, and
`apps/hesabgar-desktop` 0.8.0 exposes the expression step-by-step inspector and
canvas display. See
[V08_APPLICATION_WORKFLOWS.md](V08_APPLICATION_WORKFLOWS.md).

## 2. Target data model (proposed, v0.3.0)

The step representation must be serializable and independent of any
frontend. Planned Rust types (names may change before v0.3.0, but the
required fields must be preserved):

```rust
/// Stable identifier of one transformation step.
pub struct StepId(String);

/// Stable identifier of an expression node within a step state.
pub struct NodeId(u64);

/// A half-open source span in the input text, if the state came from text.
pub struct Span { pub start: usize, pub end: usize }

/// Identifies the part of the mathematical state that changed.
pub struct ChangedRegion {
    pub node_ids: Vec<NodeId>,
    pub spans: Vec<Span>,
    pub description: String,
}

/// Structured operation description.
pub enum Operation {
    SubtractBothSides { value: Expr },
    AddBothSides { value: Expr },
    MultiplyBothSides { value: Expr },
    DivideBothSides { value: Expr, nonzero_reason: String },
    EvaluateArithmetic { target: ChangedRegion },
    CollectLikeTerms { target: ChangedRegion },
    Factor { target: ChangedRegion },
    Expand { target: ChangedRegion },
    Substitute { symbol: Symbol, replacement: Expr },
    ApplyIdentity { identity: IdentityId, target: ChangedRegion },
    Rewrite { target: ChangedRegion },
    // Additional variants as supported operations are added.
}

/// Rule or mathematical justification.
pub struct MathematicalRule {
    pub id: RuleId,
    pub statement: String,
}

/// Required assumptions for a step.
pub struct Condition {
    pub expression: Expr,
    pub requirement: String, // e.g. "nonzero", "real", "integer"
}

/// Result of the verification performed for this step.
pub enum Verification {
    Equivalent,
    SolutionPreserving,
    CandidateNeedsCheck { reason: String },
    NotVerified { reason: String },
}

/// A complete mathematical state before or after a transformation.
pub struct MathState {
    pub expression: Expr,           // or Equation/Problem state
    pub node_ids: NodeIdMap,        // stable node IDs for this state
    pub serialized: String,         // canonical stable representation
}

pub struct Step {
    pub step_id: StepId,
    pub sequence_number: u32,
    pub before: MathState,
    pub changed_region: ChangedRegion,
    pub operation: Operation,
    pub mathematical_rule: MathematicalRule,
    pub after: MathState,
    pub explanation: String,
    pub conditions: Vec<Condition>,
    pub verification: Verification,
    pub is_final: bool,
}
```

Notes on identifiers:

- `required_fields` from the product requirement are `step_id`,
  `sequence_number`, `before`, `changed_region`, `operation`,
  `mathematical_rule`, `after`, `explanation`, `conditions`,
  `verification`, and `is_final`.
- `changed_region` must contain machine-readable AST node identifiers and/or
  source spans, not only a free-form string. A description string may be
  included for humans, but it cannot be the only identifier.
- Current `Expr` is a canonical value without stable node IDs. The step
  engine must either assign node IDs while producing a step state and keep
  them stable across that step sequence, or add an explicit node-ID overlay
  in the trace layer. The mathematical `Expr` semantics must not change.
- The same step response must be usable by desktop, mobile, or web
  frontends. It contains no screen coordinates, camera state, or animation
  timing.

## 3. Solver request and response

Implemented API shape on the v0.3.0 branch:

```rust
pub struct SolveRequest {
    pub problem: MathState,
    pub target_variable: Symbol,
    pub explanation_level: ExplanationLevel, // Compact | Detailed
    pub limits: Limits,
    pub cancel: Option<CancelToken>,
}

pub enum ExplanationLevel { Compact, Detailed }

pub struct SolveResult {
    pub exact_solution: SolutionSet,   // exact internal representation
    pub display_solution: String,      // formatted with display policy
    pub steps: Vec<Step>,
    pub verification: FinalVerification,
    pub error: Option<MathError>,
}

pub enum FinalVerification {
    VerifiedAgainstOriginal,
    PartiallyVerified { reason: String },
    Unavailable { reason: String },
}
```

Requirements:

- Caller chooses the target variable and, when supported, a solving
  strategy.
- Exact result and display-formatted result are exposed separately.
- Explanations can be requested detailed or compact.
- Long-running operations support cancellation. Implemented with
  `CancelToken`, `SolveRequest::with_cancellation`, and `MathError::Cancelled`.
- API stays free of graphics/animation framework types.

## 4. Mathematical transformation invariants

1. Every equation step must preserve the solution set or explicitly record
   why it may not. Ordinary equivalent solving applies the same valid
   operation to both sides.
2. Before dividing by an expression, check it is nonzero. Never divide by a
   symbolic expression that may be zero without recording that condition.
3. Do not silently square both sides or apply another non-equivalent
   transformation. If a transformation can introduce extraneous solutions,
   record it and verify candidates against the original equation.
4. Preserve the complete mathematical state at each step.
5. Explanations must correspond to operations actually executed by the
   engine. Never fabricate a sequence to make a solution look educational.
6. Verify the final answer against the original problem whenever
   verification is mathematically available.
7. Steps must be deterministic for the same request and limits.

## 5. Target example (acceptance contract for v0.3.0)

Input: `2x + 5 = 15`, target variable `x`, expected solution `x = 5`.

The target transformation sequence to implement and test is:

1. `2x + 5 = 15` -> `2x = 15 - 5`; operation: subtract 5 from both sides;
   rule: equality is preserved when the same value is subtracted from both
   sides; changed region: constant `+5` on the left and corresponding
   subtraction on the right.
2. `2x = 15 - 5` -> `2x = 10`; operation: evaluate arithmetic on the right;
   rule: integer subtraction; changed region: `15 - 5`.
3. `2x = 10` -> `x = 10 / 2`; operation: divide both sides by 2; rule:
   division property of equality with nonzero divisor; changed region: `2x`
   and `10`.
4. `x = 10 / 2` -> `x = 5`; operation: evaluate arithmetic; rule: integer
   division; changed region: `10 / 2`; `is_final = true`.

Each step must carry the required fields, node identifiers/spans, equivalent
before/after states, and verification metadata. This sequence is implemented
and covered by the golden test in `tests/steps.rs`.

## 6. Verification strategy (planned)

- Unit tests for every rule and its preconditions.
- Golden tests for representative problems, including this example.
- Property tests: substituting each candidate solution back into the
  original equation must evaluate to an identity within the declared domain.
- Regression tests for every transformation bug.
- Serialization round-trip tests for step and result structures.
- Fuzz tests for deserialization of step/result documents.

## 7. Completion gate for v0.3.0

Status: all criteria below are met on the v0.3.0 branch within the documented
scope. The full gate passed with 143 integration tests and 151 doc tests.

The API is complete only when:

- deterministic, mathematically justified steps are generated for supported
  problems;
- every step contains the required fields and real node identifiers/spans;
- final solutions are verified against the original equation where
  possible;
- golden tests for `2x + 5 = 15` and other representative problems pass;
- exact and display results are separate;
- no step is generated without a corresponding engine transformation.
