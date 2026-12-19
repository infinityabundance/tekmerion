//! T11.71.3 -- the non-zero pass contribution and its composition.
//!
//! The ARM `madd` template closes a pass with the `sum_s2`/`sum_s3`/
//! `carry_s2`/`carry_s3` ghosts its prologue leaves.  The x86 register-only
//! routine produces none of those: its inner pass accumulates into a three-word
//! register window (`add`/`adc`/`adc`), the destination limb is folded in by a
//! read-modify-write store (`add [rsi],r13`), and the two `adc` shifts after the
//! store carry the window up.  The composition therefore has to come from that
//! decoded chain, not from an ARM ghost.
//!
//! This module does two things:
//!
//! * [`derive_pass_transport`] reads the decoded step stream and returns the
//!   typed loop-carried facts the composition needs (the accumulator window, the
//!   store's value register, the two shift carries, the multiplying instruction's
//!   two output words, and the inner counter).  A routine whose chain does not
//!   match is refused by name; nothing is keyed to a mnemonic list or a register
//!   spelling.
//!
//! * [`pass_conservation_prelude`] renders the two general, routine-free
//!   arithmetic lemmas, each proved by `NUM_RING` in the kernel with no
//!   hypotheses and the standard axiom mask `[1;2;3]`:
//!
//!   - `NESTED_PASS_TRANSPORT` is the general `NESTED_CONSERVATION`-class lemma
//!     for the register-only shape with a **non-zero** pass contribution `P`.
//!     It takes the pre-store accumulator `r13 + B*r14 + B2*r15 = Cin + P`, the
//!     store carry `Zi + r13 = znew + B*d1`, the two `adc` carries
//!     (`r14 + d1 = r14' + B*d2`, `r15 + d2 = r15'`) and the pass-i conservation,
//!     and concludes the pass-(i+1) transport.  The proved `STORE_FRAME_CONSERVATION`
//!     is exactly its `P = 0` form.
//!
//!   - `NESTED_PASS_STEP` is the per-iteration accumulator recurrence (the inner
//!     body): one product `mu + B*mh = prod` is added to the three-word window
//!     with its two carries, and the top carry `c3` is exactly the `c4` channel
//!     the invariant carries.
//!
//! Both mention no routine, register or state; the instantiation is the caller's
//! decoded reads.

use super::lift::{copy_propagate_steps, Arch as LiftArch};
use super::positional::RegisterRole;
use super::BodyDecomposition;
use crate::tools::derive;

/// The decoded loop-carried facts of a register-only pass transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassTransport {
    /// The accumulator window as HOL register names, low / middle / high
    /// significance (`R13`/`R14`/`R15` on the reference routine).
    pub accumulator: [String; 3],
    /// The register the read-modify-write store adds into the destination word.
    pub store_value: String,
    /// The two `adc` destination registers after the store, in order (the words
    /// that become the next pass's low and middle carry).
    pub shift_words: [String; 2],
    /// The multiplying instruction's low and high result words.
    pub product: [String; 2],
    /// The inner loop counter register.
    pub counter: String,
    /// Decoded index (0-based into `steps`) of the read-modify-write store.
    pub store_index: usize,
}

/// Why a pass transition could not be derived from the decoded steps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PassRefusal {
    /// No three-word accumulator role window is decoded.
    NoAccumulatorWindow,
    /// No read-modify-write destination store was decoded.
    NoStore,
    /// The two `adc` shifts after the store were not decoded.
    NoShiftCarries,
    /// No multiplying instruction with two result words was decoded in the body.
    NoProduct,
    /// No inner counter could be decoded.
    NoCounter,
}

impl std::fmt::Display for PassRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = match self {
            PassRefusal::NoAccumulatorWindow => "no three-word accumulator window",
            PassRefusal::NoStore => "no read-modify-write destination store",
            PassRefusal::NoShiftCarries => "no two adc shifts after the store",
            PassRefusal::NoProduct => "no two-word product in the inner body",
            PassRefusal::NoCounter => "no inner counter",
        };
        write!(f, "{text}")
    }
}

/// Classify the decoded `add [base],value` read-modify-write store.
///
/// The decoder emits Intel operand order (destination first), so a
/// read-modify-write store has a memory destination at index 0 and a register
/// source at index 1.
fn is_rmw_store(step: &derive::Step) -> Option<String> {
    if !step.mnemonic.eq_ignore_ascii_case("add") || step.operands.len() != 2 {
        return None;
    }
    let dest = &step.operands[0];
    let src = &step.operands[1];
    if !dest.contains('[') && !dest.contains('(') {
        return None;
    }
    let value = src.trim().trim_start_matches('%').to_ascii_lowercase();
    if !derive::is_general_register(&value) {
        return None;
    }
    Some(value)
}

/// Classify an `adc reg, 0` shift: returns the destination register token.
fn is_zero_adc(step: &derive::Step) -> Option<String> {
    if !step.mnemonic.eq_ignore_ascii_case("adc") || step.operands.len() != 2 {
        return None;
    }
    let src = step.operands[1].trim().trim_start_matches('$');
    if src != "0" && src != "0x0" {
        return None;
    }
    let dest = step.operands[0]
        .trim()
        .trim_start_matches('%')
        .to_ascii_lowercase();
    if !derive::is_general_register(&dest) {
        return None;
    }
    Some(dest)
}

/// The two zero-`adc` shifts that carry the window up after the store.
///
/// The chain is a **data dependency on the carry flag**, not an adjacency:
/// `adc reg,$0` reads and writes CF, and the store that precedes it is the
/// producer.  An instruction that does not write the carry flag (a register
/// copy, a pointer advance that is reclaimed by the caller) is transparent and
/// may sit between the store and the shifts; only another flag-writing
/// instruction breaks the chain.  This is what makes an interleaved `mov`
/// (T11.90.10 class B) not block the derivation: the copy is canonicalised as
/// a value transfer by [`copy_propagate_steps`] and writes no flag, so the two
/// `adc` steps remain the same dependency pair.
fn shift_chain(
    steps: &[derive::Step],
    store_index: usize,
    arch: &str,
) -> Result<[String; 2], PassRefusal> {
    let mut words: Vec<String> = Vec::new();
    for step in steps.iter().skip(store_index + 1) {
        if let Some(destination) = is_zero_adc(step) {
            words.push(destination);
            if words.len() == 2 {
                return Ok([words[0].clone(), words[1].clone()]);
            }
            continue;
        }
        // A step that writes the carry flag ends the chain; anything else (a
        // copy, a non-flag pointer add) is transparent to the dependency.
        let writes_carry = derive::instruction_effects(step, arch)
            .map(|effects| effects.writes_flags)
            .unwrap_or(true);
        if writes_carry {
            return Err(PassRefusal::NoShiftCarries);
        }
    }
    Err(PassRefusal::NoShiftCarries)
}

/// Derive the typed pass-transport facts from the decoded step stream.
///
/// The routine is selected structurally: a unique read-modify-write destination
/// store on the outer back edge, the two `adc reg,$0` shifts that follow it
/// (carrying the window up), the three-word accumulator role window the store
/// value belongs to, the multiplying instruction in the inner body, and the inner
/// counter.  Any missing piece is a named refusal.
pub fn derive_pass_transport(
    steps: &[derive::Step],
    body: &BodyDecomposition,
    arch: &str,
    registers: &std::collections::BTreeMap<String, RegisterRole>,
) -> Result<PassTransport, PassRefusal> {
    // The register-only shape is the x86 `adc $0,reg` chain; the ARM template
    // does not have it, so the derivation is only attempted for x86.  This is a
    // decoded-shape decision (the store and shifts), not a routine branch.
    if arch != "x86" {
        return Err(PassRefusal::NoStore);
    }
    // T11.90.10: canonicalise copies before pattern derivation.  A `mov d,s`
    // makes `d` an alias of `s`; the derivation then sees the data dependency
    // the schedule realises, not the physical register spelling.  The stream
    // has the same length, so every decoded index is preserved.
    let canonical = copy_propagate_steps(LiftArch::X86, steps);
    let steps = canonical.as_slice();
    // The store lives in the epilogue (after the inner body).
    let start = body.epilogue.0.saturating_sub(1);
    let store_index = (start..steps.len())
        .find(|&i| is_rmw_store(&steps[i]).is_some())
        .ok_or(PassRefusal::NoStore)?;
    let store_value = is_rmw_store(&steps[store_index]).ok_or(PassRefusal::NoStore)?;
    // The two zero-`adc` shifts that carry the window up after the store.  The
    // chain is matched by its carry dependency (see [`shift_chain`]), so an
    // interleaved copy does not break adjacency.
    let shift_words = shift_chain(steps, store_index, arch)?;
    if shift_words[0] == shift_words[1] || shift_words.contains(&store_value) {
        return Err(PassRefusal::NoShiftCarries);
    }
    // The three decoded word roles, ordered low/mid/high by the carry chain they
    // form with the store value and the two shifts.  The store value is the low
    // word; the two shifts are the middle and high words.  The order is a decoded
    // fact (the `adc` schedule), not a register spelling.
    let window = [
        store_value.clone(),
        shift_words[0].clone(),
        shift_words[1].clone(),
    ];
    let word_roles: Vec<String> = registers
        .values()
        .filter_map(|role| match role {
            RegisterRole::Word { register } => Some(register.clone()),
            _ => None,
        })
        .collect();
    // Every window word must be a decoded word role (its value is a `word`).
    for token in &window {
        let hol = crate::tools::emit::hol_reg(token);
        let any = word_roles
            .iter()
            .any(|r| r.eq_ignore_ascii_case(&hol) || r.eq_ignore_ascii_case(token));
        if !any {
            return Err(PassRefusal::NoAccumulatorWindow);
        }
    }
    let accumulator = [
        crate::tools::emit::hol_reg(&store_value),
        crate::tools::emit::hol_reg(&shift_words[0]),
        crate::tools::emit::hol_reg(&shift_words[1]),
    ];
    // The multiplying instruction in the inner body.  A two-output multiply is
    // decoded as writing two registers; its low/high words are those outputs in
    // write order.
    let lo = body.inner.0.saturating_sub(1);
    let hi = body.inner.1.saturating_sub(1).min(steps.len());
    let mut product: Option<[String; 2]> = None;
    for step in &steps[lo..hi.max(lo)] {
        if !(step.mnemonic.eq_ignore_ascii_case("mul")
            || step.mnemonic.eq_ignore_ascii_case("imul"))
        {
            continue;
        }
        if let Ok(effects) = derive::instruction_effects(step, arch) {
            if effects.registers.len() == 2 {
                product = Some([
                    crate::tools::emit::hol_reg(&effects.registers[0]),
                    crate::tools::emit::hol_reg(&effects.registers[1]),
                ]);
                break;
            }
        }
    }
    let product = product.ok_or(PassRefusal::NoProduct)?;
    // The inner counter: the register the inner body decrements (the decoded
    // inner loop is `dec`/`jne` on it), else the counter role.
    let counter = steps[lo..hi.max(lo)]
        .iter()
        .find(|s| s.mnemonic.eq_ignore_ascii_case("dec"))
        .and_then(|s| {
            s.operands
                .first()
                .map(|o| crate::tools::emit::hol_reg(o.trim().trim_start_matches('%')))
        })
        .or_else(|| {
            registers.values().find_map(|role| match role {
                RegisterRole::Counter { register } => Some(register.clone()),
                _ => None,
            })
        })
        .ok_or(PassRefusal::NoCounter)?;
    Ok(PassTransport {
        accumulator,
        store_value: crate::tools::emit::hol_reg(&store_value),
        shift_words: [
            crate::tools::emit::hol_reg(&shift_words[0]),
            crate::tools::emit::hol_reg(&shift_words[1]),
        ],
        product,
        counter,
        store_index,
    })
}

/// The general `NESTED_CONSERVATION`-class transport for a register-only pass
/// with a non-zero contribution `P`.  `hyps=0`, mask `[1;2;3]`, `NUM_RING`.
// TEMPLATE_PROVENANCE id=src/tools/arith_derive/pass_conservation.rs::PASS_TRANSPORT_LEMMA commit=03d6fcab5cbb3ce8adefe2c4fe8a14c5fcc24f67 exposure=pre-lock-unknown proof_local_helpers=none source=research/receipts/xcii429-nested-conservation.md
pub const PASS_TRANSPORT_LEMMA: &str = r#"let NESTED_PASS_TRANSPORT = prove
 (`!Radix Radix2 Radix3 Wt Cin Zi znew d1 d2 a13 a14 a15 a13b a14b Pc Cc Rg Si Ctot:num.
     Radix = 2 EXP 64 /\ Radix2 = Radix*Radix /\ Radix3 = Radix2*Radix /\
     Wt*Cin + (Wt*Zi + Rg) + Radix3*Cc = Ctot + Si /\
     a13 + Radix*a14 + Radix2*a15 = Cin + Pc /\
     Zi + a13 = znew + Radix*d1 /\
     a14 + d1 = a13b + Radix*d2 /\
     a15 + d2 = a14b
     ==> (Wt*Radix)*(Radix*a14b + a13b) + (Wt*znew + Rg) + Radix3*Cc =
         Ctot + (Si + Wt*Pc)`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(Radix:num) = 2 EXP 64 /\ Radix2 = Radix*Radix /\ Radix3 = Radix2*Radix /\
     Wt*Cin + (Wt*Zi + Rg) + Radix3*Cc = Ctot + Si /\
     a13 + Radix*a14 + Radix2*a15 = Cin + Pc /\
     Zi + a13 = znew + Radix*d1 /\
     a14 + d1 = a13b + Radix*d2 /\
     a15 + d2 = a14b
     ==> (Wt*Radix)*(Radix*a14b + a13b) + (Wt*znew + Rg) + Radix3*Cc =
         Ctot + (Si + Wt*Pc)`)) in
"#;

/// The per-iteration accumulator recurrence (the inner body).  `hyps=0`,
/// mask `[1;2;3]`, `NUM_RING`.
// TEMPLATE_PROVENANCE id=src/tools/arith_derive/pass_conservation.rs::PASS_STEP_LEMMA commit=03d6fcab5cbb3ce8adefe2c4fe8a14c5fcc24f67 exposure=pre-lock-unknown proof_local_helpers=none source=research/receipts/xcii429-nested-conservation.md
pub const PASS_STEP_LEMMA: &str = r#"let NESTED_PASS_STEP = prove
 (`!Radix Radix2 Radix3 Cin Pc prod plo hp k1 k2 k3 a13 a14 a15 a13b a14b a15b:num.
     Radix = 2 EXP 64 /\ Radix2 = Radix*Radix /\ Radix3 = Radix2*Radix /\
     a13 + Radix*a14 + Radix2*a15 = Cin + Pc /\
     plo + Radix*hp = prod /\
     a13 + plo = a13b + Radix*k1 /\
     a14 + hp + k1 = a14b + Radix*k2 /\
     a15 + k2 = a15b + Radix*k3
     ==> a13b + Radix*a14b + Radix2*a15b + Radix3*k3 = Cin + (Pc + prod)`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(Radix:num) = 2 EXP 64 /\ Radix2 = Radix*Radix /\ Radix3 = Radix2*Radix /\
     a13 + Radix*a14 + Radix2*a15 = Cin + Pc /\
     plo + Radix*hp = prod /\
     a13 + plo = a13b + Radix*k1 /\
     a14 + hp + k1 = a14b + Radix*k2 /\
     a15 + k2 = a15b + Radix*k3
     ==> a13b + Radix*a14b + Radix2*a15b + Radix3*k3 = Cin + (Pc + prod)`)) in
"#;

/// Render both lemmas and a kernel report line as a leading OCaml `let ... in`
/// prelude.  The report line is the evidence that the sealed run proved each
/// lemma with no hypotheses and the standard mask.
pub fn pass_conservation_prelude() -> String {
    format!(
        "{transport}{step}\
         let () = Printf.printf \"NESTED_PASS_TRANSPORT hyps=%d mask=[%s]\\n%!\" \
           (List.length (hyp NESTED_PASS_TRANSPORT)) \
           (String.concat \",\" (List.map string_of_int (stamp_of NESTED_PASS_TRANSPORT))) in \
         let () = Printf.printf \"NESTED_PASS_STEP hyps=%d mask=[%s]\\n%!\" \
           (List.length (hyp NESTED_PASS_STEP)) \
           (String.concat \",\" (List.map string_of_int (stamp_of NESTED_PASS_STEP))) in ",
        transport = PASS_TRANSPORT_LEMMA,
        step = PASS_STEP_LEMMA,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(index: usize, mnemonic: &str, operands: &[&str]) -> derive::Step {
        derive::Step::new(
            index,
            mnemonic,
            operands.iter().map(|s| s.to_string()).collect(),
        )
    }

    #[test]
    fn the_reference_store_chain_is_derived() {
        // The decoded bignum_madd register-only chain, Intel operand order.
        let steps = vec![
            step(1, "mov", &["rax", "[r11+rbx*8]"]),
            step(2, "mul", &["[r12]"]),
            step(3, "add", &["r13", "rax"]),
            step(4, "adc", &["r14", "rdx"]),
            step(5, "adc", &["r15", "0x0"]),
            step(6, "dec", &["rbx"]),
            step(7, "add", &["[rsi]", "r13"]),
            step(8, "adc", &["r14", "0x0"]),
            step(9, "adc", &["r15", "0x0"]),
        ];
        let body = BodyDecomposition {
            prologue: (1, 1),
            inner: (1, 7),
            epilogue: (7, 10),
            accumulate: vec![],
        };
        let mut registers = std::collections::BTreeMap::new();
        for token in ["r13", "r14", "r15"] {
            registers.insert(
                token.to_string(),
                RegisterRole::Word {
                    register: token.to_ascii_uppercase(),
                },
            );
        }
        registers.insert(
            "rbx".to_string(),
            RegisterRole::Counter {
                register: "RBX".to_string(),
            },
        );
        let derived = derive_pass_transport(&steps, &body, "x86", &registers)
            .expect("the reference chain derives");
        assert_eq!(derived.store_value, "R13");
        assert_eq!(derived.shift_words, ["R14".to_string(), "R15".to_string()]);
        assert_eq!(derived.store_index, 6);
        assert_eq!(derived.counter, "RBX");
        assert_eq!(
            derived.accumulator,
            ["R13".to_string(), "R14".to_string(), "R15".to_string()]
        );
    }

    #[test]
    fn the_arm_shape_is_refused_by_the_register_only_gate() {
        let steps = vec![step(1, "str", &["x6", "[x1,x9,lsl #3]"])];
        let body = BodyDecomposition {
            prologue: (1, 1),
            inner: (1, 1),
            epilogue: (1, 2),
            accumulate: vec![],
        };
        let registers = std::collections::BTreeMap::new();
        assert_eq!(
            derive_pass_transport(&steps, &body, "arm", &registers),
            Err(PassRefusal::NoStore)
        );
    }

    #[test]
    fn a_missing_shift_adc_is_a_named_refusal() {
        let steps = vec![
            step(1, "mul", &["[r12]"]),
            step(2, "add", &["[rsi]", "r13"]),
            step(3, "adc", &["r14", "0x0"]),
            step(4, "ret", &[]),
        ];
        let body = BodyDecomposition {
            prologue: (1, 1),
            inner: (1, 2),
            epilogue: (2, 5),
            accumulate: vec![],
        };
        let registers = std::collections::BTreeMap::new();
        assert_eq!(
            derive_pass_transport(&steps, &body, "x86", &registers),
            Err(PassRefusal::NoShiftCarries)
        );
    }

    #[test]
    fn the_lemmas_name_no_routine_or_register() {
        for text in [PASS_TRANSPORT_LEMMA, PASS_STEP_LEMMA] {
            assert!(!text.contains("madd"));
            assert!(!text.contains("R13"));
            assert!(text.contains("NUM_RING"));
        }
    }

    fn word_registers() -> std::collections::BTreeMap<String, RegisterRole> {
        let mut registers = std::collections::BTreeMap::new();
        for token in ["r13", "r14", "r15"] {
            registers.insert(
                token.to_string(),
                RegisterRole::Word {
                    register: token.to_ascii_uppercase(),
                },
            );
        }
        registers.insert(
            "rbx".to_string(),
            RegisterRole::Counter {
                register: "RBX".to_string(),
            },
        );
        registers
    }

    #[test]
    fn an_interleaved_copy_does_not_hide_the_two_adc_shifts() {
        // T11.90.10 class B: `mov r13,r14` sits between the two zero `adc`
        // shifts.  The copy writes no flag, so the carry dependency is intact
        // and the transport must derive from the decoded shape.
        let steps = vec![
            step(1, "mov", &["rax", "[r11+rbx*8]"]),
            step(2, "mul", &["[r12]"]),
            step(3, "add", &["r13", "rax"]),
            step(4, "adc", &["r14", "rdx"]),
            step(5, "adc", &["r15", "0x0"]),
            step(6, "dec", &["rbx"]),
            step(7, "add", &["[rsi]", "r13"]),
            step(8, "adc", &["r14", "0x0"]),
            step(9, "mov", &["r13", "r14"]),
            step(10, "adc", &["r15", "0x0"]),
        ];
        let body = BodyDecomposition {
            prologue: (1, 1),
            inner: (1, 7),
            epilogue: (7, 11),
            accumulate: vec![],
        };
        let derived = derive_pass_transport(&steps, &body, "x86", &word_registers())
            .expect("the interleaved copy is transparent to the carry chain");
        assert_eq!(derived.store_value, "R13");
        assert_eq!(derived.shift_words, ["R14".to_string(), "R15".to_string()]);
        assert_eq!(derived.store_index, 6);
    }

    #[test]
    fn a_flag_writing_step_still_breaks_the_shift_chain() {
        // A pointer add between the two shifts writes the carry flag, so it is
        // a genuine break of the carry dependency, not a transparent copy.
        let steps = vec![
            step(1, "mov", &["rax", "[r11+rbx*8]"]),
            step(2, "mul", &["[r12]"]),
            step(3, "add", &["r13", "rax"]),
            step(4, "adc", &["r14", "rdx"]),
            step(5, "adc", &["r15", "0x0"]),
            step(6, "dec", &["rbx"]),
            step(7, "add", &["[rsi]", "r13"]),
            step(8, "adc", &["r14", "0x0"]),
            step(9, "add", &["rsi", "8"]),
            step(10, "adc", &["r15", "0x0"]),
        ];
        let body = BodyDecomposition {
            prologue: (1, 1),
            inner: (1, 7),
            epilogue: (7, 11),
            accumulate: vec![],
        };
        assert_eq!(
            derive_pass_transport(&steps, &body, "x86", &word_registers()),
            Err(PassRefusal::NoShiftCarries)
        );
    }
}
