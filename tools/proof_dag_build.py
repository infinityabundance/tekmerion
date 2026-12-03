#!/usr/bin/env python3
"""Build a proof-DAG recording driver for one s2n-bignum theorem (XCII.29).

usage: proof_dag_build.py human <arch> <base> <theorem> <out.ml>
       proof_dag_build.py gen   <arch> <base> <theorem> <answer> <out.ml>

Scope matches XCII.28's main-tactic-only body:

  * `proof_record_begin ()` is inserted immediately before `let <theorem> =`
    (after `needs`, the object definition, `ARM_MK_EXEC_RULE` and file-local
    helper lemmas).
  * `proof_export "<theorem>" <theorem>` is inserted immediately after the
    theorem, before the next top-level definition.
  * For `gen`, the emitted answer is hoisted into a top-level
    `let <base>_emitted_tactic = (<answer>);;` placed before the begin mark, so
    the answer's eager preamble is evaluated before recording starts and any
    theorem it creates becomes an IMPORT leaf, not an internal node.

No file under the repository's source or proof trees is written here; the
driver is written to the caller's scratch path.
"""
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
mode, arch, base, theorem = sys.argv[1:5]

if mode == "gen":
    answer_path, out_path = sys.argv[5:7]
    answer = open(answer_path).read()
else:
    out_path = sys.argv[5]

src = f"{ROOT}/.bench/dropin/{arch}/proofs/{base}.ml"
text = open(src).read()

if "proof_record_begin" in text or "proof_export" in text:
    raise SystemExit(f"refusing: {src} is already instrumented")

th_start = text.index(f"let {theorem} = ")
prove_at = text.index("prove", th_start)
opening = text[th_start:prove_at]  # e.g. "let T = time " or "let T = "
head = text[:th_start]

_m = re.compile(r"^let [A-Z][A-Z0-9_]* = ", re.M).search(
    text, th_start + len(f"let {theorem} = ")
)
if not _m:
    raise SystemExit(f"cannot find end of {theorem} in {src}")
sub_start = _m.start()
sub = text[sub_start:]
theorem_text = text[th_start:sub_start]

begin = (
    f"let proofdag_inf_begin_{base} = inference_count ();;\n"
    f"let proofdag_begin_{base} = proof_record_begin ();;\n"
)
export = (
    f'let proofdag_export_{base} = proof_export "{theorem}" {theorem};;\n'
    f'Printf.printf "PROOF_INF_BODY %d\\n%!" (inference_count () - proofdag_inf_begin_{base});;\n'
    f'Printf.printf "PROOF_DAG_NODES %d\\n%!" (proof_node_count ());;\n'
)

if mode == "gen":
    j = text.index("`", th_start)
    k = text.index("`", j + 1)
    query_literal = text[j:k + 1]
    hoisted = f"let {base}_emitted_tactic = {answer};;\n"
    body_text = (
        f"{opening}prove\n ({query_literal},\n"
        f" {base}_emitted_tactic);;\n"
    )
    middle = hoisted + begin
else:
    body_text = theorem_text
    middle = begin

out = head + middle + body_text + export + sub
open(out_path, "w").write(out)
print(f"wrote {out_path}: {len(out)} bytes mode={mode} theorem={theorem}")
