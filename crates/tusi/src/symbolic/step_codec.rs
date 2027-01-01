//! Versioned serialization and deserialization of step records and results.
//!
//! The text format is the [`STEP_SERIALIZATION_PREFIX`] followed by compact
//! JSON. Expressions are stored as canonical text and parsed back with the
//! [`Context`] limits. Node ID maps are not stored because they are derived
//! deterministically from the canonical equation sides.

use std::collections::BTreeMap;

use crate::symbolic::Context;
use crate::symbolic::diagnostics::Span;
use crate::symbolic::display_state::{DisplayEquation, DisplayExpr, DisplayOp};
use crate::symbolic::expr::{Expr, Symbol};
use crate::symbolic::identities::IdentityId;
use crate::symbolic::node_id::NodeId;
use crate::symbolic::parse::ParseError;
use crate::symbolic::solve::{Equation, SolutionSet};
use crate::symbolic::step::{
    ChangedRegion, Condition, EquationSide, FinalVerification, MathState, MathematicalRule,
    Operation, RegionNodeId, RuleId, SolveResult, Step, StepId, Verification,
};

/// Prefix of the versioned step and solve-result serialization.
pub const STEP_SERIALIZATION_PREFIX: &str = "tusi-step-v1:";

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
    let map = entries
        .into_iter()
        .map(|(key, value)| (key.to_string(), value))
        .collect();
    Json::Object(map)
}

fn string(value: impl Into<String>) -> Json {
    Json::String(value.into())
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
            ch if (ch as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", ch as u32));
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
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

    fn error(&self, reason: impl Into<String>) -> ParseError {
        ParseError::Syntax {
            position: self.base + self.pos,
            reason: reason.into(),
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.pos += 1;
        }
    }

    fn expect(&mut self, byte: u8) -> Result<(), ParseError> {
        if self.peek() == Some(byte) {
            self.pos += 1;
            Ok(())
        } else {
            Err(self.error(format!("expected '{}'", byte as char)))
        }
    }

    fn parse_value(&mut self) -> Result<Json, ParseError> {
        self.skip_whitespace();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(Json::String),
            Some(b't') => self.parse_literal("true", Json::Bool(true)),
            Some(b'f') => self.parse_literal("false", Json::Bool(false)),
            Some(b'n') => self.parse_literal("null", Json::Null),
            Some(byte) if byte.is_ascii_digit() => self.parse_integer(),
            _ => Err(self.error("expected JSON value")),
        }
    }

    fn parse_literal(&mut self, text: &str, value: Json) -> Result<Json, ParseError> {
        if self.bytes[self.pos..].starts_with(text.as_bytes()) {
            self.pos += text.len();
            Ok(value)
        } else {
            Err(self.error(format!("expected '{text}'")))
        }
    }

    fn parse_integer(&mut self) -> Result<Json, ParseError> {
        let mut value = 0_u64;
        while let Some(byte) = self.peek().filter(u8::is_ascii_digit) {
            value = value
                .checked_mul(10)
                .and_then(|current| current.checked_add(u64::from(byte - b'0')))
                .ok_or_else(|| self.error("integer out of range"))?;
            self.pos += 1;
        }
        Ok(Json::Integer(value))
    }

    fn parse_array(&mut self) -> Result<Json, ParseError> {
        self.expect(b'[')?;
        let mut values = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Array(values));
        }
        loop {
            values.push(self.parse_value()?);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Array(values));
                }
                _ => return Err(self.error("expected ',' or ']'")),
            }
        }
    }

    fn parse_object(&mut self) -> Result<Json, ParseError> {
        self.expect(b'{')?;
        let mut entries = BTreeMap::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Object(entries));
        }
        loop {
            self.skip_whitespace();
            let key = self.parse_string()?;
            self.skip_whitespace();
            self.expect(b':')?;
            let value = self.parse_value()?;
            if entries.insert(key.clone(), value).is_some() {
                return Err(self.error(format!("duplicate key '{key}'")));
            }
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Object(entries));
                }
                _ => return Err(self.error("expected ',' or '}'")),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, ParseError> {
        self.expect(b'"')?;
        let mut out = String::new();
        loop {
            let Some(byte) = self.peek() else {
                return Err(self.error("unterminated string"));
            };
            match byte {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.pos += 1;
                    let Some(escape) = self.peek() else {
                        return Err(self.error("unterminated escape"));
                    };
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
                        _ => return Err(self.error("invalid escape sequence")),
                    }
                }
                byte if byte < 0x20 => return Err(self.error("control character in string")),
                _ => {
                    let ch = self.text[self.pos..]
                        .chars()
                        .next()
                        .ok_or_else(|| self.error("unterminated string"))?;
                    self.pos += ch.len_utf8();
                    out.push(ch);
                }
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u32, ParseError> {
        let mut code = 0_u32;
        for _ in 0..4 {
            let byte = self
                .peek()
                .ok_or_else(|| self.error("short unicode escape"))?;
            let digit = char::from(byte)
                .to_digit(16)
                .ok_or_else(|| self.error("invalid unicode escape"))?;
            code = code * 16 + digit;
            self.pos += 1;
        }
        Ok(code)
    }

    fn finish(&mut self) -> Result<(), ParseError> {
        self.skip_whitespace();
        if self.pos == self.bytes.len() {
            Ok(())
        } else {
            Err(self.error("unexpected trailing characters"))
        }
    }
}

fn parse_document(text: &str) -> Result<Json, ParseError> {
    let Some(rest) = text.strip_prefix(STEP_SERIALIZATION_PREFIX) else {
        return Err(ParseError::Syntax {
            position: 0,
            reason: format!("missing serialization version prefix '{STEP_SERIALIZATION_PREFIX}'"),
        });
    };
    let mut parser = JsonParser::new(rest, STEP_SERIALIZATION_PREFIX.len());
    let value = parser.parse_value()?;
    parser.finish()?;
    Ok(value)
}

fn encode_document(value: &Json) -> String {
    let mut out = String::from(STEP_SERIALIZATION_PREFIX);
    write_json(value, &mut out);
    out
}

fn schema_error(reason: impl Into<String>) -> ParseError {
    ParseError::Syntax {
        position: 0,
        reason: reason.into(),
    }
}

fn expect_object<'a>(
    value: &'a Json,
    context: &str,
) -> Result<&'a BTreeMap<String, Json>, ParseError> {
    match value {
        Json::Object(entries) => Ok(entries),
        _ => Err(schema_error(format!("{context} must be a JSON object"))),
    }
}

fn required<'a>(
    entries: &'a BTreeMap<String, Json>,
    key: &str,
    context: &str,
) -> Result<&'a Json, ParseError> {
    entries
        .get(key)
        .ok_or_else(|| schema_error(format!("{context} is missing field '{key}'")))
}

fn expect_string(value: &Json, context: &str) -> Result<String, ParseError> {
    match value {
        Json::String(text) => Ok(text.clone()),
        _ => Err(schema_error(format!("{context} must be a string"))),
    }
}

fn expect_bool(value: &Json, context: &str) -> Result<bool, ParseError> {
    match value {
        Json::Bool(flag) => Ok(*flag),
        _ => Err(schema_error(format!("{context} must be a boolean"))),
    }
}

fn expect_u32(value: &Json, context: &str) -> Result<u32, ParseError> {
    match value {
        Json::Integer(number) => {
            u32::try_from(*number).map_err(|_| schema_error(format!("{context} is out of range")))
        }
        _ => Err(schema_error(format!("{context} must be an integer"))),
    }
}

fn expect_u64(value: &Json, context: &str) -> Result<u64, ParseError> {
    match value {
        Json::Integer(number) => Ok(*number),
        _ => Err(schema_error(format!("{context} must be an integer"))),
    }
}

fn expect_array<'a>(value: &'a Json, context: &str) -> Result<&'a [Json], ParseError> {
    match value {
        Json::Array(values) => Ok(values),
        _ => Err(schema_error(format!("{context} must be an array"))),
    }
}

fn no_extra_fields(
    entries: &BTreeMap<String, Json>,
    allowed: &[&str],
    context: &str,
) -> Result<(), ParseError> {
    for key in entries.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(schema_error(format!("{context} has unknown field '{key}'")));
        }
    }
    Ok(())
}

fn parse_expr(ctx: &Context, value: &Json, context: &str) -> Result<Expr, ParseError> {
    let text = expect_string(value, context)?;
    ctx.parse(&text)
}

fn expr_json(expr: &Expr) -> Json {
    string(expr.to_string())
}

fn display_expr_json(expr: &DisplayExpr) -> Json {
    match expr {
        DisplayExpr::Canonical(value) => object([("expr", expr_json(value))]),
        DisplayExpr::Binary { op, left, right } => object([
            ("op", string(op.name())),
            ("left", display_expr_json(left)),
            ("right", display_expr_json(right)),
        ]),
    }
}

fn display_expr_from_json(
    ctx: &Context,
    value: &Json,
    context: &str,
) -> Result<DisplayExpr, ParseError> {
    let entries = expect_object(value, context)?;
    if entries.contains_key("op") {
        no_extra_fields(entries, &["op", "left", "right"], context)?;
        let name = expect_string(required(entries, "op", context)?, "DisplayExpr.op")?;
        let op = match name.as_str() {
            "add" => DisplayOp::Add,
            "subtract" => DisplayOp::Subtract,
            "multiply" => DisplayOp::Multiply,
            "divide" => DisplayOp::Divide,
            other => {
                return Err(schema_error(format!(
                    "{context}.op has unknown value '{other}'"
                )));
            }
        };
        return Ok(DisplayExpr::binary(
            op,
            display_expr_from_json(
                ctx,
                required(entries, "left", context)?,
                &format!("{context}.left"),
            )?,
            display_expr_from_json(
                ctx,
                required(entries, "right", context)?,
                &format!("{context}.right"),
            )?,
        ));
    }
    no_extra_fields(entries, &["expr"], context)?;
    Ok(DisplayExpr::canonical(parse_expr(
        ctx,
        required(entries, "expr", context)?,
        "DisplayExpr.expr",
    )?))
}

fn display_equation_json(display: &DisplayEquation) -> Json {
    object([
        ("lhs", display_expr_json(&display.lhs)),
        ("rhs", display_expr_json(&display.rhs)),
    ])
}

fn display_equation_from_json(
    ctx: &Context,
    value: &Json,
    context: &str,
) -> Result<DisplayEquation, ParseError> {
    let entries = expect_object(value, context)?;
    no_extra_fields(entries, &["lhs", "rhs"], context)?;
    Ok(DisplayEquation::new(
        display_expr_from_json(
            ctx,
            required(entries, "lhs", context)?,
            &format!("{context}.lhs"),
        )?,
        display_expr_from_json(
            ctx,
            required(entries, "rhs", context)?,
            &format!("{context}.rhs"),
        )?,
    ))
}

fn optional_span_json(span: Option<Span>) -> Json {
    match span {
        Some(span) => object([
            ("start", Json::Integer(span.start() as u64)),
            ("end", Json::Integer(span.end() as u64)),
        ]),
        None => Json::Null,
    }
}

fn optional_span_from_json(value: &Json, context: &str) -> Result<Option<Span>, ParseError> {
    if matches!(value, Json::Null) {
        return Ok(None);
    }
    let entries = expect_object(value, context)?;
    no_extra_fields(entries, &["start", "end"], context)?;
    let start = expect_u64(required(entries, "start", context)?, "Span.start")?;
    let end = expect_u64(required(entries, "end", context)?, "Span.end")?;
    let start = usize::try_from(start)
        .map_err(|_| schema_error(format!("{context}.start is out of range")))?;
    let end =
        usize::try_from(end).map_err(|_| schema_error(format!("{context}.end is out of range")))?;
    let span = Span::new(start, end)
        .ok_or_else(|| schema_error(format!("{context} has end before start")))?;
    Ok(Some(span))
}

fn state_json(state: &MathState) -> Json {
    object([
        ("lhs", expr_json(state.equation.lhs())),
        ("rhs", expr_json(state.equation.rhs())),
        ("lhs_span", optional_span_json(state.equation.lhs_span())),
        ("rhs_span", optional_span_json(state.equation.rhs_span())),
        ("serialized", string(state.serialized.clone())),
        ("display", display_equation_json(&state.display)),
    ])
}

fn state_from_json(ctx: &Context, value: &Json, context: &str) -> Result<MathState, ParseError> {
    let entries = expect_object(value, context)?;
    let lhs = parse_expr(ctx, required(entries, "lhs", context)?, "MathState.lhs")?;
    let rhs = parse_expr(ctx, required(entries, "rhs", context)?, "MathState.rhs")?;
    let lhs_span = match entries.get("lhs_span") {
        Some(value) => optional_span_from_json(value, &format!("{context}.lhs_span"))?,
        None => None,
    };
    let rhs_span = match entries.get("rhs_span") {
        Some(value) => optional_span_from_json(value, &format!("{context}.rhs_span"))?,
        None => None,
    };
    let serialized = expect_string(
        required(entries, "serialized", context)?,
        "MathState.serialized",
    )?;
    let display = display_equation_from_json(
        ctx,
        required(entries, "display", context)?,
        &format!("{context}.display"),
    )?;
    let state =
        MathState::with_display(Equation::with_spans(lhs, rhs, lhs_span, rhs_span), display);
    if state.serialized != serialized {
        return Err(schema_error(format!(
            "{context}.serialized does not match the canonical equation text"
        )));
    }
    Ok(state)
}

fn region_json(region: &ChangedRegion) -> Json {
    let node_ids = region
        .node_ids
        .iter()
        .map(|id| {
            object([
                (
                    "side",
                    string(match id.side {
                        EquationSide::Left => "left",
                        EquationSide::Right => "right",
                    }),
                ),
                ("node_id", Json::Integer(id.node_id.value())),
            ])
        })
        .collect();
    let spans = region
        .spans
        .iter()
        .map(|span| {
            object([
                ("start", Json::Integer(span.start() as u64)),
                ("end", Json::Integer(span.end() as u64)),
            ])
        })
        .collect();
    object([
        ("node_ids", Json::Array(node_ids)),
        ("spans", Json::Array(spans)),
        ("description", string(region.description.clone())),
    ])
}

fn region_from_json(value: &Json, context: &str) -> Result<ChangedRegion, ParseError> {
    let entries = expect_object(value, context)?;
    no_extra_fields(entries, &["node_ids", "spans", "description"], context)?;
    let mut node_ids = Vec::new();
    for (index, entry) in expect_array(
        required(entries, "node_ids", context)?,
        "ChangedRegion.node_ids",
    )?
    .iter()
    .enumerate()
    {
        let item_context = format!("{context}.node_ids[{index}]");
        let item = expect_object(entry, &item_context)?;
        no_extra_fields(item, &["side", "node_id"], &item_context)?;
        let side = match expect_string(required(item, "side", &item_context)?, "RegionNodeId.side")?
            .as_str()
        {
            "left" => EquationSide::Left,
            "right" => EquationSide::Right,
            other => {
                return Err(schema_error(format!(
                    "{item_context}.side has unknown value '{other}'"
                )));
            }
        };
        let raw = expect_u64(
            required(item, "node_id", &item_context)?,
            "RegionNodeId.node_id",
        )?;
        node_ids.push(RegionNodeId {
            side,
            node_id: NodeId::new(raw),
        });
    }
    let mut spans = Vec::new();
    for (index, entry) in expect_array(required(entries, "spans", context)?, "ChangedRegion.spans")?
        .iter()
        .enumerate()
    {
        let item_context = format!("{context}.spans[{index}]");
        let item = expect_object(entry, &item_context)?;
        no_extra_fields(item, &["start", "end"], &item_context)?;
        let start = expect_u64(required(item, "start", &item_context)?, "Span.start")?;
        let end = expect_u64(required(item, "end", &item_context)?, "Span.end")?;
        let start = usize::try_from(start)
            .map_err(|_| schema_error(format!("{item_context}.start is out of range")))?;
        let end = usize::try_from(end)
            .map_err(|_| schema_error(format!("{item_context}.end is out of range")))?;
        let span = Span::new(start, end)
            .ok_or_else(|| schema_error(format!("{item_context} has end before start")))?;
        spans.push(span);
    }
    let description = expect_string(
        required(entries, "description", context)?,
        "ChangedRegion.description",
    )?;
    Ok(ChangedRegion {
        node_ids,
        spans,
        description,
    })
}

fn operation_json(operation: &Operation) -> Json {
    match operation {
        Operation::SubtractBothSides { value } => object([
            ("kind", string("subtract_both_sides")),
            ("value", expr_json(value)),
        ]),
        Operation::AddBothSides { value } => object([
            ("kind", string("add_both_sides")),
            ("value", expr_json(value)),
        ]),
        Operation::MultiplyBothSides { value } => object([
            ("kind", string("multiply_both_sides")),
            ("value", expr_json(value)),
        ]),
        Operation::DivideBothSides {
            value,
            nonzero_reason,
        } => object([
            ("kind", string("divide_both_sides")),
            ("value", expr_json(value)),
            ("nonzero_reason", string(nonzero_reason.clone())),
        ]),
        Operation::EvaluateArithmetic { target } => object([
            ("kind", string("evaluate_arithmetic")),
            ("target", region_json(target)),
        ]),
        Operation::CollectLikeTerms { target } => object([
            ("kind", string("collect_like_terms")),
            ("target", region_json(target)),
        ]),
        Operation::Factor { target } => {
            object([("kind", string("factor")), ("target", region_json(target))])
        }
        Operation::Expand { target } => {
            object([("kind", string("expand")), ("target", region_json(target))])
        }
        Operation::Substitute {
            symbol,
            replacement,
        } => object([
            ("kind", string("substitute")),
            ("symbol", string(symbol.name())),
            ("replacement", expr_json(replacement)),
        ]),
        Operation::ApplyIdentity { identity, target } => object([
            ("kind", string("apply_identity")),
            ("identity", string(identity.name())),
            ("target", region_json(target)),
        ]),
        Operation::Rewrite { target } => {
            object([("kind", string("rewrite")), ("target", region_json(target))])
        }
        Operation::CandidateSolution { value } => object([
            ("kind", string("candidate_solution")),
            ("value", expr_json(value)),
        ]),
    }
}

fn identity_from_name(name: &str) -> Option<IdentityId> {
    IdentityId::ALL
        .into_iter()
        .find(|identity| identity.name() == name)
}

fn operation_from_json(
    ctx: &Context,
    value: &Json,
    context: &str,
) -> Result<Operation, ParseError> {
    let entries = expect_object(value, context)?;
    let kind = expect_string(required(entries, "kind", context)?, "Operation.kind")?;
    let operation = match kind.as_str() {
        "subtract_both_sides" | "add_both_sides" | "multiply_both_sides" => {
            no_extra_fields(entries, &["kind", "value"], context)?;
            let value = parse_expr(ctx, required(entries, "value", context)?, "Operation.value")?;
            match kind.as_str() {
                "subtract_both_sides" => Operation::SubtractBothSides { value },
                "add_both_sides" => Operation::AddBothSides { value },
                _ => Operation::MultiplyBothSides { value },
            }
        }
        "divide_both_sides" => {
            no_extra_fields(entries, &["kind", "value", "nonzero_reason"], context)?;
            Operation::DivideBothSides {
                value: parse_expr(ctx, required(entries, "value", context)?, "Operation.value")?,
                nonzero_reason: expect_string(
                    required(entries, "nonzero_reason", context)?,
                    "Operation.nonzero_reason",
                )?,
            }
        }
        "evaluate_arithmetic" | "collect_like_terms" | "factor" | "expand" | "rewrite" => {
            no_extra_fields(entries, &["kind", "target"], context)?;
            let target =
                region_from_json(required(entries, "target", context)?, "Operation.target")?;
            match kind.as_str() {
                "evaluate_arithmetic" => Operation::EvaluateArithmetic { target },
                "collect_like_terms" => Operation::CollectLikeTerms { target },
                "factor" => Operation::Factor { target },
                "expand" => Operation::Expand { target },
                _ => Operation::Rewrite { target },
            }
        }
        "candidate_solution" => {
            no_extra_fields(entries, &["kind", "value"], context)?;
            Operation::CandidateSolution {
                value: parse_expr(ctx, required(entries, "value", context)?, "Operation.value")?,
            }
        }
        "substitute" => {
            no_extra_fields(entries, &["kind", "symbol", "replacement"], context)?;
            let name = expect_string(required(entries, "symbol", context)?, "Operation.symbol")?;
            let symbol = Symbol::new(&name)
                .map_err(|err| schema_error(format!("invalid symbol '{name}': {err}")))?;
            Operation::Substitute {
                symbol,
                replacement: parse_expr(
                    ctx,
                    required(entries, "replacement", context)?,
                    "Operation.replacement",
                )?,
            }
        }
        "apply_identity" => {
            no_extra_fields(entries, &["kind", "identity", "target"], context)?;
            let name = expect_string(
                required(entries, "identity", context)?,
                "Operation.identity",
            )?;
            let identity = identity_from_name(&name).ok_or_else(|| {
                schema_error(format!("{context}.identity has unknown value '{name}'"))
            })?;
            Operation::ApplyIdentity {
                identity,
                target: region_from_json(
                    required(entries, "target", context)?,
                    "Operation.target",
                )?,
            }
        }
        other => {
            return Err(schema_error(format!(
                "{context}.kind has unknown value '{other}'"
            )));
        }
    };
    Ok(operation)
}

fn rule_json(rule: &MathematicalRule) -> Json {
    object([
        ("id", string(rule.id.as_str())),
        ("statement", string(rule.statement.clone())),
    ])
}

fn rule_from_json(value: &Json, context: &str) -> Result<MathematicalRule, ParseError> {
    let entries = expect_object(value, context)?;
    no_extra_fields(entries, &["id", "statement"], context)?;
    Ok(MathematicalRule {
        id: RuleId::new(expect_string(
            required(entries, "id", context)?,
            "MathematicalRule.id",
        )?),
        statement: expect_string(
            required(entries, "statement", context)?,
            "MathematicalRule.statement",
        )?,
    })
}

fn condition_json(condition: &Condition) -> Json {
    object([
        ("expression", expr_json(&condition.expression)),
        ("requirement", string(condition.requirement.clone())),
    ])
}

fn condition_from_json(
    ctx: &Context,
    value: &Json,
    context: &str,
) -> Result<Condition, ParseError> {
    let entries = expect_object(value, context)?;
    no_extra_fields(entries, &["expression", "requirement"], context)?;
    Ok(Condition {
        expression: parse_expr(
            ctx,
            required(entries, "expression", context)?,
            "Condition.expression",
        )?,
        requirement: expect_string(
            required(entries, "requirement", context)?,
            "Condition.requirement",
        )?,
    })
}

fn verification_json(verification: &Verification) -> Json {
    match verification {
        Verification::Equivalent => object([("kind", string("equivalent"))]),
        Verification::SolutionPreserving => object([("kind", string("solution_preserving"))]),
        Verification::CandidateNeedsCheck { reason } => object([
            ("kind", string("candidate_needs_check")),
            ("reason", string(reason.clone())),
        ]),
        Verification::NotVerified { reason } => object([
            ("kind", string("not_verified")),
            ("reason", string(reason.clone())),
        ]),
    }
}

fn verification_from_json(value: &Json, context: &str) -> Result<Verification, ParseError> {
    let entries = expect_object(value, context)?;
    let kind = expect_string(required(entries, "kind", context)?, "Verification.kind")?;
    let verification = match kind.as_str() {
        "equivalent" => {
            no_extra_fields(entries, &["kind"], context)?;
            Verification::Equivalent
        }
        "solution_preserving" => {
            no_extra_fields(entries, &["kind"], context)?;
            Verification::SolutionPreserving
        }
        "candidate_needs_check" => {
            no_extra_fields(entries, &["kind", "reason"], context)?;
            Verification::CandidateNeedsCheck {
                reason: expect_string(
                    required(entries, "reason", context)?,
                    "Verification.reason",
                )?,
            }
        }
        "not_verified" => {
            no_extra_fields(entries, &["kind", "reason"], context)?;
            Verification::NotVerified {
                reason: expect_string(
                    required(entries, "reason", context)?,
                    "Verification.reason",
                )?,
            }
        }
        other => {
            return Err(schema_error(format!(
                "{context}.kind has unknown value '{other}'"
            )));
        }
    };
    Ok(verification)
}

fn final_verification_json(verification: &FinalVerification) -> Json {
    match verification {
        FinalVerification::VerifiedAgainstOriginal => {
            object([("kind", string("verified_against_original"))])
        }
        FinalVerification::PartiallyVerified { reason } => object([
            ("kind", string("partially_verified")),
            ("reason", string(reason.clone())),
        ]),
        FinalVerification::Unavailable { reason } => object([
            ("kind", string("unavailable")),
            ("reason", string(reason.clone())),
        ]),
    }
}

fn final_verification_from_json(
    value: &Json,
    context: &str,
) -> Result<FinalVerification, ParseError> {
    let entries = expect_object(value, context)?;
    let kind = expect_string(
        required(entries, "kind", context)?,
        "FinalVerification.kind",
    )?;
    let verification = match kind.as_str() {
        "verified_against_original" => {
            no_extra_fields(entries, &["kind"], context)?;
            FinalVerification::VerifiedAgainstOriginal
        }
        "partially_verified" => {
            no_extra_fields(entries, &["kind", "reason"], context)?;
            FinalVerification::PartiallyVerified {
                reason: expect_string(
                    required(entries, "reason", context)?,
                    "FinalVerification.reason",
                )?,
            }
        }
        "unavailable" => {
            no_extra_fields(entries, &["kind", "reason"], context)?;
            FinalVerification::Unavailable {
                reason: expect_string(
                    required(entries, "reason", context)?,
                    "FinalVerification.reason",
                )?,
            }
        }
        other => {
            return Err(schema_error(format!(
                "{context}.kind has unknown value '{other}'"
            )));
        }
    };
    Ok(verification)
}

fn solution_set_json(solution: &SolutionSet) -> Json {
    match solution {
        SolutionSet::Empty => object([("kind", string("empty"))]),
        SolutionSet::Finite(values) => object([
            ("kind", string("finite")),
            (
                "values",
                Json::Array(values.iter().map(expr_json).collect()),
            ),
        ]),
        SolutionSet::AllReals => object([("kind", string("all_reals"))]),
        SolutionSet::AllRealsExcept(values) => object([
            ("kind", string("all_reals_except")),
            (
                "values",
                Json::Array(values.iter().map(expr_json).collect()),
            ),
        ]),
    }
}

fn expression_list(ctx: &Context, value: &Json, context: &str) -> Result<Vec<Expr>, ParseError> {
    let mut values = Vec::new();
    for (index, entry) in expect_array(value, context)?.iter().enumerate() {
        values.push(parse_expr(ctx, entry, &format!("{context}[{index}]"))?);
    }
    Ok(values)
}

fn solution_set_from_json(
    ctx: &Context,
    value: &Json,
    context: &str,
) -> Result<SolutionSet, ParseError> {
    let entries = expect_object(value, context)?;
    let kind = expect_string(required(entries, "kind", context)?, "SolutionSet.kind")?;
    let solution = match kind.as_str() {
        "empty" => {
            no_extra_fields(entries, &["kind"], context)?;
            SolutionSet::Empty
        }
        "all_reals" => {
            no_extra_fields(entries, &["kind"], context)?;
            SolutionSet::AllReals
        }
        "finite" => {
            no_extra_fields(entries, &["kind", "values"], context)?;
            SolutionSet::Finite(expression_list(
                ctx,
                required(entries, "values", context)?,
                "SolutionSet.values",
            )?)
        }
        "all_reals_except" => {
            no_extra_fields(entries, &["kind", "values"], context)?;
            SolutionSet::AllRealsExcept(expression_list(
                ctx,
                required(entries, "values", context)?,
                "SolutionSet.values",
            )?)
        }
        other => {
            return Err(schema_error(format!(
                "{context}.kind has unknown value '{other}'"
            )));
        }
    };
    Ok(solution)
}

fn step_json(step: &Step) -> Json {
    object([
        ("step_id", string(step.step_id.as_str())),
        (
            "sequence_number",
            Json::Integer(step.sequence_number as u64),
        ),
        ("before", state_json(&step.before)),
        ("changed_region", region_json(&step.changed_region)),
        ("operation", operation_json(&step.operation)),
        ("mathematical_rule", rule_json(&step.mathematical_rule)),
        ("after", state_json(&step.after)),
        ("explanation", string(step.explanation.clone())),
        (
            "conditions",
            Json::Array(step.conditions.iter().map(condition_json).collect()),
        ),
        ("verification", verification_json(&step.verification)),
        ("is_final", Json::Bool(step.is_final)),
    ])
}

fn step_from_json(ctx: &Context, value: &Json, context: &str) -> Result<Step, ParseError> {
    let entries = expect_object(value, context)?;
    no_extra_fields(
        entries,
        &[
            "step_id",
            "sequence_number",
            "before",
            "changed_region",
            "operation",
            "mathematical_rule",
            "after",
            "explanation",
            "conditions",
            "verification",
            "is_final",
        ],
        context,
    )?;
    let step_id = StepId::new(expect_string(
        required(entries, "step_id", context)?,
        "Step.step_id",
    )?);
    let sequence_number = expect_u32(
        required(entries, "sequence_number", context)?,
        "Step.sequence_number",
    )?;
    let before = state_from_json(ctx, required(entries, "before", context)?, "Step.before")?;
    let changed_region = region_from_json(
        required(entries, "changed_region", context)?,
        "Step.changed_region",
    )?;
    let operation = operation_from_json(
        ctx,
        required(entries, "operation", context)?,
        "Step.operation",
    )?;
    let mathematical_rule = rule_from_json(
        required(entries, "mathematical_rule", context)?,
        "Step.mathematical_rule",
    )?;
    let after = state_from_json(ctx, required(entries, "after", context)?, "Step.after")?;
    let explanation = expect_string(
        required(entries, "explanation", context)?,
        "Step.explanation",
    )?;
    let mut conditions = Vec::new();
    for (index, entry) in
        expect_array(required(entries, "conditions", context)?, "Step.conditions")?
            .iter()
            .enumerate()
    {
        conditions.push(condition_from_json(
            ctx,
            entry,
            &format!("Step.conditions[{index}]"),
        )?);
    }
    let verification = verification_from_json(
        required(entries, "verification", context)?,
        "Step.verification",
    )?;
    let is_final = expect_bool(required(entries, "is_final", context)?, "Step.is_final")?;
    Ok(Step {
        step_id,
        sequence_number,
        before,
        changed_region,
        operation,
        mathematical_rule,
        after,
        explanation,
        conditions,
        verification,
        is_final,
    })
}

fn result_json(result: &SolveResult) -> Json {
    let error = match &result.error {
        None => Json::Null,
        Some(error) => string(error.to_string()),
    };
    object([
        ("exact_solution", solution_set_json(&result.exact_solution)),
        ("display_solution", string(result.display_solution.clone())),
        (
            "steps",
            Json::Array(result.steps.iter().map(step_json).collect()),
        ),
        (
            "verification",
            final_verification_json(&result.verification),
        ),
        ("error", error),
    ])
}

impl Step {
    /// Returns a versioned stable serialization of this step.
    ///
    /// The result starts with [`STEP_SERIALIZATION_PREFIX`] followed by
    /// compact JSON. Use [`Context::deserialize_step`] to parse it back.
    ///
    /// # Examples
    ///
    /// ```
    /// use tusi::symbolic::{Context, Symbol};
    ///
    /// let ctx = Context::new();
    /// let equation = ctx.parse_equation("2*x + 5 = 15").unwrap();
    /// let x = Symbol::new("x").unwrap();
    /// let result = ctx.solve_with_steps(&equation, &x).unwrap();
    /// let text = result.steps[0].serialize();
    /// assert!(text.starts_with("tusi-step-v1:"));
    /// assert_eq!(ctx.deserialize_step(&text).unwrap(), result.steps[0]);
    /// ```
    pub fn serialize(&self) -> String {
        encode_document(&step_json(self))
    }
}

impl SolveResult {
    /// Returns a versioned stable serialization of this solve result.
    ///
    /// The result starts with [`STEP_SERIALIZATION_PREFIX`] followed by
    /// compact JSON. Use [`Context::deserialize_solve_result`] to parse it
    /// back. Results with an error value cannot be deserialized because
    /// [`crate::MathError`] carries static strings.
    ///
    /// # Examples
    ///
    /// ```
    /// use tusi::symbolic::{Context, Symbol};
    ///
    /// let ctx = Context::new();
    /// let equation = ctx.parse_equation("2*x + 5 = 15").unwrap();
    /// let x = Symbol::new("x").unwrap();
    /// let result = ctx.solve_with_steps(&equation, &x).unwrap();
    /// let text = result.serialize();
    /// assert!(text.starts_with("tusi-step-v1:"));
    /// assert_eq!(ctx.deserialize_solve_result(&text).unwrap(), result);
    /// ```
    pub fn serialize(&self) -> String {
        encode_document(&result_json(self))
    }
}

impl Context {
    /// Parses a versioned serialized [`Step`].
    ///
    /// # Errors
    ///
    /// Returns [`ParseError`] when the version prefix is missing, the JSON is
    /// malformed, a field is missing or unknown, or an expression does not
    /// parse with the context limits.
    pub fn deserialize_step(&self, text: &str) -> Result<Step, ParseError> {
        let value = parse_document(text)?;
        step_from_json(self, &value, "Step")
    }

    /// Parses a versioned serialized [`SolveResult`].
    ///
    /// # Errors
    ///
    /// Returns [`ParseError`] when the version prefix is missing, the JSON is
    /// malformed, a field is missing or unknown, an expression does not parse
    /// with the context limits, or a non-null error value is present.
    pub fn deserialize_solve_result(&self, text: &str) -> Result<SolveResult, ParseError> {
        let value = parse_document(text)?;
        let entries = expect_object(&value, "SolveResult")?;
        let allowed = [
            "exact_solution",
            "display_solution",
            "steps",
            "verification",
            "error",
        ];
        no_extra_fields(entries, &allowed, "SolveResult")?;
        let exact_solution = solution_set_from_json(
            self,
            required(entries, "exact_solution", "SolveResult")?,
            "SolveResult.exact_solution",
        )?;
        let display_solution = expect_string(
            required(entries, "display_solution", "SolveResult")?,
            "SolveResult.display_solution",
        )?;
        let mut steps = Vec::new();
        for (index, entry) in expect_array(
            required(entries, "steps", "SolveResult")?,
            "SolveResult.steps",
        )?
        .iter()
        .enumerate()
        {
            steps.push(step_from_json(
                self,
                entry,
                &format!("SolveResult.steps[{index}]"),
            )?);
        }
        let verification = final_verification_from_json(
            required(entries, "verification", "SolveResult")?,
            "SolveResult.verification",
        )?;
        let error = match required(entries, "error", "SolveResult")? {
            Json::Null => None,
            _ => {
                return Err(schema_error(
                    "serialized error values are not supported because MathError uses static strings",
                ));
            }
        };
        Ok(SolveResult {
            exact_solution,
            display_solution,
            steps,
            verification,
            error,
        })
    }
}
