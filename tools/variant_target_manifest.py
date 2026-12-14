#!/usr/bin/env python3
"""tools/variant_target_manifest.py — bound target manifests for XCII.464/XCII.533 variants (T11.103.7).

The register-permutation, schedule-reordering and instruction-substitution
variants are transformed implementations of x86 ``bignum_madd``.  Checking them
against the *original* pinned target (object ``2cd7c6ce...`` / conclusion
``00dd0e49...``) is correctly refused with ``ObjectMismatch`` or
``ConclusionMismatch``: the refusal is about identity binding, not the proof.

This tool derives, for each variant, a **bound target manifest record**:

  id, experiment, operator, index, theorem,
  object_path,    object_sha256,    object_origin,
  statement_path, statement_sha256, statement_origin,
  query_path,     query_sha256,     query_origin,
  kernel_status,  conclusion_sha256, conclusion_source,
  verdict_path,   verdict_sha256,   verdict_object_sha256,
  source_conclusion_superseded

Identity derivation is from bytes and checked verdicts, never from a loosened or
hand-typed expectation:

* object and query/statement digests are recomputed from the files on disk and
  refused if they disagree with the committed variant manifest;
* ``conclusion_sha256`` comes from a per-variant ``===VERDICT===`` transcript
  that is ``status=checked``, ``hyp=0``, ``frees=0``, ``axiom_mask=1,2,3`` and
  bound to the variant's own object digest;
* when no checked verdict exists the conclusion is ``null`` — never invented.

If a variant object/query/transcript is absent (for example a checkout without
``.bench``), the generator and validator fall back to the committed manifest
digests where available, label the origin ``committed-manifest-fallback`` and
report every identity they could not recompute from bytes.

The existing ``variant-manifest.json`` files are only read, never edited.  The
bound targets are written to separate
``variant-target-manifests.json`` files.  Admission of a variant is against its
own bound target manifest (object + statement identity, and the conclusion
identity only when a checked verdict exists); no admission check in
``src/tools/verdict.rs`` is changed or weakened.

Usage:
  python3 tools/variant_target_manifest.py            # generate both manifests
  python3 tools/variant_target_manifest.py --check    # validate both manifests
  python3 tools/variant_target_manifest.py --check --path PATH
  python3 tools/variant_target_manifest.py --experiment xcii533
"""

from __future__ import annotations

import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

TARGET_SCHEMA = "tekmerion.variant-target-manifest/1"
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
VERDICT_RE = re.compile(
    r"===VERDICT===\s+status=(?P<status>\S+)\s+theorem=(?P<theorem>\S+)\s+"
    r"conclusion_sha256=(?P<conclusion>[0-9a-f]{64})\s+"
    r"hyp=(?P<hyp>\d+)\s+frees=(?P<frees>\d+)\s+axiom_mask=(?P<mask>[\d,]+)\s+"
    r"object_sha256=(?P<object>[0-9a-f]{64})"
)
OPERATORS = ("register_permutation", "schedule_reordering", "instruction_substitution")
XCI533_PREFIX = {
    "register_permutation": "reg",
    "schedule_reordering": "sched",
    "instruction_substitution": "subst",
}

CONFIGS = {
    "xcii464": {
        "experiment": "XCII.464",
        "source_manifest": "research/experiments/xcii464/variant-manifest.json",
        "authority_manifest": "research/experiments/xcii464/variant-manifest-reconciled.json",
        "authority_note": (
            "variant-manifest-reconciled.json supersedes the historical kernel_status "
            "interpretation of variant-manifest.json (research/experiments/xcii464/"
            "variant-manifest-errata.md): a row is checked only with a per-variant "
            "verdict transcript bound to its own object digest."
        ),
        "out": "research/experiments/xcii464/variant-target-manifests.json",
        "verdict_finder": "xcii464",
        "theorem_manifest": "research/experiments/xcii464/manifest.json",
    },
    "xcii533": {
        "experiment": "XCII.533",
        "source_manifest": "research/experiments/xcii533/variant-manifest.json",
        "authority_manifest": "research/experiments/xcii533/variant-manifest.json",
        "authority_note": (
            "variant-manifest.json records per-variant kernel check results; "
            "conclusions are re-derived from the sealed verdict transcripts."
        ),
        "out": "research/experiments/xcii533/variant-target-manifests.json",
        "verdict_finder": "xcii533",
    },
}

BINDING_NOTE = (
    "Each transformed implementation is bound to its own target manifest: object "
    "bytes identity (object_path/object_sha256), statement/query bytes identity "
    "(statement_path=query_path, statement_sha256=query_sha256), and a conclusion "
    "identity only when a checked per-variant kernel verdict exists. "
    "conclusion_sha256=null means no checked verdict exists and must not be read as "
    "a bound conclusion. Admission is evaluated against this variant-bound target; "
    "the original-target admission checks in src/tools/verdict.rs (ConclusionMismatch, "
    "ObjectMismatch, MissingIdentity, ...) are unchanged and not weakened."
)


class TargetRefusal(Exception):
    """A bound-target identity is missing, malformed, or disagrees with evidence."""

    def __init__(
        self,
        kind: str,
        message: str,
        *,
        record_id: str | None = None,
        field: str | None = None,
        expected: str | None = None,
        found: str | None = None,
    ) -> None:
        self.kind = kind
        self.record_id = record_id
        self.field = field
        self.expected = expected
        self.found = found
        super().__init__(f"{kind}: {message}")


def is_hex64(value: object) -> bool:
    return isinstance(value, str) and HEX64_RE.fullmatch(value) is not None


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def rel(root: Path, path: Path) -> str:
    return path.resolve().relative_to(root.resolve()).as_posix()


def _record_label(record: dict) -> str:
    operator = record.get("operator")
    index = record.get("index")
    if isinstance(operator, str) and isinstance(index, int) and not isinstance(index, bool):
        return f"{operator}:{index:03d}"
    rid = record.get("id")
    return rid if isinstance(rid, str) and rid else "<unknown>"


def _require_nonempty_str(record: dict, field: str, label: str) -> str:
    if field not in record:
        raise TargetRefusal(
            "MissingIdentity",
            f"{label}: bound identity field {field!r} is absent",
            record_id=label,
            field=field,
        )
    value = record[field]
    if not isinstance(value, str) or not value:
        raise TargetRefusal(
            "MalformedIdentity",
            f"{label}: bound identity field {field!r} must be a non-empty string",
            record_id=label,
            field=field,
        )
    return value


def _require_digest(record: dict, field: str, label: str) -> str:
    if field not in record:
        raise TargetRefusal(
            "MissingIdentity",
            f"{label}: bound digest field {field!r} is absent",
            record_id=label,
            field=field,
        )
    value = record[field]
    if not isinstance(value, str) or not value:
        raise TargetRefusal(
            "MissingIdentity",
            f"{label}: bound digest field {field!r} is null/empty",
            record_id=label,
            field=field,
        )
    if not is_hex64(value):
        raise TargetRefusal(
            "MalformedIdentity",
            f"{label}: bound digest field {field!r} is not 64 lowercase hex characters",
            record_id=label,
            field=field,
        )
    return value


def parse_verdict_records(data: bytes, path: Path) -> list[dict]:
    """Parse every structured verdict line in a transcript's bytes."""
    text = data.decode("utf-8", errors="replace")
    transcript_sha = sha256_bytes(data)
    records: list[dict] = []
    for match in VERDICT_RE.finditer(text):
        records.append(
            {
                "path": path,
                "status": match.group("status"),
                "theorem": match.group("theorem"),
                "conclusion_sha256": match.group("conclusion"),
                "hyp": int(match.group("hyp")),
                "frees": int(match.group("frees")),
                "axiom_mask": match.group("mask"),
                "object_sha256": match.group("object"),
                "transcript_sha256": transcript_sha,
            }
        )
    return records


def is_full_checked(record: dict) -> bool:
    return (
        record["status"] == "checked"
        and record["hyp"] == 0
        and record["frees"] == 0
        and record["axiom_mask"] == "1,2,3"
    )


def _xcii464_candidates(root: Path, operator: str, index: int) -> list[Path]:
    if operator == "register_permutation":
        return [root / ".bench/xcii474" / f"sealed_{index:03d}" / "verdict.transcript"]
    if operator == "schedule_reordering":
        return [
            root / ".bench/xcii516" / f"run_{index:03d}.log",
            root / ".bench/xcii516" / f"sealed_{index:03d}" / "verdict.transcript",
            root / ".bench/xcii515" / f"run_{index:03d}.log",
            root / ".bench/xcii515" / f"sealed_{index:03d}" / "verdict.transcript",
            root / ".bench/xcii512" / f"run_{index:03d}.log",
            root / ".bench/xcii512" / f"sealed_{index:03d}" / "verdict.transcript",
            root / ".bench/xcii510" / "sealed" / f"{index:03d}.log",
        ]
    return [
        root / ".bench/xcii521" / f"sealed_{index:03d}" / "verdict.transcript",
        root / ".bench/xcii520" / "sealed" / f"final_{index:03d}" / "verdict.transcript",
        root / ".bench/xcii520" / "sealed" / f"{index:03d}" / "verdict.transcript",
        root / ".bench/xcii519" / f"sealed_new_{index:03d}" / "verdict.transcript",
        root / ".bench/xcii519" / f"sealed_{index:03d}" / "verdict.transcript",
    ]


def verdict_candidates(root: Path, finder: str, operator: str, index: int) -> list[Path]:
    if finder == "xcii464":
        return _xcii464_candidates(root, operator, index)
    prefix = XCI533_PREFIX[operator]
    return [
        root / ".bench/xcii533" / f"sealed_{prefix}_{index:03d}" / "verdict.transcript"
    ]


def find_checked_verdict(
    root: Path, finder: str, operator: str, index: int, object_sha: str
) -> tuple[dict | None, str | None, bool]:
    """Return (matching full checked verdict, its repo-relative path, any file existed).

    A full checked verdict bound to a *different* object is refused when no
    matching verdict is found; it is never treated as this variant's verdict.
    A matching verdict wins over an earlier stale one.
    """
    any_exists = False
    wrong_object: dict | None = None
    for path in verdict_candidates(root, finder, operator, index):
        if not path.is_file():
            continue
        any_exists = True
        records = parse_verdict_records(path.read_bytes(), path)
        for record in records:
            if not is_full_checked(record):
                continue
            if record["object_sha256"] == object_sha:
                return record, rel(root, path), True
            if wrong_object is None:
                wrong_object = record
    if wrong_object is not None:
        raise TargetRefusal(
            "VerdictObjectMismatch",
            f"checked verdict {rel(root, wrong_object['path'])} binds object "
            f"{wrong_object['object_sha256']}, variant object is {object_sha}",
            expected=object_sha,
            found=wrong_object["object_sha256"],
        )
    return None, None, any_exists


def variant_map(manifest: dict) -> dict[tuple[str, int], dict]:
    out: dict[tuple[str, int], dict] = {}
    for entry in manifest.get("variants", []):
        key = (entry.get("operator"), entry.get("index"))
        if key in out:
            raise TargetRefusal(
                "DuplicateVariant",
                f"source manifest has duplicate variant {key[0]}:{key[1]}",
            )
        out[key] = entry
    return out


def recompute_or_fallback(
    root: Path,
    relpath: str,
    recorded_sha: str | None,
    what: str,
    *,
    record_id: str,
) -> tuple[str, str]:
    """Recompute a digest from bytes, or fall back to the committed manifest digest."""
    kind = "ObjectDigestMismatch" if what == "object" else "QueryDigestMismatch"
    field = f"{what}_sha256"
    path = root / relpath
    if path.is_file():
        digest = sha256_file(path)
        if recorded_sha is not None:
            if not is_hex64(recorded_sha):
                raise TargetRefusal(
                    "MalformedIdentity",
                    f"{record_id}: committed manifest {what} digest is malformed: {recorded_sha!r}",
                    record_id=record_id,
                    field=field,
                )
            if digest != recorded_sha:
                raise TargetRefusal(
                    kind,
                    f"{record_id}: {what} bytes {relpath} hash to {digest}, "
                    f"committed manifest records {recorded_sha}",
                    record_id=record_id,
                    field=field,
                    expected=recorded_sha,
                    found=digest,
                )
        return digest, "bytes"
    if recorded_sha is None:
        raise TargetRefusal(
            "MissingIdentity",
            f"{record_id}: {what} {relpath} is absent and the committed manifest has no digest",
            record_id=record_id,
            field=field,
        )
    if not is_hex64(recorded_sha):
        raise TargetRefusal(
            "MalformedIdentity",
            f"{record_id}: committed manifest fallback {what} digest for {relpath} is malformed",
            record_id=record_id,
            field=field,
        )
    return recorded_sha, "committed-manifest-fallback"


def _authority_status(auth: dict, record_id: str) -> tuple[bool, str | None]:
    status = auth.get("kernel_status")
    conclusion = auth.get("conclusion_sha256")
    if not isinstance(status, str) or not status:
        raise TargetRefusal(
            "MissingIdentity",
            f"{record_id}: authority manifest kernel_status is absent/malformed",
            record_id=record_id,
            field="kernel_status",
        )
    if status == "checked":
        if not is_hex64(conclusion):
            raise TargetRefusal(
                "MalformedIdentity",
                f"{record_id}: authority manifest marks checked but conclusion_sha256 is malformed",
                record_id=record_id,
                field="conclusion_sha256",
            )
        return True, conclusion
    if conclusion is not None:
        raise TargetRefusal(
            "ConclusionForUnchecked",
            f"{record_id}: authority manifest status {status!r} but conclusion_sha256 is non-null",
            record_id=record_id,
            field="conclusion_sha256",
        )
    return False, None


def _empty_counts() -> dict:
    return {
        "total": 0,
        "checked": 0,
        "not_checked": 0,
        "conclusions_bound": 0,
        "conclusions_null": 0,
        "object_recomputed_from_bytes": 0,
        "object_committed_manifest_fallback": 0,
        "statement_recomputed_from_bytes": 0,
        "statement_committed_manifest_fallback": 0,
        "verdict_recomputed_from_bytes": 0,
        "conclusion_committed_manifest_fallback": 0,
        "source_conclusion_superseded": 0,
    }


def _tally(counts: dict, record: dict) -> None:
    counts["total"] += 1
    checked = record["kernel_status"] == "checked"
    counts["checked" if checked else "not_checked"] += 1
    counts["conclusions_bound" if record["conclusion_sha256"] is not None else "conclusions_null"] += 1
    if record["object_origin"] == "bytes":
        counts["object_recomputed_from_bytes"] += 1
    else:
        counts["object_committed_manifest_fallback"] += 1
    if record["statement_origin"] == "bytes":
        counts["statement_recomputed_from_bytes"] += 1
    else:
        counts["statement_committed_manifest_fallback"] += 1
    if record["conclusion_source"] == "verdict-transcript":
        counts["verdict_recomputed_from_bytes"] += 1
    elif record["conclusion_source"] == "committed-manifest-fallback":
        counts["conclusion_committed_manifest_fallback"] += 1
    if record["source_conclusion_superseded"]:
        counts["source_conclusion_superseded"] += 1


def build_target_manifest(
    config_name: str, root: Path = ROOT
) -> dict:
    """Derive the bound target manifest for one experiment from bytes/verdicts."""
    cfg = CONFIGS[config_name]
    source_path = root / cfg["source_manifest"]
    authority_path = root / cfg["authority_manifest"]
    if not source_path.is_file():
        raise TargetRefusal("MissingInput", f"variant manifest missing: {cfg['source_manifest']}")
    if not authority_path.is_file():
        raise TargetRefusal("MissingInput", f"authority variant manifest missing: {cfg['authority_manifest']}")
    source = json.loads(source_path.read_text(encoding="utf-8"))
    authority = json.loads(authority_path.read_text(encoding="utf-8"))
    source_sha = sha256_file(source_path)
    authority_sha = sha256_file(authority_path)
    source_map = variant_map(source)
    authority_map = variant_map(authority)
    if set(source_map) != set(authority_map):
        only_source = sorted(set(source_map) - set(authority_map))[:3]
        only_auth = sorted(set(authority_map) - set(source_map))[:3]
        raise TargetRefusal(
            "SourceIdentityMismatch",
            f"{config_name}: source and authority manifests differ in variant keys "
            f"(only-source={only_source}, only-authority={only_auth})",
        )
    for key, source_entry in source_map.items():
        auth_entry = authority_map[key]
        for field in ("object_path", "object_sha256", "query_path", "query_sha256"):
            if source_entry.get(field) != auth_entry.get(field):
                raise TargetRefusal(
                    "SourceIdentityMismatch",
                    f"{config_name}: {key[0]}:{key[1]:03d} {field} differs between source "
                    f"and authority manifests",
                )

    operators_order = source.get("operators_order") or list(OPERATORS)
    targets: list[dict] = []
    fallbacks: list[dict] = []
    theorem_values: set[str] = set()
    counts = {operator: _empty_counts() for operator in operators_order}

    for operator in operators_order:
        variants = sorted(
            (entry for entry in source["variants"] if entry["operator"] == operator),
            key=lambda entry: entry["index"],
        )
        for source_entry in variants:
            index = source_entry["index"]
            key = (operator, index)
            auth_entry = authority_map[key]
            record_id = f"{config_name.lower()}:{operator}:{index:03d}"

            object_sha, object_origin = recompute_or_fallback(
                root,
                source_entry["object_path"],
                source_entry.get("object_sha256"),
                "object",
                record_id=record_id,
            )
            if object_origin != "bytes":
                fallbacks.append(
                    {
                        "id": record_id,
                        "field": "object_sha256",
                        "path": source_entry["object_path"],
                        "source": object_origin,
                    }
                )

            query_sha, query_origin = recompute_or_fallback(
                root,
                source_entry["query_path"],
                source_entry.get("query_sha256"),
                "query",
                record_id=record_id,
            )
            if query_origin != "bytes":
                fallbacks.append(
                    {
                        "id": record_id,
                        "field": "query_sha256",
                        "path": source_entry["query_path"],
                        "source": query_origin,
                    }
                )

            auth_checked, auth_conclusion = _authority_status(auth_entry, record_id)
            verdict, verdict_path, transcript_exists = find_checked_verdict(
                root,
                cfg["verdict_finder"],
                operator,
                index,
                object_sha,
            )

            if verdict is not None:
                if not auth_checked:
                    raise TargetRefusal(
                        "ConclusionMismatch",
                        f"{record_id}: checked verdict exists but authority manifest does not record checked",
                        record_id=record_id,
                        field="kernel_status",
                    )
                if verdict["conclusion_sha256"] != auth_conclusion:
                    raise TargetRefusal(
                        "ConclusionMismatch",
                        f"{record_id}: verdict conclusion {verdict['conclusion_sha256']} "
                        f"disagrees with authority manifest {auth_conclusion}",
                        record_id=record_id,
                        field="conclusion_sha256",
                        expected=auth_conclusion,
                        found=verdict["conclusion_sha256"],
                    )
                conclusion = verdict["conclusion_sha256"]
                conclusion_source = "verdict-transcript"
                theorem_values.add(verdict["theorem"])
                verdict_sha = verdict["transcript_sha256"]
                verdict_object_sha = verdict["object_sha256"]
            elif auth_checked:
                if transcript_exists:
                    raise TargetRefusal(
                        "VerdictNotChecked",
                        f"{record_id}: authority manifest records checked but the transcript "
                        f"has no full checked verdict bound to object {object_sha}",
                        record_id=record_id,
                        field="verdict_path",
                    )
                conclusion = auth_conclusion
                conclusion_source = "committed-manifest-fallback"
                verdict_path = None
                verdict_sha = None
                verdict_object_sha = None
                fallbacks.append(
                    {
                        "id": record_id,
                        "field": "conclusion_sha256",
                        "path": cfg["authority_manifest"],
                        "source": conclusion_source,
                    }
                )
            else:
                conclusion = None
                conclusion_source = None
                verdict_path = None
                verdict_sha = None
                verdict_object_sha = None

            source_conclusion = source_entry.get("conclusion_sha256")
            superseded = source_conclusion is not None and source_conclusion != conclusion
            record = {
                "id": record_id,
                "experiment": cfg["experiment"],
                "operator": operator,
                "index": index,
                "theorem": None,
                "object_path": source_entry["object_path"],
                "object_sha256": object_sha,
                "object_origin": object_origin,
                "statement_path": source_entry["query_path"],
                "statement_sha256": query_sha,
                "statement_origin": query_origin,
                "query_path": source_entry["query_path"],
                "query_sha256": query_sha,
                "query_origin": query_origin,
                "kernel_status": "checked" if conclusion is not None else "not-checked",
                "conclusion_sha256": conclusion,
                "conclusion_source": conclusion_source,
                "verdict_path": verdict_path,
                "verdict_sha256": verdict_sha,
                "verdict_object_sha256": verdict_object_sha,
                "source_conclusion_superseded": superseded,
            }
            targets.append(record)
            _tally(counts[operator], record)

    if not theorem_values:
        # Byte/transcript fallback: derive the theorem name from the committed
        # verdict lines and/or generator manifest, never from a typed constant.
        for entry in list(authority.get("variants", [])) + list(source.get("variants", [])):
            line = entry.get("verdict_line")
            if isinstance(line, str):
                match = re.search(r"\btheorem=([A-Za-z_][A-Za-z0-9_]*)", line)
                if match:
                    theorem_values.add(match.group(1))
        theorem_manifest = cfg.get("theorem_manifest")
        if theorem_manifest:
            theorem_path = root / theorem_manifest
            if theorem_path.is_file():
                text = theorem_path.read_text(encoding="utf-8", errors="replace")
                for match in re.finditer(
                    r"\b(?:theorem|task)=([A-Za-z_][A-Za-z0-9_]*)", text
                ):
                    theorem_values.add(match.group(1))
    if not theorem_values:
        raise TargetRefusal(
            "MissingIdentity",
            f"{config_name}: no checked verdict transcript was available to derive the theorem name",
            field="theorem",
        )
    if len(theorem_values) != 1:
        raise TargetRefusal(
            "TheoremMismatch",
            f"{config_name}: checked verdicts disagree on the theorem name: {sorted(theorem_values)}",
            field="theorem",
        )
    theorem = next(iter(theorem_values))
    for record in targets:
        record["theorem"] = theorem

    targets.sort(key=lambda record: (record["operator"], record["index"]))
    all_counts = _empty_counts()
    for record in targets:
        _tally(all_counts, record)
    counts["all"] = all_counts
    fallbacks.sort(key=lambda item: (item["id"], item["field"]))

    header = {
        "schema": TARGET_SCHEMA,
        "manifest": rel(root, root / cfg["out"]),
        "deliverable": "T11.103.7",
        "experiment": cfg["experiment"],
        "source_variant_manifest": cfg["source_manifest"],
        "source_variant_manifest_sha256": source_sha,
        "authority_variant_manifest": cfg["authority_manifest"],
        "authority_variant_manifest_sha256": authority_sha,
        "authority_note": cfg["authority_note"],
        "theorem": theorem,
        "operators_order": operators_order,
        "binding_note": BINDING_NOTE,
        "byte_recomputation": {
            "object_recomputed_from_bytes": all_counts["object_recomputed_from_bytes"],
            "object_committed_manifest_fallback": all_counts["object_committed_manifest_fallback"],
            "statement_recomputed_from_bytes": all_counts["statement_recomputed_from_bytes"],
            "statement_committed_manifest_fallback": all_counts["statement_committed_manifest_fallback"],
            "verdict_recomputed_from_bytes": all_counts["verdict_recomputed_from_bytes"],
            "conclusion_committed_manifest_fallback": all_counts["conclusion_committed_manifest_fallback"],
            "fallbacks": fallbacks,
        },
        "counts": counts,
        "targets": targets,
    }
    return header



def _verify_digest(
    root: Path,
    relpath: str,
    bound_sha: str,
    *,
    kind: str,
    what: str,
    fallback_sha: str | None,
    record_id: str,
    field: str,
    check_bytes: bool,
    fallbacks: list[dict],
) -> bool:
    path = root / relpath
    if check_bytes and path.is_file():
        found = sha256_file(path)
        if found != bound_sha:
            raise TargetRefusal(
                kind,
                f"{record_id}: {what} {relpath} bytes hash to {found}, bound manifest says {bound_sha}",
                record_id=record_id,
                field=field,
                expected=bound_sha,
                found=found,
            )
        return True
    if fallback_sha is None:
        raise TargetRefusal(
            "UnverifiableIdentity",
            f"{record_id}: {what} bytes absent/not checked ({relpath}) and no committed-manifest digest available",
            record_id=record_id,
            field=field,
        )
    if not is_hex64(fallback_sha):
        raise TargetRefusal(
            "MalformedIdentity",
            f"{record_id}: committed-manifest fallback digest for {what} is malformed",
            record_id=record_id,
            field=field,
        )
    if fallback_sha != bound_sha:
        raise TargetRefusal(
            kind,
            f"{record_id}: {what} bound digest {bound_sha} disagrees with committed-manifest "
            f"digest {fallback_sha} (bytes not recomputed: {relpath})",
            record_id=record_id,
            field=field,
            expected=bound_sha,
            found=fallback_sha,
        )
    fallbacks.append(
        {
            "id": record_id,
            "field": field,
            "path": relpath,
            "source": "committed-manifest-fallback",
        }
    )
    return False


def validate_record(
    record: dict,
    root: Path = ROOT,
    *,
    source_record: dict | None = None,
    authority_record: dict | None = None,
    experiment: str | None = None,
    expected_theorem: str | None = None,
    check_bytes: bool = True,
) -> dict:
    """Validate one bound target record; return a per-record report or raise TargetRefusal."""
    if not isinstance(record, dict):
        raise TargetRefusal("MalformedIdentity", "target record is not a JSON object")
    label = _record_label(record)
    record_id = _require_nonempty_str(record, "id", label)
    exp = _require_nonempty_str(record, "experiment", record_id)
    if experiment is not None and exp != experiment:
        raise TargetRefusal(
            "IdentityMismatch",
            f"{record_id}: record experiment {exp!r} != manifest experiment {experiment!r}",
            record_id=record_id,
            field="experiment",
        )
    operator = _require_nonempty_str(record, "operator", record_id)
    if operator not in OPERATORS:
        raise TargetRefusal(
            "MalformedIdentity",
            f"{record_id}: unknown operator {operator!r}",
            record_id=record_id,
            field="operator",
        )
    if "index" not in record:
        raise TargetRefusal(
            "MissingIdentity", f"{record_id}: index is absent", record_id=record_id, field="index"
        )
    index = record["index"]
    if not isinstance(index, int) or isinstance(index, bool) or index < 0:
        raise TargetRefusal(
            "MalformedIdentity",
            f"{record_id}: index must be a non-negative integer",
            record_id=record_id,
            field="index",
        )
    expected_id = f"{exp.lower().replace('.', '')}:{operator}:{index:03d}"
    if record_id != expected_id:
        raise TargetRefusal(
            "MalformedIdentity",
            f"{record_id}: id does not match experiment/operator/index ({expected_id})",
            record_id=record_id,
            field="id",
        )
    if source_record is not None:
        if source_record.get("operator") != operator or source_record.get("index") != index:
            raise TargetRefusal(
                "IdentityMismatch",
                f"{record_id}: source manifest record is "
                f"{source_record.get('operator')}:{source_record.get('index')}",
                record_id=record_id,
                field="index",
            )
    theorem = _require_nonempty_str(record, "theorem", record_id)
    if expected_theorem is not None and theorem != expected_theorem:
        raise TargetRefusal(
            "TheoremMismatch",
            f"{record_id}: theorem {theorem!r} != manifest theorem {expected_theorem!r}",
            record_id=record_id,
            field="theorem",
        )

    object_path = _require_nonempty_str(record, "object_path", record_id)
    statement_path = _require_nonempty_str(record, "statement_path", record_id)
    query_path = _require_nonempty_str(record, "query_path", record_id)
    object_sha = _require_digest(record, "object_sha256", record_id)
    statement_sha = _require_digest(record, "statement_sha256", record_id)
    query_sha = _require_digest(record, "query_sha256", record_id)

    if source_record is not None:
        if source_record.get("object_path") != object_path:
            raise TargetRefusal(
                "IdentityMismatch",
                f"{record_id}: object_path {object_path} != source manifest "
                f"{source_record.get('object_path')}",
                record_id=record_id,
                field="object_path",
            )
        if source_record.get("query_path") != query_path:
            raise TargetRefusal(
                "IdentityMismatch",
                f"{record_id}: query_path {query_path} != source manifest "
                f"{source_record.get('query_path')}",
                record_id=record_id,
                field="query_path",
            )
    if statement_path != query_path:
        raise TargetRefusal(
            "StatementQueryMismatch",
            f"{record_id}: statement_path {statement_path} != query_path {query_path}",
            record_id=record_id,
            field="statement_path",
        )

    fallback_source = source_record
    if fallback_source is None:
        fallback_source = authority_record
    fallback_object = fallback_source.get("object_sha256") if fallback_source else None
    fallback_query = fallback_source.get("query_sha256") if fallback_source else None

    fallbacks: list[dict] = []
    object_recomputed = _verify_digest(
        root,
        object_path,
        object_sha,
        kind="ObjectDigestMismatch",
        what="object",
        fallback_sha=fallback_object,
        record_id=record_id,
        field="object_sha256",
        check_bytes=check_bytes,
        fallbacks=fallbacks,
    )
    statement_recomputed = _verify_digest(
        root,
        statement_path,
        statement_sha,
        kind="StatementDigestMismatch",
        what="statement",
        fallback_sha=fallback_query,
        record_id=record_id,
        field="statement_sha256",
        check_bytes=check_bytes,
        fallbacks=fallbacks,
    )
    query_recomputed = _verify_digest(
        root,
        query_path,
        query_sha,
        kind="QueryDigestMismatch",
        what="query",
        fallback_sha=fallback_query,
        record_id=record_id,
        field="query_sha256",
        check_bytes=check_bytes,
        fallbacks=fallbacks,
    )
    if statement_sha != query_sha:
        raise TargetRefusal(
            "StatementQueryMismatch",
            f"{record_id}: statement_sha256 {statement_sha} != query_sha256 {query_sha}",
            record_id=record_id,
            field="statement_sha256",
        )

    if "kernel_status" not in record:
        raise TargetRefusal(
            "MissingIdentity",
            f"{record_id}: kernel_status is absent",
            record_id=record_id,
            field="kernel_status",
        )
    status = record["kernel_status"]
    if status not in ("checked", "not-checked"):
        raise TargetRefusal(
            "MalformedIdentity",
            f"{record_id}: kernel_status must be 'checked' or 'not-checked'",
            record_id=record_id,
            field="kernel_status",
        )
    if "conclusion_sha256" not in record:
        raise TargetRefusal(
            "MissingIdentity",
            f"{record_id}: conclusion_sha256 is absent",
            record_id=record_id,
            field="conclusion_sha256",
        )
    conclusion = record["conclusion_sha256"]

    auth = authority_record if authority_record is not None else source_record
    auth_checked: bool | None = None
    auth_conclusion: str | None = None
    if auth is not None:
        auth_status = auth.get("kernel_status")
        auth_conclusion = auth.get("conclusion_sha256")
        if auth_status == "checked":
            if not is_hex64(auth_conclusion):
                raise TargetRefusal(
                    "MalformedIdentity",
                    f"{record_id}: authority manifest marks checked but conclusion is malformed",
                    record_id=record_id,
                    field="conclusion_sha256",
                )
            auth_checked = True
        else:
            if auth_conclusion is not None:
                raise TargetRefusal(
                    "ConclusionForUnchecked",
                    f"{record_id}: authority manifest status {auth_status!r} but conclusion non-null",
                    record_id=record_id,
                    field="conclusion_sha256",
                )
            auth_checked = False

    report = {
        "id": record_id,
        "checked": status == "checked",
        "object_recomputed": object_recomputed,
        "statement_recomputed": statement_recomputed,
        "query_recomputed": query_recomputed,
        "verdict_recomputed": False,
        "fallbacks": fallbacks,
    }

    if status == "not-checked":
        if conclusion is not None:
            raise TargetRefusal(
                "ConclusionForUnchecked",
                f"{record_id}: kernel_status=not-checked requires conclusion_sha256=null",
                record_id=record_id,
                field="conclusion_sha256",
            )
        if auth_checked is True:
            raise TargetRefusal(
                "KernelStatusMismatch",
                f"{record_id}: bound record is not-checked but authority manifest records checked",
                record_id=record_id,
                field="kernel_status",
            )
        verdict_path = record.get("verdict_path")
        if verdict_path is not None:
            if not isinstance(verdict_path, str) or not verdict_path:
                raise TargetRefusal(
                    "MalformedIdentity",
                    f"{record_id}: verdict_path must be null or a non-empty string",
                    record_id=record_id,
                    field="verdict_path",
                )
            vpath = root / verdict_path
            if check_bytes and vpath.is_file():
                records = parse_verdict_records(vpath.read_bytes(), vpath)
                matches = [
                    item
                    for item in records
                    if is_full_checked(item) and item["object_sha256"] == object_sha
                ]
                if matches:
                    raise TargetRefusal(
                        "KernelStatusMismatch",
                        f"{record_id}: bound not-checked but {verdict_path} has a checked "
                        f"verdict for this object",
                        record_id=record_id,
                        field="kernel_status",
                    )
        return report

    conclusion = _require_digest(record, "conclusion_sha256", record_id)
    if auth is not None:
        if auth_checked is not True:
            raise TargetRefusal(
                "KernelStatusMismatch",
                f"{record_id}: bound record is checked but authority manifest does not record checked",
                record_id=record_id,
                field="kernel_status",
            )
        if auth_conclusion != conclusion:
            raise TargetRefusal(
                "ConclusionMismatch",
                f"{record_id}: conclusion_sha256 {conclusion} != authority manifest {auth_conclusion}",
                record_id=record_id,
                field="conclusion_sha256",
                expected=conclusion,
                found=auth_conclusion,
            )

    verdict_path = record.get("verdict_path")
    if verdict_path is not None:
        if not isinstance(verdict_path, str) or not verdict_path:
            raise TargetRefusal(
                "MalformedIdentity",
                f"{record_id}: verdict_path must be null or a non-empty string",
                record_id=record_id,
                field="verdict_path",
            )
        vpath = root / verdict_path
        if check_bytes and vpath.is_file():
            data = vpath.read_bytes()
            stored_vsha = record.get("verdict_sha256")
            if stored_vsha is not None:
                if not is_hex64(stored_vsha):
                    raise TargetRefusal(
                        "MalformedIdentity",
                        f"{record_id}: verdict_sha256 is not 64 lowercase hex characters",
                        record_id=record_id,
                        field="verdict_sha256",
                    )
                found_vsha = sha256_bytes(data)
                if found_vsha != stored_vsha:
                    raise TargetRefusal(
                        "VerdictDigestMismatch",
                        f"{record_id}: verdict transcript {verdict_path} hashes to {found_vsha}, "
                        f"bound manifest says {stored_vsha}",
                        record_id=record_id,
                        field="verdict_sha256",
                        expected=stored_vsha,
                        found=found_vsha,
                    )
            records = parse_verdict_records(data, vpath)
            full = [item for item in records if is_full_checked(item)]
            if not full:
                raise TargetRefusal(
                    "VerdictNotChecked",
                    f"{record_id}: verdict transcript {verdict_path} has no full checked verdict",
                    record_id=record_id,
                    field="verdict_path",
                )
            matching = [item for item in full if item["object_sha256"] == object_sha]
            if not matching:
                found = full[0]["object_sha256"]
                raise TargetRefusal(
                    "VerdictObjectMismatch",
                    f"{record_id}: verdict binds object {found}, bound target object is {object_sha}",
                    record_id=record_id,
                    field="verdict_path",
                    expected=object_sha,
                    found=found,
                )
            conclusions = {item["conclusion_sha256"] for item in matching}
            if len(conclusions) != 1:
                raise TargetRefusal(
                    "ConclusionMismatch",
                    f"{record_id}: matching checked verdicts disagree on conclusion: "
                    f"{sorted(conclusions)}",
                    record_id=record_id,
                    field="conclusion_sha256",
                )
            verdict = matching[0]
            if verdict["theorem"] != theorem:
                raise TargetRefusal(
                    "VerdictTheoremMismatch",
                    f"{record_id}: verdict theorem {verdict['theorem']!r} != bound theorem {theorem!r}",
                    record_id=record_id,
                    field="theorem",
                    expected=theorem,
                    found=verdict["theorem"],
                )
            if verdict["conclusion_sha256"] != conclusion:
                raise TargetRefusal(
                    "ConclusionMismatch",
                    f"{record_id}: bound conclusion_sha256 {conclusion} != verdict "
                    f"conclusion {verdict['conclusion_sha256']}",
                    record_id=record_id,
                    field="conclusion_sha256",
                    expected=conclusion,
                    found=verdict["conclusion_sha256"],
                )
            stored_vobj = record.get("verdict_object_sha256")
            if stored_vobj is not None:
                if not is_hex64(stored_vobj):
                    raise TargetRefusal(
                        "MalformedIdentity",
                        f"{record_id}: verdict_object_sha256 is not 64 lowercase hex characters",
                        record_id=record_id,
                        field="verdict_object_sha256",
                    )
                if stored_vobj != verdict["object_sha256"]:
                    raise TargetRefusal(
                        "VerdictObjectMismatch",
                        f"{record_id}: recorded verdict_object_sha256 {stored_vobj} != "
                        f"verdict object {verdict['object_sha256']}",
                        record_id=record_id,
                        field="verdict_object_sha256",
                        expected=verdict["object_sha256"],
                        found=stored_vobj,
                    )
            report["verdict_recomputed"] = True
        else:
            if auth is not None and auth_checked is True and auth_conclusion == conclusion:
                fallbacks.append(
                    {
                        "id": record_id,
                        "field": "verdict_path",
                        "path": verdict_path,
                        "source": "committed-manifest-fallback",
                    }
                )
            else:
                raise TargetRefusal(
                    "MissingVerdict",
                    f"{record_id}: verdict transcript {verdict_path} is absent and no "
                    f"committed verdict conclusion fallback matches",
                    record_id=record_id,
                    field="verdict_path",
                )
    else:
        if auth is not None and auth_checked is True and auth_conclusion == conclusion:
            fallbacks.append(
                {
                    "id": record_id,
                    "field": "verdict_path",
                    "path": None,
                    "source": "committed-manifest-fallback",
                }
            )
        else:
            raise TargetRefusal(
                "MissingIdentity",
                f"{record_id}: checked target has no verdict_path and no authority conclusion fallback",
                record_id=record_id,
                field="verdict_path",
            )
    return report


def validate_manifest(
    data: dict,
    root: Path = ROOT,
    *,
    config_name: str | None = None,
    check_bytes: bool = True,
) -> dict:
    """Validate a bound target manifest against source/authority manifests and evidence."""
    if not isinstance(data, dict):
        raise TargetRefusal("MalformedManifest", "manifest is not a JSON object")
    schema = data.get("schema")
    if schema != TARGET_SCHEMA:
        raise TargetRefusal(
            "MalformedManifest",
            f"manifest schema {schema!r} != expected {TARGET_SCHEMA!r}",
            field="schema",
        )
    experiment = data.get("experiment")
    if config_name is None:
        for name, cfg in CONFIGS.items():
            if cfg["experiment"] == experiment:
                config_name = name
                break
    if config_name is None or config_name not in CONFIGS:
        raise TargetRefusal(
            "MalformedManifest",
            f"cannot identify experiment config for {experiment!r}",
            field="experiment",
        )
    cfg = CONFIGS[config_name]
    if experiment != cfg["experiment"]:
        raise TargetRefusal(
            "MalformedManifest",
            f"manifest experiment {experiment!r} != config experiment {cfg['experiment']!r}",
            field="experiment",
        )
    theorem = data.get("theorem")
    if not isinstance(theorem, str) or not theorem:
        raise TargetRefusal(
            "MissingIdentity",
            "manifest theorem is absent/malformed",
            field="theorem",
        )
    source_path = root / cfg["source_manifest"]
    authority_path = root / cfg["authority_manifest"]
    if not source_path.is_file():
        raise TargetRefusal(
            "MissingInput", f"variant manifest missing: {cfg['source_manifest']}"
        )
    if not authority_path.is_file():
        raise TargetRefusal(
            "MissingInput",
            f"authority variant manifest missing: {cfg['authority_manifest']}",
        )
    source_map = variant_map(json.loads(source_path.read_text(encoding="utf-8")))
    authority_map = variant_map(json.loads(authority_path.read_text(encoding="utf-8")))
    targets = data.get("targets")
    if not isinstance(targets, list):
        raise TargetRefusal(
            "MalformedManifest", "manifest targets must be a list", field="targets"
        )

    seen: set[tuple[str, int]] = set()
    fallbacks: list[dict] = []
    accepted = 0
    checked = 0
    not_checked = 0
    object_bytes = 0
    statement_bytes = 0
    query_bytes = 0
    verdict_bytes = 0

    for record in targets:
        if not isinstance(record, dict):
            raise TargetRefusal("MalformedIdentity", "target record is not a JSON object")
        operator = record.get("operator")
        index = record.get("index")
        key = (operator, index) if isinstance(operator, str) and isinstance(index, int) and not isinstance(index, bool) else None
        if key is not None:
            if key in seen:
                raise TargetRefusal(
                    "DuplicateRecord",
                    f"{experiment}: duplicate target record {operator}:{index:03d}",
                    field="targets",
                )
            seen.add(key)
        report = validate_record(
            record,
            root,
            source_record=source_map.get(key) if key is not None else None,
            authority_record=authority_map.get(key) if key is not None else None,
            experiment=experiment,
            expected_theorem=theorem,
            check_bytes=check_bytes,
        )
        if key is None:
            # validate_record would have refused a malformed operator/index; this is defensive.
            raise TargetRefusal("MalformedIdentity", "target record has malformed operator/index")
        if key not in source_map:
            raise TargetRefusal(
                "UnknownRecord",
                f"{experiment}: target record {key[0]}:{key[1]:03d} is not in the source manifest",
                record_id=report["id"],
                field="targets",
            )
        if key not in authority_map:
            raise TargetRefusal(
                "UnknownRecord",
                f"{experiment}: target record {key[0]}:{key[1]:03d} is not in the authority manifest",
                record_id=report["id"],
                field="targets",
            )
        accepted += 1
        checked += 1 if report["checked"] else 0
        not_checked += 0 if report["checked"] else 1
        object_bytes += 1 if report["object_recomputed"] else 0
        statement_bytes += 1 if report["statement_recomputed"] else 0
        query_bytes += 1 if report["query_recomputed"] else 0
        verdict_bytes += 1 if report["verdict_recomputed"] else 0
        fallbacks.extend(report["fallbacks"])

    missing = sorted(set(source_map) - seen)
    if missing:
        operator, index = missing[0]
        raise TargetRefusal(
            "MissingVariant",
            f"{experiment}: source manifest variant {operator}:{index:03d} has no target record",
            field="targets",
        )
    fallbacks.sort(key=lambda item: (item["id"], item["field"]))
    return {
        "manifest": data.get("manifest"),
        "experiment": experiment,
        "records": len(targets),
        "accepted": accepted,
        "checked": checked,
        "not_checked": not_checked,
        "object_recomputed_from_bytes": object_bytes,
        "statement_recomputed_from_bytes": statement_bytes,
        "query_recomputed_from_bytes": query_bytes,
        "verdict_recomputed_from_bytes": verdict_bytes,
        "fallbacks": fallbacks,
    }


def _print_generation_summary(config_name: str, header: dict) -> None:
    counts = header["counts"]
    print(
        f"{config_name}: {counts['all']['total']} bound target(s) from "
        f"{header['source_variant_manifest']}"
    )
    print(
        "operator                  total checked not-checked concl-bound concl-null "
        "object-bytes statement-bytes verdict-bytes superseded"
    )
    for operator in header["operators_order"]:
        c = counts[operator]
        print(
            f"{operator:<25} {c['total']:>5} {c['checked']:>7} {c['not_checked']:>11} "
            f"{c['conclusions_bound']:>11} {c['conclusions_null']:>10} "
            f"{c['object_recomputed_from_bytes']:>12} {c['statement_recomputed_from_bytes']:>15} "
            f"{c['verdict_recomputed_from_bytes']:>13} {c['source_conclusion_superseded']:>10}"
        )
    c = counts["all"]
    print(
        f"{'all':<25} {c['total']:>5} {c['checked']:>7} {c['not_checked']:>11} "
        f"{c['conclusions_bound']:>11} {c['conclusions_null']:>10} "
        f"{c['object_recomputed_from_bytes']:>12} {c['statement_recomputed_from_bytes']:>15} "
        f"{c['verdict_recomputed_from_bytes']:>13} {c['source_conclusion_superseded']:>10}"
    )
    br = header["byte_recomputation"]
    print(
        f"  theorem={header['theorem']} "
        f"object_recomputed={br['object_recomputed_from_bytes']}/{c['total']} "
        f"statement_recomputed={br['statement_recomputed_from_bytes']}/{c['total']} "
        f"verdict_recomputed={br['verdict_recomputed_from_bytes']}/{c['checked']} "
        f"fallbacks={len(br['fallbacks'])}"
    )
    for item in br["fallbacks"]:
        print(
            f"  not-recomputed-from-bytes: {item['id']} {item['field']} "
            f"({item['path']}) via {item['source']}"
        )
    print(f"  wrote {header['manifest']}")


def _print_validation_report(config_name: str, report: dict) -> None:
    print(
        f"{config_name}: accepted {report['accepted']}/{report['records']} bound target(s) "
        f"(checked={report['checked']}, not-checked={report['not_checked']}; "
        f"object-bytes={report['object_recomputed_from_bytes']}/{report['records']}, "
        f"statement-bytes={report['statement_recomputed_from_bytes']}/{report['records']}, "
        f"query-bytes={report['query_recomputed_from_bytes']}/{report['records']}, "
        f"verdict-bytes={report['verdict_recomputed_from_bytes']}/{report['checked']}; "
        f"fallbacks={len(report['fallbacks'])})"
    )
    for item in report["fallbacks"]:
        print(
            f"  not-recomputed-from-bytes: {item['id']} {item['field']} "
            f"({item['path']}) via {item['source']}"
        )


def _option_value(argv: list[str], flag: str) -> str | None:
    if flag not in argv:
        return None
    position = argv.index(flag)
    if position + 1 >= len(argv):
        raise TargetRefusal("Usage", f"{flag} needs a value")
    return argv[position + 1]


def main(argv: list[str]) -> int:
    try:
        root = Path(_option_value(argv, "--root") or ROOT)
        evidence_arg = _option_value(argv, "--experiment")
        path_arg = _option_value(argv, "--path")
        checking = "--check" in argv or "--validate" in argv
        if evidence_arg is not None:
            if evidence_arg not in CONFIGS:
                print(
                    f"variant_target_manifest: unknown experiment {evidence_arg!r} "
                    f"(known: {', '.join(CONFIGS)})",
                    file=sys.stderr,
                )
                return 2
            selected = [evidence_arg]
        else:
            selected = list(CONFIGS)

        if checking:
            reports: list[tuple[str, dict]] = []
            if path_arg is not None:
                target_path = Path(path_arg)
                if not target_path.is_file():
                    raise TargetRefusal("MissingInput", f"target manifest missing: {path_arg}")
                data = json.loads(target_path.read_text(encoding="utf-8"))
                if evidence_arg is None:
                    inferred = None
                    for name, cfg in CONFIGS.items():
                        if cfg["experiment"] == data.get("experiment"):
                            inferred = name
                            break
                    if inferred is None:
                        raise TargetRefusal(
                            "MalformedManifest",
                            f"cannot infer experiment from manifest {path_arg}",
                            field="experiment",
                        )
                    selected = [inferred]
                for name in selected:
                    reports.append(
                        (name, validate_manifest(data, root, config_name=name, check_bytes=True))
                    )
            else:
                for name in selected:
                    target_path = root / CONFIGS[name]["out"]
                    if not target_path.is_file():
                        raise TargetRefusal(
                            "MissingInput", f"target manifest missing: {CONFIGS[name]['out']}"
                        )
                    data = json.loads(target_path.read_text(encoding="utf-8"))
                    reports.append(
                        (name, validate_manifest(data, root, config_name=name, check_bytes=True))
                    )
            for name, report in reports:
                _print_validation_report(name, report)
            return 0

        for name in selected:
            header = build_target_manifest(name, root)
            out_path = root / CONFIGS[name]["out"]
            out_path.parent.mkdir(parents=True, exist_ok=True)
            out_path.write_text(
                json.dumps(header, indent=2, ensure_ascii=True) + "\n",
                encoding="utf-8",
            )
            _print_generation_summary(name, header)
        return 0
    except TargetRefusal as exc:
        print(f"variant_target_manifest: REFUSED: {exc}", file=sys.stderr)
        return 1
    except (OSError, json.JSONDecodeError) as exc:
        print(f"variant_target_manifest: REFUSED: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
