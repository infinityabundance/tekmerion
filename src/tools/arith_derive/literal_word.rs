//! T11.72.1 — literal-word normalisation.
//!
//! A decoded `mov reg, 0` leaves the literal `val (word 0)` in a proof
//! obligation.  `val (word k)` denotes `k MOD 2^w` (HOL Light's `VAL_WORD`), so
//! as soon as the literal is normalised the residue
//!
//! ```text
//! l0 + B*h0 + B^2 * val (word 0) = B*h0 + l0
//! ```
//!
//! is an ordinary arithmetic identity.  A closer that sees the literal spelling
//! cannot reduce it: `ASM_ARITH_TAC` does not rewrite `val (word 0)`.
//!
//! This module is the general pass, not a per-goal tactic:
//!
//! * [`normalise_literal_words`] rewrites every `val (word <numeral>)` in a
//!   term to `<numeral> MOD 2^w`, checking the width carried by the term;
//! * [`normalisation_tactic`] renders the *same* rewrite as a HOL tactic
//!   (`REWRITE_TAC[VAL_WORD; DIMINDEX_w]`) so it can be run once before an
//!   arithmetic closer;
//! * [`LiteralWordWidth::for_arch`] says what width the model supplies for an
//!   architecture, and refuses an architecture the model does not know.
//!
//! The width is never guessed.  A term that names a word width the model does
//! not support, or that disagrees with the width supplied by the caller, is a
//! named [`LiteralWordRefusal`], not a silent rewrite.

use std::fmt;

/// A machine-word width the normalisation knows how to normalise.
///
/// The model currently supplies 32- and 64-bit words; the type carries only
/// widths for which the library has a `DIMINDEX_*` lemma, so an unsupported
/// width is representable only as a refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiteralWordWidth {
    bits: u32,
}

impl LiteralWordWidth {
    /// The 32-bit word.
    pub const W32: LiteralWordWidth = LiteralWordWidth { bits: 32 };
    /// The 64-bit word used by the machine-code targets.
    pub const W64: LiteralWordWidth = LiteralWordWidth { bits: 64 };

    /// Construct a width from its bit count.
    pub fn from_bits(bits: u32) -> Result<LiteralWordWidth, LiteralWordRefusal> {
        match bits {
            8 | 16 | 32 | 64 => Ok(LiteralWordWidth { bits }),
            other => Err(LiteralWordRefusal::UnknownWidth(other.to_string())),
        }
    }

    /// Parse a HOL word type spelling (`int64`, `word32`, `int8`).
    pub fn from_type_name(name: &str) -> Result<LiteralWordWidth, LiteralWordRefusal> {
        let trimmed = name.trim();
        let bits = trimmed
            .strip_prefix("int")
            .or_else(|| trimmed.strip_prefix("word"))
            .and_then(|digits| digits.parse::<u32>().ok());
        match bits {
            Some(bits) => LiteralWordWidth::from_bits(bits),
            None => Err(LiteralWordRefusal::UnknownWidth(trimmed.to_string())),
        }
    }

    /// The width the model supplies for an architecture.
    ///
    /// Every target the model currently knows is a 64-bit machine.  An
    /// architecture outside that set is refused by name rather than assumed
    /// 64-bit.
    pub fn for_arch(arch: &str) -> Result<LiteralWordWidth, LiteralWordRefusal> {
        match arch {
            "x86" | "arm" => Ok(LiteralWordWidth::W64),
            other => Err(LiteralWordRefusal::UnknownWidth(other.to_string())),
        }
    }

    /// The bit count.
    pub fn bits(self) -> u32 {
        self.bits
    }

    /// The `DIMINDEX_*` lemma that reduces `dimindex(:w)` for this width.
    pub fn dimindex_lemma(self) -> Result<&'static str, LiteralWordRefusal> {
        match self.bits {
            8 => Ok("DIMINDEX_8"),
            16 => Ok("DIMINDEX_16"),
            32 => Ok("DIMINDEX_32"),
            64 => Ok("DIMINDEX_64"),
            other => Err(LiteralWordRefusal::UnknownWidth(other.to_string())),
        }
    }
}

impl fmt::Display for LiteralWordWidth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "int{}", self.bits)
    }
}

/// Why the literal-word pass refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiteralWordRefusal {
    /// The width is not one the model supports.
    UnknownWidth(String),
    /// A term annotation names a different width from the caller's.
    WidthMismatch { found: u32, expected: u32 },
    /// A `val (word ...)` form was not a numeral after a complete parse.
    MalformedLiteral(String),
}

impl fmt::Display for LiteralWordRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LiteralWordRefusal::UnknownWidth(width) => {
                write!(f, "the literal-word pass has no width for `{width}`")
            }
            LiteralWordRefusal::WidthMismatch { found, expected } => write!(
                f,
                "the term annotates int{found} but the pass was given int{expected}"
            ),
            LiteralWordRefusal::MalformedLiteral(text) => {
                write!(f, "the literal word `{text}` is not a numeral")
            }
        }
    }
}

impl std::error::Error for LiteralWordRefusal {}

/// The tactic fragment that normalises literal words of `width`.
///
/// `VAL_WORD` is `val (word n) = n MOD 2 EXP dimindex(:N)`; the `DIMINDEX_*`
/// lemma pins `N` to the caller's width, so the rewrite yields `n MOD 2^w`.
/// Exactly one rewrite is run, for the whole goal.
pub fn normalisation_tactic(width: LiteralWordWidth) -> Result<String, LiteralWordRefusal> {
    let lemma = width.dimindex_lemma()?;
    Ok(format!("REWRITE_TAC[VAL_WORD; {lemma}]"))
}

/// Rewrite every `val (word <numeral>)` in `term` to `<numeral> MOD 2^w`.
///
/// Only a numeral after `word` is rewritten; `val (word i)` (a variable) is left
/// untouched, because the rewrite `val (word i) = i MOD 2^w` requires the bound
/// `i < 2^w`, which is not part of this pass.  Explicit width annotations in the
/// term are checked against `width`; an annotation the model does not support is
/// a refusal.  The replacement is the *unreduced* residue `<numeral> MOD 2^w`,
/// so a huge numeral is handled exactly and the following arithmetic closer (or
/// `ARITH_TAC`) performs the reduction.
pub fn normalise_literal_words(
    term: &str,
    width: LiteralWordWidth,
) -> Result<String, LiteralWordRefusal> {
    check_annotations(term, width)?;
    let mut out = String::with_capacity(term.len());
    let mut index = 0usize;
    while index < term.len() {
        if token_starts_at(term, index, "val") {
            if let Some((end, replacement)) = literal_val_word(term, index + 3, width)? {
                out.push_str(&replacement);
                index = end;
                continue;
            }
        }
        let ch = term[index..]
            .chars()
            .next()
            .expect("index is a char boundary");
        out.push(ch);
        index += ch.len_utf8();
    }
    Ok(out)
}

/// Whether `token` begins at `index` and is not part of a longer identifier.
fn token_starts_at(text: &str, index: usize, token: &str) -> bool {
    if !text[index..].starts_with(token) {
        return false;
    }
    if index > 0 {
        let previous = text[..index].chars().next_back().unwrap_or(' ');
        if previous.is_alphanumeric() || previous == '_' {
            return false;
        }
    }
    let after = index + token.len();
    if after < text.len() {
        let next = text[after..].chars().next().unwrap_or(' ');
        if next.is_alphanumeric() || next == '_' {
            return false;
        }
    }
    true
}

fn skip_ws(text: &str, index: usize) -> usize {
    text[index..]
        .char_indices()
        .find(|(_, ch)| !ch.is_whitespace())
        .map(|(offset, _)| index + offset)
        .unwrap_or(text.len())
}

/// Parse `( word <numeral> [ : <type> ] )` starting after `val`.
///
/// Returns the index after the closing `)` and the normalised replacement.
fn literal_val_word(
    text: &str,
    start: usize,
    width: LiteralWordWidth,
) -> Result<Option<(usize, String)>, LiteralWordRefusal> {
    let mut index = skip_ws(text, start);
    if !text[index..].starts_with('(') {
        return Ok(None);
    }
    index = skip_ws(text, index + 1);
    if !token_starts_at(text, index, "word") {
        return Ok(None);
    }
    index = skip_ws(text, index + "word".len());
    let (numeral, after_numeral, is_numeral) = parse_numeral(text, index);
    if !is_numeral {
        // `val (word i)` and friends: leave the variable form alone.
        return Ok(None);
    }
    index = skip_ws(text, after_numeral);
    if text[index..].starts_with(':') {
        let type_start = skip_ws(text, index + 1);
        let (type_end, ty) = take_identifier(text, type_start);
        let declared = LiteralWordWidth::from_type_name(ty)?;
        if declared.bits != width.bits {
            return Err(LiteralWordRefusal::WidthMismatch {
                found: declared.bits,
                expected: width.bits,
            });
        }
        index = skip_ws(text, type_end);
    }
    if !text[index..].starts_with(')') {
        return Ok(None);
    }
    let replacement = format!("{numeral} MOD 2 EXP {}", width.bits);
    Ok(Some((index + 1, replacement)))
}

fn take_identifier(text: &str, start: usize) -> (usize, &str) {
    let end = text[start..]
        .char_indices()
        .find(|(_, ch)| !ch.is_alphanumeric() && *ch != '_')
        .map(|(offset, _)| start + offset)
        .unwrap_or(text.len());
    (end, &text[start..end])
}

/// Parse a decimal or hexadecimal numeral at `index`.
fn parse_numeral(text: &str, start: usize) -> (String, usize, bool) {
    if let Some(rest) = text[start..].strip_prefix("0x") {
        let digits: String = rest
            .chars()
            .take_while(|ch| ch.is_ascii_hexdigit())
            .collect();
        if digits.is_empty() {
            return (String::new(), start, false);
        }
        let end = start + 2 + digits.len();
        return (format!("0x{digits}"), end, true);
    }
    let digits: String = text[start..]
        .chars()
        .take_while(|ch| ch.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        return (String::new(), start, false);
    }
    let end = start + digits.len();
    (digits, end, true)
}

/// Check every explicit word annotation in the term.
///
/// A term that mentions `:int32` while the caller supplies 64 bits is not one
/// the pass can normalise consistently, so it is a refusal.
fn check_annotations(term: &str, width: LiteralWordWidth) -> Result<(), LiteralWordRefusal> {
    let bytes = term.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b':' {
            let type_start = skip_ws(term, index + 1);
            let (type_end, ty) = take_identifier(term, type_start);
            let looks_like_word = ty.starts_with("int") || ty.starts_with("word");
            if looks_like_word {
                let declared = LiteralWordWidth::from_type_name(ty)?;
                if declared.bits != width.bits {
                    return Err(LiteralWordRefusal::WidthMismatch {
                        found: declared.bits,
                        expected: width.bits,
                    });
                }
                index = type_end;
                continue;
            }
        }
        index += 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_literal_zero_normalises_to_its_residue() {
        let term = "l0 + 2 EXP 64 * h0 + 2 EXP (2 * 64) * val (word 0) = 2 EXP 64 * h0 + l0";
        let normalised = normalise_literal_words(term, LiteralWordWidth::W64).unwrap();
        assert!(
            normalised.contains("0 MOD 2 EXP 64"),
            "the residue is explicit: {normalised}"
        );
        assert!(
            !normalised.contains("val (word 0)"),
            "the literal form is gone: {normalised}"
        );
    }

    #[test]
    fn a_nonzero_literal_keeps_its_numeral() {
        let normalised =
            normalise_literal_words("val (word 5):int64", LiteralWordWidth::W64).unwrap();
        assert_eq!(normalised, "5 MOD 2 EXP 64:int64");
    }

    #[test]
    fn a_variable_word_is_left_alone() {
        let term = "val (word i) = i";
        let normalised = normalise_literal_words(term, LiteralWordWidth::W64).unwrap();
        assert_eq!(normalised, term);
    }

    #[test]
    fn a_hex_literal_is_normalised() {
        let normalised = normalise_literal_words("val (word 0x10)", LiteralWordWidth::W64).unwrap();
        assert_eq!(normalised, "0x10 MOD 2 EXP 64");
    }

    #[test]
    fn an_unknown_architecture_is_refused_by_name() {
        let refusal = LiteralWordWidth::for_arch("mips").unwrap_err();
        assert_eq!(
            refusal,
            LiteralWordRefusal::UnknownWidth("mips".to_string())
        );
    }

    #[test]
    fn an_unsupported_width_is_refused_by_name() {
        let refusal = LiteralWordWidth::from_bits(128).unwrap_err();
        assert_eq!(refusal, LiteralWordRefusal::UnknownWidth("128".to_string()));
    }

    #[test]
    fn a_mismatched_annotation_is_refused() {
        let refusal =
            normalise_literal_words("val (word 0):int32", LiteralWordWidth::W64).unwrap_err();
        assert_eq!(
            refusal,
            LiteralWordRefusal::WidthMismatch {
                found: 32,
                expected: 64
            }
        );
    }

    #[test]
    fn the_tactic_pins_the_width() {
        assert_eq!(
            normalisation_tactic(LiteralWordWidth::W64).unwrap(),
            "REWRITE_TAC[VAL_WORD; DIMINDEX_64]"
        );
        assert_eq!(
            normalisation_tactic(LiteralWordWidth::W32).unwrap(),
            "REWRITE_TAC[VAL_WORD; DIMINDEX_32]"
        );
    }

    #[test]
    fn the_architecture_width_is_checked() {
        assert_eq!(
            LiteralWordWidth::for_arch("x86").unwrap(),
            LiteralWordWidth::W64
        );
        assert_eq!(
            LiteralWordWidth::for_arch("arm").unwrap(),
            LiteralWordWidth::W64
        );
    }
}
