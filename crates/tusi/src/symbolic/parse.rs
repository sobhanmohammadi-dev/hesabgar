//! Tokenizer and parser for canonical symbolic expressions.

use core::fmt;
use core::str::FromStr;

use crate::set::Set;
use crate::symbolic::Limits;
use crate::symbolic::diagnostics::Span;
use crate::symbolic::expr::{
    Expr, Function, MAX_ROOT_INDEX, Symbol, make_add, make_mul, make_pow, negate_expr,
};
use crate::symbolic::solve::Equation;
use crate::{BigInt, BigRational};

/// An error returned when parsing symbolic text fails.
///
/// # Examples
///
/// ```
/// use tusi::symbolic::{Context, ParseError};
///
/// let ctx = Context::new();
/// assert!(matches!(ctx.parse("x +"), Err(ParseError::Syntax { .. })));
/// assert!(ctx.parse("x + 1").is_ok());
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    /// The input has a syntax error at a byte position.
    Syntax {
        /// Byte offset into the input where the error was found.
        position: usize,
        /// Short description of the error.
        reason: String,
    },
    /// The input exceeds a configured resource limit.
    Limit {
        /// Byte offset into the input where the limit was reached.
        position: usize,
        /// Name of the limit that was exceeded.
        limit: &'static str,
    },
}

impl ParseError {
    /// Returns the byte offset where the error was found.
    pub fn position(&self) -> usize {
        match self {
            Self::Syntax { position, .. } | Self::Limit { position, .. } => *position,
        }
    }

    /// Returns a short description of the error.
    pub fn reason(&self) -> String {
        match self {
            Self::Syntax { reason, .. } => reason.clone(),
            Self::Limit { limit, .. } => format!("limit exceeded: {limit}"),
        }
    }

    pub(crate) fn offset(mut self, offset: usize) -> Self {
        match &mut self {
            Self::Syntax { position, .. } | Self::Limit { position, .. } => {
                *position += offset;
            }
        }
        self
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax { position, reason } => {
                write!(f, "parse error at byte {position}: {reason}")
            }
            Self::Limit { position, limit } => {
                write!(f, "parse limit at byte {position}: {limit}")
            }
        }
    }
}

impl std::error::Error for ParseError {}

/// A comparison or equality operator in a parsed relation.
///
/// # Examples
///
/// ```
/// use tusi::symbolic::RelationOperator;
///
/// assert_eq!(RelationOperator::Equal.to_string(), "=");
/// assert_eq!(RelationOperator::LessEqual.to_string(), "<=");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RelationOperator {
    /// Equality: `=`.
    Equal,
    /// Inequality: `!=` or `≠`.
    NotEqual,
    /// Strictly less than: `<`.
    Less,
    /// Less than or equal: `<=` or `≤`.
    LessEqual,
    /// Strictly greater than: `>`.
    Greater,
    /// Greater than or equal: `>=` or `≥`.
    GreaterEqual,
}

impl RelationOperator {
    /// Returns the canonical ASCII symbol of the operator.
    ///
    /// Cost: `O(1)`.
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Equal => "=",
            Self::NotEqual => "!=",
            Self::Less => "<",
            Self::LessEqual => "<=",
            Self::Greater => ">",
            Self::GreaterEqual => ">=",
        }
    }
}

impl fmt::Display for RelationOperator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.symbol())
    }
}

/// A parsed relation between two expressions.
///
/// A relation stores a left expression, a comparison or equality operator,
/// and a right expression. Equality relations can be converted to an
/// [`Equation`] with [`Relation::into_equation`].
///
/// # Examples
///
/// ```
/// use tusi::symbolic::{Context, RelationOperator};
///
/// let ctx = Context::new();
/// let relation = ctx.parse_relation("x + 1 = 5").unwrap();
/// assert_eq!(relation.operator(), RelationOperator::Equal);
/// assert_eq!(relation.to_string(), "1 + x = 5");
/// let equation = relation.into_equation().unwrap();
/// assert_eq!(equation.rhs().to_string(), "5");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Relation {
    lhs: Expr,
    operator: RelationOperator,
    rhs: Expr,
}

impl Relation {
    /// Creates a relation from a left expression, an operator, and a right
    /// expression.
    pub fn new(lhs: Expr, operator: RelationOperator, rhs: Expr) -> Self {
        Self { lhs, operator, rhs }
    }

    /// Returns the left expression.
    pub fn lhs(&self) -> &Expr {
        &self.lhs
    }

    /// Returns the comparison or equality operator.
    pub fn operator(&self) -> RelationOperator {
        self.operator
    }

    /// Returns the right expression.
    pub fn rhs(&self) -> &Expr {
        &self.rhs
    }

    /// Returns `true` when the operator is equality (`=`).
    pub fn is_equation(&self) -> bool {
        self.operator == RelationOperator::Equal
    }

    /// Converts an equality relation to an [`Equation`].
    ///
    /// Returns `None` for any operator other than `=`.
    pub fn into_equation(self) -> Option<Equation> {
        if self.operator == RelationOperator::Equal {
            Some(Equation::new(self.lhs, self.rhs))
        } else {
            None
        }
    }
}

impl fmt::Display for Relation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} {}", self.lhs, self.operator, self.rhs)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    Number(Expr),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    LParen,
    RParen,
    Comma,
    Eq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    Sqrt,
    LBrace,
    RBrace,
    In,
    NotIn,
    Union,
    Intersect,
    SetMinus,
    Subset,
    ProperSubset,
    Superset,
    ProperSuperset,
    EmptySet,
    End,
}

#[derive(Clone, Debug)]
struct Spanned {
    token: Token,
    position: usize,
}

fn syntax(position: usize, reason: impl Into<String>) -> ParseError {
    ParseError::Syntax {
        position,
        reason: reason.into(),
    }
}

fn push_mapped(out: &mut String, positions: &mut Vec<usize>, text: &str, original: usize) {
    out.push_str(text);
    for _ in 0..text.len() {
        positions.push(original);
    }
}

fn superscript_ascii(ch: char) -> Option<&'static str> {
    match ch {
        '⁰' => Some("0"),
        '¹' => Some("1"),
        '²' => Some("2"),
        '³' => Some("3"),
        '⁴' => Some("4"),
        '⁵' => Some("5"),
        '⁶' => Some("6"),
        '⁷' => Some("7"),
        '⁸' => Some("8"),
        '⁹' => Some("9"),
        '⁻' => Some("-"),
        _ => None,
    }
}

/// Normalizes Unicode input to ASCII parser syntax while mapping each
/// normalized byte back to its original byte offset.
fn normalize_input(input: &str) -> (String, Vec<usize>) {
    let mut out = String::with_capacity(input.len());
    let mut positions = Vec::with_capacity(input.len() + 1);
    let mut chars = input.char_indices().peekable();
    while let Some((start, ch)) = chars.next() {
        if ch == '\u{feff}' {
            continue;
        }
        if superscript_ascii(ch).is_some() {
            push_mapped(&mut out, &mut positions, "^", start);
            let mut current = ch;
            let mut current_start = start;
            loop {
                if let Some(mapped) = superscript_ascii(current) {
                    push_mapped(&mut out, &mut positions, mapped, current_start);
                }
                match chars.peek().copied() {
                    Some((next_start, next_ch)) if superscript_ascii(next_ch).is_some() => {
                        chars.next();
                        current = next_ch;
                        current_start = next_start;
                    }
                    _ => break,
                }
            }
            continue;
        }
        match ch {
            '۰'..='۹' => {
                let digit = (b'0' + (ch as u32 - '۰' as u32) as u8) as char;
                let mut buffer = [0_u8; 4];
                let encoded = digit.encode_utf8(&mut buffer);
                push_mapped(&mut out, &mut positions, encoded, start);
            }
            '٠'..='٩' => {
                let digit = (b'0' + (ch as u32 - '٠' as u32) as u8) as char;
                let mut buffer = [0_u8; 4];
                let encoded = digit.encode_utf8(&mut buffer);
                push_mapped(&mut out, &mut positions, encoded, start);
            }
            '\u{066b}' => push_mapped(&mut out, &mut positions, ".", start),
            '\u{00d7}' | '\u{00b7}' | '\u{22c5}' => {
                push_mapped(&mut out, &mut positions, "*", start)
            }
            '\u{00f7}' => push_mapped(&mut out, &mut positions, "/", start),
            '\u{2212}' => push_mapped(&mut out, &mut positions, "-", start),
            '\u{2260}' => push_mapped(&mut out, &mut positions, "!=", start),
            '\u{2264}' => push_mapped(&mut out, &mut positions, "<=", start),
            '\u{2265}' => push_mapped(&mut out, &mut positions, ">=", start),
            '\u{03c0}' => push_mapped(&mut out, &mut positions, "pi", start),
            _ if ch.is_whitespace() => push_mapped(&mut out, &mut positions, " ", start),
            _ => {
                let mut buffer = [0_u8; 4];
                let encoded = ch.encode_utf8(&mut buffer);
                push_mapped(&mut out, &mut positions, encoded, start);
            }
        }
    }
    positions.push(input.len());
    (out, positions)
}

fn relation_operator(token: &Token) -> Option<RelationOperator> {
    match token {
        Token::Eq => Some(RelationOperator::Equal),
        Token::NotEq => Some(RelationOperator::NotEqual),
        Token::Lt => Some(RelationOperator::Less),
        Token::Le => Some(RelationOperator::LessEqual),
        Token::Gt => Some(RelationOperator::Greater),
        Token::Ge => Some(RelationOperator::GreaterEqual),
        _ => None,
    }
}

fn set_token(token: &Token) -> bool {
    matches!(
        token,
        Token::LBrace
            | Token::RBrace
            | Token::In
            | Token::NotIn
            | Token::Union
            | Token::Intersect
            | Token::SetMinus
            | Token::Subset
            | Token::ProperSubset
            | Token::Superset
            | Token::ProperSuperset
            | Token::EmptySet
    )
}

fn tokenize(input: &str, positions: &[usize], limits: &Limits) -> Result<Vec<Spanned>, ParseError> {
    let original = |index: usize| positions.get(index).copied().unwrap_or(index);
    let bytes = input.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let start = i;
        let token = match byte {
            b'+' => {
                i += 1;
                Token::Plus
            }
            b'-' => {
                i += 1;
                Token::Minus
            }
            b'*' => {
                i += 1;
                Token::Star
            }
            b'/' => {
                i += 1;
                Token::Slash
            }
            b'^' => {
                i += 1;
                Token::Caret
            }
            b'(' => {
                i += 1;
                Token::LParen
            }
            b')' => {
                i += 1;
                Token::RParen
            }
            b',' => {
                i += 1;
                Token::Comma
            }
            b'=' => {
                i += 1;
                Token::Eq
            }
            b'!' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    i += 2;
                    Token::NotEq
                } else {
                    return Err(syntax(original(start), "unexpected character '!'"));
                }
            }
            b'<' => {
                i += 1;
                if i < bytes.len() && bytes[i] == b'=' {
                    i += 1;
                    Token::Le
                } else {
                    Token::Lt
                }
            }
            b'>' => {
                i += 1;
                if i < bytes.len() && bytes[i] == b'=' {
                    i += 1;
                    Token::Ge
                } else {
                    Token::Gt
                }
            }
            b'{' => {
                i += 1;
                Token::LBrace
            }
            b'}' => {
                i += 1;
                Token::RBrace
            }
            b'\\' => {
                i += 1;
                Token::SetMinus
            }
            b'0'..=b'9' => {
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let mut decimal = false;
                let mut fraction_len = 0_usize;
                if i + 1 < bytes.len() && bytes[i] == b'.' && bytes[i + 1].is_ascii_digit() {
                    decimal = true;
                    i += 1;
                    let fraction_start = i;
                    while i < bytes.len() && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                    fraction_len = i - fraction_start;
                }
                let text = &input[start..i];
                if decimal {
                    let digits: String = text.chars().filter(|ch| *ch != '.').collect();
                    let numerator = BigInt::from_str(&digits)
                        .map_err(|_| syntax(original(start), "invalid decimal literal"))?;
                    let denominator = BigInt::from_i128(10).pow(fraction_len as u32);
                    let value = BigRational::new(numerator, denominator)
                        .map_err(|_| syntax(original(start), "invalid decimal literal"))?;
                    Token::Number(Expr::from_big_rational(value))
                } else {
                    let value = BigInt::from_str(text)
                        .map_err(|_| syntax(original(start), "invalid integer literal"))?;
                    Token::Number(Expr::big_integer(value))
                }
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                Token::Ident(input[start..i].to_string())
            }
            _ => {
                let ch = input[start..].chars().next().unwrap_or('?');
                let token = match ch {
                    '√' => Token::Sqrt,
                    '∈' => Token::In,
                    '∉' => Token::NotIn,
                    '∪' => Token::Union,
                    '∩' => Token::Intersect,
                    '⊆' => Token::Subset,
                    '⊂' => Token::ProperSubset,
                    '⊇' => Token::Superset,
                    '⊃' => Token::ProperSuperset,
                    '∅' => Token::EmptySet,
                    _ => {
                        return Err(syntax(
                            original(start),
                            format!("unexpected character '{ch}'"),
                        ));
                    }
                };
                i += ch.len_utf8();
                token
            }
        };
        out.push(Spanned {
            token,
            position: original(start),
        });
        if out.len() > limits.max_tokens {
            return Err(ParseError::Limit {
                position: original(start),
                limit: "token count",
            });
        }
    }
    out.push(Spanned {
        token: Token::End,
        position: positions.get(input.len()).copied().unwrap_or(input.len()),
    });
    Ok(out)
}

struct Parser<'a> {
    tokens: &'a [Spanned],
    index: usize,
    limits: &'a Limits,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Spanned], limits: &'a Limits) -> Self {
        Self {
            tokens,
            index: 0,
            limits,
            depth: 0,
        }
    }

    fn peek(&self) -> &Spanned {
        &self.tokens[self.index]
    }

    fn position(&self) -> usize {
        self.peek().position
    }

    fn advance(&mut self) {
        if self.index + 1 < self.tokens.len() {
            self.index += 1;
        }
    }

    fn enter(&mut self, position: usize) -> Result<(), ParseError> {
        self.depth += 1;
        if self.depth > self.limits.max_depth {
            return Err(ParseError::Limit {
                position,
                limit: "expression depth",
            });
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    fn parse(mut self) -> Result<Expr, ParseError> {
        let expr = self.parse_expression()?;
        if !matches!(self.peek().token, Token::End) {
            let reason = if relation_operator(&self.peek().token).is_some() {
                "relation operators require Context::parse_relation or Context::parse_equation"
            } else if set_token(&self.peek().token) {
                "set notation requires Context::parse_set or Context::evaluate_set_relation"
            } else {
                "unexpected trailing token after expression"
            };
            return Err(syntax(self.position(), reason));
        }
        Ok(expr)
    }

    fn parse_relation(mut self, require_equal: bool) -> Result<(Relation, usize), ParseError> {
        let lhs = self.parse_expression()?;
        let operator_span = self.peek().clone();
        let operator_position = operator_span.position;
        let Some(operator) = relation_operator(&operator_span.token) else {
            let reason = if require_equal {
                "expected '=' for equation"
            } else {
                "expected relation operator (=, !=, <, <=, >, >=)"
            };
            return Err(syntax(operator_span.position, reason));
        };
        if require_equal && operator != RelationOperator::Equal {
            return Err(syntax(operator_span.position, "expected '=' for equation"));
        }
        self.advance();
        let rhs = self.parse_expression()?;
        if !matches!(self.peek().token, Token::End) {
            let reason = if relation_operator(&self.peek().token).is_some() {
                "chained relations are not supported"
            } else if set_token(&self.peek().token) {
                "set notation requires Context::parse_set or Context::evaluate_set_relation"
            } else {
                "unexpected trailing token after relation"
            };
            return Err(syntax(self.position(), reason));
        }
        Ok((Relation::new(lhs, operator, rhs), operator_position))
    }

    fn parse_set_literal(&mut self) -> Result<Set, ParseError> {
        self.advance();
        let mut set = Set::new();
        if matches!(self.peek().token, Token::RBrace) {
            self.advance();
            return Ok(set);
        }
        let mut count = 0_usize;
        loop {
            let position = self.position();
            let element = self.parse_expression()?;
            count += 1;
            if count > self.limits.max_set_elements {
                return Err(ParseError::Limit {
                    position,
                    limit: "set elements",
                });
            }
            set.insert(element);
            match self.peek().token {
                Token::Comma => {
                    self.advance();
                    if matches!(self.peek().token, Token::RBrace) {
                        return Err(syntax(self.position(), "expected a set element after ','"));
                    }
                }
                Token::RBrace => {
                    self.advance();
                    break;
                }
                _ => {
                    return Err(syntax(
                        self.position(),
                        "expected ',' or '}' in set literal",
                    ));
                }
            }
        }
        Ok(set)
    }

    fn parse_set_atom(&mut self) -> Result<Set, ParseError> {
        let position = self.position();
        match self.peek().token {
            Token::EmptySet => {
                self.advance();
                Ok(Set::empty())
            }
            Token::LBrace => self.parse_set_literal(),
            _ => Err(syntax(position, "expected a set literal or '∅'")),
        }
    }

    fn parse_set_intersection(&mut self) -> Result<Set, ParseError> {
        let mut set = self.parse_set_atom()?;
        while matches!(self.peek().token, Token::Intersect) {
            self.advance();
            let right = self.parse_set_atom()?;
            set = set.intersection(&right);
        }
        Ok(set)
    }

    fn parse_set_expression(&mut self) -> Result<Set, ParseError> {
        let mut set = self.parse_set_intersection()?;
        loop {
            match self.peek().token {
                Token::Union => {
                    self.advance();
                    let right = self.parse_set_intersection()?;
                    set = set.union(&right);
                }
                Token::SetMinus | Token::Minus => {
                    self.advance();
                    let right = self.parse_set_intersection()?;
                    set = set.difference(&right);
                }
                _ => break,
            }
        }
        Ok(set)
    }

    fn parse_expression(&mut self) -> Result<Expr, ParseError> {
        let position = self.position();
        self.enter(position)?;
        let result = self.parse_additive();
        self.leave();
        result
    }

    fn parse_additive(&mut self) -> Result<Expr, ParseError> {
        let mut terms = vec![self.parse_term()?];
        loop {
            match self.peek().token {
                Token::Plus => {
                    self.advance();
                    terms.push(self.parse_term()?);
                }
                Token::Minus => {
                    self.advance();
                    let term = self.parse_term()?;
                    terms.push(negate_expr(term));
                }
                _ => break,
            }
        }
        Ok(make_add(terms))
    }

    fn parse_term(&mut self) -> Result<Expr, ParseError> {
        let mut factors = vec![self.parse_unary()?];
        loop {
            match self.peek().token {
                Token::Star => {
                    self.advance();
                    factors.push(self.parse_unary()?);
                }
                Token::Slash => {
                    let position = self.position();
                    self.advance();
                    let rhs = self.parse_unary()?;
                    if rhs.is_zero() {
                        return Err(syntax(position, "division by zero"));
                    }
                    factors.push(make_pow(rhs, Expr::integer(-1)));
                }
                Token::Number(_) | Token::Ident(_) | Token::LParen | Token::Sqrt => {
                    if matches!(self.peek().token, Token::Number(_))
                        && self.index > 0
                        && matches!(self.tokens[self.index - 1].token, Token::Number(_))
                    {
                        return Err(syntax(self.position(), "missing operator between numbers"));
                    }
                    factors.push(self.parse_unary()?);
                }
                _ => break,
            }
        }
        Ok(make_mul(factors))
    }

    fn parse_unary(&mut self) -> Result<Expr, ParseError> {
        let position = self.position();
        match self.peek().token {
            Token::Plus => {
                self.advance();
                self.parse_unary()
            }
            Token::Minus => {
                self.advance();
                self.enter(position)?;
                let result = self.parse_unary().map(negate_expr);
                self.leave();
                result
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Result<Expr, ParseError> {
        let base = self.parse_primary()?;
        if matches!(self.peek().token, Token::Caret) {
            let position = self.position();
            self.advance();
            self.enter(position)?;
            let exponent = self.parse_unary();
            self.leave();
            let exponent = exponent?;
            if base.is_zero()
                && matches!(exponent.as_number(), Some(value) if value.numerator().is_negative())
            {
                return Err(syntax(position, "division by zero"));
            }
            Ok(make_pow(base, exponent))
        } else {
            Ok(base)
        }
    }

    fn parse_primary(&mut self) -> Result<Expr, ParseError> {
        let spanned = self.peek().clone();
        let position = spanned.position;
        match spanned.token {
            Token::Number(value) => {
                self.advance();
                Ok(value)
            }
            Token::Ident(name) => {
                self.advance();
                if matches!(self.peek().token, Token::LParen) {
                    self.advance();
                    self.enter(position)?;
                    let args = self.parse_arguments()?;
                    self.leave();
                    if name == "cbrt" {
                        if args.len() != 1 {
                            return Err(syntax(
                                position,
                                "function 'cbrt' takes exactly one argument",
                            ));
                        }
                        let mut args = args;
                        let radicand = args.pop().expect("length one");
                        return Ok(Expr::root(radicand, 3));
                    }
                    if name == "root" {
                        if args.len() != 2 {
                            return Err(syntax(
                                position,
                                "function 'root' takes exactly two arguments",
                            ));
                        }
                        let Some(index_value) = args[1].as_integer() else {
                            return Err(syntax(position, "root index must be an integer literal"));
                        };
                        let Some(index) = index_value
                            .to_i128()
                            .and_then(|value| u32::try_from(value).ok())
                        else {
                            return Err(syntax(
                                position,
                                "root index must be an integer from 2 to 4096",
                            ));
                        };
                        if !(2..=MAX_ROOT_INDEX).contains(&index) {
                            return Err(syntax(
                                position,
                                "root index must be an integer from 2 to 4096",
                            ));
                        }
                        let radicand = args.into_iter().next().expect("length two");
                        return Ok(Expr::root(radicand, index));
                    }
                    let function = Function::from_name(&name);
                    if function.is_builtin() && args.len() != 1 {
                        return Err(syntax(
                            position,
                            format!("function '{name}' takes exactly one argument"),
                        ));
                    }
                    Ok(Expr::function(function, args))
                } else {
                    let symbol =
                        Symbol::new(&name).map_err(|_| syntax(position, "invalid symbol"))?;
                    Ok(Expr::symbol(symbol))
                }
            }
            Token::LParen => {
                self.advance();
                let value = self.parse_expression()?;
                if !matches!(self.peek().token, Token::RParen) {
                    return Err(syntax(self.position(), "expected ')'"));
                }
                self.advance();
                Ok(value)
            }
            Token::Sqrt => {
                self.advance();
                self.enter(position)?;
                let result = self.parse_primary();
                self.leave();
                let radicand = result?;
                Ok(Expr::function(Function::Sqrt, vec![radicand]))
            }
            Token::LBrace | Token::RBrace => Err(syntax(
                position,
                "nested set notation requires Context::parse_set",
            )),
            Token::In
            | Token::NotIn
            | Token::Union
            | Token::Intersect
            | Token::SetMinus
            | Token::Subset
            | Token::ProperSubset
            | Token::Superset
            | Token::ProperSuperset
            | Token::EmptySet => Err(syntax(
                position,
                "set notation requires Context::parse_set or Context::evaluate_set_relation",
            )),
            _ => Err(syntax(
                position,
                "expected a number, symbol, function call, '√', or '('",
            )),
        }
    }

    fn parse_arguments(&mut self) -> Result<Vec<Expr>, ParseError> {
        if matches!(self.peek().token, Token::RParen) {
            return Err(syntax(
                self.position(),
                "function requires at least one argument",
            ));
        }
        let mut args = vec![self.parse_expression()?];
        while matches!(self.peek().token, Token::Comma) {
            self.advance();
            args.push(self.parse_expression()?);
        }
        if !matches!(self.peek().token, Token::RParen) {
            return Err(syntax(self.position(), "expected ')'"));
        }
        self.advance();
        Ok(args)
    }
}

fn lex(input: &str, limits: &Limits) -> Result<(Vec<Spanned>, usize), ParseError> {
    if input.len() > limits.max_input_len {
        return Err(ParseError::Limit {
            position: 0,
            limit: "input length",
        });
    }
    let (normalized, positions) = normalize_input(input);
    let tokens = tokenize(&normalized, &positions, limits)?;
    Ok((tokens, input.len()))
}

pub(crate) fn parse(input: &str, limits: &Limits) -> Result<Expr, ParseError> {
    let (tokens, original_len) = lex(input, limits)?;
    let parser = Parser::new(&tokens, limits);
    let expr = parser.parse()?;
    if expr.node_count() > limits.max_nodes {
        return Err(ParseError::Limit {
            position: original_len,
            limit: "expression nodes",
        });
    }
    Ok(expr)
}

fn trimmed_span(input: &str, start: usize, end: usize) -> Option<Span> {
    let slice = input.get(start..end)?;
    let trimmed_start = start + (slice.len() - slice.trim_start().len());
    let trimmed_end = end - (slice.len() - slice.trim_end().len());
    if trimmed_start >= trimmed_end {
        None
    } else {
        Span::new(trimmed_start, trimmed_end)
    }
}

pub(crate) fn parse_relation(input: &str, limits: &Limits) -> Result<Relation, ParseError> {
    let (tokens, _) = lex(input, limits)?;
    let parser = Parser::new(&tokens, limits);
    Ok(parser.parse_relation(false)?.0)
}

pub(crate) fn parse_equation(input: &str, limits: &Limits) -> Result<Equation, ParseError> {
    let (tokens, original_len) = lex(input, limits)?;
    let parser = Parser::new(&tokens, limits);
    let (relation, operator_position) = parser.parse_relation(true)?;
    let relation = relation
        .into_equation()
        .ok_or_else(|| syntax(0, "expected '=' for equation"))?;
    let lhs_span = trimmed_span(input, 0, operator_position);
    let rhs_start = (operator_position + 1).min(input.len());
    let rhs_span = trimmed_span(input, rhs_start, original_len);
    Ok(Equation::with_spans(
        relation.lhs().clone(),
        relation.rhs().clone(),
        lhs_span,
        rhs_span,
    ))
}

fn finish_set_input(parser: &Parser<'_>, reason: &'static str) -> Result<(), ParseError> {
    if matches!(parser.peek().token, Token::End) {
        Ok(())
    } else {
        Err(syntax(parser.position(), reason))
    }
}

pub(crate) fn parse_set(input: &str, limits: &Limits) -> Result<Set, ParseError> {
    let (tokens, _) = lex(input, limits)?;
    let mut parser = Parser::new(&tokens, limits);
    let set = parser.parse_set_expression()?;
    finish_set_input(&parser, "unexpected trailing token after set")?;
    Ok(set)
}

pub(crate) fn evaluate_set_relation(input: &str, limits: &Limits) -> Result<bool, ParseError> {
    let (tokens, _) = lex(input, limits)?;
    let mut parser = Parser::new(&tokens, limits);
    let first = parser.peek().token.clone();
    if matches!(first, Token::LBrace | Token::EmptySet) {
        let left = parser.parse_set_expression()?;
        let operator_position = parser.position();
        let operator = parser.peek().token.clone();
        let result = match operator {
            Token::Subset => {
                parser.advance();
                let right = parser.parse_set_expression()?;
                left.is_subset(&right)
            }
            Token::ProperSubset => {
                parser.advance();
                let right = parser.parse_set_expression()?;
                left.is_proper_subset(&right)
            }
            Token::Superset => {
                parser.advance();
                let right = parser.parse_set_expression()?;
                left.is_superset(&right)
            }
            Token::ProperSuperset => {
                parser.advance();
                let right = parser.parse_set_expression()?;
                left.is_proper_superset(&right)
            }
            Token::Eq => {
                parser.advance();
                let right = parser.parse_set_expression()?;
                left == right
            }
            Token::NotEq => {
                parser.advance();
                let right = parser.parse_set_expression()?;
                left != right
            }
            Token::In | Token::NotIn => {
                return Err(syntax(
                    operator_position,
                    "membership requires an expression on the left and a set on the right",
                ));
            }
            _ => {
                return Err(syntax(
                    operator_position,
                    "expected a set relation operator (=, !=, ⊆, ⊂, ⊇, ⊃)",
                ));
            }
        };
        finish_set_input(&parser, "unexpected trailing token after set relation")?;
        Ok(result)
    } else {
        let left = parser.parse_expression()?;
        let operator_position = parser.position();
        let member = match parser.peek().token {
            Token::In => true,
            Token::NotIn => false,
            _ => {
                return Err(syntax(
                    operator_position,
                    "expected '∈' or '∉' after an expression",
                ));
            }
        };
        parser.advance();
        let right = parser.parse_set_expression()?;
        finish_set_input(&parser, "unexpected trailing token after set relation")?;
        if member {
            Ok(right.contains(&left))
        } else {
            Ok(!right.contains(&left))
        }
    }
}
