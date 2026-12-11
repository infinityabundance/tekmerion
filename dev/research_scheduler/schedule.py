#!/usr/bin/env python3
"""Deterministic research scheduler over the unsupported coverage tasks.

T11.81.9 / T11.86.3.3-.5.  Development tool only.

The scheduler reads the measured coverage CSV, clusters the ``unsupported``
tasks by ``op`` (reporting the ``family`` breakdown inside each cluster), ranks
the clusters with an explicit formula, reserves a quota of shortlist slots for
rare clusters, cross-references the failure store, and emits a deterministic
JSON schedule plus a generated Markdown assessment.

It never changes coverage, never admits a proof, and never infers an
impossibility.  Python 3 standard library only; no cargo, no HOL, no network.

Run from the repository root:

    python3 dev/research_scheduler/schedule.py

Refusals (missing or inconsistent inputs) exit with status 2 and a single
``schedule: refused: ...`` line on stderr, without a traceback.
"""

from __future__ import annotations

import argparse
import collections
import csv
import hashlib
import json
import math
import shlex
import sys
from pathlib import Path

SCHEMA = "tekmerion-research-schedule/v1"
PRIOR_SCHEMA = "tekmerion-research-scheduler-priors/v1"
CAPABILITY_SCHEMA = "tekmerion-research-capabilities/v1"
CAPABILITY_LABEL = "declared_capability_map"
HYPERGRAPH_SCHEMA = "tekmerion-research-capability-hypergraph/v1"
HYPERGRAPH_LABEL = "declared_prerequisite_hypergraph"
UNSUPPORTED = "unsupported"
FORMULA = "S = P * G * R * V / (C + eps)"
UNASSIGNED_FAMILY = "(unassigned)"
PRIOR_LABEL = "uncalibrated_prior"

COVERAGE_COLUMNS = ("task", "arch", "op", "family", "status", "solver", "provenance", "construction")
REQUIRED_COVERAGE_COLUMNS = ("task", "arch", "op", "family", "status")

DEFAULT_COVERAGE = "research/axis-a/coverage.csv"
DEFAULT_SUMMARY = "research/axis-a/coverage-summary.json"
DEFAULT_BY_OP = "research/axis-a/coverage-by-op.csv"
DEFAULT_BY_FAMILY = "research/axis-a/coverage-by-family.csv"
DEFAULT_FAILURES = "research/failures"
DEFAULT_PRIORS = "dev/research_scheduler/priors.json"
DEFAULT_CAPABILITIES = "dev/research_scheduler/capabilities.json"
DEFAULT_OUT = "research/assessments/xcii472-schedule.json"
DEFAULT_MARKDOWN = "research/assessments/xcii472-research-scheduler.md"
DEFAULT_HYPERGRAPH_OUT = "research/assessments/xcii472-capability-hypergraph.json"
DEFAULT_HYPERGRAPH_MARKDOWN = "research/assessments/xcii472-capability-hypergraph.md"

REFUSAL_SCHEMA = "tekmerion-refusal-capabilities/v1"
REFUSAL_LABEL = "declared_refusal_capability_map"
REFUSAL_GRAPH_SCHEMA = "tekmerion-sealed-refusal-capability-graph/v1"
REFUSAL_GRAPH_LABEL = "declared_refusal_capability_graph"
UNMAPPED_CAPABILITY = "unmapped"
REFUSAL_STAGES = ("emit", "close", "structure", "parse", "registry", "unknown")
DEFAULT_REFUSAL_CAPABILITIES = "dev/research_scheduler/refusal_capabilities.json"
DEFAULT_SEALED_REFUSALS = "research/axis-a/sealed-refusals.json"
DEFAULT_REFUSAL_GRAPH_OUT = "research/assessments/xcii472-sealed-refusal-graph.json"
DEFAULT_REFUSAL_GRAPH_MARKDOWN = "research/assessments/xcii472-sealed-refusal-graph.md"


class Refusal(Exception):
    """A clean, expected refusal to schedule."""


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def _require_file(path: Path) -> None:
    if not path.is_file():
        raise Refusal("missing input file: %s" % path)


def read_json(path: Path):
    _require_file(path)
    try:
        with path.open("r", encoding="utf-8") as handle:
            return json.load(handle)
    except json.JSONDecodeError as exc:
        raise Refusal("invalid JSON in %s: %s" % (path, exc)) from exc


def read_coverage(path: Path) -> list[dict[str, str]]:
    """Read every coverage row, preserving the file's column order."""
    _require_file(path)
    try:
        with path.open("r", encoding="utf-8", newline="") as handle:
            reader = csv.DictReader(handle)
            header = tuple(reader.fieldnames or ())
            missing = [name for name in REQUIRED_COVERAGE_COLUMNS if name not in header]
            if missing:
                raise Refusal("%s is missing columns: %s" % (path, ", ".join(missing)))
            rows = []
            for index, row in enumerate(reader, start=2):
                if None in row:
                    raise Refusal("%s line %d has more fields than the header" % (path, index))
                if not row.get("task"):
                    raise Refusal("%s line %d has no task id" % (path, index))
                rows.append({name: (row.get(name) or "") for name in COVERAGE_COLUMNS if name in header})
    except OSError as exc:
        raise Refusal("cannot read %s: %s" % (path, exc)) from exc
    if not rows:
        raise Refusal("%s has no data rows" % path)
    return rows


def _read_counts_csv(path: Path, key: str) -> dict[str, dict[str, int]]:
    """Read a generated counts CSV as {key: {field: int}} for cross-checks."""
    _require_file(path)
    out: dict[str, dict[str, int]] = {}
    with path.open("r", encoding="utf-8", newline="") as handle:
        for row in csv.DictReader(handle):
            name = row.get(key, "")
            out[name] = {field: int(row[field]) for field in row if field != key and row[field].isdigit()}
    return out


def load_priors(path: Path) -> dict:
    """Load and validate the explicitly uncalibrated prior file."""
    priors = read_json(path)
    if priors.get("schema") != PRIOR_SCHEMA:
        raise Refusal("%s has schema %r, expected %r" % (path, priors.get("schema"), PRIOR_SCHEMA))
    if priors.get("uncalibrated") is not True or priors.get("label") != PRIOR_LABEL:
        raise Refusal("%s must be labelled %r and set uncalibrated=true" % (path, PRIOR_LABEL))
    for name in ("P", "C", "V", "eps"):
        entry = priors.get(name)
        if not isinstance(entry, dict):
            raise Refusal("%s is missing prior %s" % (path, name))
        value = entry.get("value")
        if isinstance(value, bool) or not isinstance(value, (int, float)):
            raise Refusal("%s prior %s has no numeric value" % (path, name))
        if entry.get("uncalibrated") is not True:
            raise Refusal("%s prior %s is not labelled uncalibrated" % (path, name))
        for field in ("source", "rationale"):
            if not isinstance(entry.get(field), str) or not entry[field].strip():
                raise Refusal("%s prior %s is missing %s" % (path, name, field))
    priors.setdefault("overrides", {})
    for kind, mapping in priors["overrides"].items():
        if kind not in ("P", "C", "V"):
            raise Refusal("%s has an override for unknown prior %r" % (path, kind))
        if not isinstance(mapping, dict):
            raise Refusal("%s overrides.%s must be an object" % (path, kind))
        for op, entry in mapping.items():
            if not isinstance(entry, dict) or not isinstance(entry.get("value"), (int, float)):
                raise Refusal("%s overrides.%s.%s has no numeric value" % (path, kind, op))
            if entry.get("uncalibrated") is not True:
                raise Refusal("%s overrides.%s.%s is not labelled uncalibrated" % (path, kind, op))
            for field in ("source", "rationale"):
                if not isinstance(entry.get(field), str) or not entry[field].strip():
                    raise Refusal("%s overrides.%s.%s is missing %s" % (path, kind, op, field))
    selection = priors.get("selection")
    if not isinstance(selection, dict):
        raise Refusal("%s is missing selection parameters" % path)
    for name in ("shortlist_size", "quota_fraction", "rarity_fraction"):
        if name not in selection:
            raise Refusal("%s selection is missing %s" % (path, name))
    if not 0.0 <= float(selection["quota_fraction"]) <= 1.0:
        raise Refusal("%s quota_fraction must be in [0, 1]" % path)
    if not 0.0 < float(selection["rarity_fraction"]) <= 1.0:
        raise Refusal("%s rarity_fraction must be in (0, 1]" % path)
    if int(selection["shortlist_size"]) < 1:
        raise Refusal("%s shortlist_size must be at least 1" % path)
    return priors


def prerequisite_closure(capabilities: dict) -> dict[str, set[str]]:
    """Transitive prerequisite closure; refuse an unknown reference or a cycle.

    ``capabilities`` maps each capability name to a dict with a ``prerequisites``
    list.  The return value maps each capability to the set of capabilities it
    requires directly or transitively.  A cycle is a refusal: this is a declared
    prerequisite hypergraph, and a cyclic declaration has no well-defined
    shared-leverage reading.
    """
    names = set(capabilities)
    requires: dict[str, list[str]] = {}
    for name in sorted(capabilities):
        entry = capabilities[name]
        prereqs = entry.get("prerequisites")
        if not isinstance(prereqs, list):
            raise Refusal("capability %r has no prerequisites list" % name)
        seen: set[str] = set()
        for prereq in prereqs:
            if not isinstance(prereq, str) or not prereq.strip():
                raise Refusal("capability %r has a non-string prerequisite" % name)
            if prereq == name:
                raise Refusal("capability %r declares itself as a prerequisite" % name)
            if prereq not in names:
                raise Refusal(
                    "capability %r declares unknown prerequisite %r" % (name, prereq)
                )
            if prereq in seen:
                raise Refusal(
                    "capability %r lists prerequisite %r twice" % (name, prereq)
                )
            seen.add(prereq)
        requires[name] = sorted(seen)

    closure: dict[str, set[str]] = {}
    state: dict[str, int] = {}

    def visit(node: str, stack: list[str]) -> set[str]:
        mark = state.get(node, 0)
        if mark == 2:
            return closure[node]
        if mark == 1:
            start = stack.index(node)
            cycle = stack[start:] + [node]
            raise Refusal(
                "declared prerequisite map has a cycle: %s" % " -> ".join(cycle)
            )
        state[node] = 1
        stack.append(node)
        accumulated: set[str] = set()
        for prereq in requires[node]:
            accumulated.add(prereq)
            accumulated |= visit(prereq, stack)
        stack.pop()
        state[node] = 2
        closure[node] = accumulated
        return accumulated

    for name in sorted(requires):
        visit(name, [])
    return closure


def load_capabilities(path: Path) -> dict:
    """Load and validate the declared operation-to-capability map.

    The map is a research declaration, not an inference.  Every operation must
    appear exactly once, either in one capability's ``ops`` list or in the
    ``unmapped`` list with a reason.  The scheduler refuses a map that assigns
    an operation twice or that omits a mandatory field.
    """
    data = read_json(path)
    if data.get("schema") != CAPABILITY_SCHEMA:
        raise Refusal(
            "%s has schema %r, expected %r"
            % (path, data.get("schema"), CAPABILITY_SCHEMA)
        )
    if data.get("label") != CAPABILITY_LABEL:
        raise Refusal("%s must be labelled %r" % (path, CAPABILITY_LABEL))
    capabilities = data.get("capabilities")
    if not isinstance(capabilities, dict) or not capabilities:
        raise Refusal("%s has no capabilities object" % path)
    unmapped = data.get("unmapped")
    if not isinstance(unmapped, list):
        raise Refusal("%s is missing the unmapped list" % path)

    seen: dict[str, str] = {}
    cleaned: dict[str, dict] = {}
    for name in sorted(capabilities):
        entry = capabilities[name]
        if not isinstance(entry, dict):
            raise Refusal("%s capability %r must be an object" % (path, name))
        ops = entry.get("ops")
        if not isinstance(ops, list) or not ops:
            raise Refusal("%s capability %r has no ops list" % (path, name))
        cleaned_ops = []
        for op in ops:
            if not isinstance(op, str) or not op.strip():
                raise Refusal("%s capability %r has a non-string op" % (path, name))
            if op in seen:
                raise Refusal(
                    "%s assigns op %r to both %r and %r" % (path, op, seen[op], name)
                )
            seen[op] = name
            cleaned_ops.append(op)
        if len(set(cleaned_ops)) != len(cleaned_ops):
            raise Refusal("%s capability %r lists an op twice" % (path, name))
        for field in ("source", "rationale"):
            value = entry.get(field)
            if not isinstance(value, str) or not value.strip():
                raise Refusal(
                    "%s capability %r is missing %s" % (path, name, field)
                )
        prereqs = entry.get("prerequisites")
        if not isinstance(prereqs, list):
            raise Refusal(
                "%s capability %r is missing a prerequisites list" % (path, name)
            )
        cleaned_prereqs = []
        for prereq in prereqs:
            if not isinstance(prereq, str) or not prereq.strip():
                raise Refusal(
                    "%s capability %r has a non-string prerequisite" % (path, name)
                )
            cleaned_prereqs.append(prereq)
        if len(set(cleaned_prereqs)) != len(cleaned_prereqs):
            raise Refusal(
                "%s capability %r lists a prerequisite twice" % (path, name)
            )
        cleaned[name] = {
            "ops": sorted(cleaned_ops),
            "prerequisites": sorted(cleaned_prereqs),
            "source": entry["source"],
            "rationale": entry["rationale"],
        }

    cleaned_unmapped: dict[str, str] = {}
    for item in unmapped:
        if not isinstance(item, dict):
            raise Refusal("%s unmapped entries must be objects" % path)
        op = item.get("op")
        reason = item.get("reason")
        if not isinstance(op, str) or not op.strip():
            raise Refusal("%s unmapped entry has no op" % path)
        if not isinstance(reason, str) or not reason.strip():
            raise Refusal("%s unmapped op %r has no reason" % (path, op))
        if op in seen:
            raise Refusal("%s lists op %r as both mapped and unmapped" % (path, op))
        if op in cleaned_unmapped:
            raise Refusal("%s lists unmapped op %r twice" % (path, op))
        cleaned_unmapped[op] = reason

    # Refuse an unknown prerequisite reference or a cycle in the declared map.
    prerequisite_closure(cleaned)

    return {
        "schema": data["schema"],
        "label": data["label"],
        "note": data.get("note", ""),
        "prerequisite_label": data.get("prerequisite_label", HYPERGRAPH_LABEL),
        "prerequisite_note": data.get("prerequisite_note", ""),
        "sources": list(data.get("sources", [])),
        "capabilities": cleaned,
        "unmapped": cleaned_unmapped,
    }


def load_failure_store(directory: Path) -> tuple[dict, dict[str, dict]]:
    """Load the derived index and verify every content-addressed record.

    Mirrors ``dev/failure_store/store.py``: a record file's name is the SHA-256
    of its bytes.  A mismatch is a refusal, never a warning.
    """
    index = read_json(directory / "index.json")
    counts = index.get("counts", {})
    records: dict[str, dict] = {}
    for subdir, count_key in (
        ("events", "events"),
        ("diagnoses", "diagnoses"),
        ("links", "links"),
        ("negative", "negative_knowledge"),
    ):
        folder = directory / subdir
        files = sorted(folder.glob("*.json")) if folder.is_dir() else []
        expected = counts.get(count_key)
        if expected is not None and len(files) != int(expected):
            raise Refusal(
                "failure store %s has %d files but index counts.%s = %s"
                % (subdir, len(files), count_key, expected)
            )
        for path in files:
            data = path.read_bytes()
            if sha256_bytes(data) != path.stem:
                raise Refusal("failure record %s does not hash to its file name" % path)
            record = json.loads(data.decode("utf-8"))
            record["id"] = path.stem
            records[path.stem] = record
    indexed_ids = set()
    for key in ("events", "diagnoses", "edges", "negative_knowledge"):
        for item in index.get(key, []):
            indexed_ids.add(item["id"])
    if indexed_ids != set(records):
        raise Refusal("failure store index and record files disagree on ids")
    return index, records


def build_clusters(rows: list[dict[str, str]]) -> list[dict]:
    """Cluster unsupported tasks by op, keeping the family breakdown."""
    unsupported = [row for row in rows if row["status"] == UNSUPPORTED]
    if not unsupported:
        raise Refusal("no %s tasks in coverage" % UNSUPPORTED)
    grouped: dict[str, list[dict[str, str]]] = collections.defaultdict(list)
    for row in unsupported:
        grouped[row["op"]].append(row)

    clusters = []
    for op in sorted(grouped):
        members = sorted(grouped[op], key=lambda row: row["task"])
        families = collections.Counter(
            (row["family"] or UNASSIGNED_FAMILY) for row in members
        )
        architectures = collections.Counter(row["arch"] for row in members)
        family_spread = len(families)
        architecture_spread = len(architectures)
        clusters.append(
            {
                "cluster": op,
                "op": op,
                "blocked_tasks": len(members),
                "tasks": [row["task"] for row in members],
                "measured": {
                    "R": len(members),
                    "family_spread": family_spread,
                    "architecture_spread": architecture_spread,
                    "spread_G": family_spread * architecture_spread,
                    "distinct_families": sorted(families),
                    "distinct_architectures": sorted(architectures),
                    "tasks_by_family": dict(sorted(families.items())),
                    "tasks_by_architecture": dict(sorted(architectures.items())),
                },
            }
        )
    return clusters


def build_family_subclusters(rows: list[dict[str, str]]) -> list[dict]:
    """The (op, family) view, so the family dimension is visible and countable."""
    grouped: dict[tuple[str, str], list[dict[str, str]]] = collections.defaultdict(list)
    for row in rows:
        if row["status"] == UNSUPPORTED:
            grouped[(row["op"], row["family"] or UNASSIGNED_FAMILY)].append(row)
    out = []
    for (op, family) in sorted(grouped):
        members = grouped[(op, family)]
        out.append(
            {
                "op": op,
                "family": family,
                "blocked_tasks": len(members),
                "architectures": sorted({row["arch"] for row in members}),
                "tasks": sorted(row["task"] for row in members),
            }
        )
    return out


def build_capability_clusters(
    rows: list[dict[str, str]], capability_map: dict
) -> tuple[list[dict], list[dict]]:
    """Aggregate unsupported tasks above the op level using the declared map.

    Each capability cluster reports the measured blocked task count ``R`` and
    the distinct op, family and architecture counts.  ``G`` is their product
    (distinct_ops x distinct_families x distinct_architectures), so the same
    formula scores a capability without redefining any symbol.  Unmapped ops
    are returned separately with their measured task count and the declared
    reason; they are never silently dropped or assigned.
    """
    unsupported = [row for row in rows if row["status"] == UNSUPPORTED]
    by_op: dict[str, list[dict[str, str]]] = collections.defaultdict(list)
    for row in unsupported:
        by_op[row["op"]].append(row)
    known_ops = set(by_op)

    clusters = []
    mapped_ops: set[str] = set()
    for name in sorted(capability_map["capabilities"]):
        entry = capability_map["capabilities"][name]
        ops = list(entry["ops"])
        for op in ops:
            if op not in known_ops:
                raise Refusal(
                    "capability map assigns op %r to %r, but it has no unsupported tasks"
                    % (op, name)
                )
            if op in mapped_ops:
                raise Refusal("op %r is assigned to more than one capability" % op)
            mapped_ops.add(op)
        members = sorted(
            (row for op in ops for row in by_op[op]), key=lambda row: row["task"]
        )
        families = collections.Counter(
            (row["family"] or UNASSIGNED_FAMILY) for row in members
        )
        architectures = collections.Counter(row["arch"] for row in members)
        distinct_ops = len(ops)
        family_spread = len(families)
        architecture_spread = len(architectures)
        clusters.append(
            {
                "cluster": name,
                "op": name,
                "capability": name,
                "ops": ops,
                "prerequisites": list(entry.get("prerequisites", [])),
                "blocked_tasks": len(members),
                "tasks": [row["task"] for row in members],
                "measured": {
                    "R": len(members),
                    "distinct_ops": distinct_ops,
                    "family_spread": family_spread,
                    "architecture_spread": architecture_spread,
                    "spread_G": distinct_ops * family_spread * architecture_spread,
                    "distinct_families": sorted(families),
                    "distinct_architectures": sorted(architectures),
                    "tasks_by_family": dict(sorted(families.items())),
                    "tasks_by_architecture": dict(sorted(architectures.items())),
                },
            }
        )

    unmapped = []
    unmapped_ops: set[str] = set()
    for op in sorted(capability_map["unmapped"]):
        if op not in known_ops:
            raise Refusal(
                "capability map lists unmapped op %r, but it has no unsupported tasks"
                % op
            )
        unmapped_ops.add(op)
        unmapped.append(
            {
                "op": op,
                "reason": capability_map["unmapped"][op],
                "blocked_tasks": len(by_op[op]),
                "tasks": sorted(row["task"] for row in by_op[op]),
            }
        )

    leftover = known_ops - mapped_ops - unmapped_ops
    if leftover:
        raise Refusal(
            "capability map has no assignment for unsupported ops: %s"
            % ", ".join(sorted(leftover))
        )
    return clusters, unmapped


def build_capability_hypergraph(
    capability_map: dict, capability_clusters: list[dict]
) -> dict:
    """Declared many-to-many capability hypergraph and its shared leverage.

    The prerequisite edges are DECLARED in ``capabilities.json``: they are a
    hypothesis about what each capability requires, not a measured causal
    dependency.  For every capability this reports:

    * the primary blocked task count (tasks of the capability itself);
    * the tasks that require it directly or transitively (shared leverage),
      i.e. every task in the capability and in every capability that requires
      it through the declared edges;
    * the distinct operation families and architectures that leverage set spans.

    The existing score ranking is preserved and labelled as the primary ranking;
    a separate shared-leverage ranking is derived and never replaces it.
    """
    capabilities = capability_map["capabilities"]
    names = sorted(capabilities)
    requires = {
        name: sorted(capabilities[name]["prerequisites"]) for name in names
    }
    closure = prerequisite_closure(capabilities)
    by_name = {cluster["cluster"]: cluster for cluster in capability_clusters}
    missing = [name for name in names if name not in by_name]
    if missing:
        raise Refusal(
            "capability hypergraph has no cluster for: %s" % ", ".join(missing)
        )

    direct_dependents = {
        name: sorted(other for other in names if name in requires[other])
        for name in names
    }
    transitive_dependents = {
        name: sorted(other for other in names if name in closure[other])
        for name in names
    }

    leverage: dict[str, dict] = {}
    for name in names:
        cluster = by_name[name]
        measured = cluster["measured"]
        requiring = sorted({name} | set(transitive_dependents[name]))
        families: set[str] = set()
        architectures: set[str] = set()
        tasks: set[str] = set()
        for member in requiring:
            member_cluster = by_name[member]
            families.update(member_cluster["measured"]["distinct_families"])
            architectures.update(
                member_cluster["measured"]["distinct_architectures"]
            )
            tasks.update(member_cluster["tasks"])
        task_sum = sum(by_name[member]["measured"]["R"] for member in requiring)
        if task_sum != len(tasks):
            raise Refusal(
                "capability hypergraph leverage for %r double counts tasks" % name
            )
        leverage[name] = {
            "capability": name,
            "declared_prerequisites": requires[name],
            "primary_blocked_tasks": measured["R"],
            "primary_distinct_operation_families": measured["family_spread"],
            "primary_distinct_architectures": measured["architecture_spread"],
            "direct_dependents": direct_dependents[name],
            "transitive_dependents": transitive_dependents[name],
            "requiring_capabilities": requiring,
            "shared_leverage_tasks": len(tasks),
            "shared_leverage_distinct_operation_families": len(families),
            "shared_leverage_distinct_architectures": len(architectures),
            "shared_leverage_operation_families": sorted(families),
            "shared_leverage_architectures": sorted(architectures),
        }

    edges = [
        {
            "prerequisite": prereq,
            "dependent": name,
            "kind": "declared_prerequisite",
        }
        for name in names
        for prereq in requires[name]
    ]
    edges.sort(key=lambda edge: (edge["prerequisite"], edge["dependent"]))

    primary_entries = [
        {
            "rank": cluster["rank"],
            "capability": cluster["cluster"],
            "primary_blocked_tasks": cluster["measured"]["R"],
            "score": cluster["score"],
        }
        for cluster in sorted(capability_clusters, key=lambda item: item["rank"])
    ]
    count_entries = [
        {
            "rank": index,
            "capability": name,
            "primary_blocked_tasks": leverage[name]["primary_blocked_tasks"],
        }
        for index, name in enumerate(
            sorted(
                names,
                key=lambda n: (-leverage[n]["primary_blocked_tasks"], n),
            ),
            start=1,
        )
    ]
    leverage_order = sorted(
        names,
        key=lambda n: (
            -leverage[n]["shared_leverage_tasks"],
            -len(leverage[n]["transitive_dependents"]),
            n,
        ),
    )
    leverage_entries = [
        {
            "rank": index,
            "capability": name,
            "shared_leverage_tasks": leverage[name]["shared_leverage_tasks"],
            "primary_blocked_tasks": leverage[name]["primary_blocked_tasks"],
            "transitive_dependents": len(
                leverage[name]["transitive_dependents"]
            ),
        }
        for index, name in enumerate(leverage_order, start=1)
    ]
    top = leverage_order[0] if leverage_order else None

    return {
        "schema": HYPERGRAPH_SCHEMA,
        "label": HYPERGRAPH_LABEL,
        "declared_not_measured": True,
        "note": (
            "Edges are DECLARED in capabilities.json: they are a hypothesis about "
            "what each capability requires, not a measured causal dependency. "
            "Shared leverage is the count of tasks in a capability and in every "
            "capability that requires it directly or transitively through those "
            "declared edges; leverage sets overlap and do not sum to a total."
        ),
        "requires": requires,
        "transitive_requires": {
            name: sorted(closure[name]) for name in names
        },
        "edges": edges,
        "leverage": leverage,
        "rankings": {
            "primary": {
                "label": "existing primary ranking (score S), unchanged",
                "basis": "capability_clusters score order",
                "entries": primary_entries,
            },
            "primary_count": {
                "label": "primary blocked task count",
                "basis": (
                    "primary_blocked_tasks descending, then capability name"
                ),
                "entries": count_entries,
            },
            "shared_leverage": {
                "label": (
                    "shared leverage (declared prerequisites, transitive)"
                ),
                "basis": (
                    "shared_leverage_tasks descending, then transitive "
                    "dependents descending, then capability name"
                ),
                "entries": leverage_entries,
            },
        },
        "top_shared_leverage": top,
        "counts": {
            "capabilities": len(names),
            "declared_edges": len(edges),
            "capabilities_without_prerequisites": sorted(
                name for name in names if not requires[name]
            ),
            "primary_task_total": sum(
                leverage[name]["primary_blocked_tasks"] for name in names
            ),
            "top_shared_leverage_tasks": (
                leverage[top]["shared_leverage_tasks"] if top else 0
            ),
        },
    }


def load_refusal_capabilities(path: Path) -> dict:
    """Load and validate the declared refusal-to-capability map.

    The map is a research declaration, not an inference.  Each rule names a
    stage and a fixed set of reason substrings, and either a fixed capability or
    the instruction to resolve the refused task's operation through the declared
    capability map.  A malformed rule is a refusal, never a silent skip.
    """
    data = read_json(path)
    if data.get("schema") != REFUSAL_SCHEMA:
        raise Refusal(
            "%s has schema %r, expected %r"
            % (path, data.get("schema"), REFUSAL_SCHEMA)
        )
    if data.get("label") != REFUSAL_LABEL:
        raise Refusal("%s must be labelled %r" % (path, REFUSAL_LABEL))
    if data.get("declared_not_measured") is not True:
        raise Refusal("%s must set declared_not_measured=true" % path)
    rules = data.get("rules")
    if not isinstance(rules, list) or not rules:
        raise Refusal("%s has no rules" % path)

    cleaned = []
    seen_ids: set[str] = set()
    for item in rules:
        if not isinstance(item, dict):
            raise Refusal("%s rules must be objects" % path)
        rule_id = item.get("id")
        if not isinstance(rule_id, str) or not rule_id.strip():
            raise Refusal("%s has a rule with no id" % path)
        if rule_id in seen_ids:
            raise Refusal("%s lists rule %r twice" % (path, rule_id))
        seen_ids.add(rule_id)
        stage = item.get("stage")
        if stage not in REFUSAL_STAGES:
            raise Refusal(
                "%s rule %r has unknown stage %r" % (path, rule_id, stage)
            )
        contains = item.get("reason_contains")
        if not isinstance(contains, list) or not contains:
            raise Refusal(
                "%s rule %r has no reason_contains list" % (path, rule_id)
            )
        for token in contains:
            if not isinstance(token, str) or not token.strip():
                raise Refusal(
                    "%s rule %r has a non-string reason token" % (path, rule_id)
                )
        capability = item.get("capability")
        resolve = item.get("resolve")
        if (capability is None) == (resolve is None):
            raise Refusal(
                "%s rule %r must set exactly one of capability or resolve"
                % (path, rule_id)
            )
        if resolve is not None and resolve != "operation":
            raise Refusal(
                "%s rule %r has unknown resolve %r" % (path, rule_id, resolve)
            )
        if capability is not None and (
            not isinstance(capability, str) or not capability.strip()
        ):
            raise Refusal(
                "%s rule %r has a non-string capability" % (path, rule_id)
            )
        rationale = item.get("rationale")
        if not isinstance(rationale, str) or not rationale.strip():
            raise Refusal(
                "%s rule %r is missing rationale" % (path, rule_id)
            )
        cleaned.append(
            {
                "id": rule_id,
                "stage": stage,
                "reason_contains": list(contains),
                "capability": capability,
                "resolve": resolve,
                "rationale": rationale,
            }
        )

    return {
        "schema": data["schema"],
        "label": data["label"],
        "declared_not_measured": True,
        "note": data.get("note", ""),
        "sources": list(data.get("sources", [])),
        "rules": cleaned,
    }


def match_refusal_rule(stage: str, reason: str, rules: list[dict]) -> dict | None:
    """Return the first declared rule that matches a refusal's stage and reason.

    A rule matches only when the stage is equal and every declared substring
    occurs verbatim in the reason.  No rule means the refusal is left unmapped.
    """
    for rule in rules:
        if rule["stage"] != stage:
            continue
        if all(token in reason for token in rule["reason_contains"]):
            return rule
    return None


def build_refusal_graph(
    refusals_path: Path,
    refusal_capabilities_path: Path,
    schedule: dict,
    coverage_rows: list[dict[str, str]],
    command: str = "",
    coverage_path: Path | None = None,
    capabilities_path: Path | None = None,
) -> dict:
    """Map the sealed refusals onto the declared capability dependency graph.

    Every refusal is accounted for exactly once: it is either assigned to a
    declared capability through a stage+reason rule (fixed capability, or the
    operation resolved through ``capabilities.json``) or recorded as
    ``unmapped`` with the reason it was not guessed.  Per capability this
    reports the sealed refusals it explains, the declared count of unsupported
    benchmark tasks it covers (the scheduler's own primary ``R``), and the
    shared leverage from the existing declared prerequisite hypergraph.

    This is DECLARED, NOT MEASURED: implementing a capability is not shown to
    close any refusal.  It is a diagnostic, and the pilot remains 0/12.
    """
    refusals_doc = read_json(refusals_path)
    refusal_map = load_refusal_capabilities(refusal_capabilities_path)
    capabilities = schedule["capability_map"]["capabilities"]
    hypergraph = schedule["capability_hypergraph"]

    op_to_capability: dict[str, str] = {}
    for name in sorted(capabilities):
        for op in capabilities[name]["ops"]:
            op_to_capability[op] = name
    task_to_op = {row["task"]: row["op"] for row in coverage_rows}
    primary = {
        cluster["capability"]: cluster["measured"]["R"]
        for cluster in schedule["capability_clusters"]
    }
    prerequisites = {
        name: sorted(capabilities[name]["prerequisites"]) for name in capabilities
    }
    leverage = hypergraph["leverage"]

    tasks = refusals_doc.get("tasks")
    if not isinstance(tasks, list) or not tasks:
        raise Refusal("%s has no tasks" % refusals_path)

    records: list[dict] = []
    unmapped: list[dict] = []
    seen_tasks: set[str] = set()
    for entry in tasks:
        if not isinstance(entry, dict):
            raise Refusal("%s tasks must be objects" % refusals_path)
        task = entry.get("task")
        stage = entry.get("stage")
        reason = entry.get("reason")
        if not isinstance(task, str) or not task.strip():
            raise Refusal("%s has a task with no id" % refusals_path)
        if not isinstance(stage, str) or not stage.strip():
            raise Refusal("sealed refusal %r has no stage" % task)
        if not isinstance(reason, str):
            raise Refusal("sealed refusal %r has no reason" % task)
        if task in seen_tasks:
            raise Refusal("sealed refusal %r appears more than once" % task)
        seen_tasks.add(task)
        operation = task_to_op.get(task)

        rule = match_refusal_rule(stage, reason, refusal_map["rules"])
        if rule is None:
            capability = UNMAPPED_CAPABILITY
            basis = "no declared stage+reason rule matches this refusal"
            why = (
                "No declared refusal-to-capability rule matches stage %r and this "
                "reason pattern; left unmapped rather than guessed." % stage
            )
            unmapped.append(
                {"task": task, "stage": stage, "reason": reason, "why": why}
            )
        elif rule.get("resolve") == "operation":
            if operation is None:
                capability = UNMAPPED_CAPABILITY
                basis = "registry rule %r could not resolve an operation" % rule["id"]
                why = (
                    "The refused task is not present in coverage.csv, so its "
                    "operation cannot be resolved; left unmapped rather than guessed."
                )
                unmapped.append(
                    {"task": task, "stage": stage, "reason": reason, "why": why}
                )
            elif operation not in op_to_capability:
                capability = UNMAPPED_CAPABILITY
                basis = (
                    "registry rule %r resolved operation %r, which is not declared "
                    "in capabilities.json" % (rule["id"], operation)
                )
                why = (
                    "Operation %r is not declared in the capability map; left "
                    "unmapped rather than guessed." % operation
                )
                unmapped.append(
                    {"task": task, "stage": stage, "reason": reason, "why": why}
                )
            else:
                capability = op_to_capability[operation]
                basis = (
                    "registry rule %r resolved operation %r, declared as %r in "
                    "capabilities.json" % (rule["id"], operation, capability)
                )
        else:
            capability = rule["capability"]
            if capability not in capabilities:
                raise Refusal(
                    "refusal map rule %r names undeclared capability %r"
                    % (rule["id"], capability)
                )
            basis = (
                "stage+reason rule %r declares %r for stage %r"
                % (rule["id"], capability, stage)
            )

        records.append(
            {
                "task": task,
                "stage": stage,
                "operation": operation,
                "capability": capability,
                "reason_pattern": None if rule is None else rule["id"],
                "mapping_basis": basis,
                "reason": reason,
                "declared_not_measured": True,
            }
        )

    grouped: dict[str, list[str]] = collections.defaultdict(list)
    for record in records:
        if record["capability"] != UNMAPPED_CAPABILITY:
            grouped[record["capability"]].append(record["task"])

    gaps = []
    for name in sorted(grouped):
        if name not in primary:
            raise Refusal("refusal graph names capability %r with no cluster" % name)
        if name not in leverage:
            raise Refusal("refusal graph names capability %r with no leverage" % name)
        members = sorted(grouped[name])
        gaps.append(
            {
                "capability": name,
                "sealed_refusal_count": len(members),
                "sealed_refusals": members,
                "declared_unsupported_tasks_unlocked": primary[name],
                "declared_shared_leverage_tasks": leverage[name][
                    "shared_leverage_tasks"
                ],
                "declared_prerequisites": prerequisites[name],
                "label": "declared_not_measured",
            }
        )

    mapped_count = sum(
        1 for record in records if record["capability"] != UNMAPPED_CAPABILITY
    )
    unmapped_count = len(unmapped)
    accounted_exactly_once = (
        mapped_count + unmapped_count == len(tasks) == len(seen_tasks)
    )
    if not accounted_exactly_once:
        raise Refusal("sealed refusals are not accounted for exactly once")

    capability_map = schedule["capability_map"]
    scheduler_unsupported = schedule["counts"]["unsupported"]
    capability_mapped_tasks = capability_map["mapped_tasks"]
    capability_unmapped_tasks = capability_map["unmapped_tasks"]
    reconciles_to_scheduler = (
        capability_mapped_tasks + capability_unmapped_tasks
        == scheduler_unsupported
    )
    if not reconciles_to_scheduler:
        raise Refusal(
            "capability map (%d + %d) does not reconcile with the scheduler's "
            "unsupported total %d"
            % (
                capability_mapped_tasks,
                capability_unmapped_tasks,
                scheduler_unsupported,
            )
        )
    declared_unlocked_total = sum(
        gap["declared_unsupported_tasks_unlocked"] for gap in gaps
    )

    inputs = {}
    for name, path in (
        ("refusal_capabilities", refusal_capabilities_path),
        ("sealed_refusals", refusals_path),
        ("coverage", Path(DEFAULT_COVERAGE) if coverage_path is None else coverage_path),
        (
            "capability_map",
            Path(DEFAULT_CAPABILITIES) if capabilities_path is None else capabilities_path,
        ),
    ):
        inputs[name] = {
            "path": str(path),
            "sha256": sha256_file(path),
            "bytes": path.stat().st_size,
        }

    return {
        "schema": REFUSAL_GRAPH_SCHEMA,
        "label": REFUSAL_GRAPH_LABEL,
        "declared_not_measured": True,
        "diagnostics_only": True,
        "pilot_outcome": "0/12 (unchanged)",
        "note": (
            "The refusal-to-capability map is DECLARED, NOT MEASURED. It is a "
            "reviewable hypothesis about which declared capability would cover a "
            "sealed refusal; it is not evidence that implementing that capability "
            "closes the refusal. Counts of unsupported tasks are the scheduler's "
            "declared primary R, not a prediction of proofs. Diagnostics only; the "
            "pilot remains 0/12."
        ),
        "command": command,
        "inputs": inputs,
        "refusal_map": {
            "path": str(refusal_capabilities_path),
            "schema": refusal_map["schema"],
            "label": refusal_map["label"],
            "declared_not_measured": True,
            "note": refusal_map["note"],
            "sources": refusal_map["sources"],
            "rules": refusal_map["rules"],
        },
        "refusals": sorted(records, key=lambda item: item["task"]),
        "capability_gaps": gaps,
        "unmapped_refusals": sorted(unmapped, key=lambda item: item["task"]),
        "counts": {
            "sealed_refusals": len(tasks),
            "mapped_refusals": mapped_count,
            "unmapped_refusals": unmapped_count,
            "distinct_refusal_tasks": len(seen_tasks),
            "refusals_accounted_exactly_once": accounted_exactly_once,
            "capabilities_touched": len(gaps),
            "declared_unlocked_task_total": declared_unlocked_total,
            "scheduler_unsupported": scheduler_unsupported,
            "capability_mapped_tasks": capability_mapped_tasks,
            "capability_unmapped_tasks": capability_unmapped_tasks,
            "capability_mapped_plus_unmapped": (
                capability_mapped_tasks + capability_unmapped_tasks
            ),
            "reconciles_to_scheduler_unsupported": reconciles_to_scheduler,
        },
        "lifecycle_boundary": {
            "source": "dev/assurance_lifecycle/README.md",
            "role": "development model",
            "not_a_second_admission_authority": True,
            "production_admission": (
                "tools/evidence_dimensions.py and the checker verdict"
            ),
            "must_not_be_connected_as_a_competing_source": True,
            "statement": (
                "dev/assurance_lifecycle is a development model of the lifecycle, "
                "not a second admission authority. Production admission remains "
                "tools/evidence_dimensions.py and the checker verdict. It must not "
                "be connected as a competing source of assurance truth."
            ),
        },
    }


def aggregate_capability_failures(
    clusters: list[dict], op_ranking: list[dict]
) -> None:
    """Aggregate op-level failure awareness into each capability cluster.

    Aggregation is by union of event/diagnosis/link/negative ids, so a
    capability reports exactly the records its mapped ops report.  The verdict
    never removes a capability: empirical negative knowledge is preserved and
    labelled as not an impossibility.
    """
    by_op = {cluster["op"]: cluster for cluster in op_ranking}
    for cluster in clusters:
        events: dict[str, dict] = {}
        diagnoses: dict[str, dict] = {}
        edges: dict[str, dict] = {}
        negative: dict[str, dict] = {}
        established: dict[str, dict] = {}
        for op in cluster["ops"]:
            awareness = by_op[op]["failure_awareness"]
            for item in awareness["events"]:
                events[item["id"]] = item
            for item in awareness["diagnoses"]:
                diagnoses[item["id"]] = item
            for item in awareness["edges"]:
                edges[item["id"]] = item
            for item in awareness["negative_knowledge"]:
                negative[item["id"]] = item
            for item in awareness["established_resolved_by"]:
                established[item["id"]] = item

        if established:
            verdict = "established_resolution_available"
            statement = (
                "An established resolved_by edge connects recorded events in this "
                "capability. That is a recorded mechanism, not a coverage change."
            )
        elif negative:
            verdict = "empirical_negative_knowledge_only"
            statement = (
                "Recorded failures in this capability are empirical negative knowledge "
                "only. may_exclude_in_its_domain is false: this is not an impossibility, "
                "and no capability is removed because of an empirical failure."
            )
        elif events:
            verdict = "empirical_events_only"
            statement = (
                "Recorded failure events exist in this capability; none is an "
                "impossibility."
            )
        else:
            verdict = "no_recorded_failure"
            statement = "No failure-store record mentions an operation in this capability."

        certified = sum(
            1
            for item in negative.values()
            if item.get("may_exclude_in_its_domain") is not False
        )
        cluster["failure_awareness"] = {
            "events": sorted(events.values(), key=lambda item: item["id"]),
            "diagnoses": sorted(diagnoses.values(), key=lambda item: item["id"]),
            "edges": sorted(edges.values(), key=lambda item: item["id"]),
            "negative_knowledge": sorted(
                negative.values(), key=lambda item: item["id"]
            ),
            "established_resolved_by": sorted(
                established.values(), key=lambda item: item["id"]
            ),
            "certified_impossibilities": certified,
            "scheduler_inferred_impossibilities": 0,
            "ops_with_events": sorted(
                {item["event_op"] for item in events.values() if item.get("event_op")}
            ),
            "verdict": verdict,
            "statement": statement,
        }


def annotate_failures(
    clusters: list[dict],
    index: dict,
    task_index: dict[str, dict[str, str]],
) -> list[str]:
    """Attach failure events, links and negative knowledge to op clusters.

    Events are matched through the task id in ``attempt`` (text before the first
    ``/``), so an event about an accepted sibling task is still reported for its
    op.  The event's task status is recorded; it is never hidden.
    """
    by_op: dict[str, list[dict]] = collections.defaultdict(list)
    unmapped: list[str] = []
    events_by_id: dict[str, dict] = {}
    for event in index.get("events", []):
        task_id = str(event.get("attempt", "")).split("/", 1)[0]
        row = task_index.get(task_id)
        enriched = {
            "id": event["id"],
            "kind": event.get("kind"),
            "epistemic_category": event.get("epistemic_category"),
            "attempt": event.get("attempt"),
            "logical_status": event.get("logical_status"),
            "task": task_id,
            "task_status": row["status"] if row else None,
            "event_op": row["op"] if row else None,
        }
        events_by_id[event["id"]] = enriched
        if row is None:
            unmapped.append(event["id"])
            continue
        by_op[row["op"]].append(enriched)

    diagnoses = index.get("diagnoses", [])
    edges = index.get("edges", [])
    negative = index.get("negative_knowledge", [])

    for cluster in clusters:
        op = cluster["op"]
        events = sorted(by_op.get(op, []), key=lambda item: item["id"])
        event_ids = {event["id"] for event in events}
        cluster_diagnoses = [
            {
                "id": item["id"],
                "kind": item.get("kind"),
                "confidence": item.get("confidence"),
                "relation": item.get("relation"),
                "of": item.get("of"),
            }
            for item in diagnoses
            if item.get("of") in event_ids
        ]
        cluster_edges = [
            {
                "id": item["id"],
                "kind": item.get("kind"),
                "status": item.get("status"),
                "from": item.get("from"),
                "to": item.get("to"),
                "meaning": item.get("meaning"),
                "evidence": item.get("evidence", []),
            }
            for item in edges
            if item.get("from") in event_ids or item.get("to") in event_ids
        ]
        established_resolved_by = [
            edge
            for edge in cluster_edges
            if edge["kind"] == "resolved_by"
            and edge["status"] == "established"
            and edge["from"] in event_ids
        ]
        cluster_negative = [
            {
                "id": item["id"],
                "kind": item.get("kind"),
                "authority": item.get("authority"),
                "statement": item.get("statement"),
                "domain": item.get("domain"),
                "may_exclude_in_its_domain": item.get("may_exclude_in_its_domain"),
                "attempts": item.get("attempts"),
                "scheduling_weight": item.get("scheduling_weight"),
                "events": item.get("events", []),
            }
            for item in negative
            if event_ids & set(item.get("events", []))
        ]
        certified = sum(
            1 for item in cluster_negative if item["may_exclude_in_its_domain"] is not False
        )
        if established_resolved_by:
            verdict = "established_resolution_available"
            statement = (
                "An established resolved_by edge connects recorded events in this cluster. "
                "That is a recorded mechanism, not a coverage change."
            )
        elif cluster_negative:
            verdict = "empirical_negative_knowledge_only"
            statement = (
                "Recorded failures are empirical negative knowledge only. "
                "may_exclude_in_its_domain is false: this is not an impossibility."
            )
        elif events:
            verdict = "empirical_events_only"
            statement = "Recorded failure events exist; none is an impossibility."
        else:
            verdict = "no_recorded_failure"
            statement = "No failure-store record mentions this cluster."
        cluster["failure_awareness"] = {
            "events": events,
            "diagnoses": sorted(cluster_diagnoses, key=lambda item: item["id"]),
            "edges": sorted(cluster_edges, key=lambda item: item["id"]),
            "negative_knowledge": sorted(cluster_negative, key=lambda item: item["id"]),
            "established_resolved_by": sorted(
                established_resolved_by, key=lambda item: item["id"]
            ),
            "certified_impossibilities": certified,
            "scheduler_inferred_impossibilities": 0,
            "verdict": verdict,
            "statement": statement,
        }
    return sorted(unmapped)


def rank_clusters(
    clusters: list[dict],
    priors: dict,
    priors_path: str,
    spread_provenance: str | None = None,
) -> list[dict]:
    """Score every cluster with S = P * G * R * V / (C + eps).

    ``spread_provenance`` lets a caller that aggregates above the op level
    describe how ``G`` was measured.  The formula and the rare-cluster quota
    are otherwise identical for operation clusters and capability clusters.
    """
    eps = float(priors["eps"]["value"])
    overrides = priors.get("overrides", {})
    spread_source = spread_provenance or (
        "measured:%s:distinct_families x distinct_architectures" % DEFAULT_COVERAGE
    )

    def prior_value(kind: str) -> tuple[float, str, dict]:
        entry = priors[kind]
        return float(entry["value"]), "prior:uncalibrated:%s#%s" % (priors_path, kind), entry

    for cluster in clusters:
        op = cluster["op"]
        values = {}
        provenance = {}
        sources = {}
        for kind in ("P", "C", "V"):
            default_value, default_source, default_entry = prior_value(kind)
            override = overrides.get(kind, {}).get(op)
            if override is None:
                values[kind] = default_value
                provenance[kind] = default_source
                sources[kind] = {
                    "value": default_value,
                    "label": PRIOR_LABEL,
                    "source": default_entry["source"],
                    "rationale": default_entry["rationale"],
                }
            else:
                values[kind] = float(override["value"])
                provenance[kind] = "prior:uncalibrated:%s#overrides.%s.%s" % (
                    priors_path,
                    kind,
                    op,
                )
                sources[kind] = {
                    "value": float(override["value"]),
                    "label": PRIOR_LABEL,
                    "source": override["source"],
                    "rationale": override["rationale"],
                }
        measured = cluster["measured"]
        R = int(measured["R"])
        G = int(measured["spread_G"])
        score = values["P"] * G * R * values["V"] / (values["C"] + eps)
        cluster["inputs"] = {
            "P": values["P"],
            "G": G,
            "R": R,
            "V": values["V"],
            "C": values["C"],
            "eps": eps,
        }
        cluster["provenance"] = {
            "P": provenance["P"],
            "G": spread_source,
            "R": "measured:%s:count of status=%s" % (DEFAULT_COVERAGE, UNSUPPORTED),
            "V": provenance["V"],
            "C": provenance["C"],
            "eps": "prior:uncalibrated:%s#eps" % priors_path,
        }
        cluster["labels"] = {
            "P": PRIOR_LABEL,
            "C": PRIOR_LABEL,
            "V": PRIOR_LABEL,
            "eps": PRIOR_LABEL,
            "G": "measured",
            "R": "measured",
        }
        cluster["prior_sources"] = sources
        cluster["eps_source"] = {
            "value": eps,
            "label": PRIOR_LABEL,
            "source": priors["eps"]["source"],
            "rationale": priors["eps"]["rationale"],
        }
        cluster["score"] = round(score, 12)
        cluster["score_display"] = "%.6f" % score

    ranking = sorted(
        clusters,
        key=lambda item: (
            -item["score"],
            -item["measured"]["R"],
            -item["measured"]["spread_G"],
            item["op"],
        ),
    )
    for rank, cluster in enumerate(ranking, start=1):
        cluster["rank"] = rank
    return ranking


def mark_rare(ranking: list[dict], rarity_fraction: float) -> int:
    """Mark the lowest-count clusters that make up the rarity fraction.

    Rare means measured task count in the lowest ``rarity_fraction`` of
    clusters, by count (ties included).  It is a frequency property, not a
    probability.
    """
    counts = sorted(cluster["measured"]["R"] for cluster in ranking)
    index = max(0, math.ceil(float(rarity_fraction) * len(counts)) - 1)
    threshold = counts[index]
    for cluster in ranking:
        cluster["rare"] = cluster["measured"]["R"] <= threshold
    return threshold


def select_shortlist(
    ranking: list[dict],
    budget: int,
    quota_fraction: float,
) -> dict:
    """Select ``budget`` clusters, reserving a quota for rare ones.

    The top ``budget - q`` by score are taken first.  ``q`` slots are then
    filled from rare clusters outside that base, in score order, so a cluster
    cannot be excluded by frequency alone.  Any leftover slot is filled by the
    next-ranked cluster.
    """
    budget = min(int(budget), len(ranking))
    if budget <= 0:
        return {
            "shortlist_size": 0,
            "quota_fraction": float(quota_fraction),
            "quota_slots": 0,
            "reserved_rare_slots": 0,
            "quota_satisfied": True,
            "entries": [],
        }
    q = int(math.floor(float(quota_fraction) * budget + 1e-12))
    if quota_fraction > 0 and q == 0:
        q = 1
    base_count = budget - q
    base = ranking[:base_count]
    reserved: list[dict] = []
    base_ids = {id(item) for item in base}
    reserved_ids: set[int] = set()

    for cluster in ranking[base_count:]:
        if len(reserved) >= q:
            break
        if cluster.get("rare") and id(cluster) not in base_ids:
            reserved.append(cluster)
            reserved_ids.add(id(cluster))
    rare_reserved = len(reserved)
    for cluster in ranking[base_count:]:
        if len(base) + len(reserved) >= budget:
            break
        if id(cluster) in base_ids or id(cluster) in reserved_ids:
            continue
        reserved.append(cluster)
        reserved_ids.add(id(cluster))

    entries = []
    for cluster in base:
        entries.append(
            {
                "rank": cluster["rank"],
                "cluster": cluster["cluster"],
                "score": cluster["score"],
                "rare": bool(cluster.get("rare")),
                "selection_reason": "score_rank",
            }
        )
    for cluster in reserved:
        reason = (
            "exploration_quota"
            if cluster.get("rare") and rare_reserved > 0 and id(cluster) in reserved_ids
            else "rank_fill"
        )
        if reason == "exploration_quota" and sum(
            1 for entry in entries if entry["selection_reason"] == "exploration_quota"
        ) >= rare_reserved:
            reason = "rank_fill"
        entries.append(
            {
                "rank": cluster["rank"],
                "cluster": cluster["cluster"],
                "score": cluster["score"],
                "rare": bool(cluster.get("rare")),
                "selection_reason": reason,
            }
        )
    rare_in_shortlist = sum(1 for entry in entries if entry["rare"])
    quota_satisfied = rare_in_shortlist >= min(q, sum(1 for item in ranking if item.get("rare")))
    return {
        "shortlist_size": budget,
        "quota_fraction": float(quota_fraction),
        "quota_slots": q,
        "reserved_rare_slots": rare_reserved,
        "rare_in_shortlist": rare_in_shortlist,
        "quota_satisfied": quota_satisfied,
        "entries": entries,
    }


def _crosscheck_counts(
    rows: list[dict[str, str]],
    summary: dict,
    by_op: dict[str, dict[str, int]] | None,
    by_family: dict[str, dict[str, int]] | None,
) -> dict:
    unsupported = [row for row in rows if row["status"] == UNSUPPORTED]
    computed = {
        "total": len(rows),
        "unsupported": len(unsupported),
        "arm": sum(1 for row in rows if row["arch"] == "arm"),
        "x86": sum(1 for row in rows if row["arch"] == "x86"),
        "by_arch_unsupported": {
            "arm": sum(1 for row in unsupported if row["arch"] == "arm"),
            "x86": sum(1 for row in unsupported if row["arch"] == "x86"),
        },
    }
    if summary.get("total") != computed["total"]:
        raise Refusal(
            "coverage-summary total %r != %d rows in coverage.csv"
            % (summary.get("total"), computed["total"])
        )
    if summary.get("unsupported") != computed["unsupported"]:
        raise Refusal(
            "coverage-summary unsupported %r != %d computed"
            % (summary.get("unsupported"), computed["unsupported"])
        )
    for arch in ("arm", "x86"):
        expected = summary.get("by_arch", {}).get(arch, {}).get("unsupported")
        if expected is not None and expected != computed["by_arch_unsupported"][arch]:
            raise Refusal(
                "coverage-summary by_arch.%s.unsupported %r != %d computed"
                % (arch, expected, computed["by_arch_unsupported"][arch])
            )
    op_computed = collections.Counter(row["op"] for row in unsupported)
    if by_op is not None:
        for op, counts in by_op.items():
            if counts.get("unsupported") != op_computed.get(op, 0):
                raise Refusal(
                    "coverage-by-op.csv %s unsupported %r != %d computed"
                    % (op, counts.get("unsupported"), op_computed.get(op, 0))
                )
        nonzero_ops = {op for op, item in by_op.items() if item.get("unsupported", 0) > 0}
        if nonzero_ops != set(op_computed):
            raise Refusal("coverage-by-op.csv op set disagrees with coverage.csv")
    family_computed = collections.Counter(row["family"] for row in unsupported)
    if by_family is not None:
        for family, counts in by_family.items():
            if counts.get("unsupported") != family_computed.get(family, 0):
                raise Refusal(
                    "coverage-by-family.csv %r unsupported %r != %d computed"
                    % (family, counts.get("unsupported"), family_computed.get(family, 0))
                )
        nonzero_families = {
            family for family, item in by_family.items() if item.get("unsupported", 0) > 0
        }
        if nonzero_families != set(family_computed):
            raise Refusal("coverage-by-family.csv family set disagrees with coverage.csv")
    return computed


def build_schedule(
    coverage_path: Path,
    summary_path: Path,
    by_op_path: Path,
    by_family_path: Path,
    failures_path: Path,
    priors_path: Path,
    command: str,
    shortlist_size: int | None = None,
    quota_fraction: float | None = None,
    capabilities_path: Path | None = None,
) -> dict:
    rows = read_coverage(coverage_path)
    summary = read_json(summary_path)
    by_op = _read_counts_csv(by_op_path, "op") if by_op_path.is_file() else None
    by_family = _read_counts_csv(by_family_path, "family") if by_family_path.is_file() else None
    crosscheck = _crosscheck_counts(rows, summary, by_op, by_family)

    priors = load_priors(priors_path)
    selection_params = priors["selection"]
    budget = int(selection_params["shortlist_size"] if shortlist_size is None else shortlist_size)
    quota = float(selection_params["quota_fraction"] if quota_fraction is None else quota_fraction)
    if not 0.0 <= quota <= 1.0:
        raise Refusal("quota_fraction must be in [0, 1]")

    failure_index, failure_records = load_failure_store(failures_path)
    counts = failure_index.get("counts", {})

    task_index = {row["task"]: row for row in rows}
    clusters = build_clusters(rows)
    ranking = rank_clusters(clusters, priors, str(priors_path))
    rarity_threshold = mark_rare(ranking, float(selection_params["rarity_fraction"]))
    selection = select_shortlist(ranking, budget, quota)
    family_subclusters = build_family_subclusters(rows)
    unmapped = annotate_failures(ranking, failure_index, task_index)

    # Cluster reordering after ranking must not lose the selection mapping:
    # selection entries carry cluster names; enrich them from the ranking.
    by_name = {cluster["cluster"]: cluster for cluster in ranking}
    for entry in selection["entries"]:
        cluster = by_name[entry["cluster"]]
        entry["blocked_tasks"] = cluster["measured"]["R"]
        entry["spread_G"] = cluster["measured"]["spread_G"]
        entry["inputs"] = dict(cluster["inputs"])
        entry["provenance"] = dict(cluster["provenance"])
        entry["labels"] = dict(cluster["labels"])

    # Capability-level view: a declared map above the op level, scored with the
    # same formula and the same rare-cluster quota.  Both rankings are kept.
    capability_path = (
        Path(DEFAULT_CAPABILITIES) if capabilities_path is None else Path(capabilities_path)
    )
    capability_map = load_capabilities(capability_path)
    capability_clusters, unmapped_capabilities = build_capability_clusters(
        rows, capability_map
    )
    capability_ranking = rank_clusters(
        capability_clusters,
        priors,
        str(priors_path),
        spread_provenance=(
            "measured:%s:distinct_ops x distinct_families x distinct_architectures"
            % DEFAULT_COVERAGE
        ),
    )
    capability_threshold = mark_rare(
        capability_ranking, float(selection_params["rarity_fraction"])
    )
    capability_selection = select_shortlist(capability_ranking, budget, quota)
    aggregate_capability_failures(capability_ranking, ranking)
    capability_hypergraph = build_capability_hypergraph(
        capability_map, capability_ranking
    )

    capability_by_name = {
        cluster["cluster"]: cluster for cluster in capability_ranking
    }
    for entry in capability_selection["entries"]:
        cluster = capability_by_name[entry["cluster"]]
        entry["blocked_tasks"] = cluster["measured"]["R"]
        entry["distinct_ops"] = cluster["measured"]["distinct_ops"]
        entry["spread_G"] = cluster["measured"]["spread_G"]
        entry["inputs"] = dict(cluster["inputs"])
        entry["provenance"] = dict(cluster["provenance"])
        entry["labels"] = dict(cluster["labels"])

    capability_mapped_task_sum = sum(
        cluster["measured"]["R"] for cluster in capability_ranking
    )
    capability_unmapped_task_sum = sum(
        item["blocked_tasks"] for item in unmapped_capabilities
    )
    capability_mapped_op_count = sum(
        len(cluster["ops"]) for cluster in capability_ranking
    )
    capability_unmapped_op_count = len(unmapped_capabilities)
    if (
        capability_mapped_task_sum + capability_unmapped_task_sum
        != crosscheck["unsupported"]
    ):
        raise Refusal(
            "capability map accounts for %d tasks but coverage has %d unsupported"
            % (
                capability_mapped_task_sum + capability_unmapped_task_sum,
                crosscheck["unsupported"],
            )
        )
    if capability_mapped_op_count + capability_unmapped_op_count != len(ranking):
        raise Refusal(
            "capability map accounts for %d ops but the op ranking has %d"
            % (
                capability_mapped_op_count + capability_unmapped_op_count,
                len(ranking),
            )
        )

    events = failure_index.get("events", [])
    links = failure_index.get("edges", [])
    negative = failure_index.get("negative_knowledge", [])
    certified_from_store = int(counts.get("certified_impossibilities", 0))
    certified_from_records = sum(
        1 for item in negative if item.get("may_exclude_in_its_domain") is True
    )
    if certified_from_store != certified_from_records:
        raise Refusal(
            "failure index counts.certified_impossibilities=%d but records report %d"
            % (certified_from_store, certified_from_records)
        )
    clusters_with_events = [
        cluster["cluster"]
        for cluster in ranking
        if cluster["failure_awareness"]["events"]
    ]

    inputs = {}
    for name, path in (
        ("coverage", coverage_path),
        ("coverage_summary", summary_path),
        ("priors", priors_path),
        ("capability_map", capability_path),
        ("failure_index", failures_path / "index.json"),
    ):
        inputs[name] = {
            "path": str(path),
            "sha256": sha256_file(path),
            "bytes": path.stat().st_size,
        }
    for name, path in (("coverage_by_op", by_op_path), ("coverage_by_family", by_family_path)):
        if path.is_file():
            inputs[name] = {
                "path": str(path),
                "sha256": sha256_file(path),
                "bytes": path.stat().st_size,
            }
    store_hasher = hashlib.sha256()
    for record_id in sorted(failure_records):
        store_hasher.update(record_id.encode("ascii"))
        store_hasher.update(b"\n")
    inputs["failure_store"] = {
        "path": str(failures_path),
        "records": len(failure_records),
        "records_digest": store_hasher.hexdigest(),
    }

    schedule = {
        "schema": SCHEMA,
        "command": command,
        "advisory_only": True,
        "changes_coverage": False,
        "admits_proofs": False,
        "formula": FORMULA,
        "labels": {
            "measured": ["G", "R", "blocked_tasks", "family_spread", "architecture_spread"],
            "uncalibrated_prior": ["P", "C", "V", "eps"],
            "note": "No number labelled uncalibrated_prior is a measurement.",
        },
        "priors": {
            "path": str(priors_path),
            "label": PRIOR_LABEL,
            "uncalibrated": True,
            "P": priors["P"],
            "C": priors["C"],
            "V": priors["V"],
            "eps": priors["eps"],
            "overrides": priors.get("overrides", {}),
            "selection": selection_params,
        },
        "inputs": inputs,
        "counts": {
            "coverage_rows": crosscheck["total"],
            "unsupported": crosscheck["unsupported"],
            "official_accepted": sum(
                1 for row in rows if row["status"] == "official_accepted"
            ),
            "by_arch": {
                "arm": {
                    "unsupported": crosscheck["by_arch_unsupported"]["arm"],
                    "rows": crosscheck["arm"],
                },
                "x86": {
                    "unsupported": crosscheck["by_arch_unsupported"]["x86"],
                    "rows": crosscheck["x86"],
                },
            },
            "unsupported_by_op_clusters": len(ranking),
            "unsupported_by_op_family_subclusters": len(family_subclusters),
            "family_subcluster_task_sum": sum(
                item["blocked_tasks"] for item in family_subclusters
            ),
            "cluster_task_sum": sum(cluster["blocked_tasks"] for cluster in ranking),
            "distinct_architectures": len({row["arch"] for row in rows}),
            "empty_family_tasks": sum(1 for row in rows if row["status"] == UNSUPPORTED and not row["family"]),
        },
        "failure_summary": {
            "events": len(events),
            "diagnoses": len(failure_index.get("diagnoses", [])),
            "links": len(links),
            "links_established": sum(1 for item in links if item.get("status") == "established"),
            "negative_knowledge": len(negative),
            "established_resolved_by": sum(
                1
                for item in links
                if item.get("kind") == "resolved_by" and item.get("status") == "established"
            ),
            "certified_impossibilities": certified_from_store,
            "scheduler_inferred_impossibilities": 0,
            "clusters_with_events": clusters_with_events,
            "unmapped_events": unmapped,
            "statement": (
                "Counts are copied from the failure store index and rechecked against "
                "its content-addressed records. Empirical failures are not impossibilities: "
                "negative knowledge with may_exclude_in_its_domain=false never excludes a "
                "cluster. The scheduler infers zero impossibilities."
            ),
        },
        "rarity": {
            "rarity_fraction": float(selection_params["rarity_fraction"]),
            "count_threshold": rarity_threshold,
            "rare_clusters": [cluster["cluster"] for cluster in ranking if cluster["rare"]],
        },
        "selection": selection,
        "clusters": ranking,
        "family_subclusters": family_subclusters,
        "capability_map": {
            "path": str(capability_path),
            "schema": capability_map["schema"],
            "label": capability_map["label"],
            "note": capability_map.get("note", ""),
            "sources": capability_map.get("sources", []),
            "capabilities": capability_map["capabilities"],
            "unmapped": [
                {
                    "op": item["op"],
                    "reason": item["reason"],
                    "blocked_tasks": item["blocked_tasks"],
                }
                for item in unmapped_capabilities
            ],
            "mapped_operations": capability_mapped_op_count,
            "unmapped_operations": capability_unmapped_op_count,
            "mapped_tasks": capability_mapped_task_sum,
            "unmapped_tasks": capability_unmapped_task_sum,
            "reconciles_to_unsupported": True,
        },
        "capability_counts": {
            "capabilities": len(capability_ranking),
            "capability_task_sum": capability_mapped_task_sum,
            "unmapped_operation_count": capability_unmapped_op_count,
            "unmapped_task_sum": capability_unmapped_task_sum,
            "total_task_sum": capability_mapped_task_sum + capability_unmapped_task_sum,
            "unsupported": crosscheck["unsupported"],
        },
        "capability_rarity": {
            "rarity_fraction": float(selection_params["rarity_fraction"]),
            "count_threshold": capability_threshold,
            "rare_capabilities": [
                cluster["cluster"] for cluster in capability_ranking if cluster["rare"]
            ],
        },
        "capability_selection": capability_selection,
        "capability_clusters": capability_ranking,
        "capability_hypergraph": capability_hypergraph,
    }
    return schedule


def canonical_json(schedule: dict) -> bytes:
    return (
        json.dumps(schedule, indent=2, sort_keys=True, ensure_ascii=False) + "\n"
    ).encode("utf-8")


def render_capability_section(schedule: dict, json_path: Path) -> list[str]:
    """Render the capability-level ranking that accompanies the op ranking."""
    capmap = schedule["capability_map"]
    capcounts = schedule["capability_counts"]
    caprarity = schedule["capability_rarity"]
    capselection = schedule["capability_selection"]
    clusters = schedule["capability_clusters"]
    lines = []
    lines.append("## 2b. Capability-level ranking (T11.87.4)")
    lines.append("")
    lines.append(
        "The capability map is declared in `%s` (schema `%s`, label `%s`). "
        "It groups the unsupported operations into mathematical capabilities. "
        "An operation is assigned only where the map records a `source` and "
        "`rationale`; an operation whose name does not identify one mathematical "
        "capability is listed as `unmapped` with a reason and is not scored. "
        "Both rankings are emitted in `%s`."
        % (capmap["path"], capmap["schema"], capmap["label"], json_path)
    )
    lines.append("")
    lines.append("| Quantity | Value |")
    lines.append("|---|---:|")
    lines.append("| Capabilities | %d |" % capcounts["capabilities"])
    lines.append("| Mapped operations | %d |" % capmap["mapped_operations"])
    lines.append(
        "| Unmapped operations (explicit) | %d |" % capmap["unmapped_operations"]
    )
    lines.append("| Mapped tasks | %d |" % capmap["mapped_tasks"])
    lines.append("| Unmapped tasks | %d |" % capmap["unmapped_tasks"])
    lines.append("| Total tasks | %d |" % capcounts["total_task_sum"])
    lines.append("| Unsupported tasks | %d |" % capcounts["unsupported"])
    lines.append("")
    lines.append(
        "Reconciliation: mapped tasks **%d** + unmapped tasks **%d** = **%d**, "
        "equal to the unsupported total **%d** (checked at load time)."
        % (
            capmap["mapped_tasks"],
            capmap["unmapped_tasks"],
            capcounts["total_task_sum"],
            capcounts["unsupported"],
        )
    )
    lines.append("")
    lines.append("### Declared capability map")
    lines.append("")
    lines.append("| capability | ops | source | rationale |")
    lines.append("|---|---|---|---|")
    for name in sorted(capmap["capabilities"]):
        entry = capmap["capabilities"][name]
        lines.append(
            "| `%s` | %s | %s | %s |"
            % (
                name,
                ", ".join("`%s`" % op for op in entry["ops"]),
                entry["source"],
                entry["rationale"],
            )
        )
    for item in capmap["unmapped"]:
        lines.append(
            "| `unmapped` | `%s` (%d task(s)) | — | %s |"
            % (item["op"], item["blocked_tasks"], item["reason"])
        )
    lines.append("")
    lines.append("### Top 10 capabilities by score")
    lines.append("")
    lines.append(
        "| rank | capability | R | ops | families | archs | G | P | C | V | Score | rare | failure verdict |"
    )
    lines.append("|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---|")
    for cluster in clusters[:10]:
        measured = cluster["measured"]
        inputs = cluster["inputs"]
        lines.append(
            "| %d | `%s` | %d | %d | %d | %d | %d | %s | %s | %s | %.6f | %s | %s |"
            % (
                cluster["rank"],
                cluster["cluster"],
                measured["R"],
                measured["distinct_ops"],
                measured["family_spread"],
                measured["architecture_spread"],
                measured["spread_G"],
                inputs["P"],
                inputs["C"],
                inputs["V"],
                cluster["score"],
                str(cluster["rare"]).lower(),
                cluster["failure_awareness"]["verdict"],
            )
        )
    lines.append("")
    lines.append(
        "`G` at capability level is measured as `distinct_ops x distinct_families x "
        "distinct_architectures`; `R` is the blocked task count. `P`, `C`, `V` and "
        "`eps` are the same **%s** values used by the operation ranking." % PRIOR_LABEL
    )
    lines.append("")
    lines.append("### Capability exploration quota")
    lines.append("")
    lines.append(
        "The same quota is reused: rare capabilities are those at or below **%d** "
        "tasks (the lowest %.0f%% by count; ties included: %d capabilities). The "
        "shortlist is **%d** with **%.0f%% = %d** reserved slot(s)."
        % (
            caprarity["count_threshold"],
            100.0 * caprarity["rarity_fraction"],
            len(caprarity["rare_capabilities"]),
            capselection["shortlist_size"],
            100.0 * capselection["quota_fraction"],
            capselection["quota_slots"],
        )
    )
    lines.append("")
    lines.append(
        "Result: %d rare slot(s) reserved; %d rare capabilities in the shortlist; "
        "quota satisfied: **%s**."
        % (
            capselection["reserved_rare_slots"],
            capselection["rare_in_shortlist"],
            str(capselection["quota_satisfied"]).lower(),
        )
    )
    lines.append("")
    lines.append("| # | Capability | rank | R | G | score | rare | reason |")
    lines.append("|---:|---|---:|---:|---:|---:|---|---|")
    for number, entry in enumerate(capselection["entries"], start=1):
        lines.append(
            "| %d | `%s` | %d | %d | %d | %.6f | %s | %s |"
            % (
                number,
                entry["cluster"],
                entry["rank"],
                entry["blocked_tasks"],
                entry["spread_G"],
                entry["score"],
                str(entry["rare"]).lower(),
                entry["selection_reason"],
            )
        )
    lines.append("")
    lines.append("### Full capability ranking (all %d capabilities)" % len(clusters))
    lines.append("")
    lines.append(
        "| rank | capability | R | ops | families | architectures | arch_n | G | P | C | V | eps | Score | rare |"
    )
    lines.append("|---:|---|---:|---:|---:|---|---:|---:|---:|---:|---:|---|---:|---|")
    for cluster in clusters:
        measured = cluster["measured"]
        inputs = cluster["inputs"]
        lines.append(
            "| %d | `%s` | %d | %d | %d | %s | %d | %d | %s | %s | %s | %s | %.6f | %s |"
            % (
                cluster["rank"],
                cluster["cluster"],
                measured["R"],
                measured["distinct_ops"],
                measured["family_spread"],
                ", ".join(measured["distinct_architectures"]),
                measured["architecture_spread"],
                measured["spread_G"],
                inputs["P"],
                inputs["C"],
                inputs["V"],
                inputs["eps"],
                cluster["score"],
                str(cluster["rare"]).lower(),
            )
        )
    lines.append("")
    lines.append(
        "Every capability row's `P`, `C`, `V` and `eps` carry the **%s** label. "
        "`R`, `distinct_ops`, `family_spread`, `architecture_spread` and `G` are "
        "measured from `coverage.csv`. No capability is removed because of an "
        "empirical failure; `scheduler_inferred_impossibilities` is 0 for every "
        "capability." % PRIOR_LABEL
    )
    lines.append("")
    return lines


def render_hypergraph_markdown(
    hypergraph: dict, json_path: Path, json_sha: str
) -> str:
    """Render the declared prerequisite hypergraph and both leverage rankings."""
    counts = hypergraph["counts"]
    leverage = hypergraph["leverage"]
    rankings = hypergraph["rankings"]
    lines = []
    lines.append("# XCII.499 — declared capability prerequisite hypergraph")
    lines.append("")
    lines.append(
        "- **Generated file.** `%s` and this document are emitted by the scheduler; "
        "neither is hand-edited." % json_path
    )
    lines.append(
        "- **Label.** `%s`. The prerequisite edges are **declared**, not measured; "
        "this is a hypothesis about what each capability requires, not a causal graph."
        % hypergraph["label"]
    )
    lines.append(
        "- **Status.** Advisory only. It changes no coverage, admits no proof, and "
        "infers zero impossibilities. The priors in the score ranking remain "
        "**uncalibrated**."
    )
    lines.append("")
    lines.append("## Reproduce")
    lines.append("")
    lines.append("```")
    lines.append("python3 dev/research_scheduler/schedule.py --hypergraph")
    lines.append("```")
    lines.append("")
    lines.append("Content hash of `%s`:" % json_path)
    lines.append("")
    lines.append("```")
    lines.append("sha256(%s) = %s" % (json_path, json_sha))
    lines.append("```")
    lines.append("")
    lines.append("## 1. Declared prerequisite edges")
    lines.append("")
    lines.append(
        "Each edge is a directed declaration: the *dependent* capability requires "
        "the *prerequisite* capability. %d edge(s) across %d capabilities; %d "
        "capabilit(ies) declare no prerequisite."
        % (
            counts["declared_edges"],
            counts["capabilities"],
            len(counts["capabilities_without_prerequisites"]),
        )
    )
    lines.append("")
    lines.append("| prerequisite | dependent | kind |")
    lines.append("|---|---|---|")
    for edge in hypergraph["edges"]:
        lines.append(
            "| `%s` | `%s` | %s |"
            % (edge["prerequisite"], edge["dependent"], edge["kind"])
        )
    lines.append("")
    lines.append(
        "Capabilities with no declared prerequisite: %s."
        % (
            ", ".join(
                "`%s`" % name
                for name in counts["capabilities_without_prerequisites"]
            )
            or "—"
        )
    )
    lines.append("")
    lines.append("## 2. Shared leverage per capability")
    lines.append("")
    lines.append(
        "Primary `R` is the capability's own blocked task count. *Shared leverage* "
        "is every task in the capability and in every capability that requires it "
        "directly or transitively through the declared edges. Leverage sets overlap, "
        "so they do not sum to a total; the primary task total across capabilities is "
        "**%d** (all of them, disjoint)." % counts["primary_task_total"]
    )
    lines.append("")
    lines.append(
        "| capability | primary R | declared prerequisites | direct dependents | "
        "transitive dependents | shared leverage tasks | leverage families | leverage archs |"
    )
    lines.append("|---|---:|---|---:|---:|---:|---:|---:|")
    ordered = sorted(
        leverage.values(),
        key=lambda row: (-row["shared_leverage_tasks"], row["capability"]),
    )
    for row in ordered:
        lines.append(
            "| `%s` | %d | %s | %d | %d | %d | %d | %d |"
            % (
                row["capability"],
                row["primary_blocked_tasks"],
                ", ".join("`%s`" % p for p in row["declared_prerequisites"]) or "—",
                len(row["direct_dependents"]),
                len(row["transitive_dependents"]),
                row["shared_leverage_tasks"],
                row["shared_leverage_distinct_operation_families"],
                row["shared_leverage_distinct_architectures"],
            )
        )
    lines.append("")
    lines.append("## 3. Primary ranking (existing, unchanged)")
    lines.append("")
    lines.append(
        "This is the existing capability ranking by score `S`; the hypergraph does "
        "not replace it. It is reproduced here only for comparison."
    )
    lines.append("")
    lines.append("| rank | capability | primary R | score |")
    lines.append("|---:|---|---:|---:|")
    for entry in rankings["primary"]["entries"]:
        lines.append(
            "| %d | `%s` | %d | %.6f |"
            % (
                entry["rank"],
                entry["capability"],
                entry["primary_blocked_tasks"],
                entry["score"],
            )
        )
    lines.append("")
    lines.append("## 4. Primary count ranking")
    lines.append("")
    lines.append("Ordered by the capability's own blocked task count (primary `R`).")
    lines.append("")
    lines.append("| rank | capability | primary R |")
    lines.append("|---:|---|---:|")
    for entry in rankings["primary_count"]["entries"]:
        lines.append(
            "| %d | `%s` | %d |"
            % (
                entry["rank"],
                entry["capability"],
                entry["primary_blocked_tasks"],
            )
        )
    lines.append("")
    lines.append("## 5. Shared-leverage ranking (transitive)")
    lines.append("")
    lines.append(
        "Ordered by shared-leverage tasks through the declared prerequisite edges. "
        "This ranking is labelled separately from the primary ranking."
    )
    lines.append("")
    lines.append(
        "| rank | capability | shared leverage tasks | primary R | transitive dependents |"
    )
    lines.append("|---:|---|---:|---:|---:|")
    for entry in rankings["shared_leverage"]["entries"]:
        lines.append(
            "| %d | `%s` | %d | %d | %d |"
            % (
                entry["rank"],
                entry["capability"],
                entry["shared_leverage_tasks"],
                entry["primary_blocked_tasks"],
                entry["transitive_dependents"],
            )
        )
    lines.append("")
    lines.append(
        "Top shared leverage: `%s` with **%d** tasks (declared, not measured)."
        % (hypergraph["top_shared_leverage"], counts["top_shared_leverage_tasks"])
    )
    lines.append("")
    lines.append("## 6. Counts")
    lines.append("")
    lines.append("| Quantity | Value |")
    lines.append("|---|---:|")
    lines.append("| Capabilities | %d |" % counts["capabilities"])
    lines.append("| Declared prerequisite edges | %d |" % counts["declared_edges"])
    lines.append(
        "| Capabilities without prerequisites | %d |"
        % len(counts["capabilities_without_prerequisites"])
    )
    lines.append("| Primary task total | %d |" % counts["primary_task_total"])
    lines.append(
        "| Top shared-leverage tasks | %d |" % counts["top_shared_leverage_tasks"]
    )
    lines.append("")
    lines.append("## 7. Boundary")
    lines.append("")
    lines.append(
        "The prerequisite map is **declared**, not measured: it is a reviewable "
        "hypothesis, not a causal graph, and no experiment establishes an edge. "
        "Shared leverage is a property of the declaration, not of the code. The "
        "score ranking's `P`, `C`, `V` and `eps` remain **uncalibrated priors**. "
        "No `src/**`, `Cargo.toml`, `TODO.md`, top-level `README.md`, `CLAIMS.md`, "
        "evidence or frozen file is read for writes or changed. No network, cargo "
        "or HOL run is involved."
    )
    lines.append("")
    return "\n".join(lines)


def _md_cell(text: str) -> str:
    """Escape a cell for a Markdown table deterministically."""
    return " ".join(str(text).split()).replace("|", "\\|")


def render_refusal_graph_markdown(
    graph: dict, json_path: Path, json_sha: str
) -> str:
    """Render the declared refusal-to-capability graph deterministically."""
    counts = graph["counts"]
    rules = graph["refusal_map"]["rules"]
    lines = []
    lines.append("# XCII.508 — sealed refusals in the declared capability dependency graph")
    lines.append("")
    lines.append(
        "- **Generated file.** `%s` and this document are emitted by the "
        "scheduler; neither is hand-edited." % json_path
    )
    lines.append(
        "- **Label.** `%s`. The refusal-to-capability map is **declared, not "
        "measured**: it is a reviewable hypothesis, not evidence that a capability "
        "closes a refusal." % graph["refusal_map"]["label"]
    )
    lines.append(
        "- **Status.** Diagnostics only. It changes no coverage, admits no proof "
        "and infers zero impossibilities. The pilot remains **%s**."
        % graph["pilot_outcome"]
    )
    lines.append("")
    lines.append("## Reproduce")
    lines.append("")
    lines.append("```")
    lines.append(
        graph["command"]
        or "python3 dev/research_scheduler/schedule.py --refusal-graph"
    )
    lines.append("```")
    lines.append("")
    lines.append("Content hash of `%s`:" % json_path)
    lines.append("")
    lines.append("```")
    lines.append("sha256(%s) = %s" % (json_path, json_sha))
    lines.append("```")
    lines.append("")

    lines.append("## 1. Declared refusal-to-capability rules")
    lines.append("")
    lines.append(
        "Each rule matches on the refusal's reported `stage` and a fixed set of "
        "substrings of its verbatim reason. A registry rule resolves the refused "
        "task's operation through `capabilities.json`; an operation not declared "
        "there is left `unmapped`, never guessed."
    )
    lines.append("")
    lines.append("| rule | stage | reason contains | mapping | rationale |")
    lines.append("|---|---|---|---|---|")
    for rule in rules:
        if rule.get("resolve") == "operation":
            mapping = "operation -> `capabilities.json`"
        else:
            mapping = "`%s`" % rule["capability"]
        lines.append(
            "| `%s` | `%s` | %s | %s | %s |"
            % (
                rule["id"],
                rule["stage"],
                ", ".join("`%s`" % token for token in rule["reason_contains"]),
                mapping,
                _md_cell(rule["rationale"]),
            )
        )
    lines.append("")

    lines.append("## 2. The %d sealed refusals, mapped exactly once" % counts["sealed_refusals"])
    lines.append("")
    lines.append("| task | stage | capability | mapping basis | reason (verbatim) |")
    lines.append("|---|---|---|---|---|")
    for record in graph["refusals"]:
        capability = record["capability"]
        if capability == UNMAPPED_CAPABILITY:
            capability_cell = "`unmapped`"
        else:
            capability_cell = "`%s`" % capability
        lines.append(
            "| `%s` | `%s` | %s | %s | %s |"
            % (
                record["task"],
                record["stage"],
                capability_cell,
                _md_cell(record["mapping_basis"]),
                _md_cell(record["reason"]),
            )
        )
    lines.append("")

    lines.append("## 3. Per-capability gaps (declared, not measured)")
    lines.append("")
    lines.append(
        "*Declared unsupported tasks unlocked* is the scheduler's primary `R` for "
        "the capability (its own declared blocked tasks). *Shared leverage* is the "
        "count from the declared prerequisite hypergraph and overlaps between "
        "capabilities, so leverage sets do not sum to a total."
    )
    lines.append("")
    lines.append(
        "| capability | sealed refusals | declared unsupported tasks unlocked | shared leverage tasks | declared prerequisites |"
    )
    lines.append("|---|---:|---:|---:|---|")
    for gap in graph["capability_gaps"]:
        prereqs = gap["declared_prerequisites"]
        prereq_cell = ", ".join("`%s`" % item for item in prereqs) if prereqs else "—"
        lines.append(
            "| `%s` | %d | %d | %d | %s |"
            % (
                gap["capability"],
                gap["sealed_refusal_count"],
                gap["declared_unsupported_tasks_unlocked"],
                gap["declared_shared_leverage_tasks"],
                prereq_cell,
            )
        )
    lines.append("")

    lines.append("## 4. Unmapped refusals")
    lines.append("")
    if graph["unmapped_refusals"]:
        lines.append("| task | stage | why unmapped |")
        lines.append("|---|---|---|")
        for item in graph["unmapped_refusals"]:
            lines.append(
                "| `%s` | `%s` | %s |"
                % (item["task"], item["stage"], _md_cell(item["why"]))
            )
    else:
        lines.append(
            "None. Every sealed refusal resolves to a declared capability; no "
            "refusal is guessed and none is left unresolved."
        )
    lines.append("")

    lines.append("## 5. Counts and reconciliation")
    lines.append("")
    lines.append("| Quantity | Value |")
    lines.append("|---|---:|")
    lines.append("| Sealed refusals | %d |" % counts["sealed_refusals"])
    lines.append("| Mapped refusals | %d |" % counts["mapped_refusals"])
    lines.append("| Unmapped refusals | %d |" % counts["unmapped_refusals"])
    lines.append(
        "| Distinct refusal tasks | %d |" % counts["distinct_refusal_tasks"]
    )
    lines.append(
        "| Accounted exactly once | %s |"
        % ("yes" if counts["refusals_accounted_exactly_once"] else "no")
    )
    lines.append("| Capabilities touched | %d |" % counts["capabilities_touched"])
    lines.append(
        "| Declared unlocked task total (disjoint subset) | %d |"
        % counts["declared_unlocked_task_total"]
    )
    lines.append(
        "| Scheduler unsupported total | %d |" % counts["scheduler_unsupported"]
    )
    lines.append(
        "| Capability-mapped tasks | %d |" % counts["capability_mapped_tasks"]
    )
    lines.append(
        "| Capability-unmapped tasks | %d |" % counts["capability_unmapped_tasks"]
    )
    lines.append(
        "| Mapped + unmapped | %d |" % counts["capability_mapped_plus_unmapped"]
    )
    lines.append(
        "| Reconciles to scheduler unsupported | %s |"
        % ("yes" if counts["reconciles_to_scheduler_unsupported"] else "no")
    )
    lines.append("")
    lines.append(
        "The reconciliation is the scheduler's own declared mapping: "
        "%d capability-mapped tasks plus %d unmapped task(s) equal the %d "
        "unsupported benchmark tasks. The %d unlocked tasks above are the subset "
        "covered by the capabilities the sealed refusals touch; they are not "
        "claims that those tasks would be proved."
        % (
            counts["capability_mapped_tasks"],
            counts["capability_unmapped_tasks"],
            counts["scheduler_unsupported"],
            counts["declared_unlocked_task_total"],
        )
    )
    lines.append("")

    boundary = graph["lifecycle_boundary"]
    lines.append("## 6. Lifecycle boundary (T11.90.9)")
    lines.append("")
    lines.append(boundary["statement"])
    lines.append("")
    lines.append("| boundary | state |")
    lines.append("|---|---|")
    lines.append("| `dev/assurance_lifecycle` role | development model |")
    lines.append(
        "| second admission authority | no (`not_a_second_admission_authority=%s`) |"
        % str(boundary["not_a_second_admission_authority"]).lower()
    )
    lines.append(
        "| production admission | %s |" % boundary["production_admission"]
    )
    lines.append(
        "| competing source of assurance truth | forbidden "
        "(`must_not_be_connected_as_a_competing_source=%s`) |"
        % str(boundary["must_not_be_connected_as_a_competing_source"]).lower()
    )
    lines.append("")

    lines.append("## 7. Honest label")
    lines.append("")
    lines.append(
        "The refusal-to-capability map and every per-capability count here are "
        "**declared, not measured**. No experiment establishes that implementing "
        "a capability closes a refusal, and no proof is claimed. This is "
        "diagnostics only; the sealed pilot remains 0/12. No `src/**`, "
        "`Cargo.toml`, `TODO.md`, top-level `README.md`, `CLAIMS.md`, evidence or "
        "frozen file is changed. No network, cargo or HOL run is involved."
    )
    lines.append("")
    return "\n".join(lines)


def render_markdown(schedule: dict, json_path: Path, json_sha: str) -> str:
    counts = schedule["counts"]
    failure = schedule["failure_summary"]
    rarity = schedule["rarity"]
    selection = schedule["selection"]
    lines = []
    lines.append("# XCII.472 — deterministic research scheduler (T11.81.9 / T11.86.3.3–.5)")
    lines.append("")
    lines.append(
        "- **Generated file.** This document and `%s` are emitted by the scheduler; "
        "neither is hand-edited." % json_path
    )
    lines.append(
        "- **Status.** Development tool, advisory only. It does **not** change coverage, "
        "does **not** admit a proof, and infers **zero** certified impossibilities."
    )
    lines.append("- **Inputs.** Measured coverage CSV and failure store; every prior is labelled **uncalibrated prior**.")
    lines.append("")
    lines.append("## Reproduce")
    lines.append("")
    lines.append("```")
    lines.append(schedule["command"])
    lines.append("```")
    lines.append("")
    lines.append("Content hash of `%s`:" % json_path)
    lines.append("")
    lines.append("```")
    lines.append("sha256(%s) = %s" % (json_path, json_sha))
    lines.append("```")
    lines.append("")
    lines.append("## 1. Formula and labels")
    lines.append("")
    lines.append("```text")
    lines.append("S = P * G * R * V / (C + eps)")
    lines.append("```")
    lines.append("")
    lines.append(
        "`R` is measured (unsupported tasks in the cluster). `G` is measured "
        "(`distinct families x distinct architectures`). `P`, `C`, `V` and `eps` are "
        "**uncalibrated priors** from `%s`; they are not measurements. Ties break by "
        "larger `R`, then larger `G`, then cluster name. No timestamp, randomness or "
        "hash-order iteration enters the ranking." % schedule["priors"]["path"]
    )
    lines.append("")
    lines.append("| Prior | Value | Label | Source | Rationale |")
    lines.append("|---|---:|---|---|---|")
    for name in ("P", "C", "V", "eps"):
        entry = schedule["priors"][name]
        lines.append(
            "| `%s` | %s | **%s** | %s | %s |"
            % (
                name,
                entry["value"],
                PRIOR_LABEL,
                entry["source"],
                entry["rationale"],
            )
        )
    lines.append("")
    lines.append("## 2. Measured totals")
    lines.append("")
    lines.append("| Quantity | Value | Source |")
    lines.append("|---|---:|---|")
    lines.append("| Coverage rows | %d | `coverage.csv` |" % counts["coverage_rows"])
    lines.append("| Unsupported tasks | %d | `coverage.csv` (`status=unsupported`) |" % counts["unsupported"])
    lines.append("| Official accepted | %d | `coverage.csv` |" % counts["official_accepted"])
    lines.append("| arm unsupported | %d | `coverage.csv` |" % counts["by_arch"]["arm"]["unsupported"])
    lines.append("| x86 unsupported | %d | `coverage.csv` |" % counts["by_arch"]["x86"]["unsupported"])
    lines.append("| op clusters | %d | derived |" % counts["unsupported_by_op_clusters"])
    lines.append(
        "| (op, family) subclusters | %d | derived; sums to %d tasks |"
        % (counts["unsupported_by_op_family_subclusters"], counts["family_subcluster_task_sum"])
    )
    lines.append("| empty-family unsupported tasks | %d | labelled `%s` |" % (counts["empty_family_tasks"], UNASSIGNED_FAMILY))
    lines.append("")
    lines.append("The cluster task sum is **%d**, equal to the unsupported total; `coverage-summary.json` is checked at load time and a mismatch is a refusal." % counts["cluster_task_sum"])
    lines.append("")
    lines.extend(render_capability_section(schedule, json_path))
    lines.append("## 3. Exploration quota")
    lines.append("")
    lines.append(
        "Rare clusters are those whose measured task count is at or below **%d** "
        "(the lowest %.0f%% of clusters by count; ties included: %d clusters). "
        "The shortlist size is **%d** and the reserved quota is **%.0f%% = %d slot(s)**. "
        "The top %d slots go to the highest score; rare clusters outside that base are "
        "then taken in score order, so frequency cannot starve them."
        % (
            rarity["count_threshold"],
            100.0 * rarity["rarity_fraction"],
            len(rarity["rare_clusters"]),
            selection["shortlist_size"],
            100.0 * selection["quota_fraction"],
            selection["quota_slots"],
            selection["shortlist_size"] - selection["quota_slots"],
        )
    )
    lines.append("")
    lines.append(
        "Result: %d rare slots were reserved; %d rare clusters are in the shortlist; quota satisfied: **%s**."
        % (
            selection["reserved_rare_slots"],
            selection["rare_in_shortlist"],
            str(selection["quota_satisfied"]).lower(),
        )
    )
    lines.append("")
    lines.append("### Selected shortlist")
    lines.append("")
    lines.append("| # | Cluster | rank | R | G | Score | rare | reason |")
    lines.append("|---:|---|---:|---:|---:|---:|---|---|")
    for number, entry in enumerate(selection["entries"], start=1):
        lines.append(
            "| %d | `%s` | %d | %d | %d | %s | %s | %s |"
            % (
                number,
                entry["cluster"],
                entry["rank"],
                entry["blocked_tasks"],
                entry["spread_G"],
                "%.6f" % entry["score"],
                str(entry["rare"]).lower(),
                entry["selection_reason"],
            )
        )
    lines.append("")
    lines.append("### Top 15 by score")
    lines.append("")
    lines.append("| rank | Cluster | R | families | archs | G | P | C | V | Score | rare | failure verdict |")
    lines.append("|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|")
    for cluster in schedule["clusters"][:15]:
        inputs = cluster["inputs"]
        measured = cluster["measured"]
        lines.append(
            "| %d | `%s` | %d | %d | %d | %d | %s | %s | %s | %.6f | %s | %s |"
            % (
                cluster["rank"],
                cluster["cluster"],
                measured["R"],
                measured["family_spread"],
                measured["architecture_spread"],
                measured["spread_G"],
                inputs["P"],
                inputs["C"],
                inputs["V"],
                cluster["score"],
                str(cluster["rare"]).lower(),
                cluster["failure_awareness"]["verdict"],
            )
        )
    lines.append("")
    lines.append("## 4. Full ranking (all %d op clusters)" % len(schedule["clusters"]))
    lines.append("")
    lines.append("| rank | Cluster | R | families | architectures | arch_n | G | P | C | V | eps | Score | rare | labels |")
    lines.append("|---:|---|---:|---:|---|---:|---:|---:|---:|---:|---|---:|---|---|")
    for cluster in schedule["clusters"]:
        measured = cluster["measured"]
        inputs = cluster["inputs"]
        lines.append(
            "| %d | `%s` | %d | %d | %s | %d | %d | %s | %s | %s | %s | %.6f | %s | P/C/V/eps **%s**; G/R measured |"
            % (
                cluster["rank"],
                cluster["cluster"],
                measured["R"],
                measured["family_spread"],
                ", ".join(measured["distinct_architectures"]),
                measured["architecture_spread"],
                measured["spread_G"],
                inputs["P"],
                inputs["C"],
                inputs["V"],
                inputs["eps"],
                cluster["score"],
                str(cluster["rare"]).lower(),
                PRIOR_LABEL,
            )
        )
    lines.append("")
    lines.append(
        "The exact family lists and per-family task counts for every op cluster, plus the "
        "complete %d-entry `(op, family)` view, are in `%s` under `family_subclusters`; "
        "both views sum to %d tasks."
        % (
            len(schedule["family_subclusters"]),
            json_path,
            schedule["counts"]["family_subcluster_task_sum"],
        )
    )
    lines.append("")
    lines.append("Every row's `P`, `C`, `V` and `eps` carry the **%s** label; `R` and `G` are measured from `coverage.csv`." % PRIOR_LABEL)
    lines.append("")
    lines.append("## 5. Failure awareness")
    lines.append("")
    lines.append(
        "Failure-store counts: %d event(s), %d diagnoses, %d link(s) (%d established), "
        "%d negative-knowledge entr(ies). Certified impossibilities: **%d**. "
        "Impossibilities inferred by the scheduler: **%d**."
        % (
            failure["events"],
            failure["diagnoses"],
            failure["links"],
            failure["links_established"],
            failure["negative_knowledge"],
            failure["certified_impossibilities"],
            failure["scheduler_inferred_impossibilities"],
        )
    )
    lines.append("")
    lines.append(
        "Empirical negative knowledge with `may_exclude_in_its_domain=false` is preserved as "
        "empirical only; it never excludes a cluster and is never phrased as impossibility. "
        "Events are matched by the task id before the first `/` in the attempt, so an event "
        "about an accepted sibling task is still reported under its op; the event's task "
        "status is shown beside it and is never hidden."
    )
    lines.append("")
    aware = [
        cluster
        for cluster in schedule["clusters"]
        if cluster["failure_awareness"]["events"]
    ]
    if aware:
        lines.append("| Cluster | R | events | negative | established resolved_by | verdict |")
        lines.append("|---|---:|---:|---:|---:|---|")
        for cluster in aware:
            item = cluster["failure_awareness"]
            lines.append(
                "| `%s` | %d | %d | %d | %d | %s |"
                % (
                    cluster["cluster"],
                    cluster["measured"]["R"],
                    len(item["events"]),
                    len(item["negative_knowledge"]),
                    len(item["established_resolved_by"]),
                    item["verdict"],
                )
            )
        lines.append("")
        for cluster in aware:
            item = cluster["failure_awareness"]
            lines.append("### `%s`" % cluster["cluster"])
            lines.append("")
            lines.append(item["statement"])
            for event in item["events"]:
                lines.append(
                    "- event `%s` (%s, task status `%s`, logical status `%s`) via `%s`"
                    % (
                        event["id"][:16],
                        event["kind"],
                        event["task_status"],
                        event["logical_status"],
                        event["attempt"],
                    )
                )
            for entry in item["negative_knowledge"]:
                lines.append(
                    "- negative knowledge `%s`: %s (authority `%s`, may_exclude=%s)"
                    % (
                        entry["id"][:16],
                        entry["statement"],
                        entry["authority"],
                        entry["may_exclude_in_its_domain"],
                    )
                )
            if item["established_resolved_by"]:
                lines.append("- established `resolved_by` mechanism recorded: %s" % ", ".join(
                    "`%s` -> `%s`" % (edge["from"][:16], edge["to"][:16])
                    for edge in item["established_resolved_by"]
                ))
            lines.append("")
    else:
        lines.append("No failure-store event mentions an unsupported cluster.")
        lines.append("")
    lines.append("## 6. Inputs and provenance")
    lines.append("")
    lines.append("| Input | sha256 | bytes |")
    lines.append("|---|---|---:|")
    for name in sorted(schedule["inputs"]):
        entry = schedule["inputs"][name]
        if "sha256" in entry:
            lines.append("| `%s` | `%s` | %d |" % (name, entry["sha256"], entry["bytes"]))
        else:
            lines.append(
                "| `%s` (records) | `%s` | %d records |"
                % (name, entry["records_digest"], entry["records"])
            )
    lines.append("")
    lines.append(
        "The failure index is additionally checked against every content-addressed record "
        "(file name must equal SHA-256 of its bytes). The `xcii464` 50-variant manifest is "
        "not read: it is a generality experiment, not coverage."
    )
    lines.append("")
    lines.append("## 7. Boundary")
    lines.append("")
    lines.append(
        "Advisory scheduling output only. No `src/**`, `Cargo.toml`, `TODO.md`, top-level "
        "`README.md`, `CLAIMS.md`, evidence or frozen file is read for writes or changed. "
        "No network, cargo or HOL run is involved."
    )
    lines.append("")
    return "\n".join(lines)


def top15_text(schedule: dict) -> str:
    lines = [
        "rank  cluster            R    fam  arch    G       score  rare  verdict"
    ]
    for cluster in schedule["clusters"][:15]:
        measured = cluster["measured"]
        lines.append(
            "%-4d  %-18s %-4d %-4d %-4d %-6d %10.6f  %-4s  %s"
            % (
                cluster["rank"],
                cluster["cluster"],
                measured["R"],
                measured["family_spread"],
                measured["architecture_spread"],
                measured["spread_G"],
                cluster["score"],
                str(cluster["rare"]).lower(),
                cluster["failure_awareness"]["verdict"],
            )
        )
    return "\n".join(lines)


def capability_top10_text(schedule: dict) -> str:
    lines = [
        "rank  capability                          R    ops  fam  arch    G       score  rare  verdict"
    ]
    for cluster in schedule["capability_clusters"][:10]:
        measured = cluster["measured"]
        lines.append(
            "%-4d  %-32s %-4d %-4d %-4d %-4d %-6d %10.6f  %-4s  %s"
            % (
                cluster["rank"],
                cluster["cluster"],
                measured["R"],
                measured["distinct_ops"],
                measured["family_spread"],
                measured["architecture_spread"],
                measured["spread_G"],
                cluster["score"],
                str(cluster["rare"]).lower(),
                cluster["failure_awareness"]["verdict"],
            )
        )
    return "\n".join(lines)


def hypergraph_text(hypergraph: dict) -> str:
    lines = [
        "shared-leverage ranking (declared prerequisites, transitive):",
        "rank  capability                          primary  leverage  deps  fam  arch",
    ]
    leverage = hypergraph["leverage"]
    for entry in hypergraph["rankings"]["shared_leverage"]["entries"]:
        row = leverage[entry["capability"]]
        lines.append(
            "%-4d  %-32s %-7d  %-8d  %-4d  %-3d  %-4d"
            % (
                entry["rank"],
                entry["capability"],
                row["primary_blocked_tasks"],
                row["shared_leverage_tasks"],
                len(row["transitive_dependents"]),
                row["shared_leverage_distinct_operation_families"],
                row["shared_leverage_distinct_architectures"],
            )
        )
    top = hypergraph["top_shared_leverage"]
    lines.append("")
    lines.append(
        "top shared leverage: %s (%d tasks, %d transitive dependents); "
        "declared prerequisite map, not measured"
        % (
            top,
            hypergraph["counts"]["top_shared_leverage_tasks"],
            len(leverage[top]["transitive_dependents"]),
        )
    )
    lines.append(
        "primary ranking (score S) is unchanged and labelled separately; "
        "declared edges=%d" % hypergraph["counts"]["declared_edges"]
    )
    return "\n".join(lines)


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Deterministic, provenance-carrying research scheduler (advisory only)."
    )
    parser.add_argument("--coverage", default=DEFAULT_COVERAGE)
    parser.add_argument("--summary", default=DEFAULT_SUMMARY)
    parser.add_argument("--by-op", default=DEFAULT_BY_OP)
    parser.add_argument("--by-family", default=DEFAULT_BY_FAMILY)
    parser.add_argument("--failures", default=DEFAULT_FAILURES)
    parser.add_argument("--priors", default=DEFAULT_PRIORS)
    parser.add_argument("--capabilities", default=DEFAULT_CAPABILITIES)
    parser.add_argument("--out", default=DEFAULT_OUT)
    parser.add_argument("--markdown", default=DEFAULT_MARKDOWN)
    parser.add_argument("--shortlist", type=int, default=None)
    parser.add_argument("--quota", type=float, default=None)
    parser.add_argument(
        "--hypergraph",
        action="store_true",
        help=(
            "also emit the declared capability prerequisite hypergraph "
            "(JSON and Markdown) and print shared-leverage counts"
        ),
    )
    parser.add_argument("--hypergraph-out", default=DEFAULT_HYPERGRAPH_OUT)
    parser.add_argument(
        "--hypergraph-markdown", default=DEFAULT_HYPERGRAPH_MARKDOWN
    )
    parser.add_argument(
        "--refusal-graph",
        action="store_true",
        help=(
            "also emit the declared sealed-refusal-to-capability graph "
            "(JSON and Markdown) and print the per-capability counts"
        ),
    )
    parser.add_argument(
        "--refusal-only",
        action="store_true",
        help=(
            "with --refusal-graph, do not rewrite the schedule or hypergraph "
            "artifacts; emit only the refusal graph (and print only its summary)"
        ),
    )
    parser.add_argument(
        "--refusal-capabilities", default=DEFAULT_REFUSAL_CAPABILITIES
    )
    parser.add_argument("--sealed-refusals", default=DEFAULT_SEALED_REFUSALS)
    parser.add_argument("--refusal-graph-out", default=DEFAULT_REFUSAL_GRAPH_OUT)
    parser.add_argument(
        "--refusal-graph-markdown", default=DEFAULT_REFUSAL_GRAPH_MARKDOWN
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    raw = list(sys.argv[1:] if argv is None else argv)
    command = "python3 " + " ".join(
        shlex.quote(part) for part in ["dev/research_scheduler/schedule.py", *raw]
    )
    args = parse_args(raw)
    hypergraph_out_path = Path(args.hypergraph_out)
    hypergraph_markdown_path = Path(args.hypergraph_markdown)
    refusal_graph_out_path = Path(args.refusal_graph_out)
    refusal_graph_markdown_path = Path(args.refusal_graph_markdown)
    hypergraph_json_sha = None
    refusal_graph_json_sha = None
    try:
        schedule = build_schedule(
            coverage_path=Path(args.coverage),
            summary_path=Path(args.summary),
            by_op_path=Path(args.by_op),
            by_family_path=Path(args.by_family),
            failures_path=Path(args.failures),
            priors_path=Path(args.priors),
            command=command,
            shortlist_size=args.shortlist,
            quota_fraction=args.quota,
            capabilities_path=Path(args.capabilities),
        )
        out_path = Path(args.out)
        markdown_path = Path(args.markdown)
        if not args.refusal_only:
            out_path.parent.mkdir(parents=True, exist_ok=True)
            markdown_path.parent.mkdir(parents=True, exist_ok=True)
            payload = canonical_json(schedule)
            out_path.write_bytes(payload)
            json_sha = sha256_bytes(payload)
            markdown_path.write_text(
                render_markdown(schedule, out_path, json_sha), encoding="utf-8"
            )
            if args.hypergraph:
                hypergraph = schedule["capability_hypergraph"]
                hypergraph_out_path.parent.mkdir(parents=True, exist_ok=True)
                hypergraph_markdown_path.parent.mkdir(parents=True, exist_ok=True)
                hypergraph_payload = canonical_json(hypergraph)
                hypergraph_out_path.write_bytes(hypergraph_payload)
                hypergraph_json_sha = sha256_bytes(hypergraph_payload)
                hypergraph_markdown_path.write_text(
                    render_hypergraph_markdown(
                        hypergraph, hypergraph_out_path, hypergraph_json_sha
                    ),
                    encoding="utf-8",
                )
        if args.refusal_graph:
            refusal_rows = read_coverage(Path(args.coverage))
            refusal_graph = build_refusal_graph(
                refusals_path=Path(args.sealed_refusals),
                refusal_capabilities_path=Path(args.refusal_capabilities),
                schedule=schedule,
                coverage_rows=refusal_rows,
                command=command + " --refusal-graph"
                if "--refusal-graph" not in command
                else command,
                coverage_path=Path(args.coverage),
                capabilities_path=Path(args.capabilities),
            )
            refusal_graph_out_path.parent.mkdir(parents=True, exist_ok=True)
            refusal_graph_markdown_path.parent.mkdir(parents=True, exist_ok=True)
            refusal_payload = canonical_json(refusal_graph)
            refusal_graph_out_path.write_bytes(refusal_payload)
            refusal_graph_json_sha = sha256_bytes(refusal_payload)
            refusal_graph_markdown_path.write_text(
                render_refusal_graph_markdown(
                    refusal_graph, refusal_graph_out_path, refusal_graph_json_sha
                ),
                encoding="utf-8",
            )
    except Refusal as exc:
        print("schedule: refused: %s" % exc, file=sys.stderr)
        return 2

    if not args.refusal_only:
        print("capability ranking (top 10):")
        print(capability_top10_text(schedule))
        print("")
        print("operation ranking (top 15):")
        print(top15_text(schedule))
        print("")
        counts = schedule["counts"]
        print(
            "totals: rows=%d unsupported=%d arm=%d x86=%d op_clusters=%d (op,family)_subclusters=%d"
            % (
                counts["coverage_rows"],
                counts["unsupported"],
                counts["by_arch"]["arm"]["unsupported"],
                counts["by_arch"]["x86"]["unsupported"],
                counts["unsupported_by_op_clusters"],
                counts["unsupported_by_op_family_subclusters"],
            )
        )
        capcounts = schedule["capability_counts"]
        capmap = schedule["capability_map"]
        print(
            "capability totals: capabilities=%d mapped_ops=%d unmapped_ops=%d "
            "mapped_tasks=%d unmapped_tasks=%d total=%d unsupported=%d"
            % (
                capcounts["capabilities"],
                capmap["mapped_operations"],
                capmap["unmapped_operations"],
                capmap["mapped_tasks"],
                capmap["unmapped_tasks"],
                capcounts["total_task_sum"],
                capcounts["unsupported"],
            )
        )
        print(
            "selection: shortlist=%d quota_slots=%d reserved_rare=%d rare_in_shortlist=%d satisfied=%s"
            % (
                schedule["selection"]["shortlist_size"],
                schedule["selection"]["quota_slots"],
                schedule["selection"]["reserved_rare_slots"],
                schedule["selection"]["rare_in_shortlist"],
                schedule["selection"]["quota_satisfied"],
            )
        )
        print(
            "failure store: events=%d links_established=%d negative=%d certified_impossibilities=%d inferred=%d"
            % (
                schedule["failure_summary"]["events"],
                schedule["failure_summary"]["links_established"],
                schedule["failure_summary"]["negative_knowledge"],
                schedule["failure_summary"]["certified_impossibilities"],
                schedule["failure_summary"]["scheduler_inferred_impossibilities"],
            )
        )
        print("wrote %s" % out_path)
        print("sha256(%s) = %s" % (out_path, json_sha))
        print("wrote %s" % markdown_path)
        if args.hypergraph:
            print("")
            print(hypergraph_text(schedule["capability_hypergraph"]))
            print("wrote %s" % hypergraph_out_path)
            print(
                "sha256(%s) = %s" % (hypergraph_out_path, hypergraph_json_sha)
            )
            print("wrote %s" % hypergraph_markdown_path)
    if args.refusal_graph:
        print("")
        print(
            "sealed refusal graph: refusals=%d mapped=%d unmapped=%d capabilities_touched=%d"
            % (
                refusal_graph["counts"]["sealed_refusals"],
                refusal_graph["counts"]["mapped_refusals"],
                refusal_graph["counts"]["unmapped_refusals"],
                refusal_graph["counts"]["capabilities_touched"],
            )
        )
        print(
            "reconcile: unsupported=%d mapped=%d unmapped=%d accounted_exactly_once=%s reconciles=%s"
            % (
                refusal_graph["counts"]["scheduler_unsupported"],
                refusal_graph["counts"]["capability_mapped_tasks"],
                refusal_graph["counts"]["capability_unmapped_tasks"],
                refusal_graph["counts"]["refusals_accounted_exactly_once"],
                refusal_graph["counts"]["reconciles_to_scheduler_unsupported"],
            )
        )
        for gap in refusal_graph["capability_gaps"]:
            print(
                "  %-42s refusals=%d declared_unlocked=%d shared_leverage=%d"
                % (
                    gap["capability"],
                    gap["sealed_refusal_count"],
                    gap["declared_unsupported_tasks_unlocked"],
                    gap["declared_shared_leverage_tasks"],
                )
            )
        print("wrote %s" % refusal_graph_out_path)
        print(
            "sha256(%s) = %s" % (refusal_graph_out_path, refusal_graph_json_sha)
        )
        print("wrote %s" % refusal_graph_markdown_path)
    return 0


if __name__ == "__main__":
    sys.exit(main())
