//! A typed postcondition-expression AST and recursive-descent parser (T11.56.4.1).
//!
//! The arithmetic route classifier in [`crate::tools::emit`] currently decides the
//! arithmetic *shape* of a postcondition with a long
//! `else if flat.contains("…")` chain over flattened text — for example
//! `flat.contains("lowdigits (a * b + c)")`.  That recognises one concrete spelling
//! of an expression, not its mathematical structure, so it is fragile against
//! variable renames and obfuscated spellings.
//!
//! This module is the typed replacement the classifier will later dispatch on.  It
//! parses the flat, HOL-ish text of a postcondition into an [`ArithmeticExpr`], and
//! offers two derived forms:
//!
//! * [`ArithmeticExpr::shape_key`] — a renaming-invariant, order-insensitive
//!   canonical key, so `a * b + c` and `x * y + z` collide while `a * b + c` and
//!   `(a + b) * c` do not.
//! * [`ArithmeticExpr::canonical_text`] — a stable human-readable rendering for
//!   debugging and receipts.
//!
//! The parser is a small precedence-climbing recursive-descent parser over a
//! token stream.  It uses only `std`; numerals are kept as canonical `String`s
//! rather than pulling in a bigint dependency.  Malformed input yields a
//! [`ParseError`] — the parser never panics.
//!
//! **Not yet wired in.**  The `emit.rs` classifier is unchanged; dispatching on
//! `shape_key` is the follow-up (T11.57.2.3).

use std::collections::HashMap;
use std::fmt;

/// A typed arithmetic expression parsed from postcondition text.
///
/// `Add`/`Mul` are n-ary and always flat (associativity is normalised at parse
/// time).  Variable names preserve their spelling in the raw AST; renaming
/// invariance is provided only by [`ArithmeticExpr::shape_key`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArithmeticExpr {
    /// A named operand (`a`, `b`, `n`, `k`, `p`, …).  The `val x` wrapper is
    /// folded so that `val x` and `x` are both `Var("x")`.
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
                    // `val` extracts the numeric value of its operand; for the
                    // shape it is transparent, so `val x` folds to `Var("x")`.
                    self.idx += 1;
                    self.parse_unary()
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
// Derived forms: shape key and canonical text
// ---------------------------------------------------------------------------

impl ArithmeticExpr {
    /// A canonical key that is **invariant under variable renaming** and
    /// insensitive to the operand order of `+` and `*`.
    ///
    /// Distinct variable names are replaced by positional placeholders in
    /// first-occurrence (canonical) order, so `a * b + c` and `x * y + z`
    /// share a key, while `a * b + c` and `(a + b) * c` do not.  `Add`/`Mul`
    /// operands are sorted by their own shape key, so `a + b` and `b + a`
    /// agree.
    pub fn shape_key(&self) -> String {
        let mut env: HashMap<String, usize> = HashMap::new();
        self.shape_key_with(&mut env)
    }

    fn shape_key_with(&self, env: &mut HashMap<String, usize>) -> String {
        match self {
            ArithmeticExpr::Var(name) => format!("#{}", intern(env, name)),
            ArithmeticExpr::Constant(text) => format!("c({text})"),
            ArithmeticExpr::Add(operands) => {
                let ordered = sort_by_fresh_key(operands);
                let parts: Vec<String> = ordered.iter().map(|e| e.shape_key_with(env)).collect();
                format!("({})", parts.join(" + "))
            }
            ArithmeticExpr::Mul(operands) => {
                let ordered = sort_by_fresh_key(operands);
                let parts: Vec<String> = ordered.iter().map(|e| e.shape_key_with(env)).collect();
                format!("({})", parts.join(" * "))
            }
            ArithmeticExpr::Sub(a, b) => {
                format!("({} - {})", a.shape_key_with(env), b.shape_key_with(env))
            }
            ArithmeticExpr::Neg(a) => format!("(-{})", a.shape_key_with(env)),
            ArithmeticExpr::Exp { base, exponent } => format!(
                "({}^{})",
                base.shape_key_with(env),
                exponent.shape_key_with(env)
            ),
            ArithmeticExpr::Div { value, divisor } => format!(
                "({} / {})",
                value.shape_key_with(env),
                divisor.shape_key_with(env)
            ),
            ArithmeticExpr::Mod { value, modulus } => format!(
                "({} % {})",
                value.shape_key_with(env),
                modulus.shape_key_with(env)
            ),
            ArithmeticExpr::LowDigits { value, count } => format!(
                "lowdigits({}, {})",
                value.shape_key_with(env),
                count.shape_key_with(env)
            ),
            ArithmeticExpr::HighDigits { value, count } => format!(
                "highdigits({}, {})",
                value.shape_key_with(env),
                count.shape_key_with(env)
            ),
            ArithmeticExpr::Word(a) => format!("word({})", a.shape_key_with(env)),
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
        }
    }
}

/// Assign or look up a positional placeholder for a variable name, compacting
/// so the first distinct name seen is `0`, the next `1`, and so on.
fn intern(env: &mut HashMap<String, usize>, name: &str) -> usize {
    if let Some(&index) = env.get(name) {
        return index;
    }
    let index = env.len();
    env.insert(name.to_string(), index);
    index
}

/// Sort operands of a commutative node by their own (fresh-environment) shape
/// key.  Because that key is renaming-invariant, isomorphic operands compare
/// equal and the stable sort keeps their original order; the shared
/// first-occurrence numbering then stays consistent across both spellings.
fn sort_by_fresh_key(operands: &[ArithmeticExpr]) -> Vec<&ArithmeticExpr> {
    let mut ordered: Vec<&ArithmeticExpr> = operands.iter().collect();
    ordered.sort_by_key(|e| e.shape_key());
    ordered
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

    #[test]
    fn parses_lowdigits_with_val_count() {
        let expr = parse("lowdigits (a * b + c) (val p)").expect("should parse");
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
                exponent: Box::new(ArithmeticExpr::Mul(vec![konst("64"), var("p")])),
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
                exponent: Box::new(var("n")),
            }),
            count: Box::new(var("k")),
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
                var("d"),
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
            ArithmeticExpr::Word(Box::new(ArithmeticExpr::Mul(vec![konst("8"), var("idx"),])))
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
        assert_eq!(lhs.shape_key(), rhs.shape_key());
    }

    #[test]
    fn shape_key_distinguishes_structure() {
        let lhs = parse("a * b + c").expect("lhs");
        let rhs = parse("(a + b) * c").expect("rhs");
        assert_ne!(lhs.shape_key(), rhs.shape_key());
    }

    #[test]
    fn shape_key_is_commutative() {
        let lhs = parse("a + b").expect("lhs");
        let rhs = parse("b + a").expect("rhs");
        assert_eq!(lhs.shape_key(), rhs.shape_key());
    }

    #[test]
    fn shape_key_is_commutative_for_products() {
        let lhs = parse("a * b").expect("lhs");
        let rhs = parse("b * a").expect("rhs");
        assert_eq!(lhs.shape_key(), rhs.shape_key());
    }

    #[test]
    fn shape_key_ignores_parenthesised_spelling() {
        let lhs = parse("lowdigits (a * b + c) p").expect("lhs");
        let rhs = parse("lowdigits (a * b + c) (val p)").expect("rhs");
        assert_eq!(lhs.shape_key(), rhs.shape_key());
    }

    #[test]
    fn canonical_text_is_commutative() {
        let lhs = parse("a + b").expect("lhs");
        let rhs = parse("b + a").expect("rhs");
        assert_eq!(lhs.canonical_text(), rhs.canonical_text());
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
}
