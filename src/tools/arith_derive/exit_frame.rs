//! T11.71.3b -- arm the decoded exit: the registers and memory words the exit
//! sequence leaves unchanged, and the product bridge from the decoded multiply.
//!
//! The transport lemma [`super::PASS_TRANSPORT_LEMMA`] consumes the exit's own
//! effects: the read-modify-write store carry (`Zi + a13 = znew + B*d1`), the
//! two `adc` shift carries, and the fact that every *other* register and memory
//! word is untouched.  Those are properties of the decoded exit step set, so
//! they are derived here from [`crate::tools::derive::instruction_effects`],
//! never from a register list, a mnemonic list or a routine name.
//!
//! The second piece is the product bridge: the decoded multiplying instruction
//! writes two result words (`RAX`/`RDX` for the x86 one-operand `mul`).  The
//! invariant names the accumulated window `sum_s4/sum_s5/sum_s6`; the bridge is
//! the checked equality `lo + B*hi = x*y` that connects the decoded pair to the
//! contribution the recurrence adds.  [`PRODUCT_BRIDGE_LEMMA`] is proved once in
//! the kernel (`hyps=0`, mask `[1;2;3]`) and [`product_bridge_prelude`] renders
//! it with its report line.
//!
//! Both derivations are architecture-agnostic in shape: the architecture only
//! selects the effect decoder, and an unsupported instruction is a named
//! refusal rather than an empty write set.

use super::positional::BodyDecomposition;
use super::RegisterRole;
use crate::tools::derive::{self, Step};
use std::collections::BTreeSet;

/// The decoded exit frame: which registers the exit writes, which it reads but
/// leaves unchanged, and the single destination store it folds in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExitFrame {
    /// The registers the exit sequence writes, canonical lower-case, sorted.
    pub written: Vec<String>,
    /// The registers the exit sequence reads but never writes, canonical
    /// lower-case, sorted.  These are the register stability facts.
    pub stable: Vec<String>,
    /// Whether the exit writes memory at all.
    pub writes_memory: bool,
    /// The read-modify-write destination store, when the exit has exactly one.
    pub store: Option<ExitStore>,
    /// Decoded index (0-based into `steps`) of the store, if any.
    pub store_index: Option<usize>,
    /// Decoded indices (0-based into `steps`) of the zero-`adc` shifts that
    /// follow the store, in execution order.
    pub shift_indices: Vec<usize>,
}

/// The decoded destination store of the exit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExitStore {
    /// The decoded memory operand text (`(rsi)`).
    pub address: String,
    /// The value register, canonical lower-case (`r13`).
    pub value: String,
}

impl ExitFrame {
    /// Whether the exit leaves `token` unchanged.  `token` is a canonical
    /// lower-case register spelling.
    pub fn is_unchanged(&self, token: &str) -> bool {
        !self.written.iter().any(|w| w.eq_ignore_ascii_case(token))
    }

    /// Render the stability facts the transport consumes: for every register in
    /// `registers` (HOL spellings, e.g. `R10`) that the exit does not write,
    /// `read REG <post> = read REG <pre>`.
    ///
    /// This is a decoded renderer, not a fixed list: the caller passes the
    /// registers the invariant mentions and the write set decides which facts
    /// survive.
    pub fn stability_facts(&self, registers: &[String], pre: &str, post: &str) -> Vec<String> {
        let mut out: Vec<String> = registers
            .iter()
            .filter(|register| {
                let token = register.trim().trim_start_matches('%').to_ascii_lowercase();
                self.is_unchanged(&token)
            })
            .map(|register| format!("read {register} {post} = read {register} {pre}"))
            .collect();
        out.sort();
        out.dedup();
        out
    }
}

/// Why the exit frame could not be derived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExitFrameRefusal {
    /// The decoded epilogue range is empty.
    NoExitRange,
    /// An instruction in the exit could not be classified.
    UnsupportedWrite(String),
}

impl std::fmt::Display for ExitFrameRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExitFrameRefusal::NoExitRange => write!(f, "the decoded exit range is empty"),
            ExitFrameRefusal::UnsupportedWrite(mnemonic) => {
                write!(f, "unmodelled exit instruction: {mnemonic}")
            }
        }
    }
}

/// The decoded product: the multiplying instruction, its two result words and
/// the operand it multiplies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductBridge {
    /// The low result word, HOL spelling (`RAX`).
    pub low: String,
    /// The high result word, HOL spelling (`RDX`).
    pub high: String,
    /// The decoded operand text the multiply reads (`(%r12)`), lower-case.
    pub operand: String,
    /// Decoded index (0-based into `steps`) of the multiplying instruction.
    pub step_index: usize,
}

/// Why the product bridge could not be derived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProductRefusal {
    /// No two-output multiply was decoded in the inner body.
    NoProduct,
    /// An instruction in the inner body could not be classified.
    UnsupportedWrite(String),
}

impl std::fmt::Display for ProductRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProductRefusal::NoProduct => write!(f, "no two-word product in the inner body"),
            ProductRefusal::UnsupportedWrite(mnemonic) => {
                write!(f, "unmodelled inner instruction: {mnemonic}")
            }
        }
    }
}

/// Register tokens a text mentions, canonical lower-case.
///
/// A plain register operand is one token; a memory operand `(base,index,scale)`
/// or `[base,index,lsl #3]` mentions its base and index registers.  This is how
/// a read set is recovered from a decoded operand without a register list.
fn mentioned_registers(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for candidate in text
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|token| !token.is_empty())
    {
        let token = candidate.to_ascii_lowercase();
        if derive::is_general_register(&token) {
            out.push(token);
        }
    }
    out
}

/// The single read-modify-write destination store of the exit, if any.
///
/// The decoder emits Intel operand order (destination first); a memory
/// destination with a register source is the RMW store.  A store that names a
/// memory destination but whose source is not a register is not recognised.
fn rmw_store(step: &Step) -> Option<ExitStore> {
    if !(step.mnemonic.eq_ignore_ascii_case("add")
        || step.mnemonic.eq_ignore_ascii_case("adc")
        || step.mnemonic.eq_ignore_ascii_case("sub"))
    {
        return None;
    }
    if step.operands.len() != 2 {
        return None;
    }
    let dest = &step.operands[0];
    let src = &step.operands[1];
    if !(dest.contains('[') || dest.contains('(')) {
        return None;
    }
    let value = src.trim().trim_start_matches('%').to_ascii_lowercase();
    if !derive::is_general_register(&value) {
        return None;
    }
    Some(ExitStore {
        address: dest.trim().to_string(),
        value,
    })
}

/// Whether `step` is an `adc reg,$0` shift (a carry propagated into one word).
fn is_zero_adc(step: &Step) -> bool {
    if !step.mnemonic.eq_ignore_ascii_case("adc") || step.operands.len() != 2 {
        return false;
    }
    let src = step.operands[1].trim().trim_start_matches('$');
    src == "0" || src == "0x0"
}

/// Derive the exit frame from the decoded epilogue.
///
/// The write set is the union of the typed effects of the exit steps.  A step
/// whose effects cannot be classified is a named refusal, never an empty write
/// set.  The store and the two zero-`adc` shifts are located structurally.
pub fn derive_exit_frame(
    steps: &[Step],
    epilogue: (usize, usize),
    arch: &str,
) -> Result<ExitFrame, ExitFrameRefusal> {
    // The decoded ranges are 1-based, end-exclusive step numbers.
    let lo = epilogue.0.saturating_sub(1);
    let hi = epilogue.1.saturating_sub(1).min(steps.len());
    if lo >= hi {
        return Err(ExitFrameRefusal::NoExitRange);
    }
    let mut written: BTreeSet<String> = BTreeSet::new();
    let mut read: BTreeSet<String> = BTreeSet::new();
    let mut writes_memory = false;
    let mut store: Option<ExitStore> = None;
    let mut store_index: Option<usize> = None;
    let mut shift_indices: Vec<usize> = Vec::new();
    for (index, step) in steps.iter().enumerate().take(hi).skip(lo) {
        let effects = derive::instruction_effects(step, arch)
            .map_err(|error| ExitFrameRefusal::UnsupportedWrite(error.to_string()))?;
        for register in &effects.registers {
            written.insert(register.to_ascii_lowercase());
        }
        writes_memory |= effects.writes_memory;
        for operand in &step.operands {
            for token in mentioned_registers(operand) {
                read.insert(token);
            }
        }
        if store.is_none() {
            if let Some(found) = rmw_store(step) {
                store = Some(found);
                store_index = Some(index);
            }
        } else if is_zero_adc(step) && shift_indices.len() < 2 {
            shift_indices.push(index);
        }
    }
    let stable: Vec<String> = read.difference(&written).cloned().collect();
    // The decoded operand order is the decoder's Intel order (destination
    // first), while `instruction_effects` keys the destination off the AT&T
    // suffix; for the base-only RMW store the two disagree about *which* side
    // is the destination.  The store is classified structurally above, so a
    // single destination store means the exit writes memory regardless.
    let writes_memory = writes_memory || store.is_some();
    Ok(ExitFrame {
        written: written.into_iter().collect(),
        stable,
        writes_memory,
        store,
        store_index,
        shift_indices,
    })
}

/// Derive the product bridge from the decoded inner body.
///
/// The multiplying instruction is selected by its typed effect -- it writes two
/// general registers -- not by its mnemonic string alone: a one-operand `mul`
/// writes `RAX`/`RDX`, a two-operand `imul` writes one register and is refused
/// as a product.  The operand text is the decoded source.
pub fn derive_product_bridge(
    steps: &[Step],
    body: &BodyDecomposition,
    arch: &str,
) -> Result<ProductBridge, ProductRefusal> {
    let lo = body.inner.0.saturating_sub(1);
    let hi = body.inner.1.saturating_sub(1).min(steps.len());
    for (index, step) in steps.iter().enumerate().take(hi).skip(lo) {
        if !(step.mnemonic.eq_ignore_ascii_case("mul")
            || step.mnemonic.eq_ignore_ascii_case("imul"))
        {
            continue;
        }
        let effects = derive::instruction_effects(step, arch)
            .map_err(|error| ProductRefusal::UnsupportedWrite(error.to_string()))?;
        if effects.registers.len() != 2 {
            continue;
        }
        let operand = step
            .operands
            .first()
            .map(|operand| operand.trim().to_ascii_lowercase())
            .unwrap_or_default();
        return Ok(ProductBridge {
            low: crate::tools::emit::hol_reg(&effects.registers[0]),
            high: crate::tools::emit::hol_reg(&effects.registers[1]),
            operand,
            step_index: index,
        });
    }
    Err(ProductRefusal::NoProduct)
}

/// The product bridge: a decoded two-word product `lo + B*hi` is the operand
/// product `x*y`.  `hyps=0`, mask `[1;2;3]`.
///
/// The low word is the remainder and the high word the quotient of `x*y` by the
/// base, so the identity is `DIVISION` -- checked in the kernel, not assumed.
pub const PRODUCT_BRIDGE_LEMMA: &str = r#"let NESTED_PRODUCT_BRIDGE = prove
 (`!B lo hi x y:num.
     ~(B = 0) /\ x < B /\ y < B /\ lo = (x*y) MOD B /\ hi = (x*y) DIV B
     ==> lo + B*hi = x*y`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_REWRITE_TAC[] THEN
  MATCH_MP_TAC EQ_TRANS THEN
  EXISTS_TAC `(x*y) DIV B * B + (x*y) MOD B` THEN
  CONJ_TAC THENL
   [ REWRITE_TAC[MULT_AC; ADD_AC] ;
     MATCH_ACCEPT_TAC
       (SYM (CONJUNCT1 (MATCH_MP
         (SPECL [`x*y:num`;`B:num`] DIVISION) (ASSUME `~(B = 0)`)))) ]) in
"#;

/// Render the product-bridge lemma with its kernel report line.
pub fn product_bridge_prelude() -> String {
    format!(
        "{lemma}\
         let () = Printf.printf \"NESTED_PRODUCT_BRIDGE hyps=%d mask=[%s]\\n%!\" \
           (List.length (hyp NESTED_PRODUCT_BRIDGE)) \
           (String.concat \",\" (List.map string_of_int (stamp_of NESTED_PRODUCT_BRIDGE))) in ",
        lemma = PRODUCT_BRIDGE_LEMMA,
    )
}

/// The HOL spellings of the invariant registers the exit frame's stability
/// renderer should consider.  The word/counter/bound roles are the registers the
/// inner invariant names; pointers are separate (the exit advances one).
pub fn invariant_registers(
    registers: &std::collections::BTreeMap<String, RegisterRole>,
) -> Vec<String> {
    registers
        .values()
        .filter_map(|role| match role {
            RegisterRole::Word { register }
            | RegisterRole::Counter { register }
            | RegisterRole::Bound { register, .. } => Some(register.clone()),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(index: usize, mnemonic: &str, operands: &[&str]) -> Step {
        Step::new(
            index,
            mnemonic,
            operands.iter().map(|s| s.to_string()).collect(),
        )
    }

    /// The reference x86 inner exit, in the decoder's stripped Intel order
    /// (destination first, `%`/`$` removed): `add r13,(rsi); adc r14,0;
    /// adc r15,0; mov r13,r14; mov r14,r15; add rsi,8; cmp r10,rdi`.
    fn x86_exit() -> Vec<Step> {
        vec![
            step(1, "add", &["(rsi)", "r13"]),
            step(2, "adc", &["r14", "0"]),
            step(3, "adc", &["r15", "0"]),
            step(4, "mov", &["r13", "r14"]),
            step(5, "mov", &["r14", "r15"]),
            step(6, "add", &["rsi", "8"]),
            step(7, "cmp", &["r10", "rdi"]),
        ]
    }

    #[test]
    fn the_reference_exit_writes_and_leaves_the_expected_registers() {
        let steps = x86_exit();
        let frame = derive_exit_frame(&steps, (1, steps.len() + 1), "x86").unwrap();
        // The store and the two shifts write the accumulator and the pointer.
        for written in ["r13", "r14", "r15", "rsi"] {
            assert!(frame.written.iter().any(|w| w == written), "{written}");
        }
        // The bound and outer-index registers are read but not written.
        for stable in ["rdi", "r10"] {
            assert!(frame.stable.iter().any(|s| s == stable), "{stable}");
        }
        assert!(frame.is_unchanged("r10"));
        assert!(!frame.is_unchanged("r13"));
    }

    #[test]
    fn the_store_and_shifts_are_located_structurally() {
        let steps = x86_exit();
        let frame = derive_exit_frame(&steps, (1, steps.len() + 1), "x86").unwrap();
        assert_eq!(frame.store_index, Some(0));
        assert_eq!(frame.store.as_ref().unwrap().value, "r13".to_string());
        assert!(frame.writes_memory);
        assert_eq!(frame.shift_indices, vec![1, 2]);
    }

    #[test]
    fn stability_facts_are_rendered_only_for_unchanged_registers() {
        let steps = x86_exit();
        let frame = derive_exit_frame(&steps, (1, steps.len() + 1), "x86").unwrap();
        let registers = vec![
            "R10".to_string(),
            "R13".to_string(),
            "R14".to_string(),
            "RSI".to_string(),
        ];
        let facts = frame.stability_facts(&registers, "s1", "s5");
        assert_eq!(facts, vec!["read R10 s5 = read R10 s1".to_string()]);
    }

    #[test]
    fn an_unsupported_exit_instruction_is_a_named_refusal() {
        let steps = vec![step(1, "voodoo", &["%rax", "%rbx"])];
        let refusal = derive_exit_frame(&steps, (1, 2), "x86").unwrap_err();
        assert!(matches!(refusal, ExitFrameRefusal::UnsupportedWrite(_)));
    }

    #[test]
    fn an_empty_exit_range_is_refused() {
        let steps = x86_exit();
        let refusal = derive_exit_frame(&steps, (5, 5), "x86").unwrap_err();
        assert_eq!(refusal, ExitFrameRefusal::NoExitRange);
    }

    #[test]
    fn the_reference_product_is_the_decoded_mulq() {
        let steps = vec![
            step(1, "mov", &["rax", "(r11,rbx,8)"]),
            step(2, "mul", &["(r12)"]),
            step(3, "add", &["r12", "8"]),
        ];
        let body = BodyDecomposition {
            prologue: (1, 1),
            inner: (1, 4),
            epilogue: (4, 5),
            accumulate: vec![],
        };
        let bridge = derive_product_bridge(&steps, &body, "x86").unwrap();
        assert_eq!(bridge.low, "RAX");
        assert_eq!(bridge.high, "RDX");
        assert_eq!(bridge.operand, "(r12)");
    }

    #[test]
    fn a_two_operand_imul_is_not_a_two_word_product() {
        let steps = vec![step(1, "imul", &["rax", "rcx"])];
        let body = BodyDecomposition {
            prologue: (1, 1),
            inner: (1, 2),
            epilogue: (2, 3),
            accumulate: vec![],
        };
        let refusal = derive_product_bridge(&steps, &body, "x86").unwrap_err();
        assert_eq!(refusal, ProductRefusal::NoProduct);
    }

    #[test]
    fn mentioned_registers_reads_memory_operand_bases_and_indices() {
        let mut regs = mentioned_registers("(%r11,%rbx,8)");
        regs.sort();
        assert_eq!(regs, vec!["r11".to_string(), "rbx".to_string()]);
    }
}
