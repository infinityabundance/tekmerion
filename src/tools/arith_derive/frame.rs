//! T11.66.7 — the loop frame facts, derived from the decoded instruction
//! stream.
//!
//! The threaded loop invariant used to name the frame registers at their
//! *static* values (`read RSI s = word z`, `read R10 s = word i`,
//! `read RDX s = word m`).  That is right only for a register the loop never
//! writes.  The decoded x86 `bignum_madd` body instead
//!
//! * increments the outer counter (`inc r10`) in the prologue, so at the inner
//!   head the counter is `i + 1`, not `i`;
//! * advances the destination pointer (`add rsi, 0x8`) once per pass, so the
//!   pointer is `z + 8*i`, and the epilogue store `add [rsi], r13` happens at
//!   exactly that address;
//! * overwrites the `m` argument register (`mov rdx, r10; sub rdx, rbx`, and
//!   `mul`), so `RDX` is not an invariant at all.
//!
//! Every one of those facts is a property of the decoded instructions, not of
//! the routine.  This module derives them from the write set
//! ([`crate::tools::derive::instruction_effects`]) and the decoded store
//! footprint ([`super::eliminate::decode_x86_rmw_footprint`] / the ARM indexed
//! store).  Nothing here names a register, a step count, a task or a routine;
//! a register is classified only by what the decoded stream does to it.
//!
//! # The model
//!
//! For each frame register `R` (a counter, a bound, or an array base) the
//! derivation assigns two integer advances:
//!
//! * `per_pass` — the net change over one full outer pass (outer head to outer
//!   head), the sum of the simple increments the body performs on `R`;
//! * `prologue` — the net change from the outer head to the inner head, the
//!   sum of the simple increments the prologue performs on `R`.
//!
//! A write is *simple* only when it is `inc`/`dec`/`add R,imm`/`sub R,imm`
//! (x86) or `add R,R,imm`/`sub R,R,imm` (ARM).  Any other write makes `R`
//! *clobbered*: it is dropped from the invariant frame rather than rendered as
//! a static or affine term.  The loop counter must be simple and unit; if the
//! decoded stream does not increment it by one per pass the derivation refuses
//! (the rule's `read counter = word k` would be false).
//!
//! # Rendering
//!
//! [`super::positional::StateRoleMap::lower_frame`] renders, at the outer head,
//! `R = base + per_pass*k`; at the inner head it renders
//! `R = base + per_pass*i + prologue`.  The counter renders semantically
//! (`word k`, `word (i + prologue)`), because the loop rule fixes its start at
//! zero.  The store frame is the decoded store's address, so a
//! `NONSELFMODIFYING` update consumes it exactly.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::eliminate::decode_x86_rmw_footprint;
use super::positional::{KernelPlan, RegisterRole, StateRoleMap};
use crate::tools::derive::{instruction_effects, Step};

/// The decoded advance of one frame register.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameAdvance {
    /// The HOL register (upper case), e.g. `R10`.
    pub register: String,
    /// Net change over one full outer pass (outer head to outer head).
    pub per_pass: i64,
    /// Net change from the outer head to the inner head (the prologue).
    pub prologue: i64,
}

/// The decoded destination store frame: the limb store address at the current
/// outer pass, and the whole destination region it is contained in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreFrame {
    /// The stored limb's address, e.g. `word_add (word z) (word (8 * i))`.
    pub address: String,
    /// The containing array span, e.g. `(word z):int64,8 * p`.
    pub region: String,
}

/// All frame facts derived from the decoded stream.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FrameFacts {
    /// HOL register (upper case) to its decoded advance.  A register absent
    /// from this map has no fact here.
    pub advances: BTreeMap<String, FrameAdvance>,
    /// HOL registers the body overwrites non-affinely; they are not invariants.
    pub clobbered: BTreeSet<String>,
    /// The decoded destination store frame.
    pub store: Option<StoreFrame>,
    /// The pointer-successor identity paired with the store frame, when the
    /// decoded destination pointer is a `word <variable>` base.
    pub successor: Option<PointerSuccessor>,
}

/// The pointer-successor identity implied by one derived pointer frame step.
///
/// The store frame's address is `word_add base (word (stride * index))`; after
/// one pass the same pointer is `word_add base (word (stride * (index + 1)))`.
/// The stepwise successor and the direct form are equated by word-addition
/// associativity and the numeral words.  The fact is derived here, beside the
/// pointer fact that names the address, so the equation and its proof come from
/// one derivation rather than two hand-written places.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PointerSuccessor {
    /// The pointer base expression, e.g. `word z`.
    pub base: String,
    /// The underlying pointer variable, e.g. `z` (a `num`).
    pub base_variable: String,
    /// The per-pass stride in bytes.
    pub stride: i64,
    /// The loop index binder, e.g. `i`.
    pub index: String,
}

impl PointerSuccessor {
    /// The successor equation in the plan's vocabulary.
    pub fn equation(&self) -> String {
        format!(
            "word_add (word_add ({base}) (word ({stride} * {index}))) (word {stride}) = \
             word_add ({base}) (word ({stride} * ({index} + 1)))",
            base = self.base,
            stride = self.stride,
            index = self.index,
        )
    }

    /// Render a kernel-checked universal fact (no hypotheses) proving the
    /// equation, as a `let <binding> = prove (...)` prelude.
    ///
    /// The pointer base is `word <variable>`, so the quantified variable is a
    /// `num`; `WORD_ADD_ASSOC` moves the step inside the base and `GSYM WORD_ADD`
    /// folds the two numeral words; the only arithmetic left is
    /// `stride*index + stride = stride*(index + 1)`.
    pub fn prove_binding(&self, binding: &str) -> String {
        format!(
            "let {binding} = prove\n\
             (`!{base_var}:num {index}:num. {equation}`,\n\
             REPEAT GEN_TAC THEN REWRITE_TAC[WORD_ADD_ASSOC; GSYM WORD_ADD] THEN\n\
             REPEAT AP_TERM_TAC THEN ARITH_TAC) in\n",
            base_var = self.base_variable,
            index = self.index,
            equation = self.equation(),
        )
    }
}

impl FrameFacts {
    /// The advance of a HOL register, if decoded.
    pub fn advance(&self, register: &str) -> Option<&FrameAdvance> {
        self.advances.get(register)
    }

    /// Whether the body overwrites this HOL register non-affinely.
    pub fn is_clobbered(&self, register: &str) -> bool {
        self.clobbered.contains(register)
    }
}

/// Why the decoded stream does not determine the frame facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameFactRefusal {
    /// The plan's head/test offsets are not decodable pc offsets.
    NoBodyRange,
    /// A frame register is written by an instruction whose effects are not
    /// modelled, so the write set cannot be trusted.
    UnsupportedWrite {
        /// The HOL register.
        register: String,
        /// The unmodelled instruction.
        mnemonic: String,
    },
    /// The loop counter is written non-affinely; its post-prologue value cannot
    /// be derived.
    CounterNotAffine {
        /// The HOL register.
        register: String,
        /// The offending instruction.
        mnemonic: String,
    },
    /// The loop counter is not a unit increment per pass.
    CounterNotUnit {
        /// The HOL register.
        register: String,
        /// The derived per-pass change.
        per_pass: i64,
    },
    /// No decoded destination store matched the decoded destination role.
    NoDecodedStore,
    /// The store's base register is not a decoded array base.
    StoreBaseNotAFramePointer {
        /// The decoded base token.
        base: String,
    },
    /// The store base advances by a different amount than the store's stride.
    StoreBaseNotAdvanced {
        /// The decoded base token.
        base: String,
        /// The derived per-pass advance.
        per_pass: i64,
        /// The decoded store stride.
        stride: i64,
    },
    /// The destination array has no declared limb count, so the containing
    /// region cannot be stated.
    StoreRegionUnknown {
        /// The decoded base token.
        base: String,
    },
}

impl fmt::Display for FrameFactRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FrameFactRefusal::NoBodyRange => {
                write!(f, "the loop head/test offsets are not pc offsets")
            }
            FrameFactRefusal::UnsupportedWrite { register, mnemonic } => {
                write!(
                    f,
                    "the write set of `{register}` involves unmodelled `{mnemonic}`"
                )
            }
            FrameFactRefusal::CounterNotAffine { register, mnemonic } => write!(
                f,
                "the loop counter `{register}` is written non-affinely by `{mnemonic}`"
            ),
            FrameFactRefusal::CounterNotUnit { register, per_pass } => write!(
                f,
                "the loop counter `{register}` advances by {per_pass} per pass, not one"
            ),
            FrameFactRefusal::NoDecodedStore => {
                write!(
                    f,
                    "no decoded destination store matched the destination array"
                )
            }
            FrameFactRefusal::StoreBaseNotAFramePointer { base } => {
                write!(f, "the store base `{base}` is not a decoded array base")
            }
            FrameFactRefusal::StoreBaseNotAdvanced {
                base,
                per_pass,
                stride,
            } => write!(
                f,
                "the store base `{base}` advances by {per_pass}, not the store stride {stride}"
            ),
            FrameFactRefusal::StoreRegionUnknown { base } => write!(
                f,
                "the destination array at `{base}` has no declared limb count"
            ),
        }
    }
}

impl std::error::Error for FrameFactRefusal {}

/// The address a `pc + 0xNN` plan offset denotes.
fn pc_offset(text: &str) -> Option<i64> {
    let (_, rest) = text.split_once("0x")?;
    let hex: String = rest.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    i64::from_str_radix(&hex, 16).ok()
}

/// A small immediate operand (`#0x8`, `#1`, `0x8`, `8`) as an integer.
fn parse_immediate(text: &str) -> Option<i64> {
    let body = text.trim().strip_prefix('#').unwrap_or(text.trim());
    if let Some(hex) = body.strip_prefix("0x") {
        i64::from_str_radix(hex, 16).ok()
    } else if let Some(hex) = body.strip_prefix("-0x") {
        i64::from_str_radix(hex, 16).ok().map(|value| -value)
    } else {
        body.parse().ok()
    }
}

/// Whether an operand names `register` (case-insensitive, `%`-prefix tolerated).
fn is_register(operand: &str, register: &str) -> bool {
    operand
        .trim()
        .trim_start_matches('%')
        .eq_ignore_ascii_case(register)
}

/// The simple, constant delta a step applies to `register`, or `None` when the
/// write is not a constant increment/decrement of that register.
///
/// `register` is the canonical lower-case token.  The forms are exactly the
/// affine ones; a move, a register-register add, a load, a multiply or anything
/// else is not affine and yields `None` (the caller marks the register
/// clobbered).
fn affine_delta(step: &Step, register: &str, arch: &str) -> Option<i64> {
    let mnemonic = step.mnemonic.to_ascii_lowercase();
    let operands: Vec<String> = step
        .operands
        .iter()
        .map(|operand| operand.trim().to_ascii_lowercase())
        .collect();
    if arch == "x86" {
        match mnemonic.as_str() {
            "inc" if operands.len() == 1 && is_register(&operands[0], register) => Some(1),
            "dec" if operands.len() == 1 && is_register(&operands[0], register) => Some(-1),
            "add" if operands.len() == 2 && is_register(&operands[0], register) => {
                parse_immediate(&operands[1])
            }
            "sub" if operands.len() == 2 && is_register(&operands[0], register) => {
                parse_immediate(&operands[1]).map(|value| -value)
            }
            _ => None,
        }
    } else {
        match mnemonic.as_str() {
            "add" | "adds"
                if operands.len() == 3
                    && is_register(&operands[0], register)
                    && is_register(&operands[1], register) =>
            {
                parse_immediate(&operands[2])
            }
            "sub" | "subs"
                if operands.len() == 3
                    && is_register(&operands[0], register)
                    && is_register(&operands[1], register) =>
            {
                parse_immediate(&operands[2]).map(|value| -value)
            }
            "inc" if operands.len() == 1 && is_register(&operands[0], register) => Some(1),
            "dec" if operands.len() == 1 && is_register(&operands[0], register) => Some(-1),
            _ => None,
        }
    }
}

/// The canonical lower-case token of a HOL register (`R10` -> `r10`).
fn token_of(register: &str) -> String {
    register.to_ascii_lowercase()
}

/// Derive the frame facts from the decoded stream.
///
/// `steps` is the whole decoded slice (trimmed, zero-based addresses); `plan`
/// supplies the head/test offsets; `roles` supplies the frame registers and the
/// array bases.  A frame register the body never writes gets a zero advance; a
/// register the body writes non-affinely joins [`FrameFacts::clobbered`].  The
/// counter must be a unit increment.  The destination store frame is decoded
/// from the x86 base-only RMW footprint or the ARM indexed store.
pub fn derive_frame_facts(
    steps: &[Step],
    plan: &KernelPlan,
    roles: &StateRoleMap,
    arch: &str,
) -> Result<FrameFacts, FrameFactRefusal> {
    let outer_head = pc_offset(&plan.outer_head).ok_or(FrameFactRefusal::NoBodyRange)?;
    let inner_head = pc_offset(&plan.inner_head).ok_or(FrameFactRefusal::NoBodyRange)?;
    let outer_test = pc_offset(&plan.outer_test).ok_or(FrameFactRefusal::NoBodyRange)?;

    // The frame registers: the counter, the bound registers, and every array
    // base.  Keyed by the HOL spelling, carrying the canonical lower token and
    // whether it is the loop counter.
    let mut frames: BTreeMap<String, (String, bool)> = BTreeMap::new();
    for role in roles.registers.values() {
        match role {
            RegisterRole::Counter { register } => {
                frames.insert(register.clone(), (token_of(register), true));
            }
            RegisterRole::Bound { register, .. } => {
                frames.insert(register.clone(), (token_of(register), false));
            }
            _ => {}
        }
    }
    for role in roles.arrays.values() {
        let hol = role.register.to_ascii_uppercase();
        frames
            .entry(hol)
            .or_insert_with(|| (role.register.to_ascii_lowercase(), false));
    }

    let mut advances: BTreeMap<String, FrameAdvance> = BTreeMap::new();
    let mut clobbered: BTreeSet<String> = BTreeSet::new();
    for (hol, (token, is_counter)) in &frames {
        let mut delta_body: i64 = 0;
        let mut delta_prologue: i64 = 0;
        let mut clobber: Option<String> = None;
        for step in steps
            .iter()
            .filter(|step| step.address >= outer_head && step.address < outer_test)
        {
            let effects = instruction_effects(step, arch).map_err(|error| {
                FrameFactRefusal::UnsupportedWrite {
                    register: hol.clone(),
                    mnemonic: error.to_string(),
                }
            })?;
            if !effects
                .registers
                .iter()
                .any(|written| written.eq_ignore_ascii_case(token))
            {
                continue;
            }
            match affine_delta(step, token, arch) {
                Some(delta) => {
                    delta_body += delta;
                    if step.address >= outer_head && step.address < inner_head {
                        delta_prologue += delta;
                    }
                }
                None => {
                    if clobber.is_none() {
                        clobber = Some(step.mnemonic.clone());
                    }
                }
            }
        }
        if *is_counter {
            if let Some(mnemonic) = clobber {
                return Err(FrameFactRefusal::CounterNotAffine {
                    register: hol.clone(),
                    mnemonic,
                });
            }
            if delta_body != 1 {
                return Err(FrameFactRefusal::CounterNotUnit {
                    register: hol.clone(),
                    per_pass: delta_body,
                });
            }
        }
        if clobber.is_some() {
            clobbered.insert(hol.clone());
        } else {
            advances.insert(
                hol.clone(),
                FrameAdvance {
                    register: hol.clone(),
                    per_pass: delta_body,
                    prologue: delta_prologue,
                },
            );
        }
    }

    let (store, successor) = derive_store_frame(steps, plan, roles, arch, &advances)?;
    Ok(FrameFacts {
        advances,
        clobbered,
        store: Some(store),
        successor,
    })
}

/// Parse an ARM indexed memory operand `[base, index, lsl #3]` into
/// `(base, index)` when it is a scaled limb index.
fn parse_arm_scaled_index(text: &str) -> Option<(String, String)> {
    let inner = text.trim().strip_prefix('[')?.strip_suffix(']')?.trim();
    let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
    if parts.len() != 3 {
        return None;
    }
    let base = parts[0].to_ascii_lowercase();
    let index = parts[1].to_ascii_lowercase();
    let shift = parts[2].to_ascii_lowercase();
    let amount = shift.strip_prefix("lsl")?.trim();
    if parse_immediate(amount)? != 3 {
        return None;
    }
    Some((base, index))
}

/// Derive the destination store frame from the decoded store.
///
/// Returns the store frame and, when the destination pointer is a `word
/// <variable>` base, the pointer-successor identity derived from the same frame
/// step.
fn derive_store_frame(
    steps: &[Step],
    plan: &KernelPlan,
    roles: &StateRoleMap,
    arch: &str,
    advances: &BTreeMap<String, FrameAdvance>,
) -> Result<(StoreFrame, Option<PointerSuccessor>), FrameFactRefusal> {
    let counter = roles
        .registers
        .values()
        .find_map(|role| match role {
            RegisterRole::Counter { register } => Some(register.to_ascii_lowercase()),
            _ => None,
        })
        .ok_or(FrameFactRefusal::NoDecodedStore)?;
    let outer_head = pc_offset(&plan.outer_head).ok_or(FrameFactRefusal::NoBodyRange)?;
    let outer_test = pc_offset(&plan.outer_test).ok_or(FrameFactRefusal::NoBodyRange)?;

    let (base, stride) = if arch == "x86" {
        // The x86 destination write is the base-only RMW `add qword ptr [base],
        // reg`, followed by the pointer induction `add base, stride`.  The
        // footprint decoder requires exactly one of each and no other memory
        // write.
        let footprint =
            decode_x86_rmw_footprint(steps, &counter).ok_or(FrameFactRefusal::NoDecodedStore)?;
        (footprint.base, footprint.stride_bytes as i64)
    } else {
        // The ARM destination write is the indexed store `str v, [base, counter,
        // lsl #3]` inside the outer body.
        let store = steps
            .iter()
            .filter(|step| {
                step.address >= outer_head
                    && step.address < outer_test
                    && step.mnemonic.to_ascii_lowercase().starts_with("str")
            })
            .find_map(|step| {
                step.operands
                    .iter()
                    .find_map(|operand| parse_arm_scaled_index(operand))
                    .filter(|(_, index)| index.eq_ignore_ascii_case(&counter))
            })
            .ok_or(FrameFactRefusal::NoDecodedStore)?;
        (store.0, 8)
    };

    let role = roles
        .arrays
        .values()
        .find(|role| role.register.eq_ignore_ascii_case(&base))
        .ok_or_else(|| FrameFactRefusal::StoreBaseNotAFramePointer { base: base.clone() })?;
    if arch == "x86" {
        let per_pass = advances
            .get(&role.register.to_ascii_uppercase())
            .map(|advance| advance.per_pass)
            .unwrap_or(0);
        if per_pass != stride {
            return Err(FrameFactRefusal::StoreBaseNotAdvanced {
                base,
                per_pass,
                stride,
            });
        }
    }
    let count = role
        .count
        .clone()
        .ok_or_else(|| FrameFactRefusal::StoreRegionUnknown { base: base.clone() })?;
    let pointer = role.pointer.clone();
    let index = &plan.body_index;
    let successor = pointer
        .trim()
        .strip_prefix("word ")
        .map(str::trim)
        .filter(|variable| is_identifier(variable))
        .map(|variable| PointerSuccessor {
            base: pointer.clone(),
            base_variable: variable.to_string(),
            stride,
            index: index.clone(),
        });
    Ok((
        StoreFrame {
            address: format!("word_add ({pointer}) (word ({stride} * {index}))"),
            region: format!("({pointer}):int64,8 * {count}"),
        },
        successor,
    ))
}

/// Whether `text` is a plain HOL identifier.
fn is_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if first.is_alphabetic() || first == '_' => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '\'')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::derive::Step;

    fn step(index: usize, address: i64, mnemonic: &str, operands: &[&str]) -> Step {
        Step {
            index,
            mnemonic: mnemonic.to_string(),
            operands: operands.iter().map(|s| s.to_string()).collect(),
            raw: String::new(),
            address,
        }
    }

    fn plan() -> KernelPlan {
        KernelPlan {
            exec: "BIGNUM_MADD_EXEC".to_string(),
            state: "s".to_string(),
            outer_index: "k".to_string(),
            body_index: "i".to_string(),
            outer_extent: "p".to_string(),
            outer_head: "pc + 0x1e".to_string(),
            outer_test: "pc + 0x7c".to_string(),
            inner_head: "pc + 0x4c".to_string(),
            inner_test: "pc + 0x65".to_string(),
            result: "z".to_string(),
            operand_a: "a".to_string(),
            operand_b: "b".to_string(),
            operand_c: "c".to_string(),
            len_m: "m".to_string(),
            len_n: "n".to_string(),
            len_p: "p".to_string(),
        }
    }

    fn roles() -> StateRoleMap {
        StateRoleMap::new("s", "s0")
            .with_register(
                "r10",
                RegisterRole::Counter {
                    register: "R10".to_string(),
                },
            )
            .with_register(
                "rdi",
                RegisterRole::Bound {
                    register: "RDI".to_string(),
                    value: "word p".to_string(),
                },
            )
            .with_register(
                "rdx",
                RegisterRole::Bound {
                    register: "RDX".to_string(),
                    value: "word m".to_string(),
                },
            )
            .with_register(
                "rbp",
                RegisterRole::Bound {
                    register: "RBP".to_string(),
                    value: "word m".to_string(),
                },
            )
            .with_array(
                "rsi",
                crate::tools::arith_derive::ArrayRole::limb("rsi", "word z")
                    .with_count("p")
                    .with_original("c"),
            )
            .with_array(
                "rcx",
                crate::tools::arith_derive::ArrayRole::limb("rcx", "word x")
                    .with_count("m")
                    .with_source_value("a"),
            )
            .with_array(
                "r9",
                crate::tools::arith_derive::ArrayRole::limb("r9", "word y")
                    .with_count("n")
                    .with_source_value("b"),
            )
    }

    /// The decoded x86 `bignum_madd` body, in trimmed addresses (ENDBR64 dropped):
    /// the prologue `inc r10` / `mov rdx,r10` / `sub rdx,rbx`, the inner loop
    /// (`mul` writes RDX), the store `add [rsi],r13`, and the induction
    /// `add rsi,0x8`.
    fn x86_body() -> Vec<Step> {
        vec![
            step(14, 0x1e, "xor", &["r15", "r15"]),
            step(15, 0x21, "inc", &["r10"]),
            step(16, 0x24, "mov", &["rax", "r10"]),
            step(17, 0x27, "sub", &["rax", "r8"]),
            step(18, 0x2a, "cmovb", &["rax", "r15"]),
            step(19, 0x2e, "mov", &["rbx", "rbp"]),
            step(20, 0x31, "cmp", &["r10", "rbp"]),
            step(21, 0x34, "cmovb", &["rbx", "r10"]),
            step(22, 0x38, "mov", &["rdx", "r10"]),
            step(23, 0x3b, "sub", &["rdx", "rbx"]),
            step(24, 0x3e, "sub", &["rbx", "rax"]),
            step(25, 0x41, "jbe", &["0x67"]),
            step(26, 0x43, "lea", &["r12", "[rcx + rax*8]"]),
            step(27, 0x47, "lea", &["r11", "[r9 + rdx*8 - 0x8]"]),
            step(28, 0x4c, "mov", &["rax", "[r11 + rbx*8]"]),
            step(29, 0x50, "mul", &["qword ptr [r12]"]),
            step(30, 0x54, "add", &["r12", "0x8"]),
            step(31, 0x58, "add", &["r13", "rax"]),
            step(32, 0x5b, "adc", &["r14", "rdx"]),
            step(33, 0x5e, "adc", &["r15", "0x0"]),
            step(34, 0x62, "dec", &["rbx"]),
            step(35, 0x65, "jne", &["0x4c"]),
            step(36, 0x67, "add", &["qword ptr [rsi]", "r13"]),
            step(37, 0x6a, "adc", &["r14", "0x0"]),
            step(38, 0x6e, "adc", &["r15", "0x0"]),
            step(39, 0x72, "mov", &["r13", "r14"]),
            step(40, 0x75, "mov", &["r14", "r15"]),
            step(41, 0x78, "add", &["rsi", "0x8"]),
            step(42, 0x7c, "cmp", &["r10", "rdi"]),
        ]
    }

    #[test]
    fn the_counter_advances_by_one_in_the_prologue() {
        let facts = derive_frame_facts(&x86_body(), &plan(), &roles(), "x86").unwrap();
        assert_eq!(
            facts.advance("R10"),
            Some(&FrameAdvance {
                register: "R10".to_string(),
                per_pass: 1,
                prologue: 1,
            })
        );
    }

    #[test]
    fn the_destination_pointer_advances_by_the_decoded_stride() {
        let facts = derive_frame_facts(&x86_body(), &plan(), &roles(), "x86").unwrap();
        assert_eq!(
            facts.advance("RSI"),
            Some(&FrameAdvance {
                register: "RSI".to_string(),
                per_pass: 8,
                prologue: 0,
            })
        );
    }

    #[test]
    fn an_overwritten_argument_register_is_not_an_invariant() {
        let facts = derive_frame_facts(&x86_body(), &plan(), &roles(), "x86").unwrap();
        assert!(
            facts.is_clobbered("RDX"),
            "RDX is overwritten by mov/sub/mul"
        );
        assert!(
            !facts.is_clobbered("RBP"),
            "RBP is the preserved bound copy"
        );
        assert_eq!(
            facts.advance("RBP"),
            Some(&FrameAdvance {
                register: "RBP".to_string(),
                per_pass: 0,
                prologue: 0,
            })
        );
    }

    #[test]
    fn the_store_frame_is_the_decoded_rmw_address() {
        let facts = derive_frame_facts(&x86_body(), &plan(), &roles(), "x86").unwrap();
        let store = facts.store.expect("the decoded store frame");
        assert_eq!(store.address, "word_add (word z) (word (8 * i))");
        assert_eq!(store.region, "(word z):int64,8 * p");
    }

    #[test]
    fn the_pointer_successor_is_derived_with_the_store_frame() {
        let facts = derive_frame_facts(&x86_body(), &plan(), &roles(), "x86").unwrap();
        let successor = facts.successor.expect("the derived pointer successor");
        assert_eq!(successor.base, "word z");
        assert_eq!(successor.base_variable, "z");
        assert_eq!(successor.stride, 8);
        assert_eq!(successor.index, "i");
        assert_eq!(
            successor.equation(),
            "word_add (word_add (word z) (word (8 * i))) (word 8) = \
             word_add (word z) (word (8 * (i + 1)))"
        );
    }

    #[test]
    fn the_pointer_successor_renders_a_checkable_fact() {
        let facts = derive_frame_facts(&x86_body(), &plan(), &roles(), "x86").unwrap();
        let successor = facts.successor.expect("the derived pointer successor");
        let binding = successor.prove_binding("MADD_POINTER_SUCCESSOR");
        assert!(binding.contains("let MADD_POINTER_SUCCESSOR = prove"));
        assert!(binding.contains("!z:num i:num."));
        assert!(binding.contains("WORD_ADD_ASSOC; GSYM WORD_ADD"));
    }

    #[test]
    fn a_non_unit_counter_is_refused_by_name() {
        let mut body = x86_body();
        body[1] = step(15, 0x21, "add", &["r10", "0x2"]);
        let refusal = derive_frame_facts(&body, &plan(), &roles(), "x86").unwrap_err();
        assert_eq!(
            refusal,
            FrameFactRefusal::CounterNotUnit {
                register: "R10".to_string(),
                per_pass: 2,
            }
        );
    }

    #[test]
    fn a_non_affine_counter_is_refused_by_name() {
        let mut body = x86_body();
        body[1] = step(15, 0x21, "mov", &["r10", "rax"]);
        let refusal = derive_frame_facts(&body, &plan(), &roles(), "x86").unwrap_err();
        assert!(matches!(
            refusal,
            FrameFactRefusal::CounterNotAffine { ref register, .. } if register == "R10"
        ));
    }

    #[test]
    fn a_store_whose_base_does_not_advance_is_refused_by_name() {
        let mut body = x86_body();
        // Remove the pointer induction; the RMW remains, but RSI no longer
        // advances, so the frame cannot match the decoded store.
        body.retain(|s| {
            !(s.mnemonic == "add" && s.operands.first().map(String::as_str) == Some("rsi"))
        });
        let refusal = derive_frame_facts(&body, &plan(), &roles(), "x86").unwrap_err();
        assert!(matches!(
            refusal,
            FrameFactRefusal::NoDecodedStore
                | FrameFactRefusal::StoreBaseNotAdvanced { .. }
                | FrameFactRefusal::StoreBaseNotAFramePointer { .. }
        ));
    }
}
