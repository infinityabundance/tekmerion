//! The in-answer `madd` lemma library, generated from the canonical scripts.
//!
//! The lemmas are authored once, as committed HOL scripts:
//!
//!  * `tools/mul_forms_check.ml` -- the pure `num` algebra (`lowdigits` is
//!    re-declared there for the plain stamped image; it is *not* selected into
//!    the answer, whose prelude already binds it);
//!  * `tools/madd_prelude_check.ml` -- the word/memory lemmas (`SUM_RECOVER`,
//!    `SUBBLOCK_*`) that need the benchmark prelude and therefore cannot run
//!    against the plain stamped image.
//!
//! An `x86state` answer additionally carries
//! `tools/madd_bridge_x86_check.ml`: the general `c4` overflow channel with its
//! range lemmas and the `bigdigit` -> `val` bridge (T11.66.9).  That script is
//! monomorphic in the state, so it is appended only to the x86 library and the
//! ARM answer stays byte-identical.
//!
//! This module holds no second copy of the proof text (T11.30.5).  It parses the
//! scripts into numbered blocks, computes the dependency closure of an explicit
//! root set, and concatenates the selected blocks in source order.  The result
//! is a pure function of the script bytes, so inlining is byte-stable and cannot
//! drift from the scripts.
//!
//! Every lemma the emitted `madd` answer cites is a root: the exit stitch names
//! `REINDEX`, `DIAG_TRUNC`, `BRIDGE_POS`, `CONJ1`, `PROD_BOUND`, `TRUNCEQ`,
//! `BIGPROD`, `EXIT_CARRY_S`, `SUM_RECOVER` and the `SUBBLOCK_*` non-overlap
//! transfer, and the invariant carries `ACC_BOUND_3WORD`/`CARRY_TERM`.  The
//! closure adds their proofs' dependencies (`LEVELF`, `LEVEL2G`, `PROD2`,
//! `TRUNCCONG` and its helpers, `CARRY`/`CARRY_LAST`/`EXIT_CARRY`,
//! `EXP2_LE`, `CONTAINED_SELF`).

use std::fs;
use std::path::Path;

/// The canonical pure-`num` script.
pub const MADD_CORE_SCRIPT: &str = "tools/mul_forms_check.ml";
/// The canonical word/memory script (requires the benchmark prelude).
pub const MADD_PRELUDE_SCRIPT: &str = "tools/madd_prelude_check.ml";
/// The x86-state mirror of [`MADD_PRELUDE_SCRIPT`] (XCII.339): byte-identical
/// except that the five state-binding lemmas bind `x86state`.  Selected for an
/// answer over `x86state` so the ARM answer keeps the original script and stays
/// byte-identical.
pub const MADD_PRELUDE_X86_SCRIPT: &str = "tools/madd_prelude_x86_check.ml";
/// The x86-state overflow channel and `bigdigit` -> `val` bridge (T11.66.9).
/// General lemmas, appended only to an `x86state` answer: the bridge lemmas are
/// monomorphic in the state because `read`/`memory` are, and the ARM answer
/// keeps its script and bytes.  See the file header and
/// `research/receipts/xcii418-shared-bridges.md`.
pub const MADD_BRIDGE_X86_SCRIPT: &str = "tools/madd_bridge_x86_check.ml";

/// The lemmas the emitted `madd` answer directly cites.  The rest of the
/// library is selected as their transitive dependency closure.
pub const MADD_ROOTS: &[&str] = &[
    "REINDEX",
    "TRUNCEQ",
    "DIAG_TRUNC",
    "BIGPROD",
    "BRIDGE_POS",
    "CONJ1",
    "PROD_BOUND",
    "EXIT_CARRY_S",
    "CARRY_TERM",
    "ACC_BOUND_3WORD",
    "SUM_RECOVER",
    "SUBBLOCK_CONTAINED",
    "SUBBLOCK_NONOVERLAPPING",
    // T11.30.6-T11.30.10: the four inner obligations as general mechanisms.
    "COND_SUB_MINMAX",
    "WORD_SUB_WORD",
    "NSUM_APPEND_ONE",
    "NESTED_CONSERVATION",
    "CONSERV_ZERO",
    "REGION_SUBBLOCK_CONTAINED",
    // T11.34.3: the machine-semantic `subs`/`b.ls` bridge.  The decoded inner
    // initial and back-edge branches decide `CF`/`ZF` from the register
    // operands; these lemmas relate the machine flags to the word comparison
    // the decoded counters carry.  Selected so the bridge is available to the
    // answer (the application is a separate step).
    "SUBS_LS_BRIDGE",
    "SUBS_LS_STATE",
    "SUBS_WRAP_NOT_NATURAL",
    // T11.34.1: the reusable memory-update rule.  The exit store rewrites one
    // destination limb; this lemma carries the pre-store decomposition
    // `Z = B^i*z_i + R` across the store to `Z' = B^i*znew + R`, which is what
    // the `NESTED_CONSERVATION` step consumes.
    "BIGNUM_FROM_MEMORY_UPDATE_64",
    // T11.34.1 (XCII.171): the two facts the update rule needs on `madd`.  The
    // within-array pointwise non-overlap follows from `8 * p < 2 EXP 64` (the
    // destination array fits without wrapping); the whole-array store frame is
    // the update rule in `read (bytes(base,8*p))` form.  `WITHIN_ARRAY_POINTWISE`
    // pulls in `WITHIN_ARRAY_NONOVERLAPPING`, and the frame pulls in
    // `BIGNUM_FROM_MEMORY_UPDATE_64` (receipt xcii171-store-frame.md).
    "WITHIN_ARRAY_POINTWISE",
    "BIGNUM_FROM_MEMORY_UPDATE_BYTES_64",
    // T11.37.1-T11.37.2 (XCII.173): the pointwise destination frame.  From the
    // stored limb at the new state and the pointwise preservation of every
    // other limb it decomposes the array sum without unfolding `MAYCHANGE`.
    // It is the smaller alternative to the whole-array store frame.
    "BIGNUM_FROM_MEMORY_POINTWISE_FRAME",
];

/// One `let <id> = prove ... ;;` block, verbatim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LemmaBlock {
    pub id: String,
    pub text: String,
}

/// Recognise the start of a `let <ID> = prove` definition.
fn lemma_start(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("let ")?;
    let (id, body) = rest.split_once(' ')?;
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
    {
        return None;
    }
    let body = body.trim_start();
    if body.starts_with("= prove") || body.starts_with("=prove") {
        Some(id)
    } else {
        None
    }
}

/// Recognise the start of a `let <id> = new_definition` binding.  Definitions
/// may use a lowercase name (`c4`), unlike the uppercase `prove` lemmas.
fn definition_start(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("let ")?;
    let (id, body) = rest.split_once(' ')?;
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return None;
    }
    let body = body.trim_start();
    if body.starts_with("= new_definition") || body.starts_with("=new_definition") {
        Some(id)
    } else {
        None
    }
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Whether `text` mentions `id` as a whole identifier (so `CARRY` does not match
/// inside `CARRY_TERM`).
fn mentions(text: &str, id: &str) -> bool {
    let bytes = text.as_bytes();
    let mut start = 0;
    while let Some(offset) = text[start..].find(id) {
        let at = start + offset;
        let end = at + id.len();
        let before_ok = at == 0 || !is_ident_byte(bytes[at - 1]);
        let after_ok = end >= bytes.len() || !is_ident_byte(bytes[end]);
        if before_ok && after_ok {
            return true;
        }
        start = end;
    }
    false
}

/// Parse the committed `let <ID> = prove ... ;;` blocks of one script, in file
/// order.  Non-proof bindings (`lowdigits`, the report machinery) are ignored.
pub fn parse_blocks(script: &str) -> Vec<LemmaBlock> {
    parse_blocks_where(script, false)
}

/// Parse both `prove` lemmas and `new_definition` bindings.  Used only for the
/// bridge script, whose `c4` definition must travel with its lemmas; the core
/// script's `lowdigits` definition is deliberately *not* selected by
/// [`parse_blocks`].
pub fn parse_blocks_with_definitions(script: &str) -> Vec<LemmaBlock> {
    parse_blocks_where(script, true)
}

fn parse_blocks_where(script: &str, allow_definitions: bool) -> Vec<LemmaBlock> {
    let lines: Vec<&str> = script.lines().collect();
    let mut blocks = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let start = lemma_start(lines[index]).or_else(|| {
            if allow_definitions {
                definition_start(lines[index])
            } else {
                None
            }
        });
        let Some(id) = start else {
            index += 1;
            continue;
        };
        let mut end = index;
        while end < lines.len() && !lines[end].trim_end().ends_with(";;") {
            end += 1;
        }
        let end = end.min(lines.len().saturating_sub(1));
        blocks.push(LemmaBlock {
            id: id.to_string(),
            text: lines[index..=end].join("\n"),
        });
        index = end + 1;
    }
    blocks
}

/// Generate the inlined library from the script texts: parse every block,
/// require unique ids, expand the closure of [`MADD_ROOTS`], and emit the
/// selected blocks in source order with a blank line between them.
pub fn madd_library_from_sources(sources: &[&str]) -> Result<String, String> {
    let mut blocks: Vec<LemmaBlock> = Vec::new();
    for source in sources {
        blocks.extend(parse_blocks(source));
    }
    for (position, block) in blocks.iter().enumerate() {
        if let Some(earlier) = blocks[..position].iter().find(|b| b.id == block.id) {
            return Err(format!(
                "lemma {} is defined twice (second definition differs: {})",
                block.id,
                earlier.text != block.text
            ));
        }
    }
    let ids: Vec<&str> = blocks.iter().map(|b| b.id.as_str()).collect();
    let mut selected: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut pending: Vec<String> = MADD_ROOTS.iter().map(|id| (*id).to_string()).collect();
    while let Some(id) = pending.pop() {
        if !selected.insert(id.clone()) {
            continue;
        }
        let block = blocks
            .iter()
            .find(|b| b.id == id)
            .ok_or_else(|| format!("required lemma {id} is absent from the canonical scripts"))?;
        for candidate in &ids {
            if *candidate != id && mentions(&block.text, candidate) {
                pending.push((*candidate).to_string());
            }
        }
    }
    let mut out = String::new();
    for block in &blocks {
        if selected.contains(&block.id) {
            out.push_str(&block.text);
            out.push_str("\n\n");
        }
    }
    Ok(out.trim_end().to_string() + "\n")
}

/// Read the canonical scripts from `repo` and generate the inlined library over
/// the given `state_type`.  `"x86state"` selects [`MADD_PRELUDE_X86_SCRIPT`]
/// and appends [`MADD_BRIDGE_X86_SCRIPT`]; every other value selects
/// [`MADD_PRELUDE_SCRIPT`], so the ARM answer is unchanged.  The prelude
/// scripts are mutually exclusive: only one is ever spliced, so their shared
/// lemma ids cannot collide.
pub fn madd_library_from_repo_for_state(repo: &Path, state_type: &str) -> Result<String, String> {
    let prelude = if state_type == "x86state" {
        MADD_PRELUDE_X86_SCRIPT
    } else {
        MADD_PRELUDE_SCRIPT
    };
    let mut sources = Vec::new();
    for rel in [MADD_CORE_SCRIPT, prelude] {
        let path = repo.join(rel);
        sources.push(fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?);
    }
    let refs: Vec<&str> = sources.iter().map(String::as_str).collect();
    let mut generated = madd_library_from_sources(&refs)?;
    // T11.66.9: the x86 answer also carries the `c4` overflow channel and the
    // `bigdigit` -> `val` bridge.  They are general lemmas (no routine branch),
    // but monomorphic in the state, so they are appended only to an `x86state`
    // answer; the ARM library and answer are unchanged.
    if state_type == "x86state" {
        let path = repo.join(MADD_BRIDGE_X86_SCRIPT);
        let src = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let blocks = parse_blocks_with_definitions(&src);
        if blocks.is_empty() {
            return Err(format!(
                "{MADD_BRIDGE_X86_SCRIPT} contains no bridge lemmas"
            ));
        }
        let already: std::collections::BTreeSet<String> = parse_blocks(&generated)
            .into_iter()
            .map(|block| block.id)
            .collect();
        let mut bridge = String::new();
        for block in &blocks {
            if already.contains(&block.id) {
                return Err(format!(
                    "bridge lemma {} collides with the core library",
                    block.id
                ));
            }
            bridge.push_str(&block.text);
            bridge.push_str("\n\n");
        }
        generated = format!("{}\n{}", generated.trim_end(), bridge.trim_end());
        generated.push('\n');
    }
    Ok(generated)
}

/// The architecture-neutral default: the ARM/`armstate` library.  Callers that
/// know the answer's state type use [`madd_library_from_repo_for_state`].
pub fn madd_library_from_repo(repo: &Path) -> Result<String, String> {
    madd_library_from_repo_for_state(repo, "armstate")
}
