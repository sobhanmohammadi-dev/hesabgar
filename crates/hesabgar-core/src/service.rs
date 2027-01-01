//! Application service execution over the Tusi public API.

use tusi::Value;
use tusi::symbolic::{
    Assignment, Context, ExplanationLevel, Limits, MathState, SolveRequest, Symbol,
};

use crate::model::{
    Explanation, ExpressionOperation, ExpressionOutput, ServiceDiagnostic, ServiceError,
    ServiceRequest, ServiceResponse, ServiceResult, SetOutput, SolveOutput, ValueOutput,
};

/// Stateless application service over a Tusi [`Context`].
///
/// The service owns only a Tusi context. All mathematical work runs through
/// Tusi's public API; this layer handles request routing, diagnostics, and
/// versioned response construction.
#[derive(Clone, Debug)]
pub struct Service {
    context: Context,
}

impl Default for Service {
    fn default() -> Self {
        Self::new()
    }
}

impl Service {
    /// Creates a service with default Tusi limits and no assumptions.
    pub fn new() -> Self {
        Self {
            context: Context::new(),
        }
    }

    /// Creates a service with explicit Tusi limits.
    pub fn with_limits(limits: Limits) -> Self {
        Self {
            context: Context::with_limits(limits),
        }
    }

    /// Creates a service from an existing Tusi context.
    pub fn with_context(context: Context) -> Self {
        Self { context }
    }

    /// Returns the Tusi context used by this service.
    pub fn context(&self) -> &Context {
        &self.context
    }

    /// Executes a typed request.
    pub fn execute(&self, request: &ServiceRequest) -> ServiceResponse {
        let mut diagnostics = Vec::new();
        match self.execute_request(request, &mut diagnostics) {
            Ok(result) => ServiceResponse::success(result, diagnostics),
            Err(error) => ServiceResponse::failure(error, diagnostics),
        }
    }

    /// Executes a serialized request and returns a serialized response.
    ///
    /// Invalid request documents produce a failed response with a
    /// [`crate::ServiceErrorKind::Serialization`] error instead of panicking.
    pub fn execute_serialized(&self, request_text: &str) -> String {
        match ServiceRequest::deserialize(request_text) {
            Ok(request) => self.execute(&request).serialize(),
            Err(error) => ServiceResponse::failure(error, Vec::new()).serialize(),
        }
    }

    fn execute_request(
        &self,
        request: &ServiceRequest,
        diagnostics: &mut Vec<ServiceDiagnostic>,
    ) -> Result<ServiceResult, ServiceError> {
        match request {
            ServiceRequest::Evaluate {
                expression,
                assignments,
            } => self.evaluate(expression, assignments, diagnostics),
            ServiceRequest::Expression {
                expression,
                operation,
            } => self.expression(expression, operation, diagnostics),
            ServiceRequest::Solve {
                equation,
                symbol,
                explanation,
            } => self.solve(equation, symbol, *explanation, diagnostics),
            ServiceRequest::Set { expression } => self.set(expression, diagnostics),
            ServiceRequest::SetRelation { relation } => self.set_relation(relation),
        }
    }

    fn evaluate(
        &self,
        expression: &str,
        assignments: &std::collections::BTreeMap<String, String>,
        diagnostics: &mut Vec<ServiceDiagnostic>,
    ) -> Result<ServiceResult, ServiceError> {
        let expr = self
            .context
            .parse(expression)
            .map_err(ServiceError::from_parse)?;
        collect_diagnostics(self.context.validate(&expr), diagnostics);
        let mut assignment = Assignment::new();
        for (name, value_text) in assignments {
            let symbol = parse_symbol(name)?;
            let value_expr = self
                .context
                .parse(value_text)
                .map_err(ServiceError::from_parse)?;
            collect_diagnostics(self.context.validate(&value_expr), diagnostics);
            let value = self
                .context
                .eval_exact(&value_expr, &Assignment::new())
                .map_err(ServiceError::from_math)?;
            assignment = assignment.with_exact(symbol, value);
        }
        let value = match self.context.eval(&expr, &assignment) {
            Ok(value) => value,
            Err(tusi::MathError::Unsupported { .. }) => {
                let (value, bound) = self
                    .context
                    .eval_approx(&expr, &assignment)
                    .map_err(ServiceError::from_math)?;
                Value::Approximate { value, bound }
            }
            Err(error) => return Err(ServiceError::from_math(error)),
        };
        Ok(ServiceResult::Value(ValueOutput::from_value(&value)))
    }

    fn expression(
        &self,
        expression: &str,
        operation: &ExpressionOperation,
        diagnostics: &mut Vec<ServiceDiagnostic>,
    ) -> Result<ServiceResult, ServiceError> {
        let expr = self
            .context
            .parse(expression)
            .map_err(ServiceError::from_parse)?;
        collect_diagnostics(self.context.validate(&expr), diagnostics);
        let result = match operation {
            ExpressionOperation::Simplify => self.context.simplify(&expr),
            ExpressionOperation::Expand => self
                .context
                .expand(&expr)
                .map_err(ServiceError::from_math)?,
            ExpressionOperation::Factor => self
                .context
                .factor(&expr)
                .map_err(ServiceError::from_math)?,
            ExpressionOperation::Differentiate { symbol } => {
                let symbol = parse_symbol(symbol)?;
                self.context
                    .differentiate(&expr, &symbol)
                    .map_err(ServiceError::from_math)?
            }
            ExpressionOperation::Integrate { symbol } => {
                let symbol = parse_symbol(symbol)?;
                self.context
                    .integrate(&expr, &symbol)
                    .map_err(ServiceError::from_math)?
            }
            ExpressionOperation::Substitute {
                symbol,
                replacement,
            } => {
                let symbol = parse_symbol(symbol)?;
                let replacement = self
                    .context
                    .parse(replacement)
                    .map_err(ServiceError::from_parse)?;
                collect_diagnostics(self.context.validate(&replacement), diagnostics);
                self.context.substitute(&expr, &symbol, &replacement)
            }
        };
        Ok(ServiceResult::Expression(ExpressionOutput {
            canonical: result.to_string(),
            serialized: result.serialize(),
        }))
    }

    fn solve(
        &self,
        equation_text: &str,
        symbol_name: &str,
        explanation: Explanation,
        diagnostics: &mut Vec<ServiceDiagnostic>,
    ) -> Result<ServiceResult, ServiceError> {
        let equation = self
            .context
            .parse_equation(equation_text)
            .map_err(ServiceError::from_parse)?;
        collect_diagnostics(self.context.validate_equation(&equation), diagnostics);
        let symbol = parse_symbol(symbol_name)?;
        let mut request = SolveRequest::new(MathState::new(equation), symbol);
        if explanation == Explanation::Detailed {
            request = request.with_explanation_level(ExplanationLevel::Detailed);
        }
        let result = self.context.solve_request(&request);
        if let Some(error) = result.error {
            return Err(ServiceError::from_math(error));
        }
        let result_document = result.serialize();
        Ok(ServiceResult::Solve(SolveOutput::from_parts(
            &result.exact_solution,
            result.display_solution,
            &result.steps,
            &result.verification,
            result_document,
        )))
    }

    fn set(
        &self,
        expression: &str,
        diagnostics: &mut Vec<ServiceDiagnostic>,
    ) -> Result<ServiceResult, ServiceError> {
        let set = self
            .context
            .parse_set(expression)
            .map_err(ServiceError::from_parse)?;
        for element in set.iter() {
            collect_diagnostics(self.context.validate(element), diagnostics);
        }
        Ok(ServiceResult::Set(SetOutput {
            canonical: set.to_string(),
            cardinality: set.cardinality(),
            serialized: set.serialize(),
        }))
    }

    fn set_relation(&self, relation: &str) -> Result<ServiceResult, ServiceError> {
        let holds = self
            .context
            .evaluate_set_relation(relation)
            .map_err(ServiceError::from_parse)?;
        Ok(ServiceResult::SetRelation(holds))
    }
}

fn parse_symbol(name: &str) -> Result<Symbol, ServiceError> {
    Symbol::new(name).map_err(ServiceError::from_math)
}

fn collect_diagnostics(items: Vec<tusi::Diagnostic>, diagnostics: &mut Vec<ServiceDiagnostic>) {
    diagnostics.extend(items.iter().map(ServiceDiagnostic::from_tusi));
}
