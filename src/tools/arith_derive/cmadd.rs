//! The in-answer `cmadd` proof construction (XCII.621-635, XCII.689).
//!
//! The decoded x86 `cmadd` shape (a principal multiply-accumulate loop followed
//! by the carry-propagation tail) is proved from one committed HOL library,
//! one route template and typed construction primitives:
//!
//! * `tools/cmadd_library_check.ml` -- the shared x86state lemmas, the
//!   `bytes`<->`bytes64` bridge, the pointwise frame/store rules and the
//!   keep-stepper tactics (XCII.621-625);
//! * `src/tools/arith_derive/cmadd_primitives.rs` -- the typed single-source
//!   primitives for the `MIN p n = 1` arithmetic helpers, report phrases,
//!   labeled helpers and parameterized capture operator (XCII.633-634,
//!   XCII.689; `tools/cmadd_m1_library_check.ml` remains as a historical
//!   pointer and is not read by the emitter);
//! * `tools/cmadd_tactic_template.ml` -- the full route tactic.  It carries
//!   placeholders for the seven statement roles (`p z c n x d a`), the
//!   execution-rule name and the decoded control-flow offsets, so the emitter
//!   fills it from the parsed statement rather than from a task name.
//!
//! As with `madd_library.rs`, the outer library is parsed from its committed
//! script into `let ... ;;` phrases and emitted as a `let ... in` chain in
//! source order, preserving the exact source bytes.  The m1 helper library is
//! composed from the typed [`CmaddPrimitive`] primitives (no second copy of the
//! text), and the answer assembly itself is delegated to the typed operators in
//! `structured_answer.rs` (register lists, span-bound selection, bridge
//! binding, exception handler and outer wrapper).
//!
//! The caller owns the fail-closed shape gate: it passes roles/offsets only
//! after the decoded plan has matched the sequential two-phase `cmadd` shape,
//! and an absent or malformed script or an unexpanded placeholder is a typed
//! error rather than a partial answer.

use super::cmadd_frame::CmaddKeptReadFrame;
use super::cmadd_primitives::{render_bindings as render_cmadd_bindings, CmaddPrimitive};
use super::state_transition;
use super::structured_answer;
use crate::tools::derive::Step;
use crate::tools::emit::shape::{LoopDirection, LoopPhase, LoopPlan};
use std::fs;
use std::path::Path;

/// The shared check script inlined as the outer `let ... in` chain.
pub const CMADD_LIBRARY_SCRIPT: &str = "tools/cmadd_library_check.ml";
/// The historical path of the XCII.634 helper script.  The m1 helper library
/// is now composed from the typed [`CmaddPrimitive`] single-source primitives
/// in `cmadd_primitives.rs`; this constant is retained for the historical
/// record and is not read by the emitter.
pub const CMADD_M1_LIBRARY_SCRIPT: &str = "tools/cmadd_m1_library_check.ml";
/// The route tactic template with `@@CMADD_*@@` placeholders.
pub const CMADD_TACTIC_TEMPLATE: &str = "tools/cmadd_tactic_template.ml";
/// Upper bound on an accepted decoded code span for the cmadd route.  A span
/// outside `(0, CMADD_MAX_CODE_SPAN]` is refused fail-closed instead of
/// emitting an unproved numeral into the answer.
pub const CMADD_MAX_CODE_SPAN: usize = 1 << 30;

/// The statement roles the `cmadd` route binds.  They are read from the parsed
/// statement (`C_ARGUMENTS` for the five word variables and the two remaining
/// `num` bignum values), never from the task id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CmaddRoles {
    pub p: String,
    pub z: String,
    pub c: String,
    pub n: String,
    pub x: String,
    pub d: String,
    pub a: String,
}

/// The free local register roles the `cmadd` route template binds.  The
/// statement roles name the mathematical values; these name the three
/// registers the decoded local shape uses for its index (`i`), carried
/// accumulator (`h`) and borrow temporary (`r`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CmaddRegisterRoles {
    pub i: String,
    pub h: String,
    pub r: String,
}

/// The decoded instruction-order roles of the `cmadd` preamble and principal
/// loop body.  Each field is the 1-based position of that instruction in the
/// decoded sequence the route template steps: the preamble has 14 instructions
/// (the entry `push` is skipped by the statement's `pc + 1` entry) and the
/// principal loop body has 10.  The template names its simulation states by
/// these positions; deriving the roles from the decoded steps lets schedule
/// reordering move an instruction without breaking a hard-coded state index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CmaddOrderRoles {
    pub preamble_load_rax: usize,
    pub preamble_mul: usize,
    pub preamble_add_mem: usize,
    pub preamble_mov_h: usize,
    pub preamble_mov_i: usize,
    pub preamble_dec_counter: usize,
    pub body_adc_h: usize,
    pub body_sbb: usize,
    pub body_load_rax: usize,
    pub body_mul: usize,
    pub body_sub_rdx: usize,
    pub body_add_rax_h: usize,
    pub body_store: usize,
    pub body_mov_h: usize,
    pub body_inc_i: usize,
    pub body_dec_counter: usize,
    /// Total decoded body instruction count (`10` for the canonical body and
    /// `11` when the sub is encoded as `neg r; add d, r`).
    pub body_len: usize,
    /// Position of the second instruction of the equivalent `neg r; add rdx, r`
    /// encoding, when present; `None` for the single-instruction `sub rdx, r`.
    pub body_sub_pair_add: Option<usize>,
}

/// Registers fixed by the x86 calling convention, the statement bindings or
/// the stack/instruction pointer.  A free local role must never bind one of
/// these.
pub const CMADD_FIXED_ABI_REGS: &[&str] = &[
    "RAX", "RDI", "RSI", "RCX", "RDX", "R8", "R9", "RSP", "RBP", "RIP",
];

impl CmaddRegisterRoles {
    /// Fail closed when a role is empty, malformed, collides with a fixed ABI
    /// register, or collides with another free role.
    pub fn validate(&self) -> Result<(), String> {
        for (name, reg) in [("i", &self.i), ("h", &self.h), ("r", &self.r)] {
            if reg.is_empty() {
                return Err(format!("the cmadd register role `{name}` is empty"));
            }
            if !reg
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
            {
                return Err(format!(
                    "the cmadd register role `{name}` is not a canonical HOL register name: {reg:?}"
                ));
            }
            if CMADD_FIXED_ABI_REGS.contains(&reg.as_str()) {
                return Err(format!(
                    "the cmadd register role `{name}` collides with fixed ABI register {reg}"
                ));
            }
            // Fail closed on a name that passes the ASCII shape check but is
            // not a supported canonical x86-64 general register (for example
            // a hypothetical `R16` or a non-register name).
            super::cmadd_frame::CmaddFrameRegister::parse_hol_name(reg)?;
        }
        if self.i == self.h || self.i == self.r || self.h == self.r {
            return Err(format!(
                "the cmadd register roles collide: i={} h={} r={}",
                self.i, self.h, self.r
            ));
        }
        Ok(())
    }
}

/// The decoded names and offsets the route template needs.
#[derive(Debug, Clone, Copy)]
pub struct CmaddTacticParams<'a> {
    pub roles: &'a CmaddRoles,
    pub registers: &'a CmaddRegisterRoles,
    pub exec: &'a str,
    pub principal_head: i64,
    pub principal_test: i64,
    pub tail_head: i64,
    pub tail_test: i64,
    /// Address of the decoder's pre-loop guard target (the zero-trip exit
    /// point asserted before the guard's conditional branch is stepped).
    pub guard_target: i64,
    /// Decoded statement code span (`Spec.code_bytes`) used by the
    /// nonoverlapping bound lemma.  Must be positive and within the accepted
    /// bound; the original 128-byte route keeps `CMADD_NO_BOUND` byte-for-byte.
    pub code_span: usize,
    /// Decoded positions of the preamble and principal-body instructions whose
    /// simulation states the route template asserts about.
    pub order: &'a CmaddOrderRoles,
    /// Sound identity rewrites selected by the decoded equivalent instruction
    /// forms (see [`cmadd_kept_read_normalizers`]).  Empty for the canonical
    /// object, keeping its expanded tactic byte-identical.
    pub normalizers: &'a [&'static str],
}

fn cmadd_x86_reg(operand: &str) -> Option<String> {
    let text = operand.trim().trim_start_matches('%');
    if text.is_empty()
        || text.contains('[')
        || text.chars().any(char::is_whitespace)
        || text.starts_with('#')
        || text.starts_with('$')
        || text.as_bytes()[0].is_ascii_digit()
    {
        return None;
    }
    let upper = text.to_ascii_uppercase();
    let canonical = match upper.as_str() {
        "AL" | "AH" | "AX" | "EAX" | "RAX" => "RAX",
        "BL" | "BH" | "BX" | "EBX" | "RBX" => "RBX",
        "CL" | "CH" | "CX" | "ECX" | "RCX" => "RCX",
        "DL" | "DH" | "DX" | "EDX" | "RDX" => "RDX",
        "SIL" | "SI" | "ESI" | "RSI" => "RSI",
        "DIL" | "DI" | "EDI" | "RDI" => "RDI",
        "SPL" | "SP" | "ESP" | "RSP" => "RSP",
        "BPL" | "BP" | "EBP" | "RBP" => "RBP",
        "EIP" | "IP" | "RIP" => "RIP",
        _ => {
            let rest = upper.strip_prefix('R')?;
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.is_empty() {
                return None;
            }
            let suffix = &rest[digits.len()..];
            if suffix.is_empty() || matches!(suffix, "D" | "W" | "B") {
                return Some(format!("R{digits}"));
            }
            return None;
        }
    };
    Some(canonical.to_string())
}

fn cmadd_x86_memory_indices(operand: &str) -> Vec<String> {
    let mut indices = Vec::new();
    let Some(open) = operand.find('[') else {
        return indices;
    };
    let Some(close) = operand.rfind(']') else {
        return indices;
    };
    if close <= open {
        return indices;
    }
    for term in operand[open + 1..close].split('+') {
        if let Some((reg, _)) = term.split_once('*') {
            if let Some(reg) = cmadd_x86_reg(reg) {
                if !indices.contains(&reg) {
                    indices.push(reg);
                }
            }
        }
    }
    indices
}

fn cmadd_phase_body<'a>(
    steps: &'a [Step],
    phase: &LoopPhase,
    label: &str,
) -> Result<&'a [Step], String> {
    if phase.head_step >= phase.tail_step || phase.tail_step > steps.len() {
        return Err(format!(
            "the {label} cmadd phase does not name a valid body (head {} tail {} of {})",
            phase.head_step,
            phase.tail_step,
            steps.len()
        ));
    }
    Ok(&steps[phase.head_step..phase.tail_step])
}

fn cmadd_induction_updates(body: &[Step]) -> (Vec<String>, Vec<String>) {
    let mut up = Vec::new();
    let mut down = Vec::new();
    for step in body {
        let Some((reg, direction)) = crate::tools::emit::shape::x86_unit_induction(step) else {
            continue;
        };
        let target = match direction {
            crate::tools::emit::shape::LoopDirection::Up => &mut up,
            crate::tools::emit::shape::LoopDirection::Down => &mut down,
        };
        if !target.contains(&reg) {
            target.push(reg);
        }
    }
    (up, down)
}

fn cmadd_phase_memory_indices(body: &[Step]) -> Vec<String> {
    let mut indices = Vec::new();
    for step in body {
        for operand in &step.operands {
            for reg in cmadd_x86_memory_indices(operand) {
                if !indices.contains(&reg) {
                    indices.push(reg);
                }
            }
        }
    }
    indices
}

/// Decode the three free local register roles of the x86 `cmadd` route from
/// the decoded loop plan and step stream, fail-closed on ambiguity.
///
/// * `i` is the secondary (upward) induction register shared by the principal
///   and tail phases and used as the scaled memory index in both loop bodies;
/// * `h` is the carried accumulator targeted by the principal `adc h, [mem]`,
///   refreshed by `mov h, rdx`, added into `rax` and returned by `mov rax, h`;
/// * `r` is the self-borrow register of the principal `sbb r, r`, consumed by
///   `sub rdx, r`.
///
/// No task or routine name and no object path is consulted.
pub fn cmadd_register_roles(
    arch: &str,
    plan: &LoopPlan,
    steps: &[Step],
) -> Result<CmaddRegisterRoles, String> {
    if arch != "x86" {
        return Err(format!(
            "the cmadd register roles are x86-only, not {arch:?}"
        ));
    }
    if plan.phases.len() != 2 {
        return Err(format!(
            "the cmadd register roles expect two decoded phases, found {}",
            plan.phases.len()
        ));
    }
    let principal = plan.phases.get(plan.principal).ok_or_else(|| {
        format!(
            "the principal phase index {} is out of range",
            plan.principal
        )
    })?;
    let tail_index = (0..plan.phases.len())
        .find(|&idx| idx != plan.principal)
        .ok_or_else(|| "the tail phase is not decoded".to_string())?;
    let tail = &plan.phases[tail_index];
    let principal_body = cmadd_phase_body(steps, principal, "principal")?;
    let tail_body = cmadd_phase_body(steps, tail, "tail")?;

    // i: the upward index register shared by both phases and used in their
    // scaled memory operands.
    let (i_reg, i_direction) = principal.secondary_counter.clone().ok_or_else(|| {
        "the principal cmadd phase has no secondary induction register".to_string()
    })?;
    if i_direction != LoopDirection::Up {
        return Err(format!(
            "the principal cmadd index register {i_reg} moves {i_direction:?}, not up"
        ));
    }
    if i_reg == principal.counter {
        return Err(format!(
            "the principal cmadd index register {i_reg} collides with the loop counter"
        ));
    }
    let tail_uses_i = tail.counter == i_reg
        || tail
            .secondary_counter
            .as_ref()
            .map(|(reg, _)| reg == &i_reg)
            .unwrap_or(false);
    if !tail_uses_i {
        return Err(format!(
            "the tail cmadd phase does not advance the principal index register {i_reg}"
        ));
    }
    let (principal_up, _) = cmadd_induction_updates(principal_body);
    if principal_up != vec![i_reg.clone()] {
        return Err(format!(
            "the principal cmadd body advances upward registers {principal_up:?}, expected only [{i_reg}]"
        ));
    }
    let (tail_up, _) = cmadd_induction_updates(tail_body);
    if tail_up != vec![i_reg.clone()] {
        return Err(format!(
            "the tail cmadd body advances upward registers {tail_up:?}, expected only [{i_reg}]"
        ));
    }
    let principal_indices = cmadd_phase_memory_indices(principal_body);
    if principal_indices != vec![i_reg.clone()] {
        return Err(format!(
            "the principal cmadd body addresses memory through {principal_indices:?}, expected only [{i_reg}]"
        ));
    }
    let tail_indices = cmadd_phase_memory_indices(tail_body);
    if tail_indices != vec![i_reg.clone()] {
        return Err(format!(
            "the tail cmadd body addresses memory through {tail_indices:?}, expected only [{i_reg}]"
        ));
    }

    // h: the accumulator of the principal multiply-accumulate body.
    let mut adc_targets: Vec<String> = Vec::new();
    let mut mov_from_rdx: Vec<String> = Vec::new();
    let mut add_rax_sources: Vec<String> = Vec::new();
    for step in principal_body {
        let first = step.operands.first().and_then(|op| cmadd_x86_reg(op));
        let second = step.operands.get(1).and_then(|op| cmadd_x86_reg(op));
        match step.mnemonic.as_str() {
            "adc" | "adcq" => {
                if let Some(dest) = first {
                    let memory_source = step
                        .operands
                        .get(1)
                        .map(|op| op.contains('['))
                        .unwrap_or(false);
                    if memory_source && !adc_targets.contains(&dest) {
                        adc_targets.push(dest);
                    }
                }
            }
            "mov" | "movq" => {
                if let (Some(dest), Some("RDX")) = (first.as_deref(), second.as_deref()) {
                    if !mov_from_rdx.contains(&dest.to_string()) {
                        mov_from_rdx.push(dest.to_string());
                    }
                }
            }
            "add" | "addq" => {
                if let (Some("RAX"), Some(src)) = (first.as_deref(), second.as_deref()) {
                    if !add_rax_sources.contains(&src.to_string()) {
                        add_rax_sources.push(src.to_string());
                    }
                }
            }
            _ => {}
        }
    }
    if adc_targets.len() != 1 {
        return Err(format!(
            "the principal cmadd body has {} `adc reg, [mem]` accumulator candidates: {adc_targets:?}",
            adc_targets.len()
        ));
    }
    let h = adc_targets.remove(0);
    if mov_from_rdx != vec![h.clone()] {
        return Err(format!(
            "the principal cmadd body refreshes {mov_from_rdx:?} from RDX, expected only [{h}]"
        ));
    }
    if add_rax_sources != vec![h.clone()] {
        return Err(format!(
            "the principal cmadd body adds {add_rax_sources:?} into RAX, expected only [{h}]"
        ));
    }
    let mut returns_to_rax: Vec<String> = Vec::new();
    for step in &steps[principal.tail_step..] {
        if matches!(step.mnemonic.as_str(), "mov" | "movq") {
            let first = step.operands.first().and_then(|op| cmadd_x86_reg(op));
            let second = step.operands.get(1).and_then(|op| cmadd_x86_reg(op));
            if let (Some("RAX"), Some(src)) = (first.as_deref(), second.as_deref()) {
                if !returns_to_rax.contains(&src.to_string()) {
                    returns_to_rax.push(src.to_string());
                }
            }
        }
    }
    if returns_to_rax != vec![h.clone()] {
        return Err(format!(
            "the post-loop cmadd return moves {returns_to_rax:?} into RAX, expected only [{h}]"
        ));
    }
    let carried = plan.carry.as_ref().ok_or_else(|| {
        "the principal cmadd phase has no decoded carried register set".to_string()
    })?;
    if !carried.registers.iter().any(|reg| reg == &h) {
        return Err(format!(
            "the decoded principal carry registers {:?} do not include the accumulator {h}",
            carried.registers
        ));
    }

    // r: the self-borrow temporary materialised by `sbb r, r` and consumed by
    // `sub rdx, r`.
    let mut sbb_self: Vec<String> = Vec::new();
    let mut sub_rdx_sources: Vec<String> = Vec::new();
    for (index, step) in principal_body.iter().enumerate() {
        let first = step.operands.first().and_then(|op| cmadd_x86_reg(op));
        let second = step.operands.get(1).and_then(|op| cmadd_x86_reg(op));
        match step.mnemonic.as_str() {
            "sbb" | "sbbq" => {
                if let (Some(a), Some(b)) = (first.as_deref(), second.as_deref()) {
                    if a == b && !sbb_self.contains(&a.to_string()) {
                        sbb_self.push(a.to_string());
                    }
                }
            }
            "sub" | "subq" => {
                if let (Some("RDX"), Some(src)) = (first.as_deref(), second.as_deref()) {
                    if !sub_rdx_sources.contains(&src.to_string()) {
                        sub_rdx_sources.push(src.to_string());
                    }
                }
            }
            "neg" | "negq" if step.operands.len() == 1 => {
                if let (Some(src), Some(next)) = (first.as_deref(), principal_body.get(index + 1)) {
                    let next_first = next.operands.first().and_then(|op| cmadd_x86_reg(op));
                    let next_second = next.operands.get(1).and_then(|op| cmadd_x86_reg(op));
                    if matches!(next.mnemonic.as_str(), "add" | "addq")
                        && next_first.as_deref() == Some("RDX")
                        && next_second.as_deref() == Some(src)
                        && !sub_rdx_sources.contains(&src.to_string())
                    {
                        sub_rdx_sources.push(src.to_string());
                    }
                }
            }
            _ => {}
        }
    }
    if sbb_self.len() != 1 {
        return Err(format!(
            "the principal cmadd body has {} `sbb r, r` borrow candidates: {sbb_self:?}",
            sbb_self.len()
        ));
    }
    let r = sbb_self.remove(0);
    if sub_rdx_sources != vec![r.clone()] {
        return Err(format!(
            "the principal cmadd body subtracts {sub_rdx_sources:?} from RDX, expected only [{r}]"
        ));
    }
    if !carried.registers.iter().any(|reg| reg == &r) {
        return Err(format!(
            "the decoded principal carry registers {:?} do not include the borrow temporary {r}",
            carried.registers
        ));
    }

    let roles = CmaddRegisterRoles { i: i_reg, h, r };
    roles.validate()?;
    Ok(roles)
}

fn cmadd_op_reg(operand: &str) -> Option<String> {
    cmadd_x86_reg(operand)
}

fn cmadd_op_is_memory(operand: &str) -> bool {
    operand.contains('[') && operand.contains(']')
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CmaddPreambleRole {
    Cmp,
    Cmovb,
    Sub,
    ZeroH,
    Test,
    Branch,
    MovR9,
    LoadRax,
    Mul,
    AddMem,
    MovH,
    MovI,
    DecCounter,
}

fn cmadd_classify_preamble(
    step: &Step,
    registers: &CmaddRegisterRoles,
    counter: &str,
) -> Option<CmaddPreambleRole> {
    let ops = &step.operands;
    let reg = |index: usize| ops.get(index).and_then(|op| cmadd_op_reg(op));
    if let Ok(Some(zeroing)) = state_transition::decode_zeroing_step(step) {
        if zeroing.target.eq_ignore_ascii_case(registers.h.as_str()) {
            return Some(CmaddPreambleRole::ZeroH);
        }
    }
    match step.mnemonic.as_str() {
        "cmp" if ops.len() == 2 => Some(CmaddPreambleRole::Cmp),
        "cmovb" if ops.len() == 2 => Some(CmaddPreambleRole::Cmovb),
        "sub"
            if ops.len() == 2
                && reg(0).as_deref() == Some("RDI")
                && reg(1).as_deref() == Some("RCX") =>
        {
            Some(CmaddPreambleRole::Sub)
        }
        "test" | "testq" if ops.len() == 2 => Some(CmaddPreambleRole::Test),
        "and" | "andq"
            if ops.len() == 2
                && cmadd_64bit_reg(&ops[0]).is_some()
                && cmadd_64bit_reg(&ops[0]) == cmadd_64bit_reg(&ops[1])
                && !cmadd_source_is_immediate_zero(step) =>
        {
            // `and r, r` writes the same value and identical ZF/SF/PF/CF/OF
            // as `test r, r` (AF undefined in both): an equivalent truth test.
            Some(CmaddPreambleRole::Test)
        }
        "je" | "jz" if ops.len() == 1 => Some(CmaddPreambleRole::Branch),
        "mov" | "movq" if ops.len() == 2 => {
            let dest = reg(0)?;
            if dest == "R9" && reg(1).as_deref() == Some("RDX") {
                Some(CmaddPreambleRole::MovR9)
            } else if dest == "RAX" && cmadd_op_is_memory(&ops[1]) {
                Some(CmaddPreambleRole::LoadRax)
            } else if dest == registers.h && reg(1).as_deref() == Some("RDX") {
                Some(CmaddPreambleRole::MovH)
            } else if dest == registers.i && !cmadd_op_is_memory(&ops[1]) && reg(1).is_none() {
                Some(CmaddPreambleRole::MovI)
            } else {
                None
            }
        }
        "mul" if ops.len() == 1 => Some(CmaddPreambleRole::Mul),
        "add"
            if ops.len() == 2
                && cmadd_op_is_memory(&ops[0])
                && reg(1).as_deref() == Some("RAX") =>
        {
            Some(CmaddPreambleRole::AddMem)
        }
        "dec" if ops.len() == 1 && reg(0).as_deref() == Some(counter) => {
            Some(CmaddPreambleRole::DecCounter)
        }
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CmaddBodyRole {
    AdcHMem,
    SbbSelf,
    LoadRax,
    Mul,
    SubRdx,
    SubRdxAdd,
    AddRaxH,
    StoreMem,
    MovH,
    IncI,
    DecCounter,
}

/// Canonical name of a decoded operand only when it is an exact 64-bit
/// register token (a width alias such as `r11d` is rejected: its zero-extending
/// semantics differ from the 64-bit word operation the route assumes).
fn cmadd_64bit_reg(operand: &str) -> Option<String> {
    let canonical = cmadd_x86_reg(operand)?;
    let raw = operand.trim().trim_start_matches('%').to_ascii_uppercase();
    (raw == canonical).then_some(canonical)
}

fn cmadd_immediate_is_zero(operand: &str) -> bool {
    let text = operand
        .trim()
        .trim_start_matches('$')
        .trim_start_matches('#');
    text == "0" || text.eq_ignore_ascii_case("0x0") || text.eq_ignore_ascii_case("0x00")
}

fn cmadd_source_is_immediate_zero(step: &Step) -> bool {
    step.operands
        .get(1)
        .map(|operand| cmadd_immediate_is_zero(operand))
        .unwrap_or(false)
}

fn cmadd_classify_body(
    step: &Step,
    registers: &CmaddRegisterRoles,
    counter: &str,
) -> Option<CmaddBodyRole> {
    let ops = &step.operands;
    let reg = |index: usize| ops.get(index).and_then(|op| cmadd_op_reg(op));
    if let Some((reg, crate::tools::emit::shape::LoopDirection::Up)) =
        crate::tools::emit::shape::x86_unit_induction(step)
    {
        if reg == registers.i {
            return Some(CmaddBodyRole::IncI);
        }
    }
    match step.mnemonic.as_str() {
        "adc" | "adcq"
            if ops.len() == 2
                && reg(0).as_deref() == Some(registers.h.as_str())
                && cmadd_op_is_memory(&ops[1]) =>
        {
            Some(CmaddBodyRole::AdcHMem)
        }
        "sbb" | "sbbq"
            if ops.len() == 2
                && reg(0).as_deref() == Some(registers.r.as_str())
                && reg(1).as_deref() == Some(registers.r.as_str()) =>
        {
            Some(CmaddBodyRole::SbbSelf)
        }
        "mov" | "movq" if ops.len() == 2 => {
            let first = reg(0);
            let second = reg(1);
            if first.as_deref() == Some("RAX") && cmadd_op_is_memory(&ops[1]) {
                Some(CmaddBodyRole::LoadRax)
            } else if cmadd_op_is_memory(&ops[0]) && second.as_deref() == Some("RAX") {
                Some(CmaddBodyRole::StoreMem)
            } else if first.as_deref() == Some(registers.h.as_str())
                && second.as_deref() == Some("RDX")
            {
                Some(CmaddBodyRole::MovH)
            } else {
                None
            }
        }
        "mul" if ops.len() == 1 => Some(CmaddBodyRole::Mul),
        "sub" | "subq"
            if ops.len() == 2
                && reg(0).as_deref() == Some("RDX")
                && reg(1).as_deref() == Some(registers.r.as_str()) =>
        {
            Some(CmaddBodyRole::SubRdx)
        }
        "neg" | "negq" if ops.len() == 1 && reg(0).as_deref() == Some(registers.r.as_str()) => {
            Some(CmaddBodyRole::SubRdx)
        }
        "add" | "addq"
            if ops.len() == 2
                && reg(0).as_deref() == Some("RDX")
                && reg(1).as_deref() == Some(registers.r.as_str()) =>
        {
            Some(CmaddBodyRole::SubRdxAdd)
        }
        "add" | "addq"
            if ops.len() == 2
                && reg(0).as_deref() == Some("RAX")
                && reg(1).as_deref() == Some(registers.h.as_str()) =>
        {
            Some(CmaddBodyRole::AddRaxH)
        }
        "dec" if ops.len() == 1 && reg(0).as_deref() == Some(counter) => {
            Some(CmaddBodyRole::DecCounter)
        }
        _ => None,
    }
}

/// Decode the instruction-order roles of the `cmadd` preamble and principal
/// loop body from the decoded step stream.  Fail closed on any instruction
/// outside the supported role set, a duplicated/missing role, or an ordering
/// the route template's state assertions cannot justify.
///
/// The zeroing idiom that clears the carried accumulator in the preamble is
/// accepted in both decoded forms (`xor h,h` and `mov h,0`); the template does
/// not match that instruction syntactically.
pub fn cmadd_order_roles(
    arch: &str,
    plan: &LoopPlan,
    steps: &[Step],
    registers: &CmaddRegisterRoles,
) -> Result<CmaddOrderRoles, String> {
    if arch != "x86" {
        return Err(format!("the cmadd order roles are x86-only, not {arch:?}"));
    }
    registers.validate()?;
    if plan.phases.len() != 2 {
        return Err(format!(
            "the cmadd order roles expect two decoded phases, found {}",
            plan.phases.len()
        ));
    }
    let principal = plan.phases.get(plan.principal).ok_or_else(|| {
        format!(
            "the principal phase index {} is out of range",
            plan.principal
        )
    })?;
    let first =
        match steps.first() {
            Some(step) if step.mnemonic.starts_with("push") => step,
            _ => return Err(
                "the cmadd order roles expect the trimmed x86 object to start with its entry push"
                    .to_string(),
            ),
        };
    if first.address != 0 {
        return Err(format!(
            "the cmadd entry push is at address {}, expected 0",
            first.address
        ));
    }
    if principal.head_step != 15 {
        return Err(format!(
            "the cmadd preamble must have 14 simulated instructions before the loop head, found {}",
            principal.head_step.saturating_sub(1)
        ));
    }
    if principal.head_step >= principal.tail_step || principal.tail_step > steps.len() {
        return Err(format!(
            "the principal cmadd phase does not name a valid body (head {} tail {} of {})",
            principal.head_step,
            principal.tail_step,
            steps.len()
        ));
    }
    let preamble = &steps[1..principal.head_step];
    let body = &steps[principal.head_step..principal.tail_step];
    if preamble.len() != 14 {
        return Err(format!(
            "the cmadd preamble has {} decoded steps, expected 14",
            preamble.len()
        ));
    }
    let mut roles = Vec::with_capacity(14);
    for step in preamble {
        let role =
            cmadd_classify_preamble(step, registers, &principal.counter).ok_or_else(|| {
                format!(
                    "the cmadd preamble step at address 0x{:x} ({:?}) is not a supported role",
                    step.address, step.mnemonic
                )
            })?;
        roles.push(role);
    }
    let fixed_prefix = [
        CmaddPreambleRole::Cmp,
        CmaddPreambleRole::Cmovb,
        CmaddPreambleRole::Sub,
        CmaddPreambleRole::ZeroH,
        CmaddPreambleRole::Test,
        CmaddPreambleRole::Branch,
    ];
    if roles[..6] != fixed_prefix {
        return Err(format!(
            "the cmadd preamble does not start with the decoded guard prefix: {:?}",
            &roles[..6]
        ));
    }
    if roles[13] != CmaddPreambleRole::Branch {
        return Err(format!(
            "the cmadd preamble does not end with the decoded hightail branch: {:?}",
            roles[13]
        ));
    }
    let movable = [
        CmaddPreambleRole::MovR9,
        CmaddPreambleRole::LoadRax,
        CmaddPreambleRole::Mul,
        CmaddPreambleRole::AddMem,
        CmaddPreambleRole::MovH,
        CmaddPreambleRole::MovI,
        CmaddPreambleRole::DecCounter,
    ];
    let mut seen = vec![false; movable.len()];
    let mut position = |role: CmaddPreambleRole| -> Result<usize, String> {
        let index = movable
            .iter()
            .position(|candidate| *candidate == role)
            .ok_or_else(|| format!("unexpected movable cmadd preamble role {role:?}"))?;
        if seen[index] {
            return Err(format!("duplicate movable cmadd preamble role {role:?}"));
        }
        seen[index] = true;
        let at = roles[6..13]
            .iter()
            .position(|candidate| *candidate == role)
            .ok_or_else(|| format!("missing movable cmadd preamble role {role:?}"))?;
        Ok(7 + at)
    };
    let _preamble_mov_r9 = position(CmaddPreambleRole::MovR9)?;
    let preamble_load_rax = position(CmaddPreambleRole::LoadRax)?;
    let preamble_mul = position(CmaddPreambleRole::Mul)?;
    let preamble_add_mem = position(CmaddPreambleRole::AddMem)?;
    let preamble_mov_h = position(CmaddPreambleRole::MovH)?;
    let preamble_mov_i = position(CmaddPreambleRole::MovI)?;
    let preamble_dec_counter = position(CmaddPreambleRole::DecCounter)?;
    if preamble_add_mem < 10 {
        return Err(format!(
            "the cmadd preamble add-memory step {preamble_add_mem} is before the fixed memory-preservation checkpoint at step 10"
        ));
    }
    // Check the movable window contains exactly these seven roles (no fixed
    // prefix role slipped into it).
    if seen.iter().any(|hit| !hit) {
        return Err("the cmadd preamble is missing a movable role".to_string());
    }
    if preamble_load_rax >= preamble_mul
        || preamble_mul >= preamble_add_mem
        || preamble_mul >= preamble_mov_h
        || preamble_add_mem <= preamble_load_rax
    {
        return Err(format!(
            "the cmadd preamble order cannot be justified: load@{preamble_load_rax} mul@{preamble_mul} add@{preamble_add_mem} mov_h@{preamble_mov_h}"
        ));
    }
    for (offset, role) in roles.iter().enumerate() {
        let step = offset + 1;
        if step > preamble_dec_counter
            && !matches!(
                role,
                CmaddPreambleRole::Branch | CmaddPreambleRole::MovH | CmaddPreambleRole::MovI
            )
        {
            return Err(format!(
                "the cmadd preamble instruction {role:?} at step {step} follows the counter decrement at step {preamble_dec_counter}"
            ));
        }
    }

    let mut body_roles = Vec::with_capacity(10);
    for step in body {
        let role = cmadd_classify_body(step, registers, &principal.counter).ok_or_else(|| {
            format!(
                "the principal cmadd body step at address 0x{:x} ({:?}) is not a supported role",
                step.address, step.mnemonic
            )
        })?;
        body_roles.push(role);
    }
    let body_catalog = [
        CmaddBodyRole::AdcHMem,
        CmaddBodyRole::SbbSelf,
        CmaddBodyRole::LoadRax,
        CmaddBodyRole::Mul,
        CmaddBodyRole::SubRdx,
        CmaddBodyRole::AddRaxH,
        CmaddBodyRole::StoreMem,
        CmaddBodyRole::MovH,
        CmaddBodyRole::IncI,
        CmaddBodyRole::DecCounter,
    ];
    let body_position = |role: CmaddBodyRole| -> Result<usize, String> {
        let mut found = body_roles
            .iter()
            .enumerate()
            .filter(|(_, candidate)| **candidate == role)
            .map(|(index, _)| index + 1);
        let at = found
            .next()
            .ok_or_else(|| format!("missing principal cmadd body role {role:?}"))?;
        if found.next().is_some() {
            return Err(format!("duplicate principal cmadd body role {role:?}"));
        }
        Ok(at)
    };
    let body_adc_h = body_position(CmaddBodyRole::AdcHMem)?;
    let body_sbb = body_position(CmaddBodyRole::SbbSelf)?;
    let body_load_rax = body_position(CmaddBodyRole::LoadRax)?;
    let body_mul = body_position(CmaddBodyRole::Mul)?;
    let body_sub_rdx = body_position(CmaddBodyRole::SubRdx)?;
    let body_sub_pair_add = body_roles
        .iter()
        .enumerate()
        .filter(|(_, role)| **role == CmaddBodyRole::SubRdxAdd)
        .map(|(index, _)| index + 1)
        .next();
    let body_add_rax_h = body_position(CmaddBodyRole::AddRaxH)?;
    let body_store = body_position(CmaddBodyRole::StoreMem)?;
    let body_mov_h = body_position(CmaddBodyRole::MovH)?;
    let body_inc_i = body_position(CmaddBodyRole::IncI)?;
    let body_dec_counter = body_position(CmaddBodyRole::DecCounter)?;
    for role in body_catalog {
        let _ = body_position(role)?;
    }
    if body_roles.len() != body_catalog.len() + usize::from(body_sub_pair_add.is_some()) {
        return Err(format!(
            "the principal cmadd body has {} decoded steps for {} roles",
            body_roles.len(),
            body_catalog.len() + usize::from(body_sub_pair_add.is_some())
        ));
    }
    // The paired form must be exactly `neg r` immediately followed by
    // `add rdx, r`; the single-instruction form must be `sub rdx, r` without a
    // stray pair add.
    let sub_step = &body[body_sub_rdx - 1];
    match body_sub_pair_add {
        Some(pair) => {
            if pair != body_sub_rdx + 1
                || !matches!(sub_step.mnemonic.as_str(), "neg" | "negq")
                || !matches!(body[pair - 1].mnemonic.as_str(), "add" | "addq")
            {
                return Err(
                    "the principal cmadd body neg/add borrow encoding is not the adjacent pair"
                        .to_string(),
                );
            }
        }
        None => {
            if !matches!(sub_step.mnemonic.as_str(), "sub" | "subq") {
                return Err(
                    "the principal cmadd body borrow step is not a single sub rdx, r".to_string(),
                );
            }
        }
    }
    if !(body_adc_h < body_sbb
        && body_load_rax < body_mul
        && body_mul < body_sub_rdx
        && body_sbb < body_sub_rdx
        && body_sub_rdx < body_add_rax_h
        && body_sub_pair_add.map_or(true, |pair| pair < body_add_rax_h)
        && body_add_rax_h < body_store
        && body_sub_rdx < body_mov_h
        && body_add_rax_h < body_mov_h
        && body_inc_i < body_dec_counter)
    {
        return Err(format!(
            "the principal cmadd body order cannot be justified: adc@{body_adc_h} sbb@{body_sbb} load@{body_load_rax} mul@{body_mul} sub@{body_sub_rdx} add@{body_add_rax_h} store@{body_store} mov_h@{body_mov_h} inc@{body_inc_i} dec@{body_dec_counter}"
        ));
    }
    for (index, role) in body_roles.iter().enumerate() {
        let step = index + 1;
        if step > body_dec_counter && !matches!(role, CmaddBodyRole::MovH) {
            return Err(format!(
                "the principal cmadd instruction {role:?} at step {step} follows the counter decrement at step {body_dec_counter}"
            ));
        }
    }
    Ok(CmaddOrderRoles {
        preamble_load_rax,
        preamble_mul,
        preamble_add_mem,
        preamble_mov_h,
        preamble_mov_i,
        preamble_dec_counter,
        body_adc_h,
        body_sbb,
        body_load_rax,
        body_mul,
        body_sub_rdx,
        body_add_rax_h,
        body_store,
        body_mov_h,
        body_inc_i,
        body_dec_counter,
        body_len: body.len(),
        body_sub_pair_add,
    })
}

fn cmadd_m1_state(step: usize) -> String {
    if step == 14 {
        "s0".to_string()
    } else {
        format!("q{step}")
    }
}

fn cmadd_s_state(step: usize) -> String {
    format!("s{step}")
}

/// The destination-limb memory component read by the principal `adc` and
/// written by the principal `store`.  It is built from the decoded statement
/// roles, matching the operand expression the template already uses for every
/// destination-limb access.
fn cmadd_body_memory_component(roles: &CmaddRoles) -> String {
    format!(
        "`(memory :> bytes64 (word_add (word {z}) (word (8 * (MIN {p} {n} - (i + 1))))))`",
        z = roles.z,
        p = roles.p,
        n = roles.n
    )
}

/// Normalize destination-limb reads at the pre-`adc` states back to the
/// body-entry state `s0` using the sound read-preservation equalities emitted
/// by `X86_STEP_KEEP_TAC`.  The equalities are found in the goal context by
/// shape, never by label or assumption order; if no direct `s_k = s_0` rule is
/// present the rewrite simply leaves the term unchanged and the canonical
/// lookup fails closed.
fn cmadd_body_read_normalization(roles: &CmaddRoles, adc_h: usize) -> String {
    let component = format!(
        "(memory :> bytes64 (word_add (word {z}) (word (8 * (MIN {p} {n} - (i + 1))))))",
        z = roles.z,
        p = roles.p,
        n = roles.n
    );
    let reads = (0..adc_h)
        .map(|state| format!("`read {component} s{state}`"))
        .collect::<Vec<_>>()
        .join("; ");
    format!(
        "(fun g ->\n  let (asl, _) = g in\n  let reads = [{reads}] in\n  let nreads = List.length reads in\n  let idx t =\n    let rec go k = function\n      | [] -> nreads\n      | x :: xs -> if aconv t x then k else go (k + 1) xs in\n    go 0 reads in\n  let rules =\n    List.map snd (List.filter (fun (_, th) ->\n      try\n        let (l, r) = dest_eq (concl th) in\n        let a = idx l and b = idx r in\n        a < nreads && b < nreads && b = 0 && a > 0\n      with _ -> false) asl) in\n  let rule th = try REWRITE_RULE rules th with _ -> th in\n  (RULE_ASSUM_TAC rule THEN CONV_TAC (REWRITE_CONV rules)) g)"
    )
}

/// The principal-body stepping tactic.  For the canonical schedule (and any
/// schedule whose `adc` is the first body instruction) this is exactly the
/// original batched `X86_VSTEPS_KEEP_TAC` call, so the canonical emitted answer
/// stays byte-identical.  If a schedule reordering moves the `adc` later, the
/// instructions before it still cannot write the destination limb (the store
/// is ordered after the `add`/`sub`/`sbb`/`adc` chain), so the destination-limb
/// read at the `adc` input state is equal to the body-entry `s0` read the
/// template's canonical lookups expect.  Stepping each pre-`adc` instruction
/// with that memory component in the preservation list makes
/// `X86_STEP_KEEP_TAC` emit the sound read-preservation equation, and the
/// post-step pass rewrites the stale `read ... s_k` terms in the stepped
/// assumptions and goal to `s0` so the existing exact lookups see the same
/// canonical state reads as the original schedule.  If the component is not
/// orthogonal to a write, the conversion fails closed.
fn cmadd_body_steps(order: &CmaddOrderRoles, roles: &CmaddRoles) -> String {
    if order.body_adc_h <= 1 {
        return format!(
            "X86_VSTEPS_KEEP_TAC @@CMADD_EXEC@@ CMADD_REGS (1--{})",
            order.body_len
        );
    }
    let memory = cmadd_body_memory_component(roles);
    let mut steps = String::new();
    for step in 1..=order.body_len {
        if step > 1 {
            steps.push_str(" THEN\n ");
        }
        if step < order.body_adc_h {
            steps.push_str(&format!(
                "X86_STEP_KEEP_TAC @@CMADD_EXEC@@ \"s{step}\" (CMADD_REGS @ [{memory}])"
            ));
        } else {
            steps.push_str(&format!(
                "X86_STEP_KEEP_TAC @@CMADD_EXEC@@ \"s{step}\" CMADD_REGS"
            ));
        }
    }
    steps
}

/// The sound identity rewrites the emitted `X86_STEP_KEEP_TAC` needs for the
/// decoded equivalent instruction forms.  `test r, r` keeps its value without a
/// write; `and r, r` writes `word_and x x`, which `WORD_AND_REFL` reduces to
/// `x`.  `and r, 0` writes `word_and x (word 0)`, which `WORD_AND_0` reduces to
/// `word 0`; `sub r, r` writes `word_sub x x`, which `WORD_SUB_REFL` reduces to
/// `word 0`.  Only forms actually present in the decoded steps are returned; the
/// canonical object yields an empty list and the emitted bytes are unchanged.
pub fn cmadd_kept_read_normalizers(steps: &[Step]) -> Result<Vec<&'static str>, String> {
    let mut lemmas: Vec<&'static str> = Vec::new();
    let mut push = |lemma: &'static str| {
        if !lemmas.contains(&lemma) {
            lemmas.push(lemma);
        }
    };
    for step in steps {
        let mnemonic = step.mnemonic.trim().to_ascii_lowercase();
        if matches!(mnemonic.as_str(), "and" | "andq") && step.operands.len() == 2 {
            if let (Some(left), Some(right)) = (
                cmadd_64bit_reg(&step.operands[0]),
                cmadd_64bit_reg(&step.operands[1]),
            ) {
                if left == right {
                    push("WORD_AND_REFL");
                    continue;
                }
            }
            if cmadd_64bit_reg(&step.operands[0]).is_some()
                && cmadd_immediate_is_zero(&step.operands[1])
            {
                push("WORD_AND_0");
            }
            continue;
        }
        if let Ok(Some(effect)) = state_transition::decode_zeroing_step(step) {
            let dest_is_64 = step
                .operands
                .first()
                .and_then(|operand| cmadd_64bit_reg(operand))
                .is_some();
            if dest_is_64 {
                match effect.idiom {
                    state_transition::ZeroingIdiom::SelfSub => push("WORD_SUB_REFL"),
                    state_transition::ZeroingIdiom::AndZero => push("WORD_AND_0"),
                    _ => {}
                }
            }
        }
    }
    Ok(lemmas)
}

/// Parse a committed script of `let ... ;;` phrases into the exact `let ... in`
/// chain the answer needs.
///
/// The script is the source bytes with each top-level phrase terminator ` in`
/// written as `;;`.  Every phrase's text is otherwise preserved verbatim,
/// including internal newlines and any blank lines between phrases; the parser
/// refuses an unterminated phrase or a non-`let` line after the first phrase so
/// a malformed script cannot silently change the emitted answer.
pub fn let_chain_from_script(script: &str) -> Result<String, String> {
    let lines: Vec<&str> = script.split_inclusive('\n').collect();
    let mut index = 0;
    // The script header is a leading comment; the first phrase starts at the
    // first line beginning with `let `.
    while index < lines.len() && !lines[index].starts_with("let ") {
        index += 1;
    }
    if index == lines.len() {
        return Err("script contains no `let` phrase".to_string());
    }
    let mut out = String::new();
    while index < lines.len() {
        let line = lines[index];
        if !line.starts_with("let ") {
            return Err(format!(
                "expected a top-level `let` phrase at line {}, found {line:?}",
                index + 1
            ));
        }
        let mut block = String::new();
        loop {
            if index >= lines.len() {
                return Err("unterminated `let` phrase (missing `;;`)".to_string());
            }
            let line = lines[index];
            index += 1;
            let (body, newline) = match line.strip_suffix('\n') {
                Some(body) => (body, "\n"),
                None => (line, ""),
            };
            if let Some(body) = body.strip_suffix(";;") {
                block.push_str(body);
                let _ = newline;
                break;
            }
            block.push_str(line);
        }
        out.push_str(&block);
        out.push_str(" in\n");
        // Preserve blank lines between phrases as they appear in the script.
        while index < lines.len() && lines[index].trim().is_empty() {
            out.push_str(lines[index]);
            index += 1;
        }
    }
    Ok(out)
}

fn read_script(repo: &Path, rel: &str) -> Result<String, String> {
    let path = repo.join(rel);
    fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Inline a committed library script as its exact `let ... in` chain.
pub fn cmadd_library_from_repo(repo: &Path, rel: &str) -> Result<String, String> {
    let source = read_script(repo, rel)?;
    let_chain_from_script(&source)
}

/// Inline the library script with the committed `CMADD_REGS` phrase replaced
/// by the typed decoded kept-read frame (XCII.692).
///
/// Exactly one top-level `let CMADD_REGS = [...] ;;` phrase must exist; an
/// absent or duplicated phrase is a typed refusal.  For the original role
/// assignment the rendered phrase is byte-identical to the committed line, so
/// the original answer remains unchanged.
pub fn cmadd_library_with_frame_from_repo(
    repo: &Path,
    frame: &CmaddKeptReadFrame,
) -> Result<String, String> {
    cmadd_library_with_frame_and_normalizers_from_repo(repo, frame, &[])
}

/// Inline the library script with both the typed decoded kept-read frame and
/// the sound identity rewrites needed by decoded equivalent instruction forms
/// (see [`cmadd_kept_read_normalizers`]).  With an empty `normalizers` list the
/// output is byte-identical to [`cmadd_library_with_frame_from_repo`].
pub fn cmadd_library_with_frame_and_normalizers_from_repo(
    repo: &Path,
    frame: &CmaddKeptReadFrame,
    normalizers: &[&str],
) -> Result<String, String> {
    let source = read_script(repo, CMADD_LIBRARY_SCRIPT)?;
    let rendered = frame.render_definition()?;
    let replace_assume = |line: &str| -> Result<Option<String>, String> {
        let (body, ending) = if let Some(body) = line.strip_suffix("\r\n") {
            (body, "\r\n")
        } else if let Some(body) = line.strip_suffix('\n') {
            (body, "\n")
        } else {
            (line, "")
        };
        if body == "           ASSUME_TAC th'') regs THEN" {
            let mut rewrites = normalizers.to_vec();
            rewrites.sort_unstable();
            rewrites.dedup();
            return Ok(Some(format!(
                "           ASSUME_TAC (REWRITE_RULE[{}] th'')) regs THEN{ending}",
                rewrites.join("; ")
            )));
        }
        Ok(None)
    };
    let mut out = String::with_capacity(source.len());
    let mut replaced = 0usize;
    let mut normalised = 0usize;
    let mut extended_word_conv = 0usize;
    for line in source.split_inclusive('\n') {
        let (body, ending) = if let Some(body) = line.strip_suffix("\r\n") {
            (body, "\r\n")
        } else if let Some(body) = line.strip_suffix('\n') {
            (body, "\n")
        } else {
            (line, "")
        };
        if body.starts_with("let CMADD_REGS = ") && body.ends_with(";;") {
            out.push_str(&rendered);
            out.push_str(ending);
            replaced += 1;
        } else if !normalizers.is_empty() && replace_assume(line)?.is_some() {
            let replacement = replace_assume(line)?.unwrap();
            out.push_str(&replacement);
            normalised += 1;
        } else {
            out.push_str(line);
            if body == "let () = Printexc.record_backtrace true;;"
                && normalizers.contains(&"WORD_AND_0")
            {
                // The prelude's ASSEMBLER_SIMPLIFY_TAC rewrites WORD_XOR_REFL,
                // WORD_AND_REFL and WORD_SUB_REFL but not WORD_AND_0.  Add it as
                // an extra word conversion so a decoded `and r,0` state update
                // reduces to `word 0` during symbolic stepping, exactly as the
                // canonical `xor r,r` form does.  Emitted only for objects that
                // actually contain the and-zero form.
                out.push_str(
                    "let () = extra_word_CONV := (GEN_REWRITE_CONV I (CONJUNCTS WORD_AND_0)) :: !extra_word_CONV;;\n",
                );
                extended_word_conv += 1;
            }
        }
    }
    if !normalizers.is_empty() && normalizers.contains(&"WORD_AND_0") && extended_word_conv != 1 {
        return Err(format!(
            "the cmadd library script must initialize the backtrace exactly once for extra_word_CONV, found {extended_word_conv}"
        ));
    }
    if replaced != 1 {
        return Err(format!(
            "the cmadd library script must define CMADD_REGS exactly once, found {replaced}"
        ));
    }
    if !normalizers.is_empty() && normalised != 1 {
        return Err(format!(
            "the cmadd library script must define X86_STEP_KEEP_TAC's assume step exactly once, found {normalised}"
        ));
    }
    let_chain_from_script(&out)
}

fn hex_offset(name: &str, value: i64) -> Result<String, String> {
    if value < 0 {
        return Err(format!("{name} offset is negative: {value}"));
    }
    Ok(format!("{value:x}"))
}

fn cmadd_code_span(code_span: usize) -> Result<usize, String> {
    if code_span == 0 {
        return Err(
            "the cmadd code span is zero or unavailable; a concrete statement nonoverlapping span is required"
                .to_string(),
        );
    }
    if code_span > CMADD_MAX_CODE_SPAN {
        return Err(format!(
            "the cmadd code span {code_span} exceeds the accepted maximum {CMADD_MAX_CODE_SPAN}"
        ));
    }
    Ok(code_span)
}

/// The span-specific nonoverlapping bound phrase for a decoded span other than
/// 128.  It is inserted into the answer's outer `let ... in` chain so the
/// expanded route tactic can use `CMADD_NO_BOUND_SPAN` in place of the
/// committed `CMADD_NO_BOUND` (which hard-codes span 128).  The proof mirrors
/// the committed lemma and uses the same prelude theorem
/// `NONOVERLAPPING_IMP_SMALL_2`.
pub fn cmadd_span_bound_lemma(code_span: usize) -> Result<String, String> {
    let span = cmadd_code_span(code_span)?;
    let text = r#"let CMADD_NO_BOUND_SPAN = prove
 (`!pc z p:num.
     nonoverlapping_modulo (2 EXP 64) (pc,@SPAN@) (z,8 * p) /\ 0 < p
     ==> 8 * p < 2 EXP 64`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `@SPAN@ + 8 * p <= 2 EXP 64` ASSUME_TAC THENL
   [ MATCH_MP_TAC (ISPECL [`2 EXP 64`; `pc:num`; `@SPAN@`; `z:num`; `8 * p`] NONOVERLAPPING_IMP_SMALL_2) THEN
     REPEAT CONJ_TAC THENL
      [ FIRST_ASSUM ACCEPT_TAC ;
        CONV_TAC NUM_REDUCE_CONV ;
        CONV_TAC NUM_REDUCE_CONV ;
        ASM_ARITH_TAC ] ;
     ASM_ARITH_TAC ]) in
"#;
    Ok(text.replace("@SPAN@", &span.to_string()))
}

/// Expand the committed route template with the decoded roles, execution
/// constant and control-flow offsets.
pub fn cmadd_route_tactic_from_repo(
    repo: &Path,
    params: &CmaddTacticParams<'_>,
) -> Result<String, String> {
    let template = read_script(repo, CMADD_TACTIC_TEMPLATE)?;
    let span = cmadd_code_span(params.code_span)?;
    let roles = params.roles;
    let registers = params.registers;
    registers.validate()?;
    let bound_lemma = if span == structured_answer::COMMITTED_LIBRARY_SPAN {
        "CMADD_NO_BOUND"
    } else {
        "CMADD_NO_BOUND_SPAN"
    };
    let replacements = [
        ("@@CMADD_P@@", roles.p.as_str()),
        ("@@CMADD_Z@@", roles.z.as_str()),
        ("@@CMADD_C@@", roles.c.as_str()),
        ("@@CMADD_N@@", roles.n.as_str()),
        ("@@CMADD_X@@", roles.x.as_str()),
        ("@@CMADD_D@@", roles.d.as_str()),
        ("@@CMADD_A@@", roles.a.as_str()),
        ("@@CMADD_I@@", registers.i.as_str()),
        ("@@CMADD_H@@", registers.h.as_str()),
        ("@@CMADD_R@@", registers.r.as_str()),
        ("@@CMADD_NO_BOUND@@", bound_lemma),
    ];
    for (placeholder, _) in replacements {
        if !template.contains(placeholder) {
            return Err(format!(
                "the cmadd route template is missing placeholder {placeholder}"
            ));
        }
    }
    let order = params.order;
    let canonical_preamble = order.preamble_load_rax == 8
        && order.preamble_mul == 9
        && order.preamble_add_mem == 10
        && order.preamble_mov_h == 11
        && order.preamble_mov_i == 12
        && order.preamble_dec_counter == 13;
    // With the canonical preamble order the PINIT final state has exactly the
    // original assumption profile and `ASM_REWRITE_TAC[]` closes it.  When a
    // schedule reordering moves a preamble instruction, x86 stepping updates
    // every earlier state assumption into the new state, so the full
    // assumption list carries hundreds of intermediate state equalities and
    // rewriting with all of them diverges.  Restrict the rewrite rules to the
    // final-state facts and labeled facts while leaving every assumption in
    // the goal context for the rest of the proof.
    let pinit_final_rewrite = if canonical_preamble {
        "ASM_REWRITE_TAC[]".to_string()
    } else {
        r#"(fun (asl,w) ->
   let old = List.map (fun i -> mk_var("s" ^ string_of_int i, `:x86state`)) [0;1;2;3;4;5;6;7;8;9;10;11;12;13] in
   let keep (nm,th) =
     let tm = concl th in
     let has_old = List.exists (fun v -> vfree_in v tm) old in
     nm <> "" || not has_old in
   REWRITE_TAC (map snd (List.filter keep asl)) (asl,w))"#
            .to_string()
    };
    let m1_zf_sim = if order.preamble_dec_counter == 13 {
        String::new()
    } else {
        "VAL_WORD_0; WORD_SUB_REFL; WORD_ZX_1; VAL_WORD_1".to_string()
    };
    let body_steps = cmadd_body_steps(order, roles);
    let body_norm = if order.body_adc_h <= 1 {
        String::new()
    } else {
        format!(
            "{} THEN\n ",
            cmadd_body_read_normalization(roles, order.body_adc_h)
        )
    };
    let body_final_s = cmadd_s_state(order.body_len);
    let body_sub_rel_prep = if order.body_sub_pair_add.is_some() {
        let sub_in = cmadd_s_state(order.body_sub_rdx - 1);
        let movh_in = cmadd_s_state(order.body_mov_h - 1);
        format!(
            "SUBGOAL_THEN `read RDX {movh_in} = word_sub (read RDX {sub_in}) (read {r} {sub_in})` (LABEL_TAC \"SUBREL_PAIR\") THENL [ ASM_REWRITE_TAC[WORD_NEG_NEG] THEN CONV_TAC WORD_RULE ; ALL_TAC ] THEN ",
            r = registers.r.as_str()
        )
    } else {
        String::new()
    };
    let order_replacements: [(&str, String); 19] = [
        ("@@CMADD_PINIT_FINAL_REWRITE@@", pinit_final_rewrite),
        ("@@CMADD_BODY_FINAL_S@@", body_final_s),
        ("@@CMADD_BODY_SUB_REL_PREP@@", body_sub_rel_prep),
        ("@@CMADD_M1_ZF_SIM@@", m1_zf_sim),
        ("@@CMADD_BODY_STEPS@@", body_steps),
        ("@@CMADD_BODY_NORM@@", body_norm),
        (
            "@@CMADD_M1_DEC_STATE@@",
            cmadd_m1_state(order.preamble_dec_counter),
        ),
        (
            "@@CMADD_SRC_X_Q@@",
            cmadd_m1_state(order.preamble_load_rax - 1),
        ),
        (
            // The template preserves the destination limb at the fixed
            // preamble checkpoint step 10.  For any decoded add-memory step
            // at or after it, HOL's state simplification canonicalises the
            // pre-add destination read back to the boundary before step 10
            // (the original add is at step 10, so this is byte-identical).
            "@@CMADD_PRE_ADD_Q@@",
            cmadd_m1_state(9),
        ),
        (
            "@@CMADD_PRE_DEC_Q@@",
            cmadd_m1_state(order.preamble_dec_counter - 1),
        ),
        (
            "@@CMADD_SRC_X_S@@",
            cmadd_s_state(order.preamble_load_rax - 1),
        ),
        ("@@CMADD_PRE_ADD_S@@", cmadd_s_state(9)),
        (
            "@@CMADD_BODY_SRC_X@@",
            cmadd_s_state(order.body_load_rax - 1),
        ),
        ("@@CMADD_BODY_MUL_IN@@", cmadd_s_state(order.body_mul - 1)),
        (
            "@@CMADD_BODY_SUB_IN@@",
            cmadd_s_state(order.body_sub_rdx - 1),
        ),
        (
            "@@CMADD_BODY_ADD_IN@@",
            cmadd_s_state(order.body_add_rax_h - 1),
        ),
        (
            "@@CMADD_BODY_STORE_IN@@",
            cmadd_s_state(order.body_store - 1),
        ),
        ("@@CMADD_BODY_STORE_OUT@@", cmadd_s_state(order.body_store)),
        (
            "@@CMADD_BODY_MOVH_IN@@",
            cmadd_s_state(order.body_mov_h - 1),
        ),
    ];
    for (placeholder, _) in &order_replacements {
        if !template.contains(placeholder) {
            return Err(format!(
                "the cmadd route template is missing placeholder {placeholder}"
            ));
        }
    }
    let mut text = template;
    for (placeholder, value) in replacements {
        text = text.replace(placeholder, value);
    }
    for (placeholder, value) in &order_replacements {
        text = text.replace(placeholder, value);
    }
    let exec = params.exec;
    let head = hex_offset("principal head", params.principal_head)?;
    let test = hex_offset("principal test", params.principal_test)?;
    let tail_head = hex_offset("tail head", params.tail_head)?;
    let tail_test = hex_offset("tail test", params.tail_test)?;
    let guard_target = hex_offset("guard target", params.guard_target)?;
    // The template's two `read RIP` checkpoints state the decoded test offsets
    // as decimal numerals; keep them decoded rather than literal so shortened
    // variants match while the original expands to the same bytes (117 / 78).
    let test_dec = params.principal_test.to_string();
    let tail_test_dec = params.tail_test.to_string();
    let dynamic = [
        ("@@CMADD_EXEC@@", exec),
        ("@@CMADD_HEAD@@", head.as_str()),
        ("@@CMADD_TEST@@", test.as_str()),
        ("@@CMADD_TAIL_HEAD@@", tail_head.as_str()),
        ("@@CMADD_TAIL_TEST@@", tail_test.as_str()),
        ("@@CMADD_TRIP@@", guard_target.as_str()),
        ("@@CMADD_TEST_DEC@@", test_dec.as_str()),
        ("@@CMADD_TAIL_TEST_DEC@@", tail_test_dec.as_str()),
        ("@@CMADD_ZEROING_REWRITE_TAC@@", "ASM_REWRITE_TAC[]"),
    ];
    for (placeholder, value) in dynamic {
        text = text.replace(placeholder, value);
    }
    if text.contains("@@CMADD_") {
        return Err("route template still contains an unexpanded placeholder".to_string());
    }
    Ok(text)
}

/// Compose the `cmadd` `MIN p n = 1` helper library from the typed primitive
/// operators in `cmadd_primitives.rs`.
///
/// The primitives are the single source of the helper text; no committed
/// script is read at emit time and no second copy of the proof text exists.
pub fn cmadd_m1_library() -> Result<String, String> {
    render_cmadd_bindings(CmaddPrimitive::ALL)
}

/// Assemble the complete judged answer from the two libraries, the
/// role-bound register lists and the expanded route tactic.
///
/// The layout matches the verified XCII.634 artifact byte for byte:
///
/// ```text
/// (
/// <library let..in chain>
/// (
///
/// <m1 library let..in chain>
/// <role-bound register lists>
/// let bridge_notes_enabled = ref false
/// in
/// (fun g -> try (<tactic>) g with ...)
/// )
///
/// A decoded span other than [`structured_answer::COMMITTED_LIBRARY_SPAN`]
/// inserts the proved span-specific `CMADD_NO_BOUND_SPAN` phrase between the
/// m1 library and the register lists.
/// ```
///
/// The assembly is delegated to the typed construction operators in
/// [`super::structured_answer`] and the typed primitives in
/// [`super::cmadd_primitives`].  Every refusal (unexpanded placeholder,
/// mismatched span bound lemma, malformed role, empty part) is fail-closed.
pub fn cmadd_assembled_answer_from_repo(
    repo: &Path,
    roles: &CmaddRoles,
    tactic: &str,
    code_span: usize,
) -> Result<String, String> {
    // Compatibility entry point for callers that hold only the expanded
    // tactic.  The production emitter passes the decoded frame explicitly via
    // `cmadd_assembled_answer_with_frame_from_repo`; here the register tokens
    // in the expanded tactic determine the frame (byte-identical for the
    // original roles, and widened for tactics that use other roles).
    match CmaddKeptReadFrame::from_tactic_tokens(tactic) {
        Ok(frame) => assemble_cmadd_answer(repo, roles, &frame, &[], tactic, code_span),
        Err(_) => {
            // Tactic-shaped validation errors (e.g. an unexpanded placeholder)
            // must still be reported by the structured assembly, not masked by
            // a frame-token refusal: keep the committed library and let the
            // structured answer validate the tactic.
            let span = cmadd_code_span(code_span)?;
            let library = cmadd_library_from_repo(repo, CMADD_LIBRARY_SCRIPT)?;
            assemble_cmadd_parts(library, roles, tactic, span)
        }
    }
}

/// Assemble the complete judged `cmadd` answer using a typed decoded
/// kept-read frame instead of the library's fixed `CMADD_REGS` list.
///
/// The registers are validated and the frame must contain every role register;
/// the library's committed `CMADD_REGS` phrase is replaced from the frame.  All
/// other parts of the answer (helper library, register lists, span bound,
/// wrapper) are unchanged, so the original assignment keeps the exact
/// committed bytes.
pub fn cmadd_assembled_answer_with_frame_from_repo(
    repo: &Path,
    roles: &CmaddRoles,
    registers: &CmaddRegisterRoles,
    frame: &CmaddKeptReadFrame,
    tactic: &str,
    code_span: usize,
) -> Result<String, String> {
    cmadd_assembled_answer_with_frame_and_normalizers_from_repo(
        repo,
        roles,
        registers,
        frame,
        &[],
        tactic,
        code_span,
    )
}

/// Assemble a complete cmadd answer using the decoded kept-read frame and the
/// decoded equivalent-instruction normalizer lemmas.  With an empty
/// `normalizers` list the bytes are identical to
/// [`cmadd_assembled_answer_with_frame_from_repo`].
#[allow(clippy::too_many_arguments)]
pub fn cmadd_assembled_answer_with_frame_and_normalizers_from_repo(
    repo: &Path,
    roles: &CmaddRoles,
    registers: &CmaddRegisterRoles,
    frame: &CmaddKeptReadFrame,
    normalizers: &[&str],
    tactic: &str,
    code_span: usize,
) -> Result<String, String> {
    registers.validate()?;
    frame.validate_for(registers)?;
    assemble_cmadd_answer(repo, roles, frame, normalizers, tactic, code_span)
}

fn assemble_cmadd_answer(
    repo: &Path,
    roles: &CmaddRoles,
    frame: &CmaddKeptReadFrame,
    normalizers: &[&str],
    tactic: &str,
    code_span: usize,
) -> Result<String, String> {
    let span = cmadd_code_span(code_span)?;
    let library = cmadd_library_with_frame_and_normalizers_from_repo(repo, frame, normalizers)?;
    assemble_cmadd_parts(library, roles, tactic, span)
}

fn assemble_cmadd_parts(
    library: String,
    roles: &CmaddRoles,
    tactic: &str,
    span: usize,
) -> Result<String, String> {
    let helper_library = cmadd_m1_library()?;
    let span_bound = structured_answer::SpanBoundOperator::select(span, cmadd_span_bound_lemma)?;
    let register_lists = structured_answer::RoleBoundRegisterLists::from_roles(roles);
    structured_answer::StructuredAnswer::new(
        library,
        helper_library,
        span_bound,
        register_lists,
        tactic,
    )
    .render()
}

#[cfg(test)]
mod substitution_tests {
    use super::*;

    fn step(mnemonic: &str, operands: &[&str]) -> Step {
        Step::new(
            0,
            mnemonic,
            operands.iter().map(|operand| operand.to_string()).collect(),
        )
    }

    fn registers() -> CmaddRegisterRoles {
        CmaddRegisterRoles {
            i: "R10".to_string(),
            h: "R11".to_string(),
            r: "RBX".to_string(),
        }
    }

    #[test]
    fn preamble_accepts_test_and_equivalent_self_and_only() {
        let registers = registers();
        for mnemonic in ["test", "testq", "and", "andq"] {
            assert_eq!(
                cmadd_classify_preamble(&step(mnemonic, &["rdi", "rdi"]), &registers, "RDI"),
                Some(CmaddPreambleRole::Test),
                "{mnemonic} rdi,rdi is the equivalent truth test"
            );
        }
        assert_eq!(
            cmadd_classify_preamble(&step("xor", &["r11", "r11"]), &registers, "RDI"),
            Some(CmaddPreambleRole::ZeroH)
        );
        assert_eq!(
            cmadd_classify_preamble(&step("and", &["r11", "0"]), &registers, "RDI"),
            Some(CmaddPreambleRole::ZeroH)
        );
        // Non-equivalent or wrong-width forms are refused as a truth test.
        assert_eq!(
            cmadd_classify_preamble(&step("and", &["rdi", "0"]), &registers, "RDI"),
            None
        );
        assert_eq!(
            cmadd_classify_preamble(&step("and", &["rdi", "rsi"]), &registers, "RDI"),
            None
        );
        assert_eq!(
            cmadd_classify_preamble(&step("and", &["edi", "edi"]), &registers, "RDI"),
            None
        );
        assert_eq!(
            cmadd_classify_preamble(&step("and", &["rdi", "0xff"]), &registers, "RDI"),
            None
        );
    }

    #[test]
    fn body_accepts_unit_lea_and_neg_add_borrow_encoding_only() {
        let registers = registers();
        assert_eq!(
            cmadd_classify_body(&step("lea", &["r10", "[r10+1]"]), &registers, "RDI"),
            Some(CmaddBodyRole::IncI)
        );
        assert_eq!(
            cmadd_classify_body(&step("inc", &["r10"]), &registers, "RDI"),
            Some(CmaddBodyRole::IncI)
        );
        assert_eq!(
            cmadd_classify_body(&step("lea", &["r10", "[r10-1]"]), &registers, "RDI"),
            None
        );
        assert_eq!(
            cmadd_classify_body(&step("lea", &["r11", "[r11+1]"]), &registers, "RDI"),
            None
        );
        assert_eq!(
            cmadd_classify_body(&step("lea", &["r10", "[r11+1]"]), &registers, "RDI"),
            None
        );
        assert_eq!(
            cmadd_classify_body(&step("lea", &["r10", "[r10+2]"]), &registers, "RDI"),
            None
        );
        assert_eq!(
            cmadd_classify_body(&step("neg", &["rbx"]), &registers, "RDI"),
            Some(CmaddBodyRole::SubRdx)
        );
        assert_eq!(
            cmadd_classify_body(&step("negq", &["rbx"]), &registers, "RDI"),
            Some(CmaddBodyRole::SubRdx)
        );
        assert_eq!(
            cmadd_classify_body(&step("neg", &["rcx"]), &registers, "RDI"),
            None
        );
        assert_eq!(
            cmadd_classify_body(&step("add", &["rdx", "rbx"]), &registers, "RDI"),
            Some(CmaddBodyRole::SubRdxAdd)
        );
        assert_eq!(
            cmadd_classify_body(&step("addq", &["rdx", "rbx"]), &registers, "RDI"),
            Some(CmaddBodyRole::SubRdxAdd)
        );
        assert_eq!(
            cmadd_classify_body(&step("add", &["rdx", "rcx"]), &registers, "RDI"),
            None
        );
        assert_eq!(
            cmadd_classify_body(&step("sub", &["rdx", "rbx"]), &registers, "RDI"),
            Some(CmaddBodyRole::SubRdx)
        );
        assert_eq!(
            cmadd_classify_body(&step("add", &["rax", "r11"]), &registers, "RDI"),
            Some(CmaddBodyRole::AddRaxH)
        );
        assert_eq!(
            cmadd_classify_body(&step("dec", &["rdi"]), &registers, "RDI"),
            Some(CmaddBodyRole::DecCounter)
        );
    }

    #[test]
    fn induction_updates_include_unit_lea_and_deduplicate() {
        let body = vec![
            step("inc", &["r10"]),
            step("lea", &["r10", "[r10+1]"]),
            step("dec", &["rdi"]),
        ];
        let (up, down) = cmadd_induction_updates(&body);
        assert_eq!(up, vec!["R10"]);
        assert_eq!(down, vec!["RDI"]);
    }

    #[test]
    fn normalizers_are_selected_only_for_decoded_equivalent_forms() {
        let normalizers_for = |steps: &[Step]| {
            cmadd_kept_read_normalizers(steps).expect("normalizer selection is total")
        };
        assert!(normalizers_for(&[step("xor", &["r13", "r13"])]).is_empty());
        assert!(normalizers_for(&[step("mov", &["r13", "0"])]).is_empty());
        assert!(normalizers_for(&[step("test", &["rdi", "rdi"])]).is_empty());
        assert_eq!(
            normalizers_for(&[step("and", &["r13", "r13"])]),
            vec!["WORD_AND_REFL"]
        );
        assert_eq!(
            normalizers_for(&[step("andq", &["r13", "0"])]),
            vec!["WORD_AND_0"]
        );
        assert_eq!(
            normalizers_for(&[step("and", &["r13", "0x0"])]),
            vec!["WORD_AND_0"]
        );
        assert_eq!(
            normalizers_for(&[step("sub", &["r13", "r13"])]),
            vec!["WORD_SUB_REFL"]
        );
        // Non-equivalent, non-zero, and width-alias forms select nothing.
        assert!(normalizers_for(&[step("and", &["r13", "0xff"])]).is_empty());
        assert!(normalizers_for(&[step("and", &["r13", "rdx"])]).is_empty());
        assert!(normalizers_for(&[step("and", &["r13d", "r13d"])]).is_empty());
        assert!(normalizers_for(&[step("sub", &["r13d", "r13d"])]).is_empty());
        assert!(normalizers_for(&[step("sub", &["rdx", "rbx"])]).is_empty());
        assert_eq!(
            normalizers_for(&[
                step("and", &["r13", "r13"]),
                step("and", &["r13", "0"]),
                step("sub", &["r13", "r13"]),
            ]),
            vec!["WORD_AND_REFL", "WORD_AND_0", "WORD_SUB_REFL"]
        );
    }
}
