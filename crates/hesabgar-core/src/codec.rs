//! Versioned JSON serialization for service requests and responses.

use std::collections::BTreeMap;

use crate::model::{
    Explanation, ExpressionOperation, ExpressionOutput, SERVICE_SERIALIZATION_PREFIX,
    ServiceDiagnostic, ServiceError, ServiceErrorKind, ServiceOutcome, ServiceRequest,
    ServiceResponse, ServiceResult, SetOutput, SolveOutput, ValueOutput,
};

#[derive(Clone, Debug, PartialEq, Eq)]
enum Json {
    Null,
    Bool(bool),
    Integer(u64),
    String(String),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

fn object<const N: usize>(entries: [(&str, Json); N]) -> Json {
    Json::Object(
        entries
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

fn string(value: impl Into<String>) -> Json {
    Json::String(value.into())
}

fn optional_u64_json(value: Option<usize>) -> Json {
    match value {
        Some(value) => Json::Integer(value as u64),
        None => Json::Null,
    }
}

fn optional_string_json(value: &Option<String>) -> Json {
    match value {
        Some(value) => Json::String(value.clone()),
        None => Json::Null,
    }
}

fn write_json(value: &Json, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(true) => out.push_str("true"),
        Json::Bool(false) => out.push_str("false"),
        Json::Integer(value) => out.push_str(&value.to_string()),
        Json::String(value) => write_json_string(value, out),
        Json::Array(values) => {
            out.push('[');
            for (index, entry) in values.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_json(entry, out);
            }
            out.push(']');
        }
        Json::Object(entries) => {
            out.push('{');
            for (index, (key, entry)) in entries.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_json_string(key, out);
                out.push(':');
                write_json(entry, out);
            }
            out.push('}');
        }
    }
}

fn write_json_string(value: &str, out: &mut String) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
}

fn encode(value: &Json) -> String {
    let mut out = String::from(SERVICE_SERIALIZATION_PREFIX);
    write_json(value, &mut out);
    out
}

struct JsonParser<'a> {
    text: &'a str,
    bytes: &'a [u8],
    pos: usize,
    base: usize,
}

impl<'a> JsonParser<'a> {
    fn new(text: &'a str, base: usize) -> Self {
        Self {
            text,
            bytes: text.as_bytes(),
            pos: 0,
            base,
        }
    }

    fn error(&self, reason: impl Into<String>) -> ServiceError {
        ServiceError::serialization_at(self.base + self.pos, reason)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.pos += 1;
        }
    }

    fn parse_value(&mut self) -> Result<Json, ServiceError> {
        self.skip_whitespace();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => Ok(Json::String(self.parse_string()?)),
            Some(b't') => self.parse_literal("true", Json::Bool(true)),
            Some(b'f') => self.parse_literal("false", Json::Bool(false)),
            Some(b'n') => self.parse_literal("null", Json::Null),
            Some(b'0'..=b'9') => self.parse_integer(),
            Some(_) => Err(self.error("unexpected JSON token")),
            None => Err(self.error("unexpected end of JSON")),
        }
    }

    fn parse_literal(&mut self, text: &str, value: Json) -> Result<Json, ServiceError> {
        if self.text[self.pos..].starts_with(text) {
            self.pos += text.len();
            Ok(value)
        } else {
            Err(self.error("invalid JSON literal"))
        }
    }

    fn parse_integer(&mut self) -> Result<Json, ServiceError> {
        let start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        let digits = &self.text[start..self.pos];
        if digits.len() > 1 && digits.starts_with('0') {
            return Err(self.error("leading zero in JSON integer"));
        }
        let value = digits
            .parse::<u64>()
            .map_err(|_| self.error("JSON integer is out of range"))?;
        Ok(Json::Integer(value))
    }

    fn parse_string(&mut self) -> Result<String, ServiceError> {
        if self.peek() != Some(b'"') {
            return Err(self.error("expected JSON string"));
        }
        self.pos += 1;
        let mut out = String::new();
        loop {
            let byte = self
                .bytes
                .get(self.pos)
                .copied()
                .ok_or_else(|| self.error("unterminated JSON string"))?;
            match byte {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.pos += 1;
                    let escape = self
                        .bytes
                        .get(self.pos)
                        .copied()
                        .ok_or_else(|| self.error("unterminated JSON escape"))?;
                    self.pos += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            let ch = char::from_u32(code)
                                .ok_or_else(|| self.error("invalid unicode escape"))?;
                            out.push(ch);
                        }
                        _ => return Err(self.error("invalid JSON escape")),
                    }
                }
                byte if byte < 0x20 => {
                    return Err(self.error("control character in JSON string"));
                }
                _ => {
                    let ch = self.text[self.pos..]
                        .chars()
                        .next()
                        .ok_or_else(|| self.error("invalid JSON string"))?;
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u32, ServiceError> {
        let mut value = 0_u32;
        for _ in 0..4 {
            let byte = self
                .bytes
                .get(self.pos)
                .copied()
                .ok_or_else(|| self.error("short unicode escape"))?;
            let digit = match byte {
                b'0'..=b'9' => u32::from(byte - b'0'),
                b'a'..=b'f' => u32::from(byte - b'a' + 10),
                b'A'..=b'F' => u32::from(byte - b'A' + 10),
                _ => return Err(self.error("invalid unicode escape digit")),
            };
            value = value * 16 + digit;
            self.pos += 1;
        }
        Ok(value)
    }

    fn parse_array(&mut self) -> Result<Json, ServiceError> {
        self.pos += 1;
        self.skip_whitespace();
        let mut values = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Array(values));
        }
        loop {
            values.push(self.parse_value()?);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Array(values));
                }
                _ => return Err(self.error("expected ',' or ']' in JSON array")),
            }
        }
    }

    fn parse_object(&mut self) -> Result<Json, ServiceError> {
        self.pos += 1;
        self.skip_whitespace();
        let mut entries = BTreeMap::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Object(entries));
        }
        loop {
            self.skip_whitespace();
            let key = self.parse_string()?;
            self.skip_whitespace();
            if self.peek() != Some(b':') {
                return Err(self.error("expected ':' in JSON object"));
            }
            self.pos += 1;
            let value = self.parse_value()?;
            if entries.insert(key.clone(), value).is_some() {
                return Err(self.error(format!("duplicate JSON field '{key}'")));
            }
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Object(entries));
                }
                _ => return Err(self.error("expected ',' or '}' in JSON object")),
            }
        }
    }

    fn finish(&mut self) -> Result<(), ServiceError> {
        self.skip_whitespace();
        if self.peek().is_none() {
            Ok(())
        } else {
            Err(self.error("unexpected trailing characters after JSON value"))
        }
    }
}

fn parse_document(text: &str) -> Result<Json, ServiceError> {
    let Some(rest) = text.strip_prefix(SERVICE_SERIALIZATION_PREFIX) else {
        return Err(ServiceError::serialization_at(
            0,
            format!("missing serialization version prefix '{SERVICE_SERIALIZATION_PREFIX}'"),
        ));
    };
    let mut parser = JsonParser::new(rest, SERVICE_SERIALIZATION_PREFIX.len());
    let value = parser.parse_value()?;
    parser.finish()?;
    Ok(value)
}

fn schema_error(reason: impl Into<String>) -> ServiceError {
    ServiceError::serialization(reason)
}

fn expect_object<'a>(
    value: &'a Json,
    context: &str,
) -> Result<&'a BTreeMap<String, Json>, ServiceError> {
    match value {
        Json::Object(entries) => Ok(entries),
        _ => Err(schema_error(format!("{context} must be an object"))),
    }
}

fn expect_array<'a>(value: &'a Json, context: &str) -> Result<&'a [Json], ServiceError> {
    match value {
        Json::Array(values) => Ok(values),
        _ => Err(schema_error(format!("{context} must be an array"))),
    }
}

fn expect_string(value: &Json, context: &str) -> Result<String, ServiceError> {
    match value {
        Json::String(text) => Ok(text.clone()),
        _ => Err(schema_error(format!("{context} must be a string"))),
    }
}

fn expect_bool(value: &Json, context: &str) -> Result<bool, ServiceError> {
    match value {
        Json::Bool(value) => Ok(*value),
        _ => Err(schema_error(format!("{context} must be a boolean"))),
    }
}

fn expect_u64(value: &Json, context: &str) -> Result<u64, ServiceError> {
    match value {
        Json::Integer(value) => Ok(*value),
        _ => Err(schema_error(format!(
            "{context} must be a nonnegative integer"
        ))),
    }
}

fn required<'a>(
    entries: &'a BTreeMap<String, Json>,
    key: &str,
    context: &str,
) -> Result<&'a Json, ServiceError> {
    entries
        .get(key)
        .ok_or_else(|| schema_error(format!("{context} is missing required field '{key}'")))
}

fn no_extra_fields(
    entries: &BTreeMap<String, Json>,
    allowed: &[&str],
    context: &str,
) -> Result<(), ServiceError> {
    for key in entries.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(schema_error(format!(
                "{context} has unexpected field '{key}'"
            )));
        }
    }
    Ok(())
}

fn optional_usize_field(
    entries: &BTreeMap<String, Json>,
    key: &str,
    context: &str,
) -> Result<Option<usize>, ServiceError> {
    match entries.get(key) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Integer(value)) => usize::try_from(*value)
            .map(Some)
            .map_err(|_| schema_error(format!("{context}.{key} is out of range"))),
        Some(_) => Err(schema_error(format!(
            "{context}.{key} must be a nonnegative integer or null"
        ))),
    }
}

fn explain_as_str(explanation: Explanation) -> &'static str {
    explanation.as_str()
}

fn explain_from_str(value: &str) -> Result<Explanation, ServiceError> {
    match value {
        "compact" => Ok(Explanation::Compact),
        "detailed" => Ok(Explanation::Detailed),
        other => Err(schema_error(format!(
            "request.explanation has unknown value '{other}'"
        ))),
    }
}

pub(crate) fn serialize_request(request: &ServiceRequest) -> String {
    let value = match request {
        ServiceRequest::Evaluate {
            expression,
            assignments,
        } => {
            let assignments = assignments
                .iter()
                .map(|(key, value)| (key.clone(), string(value.clone())))
                .collect();
            object([
                ("kind", string("evaluate")),
                ("expression", string(expression.clone())),
                ("assignments", Json::Object(assignments)),
            ])
        }
        ServiceRequest::Expression {
            expression,
            operation,
        } => match operation {
            ExpressionOperation::Simplify => object([
                ("kind", string("expression")),
                ("expression", string(expression.clone())),
                ("operation", string("simplify")),
            ]),
            ExpressionOperation::Expand => object([
                ("kind", string("expression")),
                ("expression", string(expression.clone())),
                ("operation", string("expand")),
            ]),
            ExpressionOperation::Factor => object([
                ("kind", string("expression")),
                ("expression", string(expression.clone())),
                ("operation", string("factor")),
            ]),
            ExpressionOperation::Differentiate { symbol } => object([
                ("kind", string("expression")),
                ("expression", string(expression.clone())),
                ("operation", string("differentiate")),
                ("symbol", string(symbol.clone())),
            ]),
            ExpressionOperation::Integrate { symbol } => object([
                ("kind", string("expression")),
                ("expression", string(expression.clone())),
                ("operation", string("integrate")),
                ("symbol", string(symbol.clone())),
            ]),
            ExpressionOperation::Substitute {
                symbol,
                replacement,
            } => object([
                ("kind", string("expression")),
                ("expression", string(expression.clone())),
                ("operation", string("substitute")),
                ("symbol", string(symbol.clone())),
                ("replacement", string(replacement.clone())),
            ]),
        },
        ServiceRequest::Solve {
            equation,
            symbol,
            explanation,
        } => object([
            ("kind", string("solve")),
            ("equation", string(equation.clone())),
            ("symbol", string(symbol.clone())),
            ("explanation", string(explain_as_str(*explanation))),
        ]),
        ServiceRequest::Set { expression } => object([
            ("kind", string("set")),
            ("expression", string(expression.clone())),
        ]),
        ServiceRequest::SetRelation { relation } => object([
            ("kind", string("set_relation")),
            ("relation", string(relation.clone())),
        ]),
    };
    encode(&value)
}

pub(crate) fn parse_request(text: &str) -> Result<ServiceRequest, ServiceError> {
    let value = parse_document(text)?;
    let entries = expect_object(&value, "request")?;
    let kind = expect_string(required(entries, "kind", "request")?, "request.kind")?;
    match kind.as_str() {
        "evaluate" => {
            no_extra_fields(entries, &["kind", "expression", "assignments"], "request")?;
            let expression = expect_string(
                required(entries, "expression", "request")?,
                "request.expression",
            )?;
            let assignment_entries = expect_object(
                required(entries, "assignments", "request")?,
                "request.assignments",
            )?;
            let mut assignments = BTreeMap::new();
            for (name, value) in assignment_entries {
                assignments.insert(
                    name.clone(),
                    expect_string(value, &format!("request.assignments.{name}"))?,
                );
            }
            Ok(ServiceRequest::Evaluate {
                expression,
                assignments,
            })
        }
        "expression" => {
            let expression = expect_string(
                required(entries, "expression", "request")?,
                "request.expression",
            )?;
            let operation = expect_string(
                required(entries, "operation", "request")?,
                "request.operation",
            )?;
            match operation.as_str() {
                "simplify" => {
                    no_extra_fields(entries, &["kind", "expression", "operation"], "request")?;
                    Ok(ServiceRequest::Expression {
                        expression,
                        operation: ExpressionOperation::Simplify,
                    })
                }
                "expand" => {
                    no_extra_fields(entries, &["kind", "expression", "operation"], "request")?;
                    Ok(ServiceRequest::Expression {
                        expression,
                        operation: ExpressionOperation::Expand,
                    })
                }
                "factor" => {
                    no_extra_fields(entries, &["kind", "expression", "operation"], "request")?;
                    Ok(ServiceRequest::Expression {
                        expression,
                        operation: ExpressionOperation::Factor,
                    })
                }
                "differentiate" => {
                    no_extra_fields(
                        entries,
                        &["kind", "expression", "operation", "symbol"],
                        "request",
                    )?;
                    let symbol =
                        expect_string(required(entries, "symbol", "request")?, "request.symbol")?;
                    Ok(ServiceRequest::Expression {
                        expression,
                        operation: ExpressionOperation::Differentiate { symbol },
                    })
                }
                "integrate" => {
                    no_extra_fields(
                        entries,
                        &["kind", "expression", "operation", "symbol"],
                        "request",
                    )?;
                    let symbol =
                        expect_string(required(entries, "symbol", "request")?, "request.symbol")?;
                    Ok(ServiceRequest::Expression {
                        expression,
                        operation: ExpressionOperation::Integrate { symbol },
                    })
                }
                "substitute" => {
                    no_extra_fields(
                        entries,
                        &["kind", "expression", "operation", "symbol", "replacement"],
                        "request",
                    )?;
                    let symbol =
                        expect_string(required(entries, "symbol", "request")?, "request.symbol")?;
                    let replacement = expect_string(
                        required(entries, "replacement", "request")?,
                        "request.replacement",
                    )?;
                    Ok(ServiceRequest::Expression {
                        expression,
                        operation: ExpressionOperation::Substitute {
                            symbol,
                            replacement,
                        },
                    })
                }
                other => Err(schema_error(format!(
                    "request.operation has unknown value '{other}'"
                ))),
            }
        }
        "solve" => {
            no_extra_fields(
                entries,
                &["kind", "equation", "symbol", "explanation"],
                "request",
            )?;
            let equation = expect_string(
                required(entries, "equation", "request")?,
                "request.equation",
            )?;
            let symbol = expect_string(required(entries, "symbol", "request")?, "request.symbol")?;
            let explanation = match entries.get("explanation") {
                Some(value) => explain_from_str(&expect_string(value, "request.explanation")?)?,
                None => Explanation::Compact,
            };
            Ok(ServiceRequest::Solve {
                equation,
                symbol,
                explanation,
            })
        }
        "set" => {
            no_extra_fields(entries, &["kind", "expression"], "request")?;
            let expression = expect_string(
                required(entries, "expression", "request")?,
                "request.expression",
            )?;
            Ok(ServiceRequest::Set { expression })
        }
        "set_relation" => {
            no_extra_fields(entries, &["kind", "relation"], "request")?;
            let relation = expect_string(
                required(entries, "relation", "request")?,
                "request.relation",
            )?;
            Ok(ServiceRequest::SetRelation { relation })
        }
        other => Err(schema_error(format!(
            "request.kind has unknown value '{other}'"
        ))),
    }
}

fn diagnostic_json(diagnostic: &ServiceDiagnostic) -> Json {
    object([
        ("code", string(diagnostic.code.clone())),
        ("name", string(diagnostic.name.clone())),
        ("severity", string(diagnostic.severity.clone())),
        ("message", string(diagnostic.message.clone())),
        ("span_start", optional_u64_json(diagnostic.span_start)),
        ("span_end", optional_u64_json(diagnostic.span_end)),
        ("suggestion", optional_string_json(&diagnostic.suggestion)),
    ])
}

fn parse_diagnostic(value: &Json, context: &str) -> Result<ServiceDiagnostic, ServiceError> {
    let entries = expect_object(value, context)?;
    no_extra_fields(
        entries,
        &[
            "code",
            "name",
            "severity",
            "message",
            "span_start",
            "span_end",
            "suggestion",
        ],
        context,
    )?;
    let suggestion = match entries.get("suggestion") {
        None | Some(Json::Null) => None,
        Some(Json::String(text)) => Some(text.clone()),
        Some(_) => {
            return Err(schema_error(format!(
                "{context}.suggestion must be a string or null"
            )));
        }
    };
    Ok(ServiceDiagnostic {
        code: expect_string(
            required(entries, "code", context)?,
            &format!("{context}.code"),
        )?,
        name: expect_string(
            required(entries, "name", context)?,
            &format!("{context}.name"),
        )?,
        severity: expect_string(
            required(entries, "severity", context)?,
            &format!("{context}.severity"),
        )?,
        message: expect_string(
            required(entries, "message", context)?,
            &format!("{context}.message"),
        )?,
        span_start: optional_usize_field(entries, "span_start", context)?,
        span_end: optional_usize_field(entries, "span_end", context)?,
        suggestion,
    })
}

fn result_json(result: &ServiceResult) -> Json {
    match result {
        ServiceResult::Value(output) => object([
            ("kind", string("value")),
            ("exact", Json::Bool(output.exact)),
            ("canonical", string(output.canonical.clone())),
            ("display", string(output.display.clone())),
            ("display_exact", Json::Bool(output.display_exact)),
        ]),
        ServiceResult::Expression(output) => object([
            ("kind", string("expression")),
            ("canonical", string(output.canonical.clone())),
            ("serialized", string(output.serialized.clone())),
        ]),
        ServiceResult::Solve(output) => object([
            ("kind", string("solve")),
            ("display_solution", string(output.display_solution.clone())),
            ("exact_solution", string(output.exact_solution.clone())),
            ("step_count", Json::Integer(output.step_count as u64)),
            ("verification", string(output.verification.clone())),
            (
                "step_documents",
                Json::Array(
                    output
                        .step_documents
                        .iter()
                        .map(|document| string(document.clone()))
                        .collect(),
                ),
            ),
            ("result_document", string(output.result_document.clone())),
        ]),
        ServiceResult::Set(output) => object([
            ("kind", string("set")),
            ("canonical", string(output.canonical.clone())),
            ("cardinality", Json::Integer(output.cardinality as u64)),
            ("serialized", string(output.serialized.clone())),
        ]),
        ServiceResult::SetRelation(holds) => object([
            ("kind", string("set_relation")),
            ("holds", Json::Bool(*holds)),
        ]),
    }
}

fn parse_result(value: &Json, context: &str) -> Result<ServiceResult, ServiceError> {
    let entries = expect_object(value, context)?;
    let kind = expect_string(
        required(entries, "kind", context)?,
        &format!("{context}.kind"),
    )?;
    match kind.as_str() {
        "value" => {
            no_extra_fields(
                entries,
                &["kind", "exact", "canonical", "display", "display_exact"],
                context,
            )?;
            Ok(ServiceResult::Value(ValueOutput {
                exact: expect_bool(
                    required(entries, "exact", context)?,
                    &format!("{context}.exact"),
                )?,
                canonical: expect_string(
                    required(entries, "canonical", context)?,
                    &format!("{context}.canonical"),
                )?,
                display: expect_string(
                    required(entries, "display", context)?,
                    &format!("{context}.display"),
                )?,
                display_exact: expect_bool(
                    required(entries, "display_exact", context)?,
                    &format!("{context}.display_exact"),
                )?,
            }))
        }
        "expression" => {
            no_extra_fields(entries, &["kind", "canonical", "serialized"], context)?;
            Ok(ServiceResult::Expression(ExpressionOutput {
                canonical: expect_string(
                    required(entries, "canonical", context)?,
                    &format!("{context}.canonical"),
                )?,
                serialized: expect_string(
                    required(entries, "serialized", context)?,
                    &format!("{context}.serialized"),
                )?,
            }))
        }
        "solve" => {
            no_extra_fields(
                entries,
                &[
                    "kind",
                    "display_solution",
                    "exact_solution",
                    "step_count",
                    "verification",
                    "step_documents",
                    "result_document",
                ],
                context,
            )?;
            let step_count = usize::try_from(expect_u64(
                required(entries, "step_count", context)?,
                &format!("{context}.step_count"),
            )?)
            .map_err(|_| schema_error(format!("{context}.step_count is out of range")))?;
            let mut step_documents = Vec::new();
            for (index, entry) in expect_array(
                required(entries, "step_documents", context)?,
                &format!("{context}.step_documents"),
            )?
            .iter()
            .enumerate()
            {
                step_documents.push(expect_string(
                    entry,
                    &format!("{context}.step_documents[{index}]"),
                )?);
            }
            Ok(ServiceResult::Solve(SolveOutput {
                display_solution: expect_string(
                    required(entries, "display_solution", context)?,
                    &format!("{context}.display_solution"),
                )?,
                exact_solution: expect_string(
                    required(entries, "exact_solution", context)?,
                    &format!("{context}.exact_solution"),
                )?,
                step_count,
                verification: expect_string(
                    required(entries, "verification", context)?,
                    &format!("{context}.verification"),
                )?,
                step_documents,
                result_document: expect_string(
                    required(entries, "result_document", context)?,
                    &format!("{context}.result_document"),
                )?,
            }))
        }
        "set" => {
            no_extra_fields(
                entries,
                &["kind", "canonical", "cardinality", "serialized"],
                context,
            )?;
            let cardinality = usize::try_from(expect_u64(
                required(entries, "cardinality", context)?,
                &format!("{context}.cardinality"),
            )?)
            .map_err(|_| schema_error(format!("{context}.cardinality is out of range")))?;
            Ok(ServiceResult::Set(SetOutput {
                canonical: expect_string(
                    required(entries, "canonical", context)?,
                    &format!("{context}.canonical"),
                )?,
                cardinality,
                serialized: expect_string(
                    required(entries, "serialized", context)?,
                    &format!("{context}.serialized"),
                )?,
            }))
        }
        "set_relation" => {
            no_extra_fields(entries, &["kind", "holds"], context)?;
            Ok(ServiceResult::SetRelation(expect_bool(
                required(entries, "holds", context)?,
                &format!("{context}.holds"),
            )?))
        }
        other => Err(schema_error(format!(
            "{context}.kind has unknown value '{other}'"
        ))),
    }
}

fn error_json(error: &ServiceError) -> Json {
    object([
        ("kind", string(error.kind.as_str())),
        ("message", string(error.message.clone())),
        ("position", optional_u64_json(error.position)),
    ])
}

fn parse_error(value: &Json, context: &str) -> Result<ServiceError, ServiceError> {
    let entries = expect_object(value, context)?;
    no_extra_fields(entries, &["kind", "message", "position"], context)?;
    let kind_name = expect_string(
        required(entries, "kind", context)?,
        &format!("{context}.kind"),
    )?;
    let kind = ServiceErrorKind::from_str(&kind_name)
        .ok_or_else(|| schema_error(format!("{context}.kind has unknown value '{kind_name}'")))?;
    Ok(ServiceError {
        kind,
        message: expect_string(
            required(entries, "message", context)?,
            &format!("{context}.message"),
        )?,
        position: optional_usize_field(entries, "position", context)?,
    })
}

pub(crate) fn serialize_response(response: &ServiceResponse) -> String {
    let diagnostics = Json::Array(response.diagnostics.iter().map(diagnostic_json).collect());
    let value = match &response.outcome {
        ServiceOutcome::Success(result) => object([
            ("ok", Json::Bool(true)),
            ("result", result_json(result)),
            ("diagnostics", diagnostics),
        ]),
        ServiceOutcome::Failure(error) => object([
            ("ok", Json::Bool(false)),
            ("error", error_json(error)),
            ("diagnostics", diagnostics),
        ]),
    };
    encode(&value)
}

pub(crate) fn parse_response(text: &str) -> Result<ServiceResponse, ServiceError> {
    let value = parse_document(text)?;
    let entries = expect_object(&value, "response")?;
    let ok = expect_bool(required(entries, "ok", "response")?, "response.ok")?;
    let diagnostics_value = required(entries, "diagnostics", "response")?;
    let diagnostics = expect_array(diagnostics_value, "response.diagnostics")?
        .iter()
        .enumerate()
        .map(|(index, entry)| parse_diagnostic(entry, &format!("response.diagnostics[{index}]")))
        .collect::<Result<Vec<_>, _>>()?;
    if ok {
        no_extra_fields(entries, &["ok", "result", "diagnostics"], "response")?;
        let result = parse_result(required(entries, "result", "response")?, "response.result")?;
        Ok(ServiceResponse::success(result, diagnostics))
    } else {
        no_extra_fields(entries, &["ok", "error", "diagnostics"], "response")?;
        let error = parse_error(required(entries, "error", "response")?, "response.error")?;
        Ok(ServiceResponse::failure(error, diagnostics))
    }
}
