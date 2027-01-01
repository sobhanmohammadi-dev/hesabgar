//! Validation and previews for workspace objects through `hesabgar-core`.

use hesabgar_core::{
    ExpressionOperation, Service, ServiceDiagnostic, ServiceError, ServiceErrorKind,
    ServiceOutcome, ServiceRequest, ServiceResponse, ServiceResult,
};

use crate::model::{ObjectKind, Workspace, WorkspaceObject};

/// Validation preview for one workspace object.
#[derive(Clone, Debug, PartialEq)]
pub enum ObjectPreview {
    /// Plain note content needs no mathematical validation.
    Plain,
    /// Content parsed and validated successfully.
    Valid {
        /// Display text produced by the service.
        display: String,
        /// Structured diagnostics returned with the result.
        diagnostics: Vec<ServiceDiagnostic>,
    },
    /// Content failed validation or evaluation.
    Invalid {
        /// Stable service error.
        error: ServiceError,
        /// Diagnostics collected before the failure.
        diagnostics: Vec<ServiceDiagnostic>,
    },
}

impl ObjectPreview {
    /// Returns `true` for a plain note.
    pub fn is_plain(&self) -> bool {
        matches!(self, Self::Plain)
    }

    /// Returns `true` for invalid content.
    pub fn is_invalid(&self) -> bool {
        matches!(self, Self::Invalid { .. })
    }

    /// Returns the display text for a valid preview.
    pub fn display(&self) -> Option<&str> {
        match self {
            Self::Valid { display, .. } => Some(display),
            Self::Plain | Self::Invalid { .. } => None,
        }
    }

    /// Returns diagnostics attached to a preview.
    pub fn diagnostics(&self) -> &[ServiceDiagnostic] {
        match self {
            Self::Plain => &[],
            Self::Valid { diagnostics, .. } | Self::Invalid { diagnostics, .. } => diagnostics,
        }
    }
}

impl Workspace {
    /// Returns a validation preview for one object.
    pub fn preview(&self, id: crate::ObjectId, service: &Service) -> Option<ObjectPreview> {
        self.object(id)
            .map(|object| preview_object(object, service))
    }
}

/// Validates one object through the public `hesabgar-core` service.
///
/// - Expressions use `Simplify` so free symbols are allowed and the
///   canonical form is shown.
/// - Equations use `Solve` with target symbol `x` and show the display
///   solution or the service error. This is a validation preview only; the
///   interactive step interfaces live in `solve.rs` and `expression.rs`.
/// - Sets use the set request and show canonical text with cardinality.
/// - Notes are plain text and are not parsed.
pub fn preview_object(object: &WorkspaceObject, service: &Service) -> ObjectPreview {
    match object.kind() {
        ObjectKind::Note => ObjectPreview::Plain,
        ObjectKind::Expression => {
            if object.content().trim().is_empty() {
                return empty_content_preview();
            }
            let response = service.execute(&ServiceRequest::expression(
                object.content(),
                ExpressionOperation::Simplify,
            ));
            preview_response(response, |result| match result {
                ServiceResult::Expression(output) => Some(output.canonical),
                _ => None,
            })
        }
        ObjectKind::Equation => {
            if object.content().trim().is_empty() {
                return empty_content_preview();
            }
            let response = service.execute(&ServiceRequest::solve(object.content(), "x"));
            preview_response(response, |result| match result {
                ServiceResult::Solve(output) => Some(output.display_solution),
                _ => None,
            })
        }
        ObjectKind::Set => {
            if object.content().trim().is_empty() {
                return empty_content_preview();
            }
            let response = service.execute(&ServiceRequest::set(object.content()));
            preview_response(response, |result| match result {
                ServiceResult::Set(output) => Some(format!(
                    "{} (cardinality {})",
                    output.canonical, output.cardinality
                )),
                _ => None,
            })
        }
    }
}

fn empty_content_preview() -> ObjectPreview {
    ObjectPreview::Invalid {
        error: ServiceError {
            kind: ServiceErrorKind::Parse,
            message: "content is empty".to_string(),
            position: None,
        },
        diagnostics: Vec::new(),
    }
}

fn preview_response(
    response: ServiceResponse,
    extract: impl FnOnce(ServiceResult) -> Option<String>,
) -> ObjectPreview {
    let ServiceResponse {
        outcome,
        diagnostics,
    } = response;
    match outcome {
        ServiceOutcome::Success(result) => match extract(result) {
            Some(display) => ObjectPreview::Valid {
                display,
                diagnostics,
            },
            None => ObjectPreview::Invalid {
                error: ServiceError::serialization("service returned an unexpected result kind"),
                diagnostics,
            },
        },
        ServiceOutcome::Failure(error) => ObjectPreview::Invalid { error, diagnostics },
    }
}
