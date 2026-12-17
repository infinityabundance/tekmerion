#!/usr/bin/env python3
"""Evidence-record completeness audit and certificate-substitution control.

T11.86.4.4/.5, renamed by T11.91.8.  Two modes, both derived from committed
evidence; neither edits an input.

``--audit``
    For every row of the authoritative accepted-evidence table
    (``research/axis-a/evidence-dimensions.csv``) join the row's recorded
    components from ``research/axis-a/evidence-keys.csv`` and emit one line per
    (task, component) to ``research/axis-a/evidence-record-completeness.csv``:

        task,component,state,present,sha256,reason,classification,\
        recovery_source,action

    ``state`` is ``closed`` when the component is a recorded 64-hex digest and
    ``gap`` when the row records ``unknown``, ``unavailable`` or nothing.  A gap
    is never filled from a sibling row or from a different table: the component
    stays a named gap with the reason the table itself records.  The mode prints

        evidence_record_complete N/279
        gaps G
        gap_rows R
        class recoverable-from-stored-bytes A
        class permanently-unrecorded B
        class policy-superseded C

    **What the metric establishes.**  It checks the recorded component presence
    and the internal consistency of each row's own recorded cells.

    **What it does not establish.**  It does not replay every theorem, verify
    every referenced artifact, or establish logical dependency closure.  A
    ``closed`` component is a recorded digest, not a re-executed proof.

    Every gap cell is classified from stored bytes only:

    * ``recoverable-from-stored-bytes`` -- a stored file would supply it; the
      file is named in ``recovery_source``.
    * ``permanently-unrecorded`` -- the historical capture never recorded it and
      no stored bytes can supply it.
    * ``policy-superseded`` -- the certificate was superseded by a current-artifact
      observation (the current-emission census row plus the stored emission).

    It refuses (non-zero exit, nothing written) on an internal inconsistency: a
    malformed digest, a task-set mismatch, an admission conjunction whose
    recorded conjuncts are not all ``yes``, an admitted row with no certificate
    *and no recorded reason for the gap*, a dependency digest that is not the
    canonical foundational closure, or a recorded
    ``K_proof``/``K_construction``/``K_observation`` that does not recompute from
    the row's own recorded components.

``--substitution-control TASK``
    Required negative control.  Take a named row that is ``currently_admissible=yes``
    and has a validated ``bound-observation/v1`` record, write a structurally
    self-consistent copy of that evidence under ``/tmp`` with a substituted
    certificate digest (and every hash that is mechanically recomputable from the
    record updated), then run it through the project's **existing** admission
    path (``tools/evidence_dimensions.py --admit-observation``).  The outcome is
    printed as ``substitution_control accepted=true|false``; a refusal is quoted
    verbatim.  The control *passes only when admission refuses*: acceptance exits
    non-zero and names the binding that failed to bite.  The refused reason must
    be the adjudication-event mismatch, not a record-local checksum.  The
    tampered copy is never written into ``research/axis-a``.

``--self-test``
    Re-run the audit twice in memory and check that the metric name, the
    summary counts, the per-cell classification and byte-for-byte determinism
    all reconcile.  Writes nothing.  Prints ``self_test ok`` on success.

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
OUT = os.path.join(ROOT, "research", "axis-a", "evidence-record-completeness.csv")
OUT_MD = os.path.join(ROOT, "research", "axis-a", "evidence-record-completeness.md")
OUT_JSON = os.path.join(ROOT, "research", "axis-a", "evidence-record-completeness.json")
LEGACY_CSV = os.path.join(ROOT, "research", "axis-a", "dependency-closure.csv")
LEGACY_MD = os.path.join(ROOT, "research", "axis-a", "dependency-closure.md")
OBSERVATIONS = os.path.join(ROOT, "research", "axis-a", "observations")
CONSTRUCTION_RECORDS = os.path.join(ROOT, "research", "axis-a", "construction-records")
CURRENT_EMISSION = os.path.join(ROOT, "research", "axis-a", "current-emission.csv")
CAPTURE_ROOT = os.path.join(ROOT, ".bench", "x364", "capture")
ADMISSION_TOOL = os.path.join(TOOLS, "evidence_dimensions.py")
SUBSTITUTION_ROOT = "/tmp/tekmerion-substitution-control"
ACCEPTED_ROWS = 279

METRIC = "evidence-record completeness"
METRIC_SLUG = "evidence-record-completeness"

HEX64 = re.compile(r"^[0-9a-fA-F]{64}$")
GAP_MARKERS = frozenset({"unknown", "unavailable", ""})

# Gap classifications (T11.91.8).  A gap is only ever one of these three.
CLASS_RECOVERABLE = "recoverable-from-stored-bytes"
CLASS_PERMANENT = "permanently-unrecorded"
CLASS_POLICY = "policy-superseded"
CLASSES = (CLASS_RECOVERABLE, CLASS_PERMANENT, CLASS_POLICY)

# Components that a validated bound observation supplies.
BOUND_COMPONENTS = (
    "kernel",
    "engine",
    "configuration",
    "transcript",
    "proof_key",
    "construction_key",
    "observation_key",
)

BOUNDARY_ESTABLISHES = (
    (
        "that every recorded component is present as a 64-hex digest, or is a "
        "named gap with the reason the authoritative table records"
    ),
    (
        "that each row's own recorded cells are internally consistent (the "
        "admission conjunction, the canonical dependency digest, and the "
        "recomputed K_proof/K_construction/K_observation)"
    ),
)
BOUNDARY_DOES_NOT_ESTABLISH = (
    "replay of every theorem",
    "verification of every referenced artifact",
    "logical dependency closure",
)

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

CSV_COLUMNS: tuple[str, ...] = (
    "task",
    "component",
    "state",
    "present",
    "sha256",
    "reason",
    "classification",
    "recovery_source",
    "action",
)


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


def _sha256_file(path: str) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for block in iter(lambda: handle.read(1 << 16), b""):
            digest.update(block)
    return digest.hexdigest()


def _load_census(path: str = CURRENT_EMISSION) -> dict[str, dict[str, str]]:
    if not os.path.isfile(path):
        return {}
    return {(row.get("task") or "").strip(): row for row in read_csv(path)}


def _stored_sources(task: str) -> dict[str, str]:
    """Committed files that could supply a gap, keyed by role.

    Only files that actually exist are returned; a missing file is the absence
    the classification records, never an inferred replacement.
    """
    observation_dir = os.path.join(OBSERVATIONS, task.replace(".", "__"))
    sources: dict[str, str] = {}
    for role, filename in (
        ("observation_json", "observation.json"),
        ("transcript", "verdict.transcript.gz"),
        ("answer", "answer.fed"),
        ("emitted", "emitted.answer"),
        ("statement", "statement.txt"),
        ("refusal", "refusal.json"),
    ):
        path = os.path.join(observation_dir, filename)
        if os.path.isfile(path):
            sources[role] = path
    run_dir = os.path.join(observation_dir, "run")
    if os.path.isdir(run_dir):
        sources["run"] = run_dir
    capture_dir = os.path.join(CAPTURE_ROOT, task)
    if os.path.isdir(capture_dir):
        sources["capture"] = capture_dir
    return sources


def _load_observation(sources: dict[str, str]) -> dict | None:
    path = sources.get("observation_json")
    if not path:
        return None
    try:
        with open(path, "r", encoding="utf-8") as handle:
            return json.load(handle)
    except (OSError, json.JSONDecodeError):
        return None


def _classify_gap(
    task: str,
    component: str,
    census_row: dict[str, str] | None,
    sources: dict[str, str],
    observation: dict | None,
) -> tuple[str, str, str]:
    """Classify one gap from stored bytes: (class, recovery_source, action).

    ``recoverable-from-stored-bytes`` names the file that would supply the
    component.  ``policy-superseded`` applies only to a certificate whose stored
    emission is the current census emission, which supersedes the historical
    certificate.  Everything else is ``permanently-unrecorded``: no bytes exist.
    """
    if component == "certificate":
        emitted = sources.get("emitted")
        emitted_sha = (census_row or {}).get("emitted_sha256", "").strip().lower()
        audit_sha = (census_row or {}).get("audit_sha256", "").strip().lower()
        matches = ((census_row or {}).get("matches") or "").strip().lower()
        if (
            matches == "no"
            and emitted
            and HEX64.match(emitted_sha)
            and _sha256_file(emitted) == emitted_sha
        ):
            return (
                CLASS_POLICY,
                _rel(CURRENT_EMISSION) + ":" + emitted_sha,
                "accept-current-emission: current emission "
                + emitted_sha[:12]
                + " supersedes audit "
                + audit_sha[:12]
                + "; the historical certificate is not recovered",
            )
        source = sources.get("answer") or sources.get("emitted")
        if source:
            return (
                CLASS_RECOVERABLE,
                _rel(source),
                "fold-from:" + _rel(source),
            )
        return (
            CLASS_PERMANENT,
            "",
            "record-permanently-unrecorded: no stored certificate bytes",
        )

    # Bound-observation components: a complete observation record supplies them.
    if observation is not None:
        present = {
            "kernel": bool(observation.get("kernel")),
            "engine": bool(observation.get("engine")),
            "configuration": bool(observation.get("configuration")),
            "transcript": bool(observation.get("transcript")),
            "proof_key": bool((observation.get("keys") or {}).get("K_proof")),
            "construction_key": bool(
                (observation.get("keys") or {}).get("K_construction")
            ),
            "observation_key": bool(
                (observation.get("keys") or {}).get("K_observation")
            ),
        }
        if present.get(component):
            source = sources["observation_json"]
            return (
                CLASS_RECOVERABLE,
                _rel(source),
                "fold-from:" + _rel(source),
            )

    if component == "transcript" and sources.get("transcript"):
        source = sources["transcript"]
        return (CLASS_RECOVERABLE, _rel(source), "fold-from:" + _rel(source))
    if component == "kernel" and sources.get("run"):
        source = os.path.join(sources["run"], "sealed.ml")
        if os.path.isfile(source):
            return (
                CLASS_RECOVERABLE,
                _rel(source),
                "recompute-kernel-from-run:" + _rel(source),
            )
    if component == "engine" and sources.get("capture"):
        source = os.path.join(sources["capture"], "sealed.exe")
        if os.path.isfile(source):
            return (
                CLASS_RECOVERABLE,
                _rel(source),
                "recompute-engine-from-capture:" + _rel(source),
            )
    if component == "configuration":
        source = os.path.join(
            CONSTRUCTION_RECORDS, task + ".construction.json"
        )
        if os.path.isfile(source):
            return (
                CLASS_RECOVERABLE,
                _rel(source),
                "fold-from-construction-record:" + _rel(source),
            )

    notes = {
        "transcript": "re-capture: no verdict.transcript.gz (capture refused)",
        "kernel": "re-capture: no run/ or observation.json (capture refused)",
        "engine": "re-capture: no observation.json or per-task capture directory",
        "configuration": (
            "re-capture: the historical row records no construction configuration"
        ),
        "proof_key": "re-capture: the K_proof inputs are unrecorded",
        "construction_key": "re-capture: the K_construction inputs are unrecorded",
        "observation_key": "re-capture: the K_observation inputs are unrecorded",
    }
    return (CLASS_PERMANENT, "", notes.get(component, "re-capture"))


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
) -> tuple[list[dict[str, str]], dict, list[str]]:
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
    census = _load_census()

    records: list[dict[str, str]] = []
    fully_closed = 0
    gap_rows = 0
    gaps = 0
    class_counts = {name: 0 for name in CLASSES}
    gap_plan: list[dict[str, object]] = []
    for dim_row in dim_rows:
        task = (dim_row.get("task") or "").strip()
        key_row = key_by_task.get(task)
        if key_row is None:
            continue
        reasons = _reason_map(key_row)
        sources = _stored_sources(task)
        observation = _load_observation(sources)
        census_row = census.get(task)
        row_gaps = 0
        row_components: list[dict[str, str]] = []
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
                        "classification": "",
                        "recovery_source": "",
                        "action": "",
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
                        "classification": "",
                        "recovery_source": "",
                        "action": "",
                    }
                )
                continue
            if raw.lower() in GAP_MARKERS:
                classification, recovery_source, action = _classify_gap(
                    task, component, census_row, sources, observation
                )
                class_counts[classification] += 1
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
                        "classification": classification,
                        "recovery_source": recovery_source,
                        "action": action,
                    }
                )
                row_components.append(
                    {
                        "component": component,
                        "classification": classification,
                        "recovery_source": recovery_source,
                        "action": action,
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
            has_policy = any(
                item["classification"] == CLASS_POLICY for item in row_components
            )
            has_recoverable = any(
                item["classification"] == CLASS_RECOVERABLE
                for item in row_components
            )
            actions: list[str] = []
            if has_recoverable:
                actions.append("fold-recoverable-components")
            if has_policy:
                actions.append("accept-current-emission-certificate")
            if any(
                item["classification"] == CLASS_PERMANENT
                for item in row_components
            ):
                actions.append("re-capture-bound-observation")
            gap_plan.append(
                {
                    "task": task,
                    "components": row_components,
                    "actions": actions,
                    "schedule_batch": 1 if has_policy else 2,
                }
            )
        else:
            fully_closed += 1

        problems.extend(
            _row_consistency(
                task, dim_row, key_row, reasons, module, canonical_dependency
            )
        )

    gap_plan.sort(key=lambda item: (item["schedule_batch"], item["task"]))
    for order, item in enumerate(gap_plan, start=1):
        item["schedule_order"] = order

    stats = {
        "metric": METRIC_SLUG,
        "rows": len(dim_rows),
        "components": len(COMPONENTS),
        "fully_closed": fully_closed,
        "gap_rows": gap_rows,
        "gaps": gaps,
        "csv_rows": len(records),
        "class_counts": class_counts,
        "gap_plan": gap_plan,
    }
    return records, stats, problems


def _write_csv(path: str, records: list[dict[str, str]]) -> None:
    directory = os.path.dirname(os.path.abspath(path))
    os.makedirs(directory, exist_ok=True)
    descriptor, temporary = tempfile.mkstemp(
        prefix=".evidence-record-completeness-", dir=directory, text=True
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


def _write_json(path: str, document: dict) -> None:
    directory = os.path.dirname(os.path.abspath(path))
    os.makedirs(directory, exist_ok=True)
    descriptor, temporary = tempfile.mkstemp(
        prefix=".evidence-record-completeness-", dir=directory, text=True
    )
    try:
        with os.fdopen(descriptor, "w", encoding="utf-8", newline="") as handle:
            json.dump(document, handle, indent=1, sort_keys=True)
            handle.write("\n")
        os.replace(temporary, path)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)


def _component_gap_counts(records: list[dict[str, str]]) -> dict[str, int]:
    counts = {component: 0 for component, _column in COMPONENTS}
    for record in records:
        if record["state"] == "gap":
            counts[record["component"]] = counts.get(record["component"], 0) + 1
    return counts


def _row_class_groups(components: list[dict[str, str]]) -> dict[str, list[str]]:
    grouped: dict[str, list[str]] = {name: [] for name in CLASSES}
    for item in components:
        grouped[item["classification"]].append(item["component"])
    return {name: names for name, names in grouped.items() if names}


def _document(stats: dict, records: list[dict[str, str]]) -> dict:
    plan = stats["gap_plan"]
    batch_counts: dict[str, int] = {}
    for item in plan:
        key = str(item["schedule_batch"])
        batch_counts[key] = batch_counts.get(key, 0) + 1
    return {
        "schema": "tekmerion.evidence-record-completeness/1",
        "metric": METRIC,
        "branch": "staging",
        "boundary": {
            "establishes": list(BOUNDARY_ESTABLISHES),
            "does_not_establish": list(BOUNDARY_DOES_NOT_ESTABLISH),
        },
        "inputs": {
            "dimensions": _rel(DIMENSIONS),
            "keys": _rel(EVIDENCE_KEYS),
            "current_emission": _rel(CURRENT_EMISSION),
            "observations": _rel(OBSERVATIONS),
        },
        "summary": {
            "rows": stats["rows"],
            "components": stats["components"],
            "fully_complete_rows": stats["fully_closed"],
            "gaps": stats["gaps"],
            "gap_rows": stats["gap_rows"],
            "class_counts": stats["class_counts"],
            "gap_rows_by_schedule_batch": batch_counts,
            "gap_counts_by_component": _component_gap_counts(records),
        },
        "gap_plan": plan,
        "substitution_control": {
            "mode": "--substitution-control TASK",
            "requirement": (
                "required negative control: an admitted row with a substituted "
                "certificate must be refused by the adjudication-event binding"
            ),
            "expected_refusal": "adjudication:answer_sha256-mismatch",
            "skip_contract": (
                "skipped only when research/axis-a/observations is absent; the "
                "skip is loud"
            ),
        },
    }


def _write_md(path: str, stats: dict, records: list[dict[str, str]]) -> None:
    plan = stats["gap_plan"]
    classes = stats["class_counts"]
    component_counts = _component_gap_counts(records)
    lines: list[str] = []
    lines.append(
        "# Evidence-record completeness audit of the accepted evidence table"
        " (T11.91.8)"
    )
    lines.append("")
    lines.append(
        "- **Repository / branch:** `%s` (paths below are repository-relative), "
        "`staging` (not switched)." % os.path.basename(ROOT)
    )
    lines.append(
        "- **Tool:** `tools/dependency_closure.py` (stdlib plus the project's "
        "existing `tools/evidence_dimensions.py`; no admission logic is "
        "reimplemented)."
    )
    lines.append(
        "- **Metric:** **evidence-record completeness**"
        " (renamed from *dependency closure* by T11.91.8)."
    )
    lines.append(
        "- **Output tables:** `research/axis-a/"
        "evidence-record-completeness.csv`, `.json` and this report."
    )
    lines.append("")
    lines.append("## 1. What this metric establishes, and what it does not")
    lines.append("")
    lines.append("It checks the recorded component presence and internal consistency:")
    lines.append("")
    for item in BOUNDARY_ESTABLISHES:
        lines.append(f"- {item}.")
    lines.append("")
    lines.append("It does **not** establish:")
    lines.append("")
    for item in BOUNDARY_DOES_NOT_ESTABLISH:
        lines.append(f"- {item}.")
    lines.append("")
    lines.append(
        "A `closed` component is a recorded digest. It is not a re-executed "
        "theorem, a re-hashed artifact or a logical dependency claim."
    )
    lines.append("")
    lines.append("## 2. Inputs and component source")
    lines.append("")
    lines.append(
        "The authoritative table is `research/axis-a/evidence-dimensions.csv` "
        "(279 accepted rows). The per-row component values are the same task's "
        "row in `research/axis-a/evidence-keys.csv`. Nothing is borrowed from a "
        "sibling row or a different table."
    )
    lines.append("")
    lines.append("| completeness component | source column in `evidence-keys.csv` |")
    lines.append("|---|---|")
    for component, column in COMPONENTS:
        source = "`task` (row identity)" if column is None else f"`{column}`"
        lines.append(f"| `{component}` | {source} |")
    lines.append("")
    lines.append("## 3. Rule")
    lines.append("")
    lines.append(
        "A component is **closed** when the row records a 64-hex digest. It is a "
        "**named gap** when the row records `unknown`, `unavailable` or nothing. "
        "A gap keeps the reason the table records and is never filled from "
        "another row. Every gap is then classified from stored bytes only:"
    )
    lines.append("")
    lines.append(
        "- `recoverable-from-stored-bytes` - a stored file supplies it; the file "
        "is named in the CSV `recovery_source`."
    )
    lines.append(
        "- `permanently-unrecorded` - the historical capture never recorded it "
        "and no stored bytes can supply it."
    )
    lines.append(
        "- `policy-superseded` - the certificate was superseded by a "
        "current-artifact observation (the current-emission census row and the "
        "stored emission)."
    )
    lines.append("")
    lines.append("## 4. Result")
    lines.append("")
    lines.append("```")
    lines.append(f"evidence_record_complete {stats['fully_closed']}/{stats['rows']}")
    lines.append(f"gaps {stats['gaps']}")
    lines.append(f"gap_rows {stats['gap_rows']}")
    for name in CLASSES:
        lines.append(f"class {name} {classes[name]}")
    lines.append("```")
    lines.append("")
    lines.append(
        f"{stats['rows']} tasks x {stats['components']} components = "
        f"{stats['csv_rows']} cells: {stats['csv_rows'] - stats['gaps']} closed, "
        f"{stats['gaps']} gaps; {stats['fully_closed']} rows fully complete and "
        f"{stats['gap_rows']} rows with at least one gap."
    )
    lines.append("")
    lines.append("Per-component gap counts:")
    lines.append("")
    for component, _column in COMPONENTS:
        count = component_counts.get(component, 0)
        if count:
            lines.append(f"- `{component} {count}`")
    lines.append("")
    lines.append("## 5. Per-row gap classification and action plan")
    lines.append("")
    lines.append(
        "Every gap row is scheduled. Batch 1 resolves the certificate policy "
        "(current emission) and then re-captures; batch 2 is re-capture only. "
        "A re-capture is a new capped sealed adjudication - the stored bytes "
        "cannot supply it - and is not performed by this audit."
    )
    lines.append("")
    lines.append("| # | batch | task | gaps by class | actions |")
    lines.append("|---|---|---|---|---|")
    for item in plan:
        grouped = _row_class_groups(item["components"])
        gap_text = "; ".join(
            f"{name}: " + ", ".join(grouped[name]) for name in CLASSES if name in grouped
        )
        action_text = ", ".join(item["actions"])
        lines.append(
            f"| {item['schedule_order']} | {item['schedule_batch']} | "
            f"`{item['task']}` | {gap_text} | {action_text} |"
        )
    lines.append("")
    lines.append("## 6. Certificate-substitution control (required negative control)")
    lines.append("")
    lines.append("```")
    lines.append(
        "python3 tools/dependency_closure.py --substitution-control "
        "arm.bignum_add.BIGNUM_ADD_CORRECT"
    )
    lines.append("```")
    lines.append("")
    lines.append(
        "The control copies the row's evidence to a per-invocation directory "
        "under `/tmp/tekmerion-substitution-control/`, substitutes the "
        "certificate bytes and digest, updates every hash that is mechanically "
        "recomputable from the record, and runs the result through the existing "
        "`tools/evidence_dimensions.py --admit-observation` path. It is a "
        "**required** control: the test asserts `accepted=false` and that the "
        "refusal is the adjudication-event mismatch "
        "(`adjudication:answer_sha256-mismatch`), not a record-local checksum. "
        "The test skips only when `research/axis-a/observations` is absent, and "
        "the skip is loud."
    )
    lines.append("")
    lines.append("## 7. Boundary")
    lines.append("")
    lines.append(
        "- This is an evidence audit. It changes no proof, no kernel verdict, "
        "no coverage row and no admissible-state cell."
    )
    lines.append(
        f"- `evidence_record_complete {stats['fully_closed']}/{stats['rows']}` "
        "is not a regression: the gaps are the rows for which the committed "
        "table records no validated bound-observation components. The per-row "
        "gaps and their scheduled actions are listed above."
    )
    lines.append(
        "- The audit does not claim the fully complete rows are reproducible "
        "today; `currently_reproducible` is a separate, recorded dimension. It "
        "claims only that the recorded components are present and internally "
        "consistent."
    )
    lines.append(
        "- No gap is repaired by this audit. A `permanently-unrecorded` gap is "
        "reported as permanent; the scheduled re-capture is a new observation, "
        "not a back-fill."
    )
    lines.append(
        "- The substituted copy is under `/tmp`; it is never written into "
        "`research/axis-a/observations/`."
    )
    lines.append("")
    lines.append("## 8. Reproduction")
    lines.append("")
    lines.append("```")
    lines.append("python3 tools/dependency_closure.py --audit")
    lines.append("python3 tools/dependency_closure.py --self-test")
    lines.append(
        "python3 tools/dependency_closure.py --substitution-control "
        "arm.bignum_add.BIGNUM_ADD_CORRECT"
    )
    lines.append("python3 -m unittest tests.test_dependency_closure -v")
    lines.append("```")
    lines.append("")
    directory = os.path.dirname(os.path.abspath(path))
    os.makedirs(directory, exist_ok=True)
    descriptor, temporary = tempfile.mkstemp(
        prefix=".evidence-record-completeness-", dir=directory, text=True
    )
    try:
        with os.fdopen(descriptor, "w", encoding="utf-8", newline="") as handle:
            handle.write("\n".join(lines))
        os.replace(temporary, path)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)


def _write_legacy_pointers() -> None:
    csv_pointer = (
        "deprecated,replacement,note\n"
        "research/axis-a/dependency-closure.csv,"
        "research/axis-a/evidence-record-completeness.csv,"
        '"the metric was renamed to evidence-record completeness by T11.91.8"\n'
    )
    with open(LEGACY_CSV, "w", encoding="utf-8", newline="") as handle:
        handle.write(csv_pointer)
    md_pointer = (
        "# Deprecated: dependency-closure audit\n\n"
        "This file is a deprecation pointer. The metric was renamed to\n"
        "**evidence-record completeness**. See\n"
        "`research/axis-a/evidence-record-completeness.md` (and `.csv` / `.json`).\n"
    )
    with open(LEGACY_MD, "w", encoding="utf-8", newline="") as handle:
        handle.write(md_pointer)


def _sibling(out: str, suffix: str) -> str:
    base, _extension = os.path.splitext(out)
    return base + suffix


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
    out_md = _sibling(out, ".md")
    out_json = _sibling(out, ".json")
    _write_md(out_md, stats, records)
    _write_json(out_json, _document(stats, records))
    if os.path.abspath(out) == os.path.abspath(OUT):
        _write_legacy_pointers()
    print(f"wrote {_rel(out)}")
    print(f"wrote {_rel(out_md)}")
    print(f"wrote {_rel(out_json)}")
    print(f"rows {stats['rows']}")
    print(f"components {stats['components']}")
    print(f"evidence_record_complete {stats['fully_closed']}/{stats['rows']}")
    print(f"gaps {stats['gaps']}")
    print(f"gap_rows {stats['gap_rows']}")
    for name in CLASSES:
        print(f"class {name} {stats['class_counts'][name]}")
    return 0


def _safe_name(task: str) -> str:
    return re.sub(r"[^A-Za-z0-9_.-]+", "_", task)


def substitution_control(
    task: str, dimensions: str, keys: str, observations: str = OBSERVATIONS
) -> int:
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
        observations, task.replace(".", "__"), "observation.json"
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
    # A required negative control passes only when admission refuses.  Acceptance
    # is a control failure, not a finding to be smoothed over.
    return 1 if accepted else 0


def run_self_test() -> int:
    """Check the rename, the classification and determinism; write nothing."""
    failures: list[str] = []
    dim_rows = read_csv(DIMENSIONS)
    key_rows = read_csv(EVIDENCE_KEYS)
    records_one, stats_one, problems_one = audit_rows(dim_rows, key_rows)
    records_two, stats_two, problems_two = audit_rows(dim_rows, key_rows)
    if problems_one:
        failures.append("audit problems: " + "; ".join(problems_one[:3]))
    if problems_one != problems_two:
        failures.append("audit problems are not deterministic")
    if records_one != records_two:
        failures.append("records are not deterministic")
    if stats_one != stats_two:
        failures.append("stats are not deterministic")
    if stats_one.get("metric") != METRIC_SLUG:
        failures.append("metric name is not evidence-record-completeness")
    if stats_one["rows"] != ACCEPTED_ROWS:
        failures.append(
            f"rows={stats_one['rows']} expected={ACCEPTED_ROWS}"
        )
    if stats_one["csv_rows"] != stats_one["rows"] * stats_one["components"]:
        failures.append("csv_rows does not reconcile with rows x components")

    gap_records = [record for record in records_one if record["state"] == "gap"]
    if stats_one["gaps"] != len(gap_records):
        failures.append("gaps does not equal the gap records")
    if sum(stats_one["class_counts"].values()) != len(gap_records):
        failures.append("class counts do not sum to the gap records")
    for record in gap_records:
        if record["classification"] not in CLASSES:
            failures.append(
                f"{record['task']}:{record['component']}:bad-classification"
            )
        if not record["action"]:
            failures.append(f"{record['task']}:{record['component']}:no-action")
        if (
            record["classification"] == CLASS_RECOVERABLE
            and not record["recovery_source"]
        ):
            failures.append(
                f"{record['task']}:{record['component']}:recoverable-without-source"
            )

    gap_tasks = {record["task"] for record in gap_records}
    plan_tasks = {item["task"] for item in stats_one["gap_plan"]}
    if gap_tasks != plan_tasks:
        failures.append("the gap plan does not cover exactly the gap rows")
    orders = [item["schedule_order"] for item in stats_one["gap_plan"]]
    if orders != list(range(1, len(stats_one["gap_plan"]) + 1)):
        failures.append("schedule orders are not a contiguous deterministic sequence")

    document_one = json.dumps(_document(stats_one, records_one), sort_keys=True)
    document_two = json.dumps(_document(stats_two, records_two), sort_keys=True)
    if document_one != document_two:
        failures.append("the JSON document is not deterministic")

    if failures:
        print(f"self_test failed: {len(failures)}")
        for failure in failures:
            print(f"  fail {failure}")
        return 1
    print(
        "self_test ok "
        f"rows={stats_one['rows']} "
        f"evidence_record_complete={stats_one['fully_closed']}/{stats_one['rows']} "
        f"gaps={stats_one['gaps']} "
        f"gap_rows={stats_one['gap_rows']} "
        + " ".join(
            f"{name}={stats_one['class_counts'][name]}" for name in CLASSES
        )
    )
    return 0


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description=(
            "Audit the evidence-record completeness of the accepted evidence "
            "table, schedule its gaps, and exercise the required "
            "certificate-substitution negative control."
        )
    )
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument(
        "--audit",
        action="store_true",
        help="write research/axis-a/evidence-record-completeness.{csv,md,json} "
        "and print the counts",
    )
    mode.add_argument(
        "--substitution-control",
        metavar="TASK",
        help="required negative control: substitute the certificate of an "
        "admitted row through the existing admission path",
    )
    mode.add_argument(
        "--self-test",
        action="store_true",
        help="check the rename, the per-gap classification and determinism; "
        "writes nothing",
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
        "--observations",
        default=OBSERVATIONS,
        help="bound-observation store root (default: research/axis-a/observations); "
        "override for fixture-only tests",
    )
    parser.add_argument(
        "--out",
        default=OUT,
        help="completeness CSV path for --audit (default: committed "
        "deliverable; the .md and .json siblings are derived from it)",
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(sys.argv[1:] if argv is None else argv)
    if args.audit:
        return run_audit(args.dimensions, args.keys, args.out)
    if args.self_test:
        return run_self_test()
    return substitution_control(
        args.substitution_control, args.dimensions, args.keys, args.observations
    )


if __name__ == "__main__":
    raise SystemExit(main())
