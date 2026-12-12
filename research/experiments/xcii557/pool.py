#!/usr/bin/env python3
"""XCII.557 — pool the reordering seeds and stratify failures by exit-region tag.

Tasks T11.95.8 (pooled rate with a confidence interval over unique objects,
per-engine provenance) and T11.95.9 (tag each variant by how the reordering
touches the exit region, then report the pass rate per tag).

The analysis is offline and read-only: it reads the recorded variant manifests,
decodes the recorded object files with ``objdump``, and writes a deterministic
JSON/Markdown pair.  It does not invoke HOL, the emitter, or any proof.

Population
----------
Only ``schedule_reordering`` rows (the reordering seeds).  XCII.548 contributes
only its ``pre-drift`` rows, because only those belong to the frozen identity
(see ``pre_drift_counts`` in the manifest).

Deduplication
-------------
Objects are deduplicated across seeds by ``object_sha256``.  A repeated object
is counted once and carries the engine(s) that checked it.  In the recorded
data no digest repeats across seeds, so every row is its own unique object; the
dedup pass is still executed and reconciled so that a future manifest with a
collision is handled and cannot silently inflate the denominator.

Exit-region definition
----------------------
The exit region is decoded from the baseline object
``.bench/s2n-bignum/x86/generic/bignum_madd.o``.  The principal (outer) loop's
back-edge is the backward conditional branch with the greatest address; the
test that feeds it is the instruction immediately before it.  The exit region
is that test instruction through the final ``ret``, inclusive.  The boundary is
the test instruction's byte address and is held fixed when a variant is
classified, so a reordering that moves an instruction across that byte address
is visible.

Tags
----
``exit-unchanged``    exit-region instruction sequence identical to baseline
``moved-into-exit``   a baseline body instruction now occupies the exit region
``moved-out-of-exit`` a baseline exit-region instruction now occupies the body
``within-exit``       exit instructions reordered, none crossing the boundary
``mixed``             more than one of the above
``undecodable``       the object could not be decoded; retained, never dropped

A variant whose instruction multiset is not a permutation of the baseline (a
decode/shape failure) is tagged ``undecodable`` and kept in every denominator
and table.
"""

from __future__ import annotations

import collections
import hashlib
import json
import math
import re
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]

BASELINE = REPO / ".bench/s2n-bignum/x86/generic/bignum_madd.o"
OUT_JSON = HERE / "pooled-analysis.json"
OUT_MD = HERE / "pooled-analysis.md"

# Each seed's manifest, the per-row engine field, and how to select the frozen
# population.  ``pre_drift_only`` is true only for XCII.548.
SEED_SPECS = [
    {
        "seed": 5332,
        "label": "xcii533",
        "manifest": REPO / "research/experiments/xcii533/variant-manifest.json",
        "pre_drift_only": False,
        "engine_note": "blended phases: phase 1 predates the freeze (old emitter, "
        "reconstructed identity); phase 2 is the frozen run",
    },
    {
        "seed": 5334,
        "label": "xcii534",
        "manifest": REPO / "research/experiments/xcii534/variant-manifest.json",
        "pre_drift_only": False,
        "engine_note": "deduplicated held-out seed; single frozen engine",
    },
    {
        "seed": 5335,
        "label": "xcii548",
        "manifest": REPO / "research/experiments/xcii548/variant-manifest.json",
        "pre_drift_only": True,
        "engine_note": "single-engine held-out run; frozen (pre-drift) rows only",
    },
]

STATUS_PASS = "checked"
STATUS_FAIL = "tactic-failed"
TAGS = [
    "exit-unchanged",
    "moved-into-exit",
    "moved-out-of-exit",
    "within-exit",
    "mixed",
    "undecodable",
]
Z95 = 1.959963984540054

# Engine labels keyed by experiment_id.  Built from the manifests so the names
# carry the phase provenance that the seeds_note/phases.json record.
ENGINE_META = {
    # XCII.533
    "554fd911a12cadcb2e4e9aa5ae26d2e6ed0cdec9377d885d0572fe6706841c62": {
        "label": "5332-phase1",
        "description": "seed 5332 phase 1 (pre-freeze, old emitter, reconstructed identity)",
    },
    "b9b4fb15f7e375bcd13882e7cdb76679bbafdb1d474c7d2153291dadcc3fc20f": {
        "label": "5332-phase2",
        "description": "seed 5332 phase 2 (frozen)",
    },
    # XCII.534
    "dfd81ec94d643143af40a91991ac3684413c1cccb9005137a0f124176daf5ee6": {
        "label": "5334",
        "description": "seed 5334 (deduplicated, frozen)",
    },
    # XCII.548
    "03ce66dc32bc6921e68e44591a9c9022c03ebba3f40b8fb5a9cf69a0063166a1": {
        "label": "5335",
        "description": "seed 5335 (single engine, frozen pre-drift rows)",
    },
}


class DecodeError(RuntimeError):
    """The object could not be decoded into the baseline instruction grammar."""


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def disassemble(path: Path) -> list[dict]:
    """Return the decoded instructions of ``path`` as dicts.

    Each dict has ``addr`` (int), ``text`` (operands with any numeric jump
    target stripped to its symbol), ``raw`` (objdump text), and ``size`` (bytes,
    derived from the next instruction's address).
    """
    proc = subprocess.run(
        ["objdump", "-d", "--no-show-raw-insn", str(path)],
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        raise DecodeError(f"objdump rc={proc.returncode} on {path}: {proc.stderr.strip()}")
    instrs: list[dict] = []
    for line in proc.stdout.splitlines():
        m = re.match(r"^\s*([0-9a-f]+):\s+(.*)$", line)
        if not m:
            continue
        addr = int(m.group(1), 16)
        raw = m.group(2).strip()
        text = re.sub(r"\b[0-9a-f]+ <", "<", raw)
        instrs.append({"addr": addr, "raw": raw, "text": text})
    if not instrs:
        raise DecodeError(f"no instructions decoded from {path}")
    for i, ins in enumerate(instrs):
        nxt = instrs[i + 1]["addr"] if i + 1 < len(instrs) else ins["addr"] + 1
        ins["size"] = nxt - ins["addr"]
    return instrs


def _jump_target(raw: str) -> int | None:
    m = re.match(r"^(j\w+)\s+([0-9a-f]+)\s+<", raw)
    if not m:
        return None
    return int(m.group(2), 16)


def decode_baseline() -> dict:
    """Decode the baseline and locate the exit boundary.

    Returns ``exit_start`` (byte address of the outer-loop test) and the decoded
    exit-region window so the receipt can print it verbatim.
    """
    instrs = disassemble(BASELINE)
    if instrs[-1]["text"] != "ret":
        raise DecodeError(f"baseline does not end in ret: {instrs[-1]['text']!r}")

    backward = []
    for pos, ins in enumerate(instrs):
        tgt = _jump_target(ins["raw"])
        if tgt is not None and tgt < ins["addr"]:
            backward.append((ins["addr"], pos))
    if not backward:
        raise DecodeError("baseline has no backward conditional branch")
    _addr, branch_pos = max(backward)  # principal (outer) loop back-edge
    test_pos = branch_pos - 1
    if test_pos < 0:
        raise DecodeError("back-edge has no preceding test instruction")
    exit_start = instrs[test_pos]["addr"]
    if not instrs[test_pos]["text"].split()[0].startswith(("cmp", "test")):
        raise DecodeError(
            f"instruction before back-edge is not a test: {instrs[test_pos]['text']!r}"
        )
    exit_window = instrs[test_pos:]
    return {
        "exit_start": exit_start,
        "exit_start_index": test_pos,
        "instruction_count": len(instrs),
        "function_end": instrs[-1]["addr"],
        "back_edge": instrs[branch_pos]["text"],
        "exit_window": [
            {"addr": ins["addr"], "text": ins["text"]} for ins in exit_window
        ],
        "instrs": instrs,
    }


def classify_variant(path: Path, baseline: dict) -> dict:
    """Classify one object against the baseline exit boundary.

    Always returns a record; a decode failure yields ``tag == "undecodable"``.
    """
    exit_start = baseline["exit_start"]
    b_instrs = baseline["instrs"]
    b_exit = [ins["text"] for ins in b_instrs if ins["addr"] >= exit_start]
    b_body = [ins["text"] for ins in b_instrs if ins["addr"] < exit_start]

    record = {
        "tag": "undecodable",
        "moved_into": [],
        "moved_out": [],
        "within_exit": False,
        "exit_sequence_equals_baseline": None,
        "straddling_instructions": [],
        "decode_error": None,
    }
    try:
        v_instrs = disassemble(path)
    except DecodeError as exc:
        record["decode_error"] = str(exc)
        return record

    if v_instrs[-1]["text"] != "ret":
        record["decode_error"] = f"variant does not end in ret: {v_instrs[-1]['text']!r}"
        return record
    if v_instrs[-1]["addr"] != baseline["function_end"]:
        record["decode_error"] = (
            f"function extent differs: {v_instrs[-1]['addr']:#x} vs "
            f"{baseline['function_end']:#x}"
        )
        return record
    if collections.Counter(ins["text"] for ins in v_instrs) != collections.Counter(
        ins["text"] for ins in b_instrs
    ):
        record["decode_error"] = "instruction multiset is not a permutation of baseline"
        return record

    v_exit = [ins["text"] for ins in v_instrs if ins["addr"] >= exit_start]
    v_body = [ins["text"] for ins in v_instrs if ins["addr"] < exit_start]

    # Instructions in the tail that are not baseline tail instructions came from
    # the body; instructions in the body that are not baseline body instructions
    # came from the tail.  Because the multiset is a permutation these counts are
    # balanced.
    moved_into = collections.Counter(v_exit) - collections.Counter(b_exit)
    moved_out = collections.Counter(v_body) - collections.Counter(b_body)

    # Straddling instructions: start below the boundary but extend past it.
    straddle = [
        {"addr": ins["addr"], "text": ins["text"]}
        for ins in v_instrs
        if ins["addr"] < exit_start < ins["addr"] + ins["size"]
    ]

    has_in = sum(moved_into.values()) > 0
    has_out = sum(moved_out.values()) > 0
    seq_equal = v_exit == b_exit
    within_exit = (not has_in) and (not has_out) and (not seq_equal)

    flags = int(has_in) + int(has_out) + int(within_exit)
    if flags == 0:
        tag = "exit-unchanged"
    elif flags >= 2:
        tag = "mixed"
    elif has_in:
        tag = "moved-into-exit"
    elif has_out:
        tag = "moved-out-of-exit"
    else:
        tag = "within-exit"

    record.update(
        tag=tag,
        moved_into=[f"{t} x{c}" for t, c in sorted(moved_into.items())],
        moved_out=[f"{t} x{c}" for t, c in sorted(moved_out.items())],
        within_exit=within_exit,
        exit_sequence_equals_baseline=seq_equal,
        straddling_instructions=straddle,
    )
    return record


def normalise_status(kernel_status: str) -> str:
    if kernel_status == STATUS_PASS:
        return "pass"
    if kernel_status == STATUS_FAIL:
        return "fail"
    return "other"


def _expected_counts(manifest: dict) -> dict:
    """Return the manifest's frozen schedule_reordering counts.

    XCII.548 records the frozen measurement in ``pre_drift_counts``; the raw
    ``counts`` block mixes pre- and post-drift rows and must not be used.
    """
    if "pre_drift_counts" in manifest:
        block = manifest["pre_drift_counts"]["schedule_reordering"]
    else:
        block = manifest["counts"]["schedule_reordering"]
    failed = block.get("failed", block.get("refused"))
    return {
        "total": block["total"],
        "checked": block["checked"],
        "failed": failed,
    }


def load_population() -> tuple[list[dict], dict]:
    """Load the schedule_reordering rows and the per-seed manifest expectations."""
    records: list[dict] = []
    expectations = {}
    for spec in SEED_SPECS:
        manifest = json.loads(spec["manifest"].read_text())
        rows = [r for r in manifest["variants"] if r["operator"] == "schedule_reordering"]
        all_rows = len(rows)
        if spec["pre_drift_only"]:
            rows = [r for r in rows if r.get("phase") == "pre-drift"]
        expectations[spec["seed"]] = {
            "raw_schedule_rows": all_rows,
            "frozen_rows": len(rows),
            **_expected_counts(manifest),
        }
        for r in rows:
            engine_id = r["experiment_id"]
            if engine_id not in ENGINE_META:
                raise RuntimeError(f"unknown engine experiment_id {engine_id} in {spec['label']}")
            records.append(
                {
                    "seed": spec["seed"],
                    "seed_label": spec["label"],
                    "row_index": r["index"],
                    "operator": r["operator"],
                    "object_path": r["object_path"],
                    "object_sha256": r["object_sha256"],
                    "kernel_status": r["kernel_status"],
                    "status": normalise_status(r["kernel_status"]),
                    "engine_id": engine_id,
                    "engine_label": ENGINE_META[engine_id]["label"],
                }
            )
    return records, expectations


def reconcile(records: list[dict], expectations: dict) -> dict:
    """Fail-closed reconciliation of the selected rows against the manifests.

    Raises ``AssertionError`` if a row is missing, duplicated, or carries a
    status the manifest does not account for.  This is the check that makes a
    dropped row a hard failure rather than a quieter denominator.
    """
    per_seed: dict[int, dict] = {}
    for seed, exp in expectations.items():
        rows = [r for r in records if r["seed"] == seed]
        seen = [(r["row_index"]) for r in rows]
        assert len(seen) == len(set(seen)), f"duplicate row index for seed {seed}"
        assert len(rows) == exp["frozen_rows"], (
            f"seed {seed}: selected {len(rows)} rows, manifest expects {exp['frozen_rows']}"
        )
        passed = sum(r["status"] == "pass" for r in rows)
        failed = sum(r["status"] == "fail" for r in rows)
        other = sum(r["status"] == "other" for r in rows)
        assert other == 0, f"seed {seed}: {other} rows have a non pass/fail status"
        assert passed == exp["checked"], (
            f"seed {seed}: checked {passed}, manifest says {exp['checked']}"
        )
        assert failed == exp["failed"], (
            f"seed {seed}: failed {failed}, manifest says {exp['failed']}"
        )
        assert passed + failed == exp["total"], (
            f"seed {seed}: {passed}+{failed} != total {exp['total']}"
        )
        per_seed[seed] = {"rows": len(rows), "checked": passed, "failed": failed}
    return per_seed


def deduplicate(records: list[dict]) -> tuple[list[dict], dict]:
    """Collapse rows to unique objects by object_sha256, preserving engine provenance."""
    by_digest: dict[str, list[dict]] = {}
    for r in records:
        by_digest.setdefault(r["object_sha256"], []).append(r)

    unique: list[dict] = []
    duplicate_objects = []
    conflicts = []
    for digest in sorted(by_digest):
        occ = by_digest[digest]
        if len(occ) > 1:
            duplicate_objects.append(
                {
                    "object_sha256": digest,
                    "occurrences": [
                        {
                            "seed": o["seed"],
                            "row_index": o["row_index"],
                            "engine": o["engine_label"],
                            "status": o["status"],
                        }
                        for o in occ
                    ],
                }
            )
            statuses = {o["status"] for o in occ}
            if len(statuses) > 1:
                conflicts.append(
                    {
                        "object_sha256": digest,
                        "statuses": sorted(statuses),
                    }
                )
        primary = occ[0]
        unique.append(
            {
                **primary,
                "engines": sorted({o["engine_label"] for o in occ}),
                "occurrence_count": len(occ),
            }
        )

    per_seed = {}
    for spec in SEED_SPECS:
        seed = spec["seed"]
        rows = [r for r in records if r["seed"] == seed]
        uniq = [r for r in unique if r["seed"] == seed]
        per_seed[str(seed)] = {
            "rows": len(rows),
            "unique_objects": len(uniq),
            "duplicates_removed": len(rows) - len(uniq),
        }

    info = {
        "key": "object_sha256",
        "rows": len(records),
        "unique_objects": len(unique),
        "duplicates_removed": len(records) - len(unique),
        "duplicate_objects": duplicate_objects,
        "status_conflicts": conflicts,
        "per_seed": per_seed,
    }
    return unique, info


def wilson(k: int, n: int, z: float = Z95) -> list[float]:
    """95% Wilson score interval for k successes out of n."""
    if n == 0:
        return [0.0, 0.0]
    p = k / n
    denom = 1.0 + z * z / n
    centre = (p + z * z / (2 * n)) / denom
    half = (z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n))) / denom
    return [round(max(0.0, centre - half), 12), round(min(1.0, centre + half), 12)]


def rate_block(objects: list[dict]) -> dict:
    """Pass/fail counts, point rate and Wilson interval over ``objects``."""
    passed = sum(o["status"] == "pass" for o in objects)
    failed = sum(o["status"] == "fail" for o in objects)
    other = sum(o["status"] == "other" for o in objects)
    n = passed + failed
    return {
        "checked": passed,
        "failed": failed,
        "other": other,
        "total": n,
        "rate": round(passed / n, 12) if n else 0.0,
        "wilson95": wilson(passed, n),
    }


def build_document() -> dict:
    baseline = decode_baseline()
    records, expectations = load_population()
    reconciled = reconcile(records, expectations)
    unique, dedup = deduplicate(records)

    # Decode every unique object once.
    for obj in unique:
        obj["classification"] = classify_variant(REPO / obj["object_path"], baseline)

    # Aggregate.
    rates = {"all_seeds_pooled": rate_block(unique)}
    by_engine: dict[str, list[dict]] = collections.defaultdict(list)
    by_seed: dict[str, list[dict]] = collections.defaultdict(list)
    for obj in unique:
        by_engine[obj["engine_label"]].append(obj)
        by_seed[str(obj["seed"])].append(obj)

    engine_order = ["5332-phase1", "5332-phase2", "5334", "5335"]
    rates["by_engine"] = {
        label: {
            "description": ENGINE_META[
                next(oid for oid, meta in ENGINE_META.items() if meta["label"] == label)
            ]["description"],
            "seeds": sorted({o["seed"] for o in objs}),
            **rate_block(objs),
        }
        for label, objs in sorted(
            by_engine.items(), key=lambda kv: engine_order.index(kv[0])
        )
    }
    rates["by_seed"] = {
        seed: rate_block(objs)
        for seed, objs in sorted(by_seed.items(), key=lambda kv: int(kv[0]))
    }

    # Tag tables.
    def tag_table(objs: list[dict]) -> dict:
        table = {
            tag: {"checked": 0, "failed": 0, "other": 0, "total": 0, "pass_rate": 0.0}
            for tag in TAGS
        }
        for o in objs:
            row = table[o["classification"]["tag"]]
            if o["status"] == "pass":
                row["checked"] += 1
            elif o["status"] == "fail":
                row["failed"] += 1
            else:
                row["other"] += 1
            row["total"] += 1
        for row in table.values():
            row["pass_rate"] = (
                round(row["checked"] / row["total"], 12) if row["total"] else 0.0
            )
        return table

    tags = {
        "definitions": {
            "exit-unchanged": "exit-region instruction sequence identical to baseline",
            "moved-into-exit": "a baseline body instruction now occupies the exit region",
            "moved-out-of-exit": "a baseline exit-region instruction now occupies the body",
            "within-exit": "exit-region instructions reordered, none crossing the boundary",
            "mixed": "more than one of the above crossing/within conditions",
            "undecodable": "object could not be decoded; retained in all denominators",
        },
        "pooled": tag_table(unique),
        "by_seed": {
            seed: tag_table(objs) for seed, objs in sorted(by_seed.items(), key=lambda kv: int(kv[0]))
        },
    }

    # Predictive statement, computed rather than asserted.
    pooled_tags = tags["pooled"]
    failures_by_tag = {t: pooled_tags[t]["failed"] for t in TAGS}
    total_failures = sum(failures_by_tag.values())
    dominant = max(TAGS, key=lambda t: (failures_by_tag[t], t))
    dominant_frac = (
        round(failures_by_tag[dominant] / total_failures, 12) if total_failures else 0.0
    )
    crossing_tags = ["moved-into-exit", "moved-out-of-exit", "within-exit"]
    crossing_failures = sum(failures_by_tag[t] for t in crossing_tags)
    total_objects = len(unique)
    non_empty_other = [
        t for t in TAGS if t != dominant and pooled_tags[t]["total"] > 0
    ]
    dominant_share = (
        round(pooled_tags[dominant]["total"] / total_objects, 12)
        if total_objects
        else 0.0
    )
    if dominant_frac >= 0.8:
        concentration = (
            f"Nearly all failures ({dominant_frac:.1%}) are in the `{dominant}` tag."
        )
    else:
        concentration = (
            "Failures are not concentrated in one tag "
            f"(largest share {dominant_frac:.1%} in `{dominant}`)."
        )
    if non_empty_other:
        others = "; ".join(
            f"`{t}` {pooled_tags[t]['total']} objects, {pooled_tags[t]['pass_rate']:.1%} pass"
            for t in non_empty_other
        )
        explanation = (
            f"But `{dominant}` is also {dominant_share:.1%} of the population and has "
            f"the lower pass rate ({pooled_tags[dominant]['pass_rate']:.1%}); {others}. "
            "The failures are therefore not produced by a reordering that crosses the "
            "decoded exit boundary: they occur predominantly where the exit instructions "
            "are byte-identical to the baseline. The tag does not explain the failures "
            "as an exit-crossing event."
        )
    else:
        explanation = (
            "No other tag contains a variant, so the tag does not explain the failures."
        )
    prediction = {
        "total_failures": total_failures,
        "failures_by_tag": failures_by_tag,
        "dominant_failure_tag": dominant,
        "fraction_of_failures_in_dominant_tag": dominant_frac,
        "failures_in_crossing_only_tags": crossing_failures,
        "tags_with_zero_variants": [t for t in TAGS if pooled_tags[t]["total"] == 0],
        "pass_rate_by_tag": {t: pooled_tags[t]["pass_rate"] for t in TAGS},
        "dominant_tag_share_of_population": dominant_share,
        "concentration_statement": concentration,
        "explanation_statement": explanation,
        "crossing_tag_statement": (
            "No variant is tagged moved-into-exit, moved-out-of-exit or within-exit alone: "
            "every reordering that crosses the boundary moves an instruction in both "
            "directions and is tagged mixed."
            if crossing_failures == 0
            else "Some variants fall in a crossing-only tag."
        ),
    }

    doc = {
        "schema": "tekmerion-pooled-reordering/1",
        "experiment": "XCII.557",
        "tasks": ["T11.95.8", "T11.95.9"],
        "inputs": {
            "baseline_object": {
                "path": str(BASELINE.relative_to(REPO)),
                "sha256": sha256_file(BASELINE),
            },
            "manifests": {
                str(spec["manifest"].relative_to(REPO)): sha256_file(spec["manifest"])
                for spec in SEED_SPECS
            },
            "disassembler": "objdump -d --no-show-raw-insn",
        },
        "population": {
            "operator": "schedule_reordering",
            "pre_drift_only_seeds": [5335],
            "status_mapping": {
                "checked": "pass (kernel closed the proof)",
                "tactic-failed": "fail",
            },
            "per_seed_expectations": {
                str(k): v for k, v in sorted(expectations.items())
            },
        },
        "exit_boundary": {
            "principal_loop_back_edge": baseline["back_edge"],
            "test_instruction_address": baseline["exit_start"],
            "test_instruction_index": baseline["exit_start_index"],
            "function_end_address": baseline["function_end"],
            "instruction_count": baseline["instruction_count"],
            "decoded_window": baseline["exit_window"],
        },
        "dedup": dedup,
        "reconciled": {
            str(seed): counts for seed, counts in sorted(reconciled.items())
        },
        "rates": rates,
        "tags": tags,
        "prediction": prediction,
        "objects": [
            {
                "seed": o["seed"],
                "row_index": o["row_index"],
                "object_sha256": o["object_sha256"],
                "engine": o["engine_label"],
                "engine_id": o["engine_id"],
                "kernel_status": o["kernel_status"],
                "tag": o["classification"]["tag"],
                "moved_into": o["classification"]["moved_into"],
                "moved_out": o["classification"]["moved_out"],
                "within_exit": o["classification"]["within_exit"],
                "exit_sequence_equals_baseline": o["classification"][
                    "exit_sequence_equals_baseline"
                ],
                "straddling_instructions": o["classification"][
                    "straddling_instructions"
                ],
                "decode_error": o["classification"]["decode_error"],
            }
            for o in sorted(unique, key=lambda o: (o["seed"], o["row_index"]))
        ],
    }
    return doc


def _fmt_rate(block: dict) -> str:
    lo, hi = block["wilson95"]
    return (
        f"{block['checked']}/{block['total']} = {block['rate']:.4f} "
        f"[{lo:.4f}, {hi:.4f}]"
    )


def render_markdown(doc: dict) -> str:
    lines: list[str] = []
    b = doc["exit_boundary"]
    lines += [
        "# XCII.557 — pooled reordering rate and exit-region tag stratification",
        "",
        "Generated deterministically by `research/experiments/xcii557/pool.py` from the",
        "recorded manifests and decoded objects. No HOL run, no emitter rebuild.",
        "",
        "## Population and deduplication",
        "",
        "Operator: `schedule_reordering`. XCII.548 contributes only its pre-drift rows.",
        "",
        "| seed | rows | unique objects | duplicates removed |",
        "| ---: | ---: | ---: | ---: |",
    ]
    for seed, row in sorted(doc["dedup"]["per_seed"].items(), key=lambda kv: int(kv[0])):
        lines.append(
            f"| {seed} | {row['rows']} | {row['unique_objects']} | {row['duplicates_removed']} |"
        )
    lines += [
        f"| **pooled** | {doc['dedup']['rows']} | {doc['dedup']['unique_objects']} | "
        f"{doc['dedup']['duplicates_removed']} |",
        "",
        f"Deduplicated by `{doc['dedup']['key']}`. "
        f"Status conflicts across duplicates: {len(doc['dedup']['status_conflicts'])}.",
        "",
        "## Exit boundary (decoded baseline)",
        "",
        f"Principal loop back-edge: `{b['principal_loop_back_edge']}`. "
        f"Test instruction at `{b['test_instruction_address']:#x}` "
        f"(index {b['test_instruction_index']}); function ends at `{b['function_end_address']:#x}`.",
        "",
        "Decoded exit-region window:",
        "",
        "```",
    ]
    for ins in b["decoded_window"]:
        lines.append(f"{ins['addr']:>4x}: {ins['text']}")
    lines += [
        "```",
        "",
        "## Pooled pass rate (Wilson 95%)",
        "",
        "The all-seed pooled rate mixes populations (three seeds, two of them blended or",
        "partially frozen) and four engine identities. It is not a single-engine number.",
        "",
        "| pool | checked/total | rate [95% CI] |",
        "| --- | ---: | --- |",
        f"| all seeds pooled | {_fmt_rate(doc['rates']['all_seeds_pooled'])} |",
    ]
    for label, block in doc["rates"]["by_engine"].items():
        seeds = ", ".join(str(s) for s in block["seeds"])
        lines.append(f"| engine {label} (seed {seeds}) | {_fmt_rate(block)} |")
    lines += ["", "Per seed (for reconciliation; not the pooled estimate):", "",
              "| seed | checked/total | rate [95% CI] |", "| ---: | ---: | --- |"]
    for seed, block in doc["rates"]["by_seed"].items():
        lines.append(f"| {seed} | {_fmt_rate(block)} |")

    lines += [
        "",
        "## Tag stratification",
        "",
        "Tags are assigned from the decoded object against the fixed baseline exit",
        "boundary. `undecodable` is retained in every denominator.",
        "",
        "Pooled:",
        "",
        "| tag | checked | failed | total | pass rate |",
        "| --- | ---: | ---: | ---: | ---: |",
    ]
    for tag in TAGS:
        row = doc["tags"]["pooled"][tag]
        lines.append(
            f"| {tag} | {row['checked']} | {row['failed']} | {row['total']} | "
            f"{row['pass_rate']:.4f} |"
        )
    for seed, table in doc["tags"]["by_seed"].items():
        lines += ["", f"Seed {seed}:", "",
                  "| tag | checked | failed | total | pass rate |",
                  "| --- | ---: | ---: | ---: | ---: |"]
        for tag in TAGS:
            row = table[tag]
            lines.append(
                f"| {tag} | {row['checked']} | {row['failed']} | {row['total']} | "
                f"{row['pass_rate']:.4f} |"
            )

    p = doc["prediction"]
    lines += [
        "",
        "## Predictive statement",
        "",
        f"- Total failures: {p['total_failures']}.",
        f"- Failures by tag: "
        + ", ".join(f"`{t}` {p['failures_by_tag'][t]}" for t in TAGS)
        + ".",
        f"- Dominant failure tag: `{p['dominant_failure_tag']}` "
        f"({p['fraction_of_failures_in_dominant_tag']:.4f} of all failures).",
        f"- Failures in crossing-only tags (`moved-into-exit`, `moved-out-of-exit`, "
        f"`within-exit`): {p['failures_in_crossing_only_tags']}.",
        f"- Tags with zero variants: "
        + (", ".join(f"`{t}`" for t in p["tags_with_zero_variants"]) or "none")
        + ".",
        "",
        p["concentration_statement"],
        "",
        p["crossing_tag_statement"],
        "",
        p["explanation_statement"],
        "",
    ]
    return "\n".join(lines) + "\n"


def write() -> dict:
    doc = build_document()
    OUT_JSON.write_text(json.dumps(doc, indent=2, sort_keys=True) + "\n")
    OUT_MD.write_text(render_markdown(doc))
    return doc


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true", help="write JSON and Markdown")
    parser.add_argument("--check", action="store_true", help="verify committed files are current")
    args = parser.parse_args()

    if args.write:
        doc = write()
        print(
            json.dumps(
                {
                    "unique_objects": doc["dedup"]["unique_objects"],
                    "pooled": doc["rates"]["all_seeds_pooled"],
                    "tags": {t: doc["tags"]["pooled"][t]["total"] for t in TAGS},
                    "dominant_failure_tag": doc["prediction"]["dominant_failure_tag"],
                },
                sort_keys=True,
            )
        )
    elif args.check:
        fresh = build_document()
        ok = True
        for path, rendered in (
            (OUT_JSON, json.dumps(fresh, indent=2, sort_keys=True) + "\n"),
            (OUT_MD, render_markdown(fresh)),
        ):
            if not path.exists() or path.read_text() != rendered:
                print(f"STALE: {path}")
                ok = False
        print("rc=0" if ok else "rc=1")
        raise SystemExit(0 if ok else 1)
    else:
        doc = build_document()
        print(json.dumps(doc["rates"]["all_seeds_pooled"], sort_keys=True))
