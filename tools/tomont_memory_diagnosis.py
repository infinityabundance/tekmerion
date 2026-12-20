#!/usr/bin/env python3
"""Per-phase memory diagnosis harness for tomont_p384 obligations (T11.122.2).

Measurement-only.  It generates a disposable phase answer from the public
query/object through the repository emitter (never reads a human proof and
never prints the answer text), compiles the measurement-only extra module
`tools/tomont_memory_probe.ml` into a throw-away copy of the approved
kernel-replay helper library, patches the disposable answer with identity
markers only, runs the unmodified `tools/sealed_capture.sh` under a capped
wrapper, and parses the `TEK_MEM ...` measurement lines.

The patch transformation reports only replacement counts and answer
hash/size; it never emits answer source text.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import resource
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
H = ROOT / ".bench/hol-light-stamp3"
B = H / "_opam/bin"
CAP = ROOT / "tools/cap.sh"
CAP_RSS = ROOT / "tools/cap_rss.sh"
CAPTURE = ROOT / "tools/sealed_capture.sh"
PROBE_SOURCE = ROOT / "tools/tomont_memory_probe.ml"
RSS_SAMPLER = ROOT / "tools/rss_sampler.py"

# T11.126.3 / T11.126.12: compile-stage memory policy for the measurement
# harness.  The sealed answer is a very large single OCaml compilation unit;
# OCaml's linear scan register allocator cuts peak compiler RSS substantially
# versus the default graph-colouring allocator.  `nodynlink=1` allows the
# compiler to use non-dynlinked optimisations (semantics-preserving compiler
# codegen) which also shrinks the emitted assembly and its `as` child, and
# `compact=1` optimises for code size rather than speed.  All three are
# semantics-preserving OCaml compiler flags; the proof kernel verdict and the
# answer bytes / probe markers are unchanged.  Applied via OCAMLPARAM to the
# capture subprocess (sealed.ml compile/link) only.
COMPILE_OCAMLPARAM = "_,linscan=1,nodynlink=1,compact=1"


def apply_compile_memory_policy(env: dict) -> dict:
    """Add the linear-scan register-allocator policy to a subprocess env."""
    existing = str(env.get("OCAMLPARAM", "")).strip()
    env["OCAMLPARAM"] = (
        f"{existing},{COMPILE_OCAMLPARAM}" if existing else COMPILE_OCAMLPARAM
    )
    return env

LIB_FILES_BY_ARCH = {
    "arm": [
        "x25_prelude_arm.cmi", "x25_prelude_arm.cmx", "x25_prelude_arm.ml", "x25_prelude_arm.o",
        "x25_defs.cmi", "x25_defs.cmx", "x25_defs.ml", "x25_defs.o",
    ],
    "x86": [
        "x25_prelude_x86.cmi", "x25_prelude_x86.cmx", "x25_prelude_x86.ml", "x25_prelude_x86.o",
        "x25_defs.cmi", "x25_defs.cmx", "x25_defs.ml", "x25_defs.o",
    ],
}

SIM_RE = re.compile(
    r"(?P<tactic>(?:TEKMERION_)?ARM_ACCSTEPS_TAC)\s+(\S+)\s+(\[[^\]]*\])\s+\(1--(\d+)\)"
)

CSAT_MARK_OLD = (
    'let csat_mark (label : string) : tactic =\n'
    '  fun g ->\n'
    '    if !csat_mark_enabled then\n'
    '      Printf.printf "PHASE_MARK %s %d\\n%!" label (!csat_mark_reader ());\n'
    '    ALL_TAC g'
)
CSAT_MARK_NEW = (
    'let csat_mark (label : string) : tactic =\n'
    '  fun g ->\n'
    '    if !csat_mark_enabled then begin\n'
    '      Printf.printf "PHASE_MARK %s %d\\n%!" label (!csat_mark_reader ());\n'
    '      Tek_mem_probe.mark_tac ("phase:" ^ label) g\n'
    '    end else ALL_TAC g'
)

CSAT_MARK_AT_OLD = (
    'let csat_mark_at label =\n'
    '  (if !csat_mark_enabled then\n'
    '     Printf.printf "PHASE_MARK %s %d\\n%!" label (!csat_mark_reader ()))'
)
CSAT_MARK_AT_NEW = (
    'let csat_mark_at label =\n'
    '  (if !csat_mark_enabled then begin\n'
    '     Printf.printf "PHASE_MARK %s %d\\n%!" label (!csat_mark_reader ());\n'
    '     Tek_mem_probe.stage label\n'
    '   end)'
)

CSAT_MARK_GOAL_OLD = (
    'let csat_mark_goal (label : string) : tactic =\n'
    '  fun (asl,w) ->\n'
    '    (csat_mark_size label w; ALL_TAC (asl,w))'
)
CSAT_MARK_GOAL_NEW = (
    'let csat_mark_goal (label : string) : tactic =\n'
    '  fun (asl,w) ->\n'
    '    (csat_mark_size label w; Tek_mem_probe.mark_tac label (asl,w))'
)

DECODED_OLD = (
    'let BRIDGE_FWD_MONT_DECODED_TAC exp pth : tactic =\n'
    '  let _ = exp in\n'
    '  RULE_ASSUM_TAC(REWRITE_RULE [REAL_OF_NUM_CLAUSES; REAL_BITVAL_NOT;\n'
    '                              ADD_CLAUSES; VAL_WORD_BITVAL]) THEN\n'
    '  BRIDGE_REWRITE_MODULUS pth THEN\n'
    '  fwd_factor_rewrite_tac THEN\n'
    '  BRIDGE_CANON_ZERO_SELECT_TAC THEN\n'
    '  REWRITE_TAC[FWD_WORD_FLAG_TRUE] THEN\n'
    '  BRIDGE_SPLIT_CONDITIONS_KEEP_TAC THEN\n'
    '  RULE_ASSUM_TAC BRIDGE_ALG_NORM_ASSUM THEN\n'
    '  BRIDGE_DECIDE_BITVALS_TAC THEN\n'
    '  RULE_ASSUM_TAC (CONV_RULE REAL_TO_INT_CONV) THEN\n'
    '  RULE_ASSUM_TAC fwd_norm_th THEN\n'
    '  RULE_ASSUM_TAC (REWRITE_RULE FWD_WORD_CMP_RULES) THEN\n'
    '  REWRITE_TAC FWD_WORD_CMP_RULES THEN\n'
    '  BRIDGE_DECIDE_BITVALS_TAC THEN\n'
    '  RULE_ASSUM_TAC fwd_norm_th THEN\n'
    '  fwd_close_branch_tac'
)
DECODED_NEW = (
    'let BRIDGE_FWD_MONT_DECODED_TAC exp pth : tactic =\n'
    '  let _ = exp in\n'
    '  Tek_mem_probe.mark_tac "bridge:decoded:entry" THEN\n'
    '  RULE_ASSUM_TAC(REWRITE_RULE [REAL_OF_NUM_CLAUSES; REAL_BITVAL_NOT;\n'
    '                              ADD_CLAUSES; VAL_WORD_BITVAL]) THEN\n'
    '  Tek_mem_probe.mark_tac "bridge:decoded:premod" THEN\n'
    '  BRIDGE_REWRITE_MODULUS pth THEN\n'
    '  Tek_mem_probe.mark_tac "bridge:decoded:modulus" THEN\n'
    '  fwd_factor_rewrite_tac THEN\n'
    '  Tek_mem_probe.mark_tac "bridge:decoded:factor" THEN\n'
    '  BRIDGE_CANON_ZERO_SELECT_TAC THEN\n'
    '  Tek_mem_probe.mark_tac "bridge:decoded:canon" THEN\n'
    '  REWRITE_TAC[FWD_WORD_FLAG_TRUE] THEN\n'
    '  Tek_mem_probe.mark_tac "bridge:decoded:flag" THEN\n'
    '  BRIDGE_SPLIT_CONDITIONS_KEEP_TAC THEN\n'
    '  Tek_mem_probe.mark_tac "bridge:decoded:split" THEN\n'
    '  RULE_ASSUM_TAC BRIDGE_ALG_NORM_ASSUM THEN\n'
    '  Tek_mem_probe.mark_tac "bridge:decoded:norm_assum" THEN\n'
    '  BRIDGE_DECIDE_BITVALS_TAC THEN\n'
    '  Tek_mem_probe.mark_tac "bridge:decoded:bitvals1" THEN\n'
    '  RULE_ASSUM_TAC (CONV_RULE REAL_TO_INT_CONV) THEN\n'
    '  Tek_mem_probe.mark_tac "bridge:decoded:real2int" THEN\n'
    '  RULE_ASSUM_TAC fwd_norm_th THEN\n'
    '  Tek_mem_probe.mark_tac "bridge:decoded:norm1" THEN\n'
    '  RULE_ASSUM_TAC (REWRITE_RULE FWD_WORD_CMP_RULES) THEN\n'
    '  Tek_mem_probe.mark_tac "bridge:decoded:cmp_assum" THEN\n'
    '  REWRITE_TAC FWD_WORD_CMP_RULES THEN\n'
    '  Tek_mem_probe.mark_tac "bridge:decoded:cmp_goal" THEN\n'
    '  BRIDGE_DECIDE_BITVALS_TAC THEN\n'
    '  Tek_mem_probe.mark_tac "bridge:decoded:bitvals2" THEN\n'
    '  RULE_ASSUM_TAC fwd_norm_th THEN\n'
    '  Tek_mem_probe.mark_tac "bridge:decoded:norm2" THEN\n'
    '  Tek_mem_probe.mark_tac "bridge:decoded:close" THEN\n'
    '  fwd_close_branch_tac'
)

PROPAGATE_OLD = (
    "    let changed = ref false in\n"
    "    let tbl' = List.fold_left (fun tbl (th,form) ->\n"
    "        fwd_try_row tbl th form changed) tbl rows in"
)
PROPAGATE_NEW = (
    "    let changed = ref false in\n"
    '    Tek_mem_probe.trace_stage (Printf.sprintf "bridge:propagate:%d:before" it);\n'
    "    let tbl' = List.fold_left (fun tbl (th,form) ->\n"
    "        fwd_try_row tbl th form changed) tbl rows in\n"
    '    Tek_mem_probe.trace_stage (Printf.sprintf "bridge:propagate:%d:after" it);'
)
PROVE_BOUND_OLD = (
    "let fwd_prove_bound atom ths side v =\n"
    "  let goal = fwd_bound_tgt atom side v in\n"
    "  let th = fwd_prove_imps \"fwd_prove_bound\" ths goal in"
)
PROVE_BOUND_NEW = (
    "let fwd_prove_bound atom ths side v =\n"
    "  let goal = fwd_bound_tgt atom side v in\n"
    '  Tek_mem_probe.trace_stage (Printf.sprintf "bridge:prove_bound:%d:%d:entry" side (List.length ths));\n'
    "  let th = fwd_prove_imps \"fwd_prove_bound\" ths goal in\n"
    '  Tek_mem_probe.trace_stage (Printf.sprintf "bridge:prove_bound:%d:%d:exit" side (List.length ths));'
)

SOLVE_TRACE_PATCHES = [
    (
        "trace_unit_elim",
        "        let residual = fwd_unit_elim target_form row_forms free_atoms in",
        '        Tek_mem_probe.trace_stage "bridge:solve_residual:unit_elim_entry";\n'
        "        let residual = fwd_unit_elim target_form row_forms free_atoms in\n"
        '        Tek_mem_probe.trace_stage "bridge:solve_residual:unit_elim_done";',
    ),
    (
        "trace_bad_nonempty",
        "          let progressed = ref false in",
        '          Tek_mem_probe.trace_stage (Printf.sprintf "bridge:solve_residual:bad_nonempty:%d" (List.length bad));\n'
        "          let progressed = ref false in",
    ),
    (
        "trace_force_atom",
        "              match fwd_try_force_atom !rows_acc !tbl_ref a 6 with",
        '              Tek_mem_probe.trace_stage (Printf.sprintf "bridge:solve_residual:force_atom:entry:%d" (List.length !rows_acc));\n'
        "              match fwd_try_force_atom !rows_acc !tbl_ref a 6 with",
    ),
    (
        "trace_progressed",
        "          if !progressed then begin",
        '          Tek_mem_probe.trace_stage (Printf.sprintf "bridge:solve_residual:progressed:%d:%d" (if !progressed then 1 else 0) (List.length !rows_acc));\n'
        "          if !progressed then begin",
    ),
    (
        "trace_try_tight_call",
        "            let tb' = try_tight_bounds !rows_acc !tbl_ref in\n"
        "            solve_residual !rows_acc !forced_acc tb'",
        '            Tek_mem_probe.trace_stage (Printf.sprintf "bridge:solve_residual:try_tight:entry:%d" (List.length !rows_acc));\n'
        "            let tb' = try_tight_bounds !rows_acc !tbl_ref in\n"
        '            Tek_mem_probe.trace_stage "bridge:solve_residual:try_tight:exit";\n'
        "            solve_residual !rows_acc !forced_acc tb'",
    ),
    (
        "trace_try_tight_bounds",
        "let try_tight_bounds rows_acc tb =",
        'let try_tight_bounds rows_acc tb =\n'
        '  Tek_mem_probe.trace_stage (Printf.sprintf "bridge:tight:entry:%d" (List.length rows_acc));',
    ),
    (
        "trace_tight_force_bound",
        "                  match fwd_try_force_bound rows_acc !tb target 1 cand 8 with",
        '                  Tek_mem_probe.trace_stage (Printf.sprintf "bridge:tight:force_bound:entry:%d" (List.length rows_acc));\n'
        "                  match fwd_try_force_bound rows_acc !tb target 1 cand 8 with",
    ),
    (
        "trace_try_val",
        "  let try_val v =\n"
        "    let goal = mk_eq(target, bridge_int_lit v) in\n"
        "    try\n"
        "      let th = fwd_prove_imps \"fwd_try_force_atom\" ths goal in\n"
        "      Some (List.fold_left (fun acc h -> MP acc h) th ths)\n"
        "    with Failure s ->\n"
        "      if fwd_has_prefix \"FWD_ARITH_GUARD\" s then raise (Failure s) else None in",
        "  let try_val v =\n"
        "    let goal = mk_eq(target, bridge_int_lit v) in\n"
        '    Tek_mem_probe.trace_stage (Printf.sprintf "bridge:force_atom:prove:entry:%d" (List.length ths));\n'
        "    try\n"
        "      let th = fwd_prove_imps \"fwd_try_force_atom\" ths goal in\n"
        '      Tek_mem_probe.trace_stage "bridge:force_atom:prove:exit";\n'
        "      Some (List.fold_left (fun acc h -> MP acc h) th ths)\n"
        "    with Failure s ->\n"
        "      if fwd_has_prefix \"FWD_ARITH_GUARD\" s then raise (Failure s) else None in",
    ),
    (
        "trace_force_bound_prove",
        "  let goal = if side = 0 then BRIDGE_INT_LE (bridge_int_lit v) target\n"
        "             else BRIDGE_INT_LE target (bridge_int_lit v) in\n"
        "  try\n"
        "    let th = fwd_prove_imps \"fwd_try_force_bound\" ths goal in",
        '  Tek_mem_probe.trace_stage (Printf.sprintf "bridge:force_bound:prove:entry:%d:%d:%d" side (List.length ths) max_rows);\n'
        "  let goal = if side = 0 then BRIDGE_INT_LE (bridge_int_lit v) target\n"
        "             else BRIDGE_INT_LE target (bridge_int_lit v) in\n"
        "  try\n"
        "    let th = fwd_prove_imps \"fwd_try_force_bound\" ths goal in\n"
        '    Tek_mem_probe.trace_stage (Printf.sprintf "bridge:force_bound:prove:exit:%d" side);',
    ),
    (
        "trace_update_tbl_lo",
        "        let lo_th = let imp = fwd_prove_imps \"update_tbl_eq\" [eqth] lo_goal in\n"
        "          MP imp eqth in",
        '        Tek_mem_probe.trace_stage "bridge:update_tbl:lo:entry";\n'
        "        let lo_th = let imp = fwd_prove_imps \"update_tbl_eq\" [eqth] lo_goal in\n"
        "          MP imp eqth in\n"
        '        Tek_mem_probe.trace_stage "bridge:update_tbl:lo:exit";',
    ),
    (
        "trace_update_tbl_hi",
        "        let hi_th = let imp = fwd_prove_imps \"update_tbl_eq\" [eqth] hi_goal in\n"
        "          MP imp eqth in",
        '        Tek_mem_probe.trace_stage "bridge:update_tbl:hi:entry";\n'
        "        let hi_th = let imp = fwd_prove_imps \"update_tbl_eq\" [eqth] hi_goal in\n"
        "          MP imp eqth in\n"
        '        Tek_mem_probe.trace_stage "bridge:update_tbl:hi:exit";',
    ),
]

BRIDGE_STAGE_PATCHES = [
    (
        "bridge_entry",
        "  let (w_int_tm, w_eq_int_th) = fwd_expand_bignum_int w_num in",
        '  let (w_int_tm, w_eq_int_th) = fwd_expand_bignum_int w_num in\n'
        '  let () = Tek_mem_probe.stage_terms "bridge:entry"\n'
        '    (w :: List.map (fun (_,th) -> concl th) asl) in',
    ),
    (
        "bridge_atoms",
        "  let tbl0 = fwd_initial_tbl atoms in",
        '  let tbl0 = fwd_initial_tbl atoms in\n'
        '  let () = Tek_mem_probe.stage_terms "bridge:atoms"\n'
        '    (w :: List.map (fun (_,th) -> concl th) asl) in',
    ),
    (
        "bridge_propagated",
        "      let tbl = fwd_propagate rows tbl0 in",
        '      let tbl = fwd_propagate rows tbl0 in\n'
        '      let () = Tek_mem_probe.stage_terms "bridge:propagated"\n'
        '        (w :: List.map (fun (_,th) -> concl th) asl) in',
    ),
    (
        "solve_residual",
        "      let rec solve_residual rows_acc forced_acc tbl_acc =",
        '      let tek_solve_iter = ref 0 in\n'
        '      let rec solve_residual rows_acc forced_acc tbl_acc =\n'
        '        incr tek_solve_iter;\n'
        '        let () = Tek_mem_probe.stage_terms\n'
        '          (Printf.sprintf "bridge:solve_residual:%d" !tek_solve_iter)\n'
        '          (w :: List.map (fun (th,_) -> concl th) rows_acc\n'
        '             @ List.map (fun (_,th) -> concl th) asl) in',
    ),
    (
        "before_linear",
        "      let weights = fwd_solve_linear goal_form row_forms in",
        '      let () = Tek_mem_probe.stage_terms "bridge:before_linear"\n'
        '        (w :: List.map (fun (th,_) -> concl th) rows_plus) in\n'
        '      let weights = fwd_solve_linear goal_form row_forms in',
    ),
    (
        "combined",
        "      let combined = fwd_combine_theorems rows_plus weights in",
        '      let combined = fwd_combine_theorems rows_plus weights in\n'
        '      let () = Tek_mem_probe.stage_terms "bridge:combined"\n'
        '        (w :: concl combined :: List.map (fun (th,_) -> concl th) rows_plus) in',
    ),
    (
        "before_cert",
        "      let imp = try fwd_prove_imps \"fwd_final_certificate\" [combined] want_int_tm",
        '      let () = Tek_mem_probe.stage_terms "bridge:before_cert"\n'
        '        [want_int_tm; w] in\n'
        '      let imp = try fwd_prove_imps \"fwd_final_certificate\" [combined] want_int_tm',
    ),
    (
        "after_cert",
        "      let want_int_th = MP imp combined in",
        '      let want_int_th = MP imp combined in\n'
        '      let () = Tek_mem_probe.stage_terms "bridge:after_cert"\n'
        '        [concl want_int_th; w] in',
    ),
    (
        "before_lt",
        "      let lt_int = fwd_prove_w_lt_p rows tbl_final atoms forbidden w_int_tm pnum in",
        '      let () = Tek_mem_probe.stage_terms "bridge:before_lt"\n'
        '        [w_int_tm; w] in\n'
        '      let lt_int = fwd_prove_w_lt_p rows tbl_final atoms forbidden w_int_tm pnum in',
    ),
    (
        "after_lt",
        "      let lt_int' = REWRITE_RULE[GSYM w_eq_int_th] lt_int in",
        "      let lt_int' = REWRITE_RULE[GSYM w_eq_int_th] lt_int in\n"
        '      let () = Tek_mem_probe.stage_terms "bridge:after_lt"\n'
        '        [concl lt_int\'; w] in',
    ),
    (
        "bridge_done",
        "  ACCEPT_TAC final_th (asl,w)",
        '  let () = Tek_mem_probe.stage_terms "bridge:done"\n'
        '    [concl final_th; w] in\n'
        '  ACCEPT_TAC final_th (asl,w)',
    ),
]


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def replace_once(text: str, old: str, new: str, what: str) -> tuple[str, dict]:
    count = text.count(old)
    if count != 1:
        raise RuntimeError(f"patch: expected 1 occurrence for {what}, got {count}")
    return text.replace(old, new), {"what": what, "count": count}


# Legacy pre-T11.123.9 anchors: applying the same measurement markers to an
# older disposable phase answer must not change the answer's proof path.  These
# exist only so a baseline measurement can be re-run with the current probe and
# marker set (matched instrumentation); the replacement keeps the old call.
LEGACY_ANCHORS = {
    "trace_prove_bound": (
        "let fwd_prove_bound atom ths side v =\n"
        "  let goal = fwd_bound_tgt atom side v in\n"
        "  let th = prove(bridge_mk_imps ths goal, INT_ARITH_TAC) in",
        "let fwd_prove_bound atom ths side v =\n"
        "  let goal = fwd_bound_tgt atom side v in\n"
        '  Tek_mem_probe.trace_stage (Printf.sprintf "bridge:prove_bound:%d:%d:entry" side (List.length ths));\n'
        "  let th = prove(bridge_mk_imps ths goal, INT_ARITH_TAC) in\n"
        '  Tek_mem_probe.trace_stage (Printf.sprintf "bridge:prove_bound:%d:%d:exit" side (List.length ths));',
    ),
    "trace_try_val": (
        "  let try_val v =\n"
        "    let goal = mk_eq(target, bridge_int_lit v) in\n"
        "    try\n"
        "      let th = prove(bridge_mk_imps ths goal, INT_ARITH_TAC) in\n"
        "      Some (List.fold_left (fun acc h -> MP acc h) th ths)\n"
        "    with Failure _ -> None in",
        "  let try_val v =\n"
        "    let goal = mk_eq(target, bridge_int_lit v) in\n"
        '    Tek_mem_probe.trace_stage (Printf.sprintf "bridge:force_atom:prove:entry:%d" (List.length ths));\n'
        "    try\n"
        "      let th = prove(bridge_mk_imps ths goal, INT_ARITH_TAC) in\n"
        '      Tek_mem_probe.trace_stage "bridge:force_atom:prove:exit";\n'
        "      Some (List.fold_left (fun acc h -> MP acc h) th ths)\n"
        "    with Failure _ -> None in",
    ),
    "trace_force_bound_prove": (
        "  let goal = if side = 0 then BRIDGE_INT_LE (bridge_int_lit v) target\n"
        "             else BRIDGE_INT_LE target (bridge_int_lit v) in\n"
        "  try\n"
        "    let th = prove(bridge_mk_imps ths goal, INT_ARITH_TAC) in",
        '  Tek_mem_probe.trace_stage (Printf.sprintf "bridge:force_bound:prove:entry:%d:%d:%d" side (List.length ths) max_rows);\n'
        "  let goal = if side = 0 then BRIDGE_INT_LE (bridge_int_lit v) target\n"
        "             else BRIDGE_INT_LE target (bridge_int_lit v) in\n"
        "  try\n"
        "    let th = prove(bridge_mk_imps ths goal, INT_ARITH_TAC) in\n"
        '    Tek_mem_probe.trace_stage (Printf.sprintf "bridge:force_bound:prove:exit:%d" side);',
    ),
    "trace_update_tbl_lo": (
        "        let lo_th = let imp = prove(bridge_mk_imps [eqth] lo_goal, INT_ARITH_TAC) in\n"
        "          MP imp eqth in",
        '        Tek_mem_probe.trace_stage "bridge:update_tbl:lo:entry";\n'
        "        let lo_th = let imp = prove(bridge_mk_imps [eqth] lo_goal, INT_ARITH_TAC) in\n"
        "          MP imp eqth in\n"
        '        Tek_mem_probe.trace_stage "bridge:update_tbl:lo:exit";',
    ),
    "trace_update_tbl_hi": (
        "        let hi_th = let imp = prove(bridge_mk_imps [eqth] hi_goal, INT_ARITH_TAC) in\n"
        "          MP imp eqth in",
        '        Tek_mem_probe.trace_stage "bridge:update_tbl:hi:entry";\n'
        "        let hi_th = let imp = prove(bridge_mk_imps [eqth] hi_goal, INT_ARITH_TAC) in\n"
        "          MP imp eqth in\n"
        '        Tek_mem_probe.trace_stage "bridge:update_tbl:hi:exit";',
    ),
    "before_cert": (
        "      let imp = try prove(bridge_mk_imps [combined] want_int_tm, INT_ARITH_TAC)",
        '      let () = Tek_mem_probe.stage_terms "bridge:before_cert"\n'
        "        [want_int_tm; w] in\n"
        "      let imp = try prove(bridge_mk_imps [combined] want_int_tm, INT_ARITH_TAC)",
    ),
}


def replace_once_compat(text: str, old: str, new: str, what: str) -> tuple[str, dict]:
    count = text.count(old)
    if count == 1:
        return text.replace(old, new), {"what": what, "count": count}
    legacy = LEGACY_ANCHORS.get(what)
    if count == 0 and legacy is not None:
        lold, lnew = legacy
        lcount = text.count(lold)
        if lcount != 1:
            raise RuntimeError(
                f"patch: expected 1 occurrence for {what} (or legacy), got {count}/{lcount}"
            )
        return text.replace(lold, lnew), {"what": what, "count": lcount}
    raise RuntimeError(f"patch: expected 1 occurrence for {what}, got {count}")


def patch_phase_answer(text: str) -> tuple[str, dict]:
    """Apply measurement-only identity markers; never returns/prints answer text."""
    meta: dict = {"replacements": []}
    for what, old, new in [
        ("csat_mark", CSAT_MARK_OLD, CSAT_MARK_NEW),
        ("csat_mark_at", CSAT_MARK_AT_OLD, CSAT_MARK_AT_NEW),
        ("csat_mark_goal", CSAT_MARK_GOAL_OLD, CSAT_MARK_GOAL_NEW),
        ("bridge_decoded_chain", DECODED_OLD, DECODED_NEW),
    ]:
        text, rec = replace_once(text, old, new, what)
        meta["replacements"].append(rec)

    # Optional trace stages (disabled unless TEK_MEM_PROBE_TRACE=1).  They are
    # inserted as calls to a probe function that is a no-op by default.
    for what, old, new in [
        ("trace_propagate", PROPAGATE_OLD, PROPAGATE_NEW),
        ("trace_prove_bound", PROVE_BOUND_OLD, PROVE_BOUND_NEW),
    ] + SOLVE_TRACE_PATCHES:
        text, rec = replace_once_compat(text, old, new, what)
        meta["replacements"].append(rec)

    # Bridge internal stage probes (replacements may overlap; apply sequentially
    # by appending the inserted text after the anchor, verifying the anchor is
    # still uniquely present).
    for what, anchor, replacement in BRIDGE_STAGE_PATCHES:
        legacy = LEGACY_ANCHORS.get(what)
        if text.count(anchor) == 1:
            use_anchor, use_replacement = anchor, replacement
        elif text.count(anchor) == 0 and legacy is not None and text.count(legacy[0]) == 1:
            use_anchor, use_replacement = legacy
        else:
            raise RuntimeError(
                f"patch: expected 1 occurrence for {what}, got {text.count(anchor)}"
            )
        # Each replacement either includes the original anchor or prepends to it.
        if use_anchor not in use_replacement:
            raise RuntimeError(f"patch: internal anchor mismatch for {what}")
        text = text.replace(use_anchor, use_replacement)
        meta["replacements"].append({"what": what, "count": 1})

    # Replace the simulation call with a step-marking wrapper preserving the
    # exact ARM_XACCSTEP_TAC semantics.
    matches = list(SIM_RE.finditer(text))
    if len(matches) != 1:
        raise RuntimeError(f"patch: expected 1 ARM_ACCSTEPS_TAC call, got {len(matches)}")
    m = matches[0]
    tactic = m.group("tactic")
    execth, anums, last = m.group(2), m.group(3), m.group(4)
    if tactic.startswith("TEKMERION_"):
        step_fn = "TEKMERION_ARM_XACCSTEP_TAC"
        tail = (
            "\n    THEN (fun tek_g ->\n"
            "      (if !TEKMERION_MEASURE then\n"
            '         Printf.printf "LEVER supersede fired=%d\\n%!" !tekmerion_supersede_fired);\n'
            "      ALL_TAC tek_g)"
        )
    else:
        step_fn = "ARM_XACCSTEP_TAC"
        tail = ""
    replacement_sim = (
        "(fun tek_th tek_anums tek_snums ->\n"
        "    MAP_EVERY (fun tek_n ->\n"
        "      Tek_mem_probe.step_mark tek_n (mem tek_n tek_anums) THEN\n"
        f"      {step_fn} tek_th [`SP`] (mem tek_n tek_anums) "
        '("s" ^ string_of_int tek_n)) tek_snums'
        f"{tail}) "
        f"{execth} {anums} (1--{last})"
    )
    text = text[: m.start()] + replacement_sim + text[m.end() :]
    meta["replacements"].append(
        {"what": "simulation_step_wrapper", "count": 1, "last": int(last)}
    )

    # Wrap the whole answer tactic with begin/end probes.
    text = "Tek_mem_probe.wrap_tactic (\n" + text + "\n)\n"
    meta["answer_sha256"] = sha256_bytes(text.encode("utf-8"))
    meta["answer_bytes"] = len(text.encode("utf-8"))
    return text, meta


def _parse_kv_line(prefix: str, line: str) -> dict:
    rec: dict = {}
    for token in line[len(prefix):].split():
        if "=" not in token:
            continue
        k, v = token.split("=", 1)
        if re.fullmatch(r"-?[0-9]+", v):
            rec[k] = int(v)
        else:
            try:
                rec[k] = float(v)
            except ValueError:
                rec[k] = v
    return rec


def parse_mem_lines(path: Path) -> list[dict]:
    out = []
    if not path.is_file():
        return out
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        if line.startswith("TEK_MEM "):
            out.append(_parse_kv_line("TEK_MEM ", line))
    return out


def parse_obj_lines(path: Path) -> list[dict]:
    out = []
    if not path.is_file():
        return out
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        if line.startswith("TEK_OBJ "):
            out.append(_parse_kv_line("TEK_OBJ ", line))
    return out


def summarize_rss_stages(path: Path | None, boundary_epoch: float | None) -> dict | None:
    """Split an rss_sampler JSONL log at the build-completion boundary.

    ``boundary_epoch`` is the completion time of the capture build (the
    ``sealed.exe`` mtime written by the link step before the kernel starts).
    Samples at or before it are compile-stage; later samples are runtime-stage.
    ``memory.peak_bytes`` is cumulative, so the compile-stage peak is the
    high-water mark reached by the last compile-stage sample and the runtime
    cumulative peak includes any earlier compile peak; the runtime stage also
    reports its own sampled ``memory_current_bytes`` maximum.
    """
    if path is None or boundary_epoch is None:
        return None
    path = Path(path)
    if not path.is_file():
        return None
    compile_samples: list[dict] = []
    runtime_samples: list[dict] = []
    try:
        for line in path.read_text(encoding="utf-8").splitlines():
            line = line.strip()
            if not line:
                continue
            rec = json.loads(line)
            if not isinstance(rec, dict):
                continue
            epoch = rec.get("epoch_s")
            cur = rec.get("memory_current_bytes")
            if isinstance(epoch, bool) or not isinstance(epoch, (int, float)):
                continue
            if isinstance(cur, bool) or not isinstance(cur, int) or cur < 0:
                continue
            elapsed = rec.get("elapsed_s")
            peak = rec.get("memory_peak_bytes")
            item = {
                "epoch_s": float(epoch),
                "elapsed_s": float(elapsed)
                if isinstance(elapsed, (int, float)) and not isinstance(elapsed, bool)
                else None,
                "memory_current_bytes": cur,
                "memory_peak_bytes": int(peak)
                if isinstance(peak, int) and not isinstance(peak, bool) and peak >= 0
                else None,
            }
            if item["epoch_s"] <= boundary_epoch:
                compile_samples.append(item)
            else:
                runtime_samples.append(item)
    except (OSError, ValueError, json.JSONDecodeError) as exc:
        return {"error": str(exc), "path": str(path)}

    def _peak(samples: list[dict]) -> int | None:
        peaks = [s["memory_peak_bytes"] for s in samples if s["memory_peak_bytes"] is not None]
        return max(peaks) if peaks else None

    compile_peak = _peak(compile_samples)
    runtime_peak = _peak(runtime_samples)
    compile_max_cur = max(
        (s["memory_current_bytes"] for s in compile_samples), default=None
    )
    runtime_max_cur = max(
        (s["memory_current_bytes"] for s in runtime_samples), default=None
    )
    first_runtime_peak = (
        runtime_samples[0]["memory_peak_bytes"] if runtime_samples else None
    )
    peak_through_boundary = max(
        [v for v in (compile_peak, first_runtime_peak) if v is not None],
        default=None,
    )
    peak_stage = None
    if peak_through_boundary is not None and runtime_max_cur is not None:
        peak_stage = (
            "compile" if peak_through_boundary > runtime_max_cur else "runtime_or_unobserved"
        )
    elif peak_through_boundary is not None:
        peak_stage = "compile"
    return {
        "schema": "tekmerion.rss-stage-summary/v1",
        "input": str(path),
        "boundary_epoch_s": boundary_epoch,
        "boundary_source": "capture/sealed.exe mtime (link completion, before kernel launch)",
        "compile_stage_samples": len(compile_samples),
        "compile_stage_max_current_bytes": compile_max_cur,
        "compile_stage_peak_bytes": compile_peak,
        "runtime_stage_samples": len(runtime_samples),
        "runtime_stage_max_current_bytes": runtime_max_cur,
        "runtime_stage_cumulative_peak_bytes": runtime_peak,
        "first_runtime_sample_peak_bytes": first_runtime_peak,
        "peak_through_first_runtime_sample_bytes": peak_through_boundary,
        "peak_stage": peak_stage,
        "note": "memory.peak_bytes is cumulative and sampled at the rss_sampler interval; compile_stage_peak_bytes is the high-water mark at the last compile-stage sample, first_runtime_sample_peak_bytes is the cumulative high-water mark observed at the first post-build sample (it includes any compile-stage peak that fell between samples), and runtime_stage_cumulative_peak_bytes includes any earlier compile peak",
    }


def summarize_rss_log(path: Path | None) -> dict | None:
    if path is None:
        return None
    path = Path(path)
    if not path.is_file():
        return None
    proc = subprocess.run(
        [sys.executable, str(RSS_SAMPLER), "summarize", "--input", str(path)],
        cwd=ROOT, text=True, capture_output=True,
    )
    if proc.returncode != 0:
        return {"error": proc.stderr.strip(), "path": str(path)}
    try:
        summary = json.loads(proc.stdout)
    except json.JSONDecodeError:
        return {"error": "invalid-summary-json", "path": str(path)}
    summary["path"] = str(path)
    summary["sha256"] = sha256_file(path)
    summary["bytes"] = path.stat().st_size
    return summary


def generate_phase_answer(args, answer_path: Path) -> dict:
    answer_path.parent.mkdir(parents=True, exist_ok=True)
    cmd = [
        args.emit,
        "--task", args.task,
        "--op", args.op,
        "--mode", "phase",
        "--query", args.query,
        "--object", args.object,
        "--theorem", args.theorem,
        "--out", str(answer_path),
    ]
    if args.kind == "dev":
        cmd.extend(["--dev-object-root", args.dev_object_root or str(Path(args.object).parent)])
    else:
        if not args.spent_manifest:
            raise RuntimeError("generate_phase_answer: --spent-manifest is required for --kind spent")
        cmd.extend([
            "--spent",
            "--spent-manifest", args.spent_manifest,
        ])
    cap_cmd = [str(CAP), "--timeout", "120", "2G", "--"] + cmd
    rss_before = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    started = time.time()
    proc = subprocess.run(cap_cmd, cwd=ROOT, text=True, capture_output=True)
    finished = time.time()
    rss_after = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    if proc.returncode != 0 or not answer_path.is_file():
        raise RuntimeError(
            f"generate_phase_answer failed rc={proc.returncode}: {proc.stderr[-1000:]}"
        )
    return {
        "command": cmd,
        "rc": proc.returncode,
        "path": str(answer_path),
        "sha256": sha256_file(answer_path),
        "bytes": answer_path.stat().st_size,
        "wall_s": finished - started,
        "child_maxrss_kb_before": rss_before,
        "child_maxrss_kb_after": rss_after,
        "child_peak_rss_kb": max(rss_before, rss_after),
    }


def prepare_library(args, lib_dir: Path, prof_lib: Path) -> dict:
    if prof_lib.exists():
        shutil.rmtree(prof_lib)
    prof_lib.mkdir(parents=True)
    if (lib_dir / "TEKMERION_PRELOADED_IMAGE_MARKER").exists():
        raise RuntimeError("refusing preloaded-image helper library")
    copied = {}
    for name in LIB_FILES_BY_ARCH[args.arch]:
        src = lib_dir / name
        if not src.is_file():
            raise RuntimeError(f"missing helper library file: {src}")
        data = src.read_bytes()
        if name.endswith(".ml") and (
            b"TEKMERION_PRELOADED_IMAGE_MARKER_V1" in data
            or b"Marshal.from_string" in data
        ):
            raise RuntimeError(f"refusing helper source with preloaded/marshal token: {src}")
        (prof_lib / name).write_bytes(data)
        copied[name] = sha256_bytes(data)
    probe_ml = prof_lib / "tek_mem_probe.ml"
    probe_ml.write_bytes(PROBE_SOURCE.read_bytes())
    copied["tek_mem_probe.ml"] = sha256_file(probe_ml)
    env = os.environ.copy()
    env["PATH"] = f"{B}:/usr/bin:/bin"
    env["CAML_LD_LIBRARY_PATH"] = str(H / "_opam/lib/stublibs")
    env["LD_LIBRARY_PATH"] = f"{H / '_opam/lib/stublibs'}:/usr/lib/x86_64-linux-gnu"
    env["OCAMLPATH"] = str(H / "_opam/lib")
    env["HOLLIGHT_DIR"] = str(H)
    pp = f'camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I "{H}" pa_j.cmo'
    cmd = [
        str(CAP), "--timeout", "120", "2G", "--",
        str(B / "ocamlopt.byte"), "-pp", pp,
        "-I", str(H), "-I", str(prof_lib),
        "-I", "+unix", "-c", "tek_mem_probe.ml", "-w", "-a",
    ]
    proc = subprocess.run(cmd, cwd=prof_lib, env=env, text=True, capture_output=True)
    if proc.returncode != 0:
        raise RuntimeError(
            f"probe compile failed rc={proc.returncode}: {proc.stderr[-1000:]}"
        )
    for ext in (".cmi", ".cmx", ".o"):
        copied[f"tek_mem_probe{ext}"] = sha256_file(prof_lib / f"tek_mem_probe{ext}")
    return {"files": copied, "compile_rc": proc.returncode}


def run_capture(args, workdir: Path, prof_lib: Path, answer: Path, capture_dir: Path) -> dict:
    if capture_dir.exists():
        shutil.rmtree(capture_dir)
    capture_log = workdir / "capture.log"
    rss_log = Path(args.rss_log).resolve() if args.rss_log else None
    if rss_log is None:
        rss_log = (workdir / "rss-samples.jsonl").resolve()
    if rss_log.exists():
        rss_log.unlink()
    cap_args = [str(CAP_RSS), "--timeout", str(args.outer_timeout)]
    if args.policy and args.policy != "legacy":
        cap_args.extend(["--policy", args.policy])
    if args.reserve:
        cap_args.extend(["--reserve", args.reserve])
    if args.margin:
        cap_args.extend(["--margin", args.margin])
    if args.decision:
        cap_args.extend(["--decision", str(Path(args.decision).resolve())])
    if not args.no_rss_log:
        cap_args.extend(["--rss-log", str(rss_log)])
    cap_args.extend([args.cap, "--"])
    cmd = cap_args + [
        str(CAPTURE),
        "--task", args.task,
        "--arch", args.arch,
        "--statement", str(Path(args.statement).resolve()),
        "--library-dir", str(prof_lib),
        "--extra-module", "tek_mem_probe",
        "--answer", str(answer.resolve()),
        "--object", str(Path(args.object).resolve()),
        "--mc-name", args.mc_name,
        "--exec-name", args.exec_name,
        "--sealed-manifest", str(Path(args.manifest).resolve()),
        "--cap", args.cap,
        "--timeout", str(args.inner_timeout),
        "--workdir", str(capture_dir.resolve()),
    ]
    env = apply_compile_memory_policy(os.environ.copy())
    effective_ocamlparam = env.get("OCAMLPARAM", "")
    env.setdefault("TEK_MEM_PROBE_STEP_STRIDE", str(args.step_stride))
    if args.memprof:
        env["TEK_MEMPROF"] = "1"
        env["TEK_MEMPROF_RATE"] = args.memprof_rate
        if args.memprof_sites:
            env["TEK_MEMPROF_SITES"] = "1"
    env["TEK_MEM_PROBE_FULL_GC"] = args.full_gc
    if args.full_gc_max_mb is not None:
        env["TEK_MEM_PROBE_FULL_GC_MAX_MB"] = str(args.full_gc_max_mb)
    if args.full_gc_interval_s is not None:
        env["TEK_MEM_PROBE_FULL_GC_INTERVAL_S"] = str(args.full_gc_interval_s)
    if args.objects is not None:
        env["TEK_MEM_PROBE_OBJECTS"] = str(args.objects)
    if args.trace:
        env["TEK_MEM_PROBE_TRACE"] = "1"
    if args.skip_decoded:
        env["TEK_MEM_PROBE_SKIP_DECODED"] = "1"
    if args.max_nodes:
        env["TEK_MEM_PROBE_MAX_NODES"] = str(args.max_nodes)
    if args.top_relations:
        env["TEK_MEM_PROBE_TOP_RELATIONS"] = str(args.top_relations)
    env["TEKMERION_CAPTURE_CAP"] = args.cap
    env["TEKMERION_CAPTURE_TIMEOUT"] = str(args.inner_timeout)
    started = time.time()
    with capture_log.open("w", encoding="utf-8") as out:
        proc = subprocess.run(cmd, cwd=ROOT, env=env, stdout=out, stderr=subprocess.STDOUT)
    finished = time.time()
    return {
        "command": cmd,
        "rc": proc.returncode,
        "started_epoch": started,
        "finished_epoch": finished,
        "wall_s": finished - started,
        "log": str(capture_log),
        "capture_dir": str(capture_dir),
        "rss_log": str(rss_log) if not args.no_rss_log else None,
        "effective_ocamlparam": effective_ocamlparam,
    }


def parse_capture(workdir: Path, capture_dir: Path) -> dict:
    transcript = capture_dir / "verdict.transcript"
    alt = capture_dir / "verdict.attempt1.transcript"
    if not transcript.is_file() and alt.is_file():
        transcript = alt
    mem = parse_mem_lines(transcript)
    objs = parse_obj_lines(transcript)
    rss_log = None
    meta_path = workdir / "meta.json"
    if meta_path.is_file():
        try:
            meta_doc = json.loads(meta_path.read_text(encoding="utf-8"))
            rss_log = meta_doc.get("run", {}).get("rss_log") or meta_doc.get("options", {}).get("rss_log")
        except (OSError, json.JSONDecodeError):
            rss_log = None
    rss_summary = summarize_rss_log(Path(rss_log) if rss_log else None)
    sealed_exe = capture_dir / "sealed.exe"
    link_done_epoch = None
    if sealed_exe.is_file():
        try:
            link_done_epoch = sealed_exe.stat().st_mtime
        except OSError:
            link_done_epoch = None
    rss_stage_attribution = summarize_rss_stages(
        Path(rss_log) if rss_log else None, link_done_epoch
    )
    cap_lines = []
    compile_cap = None
    for name, path in [("capture", workdir / "capture.log"),
                       ("transcript", transcript),
                       ("compile", capture_dir / "sealed.compile.log")]:
        if not path.is_file():
            continue
        for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
            if line.startswith("cap.sh: group=") or line.startswith("cap_rss.sh:"):
                rec = {"source": name, "line": line.strip()}
                cap_lines.append(rec)
                if name == "compile":
                    compile_cap = line.strip()
    verdict_line = None
    checked = False
    if transcript.is_file():
        for line in transcript.read_text(encoding="utf-8", errors="replace").splitlines():
            if line.startswith("===VERDICT=== "):
                verdict_line = line.strip()
            if line.startswith("sealed: CHECKED:"):
                checked = True
    cap_log = workdir / "capture.log"
    if cap_log.is_file():
        for line in cap_log.read_text(encoding="utf-8", errors="replace").splitlines():
            if line.startswith("sealed: CHECKED:"):
                checked = True
    return {
        "transcript": str(transcript),
        "transcript_sha256": sha256_file(transcript) if transcript.is_file() else None,
        "markers": mem,
        "objects": objs,
        "rss_summary": rss_summary,
        "rss_stage_attribution": rss_stage_attribution,
        "cap_lines": cap_lines,
        "compile_cap": compile_cap,
        "verdict_line": verdict_line,
        "checked": checked,
    }


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--workload", default="dev_p384")
    parser.add_argument("--kind", choices=["dev", "spent"], default="dev")
    parser.add_argument("--task", required=True)
    parser.add_argument("--arch", default="arm")
    parser.add_argument("--op", default="tomont")
    parser.add_argument("--query", required=True)
    parser.add_argument("--object", required=True)
    parser.add_argument("--statement", required=True)
    parser.add_argument("--theorem", required=True)
    parser.add_argument("--manifest", required=True)
    parser.add_argument("--mc-name", required=True)
    parser.add_argument("--exec-name", required=True)
    parser.add_argument("--lib-dir", default=".bench/xcii34/gen")
    parser.add_argument("--emit", default="target/release/emit")
    parser.add_argument("--dev-object-root", default=None)
    parser.add_argument("--spent-manifest", default=None)
    parser.add_argument("--workdir", type=Path, required=True)
    parser.add_argument("--cap", default="2G")
    parser.add_argument("--inner-timeout", type=int, default=300)
    parser.add_argument("--outer-timeout", type=int, default=360)
    parser.add_argument("--step-stride", type=int, default=1)
    parser.add_argument("--memprof", action="store_true")
    parser.add_argument("--memprof-rate", default="0.0001")
    parser.add_argument("--memprof-sites", action="store_true")
    parser.add_argument("--force-gc", action="store_true")
    parser.add_argument("--full-gc", choices=["off", "auto", "all"], default="auto")
    parser.add_argument("--full-gc-max-mb", type=int, default=None)
    parser.add_argument("--full-gc-interval-s", type=float, default=None)
    parser.add_argument("--objects", type=int, default=8)
    parser.add_argument("--trace", action="store_true")
    parser.add_argument("--skip-decoded", action="store_true")
    parser.add_argument("--policy", choices=["legacy", "reserve"], default="legacy")
    parser.add_argument("--reserve", default=None)
    parser.add_argument("--margin", default=None)
    parser.add_argument("--decision", default=None)
    parser.add_argument("--rss-log", type=Path, default=None)
    parser.add_argument("--no-rss-log", action="store_true")
    parser.add_argument("--limb-width", type=int, default=None)
    parser.add_argument("--pinned-answer", type=Path, default=None)
    parser.add_argument("--expected-pinned-sha256", default=None)
    parser.add_argument("--max-nodes", type=int, default=250000)
    parser.add_argument("--top-relations", type=int, default=5)
    parser.add_argument("--phase-answer", type=Path, default=None)
    parser.add_argument("--parse-only", action="store_true")
    parser.add_argument("--out", type=Path, default=None)
    args = parser.parse_args(argv)
    if args.force_gc and args.full_gc == "auto":
        args.full_gc = "all"

    pinned_meta = None
    if args.pinned_answer is not None:
        p = Path(args.pinned_answer)
        if not p.is_file():
            raise SystemExit(f"pinned answer not found: {p}")
        pinned_hash = sha256_file(p)
        pinned_bytes = p.stat().st_size
        if args.expected_pinned_sha256 and pinned_hash != args.expected_pinned_sha256:
            raise SystemExit(
                f"pinned answer hash mismatch: expected {args.expected_pinned_sha256}, got {pinned_hash}"
            )
        pinned_meta = {
            "path": str(p.resolve()),
            "sha256": pinned_hash,
            "bytes": pinned_bytes,
            "text_read": False,
        }

    workdir = args.workdir.resolve()
    workdir.mkdir(parents=True, exist_ok=True)
    phase_answer = (args.phase_answer if args.phase_answer else workdir / "phase.answer").resolve()
    patched_answer = workdir / "prof.answer"
    capture_dir = workdir / "capture"
    prof_lib = workdir / "prof_lib"
    args.query = str(Path(args.query).resolve())
    args.object = str(Path(args.object).resolve())
    args.statement = str(Path(args.statement).resolve())
    args.manifest = str(Path(args.manifest).resolve())
    args.lib_dir = str(Path(args.lib_dir).resolve())
    if args.emit and not Path(args.emit).is_absolute():
        args.emit = str((ROOT / args.emit).resolve())

    meta_path = workdir / "meta.json"
    if args.parse_only:
        meta = json.loads(meta_path.read_text()) if meta_path.is_file() else {}
        parsed = parse_capture(workdir, capture_dir)
        report = {"meta": meta, "parsed": parsed}
    else:
        if args.phase_answer is None or not args.phase_answer.is_file():
            gen = generate_phase_answer(args, phase_answer)
        else:
            gen = {
                "path": str(phase_answer),
                "sha256": sha256_file(phase_answer),
                "bytes": phase_answer.stat().st_size,
            }
        phase_text = phase_answer.read_text(encoding="utf-8")
        patched_text, patch_meta = patch_phase_answer(phase_text)
        patched_answer.write_text(patched_text, encoding="utf-8")
        lib_meta = prepare_library(args, Path(args.lib_dir), prof_lib)
        run_record = run_capture(args, workdir, prof_lib, patched_answer, capture_dir)
        meta = {
            "schema": "tekmerion.tomont-memory-diagnosis/v1",
            "workload": args.workload,
            "kind": args.kind,
            "task": args.task,
            "arch": args.arch,
            "op": args.op,
            "emitter": args.emit,
            "emitter_sha256": sha256_file(Path(args.emit)),
            "query_sha256": sha256_file(Path(args.query)),
            "object_sha256": sha256_file(Path(args.object)),
            "statement_sha256": sha256_file(Path(args.statement)),
            "manifest_sha256": sha256_file(Path(args.manifest)),
            "object_bytes": Path(args.object).stat().st_size,
            "query_bytes": Path(args.query).stat().st_size,
            "statement_bytes": Path(args.statement).stat().st_size,
            "manifest_bytes": Path(args.manifest).stat().st_size,
            "rust_allocation_profiler": "unavailable-dhat-heaptrack-perf-not-installed",
            "compile_memory_policy": {
                "ocamlparam": COMPILE_OCAMLPARAM,
                "effective_ocamlparam": run_record.get("effective_ocamlparam", COMPILE_OCAMLPARAM),
                "scope": "measurement harness sealed.ml compile/link only; answer bytes, probe markers and kernel checks unchanged",
            },
            "pinned_answer": pinned_meta,
            "phase_answer": gen,
            "patched_answer": {
                "sha256": sha256_file(patched_answer),
                "bytes": patched_answer.stat().st_size,
                "patch": patch_meta,
            },
            "probe": {
                "source": str(PROBE_SOURCE.relative_to(ROOT)),
                "source_sha256": sha256_file(PROBE_SOURCE),
                "library": lib_meta,
            },
            "run": run_record,
            "options": {
                "cap": args.cap,
                "inner_timeout": args.inner_timeout,
                "outer_timeout": args.outer_timeout,
                "step_stride": args.step_stride,
                "memprof": args.memprof,
                "memprof_rate": args.memprof_rate,
                "memprof_sites": args.memprof_sites,
                "force_gc": args.force_gc,
                "full_gc": args.full_gc,
                "full_gc_max_mb": args.full_gc_max_mb,
                "full_gc_interval_s": args.full_gc_interval_s,
                "objects": args.objects,
                "trace": args.trace,
                "skip_decoded": args.skip_decoded,
                "policy": args.policy,
                "reserve": args.reserve,
                "margin": args.margin,
                "decision": args.decision,
                "rss_log": str(Path(args.rss_log).resolve()) if args.rss_log else (None if args.no_rss_log else str((workdir / "rss-samples.jsonl").resolve())),
                "limb_width": args.limb_width,
                "max_nodes": args.max_nodes,
                "top_relations": args.top_relations,
            },
        }
        meta_path.write_text(json.dumps(meta, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        parsed = parse_capture(workdir, capture_dir)
        report = {"meta": meta, "parsed": parsed}

    out = args.out or (workdir / "measurements.json")
    out.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    marks = parsed["markers"]
    print(f"tomont_memory_diagnosis: markers={len(marks)} out={out}")
    if marks:
        peak = max(marks, key=lambda m: m.get("rss_kb", 0))
        print(
            "tomont_memory_diagnosis: peak_marker="
            f"{peak.get('label')} rss_kb={peak.get('rss_kb')} "
            f"gc_live_words={peak.get('gc_live_words')} "
            f"gc_heap_words={peak.get('gc_heap_words')} "
            f"unique_nodes={peak.get('unique_nodes')} "
            f"total_nodes={peak.get('total_nodes')} "
            f"sharing_ratio={peak.get('sharing_ratio')}"
        )
    print(f"tomont_memory_diagnosis: verdict_checked={parsed['checked']} "
          f"run_rc={report['meta'].get('run', {}).get('rc')}")
    return 0 if parsed["checked"] or args.parse_only else 1


if __name__ == "__main__":
    sys.exit(main())
