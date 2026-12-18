#!/usr/bin/env python3
"""Deterministic failure-memory query and prompt export (T11.116.9).

This is development tooling.  It reads the committed failure store under
``research/failures`` (content-addressed records only; no proof tree, no
``.bench`` artifact, no human proof file, no HOL run) and exposes:

* the observed failure/obstruction classes,
* known dead ends (negative-knowledge entries) with their authority,
* current failure-event summaries,
* the static linear-certificate obstruction classes parsed from
  ``src/tools/arith_derive/linear_certificate.rs`` (names only),
* a deterministic prompt-ready plain-text rendering.

Leakage filter
--------------
The export is intended for injection into constructor/agent prompts.  A record
is **dropped in full** if any string in its exported fields contains a
protected reserve target id (loaded from the committed reserve manifests) or a
prohibited term (loaded from the sealed-clean allowlist, plus explicit human
proof path fragments).  Nothing is redacted in place: a leaky record leaves no
partial text behind.  A full post-export scan of the JSON and prompt text fails
closed if any forbidden value survives.  The filter reports only generic
reasons and counts, never the forbidden value itself.

No record is promoted to evidence; negative knowledge remains advisory and
``may_exclude`` is reported from the store authority (the committed empirical
entries all report false).  Output is deterministic: sorted keys, sorted
records, no timestamps, no absolute temp paths.

Usage
-----
    python3 tools/failure_memory.py export --out research/failure-memory
    python3 tools/failure_memory.py check --dir research/failure-memory
    python3 tools/failure_memory.py prompt
    python3 tools/failure_memory.py query --kind semantic_gap --task cmadd
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import re
import sys
from pathlib import Path
from typing import Any

ROOT_DEFAULT = Path(__file__).resolve().parent.parent
SCHEMA_EXPORT = "tekmerion.failure-memory/v1"
SCHEMA_QUERY = "tekmerion.failure-memory-query/v1"
SCHEMA_PROMPT = "tekmerion.failure-memory-prompt/v1"
DEFAULT_EXPORT_DIR = "research/failure-memory"
STORE_MODULE_REL = "dev/failure_store/store.py"
RESERVE_FILES = (
    "research/axis-a/sealed-reserve.json",
    "research/axis-a/sealed-reserve-v1.json",
    "research/axis-a/sealed-reserve-v2.json",
    "research/axis-a/sealed-reserve-v3.json",
)
ALLOWLIST_REL = "research/sealed/sealed-clean/allowlist.json"
LINEAR_CERT_REL = "src/tools/arith_derive/linear_certificate.rs"
PROHIBITED_PATH_FRAGMENTS = (
    ".bench/s2n-bignum/",
    ".bench/ml_files",
    ".bench/toplevel-thms",
    "/proofs/",
    "proofs/",
    "proof-consultations.jsonl",
)
PROHIBITED_TERM_FIELDS = (
    "prohibited_module_names",
    "prohibited_module_prefixes",
    "prohibited_file_names",
    "prohibited_environment_tokens",
    "prohibited_plugin_tokens",
)
SEED_PROVENANCE_REL = "dev/failure_store/README.md"


class FailureMemoryError(RuntimeError):
    """Fail-closed error for missing inputs, verification failure or leakage."""


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def canonical_text_json(document: Any) -> str:
    return json.dumps(document, sort_keys=True, indent=2, ensure_ascii=True) + "\n"


def _load_store_module(repo: Path):
    path = repo / STORE_MODULE_REL
    if not path.is_file():
        raise FailureMemoryError(f"failure store module missing: {STORE_MODULE_REL}")
    name = "tekmerion_failure_memory_store"
    spec = importlib.util.spec_from_file_location(name, path)
    if spec is None or spec.loader is None:
        raise FailureMemoryError("cannot load failure store module")
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    try:
        spec.loader.exec_module(module)
    except Exception as exc:  # pragma: no cover - defensive
        raise FailureMemoryError(f"failure store module failed to load: {type(exc).__name__}") from exc
    return module


def _relative_label(repo: Path, path: Path) -> str:
    try:
        return path.resolve().relative_to(repo.resolve()).as_posix()
    except ValueError:
        return "<external-store>"


def _read_json(path: Path) -> dict:
    try:
        body = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise FailureMemoryError(f"cannot read JSON input {path.name}: {type(exc).__name__}") from exc
    if not isinstance(body, dict):
        raise FailureMemoryError(f"JSON input is not an object: {path.name}")
    return body


def load_protected_target_ids(repo: Path) -> tuple[set[str], list[dict]]:
    ids: set[str] = set()
    sources: list[dict] = []
    active_present = False
    for rel in RESERVE_FILES:
        path = repo / rel
        if not path.is_file():
            sources.append({"path": rel, "present": False, "task_count": 0, "sha256": None})
            continue
        body = _read_json(path)
        tasks = body.get("tasks")
        if not isinstance(tasks, list) or any(not isinstance(t, str) or not t.strip() for t in tasks):
            raise FailureMemoryError(f"reserve manifest has malformed tasks: {rel}")
        for task in tasks:
            ids.add(task.strip())
        if rel == RESERVE_FILES[0]:
            active_present = True
        sources.append(
            {
                "path": rel,
                "present": True,
                "task_count": len(tasks),
                "sha256": sha256_file(path),
            }
        )
    if not active_present:
        raise FailureMemoryError(
            f"active protected reserve manifest missing: {RESERVE_FILES[0]}"
        )
    return ids, sources


def load_prohibited_terms(repo: Path) -> tuple[list[str], dict]:
    path = repo / ALLOWLIST_REL
    if not path.is_file():
        raise FailureMemoryError(f"sealed-clean allowlist missing: {ALLOWLIST_REL}")
    body = _read_json(path)
    terms: set[str] = set()
    field_counts: dict[str, int] = {}
    for field in PROHIBITED_TERM_FIELDS:
        values = body.get(field)
        if values is None:
            continue
        if not isinstance(values, list) or any(not isinstance(v, str) or not v for v in values):
            raise FailureMemoryError(f"allowlist field {field} is malformed")
        field_counts[field] = len(values)
        terms.update(values)
    terms.update(PROHIBITED_PATH_FRAGMENTS)
    ordered = sorted(terms, key=lambda item: (item.lower(), item))
    return ordered, {
        "path": ALLOWLIST_REL,
        "sha256": sha256_file(path),
        "by_field": field_counts,
        "path_fragment_count": len(PROHIBITED_PATH_FRAGMENTS),
        "total_unique_terms": len(ordered),
    }


def load_linear_obstruction_classes(repo: Path) -> dict:
    path = repo / LINEAR_CERT_REL
    if not path.is_file():
        return {
            "source": LINEAR_CERT_REL,
            "available": False,
            "sha256": None,
            "variants": [],
            "variant_count": 0,
            "note": "source absent; no classes inferred",
        }
    text = path.read_text(encoding="utf-8")
    match = re.search(r"pub\s+enum\s+ObstructionClass\s*\{(.*?)\n\}", text, re.S)
    variants: list[str] = []
    if match:
        variants = re.findall(
            r"^\s{4}([A-Z][A-Za-z0-9_]*)\s*,", match.group(1), re.M
        )
    return {
        "source": LINEAR_CERT_REL,
        "available": bool(variants),
        "sha256": sha256_file(path),
        "variants": variants,
        "variant_count": len(variants),
        "note": "names parsed from the enum declaration; no semantic inference",
    }


class LeakageFilter:
    """Deny-list check over protected target ids and prohibited terms."""

    def __init__(self, protected_ids: set[str], prohibited_terms: list[str]) -> None:
        self.protected_lower = sorted({item.lower() for item in protected_ids if item})
        self.terms_lower = sorted({item.lower() for item in prohibited_terms if item})
        self.protected_count = len(self.protected_lower)
        self.term_count = len(self.terms_lower)

    def reasons_for_string(self, value: str) -> list[str]:
        lowered = value.lower()
        reasons: list[str] = []
        if any(target in lowered for target in self.protected_lower):
            reasons.append("protected-target-hint")
        if any(term in lowered for term in self.terms_lower):
            reasons.append("prohibited-term")
        return reasons

    def reasons_for_value(self, value: Any) -> list[str]:
        found: set[str] = set()
        if isinstance(value, str):
            found.update(self.reasons_for_string(value))
        elif isinstance(value, dict):
            for key, item in value.items():
                if isinstance(key, str):
                    found.update(self.reasons_for_string(key))
                found.update(self.reasons_for_value(item))
        elif isinstance(value, (list, tuple)):
            for item in value:
                found.update(self.reasons_for_value(item))
        elif value is not None and not isinstance(value, (int, float, bool)):
            found.update(self.reasons_for_string(str(value)))
        return sorted(found)


def _sanitise_prompt_text(value: str) -> str:
    cleaned = " ".join(str(value).replace("\r", " ").replace("\n", " ").split())
    return cleaned


def build_export(
    repo_root: Path | str = ROOT_DEFAULT,
    store_root: Path | str | None = None,
) -> dict[str, Any]:
    repo = Path(repo_root).resolve()
    store_path = Path(store_root) if store_root is not None else repo / "research/failures"
    if not store_path.is_dir():
        raise FailureMemoryError(f"failure store directory missing: {_relative_label(repo, store_path)}")

    protected_ids, protected_sources = load_protected_target_ids(repo)
    prohibited_terms, prohibited_source = load_prohibited_terms(repo)
    linear_classes = load_linear_obstruction_classes(repo)
    leak_filter = LeakageFilter(protected_ids, prohibited_terms)

    module = _load_store_module(repo)
    store = module.FailureStore(store_path, repo_root=repo)
    try:
        problems = store.verify()
    except Exception as exc:
        raise FailureMemoryError(f"failure store verification raised: {type(exc).__name__}") from exc
    if problems:
        raise FailureMemoryError(
            "failure store verification failed: " + "; ".join(str(p) for p in problems[:3])
        )
    events = store.events()
    diagnoses = store.diagnoses()
    links = store.links()
    negative = store.negative()
    index = store.index()

    dropped_events = 0
    dropped_dead_ends = 0
    dropped_reasons: dict[str, int] = {}
    exported_events: list[dict] = []
    task_by_event: dict[str, list[str]] = {}

    for event_id in sorted(events):
        event = events[event_id]
        derived = module.classify(event["outcome"])
        tasks = sorted(
            {
                str(event.get("attempt", "")).split("/", 1)[0].strip()
            }
            - {""}
        )
        row = {
            "id": event_id,
            "attempt": event.get("attempt", ""),
            "obligation": event.get("obligation", ""),
            "context": event.get("context", ""),
            "outcome_type": event["outcome"].get("type", ""),
            "kind": derived["kind"],
            "epistemic_category": derived["category"],
            "logical_invalidity": bool(derived["logical_invalidity"]),
            "effective_status": event.get("effective_status", "current"),
            "superseded_by": sorted(event.get("superseded_by") or []),
            "tasks": tasks,
        }
        reasons = leak_filter.reasons_for_value(row)
        if reasons:
            dropped_events += 1
            for reason in reasons:
                dropped_reasons[reason] = dropped_reasons.get(reason, 0) + 1
            continue
        exported_events.append(row)
        task_by_event[event_id] = tasks

    exported_dead_ends: list[dict] = []
    for entry_id in sorted(negative):
        entry = negative[entry_id]
        may_exclude, excluding = store.may_exclude(entry["domain"])
        tasks: set[str] = set()
        for event_id in entry.get("events") or []:
            tasks.update(task_by_event.get(event_id, []))
        evidence = []
        for item in entry.get("evidence") or []:
            if isinstance(item, dict):
                evidence.append(
                    {
                        "source": str(item.get("source", "")),
                        "detail": str(item.get("detail", "")),
                    }
                )
        row = {
            "id": entry_id,
            "kind": entry["kind"],
            "authority": entry["authority"],
            "domain": entry["domain"],
            "statement": entry["statement"],
            "attempts": entry["attempts"],
            "scheduling_weight": entry["scheduling_weight"],
            "may_exclude": bool(may_exclude),
            "excluding_entry": excluding,
            "exclusion_authority": (
                "domain_exclusion_with_validated_refutation"
                if entry["authority"] == "certified_impossibility"
                else "scheduling_weight_only"
            ),
            "events": sorted(entry.get("events") or []),
            "tasks": sorted(tasks),
            "evidence": evidence,
            "source_record": f"research/failures/negative/{entry_id}.json",
        }
        reasons = leak_filter.reasons_for_value(row)
        if reasons:
            dropped_dead_ends += 1
            for reason in reasons:
                dropped_reasons[reason] = dropped_reasons.get(reason, 0) + 1
            continue
        if entry["authority"] == "certified_impossibility":
            # A certified exclusion is only trusted when the store itself
            # already backs it with a validated counterexample; the store
            # validate/verify checks that, and we still export it as a separate
            # authority label, never inventing one here.
            pass
        exported_dead_ends.append(row)

    # Observed failure-store obstruction classes from the surviving records.
    classes: dict[str, dict] = {}
    for row in exported_events:
        bucket = classes.setdefault(
            row["kind"],
            {
                "class": row["kind"],
                "failure_event_count": 0,
                "negative_knowledge_count": 0,
                "epistemic_categories": set(),
                "record_ids": set(),
                "tasks": set(),
            },
        )
        bucket["failure_event_count"] += 1
        bucket["epistemic_categories"].add(row["epistemic_category"])
        bucket["record_ids"].add(row["id"])
        bucket["tasks"].update(row.get("tasks") or [])
    for row in exported_dead_ends:
        bucket = classes.setdefault(
            row["kind"],
            {
                "class": row["kind"],
                "failure_event_count": 0,
                "negative_knowledge_count": 0,
                "epistemic_categories": set(),
                "record_ids": set(),
                "tasks": set(),
            },
        )
        bucket["negative_knowledge_count"] += 1
        bucket["record_ids"].add(row["id"])
        bucket["tasks"].update(row.get("tasks") or [])
    obstruction_rows = []
    for name in sorted(classes):
        bucket = classes[name]
        obstruction_rows.append(
            {
                "class": name,
                "failure_event_count": bucket["failure_event_count"],
                "negative_knowledge_count": bucket["negative_knowledge_count"],
                "epistemic_categories": sorted(bucket["epistemic_categories"]),
                "record_ids": sorted(bucket["record_ids"]),
                "tasks": sorted(bucket["tasks"]),
            }
        )

    export = {
        "schema": SCHEMA_EXPORT,
        "generated_by": "tools/failure_memory.py",
        "store": {
            "path": _relative_label(repo, store_path),
            "verified": True,
            "counts": index["counts"],
        },
        "inputs": {
            "protected_reserve_manifests": protected_sources,
            "prohibited_terms_source": prohibited_source,
            "linear_certificate_obstruction_classes": linear_classes,
        },
        "counts": {
            "store_events": index["counts"]["events"],
            "store_diagnoses": index["counts"]["diagnoses"],
            "store_links": index["counts"]["links"],
            "store_negative_knowledge": index["counts"]["negative_knowledge"],
            "exported_failure_events": len(exported_events),
            "exported_known_dead_ends": len(exported_dead_ends),
            "failure_store_obstruction_classes": len(obstruction_rows),
            "linear_certificate_obstruction_classes": linear_classes["variant_count"],
            "dropped_events": dropped_events,
            "dropped_known_dead_ends": dropped_dead_ends,
            "dropped_records": dropped_events + dropped_dead_ends,
        },
        "filter": {
            "policy": (
                "drop the whole record when any exported string contains a "
                "protected reserve target id or a prohibited term; post-scan "
                "the full JSON and prompt text fail-closed"
            ),
            "protected_target_count": leak_filter.protected_count,
            "prohibited_term_count": leak_filter.term_count,
            "dropped_events": dropped_events,
            "dropped_known_dead_ends": dropped_dead_ends,
            "dropped_reasons": dict(sorted(dropped_reasons.items())),
        },
        "obstruction_classes": {
            "failure_store": obstruction_rows,
            "linear_certificate": linear_classes,
        },
        "known_dead_ends": exported_dead_ends,
        "failure_events": exported_events,
        "limits": [
            "read-only advisory export; no exclusion authority is created",
            "negative knowledge with empirical authority contributes scheduling_weight only",
            "no proof tree, .bench artifact or human proof file is read",
            "filtered records are dropped in full; generic reasons only, never the matched value",
            "deterministic output; contains no timestamp or machine path",
        ],
    }
    prompt_text = render_prompt(export)
    export["prompt"] = {"schema": SCHEMA_PROMPT, "format": "text/plain", "text": prompt_text}

    # Fail-closed post-scan of the exact serialisations we would emit.
    export_text = canonical_text_json(export)
    for label, text in (("json", export_text), ("prompt", prompt_text)):
        reasons = leak_filter.reasons_for_string(text)
        if reasons:
            raise FailureMemoryError(
                f"post-export leakage scan refused {label}: " + ",".join(reasons)
            )
    return export


def render_prompt(export: dict[str, Any]) -> str:
    lines: list[str] = []
    lines.append("Tekmerion failure memory (deterministic, advisory only)")
    lines.append(
        "source: research/failures verified="
        + ("true" if export["store"]["verified"] else "false")
        + "; generated_by=tools/failure_memory.py"
    )
    lines.append(
        "counts: events={} dead_ends={} obstruction_classes={}".format(
            export["counts"]["exported_failure_events"],
            export["counts"]["exported_known_dead_ends"],
            export["counts"]["failure_store_obstruction_classes"],
        )
    )
    lines.append("")
    lines.append("Known dead ends (negative knowledge; never a proof refutation):")
    if not export["known_dead_ends"]:
        lines.append("- none")
    for row in export["known_dead_ends"]:
        lines.append(
            "- id={} kind={} authority={} weight={} attempts={} may_exclude={}".format(
                row["id"],
                row["kind"],
                row["authority"],
                row["scheduling_weight"],
                row["attempts"],
                str(row["may_exclude"]).lower(),
            )
        )
        lines.append(f"  domain: {_sanitise_prompt_text(row['domain'])}")
        lines.append(f"  statement: {_sanitise_prompt_text(row['statement'])}")
        if row.get("tasks"):
            lines.append("  tasks: " + ", ".join(row["tasks"]))
        if row.get("events"):
            lines.append("  events: " + ", ".join(row["events"]))
    lines.append("")
    lines.append("Obstruction classes observed in the failure store:")
    if not export["obstruction_classes"]["failure_store"]:
        lines.append("- none")
    for row in export["obstruction_classes"]["failure_store"]:
        lines.append(
            "- class={} events={} dead_ends={} categories={}".format(
                row["class"],
                row["failure_event_count"],
                row["negative_knowledge_count"],
                ",".join(row["epistemic_categories"]) or "none",
            )
        )
    linear = export["obstruction_classes"]["linear_certificate"]
    lines.append("")
    lines.append(
        "Linear-certificate obstruction classes ({}): {}".format(
            linear["source"],
            ", ".join(linear["variants"]) if linear["variants"] else "unavailable",
        )
    )
    lines.append("")
    lines.append("Failure events (never a refutation unless logical_invalidity=true):")
    if not export["failure_events"]:
        lines.append("- none")
    for row in export["failure_events"]:
        status = row["effective_status"]
        if row["superseded_by"]:
            status += " by " + ",".join(row["superseded_by"])
        lines.append(
            "- id={} outcome={} kind={} category={} logical_invalidity={} status={}".format(
                row["id"],
                row["outcome_type"],
                row["kind"],
                row["epistemic_category"],
                str(row["logical_invalidity"]).lower(),
                status,
            )
        )
        lines.append(f"  attempt: {_sanitise_prompt_text(row['attempt'])}")
        lines.append(f"  obligation: {_sanitise_prompt_text(row['obligation'])}")
    lines.append("")
    lines.append(
        "Filter: protected_targets={} prohibited_terms={} dropped_records={} reasons={}".format(
            export["filter"]["protected_target_count"],
            export["filter"]["prohibited_term_count"],
            export["filter"]["dropped_events"] + export["filter"]["dropped_known_dead_ends"],
            json.dumps(export["filter"]["dropped_reasons"], sort_keys=True),
        )
    )
    lines.append("Limits: " + "; ".join(export["limits"]))
    return "\n".join(lines) + "\n"


def query_document(
    export: dict[str, Any],
    *,
    kind: str | None = None,
    domain: str | None = None,
    task: str | None = None,
    event: str | None = None,
    authority: str | None = None,
) -> dict[str, Any]:
    kind_l = kind.lower() if kind else None
    domain_l = domain.lower() if domain else None
    task_l = task.lower() if task else None
    event_l = event.lower() if event else None
    authority_l = authority.lower() if authority else None

    def match_text(value: Any, needle: str | None) -> bool:
        return needle is None or (needle in str(value).lower())

    dead_ends = []
    for row in export["known_dead_ends"]:
        haystack = " ".join(
            [
                row["id"], row["kind"], row["authority"], row["domain"],
                row["statement"], " ".join(row.get("tasks") or []),
                " ".join(row.get("events") or []),
            ]
        )
        if kind_l is not None and row["kind"].lower() != kind_l:
            continue
        if authority_l is not None and row["authority"].lower() != authority_l:
            continue
        if domain_l is not None and domain_l not in row["domain"].lower():
            continue
        if task_l is not None and not match_text(haystack, task_l):
            continue
        if event_l is not None and not any(
            event_id.startswith(event_l) for event_id in row.get("events") or []
        ):
            continue
        dead_ends.append(row)

    events = []
    for row in export["failure_events"]:
        haystack = " ".join(
            [
                row["id"], row["attempt"], row["obligation"], row["context"],
                row["kind"], row["epistemic_category"], row["outcome_type"],
            ]
        )
        if kind_l is not None and row["kind"].lower() != kind_l:
            continue
        if authority_l is not None:
            continue  # events do not carry negative-knowledge authority
        if domain_l is not None and domain_l not in haystack.lower():
            continue
        if task_l is not None and not match_text(haystack, task_l):
            continue
        if event_l is not None and not row["id"].startswith(event_l):
            continue
        events.append(row)

    if kind_l is not None or domain_l is not None or task_l is not None or event_l is not None or authority_l is not None:
        classes = [
            row
            for row in export["obstruction_classes"]["failure_store"]
            if (kind_l is None or row["class"].lower() == kind_l)
            and (domain_l is None or domain_l in row["class"].lower())
            and (task_l is None or any(
                task_l in item.lower() for item in row.get("tasks") or []
            ))
        ]
    else:
        classes = list(export["obstruction_classes"]["failure_store"])

    return {
        "schema": SCHEMA_QUERY,
        "generated_by": "tools/failure_memory.py",
        "query": {
            "kind": kind,
            "domain": domain,
            "task": task,
            "event": event,
            "authority": authority,
        },
        "counts": {
            "known_dead_ends": len(dead_ends),
            "failure_events": len(events),
            "obstruction_classes": len(classes),
        },
        "known_dead_ends": dead_ends,
        "failure_events": events,
        "obstruction_classes": classes,
        "linear_certificate_obstruction_classes": export["obstruction_classes"]["linear_certificate"],
        "filter": export["filter"],
        "limits": export["limits"],
    }


def _write_files(out_dir: Path, export: dict[str, Any]) -> tuple[Path, Path]:
    out_dir.mkdir(parents=True, exist_ok=True)
    json_path = out_dir / "export.json"
    prompt_path = out_dir / "prompt.txt"
    json_path.write_text(canonical_text_json(export), encoding="utf-8")
    prompt_path.write_text(export["prompt"]["text"], encoding="utf-8")
    return json_path, prompt_path


def _cmd_export(args: argparse.Namespace) -> int:
    try:
        export = build_export(Path(args.repo), args.store_root)
        if args.out:
            json_path, prompt_path = _write_files(Path(args.out), export)
            print(f"failure_memory: wrote {json_path} and {prompt_path}")
        elif args.format == "prompt":
            sys.stdout.write(export["prompt"]["text"])
        else:
            sys.stdout.write(canonical_text_json(export))
    except FailureMemoryError as exc:
        print(f"failure_memory: refused: {exc}", file=sys.stderr)
        return 2
    return 0


def _cmd_prompt(args: argparse.Namespace) -> int:
    try:
        export = build_export(Path(args.repo), args.store_root)
        if any(
            value is not None
            for value in (args.kind, args.domain, args.task, args.event, args.authority)
        ):
            # Filtered prompt is a deterministic summary of the matching rows.
            result = query_document(
                export,
                kind=args.kind,
                domain=args.domain,
                task=args.task,
                event=args.event,
                authority=args.authority,
            )
            filtered = {
                "schema": SCHEMA_EXPORT,
                "store": export["store"],
                "counts": export["counts"],
                "filter": export["filter"],
                "obstruction_classes": {
                    "failure_store": result["obstruction_classes"],
                    "linear_certificate": result["linear_certificate_obstruction_classes"],
                },
                "known_dead_ends": result["known_dead_ends"],
                "failure_events": result["failure_events"],
                "limits": export["limits"],
            }
            sys.stdout.write(render_prompt(filtered))
        else:
            sys.stdout.write(export["prompt"]["text"])
    except FailureMemoryError as exc:
        print(f"failure_memory: refused: {exc}", file=sys.stderr)
        return 2
    return 0


def _cmd_query(args: argparse.Namespace) -> int:
    try:
        export = build_export(Path(args.repo), args.store_root)
        result = query_document(
            export,
            kind=args.kind,
            domain=args.domain,
            task=args.task,
            event=args.event,
            authority=args.authority,
        )
    except FailureMemoryError as exc:
        print(f"failure_memory: refused: {exc}", file=sys.stderr)
        return 2
    print(canonical_text_json(result), end="")
    return 0


def _cmd_check(args: argparse.Namespace) -> int:
    out_dir = Path(args.dir)
    json_path = out_dir / "export.json"
    prompt_path = out_dir / "prompt.txt"
    try:
        export = build_export(Path(args.repo), args.store_root)
    except FailureMemoryError as exc:
        print(f"failure_memory: refused: {exc}", file=sys.stderr)
        return 2
    expected_json = canonical_text_json(export).encode("utf-8")
    expected_prompt = export["prompt"]["text"].encode("utf-8")
    problems: list[str] = []
    if not json_path.is_file():
        problems.append(f"missing {json_path}")
    elif json_path.read_bytes() != expected_json:
        problems.append(f"drift {json_path}")
    if not prompt_path.is_file():
        problems.append(f"missing {prompt_path}")
    elif prompt_path.read_bytes() != expected_prompt:
        problems.append(f"drift {prompt_path}")
    if problems:
        print("failure_memory: check=FAIL " + "; ".join(problems))
        return 1
    counts = export["counts"]
    print(
        "failure_memory: check=ok dead_ends={} events={} obstruction_classes={} "
        "linear_classes={} dropped_records={} protected_targets={} prohibited_terms={}".format(
            counts["exported_known_dead_ends"],
            counts["exported_failure_events"],
            counts["failure_store_obstruction_classes"],
            counts["linear_certificate_obstruction_classes"],
            counts["dropped_records"],
            export["filter"]["protected_target_count"],
            export["filter"]["prohibited_term_count"],
        )
    )
    return 0


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--repo", default=str(ROOT_DEFAULT))
    parser.add_argument("--store-root", default=None)
    sub = parser.add_subparsers(dest="command", required=True)

    export = sub.add_parser("export", help="emit deterministic export JSON or prompt text")
    export.add_argument("--out", default=None, help="directory to write export.json and prompt.txt")
    export.add_argument("--format", choices=("json", "prompt"), default="json")
    export.set_defaults(func=_cmd_export)

    prompt = sub.add_parser("prompt", help="emit prompt-ready text (optionally query-filtered)")
    prompt.add_argument("--kind")
    prompt.add_argument("--domain")
    prompt.add_argument("--task")
    prompt.add_argument("--event")
    prompt.add_argument("--authority")
    prompt.set_defaults(func=_cmd_prompt)

    query = sub.add_parser("query", help="deterministic machine-readable query")
    query.add_argument("--kind")
    query.add_argument("--domain")
    query.add_argument("--task")
    query.add_argument("--event")
    query.add_argument("--authority")
    query.set_defaults(func=_cmd_query)

    check = sub.add_parser("check", help="verify committed export files are current")
    check.add_argument("--dir", default=str(ROOT_DEFAULT / DEFAULT_EXPORT_DIR))
    check.set_defaults(func=_cmd_check)
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    return int(args.func(args))


if __name__ == "__main__":
    sys.exit(main())
