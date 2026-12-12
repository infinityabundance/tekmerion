#!/usr/bin/env python3
"""Dependency-closure audit and certificate-substitution control (T11.86.4.4/.5).

Two modes, both derived from committed evidence; neither edits an input.

``--audit``
    For every row of the authoritative accepted-evidence table
    (``research/axis-a/evidence-dimensions.csv``) join the row's recorded
    components from ``research/axis-a/evidence-keys.csv`` and emit one line per
    (task, component) to ``research/axis-a/dependency-closure.csv``:

        task,component,state,present,sha256,reason

    ``state`` is ``closed`` when the component is a recorded 64-hex digest and
    ``gap`` when the row records ``unknown``, ``unavailable`` or nothing.  A gap
    is never filled from a sibling row or from a different table: the component
    stays a named gap with the reason the table itself records.  The mode prints

        dependency_closed N/256
        gaps G

    where ``N`` counts rows whose every component is closed and ``G`` counts
    (task, component) gap cells.  It refuses (non-zero exit, nothing written) on
    an internal inconsistency: a malformed digest, a task-set mismatch, an
    admission conjunction whose recorded conjuncts are not all ``yes``, an
    admitted row with no certificate *and no recorded reason for the gap*, a
    dependency digest that is not the canonical foundational closure, or a
    recorded ``K_proof``/``K_construction``/``K_observation`` that does not
    recompute from the row's own recorded components.

``--substitution-control TASK``
    Take a named row that is ``currently_admissible=yes`` and has a validated
    ``bound-observation/v1`` record, write a structurally self-consistent copy
    of that evidence under ``/tmp`` with a substituted certificate digest (and
    every hash that is mechanically recomputable from the record updated), then
    run it through the project's **existing** admission path
    (``tools/evidence_dimensions.py --admit-observation``).  The outcome is
    printed as ``substitution_control accepted=true|false``; a refusal is quoted
    verbatim.  The tampered copy is never written into ``research/axis-a``.

The tool reuses ``tools/evidence_dimensions.py`` for the admission logic and the
key recomputations.  It does not reimplement admission.
"""

from __future__ import annotations

import argparse
import copy
import csv
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TOOLS = os.path.join(ROOT, "tools")
DIMENSIONS = os.path.join(ROOT, "research", "axis-a", "evidence-dimensions.csv")
EVIDENCE_KEYS = os.path.join(ROOT, "research", "axis-a", "evidence-keys.csv")
OUT = os.path.join(ROOT, "research", "axis-a", "dependency-closure.csv")
OBSERVATIONS = os.path.join(ROOT, "research", "axis-a", "observations")
ADMISSION_TOOL = os.path.join(TOOLS, "evidence_dimensions.py")
SUBSTITUTION_ROOT = "/tmp/tekmerion-substitution-control"
ACCEPTED_ROWS = 256

HEX64 = re.compile(r"^[0-9a-fA-F]{64}$")
GAP_MARKERS = frozenset({"unknown", "unavailable", ""})

# (component name in the closure, evidence-keys.csv column or None for the key)
COMPONENTS = (
    ("task", None),
    ("artifact", "artifact"),
    ("statement", "statement"),
    ("certificate", "certificate"),
    ("semantics", "semantics"),
    ("dependencies", "dependencies"),
    ("target_manifest", "target_manifest"),
    ("kernel", "kernel"),
    ("engine", "engine"),
    ("configuration", "configuration"),
    ("ledger", "ledger"),
    ("observation", "observation_sha256"),
    ("transcript", "transcript_sha256"),
    ("verdict", "verdict"),
    ("proof_key", "proof_key"),
    ("construction_key", "construction_key"),
    ("observation_key", "observation_key"),
)

CSV_COLUMNS = ("task", "component", "state", "present", "sha256", "reason")


def read_csv(path: str) -> list[dict[str, str]]:
    with open(path, "r", encoding="utf-8", newline="") as handle:
        return list(csv.DictReader(handle))


def _load_admission_module():
    """The project's admission implementation, imported, never copied."""
    if TOOLS not in sys.path:
        sys.path.insert(0, TOOLS)
    import evidence_dimensions

    return evidence_dimensions


def _reason_map(key_row: dict[str, str]) -> dict[str, str]:
    """Per-component reasons the table already records.

    ``evidence_key_reason`` / ``construction_key_reason`` /
    ``observation_key_reason`` encode why a component or key is ``unknown`` as
    ``unavailable-components:name=reason,...``.  Parse them without inventing a
    reason; a component absent from them is handled by ``_gap_reason``.
    """
    reasons: dict[str, str] = {}
    for column in (
        "evidence_key_reason",
        "construction_key_reason",
        "observation_key_reason",
    ):
        body = (key_row.get(column) or "").strip()
        for prefix in ("unavailable-components:", "unavailable-inputs:"):
            if body.startswith(prefix):
                body = body[len(prefix):]
                break
        for part in body.split(","):
            if "=" not in part:
                continue
            name, value = part.split("=", 1)
            name = name.strip()
            value = value.strip()
            if name and value and name not in reasons:
                reasons[name] = value
    return reasons


def _gap_reason(
    component: str,
    marker: str,
    key_row: dict[str, str],
    dim_row: dict[str, str],
    reasons: dict[str, str],
) -> str:
    if component == "certificate":
        return (
            reasons.get("certificate")
            or (dim_row.get("currently_reproducible_reason") or "").strip()
            or f"recorded-{marker or 'empty'}"
        )
    if component == "transcript":
        # The transcript is absent for the same reason the bound observation is:
        # no capture was folded for this row.  Use that recorded reason when the
        # table states it, otherwise name the marker.
        if reasons.get("kernel") == "not-recorded-at-adjudication":
            return "not-recorded-at-adjudication"
        return f"recorded-{marker or 'empty'}"
    if component in ("proof_key", "construction_key", "observation_key"):
        column = {
            "proof_key": "evidence_key_reason",
            "construction_key": "construction_key_reason",
            "observation_key": "observation_key_reason",
        }[component]
        text = (key_row.get(column) or "").strip()
        return text or f"recorded-{marker or 'empty'}"
    if component in reasons:
        return reasons[component]
    return f"recorded-{marker or 'empty'}"


def _row_consistency(
    task: str,
    dim_row: dict[str, str],
    key_row: dict[str, str],
    reasons: dict[str, str],
    module,
    canonical_dependency: str,
) -> list[str]:
    """Internal contradictions between a row's own recorded cells."""
    problems: list[str] = []
    admissible = (dim_row.get("currently_admissible") or "").strip()
    if admissible not in ("yes", "no", "unknown"):
        problems.append(f"{task}:currently_admissible-invalid:{admissible!r}")

    if admissible == "yes":
        for name in ("valid_proof", "dependency_closed", "artifact_bound", "statement_bound"):
            value = (dim_row.get(name) or "").strip()
            if value != "yes":
                problems.append(
                    f"{task}:currently_admissible=yes-but-{name}={value!r}"
                )
        revoked = (dim_row.get("revoked") or "").strip()
        if revoked != "no":
            problems.append(f"{task}:currently_admissible=yes-but-revoked={revoked!r}")
        historical = (dim_row.get("historically_accepted") or "").strip()
        if historical != "yes":
            problems.append(
                f"{task}:currently_admissible=yes-but-historically_accepted={historical!r}"
            )

    certificate = (key_row.get("certificate") or "").strip()
    reproducible = (dim_row.get("currently_reproducible") or "").strip()
    if reproducible == "yes" and not HEX64.match(certificate):
        problems.append(
            f"{task}:currently_reproducible=yes-but-certificate={certificate or 'empty'!r}"
        )
    if admissible == "yes" and not HEX64.match(certificate):
        # T11.86.4.5 allows an explicit per-row gap.  An admitted row whose
        # certificate is absent is therefore a named gap only when the table
        # records why; an unexplained absence is the inconsistency the brief
        # names.
        recorded = reasons.get("certificate") or (
            dim_row.get("currently_reproducible_reason") or ""
        ).strip()
        if not recorded:
            problems.append(
                f"{task}:currently_admissible=yes-with-no-certificate-and-no-recorded-reason"
            )

    dependency_closed = (dim_row.get("dependency_closed") or "").strip()
    dependency_digest = (key_row.get("dependencies") or "").strip().lower()
    if dependency_closed == "yes" and dependency_digest != canonical_dependency:
        problems.append(
            f"{task}:dependency_closed=yes-but-dependencies-digest="
            f"{dependency_digest}:canonical={canonical_dependency}"
        )

    def cell(name: str):
        value = (key_row.get(name) or "").strip().lower()
        return value if HEX64.match(value) else None

    proof_components = {name: cell(name) for name in module.PROOF_KEY_COMPONENTS}
    if all(proof_components.values()):
        proof_key, _reason = module.compute_evidence_key(proof_components)
        recorded = (key_row.get("proof_key") or "").strip().lower()
        if proof_key != recorded:
            problems.append(
                f"{task}:proof_key-mismatch:recorded={recorded}:recomputed={proof_key}"
            )

    construction_inputs = {
        "engine": cell("engine"),
        "configuration": cell("configuration"),
    }
    if all(construction_inputs.values()):
        construction_key, _reason = module.compute_construction_key(
            construction_inputs
        )
        recorded = (key_row.get("construction_key") or "").strip().lower()
        if construction_key != recorded:
            problems.append(
                f"{task}:construction_key-mismatch:recorded={recorded}:"
                f"recomputed={construction_key}"
            )

    observation_inputs = {
        "proof_key": cell("proof_key"),
        "construction_key": cell("construction_key"),
        "observation_sha256": cell("observation_sha256"),
        "transcript_sha256": cell("transcript_sha256"),
        "verdict": cell("verdict"),
    }
    if all(observation_inputs.values()):
        observation_key, _reason = module.compute_observation_key(
            observation_inputs
        )
        recorded = (key_row.get("observation_key") or "").strip().lower()
        if observation_key != recorded:
            problems.append(
                f"{task}:observation_key-mismatch:recorded={recorded}:"
                f"recomputed={observation_key}"
            )
    return problems


def audit_rows(
    dim_rows: list[dict[str, str]], key_rows: list[dict[str, str]]
) -> tuple[list[dict[str, str]], dict[str, int], list[str]]:
    """Compute the per-row closure and its internal-consistency problems."""
    problems: list[str] = []
    dim_tasks = [(row.get("task") or "").strip() for row in dim_rows]
    key_tasks = [(row.get("task") or "").strip() for row in key_rows]
    if any(not task for task in dim_tasks):
        problems.append("authoritative-table:empty-task")
    if any(not task for task in key_tasks):
        problems.append("evidence-keys:empty-task")
    if len(set(dim_tasks)) != len(dim_tasks):
        duplicates = sorted({task for task in dim_tasks if dim_tasks.count(task) > 1})
        problems.append("authoritative-table:duplicate-tasks:" + ",".join(duplicates))
    if len(set(key_tasks)) != len(key_tasks):
        duplicates = sorted({task for task in key_tasks if key_tasks.count(task) > 1})
        problems.append("evidence-keys:duplicate-tasks:" + ",".join(duplicates))
    if set(dim_tasks) != set(key_tasks):
        problems.append(
            "task-set-mismatch:missing-keys="
            + ",".join(sorted(set(dim_tasks) - set(key_tasks)))
            + ":missing-dimensions="
            + ",".join(sorted(set(key_tasks) - set(dim_tasks)))
        )

    key_by_task = {task: row for task, row in zip(key_tasks, key_rows)}
    module = _load_admission_module()
    canonical_dependency = module._dependency_closure_digest(
        module.FOUNDATIONAL_MASK, 0, 0
    )

    records: list[dict[str, str]] = []
    fully_closed = 0
    gap_rows = 0
    gaps = 0
    for dim_row in dim_rows:
        task = (dim_row.get("task") or "").strip()
        key_row = key_by_task.get(task)
        if key_row is None:
            continue
        reasons = _reason_map(key_row)
        row_gaps = 0
        for component, column in COMPONENTS:
            if column is None:
                records.append(
                    {
                        "task": task,
                        "component": component,
                        "state": "closed",
                        "present": "1",
                        "sha256": "",
                        "reason": "row-identity",
                    }
                )
                continue
            raw = (key_row.get(column) or "").strip()
            if HEX64.match(raw):
                records.append(
                    {
                        "task": task,
                        "component": component,
                        "state": "closed",
                        "present": "1",
                        "sha256": raw.lower(),
                        "reason": "",
                    }
                )
                continue
            if raw.lower() in GAP_MARKERS:
                records.append(
                    {
                        "task": task,
                        "component": component,
                        "state": "gap",
                        "present": "0",
                        "sha256": "",
                        "reason": _gap_reason(
                            component, raw, key_row, dim_row, reasons
                        ),
                    }
                )
                row_gaps += 1
                continue
            problems.append(
                f"{task}:{component}:digest-neither-64-hex-nor-"
                f"unknown-unavailable:{raw!r}"
            )

        if row_gaps:
            gap_rows += 1
            gaps += row_gaps
        else:
            fully_closed += 1

        problems.extend(
            _row_consistency(
                task, dim_row, key_row, reasons, module, canonical_dependency
            )
        )

    stats = {
        "rows": len(dim_rows),
        "components": len(COMPONENTS),
        "fully_closed": fully_closed,
        "gap_rows": gap_rows,
        "gaps": gaps,
        "csv_rows": len(records),
    }
    return records, stats, problems


def _write_csv(path: str, records: list[dict[str, str]]) -> None:
    directory = os.path.dirname(os.path.abspath(path))
    os.makedirs(directory, exist_ok=True)
    descriptor, temporary = tempfile.mkstemp(
        prefix=".dependency-closure-", dir=directory, text=True
    )
    try:
        with os.fdopen(descriptor, "w", encoding="utf-8", newline="") as handle:
            writer = csv.DictWriter(
                handle, fieldnames=CSV_COLUMNS, lineterminator="\n"
            )
            writer.writeheader()
            for record in records:
                writer.writerow(record)
        os.replace(temporary, path)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)


def _rel(path: str) -> str:
    try:
        return os.path.relpath(path, ROOT)
    except ValueError:  # pragma: no cover - different drive on Windows
        return path


def run_audit(dimensions: str, keys: str, out: str) -> int:
    dim_rows = read_csv(dimensions)
    key_rows = read_csv(keys)
    records, stats, problems = audit_rows(dim_rows, key_rows)
    if len(dim_rows) != ACCEPTED_ROWS:
        problems.append(
            f"authoritative-table:rows={len(dim_rows)}:expected={ACCEPTED_ROWS}"
        )
    if problems:
        print(f"refusing: {len(problems)} internal inconsistencies")
        for problem in problems:
            print(f"  refuse {problem}")
        return 2
    _write_csv(out, records)
    print(f"wrote {_rel(out)}")
    print(f"rows {stats['rows']}")
    print(f"components {stats['components']}")
    print(f"dependency_closed {stats['fully_closed']}/{stats['rows']}")
    print(f"gaps {stats['gaps']}")
    print(f"gap_rows {stats['gap_rows']}")
    return 0


def _safe_name(task: str) -> str:
    return re.sub(r"[^A-Za-z0-9_.-]+", "_", task)


def substitution_control(task: str, dimensions: str, keys: str) -> int:
    dim_rows = read_csv(dimensions)
    key_rows = read_csv(keys)
    dim_row = next(
        (row for row in dim_rows if (row.get("task") or "").strip() == task), None
    )
    if dim_row is None:
        print(f"refusing: {task} is not a row in {_rel(dimensions)}")
        return 2
    if (dim_row.get("currently_admissible") or "").strip() != "yes":
        print(f"refusing: {task} is not currently_admissible=yes")
        return 2
    key_row = next(
        (row for row in key_rows if (row.get("task") or "").strip() == task), None
    )
    if key_row is None:
        print(f"refusing: {task} has no evidence-keys row")
        return 2

    observation_path = os.path.join(
        OBSERVATIONS, task.replace(".", "__"), "observation.json"
    )
    if not os.path.isfile(observation_path):
        print(
            f"refusing: {task} has no validated bound observation at "
            f"{_rel(observation_path)}"
        )
        return 2
    try:
        with open(observation_path, "r", encoding="utf-8") as handle:
            record = json.load(handle)
    except (OSError, json.JSONDecodeError) as exc:
        print(f"refusing: cannot read {_rel(observation_path)}: {exc}")
        return 2

    module = _load_admission_module()
    if getattr(module, "current_evidence", None) is None:
        print("refusing: the project admission resolver is unavailable")
        return 2
    baseline_problems, _recomputed = module.recompute_bound_observation(record)
    if baseline_problems:
        print(
            "refusing: baseline record is not admitted: "
            + "; ".join(baseline_problems[:3])
        )
        return 2

    os.makedirs(SUBSTITUTION_ROOT, exist_ok=True)
    # A per-invocation directory under /tmp keeps concurrent controls from
    # deleting each other's tampered copy.  The content stays deterministic.
    target = tempfile.mkdtemp(
        prefix=_safe_name(task) + "-", dir=SUBSTITUTION_ROOT
    )
    new_bytes = (
        "tekmerion-substitution-control/v1\n" + task + "\n"
    ).encode("utf-8")
    new_sha = hashlib.sha256(new_bytes).hexdigest()
    answer_path = os.path.join(target, "answer.fed")
    emitted_path = os.path.join(target, "emitted.answer")
    with open(answer_path, "wb") as handle:
        handle.write(new_bytes)
    with open(emitted_path, "wb") as handle:
        handle.write(new_bytes)

    original_certificate = (
        (record.get("certificate") or {}).get("sha256") or ""
    ).strip().lower()
    tampered = copy.deepcopy(record)
    certificate = tampered.setdefault("certificate", {})
    certificate["path"] = answer_path
    certificate["sha256"] = new_sha
    certificate["bytes"] = len(new_bytes)
    certificate["present"] = True
    emitted = certificate.setdefault("emitted", {})
    emitted["path"] = emitted_path
    emitted["sha256"] = new_sha
    emitted["bytes"] = len(new_bytes)
    emitted["present"] = True
    observation = tampered.setdefault("observation", {})
    observation["answer_sha256"] = new_sha
    observation["sha256"] = module.current_evidence.observation_identity(observation)
    adjudication = tampered.setdefault("adjudication", {})
    # Mechanically update the field, but the capture event bytes are deliberately
    # left untouched: the event still authenticates the original certificate.
    adjudication["answer_sha256"] = new_sha
    _problems, recomputed = module.recompute_bound_observation(
        tampered, check_recorded_keys=False
    )
    tampered["keys"] = {
        "K_proof": recomputed.get("K_proof"),
        "K_construction": recomputed.get("K_construction"),
        "K_observation": recomputed.get("K_observation"),
    }
    tampered_path = os.path.join(target, "observation.json")
    with open(tampered_path, "w", encoding="utf-8") as handle:
        json.dump(tampered, handle, indent=1, sort_keys=True)
        handle.write("\n")

    command = [
        sys.executable,
        ADMISSION_TOOL,
        "--admit-observation",
        tampered_path,
    ]
    process = subprocess.run(
        command, cwd=ROOT, capture_output=True, text=True, check=False
    )
    admitted = "admitted 1" in process.stdout
    refused = "refused 1" in process.stdout
    if not admitted and not refused:
        print("refusing: the admission path returned no verdict")
        print(process.stdout, end="")
        if process.stderr:
            print(process.stderr, file=sys.stderr, end="")
        return 2
    if process.returncode == 2 and "unreadable" in process.stdout:
        print("refusing: the admission path could not read the tampered copy")
        print(process.stdout, end="")
        if process.stderr:
            print(process.stderr, file=sys.stderr, end="")
        return 2
    accepted = bool(admitted and not refused and process.returncode == 0)
    refusal_lines = [
        line
        for line in process.stdout.splitlines()
        if line.startswith("  refuse ")
    ]
    result = {
        "schema": "tekmerion.dependency-closure-substitution/1",
        "task": task,
        "original_certificate_sha256": original_certificate,
        "substituted_certificate_sha256": new_sha,
        "tampered_copy": tampered_path,
        "admission_command": command,
        "admission_exit": process.returncode,
        "accepted": accepted,
        "refusal": refusal_lines,
        "stdout": process.stdout,
        "stderr": process.stderr,
    }
    with open(os.path.join(target, "result.json"), "w", encoding="utf-8") as handle:
        json.dump(result, handle, indent=1, sort_keys=True)
        handle.write("\n")

    print(f"substitution_control task={task}")
    print("baseline admitted 1")
    print(f"tampered_copy {tampered_path}")
    print(f"original_certificate_sha256 {original_certificate}")
    print(f"substituted_certificate_sha256 {new_sha}")
    print(f"admission_exit {process.returncode}")
    print(f"substitution_control accepted={'true' if accepted else 'false'}")
    if accepted:
        print(
            "missing_binding: the existing admission path accepted a substituted "
            "certificate; the adjudication event's certificate binding was not "
            "enforced."
        )
    else:
        print("refusal:")
        for line in refusal_lines:
            print(line)
    return 0


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description=(
            "Audit the per-row dependency closure of the accepted evidence "
            "table and exercise the certificate-substitution binding."
        )
    )
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument(
        "--audit",
        action="store_true",
        help="write research/axis-a/dependency-closure.csv and print the counts",
    )
    mode.add_argument(
        "--substitution-control",
        metavar="TASK",
        help="substitute the certificate of an admitted row through the "
        "existing admission path",
    )
    parser.add_argument(
        "--dimensions",
        default=DIMENSIONS,
        help="authoritative evidence-dimensions.csv (default: committed table)",
    )
    parser.add_argument(
        "--keys",
        default=EVIDENCE_KEYS,
        help="evidence-keys.csv (default: committed table)",
    )
    parser.add_argument(
        "--out",
        default=OUT,
        help="closure CSV path for --audit (default: committed deliverable)",
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(sys.argv[1:] if argv is None else argv)
    if args.audit:
        return run_audit(args.dimensions, args.keys, args.out)
    return substitution_control(
        args.substitution_control, args.dimensions, args.keys
    )


if __name__ == "__main__":
    raise SystemExit(main())
