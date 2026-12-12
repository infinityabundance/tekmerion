#!/usr/bin/env python3
"""T11.92.12 — sequential sealed-kernel sweep over the held-out xcii534 variants.

One variant at a time, each through
``tools/cap.sh --timeout 900 3G -- tools/sealed_capture.sh ...`` (never two HOL
processes).  Every run's combined output is kept verbatim under
``.bench/xcii534/logs/kernel_<op>_<idx>.log`` and every parsed row is appended to
``.bench/xcii534/results.jsonl`` immediately, so a wall-clock stop loses nothing.

Before the first variant the sweep verifies the pre-run freeze
(``sweep-freeze.json``, written by ``freeze_run.py``).  It **refuses to start**
when that file is missing or when the recorded emitter / `pass_close.rs` digest,
git revision, seed or population-manifest digest differs from the live tree, and
it re-checks the freeze after the last variant.  This binds the whole sweep to
one emitter, one source revision and one population.

At the end it writes ``--write-manifest`` (default
``research/experiments/xcii534/variant-manifest.json``) with one entry per
variant.  Variants not reached carry ``kernel_status = "not-run"`` and the exact
stopping point.
"""

import argparse
import hashlib
import json
import re
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]

# freeze_run.py lives beside this script; import it without depending on cwd.
if str(HERE.parent) not in sys.path:
    sys.path.insert(0, str(HERE.parent))
import freeze_run  # noqa: E402  (sys.path is prepared just above)

FREEZE_FILE = "research/experiments/xcii534/sweep-freeze.json"
LIBRARY = ".bench/xcii34/gen"
TASK = "x86.bignum_madd.BIGNUM_MADD_CORRECT"
ARCH = "x86"
CAP = "3G"
TIMEOUT = "900"
ABBREV = {
    "register_permutation": "reg",
    "schedule_reordering": "sched",
    "instruction_substitution": "subst",
}
OPERATORS = ["schedule_reordering"]

VERDICT_RE = re.compile(r"^===VERDICT===\s+(.*)$", re.MULTILINE)
FIELD_RE = re.compile(r"(\w+)=([^\s]+)")
CAP_RE = re.compile(r"^cap\.sh:.*$", re.MULTILINE)
REJECT_RE = re.compile(r"^Rejection:\s*(\w+)", re.MULTILINE)
RESIDUAL_COUNT_RE = re.compile(r"^(\d+) subgoals? \(|No subgoals", re.MULTILINE)


def sha256_file(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def rel(path):
    try:
        return str(Path(path).resolve().relative_to(REPO))
    except ValueError:
        return str(path)


def load_plan(generator_manifest):
    data = json.loads(Path(generator_manifest).read_text())
    plan = []
    for op in OPERATORS:
        block = data["operators"][op]
        results = {r["index"]: r for r in block["arms"]["generated_query"]["results"]}
        for variant in block["variants"]:
            index = variant["index"]
            result = results.get(index, {})
            plan.append({
                "operator": op,
                "index": index,
                "seed": data["seeds"][op],
                "object": variant["object"],
                "object_sha256": variant["object_sha256"],
                "object_bytes": variant["object_bytes"],
                "query": variant["generated_query"],
                "query_sha256": variant["generated_query_sha256"],
                "query_equals_frozen": variant["generated_query_equals_frozen"],
                "answer": result.get("answer"),
                "answer_sha256": result.get("answer_sha256"),
                "answer_bytes": result.get("answer_bytes"),
                "emitted": result.get("emitter_rc") == 0,
            })
    return data, plan


def round_robin(plan):
    ordered = []
    maximum = max(len([p for p in plan if p["operator"] == op]) for op in OPERATORS)
    for row in range(maximum):
        for op in OPERATORS:
            matches = [p for p in plan if p["operator"] == op and p["index"] == row]
            ordered.extend(matches)
    return ordered


def operator_prefix(plan):
    """Register first, then schedule, then substitution; ascending index."""
    return sorted(plan, key=lambda p: (OPERATORS.index(p["operator"]), p["index"]))


def available_gib():
    try:
        for line in Path("/proc/meminfo").read_text().splitlines():
            if line.startswith("MemAvailable:"):
                return int(line.split()[1]) / (1024 * 1024)
    except OSError:
        return None
    return None


def parse_output(text):
    split = text.split("===EXEC CTOR===", 1)
    kernel_part = split[0]
    adjudication_part = split[1] if len(split) > 1 else ""

    verdict = None
    verdict_match = VERDICT_RE.search(kernel_part)
    if verdict_match:
        verdict = verdict_match.group(0).strip()
    fields = dict(FIELD_RE.findall(verdict_match.group(1))) if verdict_match else {}

    kernel_caps = CAP_RE.findall(kernel_part)
    outer_caps = CAP_RE.findall(adjudication_part)
    kernel_cap = kernel_caps[-1] if kernel_caps else None
    outer_cap = outer_caps[-1] if outer_caps else None

    kernel_rc = None
    if kernel_cap:
        m = re.search(r"rc=(\d+)", kernel_cap)
        if m:
            kernel_rc = int(m.group(1))

    closed = "===CLOSED===" in kernel_part
    residual_marker = "===RESIDUAL===" in kernel_part
    tactic_exception = "===TACTIC EXCEPTION===" in kernel_part

    if "sealed: ADMITTED" in text:
        admission = "Admitted"
    else:
        reject = REJECT_RE.search(adjudication_part)
        if reject:
            admission = reject.group(1)
        elif "sealed: REFUSED" in text:
            admission = "refused-other"
        else:
            admission = "not-adjudicated"

    return {
        "verdict_line": verdict,
        "status": fields.get("status"),
        "hyp": fields.get("hyp"),
        "frees": fields.get("frees"),
        "axiom_mask": fields.get("axiom_mask"),
        "conclusion_sha256": fields.get("conclusion_sha256"),
        "verdict_object_sha256": fields.get("object_sha256"),
        "closed": closed,
        "residual_marker": residual_marker,
        "tactic_exception": tactic_exception,
        "kernel_cap_line": kernel_cap,
        "outer_cap_line": outer_cap,
        "kernel_rc": kernel_rc,
        "admission_class": admission,
    }


def run_one(item, log_dir):
    op = item["operator"]
    idx = item["index"]
    short = ABBREV[op]
    workdir = (REPO / ".bench/xcii534" / f"sealed_{short}_{idx:03d}").resolve()
    workdir.mkdir(parents=True, exist_ok=True)
    log_path = log_dir / f"kernel_{short}_{idx:03d}.log"

    if not item["emitted"]:
        return {
            "kernel_status": "not-emitted",
            "note": "generator refused the generated-query emission; no answer to check",
        }, 0.0, False

    command = [
        "tools/cap.sh", "--timeout", TIMEOUT, CAP, "--",
        "tools/sealed_capture.sh",
        "--task", TASK, "--arch", ARCH,
        "--statement", item["query"],
        "--library-dir", LIBRARY,
        "--object", item["object"],
        "--answer", item["answer"],
        "--exec-ctor", "X86_MK_CORE_EXEC_RULE",
        "--cap", CAP, "--timeout", TIMEOUT,
        "--workdir", str(workdir),
    ]
    started = time.time()
    proc = subprocess.run(command, cwd=str(REPO), capture_output=True, text=True)
    elapsed = time.time() - started
    combined = proc.stdout + proc.stderr
    log_path.write_text(combined)

    parsed = parse_output(combined)
    parsed["sealed_rc"] = proc.returncode
    parsed["elapsed_s"] = round(elapsed, 1)
    parsed["log"] = rel(log_path)
    parsed["workdir"] = rel(workdir)

    if parsed["verdict_line"]:
        parsed["kernel_status"] = parsed["status"] or "verdict-no-status"
    elif "cap.sh: TIMEOUT" in combined or proc.returncode == 124:
        parsed["kernel_status"] = "capped"
    elif parsed["tactic_exception"]:
        parsed["kernel_status"] = "tactic-failed"
    else:
        parsed["kernel_status"] = "no-verdict"

    infra = (
        parsed["kernel_status"] in {"capped", "no-verdict"}
        or proc.returncode in {124, 127}
        or "COMPILE FAILED" in combined
        or "LINK FAILED" in combined
    )
    return parsed, elapsed, infra


def write_manifest(path, generator_manifest, generator_data, plan, rows, stop):
    freeze_path = Path(REPO) / FREEZE_FILE
    freeze_doc = json.loads(freeze_path.read_text()) if freeze_path.is_file() else {}
    # The identity binds every row to the exact experiment that produced it.
    experiment_id = freeze_doc.get("experiment_id")
    by_key = {(r["operator"], r["index"]): r for r in rows}
    entries = []
    counts = {op: {"total": 0, "checked": 0, "refused": 0, "crashed": 0, "not_run": 0}
              for op in OPERATORS}
    for item in plan:
        op, idx = item["operator"], item["index"]
        row = by_key.get((op, idx), {})
        status = row.get("kernel_status", "not-run")
        log_rel = row.get("log")
        transcript_sha = (sha256_file(REPO / log_rel)
                          if log_rel and (REPO / log_rel).is_file() else None)
        entry = {
            "operator": op,
            "index": idx,
            "experiment_id": experiment_id,
            "seed": item["seed"],
            "object_path": item["object"],
            "object_sha256": item["object_sha256"],
            "object_bytes": item["object_bytes"],
            "query_path": item["query"],
            "query_sha256": item["query_sha256"],
            "query_equals_frozen": item["query_equals_frozen"],
            "answer_path": item["answer"],
            "answer_sha256": item["answer_sha256"],
            "answer_bytes": item["answer_bytes"],
            "kernel_status": status,
            "closed": row.get("closed"),
            "hyp": row.get("hyp"),
            "frees": row.get("frees"),
            "axiom_mask": row.get("axiom_mask"),
            "conclusion_sha256": row.get("conclusion_sha256"),
            "verdict_object_sha256": row.get("verdict_object_sha256"),
            "verdict_line": row.get("verdict_line"),
            "admission_class": row.get("admission_class"),
            "sealed_rc": row.get("sealed_rc"),
            "kernel_rc": row.get("kernel_rc"),
            "kernel_cap_line": row.get("kernel_cap_line"),
            "outer_cap_line": row.get("outer_cap_line"),
            "elapsed_s": row.get("elapsed_s"),
            "log": row.get("log"),
            "transcript_sha256": transcript_sha,
            "workdir": row.get("workdir"),
        }
        if status == "not-run":
            entry["note"] = stop
        if status == "checked":
            counts[op]["checked"] += 1
        elif status == "not-run":
            counts[op]["not_run"] += 1
        elif status == "tactic-failed" or entry.get("verdict_line"):
            counts[op]["refused"] += 1
        else:
            counts[op]["crashed"] += 1
        counts[op]["total"] += 1
        entries.append(entry)

    manifest = {
        "manifest": rel(path),
        "deliverable": "T11.92.12",
        "experiment": generator_data.get("experiment"),
        "experiment_id": experiment_id,
        "source_generator_manifest": rel(generator_manifest),
        "source_generator_manifest_sha256": sha256_file(generator_manifest),
        "seeds": generator_data.get("seeds"),
        "seeds_note": "held-out seed 5334; 5332 is now a development seed",
        "dedupe": generator_data.get("dedupe"),
        "baseline_original": generator_data.get("baseline_original"),
        "operators_order": OPERATORS,
        "counts": counts,
        "stop": stop,
        "variants": entries,
    }
    if freeze_doc:
        manifest["freeze_file"] = FREEZE_FILE
        manifest["freeze"] = freeze_doc
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_text(json.dumps(manifest, indent=2) + "\n")
    return manifest


def main(argv=None):
    parser = argparse.ArgumentParser()
    parser.add_argument("--generator-manifest",
                        default="research/experiments/xcii534/generator-manifest.json")
    parser.add_argument("--results", default=".bench/xcii534/results.jsonl")
    parser.add_argument("--write-manifest",
                        default="research/experiments/xcii534/variant-manifest.json")
    parser.add_argument("--deadline-epoch", type=float, required=True)
    parser.add_argument("--max", type=int, default=50)
    parser.add_argument("--reserve", type=float, default=240.0)
    parser.add_argument("--order", choices=("round-robin", "operator-prefix"),
                        default="round-robin")
    parser.add_argument("--min-available-gib", type=float, default=30.0)
    parser.add_argument("--timebox", default="")
    parser.add_argument("--freeze-file", default=FREEZE_FILE)
    args = parser.parse_args(argv)

    # Refuse to start unless the pre-run freeze exists and still matches.  This
    # runs before any variant, so a missing or stale freeze never runs a proof.
    freeze_path = REPO / args.freeze_file
    try:
        frozen = freeze_run.check_freeze(freeze_path)
    except freeze_run.FreezeError as exc:
        print(f"sweep: REFUSING TO START: {exc}", file=sys.stderr)
        return 2
    print(f"sweep: freeze ok emitter={frozen['emitter_sha256'][:12]}… "
          f"pass_close={frozen['pass_close_sha256'][:12]}… "
          f"rev={frozen['git_revision'][:12]}", flush=True)

    generator_manifest = REPO / args.generator_manifest
    generator_data, plan = load_plan(generator_manifest)
    ordered = round_robin(plan) if args.order == "round-robin" else operator_prefix(plan)

    results_path = REPO / args.results
    results_path.parent.mkdir(parents=True, exist_ok=True)
    done = set()
    rows = []
    if results_path.is_file():
        for line in results_path.read_text().splitlines():
            if line.strip():
                row = json.loads(line)
                if row.get("kernel_status") == "no-verdict" and row.get("tactic_exception"):
                    row["kernel_status"] = "tactic-failed"
                done.add((row["operator"], row["index"]))
                rows.append(row)

    log_dir = REPO / ".bench/xcii534/logs"
    log_dir.mkdir(parents=True, exist_ok=True)

    print(f"sweep: {len(ordered)} variants, {len(done)} already recorded, "
          f"deadline in {args.deadline_epoch - time.time():.0f}s", flush=True)

    manifest_path = REPO / args.write_manifest
    consecutive_infra = 0
    stop = f"wall-clock deadline reached ({args.timebox})"
    for item in ordered:
        if len([r for r in rows if r.get("kernel_status") not in {"not-run"}]) >= args.max:
            stop = f"--max {args.max} reached"
            break
        if (item["operator"], item["index"]) in done:
            continue
        remaining = args.deadline_epoch - time.time()
        if remaining < args.reserve:
            stop = (f"wall-clock deadline reached at {item['operator']} "
                    f"index {item['index']:03d} ({args.timebox}); "
                    f"{remaining:.0f}s remained, below the {args.reserve:.0f}s reserve")
            break
        avail = available_gib()
        if avail is not None and avail < args.min_available_gib:
            stop = (f"available memory {avail:.1f} GiB below "
                    f"{args.min_available_gib:.0f} GiB at {item['operator']} "
                    f"index {item['index']:03d} ({args.timebox})")
            break

        parsed, elapsed, infra = run_one(item, log_dir)
        row = {
            "operator": item["operator"],
            "index": item["index"],
            "seed": item["seed"],
            **parsed,
        }
        with results_path.open("a") as handle:
            handle.write(json.dumps(row) + "\n")
        rows.append(row)
        done.add((item["operator"], item["index"]))

        # Keep the deliverable manifest current after every row, so an
        # interrupted run still leaves each completed verdict in place.
        write_manifest(manifest_path, generator_manifest, generator_data, plan, rows,
                       f"in progress ({args.timebox})")

        status = row.get("kernel_status")
        print(f"[{len(rows):3d}/{len(ordered)}] {item['operator']:24s} "
              f"{item['index']:03d} {status:12s} hyp={row.get('hyp')} "
              f"frees={row.get('frees')} mask={row.get('axiom_mask')} "
              f"adm={row.get('admission_class')} {elapsed:.1f}s", flush=True)

        if infra:
            consecutive_infra += 1
            if consecutive_infra >= 3:
                stop = (f"3 consecutive infrastructure failures; last was "
                        f"{item['operator']} index {item['index']:03d}")
                break
        else:
            consecutive_infra = 0

    # If every planned variant was attempted, the run completed within the
    # window; do not report the initial deadline-default as the stopping point.
    attempted = {(r["operator"], r["index"]) for r in rows
                 if r.get("kernel_status") != "not-run"}
    if all((item["operator"], item["index"]) in attempted for item in plan):
        stop = f"completed all {len(plan)} variants within the {args.timebox} window"

    manifest = write_manifest(manifest_path, generator_manifest,
                              generator_data, plan, rows, stop)
    print("counts:", json.dumps(manifest["counts"]), flush=True)
    print("stop:", stop, flush=True)
    print("manifest:", args.write_manifest, flush=True)

    # Re-check the freeze after the last variant: the whole sweep must be bound
    # to one emitter and one source revision.  A change means the run is void.
    try:
        freeze_run.check_freeze(freeze_path)
    except freeze_run.FreezeError as exc:
        print(f"sweep: FREEZE CHANGED DURING RUN: {exc}", file=sys.stderr)
        print(f"manifest still written: {args.write_manifest}", file=sys.stderr)
        return 3
    print("freeze: unchanged after run", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
