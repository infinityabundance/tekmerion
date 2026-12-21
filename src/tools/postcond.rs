//! A typed postcondition-expression AST and recursive-descent parser (T11.56.4.1).
//!
//! The arithmetic route classifier in [`crate::tools::emit`] currently decides the
//! arithmetic *shape* of a postcondition with a long
//! `else if flat.contains("…")` chain over flattened text — for example
//! `flat.contains("lowdigits (a * b + c)")`.  That recognises one concrete spelling
//! of an expression, not its mathematical structure, so it is fragile against
//! variable renames and obfuscated spellings.
//!
//! This module is the typed expression *foundation* the classifier will later
//! dispatch on.  It parses the flat, HOL-ish text of a postcondition into an
//! [`ArithmeticExpr`], offers two derived forms, and infers a coarse arithmetic
//! type:
//!
//! * [`ArithmeticExpr::shape_key`] — a true AC+alpha canonical key, returned as
//!   a [`ShapeKey`].  It ignores the order of `+`/`*` operands (associativity is
//!   normalised by the parser, commutativity by sorting the rendered operands)
//!   and is invariant under arbitrary relabelling of variables.  To achieve
//!   alpha-invariance it enumerates every bijection from the expression's
//!   distinct variables to the placeholders `#0, #1, …` and keeps the
//!   lexicographically smallest rendering.  Consequently `a * b + c` and
//!   `z * y + x` collide, `a + a + b` and `a + b + b` collide (they differ only
//!   by the renaming `a ↔ b`), and `a * b + c` differs from `(a + b) * c`.
//!   Enumeration is exhaustive at or below [`ALPHA_VARIABLE_CAP`].  Above it a
//!   documented partition-refinement fallback is used (T11.59.1.5); if even that
//!   exceeds [`ALPHA_REFINEMENT_BUDGET`] the returned key is marked non-canonical
//!   with [`SHAPE_KEY_NONCANONICAL_PREFIX`] and `alpha_complete: false`, and
//!   consumers must refuse it via [`ShapeKey::require_canonical`].
//! * [`ArithmeticExpr::semantic_key`] — an identity-preserving key built from an
//!   explicit [`SemanticRole`] binding for every variable (T11.59.1.2).  Unlike
//!   [`ShapeKey`] it keeps the actual variable identities and bindings, so
//!   `a - b` and `b - a` differ, and so do `a - b` and `x - y`.  It includes
//!   `Val`/`Word`, word widths and operand positions, and errors on missing,
//!   duplicate or ill-typed bindings.
//! * [`ArithmeticExpr::canonical_text`] — a stable human-readable rendering for
//!   debugging and receipts (it keeps the real names).
//! * [`ArithmeticExpr::infer_type`] — a small, width-aware [`Ty`] checker over an
//!   environment of variable types (T11.59.1.1).  This is a typed foundation,
//!   **not** a full HOL type checker: it has no binders, quantifiers, or
//!   let-scoping, and [`Ty::Bool`] exists only as a foundation for future
//!   predicate types.
//!
//! The parser is a small precedence-climbing recursive-descent parser over a
//! token stream.  It uses only `std`; numerals are kept as canonical `String`s
//! rather than pulling in a bigint dependency.  Malformed input yields a
//! [`ParseError`] — the parser never panics.
//!
//! The `madd` branch of the `emit.rs` classifier now dispatches on
//! [`madd_match`] (a structured shape candidate) and [`madd_obligation`] (the
//! semantic obligation a candidate opens), rather than on a substring.  The
//! other arithmetic shapes still use the text chain; dispatching all of them on
//! `shape_key` remains the follow-up (T11.57.2.3).
//!
//! **Remaining gap (T11.59.1.4).**  The full postcondition — a HOL statement
//! with quantifiers, `ensures`, state lambdas and `MAYCHANGE` — is **not**
//! parsed as one token tree.  [`parse_lowdigits_application`] and
//! [`parse_lowdigits_argument`] locate the first balanced `lowdigits (...)`
//! application by scanning the flattened text and parse only that application;
//! they never guess at the surrounding statement.  A truthful whole-statement
//! parser that carries `lowdigits` through a token tree is not implemented.

use std::collections::HashMap;
use std::fmt;

/// A typed arithmetic expression parsed from postcondition text.
///
/// `Add`/`Mul` are n-ary and always flat (associativity is normalised at parse
/// time).  Variable names preserve their spelling in the raw AST; renaming
/// invariance is provided only by [`ArithmeticExpr::shape_key`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArithmeticExpr {
    /// A named operand (`a`, `b`, `n`, `k`, `p`, …).  A `val x` wrapper is a
    /// distinct [`ArithmeticExpr::Val`] node, so `val x` and `x` differ.
    Var(String),
    /// A canonicalised numeral or constant expression kept as text, e.g. `"64"`
    /// or `"2^256"` (a power of two numerals is folded to a constant).  An
    /// expression such as `2 EXP (64 * val p)` is *not* a constant and is kept
    /// as [`ArithmeticExpr::Exp`].
    Constant(String),
    /// n-ary sum, kept flat so that `a + b + c` is one `Add` of three operands.
    Add(Vec<ArithmeticExpr>),
    /// n-ary product, kept flat so that `a * b * c` is one `Mul` of three operands.
    Mul(Vec<ArithmeticExpr>),
    /// Binary subtraction, `a - b`.
    Sub(Box<ArithmeticExpr>, Box<ArithmeticExpr>),
    /// Unary negation, `-a`.
    Neg(Box<ArithmeticExpr>),
    /// Exponentiation, `2 EXP e` or `2^e`.
    Exp {
        base: Box<ArithmeticExpr>,
        exponent: Box<ArithmeticExpr>,
    },
    /// Truncating division, `a DIV b` or `a / b` (both spell the same operation).
    Div {
        value: Box<ArithmeticExpr>,
        divisor: Box<ArithmeticExpr>,
    },
    /// Remainder, `a MOD b`.
    Mod {
        value: Box<ArithmeticExpr>,
        modulus: Box<ArithmeticExpr>,
    },
    /// The low `count` digits, `lowdigits V C`.
    LowDigits {
        value: Box<ArithmeticExpr>,
        count: Box<ArithmeticExpr>,
    },
    /// The high digits, `highdigits V C`.
    HighDigits {
        value: Box<ArithmeticExpr>,
        count: Box<ArithmeticExpr>,
    },
    /// A word coercion, `word(V)`.
    Word(Box<ArithmeticExpr>),
    /// The numeric value of a word, `val W`.  Distinct from the bare operand
    /// inside it, so `val x` and `x` are not equal.
    Val(Box<ArithmeticExpr>),
}

/// A parse failure.  Carries the byte offset into the input and a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// Byte offset in the input at (or just past) which the failure occurred.
    pub position: usize,
    /// Human-readable description of what went wrong.
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "parse error at byte {}: {}", self.position, self.message)
    }
}

impl std::error::Error for ParseError {}

// ---------------------------------------------------------------------------
// Tokenizer
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    Ident(String),
    Number(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    LParen,
    RParen,
}

#[derive(Debug, Clone)]
struct Token {
    tok: Tok,
    pos: usize,
}

fn tokenize(input: &str) -> Result<Vec<Token>, ParseError> {
    let bytes = input.as_bytes();
    let mut i = 0usize;
    let mut out = Vec::new();
    while i < bytes.len() {
        let c = bytes[i];
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let pos = i;
        let tok = match c {
            b'+' => {
                i += 1;
                Tok::Plus
            }
            b'-' => {
                i += 1;
                Tok::Minus
            }
            b'*' => {
                i += 1;
                Tok::Star
            }
            b'/' => {
                i += 1;
                Tok::Slash
            }
            b'^' => {
                i += 1;
                Tok::Caret
            }
            b'(' => {
                i += 1;
                Tok::LParen
            }
            b')' => {
                i += 1;
                Tok::RParen
            }
            _ if c.is_ascii_digit() => {
                let start = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                Tok::Number(input[start..i].to_string())
            }
            _ if c.is_ascii_alphabetic() || c == b'_' => {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                Tok::Ident(input[start..i].to_string())
            }
            _ => {
                let ch = input[pos..].chars().next().unwrap_or('\0');
                return Err(ParseError {
                    position: pos,
                    message: format!("unexpected character {ch:?}"),
                });
            }
        };
        out.push(Token { tok, pos });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
enum MulOp {
    Mul,
    Div,
    Mod,
}

struct Parser<'a> {
    tokens: &'a [Token],
    idx: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.idx)
    }

    fn error_here(&self, message: impl Into<String>) -> ParseError {
        let position = match self.peek() {
            Some(t) => t.pos,
            None => self.tokens.last().map(|t| t.pos + 1).unwrap_or(0),
        };
        ParseError {
            position,
            message: message.into(),
        }
    }

    fn expect_rparen(&mut self) -> Result<(), ParseError> {
        match self.peek() {
            Some(Token {
                tok: Tok::RParen, ..
            }) => {
                self.idx += 1;
                Ok(())
            }
            _ => Err(self.error_here("expected `)`")),
        }
    }

    fn parse_expr(&mut self) -> Result<ArithmeticExpr, ParseError> {
        self.parse_add()
    }

    fn parse_add(&mut self) -> Result<ArithmeticExpr, ParseError> {
        let mut left = self.parse_mul()?;
        loop {
            let op = match self.peek() {
                Some(Token { tok: Tok::Plus, .. }) => Some(true),
                Some(Token {
                    tok: Tok::Minus, ..
                }) => Some(false),
                _ => None,
            };
            match op {
                Some(true) => {
                    self.idx += 1;
                    let right = self.parse_mul()?;
                    left = add_flatten(left, right);
                }
                Some(false) => {
                    self.idx += 1;
                    let right = self.parse_mul()?;
                    left = ArithmeticExpr::Sub(Box::new(left), Box::new(right));
                }
                None => break,
            }
        }
        Ok(left)
    }

    fn parse_mul(&mut self) -> Result<ArithmeticExpr, ParseError> {
        let mut left = self.parse_pow()?;
        loop {
            let op = match self.peek() {
                Some(Token { tok: Tok::Star, .. }) => Some(MulOp::Mul),
                Some(Token {
                    tok: Tok::Slash, ..
                }) => Some(MulOp::Div),
                Some(Token {
                    tok: Tok::Ident(id),
                    ..
                }) if id.as_str() == "DIV" => Some(MulOp::Div),
                Some(Token {
                    tok: Tok::Ident(id),
                    ..
                }) if id.as_str() == "MOD" => Some(MulOp::Mod),
                _ => None,
            };
            let op = match op {
                Some(o) => o,
                None => break,
            };
            self.idx += 1;
            let right = self.parse_pow()?;
            left = match op {
                MulOp::Mul => mul_flatten(left, right),
                MulOp::Div => ArithmeticExpr::Div {
                    value: Box::new(left),
                    divisor: Box::new(right),
                },
                MulOp::Mod => ArithmeticExpr::Mod {
                    value: Box::new(left),
                    modulus: Box::new(right),
                },
            };
        }
        Ok(left)
    }

    fn parse_pow(&mut self) -> Result<ArithmeticExpr, ParseError> {
        let base = self.parse_unary()?;
        let is_exp = match self.peek() {
            Some(Token {
                tok: Tok::Caret, ..
            }) => true,
            Some(Token {
                tok: Tok::Ident(id),
                ..
            }) => id.as_str() == "EXP",
            _ => false,
        };
        if is_exp {
            self.idx += 1;
            // Right-associative: `2^a^b` is `2^(a^b)`.
            let exponent = self.parse_pow()?;
            Ok(make_exp(base, exponent))
        } else {
            Ok(base)
        }
    }

    fn parse_unary(&mut self) -> Result<ArithmeticExpr, ParseError> {
        if let Some(Token {
            tok: Tok::Minus, ..
        }) = self.peek()
        {
            self.idx += 1;
            let inner = self.parse_unary()?;
            return Ok(ArithmeticExpr::Neg(Box::new(inner)));
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<ArithmeticExpr, ParseError> {
        let tok = match self.peek() {
            Some(t) => t.tok.clone(),
            None => return Err(self.error_here("unexpected end of input; expected an operand")),
        };
        match tok {
            Tok::Number(n) => {
                self.idx += 1;
                Ok(ArithmeticExpr::Constant(canonical_numeral(&n)))
            }
            Tok::LParen => {
                self.idx += 1;
                let inner = self.parse_expr()?;
                self.expect_rparen()?;
                Ok(inner)
            }
            Tok::Ident(id) => match id.as_str() {
                "val" => {
                    // `val` extracts the numeric value of a word operand; keep it
                    // as an explicit node so `val x` and `x` stay distinguishable.
                    self.idx += 1;
                    let inner = self.parse_unary()?;
                    Ok(ArithmeticExpr::Val(Box::new(inner)))
                }
                "word" => {
                    self.idx += 1;
                    match self.peek() {
                        Some(Token {
                            tok: Tok::LParen, ..
                        }) => {
                            self.idx += 1;
                        }
                        _ => return Err(self.error_here("`word` must be followed by `(`")),
                    }
                    let inner = self.parse_expr()?;
                    self.expect_rparen()?;
                    Ok(ArithmeticExpr::Word(Box::new(inner)))
                }
                "lowdigits" => {
                    self.idx += 1;
                    let value = self.parse_primary()?;
                    let count = self.parse_primary()?;
                    Ok(ArithmeticExpr::LowDigits {
                        value: Box::new(value),
                        count: Box::new(count),
                    })
                }
                "highdigits" => {
                    self.idx += 1;
                    let value = self.parse_primary()?;
                    let count = self.parse_primary()?;
                    Ok(ArithmeticExpr::HighDigits {
                        value: Box::new(value),
                        count: Box::new(count),
                    })
                }
                "if" => Err(self.error_here(
                    "`if ... then ... else ...` is not supported by the postcondition parser",
                )),
                _ => {
                    self.idx += 1;
                    Ok(ArithmeticExpr::Var(id))
                }
            },
            other => {
                Err(self.error_here(format!("unexpected token {other:?}; expected an operand")))
            }
        }
    }
}

/// Flatten an addition so associativity does not nest `Add` nodes.
fn add_flatten(a: ArithmeticExpr, b: ArithmeticExpr) -> ArithmeticExpr {
    match (a, b) {
        (ArithmeticExpr::Add(mut xs), ArithmeticExpr::Add(ys)) => {
            xs.extend(ys);
            ArithmeticExpr::Add(xs)
        }
        (ArithmeticExpr::Add(mut xs), y) => {
            xs.push(y);
            ArithmeticExpr::Add(xs)
        }
        (x, ArithmeticExpr::Add(ys)) => {
            let mut v = Vec::with_capacity(ys.len() + 1);
            v.push(x);
            v.extend(ys);
            ArithmeticExpr::Add(v)
        }
        (x, y) => ArithmeticExpr::Add(vec![x, y]),
    }
}

/// Flatten a product so associativity does not nest `Mul` nodes.
fn mul_flatten(a: ArithmeticExpr, b: ArithmeticExpr) -> ArithmeticExpr {
    match (a, b) {
        (ArithmeticExpr::Mul(mut xs), ArithmeticExpr::Mul(ys)) => {
            xs.extend(ys);
            ArithmeticExpr::Mul(xs)
        }
        (ArithmeticExpr::Mul(mut xs), y) => {
            xs.push(y);
            ArithmeticExpr::Mul(xs)
        }
        (x, ArithmeticExpr::Mul(ys)) => {
            let mut v = Vec::with_capacity(ys.len() + 1);
            v.push(x);
            v.extend(ys);
            ArithmeticExpr::Mul(v)
        }
        (x, y) => ArithmeticExpr::Mul(vec![x, y]),
    }
}

/// Build an exponentiation node, folding `numeral ^ numeral` into a constant
/// such as `"2^256"`.
fn make_exp(base: ArithmeticExpr, exponent: ArithmeticExpr) -> ArithmeticExpr {
    if let (ArithmeticExpr::Constant(b), ArithmeticExpr::Constant(e)) = (&base, &exponent) {
        if is_pure_numeral(b) && is_pure_numeral(e) {
            return ArithmeticExpr::Constant(format!("{b}^{e}"));
        }
    }
    ArithmeticExpr::Exp {
        base: Box::new(base),
        exponent: Box::new(exponent),
    }
}

/// Strip leading zeros from a decimal numeral, keeping `"0"` for zero.
fn canonical_numeral(s: &str) -> String {
    let trimmed = s.trim_start_matches('0');
    if trimmed.is_empty() {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

fn is_pure_numeral(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

/// Parse a flat HOL-ish postcondition expression into an [`ArithmeticExpr`].
///
/// Handles `+ - * /`, `MOD`, `DIV`, `EXP`, `^`, parentheses, and the prefix
/// forms `lowdigits (…) (…)`, `highdigits (…) (…)`, `word(…)` and `val …`.
/// The application forms `lowdigits (a * b + c) p` and
/// `lowdigits (a * b + c) (val p)` are both accepted.  An `if … then … else …`
/// sub-expression is rejected with a clear error.  Any malformed input returns
/// `Err`; the parser never panics.
pub fn parse(input: &str) -> Result<ArithmeticExpr, ParseError> {
    let tokens = tokenize(input)?;
    if tokens.is_empty() {
        return Err(ParseError {
            position: 0,
            message: "empty input".to_string(),
        });
    }
    let mut parser = Parser {
        tokens: &tokens,
        idx: 0,
    };
    let expr = parser.parse_expr()?;
    if let Some(t) = parser.tokens.get(parser.idx) {
        return Err(ParseError {
            position: t.pos,
            message: format!("unexpected trailing token {:?}", t.tok),
        });
    }
    Ok(expr)
}

// ---------------------------------------------------------------------------
// Structured `madd` selection and the `lowdigits` text scan (T11.59.1.4)
// ---------------------------------------------------------------------------

/// Collapse every whitespace run to a single space: the form the text scan and
/// the `emit.rs` classifier read.
fn flatten_whitespace(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Take one application argument (a primary) from the start of `text`: a
/// parenthesised group, a numeral, or an identifier optionally prefixed by
/// `val`.  Returns the argument's text without surrounding whitespace.
fn take_primary(text: &str) -> Option<&str> {
    let text = text.trim_start();
    let bytes = text.as_bytes();
    match bytes.first()? {
        b'(' => {
            let mut depth = 0usize;
            for (offset, byte) in bytes.iter().enumerate() {
                match *byte {
                    b'(' => depth += 1,
                    b')' => {
                        depth = depth.checked_sub(1)?;
                        if depth == 0 {
                            return Some(&text[..=offset]);
                        }
                    }
                    _ => {}
                }
            }
            None
        }
        b if b.is_ascii_digit() => {
            let end = text.bytes().take_while(|c| c.is_ascii_digit()).count();
            Some(&text[..end])
        }
        _ => {
            let end = text
                .bytes()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == b'_')
                .count();
            if end == 0 {
                return None;
            }
            if &text[..end] == "val" {
                let rest = text[end..].trim_start();
                let inner = take_primary(rest)?;
                let consumed = text.len() - rest.len() + inner.len();
                return Some(&text[..consumed]);
            }
            Some(&text[..end])
        }
    }
}

/// Split the first `lowdigits (...) (...)`, application in `postcondition` into
/// its balanced value argument and its count argument, both as text.
///
/// This is a targeted scan for one application, not a parse of the whole
/// statement: it finds `lowdigits (`, balances the parentheses, and reads the
/// following primary.  It returns `None` when the application is absent, the
/// value argument is unbalanced, or no count follows.
fn lowdigits_parts(postcondition: &str) -> Option<(String, String)> {
    const MARK: &str = "lowdigits (";
    let flat = flatten_whitespace(postcondition);
    let at = flat.find(MARK)?;
    // `MARK` ends with the opening parenthesis, so begin the count there.
    let open = at + MARK.len() - 1;
    let bytes = flat.as_bytes();
    let mut depth = 0usize;
    let mut close = None;
    for (offset, byte) in bytes[open..].iter().enumerate() {
        match *byte {
            b'(' => depth += 1,
            b')' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    close = Some(open + offset);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close?;
    let value = flat[open + 1..close].to_string();
    let count = take_primary(&flat[close + 1..])?.to_string();
    Some((value, count))
}

/// The balanced argument of the first `lowdigits (` application in the
/// postcondition, without its parentheses (T11.59.1.4).
///
/// The argument is returned as text; use [`parse_lowdigits_argument`] to parse
/// it.  The surrounding statement is not parsed, so this helper must not be
/// read as a whole-statement parser.
pub fn lowdigits_argument(postcondition: &str) -> Option<String> {
    lowdigits_parts(postcondition).map(|(value, _)| value)
}

/// Extract the balanced argument of the first `lowdigits (` application from the
/// full postcondition text and parse it as an [`ArithmeticExpr`] (T11.59.1.4).
///
/// Only the argument is parsed.  The full postcondition is not yet parsed as one
/// tree; see [`parse_lowdigits_application`] for the version that also reads the
/// digit count, and the module documentation for the remaining gap.
pub fn parse_lowdigits_argument(postcondition: &str) -> Result<ArithmeticExpr, ParseError> {
    let (value, _) = lowdigits_parts(postcondition).ok_or_else(no_lowdigits_error)?;
    parse(&value)
}

/// Extract the first `lowdigits (value) count` application from the full
/// postcondition text and parse it as an [`ArithmeticExpr::LowDigits`] tree
/// (T11.59.1.4).
///
/// The value argument and the count are located by the targeted scan, not by
/// parsing the surrounding statement.  A truthful whole-statement parse remains
/// the gap documented at the top of the module.
pub fn parse_lowdigits_application(postcondition: &str) -> Result<ArithmeticExpr, ParseError> {
    let (value, count) = lowdigits_parts(postcondition).ok_or_else(no_lowdigits_error)?;
    let value = parse(&value)?;
    let count = parse(&count)?;
    Ok(ArithmeticExpr::LowDigits {
        value: Box::new(value),
        count: Box::new(count),
    })
}

fn no_lowdigits_error() -> ParseError {
    ParseError {
        position: 0,
        message: "no balanced `lowdigits (...)` application with a count found".to_string(),
    }
}

/// A typed postcondition shape for a length-parametric multiply-accumulate
/// closure whose postcondition is written as
///
/// ```text
/// bignum_from_memory (<dest>, val <count>) s = lowdigits V (val <count>) /\
///   (val <bound> <= val <count> ==>
///      C_RETURN s = word(highdigits V (val <count>)))
/// ```
///
/// `V` is a parsed arithmetic expression (for the `cmadd` family,
/// `d + val c * a`).  The low- and high-digit terms must carry the same
/// expression (up to commutativity of `+`/`*`) and the same count as the write
/// destination, and the return must be guarded by `val <bound> <= val <count>`.
/// This is a parsed shape, not a substring test: a statement that merely
/// mentions `highdigits` elsewhere does not produce this shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighdigitsClosureShape {
    /// The destination pointer from the `bignum_from_memory (<dest>, …)` write.
    pub destination: String,
    /// The limb-count variable shared by the destination and digit applications.
    pub count: String,
    /// The bound variable on the left of the `val <bound> <= val <count>` guard.
    pub bound: String,
    /// The combined expression shared by `lowdigits` and `highdigits`.
    pub value: ArithmeticExpr,
    /// The parsed `lowdigits (V) (val <count>)` write value.
    pub lowdigits: ArithmeticExpr,
    /// The parsed conditional return `word(highdigits (V) (val <count>))`.
    pub return_word: ArithmeticExpr,
}

fn closure_parse_error(position: usize, message: impl Into<String>) -> ParseError {
    ParseError {
        position,
        message: message.into(),
    }
}

/// The index of the `)` matching the `(` at `open`, or `None` if unbalanced.
fn balanced_close(text: &str, open: usize) -> Option<usize> {
    if text.as_bytes().get(open) != Some(&b'(') {
        return None;
    }
    let mut depth = 0usize;
    for (offset, byte) in text.as_bytes()[open..].iter().enumerate() {
        match *byte {
            b'(' => depth += 1,
            b')' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }
    None
}

/// The nearest unmatched `(` before byte `before`.
fn enclosing_open(text: &str, before: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut index = before.min(bytes.len());
    while index > 0 {
        index -= 1;
        match bytes[index] {
            b')' => depth += 1,
            b'(' => {
                if depth == 0 {
                    return Some(index);
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    None
}

fn strip_outer_parens(mut text: &str) -> &str {
    loop {
        let trimmed = text.trim();
        if trimmed.starts_with('(') && balanced_close(trimmed, 0) == Some(trimmed.len() - 1) {
            text = &trimmed[1..trimmed.len() - 1];
        } else {
            return trimmed;
        }
    }
}

/// Split a guard at its single top-level `<=` relation.  A bare `<`, `>`, `=`,
/// or a second `<=` is not this relation and returns `None`.
fn split_top_level_le(guard: &str) -> Option<(&str, &str)> {
    let bytes = guard.as_bytes();
    let mut depth = 0usize;
    let mut found = None;
    let mut index = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            b'(' => {
                depth += 1;
                index += 1;
            }
            b')' => {
                depth = depth.checked_sub(1)?;
                index += 1;
            }
            b'<' if depth == 0 && bytes.get(index + 1) == Some(&b'=') => {
                if found.is_some() {
                    return None;
                }
                found = Some(index);
                index += 2;
            }
            b'<' | b'>' | b'=' if depth == 0 => return None,
            _ => index += 1,
        }
    }
    let at = found?;
    let left = guard[..at].trim();
    let right = guard[at + 2..].trim();
    if left.is_empty() || right.is_empty() {
        return None;
    }
    Some((left, right))
}

fn is_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Parse the typed `lowdigits`/`highdigits` closure shape from a full
/// postcondition statement, or return a structural refusal naming the missing
/// or mismatched part.
///
/// The parser requires, in order: a `bignum_from_memory (<dest>, val <count>)`
/// write of `lowdigits (V) (val <count>)`, conjoined directly with a guarded
/// return `(val <bound> <= val <count> ==> C_RETURN s = word(highdigits (V)
/// (val <count>)))`.  The two occurrences of `V` must parse to the same
/// expression (up to commutativity) and all three counts must name the same
/// expression.  No identifier spelling is fixed: renaming every variable
/// consistently still produces the shape.
pub fn parse_highdigits_closure(postcondition: &str) -> Result<HighdigitsClosureShape, ParseError> {
    let flat = flatten_whitespace(postcondition);
    const WRITE_MARK: &str = "= lowdigits (";
    let at = flat.find(WRITE_MARK).ok_or_else(|| {
        closure_parse_error(0, "no `= lowdigits (...)` write in the postcondition")
    })?;
    let anchor = "bignum_from_memory";
    let head = flat[..at].rfind(anchor).ok_or_else(|| {
        closure_parse_error(
            at,
            "the lowdigits write is not anchored at `bignum_from_memory (<dest>, val <count>)`",
        )
    })?;
    let region = flat[head + anchor.len()..at].trim();
    let region = region.strip_prefix('(').ok_or_else(|| {
        closure_parse_error(head, "the lowdigits destination is not parenthesised")
    })?;
    let close = region
        .find(')')
        .ok_or_else(|| closure_parse_error(head, "the lowdigits destination is unbalanced"))?;
    let inside = &region[..close];
    let anchor_tail = region[close + 1..].trim();
    if anchor_tail != "s" {
        return Err(closure_parse_error(
            head,
            format!("the lowdigits destination does not end in `s =`: found `{anchor_tail}`"),
        ));
    }
    let (dest_part, count_part) = inside.split_once(',').ok_or_else(|| {
        closure_parse_error(
            head,
            "the lowdigits destination lacks a `(<dest>, val <count>)` pair",
        )
    })?;
    let destination = dest_part.trim();
    if !is_identifier(destination) {
        return Err(closure_parse_error(
            head,
            format!("the lowdigits destination `{destination}` is not an identifier"),
        ));
    }
    let destination_count_text = count_part.trim();
    let destination_count = parse(destination_count_text).map_err(|error| {
        closure_parse_error(
            head,
            format!(
                "the destination limb count `{destination_count_text}` does not parse: {}",
                error.message
            ),
        )
    })?;
    let count = match &destination_count {
        ArithmeticExpr::Val(inner) => match inner.as_ref() {
            ArithmeticExpr::Var(name) => name.clone(),
            _ => {
                return Err(closure_parse_error(
                    head,
                    "the destination limb count is not `val <ident>`",
                ))
            }
        },
        _ => {
            return Err(closure_parse_error(
                head,
                "the destination limb count is not `val <ident>`",
            ))
        }
    };
    let open = at + WRITE_MARK.len() - 1;
    let ld_close = balanced_close(&flat, open).ok_or_else(|| {
        closure_parse_error(open, "the `lowdigits (...)` value argument is unbalanced")
    })?;
    let value_text = &flat[open + 1..ld_close];
    let value = parse(value_text).map_err(|error| {
        closure_parse_error(
            open,
            format!(
                "the `lowdigits` value `{value_text}` does not parse: {}",
                error.message
            ),
        )
    })?;
    let count_slice = &flat[ld_close + 1..];
    let count_trim = count_slice.trim_start();
    let count_text = take_primary(count_trim).ok_or_else(|| {
        closure_parse_error(
            ld_close + 1,
            "the `lowdigits` application has no limb count",
        )
    })?;
    let lowdigits_count = parse(count_text).map_err(|error| {
        closure_parse_error(
            ld_close + 1,
            format!(
                "the `lowdigits` count `{count_text}` does not parse: {}",
                error.message
            ),
        )
    })?;
    if lowdigits_count.canonical_text() != destination_count.canonical_text() {
        return Err(closure_parse_error(
            ld_close + 1,
            format!(
                "the `lowdigits` count `{count_text}` does not match the destination limb count `{destination_count_text}`"
            ),
        ));
    }
    let lowdigits = ArithmeticExpr::LowDigits {
        value: Box::new(value.clone()),
        count: Box::new(lowdigits_count),
    };
    let count_end = (ld_close + 1) + (count_slice.len() - count_trim.len()) + count_text.len();
    let ret_marker = "C_RETURN s =";
    let ret_at = flat[count_end..]
        .find(ret_marker)
        .map(|rel| count_end + rel)
        .ok_or_else(|| {
            closure_parse_error(
                count_end,
                "no conditional `C_RETURN s = ...` follows the lowdigits write",
            )
        })?;
    let arrow = flat[count_end..ret_at]
        .rfind("==>")
        .map(|rel| count_end + rel)
        .ok_or_else(|| {
            closure_parse_error(
                ret_at,
                "the `C_RETURN` is not guarded by a conditional implication",
            )
        })?;
    if !flat[arrow + "==>".len()..ret_at].trim().is_empty() {
        return Err(closure_parse_error(
            ret_at,
            "the implication does not directly guard the `C_RETURN`",
        ));
    }
    let guard_open = enclosing_open(&flat, arrow).ok_or_else(|| {
        closure_parse_error(
            arrow,
            "the guarded `C_RETURN` is not enclosed in parentheses",
        )
    })?;
    if guard_open < count_end {
        return Err(closure_parse_error(
            arrow,
            "the guarded `C_RETURN` is not a post-lowdigits conjunct",
        ));
    }
    let between = flat[count_end..guard_open].trim();
    if between != "/\\" {
        return Err(closure_parse_error(
            guard_open,
            format!(
                "the conditional `C_RETURN` is not conjoined directly after the lowdigits write (found `{between}`)"
            ),
        ));
    }
    let guard_text = strip_outer_parens(&flat[guard_open + 1..arrow]);
    let (lhs, rhs) = split_top_level_le(guard_text).ok_or_else(|| {
        closure_parse_error(
            guard_open,
            format!(
                "the return guard `{guard_text}` is not a `val <bound> <= val <count>` relation"
            ),
        )
    })?;
    let lhs_expr = parse(lhs).map_err(|error| {
        closure_parse_error(
            guard_open,
            format!(
                "the return guard left side `{lhs}` does not parse: {}",
                error.message
            ),
        )
    })?;
    let rhs_expr = parse(rhs).map_err(|error| {
        closure_parse_error(
            guard_open,
            format!(
                "the return guard right side `{rhs}` does not parse: {}",
                error.message
            ),
        )
    })?;
    if rhs_expr.canonical_text() != destination_count.canonical_text() {
        return Err(closure_parse_error(
            guard_open,
            format!(
                "the return guard right side `{rhs}` is not the destination limb count `{destination_count_text}`"
            ),
        ));
    }
    let bound = match &lhs_expr {
        ArithmeticExpr::Val(inner) => match inner.as_ref() {
            ArithmeticExpr::Var(name) => name.clone(),
            _ => {
                return Err(closure_parse_error(
                    guard_open,
                    format!("the return guard left side `{lhs}` is not `val <bound>`"),
                ))
            }
        },
        _ => {
            return Err(closure_parse_error(
                guard_open,
                format!("the return guard left side `{lhs}` is not `val <bound>`"),
            ))
        }
    };
    if bound == count {
        return Err(closure_parse_error(
            guard_open,
            format!(
                "the return guard bound `{bound}` is not distinct from the limb count `{count}`"
            ),
        ));
    }
    let after_ret = flat[ret_at + ret_marker.len()..].trim_start();
    let word_rest = after_ret.strip_prefix("word").ok_or_else(|| {
        closure_parse_error(
            ret_at,
            format!("the conditional return is not `word(highdigits ...)`: found `{after_ret}`"),
        )
    })?;
    let word_trim = word_rest.trim_start();
    if !word_trim.starts_with('(') {
        return Err(closure_parse_error(
            ret_at,
            format!("the conditional return is not `word(highdigits ...)`: found `{after_ret}`"),
        ));
    }
    let paren_index = after_ret.len() - word_trim.len();
    let word_close = balanced_close(after_ret, paren_index).ok_or_else(|| {
        closure_parse_error(ret_at, "the conditional `word(...)` return is unbalanced")
    })?;
    let word_text = &after_ret[..=word_close];
    let return_word = parse(word_text).map_err(|error| {
        closure_parse_error(
            ret_at,
            format!(
                "the conditional return `{word_text}` does not parse: {}",
                error.message
            ),
        )
    })?;
    let trailing = after_ret[word_close + 1..].trim_start();
    if !trailing.starts_with(')') {
        return Err(closure_parse_error(
            ret_at,
            format!(
                "the conditional `word(...)` return is not the whole guarded term: found trailing `{trailing}`"
            ),
        ));
    }
    let (high_value, high_count) = match &return_word {
        ArithmeticExpr::Word(inner) => match inner.as_ref() {
            ArithmeticExpr::HighDigits { value, count } => (value.as_ref(), count.as_ref()),
            other => {
                return Err(closure_parse_error(
                    ret_at,
                    format!(
                        "the conditional return is not `word(highdigits ...)`: found `{}`",
                        other.canonical_text()
                    ),
                ))
            }
        },
        other => {
            return Err(closure_parse_error(
                ret_at,
                format!(
                    "the conditional return is not `word(highdigits ...)`: found `{}`",
                    other.canonical_text()
                ),
            ))
        }
    };
    if high_value.canonical_text() != value.canonical_text() {
        return Err(closure_parse_error(
            ret_at,
            format!(
                "the `highdigits` value `{}` differs from the `lowdigits` value `{}`",
                high_value.canonical_text(),
                value.canonical_text()
            ),
        ));
    }
    if high_count.canonical_text() != destination_count.canonical_text() {
        return Err(closure_parse_error(
            ret_at,
            format!(
                "the `highdigits` count `{}` does not match the destination limb count `{destination_count_text}`",
                high_count.canonical_text()
            ),
        ));
    }
    Ok(HighdigitsClosureShape {
        destination: destination.to_string(),
        count,
        bound,
        value,
        lowdigits,
        return_word,
    })
}

// ---------------------------------------------------------------------------
// Derived forms: shape key and canonical text
// ---------------------------------------------------------------------------

/// Maximum number of distinct variables for which [`ArithmeticExpr::shape_key`]
/// enumerates all relabellings exhaustively.  `8! = 40320` renderings, each
/// linear in the expression size.
pub const ALPHA_VARIABLE_CAP: usize = 8;

/// Maximum number of within-class relabellings the partition-refinement fallback
/// (used above [`ALPHA_VARIABLE_CAP`]) may enumerate.  Deliberately equal to
/// `8!`, the work the exhaustive path can already do: above that budget the key
/// is returned marked non-canonical rather than guessed.
pub const ALPHA_REFINEMENT_BUDGET: usize = 40_320;

/// Prefix placed on [`ShapeKey::key`] when the key is **not** guaranteed
/// canonical.  The prefix is part of the key string, so a non-canonical key can
/// never collide with a canonical one.
pub const SHAPE_KEY_NONCANONICAL_PREFIX: &str = "~noncanonical~";

/// The result of [`ArithmeticExpr::shape_key`].
///
/// `key` is the AC+alpha canonical rendering (or a fallback marked with
/// [`SHAPE_KEY_NONCANONICAL_PREFIX`]).  `alpha_complete` says whether the key is
/// guaranteed canonical.  Consumers that need canonicality must call
/// [`ShapeKey::require_canonical`] rather than reading `key` directly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapeKey {
    /// The canonical (or explicitly non-canonical) rendering.
    pub key: String,
    /// `true` only when the key is guaranteed AC+alpha canonical.
    pub alpha_complete: bool,
}

/// Error returned by [`ShapeKey::require_canonical`] for a non-canonical key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonCanonicalShapeKey {
    /// The non-canonical key that was refused, for diagnostics.
    pub key: String,
}

impl NonCanonicalShapeKey {
    /// The refused key.
    pub fn key(&self) -> &str {
        &self.key
    }
}

impl fmt::Display for NonCanonicalShapeKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "non-canonical shape key (over the alpha cap and refinement budget): {}",
            self.key
        )
    }
}

impl std::error::Error for NonCanonicalShapeKey {}

impl ShapeKey {
    /// Whether the key is guaranteed canonical.
    pub fn is_canonical(&self) -> bool {
        self.alpha_complete
    }

    /// Refuse a non-canonical key.
    ///
    /// Returns the canonical key string when `alpha_complete` is set, and an
    /// error otherwise, so a consumer cannot silently treat a documented
    /// fallback as canonical.
    pub fn require_canonical(&self) -> Result<&str, NonCanonicalShapeKey> {
        if self.alpha_complete {
            Ok(&self.key)
        } else {
            Err(NonCanonicalShapeKey {
                key: self.key.clone(),
            })
        }
    }
}

/// Call `f` with every permutation of `items[k..]` (in place).  Backtracking over
/// swaps; `items` is restored on return.
fn for_each_permutation<F: FnMut(&[usize])>(items: &mut [usize], k: usize, f: &mut F) {
    if k == items.len() {
        f(items);
        return;
    }
    for i in k..items.len() {
        items.swap(k, i);
        for_each_permutation(items, k + 1, f);
        items.swap(k, i);
    }
}

/// `n!`, saturating at `usize::MAX`.
fn factorial(n: usize) -> usize {
    (1..=n).fold(1usize, |acc, k| acc.saturating_mul(k))
}

impl ArithmeticExpr {
    /// A true AC+alpha canonical key.
    ///
    /// Associativity is normalised by the parser (`Add`/`Mul` are flat) and
    /// commutativity by rendering each node's operands and sorting the rendered
    /// strings.  Alpha-invariance is obtained by enumerating every bijection from
    /// the expression's distinct variables onto the placeholders `#0, #1, …`,
    /// rendering the whole expression under each bijection, and keeping the
    /// lexicographically smallest rendering.  The key therefore depends only on
    /// the expression's structure up to arbitrary variable relabelling, so
    /// `a * b + c` and `z * y + x` collide, `a + a + b` and `a + b + b` collide
    /// (they differ only by the renaming `a ↔ b`), and `a * b + c` differs from
    /// `(a + b) * c`.
    ///
    /// Enumeration is exhaustive for at most [`ALPHA_VARIABLE_CAP`] distinct
    /// variables (at most `8! = 40320` renderings).  Above the cap the
    /// partition-refinement fallback of T11.59.1.5 classifies variables by their
    /// multiset of structural occurrence contexts, orders those classes
    /// deterministically, assigns each class a contiguous placeholder range and
    /// enumerates only the relabellings inside each class.  That restricted
    /// canonical form is still alpha-invariant (alpha-renaming preserves each
    /// variable's occurrence contexts), so the result is returned with
    /// `alpha_complete: true`.  If the product of the class factorials exceeds
    /// [`ALPHA_REFINEMENT_BUDGET`], the key is the lexicographic-rank fallback
    /// (which is only invariant under order-preserving relabelling) prefixed with
    /// [`SHAPE_KEY_NONCANONICAL_PREFIX`] and `alpha_complete` is `false`; the
    /// caller must then use [`ShapeKey::require_canonical`] and refuse it.
    pub fn shape_key(&self) -> ShapeKey {
        let mut names: Vec<String> = Vec::new();
        self.collect_vars(&mut names);
        names.sort();
        names.dedup();

        if names.len() <= ALPHA_VARIABLE_CAP {
            // Exhaustive enumeration: the test oracle for small arities.
            let mut assignment: Vec<usize> = (0..names.len()).collect();
            let mut best: Option<String> = None;
            for_each_permutation(&mut assignment, 0, &mut |perm| {
                let mut rank: HashMap<&str, usize> = HashMap::new();
                for (name, &placeholder) in names.iter().zip(perm.iter()) {
                    rank.insert(name.as_str(), placeholder);
                }
                let rendering = self.shape_key_ranked(&rank);
                if best.as_ref().map_or(true, |current| rendering < *current) {
                    best = Some(rendering);
                }
            });
            return ShapeKey {
                key: best.unwrap_or_default(),
                alpha_complete: true,
            };
        }

        if let Some(key) = self.shape_key_refined(&names) {
            return ShapeKey {
                key,
                alpha_complete: true,
            };
        }

        // Deterministic but only order-preserving-invariant fallback: mark it so
        // that no consumer can mistake it for a canonical key.
        let rank: HashMap<&str, usize> = names
            .iter()
            .enumerate()
            .map(|(index, name)| (name.as_str(), index))
            .collect();
        ShapeKey {
            key: format!(
                "{SHAPE_KEY_NONCANONICAL_PREFIX}{}",
                self.shape_key_ranked(&rank)
            ),
            alpha_complete: false,
        }
    }

    /// Partition-refinement canonical form for more than
    /// [`ALPHA_VARIABLE_CAP`] variables (T11.59.1.5).
    ///
    /// Variables are classified by the multiset of their structural occurrence
    /// contexts (a path of operator tokens, with no operand position for the
    /// commutative `+`/`*`).  Alpha-renaming preserves that classification, so
    /// classes can be ordered deterministically by their pattern string, given
    /// contiguous placeholder ranges, and relabelled only internally.  Returns
    /// `None` when the product of the within-class factorials exceeds
    /// [`ALPHA_REFINEMENT_BUDGET`].
    fn shape_key_refined<'a>(&self, names: &'a [String]) -> Option<String> {
        let mut classes: HashMap<String, Vec<&'a str>> = HashMap::new();
        for name in names {
            classes
                .entry(self.occurrence_pattern(name))
                .or_default()
                .push(name.as_str());
        }
        let mut entries: Vec<(String, Vec<&'a str>)> = classes.into_iter().collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));

        let mut work: usize = 1;
        for (_, members) in &entries {
            work = work.saturating_mul(factorial(members.len()));
            if work > ALPHA_REFINEMENT_BUDGET {
                return None;
            }
        }

        let mut best: Option<String> = None;
        let mut rank: HashMap<&'a str, usize> = HashMap::new();
        self.enumerate_classes(&entries, 0, 0, &mut rank, &mut best);
        best
    }

    /// Enumerate the class-preserving relabellings, in deterministic class order.
    fn enumerate_classes<'a>(
        &self,
        classes: &[(String, Vec<&'a str>)],
        index: usize,
        base: usize,
        rank: &mut HashMap<&'a str, usize>,
        best: &mut Option<String>,
    ) {
        if index == classes.len() {
            let rendering = self.shape_key_ranked(rank);
            if best.as_ref().map_or(true, |current| rendering < *current) {
                *best = Some(rendering);
            }
            return;
        }
        let members = &classes[index].1;
        let mut placeholders: Vec<usize> = (base..base + members.len()).collect();
        for_each_permutation(&mut placeholders, 0, &mut |perm| {
            for (name, &placeholder) in members.iter().zip(perm.iter()) {
                rank.insert(*name, placeholder);
            }
            self.enumerate_classes(classes, index + 1, base + members.len(), rank, best);
            for name in members {
                rank.remove(*name);
            }
        });
    }

    /// The multiset of structural occurrence contexts of `target`, rendered as a
    /// sorted, joined string.  Commutative `+`/`*` operands share a context token
    /// so the pattern does not depend on their order.
    fn occurrence_pattern(&self, target: &str) -> String {
        let mut contexts: Vec<String> = Vec::new();
        self.collect_contexts(target, "", &mut contexts);
        contexts.sort();
        contexts.join(";")
    }

    fn collect_contexts(&self, target: &str, path: &str, out: &mut Vec<String>) {
        match self {
            ArithmeticExpr::Var(name) => {
                if name == target {
                    out.push(path.to_string());
                }
            }
            ArithmeticExpr::Constant(_) => {}
            ArithmeticExpr::Add(operands) => {
                for operand in operands {
                    operand.collect_contexts(target, &format!("{path}/A"), out);
                }
            }
            ArithmeticExpr::Mul(operands) => {
                for operand in operands {
                    operand.collect_contexts(target, &format!("{path}/M"), out);
                }
            }
            ArithmeticExpr::Sub(a, b) => {
                a.collect_contexts(target, &format!("{path}/S1"), out);
                b.collect_contexts(target, &format!("{path}/S2"), out);
            }
            ArithmeticExpr::Neg(a) => a.collect_contexts(target, &format!("{path}/N"), out),
            ArithmeticExpr::Exp { base, exponent } => {
                base.collect_contexts(target, &format!("{path}/E1"), out);
                exponent.collect_contexts(target, &format!("{path}/E2"), out);
            }
            ArithmeticExpr::Div { value, divisor } => {
                value.collect_contexts(target, &format!("{path}/D1"), out);
                divisor.collect_contexts(target, &format!("{path}/D2"), out);
            }
            ArithmeticExpr::Mod { value, modulus } => {
                value.collect_contexts(target, &format!("{path}/R1"), out);
                modulus.collect_contexts(target, &format!("{path}/R2"), out);
            }
            ArithmeticExpr::LowDigits { value, count } => {
                value.collect_contexts(target, &format!("{path}/L1"), out);
                count.collect_contexts(target, &format!("{path}/L2"), out);
            }
            ArithmeticExpr::HighDigits { value, count } => {
                value.collect_contexts(target, &format!("{path}/H1"), out);
                count.collect_contexts(target, &format!("{path}/H2"), out);
            }
            ArithmeticExpr::Word(a) => a.collect_contexts(target, &format!("{path}/W"), out),
            ArithmeticExpr::Val(a) => a.collect_contexts(target, &format!("{path}/V"), out),
        }
    }

    /// Collect every variable name occurring in the expression (with repeats).
    fn collect_vars(&self, out: &mut Vec<String>) {
        match self {
            ArithmeticExpr::Var(name) => out.push(name.clone()),
            ArithmeticExpr::Constant(_) => {}
            ArithmeticExpr::Add(operands) | ArithmeticExpr::Mul(operands) => {
                for operand in operands {
                    operand.collect_vars(out);
                }
            }
            ArithmeticExpr::Sub(a, b) => {
                a.collect_vars(out);
                b.collect_vars(out);
            }
            ArithmeticExpr::Neg(a) | ArithmeticExpr::Word(a) | ArithmeticExpr::Val(a) => {
                a.collect_vars(out)
            }
            ArithmeticExpr::Exp { base, exponent } => {
                base.collect_vars(out);
                exponent.collect_vars(out);
            }
            ArithmeticExpr::Div { value, divisor } => {
                value.collect_vars(out);
                divisor.collect_vars(out);
            }
            ArithmeticExpr::Mod { value, modulus } => {
                value.collect_vars(out);
                modulus.collect_vars(out);
            }
            ArithmeticExpr::LowDigits { value, count }
            | ArithmeticExpr::HighDigits { value, count } => {
                value.collect_vars(out);
                count.collect_vars(out);
            }
        }
    }

    fn shape_key_ranked(&self, rank: &HashMap<&str, usize>) -> String {
        match self {
            ArithmeticExpr::Var(name) => {
                format!("#{}", rank.get(name.as_str()).copied().unwrap_or(0))
            }
            ArithmeticExpr::Constant(text) => format!("c({text})"),
            ArithmeticExpr::Add(operands) => {
                let mut parts: Vec<String> =
                    operands.iter().map(|e| e.shape_key_ranked(rank)).collect();
                parts.sort();
                format!("({})", parts.join(" + "))
            }
            ArithmeticExpr::Mul(operands) => {
                let mut parts: Vec<String> =
                    operands.iter().map(|e| e.shape_key_ranked(rank)).collect();
                parts.sort();
                format!("({})", parts.join(" * "))
            }
            ArithmeticExpr::Sub(a, b) => format!(
                "({} - {})",
                a.shape_key_ranked(rank),
                b.shape_key_ranked(rank)
            ),
            ArithmeticExpr::Neg(a) => format!("(-{})", a.shape_key_ranked(rank)),
            ArithmeticExpr::Exp { base, exponent } => format!(
                "({}^{})",
                base.shape_key_ranked(rank),
                exponent.shape_key_ranked(rank)
            ),
            ArithmeticExpr::Div { value, divisor } => format!(
                "({} / {})",
                value.shape_key_ranked(rank),
                divisor.shape_key_ranked(rank)
            ),
            ArithmeticExpr::Mod { value, modulus } => format!(
                "({} % {})",
                value.shape_key_ranked(rank),
                modulus.shape_key_ranked(rank)
            ),
            ArithmeticExpr::LowDigits { value, count } => format!(
                "lowdigits({}, {})",
                value.shape_key_ranked(rank),
                count.shape_key_ranked(rank)
            ),
            ArithmeticExpr::HighDigits { value, count } => format!(
                "highdigits({}, {})",
                value.shape_key_ranked(rank),
                count.shape_key_ranked(rank)
            ),
            ArithmeticExpr::Word(a) => format!("word({})", a.shape_key_ranked(rank)),
            ArithmeticExpr::Val(a) => format!("val({})", a.shape_key_ranked(rank)),
        }
    }

    /// A canonical, stable rendering of the expression, for debugging and
    /// receipts.  Unlike [`ArithmeticExpr::shape_key`] it keeps the real
    /// variable names; `Add`/`Mul` operands are rendered in sorted order so
    /// commutative spellings agree.
    pub fn canonical_text(&self) -> String {
        match self {
            ArithmeticExpr::Var(name) => name.clone(),
            ArithmeticExpr::Constant(text) => text.clone(),
            ArithmeticExpr::Add(operands) => {
                let mut parts: Vec<String> = operands.iter().map(|e| e.canonical_text()).collect();
                parts.sort();
                format!("({})", parts.join(" + "))
            }
            ArithmeticExpr::Mul(operands) => {
                let mut parts: Vec<String> = operands.iter().map(|e| e.canonical_text()).collect();
                parts.sort();
                format!("({})", parts.join(" * "))
            }
            ArithmeticExpr::Sub(a, b) => {
                format!("({} - {})", a.canonical_text(), b.canonical_text())
            }
            ArithmeticExpr::Neg(a) => format!("(-{})", a.canonical_text()),
            ArithmeticExpr::Exp { base, exponent } => {
                format!("({}^{})", base.canonical_text(), exponent.canonical_text())
            }
            ArithmeticExpr::Div { value, divisor } => {
                format!(
                    "({} DIV {})",
                    value.canonical_text(),
                    divisor.canonical_text()
                )
            }
            ArithmeticExpr::Mod { value, modulus } => {
                format!(
                    "({} MOD {})",
                    value.canonical_text(),
                    modulus.canonical_text()
                )
            }
            ArithmeticExpr::LowDigits { value, count } => {
                format!(
                    "lowdigits {} {}",
                    value.canonical_text(),
                    count.canonical_text()
                )
            }
            ArithmeticExpr::HighDigits { value, count } => {
                format!(
                    "highdigits {} {}",
                    value.canonical_text(),
                    count.canonical_text()
                )
            }
            ArithmeticExpr::Word(a) => format!("word({})", a.canonical_text()),
            ArithmeticExpr::Val(a) => format!("val({})", a.canonical_text()),
        }
    }
}

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

/// The coarse arithmetic type of a postcondition sub-expression.
///
/// This is a scoped, width-aware foundation, **not** a full HOL type checker:
/// [`Ty::Bool`] exists so predicate-shaped terms can be represented later, but
/// no expression node currently produces it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ty {
    /// A natural number (HOL `num`).
    Nat,
    /// A signed integer.
    Int,
    /// A machine word, with the width when it is known.
    Word(WordWidth),
    /// A boolean (HOL `bool`).  No current expression node yields it.
    Bool,
}

/// The width of a machine word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordWidth {
    /// A 32-bit word.
    W32,
    /// A 64-bit word.
    W64,
    /// A word whose width is not established (for example a fresh `word(e)`
    /// coercion over a natural-number operand).
    Unspecified,
}

/// Stable binding identity for one variable in a [`SemanticKey`].
///
/// `role` is the variable's binding identity (for example `"dst"` or
/// `"operand.left"`); `ty` is its declared type, including word width.  Roles
/// must be distinct within one [`ArithmeticExpr::semantic_key`] call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticRole {
    /// The variable's declared type.
    pub ty: Ty,
    /// A stable, non-empty binding identity.
    pub role: String,
}

/// An identity-preserving semantic key (T11.59.1.2).
///
/// Unlike [`ShapeKey`], a `SemanticKey` keeps the real variable identities and
/// their [`SemanticRole`] bindings, so `a - b` and `b - a` have different keys,
/// as do `a - b` and `x - y`.  `Val`/`Word` nodes, word widths and operand
/// positions are all part of the rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticKey {
    /// The identity-preserving rendering.
    pub key: String,
}

impl SemanticKey {
    /// The rendered key.
    pub fn as_str(&self) -> &str {
        &self.key
    }
}

/// A type failure produced by [`ArithmeticExpr::infer_type`] or
/// [`ArithmeticExpr::semantic_key`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeError {
    /// Human-readable description of the type failure.
    pub message: String,
}

impl TypeError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for TypeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "type error: {}", self.message)
    }
}

impl std::error::Error for TypeError {}

/// A structured shape candidate for the reified multiply-accumulate form
/// `lowdigits (lhs * rhs + accumulator) count`.
///
/// This is a **shape candidate only**.  It records that the parsed tree has the
/// multiply-accumulate form and names the syntactic roles exactly as written
/// (a `val` coercion is preserved, never folded away).  It makes no claim that
/// the operands are bound, well typed or distinct: [`madd_obligation`] turns a
/// candidate into the semantic obligation the postcondition opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaddMatch {
    /// The left multiplicand, as written (`a` or `val a`).
    pub lhs: String,
    /// The right multiplicand, as written.
    pub rhs: String,
    /// The additive accumulator, as written.
    pub accumulator: String,
    /// The digit count, kept as the parsed expression.
    pub count: Box<ArithmeticExpr>,
}

/// The semantic obligation opened by a [`MaddMatch`].
///
/// A match **opens** an obligation; it does not discharge one.  The fields name
/// the binding roles of the three source operands and the digit count, so a
/// later proof step can refer to them.  When the count is not a single bound
/// variable its canonical text is recorded instead of a role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaddObligation {
    /// Binding role of the left multiplicand.
    pub lhs: String,
    /// Binding role of the right multiplicand.
    pub rhs: String,
    /// Binding role of the accumulator.
    pub accumulator: String,
    /// Binding role of the digit count (or its canonical text).
    pub count: String,
}

impl ArithmeticExpr {
    /// Infer the coarse arithmetic type of the expression.
    ///
    /// Numeric constants are [`Ty::Nat`]; free variables take their type from
    /// `vars` and are an error when unbound.  `word(e)` requires `e : Nat`
    /// **exactly** (so `word(word(x))`, `word(-x)` and `word(x : Int)` are all
    /// errors) and yields [`Ty::Word`] with [`WordWidth::Unspecified`].
    /// `val(e)` requires a [`Ty::Word`] of any width and yields [`Ty::Nat`].
    /// `+`/`*`/`-` require their operands to be `Nat` or `Int`, to agree, and
    /// reject `Word` and `Bool`.  Unary `-` yields [`Ty::Int`].  `EXP`, `DIV`,
    /// `MOD`, `lowdigits` and `highdigits` are natural-number operations over
    /// natural operands.
    pub fn infer_type(&self, vars: &HashMap<String, Ty>) -> Result<Ty, TypeError> {
        match self {
            ArithmeticExpr::Constant(_) => Ok(Ty::Nat),
            ArithmeticExpr::Var(name) => vars
                .get(name)
                .copied()
                .ok_or_else(|| TypeError::new(format!("unbound variable `{name}`"))),
            ArithmeticExpr::Word(inner) => match inner.infer_type(vars)? {
                Ty::Nat => Ok(Ty::Word(WordWidth::Unspecified)),
                other => Err(TypeError::new(format!(
                    "`word` requires a natural-number operand, found {other:?}"
                ))),
            },
            ArithmeticExpr::Val(inner) => match inner.infer_type(vars)? {
                Ty::Word(_) => Ok(Ty::Nat),
                other => Err(TypeError::new(format!(
                    "`val` requires a word operand, found {other:?}"
                ))),
            },
            ArithmeticExpr::Add(operands) | ArithmeticExpr::Mul(operands) => {
                infer_numeric_nary(operands, vars, "`+` or `*`")
            }
            ArithmeticExpr::Sub(a, b) => {
                let left = a.infer_type(vars)?;
                let right = b.infer_type(vars)?;
                unify_numeric(left, right, "`-`")
            }
            ArithmeticExpr::Neg(a) => match a.infer_type(vars)? {
                Ty::Nat | Ty::Int => Ok(Ty::Int),
                other => Err(TypeError::new(format!(
                    "`-` does not accept a {other:?} operand"
                ))),
            },
            ArithmeticExpr::Exp { base, exponent } => {
                require_nat(base, vars, "EXP")?;
                require_nat(exponent, vars, "EXP")?;
                Ok(Ty::Nat)
            }
            ArithmeticExpr::Div { value, divisor } => {
                require_nat(value, vars, "DIV")?;
                require_nat(divisor, vars, "DIV")?;
                Ok(Ty::Nat)
            }
            ArithmeticExpr::Mod { value, modulus } => {
                require_nat(value, vars, "MOD")?;
                require_nat(modulus, vars, "MOD")?;
                Ok(Ty::Nat)
            }
            ArithmeticExpr::LowDigits { value, count } => {
                require_nat(value, vars, "lowdigits")?;
                require_nat(count, vars, "lowdigits")?;
                Ok(Ty::Nat)
            }
            ArithmeticExpr::HighDigits { value, count } => {
                require_nat(value, vars, "highdigits")?;
                require_nat(count, vars, "highdigits")?;
                Ok(Ty::Nat)
            }
        }
    }

    /// Build the identity-preserving [`SemanticKey`] for this expression.
    ///
    /// Every variable occurring in the expression must have a [`SemanticRole`]
    /// binding; role strings must be non-empty and distinct; and the declared
    /// types must type-check the expression.  Missing, duplicate or ill-typed
    /// bindings are errors.  Unlike [`ArithmeticExpr::shape_key`], the rendering
    /// keeps the actual variable names and binding roles and preserves operand
    /// positions, so commutativity is **not** collapsed here.
    pub fn semantic_key(
        &self,
        bindings: &HashMap<String, SemanticRole>,
    ) -> Result<SemanticKey, TypeError> {
        let mut vars: Vec<String> = Vec::new();
        self.collect_vars(&mut vars);
        vars.sort();
        vars.dedup();

        for name in &vars {
            if !bindings.contains_key(name) {
                return Err(TypeError::new(format!(
                    "missing semantic binding for `{name}`"
                )));
            }
        }

        let mut sorted_bindings: Vec<(&String, &SemanticRole)> = bindings.iter().collect();
        sorted_bindings.sort_by(|a, b| a.0.cmp(b.0));
        let mut owner: HashMap<&str, &str> = HashMap::new();
        for (name, binding) in sorted_bindings {
            if binding.role.is_empty() {
                return Err(TypeError::new(format!("empty semantic role for `{name}`")));
            }
            if let Some(previous) = owner.insert(binding.role.as_str(), name.as_str()) {
                return Err(TypeError::new(format!(
                    "duplicate semantic role `{}` shared by `{previous}` and `{name}`",
                    binding.role
                )));
            }
        }

        let types: HashMap<String, Ty> = bindings
            .iter()
            .map(|(name, binding)| (name.clone(), binding.ty))
            .collect();
        self.infer_type(&types)
            .map_err(|error| TypeError::new(format!("binding type mismatch: {}", error.message)))?;

        Ok(SemanticKey {
            key: self.semantic_render(bindings)?,
        })
    }

    /// Identity-preserving rendering used by [`ArithmeticExpr::semantic_key`].
    fn semantic_render(
        &self,
        bindings: &HashMap<String, SemanticRole>,
    ) -> Result<String, TypeError> {
        match self {
            ArithmeticExpr::Var(name) => {
                let binding = bindings.get(name).ok_or_else(|| {
                    TypeError::new(format!("missing semantic binding for `{name}`"))
                })?;
                Ok(format!(
                    "v({name}={}:{})",
                    binding.role,
                    ty_label(binding.ty)
                ))
            }
            ArithmeticExpr::Constant(text) => Ok(format!("c({text})")),
            ArithmeticExpr::Add(operands) => {
                Ok(format!("add({})", semantic_operands(operands, bindings)?))
            }
            ArithmeticExpr::Mul(operands) => {
                Ok(format!("mul({})", semantic_operands(operands, bindings)?))
            }
            ArithmeticExpr::Sub(a, b) => Ok(format!(
                "sub({},{})",
                a.semantic_render(bindings)?,
                b.semantic_render(bindings)?
            )),
            ArithmeticExpr::Neg(a) => Ok(format!("neg({})", a.semantic_render(bindings)?)),
            ArithmeticExpr::Exp { base, exponent } => Ok(format!(
                "exp({},{})",
                base.semantic_render(bindings)?,
                exponent.semantic_render(bindings)?
            )),
            ArithmeticExpr::Div { value, divisor } => Ok(format!(
                "div({},{})",
                value.semantic_render(bindings)?,
                divisor.semantic_render(bindings)?
            )),
            ArithmeticExpr::Mod { value, modulus } => Ok(format!(
                "mod({},{})",
                value.semantic_render(bindings)?,
                modulus.semantic_render(bindings)?
            )),
            ArithmeticExpr::LowDigits { value, count } => Ok(format!(
                "lowdigits({},{})",
                value.semantic_render(bindings)?,
                count.semantic_render(bindings)?
            )),
            ArithmeticExpr::HighDigits { value, count } => Ok(format!(
                "highdigits({},{})",
                value.semantic_render(bindings)?,
                count.semantic_render(bindings)?
            )),
            ArithmeticExpr::Word(a) => Ok(format!("word({})", a.semantic_render(bindings)?)),
            ArithmeticExpr::Val(a) => Ok(format!("val({})", a.semantic_render(bindings)?)),
        }
    }
}

/// An operand of the `madd` shape: a bare variable or a `val`-coerced variable.
/// The coercion is accepted but not folded, so `val a` and `a` stay distinct.
fn is_madd_operand(expr: &ArithmeticExpr) -> bool {
    match expr {
        ArithmeticExpr::Var(_) => true,
        ArithmeticExpr::Val(inner) => matches!(inner.as_ref(), ArithmeticExpr::Var(_)),
        _ => false,
    }
}

/// Match the reified multiply-accumulate shape
/// `lowdigits (lhs * rhs + accumulator) count` (T11.59.1).
///
/// The `lowdigits` value must be an `Add` of exactly two operands: a product of
/// exactly two variable operands and a variable operand, in either order, so
/// `a * b + c`, `b * a + c` and `c + a * b` all match.  `(a + b) * c` does not
/// (its root is a `Mul`), nor does `10 * n + val d` (a numeral is not a variable
/// operand).  This is a shape candidate: it never checks bindings or types.
pub fn madd_match(expr: &ArithmeticExpr) -> Option<MaddMatch> {
    let ArithmeticExpr::LowDigits { value, count } = expr else {
        return None;
    };
    let ArithmeticExpr::Add(terms) = value.as_ref() else {
        return None;
    };
    if terms.len() != 2 {
        return None;
    }
    let mut product: Option<&[ArithmeticExpr]> = None;
    let mut accumulator: Option<&ArithmeticExpr> = None;
    for term in terms {
        match term {
            ArithmeticExpr::Mul(factors) if factors.len() == 2 => {
                if product.is_some() || !factors.iter().all(is_madd_operand) {
                    return None;
                }
                product = Some(factors);
            }
            other if is_madd_operand(other) => {
                if accumulator.is_some() {
                    return None;
                }
                accumulator = Some(other);
            }
            _ => return None,
        }
    }
    let factors = product?;
    let accumulator = accumulator?;
    Some(MaddMatch {
        lhs: factors[0].canonical_text(),
        rhs: factors[1].canonical_text(),
        accumulator: accumulator.canonical_text(),
        count: count.clone(),
    })
}

/// Turn a [`MaddMatch`] into the named semantic obligation it opens.
///
/// The three source operands must be bound, must be numeric (`Nat`/`Int`) and
/// must agree in type; the digit count must be [`Ty::Nat`]; and the two
/// multiplicands must be distinct source operands, so `a * a + b` is rejected as
/// a square-plus-addend rather than accepted as a multiply-accumulate.  A match
/// opens the obligation; discharging it is a proof step, not this function's
/// job.
pub fn madd_obligation(
    m: &MaddMatch,
    bindings: &HashMap<String, SemanticRole>,
) -> Result<MaddObligation, TypeError> {
    let lhs_var = madd_operand_variable(&m.lhs)?;
    let rhs_var = madd_operand_variable(&m.rhs)?;
    let accumulator_var = madd_operand_variable(&m.accumulator)?;

    let lhs_role = madd_binding(bindings, lhs_var)?;
    let rhs_role = madd_binding(bindings, rhs_var)?;
    let accumulator_role = madd_binding(bindings, accumulator_var)?;

    let operand_types = [lhs_role.ty, rhs_role.ty, accumulator_role.ty];
    for ty in operand_types {
        if !matches!(ty, Ty::Nat | Ty::Int) {
            return Err(TypeError::new(format!(
                "madd operand must be Nat or Int, found {ty:?}"
            )));
        }
    }
    if operand_types[0] != operand_types[1] || operand_types[0] != operand_types[2] {
        return Err(TypeError::new(format!(
            "madd operands have mismatched types {:?}, {:?} and {:?}",
            operand_types[0], operand_types[1], operand_types[2]
        )));
    }

    let types: HashMap<String, Ty> = bindings
        .iter()
        .map(|(name, binding)| (name.clone(), binding.ty))
        .collect();
    match m.count.infer_type(&types)? {
        Ty::Nat => {}
        other => {
            return Err(TypeError::new(format!(
                "madd digit count must be Nat, found {other:?}"
            )))
        }
    }

    if lhs_var == rhs_var {
        return Err(TypeError::new(format!(
            "madd multiplicands must be distinct source operands, both are `{lhs_var}`"
        )));
    }

    Ok(MaddObligation {
        lhs: lhs_role.role.clone(),
        rhs: rhs_role.role.clone(),
        accumulator: accumulator_role.role.clone(),
        count: madd_count_label(&m.count, bindings),
    })
}

/// Recover the source-variable name of a rendered madd operand (`a` or
/// `val(a)`).
fn madd_operand_variable(text: &str) -> Result<&str, TypeError> {
    let text = text.trim();
    let name = text
        .strip_prefix("val(")
        .and_then(|inner| inner.strip_suffix(')'))
        .unwrap_or(text);
    let valid = !name.is_empty()
        && !name.as_bytes()[0].is_ascii_digit()
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if valid {
        Ok(name)
    } else {
        Err(TypeError::new(format!(
            "unrecognised madd operand `{text}`"
        )))
    }
}

/// Look up a madd operand's binding, reporting a missing one as a type error.
fn madd_binding<'a>(
    bindings: &'a HashMap<String, SemanticRole>,
    name: &str,
) -> Result<&'a SemanticRole, TypeError> {
    bindings
        .get(name)
        .ok_or_else(|| TypeError::new(format!("missing semantic binding for `{name}`")))
}

/// The label recorded for the madd digit count: the binding role when the count
/// is a single bound variable (bare or `val`-wrapped), otherwise its canonical
/// text.
fn madd_count_label(count: &ArithmeticExpr, bindings: &HashMap<String, SemanticRole>) -> String {
    let name = match count {
        ArithmeticExpr::Var(name) => Some(name.as_str()),
        ArithmeticExpr::Val(inner) => match inner.as_ref() {
            ArithmeticExpr::Var(name) => Some(name.as_str()),
            _ => None,
        },
        _ => None,
    };
    match name.and_then(|name| bindings.get(name)) {
        Some(binding) => binding.role.clone(),
        None => count.canonical_text(),
    }
}

/// Render the operands of an n-ary `+`/`*` positionally, joined by `;`.
fn semantic_operands(
    operands: &[ArithmeticExpr],
    bindings: &HashMap<String, SemanticRole>,
) -> Result<String, TypeError> {
    let mut parts: Vec<String> = Vec::with_capacity(operands.len());
    for operand in operands {
        parts.push(operand.semantic_render(bindings)?);
    }
    Ok(parts.join(";"))
}

/// Stable textual label for a [`Ty`], including word width.
fn ty_label(ty: Ty) -> &'static str {
    match ty {
        Ty::Nat => "nat",
        Ty::Int => "int",
        Ty::Bool => "bool",
        Ty::Word(WordWidth::W32) => "word32",
        Ty::Word(WordWidth::W64) => "word64",
        Ty::Word(WordWidth::Unspecified) => "word",
    }
}

/// Fold the operands of an n-ary `+`/`*` into a single `Nat` or `Int`, rejecting
/// word/boolean operands and disagreeing types.
fn infer_numeric_nary(
    operands: &[ArithmeticExpr],
    vars: &HashMap<String, Ty>,
    op: &str,
) -> Result<Ty, TypeError> {
    let mut acc: Option<Ty> = None;
    for operand in operands {
        let ty = operand.infer_type(vars)?;
        let ty = match ty {
            Ty::Nat | Ty::Int => ty,
            other => {
                return Err(TypeError::new(format!(
                    "{op} does not accept {other:?} operands"
                )))
            }
        };
        acc = Some(match acc {
            None => ty,
            Some(prev) if prev == ty => prev,
            Some(prev) => {
                return Err(TypeError::new(format!(
                    "{op} operands have mismatched types {prev:?} and {ty:?}"
                )))
            }
        });
    }
    Ok(acc.unwrap_or(Ty::Nat))
}

/// Require two operands of a `+`/`*`/`-` node to agree and be `Nat` or `Int`.
fn unify_numeric(left: Ty, right: Ty, op: &str) -> Result<Ty, TypeError> {
    for ty in [left, right] {
        if !matches!(ty, Ty::Nat | Ty::Int) {
            return Err(TypeError::new(format!(
                "{op} does not accept {ty:?} operands"
            )));
        }
    }
    if left != right {
        return Err(TypeError::new(format!(
            "{op} operands have mismatched types {left:?} and {right:?}"
        )));
    }
    Ok(left)
}

/// Require an operand of a natural-number operation to be [`Ty::Nat`].
fn require_nat(
    expr: &ArithmeticExpr,
    vars: &HashMap<String, Ty>,
    op: &str,
) -> Result<(), TypeError> {
    match expr.infer_type(vars)? {
        Ty::Nat => Ok(()),
        other => Err(TypeError::new(format!(
            "{op} requires natural operands, found {other:?}"
        ))),
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn var(name: &str) -> ArithmeticExpr {
        ArithmeticExpr::Var(name.to_string())
    }

    fn konst(text: &str) -> ArithmeticExpr {
        ArithmeticExpr::Constant(text.to_string())
    }

    fn env(pairs: &[(&str, Ty)]) -> HashMap<String, Ty> {
        pairs
            .iter()
            .map(|(name, ty)| ((*name).to_string(), *ty))
            .collect()
    }

    /// The canonical key of an expression that is expected to be at or below
    /// [`ALPHA_VARIABLE_CAP`].  Asserts `alpha_complete` and returns `.key`.
    fn shape(expr: &ArithmeticExpr) -> String {
        let key = expr.shape_key();
        assert!(key.alpha_complete, "expected an exhaustive canonical key");
        key.require_canonical().expect("canonical key refused");
        key.key
    }

    fn bindings(entries: &[(&str, Ty, &str)]) -> HashMap<String, SemanticRole> {
        entries
            .iter()
            .map(|(name, ty, role)| {
                (
                    (*name).to_string(),
                    SemanticRole {
                        ty: *ty,
                        role: (*role).to_string(),
                    },
                )
            })
            .collect()
    }

    #[test]
    fn parses_lowdigits_with_val_count() {
        let expr = parse("lowdigits (a * b + c) (val p)").expect("should parse");
        let expected = ArithmeticExpr::LowDigits {
            value: Box::new(ArithmeticExpr::Add(vec![
                ArithmeticExpr::Mul(vec![var("a"), var("b")]),
                var("c"),
            ])),
            count: Box::new(ArithmeticExpr::Val(Box::new(var("p")))),
        };
        assert_eq!(expr, expected);
    }

    #[test]
    fn parses_trailing_application_count() {
        // The count may be a bare application argument rather than `(val p)`.
        let expr = parse("lowdigits (a * b + c) p").expect("should parse");
        let expected = ArithmeticExpr::LowDigits {
            value: Box::new(ArithmeticExpr::Add(vec![
                ArithmeticExpr::Mul(vec![var("a"), var("b")]),
                var("c"),
            ])),
            count: Box::new(var("p")),
        };
        assert_eq!(expr, expected);
    }

    #[test]
    fn parses_mod_of_exp() {
        let expr = parse("(a + b) MOD 2 EXP (64 * val p)").expect("should parse");
        let expected = ArithmeticExpr::Mod {
            value: Box::new(ArithmeticExpr::Add(vec![var("a"), var("b")])),
            modulus: Box::new(ArithmeticExpr::Exp {
                base: Box::new(konst("2")),
                exponent: Box::new(ArithmeticExpr::Mul(vec![
                    konst("64"),
                    ArithmeticExpr::Val(Box::new(var("p"))),
                ])),
            }),
        };
        assert_eq!(expr, expected);
    }

    #[test]
    fn parses_lowdigits_of_exp_val() {
        let expr = parse("lowdigits (2 EXP (val n)) (val k)").expect("should parse");
        let expected = ArithmeticExpr::LowDigits {
            value: Box::new(ArithmeticExpr::Exp {
                base: Box::new(konst("2")),
                exponent: Box::new(ArithmeticExpr::Val(Box::new(var("n")))),
            }),
            count: Box::new(ArithmeticExpr::Val(Box::new(var("k")))),
        };
        assert_eq!(expr, expected);
    }

    #[test]
    fn parses_lowdigits_of_shifted_var() {
        let expr = parse("lowdigits (2 EXP (c MOD 64) * a) p").expect("should parse");
        let expected = ArithmeticExpr::LowDigits {
            value: Box::new(ArithmeticExpr::Mul(vec![
                ArithmeticExpr::Exp {
                    base: Box::new(konst("2")),
                    exponent: Box::new(ArithmeticExpr::Mod {
                        value: Box::new(var("c")),
                        modulus: Box::new(konst("64")),
                    }),
                },
                var("a"),
            ])),
            count: Box::new(var("p")),
        };
        assert_eq!(expr, expected);
    }

    #[test]
    fn parses_lowdigits_of_div_pow() {
        let expr = parse("lowdigits (a DIV 2^(c MOD 64)) p").expect("should parse");
        let expected = ArithmeticExpr::LowDigits {
            value: Box::new(ArithmeticExpr::Div {
                value: Box::new(var("a")),
                divisor: Box::new(ArithmeticExpr::Exp {
                    base: Box::new(konst("2")),
                    exponent: Box::new(ArithmeticExpr::Mod {
                        value: Box::new(var("c")),
                        modulus: Box::new(konst("64")),
                    }),
                }),
            }),
            count: Box::new(var("p")),
        };
        assert_eq!(expr, expected);
    }

    #[test]
    fn parses_mod_of_double() {
        let expr = parse("(2 * a) MOD n").expect("should parse");
        let expected = ArithmeticExpr::Mod {
            value: Box::new(ArithmeticExpr::Mul(vec![konst("2"), var("a")])),
            modulus: Box::new(var("n")),
        };
        assert_eq!(expr, expected);
    }

    #[test]
    fn parses_lowdigits_mul_add_const() {
        let expr = parse("lowdigits (10 * n + val d) k").expect("should parse");
        let expected = ArithmeticExpr::LowDigits {
            value: Box::new(ArithmeticExpr::Add(vec![
                ArithmeticExpr::Mul(vec![konst("10"), var("n")]),
                ArithmeticExpr::Val(Box::new(var("d"))),
            ])),
            count: Box::new(var("k")),
        };
        assert_eq!(expr, expected);
    }

    #[test]
    fn addition_is_flat() {
        let expr = parse("a + b + c").expect("should parse");
        assert_eq!(
            expr,
            ArithmeticExpr::Add(vec![var("a"), var("b"), var("c")])
        );
    }

    #[test]
    fn multiplication_is_flat() {
        let expr = parse("a * b * c").expect("should parse");
        assert_eq!(
            expr,
            ArithmeticExpr::Mul(vec![var("a"), var("b"), var("c")])
        );
    }

    #[test]
    fn word_wraps_expression() {
        let expr = parse("word(8 * val idx)").expect("should parse");
        assert_eq!(
            expr,
            ArithmeticExpr::Word(Box::new(ArithmeticExpr::Mul(vec![
                konst("8"),
                ArithmeticExpr::Val(Box::new(var("idx"))),
            ])))
        );
    }

    #[test]
    fn numeral_power_folds_to_constant() {
        let expr = parse("2^256").expect("should parse");
        assert_eq!(expr, konst("2^256"));
    }

    #[test]
    fn shape_key_is_renaming_invariant() {
        let lhs = parse("a * b + c").expect("lhs");
        let rhs = parse("x * y + z").expect("rhs");
        assert_eq!(shape(&lhs), shape(&rhs));
    }

    #[test]
    fn shape_key_distinguishes_structure() {
        let lhs = parse("a * b + c").expect("lhs");
        let rhs = parse("(a + b) * c").expect("rhs");
        assert_ne!(shape(&lhs), shape(&rhs));
    }

    #[test]
    fn shape_key_is_commutative() {
        let lhs = parse("a + b").expect("lhs");
        let rhs = parse("b + a").expect("rhs");
        assert_eq!(shape(&lhs), shape(&rhs));
    }

    #[test]
    fn shape_key_is_commutative_for_products() {
        let lhs = parse("a * b").expect("lhs");
        let rhs = parse("b * a").expect("rhs");
        assert_eq!(shape(&lhs), shape(&rhs));
    }

    #[test]
    fn shared_variables_preserve_commutativity() {
        let a = parse("a + a + b").unwrap();
        let b = parse("a + b + a").unwrap();
        assert_eq!(shape(&a), shape(&b));
    }

    #[test]
    fn shared_variables_preserve_commutativity_for_products() {
        let lhs = parse("a * b + b * a").expect("lhs");
        let rhs = parse("a * b + a * b").expect("rhs");
        assert_eq!(shape(&lhs), shape(&rhs));
    }

    #[test]
    fn alpha_renaming_equates_repeated_variable_forms() {
        // `a + a + b` and `a + b + b` are related by the renaming `a ↔ b`, so a
        // genuinely alpha-invariant key must equate them.
        let lhs = parse("a + a + b").expect("lhs");
        let rhs = parse("a + b + b").expect("rhs");
        assert_eq!(shape(&lhs), shape(&rhs));
    }

    #[test]
    fn shape_key_is_invariant_under_arbitrary_renaming() {
        // `a,b,c -> z,y,x` is not order-preserving, so a lexicographic-rank
        // assignment would fail here; the permutation-minimal form must not.
        let lhs = parse("a * b + c").expect("lhs");
        let rhs = parse("z * y + x").expect("rhs");
        assert_eq!(shape(&lhs), shape(&rhs));
    }

    #[test]
    fn shape_key_agrees_on_simple_renaming() {
        let lhs = parse("a + b").expect("lhs");
        let rhs = parse("x + y").expect("rhs");
        assert_eq!(shape(&lhs), shape(&rhs));
    }

    #[test]
    fn parenthesisation_changes_shape() {
        let lhs = parse("(a + b) * c").expect("lhs");
        let rhs = parse("a * b + c").expect("rhs");
        assert_ne!(shape(&lhs), shape(&rhs));
    }

    #[test]
    fn shape_key_distinguishes_val_from_bare_var() {
        // `val p` is a distinct node from the bare variable `p`, so the two
        // spellings must not collapse to the same shape.
        let lhs = parse("lowdigits (a * b + c) p").expect("lhs");
        let rhs = parse("lowdigits (a * b + c) (val p)").expect("rhs");
        assert_ne!(shape(&lhs), shape(&rhs));
    }

    #[test]
    fn exhaustive_keys_are_marked_canonical_and_require_canonical_accepts() {
        let expr = parse("a * b + c").expect("expr");
        let key = expr.shape_key();
        assert!(key.alpha_complete);
        assert!(key.is_canonical());
        assert_eq!(key.require_canonical(), Ok(key.key.as_str()));
    }

    #[test]
    fn over_cap_single_class_is_marked_noncanonical() {
        // Nine variables all in the same structural class: `9!` exceeds the
        // refinement budget, so canonicality must not be silently claimed.
        let expr = parse("a + b + c + d + e + f + g + h + i").expect("expr");
        let key = expr.shape_key();
        assert!(!key.alpha_complete);
        assert!(key.key.starts_with(SHAPE_KEY_NONCANONICAL_PREFIX));
        assert!(key.require_canonical().is_err());
    }

    #[test]
    fn over_cap_partition_refinement_is_complete_when_budget_allows() {
        // Nine variables with pairwise distinct occurrence counts: every class
        // has size one, so the within-class enumeration is trivial and the
        // refined key is canonical.
        let mut terms: Vec<ArithmeticExpr> = Vec::new();
        let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i"];
        for (offset, name) in names.iter().enumerate() {
            for _ in 0..=offset {
                terms.push(var(name));
            }
        }
        let expr = ArithmeticExpr::Add(terms);
        let key = expr.shape_key();
        assert!(key.alpha_complete, "refinement should be complete");
        assert!(!key.key.starts_with(SHAPE_KEY_NONCANONICAL_PREFIX));
        assert!(key.require_canonical().is_ok());

        // The same occurrence-count structure over different names has the same
        // refined key: the refinement is alpha-invariant.
        let mut renamed_terms: Vec<ArithmeticExpr> = Vec::new();
        let renamed = ["j", "k", "l", "m", "n", "o", "p", "q", "r"];
        for (offset, name) in renamed.iter().enumerate() {
            for _ in 0..=offset {
                renamed_terms.push(var(name));
            }
        }
        let renamed_expr = ArithmeticExpr::Add(renamed_terms);
        assert_eq!(key.key, renamed_expr.shape_key().key);
    }

    #[test]
    fn semantic_key_keeps_variable_identity_where_shape_key_does_not() {
        let ab = parse("a - b").expect("ab");
        let ba = parse("b - a").expect("ba");
        let xy = parse("x - y").expect("xy");

        // ShapeKey is alpha+AC: all three are the same shape.
        let shape_ab = shape(&ab);
        assert_eq!(shape_ab, shape(&ba));
        assert_eq!(shape_ab, shape(&xy));

        // SemanticKey keeps identities and operand positions.
        let left_right =
            |a: &str, b: &str| bindings(&[(a, Ty::Nat, "left"), (b, Ty::Nat, "right")]);
        let key_ab = ab.semantic_key(&left_right("a", "b")).expect("ab key");
        let key_ba = ba.semantic_key(&left_right("b", "a")).expect("ba key");
        let key_xy = xy.semantic_key(&left_right("x", "y")).expect("xy key");
        assert_ne!(key_ab, key_ba);
        assert_ne!(key_ab, key_xy);

        // The same expression under identical bindings has an equal key.
        assert_eq!(key_ab, ab.semantic_key(&left_right("a", "b")).unwrap());
    }

    #[test]
    fn semantic_key_includes_word_width_and_val_nodes() {
        let expr = parse("val x").expect("expr");
        let w32 = bindings(&[("x", Ty::Word(WordWidth::W32), "src")]);
        let w64 = bindings(&[("x", Ty::Word(WordWidth::W64), "src")]);
        assert_ne!(
            expr.semantic_key(&w32).unwrap(),
            expr.semantic_key(&w64).unwrap()
        );

        // `val(word(x))` and `val x` keep the explicit `word` node.
        let wrapped = parse("val(word(x))").expect("wrapped");
        let x = bindings(&[("x", Ty::Nat, "src")]);
        let word_expr = bindings(&[("x", Ty::Word(WordWidth::Unspecified), "src")]);
        assert_ne!(
            wrapped.semantic_key(&x).unwrap(),
            expr.semantic_key(&word_expr).unwrap()
        );
    }

    #[test]
    fn semantic_key_rejects_missing_duplicate_and_mismatched_bindings() {
        let expr = parse("a - b").expect("expr");

        let missing = bindings(&[("a", Ty::Nat, "left")]);
        let err = expr.semantic_key(&missing).expect_err("missing binding");
        assert!(err.message.contains("missing semantic binding"));

        let duplicate = bindings(&[("a", Ty::Nat, "same"), ("b", Ty::Nat, "same")]);
        let err = expr.semantic_key(&duplicate).expect_err("duplicate role");
        assert!(err.message.contains("duplicate semantic role"));

        let mismatched = bindings(&[("a", Ty::Int, "left"), ("b", Ty::Nat, "right")]);
        let err = expr.semantic_key(&mismatched).expect_err("type mismatch");
        assert!(err.message.contains("binding type mismatch"));

        let empty_role = bindings(&[("a", Ty::Nat, ""), ("b", Ty::Nat, "right")]);
        let err = expr.semantic_key(&empty_role).expect_err("empty role");
        assert!(err.message.contains("empty semantic role"));
    }

    #[test]
    fn canonical_text_is_commutative() {
        let lhs = parse("a + b").expect("lhs");
        let rhs = parse("b + a").expect("rhs");
        assert_eq!(lhs.canonical_text(), rhs.canonical_text());
    }

    #[test]
    fn word_arithmetic_with_val_is_word() {
        let expr = parse("word(8 * val idx)").expect("should parse");
        let vars = env(&[("idx", Ty::Word(WordWidth::W64))]);
        assert_eq!(expr.infer_type(&vars), Ok(Ty::Word(WordWidth::Unspecified)));
    }

    #[test]
    fn val_of_word_is_nat() {
        let expr = parse("val (word(x))").expect("should parse");
        let vars = env(&[("x", Ty::Nat)]);
        assert_eq!(expr.infer_type(&vars), Ok(Ty::Nat));
    }

    #[test]
    fn val_requires_a_word_operand() {
        let expr = parse("val x").expect("should parse");
        let vars = env(&[("x", Ty::Nat)]);
        assert!(expr.infer_type(&vars).is_err());
    }

    #[test]
    fn word_of_nat_is_unspecified_width() {
        let expr = parse("word(x)").expect("should parse");
        let vars = env(&[("x", Ty::Nat)]);
        assert_eq!(expr.infer_type(&vars), Ok(Ty::Word(WordWidth::Unspecified)));
    }

    #[test]
    fn word_of_word_is_rejected() {
        let expr = parse("word(word(x))").expect("should parse");
        let vars = env(&[("x", Ty::Nat)]);
        let err = expr.infer_type(&vars).expect_err("word of word");
        assert!(err.message.contains("natural-number operand"));
    }

    #[test]
    fn word_of_negation_is_rejected() {
        let expr = parse("word(-x)").expect("should parse");
        let vars = env(&[("x", Ty::Int)]);
        let err = expr.infer_type(&vars).expect_err("word of negation");
        assert!(err.message.contains("natural-number operand"));
    }

    #[test]
    fn word_of_integer_is_rejected() {
        let expr = parse("word(x)").expect("should parse");
        let vars = env(&[("x", Ty::Int)]);
        let err = expr.infer_type(&vars).expect_err("word of int");
        assert!(err.message.contains("natural-number operand"));
    }

    #[test]
    fn integer_addition_is_integer() {
        let expr = parse("x + y").expect("should parse");
        let vars = env(&[("x", Ty::Int), ("y", Ty::Int)]);
        assert_eq!(expr.infer_type(&vars), Ok(Ty::Int));
    }

    #[test]
    fn word_addition_is_rejected() {
        let expr = parse("word(x) + word(y)").expect("should parse");
        let vars = env(&[("x", Ty::Nat), ("y", Ty::Nat)]);
        assert!(expr.infer_type(&vars).is_err());
    }

    #[test]
    fn boolean_operand_in_arithmetic_is_rejected() {
        let expr = parse("x + y").expect("should parse");
        let vars = env(&[("x", Ty::Bool), ("y", Ty::Nat)]);
        assert!(expr.infer_type(&vars).is_err());
    }

    #[test]
    fn negation_is_integer() {
        let expr = parse("-x").expect("should parse");
        let vars = env(&[("x", Ty::Int)]);
        assert_eq!(expr.infer_type(&vars), Ok(Ty::Int));
    }

    #[test]
    fn malformed_inputs_are_errors() {
        for bad in [
            "lowdigits (",
            "a +",
            "if x then y else z",
            "",
            "a )",
            "word(x",
        ] {
            let result = parse(bad);
            assert!(result.is_err(), "expected Err for {bad:?}, got {result:?}");
        }
    }

    #[test]
    fn if_then_else_is_rejected_with_message() {
        let err = parse("if x then y else z").expect_err("should reject");
        assert!(err.message.contains("if"));
    }

    /// The full `lowdigits` application for a stored value, with count `(val p)`.
    fn madd_expr(value: &str) -> ArithmeticExpr {
        parse(&format!("lowdigits ({value}) (val p)")).expect("madd expression should parse")
    }

    #[test]
    fn madd_match_names_the_roles_under_renaming_and_reordering() {
        for (text, lhs, rhs, accumulator) in [
            ("a * b + c", "a", "b", "c"),
            ("x * y + z", "x", "y", "z"),
            ("(b * a) + c", "b", "a", "c"),
            ("c + a * b", "a", "b", "c"),
        ] {
            let m = madd_match(&madd_expr(text))
                .unwrap_or_else(|| panic!("{text:?} should be a madd candidate"));
            assert_eq!(
                (m.lhs.as_str(), m.rhs.as_str(), m.accumulator.as_str()),
                (lhs, rhs, accumulator)
            );
            assert_eq!(*m.count, ArithmeticExpr::Val(Box::new(var("p"))));
        }
    }

    #[test]
    fn madd_match_preserves_a_val_coercion_in_the_role() {
        let bare = madd_match(&madd_expr("a * b + c")).expect("bare madd");
        let coerced = madd_match(&madd_expr("a * b + val c")).expect("coerced madd");
        // The coercion is kept in the role, not folded into the bare variable.
        assert_eq!(coerced.accumulator, "val(c)");
        assert_eq!(bare.accumulator, "c");
        assert_ne!(bare, coerced);
    }

    #[test]
    fn madd_match_rejects_the_wrong_root_and_a_constant_factor() {
        // `(a + b) * c` has a `Mul` root.
        assert!(madd_match(&parse("(a + b) * c").expect("parses")).is_none());
        // A lone variable is not the shape.
        assert!(madd_match(&parse("a").expect("parses")).is_none());
        // A numeral factor is not a variable multiply-accumulate.
        assert!(madd_match(&madd_expr("10 * n + val d")).is_none());
    }

    #[test]
    fn madd_obligation_names_the_bound_roles() {
        let m = madd_match(&madd_expr("a * b + c")).expect("madd candidate");
        let obligation = madd_obligation(
            &m,
            &bindings(&[
                ("a", Ty::Nat, "operand.left"),
                ("b", Ty::Nat, "operand.right"),
                ("c", Ty::Nat, "accumulator"),
                ("p", Ty::Word(WordWidth::Unspecified), "digit.count"),
            ]),
        )
        .expect("well-formed obligation");
        assert_eq!(obligation.lhs, "operand.left");
        assert_eq!(obligation.rhs, "operand.right");
        assert_eq!(obligation.accumulator, "accumulator");
        assert_eq!(obligation.count, "digit.count");
    }

    #[test]
    fn a_square_plus_addend_is_a_candidate_but_not_a_madd_obligation() {
        // `a * a + a` has the shape (two factors and an addend) but squares one
        // operand instead of multiplying two distinct sources.
        let m = madd_match(&madd_expr("a * a + a")).expect("shape candidate");
        assert_eq!((m.lhs.as_str(), m.rhs.as_str()), ("a", "a"));
        let err = madd_obligation(
            &m,
            &bindings(&[
                ("a", Ty::Nat, "operand"),
                ("p", Ty::Word(WordWidth::Unspecified), "digit.count"),
            ]),
        )
        .expect_err("distinct source operands are required");
        assert!(err.message.contains("distinct"), "unexpected error: {err}");
    }

    #[test]
    fn a_missing_binding_is_a_type_error() {
        let m = madd_match(&madd_expr("a * b + c")).expect("madd candidate");
        let err = madd_obligation(
            &m,
            &bindings(&[
                ("a", Ty::Nat, "operand.left"),
                ("b", Ty::Nat, "operand.right"),
                // `c` is unbound.
                ("p", Ty::Word(WordWidth::Unspecified), "digit.count"),
            ]),
        )
        .expect_err("a missing binding must be refused");
        assert!(
            err.message.contains("missing semantic binding for `c`"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn a_mistyped_count_is_a_type_error() {
        let m = madd_match(&madd_expr("a * b + c")).expect("madd candidate");
        // `val(p)` requires a word, so a natural-typed `p` is ill-typed.
        let err = madd_obligation(
            &m,
            &bindings(&[
                ("a", Ty::Nat, "operand.left"),
                ("b", Ty::Nat, "operand.right"),
                ("c", Ty::Nat, "accumulator"),
                ("p", Ty::Nat, "digit.count"),
            ]),
        )
        .expect_err("an ill-typed count must be refused");
        assert!(err.message.contains("val"), "unexpected error: {err}");
    }

    #[test]
    fn lowdigits_helpers_extract_and_parse_the_application() {
        // The helpers scan the full postcondition for the first balanced
        // `lowdigits (...)` application; they do not parse the whole statement.
        let text = "bignum_from_memory(z,val p) s = lowdigits (a * b + c) (val p) /\\ x = y";
        assert_eq!(lowdigits_argument(text), Some("a * b + c".to_string()));
        let argument = parse_lowdigits_argument(text).expect("argument parses");
        assert_eq!(
            argument,
            ArithmeticExpr::Add(vec![
                ArithmeticExpr::Mul(vec![var("a"), var("b")]),
                var("c"),
            ])
        );
        let application = parse_lowdigits_application(text).expect("application parses");
        assert_eq!(application, madd_expr("a * b + c"));
        // An unbalanced argument is not silently guessed.
        assert_eq!(lowdigits_argument("lowdigits (a * b + c (val p)"), None);
        assert!(parse_lowdigits_application("a * b + c").is_err());
    }

    fn cmadd_closure_postcondition(
        lowdigits_value: &str,
        highdigits_value: &str,
        guard: &str,
    ) -> String {
        format!(
            "(\\s. read RIP s = word(pc + 0x7e) /\\ \
             bignum_from_memory (z,val p) s = lowdigits ({lowdigits_value}) (val p) /\\ \
             ({guard} ==>
              C_RETURN s = word(highdigits ({highdigits_value}) (val p))))"
        )
    }

    #[test]
    fn highdigits_closure_parses_the_cmadd_shape_and_a_consistent_renaming() {
        let q = cmadd_closure_postcondition("d + val c * a", "d + val c * a", "val n <= val p");
        let shape = parse_highdigits_closure(&q).expect("the cmadd shape parses");
        assert_eq!(shape.destination, "z");
        assert_eq!(shape.count, "p");
        assert_eq!(shape.bound, "n");
        assert_eq!(
            shape.value.canonical_text(),
            parse("d + val c * a").expect("parses").canonical_text()
        );
        assert!(matches!(shape.lowdigits, ArithmeticExpr::LowDigits { .. }));
        assert!(matches!(shape.return_word, ArithmeticExpr::Word(_)));

        // Renaming every role consistently and reordering the commutative
        // operands still produces the same typed shape.
        let renamed = r#"(\s. read RIP s = word(pc + 0x7e) /\
             bignum_from_memory (dst,val q) s = lowdigits (acc + val mul * src) (val q) /\
             (val lim <= val q ==> C_RETURN s = word(highdigits (val mul * src + acc) (val q))))"#;
        let shape = parse_highdigits_closure(renamed).expect("renamed shape parses");
        assert_eq!(shape.destination, "dst");
        assert_eq!(shape.count, "q");
        assert_eq!(shape.bound, "lim");
        assert_eq!(
            shape.value.canonical_text(),
            parse("acc + val mul * src")
                .expect("parses")
                .canonical_text()
        );
    }

    #[test]
    fn highdigits_closure_rejects_a_token_mention_without_the_typed_shape() {
        // The token appears, but there is no `lowdigits` write closure.
        let err = parse_highdigits_closure("C_RETURN s = word(highdigits (d + val c * a) (val p))")
            .expect_err("a bare highdigits return is not the closure shape");
        assert!(err.message.contains("lowdigits"), "unexpected error: {err}");

        // A lowdigits write whose body mentions highdigits but is not the
        // guarded closure is refused as well.
        let q = "(\\s. bignum_from_memory (z,val p) s = \
                 lowdigits (d + val c * a) (val p) + highdigits d p)";
        let err =
            parse_highdigits_closure(q).expect_err("an unguarded mention is not the closure shape");
        assert!(err.message.contains("C_RETURN"), "unexpected error: {err}");
    }

    #[test]
    fn highdigits_closure_rejects_a_mismatched_expression_or_count() {
        let q = cmadd_closure_postcondition("d + val c * a", "d + val c * b", "val n <= val p");
        let err = parse_highdigits_closure(&q)
            .expect_err("different low/high expressions must be refused");
        assert!(
            err.message.contains("highdigits") && err.message.contains("differs"),
            "unexpected error: {err}"
        );

        let q = "(\\s. bignum_from_memory (z,val p) s = \
                 lowdigits (d + val c * a) (val q) /\
                 (val n <= val p ==> C_RETURN s = word(highdigits (d + val c * a) (val q))))";
        let err = parse_highdigits_closure(q)
            .expect_err("a lowdigits count differing from the destination must be refused");
        assert!(
            err.message.contains("does not match"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn highdigits_closure_rejects_a_missing_or_wrong_guard() {
        let unguarded = "(\\s. bignum_from_memory (z,val p) s = \
             lowdigits (d + val c * a) (val p) /\
             C_RETURN s = word(highdigits (d + val c * a) (val p)))";
        let err =
            parse_highdigits_closure(unguarded).expect_err("an unguarded return must be refused");
        assert!(err.message.contains("guarded"), "unexpected error: {err}");

        let equality_guard =
            cmadd_closure_postcondition("d + val c * a", "d + val c * a", "val p = val n");
        let err = parse_highdigits_closure(&equality_guard)
            .expect_err("an equality guard is not the count relation");
        assert!(err.message.contains("<="), "unexpected error: {err}");

        let reversed =
            cmadd_closure_postcondition("d + val c * a", "d + val c * a", "val p <= val n");
        let err = parse_highdigits_closure(&reversed)
            .expect_err("the count must be the right-hand side of the guard");
        assert!(
            err.message.contains("destination limb count"),
            "unexpected error: {err}"
        );
    }
}
