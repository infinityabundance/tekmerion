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
  fwd_cond_request := None;
  RULE_ASSUM_TAC(REWRITE_RULE [REAL_OF_NUM_CLAUSES; REAL_BITVAL_NOT;
                              ADD_CLAUSES; VAL_WORD_BITVAL]) THEN
  BRIDGE_REWRITE_MODULUS pth THEN
  fwd_factor_rewrite_tac THEN
  BRIDGE_CANON_ZERO_SELECT_TAC THEN
  REWRITE_TAC[FWD_WORD_FLAG_TRUE] THEN
  fwd_decoded_after_flag_tac"#;
pub const DECODED_NEW: &str = r#"let BRIDGE_FWD_MONT_DECODED_TAC exp pth : tactic =
  let _ = exp in
  fwd_cond_request := None;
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
  fwd_decoded_after_flag_tac"#;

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
            "            let tb' = try_tight_bounds !rows_acc !tbl_ref in\n            if tb' != !tbl_ref then solve_residual !rows_acc !forced_acc tb'",
            "            Tek_mem_probe.trace_stage (Printf.sprintf \"bridge:solve_residual:try_tight:entry:%d\" (List.length !rows_acc));\n            let tb' = try_tight_bounds !rows_acc !tbl_ref in\n            if tb' != !tbl_ref then solve_residual !rows_acc !forced_acc tb'",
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
            "      let tbl = fwd_propagate_checked rows tbl0 in",
            "      let tbl = fwd_propagate_checked rows tbl0 in\n      let () = Tek_mem_probe.stage_terms \"bridge:propagated\"\n        (w :: List.map (fun (_,th) -> concl th) asl) in",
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
            "bridge_propagated",
            "      let tbl = fwd_propagate rows tbl0 in",
            "      let tbl = fwd_propagate rows tbl0 in\n      let () = Tek_mem_probe.stage_terms \"bridge:propagated\"\n        (w :: List.map (fun (_,th) -> concl th) asl) in",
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

/// Measurement-only instrumentation for the constant-multiply-mod (cmul)
/// emitted answer.  It is applied to a throw-away copy of an emitted tactic;
/// the tracked emitter and bridge sources are untouched, and every inserted
/// operation only reads GC/RSS/term statistics (or wraps a tactic with an
/// identity marker).  The helper is a leading `let ... in` binding inside the
/// answer expression, so it is in scope for all inlined chunks.
pub const CMUL_MEM_STAGE_HELPER: &str = r#"let tek_mem_stage =
  let t0 = Unix.gettimeofday () in
  let seq = ref 0 in
  let full_mode = try Sys.getenv "TEK_MEM_STAGE_FULL_GC" with Not_found -> "" in
  let rss_kb () =
    try
      let ic = open_in "/proc/self/statm" in
      let line = input_line ic in
      close_in ic;
      match String.split_on_char ' ' line with
      | _ :: res :: _ -> (int_of_string res) * 4
      | _ -> 0
    with _ -> 0 in
  let () =
    Printf.printf "MEM_STAGE seq=0 label=instrumentation:start wall_s=0.000 rss_kb=%d\n%!" (rss_kb ()) in
  let want_full label =
    let matches_token tok =
      tok = "all" || tok = "1" || tok = label ||
      (String.length tok > 7 &&
       String.sub tok 0 7 = "prefix:" &&
       let p = String.sub tok 7 (String.length tok - 7) in
       String.length label >= String.length p &&
       String.sub label 0 (String.length p) = p) in
    full_mode <> "" &&
    List.exists matches_token (String.split_on_char ',' full_mode) in
  fun label ->
    incr seq;
    let s = Gc.quick_stat () in
    let wall = Unix.gettimeofday () -. t0 in
    let full_flag, full_ms, fl, fh, ft, ff =
      if want_full label then begin
        let a = Unix.gettimeofday () in
        let s2 = Gc.stat () in
        let b = Unix.gettimeofday () in
        (1, (b -. a) *. 1000.0, s2.Gc.live_words, s2.Gc.heap_words,
         s2.Gc.top_heap_words, s2.Gc.free_words)
      end else (0, 0.0, -1, -1, -1, -1) in
    Printf.printf "MEM_STAGE seq=%d label=%s wall_s=%.3f rss_kb=%d gc_live_words=%d gc_heap_words=%d gc_top_heap_words=%d gc_free_words=%d gc_minor_words=%.0f gc_major_words=%.0f gc_promoted_words=%.0f gc_minor_collections=%d gc_major_collections=%d gc_forced_major=%d gc_compactions=%d gc_full=%d gc_full_ms=%.3f gc_full_live_words=%d gc_full_heap_words=%d gc_full_top_heap_words=%d gc_full_free_words=%d\n%!" !seq label wall (rss_kb ()) s.Gc.live_words s.Gc.heap_words s.Gc.top_heap_words s.Gc.free_words s.Gc.minor_words s.Gc.major_words s.Gc.promoted_words s.Gc.minor_collections s.Gc.major_collections s.Gc.forced_major_collections s.Gc.compactions full_flag full_ms fl fh ft ff
in
let tek_mem_sampled =
  let counts : (string, int) Hashtbl.t = Hashtbl.create 64 in
  fun label ->
    let n = try Hashtbl.find counts label with Not_found -> 0 in
    Hashtbl.replace counts label (n + 1);
    if n < 8 || n mod 1000 = 0 then
      tek_mem_stage (Printf.sprintf "%s:n_%d" label n)
in
let tek_mem_mark label : tactic =
  fun g -> tek_mem_stage label; ALL_TAC g
in
let tek_mem_sampled_mark label : tactic =
  fun g -> tek_mem_sampled label; ALL_TAC g
in
let tek_mem_probe_first : string -> tactic =
  let seen : (string, bool) Hashtbl.t = Hashtbl.create 64 in
  fun label g ->
    if not (Hashtbl.mem seen label) then begin
      Hashtbl.replace seen label true;
      tek_mem_stage label;
      Tek_mem_probe.mark_tac label g
    end else begin
      tek_mem_sampled label;
      ALL_TAC g
    end
in
"#;

/// The cmul bridge stage anchors.  Every replacement is measurement-only: it
/// inserts `tek_mem_stage`/`tek_mem_sampled`/`tek_mem_probe_first` calls or
/// wraps a tactic with identity markers.  Anchors are generic phrases of the
/// constant-multiply-mod bridge (no task id, modulus literal or register).
pub fn cmul_mem_stage_patches() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        (
            "cmul_pipeline",
            r#"    let pipeline =
      BRIDGE_REWRITE_MODULUS pth THEN
      RULE_ASSUM_TAC(REWRITE_RULE
        [REAL_OF_NUM_CLAUSES; VAL_WORD_BITVAL; REAL_BITVAL_NOT; ADD_CLAUSES]) THEN
      cmr_collect_product_bounds bounds_ref THEN
      cmr_rewrite_product_tac operand THEN
      BRIDGE_CANON_ZERO_SELECT_TAC THEN
      REWRITE_TAC[CMR_WORD_FLAG_TRUE] THEN
      BRIDGE_SPLIT_CONDITIONS_KEEP_TAC THEN
      RULE_ASSUM_TAC BRIDGE_ALG_NORM_ASSUM THEN
      BRIDGE_DECIDE_BITVALS_TAC THEN
      RULE_ASSUM_TAC (CONV_RULE REAL_TO_INT_CONV) THEN
      RULE_ASSUM_TAC cmr_norm_th THEN
      RULE_ASSUM_TAC (REWRITE_RULE CMR_WORD_CMP_RULES) THEN
      REWRITE_TAC CMR_WORD_CMP_RULES THEN
      BRIDGE_DECIDE_BITVALS_TAC THEN
      RULE_ASSUM_TAC cmr_norm_th THEN
      cmr_split_conditions_tac THEN
      (fun g -> cmr_close_branch_tac operand !bounds_ref g)
    in"#,
            r#"    let pipeline =
      tek_mem_probe_first "cmr:pipe:entry" THEN
      BRIDGE_REWRITE_MODULUS pth THEN
      tek_mem_probe_first "cmr:pipe:after_modulus" THEN
      RULE_ASSUM_TAC(REWRITE_RULE
        [REAL_OF_NUM_CLAUSES; VAL_WORD_BITVAL; REAL_BITVAL_NOT; ADD_CLAUSES]) THEN
      tek_mem_probe_first "cmr:pipe:after_real_norm" THEN
      cmr_collect_product_bounds bounds_ref THEN
      tek_mem_probe_first "cmr:pipe:after_collect_bounds" THEN
      cmr_rewrite_product_tac operand THEN
      tek_mem_probe_first "cmr:pipe:after_rewrite_product" THEN
      BRIDGE_CANON_ZERO_SELECT_TAC THEN
      tek_mem_probe_first "cmr:pipe:after_canon_zero" THEN
      REWRITE_TAC[CMR_WORD_FLAG_TRUE] THEN
      tek_mem_probe_first "cmr:pipe:after_flag_true" THEN
      BRIDGE_SPLIT_CONDITIONS_KEEP_TAC THEN
      tek_mem_probe_first "cmr:pipe:after_split_conditions" THEN
      RULE_ASSUM_TAC BRIDGE_ALG_NORM_ASSUM THEN
      tek_mem_probe_first "cmr:pipe:after_alg_norm" THEN
      BRIDGE_DECIDE_BITVALS_TAC THEN
      tek_mem_probe_first "cmr:pipe:after_decide_bitvals_1" THEN
      RULE_ASSUM_TAC (CONV_RULE REAL_TO_INT_CONV) THEN
      tek_mem_probe_first "cmr:pipe:after_real_to_int" THEN
      RULE_ASSUM_TAC cmr_norm_th THEN
      tek_mem_probe_first "cmr:pipe:after_cmr_norm_1" THEN
      RULE_ASSUM_TAC (REWRITE_RULE CMR_WORD_CMP_RULES) THEN
      tek_mem_probe_first "cmr:pipe:after_cmp_rules_assum" THEN
      REWRITE_TAC CMR_WORD_CMP_RULES THEN
      tek_mem_probe_first "cmr:pipe:after_cmp_rules_goal" THEN
      BRIDGE_DECIDE_BITVALS_TAC THEN
      tek_mem_probe_first "cmr:pipe:after_decide_bitvals_2" THEN
      RULE_ASSUM_TAC cmr_norm_th THEN
      tek_mem_probe_first "cmr:pipe:after_cmr_norm_2" THEN
      cmr_split_conditions_tac THEN
      tek_mem_probe_first "cmr:pipe:after_split_conditions_2" THEN
      (fun g -> cmr_close_branch_tac operand !bounds_ref g)
    in"#,
        ),
        (
            "cmul_rewrite_product_tac",
            r#"let cmr_rewrite_product_tac a : tactic = fun (asl,w) ->
  let digit = cmr_find_digit_rule asl a in
  let rules = cmr_product_rules asl in
  if rules = [] then
    failwith "BRIDGE_CMUL_TAC: no decoded product rows to linearise `val c * a'" else
  let conv = REWRITE_CONV (LEFT_ADD_DISTRIB :: CMUL_PULL_FACTOR ::
                           digit :: rules) in
  (CONV_TAC (LAND_CONV (LAND_CONV conv))) (asl,w)"#,
            r#"let cmr_rewrite_product_tac a : tactic = fun (asl,w) ->
  let digit = cmr_find_digit_rule asl a in
  let rules = cmr_product_rules asl in
  if rules = [] then
    failwith "BRIDGE_CMUL_TAC: no decoded product rows to linearise `val c * a'" else
  let conv = REWRITE_CONV (LEFT_ADD_DISTRIB :: CMUL_PULL_FACTOR ::
                           digit :: rules) in
  tek_mem_sampled (Printf.sprintf "cmr:rewrite_product:before:rules_%d" (List.length rules));
  let res = (CONV_TAC (LAND_CONV (LAND_CONV conv))) (asl,w) in
  tek_mem_sampled "cmr:rewrite_product:after";
  res"#,
        ),
        (
            "cmul_propagate",
            r#"let cmr_propagate rows tbl0 =
  let rec loop tbl it =
    if it > 1000 then failwith "cmr_propagate: iteration limit" else
    let changed = ref false in
    let tbl' = List.fold_left (fun tbl (th,form) ->
        cmr_try_row tbl th form changed) tbl rows in
    if !changed then loop tbl' (it+1) else tbl'
  in loop tbl0 0"#,
            r#"let cmr_propagate rows tbl0 =
  tek_mem_sampled (Printf.sprintf "cmr:propagate:entry:rows_%d" (List.length rows));
  let rec loop tbl it =
    if it > 1000 then failwith "cmr_propagate: iteration limit" else
    let changed = ref false in
    tek_mem_sampled (Printf.sprintf "cmr:propagate:iter_%d:before" it);
    let tbl' = List.fold_left (fun tbl (th,form) ->
        cmr_try_row tbl th form changed) tbl rows in
    tek_mem_sampled (Printf.sprintf "cmr:propagate:iter_%d:after_changed_%d:tbl_%d" it (if !changed then 1 else 0) (List.length tbl'));
    if !changed then loop tbl' (it+1) else tbl'
  in loop tbl0 0"#,
        ),
        (
            "cmul_forced_eqs",
            r#"let cmr_forced_eqs tbl atoms =
  List.filter_map (fun a ->
    let (lo,hi) = cmr_tbl_find tbl a in
    match lo,hi with
    | Some(lv,lth), Some(hv,hth) when Num.eq_num lv hv ->
        let goal = mk_eq(a, bridge_int_lit lv) in
        let th = prove(bridge_mk_imps [lth; hth] goal, INT_ARITH_TAC) in
        let eqth = List.fold_left (fun acc h -> MP acc h) th [lth; hth] in
        Some(a,lv,eqth)
    | _ -> None) atoms"#,
            r#"let cmr_forced_eqs tbl atoms =
  tek_mem_sampled (Printf.sprintf "cmr:forced_eqs:entry:atoms_%d:tbl_%d" (List.length atoms) (List.length tbl));
  let res = List.filter_map (fun a ->
    let (lo,hi) = cmr_tbl_find tbl a in
    match lo,hi with
    | Some(lv,lth), Some(hv,hth) when Num.eq_num lv hv ->
        let goal = mk_eq(a, bridge_int_lit lv) in
        let th = prove(bridge_mk_imps [lth; hth] goal, INT_ARITH_TAC) in
        let eqth = List.fold_left (fun acc h -> MP acc h) th [lth; hth] in
        Some(a,lv,eqth)
    | _ -> None) atoms in
  tek_mem_sampled (Printf.sprintf "cmr:forced_eqs:done:forced_%d" (List.length res));
  res"#,
        ),
        (
            "cmul_solve_linear",
            r#"let cmr_solve_linear goal rows =
  let reduce f cb basis ="#,
            r#"let cmr_solve_linear goal rows =
  tek_mem_sampled (Printf.sprintf "cmr:solve_linear:entry:rows_%d" (List.length rows));
  let reduce f cb basis ="#,
        ),
        (
            "cmul_solve_linear_done",
            r#"  List.filter_map (fun (i,q) ->
      let (n,d) = numdom q in
      let w = Num.mult_num n (Num.div_num den d) in
      if Num.eq_num w cmr_zero then None
      else if not (Num.is_integer_num w) then
        failwith "CMR_REAL: non-integral certificate weight"
      else Some(i,w)) cb"#,
            r#"  let ws = List.filter_map (fun (i,q) ->
      let (n,d) = numdom q in
      let w = Num.mult_num n (Num.div_num den d) in
      if Num.eq_num w cmr_zero then None
      else if not (Num.is_integer_num w) then
        failwith "CMR_REAL: non-integral certificate weight"
      else Some(i,w)) cb in
  tek_mem_sampled (Printf.sprintf "cmr:solve_linear:done:weights_%d" (List.length ws));
  ws"#,
        ),
        (
            "cmul_eliminate",
            r#"let cmr_eliminate target rows free =
  let is_free a = List.exists (aconv a) free in"#,
            r#"let cmr_eliminate target rows free =
  tek_mem_sampled (Printf.sprintf "cmr:eliminate:entry:rows_%d:free_%d" (List.length rows) (List.length free));
  let is_free a = List.exists (aconv a) free in"#,
        ),
        (
            "cmul_eliminate_done",
            r#"        bridge_lf_add acc (bridge_lf_scale (Num.minus_num alpha) bf)) target !basis in
  f"#,
            r#"        bridge_lf_add acc (bridge_lf_scale (Num.minus_num alpha) bf)) target !basis in
  tek_mem_sampled (Printf.sprintf "cmr:eliminate:done:basis_%d" (List.length !basis));
  f"#,
        ),
        (
            "cmul_combine_theorems",
            r#"let cmr_combine_theorems rows weights =
  let pieces = List.filter_map (fun (i,k) ->
      if Num.eq_num k cmr_zero then None else
      let th = fst (List.nth rows i) in
      if Num.lt_num k cmr_zero then
        Some (cmr_eq_scale (SYM th) (Num.minus_num k))
      else
        Some (cmr_eq_scale th k)) weights in
  match pieces with
  | [] -> failwith "CMR_REAL: empty linear combination"
  | p0 :: ps -> List.fold_left (fun acc p -> cmr_eq_add acc p) p0 ps"#,
            r#"let cmr_combine_theorems rows weights =
  tek_mem_sampled (Printf.sprintf "cmr:combine:entry:weights_%d" (List.length weights));
  let pieces = List.filter_map (fun (i,k) ->
      if Num.eq_num k cmr_zero then None else
      let th = fst (List.nth rows i) in
      if Num.lt_num k cmr_zero then
        Some (cmr_eq_scale (SYM th) (Num.minus_num k))
      else
        Some (cmr_eq_scale th k)) weights in
  tek_mem_sampled (Printf.sprintf "cmr:combine:pieces_%d" (List.length pieces));
  let res = match pieces with
  | [] -> failwith "CMR_REAL: empty linear combination"
  | p0 :: ps -> List.fold_left (fun acc p -> cmr_eq_add acc p) p0 ps in
  tek_mem_sampled "cmr:combine:done";
  res"#,
        ),
        (
            "cmul_split_conditions_go",
            r#"let rec cmr_split_conditions_go done_ (asl,w) =
  let cands = List.filter (fun p ->
      not (List.exists (aconv p) done_)) (cmr_condition_terms (asl,w)) in
  match List.find_opt (fun p -> not (cmr_condition_decided asl p)) cands with"#,
            r#"let rec cmr_split_conditions_go done_ (asl,w) =
  let cands = List.filter (fun p ->
      not (List.exists (aconv p) done_)) (cmr_condition_terms (asl,w)) in
  tek_mem_sampled (Printf.sprintf "cmr:split_conditions:depth_%d:cands_%d:asl_%d" (List.length done_) (List.length cands) (List.length asl));
  match List.find_opt (fun p -> not (cmr_condition_decided asl p)) cands with"#,
        ),
        (
            "cmul_try_force_atom_once",
            r#"let cmr_try_force_atom_once rows extra_facts tbl target max_rows fuel0 =
  let rec grow frontier selected fuel ="#,
            r#"let cmr_try_force_atom_once rows extra_facts tbl target max_rows fuel0 =
  tek_mem_sampled (Printf.sprintf "cmr:force_atom_once:entry:rows_%d:max_rows_%d:fuel_%d" (List.length rows) max_rows fuel0);
  let rec grow frontier selected fuel ="#,
        ),
        (
            "cmul_force_atom_once_prove",
            r#"        | None ->
            (mk_eq(target, bridge_int_lit v), fun h -> h) in
      let th ="#,
            r#"        | None ->
            (mk_eq(target, bridge_int_lit v), fun h -> h) in
      tek_mem_sampled (Printf.sprintf "cmr:force_atom_once:prove:ths_%d:atoms_%d:v_%s" (List.length ths) (List.length atoms) (Num.string_of_num v));
      let th ="#,
        ),
        (
            "cmul_force_atom_once_prove_done",
            r#"      let h = List.fold_left (fun acc h -> MP acc h) th ths in
      Some(conv h)
    with Failure _ -> None in"#,
            r#"      tek_mem_sampled "cmr:force_atom_once:prove_done";
      let h = List.fold_left (fun acc h -> MP acc h) th ths in
      Some(conv h)
    with Failure _ ->
      tek_mem_sampled (Printf.sprintf "cmr:force_atom_once:prove_failed:ths_%d:atoms_%d:v_%s" (List.length ths) (List.length atoms) (Num.string_of_num v));
      None in"#,
        ),
        (
            "cmul_try_force_atom",
            r#"    | (mr,fu) :: rest ->
        (match cmr_try_force_atom_once rows extra_facts tbl target mr fu with
         | Some _ as res -> res
         | None -> go rest) in
  go attempts"#,
            r#"    | (mr,fu) :: rest ->
        tek_mem_sampled (Printf.sprintf "cmr:force_atom:attempt_mr_%d:fu_%d" mr fu);
        (match cmr_try_force_atom_once rows extra_facts tbl target mr fu with
         | Some _ as res -> res
         | None -> go rest) in
  go attempts"#,
        ),
        (
            "cmul_try_force_bound_prove",
            r#"  let goal = if side = 0 then BRIDGE_INT_LE (bridge_int_lit v) target
             else BRIDGE_INT_LE target (bridge_int_lit v) in
  try
    let th ="#,
            r#"  let goal = if side = 0 then BRIDGE_INT_LE (bridge_int_lit v) target
             else BRIDGE_INT_LE target (bridge_int_lit v) in
  tek_mem_sampled (Printf.sprintf "cmr:force_bound:prove:ths_%d:max_rows_%d" (List.length ths) max_rows);
  try
    let th ="#,
        ),
        (
            "cmul_try_contradiction",
            r#"let cmr_try_contradiction rows extra_facts tbl target max_rows =
  let rec grow frontier selected fuel ="#,
            r#"let cmr_try_contradiction rows extra_facts tbl target max_rows =
  tek_mem_sampled (Printf.sprintf "cmr:contradiction:entry:rows_%d:max_rows_%d" (List.length rows) max_rows);
  let rec grow frontier selected fuel ="#,
        ),
        (
            "cmul_prove_w_lt_p",
            r#"let cmr_prove_w_lt_p rows tbl atoms forbidden w_int_tm pnum =
  let rec pick i ="#,
            r#"let cmr_prove_w_lt_p rows tbl atoms forbidden w_int_tm pnum =
  tek_mem_sampled (Printf.sprintf "cmr:prove_w_lt_p:entry:rows_%d:atoms_%d" (List.length rows) (List.length atoms));
  let rec pick i ="#,
        ),
        (
            "cmul_prove_w_lt_p_done",
            r#"  let lt_int = EQ_MP (ISPECL [bridge_int_lit pnum; w_int_tm] CMR_LE_FALSE_LT) le_false in
  lt_int"#,
            r#"  let lt_int = EQ_MP (ISPECL [bridge_int_lit pnum; w_int_tm] CMR_LE_FALSE_LT) le_false in
  tek_mem_sampled "cmr:prove_w_lt_p:done";
  lt_int"#,
        ),
        (
            "cmul_derive_shift_facts_entry",
            r#"let cmr_derive_shift_facts rows tbl =
  let big = cmr_pow2 64 in"#,
            r#"let cmr_derive_shift_facts rows tbl =
  tek_mem_sampled (Printf.sprintf "cmr:shift_facts:entry:rows_%d:tbl_%d" (List.length rows) (List.length tbl));
  let big = cmr_pow2 64 in"#,
        ),
        (
            "cmul_derive_shift_facts_done",
            r#"      cmr_tbl_set tb s (lo_s, Some(Num.sub_num m cmr_one, s_bound))) tbl !bound_updates in
  (!facts, tbl_out)"#,
            r#"      cmr_tbl_set tb s (lo_s, Some(Num.sub_num m cmr_one, s_bound))) tbl !bound_updates in
  tek_mem_sampled (Printf.sprintf "cmr:shift_facts:done:facts_%d:tbl_%d" (List.length !facts) (List.length tbl_out));
  (!facts, tbl_out)"#,
        ),
        (
            "cmul_close_branch_start",
            r#"let cmr_close_branch_tac operand bounds : tactic = fun (asl,w) ->
  let (dividend, pterm, pnum, w_num) = cmr_parse_close_goal w in
  let (w_int_tm, w_eq_int_th) = cmr_expand_bignum_int w_num in"#,
            r#"let cmr_close_branch_tac operand bounds : tactic = fun (asl,w) ->
  tek_mem_sampled (Printf.sprintf "cmr:close:entry:asl_%d" (List.length asl));
  let (dividend, pterm, pnum, w_num) = cmr_parse_close_goal w in
  tek_mem_sampled "cmr:close:parsed";
  let (w_int_tm, w_eq_int_th) = cmr_expand_bignum_int w_num in
  tek_mem_sampled "cmr:close:expanded_w";"#,
        ),
        (
            "cmul_close_branch_w_form",
            r#"    | None -> failwith "CMR_REAL: cannot linearise written bignum" in
  let (d_int_tm, d_eq_int_th) = cmr_expand_num_int dividend in"#,
            r#"    | None -> failwith "CMR_REAL: cannot linearise written bignum" in
  tek_mem_sampled "cmr:close:w_form";
  let (d_int_tm, d_eq_int_th) = cmr_expand_num_int dividend in
  tek_mem_sampled "cmr:close:expanded_d";"#,
        ),
        (
            "cmul_close_branch_d_form",
            r#"    | None -> failwith "CMR_REAL: cannot linearise dividend" in
  let rows0 = cmr_initial_rows asl in
  let extra_base = List.filter_map (fun (_,th) -> cmr_arith_fact_of_th th) asl in
  let prod_facts = cmr_q_derive_product_bounds (List.map snd asl) in
  let atoms_pre = setify (cmr_collect_atoms rows0 @ cmr_lf_atoms w_form @ cmr_lf_atoms d_form) in
  let (word_rows_th, word_bounds) =
    cmr_q_linearise_word_ops atoms_pre (List.map snd asl) in
  let word_row_pairs = List.filter_map (fun th ->
      match bridge_lf_row_of_thm th with
      | Some f when not (cmr_lf_zero f) -> Some(th,f)
      | _ -> None) word_rows_th in
  let rows = rows0 @ word_row_pairs in
  let extra_facts = extra_base @ prod_facts in
  let atoms = setify (cmr_collect_atoms rows @ cmr_lf_atoms w_form @
                      cmr_lf_atoms d_form @ List.map (fun (a,_,_,_) -> a) word_bounds) in
  let target_form = bridge_lf_add d_form (bridge_lf_neg w_form) in
  let tbl0 = cmr_initial_tbl atoms in"#,
            r#"    | None -> failwith "CMR_REAL: cannot linearise dividend" in
  tek_mem_sampled "cmr:close:d_form";
  let rows0 = cmr_initial_rows asl in
  tek_mem_sampled (Printf.sprintf "cmr:close:rows_%d" (List.length rows0));
  let extra_base = List.filter_map (fun (_,th) -> cmr_arith_fact_of_th th) asl in
  let prod_facts = cmr_q_derive_product_bounds (List.map snd asl) in
  tek_mem_sampled (Printf.sprintf "cmr:close:prod_facts_%d" (List.length prod_facts));
  let atoms_pre = setify (cmr_collect_atoms rows0 @ cmr_lf_atoms w_form @ cmr_lf_atoms d_form) in
  let (word_rows_th, word_bounds) =
    cmr_q_linearise_word_ops atoms_pre (List.map snd asl) in
  tek_mem_sampled (Printf.sprintf "cmr:close:wordops_rows_%d:bounds_%d" (List.length word_rows_th) (List.length word_bounds));
  let word_row_pairs = List.filter_map (fun th ->
      match bridge_lf_row_of_thm th with
      | Some f when not (cmr_lf_zero f) -> Some(th,f)
      | _ -> None) word_rows_th in
  let rows = rows0 @ word_row_pairs in
  let extra_facts = extra_base @ prod_facts in
  let atoms = setify (cmr_collect_atoms rows @ cmr_lf_atoms w_form @
                      cmr_lf_atoms d_form @ List.map (fun (a,_,_,_) -> a) word_bounds) in
  tek_mem_sampled (Printf.sprintf "cmr:close:atoms_%d" (List.length atoms));
  let target_form = bridge_lf_add d_form (bridge_lf_neg w_form) in
  let tbl0 = cmr_initial_tbl atoms in
  tek_mem_sampled (Printf.sprintf "cmr:close:tbl0_%d" (List.length tbl0));"#,
        ),
        (
            "cmul_close_branch_guard_free",
            r#"    | None -> failwith "BRIDGE_CMUL_TAC: guard bound `a < p` not found in int context" in
  let ia_opt = cmr_find_atom_by_num atoms operand in
  let input_atoms = match ia_opt with
    | Some ia ->
        List.concat (List.filter_map (fun (_,(xs,_)) ->
          if not (Num.eq_num (bridge_lf_coeff ia xs) cmr_zero) then
            Some (List.filter (fun (a,_) -> not (aconv a ia)) xs)
          else None) rows)
    | None -> [] in
  let free_atoms = List.map fst input_atoms in"#,
            r#"    | None -> failwith "BRIDGE_CMUL_TAC: guard bound `a < p` not found in int context" in
  tek_mem_sampled "cmr:close:guard_bound";
  let ia_opt = cmr_find_atom_by_num atoms operand in
  let input_atoms = match ia_opt with
    | Some ia ->
        List.concat (List.filter_map (fun (_,(xs,_)) ->
          if not (Num.eq_num (bridge_lf_coeff ia xs) cmr_zero) then
            Some (List.filter (fun (a,_) -> not (aconv a ia)) xs)
          else None) rows)
    | None -> [] in
  let free_atoms = List.map fst input_atoms in
  tek_mem_sampled (Printf.sprintf "cmr:close:free_atoms_%d" (List.length free_atoms));"#,
        ),
        (
            "cmul_close_branch_propagate",
            r#"    try
      let tbl = cmr_propagate rows tbl0 in
      let (shift_facts, tbl) = cmr_derive_shift_facts rows tbl in
      let extra_facts = extra_facts @ shift_facts in
      let forced = cmr_forced_eqs tbl atoms in"#,
            r#"    try
      tek_mem_sampled (Printf.sprintf "cmr:close:before_propagate:rows_%d:tbl_%d" (List.length rows) (List.length tbl0));
      let tbl = cmr_propagate rows tbl0 in
      tek_mem_sampled (Printf.sprintf "cmr:close:after_propagate:rows_%d:tbl_%d" (List.length rows) (List.length tbl));
      let (shift_facts, tbl) = cmr_derive_shift_facts rows tbl in
      tek_mem_sampled (Printf.sprintf "cmr:close:after_shift:facts_%d:tbl_%d" (List.length shift_facts) (List.length tbl));
      let extra_facts = extra_facts @ shift_facts in
      let forced = cmr_forced_eqs tbl atoms in
      tek_mem_sampled (Printf.sprintf "cmr:close:after_forced_eqs:forced_%d" (List.length forced));"#,
        ),
        (
            "cmul_close_branch_solve_residual",
            r#"      let rec solve_residual rows_acc forced_acc tbl_acc =
        let row_forms = List.map snd rows_acc in
        let residual = cmr_eliminate target_form row_forms free_atoms in
        let bad = List.filter (fun (a,k) ->
            not (Num.eq_num (Num.mod_num k pnum) cmr_zero)) (fst residual) in
        let bad = List.filter (fun (a,_) ->
            not (List.exists (fun (a',_,_) -> aconv a a') forced_acc)) bad in
        if bad = [] then (rows_acc, residual, forced_acc, tbl_acc)"#,
            r#"      let rec solve_residual rows_acc forced_acc tbl_acc =
        tek_mem_sampled (Printf.sprintf "cmr:solve_residual:entry:rows_%d:forced_%d" (List.length rows_acc) (List.length forced_acc));
        let row_forms = List.map snd rows_acc in
        let residual = cmr_eliminate target_form row_forms free_atoms in
        tek_mem_sampled (Printf.sprintf "cmr:solve_residual:after_eliminate:resid_%d" (List.length (fst residual)));
        let bad = List.filter (fun (a,k) ->
            not (Num.eq_num (Num.mod_num k pnum) cmr_zero)) (fst residual) in
        let bad = List.filter (fun (a,_) ->
            not (List.exists (fun (a',_,_) -> aconv a a') forced_acc)) bad in
        tek_mem_sampled (Printf.sprintf "cmr:solve_residual:bad_%d" (List.length bad));
        if bad = [] then (rows_acc, residual, forced_acc, tbl_acc)"#,
        ),
        (
            "cmul_close_branch_force_atom_loop",
            r#"          List.iter (fun (a,_) ->
            if not (List.exists (fun (a',_,_) -> aconv a a') !forced_acc) then begin
              match cmr_try_force_atom !rows_acc extra_facts !tbl_ref a 8 with
              | Some(v,eqth) ->"#,
            r#"          List.iter (fun (a,_) ->
            if not (List.exists (fun (a',_,_) -> aconv a a') !forced_acc) then begin
              tek_mem_sampled (Printf.sprintf "cmr:solve_residual:force_atom:entry:rows_%d:forced_%d" (List.length !rows_acc) (List.length !forced_acc));
              match cmr_try_force_atom !rows_acc extra_facts !tbl_ref a 8 with
              | Some(v,eqth) ->"#,
        ),
        (
            "cmul_close_branch_force_atom_success",
            r#"                  rows_acc := !rows_acc @ [(eqth, form)];
                  forced_acc := !forced_acc @ [(a,v,eqth)];
                  tbl_ref := update_tbl_eq !tbl_ref a v eqth;
                  progressed := true"#,
            r#"                  rows_acc := !rows_acc @ [(eqth, form)];
                  forced_acc := !forced_acc @ [(a,v,eqth)];
                  tbl_ref := update_tbl_eq !tbl_ref a v eqth;
                  tek_mem_sampled (Printf.sprintf "cmr:solve_residual:force_atom:success:rows_%d:forced_%d" (List.length !rows_acc) (List.length !forced_acc));
                  progressed := true"#,
        ),
        (
            "cmul_close_branch_after_solve",
            r#"      let (rows_plus, residual, forced_all, tbl_solved) =
        solve_residual rows_plus forced tbl in
      let row_forms = List.map snd rows_plus in"#,
            r#"      let (rows_plus, residual, forced_all, tbl_solved) =
        solve_residual rows_plus forced tbl in
      tek_mem_sampled (Printf.sprintf "cmr:close:after_solve_residual:rows_%d:forced_%d" (List.length rows_plus) (List.length forced_all));
      let row_forms = List.map snd rows_plus in"#,
        ),
        (
            "cmul_close_branch_quotient",
            r#"      let quotient_opt =
        try Some(cmr_quotient pnum residual)"#,
            r#"      let quotient_opt =
        tek_mem_sampled "cmr:close:before_quotient";
        try Some(cmr_quotient pnum residual)"#,
        ),
        (
            "cmul_close_branch_after_quotient",
            r#"          | None -> raise (Failure s)) in
      let q_form = match quotient_opt with Some q -> q | None -> assert false in"#,
            r#"          | None -> raise (Failure s)) in
      tek_mem_sampled "cmr:close:after_quotient";
      let q_form = match quotient_opt with Some q -> q | None -> assert false in"#,
        ),
        (
            "cmul_close_branch_convert",
            r#"      let q_num_tm = cmr_num_lin_term q_form in
      let right_num = mk_binop `(+):num->num->num`
          (mk_binop `(*):num->num->num` q_num_tm pterm) w_num in
      let want_num_eq_tm = mk_eq(dividend, right_num) in
      let w_conv = BIGNUM_OF_WORDLIST_CONV w_num in
      let th_w = REWRITE_CONV [w_conv] want_num_eq_tm in
      let expanded = rand (concl th_w) in
      let th_i = NUM_TO_INT_CONV expanded in"#,
            r#"      let q_num_tm = cmr_num_lin_term q_form in
      tek_mem_sampled "cmr:close:q_num_tm";
      let right_num = mk_binop `(+):num->num->num`
          (mk_binop `(*):num->num->num` q_num_tm pterm) w_num in
      let want_num_eq_tm = mk_eq(dividend, right_num) in
      tek_mem_sampled "cmr:close:want_num_eq";
      let w_conv = BIGNUM_OF_WORDLIST_CONV w_num in
      let th_w = REWRITE_CONV [w_conv] want_num_eq_tm in
      tek_mem_sampled "cmr:close:th_w";
      let expanded = rand (concl th_w) in
      let th_i = NUM_TO_INT_CONV expanded in
      tek_mem_sampled "cmr:close:th_i";"#,
        ),
        (
            "cmul_close_branch_linear",
            r#"      let weights = cmr_solve_linear goal_form row_forms in
      let combined = cmr_combine_theorems rows_plus weights in
      let imp = try prove(bridge_mk_imps [combined] want_int_tm, INT_ARITH_TAC)
        with _ -> failwith "CMR_REAL: linear certificate did not bridge to goal" in
      let want_int_th = MP imp combined in
      let want_num_eq_th = EQ_MP (SYM th_conv) want_int_th in"#,
            r#"      tek_mem_sampled (Printf.sprintf "cmr:close:before_solve_linear:rows_%d" (List.length row_forms));
      let weights = cmr_solve_linear goal_form row_forms in
      tek_mem_sampled (Printf.sprintf "cmr:close:after_solve_linear:weights_%d" (List.length weights));
      let combined = cmr_combine_theorems rows_plus weights in
      tek_mem_sampled "cmr:close:after_combine";
      let imp = try prove(bridge_mk_imps [combined] want_int_tm, INT_ARITH_TAC)
        with _ -> failwith "CMR_REAL: linear certificate did not bridge to goal" in
      tek_mem_sampled "cmr:close:after_final_imp";
      let want_int_th = MP imp combined in
      let want_num_eq_th = EQ_MP (SYM th_conv) want_int_th in"#,
        ),
        (
            "cmul_close_branch_ltp",
            r#"      let lt_int = cmr_prove_w_lt_p rows tbl_final atoms forbidden w_int_tm pnum in
      let lt_int' = REWRITE_RULE[GSYM w_eq_int_th] lt_int in"#,
            r#"      tek_mem_sampled (Printf.sprintf "cmr:close:before_prove_w_lt_p:tbl_%d" (List.length tbl_final));
      let lt_int = cmr_prove_w_lt_p rows tbl_final atoms forbidden w_int_tm pnum in
      tek_mem_sampled "cmr:close:after_prove_w_lt_p";
      let lt_int' = REWRITE_RULE[GSYM w_eq_int_th] lt_int in"#,
        ),
        (
            "cmul_close_branch_accept",
            r#"       | None -> failwith "CMR_REAL: lost branch contradiction proof") in
  ACCEPT_TAC final_th (asl,w)"#,
            r#"       | None -> failwith "CMR_REAL: lost branch contradiction proof") in
  tek_mem_sampled "cmr:close:before_accept";
  ACCEPT_TAC final_th (asl,w)"#,
        ),
        (
            "cmul_bridge_tac_entry",
            r#"let BRIDGE_CMUL_TAC pth : tactic =
  fun g0 ->
    let (asl0,w0) = g0 in"#,
            r#"let BRIDGE_CMUL_TAC pth : tactic =
  fun g0 ->
    tek_mem_stage "cmr:bridge_tac:entry";
    let (asl0,w0) = g0 in"#,
        ),
        (
            "cmul_bridge_tac_bounds",
            r#"    let bounds_ref = ref [] in
    let pipeline ="#,
            r#"    let bounds_ref = ref [] in
    tek_mem_sampled (Printf.sprintf "cmr:bridge_tac:pre_pipeline:asl_%d" (List.length asl0));
    let pipeline ="#,
        ),
        (
            "cmul_bridge_tac_run",
            r#"    in
    pipeline g0
in
(fun g ->"#,
            r#"    in
    tek_mem_sampled "cmr:bridge_tac:before_pipeline_run";
    let tek_res = pipeline g0 in
    tek_mem_sampled "cmr:bridge_tac:after_pipeline_run";
    tek_res
in
(fun g ->"#,
        ),
    ]
}

/// Wrap the x86 accumulate-step call with per-step compact stage markers.  The
/// wrapper has the same step sequence as `X86_ACCSTEPS_TAC` (same MAP_EVERY,
/// same `X86_ACCSTEP_TAC`, same arguments); it only prints MEM_STAGE before
/// and after each step.
fn wrap_cmul_simulation(text: &str) -> Result<(String, PValue), String> {
    let needle = "X86_ACCSTEPS_TAC ";
    let count = text.matches(needle).count();
    if count != 1 {
        return Err(format!(
            "cmul simulation anchor: expected 1 occurrence of {needle:?}, got {count}"
        ));
    }
    let start = text.find(needle).unwrap();
    let line_start = text[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line_end = text[start..]
        .find('\n')
        .map(|i| start + i)
        .unwrap_or(text.len());
    let line = &text[line_start..line_end];
    let rest = line
        .strip_prefix(needle)
        .ok_or_else(|| "cmul simulation line does not start with the tactic".to_string())?;
    let body = rest
        .strip_suffix(" THEN")
        .ok_or_else(|| format!("cmul simulation line does not end with THEN: {line:?}"))?;
    let paren = body
        .rfind(" (")
        .ok_or_else(|| format!("cmul simulation line has no range: {line:?}"))?;
    let head = body[..paren].trim();
    let range = body[paren + 1..].trim();
    let (execth, anums) = head
        .split_once(' ')
        .ok_or_else(|| format!("cmul simulation line has no exec/anums: {line:?}"))?;
    let replacement = format!(
        r#"(fun tek_th tek_anums tek_snums ->
  MAP_EVERY (fun tek_n ->
    (fun tek_g ->
      tek_mem_stage (Printf.sprintf "sim:%d:before_aflag_%d" tek_n (if mem tek_n tek_anums then 1 else 0));
      let tek_gs = X86_ACCSTEP_TAC tek_th (mem tek_n tek_anums) ("s" ^ string_of_int tek_n) tek_g in
      tek_mem_stage (Printf.sprintf "sim:%d:after" tek_n);
      tek_gs)) tek_snums) {} {} {} THEN"#,
        execth.trim(),
        anums.trim(),
        range
    );
    let mut out = String::with_capacity(text.len() + replacement.len());
    out.push_str(&text[..line_start]);
    out.push_str(&replacement);
    out.push_str(&text[line_end..]);
    Ok((
        out,
        PValue::obj(vec![
            ("what", PValue::str("cmul_simulation_wrapper")),
            ("execth", PValue::str(execth.trim())),
            ("last", PValue::str(range.trim())),
        ]),
    ))
}

/// Instrument the final emitted tactic chain: insert compact/probe stage
/// markers around the post-simulation closing stages and wrap the final
/// `BRIDGE_CMUL_TAC <modulus>` application to print exit markers.  The
/// modulus argument is read from the answer text, never hardcoded.
fn instrument_cmul_final_tactic(text: &str) -> Result<(String, PValue), String> {
    let mut current = text.to_string();
    let mut repairs: Vec<PValue> = Vec::new();
    for (what, old, new) in [
        (
            "cmul_final_entry",
            "(fun g ->\n  try\n    (",
            "(fun g ->\n  try\n    (tek_mem_probe_first \"top:before_tactic\" THEN\n",
        ),
        (
            "cmul_final_ensures",
            "ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN STRIP_TAC THEN",
            "tek_mem_probe_first \"top:before_ensures_final\" THEN\nENSURES_FINAL_STATE_TAC THEN tek_mem_probe_first \"top:after_ensures_final\" THEN\nASM_REWRITE_TAC[] THEN tek_mem_probe_first \"top:after_asm_rewrite_1\" THEN\nSTRIP_TAC THEN tek_mem_probe_first \"top:after_strip\" THEN",
        ),
        (
            "cmul_final_sym_lexpand",
            "CONV_TAC SYM_CONV THEN CONV_TAC(RAND_CONV BIGNUM_LEXPAND_CONV) THEN",
            "tek_mem_probe_first \"top:before_sym\" THEN\nCONV_TAC SYM_CONV THEN tek_mem_probe_first \"top:after_sym\" THEN\nCONV_TAC(RAND_CONV BIGNUM_LEXPAND_CONV) THEN tek_mem_probe_first \"top:after_lexpand\" THEN",
        ),
        (
            "cmul_final_assum_rewrite",
            "ASM_REWRITE_TAC[] THEN\nRULE_ASSUM_TAC(REWRITE_RULE [REAL_BITVAL_NOT; ADD_CLAUSES; VAL_WORD_BITVAL]) THEN\n",
            "ASM_REWRITE_TAC[] THEN tek_mem_probe_first \"top:after_asm_rewrite_2\" THEN\nRULE_ASSUM_TAC(REWRITE_RULE [REAL_BITVAL_NOT; ADD_CLAUSES; VAL_WORD_BITVAL]) THEN tek_mem_probe_first \"top:after_assum_rewrite\" THEN\n",
        ),
        (
            "cmul_final_discard_state",
            "THEN\nDISCARD_STATE_TAC ",
            "THEN tek_mem_probe_first \"top:before_discard_state\" THEN\nDISCARD_STATE_TAC ",
        ),
    ] {
        let count = current.matches(old).count();
        if count != 1 {
            return Err(format!(
                "cmul final anchor {what}: expected 1 occurrence, got {count}"
            ));
        }
        current = current.replacen(old, new, 1);
        repairs.push(PValue::obj(vec![
            ("what", PValue::str(what)),
            ("count", PValue::Int(1)),
        ]));
    }
    // Wrap the final `BRIDGE_CMUL_TAC <arg>` line generically.
    let needle = "\nBRIDGE_CMUL_TAC ";
    let count = current.matches(needle).count();
    if count != 1 {
        return Err(format!(
            "cmul final bridge anchor: expected 1 occurrence, got {count}"
        ));
    }
    let start = current.find(needle).unwrap() + 1;
    let after = &current[start..];
    let arg_end = after
        .find(") g")
        .ok_or_else(|| "cmul final bridge call has no `) g` terminator".to_string())?;
    let arg = &after["BRIDGE_CMUL_TAC ".len()..arg_end];
    let replacement = format!(
        r#"tek_mem_probe_first "top:after_discard_state" THEN
(fun tek_g ->
  tek_mem_stage "cmr:tactic:entry";
  let tek_res = (Tek_mem_probe.mark_tac "cmr:tactic:entry" THEN BRIDGE_CMUL_TAC {}) tek_g in
  tek_mem_stage "cmr:tactic:exit";
  tek_res)) g"#,
        arg
    );
    let consumed = arg_end + ") g".len();
    let mut out = String::with_capacity(current.len() + replacement.len());
    out.push_str(&current[..start]);
    out.push_str(&replacement);
    out.push_str(&current[start + consumed..]);
    repairs.push(PValue::obj(vec![
        ("what", PValue::str("cmul_final_bridge_call")),
        ("count", PValue::Int(1)),
    ]));
    Ok((out, PValue::Arr(repairs)))
}

/// Measurement-only instrumentation of a cmul emitted answer/tactic text.
/// Refuses any answer that does not contain the generic cmul bridge anchors.
pub fn instrument_cmul_answer(text: &str) -> Result<(String, PValue), String> {
    if !text.starts_with("(\n") {
        return Err("instrument_cmul_answer: answer does not start with `(\\n`".to_string());
    }
    let mut current = text.to_string();
    let mut replacements: Vec<PValue> = Vec::new();
    for (what, old, new) in cmul_mem_stage_patches() {
        let count = current.matches(old).count();
        if count != 1 {
            return Err(format!(
                "instrument_cmul_answer: anchor {what}: expected 1 occurrence, got {count}"
            ));
        }
        current = current.replacen(old, new, 1);
        replacements.push(PValue::obj(vec![
            ("what", PValue::str(what)),
            ("count", PValue::Int(1)),
        ]));
    }
    let (next, sim_meta) = wrap_cmul_simulation(&current)?;
    current = next;
    replacements.push(sim_meta);
    let (next, final_meta) = instrument_cmul_final_tactic(&current)?;
    current = next;
    if let PValue::Arr(items) = final_meta {
        replacements.extend(items);
    } else {
        replacements.push(final_meta);
    }
    let injected = format!("({}\n{}", CMUL_MEM_STAGE_HELPER, &current[2..]);
    let meta = PValue::obj(vec![
        (
            "schema",
            PValue::str("tekmerion.cmul-mem-stage-instrumentation/v1"),
        ),
        ("replacements", PValue::Arr(replacements)),
        (
            "instrumented_sha256",
            PValue::Str(sha256_bytes(injected.as_bytes())),
        ),
        ("instrumented_bytes", PValue::Int(injected.len() as i64)),
        ("instrumentation_only", PValue::Bool(true)),
    ]);
    Ok((injected, meta))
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
    // Measurement-only helper mode: instrument a saved cmul emitted tactic
    // without generating or running a capture.  This is used by the allocation
    // diagnosis and never touches the verdict path.
    let mut instrument_in: Option<&str> = None;
    let mut instrument_out: Option<&str> = None;
    let mut index = 0usize;
    while index < argv.len() {
        if argv[index] == "--instrument-tactic-in" && index + 1 < argv.len() {
            instrument_in = Some(&argv[index + 1]);
            index += 2;
            continue;
        }
        if argv[index] == "--instrument-tactic-out" && index + 1 < argv.len() {
            instrument_out = Some(&argv[index + 1]);
            index += 2;
            continue;
        }
        index += 1;
    }
    if instrument_in.is_some() || instrument_out.is_some() {
        let (Some(input), Some(output)) = (instrument_in, instrument_out) else {
            eprintln!(
                "tomont_memory_diagnosis: --instrument-tactic-in and --instrument-tactic-out must be given together"
            );
            return 2;
        };
        let text = match fs::read_to_string(input) {
            Ok(text) => text,
            Err(error) => {
                eprintln!("tomont_memory_diagnosis: cannot read {input}: {error}");
                return 1;
            }
        };
        match instrument_cmul_answer(&text) {
            Ok((instrumented, meta)) => {
                if let Err(error) = fs::write(output, instrumented.as_bytes()) {
                    eprintln!("tomont_memory_diagnosis: cannot write {output}: {error}");
                    return 1;
                }
                println!(
                    "tomont_memory_diagnosis: instrumented {} -> {} bytes={} replacements={}",
                    input,
                    output,
                    instrumented.len(),
                    meta.get("replacements")
                        .and_then(PValue::as_arr)
                        .map(|items| items.len())
                        .unwrap_or(0)
                );
                println!(
                    "CMUL_MEM_INSTRUMENT_META={}",
                    crate::tools::json::encode(&meta.to_json())
                );
                return 0;
            }
            Err(error) => {
                eprintln!("tomont_memory_diagnosis: {error}");
                return 1;
            }
        }
    }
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
    fn cmul_mem_stage_instrumentation_anchors_and_markers() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let answer = root.join(
            "research/receipts/t11_139_cmul_quotient_invariant_measurements/cmul_p256_emitted_new.tactic",
        );
        let text = fs::read_to_string(&answer).expect("saved cmul answer");
        let (instrumented, meta) =
            instrument_cmul_answer(&text).expect("instrument saved cmul answer");
        let count = meta
            .get("replacements")
            .and_then(PValue::as_arr)
            .map(|items| items.len())
            .unwrap_or(0);
        assert!(count >= 30, "expected many anchors, got {count}");
        assert!(instrumented.contains("MEM_STAGE seq=%d label=%s"));
        assert!(instrumented.contains("sim:%d:before_aflag_%d"));
        assert!(instrumented.contains("cmr:pipe:after_split_conditions"));
        assert!(instrumented.contains("cmr:close:before_accept"));
        assert!(instrumented.contains("top:after_discard_state"));
        assert!(instrumented.contains("BRIDGE_CMUL_TAC p_256"));
        assert!(instrumented.starts_with("(let tek_mem_stage ="));
        assert_eq!(meta.get_bool("instrumentation_only"), Some(true));
        // A non-cmul answer must be refused rather than silently unmeasured.
        let mut synthetic = text.clone();
        synthetic.push_str("\n(* unrelated *)");
        assert!(instrument_cmul_answer("not an answer").is_err());
    }

    #[test]
    fn parses_mem_stage_lines() {
        let value = parse_kv_line(
            "MEM_STAGE ",
            "MEM_STAGE seq=7 label=cmr:pipe:entry wall_s=2.5 rss_kb=99 gc_live_words=12 gc_heap_words=34",
        );
        assert_eq!(value.get_i64("seq"), Some(7));
        assert_eq!(value.get_str("label"), Some("cmr:pipe:entry"));
        assert_eq!(value.get_f64("wall_s"), Some(2.5));
        assert_eq!(value.get_i64("rss_kb"), Some(99));
    }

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
