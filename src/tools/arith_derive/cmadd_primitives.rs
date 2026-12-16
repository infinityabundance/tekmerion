//! Reusable HOL Light primitives for the x86 `cmadd` `MIN p n = 1` helper library.
//!
//! T11.108.3 / T11.104.16 (XCII.689): the `cmadd_m1_library_check.ml` script
//! (126 lines) carried eight arithmetic lemmas, their report phrases, the
//! labeled-find/step helpers and the single-branch capture tactic as one
//! route-specific hand-authored text.  The lemmas and helpers below are
//! routine-independent or parameterized construction primitives: none names a
//! routine, a task id, an object path or a benchmark modulus, and the capture
//! tactic is a typed parameterized operator ([`CaptureOperator`]) rather than a
//! hard-coded script phrase.
//!
//! Each primitive is authored once as a macro literal (the single source of
//! truth).  The typed [`CmaddPrimitive`] view and the named `pub const`
//! strings are derived from those same macros, and `cmadd.rs` composes the m1
//! library from [`CmaddPrimitive::ALL`] through [`render_bindings`]; there is no
//! second copy of the text.  The composed bytes are pinned by the module tests
//! to the verified answer's m1 region (5700 bytes, sha256
//! `e5a980eb13ace846c835a2106b2a5ba0f6ef5fda2c5c9857594174be378ee958`).

/// `let CMADD_ROUTE0_LOW = prove ... in` — reusable arithmetic primitive.
macro_rules! route0_low_text {
    () => {
        r####"let CMADD_ROUTE0_LOW = prove
 (`!p d c a b carry:num.
     b < 2 EXP (64 * p) /\
     (b + 2 EXP (64 * p) * carry = d + c * (a MOD 2 EXP (64 * p)))
     ==> (d + c * a) MOD (2 EXP (64 * p)) = b`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 ASSUME_TAC (LABEL_TAC "HINV")) THEN
  SUBGOAL_THEN `a = a MOD 2 EXP (64 * p) + 2 EXP (64 * p) * (a DIV 2 EXP (64 * p))`
    (LABEL_TAC "HDIV") THENL
   [ MP_TAC (SPECL [`a:num`; `2 EXP (64 * p)`] (CONJUNCT1 DIVISION_SIMP)) THEN
     MESON_TAC[MULT_SYM; ADD_SYM] ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `d + c * a =
      (d + c * (a MOD 2 EXP (64 * p))) +
      2 EXP (64 * p) * (c * (a DIV 2 EXP (64 * p)))` (LABEL_TAC "HSTEP") THENL
   [ USE_THEN "HDIV" (fun hdiv -> REWRITE_TAC[hdiv] THEN CONV_TAC NUM_RING) ;
     ALL_TAC ] THEN
  SUBGOAL_THEN `d + c * (a MOD 2 EXP (64 * p)) = b + 2 EXP (64 * p) * carry`
    (LABEL_TAC "HSTEP2") THENL
   [ USE_THEN "HINV" (fun hinv -> ACCEPT_TAC (SYM hinv)) ; ALL_TAC ] THEN
  SUBGOAL_THEN `d + c * a =
      b + 2 EXP (64 * p) * (carry + c * (a DIV 2 EXP (64 * p)))`
    SUBST1_TAC THENL
   [ USE_THEN "HSTEP" (fun h1 -> USE_THEN "HSTEP2" (fun h2 ->
       REWRITE_TAC[h1; h2] THEN CONV_TAC NUM_RING)) ;
     ALL_TAC ] THEN
  ASM_SIMP_TAC[MOD_MULT_ADD; MOD_LT]) in"####
    };
}
pub const CMADD_ROUTE0_LOW: &str = route0_low_text!();
/// The `let () = Printf.printf ...` report phrase paired with the primitive.
macro_rules! route0_low_report_text {
    () => {
        r####"let () = Printf.printf "H_CMADD_ROUTE0_LOW_OK\n%!" in"####
    };
}
pub const CMADD_ROUTE0_LOW_REPORT: &str = route0_low_report_text!();
/// `let CMADD_FINAL_LOW ... in` — reusable construction primitive.
macro_rules! final_low_text {
    () => {
        r####"let CMADD_FINAL_LOW = prove
 (`!p d c a b carry:num.
     b < 2 EXP (64 * p) /\
     (b + 2 EXP (64 * p) * carry = d + c * a)
     ==> (d + c * a) MOD (2 EXP (64 * p)) = b`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 ASSUME_TAC (LABEL_TAC "HINV")) THEN
  SUBGOAL_THEN `d + c * a = b + 2 EXP (64 * p) * carry` SUBST1_TAC THENL
   [ USE_THEN "HINV" (fun h -> ACCEPT_TAC (SYM h)) ; ALL_TAC ] THEN
  ASM_SIMP_TAC[MOD_MULT_ADD; MOD_LT]) in"####
    };
}
pub const CMADD_FINAL_LOW: &str = final_low_text!();
/// The `let () = Printf.printf ...` report phrase paired with the primitive.
macro_rules! final_low_report_text {
    () => {
        r####"let () = Printf.printf "H_CMADD_FINAL_LOW_OK\n%!" in"####
    };
}
pub const CMADD_FINAL_LOW_REPORT: &str = final_low_report_text!();
/// `let CMADD_FINAL_HIGH ... in` — reusable construction primitive.
macro_rules! final_high_text {
    () => {
        r####"let CMADD_FINAL_HIGH = prove
 (`!p d c a b carry:num.
     b < 2 EXP (64 * p) /\
     (b + 2 EXP (64 * p) * carry = d + c * a)
     ==> (d + c * a) DIV (2 EXP (64 * p)) = carry`,
  REPEAT GEN_TAC THEN
  DISCH_THEN(CONJUNCTS_THEN2 ASSUME_TAC (LABEL_TAC "HINV")) THEN
  SUBGOAL_THEN `d + c * a = carry * 2 EXP (64 * p) + b` (LABEL_TAC "H2") THENL
   [ USE_THEN "HINV" (fun h -> REWRITE_TAC[SYM h] THEN CONV_TAC NUM_RING) ; ALL_TAC ] THEN
  MATCH_MP_TAC DIV_UNIQ THEN EXISTS_TAC `b:num` THEN CONJ_TAC THENL
   [ USE_THEN "H2" ACCEPT_TAC ; FIRST_ASSUM ACCEPT_TAC ]) in"####
    };
}
pub const CMADD_FINAL_HIGH: &str = final_high_text!();
/// The `let () = Printf.printf ...` report phrase paired with the primitive.
macro_rules! final_high_report_text {
    () => {
        r####"let () = Printf.printf "H_CMADD_FINAL_HIGH_OK\n%!" in"####
    };
}
pub const CMADD_FINAL_HIGH_REPORT: &str = final_high_report_text!();
/// `let CMADD_WORD_ADD_BITVAL ... in` — reusable construction primitive.
macro_rules! word_add_bitval_text {
    () => {
        r####"let CMADD_WORD_ADD_BITVAL = prove
 (`!x:int64 (b:bool).
     val x + bitval b < 2 EXP 64
     ==> word_add x (word (bitval b)) = word (val x + bitval b)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[GSYM VAL_EQ] THEN
  ASM_SIMP_TAC[VAL_WORD_ADD; VAL_WORD_BITVAL; VAL_WORD_EQ; DIMINDEX_64; MOD_LT]) in"####
    };
}
pub const CMADD_WORD_ADD_BITVAL: &str = word_add_bitval_text!();
/// The `let () = Printf.printf ...` report phrase paired with the primitive.
macro_rules! word_add_bitval_report_text {
    () => {
        r####"let () = Printf.printf "H_CMADD_WORD_ADD_BITVAL_OK\n%!" in"####
    };
}
pub const CMADD_WORD_ADD_BITVAL_REPORT: &str = word_add_bitval_report_text!();
/// `let CMADD_VAL_WORD_ADD_BITVAL ... in` — reusable construction primitive.
macro_rules! val_word_add_bitval_text {
    () => {
        r####"let CMADD_VAL_WORD_ADD_BITVAL = prove
 (`!x:int64 (b:bool).
     val x + bitval b < 2 EXP 64
     ==> val (word_add x (word (bitval b))) = val x + bitval b`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  SUBGOAL_THEN `word_add x (word (bitval b):int64) = word (val x + bitval b)` (LABEL_TAC "HW") THENL
   [ MATCH_MP_TAC CMADD_WORD_ADD_BITVAL THEN FIRST_ASSUM ACCEPT_TAC ;
     USE_THEN "HW" (fun hw -> REWRITE_TAC[hw]) THEN
     ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64] ]) in"####
    };
}
pub const CMADD_VAL_WORD_ADD_BITVAL: &str = val_word_add_bitval_text!();
/// The `let () = Printf.printf ...` report phrase paired with the primitive.
macro_rules! val_word_add_bitval_report_text {
    () => {
        r####"let () = Printf.printf "H_CMADD_VAL_WORD_ADD_BITVAL_OK\n%!" in"####
    };
}
pub const CMADD_VAL_WORD_ADD_BITVAL_REPORT: &str = val_word_add_bitval_report_text!();
/// `let CMADD_NE0_OF_GE2 ... in` — reusable construction primitive.
macro_rules! ne0_of_ge2_text {
    () => {
        r####"let CMADD_NE0_OF_GE2 = prove
 (`!x:num. 2 <= x ==> ~(x = 0)`, ARITH_TAC) in"####
    };
}
pub const CMADD_NE0_OF_GE2: &str = ne0_of_ge2_text!();
/// `let CMADD_NE0_OF_GE1 ... in` — reusable construction primitive.
macro_rules! ne0_of_ge1_text {
    () => {
        r####"let CMADD_NE0_OF_GE1 = prove
 (`!x:num. 1 <= x ==> ~(x = 0)`, ARITH_TAC) in"####
    };
}
pub const CMADD_NE0_OF_GE1: &str = ne0_of_ge1_text!();
/// `let CMADD_TAIL_INIT_ALGEBRA ... in` — reusable construction primitive.
macro_rules! tail_init_algebra_text {
    () => {
        r####"let CMADD_TAIL_INIT_ALGEBRA = prove
 (`!Q Q1 B topv R low rest topnew bc d ca:num.
     B = 2 EXP 64 /\ Q1 = Q * B /\
     B * bc + topnew = topv + R /\
     (Q * topv + (low + Q1 * rest)) + Q * R = d + ca
     ==> (Q * topnew + (low + Q1 * rest)) + Q1 * bc = d + ca`,
  REPEAT GEN_TAC THEN
  MATCH_ACCEPT_TAC (NUM_RING
   `(B:num) = 2 EXP 64 /\ (Q1:num) = Q * B /\
    B * bc + topnew = topv + R /\
    (Q * topv + (low + Q1 * rest)) + Q * R = d + ca
    ==> (Q * topnew + (low + Q1 * rest)) + Q1 * bc = d + ca`)) in"####
    };
}
pub const CMADD_TAIL_INIT_ALGEBRA: &str = tail_init_algebra_text!();
/// The `let () = Printf.printf ...` report phrase paired with the primitive.
macro_rules! tail_init_algebra_report_text {
    () => {
        r####"let () = Printf.printf "H_CMADD_TAIL_INIT_ALGEBRA_OK\n%!" in"####
    };
}
pub const CMADD_TAIL_INIT_ALGEBRA_REPORT: &str = tail_init_algebra_report_text!();
/// `let CMADD_HAS_CONST_TAC ... in` — reusable construction primitive.
macro_rules! has_const_tac_text {
    () => {
        r####"let CMADD_HAS_CONST_TAC = fun c tm ->
  try ignore (find_term (fun u ->
    try fst(dest_const(fst(strip_comb u))) = c with _ -> false) tm); true
  with _ -> false in"####
    };
}
pub const CMADD_HAS_CONST_TAC: &str = has_const_tac_text!();
/// `let CMADD_LABEL_FIND_TAC ... in` — reusable construction primitive.
macro_rules! label_find_tac_text {
    () => {
        r####"let CMADD_LABEL_FIND_TAC = fun lbl pred g ->
  let (asl,_) = g in
  let th = snd (find (fun p -> pred (concl (snd p))) asl) in
  Printf.printf "LABELED %s: %s\n%!" lbl (string_of_term (concl th));
  LABEL_TAC lbl th g in"####
    };
}
pub const CMADD_LABEL_FIND_TAC: &str = label_find_tac_text!();
/// `let CMADD_LABEL_EQ_LHS_TAC ... in` — reusable construction primitive.
macro_rules! label_eq_lhs_tac_text {
    () => {
        r####"let CMADD_LABEL_EQ_LHS_TAC = fun lbl lhs g ->
  let (asl,_) = g in
  let th = snd (find (fun p ->
    try is_eq (concl (snd p)) &&
        aconv (lhand (concl (snd p))) lhs
    with _ -> false) asl) in
  Printf.printf "LABELED %s: %s\n%!" lbl (string_of_term (concl th));
  LABEL_TAC lbl th g in"####
    };
}
pub const CMADD_LABEL_EQ_LHS_TAC: &str = label_eq_lhs_tac_text!();
/// `let CMADD_PRINT_STATE_ASM ... in` — reusable construction primitive.
macro_rules! print_state_asm_text {
    () => {
        r####"let CMADD_PRINT_STATE_ASM = fun sname -> fun g ->
  let (asl,_) = g in
  let v = mk_var(sname,`:x86state`) in
  List.iter (fun (nm,th) ->
    if vfree_in v (concl th) then
      Printf.printf "ST[%s]: %s\n%!" nm (string_of_term (concl th))) asl;
  ALL_TAC g in"####
    };
}
pub const CMADD_PRINT_STATE_ASM: &str = print_state_asm_text!();
/// `let CMADD_QSTEPS_TAC ... in` — reusable construction primitive.
macro_rules! qsteps_tac_text {
    () => {
        r####"let CMADD_QSTEPS_TAC = fun th regs snums ->
  MAP_EVERY (fun n -> X86_STEP_KEEP_TAC th ("q" ^ string_of_int n) regs) snums in"####
    };
}
pub const CMADD_QSTEPS_TAC: &str = qsteps_tac_text!();
/// `let CMADD_QDEBUG ... in` — reusable construction primitive.
macro_rules! qdebug_text {
    () => {
        r####"let CMADD_QDEBUG = fun n -> (fun g -> Printf.printf "QSTEP q%d\n%!" n; ALL_TAC g) in"####
    };
}
pub const CMADD_QDEBUG: &str = qdebug_text!();
/// `let CMADD_M1_ONE ... in` — reusable construction primitive.
macro_rules! m1_one_text {
    () => {
        r####"let CMADD_M1_ONE : thm ref = ref (REFL `T`) in"####
    };
}
pub const CMADD_M1_ONE: &str = m1_one_text!();
/// `let CMADD_DBG_GOALS ... in` — reusable construction primitive.
macro_rules! dbg_goals_text {
    () => {
        r####"let CMADD_DBG_GOALS nm tac = fun g ->
  let gs = tac g in
  let (_,gl,_) = gs in
  List.iter (fun (_,w) -> Printf.printf "LEFT %s: %s\n%!" nm (string_of_term w)) gl;
  gs in"####
    };
}
pub const CMADD_DBG_GOALS: &str = dbg_goals_text!();
/// The single-source template of the parameterized capture operator.
///
/// The placeholder tokens are substituted from a validated [`CaptureOperator`];
/// no other copy of the capture tactic exists.
macro_rules! capture_tac_template {
    () => {
        r####"let @TACTIC@ (tm:term) = fun g ->
  let (asl,_) = g in
  let th = snd (find (fun (_,t) -> aconv (concl t) tm) asl) in
  @STATE@ := th;
  Printf.printf "@TAG@: %s\n%!" (string_of_term (concl th));
  DISCARD_ASSUMPTIONS_TAC (fun t -> aconv (concl t) tm) g in"####
    };
}

/// A typed, parameterized capture operator.
///
/// The operator names the tactic, the mutable `thm ref` that stores the
/// captured equality, and the diagnostic tag.  All three must be canonical HOL
/// identifiers; rendering fails closed on an empty or malformed parameter or
/// on an unexpanded placeholder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureOperator {
    pub tactic_name: &'static str,
    pub state_ref: &'static str,
    pub tag: &'static str,
}

impl CaptureOperator {
    /// The canonical `cmadd` `MIN p n = 1` capture operator.
    pub const CMADD_M1: CaptureOperator = CaptureOperator {
        tactic_name: "CMADD_M1_CAPTURE_TAC",
        state_ref: "CMADD_M1_ONE",
        tag: "M1ONE",
    };

    /// Validate and construct a capture operator for another parameter set.
    pub fn new(
        tactic_name: &'static str,
        state_ref: &'static str,
        tag: &'static str,
    ) -> Result<Self, String> {
        let operator = CaptureOperator {
            tactic_name,
            state_ref,
            tag,
        };
        operator.validate()?;
        Ok(operator)
    }

    fn validate_identifier(kind: &str, value: &str) -> Result<(), String> {
        if value.is_empty() {
            return Err(format!("the capture operator {kind} is empty"));
        }
        if !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || value.as_bytes()[0].is_ascii_digit()
        {
            return Err(format!(
                "the capture operator {kind} is not a canonical HOL identifier: {value:?}"
            ));
        }
        Ok(())
    }

    /// Fail closed when a parameter is empty or malformed.
    pub fn validate(&self) -> Result<(), String> {
        Self::validate_identifier("tactic name", self.tactic_name)?;
        Self::validate_identifier("state reference", self.state_ref)?;
        Self::validate_identifier("diagnostic tag", self.tag)
    }

    /// Render the capture phrase (`let ... in`) from the template.
    pub fn render(&self) -> Result<String, String> {
        self.validate()?;
        let text = capture_tac_template!()
            .replace("@TACTIC@", self.tactic_name)
            .replace("@STATE@", self.state_ref)
            .replace("@TAG@", self.tag);
        if text.contains('@') {
            return Err(
                "the capture operator still contains an unexpanded placeholder".to_string(),
            );
        }
        Ok(text)
    }
}
/// The reusable primitives of the `cmadd` `MIN p n = 1` helper library, in
/// the assembly order of the verified answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CmaddPrimitive {
    Route0Low,
    Route0LowReport,
    FinalLow,
    FinalLowReport,
    FinalHigh,
    FinalHighReport,
    WordAddBitval,
    WordAddBitvalReport,
    ValWordAddBitval,
    ValWordAddBitvalReport,
    Ne0OfGe2,
    Ne0OfGe1,
    TailInitAlgebra,
    TailInitAlgebraReport,
    HasConstTac,
    LabelFindTac,
    LabelEqLhsTac,
    PrintStateAsm,
    QStepsTac,
    QDebug,
    M1One,
    DbgGoals,
    M1CaptureTac,
}

impl CmaddPrimitive {
    /// Every primitive, in the order the m1 library binds them.
    pub const ALL: &'static [CmaddPrimitive] = &[
        CmaddPrimitive::Route0Low,
        CmaddPrimitive::Route0LowReport,
        CmaddPrimitive::FinalLow,
        CmaddPrimitive::FinalLowReport,
        CmaddPrimitive::FinalHigh,
        CmaddPrimitive::FinalHighReport,
        CmaddPrimitive::WordAddBitval,
        CmaddPrimitive::WordAddBitvalReport,
        CmaddPrimitive::ValWordAddBitval,
        CmaddPrimitive::ValWordAddBitvalReport,
        CmaddPrimitive::Ne0OfGe2,
        CmaddPrimitive::Ne0OfGe1,
        CmaddPrimitive::TailInitAlgebra,
        CmaddPrimitive::TailInitAlgebraReport,
        CmaddPrimitive::HasConstTac,
        CmaddPrimitive::LabelFindTac,
        CmaddPrimitive::LabelEqLhsTac,
        CmaddPrimitive::PrintStateAsm,
        CmaddPrimitive::QStepsTac,
        CmaddPrimitive::QDebug,
        CmaddPrimitive::M1One,
        CmaddPrimitive::DbgGoals,
        CmaddPrimitive::M1CaptureTac,
    ];

    /// Stable component name (matches the `pub const` or operator).
    pub const fn name(self) -> &'static str {
        match self {
            CmaddPrimitive::Route0Low => "CMADD_ROUTE0_LOW",
            CmaddPrimitive::Route0LowReport => "CMADD_ROUTE0_LOW_REPORT",
            CmaddPrimitive::FinalLow => "CMADD_FINAL_LOW",
            CmaddPrimitive::FinalLowReport => "CMADD_FINAL_LOW_REPORT",
            CmaddPrimitive::FinalHigh => "CMADD_FINAL_HIGH",
            CmaddPrimitive::FinalHighReport => "CMADD_FINAL_HIGH_REPORT",
            CmaddPrimitive::WordAddBitval => "CMADD_WORD_ADD_BITVAL",
            CmaddPrimitive::WordAddBitvalReport => "CMADD_WORD_ADD_BITVAL_REPORT",
            CmaddPrimitive::ValWordAddBitval => "CMADD_VAL_WORD_ADD_BITVAL",
            CmaddPrimitive::ValWordAddBitvalReport => "CMADD_VAL_WORD_ADD_BITVAL_REPORT",
            CmaddPrimitive::Ne0OfGe2 => "CMADD_NE0_OF_GE2",
            CmaddPrimitive::Ne0OfGe1 => "CMADD_NE0_OF_GE1",
            CmaddPrimitive::TailInitAlgebra => "CMADD_TAIL_INIT_ALGEBRA",
            CmaddPrimitive::TailInitAlgebraReport => "CMADD_TAIL_INIT_ALGEBRA_REPORT",
            CmaddPrimitive::HasConstTac => "CMADD_HAS_CONST_TAC",
            CmaddPrimitive::LabelFindTac => "CMADD_LABEL_FIND_TAC",
            CmaddPrimitive::LabelEqLhsTac => "CMADD_LABEL_EQ_LHS_TAC",
            CmaddPrimitive::PrintStateAsm => "CMADD_PRINT_STATE_ASM",
            CmaddPrimitive::QStepsTac => "CMADD_QSTEPS_TAC",
            CmaddPrimitive::QDebug => "CMADD_QDEBUG",
            CmaddPrimitive::M1One => "CMADD_M1_ONE",
            CmaddPrimitive::DbgGoals => "CMADD_DBG_GOALS",
            CmaddPrimitive::M1CaptureTac => "CMADD_M1_CAPTURE_TAC",
        }
    }

    /// The HOL Light binding name of this primitive.
    pub const fn binding(self) -> &'static str {
        match self {
            CmaddPrimitive::Route0Low => "CMADD_ROUTE0_LOW",
            CmaddPrimitive::Route0LowReport => "H_CMADD_ROUTE0_LOW_OK",
            CmaddPrimitive::FinalLow => "CMADD_FINAL_LOW",
            CmaddPrimitive::FinalLowReport => "H_CMADD_FINAL_LOW_OK",
            CmaddPrimitive::FinalHigh => "CMADD_FINAL_HIGH",
            CmaddPrimitive::FinalHighReport => "H_CMADD_FINAL_HIGH_OK",
            CmaddPrimitive::WordAddBitval => "CMADD_WORD_ADD_BITVAL",
            CmaddPrimitive::WordAddBitvalReport => "H_CMADD_WORD_ADD_BITVAL_OK",
            CmaddPrimitive::ValWordAddBitval => "CMADD_VAL_WORD_ADD_BITVAL",
            CmaddPrimitive::ValWordAddBitvalReport => "H_CMADD_VAL_WORD_ADD_BITVAL_OK",
            CmaddPrimitive::Ne0OfGe2 => "CMADD_NE0_OF_GE2",
            CmaddPrimitive::Ne0OfGe1 => "CMADD_NE0_OF_GE1",
            CmaddPrimitive::TailInitAlgebra => "CMADD_TAIL_INIT_ALGEBRA",
            CmaddPrimitive::TailInitAlgebraReport => "H_CMADD_TAIL_INIT_ALGEBRA_OK",
            CmaddPrimitive::HasConstTac => "CMADD_HAS_CONST_TAC",
            CmaddPrimitive::LabelFindTac => "CMADD_LABEL_FIND_TAC",
            CmaddPrimitive::LabelEqLhsTac => "CMADD_LABEL_EQ_LHS_TAC",
            CmaddPrimitive::PrintStateAsm => "CMADD_PRINT_STATE_ASM",
            CmaddPrimitive::QStepsTac => "CMADD_QSTEPS_TAC",
            CmaddPrimitive::QDebug => "CMADD_QDEBUG",
            CmaddPrimitive::M1One => "CMADD_M1_ONE",
            CmaddPrimitive::DbgGoals => "CMADD_DBG_GOALS",
            CmaddPrimitive::M1CaptureTac => "CMADD_M1_CAPTURE_TAC",
        }
    }

    /// The primitive's HOL Light source phrase ending in `in`.
    pub fn text(self) -> Result<String, String> {
        let text = match self {
            CmaddPrimitive::Route0Low => CMADD_ROUTE0_LOW.to_string(),
            CmaddPrimitive::Route0LowReport => CMADD_ROUTE0_LOW_REPORT.to_string(),
            CmaddPrimitive::FinalLow => CMADD_FINAL_LOW.to_string(),
            CmaddPrimitive::FinalLowReport => CMADD_FINAL_LOW_REPORT.to_string(),
            CmaddPrimitive::FinalHigh => CMADD_FINAL_HIGH.to_string(),
            CmaddPrimitive::FinalHighReport => CMADD_FINAL_HIGH_REPORT.to_string(),
            CmaddPrimitive::WordAddBitval => CMADD_WORD_ADD_BITVAL.to_string(),
            CmaddPrimitive::WordAddBitvalReport => CMADD_WORD_ADD_BITVAL_REPORT.to_string(),
            CmaddPrimitive::ValWordAddBitval => CMADD_VAL_WORD_ADD_BITVAL.to_string(),
            CmaddPrimitive::ValWordAddBitvalReport => CMADD_VAL_WORD_ADD_BITVAL_REPORT.to_string(),
            CmaddPrimitive::Ne0OfGe2 => CMADD_NE0_OF_GE2.to_string(),
            CmaddPrimitive::Ne0OfGe1 => CMADD_NE0_OF_GE1.to_string(),
            CmaddPrimitive::TailInitAlgebra => CMADD_TAIL_INIT_ALGEBRA.to_string(),
            CmaddPrimitive::TailInitAlgebraReport => CMADD_TAIL_INIT_ALGEBRA_REPORT.to_string(),
            CmaddPrimitive::HasConstTac => CMADD_HAS_CONST_TAC.to_string(),
            CmaddPrimitive::LabelFindTac => CMADD_LABEL_FIND_TAC.to_string(),
            CmaddPrimitive::LabelEqLhsTac => CMADD_LABEL_EQ_LHS_TAC.to_string(),
            CmaddPrimitive::PrintStateAsm => CMADD_PRINT_STATE_ASM.to_string(),
            CmaddPrimitive::QStepsTac => CMADD_QSTEPS_TAC.to_string(),
            CmaddPrimitive::QDebug => CMADD_QDEBUG.to_string(),
            CmaddPrimitive::M1One => CMADD_M1_ONE.to_string(),
            CmaddPrimitive::DbgGoals => CMADD_DBG_GOALS.to_string(),
            CmaddPrimitive::M1CaptureTac => return CaptureOperator::CMADD_M1.render(),
        };
        Ok(text)
    }

    /// Whether a blank separator line follows this phrase in the script.
    pub const fn blank_after(self) -> bool {
        matches!(self, CmaddPrimitive::TailInitAlgebraReport)
    }
}

/// Render a sequence of primitives as the exact `let ... in` chain.
///
/// Each phrase is followed by a newline, and the one blank separator line of
/// the original script (between the arithmetic report and the helper tactics)
/// is reproduced after [`CmaddPrimitive::TailInitAlgebraReport`].  The
/// composition is fail-closed: a parameterized operator that cannot render
/// returns the typed error instead of a partial chain.
pub fn render_bindings(primitives: &[CmaddPrimitive]) -> Result<String, String> {
    let mut out = String::new();
    for primitive in primitives {
        out.push_str(&primitive.text()?);
        out.push('\n');
        if primitive.blank_after() {
            out.push('\n');
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::sha256;

    const M1_LIBRARY_SHA256: &str =
        "e5a980eb13ace846c835a2106b2a5ba0f6ef5fda2c5c9857594174be378ee958";

    #[test]
    fn every_primitive_is_a_standalone_let_phrase() {
        for primitive in CmaddPrimitive::ALL {
            let text = primitive.text().expect("every fixed primitive renders");
            assert!(
                text.starts_with("let "),
                "{} must be a let phrase; got {:?}",
                primitive.name(),
                &text[..text.len().min(40)]
            );
            assert!(
                text.ends_with(" in"),
                "{} must end its let block with `in`",
                primitive.name()
            );
            assert!(
                !text.contains(".bench") && !text.contains("@@CMADD_"),
                "{} must be routine-independent and fully expanded",
                primitive.name()
            );
        }
    }

    #[test]
    fn named_constants_are_the_primitive_texts() {
        let pairs = [
            (CmaddPrimitive::Route0Low, CMADD_ROUTE0_LOW),
            (CmaddPrimitive::Route0LowReport, CMADD_ROUTE0_LOW_REPORT),
            (CmaddPrimitive::FinalLow, CMADD_FINAL_LOW),
            (CmaddPrimitive::FinalLowReport, CMADD_FINAL_LOW_REPORT),
            (CmaddPrimitive::FinalHigh, CMADD_FINAL_HIGH),
            (CmaddPrimitive::FinalHighReport, CMADD_FINAL_HIGH_REPORT),
            (CmaddPrimitive::WordAddBitval, CMADD_WORD_ADD_BITVAL),
            (
                CmaddPrimitive::WordAddBitvalReport,
                CMADD_WORD_ADD_BITVAL_REPORT,
            ),
            (CmaddPrimitive::ValWordAddBitval, CMADD_VAL_WORD_ADD_BITVAL),
            (
                CmaddPrimitive::ValWordAddBitvalReport,
                CMADD_VAL_WORD_ADD_BITVAL_REPORT,
            ),
            (CmaddPrimitive::Ne0OfGe2, CMADD_NE0_OF_GE2),
            (CmaddPrimitive::Ne0OfGe1, CMADD_NE0_OF_GE1),
            (CmaddPrimitive::TailInitAlgebra, CMADD_TAIL_INIT_ALGEBRA),
            (
                CmaddPrimitive::TailInitAlgebraReport,
                CMADD_TAIL_INIT_ALGEBRA_REPORT,
            ),
            (CmaddPrimitive::HasConstTac, CMADD_HAS_CONST_TAC),
            (CmaddPrimitive::LabelFindTac, CMADD_LABEL_FIND_TAC),
            (CmaddPrimitive::LabelEqLhsTac, CMADD_LABEL_EQ_LHS_TAC),
            (CmaddPrimitive::PrintStateAsm, CMADD_PRINT_STATE_ASM),
            (CmaddPrimitive::QStepsTac, CMADD_QSTEPS_TAC),
            (CmaddPrimitive::QDebug, CMADD_QDEBUG),
            (CmaddPrimitive::M1One, CMADD_M1_ONE),
            (CmaddPrimitive::DbgGoals, CMADD_DBG_GOALS),
        ];
        for (primitive, constant) in pairs {
            assert_eq!(primitive.text().as_deref(), Ok(constant));
        }
    }

    #[test]
    fn the_parameterized_capture_operator_renders_and_refuses_bad_parameters() {
        let canonical = CaptureOperator::CMADD_M1
            .render()
            .expect("canonical renders");
        assert!(canonical.starts_with("let CMADD_M1_CAPTURE_TAC (tm:term) = fun g ->"));
        assert!(canonical.contains("  CMADD_M1_ONE := th;"));
        assert!(canonical.contains("Printf.printf \"M1ONE: %s\\n%!\""));
        assert!(canonical.ends_with("g in"));
        assert_eq!(
            CmaddPrimitive::M1CaptureTac
                .text()
                .expect("the canonical capture primitive renders"),
            canonical
        );

        let custom = CaptureOperator::new("CUSTOM_CAPTURE", "CUSTOM_STATE", "CUSTOM")
            .expect("a well-formed custom operator validates");
        let rendered = custom.render().expect("custom operator renders");
        assert!(rendered.starts_with("let CUSTOM_CAPTURE (tm:term) = fun g ->"));
        assert!(rendered.contains("  CUSTOM_STATE := th;"));
        assert!(rendered.contains("Printf.printf \"CUSTOM: %s\\n%!\""));
        assert!(!rendered.contains("CMADD_M1_ONE"));

        assert!(CaptureOperator::new("", "CMADD_M1_ONE", "M1ONE")
            .expect_err("an empty tactic name must refuse")
            .contains("empty"));
        assert!(CaptureOperator::new("bad name", "CMADD_M1_ONE", "M1ONE")
            .expect_err("a malformed tactic name must refuse")
            .contains("canonical HOL identifier"));
        assert!(CaptureOperator::new("1BAD", "CMADD_M1_ONE", "M1ONE")
            .expect_err("a leading digit must refuse")
            .contains("canonical HOL identifier"));
    }

    #[test]
    fn primitives_can_be_recombined_and_rendered_in_order() {
        let chain = render_bindings(CmaddPrimitive::ALL).expect("the full chain renders");
        assert_eq!(chain.len(), 5700);
        assert_eq!(sha256::hex(chain.as_bytes()), M1_LIBRARY_SHA256);
        for primitive in CmaddPrimitive::ALL {
            let text = primitive.text().expect("primitive renders");
            assert_eq!(
                chain.matches(&text).count(),
                1,
                "{} must occur once in the rendered chain",
                primitive.name()
            );
        }
        assert!(
            chain.contains("H_CMADD_TAIL_INIT_ALGEBRA_OK\\n%!\" in\n\nlet CMADD_HAS_CONST_TAC"),
            "the blank separator line must be preserved"
        );
        let subset = render_bindings(&[
            CmaddPrimitive::Ne0OfGe2,
            CmaddPrimitive::Ne0OfGe1,
            CmaddPrimitive::M1CaptureTac,
        ])
        .expect("a subset renders");
        assert!(subset.starts_with("let CMADD_NE0_OF_GE2 = prove"));
        assert!(subset.contains("\nlet CMADD_NE0_OF_GE1 = prove"));
        assert!(subset.contains("\nlet CMADD_M1_CAPTURE_TAC (tm:term)"));
    }

    #[test]
    fn the_composed_library_matches_the_verified_answer_region() {
        let answer =
            std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
                "research/axis-a/observations/\
                 x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/answer.fed",
            ))
            .expect("the committed cmadd answer reads");
        let start = answer
            .find("let CMADD_ROUTE0_LOW")
            .expect("the m1 region starts at the first arithmetic lemma");
        let end = answer
            .find("let CMADD_R0_REGS")
            .expect("the m1 region ends before the register lists");
        let region = &answer[start..end];
        let composed = render_bindings(CmaddPrimitive::ALL).expect("the m1 library renders");
        assert_eq!(composed, region);
    }
}
