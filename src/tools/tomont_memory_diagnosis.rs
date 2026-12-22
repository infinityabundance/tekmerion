//! `tomont_memory_diagnosis` — per-phase memory diagnosis harness.
//!
//! Native Rust port of `tools/tomont_memory_diagnosis.py`. The phase-answer
//! marker patching, TEK_MEM/TEK_OBJ parsing, RSS stage attribution and
//! parse-only report path are native; capture mode invokes the same shell
//! scripts/emitter as the Python harness (never Python) and never reads a
//! pinned answer's text. **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::tools::gov_util;
use crate::tools::measurement_util::{
    abs_norm, default_root, py_float_repr, read_json_str_py_loose, rel_to, sha256_bytes,
    sha256_file, write_text_atomic, PValue,
};
use crate::tools::rss_sampler;

pub const COMPILE_OCAMLPARAM: &str = "_,linscan=1,nodynlink=1,compact=1";

pub fn apply_compile_memory_policy(env: &mut BTreeMap<String, String>) {
    let existing = env
        .get("OCAMLPARAM")
        .map(|value| value.trim().to_string())
        .unwrap_or_default();
    let value = if existing.is_empty() {
        COMPILE_OCAMLPARAM.to_string()
    } else {
        format!("{existing},{COMPILE_OCAMLPARAM}")
    };
    env.insert("OCAMLPARAM".to_string(), value);
}

pub const LIB_FILES_BY_ARCH_ARM: &[&str] = &[
    "x25_prelude_arm.cmi",
    "x25_prelude_arm.cmx",
    "x25_prelude_arm.ml",
    "x25_prelude_arm.o",
    "x25_defs.cmi",
    "x25_defs.cmx",
    "x25_defs.ml",
    "x25_defs.o",
];
pub const LIB_FILES_BY_ARCH_X86: &[&str] = &[
    "x25_prelude_x86.cmi",
    "x25_prelude_x86.cmx",
    "x25_prelude_x86.ml",
    "x25_prelude_x86.o",
    "x25_defs.cmi",
    "x25_defs.cmx",
    "x25_defs.ml",
    "x25_defs.o",
];

pub const CSAT_MARK_OLD: &str = r#"let csat_mark (label : string) : tactic =
  fun g ->
    if !csat_mark_enabled then
      Printf.printf "PHASE_MARK %s %d\n%!" label (!csat_mark_reader ());
    ALL_TAC g"#;
pub const CSAT_MARK_NEW: &str = r#"let csat_mark (label : string) : tactic =
  fun g ->
    if !csat_mark_enabled then begin
      Printf.printf "PHASE_MARK %s %d\n%!" label (!csat_mark_reader ());
      Tek_mem_probe.mark_tac ("phase:" ^ label) g
    end else ALL_TAC g"#;

pub const CSAT_MARK_AT_OLD: &str = r#"let csat_mark_at label =
  (if !csat_mark_enabled then
     Printf.printf "PHASE_MARK %s %d\n%!" label (!csat_mark_reader ()))"#;
pub const CSAT_MARK_AT_NEW: &str = r#"let csat_mark_at label =
  (if !csat_mark_enabled then begin
     Printf.printf "PHASE_MARK %s %d\n%!" label (!csat_mark_reader ());
     Tek_mem_probe.stage label
   end)"#;

pub const CSAT_MARK_GOAL_OLD: &str = r#"let csat_mark_goal (label : string) : tactic =
  fun (asl,w) ->
    (csat_mark_size label w; ALL_TAC (asl,w))"#;
pub const CSAT_MARK_GOAL_NEW: &str = r#"let csat_mark_goal (label : string) : tactic =
  fun (asl,w) ->
    (csat_mark_size label w; Tek_mem_probe.mark_tac label (asl,w))"#;

pub const DECODED_OLD: &str = r#"let BRIDGE_FWD_MONT_DECODED_TAC exp pth : tactic =
  let _ = exp in
  RULE_ASSUM_TAC(REWRITE_RULE [REAL_OF_NUM_CLAUSES; REAL_BITVAL_NOT;
                              ADD_CLAUSES; VAL_WORD_BITVAL]) THEN
  BRIDGE_REWRITE_MODULUS pth THEN
  fwd_factor_rewrite_tac THEN
  BRIDGE_CANON_ZERO_SELECT_TAC THEN
  REWRITE_TAC[FWD_WORD_FLAG_TRUE] THEN
  BRIDGE_SPLIT_CONDITIONS_KEEP_TAC THEN
  RULE_ASSUM_TAC BRIDGE_ALG_NORM_ASSUM THEN
  BRIDGE_DECIDE_BITVALS_TAC THEN
  RULE_ASSUM_TAC (CONV_RULE REAL_TO_INT_CONV) THEN
  RULE_ASSUM_TAC fwd_norm_th THEN
  RULE_ASSUM_TAC (REWRITE_RULE FWD_WORD_CMP_RULES) THEN
  REWRITE_TAC FWD_WORD_CMP_RULES THEN
  BRIDGE_DECIDE_BITVALS_TAC THEN
  RULE_ASSUM_TAC fwd_norm_th THEN
  fwd_close_branch_tac"#;
pub const DECODED_NEW: &str = r#"let BRIDGE_FWD_MONT_DECODED_TAC exp pth : tactic =
  let _ = exp in
  Tek_mem_probe.mark_tac "bridge:decoded:entry" THEN
  RULE_ASSUM_TAC(REWRITE_RULE [REAL_OF_NUM_CLAUSES; REAL_BITVAL_NOT;
                              ADD_CLAUSES; VAL_WORD_BITVAL]) THEN
  Tek_mem_probe.mark_tac "bridge:decoded:premod" THEN
  BRIDGE_REWRITE_MODULUS pth THEN
  Tek_mem_probe.mark_tac "bridge:decoded:modulus" THEN
  fwd_factor_rewrite_tac THEN
  Tek_mem_probe.mark_tac "bridge:decoded:factor" THEN
  BRIDGE_CANON_ZERO_SELECT_TAC THEN
  Tek_mem_probe.mark_tac "bridge:decoded:canon" THEN
  REWRITE_TAC[FWD_WORD_FLAG_TRUE] THEN
  Tek_mem_probe.mark_tac "bridge:decoded:flag" THEN
  BRIDGE_SPLIT_CONDITIONS_KEEP_TAC THEN
  Tek_mem_probe.mark_tac "bridge:decoded:split" THEN
  RULE_ASSUM_TAC BRIDGE_ALG_NORM_ASSUM THEN
  Tek_mem_probe.mark_tac "bridge:decoded:norm_assum" THEN
  BRIDGE_DECIDE_BITVALS_TAC THEN
  Tek_mem_probe.mark_tac "bridge:decoded:bitvals1" THEN
  RULE_ASSUM_TAC (CONV_RULE REAL_TO_INT_CONV) THEN
  Tek_mem_probe.mark_tac "bridge:decoded:real2int" THEN
  RULE_ASSUM_TAC fwd_norm_th THEN
  Tek_mem_probe.mark_tac "bridge:decoded:norm1" THEN
  RULE_ASSUM_TAC (REWRITE_RULE FWD_WORD_CMP_RULES) THEN
  Tek_mem_probe.mark_tac "bridge:decoded:cmp_assum" THEN
  REWRITE_TAC FWD_WORD_CMP_RULES THEN
  Tek_mem_probe.mark_tac "bridge:decoded:cmp_goal" THEN
  BRIDGE_DECIDE_BITVALS_TAC THEN
  Tek_mem_probe.mark_tac "bridge:decoded:bitvals2" THEN
  RULE_ASSUM_TAC fwd_norm_th THEN
  Tek_mem_probe.mark_tac "bridge:decoded:norm2" THEN
  Tek_mem_probe.mark_tac "bridge:decoded:close" THEN
  fwd_close_branch_tac"#;

pub const PROPAGATE_OLD: &str = "    let changed = ref false in\n    let tbl' = List.fold_left (fun tbl (th,form) ->\n        fwd_try_row tbl th form changed) tbl rows in";
pub const PROPAGATE_NEW: &str = "    let changed = ref false in\n    Tek_mem_probe.trace_stage (Printf.sprintf \"bridge:propagate:%d:before\" it);\n    let tbl' = List.fold_left (fun tbl (th,form) ->\n        fwd_try_row tbl th form changed) tbl rows in\n    Tek_mem_probe.trace_stage (Printf.sprintf \"bridge:propagate:%d:after\" it);";
pub const PROVE_BOUND_OLD: &str = "let fwd_prove_bound atom ths side v =\n  let goal = fwd_bound_tgt atom side v in\n  let th = fwd_prove_imps \"fwd_prove_bound\" ths goal in";
pub const PROVE_BOUND_NEW: &str = "let fwd_prove_bound atom ths side v =\n  let goal = fwd_bound_tgt atom side v in\n  Tek_mem_probe.trace_stage (Printf.sprintf \"bridge:prove_bound:%d:%d:entry\" side (List.length ths));\n  let th = fwd_prove_imps \"fwd_prove_bound\" ths goal in\n  Tek_mem_probe.trace_stage (Printf.sprintf \"bridge:prove_bound:%d:%d:exit\" side (List.length ths));";

pub fn solve_trace_patches() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        (
            "trace_unit_elim",
            "        let residual = fwd_unit_elim target_form row_forms free_atoms in",
            "        Tek_mem_probe.trace_stage \"bridge:solve_residual:unit_elim_entry\";\n        let residual = fwd_unit_elim target_form row_forms free_atoms in\n        Tek_mem_probe.trace_stage \"bridge:solve_residual:unit_elim_done\";",
        ),
        (
            "trace_bad_nonempty",
            "          let progressed = ref false in",
            "          Tek_mem_probe.trace_stage (Printf.sprintf \"bridge:solve_residual:bad_nonempty:%d\" (List.length bad));\n          let progressed = ref false in",
        ),
        (
            "trace_force_atom",
            "              match fwd_try_force_atom !rows_acc !tbl_ref a 6 with",
            "              Tek_mem_probe.trace_stage (Printf.sprintf \"bridge:solve_residual:force_atom:entry:%d\" (List.length !rows_acc));\n              match fwd_try_force_atom !rows_acc !tbl_ref a 6 with",
        ),
        (
            "trace_progressed",
            "          if !progressed then begin",
            "          Tek_mem_probe.trace_stage (Printf.sprintf \"bridge:solve_residual:progressed:%d:%d\" (if !progressed then 1 else 0) (List.length !rows_acc));\n          if !progressed then begin",
        ),
        (
            "trace_try_tight_call",
            "            let tb' = try_tight_bounds !rows_acc !tbl_ref in\n            solve_residual !rows_acc !forced_acc tb'",
            "            Tek_mem_probe.trace_stage (Printf.sprintf \"bridge:solve_residual:try_tight:entry:%d\" (List.length !rows_acc));\n            let tb' = try_tight_bounds !rows_acc !tbl_ref in\n            Tek_mem_probe.trace_stage \"bridge:solve_residual:try_tight:exit\";\n            solve_residual !rows_acc !forced_acc tb'",
        ),
        (
            "trace_try_tight_bounds",
            "let try_tight_bounds rows_acc tb =",
            "let try_tight_bounds rows_acc tb =\n  Tek_mem_probe.trace_stage (Printf.sprintf \"bridge:tight:entry:%d\" (List.length rows_acc));",
        ),
        (
            "trace_tight_force_bound",
            "                  match fwd_try_force_bound rows_acc !tb target 1 cand 8 with",
            "                  Tek_mem_probe.trace_stage (Printf.sprintf \"bridge:tight:force_bound:entry:%d\" (List.length rows_acc));\n                  match fwd_try_force_bound rows_acc !tb target 1 cand 8 with",
        ),
        (
            "trace_try_val",
            "  let try_val v =\n    let goal = mk_eq(target, bridge_int_lit v) in\n    try\n      let th = fwd_prove_imps \"fwd_try_force_atom\" ths goal in\n      Some (List.fold_left (fun acc h -> MP acc h) th ths)\n    with Failure s ->\n      if fwd_has_prefix \"FWD_ARITH_GUARD\" s then raise (Failure s) else None in",
            "  let try_val v =\n    let goal = mk_eq(target, bridge_int_lit v) in\n    Tek_mem_probe.trace_stage (Printf.sprintf \"bridge:force_atom:prove:entry:%d\" (List.length ths));\n    try\n      let th = fwd_prove_imps \"fwd_try_force_atom\" ths goal in\n      Tek_mem_probe.trace_stage \"bridge:force_atom:prove:exit\";\n      Some (List.fold_left (fun acc h -> MP acc h) th ths)\n    with Failure s ->\n      if fwd_has_prefix \"FWD_ARITH_GUARD\" s then raise (Failure s) else None in",
        ),
        (
            "trace_force_bound_prove",
            "  let goal = if side = 0 then BRIDGE_INT_LE (bridge_int_lit v) target\n             else BRIDGE_INT_LE target (bridge_int_lit v) in\n  try\n    let th = fwd_prove_imps \"fwd_try_force_bound\" ths goal in",
            "  Tek_mem_probe.trace_stage (Printf.sprintf \"bridge:force_bound:prove:entry:%d:%d:%d\" side (List.length ths) max_rows);\n  let goal = if side = 0 then BRIDGE_INT_LE (bridge_int_lit v) target\n             else BRIDGE_INT_LE target (bridge_int_lit v) in\n  try\n    let th = fwd_prove_imps \"fwd_try_force_bound\" ths goal in\n    Tek_mem_probe.trace_stage (Printf.sprintf \"bridge:force_bound:prove:exit:%d\" side);",
        ),
        (
            "trace_update_tbl_lo",
            "        let lo_th = let imp = fwd_prove_imps \"update_tbl_eq\" [eqth] lo_goal in\n          MP imp eqth in",
            "        Tek_mem_probe.trace_stage \"bridge:update_tbl:lo:entry\";\n        let lo_th = let imp = fwd_prove_imps \"update_tbl_eq\" [eqth] lo_goal in\n          MP imp eqth in\n        Tek_mem_probe.trace_stage \"bridge:update_tbl:lo:exit\";",
        ),
        (
            "trace_update_tbl_hi",
            "        let hi_th = let imp = fwd_prove_imps \"update_tbl_eq\" [eqth] hi_goal in\n          MP imp eqth in",
            "        Tek_mem_probe.trace_stage \"bridge:update_tbl:hi:entry\";\n        let hi_th = let imp = fwd_prove_imps \"update_tbl_eq\" [eqth] hi_goal in\n          MP imp eqth in\n        Tek_mem_probe.trace_stage \"bridge:update_tbl:hi:exit\";",
        ),
        (
            "trace_split_node",
            "                                 split_req := Some (a, lo_th, hi_th);\n                                 failwith \"FWD_SPLIT_BLOCKED\"",
            "                                 Tek_mem_probe.trace_stage \"bridge:split:node\";\n                                 split_req := Some (a, lo_th, hi_th);\n                                 failwith \"FWD_SPLIT_BLOCKED\"",
        ),
    ]
}

pub fn bridge_stage_patches() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        (
            "bridge_entry",
            "  let (w_int_tm, w_eq_int_th) = fwd_expand_bignum_int w_num in",
            "  let (w_int_tm, w_eq_int_th) = fwd_expand_bignum_int w_num in\n  let () = Tek_mem_probe.stage_terms \"bridge:entry\"\n    (w :: List.map (fun (_,th) -> concl th) asl) in",
        ),
        (
            "bridge_atoms",
            "  let tbl0 = fwd_initial_tbl atoms in",
            "  let tbl0 = fwd_initial_tbl atoms in\n  let () = Tek_mem_probe.stage_terms \"bridge:atoms\"\n    (w :: List.map (fun (_,th) -> concl th) asl) in",
        ),
        (
            "bridge_propagated",
            "      let tbl = fwd_propagate rows tbl0 in",
            "      let tbl = fwd_propagate rows tbl0 in\n      let () = Tek_mem_probe.stage_terms \"bridge:propagated\"\n        (w :: List.map (fun (_,th) -> concl th) asl) in",
        ),
        (
            "solve_residual",
            "      let rec solve_residual rows_acc forced_acc tbl_acc =",
            "      let tek_solve_iter = ref 0 in\n      let rec solve_residual rows_acc forced_acc tbl_acc =\n        incr tek_solve_iter;\n        let () = Tek_mem_probe.stage_terms\n          (Printf.sprintf \"bridge:solve_residual:%d\" !tek_solve_iter)\n          (w :: List.map (fun (th,_) -> concl th) rows_acc\n             @ List.map (fun (_,th) -> concl th) asl) in",
        ),
        (
            "before_linear",
            "      let weights = fwd_solve_linear goal_form row_forms in",
            "      let () = Tek_mem_probe.stage_terms \"bridge:before_linear\"\n        (w :: List.map (fun (th,_) -> concl th) rows_plus) in\n      let weights = fwd_solve_linear goal_form row_forms in",
        ),
        (
            "combined",
            "      let combined = fwd_combine_theorems rows_plus weights in",
            "      let combined = fwd_combine_theorems rows_plus weights in\n      let () = Tek_mem_probe.stage_terms \"bridge:combined\"\n        (w :: concl combined :: List.map (fun (th,_) -> concl th) rows_plus) in",
        ),
        (
            "before_cert",
            "      let imp = try fwd_prove_imps \"fwd_final_certificate\" [combined] want_int_tm",
            "      let () = Tek_mem_probe.stage_terms \"bridge:before_cert\"\n        [want_int_tm; w] in\n      let imp = try fwd_prove_imps \"fwd_final_certificate\" [combined] want_int_tm",
        ),
        (
            "after_cert",
            "      let want_int_th = MP imp combined in",
            "      let want_int_th = MP imp combined in\n      let () = Tek_mem_probe.stage_terms \"bridge:after_cert\"\n        [concl want_int_th; w] in",
        ),
        (
            "before_lt",
            "      let lt_int = fwd_prove_w_lt_p rows tbl_final atoms forbidden w_int_tm pnum in",
            "      let () = Tek_mem_probe.stage_terms \"bridge:before_lt\"\n        [w_int_tm; w] in\n      let lt_int = fwd_prove_w_lt_p rows tbl_final atoms forbidden w_int_tm pnum in",
        ),
        (
            "after_lt",
            "      let lt_int' = REWRITE_RULE[GSYM w_eq_int_th] lt_int in",
            "      let lt_int' = REWRITE_RULE[GSYM w_eq_int_th] lt_int in\n      let () = Tek_mem_probe.stage_terms \"bridge:after_lt\"\n        [concl lt_int'; w] in",
        ),
        (
            "bridge_done",
            "  ACCEPT_TAC final_th (asl,w)",
            "  let () = Tek_mem_probe.stage_terms \"bridge:done\"\n    [concl final_th; w] in\n  ACCEPT_TAC final_th (asl,w)",
        ),
    ]
}

pub fn legacy_anchors() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        (
            "trace_prove_bound",
            "let fwd_prove_bound atom ths side v =\n  let goal = fwd_bound_tgt atom side v in\n  let th = prove(bridge_mk_imps ths goal, INT_ARITH_TAC) in",
            "let fwd_prove_bound atom ths side v =\n  let goal = fwd_bound_tgt atom side v in\n  Tek_mem_probe.trace_stage (Printf.sprintf \"bridge:prove_bound:%d:%d:entry\" side (List.length ths));\n  let th = prove(bridge_mk_imps ths goal, INT_ARITH_TAC) in\n  Tek_mem_probe.trace_stage (Printf.sprintf \"bridge:prove_bound:%d:%d:exit\" side (List.length ths));",
        ),
        (
            "trace_try_val",
            "  let try_val v =\n    let goal = mk_eq(target, bridge_int_lit v) in\n    try\n      let th = prove(bridge_mk_imps ths goal, INT_ARITH_TAC) in\n      Some (List.fold_left (fun acc h -> MP acc h) th ths)\n    with Failure _ -> None in",
            "  let try_val v =\n    let goal = mk_eq(target, bridge_int_lit v) in\n    Tek_mem_probe.trace_stage (Printf.sprintf \"bridge:force_atom:prove:entry:%d\" (List.length ths));\n    try\n      let th = prove(bridge_mk_imps ths goal, INT_ARITH_TAC) in\n      Tek_mem_probe.trace_stage \"bridge:force_atom:prove:exit\";\n      Some (List.fold_left (fun acc h -> MP acc h) th ths)\n    with Failure _ -> None in",
        ),
        (
            "trace_force_bound_prove",
            "  let goal = if side = 0 then BRIDGE_INT_LE (bridge_int_lit v) target\n             else BRIDGE_INT_LE target (bridge_int_lit v) in\n  try\n    let th = prove(bridge_mk_imps ths goal, INT_ARITH_TAC) in",
            "  Tek_mem_probe.trace_stage (Printf.sprintf \"bridge:force_bound:prove:entry:%d:%d:%d\" side (List.length ths) max_rows);\n  let goal = if side = 0 then BRIDGE_INT_LE (bridge_int_lit v) target\n             else BRIDGE_INT_LE target (bridge_int_lit v) in\n  try\n    let th = prove(bridge_mk_imps ths goal, INT_ARITH_TAC) in\n    Tek_mem_probe.trace_stage (Printf.sprintf \"bridge:force_bound:prove:exit:%d\" side);",
        ),
        (
            "trace_update_tbl_lo",
            "        let lo_th = let imp = prove(bridge_mk_imps [eqth] lo_goal, INT_ARITH_TAC) in\n          MP imp eqth in",
            "        Tek_mem_probe.trace_stage \"bridge:update_tbl:lo:entry\";\n        let lo_th = let imp = prove(bridge_mk_imps [eqth] lo_goal, INT_ARITH_TAC) in\n          MP imp eqth in\n        Tek_mem_probe.trace_stage \"bridge:update_tbl:lo:exit\";",
        ),
        (
            "trace_update_tbl_hi",
            "        let hi_th = let imp = prove(bridge_mk_imps [eqth] hi_goal, INT_ARITH_TAC) in\n          MP imp eqth in",
            "        Tek_mem_probe.trace_stage \"bridge:update_tbl:hi:entry\";\n        let hi_th = let imp = prove(bridge_mk_imps [eqth] hi_goal, INT_ARITH_TAC) in\n          MP imp eqth in\n        Tek_mem_probe.trace_stage \"bridge:update_tbl:hi:exit\";",
        ),
        (
            "before_cert",
            "      let imp = try prove(bridge_mk_imps [combined] want_int_tm, INT_ARITH_TAC)",
            "      let () = Tek_mem_probe.stage_terms \"bridge:before_cert\"\n        [want_int_tm; w] in\n      let imp = try prove(bridge_mk_imps [combined] want_int_tm, INT_ARITH_TAC)",
        ),
    ]
}

fn replace_once(text: &str, old: &str, new: &str, what: &str) -> Result<(String, PValue), String> {
    let count = text.matches(old).count();
    if count != 1 {
        return Err(format!(
            "patch: expected 1 occurrence for {what}, got {count}"
        ));
    }
    Ok((
        text.replacen(old, new, 1),
        PValue::obj(vec![
            ("what", PValue::str(what)),
            ("count", PValue::Int(count as i64)),
        ]),
    ))
}

fn replace_once_compat(
    text: &str,
    old: &str,
    new: &str,
    what: &str,
) -> Result<(String, PValue), String> {
    let count = text.matches(old).count();
    if count == 1 {
        return Ok((
            text.replacen(old, new, 1),
            PValue::obj(vec![
                ("what", PValue::str(what)),
                ("count", PValue::Int(count as i64)),
            ]),
        ));
    }
    if let Some((_, lold, lnew)) = legacy_anchors()
        .into_iter()
        .find(|(name, _, _)| *name == what)
    {
        if count == 0 {
            let lcount = text.matches(lold).count();
            if lcount != 1 {
                return Err(format!(
                    "patch: expected 1 occurrence for {what} (or legacy), got {count}/{lcount}"
                ));
            }
            return Ok((
                text.replacen(lold, lnew, 1),
                PValue::obj(vec![
                    ("what", PValue::str(what)),
                    ("count", PValue::Int(lcount as i64)),
                ]),
            ));
        }
    }
    Err(format!(
        "patch: expected 1 occurrence for {what}, got {count}"
    ))
}

struct SimMatch {
    start: usize,
    end: usize,
    tactic: String,
    execth: String,
    anums: String,
    last: String,
}

fn find_sim_matches(text: &str) -> Vec<SimMatch> {
    let bytes = text.as_bytes();
    let mut matches = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let starts_with_prefix = bytes[i..].starts_with(b"TEKMERION_ARM_ACCSTEPS_TAC");
        let starts_plain = bytes[i..].starts_with(b"ARM_ACCSTEPS_TAC");
        let (tactic, tactic_len) = if starts_with_prefix {
            (
                "TEKMERION_ARM_ACCSTEPS_TAC",
                "TEKMERION_ARM_ACCSTEPS_TAC".len(),
            )
        } else if starts_plain {
            ("ARM_ACCSTEPS_TAC", "ARM_ACCSTEPS_TAC".len())
        } else {
            i += 1;
            continue;
        };
        // Avoid matching a plain prefix in the middle of TEKMERION_ARM_ACCSTEPS_TAC.
        if starts_plain
            && i >= "TEKMERION_".len()
            && &bytes[i - "TEKMERION_".len()..i] == b"TEKMERION_"
        {
            i += 1;
            continue;
        }
        let mut pos = i + tactic_len;
        let skip_ws = |pos: &mut usize| {
            while *pos < bytes.len() && (bytes[*pos] as char).is_whitespace() {
                *pos += 1;
            }
        };
        skip_ws(&mut pos);
        let tok1_start = pos;
        while pos < bytes.len() && !(bytes[pos] as char).is_whitespace() {
            pos += 1;
        }
        if pos == tok1_start {
            i += 1;
            continue;
        }
        let execth = text[tok1_start..pos].to_string();
        skip_ws(&mut pos);
        if pos >= bytes.len() || bytes[pos] != b'[' {
            i += 1;
            continue;
        }
        let list_start = pos;
        pos += 1;
        while pos < bytes.len() && bytes[pos] != b']' {
            pos += 1;
        }
        if pos >= bytes.len() {
            i += 1;
            continue;
        }
        pos += 1;
        let anums = text[list_start..pos].to_string();
        skip_ws(&mut pos);
        if pos + 4 > bytes.len() || &bytes[pos..pos + 4] != b"(1--" {
            i += 1;
            continue;
        }
        let digits_start = pos + 4;
        let mut digits_end = digits_start;
        while digits_end < bytes.len() && bytes[digits_end].is_ascii_digit() {
            digits_end += 1;
        }
        if digits_end == digits_start || digits_end >= bytes.len() || bytes[digits_end] != b')' {
            i += 1;
            continue;
        }
        let last = text[digits_start..digits_end].to_string();
        let end = digits_end + 1;
        matches.push(SimMatch {
            start: i,
            end,
            tactic: tactic.to_string(),
            execth,
            anums,
            last,
        });
        i = end;
    }
    matches
}

pub fn patch_phase_answer(text: &str) -> Result<(String, PValue), String> {
    let mut replacements: Vec<PValue> = Vec::new();
    let mut current = text.to_string();
    for (what, old, new) in [
        ("csat_mark", CSAT_MARK_OLD, CSAT_MARK_NEW),
        ("csat_mark_at", CSAT_MARK_AT_OLD, CSAT_MARK_AT_NEW),
        ("csat_mark_goal", CSAT_MARK_GOAL_OLD, CSAT_MARK_GOAL_NEW),
        ("bridge_decoded_chain", DECODED_OLD, DECODED_NEW),
    ] {
        let (next, rec) = replace_once(&current, old, new, what)?;
        current = next;
        replacements.push(rec);
    }
    let mut trace_patches: Vec<(&str, &str, &str)> = vec![
        ("trace_propagate", PROPAGATE_OLD, PROPAGATE_NEW),
        ("trace_prove_bound", PROVE_BOUND_OLD, PROVE_BOUND_NEW),
    ];
    trace_patches.extend(solve_trace_patches());
    for (what, old, new) in trace_patches {
        let (next, rec) = replace_once_compat(&current, old, new, what)?;
        current = next;
        replacements.push(rec);
    }
    let legacy = legacy_anchors();
    for (what, anchor, replacement) in bridge_stage_patches() {
        let count = current.matches(anchor).count();
        let (use_anchor, use_replacement) = if count == 1 {
            (anchor, replacement)
        } else if count == 0
            && legacy
                .iter()
                .find(|(name, _, _)| *name == what)
                .map(|(_, lold, lnew)| {
                    if current.matches(lold).count() == 1 {
                        Some((*lold, *lnew))
                    } else {
                        None
                    }
                })
                .flatten()
                .is_some()
        {
            let (_, lold, lnew) = legacy.iter().find(|(name, _, _)| *name == what).unwrap();
            (*lold, *lnew)
        } else {
            return Err(format!(
                "patch: expected 1 occurrence for {what}, got {count}"
            ));
        };
        if !use_replacement.contains(use_anchor) {
            return Err(format!("patch: internal anchor mismatch for {what}"));
        }
        current = current.replacen(use_anchor, use_replacement, 1);
        replacements.push(PValue::obj(vec![
            ("what", PValue::str(what)),
            ("count", PValue::Int(1)),
        ]));
    }
    let matches = find_sim_matches(&current);
    if matches.len() != 1 {
        return Err(format!(
            "patch: expected 1 ARM_ACCSTEPS_TAC call, got {}",
            matches.len()
        ));
    }
    let m = &matches[0];
    let (step_fn, tail) = if m.tactic.starts_with("TEKMERION_") {
        (
            "TEKMERION_ARM_XACCSTEP_TAC",
            "\n    THEN (fun tek_g ->\n      (if !TEKMERION_MEASURE then\n         Printf.printf \"LEVER supersede fired=%d\\n%!\" !tekmerion_supersede_fired);\n      ALL_TAC tek_g)",
        )
    } else {
        ("ARM_XACCSTEP_TAC", "")
    };
    let replacement_sim = format!(
        "(fun tek_th tek_anums tek_snums ->\n    MAP_EVERY (fun tek_n ->\n      Tek_mem_probe.step_mark tek_n (mem tek_n tek_anums) THEN\n      {step_fn} tek_th [`SP`] (mem tek_n tek_anums) (\"s\" ^ string_of_int tek_n)) tek_snums{tail}) {} {} (1--{})",
        m.execth, m.anums, m.last
    );
    current = format!(
        "{}{}{}",
        &current[..m.start],
        replacement_sim,
        &current[m.end..]
    );
    replacements.push(PValue::obj(vec![
        ("what", PValue::str("simulation_step_wrapper")),
        ("count", PValue::Int(1)),
        (
            "last",
            PValue::Int(m.last.parse::<i64>().map_err(|e| e.to_string())?),
        ),
    ]));
    let mut current = format!("Tek_mem_probe.wrap_tactic (\n{current}\n)\n");
    let bytes_len = current.len() as i64;
    let digest = sha256_bytes(current.as_bytes());
    let _ = &mut current;
    let meta = PValue::obj(vec![
        ("replacements", PValue::Arr(replacements)),
        ("answer_sha256", PValue::Str(digest)),
        ("answer_bytes", PValue::Int(bytes_len)),
    ]);
    Ok((current, meta))
}

fn parse_kv_line(prefix: &str, line: &str) -> PValue {
    let mut members: Vec<(String, PValue)> = Vec::new();
    let rest = line.strip_prefix(prefix).unwrap_or("");
    for token in rest.split_whitespace() {
        let Some((key, value)) = token.split_once('=') else {
            continue;
        };
        let value_obj = if is_integer_text(value) {
            match value.parse::<i64>() {
                Ok(number) => PValue::Int(number),
                Err(_) => PValue::Str(value.to_string()),
            }
        } else {
            match value.parse::<f64>() {
                Ok(number) => PValue::Float(number),
                Err(_) => PValue::Str(value.to_string()),
            }
        };
        if let Some((_, existing)) = members.iter_mut().find(|(name, _)| name == key) {
            *existing = value_obj;
        } else {
            members.push((key.to_string(), value_obj));
        }
    }
    PValue::Obj(members)
}

fn is_integer_text(value: &str) -> bool {
    if let Some(rest) = value.strip_prefix('-') {
        !rest.is_empty() && rest.chars().all(|ch| ch.is_ascii_digit())
    } else {
        !value.is_empty() && value.chars().all(|ch| ch.is_ascii_digit())
    }
}

fn read_file_lossy(path: &Path) -> Option<String> {
    if !path.is_file() {
        return None;
    }
    fs::read(path)
        .ok()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

pub fn parse_mem_lines(path: &Path) -> Vec<PValue> {
    let mut out = Vec::new();
    let Some(text) = read_file_lossy(path) else {
        return out;
    };
    for line in gov_util::splitlines_py(&text) {
        if line.starts_with("TEK_MEM ") {
            out.push(parse_kv_line("TEK_MEM ", line));
        }
    }
    out
}

pub fn parse_obj_lines(path: &Path) -> Vec<PValue> {
    let mut out = Vec::new();
    let Some(text) = read_file_lossy(path) else {
        return out;
    };
    for line in gov_util::splitlines_py(&text) {
        if line.starts_with("TEK_OBJ ") {
            out.push(parse_kv_line("TEK_OBJ ", line));
        }
    }
    out
}

pub fn summarize_rss_stages(path: Option<&Path>, boundary_epoch: Option<f64>) -> Option<PValue> {
    let path = path?;
    let boundary = boundary_epoch?;
    if !path.is_file() {
        return None;
    }
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            return Some(PValue::obj(vec![
                ("error", PValue::str(error.to_string())),
                ("path", PValue::str(path.to_string_lossy().into_owned())),
            ]));
        }
    };
    let mut compile_samples: Vec<(f64, Option<f64>, i64, Option<i64>)> = Vec::new();
    let mut runtime_samples: Vec<(f64, Option<f64>, i64, Option<i64>)> = Vec::new();
    for raw_line in gov_util::splitlines_py(&text) {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let rec = match read_json_str_py_loose(line) {
            Ok(value) => value,
            Err(error) => {
                return Some(PValue::obj(vec![
                    ("error", PValue::str(error)),
                    ("path", PValue::str(path.to_string_lossy().into_owned())),
                ]));
            }
        };
        if rec.as_obj().is_none() {
            continue;
        }
        let epoch = match rec.get("epoch_s") {
            Some(PValue::Bool(_)) | None => continue,
            Some(PValue::Int(v)) => *v as f64,
            Some(PValue::UInt(v)) => *v as f64,
            Some(PValue::Float(v)) => *v,
            Some(PValue::Str(_)) => continue,
            Some(PValue::Null) => continue,
            Some(PValue::Arr(_)) | Some(PValue::Obj(_)) => continue,
        };
        let cur = match rec.get("memory_current_bytes") {
            Some(PValue::Bool(_)) | None => continue,
            Some(PValue::Int(v)) if *v >= 0 => *v,
            Some(PValue::UInt(v)) if *v <= i64::MAX as u64 => *v as i64,
            _ => continue,
        };
        let elapsed = match rec.get("elapsed_s") {
            Some(PValue::Int(v)) => Some(*v as f64),
            Some(PValue::UInt(v)) => Some(*v as f64),
            Some(PValue::Float(v)) => Some(*v),
            _ => None,
        };
        let peak = match rec.get("memory_peak_bytes") {
            Some(PValue::Int(v)) if *v >= 0 => Some(*v),
            Some(PValue::UInt(v)) if *v <= i64::MAX as u64 => Some(*v as i64),
            _ => None,
        };
        let item = (epoch, elapsed, cur, peak);
        if epoch <= boundary {
            compile_samples.push(item);
        } else {
            runtime_samples.push(item);
        }
    }
    let peak_of = |samples: &Vec<(f64, Option<f64>, i64, Option<i64>)>| -> Option<i64> {
        samples.iter().filter_map(|s| s.3).max()
    };
    let compile_peak = peak_of(&compile_samples);
    let runtime_peak = peak_of(&runtime_samples);
    let compile_max_cur = compile_samples.iter().map(|s| s.2).max();
    let runtime_max_cur = runtime_samples.iter().map(|s| s.2).max();
    let first_runtime_peak = runtime_samples.first().and_then(|s| s.3);
    let peak_through_boundary = [compile_peak, first_runtime_peak]
        .into_iter()
        .flatten()
        .max();
    let peak_stage = match (peak_through_boundary, runtime_max_cur) {
        (Some(peak), Some(runtime_max)) => Some(if peak > runtime_max {
            "compile"
        } else {
            "runtime_or_unobserved"
        }),
        (Some(_), None) => Some("compile"),
        (None, _) => None,
    };
    let opt_int = |value: Option<i64>| match value {
        Some(v) => PValue::Int(v),
        None => PValue::Null,
    };
    Some(PValue::obj(vec![
        ("schema", PValue::str("tekmerion.rss-stage-summary/v1")),
        ("input", PValue::str(path.to_string_lossy().into_owned())),
        ("boundary_epoch_s", PValue::Float(boundary)),
        (
            "boundary_source",
            PValue::str("capture/sealed.exe mtime (link completion, before kernel launch)"),
        ),
        (
            "compile_stage_samples",
            PValue::Int(compile_samples.len() as i64),
        ),
        (
            "compile_stage_max_current_bytes",
            opt_int(compile_max_cur),
        ),
        ("compile_stage_peak_bytes", opt_int(compile_peak)),
        (
            "runtime_stage_samples",
            PValue::Int(runtime_samples.len() as i64),
        ),
        (
            "runtime_stage_max_current_bytes",
            opt_int(runtime_max_cur),
        ),
        (
            "runtime_stage_cumulative_peak_bytes",
            opt_int(runtime_peak),
        ),
        (
            "first_runtime_sample_peak_bytes",
            opt_int(first_runtime_peak),
        ),
        (
            "peak_through_first_runtime_sample_bytes",
            opt_int(peak_through_boundary),
        ),
        (
            "peak_stage",
            match peak_stage {
                Some(value) => PValue::str(value),
                None => PValue::Null,
            },
        ),
        ("note", PValue::str("memory.peak_bytes is cumulative and sampled at the rss_sampler interval; compile_stage_peak_bytes is the high-water mark at the last compile-stage sample, first_runtime_sample_peak_bytes is the cumulative high-water mark observed at the first post-build sample (it includes any compile-stage peak that fell between samples), and runtime_stage_cumulative_peak_bytes includes any earlier compile peak")),
    ]))
}

pub fn summarize_rss_log(path: Option<&Path>) -> Option<PValue> {
    let path = path?;
    if !path.is_file() {
        return None;
    }
    match rss_sampler::summarize_value(path) {
        Err(error) => Some(PValue::obj(vec![
            ("error", PValue::str(error)),
            ("path", PValue::str(path.to_string_lossy().into_owned())),
        ])),
        Ok(mut summary) => {
            let sha = sha256_file(path).unwrap_or_default();
            let bytes = fs::metadata(path).map(|m| m.len() as i64).unwrap_or(0);
            summary.set("path", PValue::str(path.to_string_lossy().into_owned()));
            summary.set("sha256", PValue::Str(sha));
            summary.set("bytes", PValue::Int(bytes));
            Some(summary)
        }
    }
}

fn mtime_epoch(path: &Path) -> Option<f64> {
    let metadata = fs::metadata(path).ok()?;
    let modified = metadata.modified().ok()?;
    modified
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|duration| duration.as_secs_f64())
}

fn summarize_tree_counters(markers: &[PValue]) -> PValue {
    let mut outer_branches: i64 = 0;
    let mut branch_completions: i64 = 0;
    let mut split_nodes: i64 = 0;
    let mut max_binary_atoms_per_branch: i64 = 0;
    let mut current_branch_max: i64 = 0;
    for marker in markers {
        let Some(label) = marker.get_str("label") else {
            continue;
        };
        if label == "bridge:entry" {
            outer_branches += 1;
            current_branch_max = 0;
        } else if label == "bridge:done" {
            branch_completions += 1;
            if current_branch_max > max_binary_atoms_per_branch {
                max_binary_atoms_per_branch = current_branch_max;
            }
            current_branch_max = 0;
        } else if label == "bridge:split:node" {
            split_nodes += 1;
        } else if let Some(rest) = label.strip_prefix("bridge:solve_residual:bad_nonempty:") {
            if let Ok(value) = rest.parse::<i64>() {
                if value > current_branch_max {
                    current_branch_max = value;
                }
                if value > max_binary_atoms_per_branch {
                    max_binary_atoms_per_branch = value;
                }
            }
        }
    }
    PValue::obj(vec![
        ("outer_branches", PValue::Int(outer_branches)),
        ("branch_completions", PValue::Int(branch_completions)),
        ("split_nodes", PValue::Int(split_nodes)),
        (
            "max_binary_atoms_per_branch",
            PValue::Int(max_binary_atoms_per_branch),
        ),
    ])
}

pub fn parse_capture(workdir: &Path, capture_dir: &Path) -> PValue {
    let mut transcript = capture_dir.join("verdict.transcript");
    let alt = capture_dir.join("verdict.attempt1.transcript");
    if !transcript.is_file() && alt.is_file() {
        transcript = alt;
    }
    let mem = parse_mem_lines(&transcript);
    let objs = parse_obj_lines(&transcript);
    let mut rss_log: Option<String> = None;
    let meta_path = workdir.join("meta.json");
    if meta_path.is_file() {
        if let Ok(meta_doc) =
            read_json_str_py_loose(&fs::read_to_string(&meta_path).unwrap_or_default())
        {
            let run = meta_doc.get("run");
            let options = meta_doc.get("options");
            let candidate = run
                .and_then(|r| r.get("rss_log"))
                .filter(|v| is_truthy(v))
                .or_else(|| {
                    options
                        .and_then(|o| o.get("rss_log"))
                        .filter(|v| is_truthy(v))
                });
            rss_log = candidate.and_then(PValue::as_str).map(str::to_string);
        }
    }
    let rss_path = rss_log.as_ref().map(PathBuf::from);
    let rss_summary = summarize_rss_log(rss_path.as_deref());
    let sealed_exe = capture_dir.join("sealed.exe");
    let link_done_epoch = if sealed_exe.is_file() {
        mtime_epoch(&sealed_exe)
    } else {
        None
    };
    let rss_stage_attribution = summarize_rss_stages(rss_path.as_deref(), link_done_epoch);
    let mut cap_lines: Vec<PValue> = Vec::new();
    let mut compile_cap: Option<String> = None;
    for (name, path) in [
        ("capture", workdir.join("capture.log")),
        ("transcript", transcript.clone()),
        ("compile", capture_dir.join("sealed.compile.log")),
    ] {
        if let Some(text) = read_file_lossy(&path) {
            for line in gov_util::splitlines_py(&text) {
                if line.starts_with("cap.sh: group=") || line.starts_with("cap_rss.sh:") {
                    let trimmed = line.trim().to_string();
                    cap_lines.push(PValue::obj(vec![
                        ("source", PValue::str(name)),
                        ("line", PValue::Str(trimmed.clone())),
                    ]));
                    if name == "compile" {
                        compile_cap = Some(trimmed);
                    }
                }
            }
        }
    }
    let mut verdict_line: Option<String> = None;
    let mut checked = false;
    if let Some(text) = read_file_lossy(&transcript) {
        for line in gov_util::splitlines_py(&text) {
            if line.starts_with("===VERDICT=== ") {
                verdict_line = Some(line.trim().to_string());
            }
            if line.starts_with("sealed: CHECKED:") {
                checked = true;
            }
        }
    }
    if let Some(text) = read_file_lossy(&workdir.join("capture.log")) {
        for line in gov_util::splitlines_py(&text) {
            if line.starts_with("sealed: CHECKED:") {
                checked = true;
            }
        }
    }
    let transcript_sha = if transcript.is_file() {
        sha256_file(&transcript)
            .ok()
            .map(PValue::Str)
            .unwrap_or(PValue::Null)
    } else {
        PValue::Null
    };
    PValue::obj(vec![
        (
            "transcript",
            PValue::str(transcript.to_string_lossy().into_owned()),
        ),
        ("transcript_sha256", transcript_sha),
        ("markers", PValue::Arr(mem.clone())),
        ("tree_counters", summarize_tree_counters(&mem)),
        ("objects", PValue::Arr(objs)),
        ("rss_summary", rss_summary.unwrap_or(PValue::Null)),
        (
            "rss_stage_attribution",
            rss_stage_attribution.unwrap_or(PValue::Null),
        ),
        ("cap_lines", PValue::Arr(cap_lines)),
        (
            "compile_cap",
            match compile_cap {
                Some(value) => PValue::Str(value),
                None => PValue::Null,
            },
        ),
        (
            "verdict_line",
            match verdict_line {
                Some(value) => PValue::Str(value),
                None => PValue::Null,
            },
        ),
        ("checked", PValue::Bool(checked)),
    ])
}

fn is_truthy(value: &PValue) -> bool {
    match value {
        PValue::Null => false,
        PValue::Bool(b) => *b,
        PValue::Int(i) => *i != 0,
        PValue::UInt(u) => *u != 0,
        PValue::Float(f) => *f != 0.0,
        PValue::Str(s) => !s.is_empty(),
        PValue::Arr(a) => !a.is_empty(),
        PValue::Obj(o) => !o.is_empty(),
    }
}

fn py_value_str(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".to_string(),
        Some(PValue::Bool(true)) => "True".to_string(),
        Some(PValue::Bool(false)) => "False".to_string(),
        Some(PValue::Int(i)) => i.to_string(),
        Some(PValue::UInt(u)) => u.to_string(),
        Some(PValue::Float(f)) => py_float_repr(*f),
        Some(PValue::Str(s)) => s.clone(),
        Some(PValue::Arr(_)) | Some(PValue::Obj(_)) => value.unwrap().dumps_compact(false, true),
    }
}

struct Args {
    workload: String,
    kind: String,
    task: String,
    arch: String,
    op: String,
    query: String,
    object: String,
    statement: String,
    theorem: String,
    manifest: String,
    mc_name: String,
    exec_name: String,
    lib_dir: String,
    emit: String,
    dev_object_root: Option<String>,
    spent_manifest: Option<String>,
    workdir: PathBuf,
    cap: String,
    inner_timeout: i64,
    outer_timeout: i64,
    step_stride: i64,
    memprof: bool,
    memprof_rate: String,
    memprof_sites: bool,
    force_gc: bool,
    full_gc: String,
    full_gc_max_mb: Option<i64>,
    full_gc_interval_s: Option<f64>,
    objects: Option<i64>,
    trace: bool,
    skip_decoded: bool,
    policy: String,
    reserve: Option<String>,
    margin: Option<String>,
    decision: Option<String>,
    rss_log: Option<String>,
    no_rss_log: bool,
    limb_width: Option<i64>,
    pinned_answer: Option<String>,
    expected_pinned_sha256: Option<String>,
    max_nodes: Option<i64>,
    top_relations: Option<i64>,
    phase_answer: Option<String>,
    parse_only: bool,
    out: Option<String>,
}

impl Default for Args {
    fn default() -> Self {
        Args {
            workload: "dev_p384".to_string(),
            kind: "dev".to_string(),
            task: String::new(),
            arch: "arm".to_string(),
            op: "tomont".to_string(),
            query: String::new(),
            object: String::new(),
            statement: String::new(),
            theorem: String::new(),
            manifest: String::new(),
            mc_name: String::new(),
            exec_name: String::new(),
            lib_dir: ".bench/xcii34/gen".to_string(),
            emit: "target/release/emit".to_string(),
            dev_object_root: None,
            spent_manifest: None,
            workdir: PathBuf::new(),
            cap: "2G".to_string(),
            inner_timeout: 300,
            outer_timeout: 360,
            step_stride: 1,
            memprof: false,
            memprof_rate: "0.0001".to_string(),
            memprof_sites: false,
            force_gc: false,
            full_gc: "auto".to_string(),
            full_gc_max_mb: None,
            full_gc_interval_s: None,
            objects: Some(8),
            trace: false,
            skip_decoded: false,
            policy: "legacy".to_string(),
            reserve: None,
            margin: None,
            decision: None,
            rss_log: None,
            no_rss_log: false,
            limb_width: None,
            pinned_answer: None,
            expected_pinned_sha256: None,
            max_nodes: Some(250000),
            top_relations: Some(5),
            phase_answer: None,
            parse_only: false,
            out: None,
        }
    }
}

fn parse_cli(argv: &[String]) -> Result<Args, String> {
    let mut args = Args::default();
    let flags: &[&str] = &[
        "--memprof",
        "--memprof-sites",
        "--force-gc",
        "--trace",
        "--skip-decoded",
        "--no-rss-log",
        "--parse-only",
    ];
    let value_opts: &[&str] = &[
        "--workload",
        "--kind",
        "--task",
        "--arch",
        "--op",
        "--query",
        "--object",
        "--statement",
        "--theorem",
        "--manifest",
        "--mc-name",
        "--exec-name",
        "--lib-dir",
        "--emit",
        "--dev-object-root",
        "--spent-manifest",
        "--workdir",
        "--cap",
        "--inner-timeout",
        "--outer-timeout",
        "--step-stride",
        "--memprof-rate",
        "--full-gc",
        "--full-gc-max-mb",
        "--full-gc-interval-s",
        "--objects",
        "--policy",
        "--reserve",
        "--margin",
        "--decision",
        "--rss-log",
        "--limb-width",
        "--pinned-answer",
        "--expected-pinned-sha256",
        "--max-nodes",
        "--top-relations",
        "--phase-answer",
        "--out",
    ];
    let mut i = 0;
    while i < argv.len() {
        let raw = argv[i].as_str();
        if raw == "-h" || raw == "--help" {
            return Err("__HELP__".to_string());
        }
        if raw.starts_with("--") {
            let (name, inline) = match raw.split_once('=') {
                Some((name, value)) => (name, Some(value.to_string())),
                None => (raw, None),
            };
            if flags.contains(&name) {
                if inline.is_some() {
                    return Err(format!("{name}: ignored explicit argument"));
                }
                match name {
                    "--memprof" => args.memprof = true,
                    "--memprof-sites" => args.memprof_sites = true,
                    "--force-gc" => args.force_gc = true,
                    "--trace" => args.trace = true,
                    "--skip-decoded" => args.skip_decoded = true,
                    "--no-rss-log" => args.no_rss_log = true,
                    "--parse-only" => args.parse_only = true,
                    _ => {}
                }
                i += 1;
                continue;
            }
            if !value_opts.contains(&name) {
                return Err(format!("unrecognized arguments: {raw}"));
            }
            let value = match inline {
                Some(value) => {
                    i += 1;
                    value
                }
                None => {
                    if i + 1 >= argv.len() {
                        return Err(format!("argument {name}: expected one argument"));
                    }
                    let value = argv[i + 1].clone();
                    i += 2;
                    value
                }
            };
            let parse_int = |label: &str| -> Result<i64, String> {
                value
                    .parse::<i64>()
                    .map_err(|_| format!("argument {label}: invalid int value: '{value}'"))
            };
            let parse_float = |label: &str| -> Result<f64, String> {
                value
                    .parse::<f64>()
                    .map_err(|_| format!("argument {label}: invalid float value: '{value}'"))
            };
            match name {
                "--workload" => args.workload = value,
                "--kind" => {
                    if !matches!(value.as_str(), "dev" | "spent") {
                        return Err(format!("argument --kind: invalid choice: '{value}' (choose from 'dev', 'spent')"));
                    }
                    args.kind = value;
                }
                "--task" => args.task = value,
                "--arch" => args.arch = value,
                "--op" => args.op = value,
                "--query" => args.query = value,
                "--object" => args.object = value,
                "--statement" => args.statement = value,
                "--theorem" => args.theorem = value,
                "--manifest" => args.manifest = value,
                "--mc-name" => args.mc_name = value,
                "--exec-name" => args.exec_name = value,
                "--lib-dir" => args.lib_dir = value,
                "--emit" => args.emit = value,
                "--dev-object-root" => args.dev_object_root = Some(value),
                "--spent-manifest" => args.spent_manifest = Some(value),
                "--workdir" => args.workdir = PathBuf::from(value),
                "--cap" => args.cap = value,
                "--inner-timeout" => args.inner_timeout = parse_int("--inner-timeout")?,
                "--outer-timeout" => args.outer_timeout = parse_int("--outer-timeout")?,
                "--step-stride" => args.step_stride = parse_int("--step-stride")?,
                "--memprof-rate" => args.memprof_rate = value,
                "--full-gc" => {
                    if !matches!(value.as_str(), "off" | "auto" | "all") {
                        return Err(format!("argument --full-gc: invalid choice: '{value}' (choose from 'off', 'auto', 'all')"));
                    }
                    args.full_gc = value;
                }
                "--full-gc-max-mb" => args.full_gc_max_mb = Some(parse_int("--full-gc-max-mb")?),
                "--full-gc-interval-s" => {
                    args.full_gc_interval_s = Some(parse_float("--full-gc-interval-s")?)
                }
                "--objects" => args.objects = Some(parse_int("--objects")?),
                "--policy" => {
                    if !matches!(value.as_str(), "legacy" | "reserve") {
                        return Err(format!("argument --policy: invalid choice: '{value}' (choose from 'legacy', 'reserve')"));
                    }
                    args.policy = value;
                }
                "--reserve" => args.reserve = Some(value),
                "--margin" => args.margin = Some(value),
                "--decision" => args.decision = Some(value),
                "--rss-log" => args.rss_log = Some(value),
                "--limb-width" => args.limb_width = Some(parse_int("--limb-width")?),
                "--pinned-answer" => args.pinned_answer = Some(value),
                "--expected-pinned-sha256" => args.expected_pinned_sha256 = Some(value),
                "--max-nodes" => args.max_nodes = Some(parse_int("--max-nodes")?),
                "--top-relations" => args.top_relations = Some(parse_int("--top-relations")?),
                "--phase-answer" => args.phase_answer = Some(value),
                "--out" => args.out = Some(value),
                _ => {}
            }
        } else {
            return Err(format!("unrecognized arguments: {raw}"));
        }
    }
    for (name, value) in [
        ("--task", &args.task),
        ("--query", &args.query),
        ("--object", &args.object),
        ("--statement", &args.statement),
        ("--theorem", &args.theorem),
        ("--manifest", &args.manifest),
        ("--mc-name", &args.mc_name),
        ("--exec-name", &args.exec_name),
    ] {
        if value.is_empty() {
            return Err(format!("the following arguments are required: {name}"));
        }
    }
    if args.workdir.as_os_str().is_empty() {
        return Err("the following arguments are required: --workdir".to_string());
    }
    if args.force_gc && args.full_gc == "auto" {
        args.full_gc = "all".to_string();
    }
    Ok(args)
}

fn root_paths() -> (
    PathBuf,
    PathBuf,
    PathBuf,
    PathBuf,
    PathBuf,
    PathBuf,
    PathBuf,
) {
    let root = default_root();
    let h = root.join(".bench").join("hol-light-stamp3");
    let b = h.join("_opam").join("bin");
    let cap = root.join("tools").join("cap.sh");
    let cap_rss = root.join("tools").join("cap_rss.sh");
    let capture = root.join("tools").join("sealed_capture.sh");
    let probe = root.join("tools").join("tomont_memory_probe.ml");
    (root, h, b, cap, cap_rss, capture, probe)
}

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn run_capture_command(
    argv: &[String],
    cwd: &Path,
    env: Option<&BTreeMap<String, String>>,
    log_path: &Path,
) -> Result<i32, String> {
    let file = fs::File::create(log_path)
        .map_err(|error| format!("cannot write {}: {error}", log_path.display()))?;
    let clone = file
        .try_clone()
        .map_err(|error| format!("cannot clone log handle: {error}"))?;
    let mut command = Command::new(&argv[0]);
    command.args(&argv[1..]).current_dir(cwd);
    command.stdout(Stdio::from(file)).stderr(Stdio::from(clone));
    if let Some(env_map) = env {
        command.env_clear();
        for (key, value) in env_map {
            command.env(key, value);
        }
    }
    let status = command
        .status()
        .map_err(|error| format!("cannot run {}: {error}", argv[0]))?;
    Ok(status.code().unwrap_or(1))
}

fn child_maxrss_kb() -> i64 {
    unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        if libc::getrusage(libc::RUSAGE_CHILDREN, &mut usage) == 0 {
            usage.ru_maxrss as i64
        } else {
            0
        }
    }
}

fn current_env() -> BTreeMap<String, String> {
    std::env::vars().collect()
}

fn generate_phase_answer(
    args: &Args,
    answer_path: &Path,
    root: &Path,
    cap: &Path,
) -> Result<PValue, String> {
    if let Some(parent) = answer_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut cmd: Vec<String> = vec![
        args.emit.clone(),
        "--task".to_string(),
        args.task.clone(),
        "--op".to_string(),
        args.op.clone(),
        "--mode".to_string(),
        "phase".to_string(),
        "--query".to_string(),
        args.query.clone(),
        "--object".to_string(),
        args.object.clone(),
        "--theorem".to_string(),
        args.theorem.clone(),
        "--out".to_string(),
        answer_path.to_string_lossy().into_owned(),
    ];
    if args.kind == "dev" {
        let dev_root = args.dev_object_root.clone().unwrap_or_else(|| {
            Path::new(&args.object)
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default()
        });
        cmd.push("--dev-object-root".to_string());
        cmd.push(dev_root);
    } else {
        let Some(spent) = &args.spent_manifest else {
            return Err(
                "generate_phase_answer: --spent-manifest is required for --kind spent".to_string(),
            );
        };
        cmd.push("--spent".to_string());
        cmd.push("--spent-manifest".to_string());
        cmd.push(spent.clone());
    }
    let mut cap_cmd: Vec<String> = vec![
        cap.to_string_lossy().into_owned(),
        "--timeout".to_string(),
        "120".to_string(),
        "2G".to_string(),
        "--".to_string(),
    ];
    cap_cmd.extend(cmd.clone());
    let rss_before = child_maxrss_kb();
    let started = now_epoch();
    let output = crate::tools::subprocess::run(
        &cap_cmd,
        &crate::tools::subprocess::SubprocessOptions {
            cwd: Some(root.to_path_buf()),
            ..Default::default()
        },
    )
    .map_err(|error| error.to_string())?;
    let finished = now_epoch();
    let rss_after = child_maxrss_kb();
    if !output.success || !answer_path.is_file() {
        let stderr = output.stderr_lossy();
        let tail: String = stderr
            .chars()
            .rev()
            .take(1000)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        return Err(format!(
            "generate_phase_answer failed rc={}: {tail}",
            output.exit_code.unwrap_or(-1)
        ));
    }
    let sha = sha256_file(answer_path)?;
    let bytes = fs::metadata(answer_path)
        .map(|m| m.len() as i64)
        .unwrap_or(0);
    Ok(PValue::obj(vec![
        (
            "command",
            PValue::Arr(cmd.into_iter().map(PValue::Str).collect()),
        ),
        ("rc", PValue::Int(output.exit_code.unwrap_or(0) as i64)),
        (
            "path",
            PValue::str(answer_path.to_string_lossy().into_owned()),
        ),
        ("sha256", PValue::Str(sha)),
        ("bytes", PValue::Int(bytes)),
        ("wall_s", PValue::Float(finished - started)),
        ("child_maxrss_kb_before", PValue::Int(rss_before)),
        ("child_maxrss_kb_after", PValue::Int(rss_after)),
        ("child_peak_rss_kb", PValue::Int(rss_before.max(rss_after))),
    ]))
}

fn prepare_library(
    args: &Args,
    lib_dir: &Path,
    prof_lib: &Path,
    root: &Path,
    h: &Path,
    b: &Path,
    cap: &Path,
    probe_source: &Path,
) -> Result<PValue, String> {
    if prof_lib.exists() {
        fs::remove_dir_all(prof_lib).map_err(|error| error.to_string())?;
    }
    fs::create_dir_all(prof_lib).map_err(|error| error.to_string())?;
    if lib_dir.join("TEKMERION_PRELOADED_IMAGE_MARKER").exists() {
        return Err("refusing preloaded-image helper library".to_string());
    }
    let files = if args.arch == "arm" {
        LIB_FILES_BY_ARCH_ARM
    } else {
        LIB_FILES_BY_ARCH_X86
    };
    let mut copied: Vec<(String, PValue)> = Vec::new();
    for name in files {
        let src = lib_dir.join(name);
        if !src.is_file() {
            return Err(format!("missing helper library file: {}", src.display()));
        }
        let data = fs::read(&src).map_err(|error| error.to_string())?;
        if name.ends_with(".ml")
            && (data
                .windows(b"TEKMERION_PRELOADED_IMAGE_MARKER_V1".len())
                .any(|w| w == b"TEKMERION_PRELOADED_IMAGE_MARKER_V1")
                || data
                    .windows(b"Marshal.from_string".len())
                    .any(|w| w == b"Marshal.from_string"))
        {
            return Err(format!(
                "refusing helper source with preloaded/marshal token: {}",
                src.display()
            ));
        }
        fs::write(prof_lib.join(name), &data).map_err(|error| error.to_string())?;
        copied.push((name.to_string(), PValue::str(sha256_bytes(&data))));
    }
    let probe_ml = prof_lib.join("tek_mem_probe.ml");
    let probe_data = fs::read(probe_source).map_err(|error| error.to_string())?;
    fs::write(&probe_ml, &probe_data).map_err(|error| error.to_string())?;
    copied.push((
        "tek_mem_probe.ml".to_string(),
        PValue::Str(sha256_file(&probe_ml)?),
    ));
    let mut env = current_env();
    env.insert("PATH".to_string(), format!("{}:/usr/bin:/bin", b.display()));
    env.insert(
        "CAML_LD_LIBRARY_PATH".to_string(),
        h.join("_opam/lib/stublibs").to_string_lossy().into_owned(),
    );
    env.insert(
        "LD_LIBRARY_PATH".to_string(),
        format!(
            "{}:/usr/lib/x86_64-linux-gnu",
            h.join("_opam/lib/stublibs").display()
        ),
    );
    env.insert(
        "OCAMLPATH".to_string(),
        h.join("_opam/lib").to_string_lossy().into_owned(),
    );
    env.insert("HOLLIGHT_DIR".to_string(), h.to_string_lossy().into_owned());
    let pp = format!(
        "camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I \"{}\" pa_j.cmo",
        h.display()
    );
    let cmd: Vec<String> = vec![
        cap.to_string_lossy().into_owned(),
        "--timeout".to_string(),
        "120".to_string(),
        "2G".to_string(),
        "--".to_string(),
        b.join("ocamlopt.byte").to_string_lossy().into_owned(),
        "-pp".to_string(),
        pp,
        "-I".to_string(),
        h.to_string_lossy().into_owned(),
        "-I".to_string(),
        prof_lib.to_string_lossy().into_owned(),
        "-I".to_string(),
        "+unix".to_string(),
        "-c".to_string(),
        "tek_mem_probe.ml".to_string(),
        "-w".to_string(),
        "-a".to_string(),
    ];
    let output = crate::tools::subprocess::run(
        &cmd,
        &crate::tools::subprocess::SubprocessOptions {
            cwd: Some(prof_lib.to_path_buf()),
            envs: env.into_iter().collect(),
            ..Default::default()
        },
    )
    .map_err(|error| error.to_string())?;
    let _ = root;
    if !output.success {
        let stderr = output.stderr_lossy();
        let tail: String = stderr
            .chars()
            .rev()
            .take(1000)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        return Err(format!(
            "probe compile failed rc={}: {tail}",
            output.exit_code.unwrap_or(-1)
        ));
    }
    for ext in [".cmi", ".cmx", ".o"] {
        copied.push((
            format!("tek_mem_probe{ext}"),
            PValue::Str(sha256_file(&prof_lib.join(format!("tek_mem_probe{ext}")))?),
        ));
    }
    Ok(PValue::obj(vec![
        (
            "files",
            PValue::obj(
                copied
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.clone()))
                    .collect(),
            ),
        ),
        (
            "compile_rc",
            PValue::Int(output.exit_code.unwrap_or(0) as i64),
        ),
    ]))
}

fn run_capture(
    args: &Args,
    workdir: &Path,
    prof_lib: &Path,
    answer: &Path,
    capture_dir: &Path,
    root: &Path,
    cap_rss: &Path,
    capture_script: &Path,
) -> Result<PValue, String> {
    if capture_dir.exists() {
        fs::remove_dir_all(capture_dir).map_err(|error| error.to_string())?;
    }
    let capture_log = workdir.join("capture.log");
    let rss_log = match &args.rss_log {
        Some(value) => abs_norm(Path::new(value)),
        None => abs_norm(&workdir.join("rss-samples.jsonl")),
    };
    if rss_log.exists() {
        let _ = fs::remove_file(&rss_log);
    }
    let mut cap_args: Vec<String> = vec![
        cap_rss.to_string_lossy().into_owned(),
        "--timeout".to_string(),
        args.outer_timeout.to_string(),
    ];
    if args.policy != "legacy" {
        cap_args.push("--policy".to_string());
        cap_args.push(args.policy.clone());
    }
    if let Some(value) = &args.reserve {
        cap_args.push("--reserve".to_string());
        cap_args.push(value.clone());
    }
    if let Some(value) = &args.margin {
        cap_args.push("--margin".to_string());
        cap_args.push(value.clone());
    }
    if let Some(value) = &args.decision {
        cap_args.push("--decision".to_string());
        cap_args.push(abs_norm(Path::new(value)).to_string_lossy().into_owned());
    }
    if !args.no_rss_log {
        cap_args.push("--rss-log".to_string());
        cap_args.push(rss_log.to_string_lossy().into_owned());
    }
    cap_args.push(args.cap.clone());
    cap_args.push("--".to_string());
    let mut cmd = cap_args;
    cmd.extend([
        capture_script.to_string_lossy().into_owned(),
        "--task".to_string(),
        args.task.clone(),
        "--arch".to_string(),
        args.arch.clone(),
        "--statement".to_string(),
        abs_norm(Path::new(&args.statement))
            .to_string_lossy()
            .into_owned(),
        "--library-dir".to_string(),
        prof_lib.to_string_lossy().into_owned(),
        "--extra-module".to_string(),
        "tek_mem_probe".to_string(),
        "--answer".to_string(),
        abs_norm(answer).to_string_lossy().into_owned(),
        "--object".to_string(),
        abs_norm(Path::new(&args.object))
            .to_string_lossy()
            .into_owned(),
        "--mc-name".to_string(),
        args.mc_name.clone(),
        "--exec-name".to_string(),
        args.exec_name.clone(),
        "--sealed-manifest".to_string(),
        abs_norm(Path::new(&args.manifest))
            .to_string_lossy()
            .into_owned(),
        "--cap".to_string(),
        args.cap.clone(),
        "--timeout".to_string(),
        args.inner_timeout.to_string(),
        "--workdir".to_string(),
        abs_norm(capture_dir).to_string_lossy().into_owned(),
    ]);
    let mut env = current_env();
    apply_compile_memory_policy(&mut env);
    let effective_ocamlparam = env.get("OCAMLPARAM").cloned().unwrap_or_default();
    env.entry("TEK_MEM_PROBE_STEP_STRIDE".to_string())
        .or_insert_with(|| args.step_stride.to_string());
    if args.memprof {
        env.insert("TEK_MEMPROF".to_string(), "1".to_string());
        env.insert("TEK_MEMPROF_RATE".to_string(), args.memprof_rate.clone());
        if args.memprof_sites {
            env.insert("TEK_MEMPROF_SITES".to_string(), "1".to_string());
        }
    }
    env.insert("TEK_MEM_PROBE_FULL_GC".to_string(), args.full_gc.clone());
    if let Some(value) = args.full_gc_max_mb {
        env.insert(
            "TEK_MEM_PROBE_FULL_GC_MAX_MB".to_string(),
            value.to_string(),
        );
    }
    if let Some(value) = args.full_gc_interval_s {
        env.insert(
            "TEK_MEM_PROBE_FULL_GC_INTERVAL_S".to_string(),
            py_float_repr(value),
        );
    }
    if let Some(value) = args.objects {
        env.insert("TEK_MEM_PROBE_OBJECTS".to_string(), value.to_string());
    }
    if args.trace {
        env.insert("TEK_MEM_PROBE_TRACE".to_string(), "1".to_string());
    }
    if args.skip_decoded {
        env.insert("TEK_MEM_PROBE_SKIP_DECODED".to_string(), "1".to_string());
    }
    if let Some(value) = args.max_nodes {
        if value != 0 {
            env.insert("TEK_MEM_PROBE_MAX_NODES".to_string(), value.to_string());
        }
    }
    if let Some(value) = args.top_relations {
        if value != 0 {
            env.insert("TEK_MEM_PROBE_TOP_RELATIONS".to_string(), value.to_string());
        }
    }
    env.insert("TEKMERION_CAPTURE_CAP".to_string(), args.cap.clone());
    env.insert(
        "TEKMERION_CAPTURE_TIMEOUT".to_string(),
        args.inner_timeout.to_string(),
    );
    let started = now_epoch();
    let rc = run_capture_command(&cmd, root, Some(&env), &capture_log)?;
    let finished = now_epoch();
    Ok(PValue::obj(vec![
        (
            "command",
            PValue::Arr(cmd.into_iter().map(PValue::Str).collect()),
        ),
        ("rc", PValue::Int(rc as i64)),
        ("started_epoch", PValue::Float(started)),
        ("finished_epoch", PValue::Float(finished)),
        ("wall_s", PValue::Float(finished - started)),
        (
            "log",
            PValue::str(capture_log.to_string_lossy().into_owned()),
        ),
        (
            "capture_dir",
            PValue::str(capture_dir.to_string_lossy().into_owned()),
        ),
        (
            "rss_log",
            if args.no_rss_log {
                PValue::Null
            } else {
                PValue::str(rss_log.to_string_lossy().into_owned())
            },
        ),
        ("effective_ocamlparam", PValue::Str(effective_ocamlparam)),
    ]))
}

pub fn run(argv: &[String]) -> i32 {
    let args = match parse_cli(argv) {
        Ok(args) => args,
        Err(error) => {
            if error == "__HELP__" {
                println!("usage: tomont_memory_diagnosis --task TASK --query Q --object O --statement S --theorem TH --manifest M --mc-name N --exec-name E --workdir DIR [--parse-only] ...");
                return 0;
            }
            eprintln!("tomont_memory_diagnosis: error: {error}");
            return 2;
        }
    };
    let (root, h, b, cap, cap_rss, capture_script, probe_source) = root_paths();
    let _ = &probe_source;
    let mut pinned_meta: Option<PValue> = None;
    if let Some(pinned) = &args.pinned_answer {
        let path = PathBuf::from(pinned);
        if !path.is_file() {
            eprintln!("pinned answer not found: {}", path.display());
            return 1;
        }
        let hash = match sha256_file(&path) {
            Ok(hash) => hash,
            Err(error) => {
                eprintln!("{error}");
                return 1;
            }
        };
        let bytes = fs::metadata(&path).map(|m| m.len() as i64).unwrap_or(0);
        if let Some(expected) = &args.expected_pinned_sha256 {
            if &hash != expected {
                eprintln!("pinned answer hash mismatch: expected {expected}, got {hash}");
                return 1;
            }
        }
        pinned_meta = Some(PValue::obj(vec![
            (
                "path",
                PValue::str(abs_norm(&path).to_string_lossy().into_owned()),
            ),
            ("sha256", PValue::Str(hash)),
            ("bytes", PValue::Int(bytes)),
            ("text_read", PValue::Bool(false)),
        ]));
    }
    let workdir = abs_norm(&args.workdir);
    let _ = fs::create_dir_all(&workdir);
    let phase_answer = match &args.phase_answer {
        Some(value) => abs_norm(Path::new(value)),
        None => abs_norm(&workdir.join("phase.answer")),
    };
    let patched_answer = workdir.join("prof.answer");
    let capture_dir = workdir.join("capture");
    let prof_lib = workdir.join("prof_lib");
    let query = abs_norm(Path::new(&args.query))
        .to_string_lossy()
        .into_owned();
    let object = abs_norm(Path::new(&args.object))
        .to_string_lossy()
        .into_owned();
    let statement = abs_norm(Path::new(&args.statement))
        .to_string_lossy()
        .into_owned();
    let manifest = abs_norm(Path::new(&args.manifest))
        .to_string_lossy()
        .into_owned();
    let lib_dir = abs_norm(Path::new(&args.lib_dir))
        .to_string_lossy()
        .into_owned();
    let emit = if Path::new(&args.emit).is_absolute() {
        args.emit.clone()
    } else {
        abs_norm(&root.join(&args.emit))
            .to_string_lossy()
            .into_owned()
    };
    let mut normalized = args;
    normalized.query = query;
    normalized.object = object;
    normalized.statement = statement;
    normalized.manifest = manifest;
    normalized.lib_dir = lib_dir;
    normalized.emit = emit;
    let meta_path = workdir.join("meta.json");
    let report: PValue;
    if normalized.parse_only {
        let meta = if meta_path.is_file() {
            match read_json_str_py_loose(&fs::read_to_string(&meta_path).unwrap_or_default()) {
                Ok(value) => value,
                Err(error) => {
                    eprintln!("tomont_memory_diagnosis: error: {error}");
                    return 1;
                }
            }
        } else {
            PValue::obj(vec![])
        };
        let parsed = parse_capture(&workdir, &capture_dir);
        report = PValue::obj(vec![("meta", meta), ("parsed", parsed)]);
    } else {
        let gen_result = if !phase_answer.is_file() {
            match generate_phase_answer(&normalized, &phase_answer, &root, &cap) {
                Ok(value) => value,
                Err(error) => {
                    eprintln!("tomont_memory_diagnosis: {error}");
                    return 1;
                }
            }
        } else {
            let phase_text = match fs::read_to_string(&phase_answer) {
                Ok(text) => text,
                Err(error) => {
                    eprintln!("tomont_memory_diagnosis: {error}");
                    return 1;
                }
            };
            let _ = phase_text;
            match (sha256_file(&phase_answer), fs::metadata(&phase_answer)) {
                (Ok(sha), Ok(meta)) => PValue::obj(vec![
                    (
                        "path",
                        PValue::str(phase_answer.to_string_lossy().into_owned()),
                    ),
                    ("sha256", PValue::Str(sha)),
                    ("bytes", PValue::Int(meta.len() as i64)),
                ]),
                _ => {
                    eprintln!("tomont_memory_diagnosis: cannot hash phase answer");
                    return 1;
                }
            }
        };
        let phase_text = match fs::read_to_string(&phase_answer) {
            Ok(text) => text,
            Err(error) => {
                eprintln!("tomont_memory_diagnosis: {error}");
                return 1;
            }
        };
        let (patched_text, patch_meta) = match patch_phase_answer(&phase_text) {
            Ok(value) => value,
            Err(error) => {
                eprintln!("tomont_memory_diagnosis: {error}");
                return 1;
            }
        };
        if let Err(error) = fs::write(&patched_answer, patched_text.as_bytes()) {
            eprintln!("tomont_memory_diagnosis: {error}");
            return 1;
        }
        let lib_meta = match prepare_library(
            &normalized,
            Path::new(&normalized.lib_dir.clone()),
            &prof_lib,
            &root,
            &h,
            &b,
            &cap,
            &probe_source,
        ) {
            Ok(value) => value,
            Err(error) => {
                eprintln!("tomont_memory_diagnosis: {error}");
                return 1;
            }
        };
        let run_record = match run_capture(
            &normalized,
            &workdir,
            &prof_lib,
            &patched_answer,
            &capture_dir,
            &root,
            &cap_rss,
            &capture_script,
        ) {
            Ok(value) => value,
            Err(error) => {
                eprintln!("tomont_memory_diagnosis: {error}");
                return 1;
            }
        };
        let hash_or = |path: &str| sha256_file(Path::new(path)).unwrap_or_default();
        let size_or = |path: &str| {
            fs::metadata(Path::new(path))
                .map(|m| m.len() as i64)
                .unwrap_or(0)
        };
        let effective_ocamlparam = run_record
            .get_str("effective_ocamlparam")
            .unwrap_or(COMPILE_OCAMLPARAM)
            .to_string();
        let meta = PValue::obj(vec![
            ("schema", PValue::str("tekmerion.tomont-memory-diagnosis/v1")),
            ("workload", PValue::str(normalized.workload.clone())),
            ("kind", PValue::str(normalized.kind.clone())),
            ("task", PValue::str(normalized.task.clone())),
            ("arch", PValue::str(normalized.arch.clone())),
            ("op", PValue::str(normalized.op.clone())),
            ("emitter", PValue::str(normalized.emit.clone())),
            ("emitter_sha256", PValue::Str(hash_or(&normalized.emit))),
            ("query_sha256", PValue::Str(hash_or(&normalized.query))),
            ("object_sha256", PValue::Str(hash_or(&normalized.object))),
            ("statement_sha256", PValue::Str(hash_or(&normalized.statement))),
            ("manifest_sha256", PValue::Str(hash_or(&normalized.manifest))),
            ("object_bytes", PValue::Int(size_or(&normalized.object))),
            ("query_bytes", PValue::Int(size_or(&normalized.query))),
            ("statement_bytes", PValue::Int(size_or(&normalized.statement))),
            ("manifest_bytes", PValue::Int(size_or(&normalized.manifest))),
            (
                "rust_allocation_profiler",
                PValue::str("unavailable-dhat-heaptrack-perf-not-installed"),
            ),
            (
                "compile_memory_policy",
                PValue::obj(vec![
                    ("ocamlparam", PValue::str(COMPILE_OCAMLPARAM)),
                    ("effective_ocamlparam", PValue::Str(effective_ocamlparam)),
                    (
                        "scope",
                        PValue::str("measurement harness sealed.ml compile/link only; answer bytes, probe markers and kernel checks unchanged"),
                    ),
                ]),
            ),
            ("pinned_answer", pinned_meta.unwrap_or(PValue::Null)),
            ("phase_answer", gen_result),
            (
                "patched_answer",
                PValue::obj(vec![
                    (
                        "sha256",
                        PValue::Str(sha256_file(&patched_answer).unwrap_or_default()),
                    ),
                    (
                        "bytes",
                        PValue::Int(
                            fs::metadata(&patched_answer)
                                .map(|m| m.len() as i64)
                                .unwrap_or(0),
                        ),
                    ),
                    ("patch", patch_meta),
                ]),
            ),
            (
                "probe",
                PValue::obj(vec![
                    (
                        "source",
                        PValue::str(rel_to(&root, &probe_source)),
                    ),
                    (
                        "source_sha256",
                        PValue::Str(sha256_file(&probe_source).unwrap_or_default()),
                    ),
                    ("library", lib_meta),
                ]),
            ),
            ("run", run_record),
            (
                "options",
                PValue::obj(vec![
                    ("cap", PValue::str(normalized.cap.clone())),
                    ("inner_timeout", PValue::Int(normalized.inner_timeout)),
                    ("outer_timeout", PValue::Int(normalized.outer_timeout)),
                    ("step_stride", PValue::Int(normalized.step_stride)),
                    ("memprof", PValue::Bool(normalized.memprof)),
                    ("memprof_rate", PValue::str(normalized.memprof_rate.clone())),
                    ("memprof_sites", PValue::Bool(normalized.memprof_sites)),
                    ("force_gc", PValue::Bool(normalized.force_gc)),
                    ("full_gc", PValue::str(normalized.full_gc.clone())),
                    (
                        "full_gc_max_mb",
                        normalized
                            .full_gc_max_mb
                            .map(PValue::Int)
                            .unwrap_or(PValue::Null),
                    ),
                    (
                        "full_gc_interval_s",
                        normalized
                            .full_gc_interval_s
                            .map(PValue::Float)
                            .unwrap_or(PValue::Null),
                    ),
                    (
                        "objects",
                        normalized.objects.map(PValue::Int).unwrap_or(PValue::Null),
                    ),
                    ("trace", PValue::Bool(normalized.trace)),
                    ("skip_decoded", PValue::Bool(normalized.skip_decoded)),
                    ("policy", PValue::str(normalized.policy.clone())),
                    (
                        "reserve",
                        normalized
                            .reserve
                            .clone()
                            .map(PValue::Str)
                            .unwrap_or(PValue::Null),
                    ),
                    (
                        "margin",
                        normalized
                            .margin
                            .clone()
                            .map(PValue::Str)
                            .unwrap_or(PValue::Null),
                    ),
                    (
                        "decision",
                        normalized
                            .decision
                            .clone()
                            .map(PValue::Str)
                            .unwrap_or(PValue::Null),
                    ),
                    (
                        "rss_log",
                        match (&normalized.rss_log, normalized.no_rss_log) {
                            (Some(value), _) => PValue::str(
                                abs_norm(Path::new(value)).to_string_lossy().into_owned(),
                            ),
                            (None, true) => PValue::Null,
                            (None, false) => PValue::str(
                                abs_norm(&workdir.join("rss-samples.jsonl"))
                                    .to_string_lossy()
                                    .into_owned(),
                            ),
                        },
                    ),
                    (
                        "limb_width",
                        normalized.limb_width.map(PValue::Int).unwrap_or(PValue::Null),
                    ),
                    (
                        "max_nodes",
                        normalized.max_nodes.map(PValue::Int).unwrap_or(PValue::Null),
                    ),
                    (
                        "top_relations",
                        normalized
                            .top_relations
                            .map(PValue::Int)
                            .unwrap_or(PValue::Null),
                    ),
                ]),
            ),
        ]);
        if let Err(error) = write_text_atomic(
            &meta_path,
            &format!("{}\n", meta.dumps_pretty(2, true, true)),
        ) {
            eprintln!("tomont_memory_diagnosis: {error}");
            return 1;
        }
        let parsed = parse_capture(&workdir, &capture_dir);
        report = PValue::obj(vec![("meta", meta), ("parsed", parsed)]);
    }
    let out = match &normalized.out {
        Some(value) => PathBuf::from(value),
        None => workdir.join("measurements.json"),
    };
    if let Err(error) =
        write_text_atomic(&out, &format!("{}\n", report.dumps_pretty(2, true, true)))
    {
        eprintln!("tomont_memory_diagnosis: {error}");
        return 1;
    }
    let parsed = report.get("parsed").unwrap();
    let marks = parsed.get_arr("markers").unwrap_or(&[]);
    println!(
        "tomont_memory_diagnosis: markers={} out={}",
        marks.len(),
        out.display()
    );
    if !marks.is_empty() {
        let mut peak = &marks[0];
        let mut peak_key = peak.get_f64("rss_kb").unwrap_or(0.0);
        for mark in &marks[1..] {
            let key = mark.get_f64("rss_kb").unwrap_or(0.0);
            if key > peak_key {
                peak = mark;
                peak_key = key;
            }
        }
        println!(
            "tomont_memory_diagnosis: peak_marker={} rss_kb={} gc_live_words={} gc_heap_words={} unique_nodes={} total_nodes={} sharing_ratio={}",
            py_value_str(peak.get("label")),
            py_value_str(peak.get("rss_kb")),
            py_value_str(peak.get("gc_live_words")),
            py_value_str(peak.get("gc_heap_words")),
            py_value_str(peak.get("unique_nodes")),
            py_value_str(peak.get("total_nodes")),
            py_value_str(peak.get("sharing_ratio"))
        );
    }
    let checked = parsed.get_bool("checked").unwrap_or(false);
    if let Some(tree) = parsed.get("tree_counters") {
        println!(
            "tomont_memory_diagnosis: tree_counters=outer_branches={} branch_completions={} split_nodes={} max_binary_atoms_per_branch={}",
            py_value_str(tree.get("outer_branches")),
            py_value_str(tree.get("branch_completions")),
            py_value_str(tree.get("split_nodes")),
            py_value_str(tree.get("max_binary_atoms_per_branch"))
        );
    }
    let run_rc = report
        .get("meta")
        .and_then(|m| m.get("run"))
        .and_then(|r| r.get("rc"));
    println!(
        "tomont_memory_diagnosis: verdict_checked={} run_rc={}",
        if checked { "True" } else { "False" },
        py_value_str(run_rc)
    );
    if checked || normalized.parse_only {
        0
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_counters_from_markers_are_derived_not_invented() {
        let mk = |label: &str| PValue::obj(vec![("label", PValue::str(label))]);
        let markers = vec![
            mk("bridge:entry"),
            mk("bridge:solve_residual:bad_nonempty:12"),
            mk("bridge:solve_residual:bad_nonempty:3"),
            mk("bridge:split:node"),
            mk("bridge:done"),
            mk("bridge:entry"),
            mk("bridge:solve_residual:bad_nonempty:5"),
            mk("bridge:split:node"),
            mk("bridge:done"),
        ];
        let summary = summarize_tree_counters(&markers);
        assert_eq!(summary.get_i64("outer_branches"), Some(2));
        assert_eq!(summary.get_i64("branch_completions"), Some(2));
        assert_eq!(summary.get_i64("split_nodes"), Some(2));
        assert_eq!(summary.get_i64("max_binary_atoms_per_branch"), Some(12));
    }

    #[test]
    fn parses_tek_lines() {
        let value = parse_kv_line(
            "TEK_MEM ",
            "TEK_MEM label=step1 rss_kb=1234 ratio=0.5 name=abc",
        );
        assert_eq!(value.get_i64("rss_kb"), Some(1234));
        assert_eq!(value.get_f64("ratio"), Some(0.5));
        assert_eq!(value.get_str("name"), Some("abc"));
    }

    #[test]
    fn compile_policy_appends_to_existing() {
        let mut env = BTreeMap::new();
        apply_compile_memory_policy(&mut env);
        assert_eq!(
            env.get("OCAMLPARAM").map(String::as_str),
            Some(COMPILE_OCAMLPARAM)
        );
        let mut env2 = BTreeMap::new();
        env2.insert("OCAMLPARAM".to_string(), "foo=1".to_string());
        apply_compile_memory_policy(&mut env2);
        assert_eq!(
            env2.get("OCAMLPARAM").map(String::as_str),
            Some("foo=1,_,linscan=1,nodynlink=1,compact=1")
        );
    }

    #[test]
    fn rss_stage_attribution_splits_at_boundary() {
        let dir = std::env::temp_dir().join(format!("tomont_unit_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let log = dir.join("rss.jsonl");
        fs::write(
            &log,
            "{\"elapsed_s\": 0.0, \"epoch_s\": 10.0, \"memory_current_bytes\": 100, \"memory_peak_bytes\": 150}\n{\"elapsed_s\": 1.0, \"epoch_s\": 11.0, \"memory_current_bytes\": 200, \"memory_peak_bytes\": 250}\n{\"elapsed_s\": 2.0, \"epoch_s\": 12.0, \"memory_current_bytes\": 50, \"memory_peak_bytes\": 250}\n",
        )
        .unwrap();
        let summary = summarize_rss_stages(Some(&log), Some(11.0)).unwrap();
        assert_eq!(summary.get_i64("compile_stage_samples"), Some(2));
        assert_eq!(summary.get_i64("runtime_stage_samples"), Some(1));
        assert_eq!(summary.get_i64("compile_stage_peak_bytes"), Some(250));
        assert_eq!(summary.get_str("peak_stage"), Some("compile"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn find_sim_matches_is_utf8_byte_safe() {
        let text = "prefix §e\u{00e9} TEKMERION_ARM_ACCSTEPS_TAC H [1;2] (1--3) tail";
        let matches = find_sim_matches(text);
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].tactic, "TEKMERION_ARM_ACCSTEPS_TAC");
        assert_eq!(matches[0].execth, "H");
        assert_eq!(matches[0].anums, "[1;2]");
        assert_eq!(matches[0].last, "3");
        // A non-ASCII byte sequence before the tactic must not panic even
        // when the scan advances past partial UTF-8 bytes.
        let non_ascii = "§§§§ ARM_ACCSTEPS_TAC H [] (1--7)";
        let matches = find_sim_matches(non_ascii);
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].tactic, "ARM_ACCSTEPS_TAC");
        assert_eq!(matches[0].last, "7");
    }
}
