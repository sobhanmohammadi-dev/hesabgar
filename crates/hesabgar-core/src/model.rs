//! Request, response, error, and diagnostic types for the application service.

use std::collections::BTreeMap;

use tusi::symbolic::{Diagnostic, FinalVerification, ParseError, SolutionSet};
use tusi::{MathError, Value};

/// Version identifier of the serialized service contract.
pub const SERVICE_CONTRACT_VERSION: &str = "hesabgar-service-v1";

/// Prefix of serialized service requests and responses.
pub const SERVICE_SERIALIZATION_PREFIX: &str = "hesabgar-service-v1:";

/// Requested explanation detail for solving requests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Explanation {
    /// Keep only the operation sentence for each step.
    #[default]
    Compact,
    /// Append the mathematical rule statement to each step explanation.
    Detailed,
}

impl Explanation {
    /// Returns the stable contract name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Detailed => "detailed",
        }
    }
}

/// An expression transformation offered by the service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExpressionOperation {
    /// Simplify the expression with guarded canonical rules.
    Simplify,
    /// Expand the expression as a polynomial.
    Expand,
    /// Factor the expression as a polynomial.
    Factor,
    /// Differentiate with respect to `symbol`.
    Differentiate {
        /// Target symbol name.
        symbol: String,
    },
    /// Integrate with respect to `symbol`.
    Integrate {
        /// Target symbol name.
        symbol: String,
    },
    /// Replace `symbol` with `replacement`.
    Substitute {
        /// Symbol name to replace.
        symbol: String,
        /// Replacement expression text.
        replacement: String,
    },
}

/// A typed request accepted by [`Service`](crate::Service).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServiceRequest {
    /// Evaluate an expression with optional exact assignments.
    Evaluate {
        /// Expression text.
        expression: String,
        /// Exact rational assignments keyed by symbol name.
        assignments: BTreeMap<String, String>,
    },
    /// Apply an expression operation.
    Expression {
        /// Input expression text.
        expression: String,
        /// Requested expression operation.
        operation: ExpressionOperation,
    },
    /// Parse and solve an equation with a transformation trace.
    Solve {
        /// Equation text with `=`.
        equation: String,
        /// Target symbol name.
        symbol: String,
        /// Requested explanation level.
        explanation: Explanation,
    },
    /// Parse and normalize a finite set expression.
    Set {
        /// Finite set literal or set expression text.
        expression: String,
    },
    /// Evaluate a finite set relation.
    SetRelation {
        /// Membership, non-membership, equality, or inclusion text.
        relation: String,
    },
}

impl ServiceRequest {
    /// Creates an evaluate request with no assignments.
    pub fn evaluate(expression: impl Into<String>) -> Self {
        Self::Evaluate {
            expression: expression.into(),
            assignments: BTreeMap::new(),
        }
    }

    /// Creates an evaluate request with one exact assignment.
    pub fn evaluate_with(
        expression: impl Into<String>,
        symbol: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        let mut assignments = BTreeMap::new();
        assignments.insert(symbol.into(), value.into());
        Self::Evaluate {
            expression: expression.into(),
            assignments,
        }
    }

    /// Creates an expression request.
    pub fn expression(expression: impl Into<String>, operation: ExpressionOperation) -> Self {
        Self::Expression {
            expression: expression.into(),
            operation,
        }
    }

    /// Creates a solve request with compact explanations.
    pub fn solve(equation: impl Into<String>, symbol: impl Into<String>) -> Self {
        Self::Solve {
            equation: equation.into(),
            symbol: symbol.into(),
            explanation: Explanation::Compact,
        }
    }

    /// Creates a set request.
    pub fn set(expression: impl Into<String>) -> Self {
        Self::Set {
            expression: expression.into(),
        }
    }

    /// Creates a set relation request.
    pub fn set_relation(relation: impl Into<String>) -> Self {
        Self::SetRelation {
            relation: relation.into(),
        }
    }

    /// Returns the versioned serialized contract.
    pub fn serialize(&self) -> String {
        crate::codec::serialize_request(self)
    }

    /// Parses a versioned serialized request.
    ///
    /// # Errors
    ///
    /// Returns a [`ServiceErrorKind::Serialization`] error when the prefix,
    /// JSON syntax, or request schema is invalid.
    pub fn deserialize(text: &str) -> Result<Self, ServiceError> {
        crate::codec::parse_request(text)
    }
}

/// Result of evaluating an expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValueOutput {
    /// `true` when the evaluated value is exact.
    pub exact: bool,
    /// Canonical exact rational text, or canonical approximate text.
    pub canonical: String,
    /// Display text formatted with the default display policy.
    pub display: String,
    /// `true` when `display` has no rounding loss.
    pub display_exact: bool,
}

impl ValueOutput {
    pub(crate) fn from_value(value: &Value) -> Self {
        let formatted = value.format(&tusi::DisplayPolicy::default());
        let canonical = match value {
            Value::Exact(value) => value.to_string(),
            Value::Approximate { value, .. } => value.to_string(),
        };
        Self {
            exact: value.is_exact(),
            canonical,
            display: formatted.text,
            display_exact: formatted.exact,
        }
    }
}

/// Result of an expression transformation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpressionOutput {
    /// Canonical expression text.
    pub canonical: String,
    /// Versioned Tusi expression serialization (`tusi-expr-v1:`).
    pub serialized: String,
}

/// Result of solving an equation with a trace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SolveOutput {
    /// Display text for the solution.
    pub display_solution: String,
    /// Canonical exact solution text.
    pub exact_solution: String,
    /// Number of transformation steps.
    pub step_count: usize,
    /// Stable verification description.
    pub verification: String,
    /// Versioned step documents (`tusi-step-v1:`), one per step.
    pub step_documents: Vec<String>,
    /// Versioned solve-result document (`tusi-step-v1:`).
    pub result_document: String,
}

impl SolveOutput {
    pub(crate) fn from_parts(
        exact_solution: &SolutionSet,
        display_solution: String,
        steps: &[tusi::Step],
        verification: &FinalVerification,
        result_document: String,
    ) -> Self {
        Self {
            display_solution,
            exact_solution: solution_set_text(exact_solution),
            step_count: steps.len(),
            verification: verification_text(verification),
            step_documents: steps.iter().map(tusi::Step::serialize).collect(),
            result_document,
        }
    }
}

fn solution_set_text(solution: &SolutionSet) -> String {
    match solution {
        SolutionSet::Empty => "empty".to_string(),
        SolutionSet::Finite(values) => values
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" or "),
        SolutionSet::AllReals => "all real numbers".to_string(),
        SolutionSet::AllRealsExcept(values) => format!(
            "all real numbers except {}",
            values
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(" or ")
        ),
    }
}

fn verification_text(verification: &FinalVerification) -> String {
    match verification {
        FinalVerification::VerifiedAgainstOriginal => "verified_against_original".to_string(),
        FinalVerification::PartiallyVerified { reason } => {
            format!("partially_verified: {reason}")
        }
        FinalVerification::Unavailable { reason } => format!("unavailable: {reason}"),
    }
}

/// Result of parsing and normalizing a finite set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetOutput {
    /// Canonical set text, such as `{1, 2}`.
    pub canonical: String,
    /// Number of canonical elements.
    pub cardinality: usize,
    /// Versioned Tusi set serialization (`tusi-set-v1:`).
    pub serialized: String,
}

/// Typed successful response payload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServiceResult {
    /// Evaluation result.
    Value(ValueOutput),
    /// Expression operation result.
    Expression(ExpressionOutput),
    /// Equation solve result with transformation documents.
    Solve(SolveOutput),
    /// Normalized finite set result.
    Set(SetOutput),
    /// Evaluation of a set relation.
    SetRelation(bool),
}

/// Stable error category of the service boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceErrorKind {
    /// Expression, equation, set, or relation syntax error.
    Parse,
    /// A configured parser or work limit was exceeded.
    Limit,
    /// A mathematical domain precondition failed.
    Domain,
    /// Division by zero.
    DivisionByZero,
    /// Numeric overflow.
    Overflow,
    /// Valid mathematics outside the implemented Tusi subset.
    Unsupported,
    /// The operation was cancelled.
    Cancelled,
    /// Invalid request or response serialization/schema.
    Serialization,
}

impl ServiceErrorKind {
    /// Returns the stable contract name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Parse => "parse",
            Self::Limit => "limit",
            Self::Domain => "domain",
            Self::DivisionByZero => "division_by_zero",
            Self::Overflow => "overflow",
            Self::Unsupported => "unsupported",
            Self::Cancelled => "cancelled",
            Self::Serialization => "serialization",
        }
    }

    pub(crate) fn from_str(value: &str) -> Option<Self> {
        match value {
            "parse" => Some(Self::Parse),
            "limit" => Some(Self::Limit),
            "domain" => Some(Self::Domain),
            "division_by_zero" => Some(Self::DivisionByZero),
            "overflow" => Some(Self::Overflow),
            "unsupported" => Some(Self::Unsupported),
            "cancelled" => Some(Self::Cancelled),
            "serialization" => Some(Self::Serialization),
            _ => None,
        }
    }
}

/// Error returned by the service boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceError {
    /// Stable error category.
    pub kind: ServiceErrorKind,
    /// Human-readable message.
    pub message: String,
    /// Byte position in the input text when known.
    pub position: Option<usize>,
}

impl ServiceError {
    /// Creates a serialization error without a source position.
    pub fn serialization(message: impl Into<String>) -> Self {
        Self {
            kind: ServiceErrorKind::Serialization,
            message: message.into(),
            position: None,
        }
    }

    pub(crate) fn serialization_at(position: usize, message: impl Into<String>) -> Self {
        Self {
            kind: ServiceErrorKind::Serialization,
            message: message.into(),
            position: Some(position),
        }
    }

    /// Converts a Tusi parse error into a service error.
    pub fn from_parse(error: ParseError) -> Self {
        let position = error.position();
        let kind = if matches!(error, ParseError::Limit { .. }) {
            ServiceErrorKind::Limit
        } else {
            ServiceErrorKind::Parse
        };
        Self {
            kind,
            message: error.reason(),
            position: Some(position),
        }
    }

    /// Converts a Tusi mathematical error into a service error.
    pub fn from_math(error: MathError) -> Self {
        let kind = match error {
            MathError::DivisionByZero => ServiceErrorKind::DivisionByZero,
            MathError::Domain { .. } => ServiceErrorKind::Domain,
            MathError::Overflow => ServiceErrorKind::Overflow,
            MathError::Unsupported { .. } => ServiceErrorKind::Unsupported,
            MathError::Cancelled => ServiceErrorKind::Cancelled,
        };
        Self {
            kind,
            message: error.to_string(),
            position: None,
        }
    }
}

/// Serializable structured diagnostic from Tusi validation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceDiagnostic {
    /// Stable short code such as `E003`.
    pub code: String,
    /// Stable kebab-case name such as `domain-error`.
    pub name: String,
    /// Severity such as `error`, `warning`, or `info`.
    pub severity: String,
    /// Diagnostic message.
    pub message: String,
    /// Inclusive start byte offset of the span, when present.
    pub span_start: Option<usize>,
    /// Exclusive end byte offset of the span, when present.
    pub span_end: Option<usize>,
    /// Optional help text.
    pub suggestion: Option<String>,
}

impl ServiceDiagnostic {
    pub(crate) fn from_tusi(diagnostic: &Diagnostic) -> Self {
        let span = diagnostic.span();
        Self {
            code: diagnostic.code().code().to_string(),
            name: diagnostic.code().name().to_string(),
            severity: diagnostic.severity().to_string(),
            message: diagnostic.message().to_string(),
            span_start: span.map(tusi::Span::start),
            span_end: span.map(tusi::Span::end),
            suggestion: diagnostic.suggestion().map(str::to_string),
        }
    }
}

/// Outcome of one service request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServiceOutcome {
    /// Successful result.
    Success(ServiceResult),
    /// Failed request.
    Failure(ServiceError),
}

/// Typed response returned by the application service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceResponse {
    /// Success result or failure error.
    pub outcome: ServiceOutcome,
    /// Validation diagnostics collected during the request.
    pub diagnostics: Vec<ServiceDiagnostic>,
}

impl ServiceResponse {
    /// Creates a successful response.
    pub fn success(result: ServiceResult, diagnostics: Vec<ServiceDiagnostic>) -> Self {
        Self {
            outcome: ServiceOutcome::Success(result),
            diagnostics,
        }
    }

    /// Creates a failed response.
    pub fn failure(error: ServiceError, diagnostics: Vec<ServiceDiagnostic>) -> Self {
        Self {
            outcome: ServiceOutcome::Failure(error),
            diagnostics,
        }
    }

    /// Returns `true` for a successful response.
    pub fn is_ok(&self) -> bool {
        matches!(self.outcome, ServiceOutcome::Success(_))
    }

    /// Returns the successful result when present.
    pub fn result(&self) -> Option<&ServiceResult> {
        match &self.outcome {
            ServiceOutcome::Success(result) => Some(result),
            ServiceOutcome::Failure(_) => None,
        }
    }

    /// Returns the failure error when present.
    pub fn error(&self) -> Option<&ServiceError> {
        match &self.outcome {
            ServiceOutcome::Success(_) => None,
            ServiceOutcome::Failure(error) => Some(error),
        }
    }

    /// Returns the versioned serialized response.
    pub fn serialize(&self) -> String {
        crate::codec::serialize_response(self)
    }

    /// Parses a versioned serialized response.
    ///
    /// # Errors
    ///
    /// Returns a [`ServiceErrorKind::Serialization`] error when the prefix,
    /// JSON syntax, or response schema is invalid.
    pub fn deserialize(text: &str) -> Result<Self, ServiceError> {
        crate::codec::parse_response(text)
    }
}
