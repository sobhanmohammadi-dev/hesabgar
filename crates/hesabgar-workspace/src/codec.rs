//! Strict versioned JSON serialization for workspace documents.

use std::collections::BTreeMap;

use crate::model::{
    ObjectId, ObjectKind, Point, Size, WORKSPACE_SERIALIZATION_PREFIX, Workspace, WorkspaceError,
    WorkspaceObject,
};

#[derive(Clone, Debug, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Integer(u64),
    Number(f64),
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

fn write_json(value: &Json, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(true) => out.push_str("true"),
        Json::Bool(false) => out.push_str("false"),
        Json::Integer(value) => out.push_str(&value.to_string()),
        Json::Number(value) => {
            debug_assert!(value.is_finite(), "workspace numbers must be finite");
            out.push_str(&value.to_string());
        }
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
    let mut out = String::from(WORKSPACE_SERIALIZATION_PREFIX);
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

    fn error(&self, reason: impl Into<String>) -> WorkspaceError {
        WorkspaceError::serialization_at(self.base + self.pos, reason)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.pos += 1;
        }
    }

    fn parse_value(&mut self) -> Result<Json, WorkspaceError> {
        self.skip_whitespace();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => Ok(Json::String(self.parse_string()?)),
            Some(b't') => self.parse_literal("true", Json::Bool(true)),
            Some(b'f') => self.parse_literal("false", Json::Bool(false)),
            Some(b'n') => self.parse_literal("null", Json::Null),
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            Some(_) => Err(self.error("unexpected JSON token")),
            None => Err(self.error("unexpected end of JSON")),
        }
    }

    fn parse_literal(&mut self, text: &str, value: Json) -> Result<Json, WorkspaceError> {
        if self.text[self.pos..].starts_with(text) {
            self.pos += text.len();
            Ok(value)
        } else {
            Err(self.error("invalid JSON literal"))
        }
    }

    fn parse_number(&mut self) -> Result<Json, WorkspaceError> {
        let start = self.pos;
        let negative = self.peek() == Some(b'-');
        if negative {
            self.pos += 1;
        }
        let digits_start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        let digit_count = self.pos - digits_start;
        if digit_count == 0 {
            return Err(self.error("expected digits in JSON number"));
        }
        if digit_count > 1 && self.bytes[digits_start] == b'0' {
            return Err(self.error("leading zero in JSON number"));
        }
        let mut is_float = false;
        if self.peek() == Some(b'.') {
            is_float = true;
            self.pos += 1;
            let fraction_start = self.pos;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            if self.pos == fraction_start {
                return Err(self.error("expected digits after decimal point"));
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let exponent_start = self.pos;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            if self.pos == exponent_start {
                return Err(self.error("expected digits in JSON exponent"));
            }
        }
        let token = &self.text[start..self.pos];
        if !is_float && !negative {
            if let Ok(value) = token.parse::<u64>() {
                return Ok(Json::Integer(value));
            }
        }
        let value = token
            .parse::<f64>()
            .map_err(|_| self.error("invalid JSON number"))?;
        if !value.is_finite() {
            return Err(self.error("JSON number is not finite"));
        }
        Ok(Json::Number(value))
    }

    fn parse_string(&mut self) -> Result<String, WorkspaceError> {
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

    fn parse_hex4(&mut self) -> Result<u32, WorkspaceError> {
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

    fn parse_array(&mut self) -> Result<Json, WorkspaceError> {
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
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Array(values));
                }
                _ => return Err(self.error("expected ',' or ']' in JSON array")),
            }
        }
    }

    fn parse_object(&mut self) -> Result<Json, WorkspaceError> {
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
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Object(entries));
                }
                _ => return Err(self.error("expected ',' or '}' in JSON object")),
            }
        }
    }

    fn finish(&mut self) -> Result<(), WorkspaceError> {
        self.skip_whitespace();
        if self.peek().is_none() {
            Ok(())
        } else {
            Err(self.error("unexpected trailing characters after JSON value"))
        }
    }
}

fn parse_document(text: &str) -> Result<Json, WorkspaceError> {
    let Some(rest) = text.strip_prefix(WORKSPACE_SERIALIZATION_PREFIX) else {
        return Err(WorkspaceError::serialization_at(
            0,
            format!("missing serialization version prefix '{WORKSPACE_SERIALIZATION_PREFIX}'"),
        ));
    };
    let mut parser = JsonParser::new(rest, WORKSPACE_SERIALIZATION_PREFIX.len());
    let value = parser.parse_value()?;
    parser.finish()?;
    Ok(value)
}

fn schema_error(reason: impl Into<String>) -> WorkspaceError {
    WorkspaceError::serialization(reason)
}

fn expect_object<'a>(
    value: &'a Json,
    context: &str,
) -> Result<&'a BTreeMap<String, Json>, WorkspaceError> {
    match value {
        Json::Object(entries) => Ok(entries),
        _ => Err(schema_error(format!("{context} must be an object"))),
    }
}

fn expect_array<'a>(value: &'a Json, context: &str) -> Result<&'a [Json], WorkspaceError> {
    match value {
        Json::Array(values) => Ok(values),
        _ => Err(schema_error(format!("{context} must be an array"))),
    }
}

fn expect_string(value: &Json, context: &str) -> Result<String, WorkspaceError> {
    match value {
        Json::String(text) => Ok(text.clone()),
        _ => Err(schema_error(format!("{context} must be a string"))),
    }
}

fn expect_u64(value: &Json, context: &str) -> Result<u64, WorkspaceError> {
    match value {
        Json::Integer(value) => Ok(*value),
        _ => Err(schema_error(format!(
            "{context} must be a nonnegative integer"
        ))),
    }
}

fn expect_f64(value: &Json, context: &str) -> Result<f64, WorkspaceError> {
    match value {
        Json::Integer(value) => Ok(*value as f64),
        Json::Number(value) => Ok(*value),
        _ => Err(schema_error(format!("{context} must be a number"))),
    }
}

fn required<'a>(
    entries: &'a BTreeMap<String, Json>,
    key: &str,
    context: &str,
) -> Result<&'a Json, WorkspaceError> {
    entries
        .get(key)
        .ok_or_else(|| schema_error(format!("{context} is missing required field '{key}'")))
}

fn no_extra_fields(
    entries: &BTreeMap<String, Json>,
    allowed: &[&str],
    context: &str,
) -> Result<(), WorkspaceError> {
    for key in entries.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(schema_error(format!(
                "{context} has unexpected field '{key}'"
            )));
        }
    }
    Ok(())
}

fn object_json(item: &WorkspaceObject) -> Json {
    let position = item.position();
    let size = item.size();
    object([
        ("id", Json::Integer(item.id().get())),
        ("kind", string(item.kind().as_str())),
        ("title", string(item.title())),
        ("content", string(item.content())),
        ("x", Json::Number(position.x)),
        ("y", Json::Number(position.y)),
        ("width", Json::Number(size.width)),
        ("height", Json::Number(size.height)),
    ])
}

pub(crate) fn serialize(workspace: &Workspace) -> Result<String, WorkspaceError> {
    workspace.validate()?;
    let objects = workspace.objects().iter().map(object_json).collect();
    let root = object([
        ("next_id", Json::Integer(workspace.next_id())),
        ("objects", Json::Array(objects)),
    ]);
    Ok(encode(&root))
}

pub(crate) fn deserialize(text: &str) -> Result<Workspace, WorkspaceError> {
    let value = parse_document(text)?;
    let entries = expect_object(&value, "workspace")?;
    no_extra_fields(entries, &["next_id", "objects"], "workspace")?;
    let next_id = expect_u64(
        required(entries, "next_id", "workspace")?,
        "workspace.next_id",
    )?;
    let object_values = expect_array(
        required(entries, "objects", "workspace")?,
        "workspace.objects",
    )?;
    let mut objects = Vec::with_capacity(object_values.len());
    for (index, value) in object_values.iter().enumerate() {
        let context = format!("workspace.objects[{index}]");
        let entries = expect_object(value, &context)?;
        no_extra_fields(
            entries,
            &[
                "id", "kind", "title", "content", "x", "y", "width", "height",
            ],
            &context,
        )?;
        let id = expect_u64(required(entries, "id", &context)?, &format!("{context}.id"))?;
        let kind_name = expect_string(
            required(entries, "kind", &context)?,
            &format!("{context}.kind"),
        )?;
        let kind = ObjectKind::from_str(&kind_name).ok_or_else(|| {
            schema_error(format!("{context}.kind has unknown value '{kind_name}'"))
        })?;
        let title = expect_string(
            required(entries, "title", &context)?,
            &format!("{context}.title"),
        )?;
        let content = expect_string(
            required(entries, "content", &context)?,
            &format!("{context}.content"),
        )?;
        let x = expect_f64(required(entries, "x", &context)?, &format!("{context}.x"))?;
        let y = expect_f64(required(entries, "y", &context)?, &format!("{context}.y"))?;
        let width = expect_f64(
            required(entries, "width", &context)?,
            &format!("{context}.width"),
        )?;
        let height = expect_f64(
            required(entries, "height", &context)?,
            &format!("{context}.height"),
        )?;
        objects.push(WorkspaceObject::from_parts(
            ObjectId::new(id),
            kind,
            title,
            content,
            Point::new(x, y),
            Size::new(width, height),
        ));
    }
    let workspace = Workspace::from_parts(next_id, objects);
    workspace.validate()?;
    Ok(workspace)
}
