#!/usr/bin/env python3
"""tools/tekmerion_api.py — a scoped, model-agnostic reference API.

This is a **development/reference interface** over existing assurance tools:

* ``tools/claim_assessment.py`` — typed claims and evidence residuals;
* ``tools/evidence_dimensions.py`` — the withholding validator;
* ``dev/failure_store/store.py`` — content-addressed failure evidence;
* ``research/axis-a/supersessions.json`` + ``tools/supersession.py`` —
  machine-readable evidence supersession (a status record, not new evidence);
* ``research/axis-a/coverage-summary.json`` — the read-only coverage census.

It is **not** a production server, not a network service, and not a new
authority.  Every operation is read-only and idempotent.  A response can carry a
*residual* and a *suggestion*, but a suggestion is labelled ``suggestion`` and
is never ``admitted`` or ``checked``.

Operations
----------
    capabilities
    evidence.status --task TASK
    claim.assess --claim FILE
    failure.list
    failure.show --id ID
    failure.graph
    failure.negative
    withholding.status
    coverage.summary

Every response is one canonical JSON document with the envelope::

    {
      "schema": "tekmerion.api-response/1",
      "api_version": "1.1.0",
      "operation": "...",
      "ok": true,
      "status": "ok" | "not-established" | "refused" | "error",
      "result": {...} | null,
      "error": null | {"code", "message", "detail", "retryable"},
      "trust_boundary": {...}
    }

Canonical JSON means sorted keys, no insignificant whitespace and UTF-8
(``ensure_ascii=False``).  ``--json`` is accepted and is a no-op because the
output is always JSON; ``--pretty`` only changes the whitespace.

Exit status (stable)
--------------------
    0   success (claim ESTABLISHED, or a read returned its data)
    1   claim assessment completed, result is not ESTABLISHED
    2   invalid-input (malformed request, malformed JSON, ambiguous id)
    3   not-found (missing claim file, event id, or store)
    4   unknown-operation
    5   refused (path traversal, absolute path, validator refusal)
    70  internal (an unexpected defect; never a traceback)

Path rules
----------
Claim inputs are repository-relative.  Absolute paths and any ``..`` component
are refused before the filesystem is touched, and the resolved path must stay
inside the repository root.

Usage
-----
    python3 tools/tekmerion_api.py capabilities --json
    python3 tools/tekmerion_api.py evidence.status --task x86.bignum_madd.BIGNUM_MADD_CORRECT
    python3 tools/tekmerion_api.py claim.assess --claim research/assessments/claims/variant-a-generalises.claim.json
    python3 tools/tekmerion_api.py failure.list
    python3 tools/tekmerion_api.py failure.show --id 317fe20b63c4
    python3 tools/tekmerion_api.py failure.graph
    python3 tools/tekmerion_api.py failure.negative
    python3 tools/tekmerion_api.py withholding.status
    python3 tools/tekmerion_api.py coverage.summary

The tool uses only the Python 3 standard library.  No network, no cargo, no
HOL.  It invokes the shipped authority tools as subprocesses and imports the
shipped failure store without copying its addressing logic.
"""

from __future__ import annotations

import csv
import hashlib
import importlib.util
import json
import re
import subprocess
import sys
from pathlib import Path
from typing import Any

API_VERSION = "1.1.0"
RESPONSE_SCHEMA = "tekmerion.api-response/1"

TOOLS_DIR = Path(__file__).resolve().parent
DEFAULT_REPO = TOOLS_DIR.parent
CLAIM_TOOL = TOOLS_DIR / "claim_assessment.py"
EVIDENCE_TOOL = TOOLS_DIR / "evidence_dimensions.py"
FAILURE_STORE = Path("dev") / "failure_store" / "store.py"
SUPERSESSION_TOOL = TOOLS_DIR / "supersession.py"

EXIT_OK = 0
EXIT_NOT_ESTABLISHED = 1
EXIT_INVALID = 2
EXIT_NOT_FOUND = 3
EXIT_UNKNOWN_OPERATION = 4
EXIT_REFUSED = 5
EXIT_INTERNAL = 70

ERROR_EXIT = {
    "invalid-input": EXIT_INVALID,
    "not-found": EXIT_NOT_FOUND,
    "unknown-operation": EXIT_UNKNOWN_OPERATION,
    "refused": EXIT_REFUSED,
    "internal": EXIT_INTERNAL,
}

CLAIM_STATUSES = ("ESTABLISHED", "UNRESOLVED", "REFUTED", "STALE")

TASK_PATTERN = re.compile(r"^[A-Za-z0-9_-]+(?:\.[A-Za-z0-9_-]+)+$")

TRUST_BOUNDARY = {
    "kind": "reference-cli",
    "production_service": False,
    "network": False,
    "mutates_repository": False,
    "authority": "existing-tools-only",
    "suggestions_are_evidence": False,
    "promotion": "none",
    "note": (
        "Read-only reference interface. It reuses tools/claim_assessment.py, "
        "tools/evidence_dimensions.py and dev/failure_store/store.py. A "
        "suggestion returned by this API is never admitted or checked evidence."
    ),
}

OPERATIONS = {
    "capabilities": {
        "arguments": [],
        "summary": "List operations, schemas, error classes and exit codes.",
    },
    "claim.assess": {
        "arguments": ["--claim FILE"],
        "summary": "Assess one typed claim and return its residual and suggestions.",
    },
    "coverage.summary": {
        "arguments": [],
        "summary": "Return the read-only Axis A coverage summary and consistency checks.",
    },
    "evidence.status": {
        "arguments": ["--task TASK"],
        "summary": (
            "Aggregate coverage, claims, bundle presence, failures and machine-readable "
            "supersessions for one task."
        ),
    },
    "failure.graph": {
        "arguments": [],
        "summary": "Return the sorted failure link graph.",
    },
    "failure.list": {
        "arguments": [],
        "summary": "Return every failure event in deterministic id order.",
    },
    "failure.negative": {
        "arguments": [],
        "summary": "Return negative knowledge with its exclusion authority.",
    },
    "failure.show": {
        "arguments": ["--id ID"],
        "summary": "Return one failure event with diagnoses, links and negative knowledge.",
    },
    "withholding.status": {
        "arguments": [],
        "summary": "Return the withholding protocol status and validator output.",
    },
}

# ---------------------------------------------------------------------------
# Versioned schemas (canonical copies live in schemas/*.json)
# ---------------------------------------------------------------------------

_JSON_SCHEMA = "https://json-schema.org/draft/2020-12/schema"

SCHEMAS: dict[str, dict] = {
    "api-response": {
        "$schema": _JSON_SCHEMA,
        "$id": RESPONSE_SCHEMA,
        "title": "Tekmerion reference API response envelope",
        "type": "object",
        "required": [
            "schema",
            "api_version",
            "operation",
            "ok",
            "status",
            "result",
            "error",
        ],
        "properties": {
            "schema": {"const": RESPONSE_SCHEMA},
            "api_version": {"const": API_VERSION},
            "operation": {"type": "string", "minLength": 1},
            "ok": {"type": "boolean"},
            "status": {
                "type": "string",
                "enum": ["ok", "not-established", "refused", "error"],
            },
            "result": {"type": ["object", "array", "null"]},
            "error": {
                "type": ["object", "null"],
                "required": ["code", "message"],
                "properties": {
                    "code": {
                        "type": "string",
                        "enum": [
                            "unknown-operation",
                            "invalid-input",
                            "not-found",
                            "refused",
                            "internal",
                        ],
                    },
                    "message": {"type": "string", "minLength": 1},
                    "detail": {},
                    "retryable": {"type": "boolean"},
                },
                "additionalProperties": False,
            },
            "trust_boundary": {"type": "object"},
        },
        "additionalProperties": False,
    },
    "request": {
        "$schema": _JSON_SCHEMA,
        "$id": "tekmerion.api-request/1",
        "title": "Tekmerion reference API logical request",
        "type": "object",
        "required": ["operation"],
        "properties": {
            "api_version": {"const": API_VERSION},
            "operation": {"type": "string", "minLength": 1},
            "arguments": {"type": "object"},
            "repo": {"type": "string"},
        },
        "additionalProperties": False,
    },
    "capabilities-result": {
        "$schema": _JSON_SCHEMA,
        "$id": "tekmerion.capabilities/1",
        "title": "Capability discovery result",
        "type": "object",
        "required": [
            "api_version",
            "operations",
            "error_codes",
            "exit_codes",
            "authority",
            "schemas",
            "trust_boundary",
        ],
        "properties": {
            "api_version": {"type": "string"},
            "operations": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["name", "arguments", "summary"],
                },
            },
            "error_codes": {"type": "array", "items": {"type": "string"}},
            "exit_codes": {"type": "object"},
            "authority": {"type": "object"},
            "schemas": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["id", "path", "present", "matches_canonical"],
                },
            },
            "trust_boundary": {"type": "object"},
        },
        "additionalProperties": False,
    },
    "claim-assessment-result": {
        "$schema": _JSON_SCHEMA,
        "$id": "tekmerion.api-claim-assessment/1",
        "title": "Claim assessment result",
        "type": "object",
        "required": [
            "claim",
            "status",
            "assessment",
            "validated_roles",
            "residual",
            "suggestions",
            "promotion",
        ],
        "properties": {
            "claim": {
                "type": "object",
                "required": ["id", "path", "sha256", "transition"],
            },
            "status": {"type": "string", "enum": list(CLAIM_STATUSES)},
            "assessment": {
                "type": "object",
                "required": [
                    "schema",
                    "id",
                    "status",
                    "statement_is_authority",
                    "validated_roles",
                    "residual",
                ],
            },
            "validated_roles": {"type": "array", "items": {"type": "string"}},
            "residual": {"type": "array"},
            "suggestions": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": [
                        "label",
                        "kind",
                        "action",
                        "is_evidence",
                        "admitted",
                        "checked",
                    ],
                },
            },
            "promotion": {
                "type": "object",
                "required": [
                    "suggestions_total",
                    "suggestions_admitted",
                    "suggestions_checked",
                    "evidence_from_suggestions",
                ],
            },
        },
        "additionalProperties": False,
    },
    "evidence-status-result": {
        "$schema": _JSON_SCHEMA,
        "$id": "tekmerion.api-evidence-status/1",
        "title": "Aggregated evidence status for one task",
        "type": "object",
        "required": [
            "task",
            "status",
            "coverage",
            "claims",
            "evidence_bundle",
            "failures",
            "notes",
        ],
        "properties": {
            "task": {"type": "string"},
            "status": {
                "type": "string",
                "enum": ["established", "mixed", "unresolved", "uncovered"],
            },
            "coverage": {"type": ["object", "null"]},
            "claims": {"type": "array"},
            "claim_errors": {"type": "array"},
            "established_claims": {"type": "array", "items": {"type": "string"}},
            "unresolved_claims": {"type": "array", "items": {"type": "string"}},
            "evidence_bundle": {"type": ["object", "null"]},
            "failures": {"type": "array"},
            "supersessions": {"type": "array"},
            "superseded": {"type": "array"},
            "current_effective": {"type": "array"},
            "notes": {"type": "array", "items": {"type": "string"}},
        },
        "additionalProperties": False,
    },
    "failure-result": {
        "$schema": _JSON_SCHEMA,
        "$id": "tekmerion.api-failure/1",
        "title": "Failure-store view result",
        "type": "object",
        "required": ["view", "counts"],
        "properties": {
            "view": {
                "type": "string",
                "enum": ["list", "show", "graph", "negative"],
            },
            "counts": {"type": "object"},
            "id": {"type": "string"},
            "events": {"type": "array"},
            "event": {"type": "object"},
            "diagnoses": {"type": "array"},
            "links": {"type": "array"},
            "edges": {"type": "array"},
            "negative_knowledge": {"type": "array"},
            "next_actions": {"type": "array"},
        },
        "additionalProperties": False,
    },
    "withholding-status-result": {
        "$schema": _JSON_SCHEMA,
        "$id": "tekmerion.api-withholding-status/1",
        "title": "Withholding protocol status",
        "type": "object",
        "required": [
            "protocol_path",
            "sha256",
            "protocol",
            "version",
            "declared_status",
            "record_count",
            "accepted",
            "validator",
            "interpretation",
        ],
        "properties": {
            "protocol_path": {"type": "string"},
            "sha256": {"type": "string"},
            "protocol": {"type": "string"},
            "version": {"type": "integer"},
            "declared_status": {"type": "string"},
            "record_count": {"type": "integer"},
            "accepted": {"type": ["integer", "null"]},
            "validator": {
                "type": "object",
                "required": ["command", "exit", "ok", "output"],
            },
            "interpretation": {"type": "string"},
        },
        "additionalProperties": False,
    },
    "coverage-summary-result": {
        "$schema": _JSON_SCHEMA,
        "$id": "tekmerion.api-coverage-summary/1",
        "title": "Axis A coverage summary",
        "type": "object",
        "required": ["path", "sha256", "summary", "consistency", "status"],
        "properties": {
            "path": {"type": "string"},
            "sha256": {"type": "string"},
            "summary": {"type": "object"},
            "consistency": {"type": "object"},
            "status": {
                "type": "string",
                "enum": ["consistent", "inconsistent"],
            },
        },
        "additionalProperties": False,
    },
}

SCHEMA_PATHS = {
    "api-response": "schemas/tekmerion.api-response.v1.json",
    "request": "schemas/tekmerion.api-request.v1.json",
    "capabilities-result": "schemas/tekmerion.capabilities-result.v1.json",
    "claim-assessment-result": "schemas/tekmerion.claim-assessment-result.v1.json",
    "evidence-status-result": "schemas/tekmerion.evidence-status-result.v1.json",
    "failure-result": "schemas/tekmerion.failure-result.v1.json",
    "withholding-status-result": "schemas/tekmerion.withholding-status-result.v1.json",
    "coverage-summary-result": "schemas/tekmerion.coverage-summary-result.v1.json",
}


# ---------------------------------------------------------------------------
# Errors and canonical JSON
# ---------------------------------------------------------------------------


class ApiError(Exception):
    """A machine-readable request or repository error."""

    def __init__(
        self,
        code: str,
        message: str,
        detail: Any = None,
        result: Any = None,
        status: str = "error",
    ) -> None:
        if code not in ERROR_EXIT:
            code = "internal"
        super().__init__(message)
        self.code = code
        self.message = message
        self.detail = detail
        self.result = result
        self.status = status

    @property
    def exit_code(self) -> int:
        return ERROR_EXIT[self.code]


def canonical_json(value: Any) -> str:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False)


def pretty_json(value: Any) -> str:
    return json.dumps(value, sort_keys=True, indent=2, ensure_ascii=False)


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_path(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


# ---------------------------------------------------------------------------
# Minimal JSON-schema validator (no dependency)
# ---------------------------------------------------------------------------


def _type_ok(value: Any, expected: Any) -> bool:
    if isinstance(expected, list):
        return any(_type_ok(value, item) for item in expected)
    if expected == "object":
        return isinstance(value, dict)
    if expected == "array":
        return isinstance(value, list)
    if expected == "string":
        return isinstance(value, str)
    if expected == "boolean":
        return isinstance(value, bool)
    if expected == "integer":
        return isinstance(value, int) and not isinstance(value, bool)
    if expected == "number":
        return isinstance(value, (int, float)) and not isinstance(value, bool)
    if expected == "null":
        return value is None
    return True


def validate_instance(instance: Any, schema: Any, where: str = "$") -> list[str]:
    """Validate the subset of JSON Schema used by this tool.

    Supported keywords: ``type``, ``required``, ``properties``,
    ``additionalProperties`` (boolean), ``items``, ``enum``, ``const`` and
    ``minLength``.  The function returns a list of human-readable problems; an
    empty list means valid.
    """
    if schema is True:
        return []
    if schema is False:
        return [f"{where}: schema is false"]
    if not isinstance(schema, dict):
        return []

    problems: list[str] = []

    if "const" in schema and instance != schema["const"]:
        problems.append(f"{where}: expected const {schema['const']!r}")
    if "enum" in schema and instance not in schema["enum"]:
        problems.append(f"{where}: value {instance!r} is not in {schema['enum']!r}")

    expected = schema.get("type")
    if expected is not None and not _type_ok(instance, expected):
        problems.append(f"{where}: expected type {expected!r}, got {type(instance).__name__}")
        return problems

    if isinstance(instance, dict):
        for key in schema.get("required", []):
            if key not in instance:
                problems.append(f"{where}: missing required field {key!r}")
        properties = schema.get("properties", {})
        for key, value in instance.items():
            if key in properties:
                problems.extend(validate_instance(value, properties[key], f"{where}.{key}"))
            elif schema.get("additionalProperties") is False:
                problems.append(f"{where}: unexpected field {key!r}")

    if isinstance(instance, list) and "items" in schema:
        for index, value in enumerate(instance):
            problems.extend(validate_instance(value, schema["items"], f"{where}[{index}]"))

    if (
        isinstance(instance, str)
        and "minLength" in schema
        and len(instance) < int(schema["minLength"])
    ):
        problems.append(f"{where}: string is shorter than {schema['minLength']}")

    return problems


# ---------------------------------------------------------------------------
# Path safety
# ---------------------------------------------------------------------------


def resolve_repo(raw: Path | str | None) -> Path:
    path = DEFAULT_REPO if raw is None else Path(raw)
    try:
        resolved = path.expanduser().resolve()
    except OSError as exc:
        raise ApiError("invalid-input", f"cannot resolve the repository root: {exc}") from exc
    if not resolved.is_dir():
        raise ApiError(
            "invalid-input",
            "--repo is not a directory",
            {"repo": str(path)},
        )
    return resolved


def safe_repo_path(raw: Any, repo: Path, what: str) -> Path:
    """Resolve a repository-relative input, refusing absolute and ``..`` paths."""
    if not isinstance(raw, str) or not raw.strip():
        raise ApiError("invalid-input", f"{what} path is required")
    if "\x00" in raw:
        raise ApiError("invalid-input", f"{what} path contains a NUL byte")
    candidate = Path(raw)
    if candidate.is_absolute():
        raise ApiError(
            "refused",
            f"{what} path must be repository-relative",
            {"path": raw, "reason": "absolute-path"},
        )
    if any(part == ".." for part in candidate.parts):
        raise ApiError(
            "refused",
            f"{what} path must not contain '..'",
            {"path": raw, "reason": "parent-traversal"},
        )
    try:
        resolved = (repo / candidate).resolve()
        resolved.relative_to(repo.resolve())
    except (OSError, ValueError) as exc:
        raise ApiError(
            "refused",
            f"{what} path escapes the repository root",
            {"path": raw, "reason": "outside-repository"},
        ) from exc
    return resolved


def validate_task(task: Any) -> str:
    if not isinstance(task, str) or not task.strip():
        raise ApiError("invalid-input", "--task must be a non-empty string")
    task = task.strip()
    if "/" in task or "\\" in task or ".." in task:
        raise ApiError(
            "refused",
            "--task must not contain path separators or '..'",
            {"task": task},
        )
    if not TASK_PATTERN.match(task):
        raise ApiError(
            "invalid-input",
            "--task must look like 'arch.op.THEOREM'",
            {"task": task},
        )
    return task


def relative_to(repo: Path, path: Path) -> str:
    try:
        return str(path.relative_to(repo))
    except ValueError:
        return str(path)


# ---------------------------------------------------------------------------
# Reused authority tools
# ---------------------------------------------------------------------------


def run_tool(argv: list[str], repo: Path) -> subprocess.CompletedProcess:
    try:
        return subprocess.run(
            argv,
            cwd=str(repo),
            capture_output=True,
            text=True,
            timeout=600,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        raise ApiError("internal", "failed to run an authority tool", str(exc)) from exc


def assess_claim_file(repo: Path, claim_path: Path) -> tuple[int, dict, str]:
    """Run the shipped claim assessor and parse its JSON output."""
    if not CLAIM_TOOL.is_file():
        raise ApiError(
            "internal",
            "claim assessment authority is unavailable",
            {"path": str(CLAIM_TOOL)},
        )
    proc = run_tool(
        [
            sys.executable,
            str(CLAIM_TOOL),
            "--claim",
            str(claim_path),
            "--repo",
            str(repo),
            "--json",
        ],
        repo,
    )
    combined = (proc.stdout or "") + (proc.stderr or "")
    if "Traceback (most recent call last)" in combined:
        raise ApiError(
            "internal",
            "the claim assessment authority raised an exception",
        )
    if proc.returncode not in (0, 1):
        message = (proc.stderr or proc.stdout or "").strip()
        raise ApiError(
            "invalid-input",
            "the claim file was rejected",
            {"reason": message or f"claim_assessment exit {proc.returncode}"},
        )
    try:
        assessment = json.loads(proc.stdout)
    except json.JSONDecodeError as exc:
        raise ApiError(
            "internal",
            "the claim assessment authority returned non-JSON output",
            str(exc),
        ) from exc
    if not isinstance(assessment, dict) or assessment.get("status") not in CLAIM_STATUSES:
        raise ApiError(
            "internal",
            "the claim assessment result is missing its typed status",
        )
    if assessment.get("statement_is_authority") is not False:
        raise ApiError(
            "internal",
            "the claim assessment did not mark prose as non-authority",
        )
    return proc.returncode, assessment, combined


def load_failure_store(repo: Path):
    path = repo / FAILURE_STORE
    if not path.is_file():
        raise ApiError(
            "not-found",
            "failure store module is absent",
            {"path": relative_to(repo, path)},
        )
    name = "tekmerion_failure_store_api"
    spec = importlib.util.spec_from_file_location(name, path)
    if spec is None or spec.loader is None:
        raise ApiError("internal", "cannot load the failure store module")
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    try:
        spec.loader.exec_module(module)
    except Exception as exc:  # never leak a traceback to the caller
        raise ApiError(
            "internal",
            "the failure store module failed to load",
            f"{type(exc).__name__}: {exc}",
        ) from exc

    root = repo / "research" / "failures"
    if not root.is_dir():
        raise ApiError(
            "not-found",
            "failure store directory is absent",
            {"path": relative_to(repo, root)},
        )
    return module, module.FailureStore(root, repo_root=repo)


def store_read(module, store, kind: str) -> dict[str, dict]:
    try:
        return store.records(kind)
    except module.StoreError as exc:
        raise ApiError(
            "internal",
            "the failure store does not validate",
            str(exc),
        ) from exc


# ---------------------------------------------------------------------------
# Machine-readable supersession (read-only status)
# ---------------------------------------------------------------------------


def load_supersession_status(repo: Path, task: str) -> dict | None:
    """Return the validated supersession status for one task, or ``None``.

    ``None`` means no supersession registry is present.  A registry that is
    present but does not validate is an internal defect: the API fails closed
    rather than silently reporting a superseded record as current.
    """
    registry_path = repo / "research" / "axis-a" / "supersessions.json"
    if not registry_path.is_file():
        return None
    if not SUPERSESSION_TOOL.is_file():
        raise ApiError(
            "internal",
            "tools/supersession.py is absent but a registry is present",
        )
    name = "tekmerion_supersession_api"
    spec = importlib.util.spec_from_file_location(name, SUPERSESSION_TOOL)
    if spec is None or spec.loader is None:
        raise ApiError("internal", "cannot load the supersession tool")
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    try:
        spec.loader.exec_module(module)
    except Exception as exc:  # never leak a traceback
        raise ApiError(
            "internal",
            "the supersession tool failed to load",
            f"{type(exc).__name__}: {exc}",
        ) from exc
    try:
        registry = module.load_registry(repo)
    except module.RegistryError as exc:
        raise ApiError(
            "internal",
            "the supersession registry cannot be read",
            str(exc),
        ) from exc
    problems = module.validate_registry(registry, repo)
    if problems:
        raise ApiError(
            "internal",
            "the supersession registry does not validate",
            problems,
        )
    return module.status_for_task(registry, repo, task)


# ---------------------------------------------------------------------------
# Suggestions (never evidence)
# ---------------------------------------------------------------------------


def suggestion(
    kind: str,
    action: str,
    basis: str,
    role: str = "",
    capability: str = "",
) -> dict:
    """Build one explicitly non-evidential suggestion."""
    return {
        "label": "suggestion",
        "status": "suggestion",
        "kind": kind,
        "role": role,
        "capability": capability,
        "action": action,
        "basis": basis,
        "is_evidence": False,
        "admitted": False,
        "checked": False,
    }


def suggestions_from_residual(residual: list[dict]) -> list[dict]:
    suggestions: list[dict] = []
    for index, item in enumerate(residual):
        if not isinstance(item, dict):
            continue
        cls = str(item.get("class") or "")
        role = str(item.get("role") or "")
        kind = str(item.get("kind") or "")
        basis = f"residual[{index}]:{cls}"
        if cls == "MissingEvidence":
            action = (
                f"obtain and bind a validated {kind or 'required'} record for role "
                f"{role or '<unnamed>'}; the role is not evidence until it validates"
            )
            suggestions.append(
                suggestion("obtain-evidence", action, basis, role=role)
            )
        elif cls == "MissingMechanism":
            transition = str(item.get("transition") or "")
            action = (
                f"a validated record must support transition {transition!r}; prose "
                "and a declared chain are not authority"
            )
            suggestions.append(
                suggestion("supply-mechanism", action, basis)
            )
        elif cls == "MissingCapability":
            capability = str(item.get("capability") or "")
            action = (
                f"declare and implement capability {capability!r}, or remove the "
                "role; an unimplemented capability cannot establish anything"
            )
            suggestions.append(
                suggestion(
                    "implement-capability",
                    action,
                    basis,
                    role=role,
                    capability=capability,
                )
            )
    return suggestions


def promotion_record(suggestions: list[dict]) -> dict:
    return {
        "suggestions_total": len(suggestions),
        "suggestions_admitted": sum(1 for item in suggestions if item.get("admitted") is True),
        "suggestions_checked": sum(1 for item in suggestions if item.get("checked") is True),
        "evidence_from_suggestions": False,
    }


# ---------------------------------------------------------------------------
# Operations
# ---------------------------------------------------------------------------


def op_capabilities(repo: Path) -> dict:
    operations = [
        {
            "name": name,
            "arguments": list(meta["arguments"]),
            "summary": meta["summary"],
            "mutating": False,
            "idempotent": True,
        }
        for name, meta in sorted(OPERATIONS.items())
    ]

    schema_rows = []
    for key, schema in sorted(SCHEMAS.items()):
        relative = SCHEMA_PATHS[key]
        path = repo / relative
        present = path.is_file()
        matches = False
        digest = None
        if present:
            try:
                digest = sha256_path(path)
                matches = json.loads(path.read_text(encoding="utf-8")) == schema
            except (OSError, json.JSONDecodeError):
                matches = False
        schema_rows.append(
            {
                "id": str(schema.get("$id") or key),
                "key": key,
                "path": relative,
                "present": present,
                "sha256": digest,
                "matches_canonical": matches,
            }
        )

    return {
        "api_version": API_VERSION,
        "operations": operations,
        "error_codes": sorted(ERROR_EXIT),
        "exit_codes": {
            "0": "success",
            "1": "claim not established",
            "2": "invalid-input",
            "3": "not-found",
            "4": "unknown-operation",
            "5": "refused",
            "70": "internal",
        },
        "authority": {
            "claim_assessment": "tools/claim_assessment.py (subprocess, --json)",
            "withholding": "tools/evidence_dimensions.py --check-withholding",
            "failure_store": "dev/failure_store/store.py (imported, read-only)",
            "coverage": "research/axis-a/coverage-summary.json (read-only)",
            "reuse": "these authorities are reused, not duplicated",
        },
        "schemas": schema_rows,
        "trust_boundary": dict(TRUST_BOUNDARY),
    }


def op_claim_assess(repo: Path, claim: str) -> dict:
    claim_path = safe_repo_path(claim, repo, "--claim")
    if not claim_path.exists():
        raise ApiError(
            "not-found",
            "claim file not found",
            {"path": relative_to(repo, claim_path)},
        )
    if not claim_path.is_file():
        raise ApiError(
            "invalid-input",
            "--claim must name a regular file",
            {"path": relative_to(repo, claim_path)},
        )
    try:
        raw = json.loads(claim_path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise ApiError(
            "invalid-input",
            "claim file is not readable JSON",
            {"path": relative_to(repo, claim_path), "reason": str(exc)},
        ) from exc
    if not isinstance(raw, dict):
        raise ApiError(
            "invalid-input",
            "claim file must contain a JSON object",
            {"path": relative_to(repo, claim_path)},
        )

    _, assessment, _ = assess_claim_file(repo, claim_path)
    residual = assessment.get("residual")
    validated_roles = assessment.get("validated_roles")
    if not isinstance(residual, list) or not isinstance(validated_roles, list):
        raise ApiError(
            "internal",
            "the claim assessment result is missing its residual or validated roles",
        )

    suggestions = suggestions_from_residual(residual)
    target = raw.get("target") if isinstance(raw.get("target"), dict) else {}
    result = {
        "claim": {
            "id": str(raw.get("id") or assessment.get("id") or ""),
            "path": relative_to(repo, claim_path),
            "sha256": sha256_path(claim_path),
            "transition": str(raw.get("transition") or assessment.get("transition") or ""),
            "target": target,
        },
        "status": assessment["status"],
        "assessment": assessment,
        "validated_roles": validated_roles,
        "residual": residual,
        "suggestions": suggestions,
        "promotion": promotion_record(suggestions),
    }
    established = assessment["status"] == "ESTABLISHED"
    return {
        "result": result,
        "status": "ok" if established else "not-established",
        "ok": True,
        "schema_key": "claim-assessment-result",
        "exit_code": EXIT_OK if established else EXIT_NOT_ESTABLISHED,
        "error": None,
    }


def _read_coverage_row(repo: Path, task: str) -> tuple[dict | None, bool]:
    path = repo / "research" / "axis-a" / "coverage.csv"
    if not path.is_file():
        return None, False
    try:
        with path.open(newline="", encoding="utf-8") as handle:
            reader = csv.DictReader(handle)
            for row in reader:
                if row.get("task") == task:
                    return dict(row), True
    except (OSError, UnicodeDecodeError, csv.Error):
        return None, True
    return None, True


def _evidence_bundle(repo: Path, task: str) -> dict | None:
    parts = task.split(".")
    if len(parts) < 3:
        return None
    directory = repo / "research" / "evidence" / f"{parts[0]}.{parts[1]}"
    manifest = directory / "MANIFEST.json"
    if not manifest.is_file():
        return None
    record: dict[str, Any] = {
        "path": relative_to(repo, directory),
        "manifest_path": relative_to(repo, manifest),
        "present": True,
        "sha256": sha256_path(manifest),
        "verdict_status": None,
        "admitted": None,
    }
    try:
        body = json.loads(manifest.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError):
        record["verdict_status"] = None
        return record
    verdict = body.get("verdict") if isinstance(body, dict) else None
    if isinstance(verdict, dict):
        record["verdict_status"] = verdict.get("status")
        record["admitted"] = verdict.get("admitted")
    return record


def _claims_for_task(repo: Path, task: str) -> tuple[list[dict], list[dict]]:
    claims_dir = repo / "research" / "assessments" / "claims"
    rows: list[dict] = []
    errors: list[dict] = []
    if not claims_dir.is_dir():
        return rows, errors
    for path in sorted(claims_dir.glob("*.claim.json")):
        try:
            raw = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
            errors.append(
                {
                    "path": relative_to(repo, path),
                    "error": "unreadable-claim",
                    "detail": str(exc),
                }
            )
            continue
        if not isinstance(raw, dict):
            errors.append(
                {
                    "path": relative_to(repo, path),
                    "error": "claim-not-an-object",
                }
            )
            continue
        raw_target = raw.get("target")
        target = raw_target if isinstance(raw_target, dict) else {}
        if target.get("task") != task:
            continue
        try:
            _, assessment, _ = assess_claim_file(repo, path)
        except ApiError as exc:
            rows.append(
                {
                    "id": str(raw.get("id") or path.stem),
                    "path": relative_to(repo, path),
                    "status": "error",
                    "transition": str(raw.get("transition") or ""),
                    "validated_roles": [],
                    "residual_count": 0,
                    "error": {"code": exc.code, "message": exc.message},
                }
            )
            continue
        rows.append(
            {
                "id": str(raw.get("id") or assessment.get("id") or path.stem),
                "path": relative_to(repo, path),
                "status": assessment["status"],
                "transition": assessment.get("transition"),
                "validated_roles": assessment.get("validated_roles") or [],
                "residual_count": len(assessment.get("residual") or []),
                "mechanism_supported": bool(
                    (assessment.get("mechanism") or {}).get("supported")
                ),
            }
        )
    rows.sort(key=lambda item: (item["id"], item["path"]))
    errors.sort(key=lambda item: item["path"])
    return rows, errors


def _mentioning_events(
    module, store, task: str, superseded: list[dict] | None = None
) -> list[dict]:
    events = store_read(module, store, "event")
    superseded_index: dict[tuple[str, str], dict] = {}
    for record in superseded or []:
        key = (record.get("path"), record.get("sha256"))
        if key[0] and key[1]:
            superseded_index[key] = record

    rows: list[dict] = []
    for event_id in sorted(events):
        event = events[event_id]
        haystack = " ".join(
            str(event.get(key) or "") for key in ("attempt", "obligation", "context")
        )
        if task not in haystack:
            continue
        derived = module.classify(event["outcome"])

        matched_ids: set[str] = set()
        matched_paths: set[str] = set()
        matched_reasons: set[str] = set()
        for source in event.get("provenance") or []:
            record = superseded_index.get(
                (source.get("path"), source.get("sha256"))
            )
            if record is None:
                continue
            matched_ids.update(record.get("supersession_ids") or [])
            matched_paths.add(record["path"])
            matched_reasons.update(record.get("reasons") or [])

        row = {
            "id": event_id,
            "outcome_type": event["outcome"]["type"],
            "kind": derived["kind"],
            "epistemic_category": derived["category"],
            "logical_invalidity": derived["logical_invalidity"],
            "obligation": event["obligation"],
            "attempt": event["attempt"],
            "effective_status": "superseded" if matched_ids else "current",
            "superseded_by": sorted(matched_ids),
            "superseded_paths": sorted(matched_paths),
            "superseded_reasons": sorted(matched_reasons),
        }
        rows.append(row)
    return rows


def op_evidence_status(repo: Path, task: str) -> dict:
    task = validate_task(task)
    coverage, coverage_present = _read_coverage_row(repo, task)
    claims, claim_errors = _claims_for_task(repo, task)
    bundle = _evidence_bundle(repo, task)

    notes: list[str] = []
    supersession_status = load_supersession_status(repo, task)
    if supersession_status is None:
        supersessions: list[dict] = []
        superseded: list[dict] = []
        current_effective: list[dict] = []
        notes.append("no supersession registry is present")
    else:
        supersessions = supersession_status["supersessions"]
        superseded = supersession_status["superseded"]
        current_effective = supersession_status["current_effective"]
        for record in superseded:
            notes.append(
                f"{record['path']} is superseded and is not the current effective "
                f"record; it is superseded by "
                + ", ".join(item["path"] for item in record["superseded_by"])
            )

    try:
        module, store = load_failure_store(repo)
        failures = _mentioning_events(module, store, task, superseded)
    except ApiError as exc:
        if exc.code != "not-found":
            raise
        failures = []
        notes.append("the failure store is unavailable; no failure events were read")

    established = [row["id"] for row in claims if row.get("status") == "ESTABLISHED"]
    unresolved = [
        row["id"]
        for row in claims
        if row.get("status") in ("UNRESOLVED", "REFUTED", "STALE", "error")
    ]
    if not claims:
        status = "uncovered"
    elif len(established) == len(claims):
        status = "established"
    elif established:
        status = "mixed"
    else:
        status = "unresolved"

    if not coverage_present:
        notes.append("research/axis-a/coverage.csv is absent")
    elif coverage is None:
        notes.append("the task has no coverage row")
    if claim_errors:
        notes.append(f"{len(claim_errors)} claim file(s) could not be read")
    if not claims:
        notes.append("no claim in research/assessments/claims targets this task")
    if bundle is None:
        notes.append("no evidence bundle directory was found for this task")
    if status == "mixed":
        notes.append(
            "at least one claim is established and at least one is not; the "
            "aggregate status never hides the unresolved claim"
        )

    result = {
        "task": task,
        "status": status,
        "coverage": coverage,
        "claims": claims,
        "claim_errors": claim_errors,
        "established_claims": established,
        "unresolved_claims": unresolved,
        "evidence_bundle": bundle,
        "failures": failures,
        "supersessions": supersessions,
        "superseded": superseded,
        "current_effective": current_effective,
        "notes": notes,
    }
    return {
        "result": result,
        "status": "ok",
        "ok": True,
        "schema_key": "evidence-status-result",
        "exit_code": EXIT_OK,
        "error": None,
    }


def _failure_counts(module, events, links, diagnoses, negative) -> dict:
    established = sum(1 for link in links.values() if link.get("status") == "established")
    certified = sum(
        1
        for entry in negative.values()
        if entry.get("authority") == "certified_impossibility"
    )
    logical = 0
    for event in events.values():
        try:
            if module.classify(event["outcome"])["logical_invalidity"]:
                logical += 1
        except Exception:  # a malformed event is a store defect, not a query defect
            continue
    return {
        "events": len(events),
        "diagnoses": len(diagnoses),
        "links": len(links),
        "links_established": established,
        "links_hypothesis": len(links) - established,
        "negative_knowledge": len(negative),
        "certified_impossibilities": certified,
        "empirical_strategy_failures": len(negative) - certified,
        "logical_refutations": logical,
    }


def op_failure_list(repo: Path) -> dict:
    module, store = load_failure_store(repo)
    events = store_read(module, store, "event")
    diagnoses = store_read(module, store, "diagnosis")
    links = store_read(module, store, "link")
    negative = store_read(module, store, "negative")
    rows = []
    for event_id in sorted(events):
        event = events[event_id]
        derived = module.classify(event["outcome"])
        rows.append(
            {
                "id": event_id,
                "outcome_type": event["outcome"]["type"],
                "kind": derived["kind"],
                "epistemic_category": derived["category"],
                "logical_invalidity": derived["logical_invalidity"],
                "retention_tier": event["retention"]["tier"],
                "attempt": event["attempt"],
                "obligation": event["obligation"],
                "effective_status": event.get("effective_status", "current"),
                "superseded_by": event.get("superseded_by") or [],
            }
        )
    return {
        "result": {
            "view": "list",
            "events": rows,
            "counts": _failure_counts(module, events, links, diagnoses, negative),
        },
        "status": "ok",
        "ok": True,
        "schema_key": "failure-result",
        "exit_code": EXIT_OK,
        "error": None,
    }


def _resolve_event(events: dict[str, dict], prefix: str) -> str:
    if not prefix or not prefix.strip():
        raise ApiError("invalid-input", "--id must be a non-empty event id or prefix")
    prefix = prefix.strip()
    if prefix in events:
        return prefix
    matches = sorted(event_id for event_id in events if event_id.startswith(prefix))
    if not matches:
        raise ApiError(
            "not-found",
            "no failure event matches the id or prefix",
            {"id": prefix},
        )
    if len(matches) > 1:
        raise ApiError(
            "invalid-input",
            "the id prefix is ambiguous",
            {"id": prefix, "matches": matches},
        )
    return matches[0]


def _failure_next_actions(event: dict, links: list[dict]) -> list[dict]:
    actions: list[dict] = []
    raw_outcome = event.get("outcome")
    outcome = raw_outcome if isinstance(raw_outcome, dict) else {}
    raw_epistemic = event.get("epistemic")
    epistemic = raw_epistemic if isinstance(raw_epistemic, dict) else {}
    if outcome.get("type") == "backend_exception":
        actions.append(
            suggestion(
                "rerun-sealed-close",
                "a sealed kernel verdict is absent; a future sealed close is a "
                "suggestion, not evidence established by this observation",
                "event.outcome.type=backend_exception",
            )
        )
    if epistemic.get("logical_invalidity") is False:
        actions.append(
            suggestion(
                "do-not-refute",
                "do not treat this observation as a refutation or exclude its domain; "
                "logical_invalidity is false",
                "event.epistemic.logical_invalidity=false",
            )
        )
    for link in links:
        if link.get("kind") == "resolved_by" and link.get("status") == "hypothesis":
            actions.append(
                suggestion(
                    "treat-resolution-as-hypothesis",
                    "the resolved_by link is a hypothesis; the resolution is not "
                    "independently established",
                    f"link:{link.get('id')}",
                )
            )
    raw_replay = event.get("replay")
    replay = raw_replay if isinstance(raw_replay, dict) else {}
    if replay.get("status") == "command-recorded-not-run":
        actions.append(
            suggestion(
                "replay-is-recorded-not-run",
                "the replay command is recorded but was not run for this item; "
                "re-running it is a suggestion and produces no evidence by itself",
                "event.replay.status=command-recorded-not-run",
            )
        )
    return actions


def op_failure_show(repo: Path, event_id: str) -> dict:
    module, store = load_failure_store(repo)
    events = store_read(module, store, "event")
    resolved = _resolve_event(events, event_id)
    event = events[resolved]
    diagnoses = [
        diagnosis
        for _, diagnosis in sorted(store_read(module, store, "diagnosis").items())
        if diagnosis.get("of") == resolved
    ]
    links = [
        link
        for _, link in sorted(store_read(module, store, "link").items())
        if resolved in (link.get("from"), link.get("to"))
    ]
    links.sort(key=lambda link: (link.get("from", ""), link.get("kind", ""), link.get("to", "")))
    negative = [
        entry
        for _, entry in sorted(store_read(module, store, "negative").items())
        if resolved in (entry.get("events") or [])
    ]
    next_actions = _failure_next_actions(event, links)
    return {
        "result": {
            "view": "show",
            "id": resolved,
            "event": event,
            "diagnoses": diagnoses,
            "links": links,
            "negative_knowledge": negative,
            "next_actions": next_actions,
            "counts": {
                "diagnoses": len(diagnoses),
                "links": len(links),
                "negative_knowledge": len(negative),
            },
        },
        "status": "ok",
        "ok": True,
        "schema_key": "failure-result",
        "exit_code": EXIT_OK,
        "error": None,
    }


def op_failure_graph(repo: Path) -> dict:
    module, store = load_failure_store(repo)
    links = store_read(module, store, "link")
    edges = []
    for link_id in sorted(
        links,
        key=lambda key: (
            links[key].get("from", ""),
            links[key].get("kind", ""),
            links[key].get("to", ""),
        ),
    ):
        link = links[link_id]
        edges.append(
            {
                "id": link_id,
                "from": link["from"],
                "to": link["to"],
                "kind": link["kind"],
                "status": link["status"],
                "meaning": module.EDGE_MEANING[link["kind"]],
                "evidence": link.get("evidence") or [],
            }
        )
    established = sum(1 for edge in edges if edge["status"] == "established")
    return {
        "result": {
            "view": "graph",
            "edges": edges,
            "counts": {
                "links": len(edges),
                "links_established": established,
                "links_hypothesis": len(edges) - established,
            },
        },
        "status": "ok",
        "ok": True,
        "schema_key": "failure-result",
        "exit_code": EXIT_OK,
        "error": None,
    }


def op_failure_negative(repo: Path) -> dict:
    module, store = load_failure_store(repo)
    entries = store_read(module, store, "negative")
    rows = []
    for entry_id in sorted(entries):
        entry = entries[entry_id]
        may_exclude, excluding = store.may_exclude(entry["domain"])
        rows.append(
            {
                "id": entry_id,
                "kind": entry["kind"],
                "authority": entry["authority"],
                "domain": entry["domain"],
                "statement": entry["statement"],
                "attempts": entry["attempts"],
                "scheduling_weight": entry["scheduling_weight"],
                "events": entry["events"],
                "may_exclude": may_exclude,
                "excluding_entry": excluding,
            }
        )
    certified = sum(1 for row in rows if row["authority"] == "certified_impossibility")
    return {
        "result": {
            "view": "negative",
            "negative_knowledge": rows,
            "counts": {
                "negative_knowledge": len(rows),
                "certified_impossibilities": certified,
                "empirical_strategy_failures": len(rows) - certified,
            },
        },
        "status": "ok",
        "ok": True,
        "schema_key": "failure-result",
        "exit_code": EXIT_OK,
        "error": None,
    }


def _parse_count(output: str, label: str) -> int | None:
    pattern = re.compile(rf"^\s*{re.escape(label)}\s+(\d+)\s*$")
    for line in output.splitlines():
        match = pattern.match(line)
        if match:
            return int(match.group(1))
    return None


def op_withholding_status(repo: Path) -> dict:
    relative = Path("research") / "protocols" / "withholding.json"
    path = repo / relative
    if not path.is_file():
        raise ApiError(
            "not-found",
            "withholding protocol is absent",
            {"path": str(relative)},
        )
    try:
        protocol = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise ApiError(
            "internal",
            "the withholding protocol is not readable JSON",
            {"path": str(relative), "reason": str(exc)},
        ) from exc
    if not isinstance(protocol, dict):
        raise ApiError("internal", "the withholding protocol is not a JSON object")

    records = protocol.get("records")
    record_count = len(records) if isinstance(records, dict) else 0

    if not EVIDENCE_TOOL.is_file():
        raise ApiError(
            "internal",
            "the withholding validator is unavailable",
            {"path": str(EVIDENCE_TOOL)},
        )
    proc = run_tool(
        [sys.executable, str(EVIDENCE_TOOL), "--check-withholding", str(path)],
        repo,
    )
    combined = (proc.stdout or "") + (proc.stderr or "")
    if "Traceback (most recent call last)" in combined:
        raise ApiError("internal", "the withholding validator raised an exception")
    accepted = _parse_count(proc.stdout or "", "accepted")
    validator = {
        "command": f"python3 tools/evidence_dimensions.py --check-withholding {relative}",
        "exit": proc.returncode,
        "ok": proc.returncode == 0,
        "output": (proc.stdout or "").splitlines(),
    }

    if not validator["ok"]:
        detail = {
            "protocol_path": str(relative),
            "sha256": sha256_path(path),
            "protocol": str(protocol.get("protocol") or ""),
            "version": protocol.get("version") if isinstance(protocol.get("version"), int) else 0,
            "declared_status": str(protocol.get("status") or ""),
            "record_count": record_count,
            "accepted": accepted,
            "validator": validator,
            "interpretation": "the validator refused the withholding protocol",
        }
        return {
            "result": detail,
            "status": "refused",
            "ok": False,
            "schema_key": "withholding-status-result",
            "exit_code": EXIT_REFUSED,
            "error": {
                "code": "refused",
                "message": "the withholding validator refused the protocol",
                "detail": validator["output"],
                "retryable": False,
            },
        }

    if record_count == 0:
        interpretation = (
            "the protocol is defined but has no runs; independent construction is "
            "unknown, not established"
        )
    elif accepted == record_count:
        interpretation = "every withholding record was accepted by the validator"
    else:
        interpretation = "one or more withholding records were not accepted"

    detail = {
        "protocol_path": str(relative),
        "sha256": sha256_path(path),
        "protocol": str(protocol.get("protocol") or ""),
        "version": protocol.get("version") if isinstance(protocol.get("version"), int) else 0,
        "declared_status": str(protocol.get("status") or ""),
        "record_count": record_count,
        "accepted": accepted,
        "validator": validator,
        "interpretation": interpretation,
    }
    return {
        "result": detail,
        "status": "ok",
        "ok": True,
        "schema_key": "withholding-status-result",
        "exit_code": EXIT_OK,
        "error": None,
    }


def op_coverage_summary(repo: Path) -> dict:
    relative = Path("research") / "axis-a" / "coverage-summary.json"
    path = repo / relative
    if not path.is_file():
        raise ApiError(
            "not-found",
            "coverage summary is absent",
            {"path": str(relative)},
        )
    try:
        summary = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise ApiError(
            "internal",
            "the coverage summary is not readable JSON",
            {"path": str(relative), "reason": str(exc)},
        ) from exc
    if not isinstance(summary, dict):
        raise ApiError("internal", "the coverage summary is not a JSON object")

    required = (
        "total",
        "arm",
        "x86",
        "official_accepted",
        "official_failure",
        "superseded",
        "unsupported",
        "by_arch",
    )
    missing = [key for key in required if key not in summary]
    if missing:
        raise ApiError(
            "internal",
            "the coverage summary is missing required fields",
            {"missing": missing},
        )
    by_arch = summary.get("by_arch")
    if not isinstance(by_arch, dict):
        raise ApiError("internal", "coverage summary by_arch is not an object")

    def arch_total(field: str) -> int:
        return sum(
            int(value.get(field, 0))
            for value in by_arch.values()
            if isinstance(value, dict)
        )

    total = int(summary["total"])
    consistency = {
        "total_is_sum_of_arch": total == int(summary["arm"]) + int(summary["x86"]),
        "accepted_is_sum_of_arch": int(summary["official_accepted"]) == arch_total("accepted"),
        "failures_are_sum_of_arch": int(summary["official_failure"]) == arch_total("official_failure"),
        "superseded_is_sum_of_arch": int(summary["superseded"]) == arch_total("superseded"),
        "unsupported_is_sum_of_arch": int(summary["unsupported"]) == arch_total("unsupported"),
        "statuses_partition_total": (
            int(summary["official_accepted"])
            + int(summary["official_failure"])
            + int(summary["superseded"])
            + int(summary["unsupported"])
            == total
        ),
    }
    consistent = all(consistency.values())
    result = {
        "path": str(relative),
        "sha256": sha256_path(path),
        "summary": summary,
        "consistency": consistency,
        "status": "consistent" if consistent else "inconsistent",
    }
    return {
        "result": result,
        "status": "ok",
        "ok": True,
        "schema_key": "coverage-summary-result",
        "exit_code": EXIT_OK,
        "error": None,
    }


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def parse_cli(argv: list[str]) -> tuple[str, dict[str, str], Path, bool]:
    repo_raw: str | None = None
    pretty = False
    values: dict[str, str] = {}
    operation: str | None = None

    index = 0
    while index < len(argv):
        token = argv[index]
        if token == "--repo":
            index += 1
            if index >= len(argv):
                raise ApiError("invalid-input", "--repo requires a directory")
            repo_raw = argv[index]
        elif token == "--pretty":
            pretty = True
        elif token == "--json":
            pass
        elif token in ("--task", "--claim", "--id"):
            key = token[2:]
            index += 1
            if index >= len(argv):
                raise ApiError("invalid-input", f"{token} requires a value")
            if key in values:
                raise ApiError("invalid-input", f"{token} was given more than once")
            values[key] = argv[index]
        elif token.startswith("--"):
            raise ApiError("invalid-input", f"unknown option {token!r}")
        else:
            if operation is None:
                operation = token
            elif operation == "failure.show" and "id" not in values:
                values["id"] = token
            else:
                raise ApiError(
                    "invalid-input",
                    f"unexpected argument {token!r}",
                )
        index += 1

    if operation is None:
        raise ApiError(
            "invalid-input",
            "an operation is required",
            {"known_operations": sorted(OPERATIONS)},
        )
    if operation not in OPERATIONS:
        raise ApiError(
            "unknown-operation",
            f"unknown operation {operation!r}",
            {"known_operations": sorted(OPERATIONS)},
        )

    required = {"evidence.status": "task", "claim.assess": "claim", "failure.show": "id"}
    if operation in required:
        key = required[operation]
        if key not in values:
            raise ApiError(
                "invalid-input",
                f"{operation} requires --{key}",
            )
        allowed = {key}
    else:
        allowed = set()
    unexpected = sorted(set(values) - allowed)
    if unexpected:
        raise ApiError(
            "invalid-input",
            f"{operation} does not accept {', '.join('--' + k for k in unexpected)}",
        )

    repo = resolve_repo(repo_raw)
    return operation, values, repo, pretty


def dispatch(operation: str, values: dict[str, str], repo: Path) -> dict:
    if operation == "capabilities":
        return {
            "result": op_capabilities(repo),
            "status": "ok",
            "ok": True,
            "schema_key": "capabilities-result",
            "exit_code": EXIT_OK,
            "error": None,
        }
    if operation == "claim.assess":
        return op_claim_assess(repo, values["claim"])
    if operation == "evidence.status":
        return op_evidence_status(repo, values["task"])
    if operation == "failure.list":
        return op_failure_list(repo)
    if operation == "failure.show":
        return op_failure_show(repo, values["id"])
    if operation == "failure.graph":
        return op_failure_graph(repo)
    if operation == "failure.negative":
        return op_failure_negative(repo)
    if operation == "withholding.status":
        return op_withholding_status(repo)
    if operation == "coverage.summary":
        return op_coverage_summary(repo)
    raise ApiError(
        "unknown-operation",
        f"unknown operation {operation!r}",
        {"known_operations": sorted(OPERATIONS)},
    )


def make_envelope(
    operation: str,
    ok: bool,
    status: str,
    result: Any,
    error: dict | None,
) -> dict:
    return {
        "schema": RESPONSE_SCHEMA,
        "api_version": API_VERSION,
        "operation": operation,
        "ok": ok,
        "status": status,
        "result": result,
        "error": error,
        "trust_boundary": dict(TRUST_BOUNDARY),
    }


def _error_object(exc: ApiError) -> dict:
    return {
        "code": exc.code,
        "message": exc.message,
        "detail": exc.detail,
        "retryable": False,
    }


def emit(body: dict, pretty: bool) -> None:
    text = pretty_json(body) if pretty else canonical_json(body)
    sys.stdout.write(text + "\n")
    sys.stdout.flush()


def _operation_hint(argv: list[str]) -> str:
    """Best-effort operation name for an error envelope.

    ``parse_cli`` can fail before it returns, so the error response must still
    name the operation the caller asked for when one is present.
    """
    takes_value = {"--repo", "--task", "--claim", "--id"}
    index = 0
    while index < len(argv):
        token = argv[index]
        if token in takes_value:
            index += 2
            continue
        if token.startswith("--"):
            index += 1
            continue
        return token
    return "unknown"


def main(argv: list[str] | None = None) -> int:
    argv = list(sys.argv[1:] if argv is None else argv)
    operation = _operation_hint(argv)
    pretty = "--pretty" in argv
    try:
        operation, values, repo, pretty = parse_cli(argv)
        outcome = dispatch(operation, values, repo)

        schema_key = outcome.pop("schema_key", None)
        result = outcome.get("result")
        problems: list[str] = []
        if schema_key is not None and result is not None:
            problems = validate_instance(result, SCHEMAS[schema_key])
        if problems:
            # A response that does not satisfy its own schema is an internal
            # defect.  Do not emit the malformed result.
            body = make_envelope(
                operation,
                False,
                "error",
                None,
                {
                    "code": "internal",
                    "message": "the response failed schema validation",
                    "detail": problems,
                    "retryable": False,
                },
            )
            emit(body, pretty)
            return EXIT_INTERNAL

        body = make_envelope(
            operation,
            bool(outcome.get("ok", True)),
            str(outcome.get("status", "ok")),
            result,
            outcome.get("error"),
        )
        envelope_problems = validate_instance(body, SCHEMAS["api-response"])
        if envelope_problems:
            body = make_envelope(
                operation,
                False,
                "error",
                None,
                {
                    "code": "internal",
                    "message": "the response envelope failed schema validation",
                    "detail": envelope_problems,
                    "retryable": False,
                },
            )
            emit(body, pretty)
            return EXIT_INTERNAL
        emit(body, pretty)
        return int(outcome.get("exit_code", EXIT_OK))
    except ApiError as exc:
        body = make_envelope(
            operation,
            False,
            exc.status,
            exc.result,
            _error_object(exc),
        )
        emit(body, pretty)
        return exc.exit_code
    except Exception as exc:  # never leak a traceback
        body = make_envelope(
            operation,
            False,
            "error",
            None,
            {
                "code": "internal",
                "message": "an internal error occurred",
                "detail": f"{type(exc).__name__}: {exc}",
                "retryable": False,
            },
        )
        emit(body, pretty)
        return EXIT_INTERNAL


if __name__ == "__main__":
    sys.exit(main())
