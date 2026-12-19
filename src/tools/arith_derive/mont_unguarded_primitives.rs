//! Reusable HOL Light proof-producing primitives for the unguarded x86
//! Montgomery-reduction closes (T11.112.2).
//!
//! The two unguarded x86 Montgomery-reduction tactics (`mask`/carry close and
//! `cmov`/conditional-select close) in `src/tools/emit.rs` each embedded their
//! supporting HOL lemmas, OCaml term-normalisation operators, weighted
//! carry-chain reconstruction and correction-bound / congruence arguments as
//! one hand-written text.  This module extracts the reusable mathematical
//! operations into named, typed, first-class proof-producing primitives.
//!
//! What is reusable:
//!  * the word mask/negation identity `val(x & -b) = val(x) * b` for `b in {0,1}`;
//!  * term inspection and expression normalisation (word-value reduction, ground
//!    reduction, additive splitting, weighted-sum construction, bitval parsing);
//!  * conditional selection and case analysis (`select_for`, `case_eqs_for`,
//!    condition bounds and conditional bound/congruence dispatch);
//!  * weighted carry-chain reconstruction (`parse_out_raw`, `parse_add_raw`, the
//!    goal-limb decomposition, add-chain linking and E1/E2 assembly);
//!  * correction-bound derivation (ground relations, `arith_lemma`,
//!    `bit_eq_lemma`, `tadd_lemma` and their applications);
//!  * quotient/divisibility/congruence closure (drop-congruence lemma, quotient
//!    goal swap and the `MOD_UNIQUE`/`inverse_mod` residue closure).
//!
//! What remains tactic glue: the outer OCaml parentheses, the tactic dispatch
//! heads that instantiate the decoded goal, and the final `lt_tac`/`cong_tac`
//! wiring.  Those primitives are marked [`MontUnguardedScope::TacticGlue`].  No
//! primitive names a routine, task id, modulus, or concrete machine register;
//! the modulus, factor exponent, operand and mask goal enter [`MontUnguardedBindings`]
//! as typed decoded arguments.
//!
//! Each primitive is authored once as a macro literal (the single source of
//! truth).  The named `pub const` strings and the typed
//! [`MontUnguardedPrimitive`] view are derived from those macros;
//! [`MontUnguardedRecipe`] composes the mask and conditional tactics from the
//! typed primitive sequences.  The two composed templates are pinned to the
//! previous byte lengths and SHA-256 digests by the module tests.

/// Reusable proof-producing primitive classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MontUnguardedClass {
    /// Word mask/negation value identity.
    MaskAlgebra,
    /// Structural term inspection and atom collection.
    TermInspection,
    /// Term and expression normalisation.
    ExpressionNormalisation,
    /// Conditional selection, case analysis and bound collection.
    ConditionalSelection,
    /// Weighted carry-chain parsing and reconstruction.
    WeightedCarryChain,
    /// Correction-bound relations and lemmas.
    CorrectionBound,
    /// Quotient/divisibility/congruence closure.
    CongruenceClosure,
    /// Tactic-specific wiring / outer expression glue.
    TacticGlue,
}

/// Whether a primitive is reusable mathematics or tactic-specific glue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MontUnguardedScope {
    Reusable,
    TacticGlue,
}

/// The two unguarded x86 Montgomery-reduction tactic shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MontUnguardedTacticKind {
    /// Mask/carry close for a non-`cmov` fold.
    MaskCarry,
    /// Conditional-select close for a `cmov` fold.
    ConditionalSelect,
}

/// Every named primitive in the unguarded Montgomery close vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MontUnguardedPrimitive {
    TacticParenOpen,
    MaskWordIdentity,
    RealTermConstants,
    NamePredicates,
    ValwordConversion,
    GroundConversion,
    BaseConversion,
    NormConversion,
    ReduceGround,
    GroundBinops,
    NormEq,
    SplitAdd,
    MkRsum,
    ContainsTm,
    ContainsValWord,
    RealEqThParenthesised,
    BitvalVarOfReal,
    ValWordExact,
    ParseBitvalTerm,
    ValAtoms,
    Uniq,
    LtermValWord,
    ReplVal,
    LtermWeight,
    BitvalReal,
    ParseOutRaw,
    ParseAddRaw,
    LowRule,
    BitvalApps,
    CondAtoms,
    FlatMap,
    CaseEqsFor,
    SelectFor,
    FindNormRealEqs,
    ChainState,
    MaskLtGoalLimbs,
    MaskOutWordParser,
    MaskOutLimbFacts,
    MaskAddWordParser,
    MaskCarryAddChain,
    MaskCarryUExpression,
    MaskCarryE2Expression,
    MaskCorrectionRelations,
    MaskCorrectionArithLemma,
    MaskCorrectionArithApp,
    MaskCorrectionBitLemma,
    MaskCorrectionBitApp,
    MaskCorrectionTaddLemma,
    MaskCorrectionTaddApp,
    MaskCongChainLookup,
    CongruenceDropLemma,
    MaskCongGoalSwap,
    MaskCongAfterRw,
    MaskCongCaseSplit,
    MaskBodyDispatch,
    ModUniqueInverseMask,
    MaskFinalBoundAndCong,
    MaskBodyApply,
    TacticParenCloseMask,
    VubGen,
    Bub,
    MkVub,
    RealEqThBare,
    ConditionalBoundsFor,
    ConditionalLtSetup,
    ConditionalLtFinish,
    ConditionalLtCaseSplit,
    ConditionalCongSetup,
    ConditionalCongAfterRw,
    ConditionalCongCaseSplit,
    ConditionalBodyDispatch,
    ModUniqueInverseConditional,
    ConditionalFinalBoundAndCong,
    TacticParenCloseConditional,
}

/// `tactic_paren_open` — TacticGlue primitive.
macro_rules! tactic_paren_open_text {
    () => {
        r####"("####
    };
}
pub const TACTIC_PAREN_OPEN: &str = tactic_paren_open_text!();

/// `word_mask_neg_val_identity` — MaskAlgebra primitive.
macro_rules! mask_word_identity_text {
    () => {
        r####"let mask_val = prove
 (`(!p x:int64. &(val(word_and x (word_neg (word(bitval p))))):real = &(val x) * &(bitval p)) /\
   (!p x:int64. &(val(word_and (word_neg (word(bitval p))) x)):real = &(val x) * &(bitval p))`,
  REPEAT STRIP_TAC THEN BOOL_CASES_TAC `p:bool` THEN
  ASM_REWRITE_TAC[WORD_AND_MASK; COND_CLAUSES; VAL_WORD_0;
                  BITVAL_CLAUSES; REAL_MUL_RZERO; REAL_MUL_RID]) in
"####
    };
}
pub const MASK_WORD_IDENTITY: &str = mask_word_identity_text!();

/// `real_term_constructors` — ExpressionNormalisation primitive.
macro_rules! real_term_constants_text {
    () => {
        r####"let one_real = `&1:real` in
let zero_real = `&0:real` in
let valc = `val:int64->num` in
let bitvalc = `bitval:bool->num` in
let ron = `real_of_num:num->real` in
let rop_add = `(+):real->real->real` in
let rop_mul = `(*):real->real->real` in
let rop_sub = `(-):real->real->real` in
let rop_div = `(/):real->real->real` in
let rop_lt = `(<):real->real->bool` in
let rop_le = `(<=):real->real->bool` in
"####
    };
}
pub const REAL_TERM_CONSTANTS: &str = real_term_constants_text!();

/// `named_application_predicates` — TermInspection primitive.
macro_rules! name_predicates_text {
    () => {
        r####"let is_named n t = is_comb t && is_const (rator t) &&
  fst(dest_const (rator t)) = n in
let is_val_app t = is_named "val" t in
let is_bitval_app t = is_named "bitval" t in
"####
    };
}
pub const NAME_PREDICATES: &str = name_predicates_text!();

/// `ground_val_word_conversion` — ExpressionNormalisation primitive.
macro_rules! valword_conversion_text {
    () => {
        r####"let valword_conv tm =
  if is_named "val" tm && frees (rand tm) = [] then
    let th = REWRITE_CONV[VAL_WORD; DIMINDEX_64] tm in
    CONV_RULE (RAND_CONV NUM_REDUCE_CONV) th
  else REFL tm in
"####
    };
}
pub const VALWORD_CONVERSION: &str = valword_conversion_text!();

/// `ground_arithmetic_reduction` — ExpressionNormalisation primitive.
macro_rules! ground_conversion_text {
    () => {
        r####"let ground_conv tm =
  if frees tm <> [] then REFL tm
  else if type_of tm = `:real` then
    (try REAL_RAT_REDUCE_CONV tm with _ -> REFL tm)
  else if type_of tm = `:num` then
    (try NUM_REDUCE_CONV tm with _ -> REFL tm)
  else REFL tm in
"####
    };
}
pub const GROUND_CONVERSION: &str = ground_conversion_text!();

/// `valword_then_ground_conversion` — ExpressionNormalisation primitive.
macro_rules! base_conversion_text {
    () => {
        r####"let base_conv tm =
  let th = (try valword_conv tm with _ -> REFL tm) in
  let tm' = rhs (concl th) in
  let th2 = (try ground_conv tm' with _ -> REFL tm') in
  TRANS th th2 in
"####
    };
}
pub const BASE_CONVERSION: &str = base_conversion_text!();

/// `depth_conversion_normaliser` — ExpressionNormalisation primitive.
macro_rules! norm_conversion_text {
    () => {
        r####"let norm_conv = DEPTH_CONV (CHANGED_CONV base_conv) in
"####
    };
}
pub const NORM_CONVERSION: &str = norm_conversion_text!();

/// `ground_normal_form_extraction` — ExpressionNormalisation primitive.
macro_rules! reduce_ground_text {
    () => {
        r####"let reduce_ground t = rand (concl (norm_conv t)) in
"####
    };
}
pub const REDUCE_GROUND: &str = reduce_ground_text!();

/// `ground_add_and_mul` — ExpressionNormalisation primitive.
macro_rules! ground_binops_text {
    () => {
        r####"let gadd a b = reduce_ground (mk_binop rop_add a b) in
let gmul a b = reduce_ground (mk_binop rop_mul a b) in
"####
    };
}
pub const GROUND_BINOPS: &str = ground_binops_text!();

/// `normalise_real_equation` — ExpressionNormalisation primitive.
macro_rules! norm_eq_text {
    () => {
        r####"let norm_eq th =
  let th1 = REWRITE_RULE[mask_val] th in
  let th2 = CONV_RULE norm_conv th1 in
  REWRITE_RULE[REAL_MUL_LID; REAL_MUL_RID; REAL_ADD_LID; REAL_ADD_RID;
               REAL_MUL_LZERO; REAL_MUL_RZERO] th2 in
"####
    };
}
pub const NORM_EQ: &str = norm_eq_text!();

/// `additive_term_split` — ExpressionNormalisation primitive.
macro_rules! split_add_text {
    () => {
        r####"let rec split_add t =
  if is_binop rop_add t then
    let (x,y) = dest_binop rop_add t in split_add x @ split_add y
  else [t] in
"####
    };
}
pub const SPLIT_ADD: &str = split_add_text!();

/// `weighted_sum_constructor` — ExpressionNormalisation primitive.
macro_rules! mk_rsum_text {
    () => {
        r####"let mk_rsum ts =
  match ts with
  | [] -> zero_real
  | t::rest -> List.fold_left (fun acc x -> mk_binop rop_add acc x) t rest in
"####
    };
}
pub const MK_RSUM: &str = mk_rsum_text!();

/// `term_containment_predicate` — TermInspection primitive.
macro_rules! contains_tm_text {
    () => {
        r####"let rec contains_tm tm target =
  if aconv tm target then true
  else if is_comb tm then
    contains_tm (rator tm) target || contains_tm (rand tm) target
  else false in
"####
    };
}
pub const CONTAINS_TM: &str = contains_tm_text!();

/// `val_word_occurrence` — TermInspection primitive.
macro_rules! contains_val_word_text {
    () => {
        r####"let contains_val_word th w =
  contains_tm (concl th) (mk_comb(valc, w)) in
"####
    };
}
pub const CONTAINS_VAL_WORD: &str = contains_val_word_text!();

/// `real_equality_theorem_predicate_parenthesised` — TermInspection primitive.
macro_rules! real_eq_th_parenthesised_text {
    () => {
        r####"let is_real_eq_th th =
  (try is_eq (concl th) && type_of (lhand (concl th)) = `:real`
   with _ -> false) in
"####
    };
}
pub const REAL_EQ_TH_PARENTHESISED: &str = real_eq_th_parenthesised_text!();

/// `bitval_factor_recognition` — ExpressionNormalisation primitive.
macro_rules! bitval_var_of_real_text {
    () => {
        r####"let bitval_var_of_real t =
  if is_comb t && is_named "real_of_num" t then
    let a = rand t in
    if is_bitval_app a then Some (rand a) else None
  else None in
"####
    };
}
pub const BITVAL_VAR_OF_REAL: &str = bitval_var_of_real_text!();

/// `val_word_term_recognition` — ExpressionNormalisation primitive.
macro_rules! val_word_exact_text {
    () => {
        r####"let val_word_exact t =
  if is_comb t && is_named "real_of_num" t then
    let a = rand t in
    if is_val_app a then Some (rand a) else None
  else None in
"####
    };
}
pub const VAL_WORD_EXACT: &str = val_word_exact_text!();

/// `bitval_weighted_term_parser` — ExpressionNormalisation primitive.
macro_rules! parse_bitval_term_text {
    () => {
        r####"let parse_bitval_term t =
  match bitval_var_of_real t with
  | Some b -> (one_real, b, t)
  | None ->
      if is_binop rop_mul t then
        let (x,y) = dest_binop rop_mul t in
        (match bitval_var_of_real x with
         | Some b when frees y = [] -> (y, b, t)
         | _ ->
             (match bitval_var_of_real y with
              | Some b when frees x = [] -> (x, b, t)
              | _ -> failwith "not_bitval_term"))
      else failwith "not_bitval_term" in
"####
    };
}
pub const PARSE_BITVAL_TERM: &str = parse_bitval_term_text!();

/// `word_value_atoms` — TermInspection primitive.
macro_rules! val_atoms_text {
    () => {
        r####"let rec val_atoms t =
  if is_val_app t then
    let arg = rand t in
    if is_cond arg then
      let (_,(x,y)) = dest_cond arg in
      mk_comb(rator t, x) :: mk_comb(rator t, y) ::
        (val_atoms x @ val_atoms y)
    else t :: val_atoms arg
  else if is_comb t then val_atoms (rator t) @ val_atoms (rand t)
  else [] in
"####
    };
}
pub const VAL_ATOMS: &str = val_atoms_text!();

/// `duplicate_free_term_list` — TermInspection primitive.
macro_rules! uniq_text {
    () => {
        r####"let uniq l = rev_itlist (fun t acc ->
  if exists (aconv t) acc then acc else t::acc) l [] in
"####
    };
}
pub const UNIQ: &str = uniq_text!();

/// `limb_value_word_selector` — TermInspection primitive.
macro_rules! lterm_val_word_text {
    () => {
        r####"let lterm_val_word t =
  match uniq (val_atoms t) with
  | [va] -> Some (rand va)
  | _ -> None in
"####
    };
}
pub const LTERM_VAL_WORD: &str = lterm_val_word_text!();

/// `word_value_substitution` — ExpressionNormalisation primitive.
macro_rules! repl_val_text {
    () => {
        r####"let rec repl_val t oldw neww =
  if is_comb t && is_named "val" t && aconv (rand t) oldw then
    mk_comb(rator t, neww)
  else if is_comb t then
    mk_comb(repl_val (rator t) oldw neww, repl_val (rand t) oldw neww)
  else t in
"####
    };
}
pub const REPL_VAL: &str = repl_val_text!();

/// `limb_weight_extraction` — WeightedCarryChain primitive.
macro_rules! lterm_weight_text {
    () => {
        r####"let lterm_weight t =
  if val_word_exact t <> None then one_real
  else if is_binop rop_mul t then
    let (x,y) = dest_binop rop_mul t in
    if lterm_val_word x = None then x
    else if lterm_val_word y = None then y
    else failwith "lterm_weight"
  else failwith "lterm_weight" in
"####
    };
}
pub const LTERM_WEIGHT: &str = lterm_weight_text!();

/// `bitval_real_injection` — ExpressionNormalisation primitive.
macro_rules! bitval_real_text {
    () => {
        r####"let bitval_real bv = mk_comb(ron, mk_comb(bitvalc, bv)) in
"####
    };
}
pub const BITVAL_REAL: &str = bitval_real_text!();

/// `output_carry_equation_parser` — WeightedCarryChain primitive.
macro_rules! parse_out_raw_text {
    () => {
        r####"let parse_out_raw th target_out =
  let c = concl th in
  let (lhs0,rhs0) = dest_eq c in
  let lts = split_add lhs0 and rts = split_add rhs0 in
  let lhs_has_out = exists (fun t -> match val_word_exact t with
      Some w -> aconv w target_out | None -> false) lts in
  let (lts,rts,th) =
    if lhs_has_out then (lts,rts,th) else (rts,lts,SYM th) in
  let vl = List.filter (fun t -> match val_word_exact t with
      Some w -> aconv w target_out | None -> false) lts in
  if List.length vl <> 1 then failwith "out_lhs_val";
  let lhs_others = List.filter (fun t -> not (aconv t (hd vl))) lts in
  if List.length lhs_others <> 1 then failwith "out_lhs_carry";
  let (coeff_out, cvar_out, _) = parse_bitval_term (hd lhs_others) in
  let vus = List.filter (fun t -> val_word_exact t <> None) rts in
  if List.length vus <> 1 then failwith "out_rhs_val";
  let u_word = match val_word_exact (hd vus) with Some w -> w | None -> failwith "" in
  let rhs_others = List.filter (fun t -> not (aconv t (hd vus))) rts in
  let bits = ref [] and consts = ref [] in
  List.iter (fun t ->
    (try let (co,var,tm) = parse_bitval_term t in bits := (co,var,tm) :: !bits
     with _ ->
       if frees t = [] then consts := t :: !consts
       else failwith "out_rhs_term")) rhs_others;
  (u_word, coeff_out, cvar_out, List.rev !bits, List.rev !consts, th) in
"####
    };
}
pub const PARSE_OUT_RAW: &str = parse_out_raw_text!();

/// `add_carry_equation_parser` — WeightedCarryChain primitive.
macro_rules! parse_add_raw_text {
    () => {
        r####"let parse_add_raw th u_word =
  let c = concl th in
  let (lhs0,rhs0) = dest_eq c in
  let side_has_u ts u =
    List.length (List.filter (fun t ->
      match val_word_exact t with Some w -> aconv w u | None -> false) ts) = 1 in
  let (side_u, side_res, th) =
    if side_has_u (split_add rhs0) u_word then
      (split_add rhs0, split_add lhs0, th)
    else if side_has_u (split_add lhs0) u_word then
      (split_add lhs0, split_add rhs0, SYM th)
    else failwith "add_no_u" in
  let vus = List.filter (fun t -> match val_word_exact t with
      Some w -> aconv w u_word | None -> false) side_u in
  if List.length vus <> 1 then failwith "add_u_count";
  let u_terms = List.filter (fun t -> not (aconv t (hd vus))) side_u in
  let consts = ref [] and prev = ref None in
  List.iter (fun t ->
    (try
      let (co,var,tm) = parse_bitval_term t in
      if not (aconv (reduce_ground co) one_real) then failwith "add_prev_coeff";
      if !prev <> None then failwith "add_two_prev";
      prev := Some (var, tm)
    with Failure s when s = "not_bitval_term" ->
      if frees t = [] then consts := t :: !consts
      else failwith "add_u_term")
    ) u_terms;
  if List.length side_res <> 2 then failwith "add_res_arity";
  let vs = List.filter (fun t -> val_word_exact t <> None) side_res in
  if List.length vs <> 1 then failwith "add_res_val";
  let result_w = match val_word_exact (hd vs) with Some w -> w | None -> failwith "" in
  let resid = List.filter (fun t -> not (aconv t (hd vs))) side_res in
  if List.length resid <> 1 then failwith "add_res_carry";
  let (coeff_out, cvar_out, _) = parse_bitval_term (hd resid) in
  (u_word, result_w, coeff_out, cvar_out, !prev, List.rev !consts, th) in
"####
    };
}
pub const PARSE_ADD_RAW: &str = parse_add_raw_text!();

/// `real_subtraction_rearrangement` — ExpressionNormalisation primitive.
macro_rules! low_rule_text {
    () => {
        r####"let low_rule = prove
 (`!x y z:real. x + y = z ==> y = z - x`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN ASM_REAL_ARITH_TAC) in
"####
    };
}
pub const LOW_RULE: &str = low_rule_text!();

/// `bitval_application_collector` — TermInspection primitive.
macro_rules! bitval_apps_text {
    () => {
        r####"let rec bitval_apps t =
  if is_bitval_app t then [t]
  else if is_comb t then bitval_apps (rator t) @ bitval_apps (rand t)
  else [] in
"####
    };
}
pub const BITVAL_APPS: &str = bitval_apps_text!();

/// `conditional_condition_collector` — TermInspection primitive.
macro_rules! cond_atoms_text {
    () => {
        r####"let rec cond_atoms t =
  if is_cond t then
    let (c,(x,y)) = dest_cond t in
    c :: (cond_atoms x @ cond_atoms y)
  else if is_comb t then cond_atoms (rator t) @ cond_atoms (rand t)
  else [] in
"####
    };
}
pub const COND_ATOMS: &str = cond_atoms_text!();

/// `list_flat_map` — TermInspection primitive.
macro_rules! flat_map_text {
    () => {
        r####"let flatmap f l = List.concat (List.map f l) in
"####
    };
}
pub const FLAT_MAP: &str = flat_map_text!();

/// `conditional_case_split_theorems` — ConditionalSelection primitive.
macro_rules! case_eqs_for_text {
    () => {
        r####"let case_eqs_for conds asl2 =
  List.fold_right (fun c acc ->
    let negc = mk_neg c in
    let found =
      try Some (hd (List.filter (fun (_,th) -> concl th = c) asl2))
      with Failure _ ->
        (try Some (hd (List.filter (fun (_,th) -> concl th = negc) asl2))
         with Failure _ -> None) in
    match found with
    | None -> acc
    | Some (_,th) ->
        if concl th = c then EQT_INTRO th :: acc else EQF_INTRO th :: acc)
    conds [] in
"####
    };
}
pub const CASE_EQS_FOR: &str = case_eqs_for_text!();

/// `conditional_equation_selection` — ConditionalSelection primitive.
macro_rules! select_for_text {
    () => {
        r####"let select_for s asl =
  let in_s t = exists (aconv t) s in
  let sel0 = List.filter (fun (_,th) ->
      is_real_eq_th th &&
      exists in_s (val_atoms (lhand (concl th)))) asl in
  let rec close_sel sel =
    let labels = List.map fst sel in
    let bts = uniq (flatmap (fun (_,th) -> bitval_apps (concl th)) sel) in
    let extra = List.filter (fun (lab,th) ->
        not (List.mem lab labels) && is_real_eq_th th &&
        let lbts = bitval_apps (lhand (concl th)) in
        exists (fun bt -> exists (aconv bt) bts) lbts) asl in
    if extra = [] then sel else close_sel (sel @ extra) in
  close_sel sel0 in
"####
    };
}
pub const SELECT_FOR: &str = select_for_text!();

/// `normalised_real_equation_filter` — WeightedCarryChain primitive.
macro_rules! find_norm_real_eqs_text {
    () => {
        r####"let find_norm_real_eqs asl pred =
  List.filter (fun (_,th) -> is_real_eq_th th && pred th) asl in
"####
    };
}
pub const FIND_NORM_REAL_EQS: &str = find_norm_real_eqs_text!();

/// `carry_chain_state_cell` — WeightedCarryChain primitive.
macro_rules! chain_state_text {
    () => {
        r####"let chain_state = ref None in
"####
    };
}
pub const CHAIN_STATE: &str = chain_state_text!();

/// `goal_limb_decomposition` — WeightedCarryChain primitive.
macro_rules! mask_lt_goal_limbs_text {
    () => {
        r####"let lt_tac g =
  let (asl,w) = g in
  let (goal_lhs, p_real) = dest_binop rop_lt w in
  let lterms = split_add goal_lhs in
  let info_list = List.mapi (fun i t ->
    match lterm_val_word t with
    | Some ow -> (ow, reduce_ground (lterm_weight t), t)
    | None -> failwith "goal_limb") lterms in
  let nlimb = List.length info_list in
  if nlimb = 0 then failwith "goal_limbs_zero";
  let out_words = List.map (fun (ow,wt,t) -> ow) info_list in
  let weights = List.map (fun (ow,wt,t) -> wt) info_list in
"####
    };
}
pub const MASK_LT_GOAL_LIMBS: &str = mask_lt_goal_limbs_text!();

/// `output_word_equation_parser` — WeightedCarryChain primitive.
macro_rules! mask_out_word_parser_text {
    () => {
        r####"  let parse_out_word ow =
    let cands = find_norm_real_eqs asl (fun th -> contains_val_word th ow) in
    let parsed = List.map (fun (_,th) ->
      (try let thn = norm_eq th in Some (parse_out_raw thn ow)
       with _ -> None)) cands in
    List.filter_map (fun x -> x) parsed in
  let out_raw0 = parse_out_word (List.nth out_words 0) in
  let limb0_cands = List.filter (fun (_,_,_,bits,consts,_) ->
      List.length bits = 1 && consts = []) out_raw0 in
  if List.length limb0_cands <> 1 then failwith "out_limb0_ambig";
  let (_,_,_,bits0,_,th0) = hd limb0_cands in
  let (c0, bvar, _) = hd bits0 in
  let bval = bitval_real bvar in
"####
    };
}
pub const MASK_OUT_WORD_PARSER: &str = mask_out_word_parser_text!();

/// `output_limb_mask_and_carry_facts` — WeightedCarryChain primitive.
macro_rules! mask_out_limb_facts_text {
    () => {
        r####"  let out_infos = List.mapi (fun i ow ->
      if i = 0 then
        let (uword, co, cvar, bits, consts, th) = hd limb0_cands in
        (ow, List.nth weights i, uword, co, cvar, Some c0, None, th)
      else
        let cands = parse_out_word ow in
        let good = List.filter (fun (uword,co,cvar,bits,consts,th) ->
          consts = [] &&
          let bbits = List.filter (fun (_,v,_) -> aconv v bvar) bits in
          let obits = List.filter (fun (_,v,_) -> not (aconv v bvar)) bits in
          List.length bbits <= 1 && List.length obits <= 1 &&
          (match obits with
           | [] -> true
           | [(c,v,_)] -> aconv (reduce_ground c) one_real
           | _ -> false)) cands in
        if List.length good <> 1 then failwith "out_limb_ambig";
        let (uword, co, cvar, bits, _, th) = hd good in
        let bbits = List.filter (fun (_,v,_) -> aconv v bvar) bits in
        let obits = List.filter (fun (_,v,_) -> not (aconv v bvar)) bits in
        let mask = match bbits with
          | [] -> None
          | [(coef,_,_)] -> Some coef
          | _ -> failwith "mask_count" in
        let prev = match obits with
          | [] -> None
          | [(c,v,tm)] -> Some (v, tm)
          | _ -> failwith "prev_count" in
        (ow, List.nth weights i, uword, co, cvar, mask, prev, th)
    ) out_words in
"####
    };
}
pub const MASK_OUT_LIMB_FACTS: &str = mask_out_limb_facts_text!();

/// `add_word_equation_parser` — WeightedCarryChain primitive.
macro_rules! mask_add_word_parser_text {
    () => {
        r####"  let parse_add_word uword =
    let cands = find_norm_real_eqs asl (fun th -> contains_val_word th uword) in
    let parsed = List.map (fun (_,th) ->
      (try let thn = norm_eq th in Some (parse_add_raw thn uword)
       with _ -> None)) cands in
    List.filter_map (fun x -> x) parsed in
"####
    };
}
pub const MASK_ADD_WORD_PARSER: &str = mask_add_word_parser_text!();

/// `carry_chain_reconstruction` — WeightedCarryChain primitive.
macro_rules! mask_carry_add_chain_text {
    () => {
        r####"  let add_chain = ref [] in
  let expected = ref bvar in
  let ok = ref true in
  for i = nlimb - 1 downto 0 do
    let ow = List.nth out_words i in
    let uword = let (_,_,uw,_,_,_,_,_) = List.nth out_infos i in uw in
    let cands = parse_add_word uword in
    let good = List.filter (fun (u_word,result_w,co,cvar,prev,consts,th) ->
      aconv u_word uword && aconv cvar !expected) cands in
    if List.length good <> 1 then begin
      ok := false
    end else begin
      let (_,result_w,co,cvar,prev,consts,th) = hd good in
      add_chain := (i, result_w, co, cvar, prev, consts, th) :: !add_chain;
      (match prev with Some (pv,_) -> expected := pv | None -> ())
    end
  done;
  if not !ok then failwith "add_chain";
  let add_list = !add_chain in
  if List.length add_list <> nlimb then failwith "add_len";
"####
    };
}
pub const MASK_CARRY_ADD_CHAIN: &str = mask_carry_add_chain_text!();

/// `pre_correction_expression_e1` — WeightedCarryChain primitive.
macro_rules! mask_carry_u_expression_text {
    () => {
        r####"  (* Build E1/E2 terms *)
  let lterm_arr = Array.of_list lterms in
  let out_arr = Array.of_list out_infos in
  let add_arr = Array.of_list add_list in
  let u_exprs = Array.init nlimb (fun i ->
    let (ow,wt,uw,_,_,_,_,_) = out_arr.(i) in
    repl_val lterm_arr.(i) ow uw) in
  let u_expr = mk_rsum (Array.to_list u_exprs) in
  let c_coeffs = Array.init nlimb (fun i ->
    let (_,wt,_,_,_,mask,_,_) = out_arr.(i) in
    match mask with None -> zero_real | Some co -> gmul wt co) in
  let c_term = Array.fold_left gadd zero_real c_coeffs in
  let (_,wt_last,_,co_last,cvar_last,_,_,_) = out_arr.(nlimb-1) in
  let pow2_out = gmul wt_last co_last in
  let c_last_val = bitval_real cvar_last in
  let e1_lhs = mk_binop rop_add goal_lhs (mk_binop rop_mul pow2_out c_last_val) in
  let e1_rhs = mk_binop rop_add u_expr (mk_binop rop_mul c_term bval) in
  let e1_tm = mk_eq(e1_lhs, e1_rhs) in
  let e1_eq_ths = List.map (fun i ->
    let (_,_,_,_,_,_,_,th) = out_arr.(i) in th) (List.init nlimb (fun i -> i)) in
  let derive_eq eq_ths target =
    let conjs = end_itlist (fun a b -> CONJ a b) eq_ths in
    let imp_tm = mk_imp(concl conjs, target) in
    let imp_th = prove(imp_tm, fun gg ->
      DISCH_THEN(fun th ->
        EVERY (List.map MP_TAC (CONJUNCTS th)) THEN
        REAL_ARITH_TAC) gg) in
    MP imp_th conjs in
"####
    };
}
pub const MASK_CARRY_U_EXPRESSION: &str = mask_carry_u_expression_text!();

/// `post_correction_expression_e2` — WeightedCarryChain primitive.
macro_rules! mask_carry_e2_expression_text {
    () => {
        r####"  let e1_th = derive_eq e1_eq_ths e1_tm in
  let w_expr = mk_rsum (Array.to_list (Array.init nlimb (fun i ->
    let (ow,_,_,_,_,_,_,_) = out_arr.(i) in
    let (_,result_w,_,_,_,_,_) = add_arr.(i) in
    repl_val lterm_arr.(i) ow result_w))) in
  let madd = Array.fold_left gadd zero_real (Array.init nlimb (fun i ->
    let (_,wt,_,_,_,_,_,_) = out_arr.(i) in
    let (_,_,_,_,_,consts,_) = add_arr.(i) in
    gmul wt (mk_rsum consts))) in
  let (_,wt_last_a,_,_,_,_,_,_) = out_arr.(nlimb-1) in
  let (_,_,co_last_a,_,_,_,_) = add_arr.(nlimb-1) in
  let pow2_add = gmul wt_last_a co_last_a in
  let e2_lhs = mk_binop rop_add w_expr (mk_binop rop_mul pow2_add bval) in
  let e2_rhs = mk_binop rop_add u_expr madd in
  let e2_tm = mk_eq(e2_lhs, e2_rhs) in
  let e2_eq_ths = List.map (fun i ->
    let (_,_,_,_,_,_,th) = add_arr.(i) in th) (List.init nlimb (fun i -> i)) in
  if not (aconv madd c_term) then
    failwith ("Madd_ne_C: " ^ string_of_term madd ^ " vs " ^ string_of_term c_term);
  if not (aconv pow2_out pow2_add) then failwith "pow2_mismatch";
  let pow2_expected = reduce_ground (mk_comb(mk_comb(`(pow):real->num->real`, `&2:real`), mk_small_numeral @F@)) in
  if not (aconv pow2_out pow2_expected) then
    failwith ("pow2_bad: " ^ string_of_term pow2_out ^ " vs " ^ string_of_term pow2_expected);
  let e2_th = derive_eq e2_eq_ths e2_tm in
"####
    };
}
pub const MASK_CARRY_E2_EXPRESSION: &str = mask_carry_e2_expression_text!();

/// `correction_ground_relations` — CorrectionBound primitive.
macro_rules! mask_correction_relations_text {
    () => {
        r####"  (* ground relations *)
  let p_num = rand p_real in
  if not (is_comb p_real && is_named "real_of_num" p_real) then failwith "p_real_not_num";
  if not (is_comb c_term && is_named "real_of_num" c_term) then failwith "C_not_num";
  let c_plus_p = prove(mk_eq(mk_binop rop_add c_term p_real, pow2_out),
    REWRITE_TAC[REAL_OF_NUM_CLAUSES] THEN
    REWRITE_TAC[@M@] THEN CONV_TAC NUM_REDUCE_CONV) in
  let c_lt_p = prove(mk_binop rop_lt c_term p_real,
    REWRITE_TAC[REAL_OF_NUM_CLAUSES] THEN
    REWRITE_TAC[@M@] THEN CONV_TAC NUM_REDUCE_CONV) in
  let c_nonneg = prove(mk_binop rop_le zero_real c_term,
    REWRITE_TAC[REAL_OF_NUM_CLAUSES] THEN CONV_TAC NUM_REDUCE_CONV) in
  let mk_bound_lt expr =
    prove(mk_binop rop_lt expr pow2_out, BOUNDER_TAC[]) in
  let mk_bound_nonneg expr =
    prove(mk_binop rop_le zero_real expr, BOUNDER_TAC[]) in
  let t_lt = mk_bound_lt goal_lhs in
  let u_lt = mk_bound_lt u_expr in
  let w_lt = mk_bound_lt w_expr in
  let w_nonneg = mk_bound_nonneg w_expr in
"####
    };
}
pub const MASK_CORRECTION_RELATIONS: &str = mask_correction_relations_text!();

/// `correction_upper_bound_lemma` — CorrectionBound primitive.
macro_rules! mask_correction_arith_lemma_text {
    () => {
        r####"  let arith_lemma = prove(
    `!T U W C P2 P:real. !(bb:bool) (cc:bool).
       T + P2 * &(bitval cc) = U + C * &(bitval bb)
       ==> W + P2 * &(bitval bb) = U + C
       ==> C + P = P2 ==> C < P ==> &0 <= C
       ==> T < P2 ==> U < P2 ==> W < P2 ==> &0 <= W
       ==> T < P`,
    REPEAT GEN_TAC THEN BOOL_CASES_TAC `bb:bool` THEN
    BOOL_CASES_TAC `cc:bool` THEN
    ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN REPEAT STRIP_TAC THEN
    ASM_REAL_ARITH_TAC) in
"####
    };
}
pub const MASK_CORRECTION_ARITH_LEMMA: &str = mask_correction_arith_lemma_text!();

/// `correction_upper_bound_application` — CorrectionBound primitive.
macro_rules! mask_correction_arith_app_text {
    () => {
        r####"  let inst = ISPECL [goal_lhs; u_expr; w_expr; c_term; pow2_out; p_real;
                     bvar; cvar_last] arith_lemma in
  let th = MP inst e1_th in
  let th = MP th e2_th in
  let th = MP th c_plus_p in
  let th = MP th c_lt_p in
  let th = MP th c_nonneg in
  let th = MP th t_lt in
  let th = MP th u_lt in
  let th = MP th w_lt in
  let th = MP th w_nonneg in
  let t_nonneg = prove(mk_binop rop_le zero_real goal_lhs, BOUNDER_TAC[]) in
"####
    };
}
pub const MASK_CORRECTION_ARITH_APP: &str = mask_correction_arith_app_text!();

/// `correction_bit_equality_lemma` — CorrectionBound primitive.
macro_rules! mask_correction_bit_lemma_text {
    () => {
        r####"  let bit_eq_lemma = prove(
    `!T U W C P2 P:real. !(bb:bool) (cc:bool).
       T + P2 * &(bitval cc) = U + C * &(bitval bb)
       ==> W + P2 * &(bitval bb) = U + C
       ==> C + P = P2 ==> C < P ==> &0 <= C
       ==> T < P2 ==> U < P2 ==> W < P2 ==> &0 <= W ==> &0 <= T
       ==> &(bitval cc) = &(bitval bb)`,
    REPEAT GEN_TAC THEN BOOL_CASES_TAC `bb:bool` THEN
    BOOL_CASES_TAC `cc:bool` THEN
    ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN REPEAT STRIP_TAC THEN
    ASM_REAL_ARITH_TAC) in
"####
    };
}
pub const MASK_CORRECTION_BIT_LEMMA: &str = mask_correction_bit_lemma_text!();

/// `correction_bit_equality_application` — CorrectionBound primitive.
macro_rules! mask_correction_bit_app_text {
    () => {
        r####"  let binst = ISPECL [goal_lhs; u_expr; w_expr; c_term; pow2_out; p_real;
                      bvar; cvar_last] bit_eq_lemma in
  let bth = MP binst e1_th in
  let bth = MP bth e2_th in
  let bth = MP bth c_plus_p in
  let bth = MP bth c_lt_p in
  let bth = MP bth c_nonneg in
  let bth = MP bth t_lt in
  let bth = MP bth u_lt in
  let bth = MP bth w_lt in
  let bth = MP bth w_nonneg in
  let bth = MP bth t_nonneg in
"####
    };
}
pub const MASK_CORRECTION_BIT_APP: &str = mask_correction_bit_app_text!();

/// `correction_absorbs_bit_lemma` — CorrectionBound primitive.
macro_rules! mask_correction_tadd_lemma_text {
    () => {
        r####"  let tadd_lemma = prove(
    `!(tt:real) (uu:real) (pp:real) (p22:real) (cc:real). !(bb:bool).
       tt + p22 * &(bitval bb) = uu + cc * &(bitval bb)
       ==> cc + pp = p22
       ==> tt + pp * &(bitval bb) = uu`,
    REPEAT GEN_TAC THEN BOOL_CASES_TAC `bb:bool` THEN
    ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN STRIP_TAC THEN
    ASM_REAL_ARITH_TAC) in
"####
    };
}
pub const MASK_CORRECTION_TADD_LEMMA: &str = mask_correction_tadd_lemma_text!();

/// `correction_absorbs_bit_application` — CorrectionBound primitive.
macro_rules! mask_correction_tadd_app_text {
    () => {
        r####"  let e1_bc = REWRITE_RULE[bth] e1_th in
  let tadd_inst = ISPECL [goal_lhs; u_expr; p_real; pow2_out; c_term; bvar]
    tadd_lemma in
  let tadd = MP tadd_inst e1_bc in
  let tadd = MP tadd c_plus_p in
  let p_num_real = reduce_ground (mk_binop rop_sub pow2_out c_term) in
  let p_eq_pnum = prove(mk_eq(p_real, p_num_real),
    REWRITE_TAC[REAL_OF_NUM_CLAUSES] THEN
    REWRITE_TAC[@M@] THEN CONV_TAC NUM_REDUCE_CONV) in
  let tadd_th = REWRITE_RULE[p_eq_pnum] tadd in
  let p_nonzero = prove(mk_neg(mk_eq(p_num_real, zero_real)),
    REWRITE_TAC[REAL_OF_NUM_CLAUSES] THEN CONV_TAC NUM_REDUCE_CONV) in
  chain_state := Some (goal_lhs, u_expr, bvar, p_num_real, p_nonzero, tadd_th);
  ACCEPT_TAC th g in
"####
    };
}
pub const MASK_CORRECTION_TADD_APP: &str = mask_correction_tadd_app_text!();

/// `carry_chain_state_lookup` — CongruenceClosure primitive.
macro_rules! mask_cong_chain_lookup_text {
    () => {
        r####"let cong_tac g =
  let (t_goal, u_expr, bvar, p_num_real, p_nonzero, tadd_th) =
    match !chain_state with
    | Some x -> x
    | None -> failwith "no_chain_state" in
"####
    };
}
pub const MASK_CONG_CHAIN_LOOKUP: &str = mask_cong_chain_lookup_text!();

/// `drop_correction_bit_congruence_lemma` — CongruenceClosure primitive.
macro_rules! congruence_drop_lemma_text {
    () => {
        r####"  let drop_cong_lemma = prove(
    `!(tv:real) (uv:real) (av:real) (pv:real) (p2v:real). !(bb:bool).
       integer(p2v) ==> ~(pv = &0)
       ==> tv + pv * &(bitval bb) = uv
       ==> (integer((p2v * tv - av) / pv) <=> integer((p2v * uv - av) / pv))`,
    REPEAT GEN_TAC THEN REPEAT STRIP_TAC THEN
    SUBGOAL_THEN `(p2v * uv - av) / pv =
                  (p2v * tv - av) / pv + p2v * &(bitval bb)`
      (fun th -> REWRITE_TAC[th]) THENL
    [ UNDISCH_TAC `~(pv:real = &0)` THEN
      UNDISCH_TAC `tv + pv * &(bitval bb) = uv` THEN
      CONV_TAC REAL_FIELD;
      SUBGOAL_THEN `integer(p2v * &(bitval bb))` ASSUME_TAC THENL
      [ MATCH_MP_TAC INTEGER_MUL THEN CONJ_TAC THENL
        [ FIRST_ASSUM ACCEPT_TAC;
          MATCH_ACCEPT_TAC (SPEC `bitval(bb:bool)` (CONJUNCT1 INTEGER_CLOSED)) ];
        ASM_SIMP_TAC[INTEGER_ADD_EQ] ] ]) in
"####
    };
}
pub const CONGRUENCE_DROP_LEMMA: &str = congruence_drop_lemma_text!();

/// `quotient_integer_goal_swap` — CongruenceClosure primitive.
macro_rules! mask_cong_goal_swap_text {
    () => {
        r####"  let all_conds = uniq (cond_atoms (snd g)) in
  let swap_to_u gg2 =
    let (asl2,w2) = gg2 in
    match w2 with
    | Comb(Const("integer",_), arg) ->
        let (numer, denom) = dest_binop rop_div arg in
        let (p2t, a_term) = dest_binop rop_sub numer in
        let (p2_term, t_term) = dest_binop rop_mul p2t in
        if not (aconv t_term t_goal) then failwith "cong_t_mismatch";
        if not (aconv denom p_num_real) then failwith "cong_p_mismatch";
        let p2_int = prove(mk_comb(`integer:real->bool`, p2_term),
          REWRITE_TAC[REAL_OF_NUM_CLAUSES] THEN
          REWRITE_TAC[INTEGER_CLOSED]) in
        let inst = ISPECL [t_term; u_expr; a_term; denom; p2_term; bvar]
          drop_cong_lemma in
        let iff = MP inst p2_int in
        let iff = MP iff p_nonzero in
        let iff = MP iff tadd_th in
        (REWRITE_TAC[iff] THEN
         ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE) THEN
         DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN
         REAL_INTEGER_TAC) gg2
    | _ -> failwith "cong_goal_shape" in
"####
    };
}
pub const MASK_CONG_GOAL_SWAP: &str = mask_cong_goal_swap_text!();

/// `mask_congruence_rewrite` — CongruenceClosure primitive.
macro_rules! mask_cong_after_rw_text {
    () => {
        r####"  let after_rw gg =
    (EXPAND_TAC "@A@" THEN
     REWRITE_TAC[REAL_CONGRUENCE; GSYM REAL_OF_NUM_CLAUSES; @M@] THEN
     CONV_TAC(ONCE_DEPTH_CONV REAL_RAT_EQ_CONV) THEN REWRITE_TAC[] THEN
     CONV_TAC NUM_REDUCE_CONV THEN ASM_REWRITE_TAC[] THEN
     swap_to_u) gg in
"####
    };
}
pub const MASK_CONG_AFTER_RW: &str = mask_cong_after_rw_text!();

/// `mask_congruence_case_split` — CongruenceClosure primitive.
macro_rules! mask_cong_case_split_text {
    () => {
        r####"  let rec split cs =
    match cs with
    | [] -> after_rw
    | c::rest -> ASM_CASES_TAC c THEN split rest in
  split all_conds g in
"####
    };
}
pub const MASK_CONG_CASE_SPLIT: &str = mask_cong_case_split_text!();

/// `mask_tactic_dispatch` — CongruenceClosure primitive.
macro_rules! mask_body_dispatch_text {
    () => {
        r####"let body =
  MATCH_MP_TAC(TAUT `(((@B@) ==> (@Q@)) /\ (@B@)) ==> (@Q@)`) THEN
  CONJ_TAC THENL
"####
    };
}
pub const MASK_BODY_DISPATCH: &str = mask_body_dispatch_text!();

/// `mod_unique_inverse_closure_mask` — CongruenceClosure primitive.
macro_rules! mod_unique_inverse_mask_text {
    () => {
        r####"  [ STRIP_TAC THEN CONV_TAC SYM_CONV THEN REWRITE_TAC[MOD_UNIQUE] THEN
    CONJ_TAC THENL
    [ ASM_REWRITE_TAC[];
      FIRST_X_ASSUM(MATCH_MP_TAC o MATCH_MP(NUMBER_RULE
       `(e * t == a) (mod p)
        ==> (e * i == 1) (mod p) ==> (i * a == t) (mod p)`)) THEN
      REWRITE_TAC[INVERSE_MOD_RMUL_EQ; COPRIME_REXP; COPRIME_2] THEN
      REWRITE_TAC[@M@] THEN CONV_TAC NUM_REDUCE_CONV];
    ALL_TAC ] THEN
"####
    };
}
pub const MOD_UNIQUE_INVERSE_MASK: &str = mod_unique_inverse_mask_text!();

/// `mask_final_bound_and_congruence` — CongruenceClosure primitive.
macro_rules! mask_final_bound_and_cong_text {
    () => {
        r####"  CONJ_TAC THENL
  [ REWRITE_TAC[REAL_CONGRUENCE; GSYM REAL_OF_NUM_CLAUSES] THEN lt_tac;
    cong_tac ] in
"####
    };
}
pub const MASK_FINAL_BOUND_AND_CONG: &str = mask_final_bound_and_cong_text!();

/// `mask_body_application` — TacticGlue primitive.
macro_rules! mask_body_apply_text {
    () => {
        r####"body"####
    };
}
pub const MASK_BODY_APPLY: &str = mask_body_apply_text!();

/// `tactic_paren_close_mask` — TacticGlue primitive.
macro_rules! tactic_paren_close_mask_text {
    () => {
        r####")
"####
    };
}
pub const TACTIC_PAREN_CLOSE_MASK: &str = tactic_paren_close_mask_text!();

/// `word_value_upper_bound` — CorrectionBound primitive.
macro_rules! vub_gen_text {
    () => {
        r####"let vub_gen = prove
 (`&(val(a:N word)):real <= &2 pow dimindex(:N) - &1`,
  REWRITE_TAC[REAL_LE_SUB_LADD; REAL_OF_NUM_CLAUSES] THEN
  REWRITE_TAC[ARITH_RULE `a + 1 <= b <=> a < b`; VAL_BOUND]) in
"####
    };
}
pub const VUB_GEN: &str = vub_gen_text!();

/// `bitval_upper_bound` — CorrectionBound primitive.
macro_rules! bub_text {
    () => {
        r####"let bub = prove(`!b. &(bitval b):real <= &1`,
  REWRITE_TAC[REAL_OF_NUM_LE; BITVAL_BOUND]) in
"####
    };
}
pub const BUB: &str = bub_text!();

/// `word_value_bound_instantiation` — CorrectionBound primitive.
macro_rules! mk_vub_text {
    () => {
        r####"let mk_vub a =
  let th = ISPEC a (GEN_ALL vub_gen) in
  CONV_RULE (RAND_CONV
    (LAND_CONV (RAND_CONV (!word_SIZE_CONV) THENC REAL_RAT_POW_CONV) THENC
     REAL_RAT_SUB_CONV)) th in
"####
    };
}
pub const MK_VUB: &str = mk_vub_text!();

/// `real_equality_theorem_predicate_bare` — TermInspection primitive.
macro_rules! real_eq_th_bare_text {
    () => {
        r####"let is_real_eq_th th =
  try is_eq (concl th) && type_of (lhand (concl th)) = `:real`
  with _ -> false in
"####
    };
}
pub const REAL_EQ_TH_BARE: &str = real_eq_th_bare_text!();

/// `conditional_value_and_bit_bounds` — ConditionalSelection primitive.
macro_rules! conditional_bounds_for_text {
    () => {
        r####"let bounds_for w sel =
  let thms = flatmap (fun (_,th) -> [concl th]) sel in
  let vterms = uniq (val_atoms w @ flatmap val_atoms thms) in
  let bterms = uniq (bitval_apps w @ flatmap bitval_apps thms) in
  List.map (fun t -> CONJ (SPEC t REAL_POS) (mk_vub (rand t))) vterms @
  List.map (fun t -> CONJ (SPEC t REAL_POS) (SPEC (rand t) bub)) bterms in
"####
    };
}
pub const CONDITIONAL_BOUNDS_FOR: &str = conditional_bounds_for_text!();

/// `conditional_bound_goal_setup` — ConditionalSelection primitive.
macro_rules! conditional_lt_setup_text {
    () => {
        r####"let lt_tac g =
  let (asl,w) = g in
  let s_vals = uniq (val_atoms w) in
  let sel = select_for s_vals asl in
  let bounds = bounds_for w sel in
  let all_ths = List.map snd sel @ bounds in
  let conds = uniq (cond_atoms w) in
"####
    };
}
pub const CONDITIONAL_LT_SETUP: &str = conditional_lt_setup_text!();

/// `conditional_bound_finish` — ConditionalSelection primitive.
macro_rules! conditional_lt_finish_text {
    () => {
        r####"  let finish g =
    let (asl2,_) = g in
    let case_eqs = case_eqs_for conds asl2 in
    let mps = List.map (fun th -> MP_TAC th) all_ths in
    EVERY (mps @ [
      REWRITE_TAC (case_eqs @ [COND_CLAUSES; BITVAL_CLAUSES]);
      REWRITE_TAC [mask_val; VAL_WORD_BITVAL];
      REWRITE_TAC [VAL_WORD; DIMINDEX_64; REAL_OF_NUM_POW];
      CONV_TAC NUM_REDUCE_CONV;
      REAL_ARITH_TAC ]) g in
"####
    };
}
pub const CONDITIONAL_LT_FINISH: &str = conditional_lt_finish_text!();

/// `conditional_bound_case_split` — ConditionalSelection primitive.
macro_rules! conditional_lt_case_split_text {
    () => {
        r####"  let rec split_all cs =
    match cs with
    | [] -> finish
    | c::rest -> ASM_CASES_TAC c THEN split_all rest in
  (split_all conds) g in
"####
    };
}
pub const CONDITIONAL_LT_CASE_SPLIT: &str = conditional_lt_case_split_text!();

/// `conditional_congruence_setup` — CongruenceClosure primitive.
macro_rules! conditional_cong_setup_text {
    () => {
        r####"let cong_tac g =
  let all_conds = uniq (cond_atoms (snd g)) in
  let after_rw gg =
    let (asl2,w) = gg in
    let ceqs = case_eqs_for all_conds asl2 in
    let s_vals = uniq (val_atoms w) in
    let sel = select_for s_vals asl2 in
    let low_rws =
      List.fold_right (fun (_,th) acc ->
        let th' = REWRITE_RULE (ceqs @ [BITVAL_CLAUSES; mask_val;
                   VAL_WORD_BITVAL; VAL_WORD; DIMINDEX_64]) th in
        let rw = MATCH_MP low_rule th' in
        rw :: acc) sel [] in
"####
    };
}
pub const CONDITIONAL_CONG_SETUP: &str = conditional_cong_setup_text!();

/// `conditional_congruence_rewrite` — CongruenceClosure primitive.
macro_rules! conditional_cong_after_rw_text {
    () => {
        r####"    (EXPAND_TAC "@A@" THEN
     REWRITE_TAC[REAL_CONGRUENCE; GSYM REAL_OF_NUM_CLAUSES; @M@] THEN
     CONV_TAC(ONCE_DEPTH_CONV REAL_RAT_EQ_CONV) THEN REWRITE_TAC[] THEN
     ONCE_REWRITE_TAC[REAL_ARITH `a:real <= b + c <=> a - c <= b`] THEN
     CONV_TAC NUM_REDUCE_CONV THEN
     REWRITE_TAC low_rws THEN
     REWRITE_TAC[mask_val; VAL_WORD_BITVAL] THEN
     REWRITE_TAC[VAL_WORD; DIMINDEX_64; REAL_OF_NUM_POW] THEN
     CONV_TAC NUM_REDUCE_CONV THEN
     ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE) THEN
     DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN
     REAL_INTEGER_TAC) gg in
"####
    };
}
pub const CONDITIONAL_CONG_AFTER_RW: &str = conditional_cong_after_rw_text!();

/// `conditional_congruence_case_split` — CongruenceClosure primitive.
macro_rules! conditional_cong_case_split_text {
    () => {
        r####"  let rec split cs =
    match cs with
    | [] -> (fun gg ->
        let (asl2,_) = gg in
        let ceqs = case_eqs_for all_conds asl2 in
        (REWRITE_TAC (ceqs @ [COND_CLAUSES; BITVAL_CLAUSES;
           mask_val; VAL_WORD_BITVAL; VAL_WORD; DIMINDEX_64]) THEN after_rw) gg)
    | c::rest -> ASM_CASES_TAC c THEN split rest in
  split all_conds g in
"####
    };
}
pub const CONDITIONAL_CONG_CASE_SPLIT: &str = conditional_cong_case_split_text!();

/// `conditional_tactic_dispatch` — CongruenceClosure primitive.
macro_rules! conditional_body_dispatch_text {
    () => {
        r####"MATCH_MP_TAC(TAUT `(((t < @M@ /\ (2 EXP @F@ * t == @A@) (mod @M@)) ==> (t = (inverse_mod @M@ (2 EXP @F@) * @A@) MOD @M@)) /\ (t < @M@ /\ (2 EXP @F@ * t == @A@) (mod @M@))) ==> (t = (inverse_mod @M@ (2 EXP @F@) * @A@) MOD @M@)`) THEN
CONJ_TAC THENL
"####
    };
}
pub const CONDITIONAL_BODY_DISPATCH: &str = conditional_body_dispatch_text!();

/// `mod_unique_inverse_closure_conditional` — CongruenceClosure primitive.
macro_rules! mod_unique_inverse_conditional_text {
    () => {
        r####"[ STRIP_TAC THEN CONV_TAC SYM_CONV THEN REWRITE_TAC[MOD_UNIQUE] THEN
  CONJ_TAC THENL
   [ASM_REWRITE_TAC[];
    FIRST_X_ASSUM(MATCH_MP_TAC o MATCH_MP(NUMBER_RULE
     `(e * t == a) (mod p)
      ==> (e * i == 1) (mod p) ==> (i * a == t) (mod p)`)) THEN
    REWRITE_TAC[INVERSE_MOD_RMUL_EQ; COPRIME_REXP; COPRIME_2] THEN
    REWRITE_TAC[@M@] THEN CONV_TAC NUM_REDUCE_CONV];
  ALL_TAC ] THEN
"####
    };
}
pub const MOD_UNIQUE_INVERSE_CONDITIONAL: &str = mod_unique_inverse_conditional_text!();

/// `conditional_final_bound_and_congruence` — CongruenceClosure primitive.
macro_rules! conditional_final_bound_and_cong_text {
    () => {
        r####"CONJ_TAC THENL
[ REWRITE_TAC[REAL_CONGRUENCE; GSYM REAL_OF_NUM_CLAUSES; @M@] THEN
  lt_tac;
  cong_tac ]"####
    };
}
pub const CONDITIONAL_FINAL_BOUND_AND_CONG: &str = conditional_final_bound_and_cong_text!();

/// `tactic_paren_close_conditional` — TacticGlue primitive.
macro_rules! tactic_paren_close_conditional_text {
    () => {
        r####")"####
    };
}
pub const TACTIC_PAREN_CLOSE_CONDITIONAL: &str = tactic_paren_close_conditional_text!();

/// The exact `MONT_UNGUARDED_MASK_TACTIC` template with decoded placeholders intact.
// TEMPLATE_PROVENANCE id=src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_MASK_TACTIC commit=9241fb96483aff99da95ffb7f768991c7efb1937 exposure=post-lock-no-human-proof-recorded proof_local_helpers=none source=research/receipts/xcii681-x86-deamont-dis-ch-tac.md
pub const MONT_UNGUARDED_MASK_TACTIC: &str = concat!(
    tactic_paren_open_text!(),
    mask_word_identity_text!(),
    real_term_constants_text!(),
    name_predicates_text!(),
    valword_conversion_text!(),
    ground_conversion_text!(),
    base_conversion_text!(),
    norm_conversion_text!(),
    reduce_ground_text!(),
    ground_binops_text!(),
    norm_eq_text!(),
    split_add_text!(),
    mk_rsum_text!(),
    contains_tm_text!(),
    contains_val_word_text!(),
    real_eq_th_parenthesised_text!(),
    bitval_var_of_real_text!(),
    val_word_exact_text!(),
    parse_bitval_term_text!(),
    val_atoms_text!(),
    uniq_text!(),
    lterm_val_word_text!(),
    repl_val_text!(),
    lterm_weight_text!(),
    bitval_real_text!(),
    parse_out_raw_text!(),
    parse_add_raw_text!(),
    low_rule_text!(),
    bitval_apps_text!(),
    cond_atoms_text!(),
    flat_map_text!(),
    case_eqs_for_text!(),
    select_for_text!(),
    find_norm_real_eqs_text!(),
    chain_state_text!(),
    mask_lt_goal_limbs_text!(),
    mask_out_word_parser_text!(),
    mask_out_limb_facts_text!(),
    mask_add_word_parser_text!(),
    mask_carry_add_chain_text!(),
    mask_carry_u_expression_text!(),
    mask_carry_e2_expression_text!(),
    mask_correction_relations_text!(),
    mask_correction_arith_lemma_text!(),
    mask_correction_arith_app_text!(),
    mask_correction_bit_lemma_text!(),
    mask_correction_bit_app_text!(),
    mask_correction_tadd_lemma_text!(),
    mask_correction_tadd_app_text!(),
    mask_cong_chain_lookup_text!(),
    congruence_drop_lemma_text!(),
    mask_cong_goal_swap_text!(),
    mask_cong_after_rw_text!(),
    mask_cong_case_split_text!(),
    mask_body_dispatch_text!(),
    mod_unique_inverse_mask_text!(),
    mask_final_bound_and_cong_text!(),
    mask_body_apply_text!(),
    tactic_paren_close_mask_text!(),
);

/// The exact `MONT_UNGUARDED_CONDITIONAL_TACTIC` template with decoded placeholders intact.
// TEMPLATE_PROVENANCE id=src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_CONDITIONAL_TACTIC commit=9241fb96483aff99da95ffb7f768991c7efb1937 exposure=post-lock-no-human-proof-recorded proof_local_helpers=none source=research/receipts/xcii681-x86-deamont-dis-ch-tac.md
pub const MONT_UNGUARDED_CONDITIONAL_TACTIC: &str = concat!(
    tactic_paren_open_text!(),
    mask_word_identity_text!(),
    vub_gen_text!(),
    bub_text!(),
    mk_vub_text!(),
    low_rule_text!(),
    name_predicates_text!(),
    val_atoms_text!(),
    cond_atoms_text!(),
    bitval_apps_text!(),
    uniq_text!(),
    flat_map_text!(),
    real_eq_th_bare_text!(),
    select_for_text!(),
    case_eqs_for_text!(),
    conditional_bounds_for_text!(),
    conditional_lt_setup_text!(),
    conditional_lt_finish_text!(),
    conditional_lt_case_split_text!(),
    conditional_cong_setup_text!(),
    conditional_cong_after_rw_text!(),
    conditional_cong_case_split_text!(),
    conditional_body_dispatch_text!(),
    mod_unique_inverse_conditional_text!(),
    conditional_final_bound_and_cong_text!(),
    tactic_paren_close_conditional_text!(),
);

impl MontUnguardedPrimitive {
    /// The full primitive vocabulary in stable mask-then-conditional order.
    pub const ALL: &'static [MontUnguardedPrimitive] = &[
        MontUnguardedPrimitive::TacticParenOpen,
        MontUnguardedPrimitive::MaskWordIdentity,
        MontUnguardedPrimitive::RealTermConstants,
        MontUnguardedPrimitive::NamePredicates,
        MontUnguardedPrimitive::ValwordConversion,
        MontUnguardedPrimitive::GroundConversion,
        MontUnguardedPrimitive::BaseConversion,
        MontUnguardedPrimitive::NormConversion,
        MontUnguardedPrimitive::ReduceGround,
        MontUnguardedPrimitive::GroundBinops,
        MontUnguardedPrimitive::NormEq,
        MontUnguardedPrimitive::SplitAdd,
        MontUnguardedPrimitive::MkRsum,
        MontUnguardedPrimitive::ContainsTm,
        MontUnguardedPrimitive::ContainsValWord,
        MontUnguardedPrimitive::RealEqThParenthesised,
        MontUnguardedPrimitive::BitvalVarOfReal,
        MontUnguardedPrimitive::ValWordExact,
        MontUnguardedPrimitive::ParseBitvalTerm,
        MontUnguardedPrimitive::ValAtoms,
        MontUnguardedPrimitive::Uniq,
        MontUnguardedPrimitive::LtermValWord,
        MontUnguardedPrimitive::ReplVal,
        MontUnguardedPrimitive::LtermWeight,
        MontUnguardedPrimitive::BitvalReal,
        MontUnguardedPrimitive::ParseOutRaw,
        MontUnguardedPrimitive::ParseAddRaw,
        MontUnguardedPrimitive::LowRule,
        MontUnguardedPrimitive::BitvalApps,
        MontUnguardedPrimitive::CondAtoms,
        MontUnguardedPrimitive::FlatMap,
        MontUnguardedPrimitive::CaseEqsFor,
        MontUnguardedPrimitive::SelectFor,
        MontUnguardedPrimitive::FindNormRealEqs,
        MontUnguardedPrimitive::ChainState,
        MontUnguardedPrimitive::MaskLtGoalLimbs,
        MontUnguardedPrimitive::MaskOutWordParser,
        MontUnguardedPrimitive::MaskOutLimbFacts,
        MontUnguardedPrimitive::MaskAddWordParser,
        MontUnguardedPrimitive::MaskCarryAddChain,
        MontUnguardedPrimitive::MaskCarryUExpression,
        MontUnguardedPrimitive::MaskCarryE2Expression,
        MontUnguardedPrimitive::MaskCorrectionRelations,
        MontUnguardedPrimitive::MaskCorrectionArithLemma,
        MontUnguardedPrimitive::MaskCorrectionArithApp,
        MontUnguardedPrimitive::MaskCorrectionBitLemma,
        MontUnguardedPrimitive::MaskCorrectionBitApp,
        MontUnguardedPrimitive::MaskCorrectionTaddLemma,
        MontUnguardedPrimitive::MaskCorrectionTaddApp,
        MontUnguardedPrimitive::MaskCongChainLookup,
        MontUnguardedPrimitive::CongruenceDropLemma,
        MontUnguardedPrimitive::MaskCongGoalSwap,
        MontUnguardedPrimitive::MaskCongAfterRw,
        MontUnguardedPrimitive::MaskCongCaseSplit,
        MontUnguardedPrimitive::MaskBodyDispatch,
        MontUnguardedPrimitive::ModUniqueInverseMask,
        MontUnguardedPrimitive::MaskFinalBoundAndCong,
        MontUnguardedPrimitive::MaskBodyApply,
        MontUnguardedPrimitive::TacticParenCloseMask,
        MontUnguardedPrimitive::VubGen,
        MontUnguardedPrimitive::Bub,
        MontUnguardedPrimitive::MkVub,
        MontUnguardedPrimitive::RealEqThBare,
        MontUnguardedPrimitive::ConditionalBoundsFor,
        MontUnguardedPrimitive::ConditionalLtSetup,
        MontUnguardedPrimitive::ConditionalLtFinish,
        MontUnguardedPrimitive::ConditionalLtCaseSplit,
        MontUnguardedPrimitive::ConditionalCongSetup,
        MontUnguardedPrimitive::ConditionalCongAfterRw,
        MontUnguardedPrimitive::ConditionalCongCaseSplit,
        MontUnguardedPrimitive::ConditionalBodyDispatch,
        MontUnguardedPrimitive::ModUniqueInverseConditional,
        MontUnguardedPrimitive::ConditionalFinalBoundAndCong,
        MontUnguardedPrimitive::TacticParenCloseConditional,
    ];

    /// The exact source text of this primitive (single-source macro literal).
    pub fn text(self) -> &'static str {
        match self {
            Self::TacticParenOpen => TACTIC_PAREN_OPEN,
            Self::MaskWordIdentity => MASK_WORD_IDENTITY,
            Self::RealTermConstants => REAL_TERM_CONSTANTS,
            Self::NamePredicates => NAME_PREDICATES,
            Self::ValwordConversion => VALWORD_CONVERSION,
            Self::GroundConversion => GROUND_CONVERSION,
            Self::BaseConversion => BASE_CONVERSION,
            Self::NormConversion => NORM_CONVERSION,
            Self::ReduceGround => REDUCE_GROUND,
            Self::GroundBinops => GROUND_BINOPS,
            Self::NormEq => NORM_EQ,
            Self::SplitAdd => SPLIT_ADD,
            Self::MkRsum => MK_RSUM,
            Self::ContainsTm => CONTAINS_TM,
            Self::ContainsValWord => CONTAINS_VAL_WORD,
            Self::RealEqThParenthesised => REAL_EQ_TH_PARENTHESISED,
            Self::BitvalVarOfReal => BITVAL_VAR_OF_REAL,
            Self::ValWordExact => VAL_WORD_EXACT,
            Self::ParseBitvalTerm => PARSE_BITVAL_TERM,
            Self::ValAtoms => VAL_ATOMS,
            Self::Uniq => UNIQ,
            Self::LtermValWord => LTERM_VAL_WORD,
            Self::ReplVal => REPL_VAL,
            Self::LtermWeight => LTERM_WEIGHT,
            Self::BitvalReal => BITVAL_REAL,
            Self::ParseOutRaw => PARSE_OUT_RAW,
            Self::ParseAddRaw => PARSE_ADD_RAW,
            Self::LowRule => LOW_RULE,
            Self::BitvalApps => BITVAL_APPS,
            Self::CondAtoms => COND_ATOMS,
            Self::FlatMap => FLAT_MAP,
            Self::CaseEqsFor => CASE_EQS_FOR,
            Self::SelectFor => SELECT_FOR,
            Self::FindNormRealEqs => FIND_NORM_REAL_EQS,
            Self::ChainState => CHAIN_STATE,
            Self::MaskLtGoalLimbs => MASK_LT_GOAL_LIMBS,
            Self::MaskOutWordParser => MASK_OUT_WORD_PARSER,
            Self::MaskOutLimbFacts => MASK_OUT_LIMB_FACTS,
            Self::MaskAddWordParser => MASK_ADD_WORD_PARSER,
            Self::MaskCarryAddChain => MASK_CARRY_ADD_CHAIN,
            Self::MaskCarryUExpression => MASK_CARRY_U_EXPRESSION,
            Self::MaskCarryE2Expression => MASK_CARRY_E2_EXPRESSION,
            Self::MaskCorrectionRelations => MASK_CORRECTION_RELATIONS,
            Self::MaskCorrectionArithLemma => MASK_CORRECTION_ARITH_LEMMA,
            Self::MaskCorrectionArithApp => MASK_CORRECTION_ARITH_APP,
            Self::MaskCorrectionBitLemma => MASK_CORRECTION_BIT_LEMMA,
            Self::MaskCorrectionBitApp => MASK_CORRECTION_BIT_APP,
            Self::MaskCorrectionTaddLemma => MASK_CORRECTION_TADD_LEMMA,
            Self::MaskCorrectionTaddApp => MASK_CORRECTION_TADD_APP,
            Self::MaskCongChainLookup => MASK_CONG_CHAIN_LOOKUP,
            Self::CongruenceDropLemma => CONGRUENCE_DROP_LEMMA,
            Self::MaskCongGoalSwap => MASK_CONG_GOAL_SWAP,
            Self::MaskCongAfterRw => MASK_CONG_AFTER_RW,
            Self::MaskCongCaseSplit => MASK_CONG_CASE_SPLIT,
            Self::MaskBodyDispatch => MASK_BODY_DISPATCH,
            Self::ModUniqueInverseMask => MOD_UNIQUE_INVERSE_MASK,
            Self::MaskFinalBoundAndCong => MASK_FINAL_BOUND_AND_CONG,
            Self::MaskBodyApply => MASK_BODY_APPLY,
            Self::TacticParenCloseMask => TACTIC_PAREN_CLOSE_MASK,
            Self::VubGen => VUB_GEN,
            Self::Bub => BUB,
            Self::MkVub => MK_VUB,
            Self::RealEqThBare => REAL_EQ_TH_BARE,
            Self::ConditionalBoundsFor => CONDITIONAL_BOUNDS_FOR,
            Self::ConditionalLtSetup => CONDITIONAL_LT_SETUP,
            Self::ConditionalLtFinish => CONDITIONAL_LT_FINISH,
            Self::ConditionalLtCaseSplit => CONDITIONAL_LT_CASE_SPLIT,
            Self::ConditionalCongSetup => CONDITIONAL_CONG_SETUP,
            Self::ConditionalCongAfterRw => CONDITIONAL_CONG_AFTER_RW,
            Self::ConditionalCongCaseSplit => CONDITIONAL_CONG_CASE_SPLIT,
            Self::ConditionalBodyDispatch => CONDITIONAL_BODY_DISPATCH,
            Self::ModUniqueInverseConditional => MOD_UNIQUE_INVERSE_CONDITIONAL,
            Self::ConditionalFinalBoundAndCong => CONDITIONAL_FINAL_BOUND_AND_CONG,
            Self::TacticParenCloseConditional => TACTIC_PAREN_CLOSE_CONDITIONAL,
        }
    }

    /// Stable lower-snake primitive name.
    pub fn name(self) -> &'static str {
        match self {
            Self::TacticParenOpen => "tactic_paren_open",
            Self::MaskWordIdentity => "word_mask_neg_val_identity",
            Self::RealTermConstants => "real_term_constructors",
            Self::NamePredicates => "named_application_predicates",
            Self::ValwordConversion => "ground_val_word_conversion",
            Self::GroundConversion => "ground_arithmetic_reduction",
            Self::BaseConversion => "valword_then_ground_conversion",
            Self::NormConversion => "depth_conversion_normaliser",
            Self::ReduceGround => "ground_normal_form_extraction",
            Self::GroundBinops => "ground_add_and_mul",
            Self::NormEq => "normalise_real_equation",
            Self::SplitAdd => "additive_term_split",
            Self::MkRsum => "weighted_sum_constructor",
            Self::ContainsTm => "term_containment_predicate",
            Self::ContainsValWord => "val_word_occurrence",
            Self::RealEqThParenthesised => "real_equality_theorem_predicate_parenthesised",
            Self::BitvalVarOfReal => "bitval_factor_recognition",
            Self::ValWordExact => "val_word_term_recognition",
            Self::ParseBitvalTerm => "bitval_weighted_term_parser",
            Self::ValAtoms => "word_value_atoms",
            Self::Uniq => "duplicate_free_term_list",
            Self::LtermValWord => "limb_value_word_selector",
            Self::ReplVal => "word_value_substitution",
            Self::LtermWeight => "limb_weight_extraction",
            Self::BitvalReal => "bitval_real_injection",
            Self::ParseOutRaw => "output_carry_equation_parser",
            Self::ParseAddRaw => "add_carry_equation_parser",
            Self::LowRule => "real_subtraction_rearrangement",
            Self::BitvalApps => "bitval_application_collector",
            Self::CondAtoms => "conditional_condition_collector",
            Self::FlatMap => "list_flat_map",
            Self::CaseEqsFor => "conditional_case_split_theorems",
            Self::SelectFor => "conditional_equation_selection",
            Self::FindNormRealEqs => "normalised_real_equation_filter",
            Self::ChainState => "carry_chain_state_cell",
            Self::MaskLtGoalLimbs => "goal_limb_decomposition",
            Self::MaskOutWordParser => "output_word_equation_parser",
            Self::MaskOutLimbFacts => "output_limb_mask_and_carry_facts",
            Self::MaskAddWordParser => "add_word_equation_parser",
            Self::MaskCarryAddChain => "carry_chain_reconstruction",
            Self::MaskCarryUExpression => "pre_correction_expression_e1",
            Self::MaskCarryE2Expression => "post_correction_expression_e2",
            Self::MaskCorrectionRelations => "correction_ground_relations",
            Self::MaskCorrectionArithLemma => "correction_upper_bound_lemma",
            Self::MaskCorrectionArithApp => "correction_upper_bound_application",
            Self::MaskCorrectionBitLemma => "correction_bit_equality_lemma",
            Self::MaskCorrectionBitApp => "correction_bit_equality_application",
            Self::MaskCorrectionTaddLemma => "correction_absorbs_bit_lemma",
            Self::MaskCorrectionTaddApp => "correction_absorbs_bit_application",
            Self::MaskCongChainLookup => "carry_chain_state_lookup",
            Self::CongruenceDropLemma => "drop_correction_bit_congruence_lemma",
            Self::MaskCongGoalSwap => "quotient_integer_goal_swap",
            Self::MaskCongAfterRw => "mask_congruence_rewrite",
            Self::MaskCongCaseSplit => "mask_congruence_case_split",
            Self::MaskBodyDispatch => "mask_tactic_dispatch",
            Self::ModUniqueInverseMask => "mod_unique_inverse_closure_mask",
            Self::MaskFinalBoundAndCong => "mask_final_bound_and_congruence",
            Self::MaskBodyApply => "mask_body_application",
            Self::TacticParenCloseMask => "tactic_paren_close_mask",
            Self::VubGen => "word_value_upper_bound",
            Self::Bub => "bitval_upper_bound",
            Self::MkVub => "word_value_bound_instantiation",
            Self::RealEqThBare => "real_equality_theorem_predicate_bare",
            Self::ConditionalBoundsFor => "conditional_value_and_bit_bounds",
            Self::ConditionalLtSetup => "conditional_bound_goal_setup",
            Self::ConditionalLtFinish => "conditional_bound_finish",
            Self::ConditionalLtCaseSplit => "conditional_bound_case_split",
            Self::ConditionalCongSetup => "conditional_congruence_setup",
            Self::ConditionalCongAfterRw => "conditional_congruence_rewrite",
            Self::ConditionalCongCaseSplit => "conditional_congruence_case_split",
            Self::ConditionalBodyDispatch => "conditional_tactic_dispatch",
            Self::ModUniqueInverseConditional => "mod_unique_inverse_closure_conditional",
            Self::ConditionalFinalBoundAndCong => "conditional_final_bound_and_congruence",
            Self::TacticParenCloseConditional => "tactic_paren_close_conditional",
        }
    }

    /// The HOL/OCaml binding or operation this primitive contributes.
    pub fn binding(self) -> &'static str {
        match self {
            Self::TacticParenOpen => "tactic-open",
            Self::MaskWordIdentity => "mask_val",
            Self::RealTermConstants => "one_real/zero_real/valc/bitvalc/ron/rop_*",
            Self::NamePredicates => "is_named/is_val_app/is_bitval_app",
            Self::ValwordConversion => "valword_conv",
            Self::GroundConversion => "ground_conv",
            Self::BaseConversion => "base_conv",
            Self::NormConversion => "norm_conv",
            Self::ReduceGround => "reduce_ground",
            Self::GroundBinops => "gadd/gmul",
            Self::NormEq => "norm_eq",
            Self::SplitAdd => "split_add",
            Self::MkRsum => "mk_rsum",
            Self::ContainsTm => "contains_tm",
            Self::ContainsValWord => "contains_val_word",
            Self::RealEqThParenthesised => "is_real_eq_th",
            Self::BitvalVarOfReal => "bitval_var_of_real",
            Self::ValWordExact => "val_word_exact",
            Self::ParseBitvalTerm => "parse_bitval_term",
            Self::ValAtoms => "val_atoms",
            Self::Uniq => "uniq",
            Self::LtermValWord => "lterm_val_word",
            Self::ReplVal => "repl_val",
            Self::LtermWeight => "lterm_weight",
            Self::BitvalReal => "bitval_real",
            Self::ParseOutRaw => "parse_out_raw",
            Self::ParseAddRaw => "parse_add_raw",
            Self::LowRule => "low_rule",
            Self::BitvalApps => "bitval_apps",
            Self::CondAtoms => "cond_atoms",
            Self::FlatMap => "flatmap",
            Self::CaseEqsFor => "case_eqs_for",
            Self::SelectFor => "select_for",
            Self::FindNormRealEqs => "find_norm_real_eqs",
            Self::ChainState => "chain_state",
            Self::MaskLtGoalLimbs => "lt_tac/goal-limbs",
            Self::MaskOutWordParser => "lt_tac/parse_out_word",
            Self::MaskOutLimbFacts => "lt_tac/out_infos",
            Self::MaskAddWordParser => "lt_tac/parse_add_word",
            Self::MaskCarryAddChain => "lt_tac/add_chain",
            Self::MaskCarryUExpression => "lt_tac/e1",
            Self::MaskCarryE2Expression => "lt_tac/e2",
            Self::MaskCorrectionRelations => "lt_tac/ground-relations",
            Self::MaskCorrectionArithLemma => "arith_lemma",
            Self::MaskCorrectionArithApp => "lt_tac/arith-app",
            Self::MaskCorrectionBitLemma => "bit_eq_lemma",
            Self::MaskCorrectionBitApp => "lt_tac/bit-app",
            Self::MaskCorrectionTaddLemma => "tadd_lemma",
            Self::MaskCorrectionTaddApp => "lt_tac/tadd",
            Self::MaskCongChainLookup => "cong_tac/lookup",
            Self::CongruenceDropLemma => "drop_cong_lemma",
            Self::MaskCongGoalSwap => "cong_tac/swap_to_u",
            Self::MaskCongAfterRw => "cong_tac/after_rw",
            Self::MaskCongCaseSplit => "cong_tac/split",
            Self::MaskBodyDispatch => "body/dispatch",
            Self::ModUniqueInverseMask => "body/mod-unique",
            Self::MaskFinalBoundAndCong => "body/final",
            Self::MaskBodyApply => "body",
            Self::TacticParenCloseMask => "tactic-close",
            Self::VubGen => "vub_gen",
            Self::Bub => "bub",
            Self::MkVub => "mk_vub",
            Self::RealEqThBare => "is_real_eq_th",
            Self::ConditionalBoundsFor => "bounds_for",
            Self::ConditionalLtSetup => "lt_tac/setup",
            Self::ConditionalLtFinish => "lt_tac/finish",
            Self::ConditionalLtCaseSplit => "lt_tac/split",
            Self::ConditionalCongSetup => "cong_tac/setup",
            Self::ConditionalCongAfterRw => "cong_tac/after_rw",
            Self::ConditionalCongCaseSplit => "cong_tac/split",
            Self::ConditionalBodyDispatch => "body/dispatch",
            Self::ModUniqueInverseConditional => "body/mod-unique",
            Self::ConditionalFinalBoundAndCong => "body/final",
            Self::TacticParenCloseConditional => "tactic-close",
        }
    }

    /// The mathematical class of this primitive.
    pub fn class(self) -> MontUnguardedClass {
        match self {
            Self::TacticParenOpen => MontUnguardedClass::TacticGlue,
            Self::MaskWordIdentity => MontUnguardedClass::MaskAlgebra,
            Self::RealTermConstants => MontUnguardedClass::ExpressionNormalisation,
            Self::NamePredicates => MontUnguardedClass::TermInspection,
            Self::ValwordConversion => MontUnguardedClass::ExpressionNormalisation,
            Self::GroundConversion => MontUnguardedClass::ExpressionNormalisation,
            Self::BaseConversion => MontUnguardedClass::ExpressionNormalisation,
            Self::NormConversion => MontUnguardedClass::ExpressionNormalisation,
            Self::ReduceGround => MontUnguardedClass::ExpressionNormalisation,
            Self::GroundBinops => MontUnguardedClass::ExpressionNormalisation,
            Self::NormEq => MontUnguardedClass::ExpressionNormalisation,
            Self::SplitAdd => MontUnguardedClass::ExpressionNormalisation,
            Self::MkRsum => MontUnguardedClass::ExpressionNormalisation,
            Self::ContainsTm => MontUnguardedClass::TermInspection,
            Self::ContainsValWord => MontUnguardedClass::TermInspection,
            Self::RealEqThParenthesised => MontUnguardedClass::TermInspection,
            Self::BitvalVarOfReal => MontUnguardedClass::ExpressionNormalisation,
            Self::ValWordExact => MontUnguardedClass::ExpressionNormalisation,
            Self::ParseBitvalTerm => MontUnguardedClass::ExpressionNormalisation,
            Self::ValAtoms => MontUnguardedClass::TermInspection,
            Self::Uniq => MontUnguardedClass::TermInspection,
            Self::LtermValWord => MontUnguardedClass::TermInspection,
            Self::ReplVal => MontUnguardedClass::ExpressionNormalisation,
            Self::LtermWeight => MontUnguardedClass::WeightedCarryChain,
            Self::BitvalReal => MontUnguardedClass::ExpressionNormalisation,
            Self::ParseOutRaw => MontUnguardedClass::WeightedCarryChain,
            Self::ParseAddRaw => MontUnguardedClass::WeightedCarryChain,
            Self::LowRule => MontUnguardedClass::ExpressionNormalisation,
            Self::BitvalApps => MontUnguardedClass::TermInspection,
            Self::CondAtoms => MontUnguardedClass::TermInspection,
            Self::FlatMap => MontUnguardedClass::TermInspection,
            Self::CaseEqsFor => MontUnguardedClass::ConditionalSelection,
            Self::SelectFor => MontUnguardedClass::ConditionalSelection,
            Self::FindNormRealEqs => MontUnguardedClass::WeightedCarryChain,
            Self::ChainState => MontUnguardedClass::WeightedCarryChain,
            Self::MaskLtGoalLimbs => MontUnguardedClass::WeightedCarryChain,
            Self::MaskOutWordParser => MontUnguardedClass::WeightedCarryChain,
            Self::MaskOutLimbFacts => MontUnguardedClass::WeightedCarryChain,
            Self::MaskAddWordParser => MontUnguardedClass::WeightedCarryChain,
            Self::MaskCarryAddChain => MontUnguardedClass::WeightedCarryChain,
            Self::MaskCarryUExpression => MontUnguardedClass::WeightedCarryChain,
            Self::MaskCarryE2Expression => MontUnguardedClass::WeightedCarryChain,
            Self::MaskCorrectionRelations => MontUnguardedClass::CorrectionBound,
            Self::MaskCorrectionArithLemma => MontUnguardedClass::CorrectionBound,
            Self::MaskCorrectionArithApp => MontUnguardedClass::CorrectionBound,
            Self::MaskCorrectionBitLemma => MontUnguardedClass::CorrectionBound,
            Self::MaskCorrectionBitApp => MontUnguardedClass::CorrectionBound,
            Self::MaskCorrectionTaddLemma => MontUnguardedClass::CorrectionBound,
            Self::MaskCorrectionTaddApp => MontUnguardedClass::CorrectionBound,
            Self::MaskCongChainLookup => MontUnguardedClass::CongruenceClosure,
            Self::CongruenceDropLemma => MontUnguardedClass::CongruenceClosure,
            Self::MaskCongGoalSwap => MontUnguardedClass::CongruenceClosure,
            Self::MaskCongAfterRw => MontUnguardedClass::CongruenceClosure,
            Self::MaskCongCaseSplit => MontUnguardedClass::CongruenceClosure,
            Self::MaskBodyDispatch => MontUnguardedClass::CongruenceClosure,
            Self::ModUniqueInverseMask => MontUnguardedClass::CongruenceClosure,
            Self::MaskFinalBoundAndCong => MontUnguardedClass::CongruenceClosure,
            Self::MaskBodyApply => MontUnguardedClass::TacticGlue,
            Self::TacticParenCloseMask => MontUnguardedClass::TacticGlue,
            Self::VubGen => MontUnguardedClass::CorrectionBound,
            Self::Bub => MontUnguardedClass::CorrectionBound,
            Self::MkVub => MontUnguardedClass::CorrectionBound,
            Self::RealEqThBare => MontUnguardedClass::TermInspection,
            Self::ConditionalBoundsFor => MontUnguardedClass::ConditionalSelection,
            Self::ConditionalLtSetup => MontUnguardedClass::ConditionalSelection,
            Self::ConditionalLtFinish => MontUnguardedClass::ConditionalSelection,
            Self::ConditionalLtCaseSplit => MontUnguardedClass::ConditionalSelection,
            Self::ConditionalCongSetup => MontUnguardedClass::CongruenceClosure,
            Self::ConditionalCongAfterRw => MontUnguardedClass::CongruenceClosure,
            Self::ConditionalCongCaseSplit => MontUnguardedClass::CongruenceClosure,
            Self::ConditionalBodyDispatch => MontUnguardedClass::CongruenceClosure,
            Self::ModUniqueInverseConditional => MontUnguardedClass::CongruenceClosure,
            Self::ConditionalFinalBoundAndCong => MontUnguardedClass::CongruenceClosure,
            Self::TacticParenCloseConditional => MontUnguardedClass::TacticGlue,
        }
    }

    /// Whether this primitive is reusable mathematics or tactic glue.
    pub fn scope(self) -> MontUnguardedScope {
        match self {
            Self::TacticParenOpen => MontUnguardedScope::TacticGlue,
            Self::MaskWordIdentity => MontUnguardedScope::Reusable,
            Self::RealTermConstants => MontUnguardedScope::Reusable,
            Self::NamePredicates => MontUnguardedScope::Reusable,
            Self::ValwordConversion => MontUnguardedScope::Reusable,
            Self::GroundConversion => MontUnguardedScope::Reusable,
            Self::BaseConversion => MontUnguardedScope::Reusable,
            Self::NormConversion => MontUnguardedScope::Reusable,
            Self::ReduceGround => MontUnguardedScope::Reusable,
            Self::GroundBinops => MontUnguardedScope::Reusable,
            Self::NormEq => MontUnguardedScope::Reusable,
            Self::SplitAdd => MontUnguardedScope::Reusable,
            Self::MkRsum => MontUnguardedScope::Reusable,
            Self::ContainsTm => MontUnguardedScope::Reusable,
            Self::ContainsValWord => MontUnguardedScope::Reusable,
            Self::RealEqThParenthesised => MontUnguardedScope::Reusable,
            Self::BitvalVarOfReal => MontUnguardedScope::Reusable,
            Self::ValWordExact => MontUnguardedScope::Reusable,
            Self::ParseBitvalTerm => MontUnguardedScope::Reusable,
            Self::ValAtoms => MontUnguardedScope::Reusable,
            Self::Uniq => MontUnguardedScope::Reusable,
            Self::LtermValWord => MontUnguardedScope::Reusable,
            Self::ReplVal => MontUnguardedScope::Reusable,
            Self::LtermWeight => MontUnguardedScope::Reusable,
            Self::BitvalReal => MontUnguardedScope::Reusable,
            Self::ParseOutRaw => MontUnguardedScope::Reusable,
            Self::ParseAddRaw => MontUnguardedScope::Reusable,
            Self::LowRule => MontUnguardedScope::Reusable,
            Self::BitvalApps => MontUnguardedScope::Reusable,
            Self::CondAtoms => MontUnguardedScope::Reusable,
            Self::FlatMap => MontUnguardedScope::Reusable,
            Self::CaseEqsFor => MontUnguardedScope::Reusable,
            Self::SelectFor => MontUnguardedScope::Reusable,
            Self::FindNormRealEqs => MontUnguardedScope::Reusable,
            Self::ChainState => MontUnguardedScope::Reusable,
            Self::MaskLtGoalLimbs => MontUnguardedScope::Reusable,
            Self::MaskOutWordParser => MontUnguardedScope::Reusable,
            Self::MaskOutLimbFacts => MontUnguardedScope::Reusable,
            Self::MaskAddWordParser => MontUnguardedScope::Reusable,
            Self::MaskCarryAddChain => MontUnguardedScope::Reusable,
            Self::MaskCarryUExpression => MontUnguardedScope::Reusable,
            Self::MaskCarryE2Expression => MontUnguardedScope::Reusable,
            Self::MaskCorrectionRelations => MontUnguardedScope::Reusable,
            Self::MaskCorrectionArithLemma => MontUnguardedScope::Reusable,
            Self::MaskCorrectionArithApp => MontUnguardedScope::Reusable,
            Self::MaskCorrectionBitLemma => MontUnguardedScope::Reusable,
            Self::MaskCorrectionBitApp => MontUnguardedScope::Reusable,
            Self::MaskCorrectionTaddLemma => MontUnguardedScope::Reusable,
            Self::MaskCorrectionTaddApp => MontUnguardedScope::Reusable,
            Self::MaskCongChainLookup => MontUnguardedScope::Reusable,
            Self::CongruenceDropLemma => MontUnguardedScope::Reusable,
            Self::MaskCongGoalSwap => MontUnguardedScope::Reusable,
            Self::MaskCongAfterRw => MontUnguardedScope::Reusable,
            Self::MaskCongCaseSplit => MontUnguardedScope::Reusable,
            Self::MaskBodyDispatch => MontUnguardedScope::TacticGlue,
            Self::ModUniqueInverseMask => MontUnguardedScope::Reusable,
            Self::MaskFinalBoundAndCong => MontUnguardedScope::TacticGlue,
            Self::MaskBodyApply => MontUnguardedScope::TacticGlue,
            Self::TacticParenCloseMask => MontUnguardedScope::TacticGlue,
            Self::VubGen => MontUnguardedScope::Reusable,
            Self::Bub => MontUnguardedScope::Reusable,
            Self::MkVub => MontUnguardedScope::Reusable,
            Self::RealEqThBare => MontUnguardedScope::Reusable,
            Self::ConditionalBoundsFor => MontUnguardedScope::Reusable,
            Self::ConditionalLtSetup => MontUnguardedScope::Reusable,
            Self::ConditionalLtFinish => MontUnguardedScope::Reusable,
            Self::ConditionalLtCaseSplit => MontUnguardedScope::Reusable,
            Self::ConditionalCongSetup => MontUnguardedScope::Reusable,
            Self::ConditionalCongAfterRw => MontUnguardedScope::Reusable,
            Self::ConditionalCongCaseSplit => MontUnguardedScope::Reusable,
            Self::ConditionalBodyDispatch => MontUnguardedScope::TacticGlue,
            Self::ModUniqueInverseConditional => MontUnguardedScope::Reusable,
            Self::ConditionalFinalBoundAndCong => MontUnguardedScope::TacticGlue,
            Self::TacticParenCloseConditional => MontUnguardedScope::TacticGlue,
        }
    }

    /// The proof obligations / mathematical content discharged by the primitive.
    pub fn obligations(self) -> &'static [&'static str] {
        match self {
            Self::TacticParenOpen => &["open the OCaml tactic expression"],
            Self::MaskWordIdentity => &["val(x & word_neg(word(bitval p))) = val(x) * bitval(p)", "val(word_neg(word(bitval p)) & x) = val(x) * bitval(p)", "bitval(p) is 0 or 1"],
            Self::RealTermConstants => &["bind the HOL constants used by real ground normalisation"],
            Self::NamePredicates => &["recognise named HOL application heads structurally", "expose val and bitval application predicates"],
            Self::ValwordConversion => &["reduce val(word n) on a ground int64 word to n MOD 2^64"],
            Self::GroundConversion => &["reduce closed real and natural-number terms"],
            Self::BaseConversion => &["compose value-of-word reduction with ground reduction"],
            Self::NormConversion => &["apply base conversion bottom-up wherever it changes a term"],
            Self::ReduceGround => &["extract the canonical ground right-hand side of a normalised term"],
            Self::GroundBinops => &["canonical ground addition and multiplication of real terms"],
            Self::NormEq => &["rewrite with the mask identity and normalise the equation", "remove algebraic unit and zero factors"],
            Self::SplitAdd => &["flatten a right-associated real addition into its summands"],
            Self::MkRsum => &["build a finite real sum from a list of summands"],
            Self::ContainsTm => &["structural occurrence test modulo alpha conversion"],
            Self::ContainsValWord => &["test whether a theorem conclusion mentions val(w)"],
            Self::RealEqThParenthesised => &["recognise a theorem whose conclusion is an equality over reals"],
            Self::BitvalVarOfReal => &["recognise a real term &(bitval b) and return b"],
            Self::ValWordExact => &["recognise a real term &(val w) and return w"],
            Self::ParseBitvalTerm => &["parse a real term into a ground coefficient, a boolean variable and the original term"],
            Self::ValAtoms => &["collect val applications in a term", "descend into both branches of a conditional word"],
            Self::Uniq => &["deduplicate terms modulo alpha conversion preserving last occurrence order"],
            Self::LtermValWord => &["select the unique word under a goal limb expression"],
            Self::ReplVal => &["replace val(oldw) by val(neww) throughout a term"],
            Self::LtermWeight => &["extract the ground weight multiplying a limb term"],
            Self::BitvalReal => &["inject a boolean bitval into a real term"],
            Self::ParseOutRaw => &["split an output equation into values, carry bits and ground constants", "extract the target output word and its carry coefficient"],
            Self::ParseAddRaw => &["split an add equation into the result word, an incoming bit and ground constants", "verify the incoming coefficient is unity"],
            Self::LowRule => &["x + y = z implies y = z - x as a real equation rearrangement"],
            Self::BitvalApps => &["collect every bitval application in a term"],
            Self::CondAtoms => &["collect the condition of every conditional subterm"],
            Self::FlatMap => &["concatenate the images of a term list"],
            Self::CaseEqsFor => &["for each condition find an assumption equal to it or its negation", "lift that assumption to an equality of booleans for case rewriting"],
            Self::SelectFor => &["select real equations whose left side mentions a target value", "close selection transitively across shared bitval variables"],
            Self::FindNormRealEqs => &["filter real-equality assumptions by a predicate on the theorem"],
            Self::ChainState => &["share reconstructed carry-chain facts with the congruence close"],
            Self::MaskLtGoalLimbs => &["decompose t < P into weighted limb terms", "extract each limb output word and weight"],
            Self::MaskOutWordParser => &["normalise candidate output equations for a word", "identify the lower-limb causal bit variable"],
            Self::MaskOutLimbFacts => &["extract each limb mask coefficient and predecessor bit", "require a unique consistent output equation per limb"],
            Self::MaskAddWordParser => &["normalise and parse candidate add equations for a word"],
            Self::MaskCarryAddChain => &["link carry bits top-down across limbs to reconstruct the add chain", "require exactly one matching add equation per limb"],
            Self::MaskCarryUExpression => &["assemble the pre-correction expression U and E1 with correction weight C", "prove E1 from the per-limb output equations by real arithmetic"],
            Self::MaskCarryE2Expression => &["assemble the post-correction expression W and E2", "check the add-chain constants and correction weight agree with C and 2^F"],
            Self::MaskCorrectionRelations => &["prove C + P = 2^F, C < P and 0 <= C on ground terms", "prove T, U, W are below 2^F and W is nonnegative"],
            Self::MaskCorrectionArithLemma => &["T + P2*bitval cc = U + C*bitval bb and W + P2*bitval bb = U + C", "with C + P = P2, C < P, 0 <= C and T,U,W bounds imply T < P"],
            Self::MaskCorrectionArithApp => &["instantiate the upper-bound lemma and discharge its premises", "derive T >= 0 for the bit-equality lemma"],
            Self::MaskCorrectionBitLemma => &["same correction hypotheses plus T >= 0 imply bitval cc = bitval bb"],
            Self::MaskCorrectionBitApp => &["instantiate and discharge the bit-equality lemma"],
            Self::MaskCorrectionTaddLemma => &["tt + p22*bitval bb = uu + cc*bitval bb and cc + pp = p22", "imply tt + pp*bitval bb = uu"],
            Self::MaskCorrectionTaddApp => &["rewrite E1 by the bit-equality theorem and absorb the correction coefficient", "prove P is nonzero and store the carry-chain congruence facts"],
            Self::MaskCongChainLookup => &["retrieve the reconstructed carry-chain state for the congruence close"],
            Self::CongruenceDropLemma => &["integer(p2v) and pv <> 0 and tv + pv*bitval bb = uv", "imply the quotient-integrality tests for tv and uv agree"],
            Self::MaskCongGoalSwap => &["destructure the integer quotient goal", "instantiate the drop lemma and reduce to the pre-correction accumulator"],
            Self::MaskCongAfterRw => &["expand the operand and rewrite the congruence over reals", "invoke the quotient-integer swap"],
            Self::MaskCongCaseSplit => &["split the congruence goal on every conditional atom"],
            Self::MaskBodyDispatch => &["decompose the required implication and conjoin the bound and congruence branches"],
            Self::ModUniqueInverseMask => &["apply MOD_UNIQUE to the residue and bound", "close the inverse-modulus multiplication congruence with coprime 2^F"],
            Self::MaskFinalBoundAndCong => &["dispatch the bound branch to lt_tac and the congruence branch to cong_tac"],
            Self::MaskBodyApply => &["apply the named mask body expression"],
            Self::TacticParenCloseMask => &["close the mask tactic expression and terminate its line"],
            Self::VubGen => &["&(val(a:N word)) <= &2 pow N - &1"],
            Self::Bub => &["&(bitval b) <= &1"],
            Self::MkVub => &["instantiate the generic word bound at the concrete width of a word term"],
            Self::RealEqThBare => &["recognise a theorem whose conclusion is an equality over reals (bare try form)"],
            Self::ConditionalBoundsFor => &["collect word-value and bitval upper bounds occurring in goal and selected equations"],
            Self::ConditionalLtSetup => &["collect goal values, selected equations, bounds and condition atoms"],
            Self::ConditionalLtFinish => &["case-split conditions, rewrite conditional masks and value bounds", "finish the strict upper bound by real arithmetic"],
            Self::ConditionalLtCaseSplit => &["branch on every condition atom and invoke the bound finish"],
            Self::ConditionalCongSetup => &["select equations for the goal values under each condition case", "rewrite selected equations with mask identity and low_rule"],
            Self::ConditionalCongAfterRw => &["expand the operand and rewrite the congruence over reals", "rewrite low_rws, masks and accumulator carries, then integer arithmetic"],
            Self::ConditionalCongCaseSplit => &["split the congruence goal on every conditional atom"],
            Self::ConditionalBodyDispatch => &["instantiate the unguarded implication with the decoded statement and split"],
            Self::ModUniqueInverseConditional => &["apply MOD_UNIQUE to the residue and bound", "close the inverse-modulus multiplication congruence with coprime 2^F"],
            Self::ConditionalFinalBoundAndCong => &["dispatch the bound branch to lt_tac and the congruence branch to cong_tac"],
            Self::TacticParenCloseConditional => &["close the conditional tactic expression"],
        }
    }

    /// True only for the outer tactic wiring; no reusable mathematical primitive
    /// is routine-specific and no primitive names a task, modulus or register.
    pub fn is_routine_specific(self) -> bool {
        false
    }
}

/// A typed recipe composing the unguarded tactic from ordered primitives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MontUnguardedRecipe {
    kind: MontUnguardedTacticKind,
    steps: &'static [MontUnguardedPrimitive],
}

impl MontUnguardedRecipe {
    /// The mask/carry recipe.
    pub const fn mask_carry() -> Self {
        Self {
            kind: MontUnguardedTacticKind::MaskCarry,
            steps: &[
                MontUnguardedPrimitive::TacticParenOpen,
                MontUnguardedPrimitive::MaskWordIdentity,
                MontUnguardedPrimitive::RealTermConstants,
                MontUnguardedPrimitive::NamePredicates,
                MontUnguardedPrimitive::ValwordConversion,
                MontUnguardedPrimitive::GroundConversion,
                MontUnguardedPrimitive::BaseConversion,
                MontUnguardedPrimitive::NormConversion,
                MontUnguardedPrimitive::ReduceGround,
                MontUnguardedPrimitive::GroundBinops,
                MontUnguardedPrimitive::NormEq,
                MontUnguardedPrimitive::SplitAdd,
                MontUnguardedPrimitive::MkRsum,
                MontUnguardedPrimitive::ContainsTm,
                MontUnguardedPrimitive::ContainsValWord,
                MontUnguardedPrimitive::RealEqThParenthesised,
                MontUnguardedPrimitive::BitvalVarOfReal,
                MontUnguardedPrimitive::ValWordExact,
                MontUnguardedPrimitive::ParseBitvalTerm,
                MontUnguardedPrimitive::ValAtoms,
                MontUnguardedPrimitive::Uniq,
                MontUnguardedPrimitive::LtermValWord,
                MontUnguardedPrimitive::ReplVal,
                MontUnguardedPrimitive::LtermWeight,
                MontUnguardedPrimitive::BitvalReal,
                MontUnguardedPrimitive::ParseOutRaw,
                MontUnguardedPrimitive::ParseAddRaw,
                MontUnguardedPrimitive::LowRule,
                MontUnguardedPrimitive::BitvalApps,
                MontUnguardedPrimitive::CondAtoms,
                MontUnguardedPrimitive::FlatMap,
                MontUnguardedPrimitive::CaseEqsFor,
                MontUnguardedPrimitive::SelectFor,
                MontUnguardedPrimitive::FindNormRealEqs,
                MontUnguardedPrimitive::ChainState,
                MontUnguardedPrimitive::MaskLtGoalLimbs,
                MontUnguardedPrimitive::MaskOutWordParser,
                MontUnguardedPrimitive::MaskOutLimbFacts,
                MontUnguardedPrimitive::MaskAddWordParser,
                MontUnguardedPrimitive::MaskCarryAddChain,
                MontUnguardedPrimitive::MaskCarryUExpression,
                MontUnguardedPrimitive::MaskCarryE2Expression,
                MontUnguardedPrimitive::MaskCorrectionRelations,
                MontUnguardedPrimitive::MaskCorrectionArithLemma,
                MontUnguardedPrimitive::MaskCorrectionArithApp,
                MontUnguardedPrimitive::MaskCorrectionBitLemma,
                MontUnguardedPrimitive::MaskCorrectionBitApp,
                MontUnguardedPrimitive::MaskCorrectionTaddLemma,
                MontUnguardedPrimitive::MaskCorrectionTaddApp,
                MontUnguardedPrimitive::MaskCongChainLookup,
                MontUnguardedPrimitive::CongruenceDropLemma,
                MontUnguardedPrimitive::MaskCongGoalSwap,
                MontUnguardedPrimitive::MaskCongAfterRw,
                MontUnguardedPrimitive::MaskCongCaseSplit,
                MontUnguardedPrimitive::MaskBodyDispatch,
                MontUnguardedPrimitive::ModUniqueInverseMask,
                MontUnguardedPrimitive::MaskFinalBoundAndCong,
                MontUnguardedPrimitive::MaskBodyApply,
                MontUnguardedPrimitive::TacticParenCloseMask,
            ],
        }
    }

    /// The conditional-select recipe.
    pub const fn conditional_select() -> Self {
        Self {
            kind: MontUnguardedTacticKind::ConditionalSelect,
            steps: &[
                MontUnguardedPrimitive::TacticParenOpen,
                MontUnguardedPrimitive::MaskWordIdentity,
                MontUnguardedPrimitive::VubGen,
                MontUnguardedPrimitive::Bub,
                MontUnguardedPrimitive::MkVub,
                MontUnguardedPrimitive::LowRule,
                MontUnguardedPrimitive::NamePredicates,
                MontUnguardedPrimitive::ValAtoms,
                MontUnguardedPrimitive::CondAtoms,
                MontUnguardedPrimitive::BitvalApps,
                MontUnguardedPrimitive::Uniq,
                MontUnguardedPrimitive::FlatMap,
                MontUnguardedPrimitive::RealEqThBare,
                MontUnguardedPrimitive::SelectFor,
                MontUnguardedPrimitive::CaseEqsFor,
                MontUnguardedPrimitive::ConditionalBoundsFor,
                MontUnguardedPrimitive::ConditionalLtSetup,
                MontUnguardedPrimitive::ConditionalLtFinish,
                MontUnguardedPrimitive::ConditionalLtCaseSplit,
                MontUnguardedPrimitive::ConditionalCongSetup,
                MontUnguardedPrimitive::ConditionalCongAfterRw,
                MontUnguardedPrimitive::ConditionalCongCaseSplit,
                MontUnguardedPrimitive::ConditionalBodyDispatch,
                MontUnguardedPrimitive::ModUniqueInverseConditional,
                MontUnguardedPrimitive::ConditionalFinalBoundAndCong,
                MontUnguardedPrimitive::TacticParenCloseConditional,
            ],
        }
    }

    /// The tactic shape this recipe renders.
    pub const fn kind(&self) -> MontUnguardedTacticKind {
        self.kind
    }

    /// The ordered primitive sequence, for independent inspection and tests.
    pub const fn steps(&self) -> &'static [MontUnguardedPrimitive] {
        self.steps
    }

    /// Compose the exact template (placeholders intact) from the typed primitives.
    pub fn render_template(&self) -> String {
        let mut out = String::new();
        for primitive in self.steps {
            out.push_str(primitive.text());
        }
        out
    }

    /// The pinned template constant for this recipe.
    pub const fn template(&self) -> &'static str {
        match self.kind {
            MontUnguardedTacticKind::MaskCarry => MONT_UNGUARDED_MASK_TACTIC,
            MontUnguardedTacticKind::ConditionalSelect => MONT_UNGUARDED_CONDITIONAL_TACTIC,
        }
    }

    /// Render the tactic with decoded bindings substituted through typed
    /// arguments.  Substitution order matches the historical emitter so the
    /// emitted bytes are unchanged.
    pub fn render(&self, bindings: &MontUnguardedBindings) -> String {
        let template = self.render_template();
        let factor_bits = bindings.factor_bits.to_string();
        match self.kind {
            MontUnguardedTacticKind::MaskCarry => template
                .replace("@B@", &bindings.mask_goal)
                .replace("@Q@", &bindings.mask_quotient)
                .replace("@M@", &bindings.modulus)
                .replace("@F@", &factor_bits)
                .replace("@A@", &bindings.operand),
            MontUnguardedTacticKind::ConditionalSelect => template
                .replace("@M@", &bindings.modulus)
                .replace("@F@", &factor_bits)
                .replace("@A@", &bindings.operand),
        }
    }
}

/// Decoded template arguments for an unguarded Montgomery close.
///
/// The fields are the decoded modulus, factor exponent, operand and the two
/// derived goal formulas, not a task id or routine name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MontUnguardedBindings {
    pub modulus: String,
    pub factor_bits: usize,
    pub operand: String,
    pub mask_goal: String,
    pub mask_quotient: String,
}

impl MontUnguardedBindings {
    /// Build bindings from decoded values.  The mask goal and quotient formula
    /// are derived from the decoded modulus, factor exponent and operand.
    pub fn from_decoded(modulus: &str, factor_bits: usize, operand: &str) -> Self {
        let factor = factor_bits.to_string();
        let mask_goal = format!(
            "(t < {modulus} /\\ (2 EXP {factor} * t == {operand}) (mod {modulus}))"
        );
        let mask_quotient = format!(
            "(t = (inverse_mod {modulus} (2 EXP {factor}) * {operand}) MOD {modulus})"
        );
        Self {
            modulus: modulus.to_string(),
            factor_bits,
            operand: operand.to_string(),
            mask_goal,
            mask_quotient,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::collections::BTreeSet;

    fn sha256_hex(bytes: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        let digest = hasher.finalize();
        let mut out = String::with_capacity(64);
        for byte in digest {
            out.push_str(&format!("{byte:02x}"));
        }
        out
    }

    #[test]
    fn mask_recipe_rebuilds_the_exact_previous_template() {
        let recipe = MontUnguardedRecipe::mask_carry();
        let rendered = recipe.render_template();
        assert_eq!(rendered, MONT_UNGUARDED_MASK_TACTIC);
        assert_eq!(recipe.template(), MONT_UNGUARDED_MASK_TACTIC);
        assert_eq!(rendered.len(), 22550);
        assert_eq!(rendered.matches('\n').count(), 515);
        assert_eq!(sha256_hex(rendered.as_bytes()), "ad73c73fad0e6061c2461fb407ee33424e25ddc8a08b3d142d18030cd8596dd7");
    }

    #[test]
    fn conditional_recipe_rebuilds_the_exact_previous_template() {
        let recipe = MontUnguardedRecipe::conditional_select();
        let rendered = recipe.render_template();
        assert_eq!(rendered, MONT_UNGUARDED_CONDITIONAL_TACTIC);
        assert_eq!(recipe.template(), MONT_UNGUARDED_CONDITIONAL_TACTIC);
        assert_eq!(rendered.len(), 6472);
        assert_eq!(rendered.matches('\n').count(), 153);
        assert_eq!(sha256_hex(rendered.as_bytes()), "b7d1f2b2a811a740beb5c66ff980af17b773e1f2335c527bee6434181fb04e5e");
    }

    #[test]
    fn recipe_steps_segment_the_template_exactly() {
        for (recipe, expected_len) in [
            (MontUnguardedRecipe::mask_carry(), 22550),
            (MontUnguardedRecipe::conditional_select(), 6472),
        ] {
            let mut at = 0usize;
            let joined = recipe.render_template();
            for primitive in recipe.steps() {
                let text = primitive.text();
                assert!(!text.is_empty(), "{} is empty", primitive.name());
                assert_eq!(&joined[at..at + text.len()], text, "{} out of order", primitive.name());
                at += text.len();
            }
            assert_eq!(at, expected_len);
        }
    }

    #[test]
    fn all_primitives_are_named_classified_and_free_of_literal_keys() {
        let mut names = BTreeSet::new();
        let mut all_seen = BTreeSet::new();
        for primitive in MontUnguardedPrimitive::ALL {
            assert!(names.insert(primitive.name()), "duplicate {}", primitive.name());
            assert!(!primitive.binding().is_empty());
            assert!(!primitive.text().is_empty());
            assert!(!primitive.obligations().is_empty());
            assert!(!primitive.is_routine_specific());
            all_seen.insert(primitive.name());
            let haystack = format!(
                "{} {} {}",
                primitive.name(),
                primitive.binding(),
                primitive.text()
            )
            .to_lowercase();
            let tokens: BTreeSet<&str> = haystack
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .filter(|token| !token.is_empty())
                .collect();
            for forbidden in [
                "p256", "p384", "p521", "sm2", "deamont", "bignum", "x86",
                "arm", "rax", "rbx", "rcx", "rdx", "rsi", "rdi", "r8", "r9",
            ] {
                assert!(
                    !tokens.contains(forbidden),
                    "primitive {} contains literal key {forbidden}",
                    primitive.name()
                );
            }
        }
        for recipe in [
            MontUnguardedRecipe::mask_carry(),
            MontUnguardedRecipe::conditional_select(),
        ] {
            for primitive in recipe.steps() {
                assert!(all_seen.contains(primitive.name()));
            }
        }
        assert_eq!(MontUnguardedPrimitive::ALL.len(), names.len());
    }

    #[test]
    fn primitive_text_digests_are_pinned() {
        let expected: &[(&str, usize, &str)] = &[
            ("tactic_paren_open", 1, "32ebb1abcc1c601ceb9c4e3c4faba0caa5b85bb98c4f1e6612c40faa528a91c9"),
            ("word_mask_neg_val_identity", 394, "22a9e5fc4ccf363fd72fb6d321ce7879e5f78c16b57e08da572197a80ab092e4"),
            ("real_term_constructors", 400, "ef04cee9a1259cc64aafe29220d7ffd7700e78faf6107066a85edba9c8e04379"),
            ("named_application_predicates", 173, "8e5a9f59e313cbafb22d6943b2d69be0c4ac20191a0bce265574680516f90522"),
            ("ground_val_word_conversion", 192, "9b27ef11f258e8f36d161849f45d14003123e2df9a1d9fb46ed84771d6a425b5"),
            ("ground_arithmetic_reduction", 242, "dc50c52293c529db68dd9b3d7fc26f64b1e34d791d9ce51da7a8700014da224e"),
            ("valword_then_ground_conversion", 177, "b1e6ba2ab9269bdb8663116066e972b3de78083db3f387a5417e8cdca379cad0"),
            ("depth_conversion_normaliser", 55, "cb1e6a8b10b2ccea44931b57268417842774b09811892abee8b56f6f656476fc"),
            ("ground_normal_form_extraction", 52, "6e0ad82353880c2b7d961542864d8b24f6cf40661ddfb1a9423c2a04fc105510"),
            ("ground_add_and_mul", 110, "4d6da586f56b3b7c3f62793f76a26acc62575ff0e41915a656ebe17ff8cd9df5"),
            ("normalise_real_equation", 222, "8933b0bf5aefebc61d99475a57d4454f12b184a51a320104be4100fb733d216f"),
            ("additive_term_split", 131, "b8d78d7b25f4e1edbe9be88ec3009b8e81b71ec69b6272f8408b6b2e7d6d1a35"),
            ("weighted_sum_constructor", 131, "468b2b458a339b667e6cf38c59890b88fafb691f59832c1bd3cb2c1c75626088"),
            ("term_containment_predicate", 171, "2f0b1fe58aac93bea6539d5827dc4613ee1ce7a22fba751dab460f98306fbf7f"),
            ("val_word_occurrence", 76, "bd029b9f656d2a3ae3787a35ef91a7d3bad0938b15da9c5d42eb14495e640373"),
            ("real_equality_theorem_predicate_parenthesised", 110, "a975a1f634a2d65410c3cb0b11da4e606ccd2fe4dc09e64a85d1402b2671db03"),
            ("bitval_factor_recognition", 164, "9844a20576bea807f0fdebae65fb0d725c362569e25aad05c58b38ee8095194c"),
            ("val_word_term_recognition", 157, "152abd963906e67358c640c7b505b0dc54231d44f6b952570c57c16684b172b8"),
            ("bitval_weighted_term_parser", 477, "70a3334218f027da773020362a8bb74ea5d9ea20632cde897cae31fc349fed09"),
            ("word_value_atoms", 327, "eab8c0e4699031910d0447160a0b30e92ee06d986d75bc2c858173ffdace5de4"),
            ("duplicate_free_term_list", 94, "99dfbc0cb31a5d46220c9c82dc1be1ba42344fa42ebbf6ee4af9acfa049b1255"),
            ("limb_value_word_selector", 99, "96fda6918fed26abde28cada3255feb65e7b751eb0325320ac64b9d6b1eb127b"),
            ("word_value_substitution", 229, "3ab4ddea0782dafa35ec852d2feac42b8b394b2509440f3e003a5d4c58ac1c3b"),
            ("limb_weight_extraction", 287, "8944617e6a8f8d6c527d1e473c2ce7169b2d01bb307585fa2a22204ec2199bb8"),
            ("bitval_real_injection", 59, "d2d6c77b51a609032ea335801f9616168a82cb9a6b10cfcc1e37e3c421dc6ce4"),
            ("output_carry_equation_parser", 1344, "c618504fbe562081c9d4e1b1289cb0b607847572393431aa1ab344d508e52469"),
            ("add_carry_equation_parser", 1707, "980930e7aa536d7b684252f52966027b2cdb5fd0b2d411eecc70fee0d93e6272"),
            ("real_subtraction_rearrangement", 123, "347f6653f89f9a887bd0b943f85bc14674719ea3155db097fcf177392f790bed"),
            ("bitval_application_collector", 137, "b7fc7173241d4172581301991e5fc68114232153cb0086bccf6ec2e20f1d8757"),
            ("conditional_condition_collector", 198, "75697ff56888ca775b95c631544665d624709534a36662ea573939ac1ec300ec"),
            ("list_flat_map", 48, "417f8bc2f4ad0595fa150983d257a1d599fdad5157378cd3fb2dd41cf581f745"),
            ("conditional_case_split_theorems", 458, "caaf92ff050ebe52ea8426c6c14d22b592539bae4aeeb99d0efbe28bdeab1997"),
            ("conditional_equation_selection", 617, "6dfd127539a6240dce714b44d2a4789cb3db9d9029bb73516baa48c348bf0683"),
            ("normalised_real_equation_filter", 99, "4a9c6c372b98f46c5a59ba831e71541564ced5f016e4910cfffcd400f92fc74c"),
            ("carry_chain_state_cell", 30, "5080b51b97e91e96d368b9ffc76b29920d680b951b3c5f334111a034ba932cc6"),
            ("goal_limb_decomposition", 507, "1bca0de8002d895e0a10e82d49f10d0e73dc5734a12ae1c649d8732b3c663e69"),
            ("output_word_equation_parser", 639, "67eab86aeb685009e1f12f1d89cfb8d5aa2c63b5e71996aa860856315cb363b4"),
            ("output_limb_mask_and_carry_facts", 1334, "975e9316c8878ed9fed7ec904d220c8b0b7932f4178d2b8ecf821d9311f825cf"),
            ("add_word_equation_parser", 293, "f013d59bc1da67a854eadc97bb6abebd409baa6d8be183cd03ca1764dca95092"),
            ("carry_chain_reconstruction", 821, "ee5a0d400339eaf8cdf29af7ffd01259d58091556636131e4d7eca4903420f6b"),
            ("pre_correction_expression_e1", 1323, "299bbf0427895096199f461084d9a6c05482c312356278531513f4350058e636"),
            ("post_correction_expression_e2", 1357, "c09c86691f5301c9b9e6531c30e9ba4b2f17cc229a3a5d915cf4dc4e0873fa0d"),
            ("correction_ground_relations", 1000, "58ffe89b132fca7f8733f533ef1b13a386ce366eaeabe91035593a937ccb8165"),
            ("correction_upper_bound_lemma", 460, "ee7e9e368b7a04523163bea8920a830abec6f9766834714e61c45d124b98ba62"),
            ("correction_upper_bound_application", 446, "f189d695884d7301996f4f764ad46cfdd8047b08c4579b3dee94e59e855c185a"),
            ("correction_bit_equality_lemma", 495, "288de057ec5a08893f974c3a5122d45211a1a733e21d47ab266a4e71dfc72ceb"),
            ("correction_bit_equality_application", 421, "880849b23402676a3df8b2f3e739a11e2fe082e0f8e45c34ef0ac7cc930178c9"),
            ("correction_absorbs_bit_lemma", 355, "d549f9a6c4eb2c464e19a14201281e841ab5dc0dca8509883fe286e3b5d553b9"),
            ("correction_absorbs_bit_application", 704, "5ad6e3c9a326ec8be07c83cf13628cbb3faa168b654e802b637ef99eb3c17d3e"),
            ("carry_chain_state_lookup", 169, "e554ecfd5ac96cc6ba831c768094edb0f32639c45d336a8a49d2699d8f7b0392"),
            ("drop_correction_bit_congruence_lemma", 843, "06e748067c2e0815d41281b9a950f554ef0d2689acbcc5cc91929783197ab716"),
            ("quotient_integer_goal_swap", 1071, "01837b4f0080f0458bf5e942aae7a4093aff36a4943a57acb663cf606d8b9d33"),
            ("mask_congruence_rewrite", 269, "c672924f3f34c0c9dfb69976c354694350a2e8706691c311e06afc4604bb4977"),
            ("mask_congruence_case_split", 135, "db9bfb2e2450a8255b1651ae2a01f9b66dbcde00045093e4b96eb33c03bd6b1b"),
            ("mask_tactic_dispatch", 95, "ba3f3c54e13b56a6638890a1e67dfa28e33c289942b182c2528a726b31abe875"),
            ("mod_unique_inverse_closure_mask", 409, "7ecbb16929e0af5f05280168bc2e0725f2a3e867ab082cba1705b23301edf3b8"),
            ("mask_final_bound_and_congruence", 107, "f1e14f6e4100e5677efde5bca4122891868a47e068be93f5040ef778c5bc3b28"),
            ("mask_body_application", 4, "230d8358dc8e8890b4c58deeb62912ee2f20357ae92a5cc861b98e68fe31acb5"),
            ("tactic_paren_close_mask", 2, "fafba0527c3953c4b6e0e5b5739ba83612f8053bcdc9466730193cd1d590b408"),
            ("word_value_upper_bound", 197, "f18788130efcdf74445c2c1e78e1329638bd17f18e351ea5bc2ec7d0f8d7895f"),
            ("bitval_upper_bound", 94, "06c0ef0932eaba2d55d08e0c5fda7d7185b159c02ca7d3f8b8bcd0597d9dd0c5"),
            ("word_value_bound_instantiation", 184, "3b163d4642578167b25725386f795ad904e373863ecd107996c2eb8d4edacda7"),
            ("real_equality_theorem_predicate_bare", 107, "f47d558745add083df720c03d4a50a543e089b0efe0f81f3f0f3b87153881233"),
            ("conditional_value_and_bit_bounds", 353, "81693bc8064cef7aed9983e6fedbc2dee03cdd3b4e4fc2598d6f67d9287792d1"),
            ("conditional_bound_goal_setup", 227, "05d9133a2ef066b2c51a6e67cbc37931ec419eef92b15f66ecd4c8ff3b85b093"),
            ("conditional_bound_finish", 393, "3f6e752f7a96f26c150a00a9731afa7bd1ea7fcff6f4acb7f748fee3a5f7fdc1"),
            ("conditional_bound_case_split", 143, "8d836a6992d028c7cfd407d0f66827af953d470837fcccf316f094353903b792"),
            ("conditional_congruence_setup", 496, "0821964f3defad7d0af048795286773d4f473ade062fb3459f1b22c228eeee7e"),
            ("conditional_congruence_rewrite", 607, "238f1b09e3268a0c4061f7b80c9103421a4ad0eda184098fbc8c29e3ac1c20d1"),
            ("conditional_congruence_case_split", 357, "57f52c16a238aebf05c43640b787e61aa9c64fc57d20d4ec8fcab748ac193211"),
            ("conditional_tactic_dispatch", 248, "5b51db45c9e0082facc12169489cf63a8c914d8f40e9b4c6af523d243824dc38"),
            ("mod_unique_inverse_closure_conditional", 391, "cd7fc653489ef6c0aec6377e7b1befaaf89951c0d53cba63eef80247db6c3c82"),
            ("conditional_final_bound_and_congruence", 104, "d5c4253258507babbe0b4bf76814fbc60aa36fb1e206ede9530725202a0f9622"),
            ("tactic_paren_close_conditional", 1, "ba5ec51d07a4ac0e951608704431d59a02b21a4e951acc10505a8dc407c501ee"),
        ];
        let by_name: BTreeSet<&'static str> =
            MontUnguardedPrimitive::ALL.iter().map(|p| p.name()).collect();
        assert_eq!(expected.len(), by_name.len());
        for primitive in MontUnguardedPrimitive::ALL {
            let (_, bytes, digest) = expected
                .iter()
                .find(|(name, _, _)| *name == primitive.name())
                .unwrap_or_else(|| panic!("missing digest for {}", primitive.name()));
            assert_eq!(primitive.text().len(), *bytes, "{}", primitive.name());
            assert_eq!(
                sha256_hex(primitive.text().as_bytes()),
                *digest,
                "{}",
                primitive.name()
            );
        }
    }

    #[test]
    fn mask_algebra_primitives_render_their_exact_expected_text() {
        assert!(MontUnguardedPrimitive::MaskWordIdentity
            .text()
            .starts_with("let mask_val = prove\n"));
        assert!(MontUnguardedPrimitive::MaskWordIdentity
            .text()
            .ends_with("  BITVAL_CLAUSES; REAL_MUL_RZERO; REAL_MUL_RID]) in\n"));
        assert!(MontUnguardedPrimitive::MaskWordIdentity
            .text()
            .contains("&(val(word_and x (word_neg (word(bitval p))))):real = &(val x) * &(bitval p)"));
        assert!(MontUnguardedPrimitive::MaskWordIdentity
            .text()
            .contains("&(val(word_and (word_neg (word(bitval p))) x)):real = &(val x) * &(bitval p)"));
        assert_eq!(
            MontUnguardedPrimitive::LowRule.text(),
            "let low_rule = prove\n (`!x y z:real. x + y = z ==> y = z - x`,\n  REPEAT GEN_TAC THEN DISCH_TAC THEN ASM_REAL_ARITH_TAC) in\n"
        );
        assert_eq!(
            MontUnguardedPrimitive::BitvalReal.text(),
            "let bitval_real bv = mk_comb(ron, mk_comb(bitvalc, bv)) in\n"
        );
        assert_eq!(
            MontUnguardedPrimitive::GroundBinops.text(),
            "let gadd a b = reduce_ground (mk_binop rop_add a b) in\nlet gmul a b = reduce_ground (mk_binop rop_mul a b) in\n"
        );
    }

    #[test]
    fn conditional_selection_primitives_render_their_exact_expected_text() {
        assert!(MontUnguardedPrimitive::VubGen
            .text()
            .contains("&(val(a:N word)):real <= &2 pow dimindex(:N) - &1"));
        assert!(MontUnguardedPrimitive::Bub
            .text()
            .contains("&(bitval b):real <= &1"));
        assert!(MontUnguardedPrimitive::SelectFor
            .text()
            .starts_with("let select_for s asl =\n"));
        assert!(MontUnguardedPrimitive::SelectFor
            .text()
            .contains("close_sel (sel @ extra) in\n  close_sel sel0 in\n"));
        assert!(MontUnguardedPrimitive::CaseEqsFor
            .text()
            .starts_with("let case_eqs_for conds asl2 =\n"));
        assert!(MontUnguardedPrimitive::ConditionalBoundsFor
            .text()
            .contains("(SPEC (rand t) bub)) bterms in"));
    }

    #[test]
    fn weighted_carry_chain_primitives_render_their_exact_expected_text() {
        assert!(MontUnguardedPrimitive::ParseOutRaw
            .text()
            .starts_with("let parse_out_raw th target_out =\n"));
        assert!(MontUnguardedPrimitive::ParseOutRaw
            .text()
            .contains("(u_word, coeff_out, cvar_out, List.rev !bits, List.rev !consts, th) in"));
        assert!(MontUnguardedPrimitive::ParseAddRaw
            .text()
            .starts_with("let parse_add_raw th u_word =\n"));
        assert!(MontUnguardedPrimitive::MaskCarryAddChain
            .text()
            .contains("for i = nlimb - 1 downto 0 do"));
        assert!(MontUnguardedPrimitive::MaskCarryUExpression
            .text()
            .contains("let e1_lhs = mk_binop rop_add goal_lhs (mk_binop rop_mul pow2_out c_last_val) in"));
        assert!(MontUnguardedPrimitive::MaskCarryE2Expression
            .text()
            .contains("let pow2_add = gmul wt_last_a co_last_a in"));
    }

    #[test]
    fn correction_bound_primitives_render_their_exact_expected_text() {
        assert!(MontUnguardedPrimitive::MaskCorrectionRelations
            .text()
            .contains("let c_plus_p = prove(mk_eq(mk_binop rop_add c_term p_real, pow2_out),"));
        assert!(MontUnguardedPrimitive::MaskCorrectionArithLemma
            .text()
            .contains("==> T < P`,"));
        assert!(MontUnguardedPrimitive::MaskCorrectionBitLemma
            .text()
            .contains("==> &(bitval cc) = &(bitval bb)`,"));
        assert!(MontUnguardedPrimitive::MaskCorrectionTaddLemma
            .text()
            .contains("==> tt + pp * &(bitval bb) = uu`,"));
        assert!(MontUnguardedPrimitive::MaskCorrectionTaddApp
            .text()
            .contains("chain_state := Some (goal_lhs, u_expr, bvar, p_num_real, p_nonzero, tadd_th);"));
    }

    #[test]
    fn congruence_closure_primitives_render_their_exact_expected_text() {
        assert!(MontUnguardedPrimitive::CongruenceDropLemma
            .text()
            .contains("==> (integer((p2v * tv - av) / pv) <=> integer((p2v * uv - av) / pv))`,"));
        assert!(MontUnguardedPrimitive::MaskCongGoalSwap
            .text()
            .contains("drop_cong_lemma"));
        assert!(MontUnguardedPrimitive::ModUniqueInverseMask
            .text()
            .contains("REWRITE_TAC[INVERSE_MOD_RMUL_EQ; COPRIME_REXP; COPRIME_2] THEN"));
        assert!(MontUnguardedPrimitive::ModUniqueInverseConditional
            .text()
            .contains("REWRITE_TAC[INVERSE_MOD_RMUL_EQ; COPRIME_REXP; COPRIME_2] THEN"));
        assert!(MontUnguardedPrimitive::MaskBodyDispatch
            .text()
            .contains("TAUT `(((@B@) ==> (@Q@)) /\\ (@B@)) ==> (@Q@)`"));
    }

    #[test]
    fn rendering_substitutes_decoded_bindings_and_matches_history() {
        let bindings = MontUnguardedBindings::from_decoded("p_256", 256, "a");
        assert_eq!(
            bindings.mask_goal,
            "(t < p_256 /\\ (2 EXP 256 * t == a) (mod p_256))"
        );
        assert_eq!(
            bindings.mask_quotient,
            "(t = (inverse_mod p_256 (2 EXP 256) * a) MOD p_256)"
        );
        let mask = MontUnguardedRecipe::mask_carry().render(&bindings);
        let cond = MontUnguardedRecipe::conditional_select().render(&bindings);
        for placeholder in ["@M@", "@F@", "@A@", "@B@", "@Q@"] {
            assert!(!mask.contains(placeholder), "{placeholder}");
            assert!(!cond.contains(placeholder), "{placeholder}");
        }
        assert!(mask.contains("mk_small_numeral 256"));
        assert!(mask.contains("REWRITE_TAC[p_256]"));
        assert!(cond.contains("REWRITE_TAC[p_256]"));
        assert_eq!(mask.len(), 22742);
        assert_eq!(sha256_hex(mask.as_bytes()), "714342dcffad2c2d51dbbe6be57a4b5ab7221117ab848a97bd5ae5aa0b140806");
        assert_eq!(cond.len(), 6484);
        assert_eq!(sha256_hex(cond.as_bytes()), "23160d19165315ff016f998107470202c2db5d70d66e99a9d880725db2f596b0");
    }
}
