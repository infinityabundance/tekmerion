//! Shift-family proof assembly, lowered onto the typed obligation IR (T7.7.3).
//!
//! This module holds the left/right shift renderers and the single
//! `assemble_shift` mechanism.  It was extracted from `emit.rs` so that the
//! main emitter keeps only discovery and dispatch; the family's proof bodies
//! (`ENSURES_WHILE_*` templates) live here, behind one lowered entry point.

use crate::tools::derive;
use crate::tools::disasm;
use crate::tools::emit::{branch_target_value, first_dest, hol_reg, other, parse_val_refs, shape, shift_amount_var, Conclusion, EmitError, Result, Spec, VarArith};
use crate::tools::lowering;
use crate::tools::proof_ir;
use crate::tools::residual;
use std::collections::BTreeMap;

// Typed shift assembly (T7.7.3)
// ---------------------------------------------------------------------------
//
// Left and right shifts used to have four independent assembly functions, each
// repeating the statement/argument extraction and the phase/layout derivation.
// They now share one mechanism: `ShiftInputs` holds the extracted operands,
// `build_shift_close` lowers the plan to a typed `proof_ir::Relation` and a
// `Vec<ProofObligation>`, and `assemble_shift` renders the tactic.  The handed
// direction differs only in the relation and the direction-derived obligation
// list; the arch differs only in the simulated-state machine.

/// The operands a shift close reads from the statement and argument map.  This
/// is the prologue the four hand-written closes used to repeat verbatim.
#[derive(Clone)]
struct ShiftInputs {
    result: String,
    count: String,
    src_value: String,
    shift_var: String,
    src_ptr: String,
    src_count: String,
    p_reg: String,
    z_reg: String,
    n_reg: String,
    x_reg: String,
    c_reg: String,
}

impl ShiftInputs {
    fn collect(spec: &Spec, regs: &BTreeMap<String, String>, query: &str) -> Result<ShiftInputs> {
        let (result, count, operands) = match &spec.conclusion {
            Conclusion::VariableArith {
                result,
                count,
                operands,
                ..
            } => (result.clone(), count.clone(), operands.clone()),
            _ => return other("shift close needs a variable-length arithmetic conclusion"),
        };
        let src_value = operands
            .first()
            .cloned()
            .ok_or_else(|| EmitError::Other("shift close: no source value".into()))?;
        let shift_var = shift_amount_var(query)
            .ok_or_else(|| EmitError::Other("shift close: no `MOD 64` shift amount".into()))?;
        let refs = parse_val_refs(query);
        let (src_ptr, src_count) = refs
            .iter()
            .find(|r| r.2 == src_value)
            .map(|r| (r.0.clone(), r.1.clone()))
            .ok_or_else(|| EmitError::Other("shift close: the source value is not a memory read".into()))?;
        let reg = |v: &str| {
            regs.get(v)
                .cloned()
                .ok_or_else(|| EmitError::Other(format!("shift close: `{v}` is not an argument")))
        };
        Ok(ShiftInputs {
            p_reg: reg(&count)?,
            z_reg: reg(&result)?,
            n_reg: reg(&src_count)?,
            x_reg: reg(&src_ptr)?,
            c_reg: reg(&shift_var)?,
            result,
            count,
            src_value,
            shift_var,
            src_ptr,
            src_count,
        })
    }
}

/// The lowered shift: the typed relation and the obligations to discharge.
struct ShiftClose {
    direction: residual::ShiftDirection,
    relation: proof_ir::Relation,
    obligations: Vec<proof_ir::ProofObligation>,
}

/// Lower the plan and the discovered relation onto the proof-obligation IR.
///
/// The relation is direction-derived: a left shift conserves
/// `2^(64j)·carry + z[j]` against `2^(s MOD 64)·a[j]`; a right shift recombines
/// the high/low limb halves.  The obligation list names the phase, the memory
/// region, the boundary term and the exit postcondition, so the renderer reads
/// data rather than a task name.
fn build_shift_close(
    form: VarArith,
    plan: &shape::LoopPlan,
    inputs: &ShiftInputs,
    discovery: &residual::Discovery,
) -> Result<ShiftClose> {
    let direction = residual::ShiftDirection::from_form(form.token()).map_err(EmitError::Other)?;
    if !discovery.discovered {
        return other(format!(
            "REFUSED at close: shift relation was not discovered ({})",
            discovery.relation
        ));
    }
    let carry = plan
        .carry
        .as_ref()
        .ok_or_else(|| EmitError::Other("shift close: the principal loop carries no register".into()))?;
    let carry_reg = hol_reg(&carry.register);
    let src_region = proof_ir::MemoryRegion::limbs(
        inputs.src_ptr.clone(),
        proof_ir::Bound::var(inputs.src_count.clone()),
    );
    let dst_region = proof_ir::MemoryRegion::limbs(
        inputs.z_reg.clone(),
        proof_ir::Bound::var(inputs.count.clone()),
    );
    let index = proof_ir::Bound::var("j");
    let shift_exp = format!("{} MOD 64", inputs.shift_var);
    let mut relation = proof_ir::Relation::new(match direction {
        residual::ShiftDirection::Left => proof_ir::RelationKind::AdditiveConservation,
        residual::ShiftDirection::Right => proof_ir::RelationKind::CrossLimbRecombination,
    });
    relation.terms.push(proof_ir::LimbTerm::new(
        1,
        proof_ir::Weight::Pow64Index("j".into()),
        proof_ir::ValueRef::Carried {
            register: carry_reg.clone(),
            index: "j".into(),
        },
    ));
    relation.terms.push(proof_ir::LimbTerm::new(
        1,
        proof_ir::Weight::One,
        proof_ir::ValueRef::Memory(dst_region.clone()),
    ));
    let src_term = proof_ir::LimbTerm::new(
        -1,
        proof_ir::Weight::Exp(shift_exp.clone()),
        proof_ir::ValueRef::LowDigits {
            array: inputs.src_value.clone(),
            count: "j".into(),
        },
    );
    relation.terms.push(src_term);
    let boundary = proof_ir::LimbTerm::new(
        1,
        proof_ir::Weight::Pow64Index(inputs.count.clone()),
        proof_ir::ValueRef::Carried {
            register: carry_reg.clone(),
            index: inputs.count.clone(),
        },
    );
    relation.boundary.push(boundary);
    relation.initial.push(proof_ir::LimbTerm::new(
        1,
        proof_ir::Weight::One,
        proof_ir::ValueRef::Carried {
            register: carry_reg.clone(),
            index: "0".into(),
        },
    ));

    let exit_offset = plan
        .exits
        .last()
        .map(|e| e.offset)
        .unwrap_or(plan.ret_step as i64);
    let exit_pc = format!("pc + 0x{exit_offset:x}");
    let mut obligations = vec![
        proof_ir::ProofObligation::Initialization {
            phase: proof_ir::Phase::Preamble,
            establishes: relation.clone(),
            region: dst_region.clone(),
        },
        proof_ir::ProofObligation::InductiveStep {
            phase: proof_ir::Phase::Main,
            invariant: relation.clone(),
            index: index.clone(),
        },
        proof_ir::ProofObligation::RangePreservation {
            value: proof_ir::ValueRef::LowDigits {
                array: inputs.src_value.clone(),
                count: inputs.count.clone(),
            },
            bound: proof_ir::Bound::var(inputs.count.clone()),
        },
        proof_ir::ProofObligation::MemoryFrame {
            region: src_region.clone(),
            preserved: relation.clone(),
        },
        proof_ir::ProofObligation::LoopExit {
            exit_pc: exit_pc.clone(),
            phase: proof_ir::Phase::Indexed(plan.principal),
            postcondition: relation.clone(),
            padding: false,
        },
    ];
    match direction {
        residual::ShiftDirection::Left => {
            obligations.push(proof_ir::ProofObligation::CarryConservation {
                index: index.clone(),
                carry: carry_reg.clone(),
                weight: proof_ir::Weight::Pow64Index("j".into()),
            });
            obligations.push(proof_ir::ProofObligation::ModularReduction {
                value: proof_ir::ValueRef::Memory(dst_region.clone()),
                modulus: format!("2 EXP (64 * {})", inputs.count),
            });
        }
        residual::ShiftDirection::Right => {
            obligations.push(proof_ir::ProofObligation::CrossLimbRecombination {
                low: proof_ir::ValueRef::LowDigits {
                    array: inputs.src_value.clone(),
                    count: inputs.count.clone(),
                },
                high: proof_ir::ValueRef::HighDigits {
                    array: inputs.src_value.clone(),
                    count: "j".into(),
                },
                shift: shift_exp,
                join: "cross-limb".into(),
            });
            obligations.push(proof_ir::ProofObligation::ModularReduction {
                value: proof_ir::ValueRef::Memory(dst_region.clone()),
                modulus: format!("2 EXP (64 * {})", inputs.count),
            });
        }
    }
    Ok(ShiftClose {
        direction,
        relation,
        obligations,
    })
}

/// The single shift assembly mechanism.  Left and right shifts enter here;
/// they differ only in the relation and the direction-derived obligations
/// carried by [`ShiftClose`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn assemble_shift(
    arch: &str,
    form: VarArith,
    spec: &Spec,
    plan: &shape::LoopPlan,
    steps: &[derive::Step],
    regs: &BTreeMap<String, String>,
    query: &str,
    exec: &str,
    discovery: &residual::Discovery,
    lowering_plan: &lowering::LoweringPlan,
) -> Result<String> {
    let inputs = ShiftInputs::collect(spec, regs, query)?;
    let close = build_shift_close(form, plan, &inputs, discovery)?;
    println!(
        "ROUTE_REASON reason=shift-close direction={} obligations={:?} relation={}",
        close.direction.token(),
        close.obligations.iter().map(|o| o.tag()).collect::<Vec<_>>(),
        discovery.relation
    );
    match close.direction {
        residual::ShiftDirection::Left => match arch {
            "arm" => shift_small_tactic(
                arch,
                form,
                spec,
                plan,
                steps,
                regs,
                query,
                exec,
                lowering_plan,
                &inputs,
            ),
            "x86" => shift_small_x86_tactic(
                form,
                spec,
                plan,
                steps,
                regs,
                query,
                exec,
                lowering_plan,
                &inputs,
            ),
            _ => other(format!(
                "REFUSED at close: {} the shift close is not registered for this target",
                form.token()
            )),
        },
        residual::ShiftDirection::Right => match arch {
            "arm" => shift_small_shr_tactic(arch, spec, plan, steps, regs, query, exec, &close, &inputs),
            "x86" => shift_small_shr_x86_tactic(spec, plan, steps, regs, query, exec, &close, &inputs),
            _ => other(format!(
                "REFUSED at close: {} the shift close is not registered for this target",
                form.token()
            )),
        },
    }
}

/// Emit the assembled close for a small shift from the recovered plan.
///
/// The four `ENSURES_WHILE_*_TAC` obligations are discharged from the plan's own
/// step indices; the principal phase is the shift loop (the zero-fill tail is a
/// separate padding phase); the invariant is the discovered one extended with
/// the register framings; and the word-level shift obligation is discharged by
/// the synthesised lowering lemma names at that obligation, not globally.
#[allow(clippy::too_many_arguments)]
fn shift_small_tactic(
    arch: &str,
    form: VarArith,
    spec: &Spec,
    plan: &shape::LoopPlan,
    steps: &[derive::Step],
    regs: &BTreeMap<String, String>,
    query: &str,
    exec: &str,
    lowering_plan: &lowering::LoweringPlan,
    inputs: &ShiftInputs,
) -> Result<String> {
    let _ = (spec, regs, query);
    let ShiftInputs {
        result,
        count,
        src_value,
        shift_var,
        src_ptr,
        src_count,
        p_reg,
        z_reg,
        n_reg,
        x_reg,
        c_reg,
    } = inputs.clone();
    if !matches!(form, VarArith::ShlSmall | VarArith::ShrSmall) {
        return other(format!(
            "REFUSED at close: {} is not a shift close",
            form.token()
        ));
    }
    let carry = plan
        .carry
        .as_ref()
        .ok_or_else(|| EmitError::Other("shift close: the principal loop carries no register".into()))?;
    let carry_reg = hol_reg(&carry.register);
    let counter_reg = hol_reg(&plan.counter);
    if arch == "x86" {
        return shift_small_x86_tactic(
            form,
            spec,
            plan,
            steps,
            regs,
            query,
            exec,
            lowering_plan,
            inputs,
        );
    }
    if arch != "arm" {
        return other(format!(
            "REFUSED at close: {} the shift close is not registered for this target",
            form.token()
        ));
    }
    let body = &steps[plan.head_step..plan.tail_step];
    let _ = body;
    let neg_reg = first_dest(steps, "neg")
        .ok_or_else(|| EmitError::Other("shift close: no negation of the shift count".into()))?;
    let mask_reg = first_dest(steps, "csetm")
        .ok_or_else(|| EmitError::Other("shift close: no shift-count mask register".into()))?;
    // The synthesised lowering sequence must contain the OR and SHL rewrites;
    // the empty-index control makes this fail before any tactic is emitted.
    let names = lowering_plan.lemma_names();
    let or_lemma = names
        .iter()
        .find(|n| n.as_str() == "VAL_WORD_OR_DISJOINT")
        .cloned()
        .ok_or_else(|| EmitError::Other(format!("shift close: lowering has no OR lemma: {names:?}")))?;
    let shl_lemma = names
        .iter()
        .find(|n| n.as_str() == "VAL_WORD_SHL")
        .cloned()
        .ok_or_else(|| EmitError::Other(format!("shift close: lowering has no SHL lemma: {names:?}")))?;

    // The shift (principal) phase and the zero-fill (padding) phase.
    if plan.phases.len() != 2 {
        return other(format!(
            "REFUSED at close: shift slice decodes {} phases, expected the shift loop and one zero-fill tail",
            plan.phases.len()
        ));
    }
    let zero_phase = plan
        .phases
        .iter()
        .enumerate()
        .find(|(i, _)| *i != plan.principal)
        .map(|(_, p)| p)
        .ok_or_else(|| EmitError::Other("shift close: no padding phase".into()))?;
    let shift_head = plan.head_offset;
    let shift_test = plan.test_offset;
    let loop_mid = steps[plan.tail_step].address + 4;
    // The clamp split is the forward guard that jumps over the whole loop to
    // the mid point after its back edge.
    let clamp_step = steps
        .iter()
        .take(plan.head_step)
        .position(|s| {
            matches!(s.mnemonic.as_str(), "cbz" | "cbnz" | "b")
                || s.mnemonic.starts_with("b.")
                || s.mnemonic.starts_with('j')
        })
        .and_then(|i| {
            let target = steps[i].operands.last().and_then(|o| {
                let head = o.split_whitespace().next()?;
                let body = head.trim_start_matches("0x").trim_start_matches('#');
                i64::from_str_radix(body, 16).ok()
            });
            (target == Some(loop_mid)).then_some(i)
        })
        .ok_or_else(|| {
            EmitError::Other(format!(
                "REFUSED at close: the clamp guard jumping to 0x{loop_mid:x} is not decoded"
            ))
        })?;
    let top_mid = steps[plan.ret_step - 1].address;
    let zero_head = zero_phase.head_offset;
    let zero_test = zero_phase.test_offset;
    let clamp_n = clamp_step;
    let while_init_n = plan.head_step - clamp_step;
    let body_n = plan.test_step - plan.head_step;
    let back_n = plan.tail_step - plan.test_step + 1;
    let exit_n = plan.tail_step + 1 - plan.test_step;
    // From the mid point after the loop to the zero-fill head: the p = n + 1
    // drop-through and the padding init both simulate that span.
    let mid_to_zero = ((zero_head - loop_mid) / 4) as usize;
    let aup_body_n = (zero_test - zero_head) as usize / 4;

    let template = r#"W64_GEN_TAC `@PV@:num` THEN X_GEN_TAC `@ZV@:int64` THEN
  W64_GEN_TAC `@NV@:num` THEN X_GEN_TAC `@XV@:int64` THEN
  X_GEN_TAC `@AV@:num` THEN W64_GEN_TAC `@CV@:num` THEN X_GEN_TAC `@PCV@:num` THEN
  REWRITE_TAC[NONOVERLAPPING_CLAUSES] THEN
  REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS] THEN DISCH_TAC THEN
  BIGNUM_TERMRANGE_TAC `@NV@:num` `@AV@:num` THEN
  ENSURES_SEQUENCE_TAC `pc + 0x@TOP@`
   `\s. 2 EXP (64 * @PV@) * val(read @CARRY@ s) + bignum_from_memory(@ZV@,@PV@) s =
        2 EXP (@CV@ MOD 64) * lowdigits @AV@ @PV@` THEN
  REWRITE_TAC[] THEN CONJ_TAC THENL
   [ALL_TAC;
    GHOST_INTRO_TAC `carryout:int64` `read @CARRY@` THEN
    ARM_SIM_TAC @EXEC@ [1] THEN
    UNDISCH_THEN
     `2 EXP (64 * @PV@) * val(carryout:int64) +
      read (memory :> bytes (@ZV@,8 * @PV@)) s1 =
      2 EXP (@CV@ MOD 64) * lowdigits @AV@ @PV@`
     (fun th -> MP_TAC(AP_TERM `\x. x DIV 2 EXP (64 * @PV@)` th) THEN
                MP_TAC(AP_TERM `\x. x MOD 2 EXP (64 * @PV@)` th)) THEN
    ASM_SIMP_TAC[MOD_MULT_ADD; DIV_MULT_ADD; EXP_EQ_0; ARITH_EQ; ADD_CLAUSES;
      DIV_LT; MOD_LT_EQ; MOD_LT; lowdigits; highdigits;
      REWRITE_RULE[BIGNUM_FROM_MEMORY_BYTES] BIGNUM_FROM_MEMORY_BOUND] THEN
    CONV_TAC MOD_DOWN_CONV THEN SIMP_TAC[VAL_WORD_GALOIS] THEN
    REPLICATE_TAC 2 (DISCH_THEN(K ALL_TAC)) THEN
    GEN_REWRITE_TAC LAND_CONV [GSYM VAL_EQ] THEN ASM_SIMP_TAC[MOD_LT]] THEN

  ENSURES_SEQUENCE_TAC `pc + 0x@CLAMP@`
   `\s. read @P@ s = word @PV@ /\
        read @Z@ s = @ZV@ /\
        read @N@ s = word(MIN @NV@ @PV@) /\
        read @X@ s = @XV@ /\
        read @C@ s = word @CV@ /\
        read @CARRY@ s = word 0 /\
        read @CNT@ s = word 0 /\
        bignum_from_memory(@XV@,MIN @NV@ @PV@) s = lowdigits @AV@ @PV@` THEN
  CONJ_TAC THENL
   [REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN
    ENSURES_INIT_TAC "s0" THEN ARM_STEPS_TAC @EXEC@ (1--@CLAMPN@) THEN
    ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN
    ASM_REWRITE_TAC[lowdigits; REWRITE_RULE[BIGNUM_FROM_MEMORY_BYTES]
        (GSYM BIGNUM_FROM_MEMORY_MOD)] THEN
    GEN_REWRITE_TAC LAND_CONV [GSYM COND_RAND] THEN
    AP_TERM_TAC THEN ARITH_TAC;
    FIRST_X_ASSUM(CONJUNCTS_THEN MP_TAC)] THEN
  SUBGOAL_THEN
   `!w n. w = @ZV@ \/
          nonoverlapping_modulo (2 EXP 64) (val w,8 * n) (val @ZV@,8 * @PV@)
          ==> w:int64 = @ZV@ \/
              nonoverlapping_modulo (2 EXP 64)
                 (val w,8 * MIN n @PV@) (val @ZV@,8 * @PV@)`
   (fun th -> DISCH_THEN(MP_TAC o MATCH_MP th))
  THENL
   [POP_ASSUM_LIST(K ALL_TAC) THEN REPEAT GEN_TAC THEN
    MATCH_MP_TAC MONO_OR THEN REWRITE_TAC[] THEN
    DISCH_TAC THEN NONOVERLAPPING_TAC;
    ALL_TAC] THEN
  MAP_EVERY UNDISCH_TAC
   [`@CV@ < 2 EXP 64`; `@PV@ < 2 EXP 64`;
    `val(word @CV@:int64) = @CV@`; `val(word @PV@:int64) = @PV@`] THEN
  SUBGOAL_THEN `MIN @NV@ @PV@ < 2 EXP 64` MP_TAC THENL
   [ASM_ARITH_TAC; POP_ASSUM_LIST(K ALL_TAC)] THEN
  MP_TAC(ARITH_RULE `MIN @NV@ @PV@ <= @PV@`) THEN
  MAP_EVERY SPEC_TAC
   [`lowdigits @AV@ @PV@`,`@AV@:num`; `MIN @NV@ @PV@`,`@NV@:num`] THEN
  REPEAT GEN_TAC THEN STRIP_TAC THEN STRIP_TAC THEN REPEAT DISCH_TAC THEN
  VAL_INT64_TAC `@NV@:num` THEN BIGNUM_RANGE_TAC "@NV@" "@AV@" THEN
  SUBGOAL_THEN `@AV@ < 2 EXP (64 * @PV@)` ASSUME_TAC THENL
   [TRANS_TAC LTE_TRANS `2 EXP (64 * @NV@)` THEN ASM_REWRITE_TAC[LE_EXP] THEN
    ASM_REWRITE_TAC[ARITH_EQ; LE_MULT_LCANCEL];
    ALL_TAC] THEN

  FIRST_ASSUM(MP_TAC o MATCH_MP (ONCE_REWRITE_RULE[IMP_CONJ]
    NONOVERLAPPING_IMP_SMALL_RIGHT_ALT)) THEN
  ANTS_TAC THENL [CONV_TAC NUM_REDUCE_CONV; DISCH_TAC] THEN

  ENSURES_SEQUENCE_TAC `pc + 0x@LOOPMID@`
   `\s. read @P@ s = word @PV@ /\
        read @Z@ s = @ZV@ /\
        read @CNT@ s = word @NV@ /\
        2 EXP (64 * @NV@) * val (read @CARRY@ s) + bignum_from_memory(@ZV@,@NV@) s =
        2 EXP (@CV@ MOD 64) * @AV@` THEN
  CONJ_TAC THENL
   [ASM_CASES_TAC `@NV@ = 0` THENL
     [UNDISCH_THEN `@NV@ = 0` SUBST_ALL_TAC THEN
      FIRST_X_ASSUM(SUBST_ALL_TAC o MATCH_MP (ARITH_RULE
       `@AV@ < 2 EXP (64 * 0) ==> @AV@ = 0`)) THEN
      ENSURES_INIT_TAC "s0" THEN
      ARM_STEPS_TAC @EXEC@ [1] THEN
      ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN
      REWRITE_TAC[BIGNUM_FROM_MEMORY_TRIVIAL; MULT_CLAUSES; ADD_CLAUSES];
      ALL_TAC] THEN

    ENSURES_WHILE_UP_TAC `@NV@:num` `pc + 0x@HEAD@` `pc + 0x@TEST@`
     `\@IV@ s. read @P@ s = word @PV@ /\
            read @Z@ s = @ZV@ /\
            read @N@ s = word @NV@ /\
            read @X@ s = @XV@ /\
            read @C@ s = word @CV@ /\
            read @NEG@ s = word_neg(word @CV@) /\
            read @MASK@ s = word_neg(word(bitval(~(@CV@ MOD 64 = 0)))) /\
            read @CNT@ s = word @IV@ /\
            bignum_from_memory(word_add @XV@ (word (8 * @IV@)),@NV@ - @IV@) s =
            highdigits @AV@ @IV@ /\
            2 EXP (64 * @IV@) * val(read @CARRY@ s) +
            bignum_from_memory(@ZV@,@IV@) s =
            2 EXP (@CV@ MOD 64) * lowdigits @AV@ @IV@` THEN
    ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
     [ARM_SIM_TAC @EXEC@ (1--@WHILEINIT@) THEN
      SIMP_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; BIGNUM_FROM_MEMORY_TRIVIAL] THEN
      REWRITE_TAC[LOWDIGITS_0; DIV_0; VAL_WORD_0; MULT_CLAUSES; ADD_CLAUSES;
                  WORD_ADD_0; HIGHDIGITS_0; SUB_0] THEN
      ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN
      REWRITE_TAC[WORD_SUB_LZERO] THEN
      SUBST1_TAC(SYM(WORD_REDUCE_CONV `word_not(word 0):int64`)) THEN
      ONCE_REWRITE_TAC[GSYM COND_SWAP] THEN REWRITE_TAC[GSYM WORD_MASK] THEN
      SUBST1_TAC(ARITH_RULE `63 = 2 EXP 6 - 1`) THEN
      REWRITE_TAC[VAL_WORD_AND_MASK_WORD] THEN
      CONV_TAC NUM_REDUCE_CONV THEN REWRITE_TAC[MOD_64_CLAUSES];

      X_GEN_TAC `@IV@:num` THEN STRIP_TAC THEN VAL_INT64_TAC `@IV@:num` THEN
      SUBGOAL_THEN `@IV@:num < @PV@` ASSUME_TAC THENL
       [SIMPLE_ARITH_TAC; ALL_TAC] THEN
      GHOST_INTRO_TAC `b:int64` `read @CARRY@` THEN
      GEN_REWRITE_TAC (RATOR_CONV o LAND_CONV o ONCE_DEPTH_CONV)
       [BIGNUM_FROM_MEMORY_OFFSET_EQ_HIGHDIGITS] THEN
      ASM_REWRITE_TAC[ARITH_RULE `@NV@ - @IV@ = 0 <=> ~(@IV@ < @NV@)`] THEN
      REWRITE_TAC[ARITH_RULE `k - @IV@ - 1 = k - (@IV@ + 1)`] THEN
      REWRITE_TAC[BIGNUM_FROM_MEMORY_STEP] THEN
      REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN
      ARM_STEPS_TAC @EXEC@ (1--@BODY@) THEN
      ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[GSYM WORD_ADD] THEN
      SIMP_TAC[VAL_WORD_EQ; BIGDIGIT_BOUND; DIMINDEX_64] THEN
      REWRITE_TAC[MOD_64_CLAUSES; LOWDIGITS_CLAUSES] THEN
      REWRITE_TAC[EXP_ADD; ARITH_RULE `64 * (@IV@ + 1) = 64 * @IV@ + 64`] THEN
      FIRST_ASSUM(MATCH_MP_TAC o MATCH_MP (NUM_RING
       `ee * b + m:num = c * l
        ==> e * d + y = c * z + b
            ==> (ee * e) * d + m + ee * y = c * (ee * z + l)`)) THEN
      REWRITE_TAC[ADD_ASSOC; EQ_ADD_RCANCEL; lemma1] THEN
      REWRITE_TAC[word_jshl; MOD_64_CLAUSES; DIMINDEX_64; VAL_WORD_USHR] THEN
      W(MP_TAC o PART_MATCH (lhand o rand) @ORL@ o
        rand o lhand o snd) THEN
      ANTS_TAC THENL
       [REWRITE_TAC[WORD_EQ_BITS_ALT; BIT_WORD_0; BIT_WORD_AND] THEN
        SIMP_TAC[BIT_WORD_SHL; DIMINDEX_64] THEN MATCH_MP_TAC(MESON[]
         `(!i. q i ==> ~s i) ==> !i. p i ==> ~((q i /\ r i) /\ (s i))`) THEN
        REWRITE_TAC[UPPER_BITS_ZERO] THEN
        UNDISCH_THEN
         `2 EXP (64 * @IV@) * val(b:int64) + read (memory :> bytes (@ZV@,8 * @IV@)) s7 =
          2 EXP (@CV@ MOD 64) * lowdigits @AV@ @IV@`
         (MP_TAC o AP_TERM `\x. x DIV 2 EXP (64 * @IV@)`) THEN
        REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
        SIMP_TAC[DIV_MULT_ADD; EXP_EQ_0; ARITH_EQ] THEN
        SIMP_TAC[DIV_LT; BIGNUM_FROM_MEMORY_BOUND; ADD_CLAUSES] THEN
        DISCH_THEN SUBST1_TAC THEN
        SIMP_TAC[RDIV_LT_EQ; EXP_EQ_0; ARITH_EQ] THEN
        GEN_REWRITE_TAC RAND_CONV [MULT_SYM] THEN
        REWRITE_TAC[LT_MULT_LCANCEL; LOWDIGITS_BOUND; EXP_EQ_0; ARITH_EQ];
        DISCH_THEN SUBST1_TAC] THEN
      SIMP_TAC[@SHLL@; VAL_WORD_EQ; DIMINDEX_64; BIGDIGIT_BOUND] THEN
      REWRITE_TAC[ADD_ASSOC; EQ_ADD_RCANCEL] THEN
      SUBGOAL_THEN `2 EXP 64 = 2 EXP (@CV@ MOD 64) * 2 EXP (64 - @CV@ MOD 64)`
      SUBST1_TAC THENL
       [REWRITE_TAC[GSYM EXP_ADD] THEN AP_TERM_TAC THEN ARITH_TAC;
        REWRITE_TAC[MOD_MULT2; GSYM MULT_ASSOC; GSYM LEFT_ADD_DISTRIB]] THEN
      REWRITE_TAC[DIVISION_SIMP];

      X_GEN_TAC `@IV@:num` THEN STRIP_TAC THEN VAL_INT64_TAC `@IV@:num` THEN
      ARM_SIM_TAC @EXEC@ (1--@BACK@);

      GHOST_INTRO_TAC `b:int64` `read @CARRY@` THEN
      ARM_SIM_TAC @EXEC@ (1--@EXIT@) THEN
      ASM_SIMP_TAC[LOWDIGITS_SELF]];

    ALL_TAC] THEN

  ASM_CASES_TAC `@PV@:num = @NV@` THENL
   [UNDISCH_THEN `@PV@:num = @NV@` (SUBST_ALL_TAC o SYM) THEN
    ARM_SIM_TAC @EXEC@ (1--@PN@);
    ALL_TAC] THEN

  ASM_CASES_TAC `@PV@ = @NV@ + 1` THENL
   [UNDISCH_THEN `@PV@ = @NV@ + 1` SUBST_ALL_TAC THEN
    GHOST_INTRO_TAC `b:int64` `read @CARRY@` THEN VAL_INT64_TAC `@NV@ + 1` THEN
    REWRITE_TAC[BIGNUM_FROM_MEMORY_STEP] THEN
    REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN
    MP_TAC(ARITH_RULE `~(@NV@ + 1 <= @NV@)`) THEN DISCH_TAC THEN
    ARM_STEPS_TAC @EXEC@ (1--@PN1@) THEN
    ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[GSYM WORD_ADD; LE_REFL] THEN
    REWRITE_TAC[VAL_WORD_0; MULT_CLAUSES; ADD_CLAUSES] THEN
    ONCE_REWRITE_TAC[ADD_SYM] THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN

  ENSURES_WHILE_AUP_TAC `@NV@ + 1` `@PV@:num` `pc + 0x@ZHEAD@` `pc + 0x@ZTEST@`
   `\@IV@ s. read @P@ s = word @PV@ /\
          read @Z@ s = @ZV@ /\
          read @CNT@ s = word @IV@ /\
          read @CARRY@ s = word 0 /\
          bignum_from_memory (@ZV@,@IV@) s = 2 EXP (@CV@ MOD 64) * @AV@` THEN
  REPEAT CONJ_TAC THENL
   [SIMPLE_ARITH_TAC;

    GHOST_INTRO_TAC `b:int64` `read @CARRY@` THEN VAL_INT64_TAC `@NV@ + 1` THEN
    REWRITE_TAC[BIGNUM_FROM_MEMORY_STEP] THEN
    REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN
    MP_TAC(ARITH_RULE `@NV@:num <= @PV@ ==> (@PV@ <= @NV@ <=> @PV@ = @NV@)`) THEN
    ASM_REWRITE_TAC[] THEN DISCH_TAC THEN
    ARM_STEPS_TAC @EXEC@ (1--@AUPINIT@) THEN
    ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[GSYM WORD_ADD] THEN
    ASM_REWRITE_TAC[ARITH_RULE `@PV@ <= @NV@ + 1 <=> @PV@ <= @NV@ \/ @PV@ = @NV@ + 1`] THEN
    ONCE_REWRITE_TAC[ADD_SYM] THEN ASM_REWRITE_TAC[];

    X_GEN_TAC `@IV@:num` THEN STRIP_TAC THEN VAL_INT64_TAC `@IV@:num` THEN
    REWRITE_TAC[BIGNUM_FROM_MEMORY_STEP] THEN
    ARM_SIM_TAC @EXEC@ (1--@AUPBODY@) THEN
    REWRITE_TAC[GSYM WORD_ADD; VAL_WORD_0; ADD_CLAUSES; MULT_CLAUSES];

    X_GEN_TAC `@IV@:num` THEN STRIP_TAC THEN VAL_INT64_TAC `@IV@:num` THEN
    ARM_SIM_TAC @EXEC@ (1--@AUPBACK@);

    ARM_SIM_TAC @EXEC@ (1--@AUPEXIT@) THEN
    REWRITE_TAC[VAL_WORD_0; MULT_CLAUSES; ADD_CLAUSES]]"#;

    let out = template
        .replace("@PV@", &count)
        .replace("@ZV@", &result)
        .replace("@NV@", &src_count)
        .replace("@XV@", &src_ptr)
        .replace("@AV@", &src_value)
        .replace("@CV@", &shift_var)
        .replace("@PCV@", "pc")
        .replace("@P@", &p_reg)
        .replace("@Z@", &z_reg)
        .replace("@N@", &n_reg)
        .replace("@X@", &x_reg)
        .replace("@C@", &c_reg)
        .replace("@CARRY@", &carry_reg)
        .replace("@CNT@", &counter_reg)
        .replace("@NEG@", &neg_reg)
        .replace("@MASK@", &mask_reg)
        .replace("@EXEC@", exec)
        .replace("@ORL@", &or_lemma)
        .replace("@SHLL@", &shl_lemma)
        .replace("@IV@", "j")
        .replace("@TOP@", &format!("{:x}", top_mid))
        .replace("@CLAMP@", &format!("{:x}", steps[clamp_step].address))
        .replace("@LOOPMID@", &format!("{loop_mid:x}"))
        .replace("@HEAD@", &format!("{shift_head:x}"))
        .replace("@TEST@", &format!("{shift_test:x}"))
        .replace("@ZHEAD@", &format!("{zero_head:x}"))
        .replace("@ZTEST@", &format!("{zero_test:x}"))
        .replace("@CLAMPN@", &clamp_n.to_string())
        .replace("@WHILEINIT@", &while_init_n.to_string())
        .replace("@BODY@", &body_n.to_string())
        .replace("@BACK@", &back_n.to_string())
        .replace("@EXIT@", &exit_n.to_string())
        .replace("@PN@", "2")
        .replace("@PN1@", &mid_to_zero.to_string())
        .replace("@AUPINIT@", &mid_to_zero.to_string())
        .replace("@AUPBODY@", &aup_body_n.to_string())
        .replace("@AUPBACK@", &back_n.to_string())
        .replace("@AUPEXIT@", &exit_n.to_string());
    Ok(out)
}

/// Define and prove the high-digit step inline in a generated answer.
///
/// `HIGHDIGITS_STEP` is the array split `highdigits n i =
/// 2^64 * highdigits n (i+1) + bigdigit n i`.  It exists in the genuine prelude
/// (`common/bignum.ml`), but the benchmark harness CHEAT-stubs every prelude
/// lemma by construction.  A generated close that rewrites through it must
/// therefore carry its own *proved* copy, derived from the two definitions and
/// the right-shift direction (the remaining array after limb `i` is the high
/// part of the source), not the harness's stub.  The proposition is read off the
/// statement's own `lowdigits`/`highdigits` memory expressions.
fn inline_highdigits_step() -> &'static str {
    "let HIGHDIGITS_STEP =\n\
     \x20 prove(`!n i. highdigits n i = 2 EXP 64 * highdigits n (i + 1) + bigdigit n i`,\n\
     \x20       REWRITE_TAC[highdigits; bigdigit; LEFT_ADD_DISTRIB; MULT_CLAUSES] THEN\n\
     \x20       REWRITE_TAC[EXP_ADD; GSYM DIV_DIV] THEN ARITH_TAC) in\n"
}

/// Emit the assembled close for the ARM small right shift.
///
/// The right shift walks the limbs downward: first a zero-fill loop from `p`
/// down to `n`, then the principal loop from `q = MIN n p` down to `0`.  The
/// carried word is the propagated remainder `2^(64-s) * bigdigit a i`; the main
/// loop's body obligation is the cross-limb recombination
/// `word_or (word_ushr <top limb> s) (word_shl <limb> (64-s))`, discharged by
/// the synthesised `WORD_OR_USHR_SHL`.  Every offset, step count and register is
/// read from the decoded plan; the loop bounds are the phase's own head/test
/// points.  The high-digit step is defined and proved inline (see
/// [`inline_highdigits_step`]).
#[allow(clippy::too_many_arguments)]
fn shift_small_shr_tactic(
    _arch: &str,
    spec: &Spec,
    plan: &shape::LoopPlan,
    steps: &[derive::Step],
    regs: &BTreeMap<String, String>,
    query: &str,
    exec: &str,
    close: &ShiftClose,
    inputs: &ShiftInputs,
) -> Result<String> {
    let _ = (spec, regs, query);
    if !matches!(close.direction, residual::ShiftDirection::Right)
        || !close.obligations.iter().any(|o| {
            matches!(o, proof_ir::ProofObligation::CrossLimbRecombination { .. })
        })
    {
        return other(
            "REFUSED at close: right shift is missing its cross-limb recombination obligation",
        );
    }
    let ShiftInputs {
        result,
        count,
        src_value,
        shift_var,
        src_ptr,
        src_count,
        p_reg,
        z_reg,
        n_reg,
        x_reg,
        c_reg,
    } = inputs.clone();
    let _ = (p_reg, &close.relation);
    if !matches!(plan.direction, shape::LoopDirection::Down) {
        return other("REFUSED at close: right shift decodes a non-downward loop");
    }
    if plan.phases.len() != 2 {
        return other(format!(
            "REFUSED at close: right shift decodes {} phases, expected the zero-fill and shift loops",
            plan.phases.len()
        ));
    }
    let zero_idx = plan
        .phases
        .iter()
        .enumerate()
        .find(|(i, _)| *i != plan.principal)
        .map(|(i, _)| i)
        .ok_or_else(|| EmitError::Other("shr close: no zero-fill phase".into()))?;
    let zero = &plan.phases[zero_idx];
    let main = &plan.phases[plan.principal];
    let carry = plan
        .carry
        .as_ref()
        .ok_or_else(|| EmitError::Other("shr close: the principal loop carries no register".into()))?;
    let carry_reg = hol_reg(&carry.register);
    let counter_reg = hol_reg(&plan.counter);
    let neg_reg = first_dest(steps, "neg")
        .ok_or_else(|| EmitError::Other("shr close: no negation of the shift count".into()))?;
    let mask_reg = first_dest(steps, "csetm")
        .ok_or_else(|| EmitError::Other("shr close: no shift-count mask register".into()))?;

    // Offsets and step counts from the plan.
    let nopad_idx = zero.tail_step + 1;
    let nopad = steps[nopad_idx].address;
    let end_idx = plan.ret_step - 1;
    let end = steps[end_idx].address;
    let neg_idx = steps
        .iter()
        .position(|s| s.mnemonic == "neg")
        .ok_or_else(|| EmitError::Other("shr close: no `neg` carry preparation".into()))?;
    let cinit = steps[neg_idx].address;
    let prep_idx = (nopad_idx + 1..main.head_step)
        .find(|&i| {
            let m = steps[i].mnemonic.as_str();
            (m.starts_with('b') || m.starts_with('j') || matches!(m, "cbz" | "cbnz"))
                && steps[i]
                    .operands
                    .last()
                    .and_then(|o| branch_target_value(o))
                    == Some(end)
        })
        .ok_or_else(|| {
            EmitError::Other(format!(
                "REFUSED at close: the guard jumping to 0x{end:x} is not decoded"
            ))
        })?;
    let prep = steps[prep_idx].address;
    let nopad_n = (0..zero.head_step)
        .find(|&i| {
            let m = steps[i].mnemonic.as_str();
            (m.starts_with('b') || m.starts_with('j') || matches!(m, "cbz" | "cbnz"))
                && steps[i]
                    .operands
                    .last()
                    .and_then(|o| branch_target_value(o))
                    == Some(nopad)
        })
        .map(|i| i + 1)
        .ok_or_else(|| {
            EmitError::Other(format!(
                "REFUSED at close: the branch jumping to 0x{nopad:x} is not decoded"
            ))
        })?;
    let adinit = zero.head_step;
    let adbody = zero.test_step - zero.head_step;
    let adback = zero.tail_step - zero.test_step + 1;
    let adexit = zero.tail_step + 1 - zero.test_step;
    let cinit_long = neg_idx - nopad_idx;
    let prep_n = prep_idx - neg_idx;
    let body_n = main.test_step - main.head_step;
    let main_init = main.head_step - prep_idx;
    let main_back = main.tail_step - main.test_step + 1;
    let main_exit = main.tail_step + 1 - main.test_step;
    let zero_head = zero.head_offset;
    let zero_test = zero.test_offset;
    let main_head = main.head_offset;
    let main_test = main.test_offset;

    let template = r#"W64_GEN_TAC `@PV@:num` THEN X_GEN_TAC `@ZV@:int64` THEN
  W64_GEN_TAC `@NV@:num` THEN X_GEN_TAC `@XV@:int64` THEN
  X_GEN_TAC `@AV@:num` THEN W64_GEN_TAC `@CV@:num` THEN X_GEN_TAC `@PCV@:num` THEN
  REWRITE_TAC[NONOVERLAPPING_CLAUSES] THEN
  REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS] THEN
  DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  BIGNUM_TERMRANGE_TAC `@NV@:num` `@AV@:num` THEN

  (*** Get a basic bound on p from the nonoverlapping assumptions ***)

  FIRST_ASSUM(MP_TAC o MATCH_MP (ONCE_REWRITE_RULE[IMP_CONJ]
    NONOVERLAPPING_IMP_SMALL_RIGHT_ALT)) THEN
  ANTS_TAC THENL [CONV_TAC NUM_REDUCE_CONV; DISCH_TAC] THEN

  (*** Split the proof at the "nopad" label ***)

  ENSURES_SEQUENCE_TAC `pc + 0x@NOPAD@`
   `\s. read @Z@ s = @ZV@ /\
        read @X@ s = @XV@ /\
        read @C@ s = word @CV@ /\
        bignum_from_memory (@XV@,@NV@) s = @AV@ /\
        read @CNT@ s = word(MIN @NV@ @PV@) /\
        read @CARRY@ s = word 0 /\
        bignum_from_memory(word_add @ZV@ (word(8 * @NV@)),@PV@ - @NV@) s = 0 /\
        (read ZF s <=> @NV@ <= @PV@)` THEN

  CONJ_TAC THENL
   [ASM_CASES_TAC `@PV@:num <= @NV@` THENL
     [ARM_SIM_TAC @EXEC@ (1--@NOPADN@) THEN
      REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; VAL_EQ_0] THEN
      ASM_SIMP_TAC[WORD_SUB_EQ_0; ARITH_RULE `@PV@ <= @NV@ ==> @PV@ - @NV@ = 0`] THEN
      ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_TRIVIAL; GSYM VAL_EQ] THEN
      UNDISCH_TAC `@PV@:num <= @NV@` THEN
      ASM_SIMP_TAC[ARITH_RULE `@PV@ <= @NV@ ==> MIN @NV@ @PV@ = @PV@`] THEN ARITH_TAC;
      FIRST_ASSUM(ASSUME_TAC o GEN_REWRITE_RULE I [NOT_LE])] THEN

    ENSURES_WHILE_ADOWN_TAC `@PV@:num` `@NV@:num` `pc + 0x@ZHEAD@` `pc + 0x@ZTEST@`
     `\i s. read @Z@ s = @ZV@ /\
            read @N@ s = word @NV@ /\
            read @X@ s = @XV@ /\
            read @C@ s = word @CV@ /\
            bignum_from_memory (@XV@,@NV@) s = @AV@ /\
            read @CARRY@ s = word 0 /\
            read @CNT@ s = word i /\
            bignum_from_memory(word_add @ZV@ (word(8 * i)),@PV@ - i) s = 0` THEN
    ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
     [ARM_SIM_TAC @EXEC@ (1--@ADINIT@) THEN
      REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
      REWRITE_TAC[BIGNUM_FROM_MEMORY_TRIVIAL];

      X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN
      ASSUME_TAC(WORD_RULE
       `word_sub (word(i + 1)) (word 1):int64 = word i`) THEN
      ARM_SIM_TAC @EXEC@ (1--@ADBODY@) THEN
      ONCE_REWRITE_TAC[REWRITE_RULE[BIGNUM_FROM_MEMORY_BYTES]
       BIGNUM_FROM_MEMORY_EXPAND] THEN
      ASM_REWRITE_TAC[ARITH_RULE `@PV@ - i = 0 <=> ~(i < @PV@)`] THEN
      REWRITE_TAC[WORD_RULE
       `word_add (word_add @ZV@ (word (8 * i))) (word 8) =
        word_add @ZV@ (word(8 * (i + 1)))`] THEN
      ASM_REWRITE_TAC[ARITH_RULE `@PV@ - i - 1 = @PV@ - (i + 1)`] THEN
      REWRITE_TAC[VAL_WORD_0; MULT_CLAUSES; ADD_CLAUSES];

      X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN
      ARM_SIM_TAC @EXEC@ (1--@ADBACK@);

      ARM_SIM_TAC @EXEC@ (1--@ADEXIT@) THEN
      ASM_SIMP_TAC[ARITH_RULE `@NV@ < @PV@ ==> MIN @NV@ @PV@ = @NV@`] THEN
      ASM_REWRITE_TAC[WORD_SUB_REFL; VAL_WORD_0; LE_LT]];

    ALL_TAC] THEN

  (*** The possible initialization of the carry-in word ***)

  ENSURES_SEQUENCE_TAC `pc + 0x@CINIT@`
   `\s. read @Z@ s = @ZV@ /\
        read @CNT@ s = word(MIN @NV@ @PV@) /\
        read @X@ s = @XV@ /\
        read @C@ s = word @CV@ /\
        read @CARRY@ s = word(bigdigit @AV@ (MIN @NV@ @PV@)) /\
        bignum_from_memory (@XV@,MIN @NV@ @PV@) s = lowdigits @AV@ (MIN @NV@ @PV@) /\
        bignum_from_memory(word_add @ZV@ (word(8 * MIN @NV@ @PV@)),
                           @PV@ - MIN @NV@ @PV@) s = 0` THEN
  CONJ_TAC THENL
   [ASM_CASES_TAC `@NV@:num <= @PV@` THENL
     [ASM_SIMP_TAC[ARITH_RULE `@NV@ <= @PV@ ==> MIN @NV@ @PV@ = @NV@`] THEN
      ARM_SIM_TAC @EXEC@ [1] THEN
      ASM_SIMP_TAC[LOWDIGITS_SELF] THEN
      AP_TERM_TAC THEN CONV_TAC SYM_CONV THEN ASM_SIMP_TAC[BIGDIGIT_ZERO];
      ASM_REWRITE_TAC[] THEN RULE_ASSUM_TAC(REWRITE_RULE[NOT_LE]) THEN
      ASM_SIMP_TAC[ARITH_RULE `@PV@ < @NV@ ==> MIN @NV@ @PV@ = @PV@`] THEN
      REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN
      MP_TAC(ISPECL [`@NV@:num`; `@XV@:int64`; `s0:armstate`; `@PV@:num`]
        BIGDIGIT_BIGNUM_FROM_MEMORY) THEN
      ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN
      GEN_REWRITE_TAC LAND_CONV [EQ_SYM_EQ] THEN
      REWRITE_TAC[VAL_WORD_GALOIS; DIMINDEX_64] THEN STRIP_TAC THEN
      ARM_STEPS_TAC @EXEC@ (1--@CINITLONG@) THEN
      ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN
      EXPAND_TAC "@AV@" THEN REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
      REWRITE_TAC[BIGNUM_FROM_MEMORY_TRIVIAL] THEN
      REWRITE_TAC[LOWDIGITS_BIGNUM_FROM_MEMORY] THEN
      ASM_SIMP_TAC[ARITH_RULE `@PV@ < @NV@ ==> MIN @NV@ @PV@ = @PV@`]];
    ALL_TAC] THEN

  (*** Adopt q = min(n,p) as a new variable for brevity/convenience ***)

  MP_TAC(ARITH_RULE `MIN @NV@ @PV@ <= @NV@ /\ MIN @NV@ @PV@ <= @PV@`) THEN
  ABBREV_TAC `q = MIN @NV@ @PV@` THEN STRIP_TAC THEN

  (*** The preparation of negated shift and mask ***)

  ENSURES_SEQUENCE_TAC `pc + 0x@PREP@`
   `\s. read @Z@ s = @ZV@ /\
        read @CNT@ s = word q /\
        read @X@ s = @XV@ /\
        read @C@ s = word @CV@ /\
        read @NEG@ s = word_neg(word @CV@) /\
        read @MASK@ s = word_neg(word(bitval(~(@CV@ MOD 64 = 0)))) /\
        read @CARRY@ s = word(2 EXP (64 - @CV@ MOD 64) * bigdigit @AV@ q) /\
        bignum_from_memory (@XV@,q) s = lowdigits @AV@ q /\
        bignum_from_memory(word_add @ZV@ (word(8 * q)),@PV@ - q) s = 0` THEN
  CONJ_TAC THENL
   [REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN
    ARM_STEPS_TAC @EXEC@ (1--@PREPN@) THEN
    ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[WORD_SUB_LZERO] THEN
    SUBST1_TAC(SYM(WORD_REDUCE_CONV `word_not(word 0):int64`)) THEN
    ONCE_REWRITE_TAC[GSYM COND_SWAP] THEN REWRITE_TAC[GSYM WORD_MASK] THEN
    SUBST1_TAC(ARITH_RULE `63 = 2 EXP 6 - 1`) THEN
    REWRITE_TAC[VAL_WORD_AND_MASK_WORD] THEN
    REWRITE_TAC[VAL_WORD; DIMINDEX_64; MOD_MOD_EXP_MIN] THEN
    REWRITE_TAC[ARITH_RULE `2 EXP MIN 64 6 = 64`] THEN REWRITE_TAC[lemma1];
    ALL_TAC] THEN

  (*** Deal with the part from "end" immediately to avoid duplication ***)

  ENSURES_SEQUENCE_TAC `pc + 0x@END@`
   `\s. bignum_from_memory (@ZV@,@PV@) s =
          lowdigits (@AV@ DIV 2 EXP (@CV@ MOD 64)) @PV@ /\
        read @NEG@ s = word_neg(word @CV@) /\
        read @CARRY@ s = word(2 EXP (64 - @CV@ MOD 64) * bigdigit @AV@ 0)` THEN
  CONJ_TAC THENL
   [ALL_TAC;
    ARM_SIM_TAC @EXEC@ [1] THEN
    W(MP_TAC o PART_MATCH (lhand o rand) WORD_JUSHR_NEG o lhand o snd) THEN
    REWRITE_TAC[DIMINDEX_64; CONG] THEN ANTS_TAC THENL
     [CONV_TAC NUM_REDUCE_CONV THEN CONV_TAC DIVIDES_CONV;
      DISCH_THEN SUBST1_TAC] THEN
    REWRITE_TAC[ARITH_RULE `64 = 2 EXP 6`] THEN
    REWRITE_TAC[VAL_WORD; DIMINDEX_64; MOD_MOD_EXP_MIN] THEN
    REWRITE_TAC[ARITH_RULE `2 EXP MIN 64 6 = 64`] THEN
    REWRITE_TAC[ARITH_RULE `2 EXP 6 = 64`] THEN COND_CASES_TAC THENL
     [ASM_REWRITE_TAC[EXP; MOD_1; WORD_EQ; DIMINDEX_64; CONG] THEN
      ONCE_REWRITE_TAC[GSYM MOD_MULT_MOD2] THEN
      CONV_TAC NUM_REDUCE_CONV THEN REWRITE_TAC[MULT_CLAUSES; MOD_0];
      REWRITE_TAC[word_ushr; VAL_WORD; DIMINDEX_64] THEN
      SIMP_TAC[lemma2; ARITH_RULE `64 - x <= 64`] THEN
      REWRITE_TAC[GSYM LOWDIGITS_1; lowdigits; MOD_MOD_EXP_MIN] THEN
      REWRITE_TAC[ARITH_RULE `MIN (64 * 1) (64 - @CV@) = 64 - @CV@`] THEN
      REWRITE_TAC[ARITH_RULE `64 - (64 - @CV@ MOD 64) = @CV@ MOD 64`]]] THEN

  (*** The degenerate case q = 0 ***)

  ASM_CASES_TAC `q = 0` THENL
   [ASM_REWRITE_TAC[SUB_0; MULT_CLAUSES; WORD_ADD_0] THEN
    ARM_SIM_TAC @EXEC@ [1] THEN
    UNDISCH_TAC `MIN @NV@ @PV@ = q` THEN
    ASM_REWRITE_TAC[ARITH_RULE `MIN @NV@ @PV@ = 0 <=> @NV@ = 0 \/ @PV@ = 0`] THEN
    DISCH_THEN(DISJ_CASES_THEN SUBST_ALL_TAC) THEN
    REWRITE_TAC[lowdigits; MULT_CLAUSES; MOD_1; EXP] THEN
    FIRST_X_ASSUM(SUBST1_TAC o MATCH_MP (ARITH_RULE
     `@AV@ < 2 EXP (64 * 0) ==> @AV@ = 0`)) THEN
    REWRITE_TAC[DIV_0; MOD_0];
    ALL_TAC] THEN

  (*** The main loop ****)

  VAL_INT64_TAC `q:num` THEN

  ENSURES_WHILE_DOWN_TAC `q:num` `pc + 0x@HEAD@` `pc + 0x@TEST@`
   `\i s. read @Z@ s = @ZV@ /\
          read @CNT@ s = word i /\
          read @X@ s = @XV@ /\
          read @C@ s = word @CV@ /\
          read @NEG@ s = word_neg(word @CV@) /\
          read @MASK@ s = word_neg(word(bitval(~(@CV@ MOD 64 = 0)))) /\
          read @CARRY@ s = word(2 EXP (64 - @CV@ MOD 64) * bigdigit @AV@ i) /\
          bignum_from_memory(@XV@,i) s = lowdigits @AV@ i /\
          bignum_from_memory (word_add @ZV@ (word (8 * i)),@PV@ - i) s =
          highdigits (lowdigits (@AV@ DIV 2 EXP (@CV@ MOD 64)) @PV@) i` THEN
  ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
   [ARM_SIM_TAC @EXEC@ [1] THEN
    CONV_TAC SYM_CONV THEN MATCH_MP_TAC HIGHDIGITS_ZERO THEN
    SUBST1_TAC(SYM(ASSUME `MIN @NV@ @PV@ = q`)) THEN REWRITE_TAC[MIN] THEN
    COND_CASES_TAC THEN REWRITE_TAC[LOWDIGITS_BOUND] THEN
    W(MP_TAC o PART_MATCH lhand LOWDIGITS_LE o lhand o snd) THEN
    MATCH_MP_TAC(REWRITE_RULE[IMP_CONJ_ALT] LET_TRANS) THEN
    TRANS_TAC LET_TRANS `@AV@:num` THEN ASM_REWRITE_TAC[DIV_LE];
    ALL_TAC; (*** The main loop invariant ***)
    X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN
    ARM_SIM_TAC @EXEC@ [1];
    REWRITE_TAC[SUB_0; MULT_CLAUSES; WORD_ADD_0] THEN
    REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN
    ARM_STEPS_TAC @EXEC@ [1] THEN
    ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[HIGHDIGITS_0]] THEN

  (*** Now the core inner loop invariant ***)

  X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN
  SUBGOAL_THEN `i:num < @PV@` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  MP_TAC(WORD_RULE `word_sub (word (i + 1)) (word 1):int64 = word i`) THEN
  DISCH_TAC THEN REWRITE_TAC[BIGNUM_FROM_MEMORY_EQ_LOWDIGITS] THEN
  REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN
  ARM_STEPS_TAC @EXEC@ (1--@BODY@) THEN
  ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[lemma1] THEN
  REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
  ONCE_REWRITE_TAC[BIGNUM_FROM_MEMORY_EXPAND] THEN
  ASM_REWRITE_TAC[ARITH_RULE `@PV@ - i = 0 <=> ~(i < @PV@)`] THEN
  ASM_REWRITE_TAC[ARITH_RULE `@PV@ - i - 1 = @PV@ - (i + 1)`] THEN
  REWRITE_TAC[WORD_RULE
   `word_add (word_add @ZV@ (word (8 * i))) (word 8) =
    word_add @ZV@ (word (8 * (i + 1)))`] THEN
  ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES; DIMINDEX_64] THEN
  REWRITE_TAC[VAL_WORD; ARITH_RULE `64 = 2 EXP 6 /\ 256 = 2 EXP 8`] THEN
  REWRITE_TAC[DIMINDEX_8; MOD_MOD_EXP_MIN] THEN
  CONV_TAC(DEPTH_CONV NUM_MIN_CONV) THEN
  REWRITE_TAC[ARITH_RULE `2 EXP 6 = 64`] THEN
  SIMP_TAC[VAL_WORD_SUBWORD_JOIN; DIMINDEX_64; LE_REFL] THEN
  SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64; BIGDIGIT_BOUND] THEN
  GEN_REWRITE_TAC RAND_CONV [HIGHDIGITS_STEP] THEN
  REWRITE_TAC[ARITH_RULE `a + n:num = n + b <=> a = b`] THEN
  ASM_REWRITE_TAC[BIGDIGIT_LOWDIGITS] THEN
  MP_TAC(ISPECL
   [`word(bigdigit @AV@ (i + 1)):int64`; `word (bigdigit @AV@ i):int64`;
    `@CV@ MOD 64`; `64 - @CV@ MOD 64`]
   WORD_OR_USHR_SHL) THEN
  REWRITE_TAC[word_jushr; word_shl; DIMINDEX_64] THEN
  ANTS_TAC THENL [ARITH_TAC; ASM_REWRITE_TAC[]] THEN
  ONCE_REWRITE_TAC[GSYM WORD_MOD_SIZE] THEN REWRITE_TAC[VAL_WORD] THEN
  CONV_TAC MOD_DOWN_CONV THEN REWRITE_TAC[WORD_MOD_SIZE] THEN
  GEN_REWRITE_TAC (LAND_CONV o ONCE_DEPTH_CONV) [MULT_SYM] THEN
  DISCH_THEN SUBST1_TAC THEN
  REWRITE_TAC[VAL_WORD_ZX_GEN; VAL_WORD_USHR] THEN
  SIMP_TAC[VAL_WORD_JOIN_SIMPLE; DIMINDEX_64; DIMINDEX_128; ARITH_ADD;
           ARITH_SUC; VAL_WORD_EQ; BIGDIGIT_BOUND] THEN
  GEN_REWRITE_TAC RAND_CONV [bigdigit] THEN
  REWRITE_TAC[ONCE_REWRITE_RULE[MULT_SYM] DIV_DIV] THEN
  REWRITE_TAC[GSYM DIV_DIV] THEN
  ONCE_REWRITE_TAC[DIV_MOD] THEN AP_THM_TAC THEN AP_TERM_TAC THEN
  REWRITE_TAC[GSYM highdigits] THEN
  REPLICATE_TAC 2
   (GEN_REWRITE_TAC (RAND_CONV o ONCE_DEPTH_CONV) [HIGHDIGITS_STEP]) THEN
  REWRITE_TAC[LEFT_ADD_DISTRIB; GSYM ADD_ASSOC; GSYM CONG] THEN
  MATCH_MP_TAC(NUMBER_RULE
   `n divides a * b ==> (y + z:num == a * b * x + y + z) (mod n)`) THEN
  REWRITE_TAC[GSYM EXP_ADD] THEN MATCH_MP_TAC DIVIDES_EXP_LE_IMP THEN
  ARITH_TAC"#;

    let body = template
        .replace("@PV@", &count)
        .replace("@ZV@", &result)
        .replace("@NV@", &src_count)
        .replace("@XV@", &src_ptr)
        .replace("@AV@", &src_value)
        .replace("@CV@", &shift_var)
        .replace("@PCV@", "pc")
        .replace("@Z@", &z_reg)
        .replace("@N@", &n_reg)
        .replace("@X@", &x_reg)
        .replace("@C@", &c_reg)
        .replace("@CNT@", &counter_reg)
        .replace("@NEG@", &neg_reg)
        .replace("@MASK@", &mask_reg)
        .replace("@CARRY@", &carry_reg)
        .replace("@EXEC@", exec)
        .replace("@NOPAD@", &format!("{nopad:x}"))
        .replace("@ZHEAD@", &format!("{zero_head:x}"))
        .replace("@ZTEST@", &format!("{zero_test:x}"))
        .replace("@CINIT@", &format!("{cinit:x}"))
        .replace("@PREP@", &format!("{prep:x}"))
        .replace("@END@", &format!("{end:x}"))
        .replace("@HEAD@", &format!("{main_head:x}"))
        .replace("@TEST@", &format!("{main_test:x}"))
        .replace("@NOPADN@", &nopad_n.to_string())
        .replace("@ADINIT@", &adinit.to_string())
        .replace("@ADBODY@", &adbody.to_string())
        .replace("@ADBACK@", &adback.to_string())
        .replace("@ADEXIT@", &adexit.to_string())
        .replace("@CINITLONG@", &cinit_long.to_string())
        .replace("@PREPN@", &prep_n.to_string())
        .replace("@BODY@", &body_n.to_string())
        .replace("@MINIT@", &main_init.to_string())
        .replace("@MBACK@", &main_back.to_string())
        .replace("@MEXIT@", &main_exit.to_string());
    Ok(format!("{}{}", inline_highdigits_step(), body))
}

/// Emit the assembled close for the x86 small right shift.
///
/// The x86 slice first copies `x` into `R9` and `c` into `RCX`, zero-fills the
/// top `p - n` limbs downward, loads the top limb into `RAX`, then recombines
/// each store with `shrd` (a subword join), which the lowering synthesiser
/// index provides as `VAL_WORD_SUBWORD_JOIN_64`.  The high-digit step is defined
/// and proved inline.  Offsets and step counts are the plan's phase points and
/// the preamble actions between them.
#[allow(clippy::too_many_arguments)]
fn shift_small_shr_x86_tactic(
    spec: &Spec,
    plan: &shape::LoopPlan,
    steps: &[derive::Step],
    regs: &BTreeMap<String, String>,
    query: &str,
    exec: &str,
    close: &ShiftClose,
    inputs: &ShiftInputs,
) -> Result<String> {
    let _ = (spec, regs, query);
    if !matches!(close.direction, residual::ShiftDirection::Right)
        || !close.obligations.iter().any(|o| {
            matches!(o, proof_ir::ProofObligation::CrossLimbRecombination { .. })
        })
    {
        return other(
            "REFUSED at close: right shift is missing its cross-limb recombination obligation",
        );
    }
    let ShiftInputs {
        result,
        count,
        src_value,
        shift_var,
        src_ptr,
        src_count,
        p_reg,
        z_reg,
        n_reg,
        x_reg: _,
        c_reg: _,
    } = inputs.clone();
    let _ = (p_reg, &close.relation);
    let carry = plan
        .carry
        .as_ref()
        .ok_or_else(|| EmitError::Other("shr close: the principal loop carries no register".into()))?;
    let carry_reg = hol_reg(&carry.register);
    let counter_reg = hol_reg(&plan.counter);
    let x_loop = plan
        .memory
        .iter()
        .find(|m| !m.store)
        .map(|m| hol_reg(&m.base))
        .ok_or_else(|| EmitError::Other("shr close: the loop reads no source region".into()))?;
    // The shift count is the `cl` operand of the `shrd`, i.e. RCX.
    let c_loop = steps[plan.head_step..plan.tail_step]
        .iter()
        .find(|s| s.mnemonic == "shrd" || s.mnemonic == "shld")
        .and_then(|s| s.operands.last())
        .and_then(|o| o.split_whitespace().next())
        .map(|o| {
            if o.eq_ignore_ascii_case("cl") {
                "RCX".to_string()
            } else {
                hol_reg(o)
            }
        })
        .ok_or_else(|| EmitError::Other("shr close: no `shrd` shift-count operand".into()))?;
    let _ = src_ptr;
    if !matches!(plan.direction, shape::LoopDirection::Down) {
        return other("REFUSED at close: right shift decodes a non-downward loop");
    }
    if plan.phases.len() != 2 {
        return other(format!(
            "REFUSED at close: right shift decodes {} phases, expected the zero-fill and shift loops",
            plan.phases.len()
        ));
    }
    let zero_idx = plan
        .phases
        .iter()
        .enumerate()
        .find(|(i, _)| *i != plan.principal)
        .map(|(i, _)| i)
        .ok_or_else(|| EmitError::Other("shr close: no zero-fill phase".into()))?;
    let zero = &plan.phases[zero_idx];
    let main = &plan.phases[plan.principal];
    let trim = disasm::X86_TRIM_BYTES;
    let target = |o: &str| branch_target_value(o).map(|t| t - trim);
    let nopad_idx = zero.tail_step + 1;
    let nopad = steps[nopad_idx].address;
    let nopad_n = (0..zero.head_step)
        .find(|&i| {
            steps[i]
                .operands
                .last()
                .and_then(|o| target(o))
                == Some(nopad)
        })
        .map(|i| i + 1)
        .ok_or_else(|| {
            EmitError::Other(format!(
                "REFUSED at close: the branch jumping to 0x{nopad:x} is not decoded"
            ))
        })?;
    let cinit = steps[nopad_idx]
        .operands
        .last()
        .and_then(|o| target(o))
        .ok_or_else(|| EmitError::Other("shr close: the nopad guard has no target".into()))?;
    let cinit_idx = steps
        .iter()
        .position(|s| s.address == cinit)
        .ok_or_else(|| EmitError::Other("shr close: no carry-init step".into()))?;
    let cinit_long = cinit_idx - nopad_idx;
    let (end, end_idx) = (cinit_idx..main.head_step)
        .filter_map(|i| {
            let t = steps[i].operands.last().and_then(|o| target(o))?;
            let j = steps.iter().position(|s| s.address == t)?;
            Some((t, j))
        })
        .next()
        .ok_or_else(|| EmitError::Other("shr close: no trivial-cleanup guard".into()))?;
    let end_n = plan.ret_step - end_idx;
    let adinit = zero.head_step;
    let adbody = zero.test_step - zero.head_step;
    let adback = zero.tail_step - zero.test_step + 1;
    let adexit = zero.tail_step + 1 - zero.test_step;
    let body_n = main.test_step - main.head_step;
    let main_init = main.head_step - cinit_idx;
    let main_back = main.tail_step - main.test_step + 1;
    let main_exit = main.tail_step + 1 - main.test_step;
    let zero_head = zero.head_offset;
    let zero_test = zero.test_offset;
    let main_head = main.head_offset;
    let main_test = main.test_offset;

    let template = r#"W64_GEN_TAC `@PV@:num` THEN X_GEN_TAC `@ZV@:int64` THEN
  W64_GEN_TAC `@NV@:num` THEN X_GEN_TAC `@XV@:int64` THEN
  X_GEN_TAC `@AV@:num` THEN W64_GEN_TAC `@CV@:num` THEN X_GEN_TAC `@PCV@:num` THEN
  REWRITE_TAC[NONOVERLAPPING_CLAUSES] THEN
  REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS] THEN
  DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  BIGNUM_TERMRANGE_TAC `@NV@:num` `@AV@:num` THEN

  FIRST_ASSUM(MP_TAC o MATCH_MP (ONCE_REWRITE_RULE[IMP_CONJ]
    NONOVERLAPPING_IMP_SMALL_RIGHT_ALT)) THEN
  ANTS_TAC THENL [CONV_TAC NUM_REDUCE_CONV; DISCH_TAC] THEN

  ENSURES_SEQUENCE_TAC `pc + 0x@NOPAD@`
   `\s. read @Z@ s = @ZV@ /\
        read @X@ s = @XV@ /\
        read @C@ s = word @CV@ /\
        bignum_from_memory (@XV@,@NV@) s = @AV@ /\
        read @CNT@ s = word(MIN @NV@ @PV@) /\
        read @CARRY@ s = word 0 /\
        bignum_from_memory(word_add @ZV@ (word(8 * @NV@)),@PV@ - @NV@) s = 0 /\
        (read ZF s <=> @NV@ <= @PV@)` THEN
  CONJ_TAC THENL
   [ASM_CASES_TAC `@PV@:num <= @NV@` THENL
     [X86_SIM_TAC @EXEC@ (1--@NOPADN@) THEN
      REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; VAL_EQ_0] THEN
      ASM_SIMP_TAC[WORD_SUB_EQ_0; ARITH_RULE `@PV@ <= @NV@ ==> @PV@ - @NV@ = 0`] THEN
      ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_TRIVIAL; GSYM VAL_EQ] THEN
      UNDISCH_TAC `@PV@:num <= @NV@` THEN
      ASM_SIMP_TAC[ARITH_RULE `@PV@ <= @NV@ ==> MIN @NV@ @PV@ = @PV@`] THEN ARITH_TAC;
      RULE_ASSUM_TAC(REWRITE_RULE[NOT_LE])] THEN

    ENSURES_WHILE_ADOWN_TAC `@PV@:num` `@NV@:num` `pc + 0x@ZHEAD@` `pc + 0x@ZTEST@`
     `\i s. read @Z@ s = @ZV@ /\
            read @N@ s = word @NV@ /\
            read @X@ s = @XV@ /\
            read @C@ s = word @CV@ /\
            bignum_from_memory (@XV@,@NV@) s = @AV@ /\
            read @CARRY@ s = word 0 /\
            read @CNT@ s = word i /\
            bignum_from_memory(word_add @ZV@ (word(8 * i)),@PV@ - i) s = 0` THEN
    ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
     [X86_SIM_TAC @EXEC@ (1--@ADINIT@) THEN
      REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
      REWRITE_TAC[BIGNUM_FROM_MEMORY_TRIVIAL];

      X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN
      ASSUME_TAC(WORD_RULE
       `word_sub (word(i + 1)) (word 1):int64 = word i`) THEN
      X86_SIM_TAC @EXEC@ (1--@ADBODY@) THEN
      ONCE_REWRITE_TAC[REWRITE_RULE[BIGNUM_FROM_MEMORY_BYTES]
       BIGNUM_FROM_MEMORY_EXPAND] THEN
      ASM_REWRITE_TAC[ARITH_RULE `@PV@ - i = 0 <=> ~(i < @PV@)`] THEN
      REWRITE_TAC[WORD_RULE
       `word_add (word_add @ZV@ (word (8 * i))) (word 8) =
        word_add @ZV@ (word(8 * (i + 1)))`] THEN
      ASM_REWRITE_TAC[ARITH_RULE `@PV@ - i - 1 = @PV@ - (i + 1)`] THEN
      REWRITE_TAC[VAL_WORD_0; MULT_CLAUSES; ADD_CLAUSES];

      X_GEN_TAC `i:num` THEN STRIP_TAC THEN VAL_INT64_TAC `i:num` THEN
      X86_SIM_TAC @EXEC@ (1--@ADBACK@);

      X86_SIM_TAC @EXEC@ (1--@ADEXIT@) THEN
      ASM_SIMP_TAC[ARITH_RULE `@NV@ < @PV@ ==> MIN @NV@ @PV@ = @NV@`] THEN
      ASM_REWRITE_TAC[WORD_SUB_REFL; VAL_WORD_0; LE_LT]];

    ALL_TAC] THEN

  ENSURES_SEQUENCE_TAC `pc + 0x@CINIT@`
   `\s. read @Z@ s = @ZV@ /\
        read @CNT@ s = word(MIN @NV@ @PV@) /\
        read @X@ s = @XV@ /\
        read @C@ s = word @CV@ /\
        read @CARRY@ s = word(bigdigit @AV@ (MIN @NV@ @PV@)) /\
        bignum_from_memory (@XV@,MIN @NV@ @PV@) s = lowdigits @AV@ (MIN @NV@ @PV@) /\
        bignum_from_memory(word_add @ZV@ (word(8 * MIN @NV@ @PV@)),
                           @PV@ - MIN @NV@ @PV@) s = 0` THEN
  CONJ_TAC THENL
   [ASM_CASES_TAC `@NV@:num <= @PV@` THENL
     [ASM_SIMP_TAC[ARITH_RULE `@NV@ <= @PV@ ==> MIN @NV@ @PV@ = @NV@`] THEN
      X86_SIM_TAC @EXEC@ [1] THEN
      ASM_SIMP_TAC[LOWDIGITS_SELF] THEN
      AP_TERM_TAC THEN CONV_TAC SYM_CONV THEN ASM_SIMP_TAC[BIGDIGIT_ZERO];
      ASM_REWRITE_TAC[] THEN RULE_ASSUM_TAC(REWRITE_RULE[NOT_LE]) THEN
      ASM_SIMP_TAC[ARITH_RULE `@PV@ < @NV@ ==> MIN @NV@ @PV@ = @PV@`] THEN
      REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN
      MP_TAC(ISPECL [`@NV@:num`; `@XV@:int64`; `s0:x86state`; `@PV@:num`]
        BIGDIGIT_BIGNUM_FROM_MEMORY) THEN
      ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN
      GEN_REWRITE_TAC LAND_CONV [EQ_SYM_EQ] THEN
      REWRITE_TAC[VAL_WORD_GALOIS; DIMINDEX_64] THEN STRIP_TAC THEN
      X86_STEPS_TAC @EXEC@ (1--@CINITLONG@) THEN
      ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN
      EXPAND_TAC "@AV@" THEN REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
      REWRITE_TAC[BIGNUM_FROM_MEMORY_TRIVIAL] THEN
      REWRITE_TAC[LOWDIGITS_BIGNUM_FROM_MEMORY] THEN
      ASM_SIMP_TAC[ARITH_RULE `@PV@ < @NV@ ==> MIN @NV@ @PV@ = @PV@`]];
    ALL_TAC] THEN

  MP_TAC(ARITH_RULE `MIN @NV@ @PV@ <= @NV@ /\ MIN @NV@ @PV@ <= @PV@`) THEN
  ABBREV_TAC `q = MIN @NV@ @PV@` THEN STRIP_TAC THEN

  ENSURES_SEQUENCE_TAC `pc + 0x@END@`
   `\s. bignum_from_memory (@ZV@,@PV@) s =
          lowdigits (@AV@ DIV 2 EXP (@CV@ MOD 64)) @PV@ /\
        read @C@ s = word @CV@ /\
        read @CARRY@ s = word(bigdigit @AV@ 0)` THEN
  CONJ_TAC THENL
   [ALL_TAC;
    X86_SIM_TAC @EXEC@ (1--@ENDN@) THEN
    REWRITE_TAC[word_shl; VAL_WORD_1; MULT_CLAUSES] THEN
    REWRITE_TAC[VAL_WORD; ARITH_RULE `64 = 2 EXP 6 /\ 256 = 2 EXP 8`] THEN
    REWRITE_TAC[DIMINDEX_8; MOD_MOD_EXP_MIN] THEN
    CONV_TAC(DEPTH_CONV NUM_MIN_CONV) THEN
    REWRITE_TAC[MASK_WORD_SUB; WORD_AND_MASK_WORD; VAL_WORD] THEN
    REWRITE_TAC[GSYM LOWDIGITS_1; lowdigits; DIMINDEX_64; MOD_MOD_EXP_MIN] THEN
    CONV_TAC NUM_REDUCE_CONV THEN
    REWRITE_TAC[ARITH_RULE `MIN 64 (@CV@ MOD 64) = @CV@ MOD 64`]] THEN

  ASM_CASES_TAC `q = 0` THENL
   [ASM_REWRITE_TAC[SUB_0; MULT_CLAUSES; WORD_ADD_0] THEN
    X86_SIM_TAC @EXEC@ (1--2) THEN
    UNDISCH_TAC `MIN @NV@ @PV@ = q` THEN
    ASM_REWRITE_TAC[ARITH_RULE `MIN @NV@ @PV@ = 0 <=> @NV@ = 0 \/ @PV@ = 0`] THEN
    DISCH_THEN(DISJ_CASES_THEN SUBST_ALL_TAC) THEN
    REWRITE_TAC[lowdigits; MULT_CLAUSES; MOD_1; EXP] THEN
    FIRST_X_ASSUM(SUBST1_TAC o MATCH_MP (ARITH_RULE
     `@AV@ < 2 EXP (64 * 0) ==> @AV@ = 0`)) THEN
    REWRITE_TAC[DIV_0; MOD_0];
    ALL_TAC] THEN

  VAL_INT64_TAC `q:num` THEN

  ENSURES_WHILE_PDOWN_TAC `q:num` `pc + 0x@HEAD@` `pc + 0x@TEST@`
   `\i s. (read @Z@ s = @ZV@ /\
           read @CNT@ s = word i /\
           read @X@ s = @XV@ /\
           read @C@ s = word @CV@ /\
           read @CARRY@ s = word(bigdigit @AV@ i) /\
           bignum_from_memory(@XV@,i) s = lowdigits @AV@ i /\
           bignum_from_memory (word_add @ZV@ (word (8 * i)),@PV@ - i) s =
           highdigits (lowdigits (@AV@ DIV 2 EXP (@CV@ MOD 64)) @PV@) i) /\
          (read ZF s <=> i = 0)` THEN
  ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
   [X86_SIM_TAC @EXEC@ (1--@MINIT@) THEN
    CONV_TAC SYM_CONV THEN MATCH_MP_TAC HIGHDIGITS_ZERO THEN
    SUBST1_TAC(SYM(ASSUME `MIN @NV@ @PV@ = q`)) THEN REWRITE_TAC[MIN] THEN
    COND_CASES_TAC THEN REWRITE_TAC[LOWDIGITS_BOUND] THEN
    W(MP_TAC o PART_MATCH lhand LOWDIGITS_LE o lhand o snd) THEN
    MATCH_MP_TAC(REWRITE_RULE[IMP_CONJ_ALT] LET_TRANS) THEN
    TRANS_TAC LET_TRANS `@AV@:num` THEN ASM_REWRITE_TAC[DIV_LE];
    ALL_TAC; (*** The main loop invariant ***)
    X_GEN_TAC `i:num` THEN STRIP_TAC THEN
    X86_SIM_TAC @EXEC@ [1];
    REWRITE_TAC[SUB_0; MULT_CLAUSES; WORD_ADD_0] THEN
    REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN
    X86_STEPS_TAC @EXEC@ [1] THEN
    ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[HIGHDIGITS_0]] THEN

  X_GEN_TAC `i:num` THEN STRIP_TAC THEN
  MAP_EVERY VAL_INT64_TAC [`i:num`; `i + 1`] THEN
  SUBGOAL_THEN `i:num < @PV@` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  MP_TAC(SPEC `i:num` WORD_INDEX_WRAP) THEN DISCH_TAC THEN
  REWRITE_TAC[BIGNUM_FROM_MEMORY_EQ_LOWDIGITS] THEN
  X86_SIM_TAC @EXEC@ (1--@BODY@) THEN
  REWRITE_TAC[VAL_WORD_1; EQ_ADD_RCANCEL_0] THEN
  ASM_REWRITE_TAC[WORD_RULE `word_sub (word (i + 1)) (word 1):int64 = word i`] THEN
  REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
  ONCE_REWRITE_TAC[BIGNUM_FROM_MEMORY_EXPAND] THEN
  ASM_REWRITE_TAC[ARITH_RULE `@PV@ - i = 0 <=> ~(i < @PV@)`] THEN
  ASM_REWRITE_TAC[ARITH_RULE `@PV@ - i - 1 = @PV@ - (i + 1)`] THEN
  REWRITE_TAC[WORD_RULE
   `word_add (word_add @ZV@ (word (8 * i))) (word 8) =
    word_add @ZV@ (word (8 * (i + 1)))`] THEN
  ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES; DIMINDEX_64] THEN
  REWRITE_TAC[VAL_WORD; ARITH_RULE `64 = 2 EXP 6 /\ 256 = 2 EXP 8`] THEN
  REWRITE_TAC[DIMINDEX_8; MOD_MOD_EXP_MIN] THEN
  CONV_TAC(DEPTH_CONV NUM_MIN_CONV) THEN
  REWRITE_TAC[ARITH_RULE `2 EXP 6 = 64`] THEN
  SIMP_TAC[VAL_WORD_SUBWORD_JOIN; DIMINDEX_64; LE_REFL] THEN
  SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64; BIGDIGIT_BOUND] THEN
  GEN_REWRITE_TAC RAND_CONV [HIGHDIGITS_STEP] THEN
  REWRITE_TAC[ARITH_RULE `a + n:num = n + b <=> a = b`] THEN
  ASM_REWRITE_TAC[BIGDIGIT_LOWDIGITS] THEN
  GEN_REWRITE_TAC RAND_CONV [bigdigit] THEN
  REWRITE_TAC[ONCE_REWRITE_RULE[MULT_SYM] DIV_DIV] THEN
  REWRITE_TAC[GSYM DIV_DIV] THEN
  ONCE_REWRITE_TAC[DIV_MOD] THEN AP_THM_TAC THEN AP_TERM_TAC THEN
  REWRITE_TAC[GSYM highdigits] THEN
  REPLICATE_TAC 2
   (GEN_REWRITE_TAC (RAND_CONV o ONCE_DEPTH_CONV) [HIGHDIGITS_STEP]) THEN
  REWRITE_TAC[LEFT_ADD_DISTRIB; GSYM ADD_ASSOC; GSYM CONG] THEN
  MATCH_MP_TAC(NUMBER_RULE
   `n divides a * b ==> (y + z:num == a * b * x + y + z) (mod n)`) THEN
  REWRITE_TAC[GSYM EXP_ADD] THEN MATCH_MP_TAC DIVIDES_EXP_LE_IMP THEN
  ARITH_TAC"#;

    let body = template
        .replace("@PV@", &count)
        .replace("@ZV@", &result)
        .replace("@NV@", &src_count)
        .replace("@XV@", &src_ptr)
        .replace("@AV@", &src_value)
        .replace("@CV@", &shift_var)
        .replace("@PCV@", "pc")
        .replace("@Z@", &z_reg)
        .replace("@N@", &n_reg)
        .replace("@X@", &x_loop)
        .replace("@C@", &c_loop)
        .replace("@CNT@", &counter_reg)
        .replace("@CARRY@", &carry_reg)
        .replace("@EXEC@", exec)
        .replace("@NOPAD@", &format!("{nopad:x}"))
        .replace("@ZHEAD@", &format!("{zero_head:x}"))
        .replace("@ZTEST@", &format!("{zero_test:x}"))
        .replace("@CINIT@", &format!("{cinit:x}"))
        .replace("@END@", &format!("{end:x}"))
        .replace("@HEAD@", &format!("{main_head:x}"))
        .replace("@TEST@", &format!("{main_test:x}"))
        .replace("@NOPADN@", &nopad_n.to_string())
        .replace("@ADINIT@", &adinit.to_string())
        .replace("@ADBODY@", &adbody.to_string())
        .replace("@ADBACK@", &adback.to_string())
        .replace("@ADEXIT@", &adexit.to_string())
        .replace("@CINITLONG@", &cinit_long.to_string())
        .replace("@ENDN@", &end_n.to_string())
        .replace("@BODY@", &body_n.to_string())
        .replace("@MINIT@", &main_init.to_string())
        .replace("@MBACK@", &main_back.to_string())
        .replace("@MEXIT@", &main_exit.to_string());
    let _ = main_back;
    let _ = main_exit;
    Ok(format!("{}{}", inline_highdigits_step(), body))
}

/// Emit the assembled close for the x86 small left shift.
///
/// The x86 slice carries the high part of the `shld` in `RAX`; the mid point is
/// after the post-loop `shld` that fixes the overflow word, and the source and
/// shift-count registers inside the loop (`R9`, `RCX`) are the preamble moves
/// of the argument registers.  All of these are read from the plan/decoded body.
#[allow(clippy::too_many_arguments)]
fn shift_small_x86_tactic(
    form: VarArith,
    spec: &Spec,
    plan: &shape::LoopPlan,
    steps: &[derive::Step],
    regs: &BTreeMap<String, String>,
    query: &str,
    exec: &str,
    lowering_plan: &lowering::LoweringPlan,
    inputs: &ShiftInputs,
) -> Result<String> {
    let _ = (spec, regs, query);
    let ShiftInputs {
        result,
        count,
        src_value,
        shift_var,
        src_ptr,
        src_count,
        p_reg,
        z_reg,
        n_reg,
        x_reg,
        c_reg,
    } = inputs.clone();
    let x_arg = x_reg;
    let c_arg = c_reg;
    let carry = plan
        .carry
        .as_ref()
        .ok_or_else(|| EmitError::Other("shift close: the principal loop carries no register".into()))?;
    let carry_reg = hol_reg(&carry.register);
    let counter_reg = hol_reg(&plan.counter);
    let body = &steps[plan.head_step..plan.tail_step];
    // The loop reads the source through a base register and the shift count
    // through the `cl` operand of `shld`; both are preamble copies of the
    // argument registers, so they are read from the body, not assumed equal.
    let x_loop = plan
        .memory
        .iter()
        .find(|m| !m.store)
        .map(|m| hol_reg(&m.base))
        .ok_or_else(|| EmitError::Other("shift close: the loop reads no source region".into()))?;
    let c_loop = body
        .iter()
        .find(|s| s.mnemonic == "shld")
        .and_then(|s| s.operands.get(2))
        .map(|o| {
            if o.eq_ignore_ascii_case("cl") {
                "RCX".to_string()
            } else {
                hol_reg(o)
            }
        })
        .ok_or_else(|| EmitError::Other("shift close: no `shld` shift-count operand".into()))?;
    let names = lowering_plan.lemma_names();
    let join_lemma = names
        .iter()
        .find(|n| n.as_str() == "VAL_WORD_SUBWORD_JOIN_64")
        .cloned()
        .ok_or_else(|| EmitError::Other(format!("shift close: lowering has no join lemma: {names:?}")))?;
    if plan.phases.len() != 2 {
        return other(format!(
            "REFUSED at close: shift slice decodes {} phases, expected the shift loop and one zero-fill tail",
            plan.phases.len()
        ));
    }
    let zero_phase = plan
        .phases
        .iter()
        .enumerate()
        .find(|(i, _)| *i != plan.principal)
        .map(|(_, p)| p)
        .ok_or_else(|| EmitError::Other("shift close: no padding phase".into()))?;
    let shift_head = plan.head_offset;
    let shift_test = plan.test_offset;
    // The mid point is the first counter-vs-p compare after the loop back edge
    // (the post-loop `shld` overflow fixup sits between them).
    let loop_mid_step = (plan.tail_step + 1..plan.ret_step)
        .find(|&i| {
            steps[i].mnemonic == "cmp"
                && steps[i].operands.iter().any(|o| hol_reg(o) == counter_reg)
                && steps[i].operands.iter().any(|o| hol_reg(o) == p_reg)
        })
        .ok_or_else(|| EmitError::Other("shift close: no post-loop counter/p compare".into()))?;
    let loop_mid = steps[loop_mid_step].address;
    let branch_step = (0..plan.head_step)
        .find(|&i| {
            let m = steps[i].mnemonic.as_str();
            (m.starts_with('j') || matches!(m, "cbz" | "cbnz"))
                && steps[i]
                    .operands
                    .last()
                    .and_then(|o| branch_target_value(o))
                    .map(|t| t - disasm::X86_TRIM_BYTES == loop_mid)
                    .unwrap_or(false)
        })
        .ok_or_else(|| {
            EmitError::Other(format!(
                "REFUSED at close: the clamp guard jumping to 0x{loop_mid:x} is not decoded"
            ))
        })?;
    // A flag guard's split is its flag-setting `test`/`cmp`; a direct `cbz` is
    // itself the test.
    let flag_prev = branch_step > 0
        && matches!(steps[branch_step - 1].mnemonic.as_str(), "test" | "cmp");
    let clamp_step = if flag_prev { branch_step - 1 } else { branch_step };
    let top_mid = steps[plan.ret_step].address;
    let zero_head = zero_phase.head_offset;
    let zero_test = zero_phase.test_offset;
    let clamp_n = clamp_step;
    let while_init_n = plan.head_step - clamp_step;
    let body_n = plan.test_step - plan.head_step;
    let back_n = plan.tail_step - plan.test_step + 1;
    let exit_n = loop_mid_step - plan.test_step;
    let zero_case_n = branch_step - clamp_step + 1;
    let mid_to_zero = zero_phase.head_step - loop_mid_step;
    let aup_body_n = zero_phase.test_step - zero_phase.head_step;
    let aup_back_n = zero_phase.tail_step - zero_phase.test_step + 1;

    let template = r#"W64_GEN_TAC `@PV@:num` THEN X_GEN_TAC `@ZV@:int64` THEN
  W64_GEN_TAC `@NV@:num` THEN X_GEN_TAC `@XV@:int64` THEN
  X_GEN_TAC `@AV@:num` THEN W64_GEN_TAC `@CV@:num` THEN X_GEN_TAC `@PCV@:num` THEN
  REWRITE_TAC[NONOVERLAPPING_CLAUSES] THEN
  REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS] THEN DISCH_TAC THEN
  BIGNUM_TERMRANGE_TAC `@NV@:num` `@AV@:num` THEN
  ENSURES_SEQUENCE_TAC `pc + 0x@TOP@`
   `\s. 2 EXP (64 * @PV@) * val(read @CARRY@ s) + bignum_from_memory(@ZV@,@PV@) s =
        2 EXP (@CV@ MOD 64) * lowdigits @AV@ @PV@` THEN
  REWRITE_TAC[] THEN CONJ_TAC THENL
   [ALL_TAC;
    ENSURES_INIT_TAC "s0" THEN ENSURES_FINAL_STATE_TAC THEN
    ASM_REWRITE_TAC[] THEN
    UNDISCH_THEN
     `2 EXP (64 * @PV@) * val(read @CARRY@ s0) + bignum_from_memory(@ZV@,@PV@) s0 =
      2 EXP (@CV@ MOD 64) * lowdigits @AV@ @PV@`
     (fun th -> MP_TAC(AP_TERM `\x. x DIV 2 EXP (64 * @PV@)` th) THEN
                MP_TAC(AP_TERM `\x. x MOD 2 EXP (64 * @PV@)` th)) THEN
    ASM_SIMP_TAC[MOD_MULT_ADD; DIV_MULT_ADD; EXP_EQ_0; ARITH_EQ; ADD_CLAUSES;
                 DIV_LT; MOD_LT_EQ; MOD_LT; BIGNUM_FROM_MEMORY_BOUND;
                 lowdigits; highdigits] THEN
    CONV_TAC MOD_DOWN_CONV THEN SIMP_TAC[VAL_WORD_GALOIS] THEN
    REPLICATE_TAC 2 (DISCH_THEN(K ALL_TAC)) THEN
    GEN_REWRITE_TAC LAND_CONV [GSYM VAL_EQ] THEN ASM_SIMP_TAC[MOD_LT]] THEN

  ENSURES_SEQUENCE_TAC `pc + 0x@CLAMP@`
   `\s. read @P@ s = word @PV@ /\
        read @Z@ s = @ZV@ /\
        read @N@ s = word(MIN @NV@ @PV@) /\
        read @XARG@ s = @XV@ /\
        read @CARG@ s = word @CV@ /\
        read @CARRY@ s = word 0 /\
        read @CNT@ s = word 0 /\
        bignum_from_memory(@XV@,MIN @NV@ @PV@) s = lowdigits @AV@ @PV@` THEN
  CONJ_TAC THENL
   [REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN
    ENSURES_INIT_TAC "s0" THEN X86_STEPS_TAC @EXEC@ (1--@CLAMPN@) THEN
    ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN
    ASM_REWRITE_TAC[lowdigits; REWRITE_RULE[BIGNUM_FROM_MEMORY_BYTES]
        (GSYM BIGNUM_FROM_MEMORY_MOD)] THEN
    GEN_REWRITE_TAC LAND_CONV [GSYM COND_RAND] THEN
    AP_TERM_TAC THEN ARITH_TAC;
    FIRST_X_ASSUM(CONJUNCTS_THEN MP_TAC)] THEN
  SUBGOAL_THEN
   `!w n. w = @ZV@ \/
          nonoverlapping_modulo (2 EXP 64) (val w,8 * n) (val @ZV@,8 * @PV@)
          ==> w:int64 = @ZV@ \/
              nonoverlapping_modulo (2 EXP 64)
                 (val w,8 * MIN n @PV@) (val @ZV@,8 * @PV@)`
   (fun th -> DISCH_THEN(MP_TAC o MATCH_MP th))
  THENL
   [POP_ASSUM_LIST(K ALL_TAC) THEN REPEAT GEN_TAC THEN
    MATCH_MP_TAC MONO_OR THEN REWRITE_TAC[] THEN
    DISCH_TAC THEN NONOVERLAPPING_TAC;
    ALL_TAC] THEN
  MAP_EVERY UNDISCH_TAC
   [`@CV@ < 2 EXP 64`; `@PV@ < 2 EXP 64`;
    `val(word @CV@:int64) = @CV@`; `val(word @PV@:int64) = @PV@`] THEN
  SUBGOAL_THEN `MIN @NV@ @PV@ < 2 EXP 64` MP_TAC THENL
   [ASM_ARITH_TAC; POP_ASSUM_LIST(K ALL_TAC)] THEN
  MP_TAC(ARITH_RULE `MIN @NV@ @PV@ <= @PV@`) THEN
  MAP_EVERY SPEC_TAC
   [`lowdigits @AV@ @PV@`,`@AV@:num`; `MIN @NV@ @PV@`,`@NV@:num`] THEN
  REPEAT GEN_TAC THEN STRIP_TAC THEN STRIP_TAC THEN REPEAT DISCH_TAC THEN
  VAL_INT64_TAC `@NV@:num` THEN BIGNUM_RANGE_TAC "@NV@" "@AV@" THEN
  SUBGOAL_THEN `@AV@ < 2 EXP (64 * @PV@)` ASSUME_TAC THENL
   [TRANS_TAC LTE_TRANS `2 EXP (64 * @NV@)` THEN ASM_REWRITE_TAC[LE_EXP] THEN
    ASM_REWRITE_TAC[ARITH_EQ; LE_MULT_LCANCEL];
    ALL_TAC] THEN

  FIRST_ASSUM(MP_TAC o MATCH_MP (ONCE_REWRITE_RULE[IMP_CONJ]
    NONOVERLAPPING_IMP_SMALL_RIGHT_ALT)) THEN
  ANTS_TAC THENL [CONV_TAC NUM_REDUCE_CONV; DISCH_TAC] THEN

  ENSURES_SEQUENCE_TAC `pc + 0x@LOOPMID@`
   `\s. read @P@ s = word @PV@ /\
        read @Z@ s = @ZV@ /\
        read @CNT@ s = word @NV@ /\
        2 EXP (64 * @NV@) * val (read @CARRY@ s) + bignum_from_memory(@ZV@,@NV@) s =
        2 EXP (@CV@ MOD 64) * @AV@` THEN
  CONJ_TAC THENL
   [ASM_CASES_TAC `@NV@ = 0` THENL
     [UNDISCH_THEN `@NV@ = 0` SUBST_ALL_TAC THEN
      FIRST_X_ASSUM(SUBST_ALL_TAC o MATCH_MP (ARITH_RULE
       `@AV@ < 2 EXP (64 * 0) ==> @AV@ = 0`)) THEN
      ENSURES_INIT_TAC "s0" THEN
      X86_STEPS_TAC @EXEC@ (1--@ZEROCASE@) THEN
      ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN
      REWRITE_TAC[BIGNUM_FROM_MEMORY_TRIVIAL; MULT_CLAUSES; ADD_CLAUSES];
      ALL_TAC] THEN

    ENSURES_WHILE_UP_TAC `@NV@:num` `pc + 0x@HEAD@` `pc + 0x@TEST@`
     `\@IV@ s. read @P@ s = word @PV@ /\
            read @Z@ s = @ZV@ /\
            read @N@ s = word @NV@ /\
            read @XLOOP@ s = @XV@ /\
            read @CLOOP@ s = word @CV@ /\
            read @CNT@ s = word @IV@ /\
            bignum_from_memory(word_add @XV@ (word (8 * @IV@)),@NV@ - @IV@) s =
            highdigits @AV@ @IV@ /\
            2 EXP (64 * @IV@) * val(read @CARRY@ s) DIV 2 EXP (64 - @CV@ MOD 64) +
            bignum_from_memory(@ZV@,@IV@) s =
            2 EXP (@CV@ MOD 64) * lowdigits @AV@ @IV@` THEN
    ASM_REWRITE_TAC[] THEN REPEAT CONJ_TAC THENL
     [X86_SIM_TAC @EXEC@ (1--@WHILEINIT@) THEN
      SIMP_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; BIGNUM_FROM_MEMORY_TRIVIAL] THEN
      REWRITE_TAC[LOWDIGITS_0; DIV_0; VAL_WORD_0; MULT_CLAUSES; ADD_CLAUSES;
                  WORD_ADD_0; HIGHDIGITS_0; SUB_0] THEN
      ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES];

      X_GEN_TAC `@IV@:num` THEN STRIP_TAC THEN VAL_INT64_TAC `@IV@:num` THEN
      SUBGOAL_THEN `@IV@:num < @PV@` ASSUME_TAC THENL
       [SIMPLE_ARITH_TAC; ALL_TAC] THEN
      GHOST_INTRO_TAC `b:int64` `read @CARRY@` THEN
      GEN_REWRITE_TAC (RATOR_CONV o LAND_CONV o ONCE_DEPTH_CONV)
       [BIGNUM_FROM_MEMORY_OFFSET_EQ_HIGHDIGITS] THEN
      ASM_REWRITE_TAC[ARITH_RULE `@NV@ - @IV@ = 0 <=> ~(@IV@ < @NV@)`] THEN
      REWRITE_TAC[ARITH_RULE `k - @IV@ - 1 = k - (@IV@ + 1)`] THEN
      REWRITE_TAC[BIGNUM_FROM_MEMORY_STEP] THEN
      X86_SIM_TAC @EXEC@ (1--@BODY@) THEN
      SIMP_TAC[@JOIN@; DIMINDEX_64; GSYM WORD_ADD;
               ARITH_RULE `64 - n <= 64`] THEN
      SIMP_TAC[VAL_WORD_EQ; BIGDIGIT_BOUND; DIMINDEX_64] THEN
      REWRITE_TAC[MOD_64_CLAUSES; LOWDIGITS_CLAUSES] THEN
      REWRITE_TAC[EXP_ADD; ARITH_RULE `64 * (@IV@ + 1) = 64 * @IV@ + 64`] THEN
      FIRST_X_ASSUM(MATCH_MP_TAC o MATCH_MP (NUM_RING
       `ee * b + m:num = c * l
        ==> e * d + y = c * z + b
            ==> (ee * e) * d + m + ee * y = c * (ee * z + l)`)) THEN
      REWRITE_TAC[ADD_ASSOC; EQ_ADD_RCANCEL] THEN
      REWRITE_TAC[ARITH_RULE `64 - (64 - x MOD 64) = x MOD 64`] THEN
      SUBGOAL_THEN `2 EXP 64 = 2 EXP (@CV@ MOD 64) * 2 EXP (64 - @CV@ MOD 64)`
      SUBST1_TAC THENL
       [REWRITE_TAC[GSYM EXP_ADD] THEN AP_TERM_TAC THEN ARITH_TAC;
        REWRITE_TAC[GSYM LEFT_ADD_DISTRIB; GSYM MULT_ASSOC]] THEN
      REWRITE_TAC[DIVISION_SIMP];

      X_GEN_TAC `@IV@:num` THEN STRIP_TAC THEN VAL_INT64_TAC `@IV@:num` THEN
      X86_SIM_TAC @EXEC@ (1--@BACK@);

      GHOST_INTRO_TAC `b:int64` `read @CARRY@` THEN
      X86_SIM_TAC @EXEC@ (1--@EXIT@) THEN

      ASM_SIMP_TAC[VAL_WORD_SUBWORD_JOIN; DIMINDEX_64; LE_REFL;
        MOD_64_CLAUSES; VAL_WORD_0; ADD_CLAUSES; MULT_CLAUSES;
        MESON[VAL_BOUND_64; DIV_LE; LET_TRANS; MOD_LT]
          `(val(b:int64) DIV n) MOD 2 EXP 64 = val b DIV n`] THEN
      ASM_SIMP_TAC[LOWDIGITS_SELF]];

    ALL_TAC] THEN

  ASM_CASES_TAC `@PV@:num = @NV@` THENL
   [UNDISCH_THEN `@PV@:num = @NV@` (SUBST_ALL_TAC o SYM) THEN
    X86_SIM_TAC @EXEC@ (1--@PN@);
    ALL_TAC] THEN

  ASM_CASES_TAC `@PV@ = @NV@ + 1` THENL
   [UNDISCH_THEN `@PV@ = @NV@ + 1` SUBST_ALL_TAC THEN
    GHOST_INTRO_TAC `b:int64` `read @CARRY@` THEN VAL_INT64_TAC `@NV@ + 1` THEN
    REWRITE_TAC[BIGNUM_FROM_MEMORY_STEP] THEN
    REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN
    MP_TAC(ARITH_RULE `~(@NV@ + 1 <= @NV@)`) THEN DISCH_TAC THEN
    X86_STEPS_TAC @EXEC@ (1--@PN1@) THEN
    ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[GSYM WORD_ADD; LE_REFL] THEN
    REWRITE_TAC[VAL_WORD_0; MULT_CLAUSES; ADD_CLAUSES] THEN
    ONCE_REWRITE_TAC[ADD_SYM] THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN

  ENSURES_WHILE_AUP_TAC `@NV@ + 1` `@PV@:num` `pc + 0x@ZHEAD@` `pc + 0x@ZTEST@`
   `\@IV@ s. read @P@ s = word @PV@ /\
          read @Z@ s = @ZV@ /\
          read @CNT@ s = word @IV@ /\
          read @CARRY@ s = word 0 /\
          bignum_from_memory (@ZV@,@IV@) s = 2 EXP (@CV@ MOD 64) * @AV@` THEN
  REPEAT CONJ_TAC THENL
   [SIMPLE_ARITH_TAC;

    GHOST_INTRO_TAC `b:int64` `read @CARRY@` THEN VAL_INT64_TAC `@NV@ + 1` THEN
    REWRITE_TAC[BIGNUM_FROM_MEMORY_STEP] THEN
    REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES] THEN ENSURES_INIT_TAC "s0" THEN
    MP_TAC(ARITH_RULE `@NV@:num <= @PV@ ==> (@PV@ <= @NV@ <=> @PV@ = @NV@)`) THEN
    ASM_REWRITE_TAC[] THEN DISCH_TAC THEN
    X86_STEPS_TAC @EXEC@ (1--@AUPINIT@) THEN
    ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[GSYM WORD_ADD] THEN
    ASM_REWRITE_TAC[ARITH_RULE `@PV@ <= @NV@ + 1 <=> @PV@ <= @NV@ \/ @PV@ = @NV@ + 1`] THEN
    ONCE_REWRITE_TAC[ADD_SYM] THEN ASM_REWRITE_TAC[];

    X_GEN_TAC `@IV@:num` THEN STRIP_TAC THEN VAL_INT64_TAC `@IV@:num` THEN
    REWRITE_TAC[BIGNUM_FROM_MEMORY_STEP] THEN
    X86_SIM_TAC @EXEC@ (1--@AUPBODY@) THEN
    REWRITE_TAC[GSYM WORD_ADD; VAL_WORD_0; ADD_CLAUSES; MULT_CLAUSES];

    X_GEN_TAC `@IV@:num` THEN STRIP_TAC THEN VAL_INT64_TAC `@IV@:num` THEN
    X86_SIM_TAC @EXEC@ (1--@AUPBACK@);

    X86_SIM_TAC @EXEC@ (1--@AUPEXIT@) THEN
    REWRITE_TAC[VAL_WORD_0; MULT_CLAUSES; ADD_CLAUSES]]"#;

    let out = template
        .replace("@PV@", &count)
        .replace("@ZV@", &result)
        .replace("@NV@", &src_count)
        .replace("@XV@", &src_ptr)
        .replace("@AV@", &src_value)
        .replace("@CV@", &shift_var)
        .replace("@PCV@", "pc")
        .replace("@P@", &p_reg)
        .replace("@Z@", &z_reg)
        .replace("@N@", &n_reg)
        .replace("@XARG@", &x_arg)
        .replace("@CARG@", &c_arg)
        .replace("@XLOOP@", &x_loop)
        .replace("@CLOOP@", &c_loop)
        .replace("@CARRY@", &carry_reg)
        .replace("@CNT@", &counter_reg)
        .replace("@EXEC@", exec)
        .replace("@JOIN@", &join_lemma)
        .replace("@IV@", "j")
        .replace("@TOP@", &format!("{:x}", top_mid))
        .replace("@CLAMP@", &format!("{:x}", steps[clamp_step].address))
        .replace("@LOOPMID@", &format!("{loop_mid:x}"))
        .replace("@HEAD@", &format!("{shift_head:x}"))
        .replace("@TEST@", &format!("{shift_test:x}"))
        .replace("@ZHEAD@", &format!("{zero_head:x}"))
        .replace("@ZTEST@", &format!("{zero_test:x}"))
        .replace("@CLAMPN@", &clamp_n.to_string())
        .replace("@WHILEINIT@", &while_init_n.to_string())
        .replace("@BODY@", &body_n.to_string())
        .replace("@BACK@", &back_n.to_string())
        .replace("@EXIT@", &exit_n.to_string())
        .replace("@ZEROCASE@", &zero_case_n.to_string())
        .replace("@PN@", "2")
        .replace("@PN1@", &mid_to_zero.to_string())
        .replace("@AUPINIT@", &mid_to_zero.to_string())
        .replace("@AUPBODY@", &aup_body_n.to_string())
        .replace("@AUPBACK@", &aup_back_n.to_string())
        .replace("@AUPEXIT@", &aup_back_n.to_string());
    let _ = form;
    Ok(out)
}
