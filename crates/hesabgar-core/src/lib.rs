//! Application services and versioned request/response contracts for hesabgar.
//!
//! `hesabgar-core` turns the public Tusi API into a small service boundary for
//! desktop and frontend applications. It routes evaluation, expression
//! operations, equation solving, and set operations through one typed request
//! model, returns structured diagnostics, and serializes both requests and
//! responses with the versioned `hesabgar-service-v1:` contract.
//!
//! The crate has no runtime dependencies beyond `tusi` and uses no `unsafe`
//! code.
//!
//! # Example
//!
//! ```
//! use hesabgar_core::{Service, ServiceRequest, ServiceResponse, ServiceResult};
//!
//! let service = Service::new();
//! let request = ServiceRequest::evaluate_with("x^2 + 1", "x", "3");
//! assert!(request.serialize().starts_with("hesabgar-service-v1:"));
//!
//! let response = service.execute(&request);
//! let Some(ServiceResult::Value(value)) = response.result() else {
//!     panic!("expected a value result");
//! };
//! assert_eq!(value.canonical, "10");
//!
//! let wire = response.serialize();
//! let decoded = ServiceResponse::deserialize(&wire).expect("valid response contract");
//! assert_eq!(decoded, response);
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod codec;
mod expression;
mod model;
mod service;
mod trace;

pub use expression::{ExpressionStep, ExpressionTrace, ExpressionTraceResult};
pub use model::{
    Explanation, ExpressionOperation, ExpressionOutput, SERVICE_CONTRACT_VERSION,
    SERVICE_SERIALIZATION_PREFIX, ServiceDiagnostic, ServiceError, ServiceErrorKind,
    ServiceOutcome, ServiceRequest, ServiceResponse, ServiceResult, SetOutput, SolveOutput,
    ValueOutput,
};
pub use service::Service;
pub use trace::{
    SolveCondition, SolveNodeId, SolveRegion, SolveRegionTarget, SolveSide, SolveSpan, SolveStep,
    SolveTrace, final_verification_text,
};
