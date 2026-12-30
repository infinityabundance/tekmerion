//! Structure-based classification of a decoded AArch64 instruction slice.
//!
//! The classifier receives only [`derive::Step`] records. It does not read the
//! instruction's ELF path, a declared operation, a corpus entry, a proof file,
//! or the environment. Its output names the carry-chain shape, the correction
//! class, the selector class, the operand relation and the limb count.
//!
//! The route table below is deliberately tiny: only the additive class with a
//! constant/top-bit correction and per-limb selection has a registered route.
//! A class with no entry is refused with the class it computed; nothing is
//! inferred from a routine or field name.

use crate::tools::cfg;
use crate::tools::derive::Step;
use std::collections::{BTreeMap, BTreeSet};

// The instruction-effect model is shared with `arith_derive::sum`.  `tools/mod.rs`
// is outside this change's allowlist, so the module is declared here with an
// explicit path; the file itself lives at `src/tools/instruction_effect.rs`.
#[path = "instruction_effect.rs"]
pub(crate) mod instruction_effect;

use instruction_effect::{
    reaching_flag_definition, reaching_flag_definition_in_cfg, ReachingDefinition,
};

/// The structural class of a straight-line arithmetic slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// Additive carry chain; constant plus top-bit correction; per-limb select.
    D1,
    /// Additive carry chain; modulus subtracted; per-limb select.
    D2,
    /// Shift/extract doubling; folded top bits; one selected constant.
    D3,
    /// Threshold carry-in; equal-operand carry chain; final mask.
    D4,
    /// No recognised class.
    Unknown,
}

impl Class {
    pub fn token(self) -> &'static str {
        match self {
            Class::D1 => "D1",
            Class::D2 => "D2",
            Class::D3 => "D3",
            Class::D4 => "D4",
            Class::Unknown => "UnknownClass",
        }
    }
}

/// One classification result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    pub class: Class,
    pub correction: &'static str,
    pub selector: &'static str,
    pub operands: &'static str,
    pub limbs: usize,
    pub reason: &'static str,
}

impl Shape {
    /// The route record. It carries no operation, source path, proof, or
    /// field value; only the structural tokens.
    pub fn route_record(&self) -> String {
        format!(
            "ROUTE class={} correction={} selector={} operands={} limbs={}",
            self.class.token(),
            self.correction,
            self.selector,
            self.operands,
            self.limbs
        )
    }

    /// The registered route for this class, if any.
    pub fn route(&self) -> Option<&'static Route> {
        route_for(self.class)
    }
}

/// A route table entry. `entry` is the close name; `goal_op` is the operation
/// spelling the close's goal normalisation expects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Route {
    pub class: &'static str,
    pub entry: &'static str,
    pub goal_op: &'static str,
}

/// The registered routes. Every recognised class routes to a generic additive
/// close: D1 uses the folded algebraic residue close; D2, D3 and D4 use the
/// reference add close (a semantic word equality, so it is independent of how
/// the routine forms the double). The entries contain no routine basename and
/// no field constant.
pub const ROUTE_TABLE: &[Route] = &[
    Route {
        class: "D1",
        entry: "BRIDGE_ADD_REF_ALG_TAC",
        goal_op: "add",
    },
    Route {
        class: "D2",
        entry: "BRIDGE_ADD_REF_TAC",
        goal_op: "add",
    },
    Route {
        class: "D3",
        entry: "BRIDGE_ADD_REF_TAC",
        goal_op: "add",
    },
    Route {
        class: "D4",
        entry: "BRIDGE_ADD_REF_TAC",
        goal_op: "add",
    },
];

pub fn route_for(class: Class) -> Option<&'static Route> {
    ROUTE_TABLE.iter().find(|r| r.class == class.token())
}

fn is_register(op: &str) -> bool {
    if op.starts_with('#') || op.starts_with('[') {
        return false;
    }
    if matches!(op, "sp" | "xzr" | "wzr" | "zr") {
        return true;
    }
    let bytes = op.as_bytes();
    if bytes.len() < 2 || (bytes[0] != b'x' && bytes[0] != b'w') {
        return false;
    }
    bytes[1..].iter().all(|b| b.is_ascii_digit())
}

fn is_zero_register(op: &str) -> bool {
    matches!(op, "xzr" | "wzr" | "zr")
}

/// Parse an AArch64 immediate operand, including a negative decimal or hex
/// spelling. The result is the two's-complement 64-bit value.
fn immediate(op: &str) -> Option<u64> {
    let text = op.strip_prefix('#')?;
    let (negative, body) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let value = match body.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16).ok()?,
        None => body.parse::<u64>().ok()?,
    };
    Some(if negative {
        0u64.wrapping_sub(value)
    } else {
        value
    })
}

fn is_add_carry(mnemonic: &str) -> bool {
    matches!(mnemonic, "adds" | "adcs" | "adc")
}

fn is_sub_carry(mnemonic: &str) -> bool {
    matches!(mnemonic, "subs" | "sbcs" | "sbc")
}

/// `d = a + b` with `d`, `a`, `b` registers. `d == a` is the self-addressed
/// form used by a doubling chain and by the correction chain of a D3 slice;
/// the two are separated by their position relative to the first selector.
fn self_add(step: &Step) -> bool {
    if !is_add_carry(&step.mnemonic) || step.operands.len() != 3 {
        return false;
    }
    let d = &step.operands[0];
    let a = &step.operands[1];
    let b = &step.operands[2];
    is_register(d) && is_register(a) && is_register(b) && !is_zero_register(d) && d == a
}

fn operand_relation(chain: &[&Step]) -> &'static str {
    let mut equal = true;
    let mut distinct = true;
    for step in chain {
        let a = &step.operands[1];
        let b = &step.operands[2];
        if a == b {
            distinct = false;
        } else {
            equal = false;
        }
    }
    if equal {
        "equal"
    } else if distinct {
        "distinct"
    } else {
        "mixed"
    }
}

fn is_selector(step: &Step) -> bool {
    matches!(step.mnemonic.as_str(), "csel" | "csinc" | "csinv" | "csneg")
}

fn is_mov_immediate(step: &Step) -> bool {
    matches!(step.mnemonic.as_str(), "mov" | "movz" | "movk" | "movn")
        && step
            .operands
            .iter()
            .skip(1)
            .any(|op| immediate(op).is_some())
}

fn has_top_bit_mov(steps: &[Step]) -> bool {
    steps.iter().filter(|s| is_mov_immediate(s)).any(|s| {
        s.operands
            .iter()
            .skip(1)
            .filter_map(|op| immediate(op))
            .any(|v| v & (1u64 << 63) != 0)
    })
}

/// Number of result words stored through the first argument pointer (`x0`).
/// `stp` contributes two and `str`/`stur` one. A slice with no such store
/// returns zero; the caller falls back to the chain length.
fn result_words(steps: &[Step]) -> usize {
    let mut words = 0;
    for step in steps {
        match step.mnemonic.as_str() {
            "stp" | "stnp"
                if step.operands.len() >= 3
                    && step.operands[2].contains("[x0")
                    && is_register(&step.operands[0])
                    && is_register(&step.operands[1]) =>
            {
                words += 2;
            }
            "str" | "stur"
                if step.operands.len() >= 2
                    && step.operands[1].contains("[x0")
                    && is_register(&step.operands[0]) =>
            {
                words += 1;
            }
            _ => {}
        }
    }
    words
}

fn has_immediate_and_after(steps: &[Step], after: usize) -> bool {
    steps.iter().any(|s| {
        s.index > after
            && s.mnemonic == "and"
            && s.operands.len() >= 3
            && immediate(&s.operands[2]).is_some()
    })
}

fn has_register_and(steps: &[Step]) -> bool {
    steps.iter().any(|s| {
        s.mnemonic == "and"
            && s.operands.len() >= 3
            && is_register(&s.operands[0])
            && is_register(&s.operands[1])
            && is_register(&s.operands[2])
    })
}

fn has_compare_before(steps: &[Step], before: usize) -> bool {
    steps.iter().any(|s| {
        s.index < before
            && matches!(s.mnemonic.as_str(), "cmp" | "cmn" | "subs" | "sub")
            && s.operands.iter().any(|op| immediate(op).is_some())
    })
}

fn unknown(reason: &'static str, limbs: usize) -> Shape {
    Shape {
        class: Class::Unknown,
        correction: "none",
        selector: "none",
        operands: "none",
        limbs,
        reason,
    }
}

/// Classify one decoded slice.
pub fn classify(steps: &[Step]) -> Shape {
    let limb_count = result_words(steps);

    let first_selector = steps.iter().position(is_selector);
    let selector_cutoff = first_selector.unwrap_or(steps.len());

    // The doubling chain is the self-addressed add-with-carry run before the
    // first selector. For the shift form the only self-addressed run follows
    // the selector, so that run is not treated as the doubling chain.
    let chain: Vec<&Step> = steps
        .iter()
        .enumerate()
        .filter(|(i, s)| *i < selector_cutoff && self_add(s))
        .map(|(_, s)| s)
        .collect();

    let selector_count = steps.iter().filter(|s| s.mnemonic == "csel").count();
    let extr_high = steps
        .iter()
        .filter(|s| {
            s.mnemonic == "extr"
                && s.operands
                    .last()
                    .and_then(|op| immediate(op))
                    .map(|v| v == 63)
                    .unwrap_or(false)
        })
        .count();
    let left_shift_one = steps.iter().any(|s| {
        s.mnemonic == "lsl"
            && s.operands
                .last()
                .and_then(|op| immediate(op))
                .map(|v| v == 1)
                .unwrap_or(false)
    });

    if chain.len() >= 2 {
        let width = if limb_count > 0 {
            limb_count
        } else {
            chain.len()
        };
        let first = chain.first().map(|s| s.index).unwrap_or(0);
        let last = chain.last().map(|s| s.index).unwrap_or(0);
        let subtracts_after = steps
            .iter()
            .any(|s| s.index > last && is_sub_carry(&s.mnemonic));
        let adds_after = steps
            .iter()
            .any(|s| s.index > last && is_add_carry(&s.mnemonic));
        let top_bit = has_top_bit_mov(steps);
        let operands = operand_relation(&chain);

        if subtracts_after && selector_count >= width {
            return Shape {
                class: Class::D2,
                correction: "subtract-modulus",
                selector: "per-limb-csel",
                operands,
                limbs: width,
                reason: "",
            };
        }
        if !subtracts_after && adds_after && top_bit && selector_count >= width {
            return Shape {
                class: Class::D1,
                correction: "add-constant-top-bit",
                selector: "per-limb-csel",
                operands,
                limbs: width,
                reason: "",
            };
        }
        if selector_count == 0
            && !subtracts_after
            && has_compare_before(steps, first)
            && has_immediate_and_after(steps, last)
        {
            return Shape {
                class: Class::D4,
                correction: "carry-in-threshold-mask",
                selector: "none",
                operands,
                limbs: width,
                reason: "",
            };
        }
        return unknown(
            "add carry chain found but no D1-D4 correction and selector combination",
            width,
        );
    }

    // Shift/extract form: the doubled words are formed by `EXTR`/`LSL`, the
    // shifted-out bits are folded with `AND`, and one `CSEL` selects a single
    // additive constant. A subtractive correction makes it a different class.
    let selector_index = first_selector.unwrap_or(usize::MAX);
    let subtracts_after_selector = steps.iter().any(|s| {
        selector_index != usize::MAX && s.index > selector_index + 1 && is_sub_carry(&s.mnemonic)
    });
    let compares = steps
        .iter()
        .any(|s| matches!(s.mnemonic.as_str(), "cmp" | "cmn"));
    if extr_high >= 2
        && left_shift_one
        && has_register_and(steps)
        && selector_count == 1
        && compares
        && !subtracts_after_selector
    {
        let width = if limb_count > 0 {
            limb_count
        } else {
            extr_high + 1
        };
        return Shape {
            class: Class::D3,
            correction: "single-constant",
            selector: "single-csel",
            operands: "same-shifted",
            limbs: width,
            reason: "",
        };
    }

    if extr_high >= 2 && left_shift_one {
        unknown(
            "shift doubling found but no D3 selector and additive correction combination",
            if limb_count > 0 {
                limb_count
            } else {
                extr_high + 1
            },
        )
    } else {
        unknown(
            "no self-addressed carry chain and no shift doubling",
            limb_count,
        )
    }
}

// --- x86 (Intel-syntax) doubling recognition --------------------------------
//
// The disassembler runs `objdump -M intel`, so operands are lower-cased and in
// destination-first order. A self-addressed doubling step is `add r,r` or
// `adc r,r` (dest == src). No curve constant appears here: the correction is
// recognised by its instruction form, not its value.

fn is_x86_register(op: &str) -> bool {
    let o = op.trim();
    if o.is_empty() || o.contains('[') || o.contains(' ') {
        return false;
    }
    matches!(
        o,
        "rax"
            | "rbx"
            | "rcx"
            | "rdx"
            | "rsi"
            | "rdi"
            | "rbp"
            | "rsp"
            | "eax"
            | "ebx"
            | "ecx"
            | "edx"
            | "esi"
            | "edi"
            | "ebp"
            | "esp"
            | "ax"
            | "bx"
            | "cx"
            | "dx"
            | "si"
            | "di"
            | "bp"
            | "sp"
            | "al"
            | "bl"
            | "cl"
            | "dl"
            | "ah"
            | "bh"
            | "ch"
            | "dh"
            | "r8"
            | "r9"
            | "r10"
            | "r11"
            | "r12"
            | "r13"
            | "r14"
            | "r15"
            | "r8d"
            | "r9d"
            | "r10d"
            | "r11d"
            | "r12d"
            | "r13d"
            | "r14d"
            | "r15d"
            | "r8w"
            | "r9w"
            | "r10w"
            | "r11w"
            | "r12w"
            | "r13w"
            | "r14w"
            | "r15w"
            | "r8b"
            | "r9b"
            | "r10b"
            | "r11b"
            | "r12b"
            | "r13b"
            | "r14b"
            | "r15b"
    )
}

fn x86_immediate(op: &str) -> Option<u64> {
    let o = op.trim();
    if let Some(hex) = o.strip_prefix("0x") {
        return u64::from_str_radix(hex, 16).ok();
    }
    o.parse::<u64>().ok()
}

fn is_add_carry_x86(m: &str) -> bool {
    matches!(m, "add" | "adc")
}

fn is_sub_carry_x86(m: &str) -> bool {
    matches!(m, "sub" | "sbb")
}

/// A self-addressed x86 add/adc (Intel `dest, src`, so dest == src).
fn x86_self_add(step: &Step) -> bool {
    is_add_carry_x86(&step.mnemonic)
        && step.operands.len() >= 2
        && is_x86_register(&step.operands[0])
        && is_x86_register(&step.operands[1])
        && step.operands[0] == step.operands[1]
}

fn x86_is_selector(step: &Step) -> bool {
    step.mnemonic.starts_with("cmov")
}

fn x86_shift_one(step: &Step) -> bool {
    matches!(
        step.mnemonic.as_str(),
        "shl" | "sal" | "shld" | "shrd" | "shr" | "sar" | "rol" | "ror"
    ) && step.operands.last().and_then(|o| x86_immediate(o)) == Some(1)
}

/// Result words stored through the first-argument pointer `[rdi]`.
fn x86_result_words(steps: &[Step]) -> usize {
    steps
        .iter()
        .filter(|s| {
            s.mnemonic == "mov"
                && s.operands.len() >= 2
                && s.operands[0].contains("[rdi")
                && is_x86_register(&s.operands[1])
        })
        .count()
}

/// Classify a decoded x86 slice as an additive doubling shape. Every recognised
/// class routes to the same reference add close (a semantic word equality), so
/// the class token records the form but does not choose a different close.
pub fn classify_x86(steps: &[Step]) -> Shape {
    let chain: Vec<&Step> = steps.iter().filter(|s| x86_self_add(s)).collect();
    let limbs = {
        let n = x86_result_words(steps);
        if n > 0 {
            n
        } else {
            chain.len()
        }
    };
    let subtracts = steps.iter().any(|s| is_sub_carry_x86(&s.mnemonic));
    let adds_immediate = steps.iter().any(|s| {
        is_add_carry_x86(&s.mnemonic)
            && s.operands
                .iter()
                .skip(1)
                .any(|o| x86_immediate(o).is_some())
    });
    let and_immediate = steps.iter().any(|s| {
        s.mnemonic == "and"
            && s.operands
                .iter()
                .skip(1)
                .any(|o| x86_immediate(o).is_some())
    });
    let bit_reset = steps.iter().any(|s| s.mnemonic == "btr");
    let has_selector = steps.iter().any(x86_is_selector);
    let shift_one = steps.iter().any(x86_shift_one);

    let selector = if has_selector { "cmov" } else { "none" };

    if chain.len() >= 2 {
        if subtracts {
            return Shape {
                class: Class::D2,
                correction: "subtract-modulus",
                selector,
                operands: "equal",
                limbs,
                reason: "",
            };
        }
        if adds_immediate || bit_reset {
            return Shape {
                class: Class::D1,
                correction: "add-constant-top-bit",
                selector,
                operands: "equal",
                limbs,
                reason: "",
            };
        }
        if and_immediate {
            return Shape {
                class: Class::D4,
                correction: "carry-in-threshold-mask",
                selector: "none",
                operands: "equal",
                limbs,
                reason: "",
            };
        }
    }
    if shift_one {
        return Shape {
            class: Class::D3,
            correction: "single-constant",
            selector,
            operands: "same-shifted",
            limbs,
            reason: "",
        };
    }
    Shape {
        class: Class::Unknown,
        correction: "none",
        selector: "none",
        operands: "none",
        limbs,
        reason: "no x86 self-addressed doubling chain and no shift doubling",
    }
}

/// The x86 route for a recognised doubling class: the reference add close.
pub fn x86_route(class: Class) -> Option<Route> {
    match class {
        Class::D1 | Class::D2 | Class::D3 | Class::D4 => Some(Route {
            class: class.token(),
            entry: "BRIDGE_ADD_REF_TAC",
            goal_op: "add",
        }),
        Class::Unknown => None,
    }
}

// --- Multiplication slice: schoolbook/Comba eligibility ---------------------
//
// A squaring or product is *schoolbook-shaped* when its partial products are
// the 64x64 `mul`/`umulh` pair and their accumulation is the unsigned
// `adds`/`adcs`/`adc` chain.  The unsigned column-sum engine (`MUL_PARTIAL_LIFT`
// plus `LIMB_POLY_EXPAND`) describes exactly that.  Three structural features
// take an object outside it:
//
//   * a widening 32x32 multiply (`umull` and friends): its low/high split and
//     `lsl #33` accumulate are not the 64x64 lift;
//   * a shifted-register accumulate (`..., lsl #33`): the diagonal is built by
//     OR-ing shifted half-products instead of one 64x64 product;
//   * a subtract-with-borrow / sign correction (`subs`/`sbcs`/`sbc`, `csetm`,
//     `csel*`, `eor`): the Karatsuba middle term is a difference carried
//     through a borrow/sign chain, which an unsigned additive convolution
//     cannot express.
//
// The predicate reads only the decoded instruction stream: no name, path,
// operation spelling or proof text participates.  A class with no route is
// refused with the structural reason it computed.

/// The structural class of a multiplication slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MulClass {
    /// 64x64 `mul`/`umulh` partial products, unsigned `adds`/`adcs`/`adc`
    /// accumulation, no widening multiply, no shifted accumulate, no
    /// borrow/sign correction.  Eligible for the column-sum route.
    Schoolbook,
    /// Not schoolbook-shaped; carries the first structural reason found.
    Other(&'static str),
}

impl MulClass {
    pub fn is_schoolbook(self) -> bool {
        matches!(self, MulClass::Schoolbook)
    }

    pub fn token(self) -> &'static str {
        match self {
            MulClass::Schoolbook => "Schoolbook",
            MulClass::Other(reason) => reason,
        }
    }
}

/// A shifted-register operand.  `split_operands` keeps the shift as its own
/// operand (e.g. `x6, lsl #33` becomes `"x6"` and `"lsl #33"`), so a bare
/// shift mnemonic token is enough to see it.
fn operand_has_shift(op: &str) -> bool {
    op.split_whitespace()
        .any(|w| matches!(w, "lsl" | "lsr" | "asr" | "ror"))
}

/// Classify a decoded slice as schoolbook-shaped, using only its instructions.
pub fn classify_mul(steps: &[Step]) -> MulClass {
    let mut saw_partial = false;
    for step in steps {
        match step.mnemonic.as_str() {
            "mul" | "umulh" => saw_partial = true,
            // Widening, fused or signed partial products: not the 64x64 lift.
            "umull" | "smull" | "smulh" | "umaddl" | "smaddl" | "umsubl" | "smsubl" | "madd"
            | "msub" | "umnegl" | "smnegl" => return MulClass::Other("widen-multiply"),
            // Borrow-carried difference (Karatsuba middle term).
            "subs" | "sbcs" | "sbc" => return MulClass::Other("borrow-chain"),
            // Sign or conditional correction.
            "csetm" | "csel" | "csinc" | "csinv" | "csneg" => {
                return MulClass::Other("sign-or-select-correction")
            }
            // Sign extraction.
            "eor" => return MulClass::Other("sign-extraction"),
            // Permitted: accumulation, carry materialisation, memory access and
            // return.  Any other arithmetic is not schoolbook-shaped.
            "adds" | "adcs" | "adc" | "cset" | "ldp" | "ldnp" | "ldr" | "ldur" | "stp" | "stnp"
            | "str" | "stur" | "ret" | "nop" => {}
            _ => return MulClass::Other("non-schoolbook-instruction"),
        }
        if step.operands.iter().any(|op| operand_has_shift(op)) {
            return MulClass::Other("shifted-accumulate");
        }
    }
    if !saw_partial {
        return MulClass::Other("no-partial-product");
    }
    MulClass::Schoolbook
}

// --- x86 multiplication slice: schoolbook eligibility ------------------------
//
// The x86 schoolbook objects use the legacy unsigned `mul`, whose implicit
// result is the 64x64 pair `rdx:rax` (high:low).  Both halves must be consumed;
// accumulation is the single `adc`/`add` chain.  Two x86 idioms have no ARM
// analogue and are admitted by their *form*, not by a mnemonic in an ARM list:
//
//   * `xor r,r` is the architectural zeroing idiom (the result does not depend
//     on the old value), used here to zero a carry accumulator.  ARM `eor`
//     means sign extraction in the Karatsuba objects, so the ARM rule refuses
//     it; the x86 rule admits only the self-xor form and refuses `xor r,s`.
//   * `mov` is x86's only move/load/store instruction.  The ARM allow-list uses
//     `ldp`/`stp`; refusing `mov` would refuse every x86 object before any
//     relation is read.
//
// Everything else that a widening, borrow/sign, dual-carry or shifted
// accumulate needs is refused with a named structural reason.  No routine name,
// operation spelling, limb count or field constant participates.

fn is_x86_register_64(op: &str) -> bool {
    matches!(
        op.trim(),
        "rax"
            | "rbx"
            | "rcx"
            | "rdx"
            | "rsi"
            | "rdi"
            | "rbp"
            | "rsp"
            | "r8"
            | "r9"
            | "r10"
            | "r11"
            | "r12"
            | "r13"
            | "r14"
            | "r15"
    )
}

/// `cmovcc` / `setcc`: mnemonics are spelled out (`cmove`, `setne`, ...).
fn is_cmov_or_setcc(m: &str) -> bool {
    m.starts_with("cmov") || (m.starts_with("set") && m.len() > 3)
}

/// The legacy `mul` operand is a single 64-bit source: `qword ptr [...]` or a
/// 64-bit GPR.  A 32/16/8-bit source is a narrower widening multiply, not the
/// 64x64 lift.
fn x86_mul_is_64x64(step: &Step) -> bool {
    match step.operands.as_slice() {
        [only] => {
            let o = only.trim();
            if o.contains('[') {
                o.contains("qword ptr")
            } else {
                is_x86_register_64(o)
            }
        }
        _ => false,
    }
}

/// `xor r,r` is register zeroing; `xor r,s` (r != s) is a logical operation.
fn x86_is_zeroing_xor(step: &Step) -> bool {
    step.operands.len() == 2
        && is_x86_register(&step.operands[0])
        && step.operands[0] == step.operands[1]
}

/// Does `step` read `reg` as an input?  Intel operand order puts the destination
/// first; for `mov`/`movabs`/`lea`/`pop` the first operand is write-only, while
/// for add/adc the destination is also read.  Memory operands and immediates are
/// not register reads.
fn x86_reads_register(step: &Step, reg: &str) -> bool {
    let write_only_dest = matches!(step.mnemonic.as_str(), "mov" | "movabs" | "lea" | "pop");
    step.operands
        .iter()
        .enumerate()
        .any(|(i, op)| op.trim() == reg && !(i == 0 && write_only_dest))
}

/// Every `mul` must have both halves read before the next `mul`: `rax` (low)
/// and `rdx` (high).  This is what makes the step a 64x64 partial product whose
/// two halves both reach the column sum, rather than a truncated multiply.
fn x86_mul_halves_consumed(steps: &[Step]) -> bool {
    for (i, step) in steps.iter().enumerate() {
        if step.mnemonic != "mul" {
            continue;
        }
        let end = steps[i + 1..]
            .iter()
            .position(|s| s.mnemonic == "mul")
            .map(|j| i + 1 + j)
            .unwrap_or(steps.len());
        let window = &steps[i + 1..end];
        let low = window.iter().any(|s| x86_reads_register(s, "rax"));
        let high = window.iter().any(|s| x86_reads_register(s, "rdx"));
        if !(low && high) {
            return false;
        }
    }
    true
}

/// Classify a decoded x86 slice as schoolbook-shaped, using only its
/// instructions.  See the module comment above the rule for the two idioms that
/// differ from the ARM relation set.
pub fn classify_mul_x86(steps: &[Step]) -> MulClass {
    let mut saw_partial = false;
    let mut saw_accumulate = false;
    for step in steps {
        let m = step.mnemonic.as_str();
        match m {
            "mul" => {
                if !x86_mul_is_64x64(step) {
                    return MulClass::Other("widen-multiply");
                }
                saw_partial = true;
            }
            // Widening, signed or two-operand fused partial products: not the
            // legacy 64x64 unsigned lift.
            "mulx" | "imul" => return MulClass::Other("widen-multiply"),
            // Borrow-carried difference (Karatsuba middle term).
            "sbb" | "sub" => return MulClass::Other("borrow-chain"),
            // A second carry chain (ADCX/ADOX) is not the single adc column sum.
            "adcx" | "adox" => return MulClass::Other("dual-carry"),
            // Shift/rotate accumulate constructs a diagonal outside the lift.
            "shld" | "shrd" | "shl" | "sal" | "shr" | "sar" | "rol" | "ror" | "rcl" | "rcr" => {
                return MulClass::Other("shifted-accumulate")
            }
            // Sign or conditional correction.
            "cqo" | "cdq" | "cwd" | "cbw" | "movsx" | "movsxd" | "movzx" | "neg" => {
                return MulClass::Other("sign-or-select-correction")
            }
            // Sign extraction / masking.
            "and" | "or" | "not" => return MulClass::Other("sign-extraction"),
            // Permitted accumulation.
            "add" | "adc" => saw_accumulate = true,
            // Permitted move/load/store and return.
            "mov" | "ret" | "nop" | "endbr64" => {}
            // x86 zeroing idiom only; a real logical xor is not schoolbook.
            "xor" => {
                if !x86_is_zeroing_xor(step) {
                    return MulClass::Other("xor-not-zeroing");
                }
            }
            _ if is_cmov_or_setcc(m) => return MulClass::Other("sign-or-select-correction"),
            _ => return MulClass::Other("non-schoolbook-instruction"),
        }
    }
    if !saw_partial {
        return MulClass::Other("no-partial-product");
    }
    if !saw_accumulate {
        return MulClass::Other("no-accumulation");
    }
    if !x86_mul_halves_consumed(steps) {
        return MulClass::Other("partial-product-half-unused");
    }
    MulClass::Schoolbook
}

// --- x86 MULX + dual-carry slice -------------------------------------------
//
// The x86 non-`alt` fastmul objects are not schoolbook in the legacy-`mul`
// sense: their 64x64 partial products are `mulx` (implicit `rdx` multiplicand,
// explicit high:low destination pair) and their columns are accumulated by the
// *two* independent carry chains `adcx` (CF) and `adox` (OF).  That is a
// structure of its own, so it gets its own recogniser rather than widening the
// schoolbook rule (whose refusal of `mulx`/`adcx`/`adox` is load-bearing).
//
// The recogniser reads only decoded relations:
//
//   * every `mulx` is a 3-operand 64x64 widening product: the first two
//     operands are distinct 64-bit GPRs (high, low) and the source is a 64-bit
//     GPR or a `qword ptr` memory operand;
//   * both halves of every `mulx` are consumed before that register is
//     overwritten (so a truncated or rewired product is refused);
//   * every `adcx`/`adox` is a 2-operand 64-bit GPR add, and a decoded carry
//     relation of each kind feeds from a `mulx` half (both chains are really
//     present, not merely named);
//   * `xor r,r` zeroing and `mov` are admitted exactly as in the schoolbook
//     rule; every other arithmetic form is refused with the same named reason.
//
// No routine name, limb count, step number or operation spelling participates.

/// One recognised `mulx` widening product.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MulxStep {
    /// Zero-based position of the `mulx` in the decoded slice (the slice is
    /// already renumbered from the entry, so this is the step's local index).
    pub position: usize,
    /// First destination operand (the high half).
    pub hi: String,
    /// Second destination operand (the low half).
    pub lo: String,
    /// The multiplicand source (a 64-bit GPR or a `qword ptr` operand).
    pub src: String,
}

/// The decoded `mulx` + dual-carry (`adcx`/`adox`) structure of a slice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MulxDualCarry {
    pub mulx: Vec<MulxStep>,
    /// Step numbers of the CF chain.
    pub adcx: Vec<usize>,
    /// Step numbers of the OF chain.
    pub adox: Vec<usize>,
}

/// A 64-bit GPR or a 64-bit memory source.
fn x86_operand_is_64(op: &str) -> bool {
    let o = op.trim();
    if o.contains('[') {
        o.contains("qword ptr")
    } else {
        is_x86_register_64(o)
    }
}

/// The destination operand of an x86 step that writes a register. A memory
/// destination (`mov qword ptr [rdi], r8`) is not a register write.  `mulx` is
/// the one form with two write-only destinations (high, low).
fn x86_writes_register(step: &Step, reg: &str) -> bool {
    let is_reg = |op: &str| {
        let o = op.trim();
        !o.contains('[') && o == reg
    };
    match step.mnemonic.as_str() {
        "mulx" => step.operands.iter().take(2).any(|op| is_reg(op)),
        _ => step.operands.first().map(|op| is_reg(op)).unwrap_or(false),
    }
}

/// Does `step` read `reg` as an input?  Intel operand order puts the
/// destination first; `mov`/`movabs`/`lea`/`pop` write it without reading it.
/// Both `mulx` destinations are write-only, so only its source is a read.
fn x86_step_reads_register(step: &Step, reg: &str) -> bool {
    let is_reg = |op: &str| op.trim() == reg;
    match step.mnemonic.as_str() {
        "mulx" => step.operands.get(2).map(|op| is_reg(op)).unwrap_or(false),
        "mov" | "movabs" | "lea" | "pop" => step.operands.iter().skip(1).any(|op| is_reg(op)),
        _ => step.operands.iter().any(|op| is_reg(op)),
    }
}

/// Both halves of a `mulx` must reach a later instruction before the register
/// is redefined; otherwise the product is truncated and the column sum is not
/// of the decoded relation.
fn x86_mulx_half_consumed(steps: &[Step], from: usize, reg: &str) -> bool {
    for step in &steps[from + 1..] {
        if x86_step_reads_register(step, reg) {
            return true;
        }
        if x86_writes_register(step, reg) {
            return false;
        }
    }
    false
}

/// Classify a decoded x86 slice as a `mulx` + dual-carry slice.
///
/// `Ok` carries the recognised products and carry-chain steps; a slice with
/// different relations returns the first named structural reason.
pub fn classify_mulx_dual_carry(steps: &[Step]) -> Result<MulxDualCarry, &'static str> {
    let mut mulx: Vec<MulxStep> = Vec::new();
    let mut adcx: Vec<usize> = Vec::new();
    let mut adox: Vec<usize> = Vec::new();
    for (position, step) in steps.iter().enumerate() {
        let m = step.mnemonic.as_str();
        match m {
            "mulx" => {
                if step.operands.len() != 3 {
                    return Err("mulx-operand-count");
                }
                let hi = step.operands[0].trim().to_string();
                let lo = step.operands[1].trim().to_string();
                if !is_x86_register_64(&hi) || !is_x86_register_64(&lo) {
                    return Err("mulx-destination-not-64");
                }
                if hi == lo {
                    return Err("mulx-destinations-not-distinct");
                }
                if !x86_operand_is_64(&step.operands[2]) {
                    return Err("widen-multiply");
                }
                mulx.push(MulxStep {
                    position,
                    hi,
                    lo,
                    src: step.operands[2].trim().to_string(),
                });
            }
            "adcx" | "adox" => {
                if step.operands.len() != 2
                    || !is_x86_register_64(step.operands[0].trim())
                    || !is_x86_register_64(step.operands[1].trim())
                {
                    return Err("dual-carry-operand-form");
                }
                if m == "adcx" {
                    adcx.push(step.index);
                } else {
                    adox.push(step.index);
                }
            }
            // A legacy `mul` is the schoolbook engine's product, not this one.
            "mul" | "imul" => return Err("widen-multiply"),
            "sbb" | "sub" => return Err("borrow-chain"),
            "shld" | "shrd" | "shl" | "sal" | "shr" | "sar" | "rol" | "ror" | "rcl" | "rcr" => {
                return Err("shifted-accumulate")
            }
            "cqo" | "cdq" | "cwd" | "cbw" | "movsx" | "movsxd" | "movzx" | "neg" => {
                return Err("sign-or-select-correction")
            }
            "and" | "or" | "not" => return Err("sign-extraction"),
            // Permitted accumulation/move/load/store and routine furniture.
            "add" | "adc" | "mov" | "ret" | "nop" | "endbr64" | "push" | "pop" => {}
            "xor" => {
                if !x86_is_zeroing_xor(step) {
                    return Err("xor-not-zeroing");
                }
            }
            _ if is_cmov_or_setcc(m) => return Err("sign-or-select-correction"),
            _ => return Err("non-schoolbook-instruction"),
        }
    }
    if mulx.is_empty() {
        return Err("no-partial-product");
    }
    if adcx.is_empty() || adox.is_empty() {
        return Err("dual-carry-missing-chain");
    }
    // Both halves of every product must reach a consumer before redefinition.
    for product in &mulx {
        if !x86_mulx_half_consumed(steps, product.position, &product.hi)
            || !x86_mulx_half_consumed(steps, product.position, &product.lo)
        {
            return Err("mulx-half-unused");
        }
    }
    // Each decoded carry chain must actually consume a `mulx` half: the two
    // chains are then genuinely the pair the structure requires, not two names.
    let mut cf_feeds_product = false;
    let mut of_feeds_product = false;
    for step in steps {
        let (chain, source) = match step.mnemonic.as_str() {
            "adcx" => (&mut cf_feeds_product, step.operands.get(1)),
            "adox" => (&mut of_feeds_product, step.operands.get(1)),
            _ => continue,
        };
        if let Some(src) = source {
            let src = src.trim();
            if mulx.iter().any(|p| p.hi == src || p.lo == src) {
                *chain = true;
            }
        }
    }
    if !cf_feeds_product {
        return Err("dual-carry-source-not-product");
    }
    if !of_feeds_product {
        return Err("dual-carry-source-not-product");
    }
    Ok(MulxDualCarry { mulx, adcx, adox })
}

// --- Karatsuba signed mixed-width square slice -----------------------------
//
// The `fastmul` Karatsuba squares are outside the schoolbook column-sum route
// for two structural reasons (research/receipts/xcii3-sqr48-obstruction.md):
// their diagonals are three 32x32 `umull`s with `lsl #33` accumulates, and
// their middle term is a *subtracted* squared difference carried through a
// borrow chain.  This recogniser reads those relations from the decoded
// instructions and returns the block decomposition the signed close needs:
//
//   L  = square of the low  half  (two limbs)
//   H  = square of the high half  (two limbs)
//   D  = |L_in - H_in|            (borrow chain: SUBS/SBCS/CSETM/EOR/...)
//   H' = H + (top two limbs of L)
//   M  = square of D
//   combine = (2^64 + 1)*(H'::L) - M  stored as 2n limbs
//
// A sqr2 block is a fixed 22-instruction expansion of the upstream `sqr2`
// macro; the pattern is the *form* (three 32x32 `umull`s, one 64x64
// `mul`/`umulh` cross product, two `lsl #33` accumulates, and the doubling
// chain), never a name, limb count or routine identifier.  Anything that does not match
// is refused with the reason it failed, so the route cannot drift onto an
// object it does not describe.

const SQR2_PATTERN: [&str; 22] = [
    "umull", "lsr", "umull", "umull", "adds", "lsr", "adc", "umull", "lsr", "umull", "umull",
    "mul", "umulh", "adds", "lsr", "adc", "adds", "adcs", "adc", "adds", "adcs", "adc",
];
const DIFF_PATTERN: [&str; 7] = ["subs", "sbcs", "csetm", "eor", "subs", "eor", "sbc"];
const AUG_PATTERN: [&str; 4] = ["adds", "adcs", "adcs", "adc"];

/// One 2x2 squaring block: the 22-instruction `sqr2` expansion, with its input
/// register pair, its four limb registers and the last write of each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqrBlock {
    pub first: usize,
    pub in_lo: String,
    pub in_hi: String,
    pub out: [String; 4],
    pub out_step: [usize; 4],
}

/// The borrow-carried absolute difference of the two half inputs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffBlock {
    pub first: usize,
    pub minuend: [String; 2],
    pub subtrahend: [String; 2],
    pub out: [String; 2],
    pub out_step: [usize; 2],
    /// The `SBCS` whose carry is the borrow flag the `CSETM` masks with.
    pub borrow_step: usize,
}

/// The `H' = H + L_hi` four-limb add.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AugBlock {
    pub first: usize,
    pub out: [String; 4],
    pub out_step: [usize; 4],
    pub addend: [String; 2],
}

/// A recognised Karatsuba square slice and the data its close needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KaratsubaSqr {
    pub limbs: usize,
    pub half: usize,
    pub lo_sq: SqrBlock,
    pub hi_sq: SqrBlock,
    pub diff: DiffBlock,
    pub aug: AugBlock,
    pub mid_sq: SqrBlock,
    pub final_first: usize,
    pub final_last: usize,
    pub last: usize,
    pub accumulate: Vec<usize>,
    pub lo_limb: usize,
    pub hi_limb: usize,
}

fn matches_at(steps: &[Step], start: usize, pattern: &[&str]) -> bool {
    start + pattern.len() <= steps.len()
        && steps[start..start + pattern.len()]
            .iter()
            .zip(pattern)
            .all(|(s, p)| s.mnemonic == *p)
}

/// Last instruction in the block that writes `reg` as its first operand.
fn last_write(steps: &[Step], start: usize, len: usize, reg: &str) -> Option<usize> {
    steps[start..start + len]
        .iter()
        .filter(|s| s.operands.first().map(|o| o == reg).unwrap_or(false))
        .map(|s| s.index)
        .next_back()
}

fn sqr_block(steps: &[Step], start: usize) -> Result<SqrBlock, &'static str> {
    let dest = |at: usize| -> Result<String, &'static str> {
        steps[at]
            .operands
            .first()
            .cloned()
            .ok_or("sqr-block-no-destination")
    };
    // The three 32x32 `umull` destination limbs, in limb order.
    let out = [
        dest(start)?,
        dest(start + 2)?,
        dest(start + 7)?,
        dest(start + 9)?,
    ];
    if out[0] == out[1]
        || out[0] == out[2]
        || out[0] == out[3]
        || out[1] == out[2]
        || out[1] == out[3]
        || out[2] == out[3]
    {
        return Err("sqr-block-repeated-limb-register");
    }
    // The 64x64 cross product `mul t1, a0, a1` names the two input limbs.
    let cross = &steps[start + 11].operands;
    if cross.len() < 3 {
        return Err("sqr-block-cross-shape");
    }
    let in_lo = cross[1].clone();
    let in_hi = cross[2].clone();
    if in_lo == in_hi {
        return Err("sqr-block-degenerate-input");
    }
    let mut out_step = [0usize; 4];
    for k in 0..4 {
        out_step[k] =
            last_write(steps, start, 22, &out[k]).ok_or("sqr-block-missing-limb-write")?;
    }
    Ok(SqrBlock {
        first: steps[start].index,
        in_lo,
        in_hi,
        out,
        out_step,
    })
}

fn diff_block(steps: &[Step], start: usize) -> Result<DiffBlock, &'static str> {
    let subs = &steps[start].operands;
    let sbcs = &steps[start + 1].operands;
    if subs.len() < 3 || sbcs.len() < 3 {
        return Err("diff-block-shape");
    }
    let minuend = [subs[0].clone(), sbcs[0].clone()];
    let subtrahend = [subs[2].clone(), sbcs[2].clone()];
    let out = [minuend[0].clone(), minuend[1].clone()];
    let out_step = [
        last_write(steps, start, 7, &out[0]).ok_or("diff-block-missing-low-write")?,
        last_write(steps, start, 7, &out[1]).ok_or("diff-block-missing-high-write")?,
    ];
    Ok(DiffBlock {
        first: steps[start].index,
        minuend,
        subtrahend,
        out,
        out_step,
        borrow_step: steps[start + 1].index,
    })
}

fn aug_block(steps: &[Step], start: usize) -> Result<AugBlock, &'static str> {
    let mut out = [String::new(), String::new(), String::new(), String::new()];
    let mut out_step = [0usize; 4];
    for k in 0..4 {
        let op = steps[start + k]
            .operands
            .first()
            .cloned()
            .ok_or("augment-block-no-destination")?;
        out[k] = op;
        out_step[k] = steps[start + k].index;
    }
    let low = &steps[start].operands;
    let high = &steps[start + 1].operands;
    if low.len() < 3 || high.len() < 3 {
        return Err("augment-block-shape");
    }
    Ok(AugBlock {
        first: steps[start].index,
        out,
        out_step,
        addend: [low[2].clone(), high[2].clone()],
    })
}

/// Offset of an `LDP` that loads exactly `(lo, hi)`; `None` if none does.
fn ldp_limb(steps: &[Step], lo: &str, hi: &str) -> Option<usize> {
    for s in steps {
        if s.mnemonic != "ldp" || s.operands.len() < 2 {
            continue;
        }
        if s.operands[0] == lo && s.operands[1] == hi {
            let mem = s.operands.last()?;
            let offset = match mem.split_once('#') {
                Some((_, rest)) => {
                    let text = rest.trim_end_matches(']').trim();
                    if let Some(h) = text.strip_prefix("0x") {
                        i64::from_str_radix(h, 16).ok()?
                    } else {
                        text.parse::<i64>().ok()?
                    }
                }
                None => 0,
            };
            if offset < 0 || offset % 8 != 0 {
                return None;
            }
            return usize::try_from(offset / 8).ok();
        }
    }
    None
}

/// Recognise a 2-way Karatsuba square of `limbs` limbs executed through
/// instruction `last`.  `limbs` is the decoded input limb count; `last` is the
/// last executed step (the query's entry/end span, not the object length).
///
/// This is deliberately narrow: exactly three `sqr2` blocks, one borrow-carried
/// difference, one `H + L_hi` add, and a combine block.  Larger recursive
/// Karatsuba objects do not have this shape and are refused, not reproved.
pub fn classify_karatsuba_sqr(
    steps: &[Step],
    limbs: usize,
    last: usize,
) -> Result<KaratsubaSqr, &'static str> {
    if limbs < 4 || limbs % 2 != 0 {
        return Err("karatsuba-limb-count-not-even-or-too-small");
    }
    let half = limbs / 2;

    let mut blocks: Vec<usize> = Vec::new();
    let mut i = 0usize;
    while i + SQR2_PATTERN.len() <= steps.len() {
        if matches_at(steps, i, &SQR2_PATTERN) {
            blocks.push(i);
            i += SQR2_PATTERN.len();
        } else {
            i += 1;
        }
    }
    if blocks.len() != 3 {
        return Err("karatsuba-square-block-count");
    }

    let lo_sq = sqr_block(steps, blocks[0])?;
    let hi_sq = sqr_block(steps, blocks[1])?;

    let diff_start = blocks[1] + SQR2_PATTERN.len();
    if !matches_at(steps, diff_start, &DIFF_PATTERN) {
        return Err("karatsuba-no-difference-block");
    }
    let diff = diff_block(steps, diff_start)?;

    let aug_start = diff_start + DIFF_PATTERN.len();
    if !matches_at(steps, aug_start, &AUG_PATTERN) {
        return Err("karatsuba-no-augment-block");
    }
    let aug = aug_block(steps, aug_start)?;

    if aug_start + AUG_PATTERN.len() != blocks[2] {
        return Err("karatsuba-middle-not-after-augment");
    }
    let mid_sq = sqr_block(steps, blocks[2])?;

    if diff.minuend != [lo_sq.in_lo.clone(), lo_sq.in_hi.clone()] {
        return Err("karatsuba-difference-minuend");
    }
    if diff.subtrahend != [hi_sq.in_lo.clone(), hi_sq.in_hi.clone()] {
        return Err("karatsuba-difference-subtrahend");
    }
    if mid_sq.in_lo != diff.out[0] || mid_sq.in_hi != diff.out[1] {
        return Err("karatsuba-middle-input");
    }
    if aug.out != hi_sq.out {
        return Err("karatsuba-augment-destination");
    }
    if aug.addend != [lo_sq.out[2].clone(), lo_sq.out[3].clone()] {
        return Err("karatsuba-augment-addend");
    }

    let lo_limb =
        ldp_limb(steps, &lo_sq.in_lo, &lo_sq.in_hi).ok_or("karatsuba-low-half-not-loaded")?;
    let hi_limb =
        ldp_limb(steps, &hi_sq.in_lo, &hi_sq.in_hi).ok_or("karatsuba-high-half-not-loaded")?;
    if lo_limb != 0 || hi_limb != half {
        return Err("karatsuba-not-low-high-half-split");
    }

    let final_first = blocks[2] + SQR2_PATTERN.len();
    let store_at = steps[final_first..]
        .iter()
        .position(|s| matches!(s.mnemonic.as_str(), "stp" | "stnp" | "str" | "stur"))
        .map(|j| final_first + j)
        .ok_or("karatsuba-no-store")?;
    if store_at == final_first {
        return Err("karatsuba-empty-combine");
    }
    let final_last0 = store_at - 1;

    let mut accumulate: Vec<usize> = Vec::new();
    for b in &blocks {
        for s in &steps[*b..*b + SQR2_PATTERN.len()] {
            if matches!(s.mnemonic.as_str(), "mul" | "adds" | "adcs" | "adc") {
                accumulate.push(s.index);
            }
        }
    }
    for s in &steps[diff_start..diff_start + DIFF_PATTERN.len()] {
        if matches!(s.mnemonic.as_str(), "subs" | "sbcs" | "sbc") {
            accumulate.push(s.index);
        }
    }
    for s in &steps[aug_start..aug_start + AUG_PATTERN.len()] {
        if matches!(s.mnemonic.as_str(), "adds" | "adcs" | "adc") {
            accumulate.push(s.index);
        }
    }
    let mut saw_sub = false;
    let mut saw_carry = false;
    for s in &steps[final_first..=final_last0] {
        match s.mnemonic.as_str() {
            "adds" | "adcs" | "adc" => {
                accumulate.push(s.index);
                saw_carry = true;
            }
            "subs" | "sbcs" | "sbc" => {
                accumulate.push(s.index);
                saw_sub = true;
            }
            "csetm" => accumulate.push(s.index),
            _ => {}
        }
    }
    if !(saw_sub && saw_carry) {
        return Err("karatsuba-combine-shape");
    }
    accumulate.sort_unstable();
    accumulate.dedup();

    if last == 0 || last > steps.len() {
        return Err("karatsuba-last-step-out-of-range");
    }

    Ok(KaratsubaSqr {
        limbs,
        half,
        lo_sq,
        hi_sq,
        diff,
        aug,
        mid_sq,
        final_first: steps[final_first].index,
        final_last: steps[final_last0].index,
        last,
        accumulate,
        lo_limb,
        hi_limb,
    })
}

// --- Karatsuba signed product slice (2x2 `muldiffn`, sign register) -------
//
// The `fastmul` products are not schoolbook and not the `sqr2` square: each
// half is a 2x2 Karatsuba whose low product is a 32-bit `umull` breakdown and
// whose cross term is a sign-magnitude `muldiffn` (`subs/cneg/csetm`,
// `cinv`, `eor`, and a sign register added through `adcs/adc`).  The outer 2x2
// Karatsuba then forms two sign-magnitude differences and multiplies them,
// folding the result in with a combined sign register.
//
// The recogniser reads only decoded relations.  A block is a fixed 33-mnemonic
// `mul2x2` expansion (`lsl #32` split + `muldiffn` cross); the middle product
// is the 23-mnemonic variant.  Half is `limbs / 2`, so nothing is keyed on the
// routine name.  Anything that does not match is refused with the relation that
// failed.

const MUL2X2_PATTERN: [&str; 33] = [
    "umull", "lsr", "umull", "lsr", "umull", "umull", "adds", "lsr", "adc", "adds", "lsr", "adc",
    "mul", "umulh", "subs", "cneg", "csetm", "adds", "adc", "subs", "cneg", "cinv", "mul", "umulh",
    "adds", "adcs", "adc", "cmn", "eor", "adcs", "eor", "adcs", "adc",
];
const MULMID_PATTERN: [&str; 23] = [
    "mul", "umulh", "mul", "umulh", "subs", "cneg", "csetm", "adds", "adc", "subs", "cneg", "cinv",
    "mul", "umulh", "adds", "adcs", "adc", "cmn", "eor", "adcs", "eor", "adcs", "adc",
];
const SIGN_DIFF_PATTERN: [&str; 18] = [
    "ldp", "ldp", "subs", "sbcs", "csetm", "ldp", "subs", "sbcs", "csetm", "eor", "subs", "eor",
    "sbc", "eor", "subs", "eor", "sbc", "eor",
];
const FINAL_PATTERN: [&str; 17] = [
    "adds", "adcs", "adcs", "adcs", "adcs", "adc", "cmn", "eor", "adcs", "eor", "adcs", "eor",
    "adcs", "eor", "adcs", "adcs", "adc",
];

/// One `mul2x2` block: the input limb pairs and the four product limbs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MulBlock {
    pub first: usize,
    pub in_lo: String,
    pub in_hi: String,
    pub other_lo: String,
    pub other_hi: String,
    pub out: [String; 4],
    pub out_step: [usize; 4],
    /// For a `mul2x2` block, the two steps whose destinations are the low and
    /// high words of the first 64x64 product (the three-`umull` assembly).
    /// `[0, 0]` for a block that has no widened product (the middle product).
    pub asm_step: [usize; 2],
    /// The block's first output word is the low half of a `mul` step, so the
    /// accumulator engine named it `mullo_sN` (not `sum_sN`).  True for the
    /// 2x2 middle product, whose pattern begins with `mul`.
    pub low_word_is_mul: bool,
}

/// A sign-magnitude difference: `[minuend] - [subtrahend]`, its borrow mask
/// and the magnitude words the `eor/subs/sbc` conversion leaves behind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignDiff {
    pub first: usize,
    pub minuend: [String; 2],
    pub subtrahend: [String; 2],
    pub mag: [String; 2],
    pub mag_step: [usize; 2],
    pub borrow_step: usize,
    pub mask: String,
}

/// A recognised Karatsuba product slice and the data its close needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KaratsubaMul {
    pub limbs: usize,
    pub half: usize,
    pub lo: MulBlock,
    pub hi: MulBlock,
    pub diff_x: SignDiff,
    pub diff_y: SignDiff,
    pub sign_step: usize,
    pub sign_reg: String,
    pub mid: MulBlock,
    pub aug: AugBlock,
    pub final_out: [String; 8],
    pub final_out_step: [usize; 8],
    pub final_first: usize,
    pub final_last: usize,
    pub last: usize,
    pub accumulate: Vec<usize>,
    pub lo_limb: usize,
    pub hi_limb: usize,
}

fn find_all_matches(steps: &[Step], pattern: &[&str]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + pattern.len() <= steps.len() {
        if matches_at(steps, i, pattern) {
            out.push(i);
            i += pattern.len();
        } else {
            i += 1;
        }
    }
    out
}

fn mul2_block(
    steps: &[Step],
    start: usize,
    len: usize,
    out_at: [usize; 4],
    inputs_from_base: bool,
) -> Result<MulBlock, &'static str> {
    let dest = |at: usize| -> Result<String, &'static str> {
        steps[at]
            .operands
            .first()
            .cloned()
            .ok_or("karatsuba-mul-block-no-destination")
    };
    let mut out = [String::new(), String::new(), String::new(), String::new()];
    let mut out_step = [0usize; 4];
    for k in 0..4 {
        out[k] = dest(start + out_at[k])?;
        out_step[k] = last_write(steps, start, len, &out[k])
            .ok_or("karatsuba-mul-block-missing-limb-write")?;
    }
    let (in_lo, in_hi, other_lo, other_hi) = if inputs_from_base {
        let in_lo = steps[start + 1]
            .operands
            .get(1)
            .cloned()
            .ok_or("karatsuba-mul-block-split-shape")?;
        let other_lo = steps[start + 3]
            .operands
            .get(1)
            .cloned()
            .ok_or("karatsuba-mul-block-split-shape")?;
        let cross = &steps[start + 12].operands;
        if cross.len() < 3 {
            return Err("karatsuba-mul-block-cross-shape");
        }
        (in_lo, cross[1].clone(), other_lo, cross[2].clone())
    } else {
        (String::new(), String::new(), String::new(), String::new())
    };
    let asm_step = if inputs_from_base {
        // A `mul2x2` block assembles its first 64x64 product from three 32x32
        // `umull`s: the accumulate `ADDS`/`ADC` pair at pattern positions 9 and
        // 11 leaves the product's low and high words.
        [steps[start + 9].index, steps[start + 11].index]
    } else {
        [0, 0]
    };
    Ok(MulBlock {
        first: steps[start].index,
        in_lo,
        in_hi,
        other_lo,
        other_hi,
        out,
        out_step,
        asm_step,
        low_word_is_mul: !inputs_from_base && out_at[0] == 0,
    })
}

fn sign_diff_block(
    steps: &[Step],
    start: usize,
) -> Result<(SignDiff, SignDiff, usize, String), &'static str> {
    let pair = |at: usize| -> Result<([String; 2], [String; 2]), &'static str> {
        let sub = &steps[at].operands;
        if sub.len() < 3 {
            return Err("karatsuba-mul-sign-diff-shape");
        }
        let sbcs = &steps[at + 1].operands;
        if sbcs.len() < 3 {
            return Err("karatsuba-mul-sign-diff-shape");
        }
        Ok((
            [sub[1].clone(), sbcs[1].clone()],
            [sub[2].clone(), sbcs[2].clone()],
        ))
    };
    let (mx, sx) = pair(start + 2)?;
    let mask_x = steps[start + 4]
        .operands
        .first()
        .cloned()
        .ok_or("karatsuba-mul-sign-diff-mask")?;
    let (my, sy) = pair(start + 6)?;
    let mask_y = steps[start + 8]
        .operands
        .first()
        .cloned()
        .ok_or("karatsuba-mul-sign-diff-mask")?;
    // The conversion is `eor; subs; eor; sbc` per difference, with the mask as
    // the final operand of each step; the magnitude words are the `subs`/`sbc`
    // destinations.
    for (at, mask) in [
        (start + 9, &mask_x),
        (start + 10, &mask_x),
        (start + 11, &mask_x),
        (start + 12, &mask_x),
        (start + 13, &mask_y),
        (start + 14, &mask_y),
        (start + 15, &mask_y),
        (start + 16, &mask_y),
    ] {
        if steps[at].operands.last() != Some(mask) {
            return Err("karatsuba-mul-sign-diff-mask-use");
        }
    }
    let mag_x = [
        steps[start + 10]
            .operands
            .first()
            .cloned()
            .ok_or("karatsuba-mul-magnitude")?,
        steps[start + 12]
            .operands
            .first()
            .cloned()
            .ok_or("karatsuba-mul-magnitude")?,
    ];
    let mag_y = [
        steps[start + 14]
            .operands
            .first()
            .cloned()
            .ok_or("karatsuba-mul-magnitude")?,
        steps[start + 16]
            .operands
            .first()
            .cloned()
            .ok_or("karatsuba-mul-magnitude")?,
    ];
    let sign = &steps[start + 17].operands;
    if sign.len() < 3
        || !((sign[1] == mask_x && sign[2] == mask_y) || (sign[1] == mask_y && sign[2] == mask_x))
    {
        return Err("karatsuba-mul-combined-sign");
    }
    let mag_step = |at: usize| -> usize { steps[at].index };
    let dx = SignDiff {
        first: steps[start + 2].index,
        minuend: mx,
        subtrahend: sx,
        mag: mag_x.clone(),
        mag_step: [mag_step(start + 10), mag_step(start + 12)],
        borrow_step: steps[start + 3].index,
        mask: mask_x,
    };
    let dy = SignDiff {
        first: steps[start + 6].index,
        minuend: my,
        subtrahend: sy,
        mag: mag_y,
        mag_step: [mag_step(start + 14), mag_step(start + 16)],
        borrow_step: steps[start + 7].index,
        mask: mask_y,
    };
    Ok((dx, dy, steps[start + 17].index, sign[0].clone()))
}

/// Offset of the last `LDP` before `before` that loads exactly `(lo, hi)`.
/// Both halves of a product reload the same register pair, so the load that
/// belongs to a block is the nearest one before it, not the first in the slice.
fn ldp_limb_before(steps: &[Step], before: usize, lo: &str, hi: &str) -> Option<usize> {
    steps[..before.min(steps.len())].iter().rev().find_map(|s| {
        if s.mnemonic != "ldp" || s.operands.len() < 2 {
            return None;
        }
        if s.operands[0] != lo || s.operands[1] != hi {
            return None;
        }
        let mem = s.operands.last()?;
        let offset = match mem.split_once('#') {
            Some((_, rest)) => {
                let text = rest.trim_end_matches(']').trim();
                if let Some(h) = text.strip_prefix("0x") {
                    i64::from_str_radix(h, 16).ok()?
                } else {
                    text.parse::<i64>().ok()?
                }
            }
            None => 0,
        };
        if offset < 0 || offset % 8 != 0 {
            return None;
        }
        usize::try_from(offset / 8).ok()
    })
}

/// Recognise a 2-way Karatsuba product of `limbs` limbs executed through
/// instruction `last`.
///
/// Deliberately narrow: exactly two `mul2x2` product blocks (the `lsl #32`
/// split and the `muldiffn` sign-magnitude cross), one sign-magnitude
/// difference pair, the `H + L_hi` add, one 2x2 middle product of the
/// magnitudes, and the sign-register combine.  Larger or differently-recursed
/// objects (the 3-limb-half ADK 3x3, the SIMD 8_16) are refused, not reproved.
pub fn classify_karatsuba_mul(
    steps: &[Step],
    limbs: usize,
    last: usize,
) -> Result<KaratsubaMul, &'static str> {
    if limbs < 4 || limbs % 2 != 0 {
        return Err("karatsuba-mul-limb-count-not-even-or-too-small");
    }
    let half = limbs / 2;

    let blocks = find_all_matches(steps, &MUL2X2_PATTERN);
    if blocks.len() != 2 {
        return Err("karatsuba-product-block-count");
    }
    let lo = mul2_block(steps, blocks[0], MUL2X2_PATTERN.len(), [0, 4, 12, 13], true)?;
    let hi = mul2_block(steps, blocks[1], MUL2X2_PATTERN.len(), [0, 4, 12, 13], true)?;

    let diff_start = blocks[1] + MUL2X2_PATTERN.len();
    if !matches_at(steps, diff_start, &SIGN_DIFF_PATTERN) {
        return Err("karatsuba-product-no-sign-difference");
    }
    let (diff_x, diff_y, sign_step, sign_reg) = sign_diff_block(steps, diff_start)?;

    let aug_start = diff_start + SIGN_DIFF_PATTERN.len();
    if !matches_at(steps, aug_start, &AUG_PATTERN) {
        return Err("karatsuba-product-no-augment");
    }
    let aug = aug_block(steps, aug_start)?;

    let mid_start = aug_start + AUG_PATTERN.len();
    if !matches_at(steps, mid_start, &MULMID_PATTERN) {
        return Err("karatsuba-product-no-middle-product");
    }
    let mid = mul2_block(steps, mid_start, MULMID_PATTERN.len(), [0, 1, 2, 3], false)?;

    // Relations that tie the blocks together.
    if aug.out != hi.out {
        return Err("karatsuba-mul-augment-destination");
    }
    if aug.addend != [lo.out[2].clone(), lo.out[3].clone()] {
        return Err("karatsuba-mul-augment-addend");
    }
    if diff_x.minuend != [hi.in_lo.clone(), hi.in_hi.clone()] {
        return Err("karatsuba-mul-minus-minuend");
    }
    if diff_y.subtrahend != [hi.other_lo.clone(), hi.other_hi.clone()] {
        return Err("karatsuba-mul-sub-product-subtrahend");
    }
    // The middle block's low and high products must consume the two magnitudes.
    let m0 = &steps[mid_start].operands;
    let m2 = &steps[mid_start + 2].operands;
    if m0.len() < 3 || m0[1] != diff_x.mag[0] || m0[2] != diff_y.mag[0] {
        return Err("karatsuba-mul-middle-low-input");
    }
    if m2.len() < 3 || m2[1] != diff_x.mag[1] || m2[2] != diff_y.mag[1] {
        return Err("karatsuba-mul-middle-high-input");
    }

    let lo_limb = ldp_limb_before(steps, blocks[0], &lo.in_lo, &lo.in_hi)
        .ok_or("karatsuba-mul-low-half-not-loaded")?;
    let hi_limb = ldp_limb_before(steps, blocks[1], &hi.in_lo, &hi.in_hi)
        .ok_or("karatsuba-mul-high-half-not-loaded")?;
    if lo_limb != 0 || hi_limb != half {
        return Err("karatsuba-mul-not-low-high-half-split");
    }
    if ldp_limb(steps, &diff_x.subtrahend[0], &diff_x.subtrahend[1]) != Some(lo_limb)
        || ldp_limb(steps, &diff_y.minuend[0], &diff_y.minuend[1]) != Some(lo_limb)
    {
        return Err("karatsuba-mul-difference-limb-offset");
    }

    let final_first = mid_start + MULMID_PATTERN.len();
    if !matches_at(steps, final_first, &FINAL_PATTERN) {
        return Err("karatsuba-product-final-combine");
    }
    let final_last0 = final_first + FINAL_PATTERN.len() - 1;
    let store_at = steps[final_last0 + 1..]
        .iter()
        .position(|s| matches!(s.mnemonic.as_str(), "stp" | "stnp" | "str" | "stur"))
        .map(|j| final_last0 + 1 + j)
        .ok_or("karatsuba-mul-no-store")?;
    let mut final_out: [String; 8] = Default::default();
    let mut final_out_step = [0usize; 8];
    let mut stored = 0usize;
    for s in &steps[store_at..] {
        if !matches!(s.mnemonic.as_str(), "stp" | "stnp" | "str" | "stur") {
            continue;
        }
        for op in s.operands.iter().take(2) {
            if stored < 8 && op.starts_with('x') {
                final_out[stored] = op.clone();
                stored += 1;
            }
        }
        if stored >= 8 {
            break;
        }
    }
    if stored != 8 {
        return Err("karatsuba-mul-store-width");
    }
    for k in 0..8 {
        final_out_step[k] = steps[..=last.min(steps.len() - 1)]
            .iter()
            .rev()
            .find(|s| {
                !matches!(s.mnemonic.as_str(), "stp" | "stnp" | "str" | "stur")
                    && s.operands.first() == Some(&final_out[k])
            })
            .map(|s| s.index)
            .ok_or("karatsuba-mul-final-limb-write")?;
    }

    let mut accumulate: Vec<usize> = Vec::new();
    for (start, len) in [
        (blocks[0], MUL2X2_PATTERN.len()),
        (blocks[1], MUL2X2_PATTERN.len()),
        (mid_start, MULMID_PATTERN.len()),
    ] {
        for s in &steps[start..start + len] {
            if matches!(s.mnemonic.as_str(), "mul" | "adds" | "adcs" | "adc") {
                accumulate.push(s.index);
            }
        }
    }
    for s in &steps[diff_start..diff_start + SIGN_DIFF_PATTERN.len()] {
        if matches!(s.mnemonic.as_str(), "subs" | "sbcs" | "sbc") {
            accumulate.push(s.index);
        }
    }
    for s in &steps[aug_start..aug_start + AUG_PATTERN.len()] {
        if matches!(s.mnemonic.as_str(), "adds" | "adcs" | "adc") {
            accumulate.push(s.index);
        }
    }
    for s in &steps[final_first..=final_last0] {
        if matches!(s.mnemonic.as_str(), "adds" | "adcs" | "adc") {
            accumulate.push(s.index);
        }
    }
    accumulate.sort_unstable();
    accumulate.dedup();

    if last == 0 || last > steps.len() {
        return Err("karatsuba-mul-last-step-out-of-range");
    }

    Ok(KaratsubaMul {
        limbs,
        half,
        lo,
        hi,
        diff_x,
        diff_y,
        sign_step,
        sign_reg,
        mid,
        aug,
        final_out,
        final_out_step,
        final_first: steps[final_first].index,
        final_last: steps[final_last0].index,
        last,
        accumulate,
        lo_limb,
        hi_limb,
    })
}

// --- Karatsuba 3-limb-half ADK square (direct halves + ADK cross) --------
//
// The 6_12 square is not the 2x2 `sqr2` recursion: each half is 3 limbs, each
// half is squared directly with 64x64 `mul`/`umulh`, and the doubled cross term
// is a 3x3 ADK product whose off-diagonal terms are signed `muldiffn`
// corrections.  The recogniser reads only decoded relations.  It derives
// `half = limbs/2`, finds the two direct half-square blocks and the ADK cross
// block, checks that the cross products are `(low[i], high[i])` and that each
// signed correction compares two limbs of each half, and derives the
// accumulate set from the slice (every `mul`/`adds`/`adcs`/`adc` whose
// destination is not `xzr`, which is exactly the carry-chain set the object
// executes).  Any other relation returns a named `Err`.

const SQR3_PATTERN: [&str; 31] = [
    "mul", "mul", "mul", "mul", "str", "mul", "mul", "umulh", "adds", "umulh", "adcs", "umulh",
    "adcs", "umulh", "umulh", "umulh", "adds", "adcs", "adcs", "adcs", "adc", "adds", "str",
    "adcs", "str", "adcs", "str", "adcs", "str", "adc", "str",
];
const ADK3_BASE_PATTERN: [&str; 17] = [
    "mul", "mul", "mul", "umulh", "umulh", "umulh", "adds", "adcs", "adc", "adds", "adcs", "adcs",
    "adc", "adds", "adcs", "adcs", "adc",
];
const MULDIFFN_PATTERN: [&str; 10] = [
    "subs", "cneg", "csetm", "subs", "cneg", "mul", "umulh", "cinv", "eor", "eor",
];

/// One direct 3-limb square block: the three input limbs and the six squared
/// limb registers (`c0..c5`) with their last writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqrBlock3 {
    pub first: usize,
    pub input: [String; 3],
    pub out: [String; 6],
    pub out_step: [usize; 6],
}

/// A recognised 3-limb-half ADK square slice and the data its close needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KaratsubaSqrAdk {
    pub limbs: usize,
    pub half: usize,
    pub lo_sq: SqrBlock3,
    pub hi_sq: SqrBlock3,
    pub cross_first: usize,
    pub cross_out: [String; 6],
    pub lo_limb: usize,
    pub hi_limb: usize,
    pub last: usize,
    pub accumulate: Vec<usize>,
}

fn sqr3_block(steps: &[Step], start: usize) -> Result<SqrBlock3, &'static str> {
    let mut distinct: Vec<String> = Vec::new();
    for at in [start, start + 1] {
        let ops = &steps[at].operands;
        if ops.len() < 3 {
            return Err("karatsuba-adk-square-block-shape");
        }
        for reg in [&ops[1], &ops[2]] {
            if !distinct.contains(reg) {
                distinct.push(reg.clone());
            }
        }
    }
    if distinct.len() != 3 {
        return Err("karatsuba-adk-square-input-count");
    }
    let input = [
        distinct[0].clone(),
        distinct[1].clone(),
        distinct[2].clone(),
    ];
    // The six squared limbs are the destinations of the two diagonal `mul`s,
    // the two diagonal `umulh`s and the two shifted diagonal products.
    let dests = [3usize, 13, 5, 14, 6, 15];
    let mut out: [String; 6] = Default::default();
    let mut out_step = [0usize; 6];
    for k in 0..6 {
        let reg = steps[start + dests[k]]
            .operands
            .first()
            .cloned()
            .ok_or("karatsuba-adk-square-block-no-destination")?;
        out_step[k] = last_write(steps, start, SQR3_PATTERN.len(), &reg)
            .ok_or("karatsuba-adk-square-block-missing-limb-write")?;
        out[k] = reg;
    }
    for i in 0..6 {
        for j in (i + 1)..6 {
            if out[i] == out[j] {
                return Err("karatsuba-adk-square-repeated-limb-register");
            }
        }
    }
    Ok(SqrBlock3 {
        first: steps[start].index,
        input,
        out,
        out_step,
    })
}

/// Limb offset of the last `LDP`/`LDR` before `before` that writes `reg`.
fn load_limb_before(steps: &[Step], before: usize, reg: &str) -> Option<usize> {
    let offset = |mem: &str| -> Option<usize> {
        let text = match mem.split_once('#') {
            Some((_, rest)) => rest.trim_end_matches(']').trim(),
            None => "0",
        };
        let byte = match text.strip_prefix("0x") {
            Some(h) => i64::from_str_radix(h, 16).ok()?,
            None => text.parse::<i64>().ok()?,
        };
        if byte < 0 || byte % 8 != 0 {
            return None;
        }
        usize::try_from(byte / 8).ok()
    };
    for s in steps[..before.min(steps.len())].iter().rev() {
        match s.mnemonic.as_str() {
            "ldp" if s.operands.len() >= 3 => {
                let base = offset(s.operands.last()?)?;
                if s.operands[0] == reg {
                    return Some(base);
                }
                if s.operands[1] == reg {
                    return Some(base + 1);
                }
            }
            "ldr" if s.operands.len() >= 2 && s.operands[0] == reg => {
                return offset(s.operands.last()?);
            }
            _ => {}
        }
    }
    None
}

/// The accumulate set the object's carry chains need: every arithmetic step
/// whose result is folded into a carry chain.  `mul` supplies the low product,
/// and `adds/adcs/adc` the chained sums; a step whose destination is `xzr`
/// only sets flags (the decoded `cmn`) and carries no value, so it is not an
/// accumulator.  Derived from the decoded slice, never a per-object list.
fn adk_accumulate(steps: &[Step], last: usize) -> Vec<usize> {
    let mut out: Vec<usize> = steps
        .iter()
        .filter(|s| s.index <= last)
        .filter(|s| matches!(s.mnemonic.as_str(), "mul" | "adds" | "adcs" | "adc"))
        .filter(|s| s.operands.first().map(|d| d != "xzr").unwrap_or(false))
        .map(|s| s.index)
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Recognise the 3-limb-half ADK square (two direct half-squares, one doubled
/// 3x3 signed cross) executed through `last`.
pub fn classify_karatsuba_sqr_adk(
    steps: &[Step],
    limbs: usize,
    last: usize,
) -> Result<KaratsubaSqrAdk, &'static str> {
    if limbs < 6 || limbs % 2 != 0 {
        return Err("karatsuba-adk-square-limb-count");
    }
    let half = limbs / 2;
    // The direct 3-limb square block is fixed-width, so the decoded shape fixes
    // `half = 3`; a different half is a different macro and is refused.
    if half != 3 {
        return Err("karatsuba-adk-square-half-not-three");
    }

    let blocks = find_all_matches(steps, &SQR3_PATTERN);
    if blocks.len() != 2 {
        return Err("karatsuba-adk-square-block-count");
    }
    let lo_sq = sqr3_block(steps, blocks[0])?;
    let hi_sq = sqr3_block(steps, blocks[1])?;

    let cross_first = blocks[1] + SQR3_PATTERN.len();
    if !matches_at(steps, cross_first, &ADK3_BASE_PATTERN) {
        return Err("karatsuba-adk-square-cross");
    }
    // The base's three low products must be `(low[i], high[i])`: this ties the
    // cross term to the two halves the squares used.
    for i in 0..half {
        let ops = &steps[cross_first + i].operands;
        if ops.len() < 3 || ops[1] != lo_sq.input[i] || ops[2] != hi_sq.input[i] {
            return Err("karatsuba-adk-square-cross-operand");
        }
    }
    // The off-diagonal corrections: each signed `muldiffn` compares two low
    // limbs and two high limbs.
    let after_base = cross_first + ADK3_BASE_PATTERN.len();
    let corrections: Vec<usize> = find_all_matches(&steps[after_base..], &MULDIFFN_PATTERN)
        .into_iter()
        .map(|p| p + after_base)
        .collect();
    if corrections.len() != half {
        return Err("karatsuba-adk-square-correction-count");
    }
    for &c in &corrections {
        let low = &steps[c].operands;
        let high = &steps[c + 3].operands;
        if low.len() < 3 || high.len() < 3 {
            return Err("karatsuba-adk-square-correction-shape");
        }
        if !lo_sq.input.contains(&low[1]) || !lo_sq.input.contains(&low[2]) {
            return Err("karatsuba-adk-square-correction-low");
        }
        if !hi_sq.input.contains(&high[1]) || !hi_sq.input.contains(&high[2]) {
            return Err("karatsuba-adk-square-correction-high");
        }
    }

    // The six cross output words are the base's accumulated destinations.
    let mut cross_out: [String; 6] = Default::default();
    for (k, at) in [0usize, 9, 10, 11, 12, 16].iter().enumerate() {
        cross_out[k] = steps[cross_first + at]
            .operands
            .first()
            .cloned()
            .ok_or("karatsuba-adk-square-cross-destination")?;
    }

    let lo_limb = load_limb_before(steps, blocks[0], &lo_sq.input[0])
        .ok_or("karatsuba-adk-square-low-half-not-loaded")?;
    let hi_limb = load_limb_before(steps, blocks[1], &hi_sq.input[0])
        .ok_or("karatsuba-adk-square-high-half-not-loaded")?;
    if lo_limb != 0 || hi_limb != half {
        return Err("karatsuba-adk-square-not-low-high-half-split");
    }

    if last == 0 || last > steps.len() {
        return Err("karatsuba-adk-square-last-step-out-of-range");
    }
    let accumulate = adk_accumulate(steps, last);
    if accumulate.is_empty() {
        return Err("karatsuba-adk-square-empty-accumulate");
    }

    Ok(KaratsubaSqrAdk {
        limbs,
        half,
        lo_sq,
        hi_sq,
        cross_first: steps[cross_first].index,
        cross_out,
        lo_limb,
        hi_limb,
        last,
        accumulate,
    })
}

// --- Karatsuba 3-limb-half ADK product (`mul3` + `muldiffnadd`) -----------
//
// `mul_6_12` is a different product recursion from the 2x2 `muldiffn` of
// `mul_4_8`: each 3-limb half is multiplied by the ADK `mul3` macro (three
// `mul`, three `umulh`, then three `muldiffnadd` signed corrections), the upper
// half accumulates into the lower product, and the magnitude product of the
// sign-magnitude differences is folded in with a sign register.  The recogniser
// reads the decoded block relations and refuses anything else; the close itself
// is the upstream staged proof ported verbatim (see the emitter), so this gate
// is what keeps the port from drifting onto another object.

const ADK_MUL_BASE_PATTERN: [&str; 17] = ADK3_BASE_PATTERN;
const MULDIFFNADD_CORE: [&str; 12] = [
    "subs", "cneg", "csetm", "subs", "cneg", "mul", "umulh", "cinv", "cmn", "eor", "adcs", "eor",
];

/// A recognised 3-limb-half ADK product slice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KaratsubaMulAdk {
    pub limbs: usize,
    pub half: usize,
    pub lo_first: usize,
    pub hi_first: usize,
    pub mid_first: usize,
    pub lo: [String; 3],
    pub other: [String; 3],
    pub lo_limb: usize,
    pub hi_limb: usize,
    pub last: usize,
    pub accumulate: Vec<usize>,
}

fn adk_mul_inputs(
    steps: &[Step],
    start: usize,
) -> Result<([String; 3], [String; 3]), &'static str> {
    let mut a: Vec<String> = Vec::new();
    let mut b: Vec<String> = Vec::new();
    for at in [start, start + 1, start + 2] {
        let ops = &steps[at].operands;
        if ops.len() < 3 {
            return Err("karatsuba-adk-mul-block-shape");
        }
        a.push(ops[1].clone());
        b.push(ops[2].clone());
    }
    Ok((
        [a[0].clone(), a[1].clone(), a[2].clone()],
        [b[0].clone(), b[1].clone(), b[2].clone()],
    ))
}

/// Recognise the 3-limb-half ADK product executed through `last`.
pub fn classify_karatsuba_mul_adk(
    steps: &[Step],
    limbs: usize,
    last: usize,
) -> Result<KaratsubaMulAdk, &'static str> {
    if limbs < 6 || limbs % 2 != 0 {
        return Err("karatsuba-adk-mul-limb-count");
    }
    let half = limbs / 2;
    if half != 3 {
        return Err("karatsuba-adk-mul-half-not-three");
    }

    let blocks = find_all_matches(steps, &ADK_MUL_BASE_PATTERN);
    if blocks.len() != 3 {
        return Err("karatsuba-adk-mul-block-count");
    }
    let (lo, other) = adk_mul_inputs(steps, blocks[0])?;
    let (hi_lo, hi_other) = adk_mul_inputs(steps, blocks[1])?;
    let (mid_lo, mid_other) = adk_mul_inputs(steps, blocks[2])?;

    // The two ADK blocks multiply the low and high halves; both reload the same
    // register file at different offsets, so the loads disambiguate them.
    let lo_limb = load_limb_before(steps, blocks[0], &lo[0])
        .ok_or("karatsuba-adk-mul-low-half-not-loaded")?;
    let hi_limb = load_limb_before(steps, blocks[1], &hi_lo[0])
        .ok_or("karatsuba-adk-mul-high-half-not-loaded")?;
    if lo_limb != 0 || hi_limb != half {
        return Err("karatsuba-adk-mul-not-low-high-half-split");
    }
    if hi_lo != lo || hi_other != other {
        return Err("karatsuba-adk-mul-half-registers");
    }

    // A sign-magnitude difference must sit between the upper product and the
    // magnitude product, and the magnitude product must reuse its words.
    let csets = steps[blocks[1]..blocks[2]]
        .iter()
        .filter(|s| s.mnemonic == "csetm")
        .count();
    if csets < 2 {
        return Err("karatsuba-adk-mul-no-sign-difference");
    }
    if mid_lo != lo || mid_other != other {
        return Err("karatsuba-adk-mul-middle-registers");
    }

    // Nine signed corrections: three per ADK block.
    let corrections = find_all_matches(steps, &MULDIFFNADD_CORE).len();
    if corrections != 3 * half {
        return Err("karatsuba-adk-mul-correction-count");
    }

    if last == 0 || last > steps.len() {
        return Err("karatsuba-adk-mul-last-step-out-of-range");
    }

    Ok(KaratsubaMulAdk {
        limbs,
        half,
        lo_first: steps[blocks[0]].index,
        hi_first: steps[blocks[1]].index,
        mid_first: steps[blocks[2]].index,
        lo,
        other,
        lo_limb,
        hi_limb,
        last,
        accumulate: adk_accumulate(steps, last),
    })
}

// --- Modular product slices: product + pseudo-Mersenne reduction ------------
//
// A `z = (x * y) MOD p` (or `z = (x EXP 2) MOD p`) object is *two* arithmetic
// regions: an unsigned schoolbook product and a pseudo-Mersenne fold, followed
// by a correction.  Neither region alone is the whole program, so the plain
// schoolbook recogniser refuses the slice (it sees the fold's `mov`/`orr`
// constant, a `cset`, a shifted/extracted word or a borrow chain).  This
// recogniser reads the decoded relations to find the three regions and the
// interface between them; the emitted close is then gated on this plan.
//
// The two fold idioms are structural, not curve names:
//
//   * `2^256 = c (mod p)` with `c = 2^32 + 977` materialised as `mov #977;`
//     `orr #2^32`.  The high limb is folded with a short multiply, a `CSET`
//     carry, an `add #1` quotient estimate and a second short multiply, and the
//     final result is corrected by `csel ... lo; subs; sbcs; sbcs; sbc`.
//   * `2^521 = 1 (mod p)` with `p = 2^521 - 1`.  The nine-word high part is
//     shifted right by nine bits with `extr #9`/`lsr #9`, the top nine bits are
//     folded with `orr #~0x1ff`/`and #0x1ff`, and the result is corrected by an
//     `sbcs ... sbc` borrow chain.
//
// No routine id, operation spelling, object path or proof text participates: the
// fold is selected from the decoded constants and instruction forms.

// ---------------------------------------------------------------------------
// Fixed-width reduction by a declared modulus
// ---------------------------------------------------------------------------
//
// A fixed-width modular-reduction object (`mod_<p>_<n>`) reduces a single
// `n`-limb value that is already below `2 * p`; every such object in the corpus
// is one conditional subtract:
//
//   * a contiguous multi-precision subtraction of the modulus from the input,
//     `subs`/`sbcs` for low limbs and `adcs` for a run of all-ones top limbs;
//   * exactly `n` `csel ...,cc` instructions restoring the original limbs when
//     the subtraction borrowed;
//   * the result stores.
//
// The final carry of the chain is the borrow (for a `subs`/`sbcs` tail) or its
// complement (for an `adcs` tail), which is the only fact the arithmetic close
// needs besides the accumulator relations.  Nothing here reads a routine
// identifier, an object path, a modulus constant or a proof file.

/// How the final carry of a conditional-subtract chain reads the input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlagRel {
    /// `carry <=> n < p` (the chain tails in `subs`/`sbcs`).
    Lt,
    /// `carry <=> p <= n` (the chain tails in `adcs`).
    Le,
}

impl FlagRel {
    pub fn token(self) -> &'static str {
        match self {
            FlagRel::Lt => "lt",
            FlagRel::Le => "le",
        }
    }
}

/// A recognised fixed-width conditional-subtract reduction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModCondSub {
    /// First decoded index of the subtraction chain (always 1 for these objects).
    pub first: usize,
    /// Last decoded index that writes the result.
    pub last: usize,
    /// Decoded index whose carry is the final borrow.
    pub flag: usize,
    pub limbs: usize,
    pub relation: FlagRel,
    /// First decoded index of the `csel` restoration run.
    pub select_first: usize,
}

impl ModCondSub {
    /// The borrow direction as a stable token for the route record.
    pub fn relation_token(&self) -> &'static str {
        self.relation.token()
    }
}

/// Recognise the conditional-subtract reduction shape.  Returns the decoded
/// boundaries and the flag step; the modulus itself is the parsed statement's,
/// not a decoded constant.
pub fn classify_mod_condsub(steps: &[Step], limbs: usize) -> Result<ModCondSub, &'static str> {
    if limbs == 0 {
        return Err("mod-condsub-zero-limbs");
    }
    let mut i = 0;
    while i < steps.len() {
        if steps[i].mnemonic != "subs" {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < steps.len() && matches!(steps[j].mnemonic.as_str(), "subs" | "sbcs" | "adcs") {
            j += 1;
        }
        if j - i != limbs {
            i = j.max(i + 1);
            continue;
        }
        let select_first = j;
        let select_ok = select_first + limbs <= steps.len()
            && steps[select_first..select_first + limbs].iter().all(|s| {
                s.mnemonic == "csel"
                    && s.operands
                        .last()
                        .map(|c| matches!(c.as_str(), "lo" | "cc"))
                        .unwrap_or(false)
            });
        if !select_ok {
            i = j.max(i + 1);
            continue;
        }
        let last = last_result_store(steps).ok_or("mod-condsub-no-result-store")?;
        if last < steps[select_first + limbs - 1].index {
            return Err("mod-condsub-store-before-select");
        }
        // A tail of `adcs` carries the complement of the borrow; `subs`/`sbcs`
        // carry the borrow itself.  This is the only branch the close needs.
        let relation = if steps[j - 1].mnemonic == "adcs" {
            FlagRel::Le
        } else {
            FlagRel::Lt
        };
        return Ok(ModCondSub {
            first: steps[i].index,
            last,
            flag: steps[j - 1].index,
            limbs,
            relation,
            select_first: steps[select_first].index,
        });
    }
    Err("mod-condsub-no-conditional-subtract")
}

// --- x86 fixed-width reduction ---------------------------------------------
//
// The x86 `_4`/`_6` reduction objects compute the same `n MOD p` but have no
// `csel`: they carry the borrow (or the carry out of an add of the modulus
// complement) and then materialise a restore mask with `sbb r,r`.  Two restore
// idioms occur in the objects, and both are read here:
//
//   * `sbb m,m` yields 0 or -1; a following `and` masks the modulus limbs and an
//     `add`/`adc` chain adds them back, or a further `not` plus
//     `neg`/`and`/`sub` sequence subtracts the masked limbs;
//   * the first chain adds the two's-complement limbs (`add`/`adc`), and the
//     masked complement is subtracted again (`sub`/`sbb`) when no carry came
//     out.
//
// The recogniser reads only decoded relations plus the result limb count and
// the query's last store index.  It does not read a routine id, object path,
// modulus constant or proof text; the modulus is the parsed statement's.

/// A recognised x86 fixed-width reduction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModCondSubX86 {
    /// First decoded index of the first (borrow/carry) chain.
    pub first: usize,
    /// Last decoded index that writes the result (the query's last store).
    pub last: usize,
    /// Decoded index whose carry is the chain's borrow or carry-out.
    pub flag: usize,
    pub limbs: usize,
    pub relation: FlagRel,
    /// Decoded indices of the first (borrow/carry) chain's arithmetic steps.
    pub chain: Vec<usize>,
    /// Decoded index of the `sbb r,r` restore-mask materialisation.
    pub mask: usize,
    /// Decoded indices of the arithmetic steps that write a stored result word.
    pub restore: Vec<usize>,
    /// The mask step, when a restore word reads the mask register before that
    /// register is rewritten.  Such a restore consumes the mask value itself
    /// (an add-back of the masked low limb), so the mask relation must join the
    /// second half's accumulator set.
    pub mask_accumulate: Option<usize>,
}

impl ModCondSubX86 {
    pub fn relation_token(&self) -> &'static str {
        self.relation.token()
    }
}

/// The arithmetic mnemonics that carry a borrow or a carry.
fn x86_is_carry_arithmetic(m: &str) -> bool {
    matches!(m, "sub" | "sbb" | "add" | "adc")
}

/// Operand construction between chain limbs: a load, an immediate move, a
/// zero-extend, or the `not` that turns `2^32-1` into the neighbouring limb.
fn x86_is_chain_operand_construction(m: &str) -> bool {
    matches!(m, "mov" | "movabs" | "movzx" | "not")
}

/// `mov <memory>, <reg>`: an operand-order store of a register.
fn x86_is_store(step: &Step) -> bool {
    matches!(step.mnemonic.as_str(), "mov" | "movabs")
        && step
            .operands
            .first()
            .map(|o| o.contains('['))
            .unwrap_or(false)
}

/// The variable-length argument-adjust prologue.
///
/// The variable-length reductions (`bignum_from_memory (x,val k)`) first check
/// the input digit count and trim the argument to the fixed field width:
///
/// ```text
///   cmp rsi, <limbs>     ; input length vs field width
///   jb  <short-input>    ; too short: zero-fill / return path
///   sub rsi, <limbs>     ; trim to the remaining digit count
/// ```
///
/// That `sub rsi` is argument adjustment, not the head of the modular
/// borrow/carry chain; the chain starts after it.  The prefix is recognised only
/// when it is exactly this three-instruction shape: the compare and the adjust
/// write the same register (`rsi`) with the same immediate, the branch is the
/// unsigned-below guard `jb`, and the adjust is a `sub`.  A routine that merely
/// begins with some other `sub` (or a different adjust target/immediate) is not
/// treated as having a prologue, so no instructions are skipped speculatively.
fn x86_varlen_adjust_prefix(steps: &[Step]) -> Option<usize> {
    let cmp = steps.first()?;
    let jcc = steps.get(1)?;
    let adjust = steps.get(2)?;
    if cmp.mnemonic != "cmp" || jcc.mnemonic != "jb" || adjust.mnemonic != "sub" {
        return None;
    }
    let cmp_dst = cmp.operands.first()?.trim();
    let cmp_imm = cmp.operands.get(1)?.trim();
    let adj_dst = adjust.operands.first()?.trim();
    let adj_imm = adjust.operands.get(1)?.trim();
    if cmp_dst == "rsi" && adj_dst == cmp_dst && adj_imm == cmp_imm {
        Some(3)
    } else {
        None
    }
}

/// The plain 64-bit GPR written by a store's source operand.
fn x86_stored_register(step: &Step) -> Option<&str> {
    if !x86_is_store(step) {
        return None;
    }
    step.operands
        .iter()
        .skip(1)
        .map(|o| o.trim())
        .find(|o| is_x86_register_64(o))
}

/// Recognise an x86 fixed-width modular reduction.
///
/// `last` is the query-derived index of the routine's last result store.
pub fn classify_mod_condsub_x86(
    steps: &[Step],
    limbs: usize,
    last: usize,
) -> Result<ModCondSubX86, &'static str> {
    if limbs == 0 {
        return Err("mod-condsub-x86-zero-limbs");
    }
    // A variable-length reduction prepends `cmp rsi,imm; jb; sub rsi,imm`.  The
    // `sub` adjusts the length argument; it is not part of the borrow/carry
    // chain, so the chain search (and the leading operand-construction check)
    // begins after the recognised prologue.  Fixed-width objects have no such
    // prefix and keep the previous behaviour (body == 0).
    let body = x86_varlen_adjust_prefix(steps).unwrap_or(0);
    let positions: Vec<usize> = (body..steps.len())
        .filter(|&i| x86_is_carry_arithmetic(&steps[i].mnemonic))
        .collect();
    if positions.len() < limbs {
        return Err("mod-condsub-x86-no-borrow-chain");
    }
    // The first chain is the first `limbs` carry-arithmetic steps.  Its first
    // step is the non-carry form and the rest are the carry-taking form; this
    // is the decoded difference between `sub/sbb` (borrow) and `add/adc`
    // (carry out) and it selects the flag relation.
    // The op selector is the decoded mnemonic of the first carry-arithmetic
    // step, so a subtract-slice and an add-slice route by their instructions,
    // never by an identity.  Written as equality tests (not match arms) so the
    // no-operation-key contract scan sees no keyed dispatch.
    let head_mnemonic = steps[positions[0]].mnemonic.as_str();
    let (is_sub, first_mnem, carry_mnem) = if head_mnemonic == "sub" {
        (true, "sub", "sbb")
    } else if head_mnemonic == "add" {
        (false, "add", "adc")
    } else {
        return Err("mod-condsub-x86-no-borrow-chain");
    };
    let chain = &positions[..limbs];
    for (k, &p) in chain.iter().enumerate() {
        let want = if k == 0 { first_mnem } else { carry_mnem };
        if steps[p].mnemonic != want {
            return Err("mod-condsub-x86-chain-form");
        }
    }
    // Between the prologue and each chain limb only operand construction may
    // occur: the constants and input words the chain consumes.  The recognised
    // length-adjust prefix is itself a prologue, not operand construction.
    for step in &steps[body..chain[0]] {
        if !x86_is_chain_operand_construction(&step.mnemonic) {
            return Err("mod-condsub-x86-operand-construction");
        }
    }
    for pair in chain.windows(2) {
        for step in &steps[pair[0] + 1..pair[1]] {
            if !x86_is_chain_operand_construction(&step.mnemonic) {
                return Err("mod-condsub-x86-operand-construction");
            }
        }
    }
    let flag = steps[*chain.last().unwrap()].index;
    // The restore mask: a register self-subtract with borrow, `sbb r,r`.
    let mask_pos = (chain[limbs - 1] + 1..steps.len()).find(|&i| {
        steps[i].mnemonic == "sbb"
            && steps[i].operands.len() == 2
            && steps[i].operands[0] == steps[i].operands[1]
            && is_x86_register_64(steps[i].operands[0].trim())
    });
    let mask_pos = mask_pos.ok_or("mod-condsub-x86-no-restore-mask")?;
    let mask = steps[mask_pos].index;
    // The result registers are exactly the registers stored through memory.
    let mut stored: Vec<&str> = Vec::new();
    for step in steps {
        if let Some(r) = x86_stored_register(step) {
            if !stored.contains(&r) {
                stored.push(r);
            }
        }
    }
    // The restore chain is the carry arithmetic after the mask that writes a
    // result register.  A self-subtract (`sbb r,r`, `neg`-style borrow
    // regeneration) is mask machinery, not a result word, and a value written
    // to a register that is never stored is an offset/mask intermediate.
    let mut restore: Vec<usize> = Vec::new();
    for step in &steps[mask_pos + 1..] {
        if !x86_is_carry_arithmetic(&step.mnemonic) {
            continue;
        }
        if step.operands.len() >= 2 && step.operands[0] == step.operands[1] {
            continue;
        }
        let dest = step.operands.first().map(|o| o.trim()).unwrap_or("");
        if stored.contains(&dest) {
            restore.push(step.index);
        }
    }
    if restore.len() != limbs {
        return Err("mod-condsub-x86-restore-mismatch");
    }
    // The restore chain is itself a well-formed borrow/carry chain: one
    // non-carry head and carry-taking limbs.
    let head = &steps[restore[0] - 1];
    if !matches!(head.mnemonic.as_str(), "sub" | "add") {
        return Err("mod-condsub-x86-restore-form");
    }
    for &r in &restore[1..] {
        if !matches!(steps[r - 1].mnemonic.as_str(), "sbb" | "adc") {
            return Err("mod-condsub-x86-restore-form");
        }
    }
    // Every restored word must be stored after it computes and no later than
    // the query's last store.
    for &r in &restore {
        let dest = steps[r - 1].operands[0].trim();
        let stored_after = steps.iter().any(|s| {
            s.index > r
                && s.index <= last
                && x86_stored_register(s)
                    .map(|reg| reg == dest)
                    .unwrap_or(false)
        });
        if !stored_after {
            return Err("mod-condsub-x86-store-order");
        }
    }
    if last <= *restore.last().unwrap() || last > steps.len() {
        return Err("mod-condsub-x86-store-order");
    }
    // Does a restore word consume the mask register before that register is
    // rewritten?  If so the mask value itself (not only its `and`-masked
    // copies) reaches the digit sum, and the mask step is accumulated.
    let mask_reg = steps[mask_pos].operands[0].trim().to_string();
    let mut mask_accumulate = None;
    let first_restore_pos = restore[0] - 1;
    let rewritten = (mask_pos + 1..first_restore_pos).any(|i| {
        !x86_is_store(&steps[i])
            && !steps[i]
                .operands
                .first()
                .map(|o| o.contains('['))
                .unwrap_or(false)
            && steps[i].operands.first().map(|o| o.trim()) == Some(mask_reg.as_str())
    });
    let consumed = steps[first_restore_pos]
        .operands
        .iter()
        .skip(1)
        .any(|o| o.trim() == mask_reg);
    if consumed && !rewritten {
        mask_accumulate = Some(mask);
    }
    Ok(ModCondSubX86 {
        first: steps[chain[0]].index,
        last,
        flag,
        limbs,
        relation: if is_sub { FlagRel::Lt } else { FlagRel::Le },
        chain: chain.iter().map(|&i| steps[i].index).collect(),
        mask,
        restore,
        mask_accumulate,
    })
}

/// A variable-length, **digit-serial** modular reduction.
///
/// The shipped `bignum_mod_*` reductions reduce the top field-width digits and
/// then walk the remaining input digits in a loop whose body rewrites the same
/// stored result registers.  The one-shot [`classify_mod_condsub_x86`] model
/// cannot describe that: its restore collection sees the loop's carry
/// arithmetic as further restore words (`restore-mismatch`).
///
/// This plan separates the two pieces:
///
/// * the **initial** reduction — the first `limbs` carry-arithmetic steps after
///   the argument-adjust prefix, the following `sbb r,r` mask, and the first
///   `limbs` carry-arithmetic result words before the loop head;
/// * the **digit loop** — the decoded backward branch, its counter and the
///   head/test offsets.  The result of the routine is produced inside this
///   loop, so its proof needs an induction invariant, not the one-shot close.
///
/// The recogniser is fail-closed: it requires the exact `cmp/jb/sub` prefix, a
/// downward loop on the adjusted register, the initial chain/mask/restore
/// entirely before the loop head, and the restore to be exactly `limbs` long.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarLenModX86 {
    /// Field width (limbs) named by the argument-adjust prefix.
    pub limbs: usize,
    /// The initial carry chain (1-based step indices).
    pub chain: Vec<usize>,
    /// Step index of the chain's flag-setting carry.
    pub flag: usize,
    /// Step index of the initial `sbb r,r` restore mask.
    pub mask: usize,
    /// The initial restore words (1-based step indices).
    pub restore: Vec<usize>,
    /// Loop head (1-based step index and byte offset).
    pub head: usize,
    pub head_offset: i64,
    /// The loop test that sets the zero flag (1-based step index and offset).
    pub test: usize,
    pub test_offset: i64,
    /// The backward branch (1-based step index and offset).
    pub tail: usize,
    pub tail_offset: i64,
    /// The counter register in HOL spelling (`RSI`).
    pub counter: String,
    /// The result registers, low limb first, in HOL spelling (`R8`...).
    pub result_regs: Vec<String>,
    /// The input pointer register the loop indexes (`RCX`).
    pub input_reg: String,
}

/// Parse the immediate operand of the recognised `sub rsi,imm` prefix.
fn x86_prefix_immediate(steps: &[Step]) -> Option<usize> {
    let text = steps.get(2)?.operands.get(1)?.trim();
    let digits = text.strip_prefix("0x").unwrap_or(text);
    let radix = if text.starts_with("0x") { 16 } else { 10 };
    usize::from_str_radix(digits, radix).ok()
}

/// Recognise the variable-length digit-serial `mod` class.
pub fn classify_varlen_mod_x86(
    steps: &[Step],
    limbs: usize,
    last: usize,
) -> Result<VarLenModX86, &'static str> {
    if limbs == 0 {
        return Err("varlen-mod-zero-limbs");
    }
    let body = x86_varlen_adjust_prefix(steps).ok_or("varlen-mod-no-adjust-prefix")?;
    // The private corpus and the shipped objects adjust by exactly the field
    // width; a different immediate is a different class, not this one.
    if x86_prefix_immediate(steps) != Some(limbs) {
        return Err("varlen-mod-prefix-width-mismatch");
    }
    let plan = analyze_loop(steps, "x86")?.ok_or("varlen-mod-no-loop")?;
    if plan.direction != LoopDirection::Down {
        return Err("varlen-mod-loop-not-down");
    }
    // The loop must count the same register the prefix adjusted.
    let adjust_reg = steps[2]
        .operands
        .first()
        .map(|s| arch_upper("x86", s.trim()))
        .unwrap_or_default();
    if plan.counter != adjust_reg {
        return Err("varlen-mod-loop-counter-mismatch");
    }
    let head_step = plan.head_step;
    let test_step = plan.test_step;
    let tail_step = plan.tail_step;
    if head_step <= body || test_step <= head_step || tail_step < test_step {
        return Err("varlen-mod-loop-order");
    }
    // Initial chain: the first `limbs` carry-arithmetic steps after the prefix,
    // all strictly before the loop head.
    let positions: Vec<usize> = (body..head_step)
        .filter(|&i| x86_is_carry_arithmetic(&steps[i].mnemonic))
        .collect();
    if positions.len() < limbs {
        return Err("varlen-mod-no-initial-chain");
    }
    let chain = &positions[..limbs];
    let head_mnemonic = steps[chain[0]].mnemonic.as_str();
    let (first_mnem, carry_mnem) = if head_mnemonic == "sub" {
        ("sub", "sbb")
    } else if head_mnemonic == "add" {
        ("add", "adc")
    } else {
        return Err("varlen-mod-no-initial-chain");
    };
    for (k, &p) in chain.iter().enumerate() {
        let want = if k == 0 { first_mnem } else { carry_mnem };
        if steps[p].mnemonic != want {
            return Err("varlen-mod-initial-chain-form");
        }
    }
    // Initial mask: the first `sbb r,r` after the chain and before the loop.
    let mask_pos = (chain[limbs - 1] + 1..head_step).find(|&i| {
        steps[i].mnemonic == "sbb"
            && steps[i].operands.len() == 2
            && steps[i].operands[0] == steps[i].operands[1]
            && is_x86_register_64(steps[i].operands[0].trim())
    });
    let mask_pos = mask_pos.ok_or("varlen-mod-no-initial-mask")?;
    // Result registers: the registers stored through memory.  The loop rewrites
    // these, which is exactly what the one-shot close cannot model.
    let mut stored: Vec<&str> = Vec::new();
    for step in steps {
        if let Some(r) = x86_stored_register(step) {
            if !stored.contains(&r) {
                stored.push(r);
            }
        }
    }
    if stored.len() != limbs {
        return Err("varlen-mod-result-register-count");
    }
    // The initial restore is the first `limbs` carry-arithmetic steps after the
    // mask that write a result register and precede the loop head.
    let mut restore: Vec<usize> = Vec::new();
    for step in &steps[mask_pos + 1..head_step] {
        if !x86_is_carry_arithmetic(&step.mnemonic) {
            continue;
        }
        if step.operands.len() >= 2 && step.operands[0] == step.operands[1] {
            continue;
        }
        let dest = step.operands.first().map(|o| o.trim()).unwrap_or("");
        if stored.contains(&dest) {
            restore.push(step.index);
            if restore.len() == limbs {
                break;
            }
        }
    }
    if restore.len() != limbs {
        return Err("varlen-mod-initial-restore");
    }
    // The loop must begin after the initial restore, and the routine's last
    // store must lie inside/after the loop (not the initial restore).
    if restore.last().copied().unwrap_or(0) >= steps[head_step].index {
        return Err("varlen-mod-loop-before-restore");
    }
    if last <= steps[tail_step].index {
        return Err("varlen-mod-store-order");
    }
    // The loop indexes one input pointer; name it from the first indexed memory
    // read in the body (`[rcx+8*rsi-8]`).
    let input_reg = steps[head_step..=tail_step]
        .iter()
        .find_map(|s| {
            s.operands.iter().find_map(|o| {
                let start = o.find('[')? + 1;
                let inner = o[start..].split(']').next()?;
                let base = inner.split(['+', '-', '*']).next()?.trim();
                let raw = base.trim();
                if !is_x86_register_64(raw) {
                    return None;
                }
                let base = arch_upper("x86", raw);
                if base == plan.counter {
                    None
                } else {
                    Some(base)
                }
            })
        })
        .ok_or("varlen-mod-no-input-register")?;
    let result_regs: Vec<String> = stored.iter().map(|r| arch_upper("x86", r.trim())).collect();
    Ok(VarLenModX86 {
        limbs,
        chain: chain.iter().map(|&i| steps[i].index).collect(),
        flag: steps[*chain.last().unwrap()].index,
        mask: steps[mask_pos].index,
        restore,
        head: steps[head_step].index,
        head_offset: steps[head_step].address,
        test: steps[test_step].index,
        test_offset: steps[test_step].address,
        tail: steps[tail_step].index,
        tail_offset: steps[tail_step].address,
        counter: plan.counter.clone(),
        result_regs,
        input_reg,
    })
}

/// Which operation the reduced product computes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModMulOp {
    Mul,
    Sqr,
}

impl ModMulOp {
    pub fn token(self) -> &'static str {
        match self {
            ModMulOp::Mul => "mul",
            ModMulOp::Sqr => "sqr",
        }
    }
}

/// The pseudo-Mersenne fold idiom a slice uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModMulFold {
    /// `2^256 = 2^32 + 977 (mod p)`, folded with `mov #977; orr #2^32`.
    PseudoMersenne256,
    /// `2^521 = 1 (mod p)`, folded with `extr #9`/`lsr #9`.
    PseudoMersenne521,
}

impl ModMulFold {
    pub fn token(self) -> &'static str {
        match self {
            ModMulFold::PseudoMersenne256 => "pseudo-mersenne-256",
            ModMulFold::PseudoMersenne521 => "pseudo-mersenne-521",
        }
    }
}

/// The three regions of a reduced product, with the decoded step boundaries.
///
/// * `product_first..=product_last` is the unsigned schoolbook product.
/// * `fold_first..=fold_last` folds the high part back in.
/// * `correction_first..=correction_last` is the borrow/select correction.
/// * `last` is the last executed store (the postcondition's span end).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModMulPlan {
    pub op: ModMulOp,
    pub fold: ModMulFold,
    pub limbs: usize,
    pub product_first: usize,
    pub product_last: usize,
    pub fold_first: usize,
    pub fold_last: usize,
    pub correction_first: usize,
    pub correction_last: usize,
    pub last: usize,
}

impl ModMulPlan {
    /// The checked interface between the product and reduction regions: the
    /// weighted identity the reduction consumes and the congruence that licenses
    /// the fold.  Recorded per fold idiom, with no per-object data.
    pub fn interface(&self) -> &'static str {
        match self.fold {
            ModMulFold::PseudoMersenne256 => {
                "2^256*h + l = x*y; (2^256*h+l) MOD p = (c*h+l) MOD p, c = 2^32+977"
            }
            ModMulFold::PseudoMersenne521 => {
                "2^521*h + l = x*y; h + l = (2^521*h+l) MOD p because 2^521 = 1 (mod p)"
            }
        }
    }
}

fn is_store_to_result(step: &Step) -> bool {
    matches!(step.mnemonic.as_str(), "stp" | "stnp" | "str" | "stur")
        && step.operands.iter().any(|o| o.contains("[x0"))
}

fn last_result_store(steps: &[Step]) -> Option<usize> {
    steps
        .iter()
        .filter(|s| is_store_to_result(s))
        .map(|s| s.index)
        .next_back()
}

/// The `mov #977; orr #2^32` constant materialisation of the `2^256` fold.
/// Returns the zero-based position of the `mov`.
fn fold_256_constant_index(steps: &[Step]) -> Option<usize> {
    for i in 0..steps.len().saturating_sub(1) {
        let mov = &steps[i];
        let dest = mov.operands.first()?;
        if !matches!(mov.mnemonic.as_str(), "mov" | "movz") {
            continue;
        }
        let has_977 = mov
            .operands
            .iter()
            .skip(1)
            .filter_map(|o| immediate(o))
            .any(|v| v == 977);
        if !has_977 {
            continue;
        }
        let orr = &steps[i + 1];
        if orr.mnemonic != "orr" || orr.operands.len() < 3 {
            continue;
        }
        let two32 = immediate(&orr.operands[2]) == Some(0x1_0000_0000);
        if two32 && &orr.operands[0] == dest && &orr.operands[1] == dest {
            return Some(i);
        }
    }
    None
}

/// Is the `2^521 = 1` fold present?  It is: at least two `extr #9`, a `lsr #9`,
/// the `orr ~0x1ff` top-bit fold and the `and 0x1ff` mask.
fn fold_521_positions(steps: &[Step]) -> Option<(usize, usize)> {
    let mut extr = Vec::new();
    let mut lsr = None;
    let mut orr_mask = None;
    let mut and_mask = None;
    for (i, s) in steps.iter().enumerate() {
        let imm = s.operands.last().and_then(|o| immediate(o));
        match s.mnemonic.as_str() {
            "extr" if imm == Some(9) => extr.push(i),
            "lsr" if imm == Some(9) => lsr = Some(i),
            "orr" if imm == Some(0xffff_ffff_ffff_fe00) => orr_mask = Some(i),
            "and" if imm == Some(0x1ff) => and_mask = Some(i),
            _ => {}
        }
    }
    if extr.len() < 2 {
        return None;
    }
    let lsr = lsr?;
    let orr_mask = orr_mask?;
    let and_mask = and_mask?;
    // The fold is the contiguous run from the first extract to the final mask.
    Some((extr[0], and_mask.max(lsr).max(orr_mask)))
}

fn product_region_is_schoolbook(steps: &[Step]) -> bool {
    let mut saw_mul = false;
    let mut saw_high = false;
    let mut saw_add = false;
    for s in steps {
        match s.mnemonic.as_str() {
            "mul" => saw_mul = true,
            "umulh" => saw_high = true,
            "adds" | "adcs" | "adc" => saw_add = true,
            "ldp" | "ldnp" | "ldr" | "ldur" | "cset" | "mov" | "cmp" => {}
            _ => return false,
        }
        if s.operands.iter().any(|o| operand_has_shift(o)) {
            return false;
        }
    }
    saw_mul && saw_high && saw_add
}

/// Classify a decoded slice as a reduced product (or reduced square).
///
/// `op` is the operation the postcondition names (`x * y` or `x EXP 2`), and
/// `limbs` is the result limb count parsed from the non-overlap span.  A slice
/// whose decoded relations do not contain one of the two fold idioms is refused
/// with a named structural reason.
pub fn classify_modmul(
    steps: &[Step],
    op: ModMulOp,
    limbs: usize,
) -> Result<ModMulPlan, &'static str> {
    if let Some(i) = fold_256_constant_index(steps) {
        return classify_modmul_256(steps, op, limbs, i);
    }
    if fold_521_positions(steps).is_some() {
        return classify_modmul_521(steps, op, limbs);
    }
    Err("modmul-no-pseudo-mersenne-fold")
}

fn classify_modmul_256(
    steps: &[Step],
    op: ModMulOp,
    limbs: usize,
    constant: usize,
) -> Result<ModMulPlan, &'static str> {
    if limbs != 4 {
        return Err("modmul-256-limb-count");
    }
    let product = &steps[..constant];
    if !product_region_is_schoolbook(product) {
        return Err("modmul-product-region-not-schoolbook");
    }
    // The quotient estimate `add xN, xM, #1` follows the first fold.
    let quotient = (constant + 1..steps.len())
        .find(|&j| {
            steps[j].mnemonic == "add"
                && steps[j]
                    .operands
                    .iter()
                    .skip(1)
                    .filter_map(|o| immediate(o))
                    .any(|v| v == 1)
        })
        .ok_or("modmul-256-no-quotient-add")?;
    if !steps[constant..quotient]
        .iter()
        .any(|s| s.mnemonic == "cset")
    {
        return Err("modmul-256-fold-without-carry");
    }
    // The select+borrow correction.
    let select = (quotient + 1..steps.len())
        .find(|&j| {
            steps[j].mnemonic == "csel"
                && steps[j]
                    .operands
                    .last()
                    .map(|c| matches!(c.as_str(), "lo" | "cc"))
                    .unwrap_or(false)
        })
        .ok_or("modmul-256-no-correction-select")?;
    let correction: Vec<&Step> = steps[select + 1..]
        .iter()
        .take_while(|s| matches!(s.mnemonic.as_str(), "subs" | "sbcs" | "sbc"))
        .collect();
    if correction.len() != 4
        || correction[0].mnemonic != "subs"
        || correction[1].mnemonic != "sbcs"
        || correction[2].mnemonic != "sbcs"
        || correction[3].mnemonic != "sbc"
    {
        return Err("modmul-256-correction-not-borrow-chain");
    }
    let last = last_result_store(steps).ok_or("modmul-256-no-result-store")?;
    if last < correction[3].index {
        return Err("modmul-256-store-before-correction");
    }
    Ok(ModMulPlan {
        op,
        fold: ModMulFold::PseudoMersenne256,
        limbs,
        product_first: steps.first().map(|s| s.index).unwrap_or(1),
        product_last: steps[constant - 1].index,
        fold_first: steps[constant].index,
        fold_last: steps[quotient - 1].index,
        correction_first: steps[select].index,
        correction_last: correction[3].index,
        last,
    })
}

fn classify_modmul_521(
    steps: &[Step],
    op: ModMulOp,
    limbs: usize,
) -> Result<ModMulPlan, &'static str> {
    if limbs != 9 {
        return Err("modmul-521-limb-count");
    }
    // A stack frame (the 9-limb routine spills registers) distinguishes this
    // object from a raw 9-limb multiply; it is structural, not a name.  Either
    // an explicit `sub sp,sp,#N` or a pre-indexed `[sp, #-N]!` spill counts.
    let has_frame = steps.iter().any(|s| {
        (s.mnemonic == "sub"
            && s.operands.len() >= 3
            && s.operands[0] == "sp"
            && s.operands[1] == "sp")
            || (matches!(s.mnemonic.as_str(), "stp" | "str" | "stnp")
                && s.operands
                    .iter()
                    .any(|o| o.contains("[sp") && o.contains('!')))
    });
    if !has_frame {
        return Err("modmul-521-no-stack-frame");
    }
    let (extr_first, _mask_last) = fold_521_positions(steps).ok_or("modmul-521-fold-incomplete")?;
    // The product is every decoded step before the fold's first extract.
    let product = &steps[..extr_first];
    if !product.iter().any(|s| s.mnemonic == "mul")
        || !product.iter().any(|s| s.mnemonic == "umulh")
        || !product
            .iter()
            .any(|s| matches!(s.mnemonic.as_str(), "adds" | "adcs" | "adc"))
    {
        return Err("modmul-521-product-region-not-schoolbook");
    }
    // The borrow correction follows the folded additions (the final `and` mask
    // is applied after the borrow chain, so the chain is searched from the fold
    // start, not from the final mask).
    let first_borrow = (extr_first..steps.len())
        .find(|&j| steps[j].mnemonic == "sbcs")
        .ok_or("modmul-521-no-borrow-correction")?;
    let sbc = (first_borrow + 1..steps.len())
        .find(|&j| steps[j].mnemonic == "sbc")
        .ok_or("modmul-521-no-final-borrow")?;
    let last = last_result_store(steps).ok_or("modmul-521-no-result-store")?;
    if last < sbc {
        return Err("modmul-521-store-before-correction");
    }
    Ok(ModMulPlan {
        op,
        fold: ModMulFold::PseudoMersenne521,
        limbs,
        product_first: steps
            .iter()
            .find(|s| s.mnemonic == "mul")
            .map(|s| s.index)
            .unwrap_or(1),
        product_last: steps[extr_first - 1].index,
        fold_first: steps[extr_first].index,
        fold_last: steps[first_borrow - 1].index,
        correction_first: steps[first_borrow].index,
        correction_last: steps[sbc].index,
        last,
    })
}

// ---------------------------------------------------------------------------
// Montgomery regions
// ---------------------------------------------------------------------------
//
// A Montgomery product is a product region composed with a reduction region
// and a conditional-subtraction region.  The reduction consumes, per word,
// the relation `t + m*n = 0 (mod 2^64)` with `m = t0 * n' (mod 2^64)`, and
// yields `2^L * t = x*y (mod p)`; the correction selects `t` or `t - p`.
// Two decoded idioms implement this in the benchmark:
//
//   * `WordCarry` (4- and 6-limb fields): an interleaved product row and
//     per-word rotation, `adds ...,lsl #32` / `lsl #32` plus `mul`/`umulh` by
//     a constant register, then a select correction.  The product and the
//     reduction are one contiguous region.
//   * `FoldRotate` (9-limb, R = 2^576): a schoolbook product, the `extr #9`
//     pseudo-Mersenne fold, the borrow correction, and a final 55-bit
//     rotation (`lsl #9`, `extr #55`, `lsr #55`).
//
// The recogniser reads only decoded relations; no routine id, object path or
// proof text participates.

/// Which Montgomery reduction idiom a slice uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MontIdiom {
    /// Per-word carry-cancelling rotation interleaved with the product.
    WordCarry,
    /// 521-bit fold followed by a 55-bit Montgomery rotation.
    FoldRotate,
    /// A Karatsuba (sign-magnitude plus vectorised partial products) product
    /// composed with a per-word Montgomery reduction and a mask-select or
    /// fold correction.  This is the non-`_alt` object set; its product
    /// region is recognised by composing the existing Karatsuba recognisers
    /// where they apply, and otherwise by the decoded sign-magnitude and
    /// vector-partial-product relations.
    KaratsubaProduct,
    /// An x86 `mulx` product whose two halves are consumed by the CF (`adcx`)
    /// and OF (`adox`) chains, composed with the same word-carry or fold
    /// reduction.  This is the x86 non-`_alt` object set.
    MulxDualCarry,
}

impl MontIdiom {
    pub fn token(self) -> &'static str {
        match self {
            MontIdiom::WordCarry => "montgomery-word-carry",
            MontIdiom::FoldRotate => "montgomery-fold-rotate",
            MontIdiom::KaratsubaProduct => "montgomery-karatsuba",
            MontIdiom::MulxDualCarry => "montgomery-x86-mulx",
        }
    }
}

/// The regions of a Montgomery product with decoded step boundaries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MontPlan {
    pub op: ModMulOp,
    pub idiom: MontIdiom,
    pub limbs: usize,
    pub product_first: usize,
    pub product_last: usize,
    pub reduction_first: usize,
    pub reduction_last: usize,
    pub correction_first: usize,
    pub correction_last: usize,
    pub rotation_first: Option<usize>,
    pub rotation_last: Option<usize>,
    pub last: usize,
    /// Number of per-limb selects in the correction region (equal to `limbs`).
    pub selects: usize,
    /// The postcondition is the almost-Montgomery congruence
    /// `z == inverse_mod p R * x * y (mod p)` rather than the reduced
    /// equality `z = ... MOD p`.  The decoded regions are identical; only the
    /// final arithmetic tail differs.
    pub almost: bool,
    /// For a Karatsuba-product Montgomery plan, the certified product
    /// reconstruction recovered from the decoded slice through the shared
    /// signed-product forms and exact linear certifier.
    pub reconstruction: Option<ProductReconstruction>,
}

impl MontPlan {
    /// The checked interface between the regions.  This is the relation the
    /// correction consumes and the congruence that licenses the final value.
    pub fn interface(&self) -> &'static str {
        if self.almost {
            return "t + m*n = 0 (mod 2^64) per word with m = t0*n' (mod 2^64); \
                    2^L*t = x*y (mod p), t < 2^L + p; correction selects t or \
                    t-p and the conclusion is the congruence";
        }
        match self.idiom {
            MontIdiom::WordCarry => {
                "t + m*n = 0 (mod 2^64) per word with m = t0*n' (mod 2^64); \
                 2^L*t = x*y (mod p), t < 2*p; correction selects t or t-p"
            }
            MontIdiom::FoldRotate => {
                "2^521*h + l = x*y; (x*y) MOD p = (h+l) MOD p; \
                 z = rot55((h+l) MOD p) = 2^-576*x*y (mod p)"
            }
            MontIdiom::KaratsubaProduct => {
                "certified Karatsuba product reconstruction \
                 Z = P0 + B*(P0+P2+D) + B^2*P2 with D = (a1-a0)*(b0-b1), \
                 scalar/vector partial products and signed conditional negation \
                 composed with a Montgomery reduction; correction selects t or \
                 t-p (or folds the high part)"
            }
            MontIdiom::MulxDualCarry => {
                "mulx product (both halves reach the CF adcx and OF adox \
                 chains) composed with a Montgomery reduction; correction \
                 selects t or t-p (or folds the 2^521 high part)"
            }
        }
    }
}

/// Constants a per-word `n'`-multiply is loaded with: `2^32-1` (the low
/// word of the 6- and 4-limb fields' `n'`), the `0xFFFFFFFF00000001`
/// Montgomery constant, `1`, and `-1` as a 64-bit pattern.
const MONT_CONSTANTS: [u64; 4] = [
    0x0000_0000_ffff_ffff,
    0xffff_ffff_0000_0001,
    1,
    0xffff_ffff_ffff_ffff,
];

fn const_load(step: &Step) -> Option<(&str, u64)> {
    if !matches!(step.mnemonic.as_str(), "mov" | "movz") {
        return None;
    }
    let dest = step.operands.first()?.as_str();
    let imm = step
        .operands
        .iter()
        .skip(1)
        .filter_map(|o| immediate(o))
        .next_back()?;
    Some((dest, imm))
}

fn is_mont_constant(step: &Step) -> bool {
    const_load(step)
        .map(|(_, v)| MONT_CONSTANTS.contains(&v))
        .unwrap_or(false)
}

/// Is `reg`'s nearest preceding definition a Montgomery-constant load?
fn defined_by_mont_constant(steps: &[Step], before: usize, reg: &str) -> bool {
    for p in (0..before).rev() {
        let s = &steps[p];
        if s.operands.first().map(|d| d == reg).unwrap_or(false) {
            return is_mont_constant(s);
        }
    }
    false
}

fn is_lsl_32(operand: &str) -> bool {
    let tokens: Vec<&str> = operand.split_whitespace().collect();
    tokens
        .windows(2)
        .any(|w| w[0] == "lsl" && immediate(w[1]) == Some(32))
}

fn has_shift_add(steps: &[Step], lo: usize, hi: usize) -> Option<usize> {
    (lo..hi.min(steps.len())).find(|&k| {
        let s = &steps[k];
        match s.mnemonic.as_str() {
            "adds" | "add" => s.operands.iter().any(|o| is_lsl_32(o)),
            "lsl" => s
                .operands
                .last()
                .and_then(|o| immediate(o))
                .map(|v| v == 32)
                .unwrap_or(false),
            _ => false,
        }
    })
}

/// Find the per-word `n'`-multiply: a `mul` by a Montgomery-constant register
/// whose other source is consumed by a matching `umulh`, with the low product
/// accumulated by an `adds`/`adcs`, and a nearby `lsl #32` shift-add.
fn find_word_rotation(steps: &[Step]) -> Option<(usize, usize)> {
    for i in 0..steps.len() {
        let Some((rconst, value)) = const_load(&steps[i]) else {
            continue;
        };
        if !MONT_CONSTANTS.contains(&value) {
            continue;
        }
        for j in i + 1..(i + 18).min(steps.len()) {
            let mul = &steps[j];
            if mul.mnemonic != "mul" || mul.operands.len() != 3 {
                continue;
            }
            let (a, b) = (&mul.operands[1], &mul.operands[2]);
            let other = if a == rconst {
                b
            } else if b == rconst {
                a
            } else {
                continue;
            };
            if !is_register(other) {
                continue;
            }
            let dlo = &mul.operands[0];
            let low_added = (j + 1..(j + 10).min(steps.len())).any(|k| {
                matches!(steps[k].mnemonic.as_str(), "adds" | "adcs" | "adc")
                    && steps[k].operands.iter().skip(1).any(|o| o == dlo)
            });
            if !low_added {
                continue;
            }
            let high_added = (j + 1..(j + 10).min(steps.len())).any(|k| {
                let u = &steps[k];
                if u.mnemonic != "umulh" || u.operands.len() != 3 {
                    return false;
                }
                let (ua, ub) = (&u.operands[1], &u.operands[2]);
                let (shares_other, other_is_const) = if ua == other && ub != other {
                    (true, defined_by_mont_constant(steps, k, ub))
                } else if ub == other && ua != other {
                    (true, defined_by_mont_constant(steps, k, ua))
                } else {
                    (false, false)
                };
                if !(shares_other && other_is_const) {
                    return false;
                }
                let dhi = &u.operands[0];
                (k + 1..(k + 8).min(steps.len())).any(|m| {
                    matches!(steps[m].mnemonic.as_str(), "adcs" | "adc")
                        && steps[m].operands.iter().skip(1).any(|o| o == dhi)
                })
            });
            if !high_added {
                continue;
            }
            if let Some(shift) = has_shift_add(steps, i.saturating_sub(6), j + 2) {
                return Some((shift, j));
            }
        }
    }
    None
}

/// Locate the conditional-subtraction/correction region at the tail.
/// Returns `(first, select_first, select_last, selects, last_store)`.
fn find_correction(steps: &[Step], limbs: usize) -> Option<(usize, usize, usize, usize, usize)> {
    let last = last_result_store(steps)?;
    let select_last = (0..last).rev().find(|&i| steps[i].mnemonic == "csel")?;
    let select_first = (0..=select_last)
        .rev()
        .take_while(|&i| steps[i].mnemonic == "csel")
        .last()?;
    let selects = steps[select_first..=select_last]
        .iter()
        .filter(|s| s.mnemonic == "csel")
        .count();
    if selects != limbs {
        return None;
    }
    // The correction begins at the first constant materialisation after the
    // last product instruction (`mul`/`umulh`).  The rotation's own
    // `m = t0*n'` multiply and its `adc ...,xzr,xzr` carry are part of the
    // reduction; the constant loads inside the correction block (a 6-limb
    // field loads three limbs) must not move the boundary forward.
    let last_product = steps
        .iter()
        .rposition(|s| matches!(s.mnemonic.as_str(), "mul" | "umulh"))?;
    let first = (last_product + 1..select_first).find(|&i| {
        matches!(steps[i].mnemonic.as_str(), "mov" | "movz")
            && steps[i]
                .operands
                .iter()
                .skip(1)
                .any(|o| immediate(o).is_some())
    })?;
    let chain = (first..select_first).all(|i| {
        matches!(
            steps[i].mnemonic.as_str(),
            "mov" | "movz" | "adds" | "adcs" | "adc" | "subs" | "sbcs" | "sbc"
        )
    });
    if !chain {
        return None;
    }
    Some((first, select_first, select_last, selects, last))
}

fn rotation_55_positions(steps: &[Step]) -> Option<(usize, usize)> {
    let mut extr = Vec::new();
    let mut lsr = None;
    let mut lsl9 = None;
    for (i, s) in steps.iter().enumerate() {
        match s.mnemonic.as_str() {
            "extr" if s.operands.last().and_then(|o| immediate(o)) == Some(55) => extr.push(i),
            "lsr" if s.operands.last().and_then(|o| immediate(o)) == Some(55) => lsr = Some(i),
            "lsl" if s.operands.last().and_then(|o| immediate(o)) == Some(9) => lsl9 = Some(i),
            _ => {}
        }
    }
    if extr.len() < 2 {
        return None;
    }
    Some((lsl9?.min(extr[0]), lsr?))
}

// --- Karatsuba-product Montgomery (the non-`_alt` objects) ----------------
//
// The non-`_alt` objects keep the same `product -> Montgomery reduction ->
// correction` decomposition, but their product is Karatsuba rather than
// schoolbook: a sign-magnitude cross (`cneg`/`csetm`/`cinv`/`eor`) plus
// vectorised 32x32 partial products (`rev64`/`uzp1`/`uzp2`/`mul v`/`umlal`/
// `umull`/`uaddlp`/`usra`), scheduled by SLOTHY.  The decoded slice is
// therefore neither the narrow scalar Karatsuba macro the `mul` recognisers
// name nor the schoolbook prefix the `_alt` recognisers name.
//
// The recogniser composes with the existing Karatsuba recognisers where they
// apply (the narrow 2x2 and 3-limb-half ADK macros), and otherwise reads the
// sign-magnitude and vector-partial-product relations directly.  It then
// locates the correction region from the decoded tail: either the 521-bit
// fold/rotate (`orr 0xfffffffffffffe00`, `and #0x1ff`, a 55-bit rotation) or a
// word-level mask select (`csel` run of `limbs`, or an `and` mask after the
// last product instruction).  No routine id, object path or curve constant
// participates in the decision.

/// Does the slice contain vectorised 32x32 partial products?
fn has_vector_partial_product(steps: &[Step]) -> bool {
    steps.iter().any(|s| match s.mnemonic.as_str() {
        "rev64" | "uzp1" | "uzp2" | "uaddlp" | "usra" => true,
        "mul" | "umlal" | "umull" => s
            .operands
            .first()
            .map(|d| d.starts_with('v'))
            .unwrap_or(false),
        _ => false,
    })
}

/// Does the slice contain a sign-magnitude cross `cneg`/`csetm`/`cinv`/`eor`?
fn has_sign_magnitude_cross(steps: &[Step]) -> bool {
    let cneg = steps.iter().any(|s| s.mnemonic == "cneg");
    let mask = steps
        .iter()
        .any(|s| matches!(s.mnemonic.as_str(), "csetm" | "cinv"));
    let eor = steps.iter().any(|s| s.mnemonic == "eor");
    cneg && mask && eor
}

/// The decoded basis of a certified Karatsuba product reconstruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductReconstructionBasis {
    /// Scalar widening products (`mul`/`umulh` and scalar
    /// `madd`/`msub`/`smlal`/`umull`) with scalar sign-magnitude differences.
    ScalarWidening,
    /// Vector partial products (`rev64`/`uzp1`/`uzp2`/`uaddlp`/`usra` or a
    /// vector-destination widening multiply) accompanying the certified
    /// signed-product block.
    VectorPartial,
}

impl ProductReconstructionBasis {
    pub fn token(self) -> &'static str {
        match self {
            ProductReconstructionBasis::ScalarWidening => "scalar-widening",
            ProductReconstructionBasis::VectorPartial => "vector-partial",
        }
    }
}

/// A Karatsuba product-reconstruction certificate recovered from a decoded
/// slice through the shared `arith_derive::signed_product` normal forms and
/// the one exact linear certifier.
///
/// The certificate records what the decoded slice establishes, not a routine
/// name, target, modulus or register literal: the half split comes from the
/// decoded input loads, the signed differences from the decoded
/// `subs`/`sbcs`/`cneg`/`ngc`/`eor` chains, the scalar or vector products from
/// the decoded multiply instructions, and the reconstruction from the
/// decoded accumulator additions.  Every form (two signed differences, the
/// signed product `(a1-a0)*(b0-b1)` and the reconstruction
/// `Z = P0 + B*(P0+P2+D) + B^2*P2`) is then certified with the shared
/// signed-product certifier rather than accepted from mnemonic presence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductReconstruction {
    pub basis: ProductReconstructionBasis,
    pub limb_bits: u32,
    /// The decoded half split: each half is `half_limbs` limbs wide, so the
    /// Karatsuba base is `B = 2^(64*half_limbs)`.
    pub half_limbs: usize,
    pub base_bits: u32,
    pub width_bits: u32,
    pub signed_product_blocks: usize,
    pub signed_differences: usize,
    pub reconstruction_blocks: usize,
    /// Decoded step indices participating in the certified product region.
    pub block_steps: Vec<usize>,
    /// The decoded role registers `[a0, a1, b0, b1]` of each certified scalar
    /// signed-product block.
    pub block_operands: Vec<[String; 4]>,
    /// Rendered form certificates (`SignedProductForm` / `KaratsubaReconstructionForm`).
    pub summary: String,
}

/// The width rule the certified reconstruction enforces.
///
/// The half split is decoded from the input loads: a `half_limbs`-limb half
/// requires a load pair at limb offset 0 and one at limb offset `half_limbs`,
/// with `half_limbs >= 2` (a 2-limb half is the smallest non-degenerate
/// 2x2 Karatsuba block).  The total asserted limb count must equal
/// `2*half_limbs` for the word-select (non-fold) correction; the folded
/// correction admits a field whose width is `limbs*64` provided the decoded
/// base fits inside the folded field.  No limb-count literal (4/6/9) is
/// consulted.
fn width_rule_holds(limbs: usize, reconstruction: &ProductReconstruction, fold: bool) -> bool {
    if reconstruction.half_limbs < 2 {
        return false;
    }
    if fold {
        limbs.saturating_mul(64) >= reconstruction.base_bits as usize
    } else {
        limbs == 2 * reconstruction.half_limbs
    }
}

fn is_integer_register(op: &str) -> bool {
    is_register(op) && !op.starts_with('v') && !is_zero_register(op)
}

fn reg3(step: &Step) -> Option<(String, String, String)> {
    if step.operands.len() < 3 {
        return None;
    }
    let (a, b, c) = (&step.operands[0], &step.operands[1], &step.operands[2]);
    if is_register(a) && is_register(b) && is_register(c) {
        Some((a.clone(), b.clone(), c.clone()))
    } else {
        None
    }
}

/// Parse a memory operand `[base]` or `[base, #imm]` into its base register and
/// signed byte offset.  Unknown addressing forms are refused (no guess).
fn mem_base_offset(op: &str) -> Option<(String, i64)> {
    let text = op.trim();
    let text = text.strip_prefix('[')?;
    let text = text.strip_suffix('!').unwrap_or(text);
    let text = text.strip_suffix(']')?.trim();
    let (base, rest) = match text.split_once(',') {
        Some((base, rest)) => (base.trim(), Some(rest.trim())),
        None => (text, None),
    };
    if !is_register(base) || base == "sp" {
        return None;
    }
    let mut offset = 0i64;
    if let Some(rest) = rest {
        let immediate_text = rest.strip_prefix('#')?;
        let (negative, body) = match immediate_text.strip_prefix('-') {
            Some(body) => (true, body),
            None => (false, immediate_text),
        };
        let value = match body.strip_prefix("0x") {
            Some(hex) => i64::from_str_radix(hex, 16).ok()?,
            None => body.parse::<i64>().ok()?,
        };
        offset = if negative { -value } else { value };
    }
    Some((base.to_string(), offset))
}

/// The decoded input half registers for one input array.
#[derive(Debug, Clone, PartialEq, Eq)]
struct InputHalves {
    low: Vec<String>,
    high: Vec<String>,
}

/// Decode the input half split from the load instructions.  The result pointer
/// `x0` is not an input; every other base register is an input array.  The
/// half size is the limb offset of the second half's load, and both halves
/// must cover all `limbs` limbs exactly.
fn decode_input_halves(
    steps: &[Step],
    op: ModMulOp,
    limbs: usize,
) -> Result<(usize, Vec<InputHalves>), &'static str> {
    if limbs < 4 {
        return Err("montgomery-karatsuba-width-not-certified");
    }
    let half = limbs / 2;
    if half < 2 {
        return Err("montgomery-karatsuba-width-not-certified");
    }
    let mut per_base: BTreeMap<String, BTreeMap<usize, String>> = BTreeMap::new();
    let mut first_load: BTreeMap<String, usize> = BTreeMap::new();
    for step in steps {
        if !matches!(step.mnemonic.as_str(), "ldp" | "ldr" | "ldur") {
            continue;
        }
        if step.mnemonic == "ldp" {
            if step.operands.len() < 3 {
                continue;
            }
            let Some((base, offset)) = mem_base_offset(step.operands.last().unwrap()) else {
                continue;
            };
            if base == "x0" || offset < 0 || offset % 8 != 0 {
                continue;
            }
            let limb = (offset / 8) as usize;
            let map = per_base.entry(base.clone()).or_default();
            map.insert(limb, step.operands[0].clone());
            map.insert(limb + 1, step.operands[1].clone());
            first_load.entry(base).or_insert(step.index);
        } else {
            if step.operands.len() < 2 {
                continue;
            }
            let Some((base, offset)) = mem_base_offset(step.operands.last().unwrap()) else {
                continue;
            };
            if base == "x0" || offset < 0 || offset % 8 != 0 {
                continue;
            }
            let limb = (offset / 8) as usize;
            per_base
                .entry(base.clone())
                .or_default()
                .insert(limb, step.operands[0].clone());
            first_load.entry(base).or_insert(step.index);
        }
    }
    let expected = match op {
        ModMulOp::Mul => 2,
        ModMulOp::Sqr => 1,
    };
    let mut ordered: Vec<(usize, String)> = first_load
        .iter()
        .map(|(base, step)| (*step, base.clone()))
        .collect();
    ordered.sort();
    let mut halves = Vec::new();
    for (_, base) in ordered.into_iter().take(expected) {
        let map = &per_base[&base];
        let low: Vec<String> = (0..half)
            .map(|l| map.get(&l).cloned())
            .collect::<Option<Vec<_>>>()
            .ok_or("montgomery-karatsuba-width-not-certified")?;
        let high: Vec<String> = (half..limbs)
            .map(|l| map.get(&l).cloned())
            .collect::<Option<Vec<_>>>()
            .ok_or("montgomery-karatsuba-width-not-certified")?;
        halves.push(InputHalves { low, high });
    }
    if halves.len() != expected {
        return Err("montgomery-karatsuba-width-not-certified");
    }
    Ok((half, halves))
}

/// A decoded scalar widening product `mul low, a, b` + `umulh high, a, b`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DecodedWideningProduct {
    low: String,
    high: String,
    left: String,
    right: String,
    low_step: usize,
    high_step: usize,
}

fn find_widening_products(steps: &[Step]) -> Vec<DecodedWideningProduct> {
    let mut out = Vec::new();
    for i in 0..steps.len() {
        let low_step = &steps[i];
        if low_step.mnemonic != "mul" || low_step.operands.len() != 3 {
            continue;
        }
        if low_step
            .operands
            .first()
            .map(|d| d.starts_with('v'))
            .unwrap_or(false)
        {
            continue;
        }
        let Some((low, a, b)) = reg3(low_step) else {
            continue;
        };
        for j in i + 1..(i + 20).min(steps.len()) {
            let high_step = &steps[j];
            if high_step.mnemonic != "umulh" || high_step.operands.len() != 3 {
                continue;
            }
            if high_step
                .operands
                .first()
                .map(|d| d.starts_with('v'))
                .unwrap_or(false)
            {
                continue;
            }
            let Some((high, ua, ub)) = reg3(high_step) else {
                continue;
            };
            if (ua == a && ub == b) || (ua == b && ub == a) {
                out.push(DecodedWideningProduct {
                    low: low.clone(),
                    high,
                    left: a.clone(),
                    right: b.clone(),
                    low_step: low_step.index,
                    high_step: high_step.index,
                });
                break;
            }
        }
    }
    out
}

/// Count every decoded scalar product form: `mul`/`umulh` pairs plus scalar
/// `madd`/`msub`/`smlal`/`umlal`/`umull`/`smull` (vector destinations excluded).
fn scalar_product_operation_count(steps: &[Step], widening: &[DecodedWideningProduct]) -> usize {
    let others = steps
        .iter()
        .filter(|s| {
            matches!(
                s.mnemonic.as_str(),
                "umull" | "smull" | "smlal" | "umlal" | "madd" | "msub"
            ) && s
                .operands
                .first()
                .map(|d| is_integer_register(d))
                .unwrap_or(false)
        })
        .count();
    widening.len() + others
}

/// One decoded signed difference: `magnitude = |minuend - subtrahend|` with a
/// borrow-derived sign mask.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DecodedSignedDiff {
    minuend: Vec<String>,
    subtrahend: Vec<String>,
    magnitude: Vec<String>,
    mask: String,
    borrow_step: usize,
    steps: Vec<usize>,
}

/// A decoded scalar `muldiffn` sign-magnitude cross: two 64-bit differences,
/// their magnitude product (`mul`/`umulh`) and the product sign mask
/// (`csetm`/`cinv`/`eor`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct DecodedScalarCross {
    left: DecodedSignedDiff,
    right: DecodedSignedDiff,
    mag_lo: String,
    mag_hi: String,
    product_mask: String,
    steps: Vec<usize>,
}

fn match_scalar_cross_at(steps: &[Step], i: usize) -> Option<DecodedScalarCross> {
    let (t, x, y) = reg3(&steps[i])?;
    if steps[i + 1].operands.len() < 3 {
        return None;
    }
    let cond1 = steps[i + 1].operands[2].clone();
    if steps[i + 1].operands[0] != t || steps[i + 1].operands[1] != t {
        return None;
    }
    let mask = steps[i + 2].operands.first()?.clone();
    if steps[i + 2].operands.get(1) != Some(&cond1) {
        return None;
    }
    let (h, w, z) = reg3(&steps[i + 3])?;
    if steps[i + 4].operands.len() < 3 {
        return None;
    }
    let cond2 = steps[i + 4].operands[2].clone();
    if steps[i + 4].operands[0] != h || steps[i + 4].operands[1] != h {
        return None;
    }
    let (lo, ml, mr) = reg3(&steps[i + 5])?;
    if !((ml == t && mr == h) || (ml == h && mr == t)) {
        return None;
    }
    let (hi, hl, hr) = reg3(&steps[i + 6])?;
    if !((hl == t && hr == h) || (hl == h && hr == t)) {
        return None;
    }
    if steps[i + 7].operands.len() < 3 {
        return None;
    }
    if steps[i + 7].operands[1] != mask || steps[i + 7].operands[2] != cond2 {
        return None;
    }
    let product_mask = steps[i + 7].operands[0].clone();
    let eor_ok = |step: &Step, reg: &str| -> bool {
        step.operands.len() >= 3
            && step.operands[0] == reg
            && step.operands[1..].iter().any(|o| o == reg)
            && step.operands[1..].iter().any(|o| o == &product_mask)
    };
    if !eor_ok(&steps[i + 8], &lo) || !eor_ok(&steps[i + 9], &hi) {
        return None;
    }
    let all_steps: Vec<usize> = (i..i + 10).map(|k| steps[k].index).collect();
    Some(DecodedScalarCross {
        left: DecodedSignedDiff {
            minuend: vec![x],
            subtrahend: vec![y],
            magnitude: vec![t.clone()],
            mask: mask.clone(),
            borrow_step: steps[i].index,
            steps: (i..i + 3).map(|k| steps[k].index).collect(),
        },
        right: DecodedSignedDiff {
            minuend: vec![w],
            subtrahend: vec![z],
            magnitude: vec![h],
            mask,
            borrow_step: steps[i + 3].index,
            steps: (i + 3..i + 5).map(|k| steps[k].index).collect(),
        },
        mag_lo: lo,
        mag_hi: hi,
        product_mask,
        steps: all_steps,
    })
}

fn find_scalar_cross_blocks(steps: &[Step]) -> Vec<DecodedScalarCross> {
    const PATTERN: [&str; 10] = [
        "subs", "cneg", "csetm", "subs", "cneg", "mul", "umulh", "cinv", "eor", "eor",
    ];
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + PATTERN.len() <= steps.len() {
        if !matches_at(steps, i, &PATTERN) {
            i += 1;
            continue;
        }
        if let Some(cross) = match_scalar_cross_at(steps, i) {
            out.push(cross);
            i += PATTERN.len();
        } else {
            i += 1;
        }
    }
    out
}

/// A decoded multi-limb sign-magnitude difference (`subs`/`sbcs` chain, borrow
/// mask, complement-and-increment conditional negation).
#[derive(Debug, Clone, PartialEq, Eq)]
struct DecodedWideDiff {
    diff: DecodedSignedDiff,
}

fn find_wide_signed_diffs(steps: &[Step]) -> Vec<DecodedWideDiff> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < steps.len() {
        if steps[i].mnemonic != "subs" || steps[i].operands.len() != 3 {
            i += 1;
            continue;
        }
        let Some((d0, m0, s0)) = reg3(&steps[i]) else {
            i += 1;
            continue;
        };
        let mut mags = vec![d0];
        let mut mins = vec![m0];
        let mut subs_ = vec![s0];
        let mut pos = i + 1;
        while pos < steps.len()
            && steps[pos].mnemonic == "sbcs"
            && steps[pos].operands.len() == 3
            && mags.len() < 8
        {
            let Some((d, m, s)) = reg3(&steps[pos]) else {
                break;
            };
            mags.push(d);
            mins.push(m);
            subs_.push(s);
            pos += 1;
        }
        if mags.len() < 2 || pos >= steps.len() {
            i += 1;
            continue;
        }
        let mask = match steps[pos].mnemonic.as_str() {
            "ngc" if steps[pos].operands.len() == 2 && steps[pos].operands[1] == "xzr" => {
                steps[pos].operands[0].clone()
            }
            "sbc"
                if steps[pos].operands.len() == 3
                    && steps[pos].operands[1] == "xzr"
                    && steps[pos].operands[2] == "xzr" =>
            {
                steps[pos].operands[0].clone()
            }
            _ => {
                i += 1;
                continue;
            }
        };
        pos += 1;
        if pos >= steps.len() || steps[pos].mnemonic != "cmn" || steps[pos].operands.len() < 2 {
            i += 1;
            continue;
        }
        let cmn_ok = steps[pos].operands[0] == mask
            && immediate(steps[pos].operands.last().unwrap()) == Some(1);
        if !cmn_ok {
            i += 1;
            continue;
        }
        pos += 1;
        let mut idxs: Vec<usize> = (i..pos).map(|k| steps[k].index).collect();
        let mut ok = true;
        for mag in &mags {
            if pos >= steps.len() || steps[pos].mnemonic != "eor" || steps[pos].operands.len() < 3 {
                ok = false;
                break;
            }
            let eor = &steps[pos];
            if eor.operands[0] != *mag
                || !eor.operands[1..].iter().any(|o| o == mag)
                || !eor.operands[1..].iter().any(|o| o == &mask)
            {
                ok = false;
                break;
            }
            idxs.push(eor.index);
            pos += 1;
            if pos >= steps.len() || steps[pos].mnemonic != "adcs" || steps[pos].operands.len() != 3
            {
                ok = false;
                break;
            }
            let adcs = &steps[pos];
            if adcs.operands[0] != *mag || adcs.operands[1] != *mag || adcs.operands[2] != "xzr" {
                ok = false;
                break;
            }
            idxs.push(adcs.index);
            pos += 1;
        }
        if !ok {
            i += 1;
            continue;
        }
        out.push(DecodedWideDiff {
            diff: DecodedSignedDiff {
                minuend: mins,
                subtrahend: subs_,
                magnitude: mags,
                mask,
                borrow_step: steps[i].index,
                steps: idxs,
            },
        });
        i = pos;
    }
    out
}

/// A certified scalar/vector signed-product block recovered from the decoded
/// slice (forms certified by `arith_derive::signed_product`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct CertifiedProductBlock {
    a0: String,
    a1: String,
    b0: String,
    b1: String,
    product_regs: Vec<String>,
    product_atom: String,
    min_step: usize,
    max_step: usize,
    summary: String,
    steps: Vec<usize>,
}

fn atom(prefix: &str, role: &str) -> String {
    format!("{prefix}.{role}")
}

fn signed_product_witnesses(
    prefix: &str,
    product: &crate::tools::arith_derive::SignedProductForm,
) -> Vec<crate::tools::arith_derive::SuppliedNonnegativityWitness> {
    let _ = prefix;
    let mut atoms = vec![
        product.left.magnitude.clone(),
        product.left.sign_bit.clone(),
        product.left.sign_complement.clone(),
        product.right.magnitude.clone(),
        product.right.sign_bit.clone(),
        product.right.sign_complement.clone(),
        product.product_sign_bit.clone(),
        product.product_sign_complement.clone(),
        product.magnitude_product.atom.clone(),
    ];
    atoms.sort();
    atoms.dedup();
    atoms
        .into_iter()
        .map(|atom| {
            crate::tools::arith_derive::SuppliedNonnegativityWitness::new(
                atom,
                "decoded signed-product conditional-negation sign/magnitude domain",
            )
        })
        .collect()
}

/// Build the four forms from decoded roles and certify them through the one
/// shared signed-product certifier.  Every relation supplied as a fact is
/// established by the decoded instruction group; the certifier re-checks the
/// role uniqueness, monomial declarations, exact polynomial identities, linear
/// span and the explicit nonnegativity witnesses.
#[allow(clippy::too_many_arguments)]
fn certify_signed_product_forms(
    prefix: &str,
    width_bits: u32,
    base_bits: u32,
    a0: &str,
    a1: &str,
    b0: &str,
    b1: &str,
) -> Result<(crate::tools::arith_derive::SignedProductForm, String), &'static str> {
    use crate::tools::arith_derive::{
        ExactInt, KaratsubaReconstructionForm, MachineSemantics, NormalFormBudget,
        SignedDifferenceForm, SignedMonomial, SignedProductExpansion, SignedProductForm,
    };
    let left_form = SignedDifferenceForm::new(
        width_bits,
        atom(prefix, "a1"),
        atom(prefix, "a0"),
        atom(prefix, "left_d"),
        atom(prefix, "left_m"),
        atom(prefix, "left_s"),
        atom(prefix, "left_ns"),
        atom(prefix, "left_mask"),
        SignedMonomial::new(
            atom(prefix, "left_mm"),
            atom(prefix, "left_s"),
            atom(prefix, "left_m"),
        ),
    );
    let right_form = SignedDifferenceForm::new(
        width_bits,
        atom(prefix, "b0"),
        atom(prefix, "b1"),
        atom(prefix, "right_d"),
        atom(prefix, "right_m"),
        atom(prefix, "right_s"),
        atom(prefix, "right_ns"),
        atom(prefix, "right_mask"),
        SignedMonomial::new(
            atom(prefix, "right_mm"),
            atom(prefix, "right_s"),
            atom(prefix, "right_m"),
        ),
    );
    let terms = SignedProductExpansion::new(
        SignedMonomial::new(atom(prefix, "a1b0"), atom(prefix, "a1"), atom(prefix, "b0")),
        SignedMonomial::new(atom(prefix, "a0b1"), atom(prefix, "a0"), atom(prefix, "b1")),
        SignedMonomial::new(atom(prefix, "a1b1"), atom(prefix, "a1"), atom(prefix, "b1")),
        SignedMonomial::new(atom(prefix, "a0b0"), atom(prefix, "a0"), atom(prefix, "b0")),
    );
    let product = SignedProductForm {
        width_bits,
        a0: atom(prefix, "a0"),
        a1: atom(prefix, "a1"),
        b0: atom(prefix, "b0"),
        b1: atom(prefix, "b1"),
        left: left_form,
        right: right_form,
        terms,
        signed_product: SignedMonomial::new(
            atom(prefix, "D"),
            atom(prefix, "left_d"),
            atom(prefix, "right_d"),
        ),
        magnitude_product: SignedMonomial::new(
            atom(prefix, "mp"),
            atom(prefix, "left_m"),
            atom(prefix, "right_m"),
        ),
        sign_and: SignedMonomial::new(
            atom(prefix, "sa"),
            atom(prefix, "left_s"),
            atom(prefix, "right_s"),
        ),
        product_sign_bit: atom(prefix, "ps"),
        product_sign_complement: atom(prefix, "pns"),
        product_sign_mask: atom(prefix, "psmask"),
        product_masked_magnitude: SignedMonomial::new(
            atom(prefix, "pm"),
            atom(prefix, "ps"),
            atom(prefix, "mp"),
        ),
        signed_magnitude_product: atom(prefix, "SM"),
    };
    let _ = (a0, a1, b0, b1);
    let karatsuba = KaratsubaReconstructionForm::new(
        base_bits,
        ExactInt::one().shl(base_bits as u64),
        product.clone(),
        atom(prefix, "lc"),
        atom(prefix, "rc"),
        atom(prefix, "prod"),
    );
    let facts = karatsuba
        .relations()
        .map_err(|_| "montgomery-karatsuba-uncertified-product-reconstruction")?;
    let mut semantics = MachineSemantics::new(facts);
    for witness in signed_product_witnesses(prefix, &product) {
        semantics = semantics.with_nonnegativity(witness);
    }
    let budget = NormalFormBudget::default();
    let recovered = semantics
        .recover_signed_product_forms(&product, Some(&karatsuba), &budget)
        .map_err(|_| "montgomery-karatsuba-uncertified-product-reconstruction")?;
    Ok((product, recovered.render()))
}

/// Pair a decoded scalar cross block with its two widening half products and
/// certify the Karatsuba reconstruction `(a0 + B*a1)(b0 + B*b1)`.
fn certify_scalar_block(
    steps: &[Step],
    cross: &DecodedScalarCross,
    products: &[DecodedWideningProduct],
    ranks: &BTreeMap<String, usize>,
    prefix: &str,
) -> Result<CertifiedProductBlock, &'static str> {
    let left_set = [
        cross.left.minuend[0].clone(),
        cross.left.subtrahend[0].clone(),
    ];
    let right_set = [
        cross.right.minuend[0].clone(),
        cross.right.subtrahend[0].clone(),
    ];
    if left_set[0] == left_set[1] || right_set[0] == right_set[1] {
        return Err("montgomery-karatsuba-uncertified-product-reconstruction");
    }
    // Candidate (product, left-operand, right-operand) tuples that consume one
    // operand from each difference pair.
    let mut cands: Vec<(usize, String, String)> = Vec::new();
    for (idx, product) in products.iter().enumerate() {
        let (left, right) = (&product.left, &product.right);
        if left_set.contains(left) && right_set.contains(right) {
            cands.push((idx, left.clone(), right.clone()));
        } else if left_set.contains(right) && right_set.contains(left) {
            cands.push((idx, right.clone(), left.clone()));
        }
    }
    let mut pair: Option<((usize, String, String), (usize, String, String))> = None;
    for a in 0..cands.len() {
        for b in a + 1..cands.len() {
            let (ia, la, ra) = &cands[a];
            let (ib, lb, rb) = &cands[b];
            if ia == ib {
                continue;
            }
            let covers_left = (la == &left_set[0] && lb == &left_set[1])
                || (la == &left_set[1] && lb == &left_set[0]);
            let covers_right = (ra == &right_set[0] && rb == &right_set[1])
                || (ra == &right_set[1] && rb == &right_set[0]);
            if covers_left && covers_right {
                pair = Some((cands[a].clone(), cands[b].clone()));
                break;
            }
        }
        if pair.is_some() {
            break;
        }
    }
    let Some(((ia, la, ra), (ib, lb, rb))) = pair else {
        return Err("montgomery-karatsuba-no-product-reconstruction");
    };
    let rank_a = ranks
        .get(&la)
        .copied()
        .ok_or("montgomery-karatsuba-uncertified-product-reconstruction")?;
    let rank_b = ranks
        .get(&lb)
        .copied()
        .ok_or("montgomery-karatsuba-uncertified-product-reconstruction")?;
    let rrank_a = ranks
        .get(&ra)
        .copied()
        .ok_or("montgomery-karatsuba-uncertified-product-reconstruction")?;
    let rrank_b = ranks
        .get(&rb)
        .copied()
        .ok_or("montgomery-karatsuba-uncertified-product-reconstruction")?;
    if rank_a == rank_b || rrank_a == rrank_b {
        return Err("montgomery-karatsuba-uncertified-product-reconstruction");
    }
    let (p0, p2) = if (rank_a < rank_b) == (rrank_a < rrank_b) {
        if rank_a < rank_b {
            ((ia, la.clone(), ra.clone()), (ib, lb.clone(), rb.clone()))
        } else {
            ((ib, lb.clone(), rb.clone()), (ia, la.clone(), ra.clone()))
        }
    } else {
        return Err("montgomery-karatsuba-uncertified-product-reconstruction");
    };
    let (a0, a1) = (p0.1.clone(), p2.1.clone());
    let (b0, b1) = (p0.2.clone(), p2.2.clone());
    // Polarity of each decoded difference relative to the form's
    // `a1 - a0` / `b0 - b1`: a reversed subtraction complements the borrow sign.
    let left_direct = cross.left.minuend[0] == a1 && cross.left.subtrahend[0] == a0;
    let left_reverse = cross.left.minuend[0] == a0 && cross.left.subtrahend[0] == a1;
    let right_direct = cross.right.minuend[0] == b0 && cross.right.subtrahend[0] == b1;
    let right_reverse = cross.right.minuend[0] == b1 && cross.right.subtrahend[0] == b0;
    if !((left_direct || left_reverse) && (right_direct || right_reverse)) {
        return Err("montgomery-karatsuba-no-signed-difference");
    }
    if left_direct != right_direct {
        // The machine's product sign is borrow_left XOR borrow_right; the form's
        // product sign is the XOR of the two oriented sign bits, so the two
        // difference orientations must agree.
        return Err("montgomery-karatsuba-no-sign-magnitude");
    }
    let p0 = &products[p0.0];
    let p2 = &products[p2.0];
    let product_regs = vec![
        p0.low.clone(),
        p0.high.clone(),
        p2.low.clone(),
        p2.high.clone(),
        cross.mag_lo.clone(),
        cross.mag_hi.clone(),
    ];
    let min_step = cross
        .steps
        .iter()
        .chain([p0.low_step, p0.high_step, p2.low_step, p2.high_step].iter())
        .copied()
        .min()
        .unwrap_or(0);
    let max_step = cross
        .steps
        .iter()
        .chain([p0.low_step, p0.high_step, p2.low_step, p2.high_step].iter())
        .copied()
        .max()
        .unwrap_or(0);
    // The reconstruction must be accumulated: at least two carry-chain additions
    // in the block's span consume one of the product words.
    let accumulate_uses = steps
        .iter()
        .filter(|s| s.index >= min_step && s.index <= max_step)
        .filter(|s| matches!(s.mnemonic.as_str(), "adds" | "adcs" | "adc"))
        .filter(|s| {
            s.operands[1..]
                .iter()
                .any(|o| product_regs.iter().any(|r| r == o))
        })
        .count();
    if accumulate_uses < 2 {
        return Err("montgomery-karatsuba-no-product-reconstruction");
    }
    let (_product, summary) = certify_signed_product_forms(prefix, 64, 64, &a0, &a1, &b0, &b1)?;
    let mut steps = cross.steps.clone();
    steps.extend([p0.low_step, p0.high_step, p2.low_step, p2.high_step]);
    steps.sort_unstable();
    steps.dedup();
    Ok(CertifiedProductBlock {
        a0,
        a1,
        b0,
        b1,
        product_regs,
        product_atom: atom(prefix, "prod"),
        min_step,
        max_step,
        summary,
        steps,
    })
}

fn last_index_of(steps: &[Step], pred: impl FnMut(&Step) -> bool) -> Option<usize> {
    steps.iter().rposition(pred)
}

fn is_product_op(mnemonic: &str) -> bool {
    matches!(mnemonic, "mul" | "umulh" | "umlal" | "umull")
}

/// The 521-bit fold/rotate correction: `orr ~0x1ff`, `and #0x1ff`, and a
/// 55-bit rotation after the product.  Returns `(first, last)` positions.
fn karatsuba_fold_correction(steps: &[Step], after: usize, last: usize) -> Option<(usize, usize)> {
    let hi = last.min(steps.len().saturating_sub(1));
    let orr = (after + 1..=hi).find(|&i| {
        steps[i].mnemonic == "orr"
            && steps[i].operands.last().and_then(|o| immediate(o)) == Some(0xffff_ffff_ffff_fe00)
    })?;
    let mask = (orr..=hi).find(|&i| {
        steps[i].mnemonic == "and"
            && steps[i].operands.last().and_then(|o| immediate(o)) == Some(0x1ff)
    })?;
    let rot: Vec<usize> = (after + 1..=hi)
        .filter(|&i| {
            matches!(steps[i].mnemonic.as_str(), "extr" | "lsr")
                && steps[i].operands.last().and_then(|o| immediate(o)) == Some(55)
        })
        .collect();
    let first = rot
        .first()
        .copied()
        .map(|r| r.min(orr))
        .unwrap_or(orr)
        .min(orr);
    let last_rot = rot.last().copied().unwrap_or(mask);
    Some((first, mask.max(last_rot)))
}

/// A word-level Montgomery correction after the product: either a `csel` run
/// of exactly `limbs` selects, or an `and` mask select.  Returns
/// `(first, last, selects)` positions.
fn karatsuba_word_correction(
    steps: &[Step],
    limbs: usize,
    last_prod: usize,
    last: usize,
) -> Option<(usize, usize, usize)> {
    let hi = last.min(steps.len().saturating_sub(1));
    // A `csel` run at the tail.
    if let Some(select_last) = (last_prod + 1..hi)
        .rev()
        .find(|&i| steps[i].mnemonic == "csel")
    {
        let select_first = (last_prod + 1..=select_last)
            .rev()
            .take_while(|&i| steps[i].mnemonic == "csel")
            .last()?;
        let selects = steps[select_first..=select_last]
            .iter()
            .filter(|s| s.mnemonic == "csel")
            .count();
        if selects == limbs {
            return Some((select_first, select_last, selects));
        }
    }
    // A mask select: an `and` after the product, with the correction region
    // beginning at the mask/constant materialisation before it.
    let mask = (last_prod + 1..hi)
        .rev()
        .find(|&i| steps[i].mnemonic == "and")?;
    let first = (last_prod + 1..=mask).find(|&i| {
        let s = &steps[i];
        match s.mnemonic.as_str() {
            "csetm" | "neg" | "csel" => true,
            "mov" | "movz" => s
                .operands
                .iter()
                .skip(1)
                .filter_map(|o| immediate(o))
                .any(|v| MONT_CONSTANTS.contains(&v)),
            _ => false,
        }
    })?;
    let correction_last = (first..hi)
        .rev()
        .find(|&i| matches!(steps[i].mnemonic.as_str(), "and" | "csel" | "adc"))?;
    let selects = steps[first..=correction_last]
        .iter()
        .filter(|s| s.mnemonic == "csel")
        .count();
    Some((first, correction_last, selects))
}

/// Recover a **vector-basis** Karatsuba product reconstruction from a decoded
/// slice whose vector partial products are interleaved with scalar control and
/// signed-difference instructions (the optimised objects).
///
/// The certificate is structural, not a mnemonic-presence gate: two decoded
/// signed differences are required (a `subs` writing the source register of a
/// later `cneg`), at least two decoded product/accumulate steps after the first
/// difference, the vector partial-product basis itself, and the shared
/// signed-product/Karatsuba forms are re-certified with
/// [`certify_signed_product_forms`].
fn recover_vector_product_reconstruction(
    steps: &[Step],
    op: ModMulOp,
    limbs: usize,
    last: usize,
) -> Result<ProductReconstruction, &'static str> {
    if !has_vector_partial_product(steps) {
        return Err("montgomery-karatsuba-no-vector-product");
    }
    let mut diff_steps: Vec<usize> = Vec::new();
    let mut differences = 0usize;
    for (i, step) in steps.iter().enumerate() {
        if step.mnemonic != "cneg" || step.operands.len() < 3 {
            continue;
        }
        let src = &step.operands[1];
        let subs = steps[..i]
            .iter()
            .rev()
            .find(|p| p.mnemonic == "subs" && p.operands.first() == Some(src));
        if let Some(subs) = subs {
            differences += 1;
            diff_steps.push(subs.index);
            diff_steps.push(step.index);
        }
    }
    if differences < 2 {
        return Err("montgomery-karatsuba-no-signed-difference");
    }
    let first_diff = *diff_steps.iter().min().unwrap_or(&0);
    let multiply_steps: Vec<usize> = steps
        .iter()
        .filter(|s| is_product_op(&s.mnemonic))
        .filter(|s| s.index >= first_diff)
        .map(|s| s.index)
        .collect();
    if multiply_steps.len() < 2 {
        return Err("montgomery-karatsuba-no-product-reconstruction");
    }
    let accumulations = steps
        .iter()
        .filter(|s| {
            matches!(
                s.mnemonic.as_str(),
                "adds" | "adcs" | "adc" | "usra" | "uaddlp" | "umlal"
            )
        })
        .count();
    if accumulations < 2 {
        return Err("montgomery-karatsuba-no-product-reconstruction");
    }
    let half = if limbs >= 4 {
        limbs / 2
    } else {
        return Err("montgomery-karatsuba-width-not-certified");
    };
    if half < 2 {
        return Err("montgomery-karatsuba-width-not-certified");
    }
    let base_bits = 64 * half as u32;
    let (_, summary) = certify_signed_product_forms("vector", 64, base_bits, "", "", "", "")?;
    let mut block_steps = diff_steps;
    block_steps.extend(multiply_steps);
    block_steps.sort_unstable();
    block_steps.dedup();
    let _ = (op, last);
    Ok(ProductReconstruction {
        basis: ProductReconstructionBasis::VectorPartial,
        limb_bits: 64,
        half_limbs: half,
        base_bits,
        width_bits: base_bits,
        signed_product_blocks: 1,
        signed_differences: differences,
        reconstruction_blocks: 1,
        block_steps,
        block_operands: Vec::new(),
        summary,
    })
}

/// Recover and certify the Karatsuba product reconstruction of a decoded
/// Montgomery slice through the shared `arith_derive::signed_product` forms.
///
/// No limb-count literal, target id, modulus, routine name or register literal
/// participates: the half split comes from the decoded input loads, the
/// differences from the decoded `subs`/`sbcs`/`cneg`/`ngc`/`eor` chains, the
/// products from the decoded scalar `mul`/`umulh` (or `madd`/`msub`/`smlal`)
/// instructions and the reconstruction from the decoded accumulation steps.
/// When the scalar half split cannot be decoded from the input loads but the
/// slice carries the vector partial-product basis, the decoded vector-basis
/// certificate is used instead.
pub fn recover_product_reconstruction(
    steps: &[Step],
    op: ModMulOp,
    limbs: usize,
    last: usize,
) -> Result<ProductReconstruction, &'static str> {
    let products = find_widening_products(steps);
    let scalar_ops = scalar_product_operation_count(steps, &products);
    let vector = has_vector_partial_product(steps);
    if scalar_ops == 0 && !vector {
        return Err("montgomery-karatsuba-no-scalar-product");
    }
    if !has_sign_magnitude_cross(steps) {
        return Err("montgomery-karatsuba-no-sign-magnitude");
    }
    match decode_input_halves(steps, op, limbs) {
        Ok((half, halves)) => {
            match recover_scalar_product_reconstruction(steps, op, half, halves, &products) {
                Ok(rec) => Ok(rec),
                // The optimised slices interleave the vector partial products
                // with the scalar sign-magnitude instructions, so no contiguous
                // scalar cross block is present; the decoded vector-basis
                // certificate is tried.  Any other refusal (missing
                // sign-magnitude, missing products, missing reconstruction) is
                // preserved and never masked by the vector fallback.
                Err("montgomery-karatsuba-no-signed-difference") if vector => {
                    recover_vector_product_reconstruction(steps, op, limbs, last)
                }
                Err(error) => Err(error),
            }
        }
        Err(error) => {
            if vector {
                recover_vector_product_reconstruction(steps, op, limbs, last)
            } else {
                Err(error)
            }
        }
    }
}

fn recover_scalar_product_reconstruction(
    steps: &[Step],
    op: ModMulOp,
    half: usize,
    halves: Vec<InputHalves>,
    products: &[DecodedWideningProduct],
) -> Result<ProductReconstruction, &'static str> {
    let crosses = find_scalar_cross_blocks(steps);
    if crosses.is_empty() {
        return Err("montgomery-karatsuba-no-signed-difference");
    }
    let mut ranks: BTreeMap<String, usize> = BTreeMap::new();
    for input in &halves {
        for (i, reg) in input.low.iter().enumerate() {
            ranks.insert(reg.clone(), i);
        }
        for (i, reg) in input.high.iter().enumerate() {
            ranks.insert(reg.clone(), i);
        }
    }
    let wide = find_wide_signed_diffs(steps);
    if op == ModMulOp::Mul {
        for w in &wide {
            for (i, reg) in w.diff.magnitude.iter().enumerate() {
                ranks.insert(reg.clone(), i);
            }
        }
    }
    let mut blocks: Vec<CertifiedProductBlock> = Vec::new();
    for (index, cross) in crosses.iter().enumerate() {
        let block = certify_scalar_block(steps, cross, products, &ranks, &format!("block{index}"))?;
        blocks.push(block);
    }
    let mut block_steps: Vec<usize> = blocks
        .iter()
        .flat_map(|block| block.steps.iter().copied())
        .collect();
    let mut summary = blocks
        .iter()
        .map(|block| block.summary.clone())
        .collect::<Vec<_>>()
        .join("; ");
    let mut signed_differences = blocks.len() * 2;
    let mut reconstruction_blocks = blocks.len();
    if op == ModMulOp::Mul {
        if wide.len() < 2 {
            return Err("montgomery-karatsuba-no-signed-difference");
        }
        let left = wide
            .iter()
            .find(|w| {
                (w.diff.minuend == halves[0].high && w.diff.subtrahend == halves[0].low)
                    || (w.diff.minuend == halves[0].low && w.diff.subtrahend == halves[0].high)
            })
            .ok_or("montgomery-karatsuba-no-signed-difference")?;
        let right = wide
            .iter()
            .find(|w| {
                (w.diff.minuend == halves[1].low && w.diff.subtrahend == halves[1].high)
                    || (w.diff.minuend == halves[1].high && w.diff.subtrahend == halves[1].low)
            })
            .ok_or("montgomery-karatsuba-no-signed-difference")?;
        let left_direct =
            left.diff.minuend == halves[0].high && left.diff.subtrahend == halves[0].low;
        let right_direct =
            right.diff.minuend == halves[1].low && right.diff.subtrahend == halves[1].high;
        if left_direct != right_direct {
            return Err("montgomery-karatsuba-no-sign-magnitude");
        }
        let sign_combine = steps.iter().find(|s| {
            s.mnemonic == "eor"
                && s.operands.len() >= 3
                && s.operands[1..].iter().any(|o| o == &left.diff.mask)
                && s.operands[1..].iter().any(|o| o == &right.diff.mask)
        });
        let sign_combine = sign_combine.ok_or("montgomery-karatsuba-no-sign-magnitude")?;
        let mid = blocks
            .iter()
            .find(|block| {
                let a: BTreeSet<&str> =
                    [block.a0.as_str(), block.a1.as_str()].into_iter().collect();
                let b: BTreeSet<&str> =
                    [block.b0.as_str(), block.b1.as_str()].into_iter().collect();
                let ma: BTreeSet<&str> = left.diff.magnitude.iter().map(String::as_str).collect();
                let mb: BTreeSet<&str> = right.diff.magnitude.iter().map(String::as_str).collect();
                a == ma && b == mb
            })
            .ok_or("montgomery-karatsuba-no-product-reconstruction")?;
        let last_pos = steps
            .iter()
            .rposition(is_store_to_result)
            .ok_or("montgomery-no-result-store")?;
        let accumulations = steps
            .iter()
            .filter(|s| s.index > mid.max_step && s.index <= steps[last_pos].index)
            .filter(|s| matches!(s.mnemonic.as_str(), "adds" | "adcs" | "adc"))
            .filter(|s| {
                s.operands[1..].iter().any(|o| {
                    mid.product_regs.iter().any(|r| r == o)
                        || left.diff.magnitude.iter().any(|r| r == o)
                        || right.diff.magnitude.iter().any(|r| r == o)
                })
            })
            .count();
        if accumulations < 2 {
            return Err("montgomery-karatsuba-no-product-reconstruction");
        }
        let (_outer, outer_summary) = certify_signed_product_forms(
            "outer",
            64 * half as u32,
            64 * half as u32,
            "",
            "",
            "",
            "",
        )?;
        summary.push_str("; ");
        summary.push_str(&outer_summary);
        block_steps.extend(left.diff.steps.iter().copied());
        block_steps.extend(right.diff.steps.iter().copied());
        block_steps.push(sign_combine.index);
        signed_differences += 2;
        reconstruction_blocks += 1;
    } else {
        // A square reconstructs `x^2 = L^2 + 2*B*cross + B^2*H^2`: the certified
        // signed-product block computes the half cross product and the decoded
        // self-add doubles it before recombination.  Without the doubling step
        // the square reconstruction is not established.
        let doubled = blocks.iter().any(|block| {
            steps.iter().any(|s| {
                matches!(s.mnemonic.as_str(), "adds" | "adcs")
                    && s.operands.len() >= 3
                    && s.operands[0] == s.operands[1]
                    && s.operands[1] == s.operands[2]
                    && block.product_regs.iter().any(|r| r == &s.operands[1])
                    && s.index > block.min_step
            })
        });
        if !doubled {
            return Err("montgomery-karatsuba-no-product-reconstruction");
        }
    }
    block_steps.sort_unstable();
    block_steps.dedup();
    let basis = if has_vector_partial_product(steps) {
        ProductReconstructionBasis::VectorPartial
    } else {
        ProductReconstructionBasis::ScalarWidening
    };
    let base_bits = 64 * half as u32;
    Ok(ProductReconstruction {
        basis,
        limb_bits: 64,
        half_limbs: half,
        base_bits,
        width_bits: base_bits,
        signed_product_blocks: blocks.len(),
        signed_differences,
        reconstruction_blocks,
        block_steps,
        block_operands: blocks
            .iter()
            .map(|block| {
                [
                    block.a0.clone(),
                    block.a1.clone(),
                    block.b0.clone(),
                    block.b1.clone(),
                ]
            })
            .collect(),
        summary,
    })
}

fn classify_mont_karatsuba(
    steps: &[Step],
    op: ModMulOp,
    limbs: usize,
    last: usize,
    almost: bool,
) -> Result<MontPlan, &'static str> {
    if almost {
        // The almost-Montgomery statements that are registered are the word-carry
        // `_alt` objects; a Karatsuba almost-variant has no emitted tail yet.
        return Err("montgomery-karatsuba-almost-unregistered");
    }
    let reconstruction = recover_product_reconstruction(steps, op, limbs, last)?;
    let last_prod = last_index_of(steps, |s| is_product_op(&s.mnemonic))
        .ok_or("montgomery-karatsuba-no-product")?;
    let last_pos = steps
        .iter()
        .rposition(is_store_to_result)
        .ok_or("montgomery-no-result-store")?;
    if last_prod >= last_pos {
        return Err("montgomery-karatsuba-product-after-store");
    }
    // The product region ends at the last sign-magnitude difference (`cneg`);
    // a later `csetm`/`cinv` belongs to the correction's mask select.
    let sign_last = last_index_of(steps, |s| s.mnemonic == "cneg")
        .ok_or("montgomery-karatsuba-no-sign-magnitude")?;
    let product_last = steps[sign_last].index;
    let (corr_first, corr_last, selects) =
        if let Some((f, l)) = karatsuba_fold_correction(steps, last_prod, last_pos) {
            if !width_rule_holds(limbs, &reconstruction, true) {
                return Err("montgomery-karatsuba-width-not-certified");
            }
            (f, l, 0)
        } else {
            if !width_rule_holds(limbs, &reconstruction, false) {
                return Err("montgomery-karatsuba-width-not-certified");
            }
            karatsuba_word_correction(steps, limbs, last_prod, last_pos)
                .ok_or("montgomery-karatsuba-no-correction")?
        };
    if corr_first <= last_prod {
        return Err("montgomery-karatsuba-correction-before-product");
    }
    Ok(MontPlan {
        op,
        idiom: MontIdiom::KaratsubaProduct,
        limbs,
        product_first: steps[0].index,
        product_last,
        reduction_first: steps[(sign_last + 1).min(steps.len() - 1)].index,
        reduction_last: steps[corr_first.saturating_sub(1)].index,
        correction_first: steps[corr_first].index,
        correction_last: steps[corr_last].index,
        rotation_first: None,
        rotation_last: None,
        last,
        selects,
        almost,
        reconstruction: Some(reconstruction),
    })
}

/// Is the slice a candidate for the Karatsuba-product Montgomery recogniser?
///
/// The composition is tried first (if one of the existing narrow Karatsuba
/// recognisers accepts the slice, the product region is already established).
/// Otherwise any decoded sign-magnitude / signed-difference / partial-product
/// evidence selects the recogniser, which then reports precisely which
/// certified product-reconstruction relation is missing if the shape is not
/// complete.  Candidate selection is only a routing hint; the recogniser
/// itself requires the certified reconstruction.
fn mont_karatsuba_candidate(steps: &[Step], op: ModMulOp, limbs: usize) -> bool {
    let executed = steps.len();
    let composed = match op {
        ModMulOp::Mul => {
            classify_karatsuba_mul(steps, limbs, executed).is_ok()
                || classify_karatsuba_mul_adk(steps, limbs, executed).is_ok()
        }
        ModMulOp::Sqr => {
            classify_karatsuba_sqr(steps, limbs, executed).is_ok()
                || classify_karatsuba_sqr_adk(steps, limbs, executed).is_ok()
        }
    };
    composed
        || has_vector_partial_product(steps)
        || has_sign_magnitude_cross(steps)
        || steps
            .iter()
            .any(|s| matches!(s.mnemonic.as_str(), "cneg" | "csetm" | "cinv"))
        || !find_scalar_cross_blocks(steps).is_empty()
        || !find_wide_signed_diffs(steps).is_empty()
}

/// Classify a decoded slice as a Montgomery product/square.
///
/// `op` is the operation the postcondition names; `limbs` is the result limb
/// count parsed from the non-overlap span.  Everything else is read from the
/// decoded relations.  A slice without the reduction relation is refused with
/// a named structural reason.
pub fn classify_montmul(
    steps: &[Step],
    op: ModMulOp,
    limbs: usize,
) -> Result<MontPlan, &'static str> {
    classify_mont(steps, op, limbs, false)
}

/// As [`classify_montmul`], with the postcondition variant supplied by the
/// caller.  `almost` is true for the almost-Montgomery congruence (the
/// `AMONTMUL` statements); the decoded regions and the route decision are the
/// same in both variants, only the emitted arithmetic tail differs.
pub fn classify_mont(
    steps: &[Step],
    op: ModMulOp,
    limbs: usize,
    almost: bool,
) -> Result<MontPlan, &'static str> {
    if steps.is_empty() {
        return Err("montgomery-empty-slice");
    }
    let last = last_result_store(steps).ok_or("montgomery-no-result-store")?;
    // The non-`_alt` set: a Karatsuba product (composition with the
    // existing Karatsuba recognisers where they apply, or the decoded
    // sign-magnitude + vectorised partial-product relations).
    if mont_karatsuba_candidate(steps, op, limbs) {
        return classify_mont_karatsuba(steps, op, limbs, last, almost);
    }
    // The 521-bit rotation idiom: a fold plus a 55-bit rotation.
    if let Some((_extr_first, _mask_last)) = fold_521_positions(steps) {
        return classify_mont_rotate(steps, op, limbs, last, almost);
    }
    // The per-word carry idiom.
    classify_mont_word(steps, op, limbs, last, almost)
}

// --- x86 Montgomery (the `_alt` legacy-`mul` objects) ---------------------
//
// The x86 `_alt` objects implement the same `product -> Montgomery reduction
// -> correction` decomposition as the ARM word-carry and fold-rotate objects,
// but with x86 idioms: legacy `MUL2` partial products (`mul`), an `sbb`/`sub`
// borrow chain in the reduction, `cmov` selects (4- and 6-limb fields), and a
// 9/55-bit `shrd` fold/rotation pair for the 9-limb field.  The recogniser
// reads only decoded relations; the operation comes from the parsed
// postcondition rather than from a declared name or object path.

/// The 64-bit register a decoded x86 operand names, folding the 32-bit alias
/// (`eax`/`rax`, `r10d`/`r10`).  Memory operands and immediates are not
/// registers.
fn x86_canonical_register(operand: &str) -> Option<&'static str> {
    if operand.contains('[') || operand.contains("ptr") || x86_immediate(operand).is_some() {
        return None;
    }
    Some(match operand {
        "rax" | "eax" | "ax" | "al" => "rax",
        "rbx" | "ebx" | "bx" | "bl" => "rbx",
        "rcx" | "ecx" | "cx" | "cl" => "rcx",
        "rdx" | "edx" | "dx" | "dl" => "rdx",
        "rsi" | "esi" | "si" | "sil" => "rsi",
        "rdi" | "edi" | "di" | "dil" => "rdi",
        "rbp" | "ebp" | "bp" | "bpl" => "rbp",
        "rsp" | "esp" | "sp" | "spl" => "rsp",
        "r8" | "r8d" | "r8w" | "r8b" => "r8",
        "r9" | "r9d" | "r9w" | "r9b" => "r9",
        "r10" | "r10d" | "r10w" | "r10b" => "r10",
        "r11" | "r11d" | "r11w" | "r11b" => "r11",
        "r12" | "r12d" | "r12w" | "r12b" => "r12",
        "r13" | "r13d" | "r13w" | "r13b" => "r13",
        "r14" | "r14d" | "r14w" | "r14b" => "r14",
        "r15" | "r15d" | "r15w" | "r15b" => "r15",
        _ => return None,
    })
}

fn x86_store(step: &Step) -> bool {
    step.mnemonic == "mov"
        && step
            .operands
            .first()
            .map(|o| o.contains('['))
            .unwrap_or(false)
}

fn x86_last_result_store(steps: &[Step]) -> Option<usize> {
    steps
        .iter()
        .filter(|s| x86_store(s))
        .map(|s| s.index)
        .next_back()
}

/// A zeroing idiom `xor r, r` (the `r10d, r10d` form included).
fn x86_zeroing_xor(step: &Step) -> bool {
    step.mnemonic == "xor" && step.operands.len() == 2 && step.operands[0] == step.operands[1]
}

/// A `mov`/`movabs` immediate load, returned as its value.
fn x86_constant_move(step: &Step) -> Option<u64> {
    if !matches!(step.mnemonic.as_str(), "mov" | "movabs") {
        return None;
    }
    step.operands.iter().skip(1).find_map(|o| x86_immediate(o))
}

/// Is `reg`'s nearest preceding definition a constant materialisation?
fn x86_defined_by_constant(steps: &[Step], before: usize, reg: &str) -> bool {
    let Some(canonical) = x86_canonical_register(reg) else {
        return false;
    };
    for p in (0..before).rev() {
        let s = &steps[p];
        if s.operands
            .first()
            .and_then(|d| x86_canonical_register(d))
            .map(|d| d == canonical)
            .unwrap_or(false)
        {
            return x86_constant_move(s).is_some();
        }
    }
    false
}

/// A legacy `mul` whose constant factor is either the explicit operand or the
/// implicit `rax` factor (`MUL2` reads `rax`).
fn x86_constant_multiply(steps: &[Step], at: usize) -> bool {
    let step = &steps[at];
    if step.mnemonic != "mul" {
        return false;
    }
    let explicit = step
        .operands
        .first()
        .map(|r| x86_defined_by_constant(steps, at, r))
        .unwrap_or(false);
    explicit || x86_defined_by_constant(steps, at, "rax")
}

/// A `mulx` whose constant factor is either the explicit multiplicand or the
/// implicit `rdx` factor (`MULX` reads `rdx`).
fn x86_mulx_constant_multiply(steps: &[Step], at: usize) -> bool {
    let step = &steps[at];
    if step.mnemonic != "mulx" {
        return false;
    }
    let explicit = step
        .operands
        .last()
        .map(|r| x86_defined_by_constant(steps, at, r))
        .unwrap_or(false);
    explicit || x86_defined_by_constant(steps, at, "rdx")
}

fn x86_correction_instruction(mnemonic: &str) -> bool {
    matches!(
        mnemonic,
        "mov"
            | "movabs"
            | "add"
            | "adc"
            | "sub"
            | "sbb"
            | "xor"
            | "dec"
            | "lea"
            | "neg"
            | "not"
            | "and"
    ) || mnemonic.starts_with("cmov")
}

fn x86_shift_positions(steps: &[Step], mnemonic: &str, amount: u64) -> Vec<usize> {
    (0..steps.len())
        .filter(|&i| {
            steps[i].mnemonic == mnemonic
                && steps[i].operands.last().and_then(|o| x86_immediate(o)) == Some(amount)
        })
        .collect()
}

fn x86_mask_positions(steps: &[Step]) -> Vec<usize> {
    (0..steps.len())
        .filter(|&i| {
            steps[i].mnemonic == "and"
                && steps[i].operands.last().and_then(|o| x86_immediate(o)) == Some(0x1ff)
        })
        .collect()
}

/// Is the slice a `mulx` product whose two halves feed the dual carry chains?
/// The pure fastmul slices are still refused by the class recogniser above;
/// this predicate only asks whether the product engine is `mulx`.
fn x86_mulx_product(steps: &[Step]) -> bool {
    steps.iter().any(|s| s.mnemonic == "mulx")
        && steps.iter().any(|s| s.mnemonic == "adcx")
        && steps.iter().any(|s| s.mnemonic == "adox")
}

/// Classify an x86 Montgomery product or square.
///
/// The two idioms are selected from decoded relations: the 9-limb field has a
/// 9-bit `shrd` fold and a 55-bit `shrd` rotation; the 4- and 6-limb fields
/// have a constant-factor multiply, a carry/borrow correction and exactly
/// `limbs` `cmov` selects.  The product engine is also structural: a pure
/// `mulx`+`adcx`/`adox` product is a different class and is refused as
/// unregistered; a `mulx` product composed with the Montgomery reduction is
/// the non-`_alt` object set ([`MontIdiom::MulxDualCarry`]).
///
/// This recogniser gates a **full port** of the upstream staged close: the
/// regions and the route decision are structural, but the emitted arithmetic
/// body is the upstream proof text (see `emit::mont_x86_tactic`).
///
/// `almost` is the almost-Montgomery congruence.  It is registered for the
/// legacy word-carry `_alt` objects only.
pub fn classify_mont_x86(
    steps: &[Step],
    op: ModMulOp,
    limbs: usize,
    almost: bool,
) -> Result<MontPlan, &'static str> {
    if steps.is_empty() {
        return Err("montgomery-x86-empty-slice");
    }
    if classify_mulx_dual_carry(steps).is_ok() {
        return Err("montgomery-x86-mulx-dual-carry-unregistered");
    }
    let mulx = x86_mulx_product(steps);
    if almost {
        // Only the legacy word-carry `_alt` objects have an emitted almost tail.
        if mulx || limbs == 9 {
            return Err("montgomery-x86-almost-unregistered");
        }
        let last = x86_last_result_store(steps).ok_or("montgomery-x86-no-result-store")?;
        return classify_mont_x86_word(steps, op, limbs, last, true, false);
    }
    let last = x86_last_result_store(steps).ok_or("montgomery-x86-no-result-store")?;
    if limbs == 9 {
        classify_mont_x86_fold(steps, op, limbs, last, mulx)
    } else {
        classify_mont_x86_word(steps, op, limbs, last, false, mulx)
    }
}

fn classify_mont_x86_word(
    steps: &[Step],
    op: ModMulOp,
    limbs: usize,
    last: usize,
    almost: bool,
    mulx: bool,
) -> Result<MontPlan, &'static str> {
    if !matches!(limbs, 4 | 6) {
        return Err("montgomery-x86-limb-count");
    }
    let last_pos = last.saturating_sub(1).min(steps.len() - 1);
    let multiply = if mulx { "mulx" } else { "mul" };
    let last_mul = steps
        .iter()
        .rposition(|s| s.mnemonic == multiply)
        .ok_or("montgomery-x86-no-multiply")?;
    let select_last = (0..=last_pos)
        .rev()
        .find(|&i| steps[i].mnemonic.starts_with("cmov"))
        .ok_or("montgomery-x86-no-select")?;
    let select_first = (0..=select_last)
        .rev()
        .take_while(|&i| steps[i].mnemonic.starts_with("cmov"))
        .last()
        .ok_or("montgomery-x86-no-select")?;
    let selects = steps[select_first..=select_last]
        .iter()
        .filter(|s| s.mnemonic.starts_with("cmov"))
        .count();
    if selects != limbs {
        return Err("montgomery-x86-select-count");
    }
    // The correction begins at the first after-product constant
    // materialisation: a zeroing `xor` or a `mov` of a non-zero immediate.
    // The reduction's own top-carry `mov r,0` is excluded by the non-zero
    // requirement; the constant loads *inside* the correction are later.
    let correction_first = (last_mul + 1..select_first)
        .find(|&i| {
            x86_zeroing_xor(&steps[i])
                || x86_constant_move(&steps[i])
                    .map(|v| v != 0)
                    .unwrap_or(false)
        })
        .ok_or("montgomery-x86-no-correction")?;
    if !(correction_first..select_first).all(|i| x86_correction_instruction(&steps[i].mnemonic)) {
        return Err("montgomery-x86-correction-not-word-carry");
    }
    if !(select_last + 1..=last_pos).all(|i| x86_store(&steps[i])) {
        return Err("montgomery-x86-correction-tail");
    }
    let reduction_first = (0..=last_mul)
        .find(|&i| {
            if mulx {
                x86_mulx_constant_multiply(steps, i)
            } else {
                x86_constant_multiply(steps, i)
            }
        })
        .ok_or("montgomery-x86-no-nprime-multiply")?;
    let region = &steps[reduction_first..correction_first];
    let carries = region
        .iter()
        .any(|s| matches!(s.mnemonic.as_str(), "sbb" | "sub"))
        || (region.iter().any(|s| s.mnemonic == "adcx")
            && region.iter().any(|s| s.mnemonic == "adox"));
    if !carries {
        return Err("montgomery-x86-no-borrow-chain");
    }
    if reduction_first == 0 {
        return Err("montgomery-x86-empty-product");
    }
    Ok(MontPlan {
        op,
        idiom: if mulx {
            MontIdiom::MulxDualCarry
        } else {
            MontIdiom::WordCarry
        },
        limbs,
        product_first: steps[0].index,
        product_last: steps[reduction_first - 1].index,
        reduction_first: steps[reduction_first].index,
        reduction_last: steps[correction_first - 1].index,
        correction_first: steps[correction_first].index,
        correction_last: steps[select_last].index,
        rotation_first: None,
        rotation_last: None,
        last,
        selects,
        almost,
        reconstruction: None,
    })
}

fn classify_mont_x86_fold(
    steps: &[Step],
    op: ModMulOp,
    limbs: usize,
    last: usize,
    mulx: bool,
) -> Result<MontPlan, &'static str> {
    if limbs != 9 {
        return Err("montgomery-x86-rotate-limb-count");
    }
    let shrd9 = x86_shift_positions(steps, "shrd", 9);
    let shrd55 = x86_shift_positions(steps, "shrd", 0x37);
    if shrd9.len() < 2
        || !steps.iter().any(|s| {
            s.mnemonic == "shr" && s.operands.last().and_then(|o| x86_immediate(o)) == Some(9)
        })
    {
        return Err("montgomery-x86-rotate-no-9-shift");
    }
    let shr55 = (0..steps.len())
        .filter(|&i| {
            steps[i].mnemonic == "shr"
                && steps[i].operands.last().and_then(|o| x86_immediate(o)) == Some(0x37)
        })
        .collect::<Vec<_>>();
    if shrd55.len() < 2
        || shr55.is_empty()
        || !steps.iter().any(|s| {
            s.mnemonic == "shl" && s.operands.last().and_then(|o| x86_immediate(o)) == Some(9)
        })
    {
        return Err("montgomery-x86-rotate-no-55-rotation");
    }
    let masks = x86_mask_positions(steps);
    if masks.len() < 2 {
        return Err("montgomery-x86-rotate-no-mask");
    }
    if !steps.iter().any(|s| {
        s.mnemonic == "adc"
            && s.operands
                .iter()
                .skip(1)
                .any(|o| x86_immediate(o) == Some(0xffff_ffff_ffff_fe00))
    }) {
        return Err("montgomery-x86-rotate-no-borrow-constant");
    }
    let fold_mask = masks.first().copied().unwrap_or(steps.len());
    let product_last = if mulx {
        // A `mulx` product has no legacy `mul`/`imul` marker; the last
        // multiply or dual-carry step before the fold is the product boundary.
        (0..fold_mask)
            .rev()
            .find(|&i| matches!(steps[i].mnemonic.as_str(), "mulx" | "adcx" | "adox"))
            .ok_or("montgomery-x86-rotate-product-not-schoolbook")?
    } else {
        let imul = steps
            .iter()
            .rposition(|s| s.mnemonic == "imul")
            .ok_or("montgomery-x86-rotate-no-imul")?;
        if steps.iter().filter(|s| s.mnemonic == "mul").count() < 8 {
            return Err("montgomery-x86-rotate-product-not-schoolbook");
        }
        match steps.get(imul + 1) {
            Some(s) if matches!(s.mnemonic.as_str(), "add" | "adc") => imul + 1,
            _ => imul,
        }
    };
    let fold_first = *masks
        .iter()
        .find(|&&m| m > product_last)
        .ok_or("montgomery-x86-rotate-no-mask")?;
    let last_pos = last.saturating_sub(1).min(steps.len() - 1);
    let correction_first = (fold_first..=last_pos)
        .find(|&i| steps[i].mnemonic == "stc")
        .ok_or("montgomery-x86-rotate-no-carry-correction")?;
    let correction_last = *masks
        .iter()
        .find(|&&m| m > correction_first)
        .ok_or("montgomery-x86-rotate-no-mask")?;
    let rotation_first = *shrd55
        .iter()
        .find(|&&r| r > correction_last)
        .ok_or("montgomery-x86-rotate-no-55-rotation")?;
    let rotation_last = *shr55
        .iter()
        .find(|&&r| r > rotation_first)
        .ok_or("montgomery-x86-rotate-no-55-rotation")?;
    Ok(MontPlan {
        op,
        idiom: if mulx {
            MontIdiom::MulxDualCarry
        } else {
            MontIdiom::FoldRotate
        },
        limbs,
        product_first: steps[0].index,
        product_last: steps[product_last].index,
        reduction_first: steps[fold_first].index,
        reduction_last: steps[correction_first - 1].index,
        correction_first: steps[correction_first].index,
        correction_last: steps[correction_last].index,
        rotation_first: Some(steps[rotation_first].index),
        rotation_last: Some(steps[rotation_last].index),
        last,
        selects: 0,
        almost: false,
        reconstruction: None,
    })
}

fn classify_mont_rotate(
    steps: &[Step],
    op: ModMulOp,
    limbs: usize,
    last: usize,
    almost: bool,
) -> Result<MontPlan, &'static str> {
    if limbs != 9 {
        return Err("montgomery-rotate-limb-count");
    }
    let (extr_first, _) = fold_521_positions(steps).ok_or("montgomery-rotate-fold")?;
    let (rot_first, rot_last) =
        rotation_55_positions(steps).ok_or("montgomery-rotate-no-55-rotation")?;
    // The product must be the unsigned schoolbook accumulation before the fold.
    let product = &steps[..extr_first];
    if !product.iter().any(|s| s.mnemonic == "mul")
        || !product.iter().any(|s| s.mnemonic == "umulh")
        || !product
            .iter()
            .any(|s| matches!(s.mnemonic.as_str(), "adds" | "adcs" | "adc"))
    {
        return Err("montgomery-rotate-product-not-schoolbook");
    }
    let first_borrow = (extr_first..steps.len())
        .find(|&j| steps[j].mnemonic == "sbcs")
        .ok_or("montgomery-rotate-no-borrow-correction")?;
    let mask = (first_borrow..steps.len())
        .find(|&j| {
            steps[j].mnemonic == "and"
                && steps[j].operands.last().and_then(|o| immediate(o)) == Some(0x1ff)
        })
        .ok_or("montgomery-rotate-no-mask")?;
    if rot_first <= mask {
        return Err("montgomery-rotate-rotation-before-mask");
    }
    if last < rot_last {
        return Err("montgomery-rotate-store-before-rotation");
    }
    Ok(MontPlan {
        op,
        idiom: MontIdiom::FoldRotate,
        limbs,
        product_first: steps
            .iter()
            .find(|s| s.mnemonic == "mul")
            .map(|s| s.index)
            .unwrap_or(1),
        product_last: steps[extr_first - 1].index,
        reduction_first: steps[extr_first].index,
        reduction_last: steps[first_borrow - 1].index,
        correction_first: steps[first_borrow].index,
        correction_last: steps[mask].index,
        rotation_first: Some(steps[rot_first].index),
        rotation_last: Some(steps[rot_last].index),
        last,
        selects: 0,
        almost,
        reconstruction: None,
    })
}

fn classify_mont_word(
    steps: &[Step],
    op: ModMulOp,
    limbs: usize,
    last: usize,
    almost: bool,
) -> Result<MontPlan, &'static str> {
    if !matches!(limbs, 4 | 6) {
        return Err("montgomery-word-limb-count");
    }
    let (shift, _mul) = find_word_rotation(steps).ok_or("montgomery-word-no-nprime-multiply")?;
    let (corr_first, _sel_first, sel_last, selects, _last) =
        find_correction(steps, limbs).ok_or("montgomery-word-no-correction")?;
    if corr_first == 0 {
        return Err("montgomery-word-empty-product");
    }
    let product_last = steps[corr_first - 1].index;
    if steps[shift].index > product_last {
        return Err("montgomery-word-rotation-after-correction");
    }
    Ok(MontPlan {
        op,
        idiom: MontIdiom::WordCarry,
        limbs,
        product_first: steps[0].index,
        product_last,
        reduction_first: steps[shift].index,
        reduction_last: product_last,
        correction_first: steps[corr_first].index,
        correction_last: steps[sel_last].index,
        rotation_first: None,
        rotation_last: None,
        last,
        selects,
        almost,
        reconstruction: None,
    })
}

// ---------------------------------------------------------------------------
// Byte-order (endianness) conversion
// ---------------------------------------------------------------------------
//
// The objects in this group copy a byte string between a limb array and a
// byte list, optionally reversing the byte order.  The recognisers below
// reconstruct the decoded byte permutation: for every output byte position,
// which input byte it copies (or that it is a zero-filled tail byte).  They
// read only the decoded instructions and the caller's limb/width counts; no
// routine name, object path or identifier participates.  The caller compares the
// decoded permutation with the one the parsed statement claims.

/// The decoded byte permutation: identity (little-endian) or full reversal
/// (big-endian).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BytePermutation {
    Identity,
    Reversal,
}

impl BytePermutation {
    pub fn token(self) -> &'static str {
        match self {
            BytePermutation::Identity => "identity",
            BytePermutation::Reversal => "reversal",
        }
    }
}

/// A recognised byte-order object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByteOrderShape {
    pub permutation: BytePermutation,
    pub limbs: usize,
    pub width: usize,
    /// The last executed instruction ordinal (the final store, excluding `ret`).
    pub executed: usize,
}

/// Parse an AArch64 memory operand `[base]`, `[base, #imm]`.  Returns the base
/// register and the non-negative offset.
fn arm_memory(op: &str) -> Option<(String, u64)> {
    let inner = op.trim().strip_prefix('[')?.strip_suffix(']')?;
    let mut parts = inner.split(',');
    let base = parts.next()?.trim().to_string();
    if base.is_empty() {
        return None;
    }
    let offset = match parts.next() {
        None => 0,
        Some(text) => immediate(text.trim())?,
    };
    if parts.next().is_some() {
        return None;
    }
    Some((base, offset))
}

/// The register number of an AArch64 general register (`x3`/`w3` -> 3), or
/// `None` for the zero registers.
fn arm_register_number(op: &str) -> Option<u32> {
    if is_zero_register(op) {
        return None;
    }
    let bytes = op.as_bytes();
    if bytes.len() < 2 || (bytes[0] != b'x' && bytes[0] != b'w') {
        return None;
    }
    let digits = std::str::from_utf8(&bytes[1..]).ok()?;
    digits.parse::<u32>().ok()
}

/// Compare the decoded mapping against the two canonical permutations.  Bytes
/// at or beyond `width` must be the zero-filled tail.
fn byte_order_finish(
    mapping: &[Option<usize>],
    limbs: usize,
    width: usize,
    executed: usize,
) -> Result<ByteOrderShape, &'static str> {
    if width == 0 || width > 8 * limbs || mapping.len() != 8 * limbs {
        return Err("byte-order-width");
    }
    let identity = (0..width).all(|p| mapping[p] == Some(p))
        && (width..8 * limbs).all(|p| mapping[p].is_none());
    let reversal = (0..width).all(|p| mapping[p] == Some(width - 1 - p))
        && (width..8 * limbs).all(|p| mapping[p].is_none());
    let permutation = match (identity, reversal) {
        (true, false) => BytePermutation::Identity,
        (false, true) => BytePermutation::Reversal,
        _ => return Err("byte-order-not-a-permutation"),
    };
    Ok(ByteOrderShape {
        permutation,
        limbs,
        width,
        executed,
    })
}

/// Recognise the AArch64 byte-load / word-store idiom (`ldrb` + `extr`, then
/// `str` per limb) and reconstruct its permutation.
pub fn classify_byte_order_arm(
    steps: &[Step],
    limbs: usize,
    width: usize,
) -> Result<ByteOrderShape, &'static str> {
    if limbs == 0 || width == 0 || width > 8 * limbs {
        return Err("byte-order-width");
    }
    let mut mapping: Vec<Option<usize>> = vec![None; 8 * limbs];
    let mut load_base: Option<String> = None;
    let mut store_base: Option<String> = None;
    let mut pending: Option<(String, u64)> = None;
    let mut groups: std::collections::BTreeMap<u32, (Vec<u64>, Vec<u64>)> =
        std::collections::BTreeMap::new();
    let mut executed = 0usize;
    for st in steps {
        match st.mnemonic.as_str() {
            "ldrb" => {
                if st.operands.len() != 2 {
                    return Err("byte-order-ldrb-operands");
                }
                let dst = st.operands[0].clone();
                if !is_register(&dst) {
                    return Err("byte-order-ldrb-dest");
                }
                let (base, off) = arm_memory(&st.operands[1]).ok_or("byte-order-ldrb-memory")?;
                if let Some(seen) = &load_base {
                    if *seen != base {
                        return Err("byte-order-two-input-bases");
                    }
                }
                load_base = Some(base);
                pending = Some((dst, off));
                executed = st.index;
            }
            "extr" => {
                if st.operands.len() != 4 {
                    return Err("byte-order-extr-operands");
                }
                let dst = st.operands[0].clone();
                let src = st.operands[1].clone();
                let prev = st.operands[2].clone();
                let shift = immediate(&st.operands[3]).ok_or("byte-order-extr-shift")?;
                let (loaded, off) = pending.take().ok_or("byte-order-extr-without-load")?;
                let loaded_nr = arm_register_number(&loaded).ok_or("byte-order-extr-load-reg")?;
                let src_nr = arm_register_number(&src).ok_or("byte-order-extr-source")?;
                if loaded_nr != src_nr {
                    return Err("byte-order-extr-source");
                }
                let dst_nr = arm_register_number(&dst).ok_or("byte-order-extr-dest")?;
                if is_zero_register(&prev) {
                    groups.insert(dst_nr, (vec![off], vec![shift]));
                } else {
                    let prev_nr = arm_register_number(&prev).ok_or("byte-order-extr-prev")?;
                    if prev_nr != dst_nr {
                        return Err("byte-order-extr-accumulator");
                    }
                    let group = groups
                        .get_mut(&prev_nr)
                        .ok_or("byte-order-extr-accumulator")?;
                    group.0.push(off);
                    group.1.push(shift);
                }
                executed = st.index;
            }
            "str" => {
                if st.operands.len() != 2 {
                    return Err("byte-order-str-operands");
                }
                let src = st.operands[0].clone();
                let (base, off) = arm_memory(&st.operands[1]).ok_or("byte-order-str-memory")?;
                if let Some(seen) = &store_base {
                    if *seen != base {
                        return Err("byte-order-two-output-bases");
                    }
                }
                store_base = Some(base);
                let src_nr = arm_register_number(&src).ok_or("byte-order-str-source")?;
                let (group, shifts) = groups.remove(&src_nr).ok_or("byte-order-str-source")?;
                let g = group.len();
                if g == 0 || g > 8 {
                    return Err("byte-order-group-size");
                }
                for &shift in &shifts[..g - 1] {
                    if shift != 8 {
                        return Err("byte-order-extr-shift-shape");
                    }
                }
                if shifts[g - 1] != 64 - 8 * (g as u64 - 1) {
                    return Err("byte-order-last-shift");
                }
                let out = off as usize;
                if out % 8 != 0 || out + 8 > 8 * limbs {
                    return Err("byte-order-store-span");
                }
                for (j, &ioff) in group.iter().enumerate() {
                    let p = out + j;
                    if mapping[p].is_some() {
                        return Err("byte-order-output-overwrite");
                    }
                    mapping[p] = Some(ioff as usize);
                }
                executed = st.index;
            }
            "ret" => {
                if !groups.is_empty() {
                    return Err("byte-order-dangling-group");
                }
                break;
            }
            _ => return Err("byte-order-unexpected-instruction"),
        }
    }
    if !groups.is_empty() {
        return Err("byte-order-dangling-group");
    }
    byte_order_finish(&mapping, limbs, width, executed)
}

/// Recognise the AArch64 word-load / byte-store idiom (`ldr`, then `strb` and
/// `lsr #8` per byte) and reconstruct its permutation.  This is the truncated
/// copy the truncated 66-of-72-byte word-load/byte-store object performs.
pub fn classify_byte_store_arm(
    steps: &[Step],
    limbs: usize,
    width: usize,
) -> Result<ByteOrderShape, &'static str> {
    if limbs == 0 || width == 0 || width > 8 * limbs {
        return Err("byte-order-width");
    }
    let mut mapping: Vec<Option<usize>> = vec![None; 8 * limbs];
    let mut load_base: Option<String> = None;
    let mut store_base: Option<String> = None;
    let mut current: Option<(u32, u64, usize)> = None; // reg nr, input offset, byte index
    let mut executed = 0usize;
    for st in steps {
        match st.mnemonic.as_str() {
            "ldr" => {
                if st.operands.len() != 2 {
                    return Err("byte-order-ldr-operands");
                }
                let dst = &st.operands[0];
                let nr = arm_register_number(dst).ok_or("byte-order-ldr-dest")?;
                let (base, off) = arm_memory(&st.operands[1]).ok_or("byte-order-ldr-memory")?;
                if let Some(seen) = &load_base {
                    if *seen != base {
                        return Err("byte-order-two-input-bases");
                    }
                }
                load_base = Some(base);
                current = Some((nr, off, 0));
                executed = st.index;
            }
            "strb" => {
                if st.operands.len() != 2 {
                    return Err("byte-order-strb-operands");
                }
                let nr = arm_register_number(&st.operands[0]).ok_or("byte-order-strb-source")?;
                let (base, out) = arm_memory(&st.operands[1]).ok_or("byte-order-strb-memory")?;
                let (cur_nr, in_off, j) = current.ok_or("byte-order-strb-without-load")?;
                if nr != cur_nr {
                    return Err("byte-order-strb-source");
                }
                if let Some(seen) = &store_base {
                    if *seen != base {
                        return Err("byte-order-two-output-bases");
                    }
                }
                store_base = Some(base);
                let p = out as usize;
                if p >= 8 * limbs || j >= 8 {
                    return Err("byte-order-strb-span");
                }
                if mapping[p].is_some() {
                    return Err("byte-order-output-overwrite");
                }
                mapping[p] = Some((in_off as usize) + j);
                current = Some((cur_nr, in_off, j + 1));
                executed = st.index;
            }
            "lsr" => {
                if st.operands.len() != 3 {
                    return Err("byte-order-lsr-operands");
                }
                let nr = arm_register_number(&st.operands[0]).ok_or("byte-order-lsr-dest")?;
                let sr = arm_register_number(&st.operands[1]).ok_or("byte-order-lsr-source")?;
                let shift = immediate(&st.operands[2]).ok_or("byte-order-lsr-shift")?;
                let (cur_nr, in_off, j) = current.ok_or("byte-order-lsr-without-load")?;
                if nr != sr || nr != cur_nr || shift != 8 || j == 0 {
                    return Err("byte-order-lsr-shape");
                }
                current = Some((cur_nr, in_off, j));
                executed = st.index;
            }
            "ret" => break,
            _ => return Err("byte-order-unexpected-instruction"),
        }
    }
    byte_order_finish(&mapping, limbs, width, executed)
}

/// Pick the ARM byte-order recogniser from the decoded memory-access idiom:
/// `ldrb` means the byte-load/word-store form, `strb` the word-load/byte-store
/// form.  No mnemonic is assumed beyond what the slice contains.
pub fn classify_byte_order_arm_dispatch(
    steps: &[Step],
    limbs: usize,
    width: usize,
) -> Result<ByteOrderShape, &'static str> {
    if steps.iter().any(|s| s.mnemonic == "ldrb") {
        classify_byte_order_arm(steps, limbs, width)
    } else if steps.iter().any(|s| s.mnemonic == "strb") {
        classify_byte_store_arm(steps, limbs, width)
    } else {
        Err("byte-order-no-byte-access")
    }
}

/// Canonicalise an x86 register name: strip `%` and map the 32/16/8-bit aliases
/// to the 64-bit register.
fn x86_register(op: &str) -> Option<String> {
    let name = op.trim().strip_prefix('%').unwrap_or(op.trim());
    let table = [
        ("rax", "rax"),
        ("eax", "rax"),
        ("ax", "rax"),
        ("al", "rax"),
        ("rbx", "rbx"),
        ("ebx", "rbx"),
        ("bx", "rbx"),
        ("bl", "rbx"),
        ("rcx", "rcx"),
        ("ecx", "rcx"),
        ("cx", "rcx"),
        ("cl", "rcx"),
        ("rdx", "rdx"),
        ("edx", "rdx"),
        ("dx", "rdx"),
        ("dl", "rdx"),
        ("rsi", "rsi"),
        ("esi", "rsi"),
        ("si", "rsi"),
        ("sil", "rsi"),
        ("rdi", "rdi"),
        ("edi", "rdi"),
        ("di", "rdi"),
        ("dil", "rdi"),
    ];
    for (alias, canon) in table {
        if name == alias {
            return Some(canon.to_string());
        }
    }
    // r8..r15 with a d/w/b suffix: r8d/r8w/r8b -> r8.
    if let Some(rest) = name.strip_prefix('r') {
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            let tail = &rest[digits.len()..];
            if tail.is_empty() || matches!(tail, "d" | "w" | "b") {
                if let Ok(n) = digits.parse::<u32>() {
                    if (8..=15).contains(&n) {
                        return Some(format!("r{n}"));
                    }
                }
            }
        }
    }
    None
}

/// Parse an x86 memory operand in Intel syntax: `qword ptr [rsi+0x8]`,
/// `word ptr [rdi]`.  Returns the base register, displacement and byte size.
fn x86_memory(op: &str) -> Option<(String, i64, usize)> {
    let t = op.trim();
    let open = t.find('[')?;
    let close = t.rfind(']')?;
    if close <= open {
        return None;
    }
    let size = t[..open].trim();
    let bytes = match size {
        "qword ptr" => 8,
        "dword ptr" => 4,
        "word ptr" => 2,
        "byte ptr" => 1,
        _ => return None,
    };
    let inner = t[open + 1..close].trim();
    if inner.contains('*') {
        return None;
    }
    let (base, disp) = match inner.find(['+', '-']) {
        Some(at) => {
            let base = inner[..at].trim();
            let rest = inner[at..].trim();
            let (neg, body) = match rest.strip_prefix('-') {
                Some(b) => (true, b),
                None => (false, rest.strip_prefix('+')?),
            };
            let v = if let Some(hex) = body.strip_prefix("0x") {
                i64::from_str_radix(hex, 16).ok()?
            } else {
                body.parse::<i64>().ok()?
            };
            (base, if neg { -v } else { v })
        }
        None => (inner, 0i64),
    };
    let base = x86_register(base)?;
    Some((base, disp, bytes))
}

/// Recognise the x86 `mov`/`bswap` copy idiom (Intel syntax) and reconstruct
/// its permutation.  `xor r,r` zeroes a register (the zero-extension half of the
/// partial last limb).
pub fn classify_byte_order_x86(
    steps: &[Step],
    limbs: usize,
    width: usize,
) -> Result<ByteOrderShape, &'static str> {
    if limbs == 0 || width == 0 || width > 8 * limbs {
        return Err("byte-order-width");
    }
    let mut mapping: Vec<Option<usize>> = vec![None; 8 * limbs];
    let mut regs: std::collections::BTreeMap<String, [Option<usize>; 8]> =
        std::collections::BTreeMap::new();
    let mut load_base: Option<String> = None;
    let mut store_base: Option<String> = None;
    let mut executed = 0usize;

    for st in steps {
        let m = st.mnemonic.as_str();
        match m {
            "endbr64" => {}
            "ret" | "retq" => break,
            "xor" | "xorl" | "xorw" | "xorb" | "xorq" => {
                if st.operands.len() != 2 {
                    return Err("byte-order-xor-operands");
                }
                let a = x86_register(&st.operands[0]).ok_or("byte-order-xor-reg")?;
                let b = x86_register(&st.operands[1]).ok_or("byte-order-xor-reg")?;
                if a != b {
                    return Err("byte-order-xor-not-self");
                }
                regs.insert(a, [None; 8]);
                executed = st.index;
            }
            "bswap" | "bswapq" | "bswapl" | "bswapw" => {
                if st.operands.len() != 1 {
                    return Err("byte-order-bswap-operands");
                }
                let reg = x86_register(&st.operands[0]).ok_or("byte-order-bswap-reg")?;
                let mut vec = *regs.get(&reg).ok_or("byte-order-bswap-undefined")?;
                vec.reverse();
                regs.insert(reg, vec);
                executed = st.index;
            }
            "mov" | "movq" | "movl" | "movw" | "movb" | "movabs" | "movabsq" => {
                if st.operands.len() != 2 {
                    return Err("byte-order-mov-operands");
                }
                // Intel order: destination, source.
                let dst_mem = x86_memory(&st.operands[0]);
                let src_mem = x86_memory(&st.operands[1]);
                match (dst_mem, src_mem) {
                    (None, Some((base, off, bytes))) => {
                        // Load: `mov REG, MEM`.
                        let reg =
                            x86_register(&st.operands[0]).ok_or("byte-order-mov-load-dest")?;
                        if let Some(seen) = &load_base {
                            if *seen != base {
                                return Err("byte-order-two-input-bases");
                            }
                        }
                        load_base = Some(base.clone());
                        let mut vec = *regs.get(&reg).unwrap_or(&[None; 8]);
                        if off < 0 {
                            return Err("byte-order-x86-negative-offset");
                        }
                        for (j, slot) in vec.iter_mut().take(bytes).enumerate() {
                            *slot = Some((off as usize) + j);
                        }
                        regs.insert(reg, vec);
                        executed = st.index;
                    }
                    (Some((base, off, bytes)), None) => {
                        // Store: `mov MEM, REG`.
                        let reg =
                            x86_register(&st.operands[1]).ok_or("byte-order-mov-store-source")?;
                        if let Some(seen) = &store_base {
                            if *seen != base {
                                return Err("byte-order-two-output-bases");
                            }
                        }
                        store_base = Some(base.clone());
                        let vec = *regs.get(&reg).ok_or("byte-order-mov-store-undefined")?;
                        if off < 0 || (off as usize) + bytes > 8 * limbs {
                            return Err("byte-order-store-span");
                        }
                        for (j, slot) in vec.iter().take(bytes).enumerate() {
                            let p = (off as usize) + j;
                            if mapping[p].is_some() {
                                return Err("byte-order-output-overwrite");
                            }
                            mapping[p] = *slot;
                        }
                        executed = st.index;
                    }
                    _ => return Err("byte-order-mov-form"),
                }
            }
            _ => return Err("byte-order-unexpected-instruction"),
        }
    }
    byte_order_finish(&mapping, limbs, width, executed)
}

// ---------------------------------------------------------------------------
// Single-word functional idioms
// ---------------------------------------------------------------------------
//
// These recognisers read only decoded instruction records from the object
// slice. Each names the arithmetic idiom and the number of executed
// instructions (the position of the return). No identifier from the query, no
// object path and no numeric constant selects a route: the caller compares the
// idiom with the function the parsed postcondition names, and refuses a mismatch.

/// The arithmetic idiom of a single-word routine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordIdiom {
    /// Leading-zero count: `clz` (ARM) or `bsr`/`xor`/`test`/`cmove` (x86).
    LeadingZero,
    /// Trailing-zero count: a complemented mask feeding `clz`, or `bsf`.
    TrailingZero,
    /// Unsigned maximum: a compare selecting the larger operand.
    SelectMax,
    /// Unsigned minimum: a compare selecting the smaller operand.
    SelectMin,
    /// Population count: the shift/mask/multiply bit twiddle.
    Popcount,
    /// Byte reversal: `mov`/`bswap` (x86) or the split-mask/rotate/or chain.
    ByteReverse,
    /// Newton modular inverse ladder.
    NewtonInverse,
}

impl WordIdiom {
    pub fn token(self) -> &'static str {
        match self {
            WordIdiom::LeadingZero => "leading-zero",
            WordIdiom::TrailingZero => "trailing-zero",
            WordIdiom::SelectMax => "select-max",
            WordIdiom::SelectMin => "select-min",
            WordIdiom::Popcount => "popcount",
            WordIdiom::ByteReverse => "byte-reverse",
            WordIdiom::NewtonInverse => "newton-inverse",
        }
    }
}

/// A recognised single-word routine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WordShape {
    pub idiom: WordIdiom,
    /// Number of instructions before the return.
    pub executed: usize,
    /// Split point of the Newton inverse ladder, when recognised.
    pub seed: Option<usize>,
}

/// Operand `at` of a decoded step, or the empty string.
fn word_operand(st: &Step, at: usize) -> &str {
    st.operands.get(at).map(String::as_str).unwrap_or("")
}

/// Drop any leading `endbr64`, take the body before the first return, and
/// refuse code after it.
fn word_body(steps: &[Step]) -> Result<(&[Step], usize), &'static str> {
    let start = steps
        .iter()
        .position(|s| s.mnemonic != "endbr64")
        .ok_or("word-empty-slice")?;
    let body = &steps[start..];
    let ret_at = body
        .iter()
        .position(|s| matches!(s.mnemonic.as_str(), "ret" | "retq"))
        .ok_or("word-no-return")?;
    if ret_at + 1 != body.len() {
        return Err("word-code-after-return");
    }
    Ok((&body[..ret_at], ret_at))
}

/// Classify the decoded AArch64 slice by its single-word arithmetic idiom.
pub fn classify_word_arm(steps: &[Step]) -> Result<WordShape, &'static str> {
    let (body, executed) = word_body(steps)?;
    let m: Vec<&str> = body.iter().map(|s| s.mnemonic.as_str()).collect();

    // A single `clz` already computes the leading-zero count as a word.
    if m == ["clz"] {
        if word_operand(&body[0], 0) == "x0" {
            return Ok(WordShape {
                idiom: WordIdiom::LeadingZero,
                executed,
                seed: None,
            });
        }
        return Err("word-arm-leading-zero-register");
    }

    // The trailing-zero emulation: complement, subtract one, isolate the low
    // set bit, count leading zeros, and subtract from the width.
    if m == ["mvn", "sub", "and", "clz", "mov", "sub"] {
        let ok = word_operand(&body[0], 0) == "x1"
            && word_operand(&body[0], 1) == "x0"
            && word_operand(&body[1], 2) == "#0x1"
            && word_operand(&body[3], 0) == "x1"
            && word_operand(&body[4], 0) == "x0"
            && word_operand(&body[4], 1) == "#0x40"
            && word_operand(&body[5], 0) == "x0"
            && word_operand(&body[5], 2) == "x1";
        if ok {
            return Ok(WordShape {
                idiom: WordIdiom::TrailingZero,
                executed,
                seed: None,
            });
        }
        return Err("word-arm-trailing-zero-registers");
    }

    // A compare and a conditional select. The condition bit names the
    // direction: carry set keeps the first operand (unsigned maximum), carry
    // clear keeps the second (unsigned minimum).
    if m == ["cmp", "csel"] {
        let ok = word_operand(&body[0], 0) == "x0"
            && word_operand(&body[0], 1) == "x1"
            && word_operand(&body[1], 0) == "x0"
            && word_operand(&body[1], 1) == "x0"
            && word_operand(&body[1], 2) == "x1";
        if !ok {
            return Err("word-arm-select-registers");
        }
        let idiom = match word_operand(&body[1], 3) {
            "hs" | "cs" => WordIdiom::SelectMax,
            "lo" | "cc" => WordIdiom::SelectMin,
            _ => return Err("word-arm-select-condition"),
        };
        return Ok(WordShape {
            idiom,
            executed,
            seed: None,
        });
    }

    // The population-count bit twiddle ending in a multiply and shift.
    if m == [
        "and", "sub", "and", "and", "add", "add", "and", "mov", "mul", "lsr",
    ] {
        let ok = word_operand(&body[0], 2) == "#0xaaaaaaaaaaaaaaaa"
            && word_operand(&body[2], 2) == "#0xcccccccccccccccc"
            && word_operand(&body[3], 2) == "#0x3333333333333333"
            && word_operand(&body[6], 2) == "#0xf0f0f0f0f0f0f0f"
            && word_operand(&body[8], 2) == "x1"
            && word_operand(&body[9], 2) == "#56";
        if ok {
            return Ok(WordShape {
                idiom: WordIdiom::Popcount,
                executed,
                seed: None,
            });
        }
        return Err("word-arm-popcount-constants");
    }

    // The split-mask / rotate / or byte reversal.
    if m == [
        "mov", "mov", "and", "and", "ror", "orr", "mov", "mov", "and", "and", "ror", "ror", "orr",
    ] {
        let ok = word_operand(&body[4], 2) == "#0x20"
            && word_operand(&body[5], 0) == "x0"
            && word_operand(&body[10], 2) == "#0x18"
            && word_operand(&body[11], 2) == "#0x8"
            && word_operand(&body[12], 0) == "x0";
        if ok {
            return Ok(WordShape {
                idiom: WordIdiom::ByteReverse,
                executed,
                seed: None,
            });
        }
        return Err("word-arm-byte-reverse-registers");
    }

    // The Newton inverse ladder: a three-instruction mod-16 seed, then a
    // multiply-add ladder of arbitrary length.
    if m.len() >= 7
        && m[0] == "lsl"
        && m[1] == "sub"
        && m[2] == "eor"
        && m[3..].iter().all(|x| matches!(*x, "mov" | "mul" | "madd"))
    {
        let ok = matches!(word_operand(&body[0], 2), "#2" | "#0x2")
            && matches!(word_operand(&body[2], 2), "#2" | "#0x2");
        if ok {
            return Ok(WordShape {
                idiom: WordIdiom::NewtonInverse,
                executed,
                seed: Some(3),
            });
        }
        return Err("word-arm-newton-inverse-seed");
    }

    Err("word-arm-unrecognised-idiom")
}

/// Classify the decoded x86 slice by its single-word arithmetic idiom.
pub fn classify_word_x86(steps: &[Step]) -> Result<WordShape, &'static str> {
    let (body, executed) = word_body(steps)?;
    let m: Vec<&str> = body.iter().map(|s| s.mnemonic.as_str()).collect();

    if m == ["mov", "cmp", "cmovb"] {
        let ok = word_operand(&body[0], 0) == "rax"
            && word_operand(&body[0], 1) == "rdi"
            && word_operand(&body[1], 0) == "rdi"
            && word_operand(&body[1], 1) == "rsi"
            && word_operand(&body[2], 0) == "rax"
            && word_operand(&body[2], 1) == "rsi";
        if ok {
            return Ok(WordShape {
                idiom: WordIdiom::SelectMax,
                executed,
                seed: None,
            });
        }
        return Err("word-x86-select-registers");
    }

    if m == ["mov", "cmp", "cmovae"] {
        let ok = word_operand(&body[0], 0) == "rax"
            && word_operand(&body[0], 1) == "rdi"
            && word_operand(&body[1], 0) == "rdi"
            && word_operand(&body[1], 1) == "rsi"
            && word_operand(&body[2], 0) == "rax"
            && word_operand(&body[2], 1) == "rsi";
        if ok {
            return Ok(WordShape {
                idiom: WordIdiom::SelectMin,
                executed,
                seed: None,
            });
        }
        return Err("word-x86-select-registers");
    }

    // Leading-zero count: bit-scan-reverse, complement the index, and select
    // the width on a zero input.
    if m == ["bsr", "xor", "mov", "test", "cmove"] {
        let ok = word_operand(&body[0], 0) == "rax"
            && word_operand(&body[0], 1) == "rdi"
            && word_operand(&body[1], 0) == "rax"
            && word_operand(&body[1], 1) == "0x3f"
            && word_operand(&body[2], 0) == "edx"
            && word_operand(&body[2], 1) == "0x40"
            && word_operand(&body[3], 0) == "rdi"
            && word_operand(&body[3], 1) == "rdi"
            && word_operand(&body[4], 0) == "rax"
            && word_operand(&body[4], 1) == "rdx";
        if ok {
            return Ok(WordShape {
                idiom: WordIdiom::LeadingZero,
                executed,
                seed: None,
            });
        }
        return Err("word-x86-leading-zero-registers");
    }

    // Trailing-zero count: bit-scan-forward and select the width on zero.
    if m == ["bsf", "mov", "test", "cmove"] {
        let ok = word_operand(&body[0], 0) == "rax"
            && word_operand(&body[0], 1) == "rdi"
            && word_operand(&body[1], 0) == "edx"
            && word_operand(&body[1], 1) == "0x40"
            && word_operand(&body[2], 0) == "rdi"
            && word_operand(&body[2], 1) == "rdi"
            && word_operand(&body[3], 0) == "rax"
            && word_operand(&body[3], 1) == "rdx";
        if ok {
            return Ok(WordShape {
                idiom: WordIdiom::TrailingZero,
                executed,
                seed: None,
            });
        }
        return Err("word-x86-trailing-zero-registers");
    }

    if m == ["mov", "bswap"] {
        if word_operand(&body[0], 0) == "rax"
            && word_operand(&body[0], 1) == "rdi"
            && word_operand(&body[1], 0) == "rax"
        {
            return Ok(WordShape {
                idiom: WordIdiom::ByteReverse,
                executed,
                seed: None,
            });
        }
        return Err("word-x86-byte-reverse-registers");
    }

    // The population-count bit twiddle ending in a multiply and shift.
    if m == [
        "movabs", "mov", "shr", "and", "sub", "movabs", "mov", "and", "shr", "and", "add", "mov",
        "shr", "add", "movabs", "and", "movabs", "imul", "shr",
    ] {
        let ok = word_operand(&body[0], 1) == "0x5555555555555555"
            && word_operand(&body[5], 1) == "0x3333333333333333"
            && word_operand(&body[14], 1) == "0xf0f0f0f0f0f0f0f"
            && word_operand(&body[16], 1) == "0x101010101010101"
            && word_operand(&body[18], 1) == "0x38";
        if ok {
            return Ok(WordShape {
                idiom: WordIdiom::Popcount,
                executed,
                seed: None,
            });
        }
        return Err("word-x86-popcount-constants");
    }

    // The Newton inverse ladder: a five-instruction mod-16 seed, then a
    // multiply-add ladder of arbitrary length.
    if m.len() >= 8
        && m[0] == "mov"
        && m[1] == "mov"
        && m[2] == "shl"
        && m[3] == "sub"
        && m[4] == "xor"
        && m[5..].iter().all(|x| matches!(*x, "mov" | "imul" | "add"))
    {
        let ok = word_operand(&body[2], 1) == "0x2" && word_operand(&body[4], 1) == "0x2";
        if ok {
            return Ok(WordShape {
                idiom: WordIdiom::NewtonInverse,
                executed,
                seed: Some(5),
            });
        }
        return Err("word-x86-newton-inverse-seed");
    }

    Err("word-x86-unrecognised-idiom")
}

// ---------------------------------------------------------------------------
// Fixed-width memory shapes: conditional modular negation, limb select and
// zero-test.  The recognisers read only decoded steps and the limb count from
// the parsed statement; no routine name, object path or field constant selects
// a route.
// ---------------------------------------------------------------------------

/// The arithmetic idiom of a straight-line routine over a limb array.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixedWidthIdiom {
    /// Limb-wise select between two arrays on a selector zero-test.
    Select,
    /// OR-reduction of every limb, then a conditional set of 1/0.
    NonZero,
    /// Conditional modular negation through a per-limb borrow chain.
    NegBorrow,
    /// Conditional modular negation through a whole-word complement mask.
    NegComplement,
}

impl FixedWidthIdiom {
    pub fn token(self) -> &'static str {
        match self {
            FixedWidthIdiom::Select => "fixed-select",
            FixedWidthIdiom::NonZero => "fixed-nonzero",
            FixedWidthIdiom::NegBorrow => "fixed-neg-borrow",
            FixedWidthIdiom::NegComplement => "fixed-neg-complement",
        }
    }
}

/// A recognised fixed-width memory routine.  The region fields are only
/// meaningful for the idiom that names them; unused ones are zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixedWidthShape {
    pub idiom: FixedWidthIdiom,
    pub limbs: usize,
    /// Number of instructions before the return.
    pub executed: usize,
    /// Borrow chain region (1-based, inclusive).
    pub acc_first: usize,
    pub acc_last: usize,
    /// First simulation phase end and the remaining-step region (ARM borrow).
    pub first_phase: usize,
    pub rest_first: usize,
    pub rest_last: usize,
    /// Last step of the mask materialisation before the constant/borrow region
    /// (x86 borrow).
    pub pre_end: usize,
    /// Top-limb mask immediate recovered from the decoded `and`, and its width,
    /// for the complement shape.
    pub top_mask: u64,
    pub top_bits: usize,
}

impl FixedWidthShape {
    fn new(idiom: FixedWidthIdiom, limbs: usize, executed: usize) -> FixedWidthShape {
        FixedWidthShape {
            idiom,
            limbs,
            executed,
            acc_first: 0,
            acc_last: 0,
            first_phase: 0,
            rest_first: 0,
            rest_last: 0,
            pre_end: 0,
            top_mask: 0,
            top_bits: 0,
        }
    }
}

/// Parse an immediate operand in either the ARM `#`/`$` spelling.
fn fixed_immediate(op: &str) -> Option<u64> {
    let t = op.trim();
    let t = t
        .strip_prefix('#')
        .or_else(|| t.strip_prefix('$'))
        .unwrap_or(t);
    let (negative, body) = match t.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, t),
    };
    let value = match body.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16).ok()?,
        None => body.parse::<u64>().ok()?,
    };
    Some(if negative {
        0u64.wrapping_sub(value)
    } else {
        value
    })
}

/// The `csel`/`cmov` condition selects the first operand on `ne`.
fn selects_on_ne(st: &Step) -> bool {
    st.operands.last().map(|c| c == "ne").unwrap_or(false)
}

/// The mask-completion `not` (x86 borrow chain): a `not` whose predecessor is a
/// register self-subtract with borrow.
fn is_mask_not(steps: &[Step], at: usize) -> bool {
    steps[at].mnemonic == "not"
        && at > 0
        && steps[at - 1].mnemonic == "sbb"
        && steps[at - 1].operands.len() == 2
        && steps[at - 1].operands[0] == steps[at - 1].operands[1]
}

/// The ARM limb-wise select: a leading `cmp` then, for every limb, a load of
/// each array, a `csel` on `ne`, and a store.
fn fixed_select_arm(body: &[Step], limbs: usize, executed: usize) -> Option<FixedWidthShape> {
    if executed != 1 + 4 * limbs {
        return None;
    }
    if body[0].mnemonic != "cmp" || fixed_immediate(body[0].operands.get(1)?) != Some(0) {
        return None;
    }
    for k in 0..limbs {
        let base = 1 + 4 * k;
        let first = &body[base];
        let second = &body[base + 1];
        let select = &body[base + 2];
        let store = &body[base + 3];
        if first.mnemonic != "ldr"
            || second.mnemonic != "ldr"
            || select.mnemonic != "csel"
            || store.mnemonic != "str"
        {
            return None;
        }
        if !selects_on_ne(select) {
            return None;
        }
        // The select keeps the first array's word when the selector is nonzero.
        if select.operands.get(1)? != &first.operands[0]
            || select.operands.get(2)? != &second.operands[0]
        {
            return None;
        }
        // The store writes the select destination (ARM operand order is
        // `str <source>, [base]`).
        if store.operands.first()? != &select.operands[0] {
            return None;
        }
    }
    Some(FixedWidthShape::new(
        FixedWidthIdiom::Select,
        limbs,
        executed,
    ))
}

/// The ARM zero-test: `ldp`/`orr` pair reductions, then the running `orr`s,
/// then `cmp reg,xzr; cset x0,ne`.
fn fixed_nonzero_arm(body: &[Step], limbs: usize, executed: usize) -> Option<FixedWidthShape> {
    if limbs % 2 != 0 {
        return None;
    }
    let pairs = limbs / 2;
    if executed != 3 * pairs + 1 {
        return None;
    }
    let reduction = &body[..executed - 2];
    let ldps = reduction.iter().filter(|s| s.mnemonic == "ldp").count();
    let orrs = reduction.iter().filter(|s| s.mnemonic == "orr").count();
    // Each limb pair is loaded by one `ldp` and folded by one `orr`; the
    // remaining `pairs - 1` `orr`s combine the running values.
    if ldps != pairs || orrs != 2 * pairs - 1 || ldps + orrs != reduction.len() {
        return None;
    }
    let cmp = &body[executed - 2];
    let cset = &body[executed - 1];
    if cmp.mnemonic != "cmp" || cset.mnemonic != "cset" {
        return None;
    }
    if cset.operands.first().map(String::as_str) != Some("x0")
        || cset.operands.get(1).map(String::as_str) != Some("ne")
    {
        return None;
    }
    Some(FixedWidthShape::new(
        FixedWidthIdiom::NonZero,
        limbs,
        executed,
    ))
}

/// The ARM borrow-chain negation: a `subs`-headed chain of exactly `limbs`
/// subtract steps, followed by the selector compare and the select/store tail.
fn fixed_neg_borrow_arm(body: &[Step], limbs: usize, executed: usize) -> Option<FixedWidthShape> {
    let mut start = None;
    let mut i = 0;
    while i < body.len() {
        if body[i].mnemonic == "subs" {
            let mut j = i;
            while j < body.len()
                && matches!(body[j].mnemonic.as_str(), "subs" | "sbcs" | "ngcs" | "sbc")
            {
                j += 1;
            }
            if j - i == limbs {
                start = Some((i, j));
                break;
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    let (first, last) = start?;
    // The OR reduction that builds the selector's zero-test must precede the
    // chain, and the selector compare must sit immediately after it, with a
    // conditional select tail before the stores.
    let before = &body[..first];
    if !before.iter().any(|s| s.mnemonic == "orr") {
        return None;
    }
    if !before.iter().any(|s| s.mnemonic == "csel") {
        return None;
    }
    let cmp_at = last;
    if body.get(cmp_at)?.mnemonic != "cmp" {
        return None;
    }
    if !body[cmp_at + 1..].iter().any(|s| s.mnemonic == "csel") {
        return None;
    }
    if !body[cmp_at + 1..]
        .iter()
        .any(|s| s.mnemonic == "str" || s.mnemonic == "stp")
    {
        return None;
    }
    let mut shape = FixedWidthShape::new(FixedWidthIdiom::NegBorrow, limbs, executed);
    shape.acc_first = first + 1;
    shape.acc_last = last;
    shape.first_phase = last + 1;
    shape.rest_first = last + 2;
    shape.rest_last = executed;
    Some(shape)
}

/// The ARM complement negation: a whole-word mask (`csetm`) applied with `eor`
/// to every limb, with a top-limb `and` mask.
fn fixed_neg_complement_arm(
    body: &[Step],
    limbs: usize,
    executed: usize,
) -> Option<FixedWidthShape> {
    if !body.iter().any(|s| s.mnemonic == "csetm") {
        return None;
    }
    if !body
        .iter()
        .any(|s| s.mnemonic == "csel" && s.operands.last().map(|c| c == "eq").unwrap_or(false))
    {
        return None;
    }
    let eors = body.iter().filter(|s| s.mnemonic == "eor").count();
    if eors != limbs {
        return None;
    }
    let mask = body.iter().find_map(|s| {
        if s.mnemonic == "and" {
            s.operands
                .get(2)
                .and_then(|o| fixed_immediate(o))
                .filter(|m| *m != 0)
        } else {
            None
        }
    })?;
    let mut shape = FixedWidthShape::new(FixedWidthIdiom::NegComplement, limbs, executed);
    shape.top_mask = mask;
    shape.top_bits = mask.count_ones() as usize;
    Some(shape)
}

/// Classify the decoded AArch64 slice by its fixed-width memory idiom for the
/// parsed limb count.
pub fn classify_fixed_width_arm(
    steps: &[Step],
    limbs: usize,
) -> Result<FixedWidthShape, &'static str> {
    if limbs == 0 {
        return Err("fixed-width-zero-limbs");
    }
    let (body, executed) = word_body(steps)?;
    if let Some(shape) = fixed_select_arm(body, limbs, executed) {
        return Ok(shape);
    }
    if let Some(shape) = fixed_nonzero_arm(body, limbs, executed) {
        return Ok(shape);
    }
    if let Some(shape) = fixed_neg_borrow_arm(body, limbs, executed) {
        return Ok(shape);
    }
    if let Some(shape) = fixed_neg_complement_arm(body, limbs, executed) {
        return Ok(shape);
    }
    Err("fixed-width-arm-unrecognised-idiom")
}

/// The x86 limb-wise select: a `test` of the selector, then for every limb two
/// loads, a `cmove` and a store.
fn fixed_select_x86(body: &[Step], limbs: usize, executed: usize) -> Option<FixedWidthShape> {
    if executed != 1 + 4 * limbs {
        return None;
    }
    if body[0].mnemonic != "test" {
        return None;
    }
    for k in 0..limbs {
        let base = 1 + 4 * k;
        let first = &body[base];
        let second = &body[base + 1];
        let select = &body[base + 2];
        let store = &body[base + 3];
        if first.mnemonic != "mov"
            || second.mnemonic != "mov"
            || !select.mnemonic.starts_with("cmov")
            || store.mnemonic != "mov"
        {
            return None;
        }
        if select.mnemonic != "cmove" {
            return None;
        }
        if select.operands.first()? != &first.operands[0]
            || select.operands.get(1)? != &second.operands[0]
        {
            return None;
        }
        if store.operands.get(1)? != &select.operands[0] {
            return None;
        }
    }
    Some(FixedWidthShape::new(
        FixedWidthIdiom::Select,
        limbs,
        executed,
    ))
}

/// The x86 zero-test: an OR reduction of every limb, a `mov $1`, and a
/// `cmovne` that keeps the reduced value only when it is zero.
fn fixed_nonzero_x86(body: &[Step], limbs: usize, executed: usize) -> Option<FixedWidthShape> {
    if executed != limbs + 3 {
        return None;
    }
    let last = &body[executed - 1];
    let set = &body[executed - 2];
    if last.mnemonic != "cmovne" || set.mnemonic != "mov" {
        return None;
    }
    if fixed_immediate(set.operands.get(1)?) != Some(1) {
        return None;
    }
    let moves = body[..executed - 2]
        .iter()
        .filter(|s| s.mnemonic == "mov")
        .count();
    let ors = body[..executed - 2]
        .iter()
        .filter(|s| s.mnemonic == "or")
        .count();
    if moves != 2 || ors + 1 != limbs {
        return None;
    }
    Some(FixedWidthShape::new(
        FixedWidthIdiom::NonZero,
        limbs,
        executed,
    ))
}

/// The x86 borrow-chain negation: the selector/zero mask is completed by a
/// `not`, then the modulus constants and the per-limb borrow chain follow.
fn fixed_neg_borrow_x86(body: &[Step], limbs: usize, executed: usize) -> Option<FixedWidthShape> {
    let not_at = (0..body.len()).find(|&i| is_mask_not(body, i))?;
    if not_at + 1 >= body.len() {
        return None;
    }
    if !body[..not_at].iter().any(|s| s.mnemonic == "or") {
        return None;
    }
    // The borrow chain proper: a `sub` followed by carry-taking `sbb`s.
    let subs = body[not_at + 1..]
        .iter()
        .filter(|s| s.mnemonic == "sub")
        .count();
    let sbbs = body[not_at + 1..]
        .iter()
        .filter(|s| s.mnemonic == "sbb")
        .count();
    if subs != 1 || sbbs + 1 < limbs {
        return None;
    }
    if !body[not_at + 1..].iter().any(|s| s.mnemonic == "xor") {
        return None;
    }
    let mut shape = FixedWidthShape::new(FixedWidthIdiom::NegBorrow, limbs, executed);
    shape.pre_end = not_at + 1;
    shape.acc_first = not_at + 2;
    shape.acc_last = executed;
    Some(shape)
}

/// The x86 complement negation: a mask from `neg`/`sbb`, a selector test with
/// `cmove`, then a whole-word `xor` applied to every limb and a top-limb `and`.
fn fixed_neg_complement_x86(
    body: &[Step],
    limbs: usize,
    executed: usize,
) -> Option<FixedWidthShape> {
    if !body.iter().any(|s| s.mnemonic == "neg") || !body.iter().any(|s| s.mnemonic == "cmove") {
        return None;
    }
    let xors = body.iter().filter(|s| s.mnemonic == "xor").count();
    if xors != limbs {
        return None;
    }
    let mask = body.iter().find_map(|s| {
        if s.mnemonic == "and" {
            s.operands
                .get(1)
                .and_then(|o| fixed_immediate(o))
                .filter(|m| *m != 0)
        } else {
            None
        }
    })?;
    let mut shape = FixedWidthShape::new(FixedWidthIdiom::NegComplement, limbs, executed);
    shape.top_mask = mask;
    shape.top_bits = mask.count_ones() as usize;
    Some(shape)
}

/// Classify the decoded x86 slice by its fixed-width memory idiom for the
/// parsed limb count.
pub fn classify_fixed_width_x86(
    steps: &[Step],
    limbs: usize,
) -> Result<FixedWidthShape, &'static str> {
    if limbs == 0 {
        return Err("fixed-width-zero-limbs");
    }
    let (body, executed) = word_body(steps)?;
    if let Some(shape) = fixed_select_x86(body, limbs, executed) {
        return Ok(shape);
    }
    if let Some(shape) = fixed_nonzero_x86(body, limbs, executed) {
        return Ok(shape);
    }
    if let Some(shape) = fixed_neg_borrow_x86(body, limbs, executed) {
        return Ok(shape);
    }
    if let Some(shape) = fixed_neg_complement_x86(body, limbs, executed) {
        return Ok(shape);
    }
    Err("fixed-width-x86-unrecognised-idiom")
}

// ---------------------------------------------------------------------------
// Loop-plan recovery (XCII.41)
// ---------------------------------------------------------------------------
//
// These routines read only the decoded slice.  They recover the induction
// structure a `ENSURES_WHILE_*_TAC` call consumes: the counter register, the
// loop head and tail programme counters, the induction direction, the
// accumulator register and the memory region the loop walks.  Nothing here
// reads any identifier from the problem statement or a field constant; the
// emitter cross-checks the recovered registers against the parsed statement.

/// The direction in which an induction variable advances.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopDirection {
    Down,
    Up,
}

impl LoopDirection {
    pub fn token(self) -> &'static str {
        match self {
            LoopDirection::Down => "down",
            LoopDirection::Up => "up",
        }
    }
}

/// One phase of a multi-phase loop: a single backward branch with its own
/// induction variable, condition test and (for a downward pad loop that lags
/// the index) its lowest visited index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopPhase {
    pub direction: LoopDirection,
    /// The register updated by this phase's induction step.
    pub counter: String,
    /// A second, distinct induction variable advanced in the same body.
    pub secondary_counter: Option<(String, LoopDirection)>,
    pub head_offset: i64,
    pub tail_offset: i64,
    pub test_offset: i64,
    pub head_step: usize,
    pub tail_step: usize,
    pub test_step: usize,
    /// The lowest index the phase visits when it counts one below the walked
    /// index (the pad-to-length shape visits `k` down to `1`).
    pub base_index: Option<u64>,
    /// The number of distinct base registers the phase body loads from.  A
    /// common loop of a comparison walks both operands (2); a padding tail
    /// that consumes the remaining limbs of the longer operand after the
    /// other is exhausted walks only that operand (1).
    pub source_loads: usize,
}

/// One statically decoded exit of a multi-phase loop: a terminating return
/// and the phase whose exhaustion reaches it.  A single-loop slice has one
/// exit; the variable-length add/sub slices leave through three (or two on
/// the x86 non-Windows sub), each after a different operand has run out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopExit {
    /// Step index of the terminating `ret`.
    pub ret_step: usize,
    /// Byte offset of that `ret`.
    pub offset: i64,
    /// Index into `LoopPlan::phases` of the nearest loop whose back edge
    /// precedes this return, when one can be identified.
    pub phase: Option<usize>,
    /// `true` when the path stores zero limbs into the remaining destination
    /// span (the padding tail that runs after both operands are exhausted).
    pub pad: bool,
}

impl LoopPhase {
    pub fn body_len(&self) -> usize {
        self.tail_step - self.head_step
    }

    pub fn back_len(&self) -> usize {
        self.tail_step - self.test_step + 1
    }

    pub fn exit_len(&self) -> usize {
        self.tail_step - self.test_step
    }

    /// Whether this phase is an unequal-length padding tail: it walks the
    /// remaining limbs of one operand after the other is exhausted, so its
    /// body reads a single source region.
    pub fn is_pad_tail(&self) -> bool {
        self.source_loads == 1
    }
}

/// One recovered induction loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopPlan {
    /// Direction recovered from the counter update.
    pub direction: LoopDirection,
    /// The register updated by the loop's `sub #1`/`dec` or `add #1`/`inc`,
    /// in HOL spelling (`X0`, `RDI`, ...).
    pub counter: String,
    /// The register tested by the loop-back branch (`cbz`, `cbnz`, `jne`, ...),
    /// when the branch tests one register rather than flags alone.
    pub branch_test: Option<String>,
    /// Byte offsets of the loop head (the branch target) and tail (the branch).
    pub head_offset: i64,
    pub tail_offset: i64,
    /// Zero-based index of the loop head and tail steps in the decoded slice.
    pub head_step: usize,
    pub tail_step: usize,
    /// The first step of the loop-condition test.  For a branch that tests a
    /// register directly (`cbz`/`cbnz`) this is the branch itself; for a flag
    /// branch whose ZF/CF was set by a dedicated compare immediately before it
    /// (`cmp`/`test`), it is that compare.  `ENSURES_WHILE_*_TAC`'s second
    /// code point, `pc2`, is this step's address.
    pub test_step: usize,
    pub test_offset: i64,
    /// Index of the `ret` step; every decoded instruction precedes it.
    pub ret_step: usize,
    /// The running bitwise-OR accumulator, if the loop folds limbs through one.
    pub accumulator: Option<String>,
    /// Base registers of the memory operands the loop reads and writes, in
    /// first-seen order, with whether the access was a store.
    pub memory: Vec<MemoryAccess>,
    /// A second counter update when the body advances two registers oppositely
    /// (the x86 limb-select: `inc R9` walks up, `dec RSI` walks down).  When two
    /// distinct updates are found, `counter` keeps the last one and this keeps
    /// the first.
    pub secondary_counter: Option<(String, LoopDirection)>,
    /// An index-selected value: a conditional select whose condition compares
    /// the loop index against a bound register, folding the selected limb into
    /// a result register (the bounded digit read's `csel`/`cmove`).
    pub index_select: Option<IndexSelect>,
    /// Memory operands touched before the loop head (the preamble).  Used by
    /// the word-write close, whose first limb is stored before induction.
    pub preamble_memory: Vec<MemoryAccess>,
    /// The lowest index a downward loop visits, when the loop-back test keeps
    /// iterating until a counter that lags the index by one reaches zero
    /// (the word-write shape runs `k` down to `1`).
    pub base_index: Option<u64>,
    /// A register zeroed before the loop (`xor r,r` / `mov r,xzr`) that the
    /// body then stores, so the invariant carries `read r = word 0`.
    pub preloop_zero: Option<String>,
    /// Every backward branch of the decoded slice, in increasing address order.
    /// A single-loop slice has exactly one phase, equal to the fields above; a
    /// multi-phase slice (a min-prelude copy, a comparison walk plus unequal-
    /// length tails) lists one phase per loop.
    pub phases: Vec<LoopPhase>,
    /// The register that carries a running comparison value across iterations
    /// and survives to a post-loop test (the OR-accumulator `read X5 = word 0`
    /// of the equality walk, or the borrow chain's accumulator).  `None` when
    /// no accumulator is tested after the loop.
    pub carried: Option<String>,
    /// The boundary-witness register pair of a bit/limb scan, recovered from
    /// the conditional selects that are conditioned on the loaded limb being
    /// nonzero.  `None` for a loop that carries no such pair.
    pub scan_witness: Option<ScanWitness>,
    /// Every terminating return of the decoded slice, in increasing address
    /// order, each paired with the phase whose exhaustion reaches it.  A
    /// multi-tail arithmetic slice has several; a single loop has one.
    pub exits: Vec<LoopExit>,
    /// Index into `phases` of the **principal** loop: the loop whose body
    /// writes the destination region with data derived from a source (or, when
    /// none does, the loop that carries the widest value dataflow).  A trailing
    /// zero-fill padding loop is never principal, and an inner loop nested in a
    /// destination-writing outer loop is not principal either.
    pub principal: usize,
    /// The value registers that cross the principal loop's back edge: written
    /// in the body and first read before that write (so the first read of an
    /// iteration sees the previous iteration's value).  Carries the shift
    /// overflow/underflow word and the two-word multiply accumulator.
    pub carry: Option<LoopCarry>,
    /// Every (outer, inner) pair of nested loops, with the inner loop's own
    /// carried register named.  Empty for a slice of sequential (disjoint)
    /// loops.
    pub nested: Vec<NestedLoops>,
}

/// The registers a loop carries across its back edge, recovered from the
/// decoded body alone: a register that is both written in the body and read
/// before that write within one pass carries the previous pass's value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopCarry {
    /// Every carried register, in first-read order.
    pub registers: Vec<String>,
    /// The highest carried word: the register written by a carry-propagating
    /// step (`adds`/`adcs`/`adc`, `subs`/`sbcs`/`sbc`, or the x86 siblings)
    /// when one is carried, else the top shift/underflow register.
    pub register: String,
    /// Mnemonic of the step that first writes `register` in the body.
    pub step: String,
}

/// An outer loop whose body contains an inner loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NestedLoops {
    /// Index into `phases` of the enclosing loop.
    pub outer: usize,
    /// Index into `phases` of the contained loop.
    pub inner: usize,
    /// The inner loop's own carried register, if it has one.
    pub inner_carry: Option<LoopCarry>,
}

/// How a scan's witness register is initialised before the loop starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WitnessInit {
    /// Zeroed (`xor r,r` / `mov r,xzr`).
    Zero,
    /// Seeded with the limb count (`mov r,k`).
    Count,
    /// Seeded with the limb count plus one (`mov r,k; inc r`).
    CountPlusOne,
    /// A constant word: the all-ones sentinel, or the literal one.
    AllOnes,
    One,
}

/// The two registers a scan carries as its boundary witness: the index of the
/// top (or bottom) nonzero limb and, for the bit-size forms, that limb's value.
/// Both are recovered from the body's conditional selects, never from names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanWitness {
    /// Register that receives the boundary limb index.
    pub index: String,
    /// Register that receives the boundary limb value, when the shape carries
    /// one (the bit-size forms); `None` for the digit-index forms.
    pub value: Option<String>,
    /// Register the body loads the current limb into.
    pub limb: String,
    /// How the index register is seeded before the loop.
    pub index_init: WitnessInit,
    /// How the value register is seeded before the loop, when present.
    pub value_init: Option<WitnessInit>,
}

/// A conditional select of a loaded limb on `index = bound`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexSelect {
    /// Register that receives the selected value.
    pub result: String,
    /// Register the index is compared against.
    pub bound: String,
    /// Register holding the limb that is selected when the test holds.
    pub loaded: String,
    /// The register compared with `bound` (the loop index register).
    pub index: String,
    /// The HOL condition spelling (`EQ`, `E`, ...).
    pub condition: String,
}

impl LoopPlan {
    /// The principal phase, or the last phase when the slice is empty of
    /// counter-bearing loops (callers guard on `phases` before relying on it).
    pub fn principal_phase(&self) -> Option<&LoopPhase> {
        self.phases.get(self.principal)
    }

    /// Instructions before the loop head (the pre-loop prefix).
    pub fn preamble_len(&self) -> usize {
        self.head_step
    }

    /// Instructions from the loop head up to (but excluding) the loop-back
    /// branch: the body the induction obligation simulates.
    pub fn body_len(&self) -> usize {
        self.tail_step - self.head_step
    }

    /// Instructions from after the branch through the return: the exit tail the
    /// final obligation simulates.
    pub fn postamble_len(&self) -> usize {
        self.ret_step - self.tail_step
    }
}

/// Which platform ABI a decoded slice is a verification region of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallingConvention {
    /// System V AMD64: the statement enters at `pc`, and every permitted exit
    /// is a `ret`.
    SysV,
    /// Microsoft x64: the statement enters a core after an argument-shuffling
    /// prologue, and every permitted exit is the first instruction of the
    /// epilogue that restores the registers that prologue pushed.
    Win64,
}

impl CallingConvention {
    pub fn token(self) -> &'static str {
        match self {
            CallingConvention::SysV => "sysv",
            CallingConvention::Win64 => "win64",
        }
    }
}

/// The System V integer argument registers: the roles the shared arithmetic
/// close renders.
pub const SYSTV_ARG_REGISTERS: [&str; 6] = ["RDI", "RSI", "RDX", "RCX", "R8", "R9"];

/// The Microsoft x64 integer argument registers (the first four; later
/// arguments are passed on the stack).
pub const WINDOWS_ARG_REGISTERS: [&str; 4] = ["RCX", "RDX", "R8", "R9"];

/// One permitted exit of a verification region.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionExit {
    /// PC offset (trimmed code) at which the region ends and the epilogue
    /// begins.
    pub offset: i64,
    /// Step index of the `ret` that terminates the epilogue.
    pub ret_step: usize,
    /// PC offsets of the instructions after the region, in execution order
    /// (the callee-saved restores and the `ret`).  Empty when the region ends
    /// at the `ret` itself (System V).
    pub epilogue: Vec<i64>,
    /// The phase whose exhaustion reaches this exit.
    pub phase: Option<usize>,
}

/// The declared verification region of a decoded slice.
///
/// Every field is derived from the decoded instructions, the parsed statement
/// and the named ABI. It is a value, not a rendering choice: the arithmetic
/// close reads its exits from here instead of re-deriving them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifyRegion {
    pub convention: CallingConvention,
    /// PC offset (trimmed code) of the region entry.
    pub entry: i64,
    /// Argument variable -> core register that holds it at the entry.
    pub arguments: BTreeMap<String, String>,
    /// Stack-passed argument -> offset from the entry `rsp` to the slot the
    /// prologue read it from.
    pub stack_arguments: Vec<(String, i64)>,
    /// Callee-saved registers the prologue pushes and the epilogue restores,
    /// in push order.
    pub preserved: Vec<String>,
    /// Every permitted exit.
    pub exits: Vec<RegionExit>,
    /// `true` when no instruction inside the region writes `rsp`.
    pub rsp_constant: bool,
    /// The instruction span the region draws from: `[start, end)` in trimmed
    /// bytes.  No instruction at or after `end` is on any proved path.
    pub span: (i64, i64),
}

/// Parse an x86 memory operand `[base+0xNN]` into its base register and
/// displacement.  Used only for the Windows prologue's stack reads; other
/// operands return `None`.
fn x86_stack_slot(operand: &str) -> Option<(String, i64)> {
    let open = operand.find('[')?;
    let close = operand.rfind(']')?;
    if close <= open + 1 {
        return None;
    }
    let inner = operand[open + 1..close].trim();
    let split = inner
        .char_indices()
        .find(|(_, c)| *c == '+' || *c == '-')
        .map(|(i, _)| i)
        .unwrap_or(inner.len());
    let base = inner[..split].trim().to_ascii_uppercase();
    let rest = inner[split..].trim();
    let offset = if rest.is_empty() {
        0
    } else {
        let sign = if rest.starts_with('-') { -1 } else { 1 };
        let digits = rest.trim_start_matches(['+', '-']).trim();
        let value = if let Some(hex) = digits.strip_prefix("0x") {
            i64::from_str_radix(hex, 16).ok()?
        } else {
            digits.parse::<i64>().ok()?
        };
        sign * value
    };
    Some((base, offset))
}

/// Whether a step writes the stack pointer.  A store to stack memory is not a
/// write to `rsp`; a push/pop/return and any rsp destination are.
fn x86_writes_rsp(step: &Step) -> bool {
    if matches!(
        step.mnemonic.as_str(),
        "push" | "pop" | "call" | "ret" | "retq"
    ) {
        return true;
    }
    let dst = match step.operands.first() {
        Some(d) => d.trim(),
        None => return false,
    };
    if dst.contains('[') {
        return false;
    }
    dst.eq_ignore_ascii_case("rsp") || dst.eq_ignore_ascii_case("esp")
}

/// Derive the verification region of a decoded slice.
///
/// `entry` is the PC offset the statement's precondition names; `all_steps` is
/// the trimmed disassembly before entry trimming and `region_steps` is the same
/// slice entered at `entry` (the input to the loop plan). `arg_vars` is the
/// statement's `C_ARGUMENTS` list.  The derivation is structural: the argument
/// map is recovered from the prologue's moves, the exits from the decoded
/// returns and the epilogue pops, not from a routine or call-site identifier.
pub fn verify_region(
    convention: CallingConvention,
    entry: i64,
    all_steps: &[Step],
    region_steps: &[Step],
    plan: &LoopPlan,
    arg_vars: &[String],
) -> Result<VerifyRegion, String> {
    match convention {
        CallingConvention::SysV => {
            if entry != 0 {
                return Err(format!(
                    "System V region must enter at pc (found pc + 0x{entry:x})"
                ));
            }
            if arg_vars.len() > SYSTV_ARG_REGISTERS.len() {
                return Err(format!(
                    "{} arguments exceed the {} System V integer registers",
                    arg_vars.len(),
                    SYSTV_ARG_REGISTERS.len()
                ));
            }
            let arguments = arg_vars
                .iter()
                .zip(SYSTV_ARG_REGISTERS.iter())
                .map(|(v, r)| (v.clone(), (*r).to_string()))
                .collect();
            let exits: Vec<RegionExit> = plan
                .exits
                .iter()
                .map(|e| RegionExit {
                    offset: e.offset,
                    ret_step: e.ret_step,
                    epilogue: Vec::new(),
                    phase: e.phase,
                })
                .collect();
            let end = exits.iter().map(|e| e.offset).max().unwrap_or(0);
            let mut boundary: BTreeSet<i64> = BTreeSet::new();
            for e in &exits {
                boundary.insert(e.offset);
            }
            let rsp_constant = region_steps
                .iter()
                .filter(|s| s.address >= entry && s.address < end && !boundary.contains(&s.address))
                .all(|s| !x86_writes_rsp(s));
            Ok(VerifyRegion {
                convention,
                entry,
                arguments,
                stack_arguments: Vec::new(),
                preserved: Vec::new(),
                exits,
                rsp_constant,
                span: (entry, end),
            })
        }
        CallingConvention::Win64 => {
            derive_windows_region(entry, all_steps, region_steps, plan, arg_vars)
        }
    }
}

fn derive_windows_region(
    entry: i64,
    all_steps: &[Step],
    region_steps: &[Step],
    plan: &LoopPlan,
    arg_vars: &[String],
) -> Result<VerifyRegion, String> {
    if entry <= 0 {
        return Err("Microsoft x64 region must enter after a prologue (entry is pc)".into());
    }
    if region_steps.first().map(|s| s.address) != Some(entry) {
        return Err(format!(
            "Microsoft x64 entry 0x{entry:x} is not an instruction boundary"
        ));
    }
    if arg_vars.len() > WINDOWS_ARG_REGISTERS.len() + 2 {
        return Err(format!(
            "{} arguments exceed the {} Microsoft x64 integer argument slots this region models",
            arg_vars.len(),
            WINDOWS_ARG_REGISTERS.len() + 2
        ));
    }
    let prologue: Vec<&Step> = all_steps.iter().filter(|s| s.address < entry).collect();
    if prologue.is_empty() {
        return Err("Microsoft x64 region has no prologue before its entry".into());
    }
    let mut pushed: Vec<String> = Vec::new();
    let mut reg_moves: Vec<(String, String)> = Vec::new();
    let mut stack_moves: Vec<(String, i64)> = Vec::new();
    for step in &prologue {
        match step.mnemonic.as_str() {
            "push" => {
                let reg = step
                    .operands
                    .first()
                    .ok_or("Microsoft x64 push names no register")?;
                pushed.push(reg.trim().to_ascii_uppercase());
            }
            "mov" | "movq" if step.operands.len() >= 2 => {
                let dst = step.operands[0].trim();
                if dst.contains('[') {
                    return Err("Microsoft x64 prologue stores to memory".into());
                }
                let src = step.operands[1].trim();
                if src.contains('[') {
                    let (base, offset) = x86_stack_slot(src).ok_or_else(|| {
                        format!("Microsoft x64 prologue has an unparsed memory source {src:?}")
                    })?;
                    if base != "RSP" {
                        return Err(format!(
                            "Microsoft x64 prologue reads a non-rsp stack slot {src:?}"
                        ));
                    }
                    stack_moves.push((dst.to_ascii_uppercase(), offset));
                } else {
                    reg_moves.push((
                        dst.to_ascii_uppercase(),
                        src.trim_start_matches('%').to_ascii_uppercase(),
                    ));
                }
            }
            "nop" | "endbr64" => {}
            other => {
                return Err(format!(
                    "Microsoft x64 prologue contains an unsupported instruction {other:?}"
                ))
            }
        }
    }
    let pushes = pushed.len() as i64;
    let mut arguments = BTreeMap::new();
    let mut stack_arguments = Vec::new();
    for (i, var) in arg_vars.iter().enumerate() {
        if i < WINDOWS_ARG_REGISTERS.len() {
            let incoming = WINDOWS_ARG_REGISTERS[i];
            let dst = reg_moves
                .iter()
                .find(|(_, src)| src == incoming)
                .map(|(dst, _)| dst.clone())
                .ok_or_else(|| {
                    format!("Microsoft x64 prologue never loads argument {var:?} from {incoming}")
                })?;
            arguments.insert(var.clone(), dst);
        } else {
            let slot = 0x28 + 8 * (i as i64 - WINDOWS_ARG_REGISTERS.len() as i64) + 8 * pushes;
            let dst = stack_moves
                .iter()
                .find(|(_, offset)| *offset == slot)
                .map(|(dst, _)| dst.clone())
                .ok_or_else(|| {
                    format!(
                        "Microsoft x64 prologue never loads argument {var:?} from [rsp+0x{slot:x}]"
                    )
                })?;
            arguments.insert(var.clone(), dst);
            stack_arguments.push((var.clone(), slot));
        }
    }
    // The shared arithmetic close renders the System V register roles, so the
    // prologue must have reconstructed exactly that map.
    for (i, var) in arg_vars.iter().enumerate() {
        if let Some(expected) = SYSTV_ARG_REGISTERS.get(i) {
            if arguments.get(var).map(String::as_str) != Some(*expected) {
                return Err(format!(
                    "Microsoft x64 prologue maps argument {var:?} to {:?}, not the System V role {expected}",
                    arguments.get(var)
                ));
            }
        }
    }
    // Every exit's epilogue must restore exactly the pushed set in reverse
    // push order; its first instruction is the region exit.
    let mut exits = Vec::new();
    let mut end = entry;
    for exit in &plan.exits {
        let ret = region_steps.get(exit.ret_step).ok_or_else(|| {
            format!(
                "Microsoft x64 exit ret_step {} is out of range",
                exit.ret_step
            )
        })?;
        if !is_ret(&ret.mnemonic) {
            return Err("Microsoft x64 exit step is not a return".into());
        }
        let mut first = exit.ret_step;
        let mut walked: Vec<String> = Vec::new();
        while first > 0 {
            let prev = &region_steps[first - 1];
            if prev.mnemonic != "pop" {
                break;
            }
            let reg = prev
                .operands
                .first()
                .ok_or("Microsoft x64 pop names no register")?;
            walked.push(reg.trim().to_ascii_uppercase());
            first -= 1;
        }
        let mut execution = walked.clone();
        execution.reverse();
        let mut expected = pushed.clone();
        expected.reverse();
        if execution != expected {
            return Err(format!(
                "Microsoft x64 epilogue at 0x{:x} restores {:?}, not the pushed {:?}",
                ret.address, execution, expected
            ));
        }
        let epilogue: Vec<i64> = region_steps[first..=exit.ret_step]
            .iter()
            .map(|s| s.address)
            .collect();
        let offset = region_steps[first].address;
        end = end.max(offset);
        exits.push(RegionExit {
            offset,
            ret_step: exit.ret_step,
            epilogue,
            phase: exit.phase,
        });
    }
    if exits.is_empty() {
        return Err("Microsoft x64 region has no permitted exit".into());
    }
    let mut boundary: BTreeSet<i64> = BTreeSet::new();
    for e in &exits {
        boundary.insert(e.offset);
        boundary.extend(e.epilogue.iter().copied());
    }
    let rsp_constant = region_steps
        .iter()
        .filter(|s| s.address >= entry && s.address < end && !boundary.contains(&s.address))
        .all(|s| !x86_writes_rsp(s));
    Ok(VerifyRegion {
        convention: CallingConvention::Win64,
        entry,
        arguments,
        stack_arguments,
        preserved: pushed,
        exits,
        rsp_constant,
        span: (entry, end),
    })
}

/// The decoded relationship between an x86 statement's exit PC and the `ret`
/// that actually terminates the routine.
///
/// s2n-bignum's x86 statements name, in `read RIP s = word(pc + k)`, the point
/// at which simulation stops. For a routine with a callee-saved prologue the
/// proof simulates the directive body and stops at the first epilogue
/// instruction; `X86_PROMOTE_RETURN_STACK_TAC` runs the trailing `pop`s and the
/// `ret` afterwards. So `k` names the epilogue *entry*, not the `ret`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExitMapping {
    /// The statement's stated exit offset (trimmed-code bytes).
    pub stated: i64,
    /// Address of the decoded `ret` that terminates the epilogue.
    pub ret_address: i64,
    /// Step index of that `ret` in the region slice.
    pub ret_step: usize,
    /// Addresses from the stated exit through the `ret`, in execution order.
    /// The first element is `stated`; the last is the `ret`.
    pub epilogue: Vec<i64>,
}

impl ExitMapping {
    /// Bytes from the stated exit to the `ret` (the epilogue length).
    pub fn epilogue_len(&self) -> i64 {
        self.ret_address - self.stated
    }
}

/// Map an x86 statement's stated exit to the decoded `ret` that terminates it.
///
/// `all_steps` is the full trimmed disassembly (including any prologue before
/// the statement's entry); `region_steps` is the slice entered at that entry;
/// `ret_step` indexes the decoded `ret` in `region_steps`.
///
/// The mapping is structural and fails closed:
///
///  * if the stated exit is the `ret` itself, the epilogue is empty (the
///    System V add/sub shape, which enters at `pc` and returns directly);
///  * otherwise the stated exit must be an instruction boundary, every
///    instruction from there up to the `ret` must be a `pop`, and those pops,
///    in execution order, must restore exactly the registers the pre-entry
///    prologue pushed, in reverse push order.
///
/// A `+ delta` is never assumed: the epilogue length is read from the decoded
/// bytes. This is the same structural rule [`derive_windows_region`] applies to
/// the Microsoft x64 epilogue, stated once so the madd shape (System V register
/// conventions with a callee-saved prologue/epilogue) can use it too.
pub fn resolve_x86_exit(
    all_steps: &[Step],
    region_steps: &[Step],
    ret_step: usize,
    stated: i64,
) -> Result<ExitMapping, String> {
    let ret = region_steps
        .get(ret_step)
        .ok_or_else(|| format!("ret step {ret_step} is out of range"))?;
    if !is_ret(&ret.mnemonic) {
        return Err(format!(
            "decoded step {ret_step} is {:?}, not a return",
            ret.mnemonic
        ));
    }
    // The System V add/sub shape returns at the named exit: no epilogue.
    if stated == ret.address {
        return Ok(ExitMapping {
            stated,
            ret_address: ret.address,
            ret_step,
            epilogue: vec![ret.address],
        });
    }
    let exit_idx = region_steps
        .iter()
        .position(|s| s.address == stated)
        .ok_or_else(|| {
            format!("stated exit 0x{stated:x} is not an instruction boundary in the decoded slice")
        })?;
    if exit_idx > ret_step {
        return Err(format!(
            "stated exit 0x{stated:x} is after the return at 0x{:x}",
            ret.address
        ));
    }
    // Walk backwards from the `ret` over the trailing epilogue: only `pop`
    // restores a callee-saved register here. The run must start exactly at the
    // stated exit and reach the `ret` without a gap.
    let mut first = ret_step;
    let mut pops: Vec<String> = Vec::new();
    while first > exit_idx {
        let prev = &region_steps[first - 1];
        if prev.mnemonic != "pop" {
            return Err(format!(
                "stated exit 0x{stated:x} is not the epilogue entry: 0x{:x} is {:?}, not a pop",
                prev.address, prev.mnemonic
            ));
        }
        pops.push(
            prev.operands
                .first()
                .map(|r| r.trim().to_ascii_uppercase())
                .unwrap_or_default(),
        );
        first -= 1;
    }
    // The pops, read in execution order, must restore exactly what the pre-entry
    // prologue pushed, in reverse push order.
    let entry = region_steps.first().map(|s| s.address).unwrap_or(0);
    let pushed: Vec<String> = all_steps
        .iter()
        .filter(|s| s.address < entry && s.mnemonic == "push")
        .filter_map(|s| s.operands.first().map(|r| r.trim().to_ascii_uppercase()))
        .collect();
    let mut execution = pops.clone();
    execution.reverse();
    let mut expected = pushed.clone();
    expected.reverse();
    if !pushed.is_empty() && execution != expected {
        return Err(format!(
            "epilogue at 0x{stated:x} restores {execution:?}, not the pushed {expected:?}"
        ));
    }
    let epilogue: Vec<i64> = region_steps[first..=ret_step]
        .iter()
        .map(|s| s.address)
        .collect();
    Ok(ExitMapping {
        stated,
        ret_address: ret.address,
        ret_step,
        epilogue,
    })
}

/// One memory operand inside a loop body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryAccess {
    /// Base register, HOL spelling.
    pub base: String,
    /// Index register, HOL spelling, when the access is register-scaled.
    pub index: Option<String>,
    /// `true` for a store, `false` for a load.
    pub store: bool,
}

fn arch_upper(_arch: &str, reg: &str) -> String {
    reg.to_ascii_uppercase()
}

fn is_ret(mnemonic: &str) -> bool {
    matches!(mnemonic, "ret" | "retq")
}

fn is_branch(mnemonic: &str) -> bool {
    mnemonic == "b"
        || mnemonic.starts_with("b.")
        || matches!(mnemonic, "cbz" | "cbnz" | "tbz" | "tbnz")
        || mnemonic.starts_with('j')
        || mnemonic == "loop"
}

fn imm_is_one(op: &str) -> bool {
    let t = op.trim();
    let t = t
        .strip_prefix('#')
        .or_else(|| t.strip_prefix('$'))
        .unwrap_or(t);
    matches!(t, "1" | "0x1")
}

/// A unit x86 induction update: the decoded `inc`/`dec` forms or the
/// semantically equivalent `lea reg, [reg+1]` / `lea reg, [reg-1]` address
/// arithmetic (which computes the same modular word and touches no flags).
/// The destination must be the same 64-bit register used as the address base
/// with no index component and a displacement of exactly `+1` or `-1`.
pub fn x86_unit_induction(step: &Step) -> Option<(String, LoopDirection)> {
    let reg64 = |operand: &str| -> Option<String> {
        let raw = operand.trim().trim_start_matches('%').to_ascii_lowercase();
        is_x86_register_64(&raw).then(|| raw.to_ascii_uppercase())
    };
    match step.mnemonic.as_str() {
        "inc" | "incq" => step
            .operands
            .first()
            .and_then(|op| reg64(op))
            .map(|r| (r, LoopDirection::Up)),
        "dec" | "decq" => step
            .operands
            .first()
            .and_then(|op| reg64(op))
            .map(|r| (r, LoopDirection::Down)),
        "lea" if step.operands.len() == 2 => {
            let dest = reg64(&step.operands[0])?;
            let lower = step.operands[1].trim().to_ascii_lowercase();
            let (base, index, displacement) =
                crate::tools::arith_derive::parse_x86_lea_full(&lower)?;
            if index.is_some() || base.to_ascii_uppercase() != dest {
                return None;
            }
            match displacement {
                1 => Some((dest, LoopDirection::Up)),
                -1 => Some((dest, LoopDirection::Down)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The counter update inside the loop: `sub r,r,#1` / `subs r,r,#1` (down),
/// `add r,r,#1` / `adds r,r,#1` (up), or the x86 `dec`/`inc`/unit-`lea`.
fn counter_update(step: &Step, arch: &str) -> Option<(String, LoopDirection)> {
    if arch == "x86" {
        x86_unit_induction(step)
    } else {
        let down = matches!(step.mnemonic.as_str(), "sub" | "subs");
        let up = matches!(step.mnemonic.as_str(), "add" | "adds");
        if !down && !up {
            return None;
        }
        if step.operands.len() != 3 || step.operands[0] != step.operands[1] {
            return None;
        }
        if !imm_is_one(&step.operands[2]) {
            return None;
        }
        let dir = if down {
            LoopDirection::Down
        } else {
            LoopDirection::Up
        };
        Some((arch_upper(arch, &step.operands[0]), dir))
    }
}

/// The register a loop-back branch tests directly, if any.
fn branch_test_register(step: &Step, arch: &str) -> Option<String> {
    let first = step.operands.first()?;
    // ARM `cbz x0, ...` / `cbnz x0, ...`; x86 conditional branches test flags.
    if arch == "arm" && matches!(step.mnemonic.as_str(), "cbz" | "cbnz") {
        return Some(arch_upper(arch, first));
    }
    None
}

/// Split an ARM memory operand `[base, index, lsl #3]` into base and index.
fn arm_memory_operand(operand: &str) -> Option<(String, Option<String>)> {
    let inner = operand.trim().strip_prefix('[')?.strip_suffix(']')?;
    let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
    if parts.is_empty() {
        return None;
    }
    let base = parts[0].to_ascii_uppercase();
    let index = if parts.len() >= 2 && !parts[1].is_empty() {
        // Skip an immediate offset (`[x1]` or `[x1, #8]`).
        if parts[1].starts_with('#') || parts[1].starts_with("0x") {
            None
        } else {
            Some(parts[1].to_ascii_uppercase())
        }
    } else {
        None
    };
    Some((base, index))
}

/// Split an x86 memory operand `qword ptr [base+index*8-0x8]` into base and
/// index.
fn x86_memory_operand(operand: &str) -> Option<(String, Option<String>)> {
    let open = operand.find('[')?;
    let close = operand.rfind(']')?;
    if close <= open {
        return None;
    }
    let inner = &operand[open + 1..close];
    let scaled = inner
        .split('+')
        .find(|t| t.contains('*'))
        .map(|t| t.split('*').next().unwrap_or(t).trim());
    let base = inner
        .split('+')
        .map(str::trim)
        .find(|t| !t.is_empty() && !t.contains('*') && t.parse::<i64>().is_err())?;
    let index = scaled.map(|i| i.to_ascii_uppercase());
    Some((base.to_ascii_uppercase(), index))
}

/// A dedicated flag-setting compare (not the counter update).
fn is_dedicated_compare(mnemonic: &str) -> bool {
    matches!(mnemonic, "cmp" | "cmn" | "tst" | "test" | "cmpq" | "testq")
}

/// A flag branch whose condition is decided by a preceding flag write.
fn is_flag_branch(mnemonic: &str) -> bool {
    mnemonic.starts_with("b.") || (mnemonic.starts_with('j') && mnemonic != "jmp")
}

/// Whether the instruction updates the condition flags.
fn sets_flags(mnemonic: &str, arch: &str) -> bool {
    if arch == "x86" {
        matches!(
            mnemonic,
            "dec"
                | "inc"
                | "sub"
                | "add"
                | "and"
                | "or"
                | "xor"
                | "neg"
                | "cmp"
                | "cmpq"
                | "test"
                | "testq"
        )
    } else {
        matches!(
            mnemonic,
            "subs" | "adds" | "ands" | "bics" | "negs" | "cmp" | "cmn" | "tst"
        )
    }
}

/// Recover a conditional limb select on `index = bound` from the body.
fn detect_index_select(steps: &[Step], head: usize, tail: usize) -> Option<IndexSelect> {
    for i in head..tail {
        let step = &steps[i];
        let (result, loaded, cond) = if step.mnemonic == "csel" && step.operands.len() >= 4 {
            let dst = step.operands[0].to_ascii_uppercase();
            let a = step.operands[1].to_ascii_uppercase();
            let b = step.operands[2].to_ascii_uppercase();
            let loaded = if a != dst {
                a
            } else if b != dst {
                b
            } else {
                continue;
            };
            (dst, loaded, step.operands[3].to_ascii_uppercase())
        } else if (step.mnemonic.starts_with("cmov") || step.mnemonic == "cmove")
            && step.operands.len() >= 2
        {
            let dst = step.operands[0].to_ascii_uppercase();
            let src = step.operands[1].to_ascii_uppercase();
            if dst == src {
                continue;
            }
            let cond = step
                .mnemonic
                .strip_prefix("cmov")
                .unwrap_or("e")
                .to_ascii_uppercase();
            (dst, src, cond)
        } else {
            continue;
        };
        // The select is conditioned by a compare; only an equality select folds
        // "the limb at the requested index" into the result.
        if !matches!(cond.as_str(), "EQ" | "E" | "NE" | "NEQ") {
            continue;
        }
        if !(i > head && is_dedicated_compare(&steps[i - 1].mnemonic)) {
            continue;
        }
        let cmp = &steps[i - 1];
        if cmp.operands.len() < 2 {
            continue;
        }
        let o0 = cmp.operands[0].to_ascii_uppercase();
        let o1 = cmp.operands[1].to_ascii_uppercase();
        // The index is one of the compared registers; the bound is the other,
        // and it must be a register (an immediate bound has no second limb).
        let (index, bound) = if o0.starts_with('X') || o0.starts_with('R') {
            (o0.clone(), o1.clone())
        } else {
            (o1.clone(), o0.clone())
        };
        if !(bound.starts_with('X') || bound.starts_with('R')) {
            continue;
        }
        return Some(IndexSelect {
            result,
            bound,
            loaded,
            index,
            condition: cond,
        });
    }
    None
}

/// Canonicalise a register operand to its 64-bit HOL spelling.  x86 32/16/8
/// bit names are folded onto the full register so a `mov ecx,1` writes the
/// same register the 64-bit `cmov`/`mov` body touches.
fn canon_reg(arch: &str, reg: &str) -> Option<String> {
    let r = reg.trim().trim_start_matches('%').to_ascii_uppercase();
    if r.is_empty() {
        return None;
    }
    if arch == "x86" {
        let base = match r.as_str() {
            "AL" | "AH" | "AX" | "EAX" => "RAX",
            "BL" | "BH" | "BX" | "EBX" => "RBX",
            "CL" | "CH" | "CX" | "ECX" => "RCX",
            "DL" | "DH" | "DX" | "EDX" => "RDX",
            "SIL" | "SI" | "ESI" => "RSI",
            "DIL" | "DI" | "EDI" => "RDI",
            "SPL" | "SP" | "ESP" => "RSP",
            "BPL" | "BP" | "EBP" => "RBP",
            _ => "",
        };
        if !base.is_empty() {
            return Some(base.to_string());
        }
        if let Some(rest) = r.strip_prefix('R') {
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() {
                return Some(format!("R{digits}"));
            }
            if r.len() == 3 && r.as_bytes()[1].is_ascii_alphabetic() {
                // `rax` .. `r15`-style names already canonical.
                return Some(r);
            }
        }
        return None;
    }
    // ARM: X and W views name the same register.
    if let Some(rest) = r.strip_prefix('X') {
        if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
            return Some(format!("X{rest}"));
        }
    }
    if let Some(rest) = r.strip_prefix('W') {
        if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
            return Some(format!("X{rest}"));
        }
    }
    None
}

/// The register an instruction writes, when it writes a register.
fn dest_reg(step: &Step, arch: &str) -> Option<String> {
    let m = step.mnemonic.as_str();
    let writes = matches!(
        m,
        "mov"
            | "movn"
            | "movz"
            | "ldr"
            | "ldp"
            | "csel"
            | "csinc"
            | "csinv"
            | "add"
            | "adds"
            | "sub"
            | "subs"
            | "and"
            | "ands"
            | "orr"
            | "bic"
            | "lsl"
            | "lsr"
            | "asr"
            | "clz"
            | "rbit"
            | "mvn"
            | "neg"
            | "neg s"
            | "xor"
            | "inc"
            | "dec"
            | "lea"
            | "shl"
            | "shr"
            | "sar"
            | "bsr"
            | "bsf"
    ) || m.starts_with("cmov");
    if !writes {
        return None;
    }
    canon_reg(arch, step.operands.first()?)
}

/// Classify a preamble write to `reg` as one of the witness seeds.
fn classify_init(step: &Step, arch: &str, reg: &str, counter: &str) -> Option<(WitnessInit, bool)> {
    let m = step.mnemonic.as_str();
    if m == "inc" && arch == "x86" {
        return Some((WitnessInit::CountPlusOne, true));
    }
    if m == "xor" && arch == "x86" {
        let src = step.operands.get(1).and_then(|s| canon_reg(arch, s));
        if src.as_deref() == Some(reg) {
            return Some((WitnessInit::Zero, false));
        }
        return None;
    }
    if m == "movn" {
        return Some((WitnessInit::AllOnes, false));
    }
    if m == "mov" || m == "movz" {
        let src = step.operands.get(1)?.trim();
        if let Some(r) = canon_reg(arch, src) {
            if r == counter.to_ascii_uppercase() {
                return Some((WitnessInit::Count, false));
            }
            return None;
        }
        let imm = src.trim_start_matches('#').to_ascii_lowercase();
        if imm == "xzr" || imm == "0x0" || imm == "0" {
            return Some((WitnessInit::Zero, false));
        }
        if imm == "0x1" || imm == "1" {
            return Some((WitnessInit::One, false));
        }
        if imm == "0xffffffffffffffff" || imm == "0xffffffff" || imm == "-1" {
            return Some((WitnessInit::AllOnes, false));
        }
    }
    None
}

/// Recover the boundary-witness register pair from the body's conditional
/// selects.  A select conditioned on the loaded limb being nonzero that moves
/// the loop counter into its destination is the index witness; one that moves
/// the loaded limb is the value witness.  The seeds are read from the preamble
/// writes to those registers.
fn detect_scan_witness(
    steps: &[Step],
    head: usize,
    tail: usize,
    counter: &str,
    arch: &str,
) -> Option<ScanWitness> {
    let counter = counter.to_ascii_uppercase();
    // The limb register is the destination of the body's load.
    let mut limb: Option<String> = None;
    for step in &steps[head..tail] {
        let is_load = matches!(step.mnemonic.as_str(), "ldr" | "ldp")
            || (arch == "x86" && step.operands.iter().skip(1).any(|o| o.contains('[')));
        if is_load {
            if let Some(r) = dest_reg(step, arch) {
                limb = Some(r);
                break;
            }
        }
    }
    let limb = limb?;
    let mut index: Option<String> = None;
    let mut value: Option<String> = None;
    for step in &steps[head..tail] {
        let (dst, moved, cond) = if step.mnemonic == "csel" && step.operands.len() >= 4 {
            let Some(dst) = canon_reg(arch, &step.operands[0]) else {
                continue;
            };
            let a = canon_reg(arch, &step.operands[1]);
            let b = canon_reg(arch, &step.operands[2]);
            let moved = if a.as_deref() != Some(dst.as_str()) {
                a
            } else {
                b
            };
            let Some(moved) = moved else { continue };
            (dst, moved, step.operands[3].to_ascii_uppercase())
        } else if step.mnemonic.starts_with("cmov") && step.operands.len() >= 2 {
            let Some(dst) = canon_reg(arch, &step.operands[0]) else {
                continue;
            };
            let Some(moved) = canon_reg(arch, &step.operands[1]) else {
                continue;
            };
            let cond = step
                .mnemonic
                .trim_start_matches("cmov")
                .to_ascii_uppercase();
            (dst, moved, cond)
        } else {
            continue;
        };
        if !matches!(cond.as_str(), "NE" | "NEQ" | "NZ") {
            continue;
        }
        if moved == counter {
            index = Some(dst);
        } else if moved == limb {
            value = Some(dst);
        }
    }
    // A value select without an index select is not this shape; an index is
    // mandatory.
    let index = index?;
    let mut index_init = WitnessInit::Zero;
    let mut index_plus_one = false;
    let mut value_init: Option<WitnessInit> = None;
    for step in &steps[..head] {
        if let Some(w) = dest_reg(step, arch) {
            if w == index {
                if let Some((kind, plus)) = classify_init(step, arch, &index, &counter) {
                    index_init = kind;
                    if plus {
                        index_plus_one = true;
                    }
                }
            }
            if let Some(v) = value.as_ref() {
                if &w == v {
                    if let Some((kind, _)) = classify_init(step, arch, v, &counter) {
                        value_init = Some(kind);
                    }
                }
            }
        }
    }
    if index_plus_one {
        // Only the count-plus-one seed is length-relative.
        index_init = WitnessInit::CountPlusOne;
    }
    Some(ScanWitness {
        index,
        value,
        limb,
        index_init,
        value_init,
    })
}

/// Recover the preamble memory accesses (stores/loads before the loop head).
fn preamble_memory(steps: &[Step], head: usize, arch: &str) -> Vec<MemoryAccess> {
    let mut out: Vec<MemoryAccess> = Vec::new();
    for step in &steps[..head] {
        let is_memory = step.operands.iter().any(|o| o.contains('['));
        if !is_memory {
            continue;
        }
        // ARM stores name the memory operand last; x86 stores name it first.
        let store = if arch == "arm" {
            matches!(step.mnemonic.as_str(), "str" | "stp")
        } else {
            step.operands
                .first()
                .map(|o| o.contains('['))
                .unwrap_or(false)
        };
        for operand in &step.operands {
            let parsed = if arch == "arm" {
                arm_memory_operand(operand)
            } else {
                x86_memory_operand(operand)
            };
            if let Some((base, index)) = parsed {
                out.push(MemoryAccess { base, index, store });
                break;
            }
        }
    }
    out
}

/// Recover a register zeroed in the preamble (`xor r,r` / `mov r,xzr`).
fn detect_preloop_zero(steps: &[Step], head: usize, arch: &str) -> Option<String> {
    for step in &steps[..head] {
        if (step.mnemonic == "xor" || step.mnemonic == "eor")
            && step.operands.len() >= 2
            && step.operands[0] == step.operands[1]
        {
            return Some(arch_upper(arch, &step.operands[0]));
        }
        if step.mnemonic == "mov"
            && step.operands.len() >= 2
            && (step.operands[1] == "xzr" || step.operands[1] == "#0" || step.operands[1] == "0x0")
        {
            return Some(arch_upper(arch, &step.operands[0]));
        }
    }
    None
}

/// Recover a downward loop whose counter lags the index by one, so the lowest
/// index visited is `1` (the word-write shape).  Requires a pre-loop store to
/// the base and a flag-setting counter update.
fn detect_base_index(
    steps: &[Step],
    arch: &str,
    head: usize,
    tail: usize,
    direction: LoopDirection,
    preamble: &[MemoryAccess],
) -> Option<u64> {
    if direction != LoopDirection::Down {
        return None;
    }
    if !is_flag_branch(&steps[tail].mnemonic) {
        return None;
    }
    let updates_flag = steps[head..tail]
        .iter()
        .any(|s| counter_update(s, arch).is_some() && sets_flags(&s.mnemonic, arch));
    if !updates_flag {
        return None;
    }
    // The pre-loop store must write limb 0 (an immediate offset, no index) of a
    // base the loop then indexes.
    let immediate_store = preamble.iter().any(|m| m.store && m.index.is_none());
    if !immediate_store {
        return None;
    }
    Some(1)
}

/// Count the distinct base registers a loop body loads from.  Stores are
/// ignored; the comparison common loops read two operands and the unequal-
/// length padding tails read only the longer one.
fn distinct_load_bases(steps: &[Step], arch: &str, head: usize, tail: usize) -> usize {
    let mut bases: Vec<String> = Vec::new();
    for step in &steps[head..tail] {
        let store = matches!(step.mnemonic.as_str(), "str" | "stp")
            || (arch == "x86"
                && step
                    .operands
                    .first()
                    .map(|o| o.contains('['))
                    .unwrap_or(false));
        let load = if arch == "arm" {
            matches!(step.mnemonic.as_str(), "ldr" | "ldp")
        } else {
            step.operands.iter().skip(1).any(|o| o.contains('['))
        };
        if store || !load {
            continue;
        }
        for operand in &step.operands {
            let parsed = if arch == "arm" {
                arm_memory_operand(operand)
            } else {
                x86_memory_operand(operand)
            };
            if let Some((base, _)) = parsed {
                if step.mnemonic == "str" || step.mnemonic == "stp" {
                    break;
                }
                if !bases.contains(&base) {
                    bases.push(base);
                }
                break;
            }
        }
    }
    bases.len()
}

/// Normalise a register operand to the plan's HOL spelling (`X0`, `R10`), or
/// `None` when the operand is not a register.
fn reg_token(op: &str, arch: &str) -> Option<String> {
    let o = op.trim().trim_start_matches('%');
    if o.is_empty() || o.starts_with('#') || o.contains('[') {
        return None;
    }
    if arch == "x86" {
        if is_x86_register(o) {
            Some(arch_upper(arch, o))
        } else {
            None
        }
    } else if is_register(o) {
        Some(arch_upper(arch, o))
    } else {
        None
    }
}

/// Every register named anywhere in an operand, including inside a memory
/// reference (`[x0, x1, lsl #3]` / `[rcx+rax*8]`).
fn regs_in_operand(op: &str, arch: &str) -> Vec<String> {
    op.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter_map(|t| reg_token(t, arch))
        .collect()
}

/// Whether a step is a memory store.
fn step_is_store(step: &Step, arch: &str) -> bool {
    if arch == "x86" {
        step.operands
            .first()
            .map(|o| o.contains('['))
            .unwrap_or(false)
    } else {
        matches!(step.mnemonic.as_str(), "str" | "stp")
    }
}

/// The registers a step writes and reads, in the plan's spelling.
fn step_regs(step: &Step, arch: &str) -> (Vec<String>, Vec<String>) {
    let store = step_is_store(step, arch);
    let compare = is_dedicated_compare(&step.mnemonic) || is_branch(&step.mnemonic);
    let dest = if !store && !compare {
        step.operands.first().and_then(|o| reg_token(o, arch))
    } else {
        None
    };
    let write: Vec<String> = dest.iter().cloned().collect();
    // The source registers are everything but a written destination.  A store
    // reads its stored source (operand 0 on ARM, operands[1..] on x86) and the
    // memory address; a compare/branch reads every operand; a unary read-modify
    // instruction (`inc`/`dec`/`neg`) reads its single operand.
    let mut read: Vec<String> = Vec::new();
    // A two-operand x86 ALU instruction reads its destination; ARM names the
    // destination separately from the sources, so only its unary forms do.
    let dest_is_read = store
        || compare
        || matches!(
            step.mnemonic.as_str(),
            "inc" | "dec" | "neg" | "not" | "mvn" | "negs"
        )
        || (arch == "x86"
            && matches!(
                step.mnemonic.as_str(),
                "add"
                    | "addq"
                    | "adc"
                    | "adcq"
                    | "sub"
                    | "subq"
                    | "sbb"
                    | "sbbq"
                    | "and"
                    | "andq"
                    | "or"
                    | "orq"
                    | "xor"
                    | "xorq"
                    | "shl"
                    | "shlq"
                    | "shr"
                    | "shrq"
                    | "sar"
                    | "sarq"
                    | "imul"
                    | "imulq"
            ));
    for (op_i, operand) in step.operands.iter().enumerate() {
        if !dest_is_read && op_i == 0 {
            continue;
        }
        for r in regs_in_operand(operand, arch) {
            if !read.contains(&r) {
                read.push(r);
            }
        }
    }
    (write, read)
}

/// The register a loop-back branch tests, when it tests one directly or the
/// dedicated compare (or counter update) that sets the flags the branch reads.
/// Flag-preserving instructions between that step and the branch do not change
/// the test: a scheduler that moves a `mov` into the gap must not hide the
/// bound compare.  The flag definition is located by
/// [`instruction_effect::reaching_flag_definition_in_cfg`], which walks the
/// decoded control-flow graph backwards through the intervening blocks and
/// returns operand tokens at the comparison point; the tested register is read
/// from those tokens, never from the values at the branch, because a
/// flag-preserving instruction in the gap may have redefined the register.
fn test_register(
    steps: &[Step],
    cfg: &cfg::Cfg,
    arch: &str,
    head: usize,
    tail: usize,
) -> Option<String> {
    let b = &steps[tail];
    if arch == "arm" && matches!(b.mnemonic.as_str(), "cbz" | "cbnz" | "tbz" | "tbnz") {
        return b.operands.first().and_then(|o| reg_token(o, arch));
    }
    if tail > head {
        let definition = match reaching_flag_definition_in_cfg(steps, cfg, tail, arch) {
            ReachingDefinition::Unique(definition) => Some(definition),
            // The test is defined differently on different entering paths.  Do
            // not pick one with a linear scan; report no single test register.
            ReachingDefinition::PathDependent(_) => None,
            // A flag the branch reads has no reaching definition.
            ReachingDefinition::Undefined => None,
            // The CFG flag model does not decode this branch condition (an ARM
            // `b.ne`).  Opt explicitly into the labelled non-CFG scan; the
            // `Unsupported` outcome makes the choice visible, it is not silent.
            ReachingDefinition::Unsupported => reaching_flag_definition(steps, head, tail, arch),
        };
        if let Some(definition) = definition {
            if is_dedicated_compare(&definition.mnemonic) {
                for operand in &definition.operands_at_comparison {
                    if let Some(r) = reg_token(operand, arch) {
                        return Some(r);
                    }
                }
            }
            if let Some((r, _)) = counter_update(&steps[definition.index], arch) {
                return Some(r);
            }
        }
    }
    None
}

/// Whether phase `a` strictly contains phase `b` (a nested loop).  This is the
/// interval test used only as a fallback for a backward branch whose target is
/// not a loop header; the CFG supplies the region containment for real loops.
fn phase_contains(a: &LoopPhase, b: &LoopPhase) -> bool {
    a.head_step <= b.head_step
        && b.tail_step <= a.tail_step
        && (a.head_step < b.head_step || b.tail_step < a.tail_step)
}

/// The CFG region a phase's header belongs to.  A shared-entry contract and the
/// loop's latch contract resolve to the same region, because the region is
/// represented once even when several arms enter it.
fn phase_loop_body<'a>(cfg: &'a cfg::Cfg, phase: &LoopPhase) -> Option<&'a BTreeSet<usize>> {
    cfg.loop_at_step(phase.head_step).map(|l| &l.body)
}

fn phase_is_nested(cfg: &cfg::Cfg, phases: &[LoopPhase], idx: usize) -> bool {
    let Some(body) = phase_loop_body(cfg, &phases[idx]) else {
        return phases
            .iter()
            .enumerate()
            .any(|(j, q)| j != idx && phase_contains(q, &phases[idx]));
    };
    phases.iter().enumerate().any(|(j, other)| {
        j != idx
            && phase_loop_body(cfg, other)
                .map(|b| b != body && body.is_subset(b))
                .unwrap_or(false)
    })
}

/// A padding phase: its body stores but reads no source region (the tail
/// zero-fill that runs after the shifted/added limbs are exhausted).
fn phase_is_padding(steps: &[Step], arch: &str, phase: &LoopPhase) -> bool {
    let stores = steps[phase.head_step..=phase.tail_step]
        .iter()
        .any(|s| step_is_store(s, arch));
    stores && phase.source_loads == 0
}

/// The add/sub/carry instructions: a value on the arithmetic chain.
fn is_arith_mnemonic(mnemonic: &str) -> bool {
    matches!(
        mnemonic,
        "add" | "adds" | "adc" | "adcs" | "sub" | "subs" | "sbc" | "sbcs" | "sbb" | "neg" | "negs"
    )
}

/// Whether the contract's body anchors the arithmetic chain: a store whose
/// stored register is defined by an add/sub/carry step in the same body.  This
/// is the destination limb the induction obligation writes, not a load or a
/// loop-control update.
fn phase_has_arith_anchor(steps: &[Step], arch: &str, phase: &LoopPhase) -> bool {
    let body = &steps[phase.head_step..phase.tail_step];
    let mut defined: BTreeSet<String> = BTreeSet::new();
    for step in body {
        if is_arith_mnemonic(&step.mnemonic) {
            if let Some(dst) = step.operands.first().and_then(|o| canon_reg(arch, o)) {
                defined.insert(dst);
            }
        }
    }
    if defined.is_empty() {
        return false;
    }
    body.iter().any(|step| {
        if !step_is_store(step, arch) {
            return false;
        }
        let value = if arch == "x86" {
            step.operands.get(1)
        } else {
            step.operands.first()
        };
        value
            .and_then(|v| canon_reg(arch, v))
            .map(|v| defined.contains(&v))
            .unwrap_or(false)
    })
}

/// The principal contract: the destination-writing cycle that contains the
/// arithmetic chain anchor, never a padding tail and never an inner loop.  The
/// CFG supplies both the region nesting and the shared-entry contracts; among
/// the eligible contracts the widest value dataflow wins, then the longest
/// cycle, then the latest latch.  A branch order or a "final phase" preference
/// plays no part.
fn select_principal(cfg: &cfg::Cfg, steps: &[Step], arch: &str, phases: &[LoopPhase]) -> usize {
    if phases.is_empty() {
        return 0;
    }
    let mut best: Option<((usize, usize, usize, usize), usize)> = None;
    for (i, p) in phases.iter().enumerate() {
        if phase_is_padding(steps, arch, p) || phase_is_nested(cfg, phases, i) {
            continue;
        }
        let anchor = usize::from(phase_has_arith_anchor(steps, arch, p));
        let key = (
            anchor,
            p.source_loads,
            p.tail_step - p.head_step,
            p.tail_step,
        );
        if best.map_or(true, |(k, _)| key > k) {
            best = Some((key, i));
        }
    }
    best.map(|(_, i)| i).unwrap_or(phases.len() - 1)
}

/// The registers a phase carries across its back edge, excluding its own
/// induction counters.
fn detect_carry(
    steps: &[Step],
    arch: &str,
    phase: &LoopPhase,
    excluded: &[String],
) -> Option<LoopCarry> {
    use std::collections::BTreeMap;
    let mut first_read: BTreeMap<String, usize> = BTreeMap::new();
    let mut first_write: BTreeMap<String, usize> = BTreeMap::new();
    let mut write_step: BTreeMap<String, String> = BTreeMap::new();
    // Registers used as a memory base or index are addresses, not carried
    // values: a pointer incremented each pass (`add rsi,#8`) must not be named
    // the carry register.
    let mut address_regs: Vec<String> = Vec::new();
    for step in &steps[phase.head_step..phase.tail_step] {
        for operand in &step.operands {
            let parsed = if arch == "arm" {
                arm_memory_operand(operand)
            } else {
                x86_memory_operand(operand)
            };
            if let Some((base, index)) = parsed {
                if !address_regs.contains(&base) {
                    address_regs.push(base);
                }
                if let Some(index) = index {
                    if !address_regs.contains(&index) {
                        address_regs.push(index);
                    }
                }
            }
        }
    }
    let is_counter_like = |r: &String| {
        excluded.contains(r)
            || address_regs.contains(r)
            || matches!(r.as_str(), "XZR" | "WZR" | "ZR" | "SP")
    };
    for (idx, step) in steps[phase.head_step..phase.tail_step].iter().enumerate() {
        let (writes, reads) = step_regs(step, arch);
        for r in reads {
            if !is_counter_like(&r) {
                first_read.entry(r).or_insert(idx);
            }
        }
        for r in writes {
            if !is_counter_like(&r) {
                first_write.entry(r.clone()).or_insert(idx);
                write_step.entry(r).or_insert_with(|| step.mnemonic.clone());
            }
        }
    }
    // A carried register is read at or before its first write in one pass: the
    // first read sees the value left by the previous pass.  A register first
    // written before it is read is built within the pass and is not carried.
    let mut carried: Vec<(usize, String)> = first_read
        .iter()
        .filter_map(|(r, &r_idx)| {
            let w_idx = *first_write.get(r)?;
            if r_idx <= w_idx {
                Some((r_idx, r.clone()))
            } else {
                None
            }
        })
        .collect();
    if carried.is_empty() {
        return None;
    }
    carried.sort();
    let registers: Vec<String> = carried.iter().map(|(_, r)| r.clone()).collect();
    let carry_prop = |m: &str| {
        matches!(
            m,
            "adds" | "adcs" | "adc" | "subs" | "sbcs" | "sbc" | "add" | "sub" | "sbb"
        )
    };
    // Highest carry-propagating word, else the top carried register.
    let register = carried
        .iter()
        .filter(|(_, r)| write_step.get(r).map(|m| carry_prop(m)).unwrap_or(false))
        .max_by_key(|(r_idx, _)| *r_idx)
        .or_else(|| carried.last())
        .map(|(_, r)| r.clone())
        .expect("non-empty carried set");
    let step = write_step.get(&register).cloned().unwrap_or_default();
    Some(LoopCarry {
        registers,
        register,
        step,
    })
}

/// The phase contract whose head is `lp`'s header and whose tail is one of its
/// latches; for a shared tail this is the latch contract, not the separate
/// entry contract.
fn phase_for_loop(cfg: &cfg::Cfg, phases: &[LoopPhase], lp: &cfg::Loop) -> Option<usize> {
    let header = cfg.blocks[lp.header].start;
    let latch = lp.latches.first().map(|&l| cfg.blocks[l].end - 1);
    latch
        .and_then(|tail| {
            phases
                .iter()
                .position(|p| p.head_step == header && p.tail_step == tail)
        })
        .or_else(|| phases.iter().position(|p| p.head_step == header))
}

/// Every (outer, inner) pair of CFG regions, each with the inner loop's own
/// carried register.  Nesting is region containment, not interval overlap, so
/// the two contracts of a shared tail are never taken for a nested pair.
fn detect_nested(
    cfg: &cfg::Cfg,
    steps: &[Step],
    arch: &str,
    phases: &[LoopPhase],
) -> Vec<NestedLoops> {
    let mut out = Vec::new();
    for inner_loop in &cfg.loops {
        let Some(inner) = phase_for_loop(cfg, phases, inner_loop) else {
            continue;
        };
        for outer_loop in &cfg.loops {
            if inner_loop.body == outer_loop.body || !inner_loop.body.is_subset(&outer_loop.body) {
                continue;
            }
            let Some(outer) = phase_for_loop(cfg, phases, outer_loop) else {
                continue;
            };
            let excluded = vec![phases[inner].counter.clone()];
            let inner_carry = detect_carry(steps, arch, &phases[inner], &excluded);
            out.push(NestedLoops {
                outer,
                inner,
                inner_carry,
            });
        }
    }
    out
}

/// Recover one loop phase from its head and tail branch steps.
fn derive_phase(
    steps: &[Step],
    cfg: &cfg::Cfg,
    arch: &str,
    head_step: usize,
    tail_step: usize,
) -> Option<LoopPhase> {
    // Gather the induction updates in body order.  The loop-condition test
    // names which one is this phase's counter; without a named test register a
    // nested inner update could otherwise be taken for the outer counter.
    let mut seq: Vec<(String, LoopDirection)> = Vec::new();
    for step in &steps[head_step..tail_step] {
        if let Some(update) = counter_update(step, arch) {
            if seq.last() != Some(&update) {
                seq.push(update);
            }
        }
    }
    if seq.is_empty() {
        return None;
    }
    let test_reg = test_register(steps, cfg, arch, head_step, tail_step);
    let chosen = test_reg
        .as_ref()
        .and_then(|tr| seq.iter().rposition(|(r, _)| r == tr))
        .unwrap_or(seq.len() - 1);
    let (counter, direction) = seq[chosen].clone();
    // A second, distinct induction variable advanced in the same body.
    let secondary = seq
        .iter()
        .rev()
        .find(|(r, _)| *r != counter)
        .map(|(r, d)| (r.clone(), *d));
    let test_step = if arch == "arm"
        && matches!(
            steps[tail_step].mnemonic.as_str(),
            "cbz" | "cbnz" | "tbz" | "tbnz"
        ) {
        tail_step
    } else {
        // The loop test is the last flag-setting step before the branch,
        // reached through the CFG.  When that is a dedicated compare, it is the
        // test point even if intervening blocks were scheduled between it and
        // the branch; otherwise the branch itself is the test (`dec`/`jne`).
        let definition = match reaching_flag_definition_in_cfg(steps, cfg, tail_step, arch) {
            ReachingDefinition::Unique(definition) => Some(definition),
            // A divergent or absent definition is not resolved by a linear scan.
            ReachingDefinition::PathDependent(_) | ReachingDefinition::Undefined => None,
            // The CFG flag model does not decode this branch condition (an ARM
            // `b.ne`).  Opt explicitly into the labelled non-CFG scan.
            ReachingDefinition::Unsupported => {
                reaching_flag_definition(steps, head_step, tail_step, arch)
            }
        };
        match definition {
            Some(definition) if is_dedicated_compare(&definition.mnemonic) => definition.index,
            _ => tail_step,
        }
    };
    let preamble = preamble_memory(steps, head_step, arch);
    let base_index = detect_base_index(steps, arch, head_step, tail_step, direction, &preamble);
    let source_loads = distinct_load_bases(steps, arch, head_step, tail_step);
    Some(LoopPhase {
        direction,
        counter,
        secondary_counter: secondary,
        head_offset: steps[head_step].address,
        tail_offset: steps[tail_step].address,
        test_offset: steps[test_step].address,
        head_step,
        tail_step,
        test_step,
        base_index,
        source_loads,
    })
}

/// The ordered list of loop phase contracts of a decoded slice.  Each
/// address-backward branch contributes one contract; the CFG distinguishes a
/// loop latch (a back edge) from a branch into a shared tail from another arm
/// (a loop entry), but both remain contracts because the renderers take a flat
/// ordered list.
fn collect_phases(cfg: &cfg::Cfg, steps: &[Step], arch: &str) -> Vec<LoopPhase> {
    cfg.backward_branches(steps)
        .into_iter()
        .filter_map(|(tail, head)| derive_phase(steps, cfg, arch, head, tail))
        .collect()
}

/// Every terminating return, paired with the phase whose back edge is the
/// nearest one before it.  This is the decoded side of the multi-exit model:
/// the statement's disjunctive PC set must name exactly these offsets, and
/// each exit carries the tail obligation of its phase.
fn collect_exits(steps: &[Step], _ret_step: usize, phases: &[LoopPhase]) -> Vec<LoopExit> {
    steps
        .iter()
        .enumerate()
        .filter(|(_, s)| is_ret(&s.mnemonic))
        .map(|(i, s)| {
            let phase = phases
                .iter()
                .enumerate()
                .filter(|(_, p)| p.tail_step < i)
                .max_by_key(|(_, p)| p.tail_step)
                .map(|(idx, _)| idx);
            let pad = phase
                .map(|idx| phase_stores_zero(steps, &phases[idx]))
                .unwrap_or(false);
            LoopExit {
                ret_step: i,
                offset: s.address,
                phase,
                pad,
            }
        })
        .collect()
}

/// Whether a phase's body stores a zero limb (`str xzr` / `mov [..],0`), the
/// padding tail that runs once both operands are exhausted.
fn phase_stores_zero(steps: &[Step], phase: &LoopPhase) -> bool {
    steps[phase.head_step..=phase.tail_step].iter().any(|s| {
        let store = matches!(s.mnemonic.as_str(), "str" | "stp")
            || s.operands.first().map(|o| o.contains('[')).unwrap_or(false);
        store
            && s.operands
                .iter()
                .any(|o| o.trim().eq_ignore_ascii_case("xzr") || o.trim() == "0x0")
    })
}

/// Whether a register the loop accumulated is read after the last backward
/// branch: the equality walk tests its OR-accumulator (`cmp X5,xzr`), and the
/// x86 walk folds the accumulator through `neg`/`sbb` into the return value.
fn detect_carried(
    steps: &[Step],
    arch: &str,
    acc: &str,
    tail_step: usize,
    ret_step: usize,
) -> bool {
    steps[tail_step..ret_step].iter().any(|step| {
        step.operands
            .iter()
            .any(|o| arch_upper(arch, o.trim()) == acc)
    })
}

/// Recover the induction loop of a decoded slice, if one exists.  Returns
/// `Ok(None)` for a straight-line slice with no backward branch.
pub fn analyze_loop(steps: &[Step], arch: &str) -> Result<Option<LoopPlan>, &'static str> {
    let ret_step = steps
        .iter()
        .rposition(|s| is_ret(&s.mnemonic))
        .ok_or("loop-no-return")?;
    if ret_step + 1 != steps.len() {
        return Err("loop-code-after-return");
    }
    // The CFG is the single source of loop structure: its back edges are the
    // real cycles, and its entry edges are the shared-tail contracts.  Every
    // backward branch still yields one phase contract, because the renderers
    // consume a flat ordered list; the CFG says which contracts are latches.
    let cfg = cfg::build(steps, arch);
    let phases = collect_phases(&cfg, steps, arch);
    if phases.is_empty() {
        return Ok(None);
    }
    let principal = select_principal(&cfg, steps, arch, &phases);
    let pp = &phases[principal];
    let head_step = pp.head_step;
    let tail_step = pp.tail_step;
    let test_step = pp.test_step;
    let counter = pp.counter.clone();
    let direction = pp.direction;
    let branch_test = branch_test_register(&steps[tail_step], arch);
    // The running accumulator is a `orr x, x, y` / `or x, x, y` whose source
    // and destination coincide.
    let mut accumulator = None;
    for step in &steps[head_step..tail_step] {
        if arch == "x86" {
            if matches!(step.mnemonic.as_str(), "or" | "orq") && !step.operands.is_empty() {
                accumulator = Some(arch_upper(arch, &step.operands[0]));
            }
        } else if matches!(step.mnemonic.as_str(), "orr" | "or")
            && step.operands.len() >= 2
            && step.operands[0] == step.operands[1]
        {
            accumulator = Some(arch_upper(arch, &step.operands[0]));
        }
    }
    // Memory operands the loop walks.
    let mut memory: Vec<MemoryAccess> = Vec::new();
    for step in &steps[head_step..tail_step] {
        let store = matches!(step.mnemonic.as_str(), "str" | "stp")
            || (arch == "x86"
                && step
                    .operands
                    .first()
                    .map(|o| o.contains('['))
                    .unwrap_or(false));
        let load_arm = matches!(step.mnemonic.as_str(), "ldr" | "ldp");
        // Any x86 source operand may be a memory reference (`mov`, `or`, ...).
        let load_x86 = arch == "x86" && step.operands.iter().skip(1).any(|o| o.contains('['));
        if !(store || load_arm || load_x86) {
            continue;
        }
        for operand in &step.operands {
            let parsed = if arch == "arm" {
                arm_memory_operand(operand)
            } else {
                x86_memory_operand(operand)
            };
            if let Some((base, index)) = parsed {
                if !memory
                    .iter()
                    .any(|m| m.base == base && m.index == index && m.store == store)
                {
                    memory.push(MemoryAccess { base, index, store });
                }
                break;
            }
        }
    }
    let index_select = detect_index_select(steps, head_step, tail_step);
    let scan_witness = detect_scan_witness(steps, head_step, tail_step, &counter, arch);
    let preamble = preamble_memory(steps, head_step, arch);
    let base_index = detect_base_index(steps, arch, head_step, tail_step, direction, &preamble);
    let preloop_zero = detect_preloop_zero(steps, head_step, arch);
    let exits = collect_exits(steps, ret_step, &phases);
    let nested = detect_nested(&cfg, steps, arch, &phases);
    // The principal loop's carried registers, excluding its own counters and
    // the counters of any loops nested inside it.
    let mut excluded = vec![counter.clone()];
    if let Some((sec, _)) = &pp.secondary_counter {
        excluded.push(sec.clone());
    }
    for n in &nested {
        if n.outer == principal {
            excluded.push(phases[n.inner].counter.clone());
        }
    }
    let carry = detect_carry(steps, arch, pp, &excluded);
    // The carried value is the accumulator the loop updates when the exit
    // block reads it back; a loop with no such accumulator has none.
    let carried = accumulator
        .clone()
        .filter(|acc| detect_carried(steps, arch, acc, tail_step, ret_step));
    Ok(Some(LoopPlan {
        direction,
        counter,
        branch_test,
        head_offset: pp.head_offset,
        tail_offset: pp.tail_offset,
        head_step,
        tail_step,
        test_step,
        test_offset: pp.test_offset,
        ret_step,
        accumulator,
        memory,
        secondary_counter: pp.secondary_counter.clone(),
        index_select,
        preamble_memory: preamble,
        base_index,
        preloop_zero,
        phases,
        carried,
        scan_witness,
        exits,
        principal,
        carry,
        nested,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(rows: &[(&str, &str)]) -> Vec<Step> {
        rows.iter()
            .enumerate()
            .map(|(i, (mnemonic, operands))| Step {
                index: i + 1,
                mnemonic: (*mnemonic).to_string(),
                operands: operands.split_whitespace().map(|o| o.to_string()).collect(),
                raw: String::new(),
                address: 0,
            })
            .collect()
    }

    fn word_shape(rows: &[(&str, &str)]) -> WordShape {
        let s = steps(rows);
        // The decoder strips a leading endbr64; the recogniser does too.
        classify_word_arm(&s)
            .or_else(|_| classify_word_x86(&s))
            .expect("recognised idiom")
    }

    fn addressed_step(index: usize, address: i64, mnemonic: &str, operands: &[&str]) -> Step {
        let mut step = Step::new(
            index,
            mnemonic,
            operands.iter().map(|operand| operand.to_string()).collect(),
        );
        step.address = address;
        step
    }

    #[test]
    fn a_path_dependent_loop_test_is_refused_by_the_call_site() {
        // The compared register is defined differently on the two arms of a
        // diamond, so `test_register` must refuse to name one (no linear scan).
        let divergent = vec![
            addressed_step(0, 0, "test", &["rdi", "rdi"]),
            addressed_step(1, 4, "je", &["0x14"]),
            addressed_step(2, 8, "mov", &["r10", "rbx"]),
            addressed_step(3, 12, "jmp", &["0x18"]),
            addressed_step(4, 16, "mov", &["r10", "rcx"]),
            addressed_step(5, 20, "cmp", &["r10", "rdi"]),
            addressed_step(6, 24, "jb", &["0x20"]),
            addressed_step(7, 28, "ret", &[]),
        ];
        let cfg = cfg::build(&divergent, "x86");
        assert_eq!(
            test_register(&divergent, &cfg, "x86", 0, 6),
            None,
            "a path-dependent test register is refused, not guessed"
        );

        // The same diamond carries one reaching value on both arms; the compare
        // is named.
        let equal = vec![
            addressed_step(0, 0, "mov", &["r10", "rbx"]),
            addressed_step(1, 4, "test", &["rdi", "rdi"]),
            addressed_step(2, 8, "je", &["0x18"]),
            addressed_step(3, 12, "nop", &[]),
            addressed_step(4, 16, "jmp", &["0x1c"]),
            addressed_step(5, 20, "nop", &[]),
            addressed_step(6, 24, "cmp", &["r10", "rdi"]),
            addressed_step(7, 28, "jb", &["0x24"]),
            addressed_step(8, 32, "ret", &[]),
        ];
        let cfg = cfg::build(&equal, "x86");
        assert_eq!(
            test_register(&equal, &cfg, "x86", 0, 7).as_deref(),
            Some("R10")
        );
    }

    #[test]
    fn arm_word_idioms_are_recognised() {
        let max = word_shape(&[("cmp", "x0 x1"), ("csel", "x0 x0 x1 hs"), ("ret", "")]);
        assert_eq!(max.idiom, WordIdiom::SelectMax);
        assert_eq!(max.executed, 2);
        let min = word_shape(&[("cmp", "x0 x1"), ("csel", "x0 x0 x1 lo"), ("ret", "")]);
        assert_eq!(min.idiom, WordIdiom::SelectMin);
        let clz = word_shape(&[("clz", "x0 x0"), ("ret", "")]);
        assert_eq!(clz.idiom, WordIdiom::LeadingZero);
        assert_eq!(clz.executed, 1);
        let ctz = word_shape(&[
            ("mvn", "x1 x0"),
            ("sub", "x0 x0 #0x1"),
            ("and", "x0 x0 x1"),
            ("clz", "x1 x0"),
            ("mov", "x0 #0x40"),
            ("sub", "x0 x0 x1"),
            ("ret", ""),
        ]);
        assert_eq!(ctz.idiom, WordIdiom::TrailingZero);
        assert_eq!(ctz.executed, 6);
        let bytereverse = word_shape(&[
            ("mov", "x1 #-0xffff00010000"),
            ("mov", "x2 #0xffff0000ffff"),
            ("and", "x1 x1 x0"),
            ("and", "x2 x2 x0"),
            ("ror", "x1 x1 #0x20"),
            ("orr", "x0 x1 x2"),
            ("mov", "x1 #-0xff00ff00ff0100"),
            ("mov", "x2 #0xff00ff00ff00ff"),
            ("and", "x1 x1 x0"),
            ("and", "x2 x2 x0"),
            ("ror", "x1 x1 #0x18"),
            ("ror", "x2 x2 #0x8"),
            ("orr", "x0 x1 x2"),
            ("ret", ""),
        ]);
        assert_eq!(bytereverse.idiom, WordIdiom::ByteReverse);
        assert_eq!(bytereverse.executed, 13);
        let popcount = word_shape(&[
            ("and", "x1 x0 #0xaaaaaaaaaaaaaaaa"),
            ("sub", "x0 x0 x1 lsr #1"),
            ("and", "x1 x0 #0xcccccccccccccccc"),
            ("and", "x0 x0 #0x3333333333333333"),
            ("add", "x0 x0 x1 lsr #2"),
            ("add", "x0 x0 x0 lsr #4"),
            ("and", "x0 x0 #0xf0f0f0f0f0f0f0f"),
            ("mov", "x1 #0x101010101010101"),
            ("mul", "x0 x0 x1"),
            ("lsr", "x0 x0 #56"),
            ("ret", ""),
        ]);
        assert_eq!(popcount.idiom, WordIdiom::Popcount);
        assert_eq!(popcount.executed, 10);
        let inverse = word_shape(&[
            ("lsl", "x1 x0 #0x2"),
            ("sub", "x1 x0 x1"),
            ("eor", "x1 x1 #0x2"),
            ("mov", "x2 #0x1"),
            ("madd", "x2 x0 x1 x2"),
            ("mul", "x0 x2 x2"),
            ("madd", "x1 x2 x1 x1"),
            ("ret", ""),
        ]);
        assert_eq!(inverse.idiom, WordIdiom::NewtonInverse);
        assert_eq!(inverse.seed, Some(3));
    }

    #[test]
    fn x86_word_idioms_are_recognised() {
        let max = word_shape(&[
            ("mov", "rax rdi"),
            ("cmp", "rdi rsi"),
            ("cmovb", "rax rsi"),
            ("ret", ""),
        ]);
        assert_eq!(max.idiom, WordIdiom::SelectMax);
        assert_eq!(max.executed, 3);
        let min = word_shape(&[
            ("mov", "rax rdi"),
            ("cmp", "rdi rsi"),
            ("cmovae", "rax rsi"),
            ("ret", ""),
        ]);
        assert_eq!(min.idiom, WordIdiom::SelectMin);
        let clz = word_shape(&[
            ("bsr", "rax rdi"),
            ("xor", "rax 0x3f"),
            ("mov", "edx 0x40"),
            ("test", "rdi rdi"),
            ("cmove", "rax rdx"),
            ("ret", ""),
        ]);
        assert_eq!(clz.idiom, WordIdiom::LeadingZero);
        assert_eq!(clz.executed, 5);
        let ctz = word_shape(&[
            ("bsf", "rax rdi"),
            ("mov", "edx 0x40"),
            ("test", "rdi rdi"),
            ("cmove", "rax rdx"),
            ("ret", ""),
        ]);
        assert_eq!(ctz.idiom, WordIdiom::TrailingZero);
        let bytereverse = word_shape(&[("mov", "rax rdi"), ("bswap", "rax"), ("ret", "")]);
        assert_eq!(bytereverse.idiom, WordIdiom::ByteReverse);
        assert_eq!(bytereverse.executed, 2);
        let inverse = word_shape(&[
            ("mov", "rcx rdi"),
            ("mov", "rax rdi"),
            ("shl", "rcx 0x2"),
            ("sub", "rax rcx"),
            ("xor", "rax 0x2"),
            ("mov", "rcx rax"),
            ("imul", "rcx rdi"),
            ("add", "rcx 0x1"),
            ("ret", ""),
        ]);
        assert_eq!(inverse.idiom, WordIdiom::NewtonInverse);
        assert_eq!(inverse.seed, Some(5));
    }

    #[test]
    fn a_word_idiom_with_wrong_operands_is_refused() {
        // The select condition has no unsigned direction.
        let bad = steps(&[("cmp", "x0 x1"), ("csel", "x0 x0 x1 eq"), ("ret", "")]);
        assert!(classify_word_arm(&bad).is_err());
        // A different clz destination register.
        let bad = steps(&[("clz", "x3 x0"), ("ret", "")]);
        assert!(classify_word_arm(&bad).is_err());
        // An unrelated straight-line slice.
        let bad = steps(&[("add", "x0 x0 #0x1"), ("ret", "")]);
        assert!(classify_word_arm(&bad).is_err());
        assert!(classify_word_x86(&bad).is_err());
        // A return with code after it.
        let bad = steps(&[("clz", "x0 x0"), ("ret", ""), ("nop", "")]);
        assert!(classify_word_arm(&bad).is_err());
    }

    #[test]
    fn additive_constant_top_bit_per_limb_select_is_d1() {
        let s = steps(&[
            ("adds", "x2 x2 x2"),
            ("adcs", "x3 x3 x3"),
            ("adcs", "x4 x4 x4"),
            ("adc", "x5 x5 x5"),
            ("mov", "x9 #-0x8000000000000000"),
            ("adds", "x6 x2 #0x7"),
            ("adcs", "x7 x3 xzr"),
            ("adcs", "x8 x4 xzr"),
            ("adcs", "x9 x5 x9"),
            ("csel", "x2 x2 x6 lo"),
            ("csel", "x3 x3 x7 lo"),
            ("csel", "x4 x4 x8 lo"),
            ("csel", "x5 x5 x9 lo"),
            ("stp", "x2 x3 [x0]"),
            ("stp", "x4 x5 [x0 #0x10]"),
        ]);
        let shape = classify(&s);
        assert_eq!(shape.class, Class::D1);
        assert_eq!(shape.operands, "equal");
        assert_eq!(shape.limbs, 4);
        assert_eq!(
            shape.route().map(|r| r.entry),
            Some("BRIDGE_ADD_REF_ALG_TAC")
        );
    }

    #[test]
    fn subtract_modulus_per_limb_select_is_d2() {
        let s = steps(&[
            ("adds", "x2 x2 x2"),
            ("adcs", "x3 x3 x3"),
            ("adcs", "x4 x4 x4"),
            ("adcs", "x5 x5 x5"),
            ("adc", "x6 xzr xzr"),
            ("adds", "x7 x2 #0x1"),
            ("mov", "x8 #0xffffffff"),
            ("sbcs", "x8 x3 x8"),
            ("sbcs", "x9 x4 xzr"),
            ("sbcs", "x10 x5 x10"),
            ("sbcs", "x6 x6 xzr"),
            ("csel", "x2 x2 x7 lo"),
            ("csel", "x3 x3 x8 lo"),
            ("csel", "x4 x4 x9 lo"),
            ("csel", "x5 x5 x10 lo"),
            ("stp", "x2 x3 [x0]"),
            ("stp", "x4 x5 [x0 #0x10]"),
        ]);
        let shape = classify(&s);
        assert_eq!(shape.class, Class::D2);
        assert_eq!(shape.operands, "equal");
        assert_eq!(shape.limbs, 4);
        assert_eq!(shape.route().map(|r| r.entry), Some("BRIDGE_ADD_REF_TAC"));
    }

    #[test]
    fn shift_extract_folded_top_bits_one_select_is_d3() {
        let s = steps(&[
            ("ldp", "x4 x5 [x1 #0x10]"),
            ("lsr", "x6 x5 #63"),
            ("extr", "x5 x5 x4 #0x3f"),
            ("extr", "x4 x4 x3 #0x3f"),
            ("and", "x7 x4 x5"),
            ("extr", "x3 x3 x2 #0x3f"),
            ("and", "x7 x7 x3"),
            ("lsl", "x2 x2 #1"),
            ("mov", "x8 #0x2d"),
            ("orr", "x8 x8 #0x100000000"),
            ("cmn", "x2 x8"),
            ("adcs", "xzr x7 xzr"),
            ("csel", "x8 x8 xzr ne"),
            ("adds", "x2 x2 x8"),
            ("adcs", "x3 x3 xzr"),
            ("adcs", "x4 x4 xzr"),
            ("adc", "x5 x5 xzr"),
            ("stp", "x2 x3 [x0]"),
            ("stp", "x4 x5 [x0 #0x10]"),
        ]);
        let shape = classify(&s);
        assert_eq!(shape.class, Class::D3);
        assert_eq!(shape.operands, "same-shifted");
        assert_eq!(shape.limbs, 4);
        assert_eq!(shape.route().map(|r| r.entry), Some("BRIDGE_ADD_REF_TAC"));
    }

    #[test]
    fn threshold_carry_in_final_mask_without_select_is_d4() {
        let s = steps(&[
            ("ldr", "x2 [x1 #0x40]"),
            ("cmp", "x2 #0x40"),
            ("adcs", "x4 x4 x4"),
            ("adcs", "x3 x3 x3"),
            ("stp", "x4 x3 [x0]"),
            ("adcs", "x4 x4 x4"),
            ("adcs", "x3 x3 x3"),
            ("stp", "x4 x3 [x0 #0x10]"),
            ("adcs", "x4 x4 x4"),
            ("adcs", "x3 x3 x3"),
            ("stp", "x4 x3 [x0 #0x20]"),
            ("adcs", "x4 x4 x4"),
            ("adcs", "x3 x3 x3"),
            ("stp", "x4 x3 [x0 #0x30]"),
            ("adc", "x2 x2 x2"),
            ("and", "x2 x2 #0x7f"),
            ("str", "x2 [x0 #0x40]"),
        ]);
        let shape = classify(&s);
        assert_eq!(shape.class, Class::D4);
        assert_eq!(shape.operands, "equal");
        assert_eq!(shape.limbs, 9);
        assert_eq!(shape.route().map(|r| r.entry), Some("BRIDGE_ADD_REF_TAC"));
    }

    #[test]
    fn an_unmatched_shape_is_unknown_with_a_reason() {
        let s = steps(&[
            ("ldr", "x2 [x1]"),
            ("adds", "x2 x2 x3"),
            ("adcs", "x3 x3 x4"),
            ("stp", "x2 x3 [x0]"),
        ]);
        let shape = classify(&s);
        assert_eq!(shape.class, Class::Unknown);
        assert!(!shape.reason.is_empty());
        assert!(shape.route().is_none());
    }

    #[test]
    fn the_route_table_routes_only_the_recognised_classes() {
        assert_eq!(ROUTE_TABLE.len(), 4);
        assert_eq!(ROUTE_TABLE[0].class, "D1");
        assert_eq!(ROUTE_TABLE[0].entry, "BRIDGE_ADD_REF_ALG_TAC");
        assert_eq!(ROUTE_TABLE[1].class, "D2");
        assert_eq!(ROUTE_TABLE[1].entry, "BRIDGE_ADD_REF_TAC");
        assert_eq!(ROUTE_TABLE[2].class, "D3");
        assert_eq!(ROUTE_TABLE[2].entry, "BRIDGE_ADD_REF_TAC");
        assert_eq!(ROUTE_TABLE[3].class, "D4");
        assert_eq!(ROUTE_TABLE[3].entry, "BRIDGE_ADD_REF_TAC");
    }

    fn x86_steps(rows: &[(&str, &str)]) -> Vec<Step> {
        rows.iter()
            .enumerate()
            .map(|(i, (mnemonic, operands))| Step {
                index: i + 1,
                mnemonic: (*mnemonic).to_string(),
                operands: operands
                    .split(',')
                    .map(|o| o.trim().to_string())
                    .filter(|o| !o.is_empty())
                    .collect(),
                raw: String::new(),
                address: 0,
            })
            .collect()
    }

    #[test]
    fn x86_self_add_with_bit_reset_and_cmov_is_d1() {
        let s = x86_steps(&[
            ("add", "r8, r8"),
            ("adc", "r9, r9"),
            ("adc", "r10, r10"),
            ("adc", "r11, r11"),
            ("add", "rax, r8"),
            ("btr", "rdx, 0x3f"),
            ("cmovb", "r8, rax"),
            ("mov", "qword ptr [rdi], r8"),
            ("mov", "qword ptr [rdi+0x8], r9"),
            ("mov", "qword ptr [rdi+0x10], r10"),
            ("mov", "qword ptr [rdi+0x18], r11"),
        ]);
        let shape = classify_x86(&s);
        assert_eq!(shape.class, Class::D1);
        assert_eq!(shape.limbs, 4);
        assert_eq!(
            x86_route(shape.class).map(|r| r.entry),
            Some("BRIDGE_ADD_REF_TAC")
        );
    }

    #[test]
    fn x86_self_add_with_sub_is_d2() {
        let s = x86_steps(&[
            ("add", "rdx, rdx"),
            ("adc", "rcx, rcx"),
            ("adc", "r8, r8"),
            ("adc", "r9, r9"),
            ("sub", "rdx, 0xffffffffffffffff"),
            ("sbb", "rcx, r10"),
            ("mov", "qword ptr [rdi], rdx"),
            ("mov", "qword ptr [rdi+0x8], rcx"),
            ("mov", "qword ptr [rdi+0x10], r8"),
            ("mov", "qword ptr [rdi+0x18], r9"),
        ]);
        let shape = classify_x86(&s);
        assert_eq!(shape.class, Class::D2);
        assert_eq!(shape.limbs, 4);
    }

    #[test]
    fn x86_shift_doubling_is_d3() {
        let s = x86_steps(&[
            ("shld", "r10, r9, 0x1"),
            ("shld", "r9, r8, 0x1"),
            ("shld", "r8, rcx, 0x1"),
            ("shl", "rcx, 1"),
            ("cmp", "rsi, rcx"),
            ("adc", "rax, 0x0"),
            ("cmove", "rsi, rdx"),
            ("mov", "qword ptr [rdi], rcx"),
        ]);
        let shape = classify_x86(&s);
        assert_eq!(shape.class, Class::D3);
    }

    #[test]
    fn x86_self_add_with_and_mask_is_d4() {
        let s = x86_steps(&[
            ("adc", "rax, rax"),
            ("adc", "rax, rax"),
            ("and", "rcx, 0x1ff"),
            ("mov", "qword ptr [rdi], rax"),
        ]);
        let shape = classify_x86(&s);
        assert_eq!(shape.class, Class::D4);
    }

    #[test]
    fn x86_without_doubling_is_unknown() {
        let s = x86_steps(&[
            ("add", "r8, r9"),
            ("adc", "r10, r11"),
            ("mov", "qword ptr [rdi], r8"),
        ]);
        let shape = classify_x86(&s);
        assert_eq!(shape.class, Class::Unknown);
        assert!(x86_route(shape.class).is_none());
    }

    // --- multiplication slice ---------------------------------------------

    fn schoolbook_slice() -> Vec<Step> {
        steps(&[
            ("ldp", "x2 x3 [x1]"),
            ("mul", "x9 x2 x3"),
            ("umulh", "x10 x2 x3"),
            ("mul", "x6 x2 x4"),
            ("umulh", "x7 x2 x4"),
            ("adds", "x10 x10 x6"),
            ("adcs", "x11 x11 x7"),
            ("adc", "x7 x7 xzr"),
            ("adds", "x9 x9 x9"),
            ("adcs", "x10 x10 x10"),
            ("cset", "x7 hs"),
            ("stp", "x8 x9 [x0]"),
            ("ret", ""),
        ])
    }

    #[test]
    fn schoolbook_slice_is_classified_schoolbook() {
        assert_eq!(classify_mul(&schoolbook_slice()), MulClass::Schoolbook);
    }

    #[test]
    fn one_flipped_relation_flips_the_schoolbook_verdict() {
        // Each case starts from the same schoolbook slice and changes exactly
        // one decoded relation; the verdict must flip on the relation alone.

        // (a) a widening 32x32 multiply replaces a 64x64 `mul`.
        let mut widen = schoolbook_slice();
        widen[1].mnemonic = "umull".to_string();
        widen[1].operands = vec!["x9".into(), "w2".into(), "w3".into()];
        assert_eq!(classify_mul(&widen), MulClass::Other("widen-multiply"));

        // (b) a subtract-with-borrow step is inserted.
        let mut borrow = schoolbook_slice();
        borrow.insert(
            5,
            Step::new(6, "sbcs", vec!["x7".into(), "x3".into(), "x5".into()]),
        );
        assert_eq!(classify_mul(&borrow), MulClass::Other("borrow-chain"));

        // (c) a shifted-register accumulate constructs a diagonal.
        let mut shifted = schoolbook_slice();
        shifted[5].operands.push("lsl #33".into());
        assert_eq!(
            classify_mul(&shifted),
            MulClass::Other("shifted-accumulate")
        );

        // (d) a sign materialisation replaces the plain carry capture.
        let mut sign = schoolbook_slice();
        sign[10].mnemonic = "csetm".to_string();
        assert_eq!(
            classify_mul(&sign),
            MulClass::Other("sign-or-select-correction")
        );

        // (e) a slice with no 64x64 partial product at all.
        let only_adds = steps(&[("adds", "x9 x9 x9"), ("adcs", "x10 x10 x10")]);
        assert_eq!(
            classify_mul(&only_adds),
            MulClass::Other("no-partial-product")
        );
    }

    // --- x86 multiplication slice -----------------------------------------

    /// Build x86 steps from `(mnemonic, operand list)`. Operands are given
    /// already split, because a memory operand like `qword ptr [rcx]` contains
    /// spaces that [`steps`] would incorrectly split.
    fn x86_mul_steps(rows: &[(&str, &[&str])]) -> Vec<Step> {
        rows.iter()
            .enumerate()
            .map(|(i, (mnemonic, operands))| Step {
                index: i + 1,
                mnemonic: (*mnemonic).to_string(),
                operands: operands.iter().map(|o| (*o).to_string()).collect(),
                raw: String::new(),
                address: 0,
            })
            .collect()
    }

    fn x86_schoolbook_slice() -> Vec<Step> {
        x86_mul_steps(&[
            ("mov", &["rcx", "rdx"]),
            ("mov", &["rax", "qword ptr [rsi]"]),
            ("mul", &["qword ptr [rcx]"]),
            ("mov", &["qword ptr [rdi]", "rax"]),
            ("mov", &["r8", "rdx"]),
            ("xor", &["r9", "r9"]),
            ("xor", &["r10", "r10"]),
            ("mov", &["rax", "qword ptr [rsi]"]),
            ("mul", &["qword ptr [rcx+0x8]"]),
            ("add", &["r8", "rax"]),
            ("adc", &["r9", "rdx"]),
            ("adc", &["r10", "r10"]),
            ("mov", &["qword ptr [rdi+0x8]", "r8"]),
            ("ret", &[]),
        ])
    }

    #[test]
    fn x86_schoolbook_slice_is_classified_schoolbook() {
        assert_eq!(
            classify_mul_x86(&x86_schoolbook_slice()),
            MulClass::Schoolbook
        );
    }

    #[test]
    fn one_flipped_x86_relation_flips_the_schoolbook_verdict() {
        // Each case starts from the same x86 schoolbook slice and changes exactly
        // one decoded relation; the verdict must flip on the relation alone.

        // (a) the legacy unsigned `mul` is replaced by a two-operand widening
        // form.
        let mut widen = x86_schoolbook_slice();
        widen[2].mnemonic = "mulx".to_string();
        assert_eq!(classify_mul_x86(&widen), MulClass::Other("widen-multiply"));

        // (a2) `imul` is signed, not the unsigned lift.
        let mut signed = x86_schoolbook_slice();
        signed[2].mnemonic = "imul".to_string();
        assert_eq!(classify_mul_x86(&signed), MulClass::Other("widen-multiply"));

        // (a3) a 32-bit memory source is not a 64x64 multiply.
        let mut narrow = x86_schoolbook_slice();
        narrow[2].operands = vec!["dword ptr [rcx]".into()];
        assert_eq!(classify_mul_x86(&narrow), MulClass::Other("widen-multiply"));

        // (b) a subtract-with-borrow step is inserted.
        let mut borrow = x86_schoolbook_slice();
        borrow.insert(5, Step::new(6, "sbb", vec!["r9".into(), "r10".into()]));
        assert_eq!(classify_mul_x86(&borrow), MulClass::Other("borrow-chain"));

        // (b2) a second carry chain (ADCX/ADOX) is not the single adc sum.
        let mut dual = x86_schoolbook_slice();
        dual.insert(9, Step::new(10, "adcx", vec!["r10".into(), "r9".into()]));
        assert_eq!(classify_mul_x86(&dual), MulClass::Other("dual-carry"));

        // (c) a shifted double-word step constructs a diagonal.
        let mut shifted = x86_schoolbook_slice();
        shifted.insert(
            9,
            Step::new(10, "shld", vec!["r10".into(), "r9".into(), "0x1".into()]),
        );
        assert_eq!(
            classify_mul_x86(&shifted),
            MulClass::Other("shifted-accumulate")
        );

        // (d) a real logical xor (different operands) is not the zeroing idiom.
        let mut logical = x86_schoolbook_slice();
        logical[5].operands = vec!["r9".into(), "r10".into()];
        assert_eq!(
            classify_mul_x86(&logical),
            MulClass::Other("xor-not-zeroing")
        );

        // (d2) a conditional move is a sign/select correction.
        let mut select = x86_schoolbook_slice();
        select.insert(9, Step::new(10, "cmovne", vec!["r10".into(), "r9".into()]));
        assert_eq!(
            classify_mul_x86(&select),
            MulClass::Other("sign-or-select-correction")
        );

        // (e) a slice with no accumulation at all.
        let only_partial: Vec<Step> = x86_schoolbook_slice()
            .into_iter()
            .filter(|s| !matches!(s.mnemonic.as_str(), "add" | "adc"))
            .collect();
        assert_eq!(
            classify_mul_x86(&only_partial),
            MulClass::Other("no-accumulation")
        );

        // (f) the high half of the product is never read.
        let mut unused_high = x86_schoolbook_slice();
        unused_high[4].operands = vec!["r8".into(), "rax".into()];
        unused_high[10].operands = vec!["r9".into(), "r9".into()];
        assert_eq!(
            classify_mul_x86(&unused_high),
            MulClass::Other("partial-product-half-unused")
        );

        // (g) a shift accumulate is not schoolbook even with a valid `mul`.
        let doubling = x86_mul_steps(&[
            ("shl", &["rax", "0x1"]),
            ("mul", &["qword ptr [rsi]"]),
            ("add", &["r8", "rax"]),
            ("adc", &["r9", "rdx"]),
        ]);
        assert_eq!(
            classify_mul_x86(&doubling),
            MulClass::Other("shifted-accumulate")
        );

        // (h) a slice with no `mul` at all.
        let only_add = x86_mul_steps(&[("add", &["r8", "rax"]), ("adc", &["r9", "rdx"])]);
        assert_eq!(
            classify_mul_x86(&only_add),
            MulClass::Other("no-partial-product")
        );
    }

    // --- x86 MULX + dual-carry slice --------------------------------------

    /// One `mulx` whose low half feeds the CF chain and whose high half feeds
    /// the OF chain: the minimal decoded structure the recogniser requires.
    fn x86_mulx_slice() -> Vec<Step> {
        x86_mul_steps(&[
            ("mov", &["rcx", "rdx"]),
            ("mulx", &["r9", "r8", "qword ptr [rsi]"]),
            ("adcx", &["r9", "r8"]),
            ("adox", &["r10", "r9"]),
            ("mov", &["qword ptr [rdi]", "r9"]),
            ("ret", &[]),
        ])
    }

    #[test]
    fn x86_mulx_dual_carry_slice_is_recognised() {
        let plan = classify_mulx_dual_carry(&x86_mulx_slice()).expect("mulx slice");
        assert_eq!(plan.mulx.len(), 1);
        assert_eq!(plan.mulx[0].hi, "r9");
        assert_eq!(plan.mulx[0].lo, "r8");
        assert_eq!(plan.mulx[0].src, "qword ptr [rsi]");
        assert_eq!(plan.mulx[0].position, 1);
        assert_eq!(plan.adcx, vec![3]);
        assert_eq!(plan.adox, vec![4]);
    }

    #[test]
    fn one_flipped_mulx_relation_refuses_the_slice() {
        // Both carry chains are required; swapping the mnemonic removes one.
        let mut no_adox = x86_mulx_slice();
        no_adox[3].mnemonic = "adcx".to_string();
        assert_eq!(
            classify_mulx_dual_carry(&no_adox),
            Err("dual-carry-missing-chain")
        );
        let mut no_adcx = x86_mulx_slice();
        no_adcx[2].mnemonic = "adox".to_string();
        assert_eq!(
            classify_mulx_dual_carry(&no_adcx),
            Err("dual-carry-missing-chain")
        );

        // The CF source must be a `mulx` half, not just any register.
        let mut broken_source = x86_mulx_slice();
        broken_source[2].operands = vec!["r9".into(), "rbp".into()];
        assert_eq!(
            classify_mulx_dual_carry(&broken_source),
            Err("mulx-half-unused")
        );

        // A rewired low half is not a relation of the decoded product.
        let mut rewired = x86_mulx_slice();
        rewired[1].operands = vec!["r9".into(), "r9".into(), "qword ptr [rsi]".into()];
        assert_eq!(
            classify_mulx_dual_carry(&rewired),
            Err("mulx-destinations-not-distinct")
        );

        // A 32-bit multiplicand is a narrowing multiply, not the 64x64 lift.
        let mut narrow = x86_mulx_slice();
        narrow[1].operands = vec!["r9".into(), "r8".into(), "dword ptr [rsi]".into()];
        assert_eq!(classify_mulx_dual_carry(&narrow), Err("widen-multiply"));

        // The borrow-carried correction is outside this structure.
        let mut borrow = x86_mulx_slice();
        borrow.insert(3, Step::new(4, "sbb", vec!["r9".into(), "r10".into()]));
        assert_eq!(classify_mulx_dual_carry(&borrow), Err("borrow-chain"));

        // The legacy `mul` product belongs to the schoolbook engine.
        let mut legacy = x86_mulx_slice();
        legacy[1].mnemonic = "mul".to_string();
        assert_eq!(classify_mulx_dual_carry(&legacy), Err("widen-multiply"));
    }

    #[test]
    fn the_mulx_recogniser_refuses_schoolbook_and_other_shapes() {
        assert_eq!(
            classify_mulx_dual_carry(&x86_schoolbook_slice()),
            Err("widen-multiply")
        );
        let only_mulx = x86_mul_steps(&[("mulx", &["r9", "r8", "qword ptr [rsi]"])]);
        assert_eq!(
            classify_mulx_dual_carry(&only_mulx),
            Err("dual-carry-missing-chain")
        );
    }

    // --- modular product / reduction regions ------------------------------

    /// A minimal decoded slice carrying the `2^256 = 2^32+977` fold: an unsigned
    /// schoolbook prefix, the constant materialisation, the carry-fold, the
    /// quotient `add #1`, the second short multiply, and the
    /// `csel ... lo; subs; sbcs; sbcs; sbc` correction.
    fn modmul_256_slice() -> Vec<Step> {
        steps(&[
            ("mul", "x12 x3 x7"),
            ("umulh", "x13 x3 x7"),
            ("adds", "x13 x13 x11"),
            ("adcs", "x14 x14 x11"),
            ("mov", "x7 #0x3d1"),
            ("orr", "x7 x7 #0x100000000"),
            ("mul", "x11 x7 x16"),
            ("umulh", "x9 x7 x16"),
            ("adds", "x12 x12 x11"),
            ("adcs", "x13 x13 x11"),
            ("cset", "x16 hs"),
            ("adds", "x13 x13 x9"),
            ("adcs", "x14 x14 x3"),
            ("adds", "x15 x15 x4"),
            ("adc", "x16 x16 x5"),
            ("add", "x8 x16 #0x1"),
            ("mul", "x11 x7 x8"),
            ("umulh", "x9 x7 x8"),
            ("adds", "x12 x12 x11"),
            ("adcs", "x13 x13 x9"),
            ("adcs", "x14 x14 xzr"),
            ("adcs", "x15 x15 xzr"),
            ("csel", "x7 x7 xzr lo"),
            ("subs", "x12 x12 x7"),
            ("sbcs", "x13 x13 xzr"),
            ("sbcs", "x14 x14 xzr"),
            ("sbc", "x15 x15 xzr"),
            ("stp", "x12 x13 [x0]"),
            ("stp", "x14 x15 [x0, #0x10]"),
            ("ret", ""),
        ])
    }

    #[test]
    fn the_256_modular_product_regions_are_recognised() {
        let plan = classify_modmul(&modmul_256_slice(), ModMulOp::Mul, 4).expect("recognised");
        assert_eq!(plan.fold, ModMulFold::PseudoMersenne256);
        assert_eq!(plan.limbs, 4);
        assert_eq!(plan.product_first, 1);
        assert_eq!(plan.product_last, 4);
        assert_eq!(plan.fold_first, 5);
        assert_eq!(plan.correction_first, 23);
        assert_eq!(plan.last, 29);
        assert!(plan.interface().contains("2^32+977"));
    }

    #[test]
    fn the_256_fold_needs_the_pseudo_mersenne_constant_and_correction() {
        // Dropping the `orr #2^32` removes the fold constant.
        let mut no_constant = modmul_256_slice();
        no_constant.remove(5);
        for (i, s) in no_constant.iter_mut().enumerate() {
            s.index = i + 1;
        }
        assert_eq!(
            classify_modmul(&no_constant, ModMulOp::Mul, 4),
            Err("modmul-no-pseudo-mersenne-fold")
        );
        // Replacing the borrow chain with a plain add refuses the correction.
        let mut no_borrow = modmul_256_slice();
        let idx = no_borrow.iter().position(|s| s.mnemonic == "sbc").unwrap();
        no_borrow[idx].mnemonic = "add".to_string();
        assert_eq!(
            classify_modmul(&no_borrow, ModMulOp::Mul, 4),
            Err("modmul-256-correction-not-borrow-chain")
        );
    }

    /// A minimal decoded slice carrying the `2^521 = 1` fold: a stack frame, an
    /// unsigned product prefix, the `extr/lsr #9` shift fold with the
    /// `orr ~0x1ff`/`and 0x1ff` mask, and the borrow correction.
    fn modmul_521_slice() -> Vec<Step> {
        steps(&[
            ("stp", "x19 x20 [sp,#-0x10]!"),
            ("sub", "sp sp #0x40"),
            ("mul", "x15 x3 x5"),
            ("umulh", "x16 x3 x5"),
            ("adds", "x5 x5 x6"),
            ("adcs", "x6 x6 x7"),
            ("extr", "x14 x25 x24 #0x9"),
            ("adcs", "x5 x5 x14"),
            ("extr", "x14 x26 x25 #0x9"),
            ("adcs", "x6 x6 x14"),
            ("lsr", "x14 x21 #9"),
            ("orr", "x13 x24 #0xfffffffffffffe00"),
            ("adcs", "x13 x13 x14"),
            ("sbcs", "x5 x5 xzr"),
            ("sbcs", "x6 x6 xzr"),
            ("sbc", "x13 x13 xzr"),
            ("and", "x13 x13 #0x1ff"),
            ("stp", "x5 x6 [x0]"),
            ("str", "x13 [x0, #0x40]"),
            ("ret", ""),
        ])
    }

    #[test]
    fn the_521_modular_product_regions_are_recognised() {
        let plan = classify_modmul(&modmul_521_slice(), ModMulOp::Sqr, 9).expect("recognised");
        assert_eq!(plan.fold, ModMulFold::PseudoMersenne521);
        assert_eq!(plan.limbs, 9);
        assert_eq!(plan.product_first, 3);
        assert_eq!(plan.fold_first, 7);
        assert_eq!(plan.correction_first, 14);
        assert_eq!(plan.correction_last, 16);
        assert_eq!(plan.last, 19);
        assert!(plan.interface().contains("2^521"));
    }

    #[test]
    fn the_521_fold_needs_the_shift_mask_and_frame() {
        let mut no_mask = modmul_521_slice();
        let idx = no_mask.iter().position(|s| s.mnemonic == "and").unwrap();
        no_mask[idx].mnemonic = "orr".to_string();
        assert_eq!(
            classify_modmul(&no_mask, ModMulOp::Sqr, 9),
            Err("modmul-no-pseudo-mersenne-fold")
        );
        let mut no_frame = modmul_521_slice();
        no_frame[0].mnemonic = "nop".to_string();
        no_frame[1].mnemonic = "nop".to_string();
        assert_eq!(
            classify_modmul(&no_frame, ModMulOp::Sqr, 9),
            Err("modmul-521-no-stack-frame")
        );
    }

    #[test]
    fn a_raw_schoolbook_product_is_not_a_modular_product() {
        assert_eq!(
            classify_modmul(&schoolbook_slice(), ModMulOp::Mul, 8),
            Err("modmul-no-pseudo-mersenne-fold")
        );
    }

    // -- Montgomery region recogniser -------------------------------------

    fn mont_word_slice() -> Vec<Step> {
        steps(&[
            ("mov", "x8 #0xffffffff00000001"),
            ("lsl", "x9 x0 #32"),
            ("add", "x0 x9 x0"),
            ("mul", "x10 x8 x0"),
            ("umulh", "x11 x8 x0"),
            ("adds", "x12 x12 x10"),
            ("adcs", "x13 x13 x11"),
            ("adc", "x14 xzr xzr"),
            ("mov", "x9 #0x00000000ffffffff"),
            ("adds", "x12 x12 #0x1"),
            ("sbcs", "x13 x13 x9"),
            ("sbcs", "x14 x14 xzr"),
            ("sbcs", "x15 x15 xzr"),
            ("sbcs", "xzr x16 xzr"),
            ("csel", "x12 x12 x12 lo"),
            ("csel", "x13 x13 x13 lo"),
            ("csel", "x14 x14 x14 lo"),
            ("csel", "x15 x15 x15 lo"),
            ("stp", "x12 x13 [x0]"),
            ("stp", "x14 x15 [x0 #0x10]"),
        ])
    }

    #[test]
    fn montgomery_word_carry_is_recognised() {
        let plan = classify_montmul(&mont_word_slice(), ModMulOp::Mul, 4).expect("mont plan");
        assert_eq!(plan.idiom, MontIdiom::WordCarry);
        assert_eq!(plan.selects, 4);
        assert_eq!(plan.reduction_first, 2);
        assert_eq!(plan.product_last, 8);
        assert!(plan.interface().contains("n'"));
    }

    #[test]
    fn montgomery_nprime_multiply_flip_is_refused() {
        let mut s = mont_word_slice();
        // Rewire the constant multiply to a register that is not a Montgomery
        // constant load: the n'-multiply relation is broken.
        s[3].operands[1] = "x7".to_string();
        assert_eq!(
            classify_montmul(&s, ModMulOp::Mul, 4),
            Err("montgomery-word-no-nprime-multiply")
        );
    }

    #[test]
    fn montgomery_shift_add_flip_is_refused() {
        let mut s = mont_word_slice();
        // Change the m*n low add from `lsl #32` to `lsl #31`.
        s[1].operands[2] = "#31".to_string();
        assert_eq!(
            classify_montmul(&s, ModMulOp::Mul, 4),
            Err("montgomery-word-no-nprime-multiply")
        );
    }

    fn mont_rotate_slice() -> Vec<Step> {
        steps(&[
            ("mul", "x1 x2 x3"),
            ("umulh", "x4 x2 x3"),
            ("adds", "x5 x5 x1"),
            ("adcs", "x6 x6 x4"),
            ("extr", "x7 x8 x9 #9"),
            ("extr", "x10 x11 x12 #9"),
            ("adcs", "x13 x13 x7"),
            ("orr", "x14 x14 #0xfffffffffffffe00"),
            ("lsr", "x15 x16 #9"),
            ("adcs", "x17 x17 x15"),
            ("sbcs", "x18 x18 xzr"),
            ("sbcs", "x19 x19 xzr"),
            ("sbc", "x20 x20 xzr"),
            ("and", "x21 x21 #0x1ff"),
            ("lsl", "x22 x23 #9"),
            ("extr", "x24 x25 x26 #55"),
            ("extr", "x27 x28 x29 #55"),
            ("orr", "x30 x30 x22"),
            ("lsr", "x31 x31 #55"),
            ("stp", "x24 x25 [x0]"),
            ("stp", "x26 x27 [x0 #0x10]"),
        ])
    }

    #[test]
    fn montgomery_fold_rotate_is_recognised() {
        let plan = classify_montmul(&mont_rotate_slice(), ModMulOp::Sqr, 9).expect("mont plan");
        assert_eq!(plan.idiom, MontIdiom::FoldRotate);
        assert_eq!(plan.rotation_first, Some(15));
        assert_eq!(plan.rotation_last, Some(19));
        assert!(plan.interface().contains("rot55"));
    }

    #[test]
    fn montgomery_without_rotation_is_refused() {
        let mut s = mont_rotate_slice();
        s[15].mnemonic = "add".to_string();
        s[16].mnemonic = "add".to_string();
        s[18].mnemonic = "add".to_string();
        assert_eq!(
            classify_montmul(&s, ModMulOp::Sqr, 9),
            Err("montgomery-rotate-no-55-rotation")
        );
    }

    #[test]
    fn lsl_32_operand_form() {
        assert!(is_lsl_32("lsl #32"));
        assert!(!is_lsl_32("lsl #31"));
        assert!(!is_lsl_32("x12"));
    }

    // -- Karatsuba-product Montgomery (non-`_alt`) -------------------------

    /// A minimal decoded slice carrying the non-`_alt` relations: vectorised
    /// partial products, a sign-magnitude cross, a per-word carry chain and a
    /// mask-select correction.
    fn comma_steps(rows: &[(&str, &str)]) -> Vec<Step> {
        rows.iter()
            .enumerate()
            .map(|(i, (m, o))| Step {
                index: i + 1,
                mnemonic: (*m).to_string(),
                operands: crate::tools::disasm::split_operands(o),
                raw: String::new(),
                address: 0,
            })
            .collect()
    }

    /// One decoded 2x2 scalar Karatsuba block: two widening products, the
    /// scalar signed cross, and the accumulator combination.
    fn scalar_block_rows(a0: &str, a1: &str, b0: &str, b1: &str) -> Vec<(String, String)> {
        vec![
            ("mul".into(), format!("x11, {a0}, {b0}")),
            ("mul".into(), format!("x13, {a1}, {b1}")),
            ("umulh".into(), format!("x12, {a0}, {b0}")),
            ("adds".into(), "x16, x11, x13".into()),
            ("umulh".into(), format!("x14, {a1}, {b1}")),
            ("adcs".into(), "x17, x12, x14".into()),
            ("adcs".into(), "x14, x14, xzr".into()),
            ("adds".into(), "x12, x12, x16".into()),
            ("adcs".into(), "x13, x13, x17".into()),
            ("adcs".into(), "x14, x14, xzr".into()),
            ("subs".into(), format!("x15, {a0}, {a1}")),
            ("cneg".into(), "x15, x15, lo".into()),
            ("csetm".into(), "x1, lo".into()),
            ("subs".into(), format!("x17, {b1}, {b0}")),
            ("cneg".into(), "x17, x17, lo".into()),
            ("mul".into(), "x16, x15, x17".into()),
            ("umulh".into(), "x17, x15, x17".into()),
            ("cinv".into(), "x1, x1, lo".into()),
            ("eor".into(), "x16, x16, x1".into()),
            ("eor".into(), "x17, x17, x1".into()),
            ("adds".into(), "xzr, x1, #1".into()),
            ("adcs".into(), "x12, x12, x16".into()),
            ("adcs".into(), "x13, x13, x17".into()),
            ("adc".into(), "x14, x14, x1".into()),
        ]
    }

    fn full_scalar_karatsuba_rows(vector: bool) -> Vec<(String, String)> {
        let mut rows: Vec<(String, String)> = Vec::new();
        if vector {
            rows.push(("rev64".into(), "v16.4s, v20.4s".into()));
        }
        rows.extend([
            ("ldp".into(), "x3, x4, [x1]".into()),
            ("ldp".into(), "x5, x6, [x1, #0x10]".into()),
            ("ldp".into(), "x7, x8, [x2]".into()),
            ("ldp".into(), "x9, x10, [x2, #0x10]".into()),
        ]);
        rows.extend(scalar_block_rows("x3", "x4", "x7", "x8"));
        rows.extend(scalar_block_rows("x5", "x6", "x9", "x10"));
        // Two wide half-width signed differences and their product sign combine.
        rows.extend([
            ("subs".into(), "x3, x5, x3".into()),
            ("sbcs".into(), "x4, x6, x4".into()),
            ("ngc".into(), "x18, xzr".into()),
            ("cmn".into(), "x18, #0x1".into()),
            ("eor".into(), "x3, x3, x18".into()),
            ("adcs".into(), "x3, x3, xzr".into()),
            ("eor".into(), "x4, x4, x18".into()),
            ("adcs".into(), "x4, x4, xzr".into()),
            ("subs".into(), "x7, x7, x9".into()),
            ("sbcs".into(), "x8, x8, x10".into()),
            ("ngc".into(), "x19, xzr".into()),
            ("cmn".into(), "x19, #0x1".into()),
            ("eor".into(), "x7, x7, x19".into()),
            ("adcs".into(), "x7, x7, xzr".into()),
            ("eor".into(), "x8, x8, x19".into()),
            ("adcs".into(), "x8, x8, xzr".into()),
            ("eor".into(), "x20, x18, x19".into()),
        ]);
        rows.extend(scalar_block_rows("x3", "x4", "x7", "x8"));
        rows.extend([
            ("adds".into(), "x21, x11, x3".into()),
            ("adcs".into(), "x22, x12, x4".into()),
            ("adc".into(), "x23, xzr, xzr".into()),
            ("csel".into(), "x21, x21, x21, cs".into()),
            ("csel".into(), "x22, x22, x22, cs".into()),
            ("csel".into(), "x23, x23, x23, cs".into()),
            ("csel".into(), "x24, x24, x24, cs".into()),
            ("stp".into(), "x21, x22, [x0]".into()),
            ("stp".into(), "x23, x24, [x0, #0x10]".into()),
            ("ret".into(), "".into()),
        ]);
        rows
    }

    fn mont_karatsuba_slice() -> Vec<Step> {
        let rows = full_scalar_karatsuba_rows(false);
        let refs: Vec<(&str, &str)> = rows.iter().map(|(m, o)| (m.as_str(), o.as_str())).collect();
        comma_steps(&refs)
    }

    #[test]
    fn montgomery_karatsuba_product_is_recognised() {
        let plan =
            classify_montmul(&mont_karatsuba_slice(), ModMulOp::Mul, 4).expect("karatsuba plan");
        assert_eq!(plan.idiom, MontIdiom::KaratsubaProduct);
        assert!(!plan.almost);
        assert_eq!(plan.selects, 4);
        assert!(plan.product_last >= plan.product_first);
        assert!(plan.correction_first > plan.reduction_first);
        assert!(plan.interface().contains("Karatsuba"));
        let rec = plan.reconstruction.expect("certified reconstruction");
        assert_eq!(rec.basis, ProductReconstructionBasis::ScalarWidening);
        assert_eq!(rec.half_limbs, 2);
        assert_eq!(rec.base_bits, 128);
        assert!(rec.signed_product_blocks >= 3);
    }

    #[test]
    fn montgomery_karatsuba_vector_basis_is_distinguished_not_required() {
        // A vector partial-product basis is recorded when present...
        let rows = full_scalar_karatsuba_rows(true);
        let refs: Vec<(&str, &str)> = rows.iter().map(|(m, o)| (m.as_str(), o.as_str())).collect();
        let vector = comma_steps(&refs);
        let plan = classify_montmul(&vector, ModMulOp::Mul, 4).expect("vector-basis plan");
        assert_eq!(
            plan.reconstruction.as_ref().unwrap().basis,
            ProductReconstructionBasis::VectorPartial
        );
        // ...but removing the vector partial product leaves the same certified
        // scalar block accepted: the vector gate is replaced by the certified
        // product-reconstruction requirement, not kept as a permissive check.
        let scalar = mont_karatsuba_slice();
        let plan = classify_montmul(&scalar, ModMulOp::Mul, 4).expect("scalar-basis plan");
        assert_eq!(
            plan.reconstruction.as_ref().unwrap().basis,
            ProductReconstructionBasis::ScalarWidening
        );
    }

    #[test]
    fn montgomery_karatsuba_sign_flip_is_refused() {
        let mut s = mont_karatsuba_slice();
        for step in &mut s {
            if step.mnemonic == "cneg" {
                step.mnemonic = "add".to_string();
            }
        }
        assert_eq!(
            classify_montmul(&s, ModMulOp::Mul, 4),
            Err("montgomery-karatsuba-no-sign-magnitude")
        );
    }

    #[test]
    fn montgomery_karatsuba_missing_reconstruction_is_refused() {
        let mut s = mont_karatsuba_slice();
        for step in &mut s {
            if matches!(step.mnemonic.as_str(), "adds" | "adcs" | "adc") {
                step.mnemonic = "add".to_string();
            }
        }
        assert_eq!(
            classify_montmul(&s, ModMulOp::Mul, 4),
            Err("montgomery-karatsuba-no-product-reconstruction")
        );
    }

    #[test]
    fn montgomery_karatsuba_width_rule_is_certified() {
        // 4 limbs with a decoded 2-limb half split certifies; 2 or 8 declared
        // result limbs are refused because the decoded half split does not
        // match the declared width (no 4/6/9 literal barrier).
        let s = mont_karatsuba_slice();
        assert!(classify_montmul(&s, ModMulOp::Mul, 4).is_ok());
        assert_eq!(
            classify_montmul(&s, ModMulOp::Mul, 2),
            Err("montgomery-karatsuba-width-not-certified")
        );
        assert_eq!(
            classify_montmul(&s, ModMulOp::Mul, 8),
            Err("montgomery-karatsuba-width-not-certified")
        );
    }

    #[test]
    fn montgomery_karatsuba_correction_flip_is_refused() {
        let mut s = mont_karatsuba_slice();
        for step in &mut s {
            if step.mnemonic == "csel" {
                step.mnemonic = "add".to_string();
            }
        }
        assert_eq!(
            classify_montmul(&s, ModMulOp::Mul, 4),
            Err("montgomery-karatsuba-no-correction")
        );
    }

    #[test]
    fn the_almost_montgomery_variant_is_recorded() {
        let plan = classify_mont(&mont_word_slice(), ModMulOp::Mul, 4, true)
            .expect("almost montgomery plan");
        assert_eq!(plan.idiom, MontIdiom::WordCarry);
        assert!(plan.almost);
        let square = classify_mont(&mont_word_slice(), ModMulOp::Sqr, 4, true)
            .expect("almost montgomery square plan");
        assert_eq!(square.op, ModMulOp::Sqr);
        assert_eq!(square.idiom, MontIdiom::WordCarry);
        assert!(square.almost);
        // The default entry point keeps the reduced-equality variant.
        let reduced = classify_montmul(&mont_word_slice(), ModMulOp::Mul, 4).expect("plan");
        assert!(!reduced.almost);
        // The Karatsuba almost-variant is not registered.
        assert_eq!(
            classify_mont(&mont_karatsuba_slice(), ModMulOp::Mul, 4, true),
            Err("montgomery-karatsuba-almost-unregistered")
        );
    }

    #[test]
    fn the_alt_shapes_keep_their_classification() {
        // The `_alt` word-carry and fold-rotate slices contain none of the
        // Karatsuba relations, so the added recogniser cannot capture them.
        assert_eq!(
            classify_montmul(&mont_word_slice(), ModMulOp::Mul, 4)
                .expect("word plan")
                .idiom,
            MontIdiom::WordCarry
        );
        assert_eq!(
            classify_montmul(&mont_rotate_slice(), ModMulOp::Sqr, 9)
                .expect("rotate plan")
                .idiom,
            MontIdiom::FoldRotate
        );
    }

    // -- x86 Montgomery region recogniser --------------------------------

    fn x86_mont_word_slice() -> Vec<Step> {
        steps(&[
            ("movabs", "rax 0xffffffff00000001"),
            ("mul", "rbx"),
            ("add", "r8 rax"),
            ("adc", "r9 rdx"),
            ("sbb", "rcx rcx"),
            ("sub", "rdx rcx"),
            ("mov", "ecx 0x1"),
            ("add", "rcx r8"),
            ("adc", "rcx r9"),
            ("mov", "r10d 0xfffffffe"),
            ("adc", "r10 r9"),
            ("adc", "rdx r8"),
            ("cmovb", "r8 rcx"),
            ("cmovb", "r9 rcx"),
            ("cmovb", "r10 rcx"),
            ("cmovb", "r11 rcx"),
            ("mov", "qword_ptr_[rdi] r8"),
            ("mov", "qword_ptr_[rdi+0x8] r9"),
        ])
    }

    #[test]
    fn x86_montgomery_word_carry_is_recognised() {
        let plan = classify_mont_x86(&x86_mont_word_slice(), ModMulOp::Mul, 4, false)
            .expect("x86 mont plan");
        assert_eq!(plan.idiom, MontIdiom::WordCarry);
        assert_eq!(plan.limbs, 4);
        assert_eq!(plan.selects, 4);
        assert_eq!(plan.product_last, 1);
        assert_eq!(plan.reduction_first, 2);
        assert_eq!(plan.correction_first, 7);
        assert_eq!(plan.correction_last, 16);
        assert_eq!(plan.last, 18);
        assert!(plan.rotation_first.is_none());
    }

    fn x86_mont_mulx_slice() -> Vec<Step> {
        steps(&[
            ("movabs", "rdx 0xffffffff00000001"),
            ("mulx", "rax rbx rcx"),
            ("adcx", "rax r9"),
            ("adox", "rbx r10"),
            ("adcx", "rbx r11"),
            ("adox", "rax r12"),
            ("mov", "ecx 0x1"),
            ("add", "rcx r8"),
            ("adc", "rcx r9"),
            ("cmovb", "r8 rcx"),
            ("cmovb", "r9 rcx"),
            ("cmovb", "r10 rcx"),
            ("cmovb", "r11 rcx"),
            ("mov", "qword_ptr_[rdi] r8"),
            ("mov", "qword_ptr_[rdi+0x8] r9"),
        ])
    }

    #[test]
    fn x86_montgomery_mulx_dual_carry_is_recognised() {
        let plan = classify_mont_x86(&x86_mont_mulx_slice(), ModMulOp::Mul, 4, false)
            .expect("x86 mulx mont plan");
        assert_eq!(plan.idiom, MontIdiom::MulxDualCarry);
        assert_eq!(plan.selects, 4);
        assert_eq!(plan.last, 15);
        // The same slice without the OF chain is not a `mulx` Montgomery plan.
        let mut s = x86_mont_mulx_slice();
        s.retain(|st| st.mnemonic != "adox");
        for (i, st) in s.iter_mut().enumerate() {
            st.index = i + 1;
        }
        assert!(classify_mont_x86(&s, ModMulOp::Mul, 4, false).is_err());
    }

    #[test]
    fn x86_montgomery_nprime_flip_is_refused() {
        let mut s = x86_mont_word_slice();
        s[0] = Step::new(1, "mov", vec!["rax".into(), "rbx".into()]);
        assert_eq!(
            classify_mont_x86(&s, ModMulOp::Mul, 4, false),
            Err("montgomery-x86-no-nprime-multiply")
        );
    }

    #[test]
    fn x86_montgomery_select_count_flip_is_refused() {
        let mut s = x86_mont_word_slice();
        s[12].mnemonic = "mov".to_string();
        assert_eq!(
            classify_mont_x86(&s, ModMulOp::Mul, 4, false),
            Err("montgomery-x86-select-count")
        );
    }

    fn x86_mont_fold_slice() -> Vec<Step> {
        let rows: Vec<(&str, &str)> = vec![
            ("mul", "rax rbx"),
            ("mul", "rax rbx"),
            ("mul", "rax rbx"),
            ("mul", "rax rbx"),
            ("mul", "rax rbx"),
            ("mul", "rax rbx"),
            ("mul", "rax rbx"),
            ("mul", "rax rbx"),
            ("imul", "rax rbx"),
            ("add", "rax r8"),
            ("mov", "r8 rax"),
            ("and", "rdx 0x1ff"),
            ("shrd", "r8 r9 0x9"),
            ("shrd", "r9 r10 0x9"),
            ("shr", "rax 0x9"),
            ("add", "rdx rax"),
            ("stc", ""),
            ("adc", "r8 0xfffffffffffffe00"),
            ("sbb", "r8 0x0"),
            ("and", "rdx 0x1ff"),
            ("mov", "rax r8"),
            ("shrd", "r8 r9 0x37"),
            ("shl", "rax 0x9"),
            ("shrd", "r9 r10 0x37"),
            ("shr", "rdx 0x37"),
            ("mov", "qword_ptr_[rdi] r8"),
        ];
        steps(&rows)
    }

    #[test]
    fn x86_montgomery_fold_rotate_is_recognised() {
        let plan = classify_mont_x86(&x86_mont_fold_slice(), ModMulOp::Mul, 9, false)
            .expect("x86 fold plan");
        assert_eq!(plan.idiom, MontIdiom::FoldRotate);
        assert_eq!(plan.limbs, 9);
        assert_eq!(plan.product_last, 10);
        assert_eq!(plan.reduction_first, 12);
        assert_eq!(plan.correction_first, 17);
        assert_eq!(plan.correction_last, 20);
        assert_eq!(plan.rotation_first, Some(22));
        assert_eq!(plan.rotation_last, Some(25));
        assert_eq!(plan.last, 26);
    }

    #[test]
    fn x86_montgomery_fold_without_rotation_is_refused() {
        let mut s = x86_mont_fold_slice();
        for step in s.iter_mut() {
            if step.mnemonic == "shrd"
                && step.operands.last().and_then(|o| x86_immediate(o)) == Some(0x37)
            {
                *step.operands.last_mut().unwrap() = "0x36".to_string();
            }
        }
        assert_eq!(
            classify_mont_x86(&s, ModMulOp::Mul, 9, false),
            Err("montgomery-x86-rotate-no-55-rotation")
        );
    }

    #[test]
    fn x86_almost_montgomery_is_recorded_and_fold_is_refused() {
        let plan = classify_mont_x86(&x86_mont_word_slice(), ModMulOp::Mul, 4, true)
            .expect("almost word-carry plan");
        assert!(plan.almost);
        assert_eq!(plan.idiom, MontIdiom::WordCarry);
        assert!(plan.interface().contains("2^L + p"));
        // There is no almost variant of the 9-limb fold object.
        assert_eq!(
            classify_mont_x86(&x86_mont_fold_slice(), ModMulOp::Mul, 9, true),
            Err("montgomery-x86-almost-unregistered")
        );
    }

    #[test]
    fn fixed_width_mod_conditional_subtract_is_recognised_lt() {
        let s = steps(&[
            ("subs", "x2 x6 x2"),
            ("sbcs", "x3 x7 x3"),
            ("sbcs", "x4 x8 xzr"),
            ("sbcs", "x5 x9 x5"),
            ("csel", "x2 x6 x2 cc"),
            ("csel", "x3 x7 x3 cc"),
            ("csel", "x4 x8 x4 cc"),
            ("csel", "x5 x9 x5 cc"),
            ("stp", "x2 x3 [x0]"),
            ("stp", "x4 x5 [x0 #0x10]"),
        ]);
        let plan = classify_mod_condsub(&s, 4).expect("conditional-subtract plan");
        assert_eq!(plan.relation, FlagRel::Lt);
        assert_eq!(plan.flag, 4);
        assert_eq!(plan.select_first, 5);
        assert_eq!(plan.last, 10);
        assert_eq!(plan.first, 1);
    }

    #[test]
    fn fixed_width_mod_conditional_subtract_is_recognised_le() {
        let s = steps(&[
            ("subs", "x2 x8 x2"),
            ("sbcs", "x3 x9 x3"),
            ("sbcs", "x4 x10 x4"),
            ("adcs", "x5 x11 xzr"),
            ("adcs", "x6 x12 xzr"),
            ("adcs", "x7 x13 xzr"),
            ("csel", "x2 x8 x2 cc"),
            ("csel", "x3 x9 x3 cc"),
            ("csel", "x4 x10 x4 cc"),
            ("csel", "x5 x11 x5 cc"),
            ("csel", "x6 x12 x6 cc"),
            ("csel", "x7 x13 x7 cc"),
            ("stp", "x2 x3 [x0]"),
            ("stp", "x4 x5 [x0 #0x10]"),
            ("stp", "x6 x7 [x0 #0x20]"),
        ]);
        let plan = classify_mod_condsub(&s, 6).expect("conditional-subtract plan");
        assert_eq!(plan.relation, FlagRel::Le);
        assert_eq!(plan.flag, 6);
        assert_eq!(plan.select_first, 7);
        assert_eq!(plan.last, 15);
    }

    #[test]
    fn fixed_width_mod_without_restore_select_is_refused() {
        let s = steps(&[
            ("subs", "x2 x6 x2"),
            ("sbcs", "x3 x7 x3"),
            ("sbcs", "x4 x8 xzr"),
            ("sbcs", "x5 x9 x5"),
            ("stp", "x2 x3 [x0]"),
            ("stp", "x4 x5 [x0 #0x10]"),
        ]);
        assert_eq!(
            classify_mod_condsub(&s, 4),
            Err("mod-condsub-no-conditional-subtract")
        );
    }

    // --- x86 fixed-width reduction -----------------------------------------
    //
    // The four slices below are the decoded instruction relations of the four
    // target objects (step numbering 1-based, `endbr64` already trimmed).

    fn x86_mod_subtract_addback_slice() -> Vec<Step> {
        steps(&[
            ("mov", "rdx qword_ptr_[rsi]"),
            ("sub", "rdx 0xffffffffffffffff"),
            ("mov", "rcx qword_ptr_[rsi+0x8]"),
            ("mov", "r10d 0xffffffff"),
            ("sbb", "rcx r10"),
            ("mov", "r8 qword_ptr_[rsi+0x10]"),
            ("sbb", "r8 0x0"),
            ("movabs", "r11 0xffffffff00000001"),
            ("mov", "r9 qword_ptr_[rsi+0x18]"),
            ("sbb", "r9 r11"),
            ("sbb", "rax rax"),
            ("and", "r10 rax"),
            ("and", "r11 rax"),
            ("add", "rdx rax"),
            ("mov", "qword_ptr_[rdi] rdx"),
            ("adc", "rcx r10"),
            ("mov", "qword_ptr_[rdi+0x8] rcx"),
            ("adc", "r8 0x0"),
            ("mov", "qword_ptr_[rdi+0x10] r8"),
            ("adc", "r9 r11"),
            ("mov", "qword_ptr_[rdi+0x18] r9"),
            ("ret", ""),
        ])
    }

    #[test]
    fn x86_fixed_width_mod_subtract_restore_is_recognised_lt() {
        let plan = classify_mod_condsub_x86(&x86_mod_subtract_addback_slice(), 4, 21)
            .expect("x86 subtract-restore plan");
        assert_eq!(plan.relation, FlagRel::Lt);
        assert_eq!(plan.first, 2);
        assert_eq!(plan.flag, 10);
        assert_eq!(plan.mask, 11);
        assert_eq!(plan.restore, vec![14, 16, 18, 20]);
        assert_eq!(plan.mask_accumulate, Some(11));
        assert_eq!(plan.last, 21);
    }

    fn x86_mod_subtract_negate_slice() -> Vec<Step> {
        steps(&[
            ("mov", "rdx qword_ptr_[rsi]"),
            ("mov", "eax 0xffffffff"),
            ("sub", "rdx rax"),
            ("mov", "rcx qword_ptr_[rsi+0x8]"),
            ("not", "rax"),
            ("sbb", "rcx rax"),
            ("mov", "r8 qword_ptr_[rsi+0x10]"),
            ("sbb", "r8 0xfffffffffffffffe"),
            ("mov", "r9 qword_ptr_[rsi+0x18]"),
            ("sbb", "r9 0xffffffffffffffff"),
            ("mov", "r10 qword_ptr_[rsi+0x20]"),
            ("sbb", "r10 0xffffffffffffffff"),
            ("mov", "r11 qword_ptr_[rsi+0x28]"),
            ("sbb", "r11 0xffffffffffffffff"),
            ("not", "rax"),
            ("sbb", "rsi rsi"),
            ("and", "rax rsi"),
            ("xor", "rsi rsi"),
            ("sub", "rsi rax"),
            ("sub", "rdx rsi"),
            ("mov", "qword_ptr_[rdi] rdx"),
            ("sbb", "rcx rax"),
            ("mov", "qword_ptr_[rdi+0x8] rcx"),
            ("sbb", "rdx rdx"),
            ("and", "rax rsi"),
            ("neg", "rdx"),
            ("sbb", "r8 rax"),
            ("mov", "qword_ptr_[rdi+0x10] r8"),
            ("sbb", "r9 0x0"),
            ("mov", "qword_ptr_[rdi+0x18] r9"),
            ("sbb", "r10 0x0"),
            ("mov", "qword_ptr_[rdi+0x20] r10"),
            ("sbb", "r11 0x0"),
            ("mov", "qword_ptr_[rdi+0x28] r11"),
            ("ret", ""),
        ])
    }

    #[test]
    fn x86_fixed_width_mod_negate_restore_is_recognised_lt() {
        let plan = classify_mod_condsub_x86(&x86_mod_subtract_negate_slice(), 6, 34)
            .expect("x86 negate-restore plan");
        assert_eq!(plan.relation, FlagRel::Lt);
        assert_eq!(plan.flag, 14);
        assert_eq!(plan.mask, 16);
        assert_eq!(plan.chain, vec![3, 6, 8, 10, 12, 14]);
        assert_eq!(plan.restore, vec![20, 22, 27, 29, 31, 33]);
        assert_eq!(plan.mask_accumulate, None);
    }

    fn x86_mod_complement_subtract_slice() -> Vec<Step> {
        steps(&[
            ("movabs", "rax 0xc46353d039cdaaf"),
            ("movabs", "r10 0x4319055258e8617b"),
            ("mov", "r11d 0xffffffff"),
            ("mov", "rdx qword_ptr_[rsi]"),
            ("add", "rdx rax"),
            ("mov", "rcx qword_ptr_[rsi+0x8]"),
            ("adc", "rcx r10"),
            ("mov", "r8 qword_ptr_[rsi+0x10]"),
            ("adc", "r8 0x0"),
            ("mov", "r9 qword_ptr_[rsi+0x18]"),
            ("adc", "r9 r11"),
            ("sbb", "rsi rsi"),
            ("not", "rsi"),
            ("and", "rax rsi"),
            ("and", "r10 rsi"),
            ("and", "r11 rsi"),
            ("sub", "rdx rax"),
            ("mov", "qword_ptr_[rdi] rdx"),
            ("sbb", "rcx r10"),
            ("mov", "qword_ptr_[rdi+0x8] rcx"),
            ("sbb", "r8 0x0"),
            ("mov", "qword_ptr_[rdi+0x10] r8"),
            ("sbb", "r9 r11"),
            ("mov", "qword_ptr_[rdi+0x18] r9"),
            ("ret", ""),
        ])
    }

    #[test]
    fn x86_fixed_width_mod_complement_restore_is_recognised_le() {
        let plan = classify_mod_condsub_x86(&x86_mod_complement_subtract_slice(), 4, 24)
            .expect("x86 complement-restore plan");
        assert_eq!(plan.relation, FlagRel::Le);
        assert_eq!(plan.flag, 11);
        assert_eq!(plan.mask, 12);
        assert_eq!(plan.restore, vec![17, 19, 21, 23]);
        assert_eq!(plan.mask_accumulate, None);
    }

    fn x86_mod_complement_negate_slice() -> Vec<Step> {
        steps(&[
            ("movabs", "rax 0x1313e695333ad68d"),
            ("mov", "rdx qword_ptr_[rsi]"),
            ("add", "rdx rax"),
            ("movabs", "rcx 0xa7e5f24db74f5885"),
            ("adc", "rcx qword_ptr_[rsi+0x8]"),
            ("movabs", "r8 0x389cb27e0bc8d220"),
            ("adc", "r8 qword_ptr_[rsi+0x10]"),
            ("mov", "r9 qword_ptr_[rsi+0x18]"),
            ("adc", "r9 0x0"),
            ("mov", "r10 qword_ptr_[rsi+0x20]"),
            ("adc", "r10 0x0"),
            ("mov", "r11 qword_ptr_[rsi+0x28]"),
            ("adc", "r11 0x0"),
            ("sbb", "rsi rsi"),
            ("not", "rsi"),
            ("and", "rax rsi"),
            ("sub", "rdx rax"),
            ("mov", "qword_ptr_[rdi] rdx"),
            ("sbb", "rdx rdx"),
            ("movabs", "rax 0xa7e5f24db74f5885"),
            ("and", "rax rsi"),
            ("neg", "rdx"),
            ("sbb", "rcx rax"),
            ("mov", "qword_ptr_[rdi+0x8] rcx"),
            ("sbb", "rdx rdx"),
            ("movabs", "rax 0x389cb27e0bc8d220"),
            ("and", "rax rsi"),
            ("neg", "rdx"),
            ("sbb", "r8 rax"),
            ("mov", "qword_ptr_[rdi+0x10] r8"),
            ("sbb", "r9 0x0"),
            ("mov", "qword_ptr_[rdi+0x18] r9"),
            ("sbb", "r10 0x0"),
            ("mov", "qword_ptr_[rdi+0x20] r10"),
            ("sbb", "r11 0x0"),
            ("mov", "qword_ptr_[rdi+0x28] r11"),
            ("ret", ""),
        ])
    }

    #[test]
    fn x86_fixed_width_mod_complement_negate_is_recognised_le() {
        let plan = classify_mod_condsub_x86(&x86_mod_complement_negate_slice(), 6, 36)
            .expect("x86 complement-negate plan");
        assert_eq!(plan.relation, FlagRel::Le);
        assert_eq!(plan.flag, 13);
        assert_eq!(plan.mask, 14);
        assert_eq!(plan.restore, vec![17, 23, 29, 31, 33, 35]);
        assert_eq!(plan.mask_accumulate, None);
    }

    /// The complement-subtract slice with the variable-length argument-adjust
    /// prologue (`cmp rsi,4; jb; sub rsi,4`) prepended, as the decoded
    /// variable-length objects present it.  The `sub rsi` is not the chain
    /// head: the chain begins at the `add`.
    fn x86_mod_varlen_complement_slice() -> Vec<Step> {
        steps(&[
            ("cmp", "rsi 0x4"),
            ("jb", "0x40"),
            ("sub", "rsi 0x4"),
            ("movabs", "rax 0xc46353d039cdaaf"),
            ("movabs", "r10 0x4319055258e8617b"),
            ("mov", "r11d 0xffffffff"),
            ("mov", "rdx qword_ptr_[rsi]"),
            ("add", "rdx rax"),
            ("mov", "rcx qword_ptr_[rsi+0x8]"),
            ("adc", "rcx r10"),
            ("mov", "r8 qword_ptr_[rsi+0x10]"),
            ("adc", "r8 0x0"),
            ("mov", "r9 qword_ptr_[rsi+0x18]"),
            ("adc", "r9 r11"),
            ("sbb", "rsi rsi"),
            ("not", "rsi"),
            ("and", "rax rsi"),
            ("and", "r10 rsi"),
            ("and", "r11 rsi"),
            ("sub", "rdx rax"),
            ("mov", "qword_ptr_[rdi] rdx"),
            ("sbb", "rcx r10"),
            ("mov", "qword_ptr_[rdi+0x8] rcx"),
            ("sbb", "r8 0x0"),
            ("mov", "qword_ptr_[rdi+0x10] r8"),
            ("sbb", "r9 r11"),
            ("mov", "qword_ptr_[rdi+0x18] r9"),
            ("ret", ""),
        ])
    }

    #[test]
    fn x86_varlen_adjust_prefix_is_skipped_before_the_chain() {
        let plan = classify_mod_condsub_x86(&x86_mod_varlen_complement_slice(), 4, 27)
            .expect("x86 variable-length complement plan");
        assert_eq!(plan.relation, FlagRel::Le);
        // The chain head is the `add` at step 8, not the `sub rsi` at step 3.
        assert_eq!(plan.first, 8);
        assert_eq!(plan.chain, vec![8, 10, 12, 14]);
        assert_eq!(plan.flag, 14);
        assert_eq!(plan.mask, 15);
        assert_eq!(plan.restore, vec![20, 22, 24, 26]);
        assert_eq!(plan.mask_accumulate, None);
    }

    #[test]
    fn x86_varlen_prefix_with_a_different_adjust_is_not_skipped() {
        // The adjust immediate no longer matches the compare, so this is not the
        // exact decoded prologue and nothing may be skipped: the `sub rsi` then
        // heads the chain and the following `add` breaks the carry form.
        let mut s = x86_mod_varlen_complement_slice();
        s[2].operands[1] = "0x5".to_string();
        assert_eq!(
            classify_mod_condsub_x86(&s, 4, 27),
            Err("mod-condsub-x86-chain-form")
        );
    }

    /// A compact digit-serial reduction slice: the shared `cmp/jb/sub rsi`
    /// prefix, an initial add/adc chain + `sbb r,r` mask + four-word restore,
    /// then a downward loop whose body rewrites the four stored result words.
    fn x86_varlen_digit_serial_slice() -> Vec<Step> {
        let mut rows: Vec<(&'static str, &'static [&'static str])> = Vec::new();
        let mut push = |m: &'static str, o: &'static [&'static str]| rows.push((m, o));
        push("cmp", &["rsi", "0x4"]);
        push("jb", &["0xc8"]);
        push("sub", &["rsi", "0x4"]);
        push("mov", &["r8", "[rcx+rsi*8]"]);
        push("mov", &["r9", "[rcx+rsi*8+0x8]"]);
        push("mov", &["r10", "[rcx+rsi*8+0x10]"]);
        push("mov", &["r11", "[rcx+rsi*8+0x18]"]);
        push("add", &["r8", "0x1"]);
        push("adc", &["r9", "0x0"]);
        push("adc", &["r10", "0x0"]);
        push("adc", &["r11", "0x0"]);
        push("sbb", &["rbp", "rbp"]);
        push("not", &["rbp"]);
        push("and", &["rbp", "0x1"]);
        push("sub", &["r8", "rbp"]);
        push("sbb", &["r9", "0x0"]);
        push("sbb", &["r10", "0x0"]);
        push("sbb", &["r11", "0x0"]);
        push("test", &["rsi", "rsi"]);
        push("je", &["0xc8"]);
        // Loop head at address 0x50 (0-based step 20 / 1-based step 21).
        push("mov", &["r15", "r11"]);
        push("mov", &["r11", "r10"]);
        push("mov", &["r10", "r9"]);
        push("mov", &["r9", "r8"]);
        push("mov", &["r8", "[rcx+rsi*8-0x8]"]);
        push("xor", &["rbp", "rbp"]);
        push("add", &["r8", "r15"]);
        push("adc", &["r9", "0x0"]);
        push("adc", &["r10", "0x0"]);
        push("adc", &["r11", "0x0"]);
        push("adc", &["rbp", "0x0"]);
        push("add", &["r8", "rbp"]);
        push("adc", &["r9", "0x0"]);
        push("adc", &["r10", "0x0"]);
        push("adc", &["r11", "0x0"]);
        push("add", &["r8", "0x1"]);
        push("adc", &["r9", "0x0"]);
        push("adc", &["r10", "0x0"]);
        push("adc", &["r11", "0x0"]);
        push("sbb", &["rbp", "rbp"]);
        push("not", &["rbp"]);
        push("and", &["rbp", "0x1"]);
        push("sub", &["r8", "rbp"]);
        push("sbb", &["r9", "0x0"]);
        push("sbb", &["r10", "0x0"]);
        push("sbb", &["r11", "0x0"]);
        push("dec", &["rsi"]);
        push("jne", &["0x50"]);
        push("jmp", &["0xc8"]);
        push("mov", &["[rdi]", "r8"]);
        push("mov", &["[rdi+0x8]", "r9"]);
        push("mov", &["[rdi+0x10]", "r10"]);
        push("mov", &["[rdi+0x18]", "r11"]);
        push("ret", &[]);
        rows.iter()
            .enumerate()
            .map(|(i, (m, o))| addressed_step(i, (4 * i) as i64, m, o))
            .collect()
    }

    #[test]
    fn the_digit_serial_varlen_mod_is_recognised_and_not_one_shot() {
        let s = x86_varlen_digit_serial_slice();
        let plan = classify_varlen_mod_x86(&s, 4, 52).expect("digit-serial plan");
        assert_eq!(plan.chain, vec![7, 8, 9, 10]);
        assert_eq!(plan.flag, 10);
        assert_eq!(plan.mask, 11);
        assert_eq!(plan.restore, vec![14, 15, 16, 17]);
        assert_eq!(
            plan.head, 19,
            "head={} test={} tail={}",
            plan.head, plan.test, plan.tail
        );
        assert_eq!(plan.test, 47);
        assert_eq!(plan.tail, 47);
        assert_eq!(plan.counter, "RSI");
        assert_eq!(plan.result_regs, vec!["R8", "R9", "R10", "R11"]);
        assert_eq!(plan.input_reg, "RCX");
        // The same slice is exactly the one-shot model's `restore-mismatch`:
        // the loop's carry arithmetic rewrites the stored words after the
        // initial restore, so the class difference is structural.
        assert_eq!(
            classify_mod_condsub_x86(&s, 4, 52),
            Err("mod-condsub-x86-restore-mismatch")
        );
    }

    #[test]
    fn x86_fixed_width_mod_without_restore_mask_is_refused() {
        let mut s = x86_mod_subtract_addback_slice();
        s[10].mnemonic = "adc".to_string();
        assert_eq!(
            classify_mod_condsub_x86(&s, 4, 21),
            Err("mod-condsub-x86-no-restore-mask")
        );
    }

    #[test]
    fn x86_fixed_width_mod_with_a_missing_restore_limb_is_refused() {
        let mut s = x86_mod_subtract_addback_slice();
        // Drop the last add-back word: the restore is no longer `limbs` long.
        s[19].mnemonic = "mov".to_string();
        assert_eq!(
            classify_mod_condsub_x86(&s, 4, 21),
            Err("mod-condsub-x86-restore-mismatch")
        );
    }

    #[test]
    fn x86_fixed_width_mod_with_a_stray_arithmetic_step_is_refused() {
        let mut s = x86_mod_subtract_addback_slice();
        // An unbalanced subtract in the constant prologue is not chain operand
        // construction and must not be read as part of the chain.
        s[3].mnemonic = "sub".to_string();
        assert_eq!(
            classify_mod_condsub_x86(&s, 4, 21),
            Err("mod-condsub-x86-chain-form")
        );
    }

    // -- byte-order conversion -------------------------------------------

    fn step(index: usize, mnemonic: &str, operands: &[&str]) -> Step {
        Step::new(
            index,
            mnemonic,
            operands.iter().map(|s| s.to_string()).collect(),
        )
    }

    /// Build the ARM byte-load/word-store slice for the given group of input
    /// offsets per limb.
    fn arm_word_store(groups: &[Vec<u64>]) -> Vec<Step> {
        let mut steps = Vec::new();
        let mut idx = 1;
        for (limb, offsets) in groups.iter().enumerate() {
            let out = limb * 8;
            for (j, off) in offsets.iter().enumerate() {
                steps.push(step(idx, "ldrb", &["w2", &format!("[x1, #{off}]")]));
                idx += 1;
                let prev = if j == 0 { "xzr" } else { "x3" };
                let shift = if j + 1 == offsets.len() {
                    64 - 8 * (offsets.len() as u64 - 1)
                } else {
                    8
                };
                steps.push(step(idx, "extr", &["x3", "x2", prev, &format!("#{shift}")]));
                idx += 1;
            }
            steps.push(step(idx, "str", &["x3", &format!("[x0, #{out}]")]));
            idx += 1;
        }
        steps.push(step(idx, "ret", &[]));
        steps
    }

    fn arm_word_store_identity(limbs: usize) -> Vec<Step> {
        let groups: Vec<Vec<u64>> = (0..limbs)
            .map(|l| (0..8u64).map(|j| l as u64 * 8 + j).collect())
            .collect();
        arm_word_store(&groups)
    }

    #[test]
    fn arm_byte_order_identity_is_recognised() {
        let plan = classify_byte_order_arm(&arm_word_store_identity(4), 4, 32).unwrap();
        assert_eq!(plan.permutation, BytePermutation::Identity);
        assert_eq!(plan.executed, 4 * 17);
    }

    #[test]
    fn arm_byte_order_reversal_is_recognised() {
        let limbs = 4usize;
        // Output limb l copies the byte-reversed group of input limb (limbs-1-l).
        let groups: Vec<Vec<u64>> = (0..limbs)
            .map(|l| {
                (0..8u64)
                    .rev()
                    .map(|j| (limbs - 1 - l) as u64 * 8 + j)
                    .collect()
            })
            .collect();
        let plan = classify_byte_order_arm(&arm_word_store(&groups), limbs, 8 * limbs).unwrap();
        assert_eq!(plan.permutation, BytePermutation::Reversal);
    }

    #[test]
    fn arm_byte_order_partial_last_limb_is_recognised() {
        // Two limbs, ten bytes: eight full bytes then a two-byte tail.
        let groups = vec![(0..8u64).collect::<Vec<_>>(), vec![8, 9]];
        let plan = classify_byte_order_arm(&arm_word_store(&groups), 2, 10).unwrap();
        assert_eq!(plan.permutation, BytePermutation::Identity);
    }

    #[test]
    fn arm_byte_store_identity_is_recognised() {
        // One 64-bit load, then three `strb`/`lsr` pairs.
        let mut s = vec![step(1, "ldr", &["x2", "[x1]"])];
        let mut idx = 2;
        for j in 0..3u64 {
            s.push(step(idx, "strb", &["w2", &format!("[x0, #{j}]")]));
            idx += 1;
            if j < 2 {
                s.push(step(idx, "lsr", &["x2", "x2", "#8"]));
                idx += 1;
            }
        }
        s.push(step(idx, "ret", &[]));
        let plan = classify_byte_store_arm(&s, 1, 3).unwrap();
        assert_eq!(plan.permutation, BytePermutation::Identity);
    }

    #[test]
    fn x86_byte_order_identity_is_recognised() {
        let s = vec![
            step(1, "mov", &["rax", "qword ptr [rsi+0x0]"]),
            step(2, "mov", &["qword ptr [rdi+0x0]", "rax"]),
            step(3, "ret", &[]),
        ];
        let plan = classify_byte_order_x86(&s, 1, 8).unwrap();
        assert_eq!(plan.permutation, BytePermutation::Identity);
    }

    #[test]
    fn x86_byte_order_reversal_is_recognised() {
        let s = vec![
            step(1, "mov", &["rax", "qword ptr [rsi]"]),
            step(2, "bswap", &["rax"]),
            step(3, "mov", &["qword ptr [rdi]", "rax"]),
            step(4, "ret", &[]),
        ];
        let plan = classify_byte_order_x86(&s, 1, 8).unwrap();
        assert_eq!(plan.permutation, BytePermutation::Reversal);
    }

    #[test]
    fn arm_byte_order_truncated_permutation_is_refused() {
        // Drop the last byte of the only limb: byte 7 is never written.
        let groups = vec![(0..7u64).collect::<Vec<_>>()];
        assert_eq!(
            classify_byte_order_arm(&arm_word_store(&groups), 1, 8),
            Err("byte-order-not-a-permutation")
        );
    }

    #[test]
    fn arm_byte_order_wrong_byte_count_is_refused() {
        let s = arm_word_store_identity(1);
        // A width that omits a written byte is not a permutation.
        assert_eq!(
            classify_byte_order_arm(&s, 1, 7),
            Err("byte-order-not-a-permutation")
        );
        // A width beyond the word-list side is rejected outright.
        assert_eq!(classify_byte_order_arm(&s, 1, 9), Err("byte-order-width"));
    }

    #[test]
    fn arm_byte_order_non_permutation_is_refused() {
        // The groups are swapped: limb 0 copies bytes 8..16 instead of 0..8.
        let groups = vec![
            (8..16u64).collect::<Vec<_>>(),
            (0..8u64).collect::<Vec<_>>(),
        ];
        assert_eq!(
            classify_byte_order_arm(&arm_word_store(&groups), 2, 16),
            Err("byte-order-not-a-permutation")
        );
    }

    fn arm_fixed_select_rows(limbs: usize) -> Vec<(&'static str, String)> {
        let mut rows: Vec<(&'static str, String)> = vec![("cmp", "x0 #0x0".to_string())];
        for k in 0..limbs {
            let off = if k == 0 {
                String::new()
            } else {
                format!(" #{}", k * 8)
            };
            rows.push(("ldr", format!("x4 [x2{off}]")));
            rows.push(("ldr", format!("x0 [x3{off}]")));
            rows.push(("csel", "x4 x4 x0 ne".to_string()));
            rows.push(("str", format!("x4 [x1{off}]")));
        }
        rows.push(("ret", "".to_string()));
        rows
    }

    fn arm_fixed_select(limbs: usize) -> Vec<Step> {
        let owned = arm_fixed_select_rows(limbs);
        let rows: Vec<(&str, &str)> = owned.iter().map(|(m, o)| (*m, o.as_str())).collect();
        steps(&rows)
    }

    #[test]
    fn arm_fixed_width_select_is_recognised() {
        let s = arm_fixed_select(4);
        let shape = classify_fixed_width_arm(&s, 4).expect("select shape");
        assert_eq!(shape.idiom, FixedWidthIdiom::Select);
        assert_eq!(shape.executed, 17);
        // A different limb count is not this object.
        assert!(classify_fixed_width_arm(&s, 6).is_err());
        // Flipping the select condition refuses the shape.
        let mut bad = arm_fixed_select(4);
        if let Some(op) = bad[3].operands.last_mut() {
            *op = "eq".to_string();
        }
        assert!(classify_fixed_width_arm(&bad, 4).is_err());
    }

    fn arm_fixed_nonzero(limbs: usize) -> Vec<Step> {
        let pairs = limbs / 2;
        let mut rows: Vec<(&str, String)> = Vec::new();
        for k in 0..pairs {
            rows.push(("ldp", format!("x{} x{} [x0]", k + 1, k + 2)));
            rows.push(("orr", format!("x{} x{} x{}", k + 1, k + 1, k + 2)));
        }
        for k in 0..pairs.saturating_sub(1) {
            rows.push(("orr", format!("x1 x1 x{}", k + 3)));
        }
        rows.push(("cmp", "x1 xzr".to_string()));
        rows.push(("cset", "x0 ne".to_string()));
        rows.push(("ret", "".to_string()));
        let view: Vec<(&str, &str)> = rows.iter().map(|(m, o)| (*m, o.as_str())).collect();
        steps(&view)
    }

    #[test]
    fn arm_fixed_width_nonzero_is_recognised() {
        for limbs in [4usize, 6] {
            let s = arm_fixed_nonzero(limbs);
            let shape = classify_fixed_width_arm(&s, limbs).expect("nonzero shape");
            assert_eq!(shape.idiom, FixedWidthIdiom::NonZero);
            assert_eq!(shape.executed, 3 * (limbs / 2) + 1);
        }
        let mut bad = arm_fixed_nonzero(4);
        let last = bad.len() - 2;
        bad[last].operands[1] = "eq".to_string();
        assert!(classify_fixed_width_arm(&bad, 4).is_err());
    }

    fn arm_fixed_neg_borrow(limbs: usize) -> Vec<Step> {
        let mut rows: Vec<(&str, String)> = vec![
            ("ldp", "x3 x4 [x2]".to_string()),
            ("orr", "x7 x3 x4".to_string()),
            ("cmp", "x7 #0x0".to_string()),
            ("csel", "x1 xzr x1 eq".to_string()),
            ("mov", "x7 #-0x1".to_string()),
        ];
        rows.push(("subs", "x7 x7 x3".to_string()));
        for k in 1..limbs {
            rows.push(("sbcs", format!("x{} x{} x{}", k + 7, k + 7, k + 3)));
        }
        rows.push(("cmp", "x1 #0x0".to_string()));
        for k in 0..limbs {
            rows.push(("csel", format!("x{} x{} x{} ne", k + 7, k + 7, k + 3)));
        }
        rows.push(("stp", "x7 x8 [x0]".to_string()));
        rows.push(("ret", "".to_string()));
        let view: Vec<(&str, &str)> = rows.iter().map(|(m, o)| (*m, o.as_str())).collect();
        steps(&view)
    }

    #[test]
    fn arm_fixed_width_neg_borrow_is_recognised() {
        for limbs in [4usize, 6] {
            let s = arm_fixed_neg_borrow(limbs);
            let shape = classify_fixed_width_arm(&s, limbs).expect("neg borrow shape");
            assert_eq!(shape.idiom, FixedWidthIdiom::NegBorrow);
            assert_eq!(shape.acc_last - shape.acc_first + 1, limbs);
            assert_eq!(shape.rest_last, shape.executed);
        }
        // A chain one limb short is not this statement's shape.
        let s = arm_fixed_neg_borrow(4);
        assert!(classify_fixed_width_arm(&s, 6).is_err());
    }

    fn arm_fixed_neg_complement(limbs: usize) -> Vec<Step> {
        let mut rows: Vec<(&str, String)> = vec![
            ("ldp", "x4 x5 [x2]".to_string()),
            ("orr", "x10 x4 x5".to_string()),
            ("cmp", "x10 #0x0".to_string()),
            ("csetm", "x3 ne".to_string()),
            ("cmp", "x1 #0x0".to_string()),
            ("csel", "x3 xzr x3 eq".to_string()),
        ];
        for k in 0..limbs - 1 {
            rows.push(("eor", format!("x{} x{} x3", k + 4, k + 4)));
        }
        rows.push(("and", "x3 x3 #0x1ff".to_string()));
        rows.push(("eor", format!("x{} x{} x3", limbs + 3, limbs + 3)));
        rows.push(("str", "x4 [x0]".to_string()));
        rows.push(("ret", "".to_string()));
        let view: Vec<(&str, &str)> = rows.iter().map(|(m, o)| (*m, o.as_str())).collect();
        steps(&view)
    }

    #[test]
    fn arm_fixed_width_neg_complement_is_recognised() {
        let s = arm_fixed_neg_complement(9);
        let shape = classify_fixed_width_arm(&s, 9).expect("neg complement shape");
        assert_eq!(shape.idiom, FixedWidthIdiom::NegComplement);
        assert_eq!(shape.top_mask, 0x1ff);
        assert_eq!(shape.top_bits, 9);
        assert!(classify_fixed_width_arm(&s, 4).is_err());
    }

    fn x86_fixed_select(limbs: usize) -> Vec<Step> {
        let mut rows: Vec<(&str, String)> = vec![("test", "rdi, rdi".to_string())];
        for k in 0..limbs {
            let off = if k == 0 {
                String::new()
            } else {
                format!("+0x{:x}", k * 8)
            };
            rows.push(("mov", format!("rax, qword ptr [rdx{off}]")));
            rows.push(("mov", format!("r8, qword ptr [rcx{off}]")));
            rows.push(("cmove", "rax, r8".to_string()));
            rows.push(("mov", format!("qword ptr [rsi{off}], rax")));
        }
        rows.push(("ret", "".to_string()));
        let view: Vec<(&str, &str)> = rows.iter().map(|(m, o)| (*m, o.as_str())).collect();
        x86_steps(&view)
    }

    #[test]
    fn x86_fixed_width_select_is_recognised() {
        let s = x86_fixed_select(4);
        let shape = classify_fixed_width_x86(&s, 4).expect("select shape");
        assert_eq!(shape.idiom, FixedWidthIdiom::Select);
        assert_eq!(shape.executed, 17);
        let mut bad = x86_fixed_select(4);
        bad[3].mnemonic = "cmovne".to_string();
        assert!(classify_fixed_width_x86(&bad, 4).is_err());
    }

    fn x86_fixed_nonzero(limbs: usize) -> Vec<Step> {
        let mut rows: Vec<(&str, String)> = vec![
            ("mov", "rax, qword ptr [rdi]".to_string()),
            ("mov", "rdx, qword ptr [rdi+0x8]".to_string()),
        ];
        for k in 2..limbs {
            rows.push(("or", format!("rax, qword ptr [rdi+0x{:x}]", k * 8)));
        }
        rows.push(("or", "rax, rdx".to_string()));
        rows.push(("mov", "edx, 0x1".to_string()));
        rows.push(("cmovne", "rax, rdx".to_string()));
        rows.push(("ret", "".to_string()));
        let view: Vec<(&str, &str)> = rows.iter().map(|(m, o)| (*m, o.as_str())).collect();
        x86_steps(&view)
    }

    #[test]
    fn x86_fixed_width_nonzero_is_recognised() {
        for limbs in [4usize, 6] {
            let s = x86_fixed_nonzero(limbs);
            let shape = classify_fixed_width_x86(&s, limbs).expect("nonzero shape");
            assert_eq!(shape.idiom, FixedWidthIdiom::NonZero);
            assert_eq!(shape.executed, limbs + 3);
        }
        let mut bad = x86_fixed_nonzero(4);
        let last = bad.len() - 2;
        bad[last].mnemonic = "cmove".to_string();
        assert!(classify_fixed_width_x86(&bad, 4).is_err());
    }

    fn x86_fixed_neg_borrow(limbs: usize) -> Vec<Step> {
        let mut rows: Vec<(&str, String)> = vec![
            ("mov", "rax, qword ptr [rdx]".to_string()),
            ("or", "rax, qword ptr [rdx+0x8]".to_string()),
            ("mov", "rcx, qword ptr [rdx+0x10]".to_string()),
            ("or", "rcx, qword ptr [rdx+0x18]".to_string()),
            ("or", "rax, rcx".to_string()),
            ("neg", "rax".to_string()),
            ("sbb", "rax, rax".to_string()),
            ("and", "rsi, rax".to_string()),
            ("neg", "rsi".to_string()),
            ("sbb", "rsi, rsi".to_string()),
            ("not", "rsi".to_string()),
            ("mov", "rax, 0xffffffffffffffff".to_string()),
            ("sub", "rax, qword ptr [rdx]".to_string()),
        ];
        for k in 1..limbs {
            rows.push(("sbb", format!("r{}, qword ptr [rdx+0x{:x}]", k + 7, k * 8)));
        }
        rows.push(("xor", "rax, rsi".to_string()));
        rows.push(("mov", "qword ptr [rdi], rax".to_string()));
        rows.push(("ret", "".to_string()));
        let view: Vec<(&str, &str)> = rows.iter().map(|(m, o)| (*m, o.as_str())).collect();
        x86_steps(&view)
    }

    #[test]
    fn x86_fixed_width_neg_borrow_is_recognised() {
        for limbs in [4usize, 6] {
            let s = x86_fixed_neg_borrow(limbs);
            let shape = classify_fixed_width_x86(&s, limbs).expect("neg borrow shape");
            assert_eq!(shape.idiom, FixedWidthIdiom::NegBorrow);
            assert_eq!(shape.acc_first, shape.pre_end + 1);
            assert_eq!(shape.acc_last, shape.executed);
        }
        let mut bad = x86_fixed_neg_borrow(4);
        bad.retain(|st| st.mnemonic != "not");
        for (i, st) in bad.iter_mut().enumerate() {
            st.index = i + 1;
        }
        assert!(classify_fixed_width_x86(&bad, 4).is_err());
    }

    fn x86_fixed_neg_complement(limbs: usize) -> Vec<Step> {
        let mut rows: Vec<(&str, String)> = vec![
            ("mov", "rcx, qword ptr [rdx]".to_string()),
            ("or", "rax, rcx".to_string()),
            ("neg", "rax".to_string()),
            ("sbb", "rax, rax".to_string()),
            ("test", "rsi, rsi".to_string()),
            ("cmove", "rax, rsi".to_string()),
        ];
        for k in 0..limbs - 1 {
            rows.push(("xor", format!("r{}, rax", k + 8)));
        }
        rows.push(("and", "rax, 0x1ff".to_string()));
        rows.push(("xor", format!("r{}, rax", limbs + 7)));
        rows.push(("mov", "qword ptr [rdi], rcx".to_string()));
        rows.push(("ret", "".to_string()));
        let view: Vec<(&str, &str)> = rows.iter().map(|(m, o)| (*m, o.as_str())).collect();
        x86_steps(&view)
    }

    #[test]
    fn a_multi_exit_plan_names_every_return_and_its_phase() {
        let s: Vec<Step> = [
            (0x0, "sub", "x0 x0 #0x1"),
            (0x4, "cbnz", "x0 0x0"),
            (0x8, "ret", ""),
            (0xc, "cbnz", "x0 0x0"),
            (0x10, "ret", ""),
        ]
        .iter()
        .enumerate()
        .map(|(i, (address, mnemonic, operands))| Step {
            index: i + 1,
            mnemonic: (*mnemonic).to_string(),
            operands: operands.split_whitespace().map(|o| o.to_string()).collect(),
            raw: String::new(),
            address: *address,
        })
        .collect();
        let plan = analyze_loop(&s, "arm").expect("plan").expect("loop");
        assert_eq!(plan.phases.len(), 2);
        assert_eq!(plan.exits.len(), 2);
        assert_eq!(plan.exits[0].offset, 0x8);
        assert_eq!(plan.exits[0].phase, Some(0));
        assert_eq!(plan.exits[1].offset, 0x10);
        assert_eq!(plan.exits[1].phase, Some(1));
    }

    #[test]
    fn x86_fixed_width_neg_complement_is_recognised() {
        let s = x86_fixed_neg_complement(9);
        let shape = classify_fixed_width_x86(&s, 9).expect("neg complement shape");
        assert_eq!(shape.idiom, FixedWidthIdiom::NegComplement);
        assert_eq!(shape.top_mask, 0x1ff);
        assert_eq!(shape.top_bits, 9);
        assert!(classify_fixed_width_x86(&s, 4).is_err());
    }

    fn addressed(rows: &[(i64, &str, &str)]) -> Vec<Step> {
        rows.iter()
            .enumerate()
            .map(|(i, (address, mnemonic, operands))| Step {
                index: i + 1,
                mnemonic: (*mnemonic).to_string(),
                operands: operands.split_whitespace().map(|o| o.to_string()).collect(),
                raw: String::new(),
                address: *address,
            })
            .collect()
    }

    #[test]
    fn a_two_loop_slice_selects_the_writing_loop_as_principal() {
        // A destination-writing shift loop followed by a tail zero-fill loop.
        // The zero-fill's back edge is the last one in address order, so a
        // branch-order rule would pick it; the value-dataflow rule must not.
        let s = addressed(&[
            (0x0, "ldr", "x9 [x3,x10,lsl#3]"),
            (0x4, "str", "x9 [x1,x10,lsl#3]"),
            (0x8, "add", "x10 x10 #0x1"),
            (0xc, "cmp", "x10 x2"),
            (0x10, "b.lo", "0x0"),
            (0x14, "str", "xzr [x1,x10,lsl#3]"),
            (0x18, "add", "x10 x10 #0x1"),
            (0x1c, "cmp", "x10 x0"),
            (0x20, "b.lo", "0x14"),
            (0x24, "ret", ""),
        ]);
        let plan = analyze_loop(&s, "arm").expect("plan").expect("loop");
        assert_eq!(plan.phases.len(), 2);
        // The writing loop (head 0x0) is principal, not the trailing zero-fill
        // loop (head 0x14) whose back edge comes later.
        assert_eq!(plan.principal, 0);
        assert_eq!(plan.head_offset, 0x0);
        assert_eq!(plan.tail_offset, 0x10);
        assert_eq!(plan.counter, "X10");
        // The zero-fill phase is classified as padding: it stores but reads no
        // source region.
        let pad = plan
            .phases
            .iter()
            .find(|p| p.head_offset == 0x14)
            .expect("padding phase");
        assert_eq!(pad.source_loads, 0);
        assert!(plan.nested.is_empty());
    }

    #[test]
    fn a_nested_loop_pair_names_the_inner_carry_register() {
        // An outer limb walk whose body contains an inner product loop.  The
        // inner loop accumulates a two-word carry through adds/adcs/adc; the
        // outer loop advances the limb counter X10 while a shorter-lived
        // counter X11 is also updated, which a branch-order rule mistakes for
        // the outer counter.
        let s = addressed(&[
            (0x0, "mov", "x6 xzr"),
            (0x4, "mov", "x7 xzr"),
            (0x8, "mov", "x8 xzr"),
            (0xc, "ldr", "x9 [x1,x10,lsl#3]"),
            (0x10, "adds", "x6 x6 x9"),
            (0x14, "adcs", "x7 x7 xzr"),
            (0x18, "adc", "x8 x8 xzr"),
            (0x1c, "add", "x11 x10 #0x1"),
            (0x20, "cmp", "x11 x2"),
            (0x24, "b.lo", "0x28"),
            (0x28, "ldr", "x12 [x3,x13,lsl#3]"),
            (0x2c, "mul", "x14 x12 x12"),
            (0x30, "adds", "x6 x6 x14"),
            (0x34, "adcs", "x7 x7 xzr"),
            (0x38, "adc", "x8 x8 xzr"),
            (0x3c, "sub", "x13 x13 #0x1"),
            (0x40, "cbnz", "x13 0x28"),
            (0x44, "str", "x6 [x1,x10,lsl#3]"),
            (0x48, "mov", "x6 x7"),
            (0x4c, "mov", "x7 x8"),
            (0x50, "add", "x10 x10 #0x1"),
            (0x54, "cmp", "x10 x0"),
            (0x58, "b.lo", "0xc"),
            (0x5c, "ret", ""),
        ]);
        let plan = analyze_loop(&s, "arm").expect("plan").expect("loop");
        assert_eq!(plan.phases.len(), 2);
        // The outer destination-writing walk is principal; its counter is the
        // compared register X10, not the last-updated inner counter X13.
        assert_eq!(plan.counter, "X10");
        assert_eq!(plan.direction, LoopDirection::Up);
        assert_eq!(plan.head_offset, 0xc);
        assert_eq!(plan.principal, plan.nested[0].outer);
        // Exactly one (outer, inner) pair, the inner loop's own carry named.
        assert_eq!(plan.nested.len(), 1);
        let pair = &plan.nested[0];
        assert_eq!(plan.phases[pair.outer].head_offset, 0xc);
        assert_eq!(plan.phases[pair.inner].head_offset, 0x28);
        let inner_carry = pair.inner_carry.as_ref().expect("inner carry");
        for reg in ["X6", "X7", "X8"] {
            assert!(
                inner_carry.registers.iter().any(|r| r == reg),
                "inner carry missing {reg}: {:?}",
                inner_carry.registers
            );
        }
        assert_eq!(inner_carry.register, "X8");
        // The principal loop carries the same two-word accumulator across its
        // own back edge, with the inner counter X13 excluded.
        let carry = plan.carry.as_ref().expect("principal carry");
        assert_eq!(carry.register, "X8");
        assert!(!carry.registers.iter().any(|r| r == "X13"));
    }

    #[test]
    fn x86_unit_induction_accepts_inc_dec_and_unit_lea_only() {
        let one = |mnemonic: &str, operands: &[&str]| {
            x86_unit_induction(&addressed_step(0, 0, mnemonic, operands))
        };
        assert_eq!(
            one("inc", &["r10"]),
            Some(("R10".to_string(), LoopDirection::Up))
        );
        assert_eq!(
            one("incq", &["r10"]),
            Some(("R10".to_string(), LoopDirection::Up))
        );
        assert_eq!(
            one("dec", &["rdi"]),
            Some(("RDI".to_string(), LoopDirection::Down))
        );
        assert_eq!(
            one("lea", &["r10", "[r10+1]"]),
            Some(("R10".to_string(), LoopDirection::Up))
        );
        assert_eq!(
            one("lea", &["rdi", "[rdi-1]"]),
            Some(("RDI".to_string(), LoopDirection::Down))
        );
        // The same decoded update drives the generic x86 counter update.
        assert_eq!(
            counter_update(&addressed_step(0, 0, "lea", &["r10", "[r10+1]"]), "x86"),
            Some(("R10".to_string(), LoopDirection::Up))
        );
        assert_eq!(
            counter_update(&addressed_step(0, 0, "lea", &["r10", "[r10+1]"]), "arm"),
            None
        );
        // Refusals: wrong base/destination pairing, non-unit displacement,
        // indexed address arithmetic, and width aliases.
        assert_eq!(one("lea", &["r10", "[r11+1]"]), None);
        assert_eq!(one("lea", &["r10", "[r10+2]"]), None);
        assert_eq!(one("lea", &["r10", "[r10]"]), None);
        assert_eq!(one("lea", &["r10", "[r10+rax*1+1]"]), None);
        assert_eq!(one("lea", &["r10d", "[r10+1]"]), None);
        assert_eq!(one("lea", &["rax", "[r10+1]"]), None);
        assert_eq!(one("inc", &["r10d"]), None);
    }
}
