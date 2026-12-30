//! Structured diagnostics for validation and variable scopes.

use core::fmt;

/// Stable category of a structured diagnostic.
///
/// Each code has a short ASCII code string such as `E001` and a stable name.
///
/// # Examples
///
/// ```
/// use tusi::symbolic::DiagnosticCode;
///
/// assert_eq!(DiagnosticCode::UndefinedSymbol.code(), "E001");
/// assert_eq!(DiagnosticCode::DomainError.name(), "domain-error");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DiagnosticCode {
    /// A symbol was not declared in the scope or context.
    UndefinedSymbol,
    /// An operation divides by a known zero value.
    DivisionByZero,
    /// An expression violates a real domain rule.
    DomainError,
    /// A built-in function has the wrong number of arguments.
    FunctionArity,
    /// A user-defined function is not supported by evaluation.
    UnsupportedFunction,
    /// A variable declaration conflicts with an earlier declaration or value.
    DeclarationConflict,
    /// An equation or relation has an unsupported structure.
    EquationStructure,
}

impl DiagnosticCode {
    /// Returns the short stable code string.
    ///
    /// Cost: `O(1)`.
    pub const fn code(self) -> &'static str {
        match self {
            Self::UndefinedSymbol => "E001",
            Self::DivisionByZero => "E002",
            Self::DomainError => "E003",
            Self::FunctionArity => "E004",
            Self::UnsupportedFunction => "E005",
            Self::DeclarationConflict => "E006",
            Self::EquationStructure => "E007",
        }
    }

    /// Returns the stable kebab-case name.
    ///
    /// Cost: `O(1)`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::UndefinedSymbol => "undefined-symbol",
            Self::DivisionByZero => "division-by-zero",
            Self::DomainError => "domain-error",
            Self::FunctionArity => "function-arity",
            Self::UnsupportedFunction => "unsupported-function",
            Self::DeclarationConflict => "declaration-conflict",
            Self::EquationStructure => "equation-structure",
        }
    }
}

impl fmt::Display for DiagnosticCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

/// Importance of a structured diagnostic.
///
/// # Examples
///
/// ```
/// use tusi::symbolic::DiagnosticSeverity;
///
/// assert_eq!(DiagnosticSeverity::Error.to_string(), "error");
/// assert_eq!(DiagnosticSeverity::Warning.to_string(), "warning");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiagnosticSeverity {
    /// The input or expression is invalid for the requested operation.
    Error,
    /// The input is valid, but the operation has a limitation.
    Warning,
    /// Additional information that does not block an operation.
    Info,
}

impl fmt::Display for DiagnosticSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Error => f.write_str("error"),
            Self::Warning => f.write_str("warning"),
            Self::Info => f.write_str("info"),
        }
    }
}

/// A byte range in input text.
///
/// A span is half-open: it includes bytes from `start` up to `end`.
///
/// # Examples
///
/// ```
/// use tusi::symbolic::Span;
///
/// let span = Span::new(2, 5).unwrap();
/// assert_eq!(span.start(), 2);
/// assert_eq!(span.end(), 5);
/// assert_eq!(span.len(), 3);
/// assert!(Span::new(6, 2).is_none());
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Span {
    start: usize,
    end: usize,
}

impl Span {
    /// Creates a span when `start <= end`.
    pub const fn new(start: usize, end: usize) -> Option<Self> {
        if start <= end {
            Some(Self { start, end })
        } else {
            None
        }
    }

    /// Returns the inclusive start byte offset.
    ///
    /// Cost: `O(1)`.
    pub const fn start(self) -> usize {
        self.start
    }

    /// Returns the exclusive end byte offset.
    ///
    /// Cost: `O(1)`.
    pub const fn end(self) -> usize {
        self.end
    }

    /// Returns the span length in bytes.
    ///
    /// Cost: `O(1)`.
    pub const fn len(self) -> usize {
        self.end - self.start
    }

    /// Returns `true` when the span is empty.
    ///
    /// Cost: `O(1)`.
    pub const fn is_empty(self) -> bool {
        self.start == self.end
    }
}

/// A structured diagnostic with a code, message, optional span, and hint.
///
/// # Examples
///
/// ```
/// use tusi::symbolic::{Diagnostic, DiagnosticCode, DiagnosticSeverity, Span};
///
/// let diagnostic = Diagnostic::new(
///     DiagnosticCode::UndefinedSymbol,
///     DiagnosticSeverity::Error,
///     "undefined symbol 'x'",
/// )
/// .with_span(Span::new(0, 1).unwrap())
/// .with_suggestion("declare 'x' in the scope");
/// assert_eq!(diagnostic.code(), DiagnosticCode::UndefinedSymbol);
/// assert_eq!(diagnostic.span().unwrap().len(), 1);
/// assert!(diagnostic.is_error());
/// assert_eq!(
///     diagnostic.suggestion(),
///     Some("declare 'x' in the scope")
/// );
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    code: DiagnosticCode,
    severity: DiagnosticSeverity,
    message: String,
    span: Option<Span>,
    suggestion: Option<String>,
}

impl Diagnostic {
    /// Creates a diagnostic with the given code, severity, and message.
    pub fn new(
        code: DiagnosticCode,
        severity: DiagnosticSeverity,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code,
            severity,
            message: message.into(),
            span: None,
            suggestion: None,
        }
    }

    /// Adds a source span.
    pub fn with_span(mut self, span: Span) -> Self {
        self.span = Some(span);
        self
    }

    /// Adds a hint that may fix the problem.
    pub fn with_suggestion(mut self, suggestion: impl Into<String>) -> Self {
        self.suggestion = Some(suggestion.into());
        self
    }

    /// Returns the diagnostic code.
    pub fn code(&self) -> DiagnosticCode {
        self.code
    }

    /// Returns the severity.
    pub fn severity(&self) -> DiagnosticSeverity {
        self.severity
    }

    /// Returns the diagnostic message.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Returns the source span when one is known.
    pub fn span(&self) -> Option<Span> {
        self.span
    }

    /// Returns the hint when one is present.
    pub fn suggestion(&self) -> Option<&str> {
        self.suggestion.as_deref()
    }

    /// Returns `true` when the severity is [`DiagnosticSeverity::Error`].
    pub fn is_error(&self) -> bool {
        self.severity == DiagnosticSeverity::Error
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}[{}] {}", self.severity, self.code, self.message)?;
        if let Some(span) = self.span {
            write!(f, " at bytes {}..{}", span.start(), span.end())?;
        }
        if let Some(suggestion) = &self.suggestion {
            write!(f, "; help: {suggestion}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Diagnostic {}
