#!/usr/bin/env python3
"""tools/claim_assessment.py — typed claims, assessments and evidence residuals.

This is **development tooling**, not part of the production library, checker,
compiler or public API.  It reads committed evidence bytes and answers one
question: *which required evidence roles are actually validated for this claim,
and what is missing?*

The claim is a JSON document (``tekmerion.claim/1``)::

    {
      "schema": "tekmerion.claim/1",
      "id": "x86-bignum-madd-checked",
      "statement": "descriptive prose; never authority",
      "target": {"kind": "theorem", "name": "BIGNUM_MADD_CORRECT",
                 "task": "x86.bignum_madd.BIGNUM_MADD_CORRECT"},
      "transition": "checked",
      "chain": ["role-a", "role-b"],          # optional, informational
      "required": [
        {"role": "record", "kind": "construction_record",
         "path": "research/...json", "sha256": "<64 hex>",
         "target": "BIGNUM_MADD_CORRECT", "transition": "checked"}
      ]
    }

``transition`` is one of ``checked``, ``admitted``, ``generalises``,
``refuted`` or ``stale``.  Every required role names a ``path``, the expected
``sha256`` of that file, a ``kind`` and optional ``target``/``transition``
fields.  A role may also declare ``capability``; an unimplemented capability is
reported as ``MissingCapability`` rather than being silently ignored.

Kinds
-----
``checked_verdict``
    A ``CheckedVerdict`` / ``===VERDICT=== status=checked`` line.  With
    ``variant_object_sha256`` the verdict must name that object; otherwise the
    first checked verdict in the file is used.
``admission_record``
    A bound observation, delegated to
    ``tools/evidence_dimensions.py --admit-observation``.
``construction_record``
    A ``tekmerion.construction-record/1`` document, delegated to
    ``tools/evidence_dimensions.py --check-construction-record``.
``evidence_bundle``
    A ``tekmerion.evidence-bundle/1`` manifest, delegated to
    ``tools/evidence_dimensions.py --check-bundle DIR MANIFEST``.
``dependency_closure``
    A JSON closure record whose ``status``/``verdict`` is ``PASS``/``OK``.
``refusal``
    A JSON refusal record (``status = refused`` or ``refused = true``).  A
    validated refusal refutes a claim whose target it names.
``sibling_transfer``
    A receipt that records a sibling variant's answer emission.  It supports
    ``generalises`` only when the same record also contains a sealed kernel
    verdict for that variant object; an emission alone supports ``transferred``.

Assessment statuses are ``ESTABLISHED``, ``UNRESOLVED``, ``REFUTED`` and
``STALE``.  Prose never establishes anything.  A required role that is absent
or unreadable is ``MissingEvidence`` and the claim is ``UNRESOLVED``; a role
whose bytes exist but no longer hash to the recorded digest is ``STALE``.  A
validated refusal is ``REFUTED``.  A claim whose transition is not supported by
any validated record is ``UNRESOLVED`` with ``MissingMechanism``.

    R = E_required \\ E_validated

The residual is derived from the files on disk, never from the prose or from a
hand-declared chain.  The chain is recorded but is not authority.

Usage
-----
    python3 tools/claim_assessment.py --claim FILE [--json] [--repo DIR]
    python3 tools/claim_assessment.py --self-test

Exit status:
    0  ESTABLISHED
    1  UNRESOLVED, REFUTED or STALE
    2  usage, schema, claim-file or repository error

The tool is offline: it uses only the Python standard library plus the shipped
``tools/evidence_dimensions.py`` for the three authority calls above.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
from dataclasses import dataclass, field
from typing import Any

SCHEMA = "tekmerion.claim/1"
ASSESSMENT_SCHEMA = "tekmerion.claim-assessment/1"

KINDS = (
    "checked_verdict",
    "admission_record",
    "construction_record",
    "evidence_bundle",
    "dependency_closure",
    "refusal",
    "sibling_transfer",
)
TRANSITIONS = ("checked", "admitted", "generalises", "refuted", "stale")
STATUSES = ("ESTABLISHED", "UNRESOLVED", "REFUTED", "STALE")

#: Every kind is implemented, plus the primitive capabilities the validators
#: rely on.  A claim that names a capability outside this set is refused as a
#: missing capability, never treated as established.
IMPLEMENTED_CAPABILITIES = frozenset(KINDS) | frozenset(
    {"sha256-digest", "json-parse", "markdown-scan"}
)

RESIDUAL_ORDER = {"MissingEvidence": 0, "MissingMechanism": 1, "MissingCapability": 2}

EXIT_ESTABLISHED = 0
EXIT_NOT_ESTABLISHED = 1
EXIT_USAGE = 2

HEX64 = re.compile(r"^[0-9a-f]{64}$")
VERDICT_FIELD = re.compile(r"([A-Za-z_][A-Za-z0-9_]*)=(\"[^\"]*\"|\[[^\]]*\]|\S+)")
TOOLS_DIR = os.path.dirname(os.path.abspath(__file__))
EVIDENCE_DIMENSIONS = os.path.join(TOOLS_DIR, "evidence_dimensions.py")


class ClaimError(Exception):
    """A claim file or command-line usage is invalid (exit status 2)."""


# ---------------------------------------------------------------------------
# small helpers
# ---------------------------------------------------------------------------


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def normalize_target(raw: Any) -> dict:
    if isinstance(raw, str):
        name = raw.strip()
        if not name:
            raise ClaimError("target must be a non-empty string")
        return {"kind": "theorem", "name": name, "task": name}
    if isinstance(raw, dict):
        name = str(raw.get("name") or raw.get("theorem") or raw.get("task") or "").strip()
        task = str(raw.get("task") or name).strip()
        kind = str(raw.get("kind") or "theorem").strip()
        if not name and not task:
            raise ClaimError("target must name a theorem or task")
        return {"kind": kind, "name": name or task, "task": task or name}
    raise ClaimError("target must be a string or an object")


def normalized(value: Any) -> str:
    return str(value or "").strip().lower()


def target_tokens(claim_target: dict, role: dict) -> list[str]:
    values = {normalized(claim_target.get("name")), normalized(claim_target.get("task"))}
    role_target = normalized(role.get("target"))
    if role_target:
        values.add(role_target)
    return sorted(token for token in values if token)


def field_names_target(value: Any, tokens: list[str]) -> bool:
    """True when a record field names one of the claim's target tokens."""
    text = normalized(value)
    if not text:
        return False
    return any(token == text or token in text or text in token for token in tokens)


def clean_line(line: str) -> str:
    text = line.strip()
    text = text.lstrip(">*-+ \t")
    text = text.replace("`", "").replace("*", "")
    return text.strip()


def parse_verdict_line(line: str) -> dict | None:
    """Parse a ``CheckedVerdict`` or ``===VERDICT=== status=checked`` line."""
    text = clean_line(line)
    is_checked = text.startswith("CheckedVerdict")
    is_verdict = text.startswith("===VERDICT===")
    if not is_checked and not is_verdict:
        return None
    fields = {match.group(1).lower(): match.group(2).strip().strip('"') for match in VERDICT_FIELD.finditer(text)}
    status = normalized(fields.get("status"))
    if is_checked and not status:
        status = "checked"
    fields["_status"] = status
    fields["_raw"] = text
    return fields


def find_verdict(text: str, object_sha256: str = "") -> dict | None:
    """The first checked verdict, optionally constrained to one object digest."""
    wanted = normalized(object_sha256)
    for line in text.splitlines():
        fields = parse_verdict_line(line)
        if fields is None or fields.get("_status") != "checked":
            continue
        if wanted and normalized(fields.get("object_sha256")) != wanted:
            continue
        return fields
    return None


# ---------------------------------------------------------------------------
# role results and residuals
# ---------------------------------------------------------------------------


@dataclass
class RoleResult:
    role: str
    kind: str
    path: str
    expected_sha256: str
    state: str = "missing"  # validated|missing|unreadable|digest_mismatch|invalid|unsupported_capability
    detail: str = ""
    observed_sha256: str = ""
    supported_transitions: tuple[str, ...] = ()
    declared_transition: str = ""
    capability: str = ""
    refutes: bool = False
    extra: dict = field(default_factory=dict)

    def as_dict(self) -> dict:
        return {
            "role": self.role,
            "kind": self.kind,
            "path": self.path,
            "expected_sha256": self.expected_sha256,
            "observed_sha256": self.observed_sha256,
            "state": self.state,
            "detail": self.detail,
            "supported_transitions": list(self.supported_transitions),
            "declared_transition": self.declared_transition,
            "capability": self.capability,
            "refutes": self.refutes,
            "extra": dict(self.extra),
        }


def residual_item(
    residual_class: str,
    *,
    role: str = "",
    kind: str = "",
    path: str = "",
    reason: str = "",
    transition: str = "",
    capability: str = "",
    detail: str = "",
) -> dict:
    return {
        "class": residual_class,
        "role": role,
        "kind": kind,
        "path": path,
        "reason": reason,
        "transition": transition,
        "capability": capability,
        "detail": detail,
    }


def _invalid_reason(detail: str) -> str:
    """The leading reason token of an invalid role's detail."""
    return detail.split(":", 1)[0].strip() or "invalid"


def _residual_sort(item: dict) -> tuple:
    return (
        RESIDUAL_ORDER.get(item.get("class", ""), 99),
        item.get("role", ""),
        item.get("transition", ""),
        item.get("capability", ""),
        item.get("detail", ""),
    )


# ---------------------------------------------------------------------------
# claim loading and schema
# ---------------------------------------------------------------------------


def load_claim(path: str) -> dict:
    try:
        with open(path, "rb") as handle:
            data = handle.read()
    except OSError as exc:
        raise ClaimError(f"cannot read claim file {path}: {exc}") from exc
    try:
        claim = json.loads(data)
    except json.JSONDecodeError as exc:
        raise ClaimError(f"claim file {path} is not valid JSON: {exc}") from exc
    if not isinstance(claim, dict):
        raise ClaimError("claim must be a JSON object")
    return claim


def validate_claim_schema(claim: dict) -> dict:
    """Validate and normalize a claim.  Raises `ClaimError` on any defect."""
    if str(claim.get("schema") or "").strip() != SCHEMA:
        raise ClaimError(f"schema must be {SCHEMA!r}, got {claim.get('schema')!r}")
    claim_id = str(claim.get("id") or "").strip()
    if not claim_id:
        raise ClaimError("id must be a non-empty string")
    statement = str(claim.get("statement") or "").strip()
    if not statement:
        raise ClaimError("statement must be a non-empty string (descriptive prose only)")
    target = normalize_target(claim.get("target"))
    transition = normalized(claim.get("transition"))
    if transition not in TRANSITIONS:
        raise ClaimError(f"transition must be one of {', '.join(TRANSITIONS)}; got {transition!r}")

    raw_required = claim.get("required", [])
    if not isinstance(raw_required, list):
        raise ClaimError("required must be a list")
    required: list[dict] = []
    seen_roles: set[str] = set()
    for index, item in enumerate(raw_required):
        if not isinstance(item, dict):
            raise ClaimError(f"required[{index}] must be an object")
        role = str(item.get("role") or "").strip()
        if not role:
            raise ClaimError(f"required[{index}].role must be a non-empty string")
        if role in seen_roles:
            raise ClaimError(f"duplicate required role {role!r}")
        seen_roles.add(role)
        kind = normalized(item.get("kind"))
        if kind not in KINDS:
            raise ClaimError(
                f"required[{index}].kind must be one of {', '.join(KINDS)}; got {kind!r}"
            )
        path = str(item.get("path") or "").strip()
        if not path:
            raise ClaimError(f"required[{index}].path must be a non-empty string")
        digest = normalized(item.get("sha256"))
        if not HEX64.match(digest):
            raise ClaimError(f"required[{index}].sha256 must be 64 hex characters")
        role_transition = normalized(item.get("transition"))
        if role_transition and role_transition not in TRANSITIONS:
            raise ClaimError(
                f"required[{index}].transition must be one of {', '.join(TRANSITIONS)}"
            )
        capability = str(item.get("capability") or "").strip()
        required.append(
            {
                "role": role,
                "kind": kind,
                "path": path,
                "sha256": digest,
                "target": str(item.get("target") or "").strip(),
                "transition": role_transition,
                "capability": capability,
                "bundle_root": str(item.get("bundle_root") or "").strip(),
                "variant_object_sha256": normalized(item.get("variant_object_sha256")),
                "answer_marker": str(item.get("answer_marker") or "").strip(),
                "object_sha256": normalized(item.get("object_sha256")),
                "answer_sha256": normalized(item.get("answer_sha256")),
                "conclusion_sha256": normalized(item.get("conclusion_sha256")),
            }
        )

    chain: list[str] = []
    raw_chain = claim.get("chain")
    if raw_chain is not None:
        if not isinstance(raw_chain, list) or not all(isinstance(name, str) for name in raw_chain):
            raise ClaimError("chain must be a list of role names")
        for name in raw_chain:
            if name not in seen_roles:
                raise ClaimError(f"chain names an undeclared role {name!r}")
            chain.append(name)

    return {
        "schema": SCHEMA,
        "id": claim_id,
        "statement": statement,
        "target": target,
        "transition": transition,
        "required": required,
        "chain": chain,
    }


# ---------------------------------------------------------------------------
# authority calls (evidence_dimensions.py)
# ---------------------------------------------------------------------------


def run_evidence_dimensions(args: list[str], repo_root: str) -> tuple[int, str]:
    if not os.path.isfile(EVIDENCE_DIMENSIONS):
        return EXIT_USAGE, f"authority-unavailable: {EVIDENCE_DIMENSIONS}"
    try:
        proc = subprocess.run(
            [sys.executable, EVIDENCE_DIMENSIONS, *args],
            cwd=repo_root,
            capture_output=True,
            text=True,
            timeout=600,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        return EXIT_USAGE, f"authority-unavailable: {exc}"
    return proc.returncode, (proc.stdout or "") + (proc.stderr or "")


def first_refusal(output: str) -> str:
    for line in output.splitlines():
        stripped = line.strip()
        if stripped.startswith("refuse "):
            return stripped[len("refuse ") :].strip()
    return "authority-refused"


def resolve_path(path: str, repo_root: str) -> str:
    return path if os.path.isabs(path) else os.path.join(repo_root, path)


# ---------------------------------------------------------------------------
# kind validators
# ---------------------------------------------------------------------------


def _validated(result: RoleResult, transitions: tuple[str, ...], detail: str) -> RoleResult:
    result.state = "validated"
    result.supported_transitions = transitions
    result.detail = detail
    return result


def _invalid(result: RoleResult, reason: str, detail: str = "") -> RoleResult:
    result.state = "invalid"
    result.detail = reason if not detail else f"{reason}: {detail}"
    return result


def validate_checked_verdict(result: RoleResult, role: dict, text: str, tokens: list[str]) -> RoleResult:
    wanted = str(role.get("variant_object_sha256") or role.get("object_sha256") or "")
    verdict = find_verdict(text, wanted)
    if verdict is None:
        if wanted:
            return _invalid(result, "no-checked-verdict", f"object_sha256={wanted}")
        return _invalid(result, "no-checked-verdict")
    if tokens and not (
        field_names_target(verdict.get("theorem"), tokens)
        or field_names_target(verdict.get("source"), tokens)
    ):
        return _invalid(result, "target-mismatch", str(verdict.get("theorem") or verdict.get("source")))
    for anchor in ("object_sha256", "answer_sha256", "conclusion_sha256"):
        expected = role.get(anchor)
        if expected and normalized(verdict.get(anchor)) != expected:
            return _invalid(result, "verdict-anchor-mismatch", anchor)
    result.extra["verdict"] = {
        key: value for key, value in verdict.items() if not key.startswith("_")
    }
    return _validated(result, ("checked",), "checked verdict line validated")


def validate_construction_record(
    result: RoleResult, role: dict, path: str, repo_root: str, tokens: list[str]
) -> RoleResult:
    try:
        with open(path, "rb") as handle:
            record = json.loads(handle.read())
    except (OSError, json.JSONDecodeError) as exc:
        return _invalid(result, "unreadable-record", str(exc))
    if not isinstance(record, dict):
        return _invalid(result, "record-not-an-object")
    if tokens and not (
        field_names_target(record.get("task"), tokens)
        or field_names_target((record.get("sealed_verdict") or {}).get("theorem"), tokens)
    ):
        return _invalid(result, "target-mismatch", str(record.get("task")))
    rc, output = run_evidence_dimensions(["--check-construction-record", path], repo_root)
    if rc != 0:
        return _invalid(result, "construction-record-refused", first_refusal(output))
    status = normalized((record.get("sealed_verdict") or {}).get("status"))
    transitions = ("checked",) if status == "checked" else ()
    if status in ("admitted", "admission"):
        transitions = ("admitted",)
    result.extra["sealed_status"] = status
    return _validated(result, transitions, f"construction record validated (sealed status {status or '?'})")


def validate_evidence_bundle(
    result: RoleResult, role: dict, path: str, repo_root: str, tokens: list[str]
) -> RoleResult:
    bundle_root = role.get("bundle_root") or os.path.dirname(path)
    bundle_root = resolve_path(bundle_root, repo_root)
    try:
        with open(path, "rb") as handle:
            manifest = json.loads(handle.read())
    except (OSError, json.JSONDecodeError) as exc:
        return _invalid(result, "unreadable-manifest", str(exc))
    if not isinstance(manifest, dict):
        return _invalid(result, "manifest-not-an-object")
    if tokens and not field_names_target(manifest.get("task"), tokens):
        return _invalid(result, "target-mismatch", str(manifest.get("task")))
    rc, output = run_evidence_dimensions(["--check-bundle", bundle_root, path], repo_root)
    if rc != 0:
        return _invalid(result, "evidence-bundle-refused", first_refusal(output))
    raw_verdict = manifest.get("verdict")
    verdict: dict = raw_verdict if isinstance(raw_verdict, dict) else {}
    status = normalized(verdict.get("status"))
    transitions: tuple[str, ...] = ()
    if status == "checked":
        transitions = ("checked",)
    elif status == "admitted" or verdict.get("admitted") is True:
        transitions = ("admitted",)
    result.extra["verdict"] = {
        "status": status,
        "admitted": bool(verdict.get("admitted")),
    }
    return _validated(result, transitions, f"evidence bundle validated (verdict status {status or '?'})")


def validate_admission_record(
    result: RoleResult, role: dict, path: str, repo_root: str, tokens: list[str]
) -> RoleResult:
    try:
        with open(path, "rb") as handle:
            record = json.loads(handle.read())
    except (OSError, json.JSONDecodeError) as exc:
        return _invalid(result, "unreadable-record", str(exc))
    if not isinstance(record, dict):
        return _invalid(result, "record-not-an-object")
    if tokens and not (
        field_names_target(record.get("task"), tokens)
        or field_names_target((record.get("verdict") or {}).get("theorem"), tokens)
    ):
        return _invalid(result, "target-mismatch", str(record.get("task")))
    rc, output = run_evidence_dimensions(["--admit-observation", path], repo_root)
    if rc != 0:
        return _invalid(result, "admission-record-refused", first_refusal(output))
    status = normalized((record.get("verdict") or {}).get("status")) or normalized(
        (record.get("observation") or {}).get("status")
    )
    transitions = ("admitted",) if status in ("", "admitted", "checked") else ()
    result.extra["status"] = status
    return _validated(result, transitions, f"bound observation admitted (status {status or '?'})")


def validate_dependency_closure(
    result: RoleResult, role: dict, text: str, tokens: list[str]
) -> RoleResult:
    try:
        record = json.loads(text)
    except json.JSONDecodeError as exc:
        return _invalid(result, "invalid-json", str(exc))
    if not isinstance(record, dict):
        return _invalid(result, "record-not-an-object")
    if tokens:
        candidate = record.get("task") or record.get("theorem")
        if candidate and not field_names_target(candidate, tokens):
            return _invalid(result, "target-mismatch", str(candidate))
    status = ""
    for key in ("status", "verdict"):
        if isinstance(record.get(key), str):
            status = normalized(record[key])
            break
    if not status and isinstance(record.get("closure"), dict):
        status = normalized(record["closure"].get("status") or record["closure"].get("verdict"))
    if status not in ("pass", "ok", "closed", "valid", "checked", "admitted"):
        return _invalid(result, "closure-not-pass", status or "status-missing")
    transitions = ("admitted",) if status == "admitted" else ("checked",)
    result.extra["status"] = status
    return _validated(result, transitions, f"dependency closure status {status}")


def validate_refusal(result: RoleResult, role: dict, text: str, tokens: list[str]) -> RoleResult:
    try:
        record = json.loads(text)
    except json.JSONDecodeError as exc:
        return _invalid(result, "invalid-json", str(exc))
    if not isinstance(record, dict):
        return _invalid(result, "record-not-an-object")
    status = normalized(record.get("status"))
    refused = status == "refused" or record.get("refused") is True
    if not refused:
        return _invalid(result, "not-a-refusal", status or "status-missing")
    if tokens and not field_names_target(record.get("task"), tokens):
        return _invalid(result, "target-mismatch", str(record.get("task")))
    reason = str(record.get("reason") or "").strip()
    result.refutes = True
    result.extra["refusal_reason"] = reason
    return _validated(result, ("refuted",), f"refusal recorded ({reason or 'no reason'})")


def validate_sibling_transfer(
    result: RoleResult, role: dict, text: str, tokens: list[str]
) -> RoleResult:
    marker = role.get("answer_marker")
    emission = any(
        "wrote " in line and ".answer" in line and "bytes=" in line and (not marker or marker in line)
        for line in text.splitlines()
    )
    if not emission:
        return _invalid(result, "no-answer-emission", marker or "any .answer marker")
    variant_sha = role.get("variant_object_sha256")
    if variant_sha and variant_sha not in text.lower():
        return _invalid(result, "variant-object-not-named", variant_sha)
    if tokens and not any(token in text.lower() for token in tokens):
        return _invalid(result, "target-mismatch")
    verdict = find_verdict(text, variant_sha) if variant_sha else None
    if verdict is not None:
        result.extra["kernel_verdict"] = {
            key: value for key, value in verdict.items() if not key.startswith("_")
        }
        return _validated(
            result,
            ("generalises",),
            f"variant answer emitted and sealed kernel verdict present for {variant_sha}",
        )
    result.extra["kernel_verdict"] = None
    detail = f"variant answer emitted; no sealed-kernel verdict for object {variant_sha or '?'}"
    return _validated(result, ("transferred",), detail)


# ---------------------------------------------------------------------------
# role and claim assessment
# ---------------------------------------------------------------------------


def validate_required_role(role: dict, claim_target: dict, repo_root: str) -> RoleResult:
    path = resolve_path(role["path"], repo_root)
    result = RoleResult(
        role=role["role"],
        kind=role["kind"],
        path=role["path"],
        expected_sha256=role["sha256"],
        declared_transition=role.get("transition", ""),
        capability=role.get("capability", ""),
    )
    tokens = target_tokens(claim_target, role)

    capability = role.get("capability", "")
    if capability and capability not in IMPLEMENTED_CAPABILITIES:
        result.state = "unsupported_capability"
        result.detail = f"capability {capability!r} is not implemented"
        return result

    try:
        with open(path, "rb") as handle:
            data = handle.read()
    except FileNotFoundError:
        result.state = "missing"
        result.detail = "required role is absent"
        return result
    except OSError as exc:
        result.state = "unreadable"
        result.detail = f"unreadable: {exc}"
        return result

    result.observed_sha256 = sha256_bytes(data)
    if result.observed_sha256 != role["sha256"]:
        result.state = "digest_mismatch"
        result.detail = (
            f"recorded {role['sha256']} but the file is {result.observed_sha256}"
        )
        return result

    try:
        text = data.decode("utf-8")
    except UnicodeDecodeError as exc:
        result.state = "unreadable"
        result.detail = f"not UTF-8: {exc}"
        return result

    kind = role["kind"]
    if kind == "checked_verdict":
        return validate_checked_verdict(result, role, text, tokens)
    if kind == "construction_record":
        return validate_construction_record(result, role, path, repo_root, tokens)
    if kind == "evidence_bundle":
        return validate_evidence_bundle(result, role, path, repo_root, tokens)
    if kind == "admission_record":
        return validate_admission_record(result, role, path, repo_root, tokens)
    if kind == "dependency_closure":
        return validate_dependency_closure(result, role, text, tokens)
    if kind == "refusal":
        return validate_refusal(result, role, text, tokens)
    if kind == "sibling_transfer":
        return validate_sibling_transfer(result, role, text, tokens)
    # Unreachable: schema validation already refused an unknown kind.
    result.state = "invalid"
    result.detail = f"unhandled kind {kind!r}"
    return result


def assess_claim(claim: dict, repo_root: str) -> dict:
    """Validate every required role and derive status plus the residual set."""
    results = [validate_required_role(role, claim["target"], repo_root) for role in claim["required"]]

    residual: list[dict] = []
    validated: list[str] = []
    supported: set[str] = set()
    stale_any = False
    refused_any = False
    refused_by = ""
    refusal_reason = ""

    for result in results:
        if result.state == "validated":
            validated.append(result.role)
            supported.update(result.supported_transitions)
        elif result.state == "digest_mismatch":
            stale_any = True
            residual.append(
                residual_item(
                    "MissingEvidence",
                    role=result.role,
                    kind=result.kind,
                    path=result.path,
                    reason="digest_mismatch",
                    detail=result.detail,
                )
            )
        elif result.state in ("missing", "unreadable"):
            residual.append(
                residual_item(
                    "MissingEvidence",
                    role=result.role,
                    kind=result.kind,
                    path=result.path,
                    reason=result.state,
                    detail=result.detail,
                )
            )
        elif result.state == "invalid":
            residual.append(
                residual_item(
                    "MissingEvidence",
                    role=result.role,
                    kind=result.kind,
                    path=result.path,
                    reason=_invalid_reason(result.detail),
                    detail=result.detail,
                )
            )
        elif result.state == "unsupported_capability":
            residual.append(
                residual_item(
                    "MissingCapability",
                    role=result.role,
                    kind=result.kind,
                    path=result.path,
                    reason="capability-not-implemented",
                    capability=result.capability,
                    detail=result.detail,
                )
            )
        if result.refutes and result.state == "validated":
            refused_any = True
            refused_by = result.role
            refusal_reason = str(result.extra.get("refusal_reason") or "")

    transition = claim["transition"]
    mechanism_supported = transition in supported
    if not mechanism_supported and not stale_any and not refused_any:
        declared_roles = [r.role for r in results if r.declared_transition == transition]
        detail_parts = []
        if not claim["required"]:
            detail_parts.append("claim declares no required evidence roles; prose is not authority")
        if declared_roles:
            detail_parts.append(
                "roles declaring this transition: " + ", ".join(declared_roles)
            )
        if supported:
            detail_parts.append("validated transitions: " + ", ".join(sorted(supported)))
        else:
            detail_parts.append("no validated record supports any transition")
        residual.append(
            residual_item(
                "MissingMechanism",
                transition=transition,
                detail="; ".join(detail_parts),
            )
        )

    if stale_any:
        status = "STALE"
    elif refused_any:
        status = "REFUTED"
    elif (
        claim["required"]
        and len(validated) == len(claim["required"])
        and mechanism_supported
        and not residual
    ):
        status = "ESTABLISHED"
    else:
        status = "UNRESOLVED"

    residual.sort(key=_residual_sort)

    chain = claim["chain"]
    chain_status = "absent"
    if chain:
        chain_validated = {r.role for r in results if r.state == "validated"}
        chain_status = "complete" if set(chain) <= chain_validated else "incomplete"

    return {
        "schema": ASSESSMENT_SCHEMA,
        "id": claim["id"],
        "statement": claim["statement"],
        "statement_is_authority": False,
        "target": claim["target"],
        "transition": transition,
        "status": status,
        "required": [r.as_dict() for r in results],
        "validated_roles": validated,
        "residual": residual,
        "mechanism": {
            "transition": transition,
            "supported": mechanism_supported,
            "supported_transitions": sorted(supported),
        },
        "chain": chain,
        "chain_status": chain_status,
        "refutation": (
            {"role": refused_by, "reason": refusal_reason} if refused_any else None
        ),
    }


# ---------------------------------------------------------------------------
# rendering
# ---------------------------------------------------------------------------


def render_human(assessment: dict) -> str:
    lines = [
        f"claim {assessment['id']}",
        f"  statement (descriptive, not authority): {assessment['statement']}",
        (
            f"  target {assessment['target']['name']} kind={assessment['target']['kind']} "
            f"task={assessment['target']['task']}"
        ),
        f"  transition {assessment['transition']}",
        f"  status {assessment['status']}",
        f"  required {len(assessment['required'])} validated {len(assessment['validated_roles'])}",
    ]
    for role in assessment["required"]:
        if role["state"] == "validated":
            transitions = ",".join(role["supported_transitions"]) or "-"
            lines.append(
                f"    validated {role['role']} kind={role['kind']} "
                f"supports={transitions} sha256={role['observed_sha256']}"
            )
        else:
            lines.append(
                f"    not-validated {role['role']} kind={role['kind']} "
                f"state={role['state']} detail={role['detail']}"
            )
    lines.append(f"  residual {len(assessment['residual'])}")
    for item in assessment["residual"]:
        parts = [item["class"]]
        for key in ("role", "kind", "reason", "transition", "capability"):
            if item.get(key):
                parts.append(f"{key}={item[key]}")
        if item.get("detail"):
            parts.append(f"detail={item['detail']}")
        lines.append("    " + " ".join(parts))
    mechanism = assessment["mechanism"]
    lines.append(
        f"  mechanism transition={mechanism['transition']} "
        f"supported={str(mechanism['supported']).lower()} "
        f"validated-transitions={','.join(mechanism['supported_transitions']) or '-'}"
    )
    if assessment["chain"]:
        lines.append(
            f"  chain {'->'.join(assessment['chain'])} status={assessment['chain_status']}"
        )
    if assessment["refutation"]:
        lines.append(
            f"  refuted-by {assessment['refutation']['role']} "
            f"reason={assessment['refutation']['reason'] or '-'}"
        )
    return "\n".join(lines)


def render_json(assessment: dict) -> str:
    return json.dumps(assessment, indent=2, sort_keys=True)


# ---------------------------------------------------------------------------
# self-test
# ---------------------------------------------------------------------------


SELF_TEST_VERDICT = (
    "CheckedVerdict theorem=TEST_THM conclusion_sha256="
    + "0" * 64
    + " answer_sha256="
    + "1" * 64
    + " object_sha256="
    + "2" * 64
    + " hyp=0 frees=0 mask=[1, 2, 3] source=test.TEST_THM\n"
)


def _sha(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def self_test() -> int:
    failures = 0

    def check(name: str, condition: bool, detail: str = "") -> None:
        nonlocal failures
        print(f"claim_assessment self-test {'ok' if condition else 'FAIL'} {name}")
        if not condition:
            failures += 1
            if detail:
                print(f"  {detail}")

    with tempfile.TemporaryDirectory(prefix="claim-assessment-") as tmp:
        verdict_path = os.path.join(tmp, "verdict.txt")
        with open(verdict_path, "w", encoding="utf-8") as handle:
            handle.write(SELF_TEST_VERDICT)
        verdict_sha = _sha(SELF_TEST_VERDICT)

        base = {
            "schema": SCHEMA,
            "id": "self-test",
            "statement": "A prose sentence that is not authority.",
            "target": {"kind": "theorem", "name": "TEST_THM", "task": "test.TEST_THM"},
            "transition": "checked",
        }

        established = dict(base, required=[
            {"role": "verdict", "kind": "checked_verdict", "path": verdict_path,
             "sha256": verdict_sha, "target": "TEST_THM", "transition": "checked"}
        ])
        result = assess_claim(validate_claim_schema(established), tmp)
        check("checked-verdict-establishes", result["status"] == "ESTABLISHED", result["status"])

        mismatched = dict(base, required=[
            {"role": "verdict", "kind": "checked_verdict", "path": verdict_path,
             "sha256": "f" * 64}
        ])
        result = assess_claim(validate_claim_schema(mismatched), tmp)
        check(
            "digest-mismatch-is-stale",
            result["status"] == "STALE"
            and any(item["class"] == "MissingEvidence" for item in result["residual"]),
            result["status"],
        )

        prose_only = dict(base, required=[])
        result = assess_claim(validate_claim_schema(prose_only), tmp)
        check(
            "prose-cannot-establish",
            result["status"] == "UNRESOLVED" and result["statement_is_authority"] is False,
            result["status"],
        )

        capability = dict(base, transition="generalises", required=[
            {"role": "replay", "kind": "checked_verdict", "path": verdict_path,
             "sha256": verdict_sha, "capability": "hol-kernel-replay"}
        ])
        result = assess_claim(validate_claim_schema(capability), tmp)
        check(
            "unimplemented-capability-is-typed",
            any(item["class"] == "MissingCapability" for item in result["residual"]),
            render_json(result["residual"]),
        )

    if failures:
        print(f"claim_assessment self-test FAILED: {failures} case(s)")
        return EXIT_NOT_ESTABLISHED
    print("claim_assessment self-test ok: 4 cases")
    return 0


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description=(
            "Assess a typed research claim against validated evidence bytes and "
            "report the typed evidence residual."
        )
    )
    parser.add_argument("--claim", metavar="FILE", help="the claim JSON to assess")
    parser.add_argument("--json", action="store_true", help="emit the assessment as JSON")
    parser.add_argument(
        "--repo",
        default=None,
        metavar="DIR",
        help="repository root for relative role paths (default: this tool's repository)",
    )
    parser.add_argument("--self-test", action="store_true", help="run the built-in controls")
    return parser


def main(argv: list[str]) -> int:
    parser = build_parser()
    try:
        args = parser.parse_args(argv[1:])
    except SystemExit as exc:
        return int(exc.code) if isinstance(exc.code, int) else EXIT_USAGE

    if args.self_test:
        return self_test()

    if not args.claim:
        parser.print_usage(sys.stderr)
        print("claim_assessment: --claim is required", file=sys.stderr)
        return EXIT_USAGE

    repo_root = os.path.abspath(args.repo) if args.repo else os.path.dirname(TOOLS_DIR)
    if not os.path.isdir(repo_root):
        print(f"claim_assessment: not a directory: {repo_root}", file=sys.stderr)
        return EXIT_USAGE

    try:
        claim = validate_claim_schema(load_claim(args.claim))
        assessment = assess_claim(claim, repo_root)
    except ClaimError as exc:
        print(f"claim_assessment: {exc}", file=sys.stderr)
        return EXIT_USAGE

    if args.json:
        print(render_json(assessment))
    else:
        print(render_human(assessment))
    return EXIT_ESTABLISHED if assessment["status"] == "ESTABLISHED" else EXIT_NOT_ESTABLISHED


if __name__ == "__main__":
    sys.exit(main(sys.argv))
