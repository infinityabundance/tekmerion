#!/usr/bin/env python3
"""Engine result prediction log and calibration report (T11.117.9).

Before a sealed or held-out run, record a timestamped prediction of the
expected result (close/accept or refusal/cap/exhaustion plus the expected
failing step or goal).  Later bind the observed outcome to committed evidence
bytes, then score the predictions honestly and report calibration over time.

This tool is stdlib-only, deterministic, canonical-JSON and offline.  It makes
no coverage, admission, reserve or soundness claim.

Log format (``research/axis-a/engine-predictions.json``)
--------------------------------------------------------
An append-only, hash-chained JSON document (schema
``tekmerion.engine-prediction-log.v1``).  Every record carries ``prev_sha256``
(the previous record's digest, or null for the first record) and
``record_sha256`` (SHA-256 of the canonical JSON of the record without
``record_sha256``).  Modifying or reordering an existing prediction, timestamp
or outcome breaks the chain and is refused by ``validate``.

Prediction records carry a unique ``prediction_id``, public-safe ``target`` and
``scope``, an ISO-8601 UTC timestamp with explicit timezone, ``mode``
(``prospective`` or ``retrospective``), structured ``expected_outcome``
(``accepted|refused|exhausted|false-with-counterexample|close|refuse|capped``),
the derived boolean ``expected_close``, optional expected failing step/goal,
an optional calibrated probability in [0, 1] that the predicted outcome class
is observed, rationale, author/model provenance and optional engine/image/
freeze identity pins.

Outcome records link a prior ``prediction_id`` to the actual outcome, actual
failing step/goal, an ISO-8601 UTC observation timestamp, and the repository-
relative evidence path with its SHA-256 digest and byte count.  Evidence is
re-read and re-hashed on every validation; missing, unreadable, escaping or
digest-mismatched evidence is refused.

Prospective predictions must be timestamped strictly before their outcome's
observation timestamp and must appear before the outcome in the log.
Retrospective/backfilled predictions must be labelled ``retrospective`` with a
non-empty ``backfill_source`` and are excluded from primary calibration.
Backfilling a prediction as prospective after the fact is refused by the
timestamp-ordering and log-order checks; edits after the fact break the hash
chain.

Calibration report
------------------
``report --write`` (or ``score --write``) writes
``research/axis-a/engine-prediction-calibration.{json,md}`` deterministically;
``--check`` recomputes and compares bytes.  Primary metrics cover only scored
prospective predictions; retrospective predictions are reported separately and
labelled excluded.  Binomial rates use ``tools/rate_stats.py`` Wilson score
intervals and explicitly handle n=0 as undefined (``no_trials``).  Brier score,
log loss and reliability bins are reported only when scored prospective
predictions carry probabilities; log loss clips probabilities to
``[1e-15, 1 - 1e-15]`` and records the epsilon.

Usage::

    python3 tools/engine_prediction.py predict --log research/axis-a/engine-predictions.json ...
    python3 tools/engine_prediction.py outcome --log research/axis-a/engine-predictions.json ...
    python3 tools/engine_prediction.py validate --log research/axis-a/engine-predictions.json
    python3 tools/engine_prediction.py report --log research/axis-a/engine-predictions.json --write
    python3 tools/engine_prediction.py report --log research/axis-a/engine-predictions.json --check

Exit status: 0 on success, 1 on refusal/validation or report mismatch, 2 on
usage or I/O setup error.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import re
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path
from typing import Any, Iterable

ROOT_DEFAULT = Path(__file__).resolve().parent.parent
TOOLS_DIR = Path(__file__).resolve().parent
if str(TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_DIR))

import rate_stats  # noqa: E402

SCHEMA = "tekmerion.engine-prediction-log.v1"
RECORD_SCHEMA = "tekmerion.engine-prediction-record.v1"
CALIBRATION_SCHEMA = "tekmerion.engine-prediction-calibration.v1"
TASK = "T11.117.9"

DEFAULT_LOG_REL = "research/axis-a/engine-predictions.json"
DEFAULT_JSON_REL = "research/axis-a/engine-prediction-calibration.json"
DEFAULT_MD_REL = "research/axis-a/engine-prediction-calibration.md"
SCHEMA_REL = "schemas/tekmerion.engine-prediction.v1.json"

MAX_BLOB_BYTES = 8 * 1024 * 1024
LOG_LOSS_EPSILON = 1e-15
RELIABILITY_BINS = 5

OUTCOME_CLASSES = (
    "accepted",
    "refused",
    "exhausted",
    "false-with-counterexample",
    "close",
    "refuse",
    "capped",
)

OUTCOME_ALIASES = {
    "accepted": "close",
    "close": "close",
    "refused": "refuse",
    "refuse": "refuse",
    "exhausted": "exhausted",
    "false-with-counterexample": "false-with-counterexample",
    "capped": "capped",
}

PREDICTION_ID_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$")
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
TIMESTAMP_RE = re.compile(
    r"^(?P<y>[0-9]{4})-(?P<m>[0-9]{2})-(?P<d>[0-9]{2})"
    r"T(?P<H>[0-9]{2}):(?P<M>[0-9]{2}):(?P<S>[0-9]{2})"
    r"(?:\.(?P<frac>[0-9]{1,6}))?(?P<tz>Z|\+00:00)$"
)
TZ_SUFFIX_RE = re.compile(r"(?:Z|[+-][0-9]{2}:[0-9]{2})$")

FORBIDDEN_PATH_FRAGMENTS = (
    ".bench/s2n-bignum/arm/proofs",
    ".bench/s2n-bignum/x86/proofs",
    ".bench/ml_files",
    ".bench/toplevel-thms",
)
FORBIDDEN_PATH_RE = re.compile(r"\.bench/s2n-bignum/[^/\s]+/proofs(?:/|$|\s)")
SECRET_RE = re.compile(
    r"(?i)(?<![A-Za-z0-9])(?:api[_-]?key|access[_-]?token|password|passwd|secret)"
    r"\s*[:=]\s*\S+"
)
PEM_RE = re.compile(r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----")

PREDICTION_FIELDS = (
    "kind",
    "prediction_id",
    "target",
    "scope",
    "created_utc",
    "mode",
    "backfill_source",
    "expected_outcome",
    "expected_close",
    "expected_failing_step",
    "expected_goal",
    "probability",
    "rationale",
    "author",
    "model",
    "identity",
    "prev_sha256",
    "record_sha256",
)
OUTCOME_FIELDS = (
    "kind",
    "prediction_id",
    "observed_utc",
    "actual_outcome",
    "actual_failing_step",
    "actual_goal",
    "evidence",
    "notes",
    "prev_sha256",
    "record_sha256",
)
EVIDENCE_FIELDS = ("path", "sha256", "bytes")
IDENTITY_FIELDS = ("commit", "engine", "image", "freeze")
ARTIFACT_PIN_FIELDS = ("path", "sha256")
LOG_FIELDS = ("schema", "task", "append_only", "record_count", "head_sha256", "records")


class PredictionError(Exception):
    """Raised when the prediction log or a command refuses fail-closed."""


# ---------------------------------------------------------------------------
# Canonical JSON, hashing, timestamps, public-safety
# ---------------------------------------------------------------------------


def canonical_json(obj: Any) -> str:
    try:
        return json.dumps(
            obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True, allow_nan=False
        )
    except (TypeError, ValueError) as exc:
        raise PredictionError(f"canonical-json-refused: {exc}")


def pretty_json(obj: Any) -> str:
    return (
        json.dumps(
            obj, sort_keys=True, indent=2, ensure_ascii=True, allow_nan=False
        )
        + "\n"
    )


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def now_utc() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.%fZ")


def parse_utc_timestamp(value: Any, field: str, problems: list[str]) -> datetime | None:
    if not isinstance(value, str) or not value.strip():
        problems.append(f"{field}:timestamp-not-a-string")
        return None
    if "T" not in value or not TZ_SUFFIX_RE.search(value):
        problems.append(f"{field}:timestamp-missing-timezone")
        return None
    if not value.endswith("Z") and not value.endswith("+00:00"):
        problems.append(f"{field}:timestamp-not-utc")
        return None
    match = TIMESTAMP_RE.fullmatch(value)
    if not match:
        problems.append(f"{field}:timestamp-malformed")
        return None
    fraction = match.group("frac") or ""
    micro = int(fraction.ljust(6, "0")) if fraction else 0
    try:
        return datetime(
            int(match.group("y")),
            int(match.group("m")),
            int(match.group("d")),
            int(match.group("H")),
            int(match.group("M")),
            int(match.group("S")),
            micro,
            tzinfo=timezone.utc,
        )
    except ValueError:
        problems.append(f"{field}:timestamp-invalid-calendar")
        return None


def normalize_outcome(value: Any) -> str:
    if not isinstance(value, str) or value not in OUTCOME_ALIASES:
        raise PredictionError(f"unknown-outcome: {value!r}")
    return OUTCOME_ALIASES[value]


def expected_close_for(value: Any) -> bool:
    return normalize_outcome(value) == "close"


def _public_safe_problems(value: str, field: str) -> list[str]:
    problems: list[str] = []
    for fragment in FORBIDDEN_PATH_FRAGMENTS:
        if fragment in value:
            problems.append(f"{field}:forbidden-proof-path-fragment")
            break
    else:
        if FORBIDDEN_PATH_RE.search(value):
            problems.append(f"{field}:forbidden-proof-path-fragment")
    if PEM_RE.search(value):
        problems.append(f"{field}:secret-material-refused")
    if SECRET_RE.search(value):
        problems.append(f"{field}:secret-material-refused")
    return problems


def _require_nonempty_str(value: Any, field: str, problems: list[str], *, public_safe: bool = True) -> None:
    if not isinstance(value, str) or not value.strip():
        problems.append(f"{field}:must-be-nonempty-string")
        return
    if public_safe:
        problems.extend(_public_safe_problems(value, field))


def _validate_optional_str(value: Any, field: str, problems: list[str]) -> None:
    if value is None:
        return
    _require_nonempty_str(value, field, problems)


def _validate_digest(value: Any, field: str, problems: list[str]) -> None:
    if not isinstance(value, str) or not HEX64_RE.fullmatch(value):
        problems.append(f"{field}:must-be-lowercase-sha256-hex")


def _validate_identity(identity: Any, problems: list[str]) -> None:
    if identity is None:
        return
    if not isinstance(identity, dict):
        problems.append("identity:must-be-object-or-null")
        return
    for key in identity:
        if key not in IDENTITY_FIELDS:
            problems.append(f"identity:unexpected-field:{key}")
    for pin_key in ("engine", "image", "freeze"):
        if pin_key not in identity:
            continue
        pin = identity[pin_key]
        if not isinstance(pin, dict):
            problems.append(f"identity.{pin_key}:must-be-object")
            continue
        for key in pin:
            if key not in ARTIFACT_PIN_FIELDS:
                problems.append(f"identity.{pin_key}:unexpected-field:{key}")
        for required in ARTIFACT_PIN_FIELDS:
            if required not in pin:
                problems.append(f"identity.{pin_key}:missing-field:{required}")
        if "path" in pin:
            _require_nonempty_str(pin["path"], f"identity.{pin_key}.path", problems)
        if "sha256" in pin:
            _validate_digest(pin["sha256"], f"identity.{pin_key}.sha256", problems)
    if "commit" in identity:
        _require_nonempty_str(identity["commit"], "identity.commit", problems)


# ---------------------------------------------------------------------------
# Evidence resolution
# ---------------------------------------------------------------------------


def _display_path(root: Path, path: Path) -> str:
    resolved = path.resolve()
    try:
        return resolved.relative_to(root.resolve()).as_posix()
    except ValueError:
        return str(path)


def resolve_evidence(
    root: Path,
    value: Any,
    field: str,
    problems: list[str],
    *,
    require_existing: bool,
) -> tuple[str | None, bytes | None, str | None]:
    """Resolve repo-relative evidence; return (relpath, bytes, sha256)."""
    if not isinstance(value, str) or not value.strip():
        problems.append(f"{field}:must-be-nonempty-string")
        return None, None, None
    problems.extend(_public_safe_problems(value, field))
    raw = Path(value)
    if raw.is_absolute():
        problems.append(f"{field}:must-be-repository-relative")
        return None, None, None
    if ".." in raw.parts:
        problems.append(f"{field}:path-traversal-refused")
        return None, None, None
    candidate = (root / raw).resolve()
    try:
        rel = candidate.relative_to(root.resolve()).as_posix()
    except ValueError:
        problems.append(f"{field}:path-outside-repository")
        return None, None, None
    if rel != raw.as_posix():
        # Normalisation drift (symlink or dot components) is not canonical.
        problems.append(f"{field}:path-not-canonical")
        return None, None, None
    if not require_existing:
        return rel, None, None
    if not candidate.is_file():
        problems.append(f"{field}:evidence-missing-or-not-a-file")
        return rel, None, None
    try:
        data = candidate.read_bytes()
    except OSError as exc:
        problems.append(f"{field}:evidence-unreadable:{exc}")
        return rel, None, None
    if len(data) > MAX_BLOB_BYTES:
        problems.append(f"{field}:evidence-exceeds-8MiB")
        return rel, None, None
    return rel, data, sha256_bytes(data)


# ---------------------------------------------------------------------------
# Record hashing and log I/O
# ---------------------------------------------------------------------------


def _new_log_document() -> dict[str, Any]:
    return {
        "schema": SCHEMA,
        "task": TASK,
        "append_only": True,
        "record_count": 0,
        "head_sha256": None,
        "records": [],
    }


def compute_record_sha256(record: dict[str, Any]) -> str:
    body = {key: value for key, value in record.items() if key != "record_sha256"}
    return sha256_bytes(canonical_json(body).encode("utf-8"))


def _finalize_record(record: dict[str, Any], prev_sha256: str | None) -> dict[str, Any]:
    out = dict(record)
    out["prev_sha256"] = prev_sha256
    out["record_sha256"] = compute_record_sha256(out)
    return out


def load_log_document(path: Path, *, allow_missing: bool = False) -> dict[str, Any]:
    if not path.is_file():
        if allow_missing:
            return _new_log_document()
        raise PredictionError(f"log-missing: {path}")
    try:
        size = path.stat().st_size
    except OSError as exc:
        raise PredictionError(f"log-unreadable: {path}: {exc}")
    if size > MAX_BLOB_BYTES:
        raise PredictionError(f"log-exceeds-8MiB: {size}")
    try:
        text = path.read_text(encoding="utf-8")
        doc = json.loads(text)
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise PredictionError(f"log-unreadable-json: {path}: {exc}")
    if not isinstance(doc, dict):
        raise PredictionError("log-root-must-be-object")
    return doc


def _write_text_atomic(path: Path, text: str) -> None:
    data = text.encode("utf-8")
    if len(data) > MAX_BLOB_BYTES:
        raise PredictionError(f"output-exceeds-8MiB: {path}: {len(data)}")
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp_name = tempfile.mkstemp(prefix=path.name + ".", dir=str(path.parent))
    try:
        with os.fdopen(fd, "wb") as handle:
            handle.write(data)
        os.replace(tmp_name, path)
    except Exception:
        try:
            os.unlink(tmp_name)
        except OSError:
            pass
        raise


def write_log_document(path: Path, doc: dict[str, Any]) -> None:
    _write_text_atomic(path, pretty_json(doc))


# ---------------------------------------------------------------------------
# Validation
# ---------------------------------------------------------------------------


def validate_log_document(
    doc: Any,
    *,
    root: Path = ROOT_DEFAULT,
    check_evidence: bool = True,
) -> list[str]:
    problems: list[str] = []
    if not isinstance(doc, dict):
        return ["log-root-must-be-object"]
    for key in doc:
        if key not in LOG_FIELDS:
            problems.append(f"log:unexpected-field:{key}")
    for key in LOG_FIELDS:
        if key not in doc:
            problems.append(f"log:missing-field:{key}")
    if doc.get("schema") != SCHEMA:
        problems.append(f"log:schema-mismatch:{doc.get('schema')!r}")
    if doc.get("task") != TASK:
        problems.append(f"log:task-mismatch:{doc.get('task')!r}")
    if doc.get("append_only") is not True:
        problems.append("log:append_only-must-be-true")
    records = doc.get("records")
    if not isinstance(records, list):
        problems.append("log:records-must-be-list")
        return problems
    if isinstance(doc.get("record_count"), bool) or doc.get("record_count") != len(records):
        problems.append(
            f"log:record_count-mismatch:recorded={doc.get('record_count')!r}:actual={len(records)}"
        )
    head = doc.get("head_sha256")
    expected_head = None
    if records and isinstance(records[-1], dict):
        expected_head = records[-1].get("record_sha256")
    if head != expected_head:
        problems.append(
            f"log:head_sha256-mismatch:recorded={head!r}:actual={expected_head!r}"
        )

    # First pass: locate prediction ids for informative order errors.
    prediction_positions: dict[str, int] = {}
    for index, record in enumerate(records):
        if isinstance(record, dict) and record.get("kind") == "prediction":
            pid = record.get("prediction_id")
            if isinstance(pid, str) and pid not in prediction_positions:
                prediction_positions[pid] = index

    predictions: dict[str, dict[str, Any]] = {}
    prediction_times: dict[str, datetime] = {}
    outcome_ids: set[str] = set()
    prev_hash: str | None = None

    for index, record in enumerate(records):
        where = f"record[{index}]"
        if not isinstance(record, dict):
            problems.append(f"{where}:must-be-object")
            prev_hash = None
            continue
        kind = record.get("kind")
        if kind not in ("prediction", "outcome"):
            problems.append(f"{where}:unknown-kind:{kind!r}")
            prev_hash = record.get("record_sha256") if isinstance(record.get("record_sha256"), str) else None
            continue
        expected_fields = PREDICTION_FIELDS if kind == "prediction" else OUTCOME_FIELDS
        for key in record:
            if key not in expected_fields:
                problems.append(f"{where}:unexpected-field:{key}")
        for key in expected_fields:
            if key not in record:
                problems.append(f"{where}:missing-field:{key}")

        # Chain integrity.
        if index == 0:
            if record.get("prev_sha256") is not None:
                problems.append(f"{where}:prev_sha256-must-be-null-for-first-record")
        elif record.get("prev_sha256") != prev_hash:
            problems.append(
                f"{where}:prev_sha256-mismatch:recorded={record.get('prev_sha256')!r}:expected={prev_hash!r}"
            )
        stored_hash = record.get("record_sha256")
        if not isinstance(stored_hash, str) or not HEX64_RE.fullmatch(stored_hash):
            problems.append(f"{where}:record_sha256-malformed")
        else:
            actual_hash = compute_record_sha256(record)
            if stored_hash != actual_hash:
                problems.append(
                    f"{where}:record_sha256-mismatch:recorded={stored_hash}:actual={actual_hash}"
                )
        prev_hash = stored_hash if isinstance(stored_hash, str) else None

        if kind == "prediction":
            prefix = f"{where}.prediction"
            pid = record.get("prediction_id")
            if not isinstance(pid, str) or not PREDICTION_ID_RE.fullmatch(pid):
                problems.append(f"{prefix}.prediction_id:malformed")
                pid_key = None
            else:
                pid_key = pid
                if pid in predictions:
                    problems.append(f"{prefix}:duplicate-prediction-id:{pid}")
            _require_nonempty_str(record.get("target"), f"{prefix}.target", problems)
            _require_nonempty_str(record.get("scope"), f"{prefix}.scope", problems)
            created = parse_utc_timestamp(record.get("created_utc"), f"{prefix}.created_utc", problems)
            mode = record.get("mode")
            if mode not in ("prospective", "retrospective"):
                problems.append(f"{prefix}.mode:invalid:{mode!r}")
            backfill_source = record.get("backfill_source")
            if mode == "prospective":
                if backfill_source is not None:
                    problems.append(f"{prefix}.backfill_source:prospective-must-be-null")
            elif mode == "retrospective":
                if not isinstance(backfill_source, str) or not backfill_source.strip():
                    problems.append(f"{prefix}.backfill_source:retrospective-requires-nonempty-source")
                else:
                    problems.extend(
                        _public_safe_problems(backfill_source, f"{prefix}.backfill_source")
                    )
            expected_outcome = record.get("expected_outcome")
            expected_class: str | None = None
            if expected_outcome not in OUTCOME_CLASSES:
                problems.append(f"{prefix}.expected_outcome:invalid:{expected_outcome!r}")
            else:
                expected_class = normalize_outcome(expected_outcome)
            expected_close = record.get("expected_close")
            if not isinstance(expected_close, bool):
                problems.append(f"{prefix}.expected_close:must-be-boolean")
            elif expected_class is not None and expected_close != (expected_class == "close"):
                problems.append(
                    f"{prefix}.expected_close:inconsistent-with-expected_outcome:"
                    f"recorded={expected_close}:expected={expected_class == 'close'}"
                )
            _validate_optional_str(
                record.get("expected_failing_step"), f"{prefix}.expected_failing_step", problems
            )
            _validate_optional_str(record.get("expected_goal"), f"{prefix}.expected_goal", problems)
            if expected_close is True and record.get("expected_failing_step") is not None:
                problems.append(
                    f"{prefix}.expected_failing_step:must-be-null-for-expected-close"
                )
            probability = record.get("probability")
            if probability is not None:
                if isinstance(probability, bool) or not isinstance(probability, (int, float)):
                    problems.append(f"{prefix}.probability:must-be-number-or-null")
                elif not math.isfinite(float(probability)) or not (0.0 <= float(probability) <= 1.0):
                    problems.append(f"{prefix}.probability:out-of-range:{probability!r}")
            _require_nonempty_str(record.get("rationale"), f"{prefix}.rationale", problems)
            _require_nonempty_str(record.get("author"), f"{prefix}.author", problems)
            _require_nonempty_str(record.get("model"), f"{prefix}.model", problems)
            _validate_identity(record.get("identity"), problems)
            if pid_key is not None:
                predictions[pid_key] = record
                if created is not None:
                    prediction_times[pid_key] = created
        else:
            prefix = f"{where}.outcome"
            pid = record.get("prediction_id")
            if not isinstance(pid, str) or not PREDICTION_ID_RE.fullmatch(pid):
                problems.append(f"{prefix}.prediction_id:malformed")
                pid_key = None
            else:
                pid_key = pid
                if pid not in predictions:
                    if pid in prediction_positions and prediction_positions[pid] > index:
                        problems.append(f"{prefix}:outcome-before-prediction:{pid}")
                    else:
                        problems.append(f"{prefix}:unknown-prediction-id:{pid}")
                elif pid in outcome_ids:
                    problems.append(f"{prefix}:duplicate-outcome-for-prediction:{pid}")
                outcome_ids.add(pid)
            observed = parse_utc_timestamp(
                record.get("observed_utc"), f"{prefix}.observed_utc", problems
            )
            actual_outcome = record.get("actual_outcome")
            if actual_outcome not in OUTCOME_CLASSES:
                problems.append(f"{prefix}.actual_outcome:invalid:{actual_outcome!r}")
            _validate_optional_str(
                record.get("actual_failing_step"), f"{prefix}.actual_failing_step", problems
            )
            _validate_optional_str(record.get("actual_goal"), f"{prefix}.actual_goal", problems)
            if record.get("notes") is not None:
                if not isinstance(record.get("notes"), str):
                    problems.append(f"{prefix}.notes:must-be-string-or-null")
                else:
                    problems.extend(_public_safe_problems(record["notes"], f"{prefix}.notes"))
            evidence = record.get("evidence")
            if not isinstance(evidence, dict):
                problems.append(f"{prefix}.evidence:must-be-object")
            else:
                for key in evidence:
                    if key not in EVIDENCE_FIELDS:
                        problems.append(f"{prefix}.evidence:unexpected-field:{key}")
                for key in EVIDENCE_FIELDS:
                    if key not in evidence:
                        problems.append(f"{prefix}.evidence:missing-field:{key}")
                ev_path = evidence.get("path")
                ev_sha = evidence.get("sha256")
                ev_bytes = evidence.get("bytes")
                if not isinstance(ev_bytes, int) or isinstance(ev_bytes, bool) or ev_bytes < 0:
                    problems.append(f"{prefix}.evidence.bytes:must-be-nonnegative-integer")
                _validate_digest(ev_sha, f"{prefix}.evidence.sha256", problems)
                ev_problems: list[str] = []
                rel, data, actual_sha = resolve_evidence(
                    root,
                    ev_path,
                    f"{prefix}.evidence.path",
                    ev_problems,
                    require_existing=check_evidence,
                )
                problems.extend(ev_problems)
                if check_evidence and data is not None and actual_sha is not None:
                    if isinstance(ev_bytes, int) and not isinstance(ev_bytes, bool) and ev_bytes != len(data):
                        problems.append(
                            f"{prefix}.evidence.bytes-mismatch:recorded={ev_bytes}:actual={len(data)}"
                        )
                    if isinstance(ev_sha, str) and ev_sha != actual_sha:
                        problems.append(
                            f"{prefix}.evidence.sha256-mismatch:recorded={ev_sha}:actual={actual_sha}"
                        )
            if (
                pid_key is not None
                and pid_key in predictions
                and observed is not None
                and predictions[pid_key].get("mode") == "prospective"
                and pid_key in prediction_times
            ):
                if observed <= prediction_times[pid_key]:
                    problems.append(
                        f"{prefix}:prospective-outcome-not-after-prediction:{pid_key}:"
                        f"created={predictions[pid_key]['created_utc']}:observed={record.get('observed_utc')}"
                    )
    return problems



def validate_log_file(
    path: Path,
    *,
    root: Path = ROOT_DEFAULT,
    check_evidence: bool = True,
) -> dict[str, Any]:
    doc = load_log_document(path)
    problems = validate_log_document(doc, root=root, check_evidence=check_evidence)
    if problems:
        raise PredictionError("; ".join(problems))
    return doc


# ---------------------------------------------------------------------------
# Append helpers
# ---------------------------------------------------------------------------


def build_prediction_record(
    *,
    prediction_id: str,
    target: str,
    scope: str,
    created_utc: str,
    expected_outcome: str,
    rationale: str,
    author: str,
    model: str,
    mode: str = "prospective",
    backfill_source: str | None = None,
    expected_failing_step: str | None = None,
    expected_goal: str | None = None,
    probability: float | None = None,
    identity: dict[str, Any] | None = None,
) -> dict[str, Any]:
    if expected_outcome not in OUTCOME_CLASSES:
        raise PredictionError(f"invalid-expected-outcome: {expected_outcome!r}")
    if probability is not None:
        if isinstance(probability, bool) or not isinstance(probability, (int, float)):
            raise PredictionError(f"probability-invalid: must be number or null, got {probability!r}")
        if not math.isfinite(float(probability)) or not (0.0 <= float(probability) <= 1.0):
            raise PredictionError(f"probability-invalid: out of range [0,1]: {probability!r}")
    return {
        "kind": "prediction",
        "prediction_id": prediction_id,
        "target": target,
        "scope": scope,
        "created_utc": created_utc,
        "mode": mode,
        "backfill_source": backfill_source,
        "expected_outcome": expected_outcome,
        "expected_close": expected_close_for(expected_outcome),
        "expected_failing_step": expected_failing_step,
        "expected_goal": expected_goal,
        "probability": probability,
        "rationale": rationale,
        "author": author,
        "model": model,
        "identity": identity,
    }


def append_prediction(
    log_path: Path,
    fields: dict[str, Any],
    *,
    root: Path = ROOT_DEFAULT,
) -> tuple[dict[str, Any], dict[str, Any]]:
    doc = load_log_document(log_path, allow_missing=True)
    problems = validate_log_document(doc, root=root, check_evidence=True)
    if problems:
        raise PredictionError("existing-log-invalid: " + "; ".join(problems))
    body = build_prediction_record(
        prediction_id=fields["prediction_id"],
        target=fields["target"],
        scope=fields["scope"],
        created_utc=fields["created_utc"],
        expected_outcome=fields["expected_outcome"],
        rationale=fields["rationale"],
        author=fields["author"],
        model=fields["model"],
        mode=fields.get("mode", "prospective"),
        backfill_source=fields.get("backfill_source"),
        expected_failing_step=fields.get("expected_failing_step"),
        expected_goal=fields.get("expected_goal"),
        probability=fields.get("probability"),
        identity=fields.get("identity"),
    )
    record = _finalize_record(body, doc["head_sha256"])
    doc["records"].append(record)
    doc["record_count"] = len(doc["records"])
    doc["head_sha256"] = record["record_sha256"]
    problems = validate_log_document(doc, root=root, check_evidence=True)
    if problems:
        raise PredictionError("; ".join(problems))
    write_log_document(log_path, doc)
    return record, doc


def append_outcome(
    log_path: Path,
    *,
    prediction_id: str,
    observed_utc: str,
    actual_outcome: str,
    evidence: str,
    actual_failing_step: str | None = None,
    actual_goal: str | None = None,
    notes: str | None = None,
    evidence_sha256: str | None = None,
    root: Path = ROOT_DEFAULT,
) -> tuple[dict[str, Any], dict[str, Any]]:
    if actual_outcome not in OUTCOME_CLASSES:
        raise PredictionError(f"invalid-actual-outcome: {actual_outcome!r}")
    doc = load_log_document(log_path, allow_missing=False)
    problems = validate_log_document(doc, root=root, check_evidence=True)
    if problems:
        raise PredictionError("existing-log-invalid: " + "; ".join(problems))
    ev_problems: list[str] = []
    rel, data, actual_sha = resolve_evidence(
        root, evidence, "evidence", ev_problems, require_existing=True
    )
    if ev_problems or rel is None or data is None or actual_sha is None:
        raise PredictionError("; ".join(ev_problems or ["evidence-unresolved"]))
    if evidence_sha256 is not None:
        if not isinstance(evidence_sha256, str) or not HEX64_RE.fullmatch(evidence_sha256):
            raise PredictionError("evidence-sha256-malformed")
        if evidence_sha256 != actual_sha:
            raise PredictionError(
                f"evidence-sha256-mismatch:claimed={evidence_sha256}:actual={actual_sha}"
            )
    body = {
        "kind": "outcome",
        "prediction_id": prediction_id,
        "observed_utc": observed_utc,
        "actual_outcome": actual_outcome,
        "actual_failing_step": actual_failing_step,
        "actual_goal": actual_goal,
        "evidence": {"path": rel, "sha256": actual_sha, "bytes": len(data)},
        "notes": notes,
    }
    record = _finalize_record(body, doc["head_sha256"])
    doc["records"].append(record)
    doc["record_count"] = len(doc["records"])
    doc["head_sha256"] = record["record_sha256"]
    problems = validate_log_document(doc, root=root, check_evidence=True)
    if problems:
        raise PredictionError("; ".join(problems))
    write_log_document(log_path, doc)
    return record, doc


# ---------------------------------------------------------------------------
# Scoring and calibration report
# ---------------------------------------------------------------------------


def _wilson_entry(k: int, n: int) -> dict[str, Any]:
    interval = rate_stats.wilson_interval(k, n)
    return dict(interval)


def _round(value: float | None, digits: int = 9) -> float | None:
    if value is None:
        return None
    return round(float(value), digits)


def _probability_metrics(rows: Iterable[dict[str, Any]]) -> dict[str, Any]:
    rows_list = [row for row in rows if row.get("probability") is not None]
    n = len(rows_list)
    definition = (
        "probability is the forecast probability that the actual outcome class "
        "equals the predicted expected_outcome class (aliases normalised: "
        "accepted->close, refused->refuse)"
    )
    base: dict[str, Any] = {
        "definition": definition,
        "n": n,
        "log_loss_epsilon": LOG_LOSS_EPSILON,
        "reliability_bins_definition": [
            {"low": idx / RELIABILITY_BINS, "high": (idx + 1) / RELIABILITY_BINS,
             "upper_inclusive": idx == RELIABILITY_BINS - 1}
            for idx in range(RELIABILITY_BINS)
        ],
    }
    if n == 0:
        base.update(
            {
                "defined": False,
                "reason": "no_probabilistic_predictions",
                "count_correct": 0,
                "mean_probability": None,
                "observed_frequency": None,
                "brier": None,
                "log_loss": None,
                "reliability_bins": [],
            }
        )
        return base
    pairs = [(float(row["probability"]), 1 if row["outcome_match"] else 0) for row in rows_list]
    count_correct = sum(y for _, y in pairs)
    mean_probability = sum(p for p, _ in pairs) / n
    brier = sum((p - y) ** 2 for p, y in pairs) / n
    eps = LOG_LOSS_EPSILON
    log_loss = -sum(
        y * math.log(min(1.0 - eps, max(eps, p)))
        + (1 - y) * math.log(min(1.0 - eps, max(eps, 1.0 - p)))
        for p, y in pairs
    ) / n
    bins: list[dict[str, Any]] = []
    for idx in range(RELIABILITY_BINS):
        low = idx / RELIABILITY_BINS
        high = (idx + 1) / RELIABILITY_BINS
        if idx == RELIABILITY_BINS - 1:
            members = [(p, y) for p, y in pairs if low <= p <= high]
        else:
            members = [(p, y) for p, y in pairs if low <= p < high]
        count = len(members)
        mean_p = sum(p for p, _ in members) / count if count else None
        acc = sum(y for _, y in members) / count if count else None
        gap = (acc - mean_p) if count else None
        bins.append(
            {
                "low": low,
                "high": high,
                "upper_inclusive": idx == RELIABILITY_BINS - 1,
                "count": count,
                "mean_probability": _round(mean_p),
                "empirical_accuracy": _round(acc),
                "calibration_gap": _round(gap),
            }
        )
    base.update(
        {
            "defined": True,
            "reason": None,
            "count_correct": count_correct,
            "mean_probability": _round(mean_probability),
            "observed_frequency": _round(count_correct / n),
            "brier": _round(brier),
            "log_loss": _round(log_loss),
            "reliability_bins": bins,
        }
    )
    return base


def _summary(rows: list[dict[str, Any]]) -> dict[str, Any]:
    n = len(rows)
    outcome_k = sum(1 for row in rows if row["outcome_match"])
    close_refuse_rows = [
        row for row in rows if row["expected_class"] in ("close", "refuse")
    ]
    close_refuse_k = sum(
        1 for row in close_refuse_rows if row["actual_class"] == row["expected_class"]
    )
    step_rows = [row for row in rows if row["expected_failing_step"] is not None]
    step_k = sum(
        1
        for row in step_rows
        if row["actual_failing_step"] == row["expected_failing_step"]
    )
    goal_rows = [row for row in rows if row["expected_goal"] is not None]
    goal_k = sum(
        1 for row in goal_rows if row["actual_goal"] == row["expected_goal"]
    )
    confusion = {
        "expected_close": {"actual_close": 0, "actual_refuse": 0, "actual_other": 0},
        "expected_refuse": {"actual_close": 0, "actual_refuse": 0, "actual_other": 0},
    }
    for row in close_refuse_rows:
        exp_key = "expected_close" if row["expected_class"] == "close" else "expected_refuse"
        if row["actual_class"] == "close":
            confusion[exp_key]["actual_close"] += 1
        elif row["actual_class"] == "refuse":
            confusion[exp_key]["actual_refuse"] += 1
        else:
            confusion[exp_key]["actual_other"] += 1
    return {
        "n": n,
        "outcome_accuracy": {
            "description": "normalised expected_outcome class equals actual_outcome class",
            "k": outcome_k,
            "n": n,
            "wilson": _wilson_entry(outcome_k, n),
        },
        "close_refusal_accuracy": {
            "description": (
                "denominator is scored predictions whose expected class is close or "
                "refuse; a non-close/refuse actual outcome counts as incorrect"
            ),
            "k": close_refuse_k,
            "n": len(close_refuse_rows),
            "wilson": _wilson_entry(close_refuse_k, len(close_refuse_rows)),
            "confusion": confusion,
        },
        "exact_failing_step_match_rate": {
            "description": (
                "denominator is scored predictions with a non-null expected_failing_step; "
                "match requires exact string equality with actual_failing_step"
            ),
            "k": step_k,
            "n": len(step_rows),
            "wilson": _wilson_entry(step_k, len(step_rows)),
        },
        "exact_goal_match_rate": {
            "description": (
                "denominator is scored predictions with a non-null expected_goal; "
                "match requires exact string equality with actual_goal"
            ),
            "k": goal_k,
            "n": len(goal_rows),
            "wilson": _wilson_entry(goal_k, len(goal_rows)),
        },
        "probability_calibration": _probability_metrics(rows),
    }


def build_report(
    doc: dict[str, Any],
    *,
    log_path: Path,
    root: Path = ROOT_DEFAULT,
) -> dict[str, Any]:
    problems = validate_log_document(doc, root=root, check_evidence=True)
    if problems:
        raise PredictionError("; ".join(problems))
    predictions_by_id: dict[str, dict[str, Any]] = {}
    outcomes_by_id: dict[str, dict[str, Any]] = {}
    ordered_predictions: list[dict[str, Any]] = []
    for record in doc["records"]:
        if record["kind"] == "prediction":
            predictions_by_id[record["prediction_id"]] = record
            ordered_predictions.append(record)
        else:
            outcomes_by_id[record["prediction_id"]] = record
    rows: list[dict[str, Any]] = []
    for prediction in ordered_predictions:
        pid = prediction["prediction_id"]
        outcome = outcomes_by_id.get(pid)
        expected_class = normalize_outcome(prediction["expected_outcome"])
        expected_step = prediction.get("expected_failing_step")
        expected_goal = prediction.get("expected_goal")
        probability = prediction.get("probability")
        row: dict[str, Any] = {
            "prediction_id": pid,
            "target": prediction["target"],
            "scope": prediction["scope"],
            "mode": prediction["mode"],
            "created_utc": prediction["created_utc"],
            "expected_outcome": prediction["expected_outcome"],
            "expected_class": expected_class,
            "expected_close": prediction["expected_close"],
            "expected_failing_step": expected_step,
            "expected_goal": expected_goal,
            "probability": probability,
            "rationale": prediction["rationale"],
            "author": prediction["author"],
            "model": prediction["model"],
            "scored": outcome is not None,
            "observed_utc": None,
            "actual_outcome": None,
            "actual_class": None,
            "actual_failing_step": None,
            "actual_goal": None,
            "evidence_path": None,
            "evidence_sha256": None,
            "outcome_match": None,
            "failing_step_match": None,
            "goal_match": None,
        }
        if outcome is not None:
            actual_class = normalize_outcome(outcome["actual_outcome"])
            actual_step = outcome.get("actual_failing_step")
            actual_goal = outcome.get("actual_goal")
            row.update(
                {
                    "observed_utc": outcome["observed_utc"],
                    "actual_outcome": outcome["actual_outcome"],
                    "actual_class": actual_class,
                    "actual_failing_step": actual_step,
                    "actual_goal": actual_goal,
                    "evidence_path": outcome["evidence"]["path"],
                    "evidence_sha256": outcome["evidence"]["sha256"],
                    "outcome_match": expected_class == actual_class,
                    "failing_step_match": (
                        None if expected_step is None else actual_step == expected_step
                    ),
                    "goal_match": (
                        None if expected_goal is None else actual_goal == expected_goal
                    ),
                }
            )
        rows.append(row)

    scored_prospective = [
        row for row in rows if row["scored"] and row["mode"] == "prospective"
    ]
    scored_retrospective = [
        row for row in rows if row["scored"] and row["mode"] == "retrospective"
    ]
    prospective = [row for row in rows if row["mode"] == "prospective"]
    retrospective = [row for row in rows if row["mode"] == "retrospective"]
    counts = {
        "records": len(doc["records"]),
        "predictions_total": len(rows),
        "outcomes_total": len(outcomes_by_id),
        "prospective_predictions": len(prospective),
        "retrospective_predictions": len(retrospective),
        "scored_prospective": len(scored_prospective),
        "scored_retrospective": len(scored_retrospective),
        "unscored_predictions": sum(1 for row in rows if not row["scored"]),
        "prospective_with_probability": sum(
            1 for row in scored_prospective if row["probability"] is not None
        ),
    }
    report: dict[str, Any] = {
        "schema": CALIBRATION_SCHEMA,
        "task": TASK,
        "source_log": _display_path(root, log_path),
        "source_log_sha256": sha256_file(log_path),
        "source_log_head_sha256": doc["head_sha256"],
        "deterministic": True,
        "primary_excludes_retrospective": True,
        "counts": counts,
        "primary_prospective": _summary(scored_prospective),
        "retrospective_excluded": {
            "excluded_from_primary": True,
            "reason": "retrospective/backfilled predictions are labelled and excluded from primary calibration",
            "summary": _summary(scored_retrospective),
        },
        "predictions": rows,
        "notes": [
            "Official coverage/admission/reserve/soundness outcomes are not claimed or changed.",
            "Primary calibration covers only prospective predictions scored against bound evidence.",
            "Retrospective/backfilled predictions are labelled and excluded from primary calibration.",
            "Wilson intervals come from tools/rate_stats.py; n=0 is undefined (no_trials).",
            "Brier/log loss/reliability bins are computed only when scored prospective predictions carry probabilities; log loss clips to [epsilon, 1-epsilon].",
            "Small samples are not a statistical guarantee.",
        ],
    }
    return report


def _fmt_rate(entry: dict[str, Any]) -> str:
    wilson = entry["wilson"]
    if not wilson.get("defined"):
        return f"undefined (n={entry['n']}, reason={wilson.get('reason')})"
    pct = int(round(float(wilson["confidence"]) * 100))
    return (
        f"{entry['k']}/{entry['n']} = {wilson['estimate']:.6f} "
        f"(Wilson {pct}% CI {wilson['low']:.6f}..{wilson['high']:.6f})"
    )


def render_markdown(report: dict[str, Any]) -> str:
    counts = report["counts"]
    primary = report["primary_prospective"]
    retro = report["retrospective_excluded"]["summary"]
    lines: list[str] = []
    lines.append("# Engine result prediction calibration (T11.117.9)")
    lines.append("")
    lines.append("Deterministic generated report from `tools/engine_prediction.py`.")
    lines.append("")
    lines.append(f"- Source log: `{report['source_log']}`")
    lines.append(f"- Source log SHA-256: `{report['source_log_sha256']}`")
    lines.append(f"- Source log head SHA-256: `{report['source_log_head_sha256']}`")
    lines.append("- Primary calibration excludes retrospective/backfilled predictions.")
    lines.append("")
    lines.append("## Counts")
    lines.append("")
    lines.append("| metric | count |")
    lines.append("|---|---:|")
    for key in (
        "records",
        "predictions_total",
        "outcomes_total",
        "prospective_predictions",
        "retrospective_predictions",
        "scored_prospective",
        "scored_retrospective",
        "unscored_predictions",
        "prospective_with_probability",
    ):
        lines.append(f"| `{key}` | {counts[key]} |")
    lines.append("")
    lines.append("## Primary calibration (prospective only)")
    lines.append("")
    lines.append(f"- Outcome accuracy: {_fmt_rate(primary['outcome_accuracy'])}")
    lines.append(
        "- Close/refusal accuracy: "
        f"{_fmt_rate(primary['close_refusal_accuracy'])}"
    )
    lines.append(
        "- Exact failing-step match rate: "
        f"{_fmt_rate(primary['exact_failing_step_match_rate'])}"
    )
    lines.append(
        "- Exact goal match rate: " f"{_fmt_rate(primary['exact_goal_match_rate'])}"
    )
    prob = primary["probability_calibration"]
    lines.append("")
    lines.append("### Probability calibration")
    lines.append("")
    if not prob["defined"]:
        lines.append(
            f"Not computed: n=0 (`reason={prob['reason']}`); "
            f"Brier=null, log_loss=null."
        )
    else:
        lines.append(f"- Definition: {prob['definition']}")
        lines.append(
            f"- n={prob['n']}, mean_probability={prob['mean_probability']:.6f}, "
            f"observed_frequency={prob['observed_frequency']:.6f}"
        )
        lines.append(
            f"- Brier={prob['brier']:.6f}, log_loss={prob['log_loss']:.6f} "
            f"(clipped to epsilon={prob['log_loss_epsilon']})"
        )
        lines.append("")
        lines.append("| bin | count | mean probability | empirical accuracy | gap |")
        lines.append("|---|---:|---:|---:|---:|")
        for item in prob["reliability_bins"]:
            lo = item["low"]
            hi = item["high"]
            bracket = "]" if item["upper_inclusive"] else ")"
            mean_p = "null" if item["mean_probability"] is None else f"{item['mean_probability']:.6f}"
            acc = "null" if item["empirical_accuracy"] is None else f"{item['empirical_accuracy']:.6f}"
            gap = "null" if item["calibration_gap"] is None else f"{item['calibration_gap']:.6f}"
            lines.append(
                f"| [{lo:.1f}, {hi:.1f}{bracket} | {item['count']} | {mean_p} | {acc} | {gap} |"
            )
    lines.append("")
    lines.append("## Retrospective/backfilled predictions (excluded from primary)")
    lines.append("")
    if retro["n"] == 0:
        lines.append("No scored retrospective predictions.")
    else:
        lines.append(f"- n={retro['n']}")
        lines.append(f"- Outcome accuracy: {_fmt_rate(retro['outcome_accuracy'])}")
        lines.append(
            "- Close/refusal accuracy: "
            f"{_fmt_rate(retro['close_refusal_accuracy'])}"
        )
        lines.append(
            "- Exact failing-step match rate: "
            f"{_fmt_rate(retro['exact_failing_step_match_rate'])}"
        )
        lines.append(
            "- Exact goal match rate: " f"{_fmt_rate(retro['exact_goal_match_rate'])}"
        )
    lines.append("")
    lines.append("## Predictions")
    lines.append("")
    lines.append(
        "| prediction_id | mode | target | expected | actual | outcome match | step match | probability | scored |"
    )
    lines.append("|---|---|---|---|---|---|---|---:|---|")
    for row in report["predictions"]:
        def _opt(value: Any) -> str:
            if value is None:
                return "-"
            if isinstance(value, bool):
                return "yes" if value else "no"
            return str(value).replace("|", "\\|")

        lines.append(
            f"| `{row['prediction_id']}` | {row['mode']} | `{row['target']}` | "
            f"{_opt(row['expected_outcome'])} | {_opt(row['actual_outcome'])} | "
            f"{_opt(row['outcome_match'])} | {_opt(row['failing_step_match'])} | "
            f"{_opt(row['probability'])} | {_opt(row['scored'])} |"
        )
    lines.append("")
    lines.append("## Notes and limits")
    lines.append("")
    for note in report["notes"]:
        lines.append(f"- {note}")
    lines.append("")
    return "\n".join(lines)


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def _resolve_user_path(root: Path, value: str | None, default_rel: str) -> Path:
    if value is None or value == "":
        return root / default_rel
    path = Path(value)
    return path if path.is_absolute() else (root / path)


def _parse_identity_json(value: str | None) -> dict[str, Any] | None:
    if value is None:
        return None
    try:
        parsed = json.loads(value)
    except json.JSONDecodeError as exc:
        raise PredictionError(f"identity-json-invalid: {exc}")
    if not isinstance(parsed, dict):
        raise PredictionError("identity-json-must-be-object")
    return parsed


def _cmd_predict(args: argparse.Namespace, root: Path) -> int:
    log_path = _resolve_user_path(root, args.log, DEFAULT_LOG_REL)
    created = args.created_utc or now_utc()
    fields = {
        "prediction_id": args.prediction_id,
        "target": args.target,
        "scope": args.scope,
        "created_utc": created,
        "mode": args.mode,
        "backfill_source": args.backfill_source,
        "expected_outcome": args.expected_outcome,
        "expected_failing_step": args.expected_failing_step,
        "expected_goal": args.expected_goal,
        "probability": args.probability,
        "rationale": args.rationale,
        "author": args.author,
        "model": args.model,
        "identity": _parse_identity_json(args.identity_json),
    }
    record, _doc = append_prediction(log_path, fields, root=root)
    print(
        "engine_prediction: appended prediction "
        f"id={record['prediction_id']} mode={record['mode']} "
        f"created_utc={record['created_utc']} record_sha256={record['record_sha256']}"
    )
    return 0


def _cmd_outcome(args: argparse.Namespace, root: Path) -> int:
    log_path = _resolve_user_path(root, args.log, DEFAULT_LOG_REL)
    observed = args.observed_utc or now_utc()
    record, _doc = append_outcome(
        log_path,
        prediction_id=args.prediction_id,
        observed_utc=observed,
        actual_outcome=args.actual_outcome,
        actual_failing_step=args.actual_failing_step,
        actual_goal=args.actual_goal,
        evidence=args.evidence,
        notes=args.notes,
        evidence_sha256=args.evidence_sha256,
        root=root,
    )
    print(
        "engine_prediction: appended outcome "
        f"prediction_id={record['prediction_id']} actual_outcome={record['actual_outcome']} "
        f"observed_utc={record['observed_utc']} evidence_sha256={record['evidence']['sha256']} "
        f"record_sha256={record['record_sha256']}"
    )
    return 0


def _cmd_validate(args: argparse.Namespace, root: Path) -> int:
    log_path = _resolve_user_path(root, args.log, DEFAULT_LOG_REL)
    doc = load_log_document(log_path)
    problems = validate_log_document(doc, root=root, check_evidence=True)
    if problems:
        print("engine_prediction: REFUSED", file=sys.stderr)
        for problem in problems:
            print(f"  {problem}", file=sys.stderr)
        return 1
    predictions = sum(1 for r in doc["records"] if r.get("kind") == "prediction")
    outcomes = sum(1 for r in doc["records"] if r.get("kind") == "outcome")
    print(
        "engine_prediction: OK "
        f"records={len(doc['records'])} predictions={predictions} outcomes={outcomes} "
        f"head_sha256={doc['head_sha256']}"
    )
    return 0


def _cmd_report(args: argparse.Namespace, root: Path) -> int:
    log_path = _resolve_user_path(root, args.log, DEFAULT_LOG_REL)
    doc = validate_log_file(log_path, root=root, check_evidence=True)
    report = build_report(doc, log_path=log_path, root=root)
    json_text = pretty_json(report)
    md_text = render_markdown(report)
    json_path = _resolve_user_path(root, args.out_json, DEFAULT_JSON_REL)
    md_path = _resolve_user_path(root, args.out_md, DEFAULT_MD_REL)
    primary = report["primary_prospective"]["outcome_accuracy"]
    summary = (
        f"prospective_scored={report['counts']['scored_prospective']} "
        f"retrospective_scored={report['counts']['scored_retrospective']} "
        f"outcome_correct={primary['k']}/{primary['n']}"
    )
    if args.write:
        _write_text_atomic(json_path, json_text)
        _write_text_atomic(md_path, md_text)
        print(
            "engine_prediction: wrote "
            f"{_display_path(root, json_path)} ({len(json_text.encode('utf-8'))} bytes) and "
            f"{_display_path(root, md_path)} ({len(md_text.encode('utf-8'))} bytes) {summary}"
        )
        return 0
    if args.check:
        mismatches: list[str] = []
        for label, path, expected_text in (
            ("json", json_path, json_text),
            ("md", md_path, md_text),
        ):
            if not path.is_file():
                mismatches.append(f"missing-{label}:{_display_path(root, path)}")
                continue
            try:
                actual = path.read_bytes()
            except OSError as exc:
                mismatches.append(f"unreadable-{label}:{exc}")
                continue
            if actual != expected_text.encode("utf-8"):
                mismatches.append(f"mismatch-{label}:{_display_path(root, path)}")
        if mismatches:
            print(
                "engine_prediction: REFUSED " + " ".join(mismatches),
                file=sys.stderr,
            )
            return 1
        print(
            "engine_prediction: OK "
            f"{summary} json={_display_path(root, json_path)} "
            f"md={_display_path(root, md_path)}"
        )
        return 0
    sys.stdout.write(json_text)
    return 0


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument("--root", default=str(ROOT_DEFAULT), help="repository root for paths and evidence")
    sub = parser.add_subparsers(dest="command", required=True)

    p_predict = sub.add_parser("predict", help="append a validated prediction record")
    p_predict.add_argument("--log", default=None, help=f"prediction log (default {DEFAULT_LOG_REL})")
    p_predict.add_argument("--prediction-id", required=True)
    p_predict.add_argument("--target", required=True, help="task id or experiment id (public-safe)")
    p_predict.add_argument("--scope", required=True, help="declared scope (public-safe)")
    p_predict.add_argument("--created-utc", default=None, help="ISO-8601 UTC timestamp with timezone")
    p_predict.add_argument("--mode", choices=("prospective", "retrospective"), default="prospective")
    p_predict.add_argument("--backfill-source", default=None)
    p_predict.add_argument("--expected-outcome", required=True, choices=OUTCOME_CLASSES)
    p_predict.add_argument("--expected-failing-step", default=None)
    p_predict.add_argument("--expected-goal", default=None)
    p_predict.add_argument("--probability", type=float, default=None)
    p_predict.add_argument("--rationale", required=True)
    p_predict.add_argument("--author", required=True)
    p_predict.add_argument("--model", required=True)
    p_predict.add_argument("--identity-json", default=None, help="JSON object with engine/image/freeze pins")

    p_outcome = sub.add_parser("outcome", help="append an outcome bound to committed evidence")
    p_outcome.add_argument("--log", default=None)
    p_outcome.add_argument("--prediction-id", required=True)
    p_outcome.add_argument("--observed-utc", default=None)
    p_outcome.add_argument("--actual-outcome", required=True, choices=OUTCOME_CLASSES)
    p_outcome.add_argument("--actual-failing-step", default=None)
    p_outcome.add_argument("--actual-goal", default=None)
    p_outcome.add_argument("--evidence", required=True, help="repository-relative evidence file")
    p_outcome.add_argument("--evidence-sha256", default=None)
    p_outcome.add_argument("--notes", default=None)

    p_validate = sub.add_parser("validate", help="validate the whole log and evidence bindings")
    p_validate.add_argument("--log", default=None)

    for name in ("report", "score"):
        p_report = sub.add_parser(name, help="score predictions and write/check calibration report")
        p_report.add_argument("--log", default=None)
        p_report.add_argument("--write", action="store_true")
        p_report.add_argument("--check", action="store_true")
        p_report.add_argument("--out-json", default=None)
        p_report.add_argument("--out-md", default=None)
    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    if getattr(args, "write", False) and getattr(args, "check", False):
        parser.error("--write and --check are mutually exclusive")
    root = Path(args.root).resolve()
    try:
        if args.command == "predict":
            return _cmd_predict(args, root)
        if args.command == "outcome":
            return _cmd_outcome(args, root)
        if args.command == "validate":
            return _cmd_validate(args, root)
        if args.command in ("report", "score"):
            return _cmd_report(args, root)
    except PredictionError as exc:
        print(f"engine_prediction: REFUSED {exc}", file=sys.stderr)
        return 1
    except OSError as exc:
        print(f"engine_prediction: IO-ERROR {exc}", file=sys.stderr)
        return 2
    parser.error(f"unknown command: {args.command}")
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
