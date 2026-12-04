#!/bin/sh
# Generate the inference_profiles block of research/receipts/xcii22-provenance-audit.json
# from an XCII.27 measurement run.  The block is derived data: never hand-edit it.
#
# usage:
#   tools/provenance_profiles.sh --write   # replace the block in the audit JSON
#   tools/provenance_profiles.sh --check   # exit 1 if the committed block is stale
#   tools/provenance_profiles.sh --print   # print the freshly generated block
#
# The measurement file is .bench/xcii27/measurements.json, or
# $TEKMERION_PROFILE_MEASUREMENTS.  It is produced by the measurement run
# documented in research/receipts/xcii27-profile-positive-control.md; it needs
# the .bench HOL Light kernel and is therefore not committed.  Without it the
# script fails closed and never invents a profile.
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
AUDIT="$ROOT/research/receipts/xcii22-provenance-audit.json"
MEAS="${TEKMERION_PROFILE_MEASUREMENTS:-$ROOT/.bench/xcii28/measurements.json}"
MODE=${1:---check}

exec python3 - "$AUDIT" "$MEAS" "$MODE" <<'PY'
import hashlib
import json
import os
import sys

audit_path, meas_path, mode = sys.argv[1:4]

PRIM = [
    "REFL", "TRANS", "MK_COMB", "ABS", "BETA", "ASSUME", "EQ_MP",
    "DEDUCT_ANTISYM_RULE", "INST_TYPE", "INST",
]
ALL_RULES = PRIM + [
    "NEW_AXIOM", "NEW_BASIC_DEFINITION", "NEW_BASIC_TYPE_DEFINITION",
]
TOL = 0.05
SOLVER_NONE = {
    "arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT",
    "arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT",
}


def fail(msg):
    sys.stderr.write(f"provenance_profiles: {msg}\n")
    sys.exit(2)


def index_unique(items, source):
    """Map task id -> entry, refusing duplicate ids before they can silently
    collapse into one another."""
    out = {}
    for item in items:
        tid = item.get("task")
        if not tid:
            fail(f"{source}: entry without a task id")
        if tid in out:
            fail(f"{source}: duplicate task id {tid!r}")
        out[tid] = item
    return out


if not os.path.exists(meas_path):
    fail(
        f"measurement file not found: {meas_path}\n"
        "  The profile block needs a real kernel run; refusing to invent one.\n"
        "  Set TEKMERION_PROFILE_MEASUREMENTS or run the XCII.27 measurement."
    )

meas_bytes = open(meas_path, "rb").read()
measurements = json.loads(meas_bytes)
audit = json.load(open(audit_path))

# T9.5.1/T10.6.1: the audit is append-only and keeps the historical superseded
# rows.  They are evidence, not accepted answers, so the profile block (which
# covers the accepted set) must exclude the tasks named by the event file.
events_path = os.path.join(os.path.dirname(audit_path), "supersession-events.json")
event_tasks = set()
if os.path.exists(events_path):
    events = json.load(open(events_path))
    event_tasks = {e["task"] for e in events.get("events", [])}

by_task = index_unique(measurements, "measurement file")
audit_tasks = index_unique(audit["tasks"], "provenance audit")
tasks = []
unmeasured = []
for t in audit_tasks.values():
    tid = t["task"]
    if tid in event_tasks:
        continue
    provenance = t["provenance"]
    m = by_task.get(tid)
    if m is None:
        unmeasured.append(
            {
                "task": tid,
                "provenance": provenance,
                "classification": provenance,
                "classification_source": "token-level-detector",
                "measured": False,
                "note": "not measured; no kernel profile is claimed for this task",
            }
        )
        continue
    # The measured artefact must be the one the provenance audit names.  A
    # measurement of a different answer identity cannot corroborate this task.
    if m.get("answer_sha256") != t.get("answer_sha256"):
        fail(
            f"{tid}: measurement answer_sha256 {m.get('answer_sha256')} != "
            f"provenance record {t.get('answer_sha256')}"
        )
    entry = {
        "task": tid,
        "provenance": provenance,
        # The classification is the token-level detector's.  The profile
        # below is corroborating evidence and never changes this label.
        "classification": provenance,
        "classification_source": "token-level-detector",
        "measured": True,
    }
    hb, gb = m["human_body"], m["generated_body"]
    hp = {
        q: round(m["human_rules"][q] / m["human_primitive_total"], 9)
        for q in PRIM
    }
    gp = {
        q: round(m["generated_rules"][q] / m["generated_primitive_total"], 9)
        for q in PRIM
    }
    tv = 0.5 * sum(abs(hp[q] - gp[q]) for q in PRIM)
    if abs(tv - m["histogram_distance"]) > 1e-6:
        fail(f"{tid}: stored histogram_distance disagrees with the rule counts")
    if m["human_primitive_total"] + m["human_rules"]["NEW_BASIC_DEFINITION"] != hb:
        fail(f"{tid}: human rule counts do not sum to the stamped body total")
    if m["generated_primitive_total"] + m["generated_rules"]["NEW_BASIC_DEFINITION"] != gb:
        fail(f"{tid}: generated rule counts do not sum to the stamped body total")
    entry.update(
        {
            "arch": m["arch"],
            "answer_sha256": m["answer_sha256"],
            "human_body": hb,
            "generated_body": gb,
            "human_whole": m["human_whole"],
            "generated_whole": m["generated_whole"],
            "total_ratio": round(gb / hb, 9),
            "whole_ratio": round(m["generated_whole"] / m["human_whole"], 9),
            "histogram_distance": round(tv, 9),
            "near_identical_tolerance": TOL,
            "shape_near_identical": tv <= TOL,
            "human_primitive_total": m["human_primitive_total"],
            "generated_primitive_total": m["generated_primitive_total"],
            "human_rules": {q: m["human_rules"][q] for q in ALL_RULES},
            "generated_rules": {q: m["generated_rules"][q] for q in ALL_RULES},
            "human_proportions": hp,
            "generated_proportions": gp,
        }
    )
    if tid in SOLVER_NONE:
        entry["solver"] = "none"
        entry["solver_source"] = "research/receipts/xcii26-inference-profile.md"
    tasks.append(entry)

measured = [t for t in tasks if t.get("measured")]
ported = [t for t in measured if t["provenance"] == "ported"]
structural = [t for t in measured if t["provenance"] == "structural"]
mixed = [t for t in measured if t["provenance"] == "mixed"]

tv_ported = sorted((t["histogram_distance"], t["task"]) for t in ported)
tv_struct = sorted((t["histogram_distance"], t["task"]) for t in structural)
tv_mixed = sorted((t["histogram_distance"], t["task"]) for t in mixed)
r_ported = sorted((t["total_ratio"], t["task"]) for t in ported)
r_struct = sorted((t["total_ratio"], t["task"]) for t in structural)
r_mixed = sorted((t["total_ratio"], t["task"]) for t in mixed)

tv_separates = tv_ported[-1][0] < tv_struct[0][0]
ratio_separates = r_ported[-1][0] < r_struct[0][0]

# Exploratory only: regress the shape distance on the padding amount
# (total_ratio - 1) over the 27 ported tasks and look at the residual.  This is
# fitted on the same sample it is tested on and has n=2 structural points, so it
# is reported and NOT shipped as a discriminator.
xs = [t["total_ratio"] - 1.0 for t in ported]
ys = [t["histogram_distance"] for t in ported]
mx = sum(xs) / len(xs)
my = sum(ys) / len(ys)
slope = sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / sum(
    (x - mx) ** 2 for x in xs
)
intercept = my - slope * mx


def residual(t):
    return t["histogram_distance"] - (slope * (t["total_ratio"] - 1.0) + intercept)


port_res = max(abs(residual(t)) for t in ported)
struct_res = min(abs(residual(t)) for t in structural)
res_separates = port_res < struct_res

near_ported = sum(1 for t in ported if t["shape_near_identical"])
near_struct = [t["task"] for t in structural if t["shape_near_identical"]]
far_struct = [t["task"] for t in structural if not t["shape_near_identical"]]

block = {
    "schema": "xcii28-main-tactic/v1",
    "receipt": "research/receipts/xcii28-main-tactic-count.md",
    "generated_by": "tools/provenance_profiles.sh",
    "kernel": ".bench/hol-light-hist",
    "instrument": (
        "fusion.ml instrumented with one counter per primitive rule "
        "(REFL, TRANS, MK_COMB, ABS, BETA, ASSUME, EQ_MP, DEDUCT_ANTISYM_RULE, "
        "INST_TYPE, INST) plus the three definitional extensions; total "
        "inference_count semantics are unchanged (XCII.27 validated the "
        "counters against the XCII.26 totals)"
    ),
    "scope": (
        "STAMP_INF_BODY: primitive inferences of the measured theorem alone. "
        "The body-start stamp is immediately before `let <theorem> =`; the "
        "body-end stamp is immediately after it, before the trailing "
        "_SUBROUTINE_CORRECT block. The generated answer is bound by a "
        "top-level `let <task>_emitted_tactic = ( <answer> );;` before the "
        "body start, so its eager helper proofs run before the stamp."
    ),
    "human_source": "the upstream s2n-bignum proof file, unchanged",
    "generated_source": "emit/emit_x86 --mode answer inserted into the defining upstream file",
    "classification_source": "token-level detector (src/tools/provenance.rs; ported_min_lcs_coverage=0.99, structural_max_lcs_coverage=0.88)",
    "profile_role": (
        "corroborating evidence recorded per task; this block does not assign "
        "provenance and does not convert the total ratio into an "
        "autonomous-synthesis verdict"
    ),
    "near_identical_tolerance": TOL,
    "metrics": {
        "total_ratio": "generated_body / human_body; a padded copy inflates it",
        "histogram_distance": (
            "total variation (0.5 * L1) between the normalised histograms of "
            "the ten primitive rules; insensitive to a global scale, not to "
            "additive padding"
        ),
        "shape_near_identical": "histogram_distance <= near_identical_tolerance (evidence, not a verdict)",
    },
    "measurement_file": (
        os.path.relpath(meas_path, os.path.dirname(os.path.dirname(audit_path)))
        if meas_path.startswith(os.path.dirname(os.path.dirname(audit_path)) + os.sep)
        else meas_path
    ),
    "measurement_sha256": hashlib.sha256(meas_bytes).hexdigest(),
    "measurement_scope_note": (
        "The measurement file is git-ignored (.bench/). This block is its "
        "committed image; --check fails if the image no longer matches a fresh "
        "generation from the current measurement file."
    ),
    "coverage": {
        "accepted": len(audit["tasks"]) - len(event_tasks & set(audit_tasks)),
        "measured": len(measured),
        "ported_measured": len(ported),
        "structural_measured": len(structural),
        "mixed_measured": len(mixed),
        "not_measured": len(unmeasured),
        "note": (
            "%d tasks were measured at XCII.28 (ported %d, structural %d, "
            "mixed %d); %d accepted tasks were not measured. This block is "
            "corroborating evidence and does not assign provenance; XCII.37 "
            "classifies from the token-level measurement."
            % (len(measured), len(ported), len(structural), len(mixed), len(unmeasured))
        ),
    },
    "separation": {
        "histogram_distance": {
            "metric": "total variation over the ten primitive-rule proportions",
            "ported_min": tv_ported[0][0],
            "ported_min_task": tv_ported[0][1],
            "ported_max": tv_ported[-1][0],
            "ported_max_task": tv_ported[-1][1],
            "structural_min": tv_struct[0][0],
            "structural_min_task": tv_struct[0][1],
            "structural_max": tv_struct[-1][0],
            "structural_max_task": tv_struct[-1][1],
            "mixed_min": tv_mixed[0][0] if tv_mixed else None,
            "mixed_min_task": tv_mixed[0][1] if tv_mixed else None,
            "mixed_max": tv_mixed[-1][0] if tv_mixed else None,
            "mixed_max_task": tv_mixed[-1][1] if tv_mixed else None,
            "separates": tv_separates,
            "near_identical_ported": near_ported,
            "near_identical_structural": near_struct,
            "outside_tolerance_structural": far_struct,
            "witness": {
                "ported_task": tv_ported[-1][1],
                "structural_task": tv_struct[0][1],
                "why": (
                    "the smallest structural distance (`arm.bignum_mul_4_8`) "
                    "is above the largest ported distance on this sample"
                ),
            },
        },
        "total_ratio": {
            "ported_min": r_ported[0][0],
            "ported_min_task": r_ported[0][1],
            "ported_max": r_ported[-1][0],
            "ported_max_task": r_ported[-1][1],
            "structural_min": r_struct[0][0],
            "structural_min_task": r_struct[0][1],
            "structural_max": r_struct[-1][0],
            "structural_max_task": r_struct[-1][1],
            "mixed_min": r_mixed[0][0] if r_mixed else None,
            "mixed_min_task": r_mixed[0][1] if r_mixed else None,
            "mixed_max": r_mixed[-1][0] if r_mixed else None,
            "mixed_max_task": r_mixed[-1][1] if r_mixed else None,
            "separates": ratio_separates,
            "why": (
                "the two de-ported closes straddle the ported ratio range "
                "(`arm.bignum_mul_4_8` at 0.946 below it, "
                "`arm.bignum_sqr_4_8` at 2.497 above it), so the ratio alone "
                "does not separate the classes"
            ),
        },
        "exploratory_padding_residual": {
            "fit": "histogram_distance = a * (total_ratio - 1) + b, least squares on the 27 ported",
            "a": round(slope, 9),
            "b": round(intercept, 9),
            "ported_abs_residual_max": round(port_res, 9),
            "structural_abs_residual_min": round(struct_res, 9),
            "separates": res_separates,
            "shipped": False,
            "why_not_shipped": (
                "post-hoc fit on the same 27 ported tasks with two de-ported "
                "structural points; it is reported as an observation, not a guard"
            ),
        },
        "shipped_discriminator": False,
        "conclusion": (
            "The kernel profile is recorded as corroboration. Under the "
            "main-tactic-only scope the 27 ported closes are tightly clustered "
            "(histogram distance <= 0.003), while the two de-ported closes "
            "`arm.bignum_mul_4_8` and `arm.bignum_sqr_4_8` sit outside that range. "
            "A guard is still not shipped: the token-level detector remains the "
            "classifier and the de-ported sample is small."
        ),
    },
    "tasks": tasks,
    "unmeasured": unmeasured,
}

if mode == "--print":
    print(json.dumps(block, indent=2, sort_keys=True))
elif mode == "--write":
    audit["inference_profiles"] = block
    with open(audit_path, "w") as f:
        f.write(json.dumps(audit, separators=(",", ":"), sort_keys=True) + "\n")
    print(f"wrote {audit_path}: {len(measured)} measured, {len(unmeasured)} unmeasured, {len(audit['tasks']) - len(event_tasks & set(audit_tasks))} accepted")
elif mode == "--check":
    current = audit.get("inference_profiles")
    if current is None:
        fail("inference_profiles block is missing; run the XCII.27 measurement and --write")
    if current.get("measurement_sha256") != block["measurement_sha256"]:
        fail(
            "inference_profiles measurement_sha256 is stale: the committed "
            "block was not generated from this measurement file"
        )
    if current != block:
        # Locate the first top-level section that differs, for a readable error.
        for key in sorted(set(current) | set(block)):
            if current.get(key) != block.get(key):
                fail(f"inference_profiles block is stale at key {key!r}; rerun --write")
        fail("inference_profiles block is stale; rerun --write")
    print(f"OK: inference_profiles is fresh ({len(measured)} measured, {len(unmeasured)} unmeasured, {len(audit['tasks']) - len(event_tasks & set(audit_tasks))} accepted)")
else:
    fail(f"unknown mode {mode!r}; use --write, --check or --print")
PY
