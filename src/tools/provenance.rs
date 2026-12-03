//! Token-level provenance comparison (XCII.37).
//!
//! `tests/provenance_span.rs` classifies an answer by the longest common run of
//! *source lines* with the task's own upstream proof. Line layout is not a
//! proof-theoretic quantity, so that detector can be evaded by regrouping the
//! same tactic tokens onto different lines (XCII.36 did exactly this for the
//! six `optneg` closes). This module compares **tokens** instead:
//!
//! 1. take the applied tactic body (from the final `(fun g ->`);
//! 2. remove HOL comments (`(* … *)`, nested, string literals preserved);
//! 3. split on whitespace and punctuation into alphanumeric/underscore tokens;
//! 4. measure the longest common contiguous run of tokens with the upstream
//!    proof, and the fraction of the answer's body tokens that run covers.
//!
//! Because the token stream is invariant under whitespace and punctuation, two
//! different line layouts of the same tactic produce the identical measurement.
//! Regrouping can no longer change a classification.
//!
//! **Not on the native verdict path.** This is an audit instrument.

/// Strip HOL comments while preserving string literals.
///
/// Comments are `(* … *)` and may nest. A comment inside a string literal is
/// text, not a comment, so string state is tracked. The removed span is
/// replaced by a single space so that adjacent tokens do not fuse.
pub fn strip_comments(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    let mut depth = 0usize;
    let mut in_string = false;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if depth > 0 {
            if c == '(' && next == Some('*') {
                depth += 1;
                i += 2;
            } else if c == '*' && next == Some(')') {
                depth -= 1;
                i += 2;
                if depth == 0 {
                    out.push(' ');
                }
            } else {
                i += 1;
            }
        } else if in_string {
            out.push(c);
            if c == '\\' {
                if let Some(n) = next {
                    out.push(n);
                }
                i += 2;
            } else {
                if c == '"' {
                    in_string = false;
                }
                i += 1;
            }
        } else if c == '(' && next == Some('*') {
            depth = 1;
            i += 2;
        } else if c == '"' {
            in_string = true;
            out.push(c);
            i += 1;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// Split into tokens: maximal runs of alphanumeric characters, `_` and `'`.
/// Whitespace and every other punctuation character are delimiters and carry
/// no token identity, which makes the stream layout-invariant.
pub fn tokenize(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    for c in text.chars() {
        if c.is_alphanumeric() || c == '_' || c == '\'' {
            current.push(c);
        } else if !current.is_empty() {
            tokens.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

/// The applied proof body: everything from the final `(fun g ->`.
pub fn applied_body(text: &str) -> &str {
    if let Some(at) = text.rfind("(fun g ->") {
        return &text[at..];
    }
    if let Some(at) = text.rfind("fun g ->") {
        return &text[at..];
    }
    text
}

/// Index of the `)` matching the `(` at `open` (skipping string literals).
fn matching_paren(text: &str, open: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    if bytes.get(open) != Some(&b'(') {
        return None;
    }
    let mut depth = 0i32;
    let mut i = open;
    let mut in_string = false;
    while i < bytes.len() {
        let c = bytes[i];
        if in_string {
            if c == b'\\' {
                i += 2;
                continue;
            }
            if c == b'"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        match c {
            b'"' => {
                in_string = true;
                i += 1;
            }
            b'(' => {
                depth += 1;
                i += 1;
            }
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    None
}

/// The applied **tactic** text (comments removed).
///
/// Emitted answers wrap the tactic in `try ( <tactic> ) g with e -> …`; the
/// wrapper is OCaml plumbing, not proof text, and counting it would dilute the
/// coverage of short proofs. When the input is a wrapped answer, the inner
/// tactic is returned; an upstream proof file (no `(fun g ->`) is returned
/// whole, and the comparison naturally finds the tactic span inside it.
pub fn applied_tactic(text: &str) -> String {
    // Locate the body *before* stripping comments: the answer file inlines a
    // large library preamble whose string/comment lexing must not be allowed to
    // swallow the marker.
    let body_raw = applied_body(text);
    let wrapped = body_raw.contains("(fun g ->") || body_raw.contains("fun g ->");
    let body = strip_comments(body_raw);
    let body = body.as_str();
    if !wrapped {
        return body.to_string();
    }
    if let Some(tpos) = body.find("try") {
        let after_try = tpos + "try".len();
        let rest = &body[after_try..];
        if let Some(lp_rel) = rest.find('(') {
            if rest[..lp_rel].trim().is_empty() {
                let open = after_try + lp_rel;
                if let Some(close) = matching_paren(body, open) {
                    if body[close + 1..].trim_start().starts_with('g') {
                        return body[open + 1..close].to_string();
                    }
                }
            }
        }
    }
    body.to_string()
}

/// The applied body's tokens, comments removed. For a wrapped answer this is
/// the inner tactic's tokens, not the `try … with` wrapper.
pub fn body_tokens(text: &str) -> Vec<String> {
    tokenize(&applied_tactic(text))
}

/// Longest common contiguous run of two token sequences (longest common
/// substring), with O(min(|a|,|b|)) memory.
pub fn longest_common_token_run(a: &[String], b: &[String]) -> usize {
    if a.is_empty() || b.is_empty() {
        return 0;
    }
    // Keep the shorter sequence on the inner axis for memory.
    let (left, right) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let mut previous = vec![0usize; right.len() + 1];
    let mut best = 0;
    for l in left {
        let mut current = vec![0usize; right.len() + 1];
        for (at, r) in right.iter().enumerate() {
            if l == r {
                let run = previous[at] + 1;
                current[at + 1] = run;
                if run > best {
                    best = run;
                }
            }
        }
        previous = current;
    }
    best
}

/// Longest common **subsequence** of two token sequences. This is the
/// ordered-token overlap; unlike the contiguous run it is not broken by a
/// single renamed variable or a swapped equivalent tactic. O(min(|a|,|b|))
/// memory.
pub fn longest_common_subsequence(a: &[String], b: &[String]) -> usize {
    if a.is_empty() || b.is_empty() {
        return 0;
    }
    let (left, right) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let mut previous = vec![0usize; right.len() + 1];
    let mut current = vec![0usize; right.len() + 1];
    for l in left {
        current[0] = 0;
        for (at, r) in right.iter().enumerate() {
            current[at + 1] = if l == r {
                previous[at] + 1
            } else {
                previous[at + 1].max(current[at])
            };
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[right.len()]
}

/// One token comparison: body token count, longest common token run, and the
/// fraction of body tokens the run covers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TokenSpan {
    pub body_tokens: usize,
    pub token_run: usize,
}

impl TokenSpan {
    pub fn coverage(&self) -> f64 {
        if self.body_tokens == 0 {
            0.0
        } else {
            self.token_run as f64 / self.body_tokens as f64
        }
    }
}

/// Measure an answer against the upstream proof of the same routine.
pub fn token_span(answer: &str, upstream: &str) -> TokenSpan {
    let body = body_tokens(answer);
    let other = body_tokens(upstream);
    TokenSpan {
        body_tokens: body.len(),
        token_run: longest_common_token_run(&body, &other),
    }
}

/// One ordered-token comparison: body token count and the longest common
/// subsequence with the upstream proof.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TokenOverlap {
    pub body_tokens: usize,
    pub token_lcs: usize,
}

impl TokenOverlap {
    pub fn coverage(&self) -> f64 {
        if self.body_tokens == 0 {
            0.0
        } else {
            self.token_lcs as f64 / self.body_tokens as f64
        }
    }
}

/// Measure the ordered-token overlap of an answer with the upstream proof.
pub fn token_overlap(answer: &str, upstream: &str) -> TokenOverlap {
    let body = body_tokens(answer);
    let other = body_tokens(upstream);
    TokenOverlap {
        body_tokens: body.len(),
        token_lcs: longest_common_subsequence(&body, &other),
    }
}

/// Ordered-token coverage at or above this value is `ported` (XCII.37).
///
/// Calibration: the 27 pre-existing ports and the six XCII.36 `optneg` ports
/// have `lcs_coverage` in 0.9923..=1.0; the known independent
/// `arm.bignum_sqr_4_8` has 0.8752. The contiguous-run coverage does **not**
/// separate those clusters (a single renamed variable collapses it), so the
/// classifier uses the ordered-token coverage; both are recorded.
pub const PORTED_MIN_LCS_COVERAGE: f64 = 0.99;

/// Below this ordered-token coverage an answer is `structural`.
pub const STRUCTURAL_MAX_LCS_COVERAGE: f64 = 0.88;

/// The token-level provenance class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenProvenance {
    Structural,
    Ported,
    Mixed,
}

impl TokenProvenance {
    pub fn as_str(self) -> &'static str {
        match self {
            TokenProvenance::Structural => "structural",
            TokenProvenance::Ported => "ported",
            TokenProvenance::Mixed => "mixed",
        }
    }
}

/// Classify from the ordered-token coverage. Values between the two bounds are
/// ambiguous and are reported as `mixed`, never forced into a class.
pub fn classify_coverage(lcs_coverage: f64) -> TokenProvenance {
    if lcs_coverage >= PORTED_MIN_LCS_COVERAGE {
        TokenProvenance::Ported
    } else if lcs_coverage < STRUCTURAL_MAX_LCS_COVERAGE {
        TokenProvenance::Structural
    } else {
        TokenProvenance::Mixed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_line_layouts_of_the_same_tokens_measure_identically() {
        let upstream = "MAP_EVERY X_GEN_TAC [`z:int64`; `x:int64`] THEN\n\
                        REWRITE_TAC[C_ARGUMENTS; SOME_FLAGS] THEN\n\
                        DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN\n\
                        ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[]";
        // Same token stream, regrouped onto a different number of lines and
        // with different punctuation spacing.
        let answer_a = format!("(fun g ->\n  try\n    ({upstream}) g\n  with e ->\n    raise e)");
        // Same tactic token stream, regrouped onto a different number of lines
        // and with different punctuation spacing, inside a differently laid out
        // wrapper.
        let answer_b = "(fun g -> try (MAP_EVERY   X_GEN_TAC [ `z:int64` ; `x:int64` ]\n\n\
             THEN REWRITE_TAC [ C_ARGUMENTS ; SOME_FLAGS ] THEN DISCH_THEN \
             ( REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC )\n\
             THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC [ ] ) g\n\
             with e -> Printf.printf \"boom\"; raise e)"
            .to_string();
        // Sanity: the token streams really are identical.
        assert_eq!(body_tokens(&answer_a), body_tokens(&answer_b));
        let a = token_span(&answer_a, upstream);
        let b = token_span(&answer_b, upstream);
        assert_eq!(a, b, "layout changed the measurement: {a:?} vs {b:?}");
        // The `try ( … ) g with …` wrapper is plumbing, not proof text, so the
        // whole upstream tactic is one common run of the whole body.
        assert_eq!(a.token_run, a.body_tokens, "the tactic is a common run");
    }

    #[test]
    fn the_try_wrapper_is_not_counted_as_proof_text() {
        let tactic = "MAP_EVERY X_GEN_TAC [`z:int64`] THEN REWRITE_TAC[C_ARGUMENTS]";
        let wrapped = format!(
            "(fun g ->\n  try\n    ({tactic}) g\n  with e ->\n    \
             Printf.printf \"ANSWER_EXCEPTION: %s\\n%!\" (Printexc.to_string e);\n    \
             raise e)\n)"
        );
        assert_eq!(body_tokens(&wrapped), tokenize(tactic));
        assert!(!body_tokens(&wrapped).iter().any(|t| t == "try"));
        assert!(!body_tokens(&wrapped).iter().any(|t| t == "ANSWER_EXCEPTION"));
    }

    #[test]
    fn comments_do_not_contribute_tokens() {
        let with = "(fun g -> SPLIT_TAC (* a comment (* nested *) here *) THEN REWRITE_TAC[]) g";
        let without = "(fun g -> SPLIT_TAC THEN REWRITE_TAC[]) g";
        assert_eq!(body_tokens(with), body_tokens(without));
    }

    #[test]
    fn a_string_literal_comment_marker_is_not_a_comment() {
        let text = "(fun g -> REWRITE_TAC[\"(* not a comment *)\"]) g";
        let tokens = body_tokens(text);
        assert!(tokens.iter().any(|t| t == "not"), "string token lost: {tokens:?}");
        assert!(tokens.iter().any(|t| t == "comment"), "string token lost: {tokens:?}");
    }

    #[test]
    fn the_classifier_uses_the_measured_anchor_bounds() {
        assert_eq!(classify_coverage(1.0), TokenProvenance::Ported);
        assert_eq!(classify_coverage(0.9923), TokenProvenance::Ported);
        assert_eq!(classify_coverage(0.99), TokenProvenance::Ported);
        assert_eq!(classify_coverage(0.9899), TokenProvenance::Mixed);
        assert_eq!(classify_coverage(0.88), TokenProvenance::Mixed);
        assert_eq!(classify_coverage(0.8752), TokenProvenance::Structural);
        assert_eq!(classify_coverage(0.0), TokenProvenance::Structural);
    }
}
