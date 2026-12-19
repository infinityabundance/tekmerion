#!/usr/bin/env python3
"""No-prefix sealed replay audit over accepted rows (T11.118.2).

Builds a deterministic matrix for every ``official_accepted`` row in
``research/axis-a/coverage.csv``:

* static self-containment status from the committed T11.118.1 scanner over the
  committed ``answer.fed`` and public ``statement.txt``;
* committed object/query/answer identities from
  ``research/axis-a/artifact-bindings.csv``, ``expected-statements.csv`` and the
  committed observation/refusal bytes;
* evidence-derived status from the committed no-prefix sealed observation
  (capture log + transcript + CheckedVerdict + self-containment) or from the
  committed sealed refusal (unbound proof-local identifier);
* optional real no-prefix sealed replays, run sequentially under
  ``tools/sealed_capture.sh`` with ``--cap`` and ``--timeout``, one at a time,
  recording the cap, free memory, elapsed time, peak RSS/VmHWM, verdict,
  identities and log digest.

No proof file is read.  The replay passes no ``--allow-preloaded-image-dev-corpus``
flag, and every run must show the library trust guard's
``no-preloaded-image-marker`` allow line and the manifest's
``upstream_proof=... reachable=no read=no``.  The proof exposure log line count
is recorded before and after and must not change.

The audit makes no coverage or admission edit.  Unbound rows are recorded for
repair/removal review.
"""

from __future__ import annotations

import argparse
import csv
import gzip
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOLS = ROOT / "tools"
sys.path.insert(0, str(TOOLS))

import answer_self_containment as asc  # noqa: E402
import current_evidence as ce  # noqa: E402
import evidence_dimensions as ed  # noqa: E402

COVERAGE = ROOT / "research/axis-a/coverage.csv"
OBSERVATIONS = ROOT / "research/axis-a/observations"
EXPECTED = ROOT / "research/axis-a/expected-statements.csv"
ARTIFACTS = ROOT / "research/axis-a/artifact-bindings.csv"
REFUSALS_CSV = ROOT / "research/axis-a/evidence-refusals.csv"
SCANNER_REPORT = ROOT / "research/axis-a/answer-self-containment.json"
LIBRARY_DIR = ROOT / ".bench/xcii34/gen"
SEALED_CAPTURE = TOOLS / "sealed_capture.sh"
WORK_ROOT = ROOT / ".bench/t11182/replay"
LOGS_DIR = ROOT / "research/axis-a/self-containment-replay-logs"
REPORT_JSON = ROOT / "research/axis-a/self-containment-replay.json"
REPORT_MD = ROOT / "research/axis-a/self-containment-replay.md"
PROOF_LOG = ROOT / "research/axis-a/proof-consultations.jsonl"
SCHEMA = "tekmerion.self-containment-replay.v1"

HELPER_MODULE = {
    "arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT": "x25_bignum_defs",
    "arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT": "x25_bignum_defs",
    "x86.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT": "x25_bignum_defs",
    "x86.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT": "x25_bignum_defs",
}

CAP_RE = re.compile(
    r"cap\.sh: group=(\S+) rc=(-?\d+) sampled_group_peak_rss_kb=(\d+) "
    r"max_process_vmhwm_kb=(\d+) elapsed_s=([0-9.]+)"
)
UNBOUND_RE = re.compile(r"Unbound value ([A-Za-z_][A-Za-z0-9_']*)")
CHECKED_RE = re.compile(
    r"^sealed: (?:ADMITTED|CHECKED): kernel rc=0, adjudicator rc=0$", re.MULTILINE
)
CHECKED_VERDICT_RE = re.compile(r"^CheckedVerdict (.+)$", re.MULTILINE)


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def slug(task: str) -> str:
    return task.replace(".", "__")


def observation_dir(task: str) -> Path:
    arch, rest = task.split(".", 1)
    base, theorem = rest.split(".", 1)
    return OBSERVATIONS / f"{arch}__{base}__{theorem}"


def rel(path: Path) -> str:
    try:
        return path.resolve().relative_to(ROOT).as_posix()
    except ValueError:
        return str(path)


def resolve(path: str | Path) -> Path:
    p = Path(path)
    return p if p.is_absolute() else ROOT / p


def load_csv_by_task(path: Path) -> dict[str, dict[str, str]]:
    with path.open(newline="", encoding="utf-8") as handle:
        return {row["task"]: row for row in csv.DictReader(handle)}


def free_g() -> tuple[list[str], int | None]:
    out = subprocess.run(
        ["free", "-g"], capture_output=True, text=True, check=False
    ).stdout
    available = None
    for line in out.splitlines():
        if line.startswith("Mem:"):
            fields = line.split()
            if len(fields) >= 7:
                try:
                    available = int(fields[6])
                except ValueError:
                    available = None
    return out.strip().splitlines(), available


def cap_gb(cap: str) -> int:
    value = cap.strip().upper()
    if value.endswith("G"):
        return int(value[:-1])
    if value.endswith("M"):
        return max(1, int(value[:-1]) // 1024)
    return int(value)


def proof_access_status() -> dict:
    proc = subprocess.run(
        [sys.executable, str(TOOLS / "proof_access.py"), "status"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    try:
        doc = json.loads(proc.stdout)
    except json.JSONDecodeError:
        doc = {}
    return {
        "rc": proc.returncode,
        "locked": doc.get("locked"),
        "content_read": doc.get("content_read"),
    }


def exposure_lines() -> int:
    if not PROOF_LOG.is_file():
        return 0
    with PROOF_LOG.open("r", encoding="utf-8") as handle:
        return sum(1 for line in handle if line.strip())


def manifest_last(text: str, name: str) -> str | None:
    value = None
    prefix = name + "="
    for line in text.splitlines():
        if line.startswith(prefix):
            value = line[len(prefix) :]
    return value


def manifest_path_sha(value: str | None) -> tuple[str | None, str | None]:
    if not value:
        return None, None
    if " sha256=" in value:
        path, digest = value.rsplit(" sha256=", 1)
        return path, digest.strip().lower()
    return value, None


def parse_checked_verdict(text: str) -> dict[str, str]:
    matches = CHECKED_VERDICT_RE.findall(text)
    if not matches:
        return {}
    line = matches[-1]
    fields: dict[str, str] = {}
    for key in (
        "theorem",
        "conclusion_sha256",
        "answer_sha256",
        "object_sha256",
        "hyp",
        "frees",
        "source",
    ):
        m = re.search(rf"\b{key}=(\S+)", line)
        if m:
            fields[key] = m.group(1)
    m = re.search(r"\bmask=\[([^\]]+)\]", line)
    if m:
        fields["mask"] = ",".join(part.strip() for part in m.group(1).split(","))
    return fields


def parse_verdict_fields(text: str) -> dict[str, str]:
    matches = re.findall(r"^===VERDICT=== (.+)$", text, re.MULTILINE)
    if not matches:
        return {}
    fields = {}
    for part in matches[-1].split():
        if "=" in part:
            key, value = part.split("=", 1)
            fields[key] = value
    return fields


def read_gzip_or_text(path: Path, encoding: str | None) -> bytes:
    data = path.read_bytes()
    if (encoding or "").strip().lower() == "gzip":
        return gzip.decompress(data)
    return data


def static_scan_row(task: str, answer_text: str, query_text: str, symbols) -> dict:
    scanned = asc.scan_answer(task, answer_text, query_text, symbols)
    return {
        "status": scanned["status"],
        "unbound_identifiers": [
            item["name"] for item in scanned["unbound_identifiers"]
        ],
        "unbound_count": scanned["unbound_count"],
        "used_identifier_count": scanned["used_identifier_count"],
    }


def verify_observation(
    task: str,
    record: dict,
    answer_sha: str,
    statement_sha: str,
    expected_sha: str,
    object_sha: str,
) -> tuple[list[str], dict]:
    problems: list[str] = []
    archive: dict = {}
    theorem = task.rsplit(".", 1)[-1]
    if record.get("schema") != "bound-observation/v1":
        problems.append(f"observation-schema:{record.get('schema')!r}")
    if record.get("task") != task:
        problems.append(f"observation-task:{record.get('task')!r}")
    observation = record.get("observation") or {}
    verdict = record.get("verdict") or {}
    certificate = record.get("certificate") or {}
    statement = record.get("statement") or {}
    artifact = record.get("artifact") or {}
    adjudication = record.get("adjudication") or {}
    transcript = record.get("transcript") or {}

    if observation.get("status") != "checked":
        problems.append(f"observation-status:{observation.get('status')!r}")
    if observation.get("answer_sha256") != answer_sha:
        problems.append("observation-answer-sha-mismatch")
    if certificate.get("sha256") != answer_sha:
        problems.append("certificate-sha-mismatch")
    if statement.get("file_sha256") != statement_sha:
        problems.append("statement-file-sha-mismatch")
    if statement.get("expected_statement_sha256") != expected_sha:
        problems.append("statement-expected-sha-mismatch")
    if artifact.get("sha256") != object_sha:
        problems.append("artifact-sha-mismatch")
    if verdict.get("status") != "checked":
        problems.append(f"verdict-status:{verdict.get('status')!r}")
    if verdict.get("theorem") != theorem:
        problems.append(f"verdict-theorem:{verdict.get('theorem')!r}")
    if verdict.get("conclusion_sha256") != expected_sha:
        problems.append("verdict-conclusion-sha-mismatch")
    if verdict.get("object_sha256") != object_sha:
        problems.append("verdict-object-sha-mismatch")
    if verdict.get("nhyps") != 0 or verdict.get("nfrees") != 0:
        problems.append(
            f"verdict-not-closed:hyps={verdict.get('nhyps')}:frees={verdict.get('nfrees')}"
        )
    if verdict.get("axiom_mask_ids") != [1, 2, 3]:
        problems.append(f"verdict-mask:{verdict.get('axiom_mask_ids')!r}")

    recomputed_verdict = ce.verdict_identity(verdict)
    if not recomputed_verdict or verdict.get("sha256") != recomputed_verdict:
        problems.append("verdict-identity-mismatch")
    recomputed_observation = ce.observation_identity(observation)
    if not recomputed_observation or observation.get("sha256") != recomputed_observation:
        problems.append("observation-identity-mismatch")

    # Adjudication event (capture log, compressed in the committed tree).
    adj_path_raw = adjudication.get("path")
    if not isinstance(adj_path_raw, str) or not adj_path_raw:
        problems.append("adjudication-path-missing")
        capture_text = ""
    else:
        adj_path = resolve(adj_path_raw)
        if not adj_path.is_file():
            problems.append(f"adjudication-bytes-unavailable:{adj_path_raw}")
            capture_text = ""
        else:
            try:
                raw = read_gzip_or_text(adj_path, adjudication.get("encoding"))
            except (OSError, gzip.BadGzipFile, EOFError) as exc:
                problems.append(f"adjudication-unreadable:{exc}")
                raw = b""
            capture_text = raw.decode("utf-8", "replace")
            if raw and sha256_bytes(raw) != adjudication.get("sha256"):
                problems.append("adjudication-sha256-mismatch")
            if raw and adjudication.get("bytes") not in (None, len(raw)):
                problems.append("adjudication-bytes-mismatch")
            if capture_text and "mode=sealed" not in capture_text:
                problems.append("adjudication-not-sealed-mode")
            upstream = manifest_last(capture_text, "upstream_proof")
            if not upstream or "reachable=no" not in upstream or "read=no" not in upstream:
                problems.append("adjudication-upstream-proof-not-absent")
            if adjudication.get("answer_sha256") != answer_sha:
                problems.append("adjudication-answer-sha-mismatch")
            if adjudication.get("conclusion_sha256") != expected_sha:
                problems.append("adjudication-conclusion-sha-mismatch")
            if adjudication.get("object_sha256") != object_sha:
                problems.append("adjudication-object-sha-mismatch")
            if adjudication.get("statement_file_sha256") != statement_sha:
                problems.append("adjudication-statement-sha-mismatch")
            if adjudication.get("kernel_exit") != 0:
                problems.append(f"adjudication-kernel-exit:{adjudication.get('kernel_exit')}")
            if adjudication.get("adjudicator_exit") != 0:
                problems.append(
                    f"adjudication-adjudicator-exit:{adjudication.get('adjudicator_exit')}"
                )
            if "CheckedVerdict " not in capture_text:
                problems.append("adjudication-checked-verdict-missing")
            if not CHECKED_RE.search(capture_text):
                problems.append("adjudication-sealed-checked-line-missing")
            for name, expected_value in (
                ("answer_fed", answer_sha),
                ("object", object_sha),
                ("statement", statement_sha),
            ):
                _path, digest = manifest_path_sha(manifest_last(capture_text, name))
                if digest != expected_value:
                    problems.append(f"adjudication-manifest-{name}-sha-mismatch")
            if manifest_last(capture_text, "expected_statement_sha256") != expected_sha:
                problems.append("adjudication-manifest-expected-statement-mismatch")
            if manifest_last(capture_text, "expected_object_sha256") != object_sha:
                problems.append("adjudication-manifest-expected-object-mismatch")
            archive["capture_log"] = {
                "path": rel(adj_path),
                "encoding": adjudication.get("encoding"),
                "sha256": adjudication.get("sha256"),
            }

    # Captured transcript (verdict transcript, or the capture log itself for
    # the historical records that named it as the transcript).
    tr_path_raw = transcript.get("path")
    if not isinstance(tr_path_raw, str) or not tr_path_raw:
        problems.append("transcript-path-missing")
        transcript_text = ""
    else:
        tr_path = resolve(tr_path_raw)
        if not tr_path.is_file():
            problems.append(f"transcript-bytes-unavailable:{tr_path_raw}")
            transcript_text = ""
        else:
            try:
                raw_tr = read_gzip_or_text(tr_path, transcript.get("encoding"))
            except (OSError, gzip.BadGzipFile, EOFError) as exc:
                problems.append(f"transcript-unreadable:{exc}")
                raw_tr = b""
            transcript_text = raw_tr.decode("utf-8", "replace")
            if raw_tr and sha256_bytes(raw_tr) != transcript.get("sha256"):
                problems.append("transcript-sha256-mismatch")
            if raw_tr and transcript.get("bytes") not in (None, len(raw_tr)):
                problems.append("transcript-bytes-mismatch")
            parsed = parse_verdict_fields(transcript_text)
            if parsed.get("status") != "checked":
                problems.append(f"transcript-status:{parsed.get('status')!r}")
            if parsed.get("theorem") != theorem:
                problems.append(f"transcript-theorem:{parsed.get('theorem')!r}")
            if parsed.get("conclusion_sha256") != expected_sha:
                problems.append("transcript-conclusion-sha-mismatch")
            if parsed.get("object_sha256") != object_sha:
                problems.append("transcript-object-sha-mismatch")
            if parsed.get("hyp") != "0" or parsed.get("frees") != "0":
                problems.append(
                    f"transcript-not-closed:hyp={parsed.get('hyp')}:frees={parsed.get('frees')}"
                )
            if parsed.get("axiom_mask") != "1,2,3":
                problems.append(f"transcript-mask:{parsed.get('axiom_mask')!r}")
            archive["transcript"] = {
                "path": rel(tr_path),
                "encoding": transcript.get("encoding"),
                "sha256": transcript.get("sha256"),
            }

    return problems, archive


def verify_refusal(
    task: str,
    refusal: dict,
    static_row: dict,
    refusal_csv: dict[str, str] | None,
) -> tuple[list[str], dict]:
    problems: list[str] = []
    detail: dict = {
        "reason": refusal.get("reason", ""),
        "evidence_refusals": refusal_csv or {},
    }
    if refusal.get("status") != "refused":
        problems.append(f"refusal-status:{refusal.get('status')!r}")
    if refusal.get("task") != task:
        problems.append(f"refusal-task:{refusal.get('task')!r}")
    reason = refusal.get("reason") or ""
    if "capture-refused" not in reason:
        problems.append("refusal-not-capture-refused")
    observed = UNBOUND_RE.findall(reason)
    static_names = set(static_row["unbound_identifiers"])
    if not observed:
        problems.append("refusal-no-unbound-name")
    for name in observed:
        if name not in static_names:
            problems.append(f"refusal-unbound-name-not-in-static-scan:{name}")
    if static_row["status"] != "unbound":
        problems.append("refusal-row-static-scan-is-self-contained")
    if refusal_csv is None:
        problems.append("refusal-missing-from-evidence-refusals-csv")
    else:
        helper = (refusal_csv.get("helper") or "").strip()
        if helper and static_names and helper not in static_names:
            problems.append(f"refusal-csv-helper-not-in-static-scan:{helper}")
        if (refusal_csv.get("disposition") or "").strip() != "refused":
            problems.append("refusal-csv-disposition-not-refused")
    detail["unbound_observed"] = observed
    return problems, detail


def collect_rows(symbols: set[str]) -> dict:
    with COVERAGE.open(newline="", encoding="utf-8") as handle:
        coverage = list(csv.DictReader(handle))
    accepted = sorted(
        row["task"] for row in coverage if row.get("status") == "official_accepted"
    )
    expected = load_csv_by_task(EXPECTED)
    artifacts = load_csv_by_task(ARTIFACTS)
    refusals_csv = load_csv_by_task(REFUSALS_CSV)
    scanner_committed = {}
    if SCANNER_REPORT.is_file():
        doc = json.loads(SCANNER_REPORT.read_text(encoding="utf-8"))
        scanner_committed = {row["task"]: row for row in doc.get("rows", [])}

    rows: list[dict] = []
    for task in accepted:
        arch = task.split(".", 1)[0]
        theorem = task.rsplit(".", 1)[-1]
        d = observation_dir(task)
        answer_path = d / "answer.fed"
        statement_path = d / "statement.txt"
        answer_sha = sha256_file(answer_path)
        statement_sha = sha256_file(statement_path)
        answer_text = answer_path.read_text(encoding="utf-8", errors="replace")
        query_text = statement_path.read_text(encoding="utf-8", errors="replace")
        static_row = static_scan_row(task, answer_text, query_text, symbols)
        committed = scanner_committed.get(task)
        static_row["matches_committed_report"] = bool(
            committed
            and committed.get("status") == static_row["status"]
            and sorted(
                u.get("name") for u in committed.get("unbound_identifiers", [])
            )
            == sorted(static_row["unbound_identifiers"])
            and committed.get("answer_sha256") == answer_sha
            and committed.get("query_sha256") == statement_sha
        )
        expected_sha = (expected.get(task, {}).get("expected_statement_sha256") or "").lower()
        artifact_row = artifacts.get(task, {})
        object_path_raw = artifact_row.get("object_path", "")
        object_path = resolve(object_path_raw) if object_path_raw else None
        object_present = bool(object_path and object_path.is_file())
        object_actual_sha = sha256_file(object_path) if object_present else ""
        object_recorded_sha = (artifact_row.get("object_sha256") or "").lower()
        object_ok = bool(
            object_present
            and object_actual_sha == object_recorded_sha
            and "/proofs/" not in ("/" + object_path_raw)
            and "/ml_files/" not in ("/" + object_path_raw)
            and "/toplevel-thms/" not in ("/" + object_path_raw)
        )

        evidence: dict
        observation_path = d / "observation.json"
        refusal_path = d / "refusal.json"
        if observation_path.is_file():
            record = json.loads(observation_path.read_text(encoding="utf-8"))
            evidence_problems, archive = verify_observation(
                task,
                record,
                answer_sha,
                statement_sha,
                expected_sha,
                object_recorded_sha,
            )
            evidence = {
                "source": "observation",
                "status": "pass" if not evidence_problems else "invalid",
                "problems": evidence_problems,
                "stale_refusal_present": refusal_path.is_file(),
                "exposure": record.get("exposure"),
                "identity": (record.get("observation") or {}).get("identity"),
                "transcript_sha256": (record.get("transcript") or {}).get("sha256"),
                "archive": archive,
            }
        elif refusal_path.is_file():
            refusal = json.loads(refusal_path.read_text(encoding="utf-8"))
            evidence_problems, detail = verify_refusal(
                task, refusal, static_row, refusals_csv.get(task)
            )
            evidence = {
                "source": "refusal",
                "status": "fail" if not evidence_problems else "invalid",
                "problems": evidence_problems,
                **detail,
            }
        else:
            evidence = {
                "source": "none",
                "status": "none",
                "problems": ["no-committed-observation-or-refusal"],
            }

        if not object_ok:
            if evidence["status"] == "pass":
                evidence["status"] = "invalid"
            evidence["problems"].append("object-binding-unavailable-or-mismatch")
        if static_row["status"] == "unbound" and evidence["status"] == "pass":
            evidence["status"] = "invalid"
            evidence["problems"].append("unbound-static-scan-with-passing-observation")

        rows.append(
            {
                "task": task,
                "arch": arch,
                "theorem": theorem,
                "answer": {
                    "path": rel(answer_path),
                    "sha256": answer_sha,
                    "bytes": answer_path.stat().st_size,
                },
                "query": {
                    "path": rel(statement_path),
                    "sha256": statement_sha,
                    "bytes": statement_path.stat().st_size,
                },
                "object": {
                    "path": object_path_raw,
                    "recorded_sha256": object_recorded_sha,
                    "actual_sha256": object_actual_sha,
                    "present": object_present,
                    "matches": object_ok,
                },
                "expected_statement_sha256": expected_sha,
                "static_scan": static_row,
                "evidence": evidence,
                "replay": {
                    "status": "evidence-derived" if evidence["source"] != "none" else "unrun",
                    "result": (
                        "pass"
                        if evidence["status"] == "pass"
                        else "fail"
                        if evidence["status"] == "fail"
                        else "invalid"
                        if evidence["status"] == "invalid"
                        else "unrun"
                    ),
                    "blocker": "",
                },
            }
        )
    return {
        "schema": SCHEMA,
        "coverage_sha256": sha256_file(COVERAGE),
        "allowlist_sha256": sha256_file(ROOT / asc.ALLOWLIST_REL),
        "rows": rows,
    }


def gzip_deterministic(raw: bytes) -> bytes:
    import io

    buffer = io.BytesIO()
    with gzip.GzipFile(
        filename="", mode="wb", fileobj=buffer, compresslevel=9, mtime=0
    ) as handle:
        handle.write(raw)
    return buffer.getvalue()


def verify_replay_manifest(
    task: str,
    text: str,
    answer_sha: str,
    statement_sha: str,
    expected_sha: str,
    object_sha: str,
) -> tuple[list[str], dict]:
    problems: list[str] = []
    theorem = task.rsplit(".", 1)[-1]
    if "mode=sealed" not in text:
        problems.append("replay-not-sealed-mode")
    upstream = manifest_last(text, "upstream_proof")
    if not upstream or "reachable=no" not in upstream or "read=no" not in upstream:
        problems.append("replay-upstream-proof-not-absent")
    if "library_trust_guard:" not in text or "no-preloaded-image-marker" not in text:
        problems.append("replay-preloaded-image-guard-not-shown")
    if "verdict=allow" not in text:
        problems.append("replay-library-guard-not-allow")
    if "--allow-preloaded-image-dev-corpus" in text:
        problems.append("replay-preloaded-image-opt-in-present")
    for name, expected_value in (
        ("answer_fed", answer_sha),
        ("object", object_sha),
        ("statement", statement_sha),
    ):
        _path, digest = manifest_path_sha(manifest_last(text, name))
        if digest != expected_value:
            problems.append(f"replay-manifest-{name}-sha-mismatch")
    if manifest_last(text, "expected_statement_sha256") != expected_sha:
        problems.append("replay-manifest-expected-statement-mismatch")
    if manifest_last(text, "expected_object_sha256") != object_sha:
        problems.append("replay-manifest-expected-object-mismatch")
    checked = parse_checked_verdict(text)
    if not check_checked_verdict_fields(
        checked, task, theorem, answer_sha, expected_sha, object_sha
    ):
        problems.append("replay-checked-verdict-mismatch")
    if not CHECKED_RE.search(text):
        problems.append("replay-sealed-checked-line-missing")
    parsed = parse_verdict_fields(text)
    if (
        parsed.get("status") != "checked"
        or parsed.get("theorem") != theorem
        or parsed.get("conclusion_sha256") != expected_sha
        or parsed.get("object_sha256") != object_sha
        or parsed.get("hyp") != "0"
        or parsed.get("frees") != "0"
        or parsed.get("axiom_mask") != "1,2,3"
    ):
        problems.append("replay-transcript-verdict-mismatch")
    detail = {
        "mode_sealed": "mode=sealed" in text,
        "upstream_proof": upstream,
        "preloaded_image_guard": (
            "no-preloaded-image-marker" in text
            and "--allow-preloaded-image-dev-corpus" not in text
        ),
        "library": manifest_last(text, "library"),
        "library_source": manifest_last(text, "library_source"),
        "checked_verdict": checked,
        "manifest": {
            "object": manifest_last(text, "object"),
            "statement": manifest_last(text, "statement"),
            "answer_fed": manifest_last(text, "answer_fed"),
            "expected_statement_sha256": manifest_last(
                text, "expected_statement_sha256"
            ),
            "expected_object_sha256": manifest_last(
                text, "expected_object_sha256"
            ),
        },
    }
    return problems, detail


def check_checked_verdict_fields(
    fields: dict[str, str],
    task: str,
    theorem: str,
    answer_sha: str,
    expected_sha: str,
    object_sha: str,
) -> bool:
    return (
        fields.get("theorem") == theorem
        and fields.get("conclusion_sha256") == expected_sha
        and fields.get("answer_sha256") == answer_sha
        and fields.get("object_sha256") == object_sha
        and fields.get("hyp") == "0"
        and fields.get("frees") == "0"
        and fields.get("mask") == "1,2,3"
        and fields.get("source") == task
    )


def replay_one(task: str, row: dict, cap: str, timeout: int) -> dict:
    arch = row["arch"]
    answer_path = resolve(row["answer"]["path"])
    statement_path = resolve(row["query"]["path"])
    workdir = WORK_ROOT / slug(task)
    if workdir.exists():
        shutil.rmtree(workdir)
    workdir.mkdir(parents=True, exist_ok=True)
    command = [
        str(SEALED_CAPTURE),
        "--task",
        task,
        "--arch",
        arch,
        "--statement",
        str(statement_path),
        "--library-dir",
        str(LIBRARY_DIR),
        "--answer",
        str(answer_path),
        "--cap",
        cap,
        "--timeout",
        str(timeout),
        "--workdir",
        str(workdir),
    ]
    extra = HELPER_MODULE.get(task)
    if extra:
        command += ["--extra-module", extra]
    free_lines, available = free_g()
    exposure_before = exposure_lines()
    started = time.monotonic()
    timed_out = False
    if available is None or available < 3 * cap_gb(cap):
        elapsed = 0.0
        rc = None
        log_text = ""
        blocker = (
            f"insufficient-memory:available={available}G:cap={cap}:"
            f"need>={3 * cap_gb(cap)}G"
        )
    else:
        try:
            proc = subprocess.run(
                command,
                cwd=ROOT,
                capture_output=True,
                timeout=timeout + 300,
                check=False,
            )
            rc = proc.returncode
            log_bytes = proc.stdout + proc.stderr
        except subprocess.TimeoutExpired as exc:
            timed_out = True
            rc = 124
            log_bytes = (exc.stdout or b"") + (exc.stderr or b"")
        elapsed = time.monotonic() - started
        log_text = log_bytes.decode("utf-8", "replace")
        blocker = ""
    exposure_after = exposure_lines()
    free_after, available_after = free_g()

    LOGS_DIR.mkdir(parents=True, exist_ok=True)
    log_raw = log_text.encode("utf-8")
    log_gz = gzip_deterministic(log_raw)
    log_path = LOGS_DIR / f"{slug(task)}.log.gz"
    log_path.write_bytes(log_gz)

    cap_matches = CAP_RE.findall(log_text)
    peaks = [
        {
            "group": group,
            "rc": int(mrc),
            "sampled_group_peak_rss_kb": int(sampled),
            "max_process_vmhwm_kb": int(hwm),
            "elapsed_s": float(secs),
        }
        for group, mrc, sampled, hwm, secs in cap_matches
    ]
    last_peak = peaks[-1] if peaks else None

    manifest_problems, manifest_detail = verify_replay_manifest(
        task,
        log_text,
        row["answer"]["sha256"],
        row["query"]["sha256"],
        row["expected_statement_sha256"],
        row["object"]["actual_sha256"],
    )
    unbound_names = sorted(set(UNBOUND_RE.findall(log_text)))
    if blocker:
        result = "blocked"
        failure_class = "blocked"
    elif timed_out or "cap.sh: TIMEOUT" in log_text:
        result = "timeout"
        failure_class = "timeout"
    elif rc != 0 and unbound_names:
        result = "unbound"
        failure_class = "unbound-proof-local"
    elif rc != 0 and (
        "Out_of_memory" in log_text
        or "Cannot allocate memory" in log_text
        or "Fatal error: exception Out_of_memory" in log_text
    ):
        result = "capped"
        failure_class = "memory-cap"
    elif rc == 0 and not manifest_problems:
        result = "pass"
        failure_class = ""
    elif rc == 0:
        result = "fail"
        failure_class = "verification-mismatch"
    else:
        result = "fail"
        failure_class = "capture-failed"

    tail = "\n".join(log_text.strip().splitlines()[-8:])
    return {
        "status": "replay-verified",
        "result": result,
        "failure_class": failure_class,
        "failure_detail": "" if result == "pass" else tail,
        "blocker": blocker,
        "command": command,
        "extra_module": extra,
        "cap": cap,
        "timeout_s": timeout,
        "free_g_before": free_lines,
        "available_g_before": available,
        "free_g_after": free_after,
        "available_g_after": available_after,
        "exposure_lines_before": exposure_before,
        "exposure_lines_after": exposure_after,
        "exposure_log_unchanged": exposure_before == exposure_after,
        "elapsed_s": round(elapsed, 3),
        "returncode": rc,
        "timed_out": timed_out,
        "unbound_names": unbound_names,
        "cap_runs": peaks,
        "peak": last_peak,
        "manifest_verification": manifest_detail,
        "manifest_problems": manifest_problems,
        "log": {
            "path": rel(log_path),
            "bytes_compressed": len(log_gz),
            "sha256_compressed": sha256_bytes(log_gz),
            "bytes_uncompressed": len(log_raw),
            "sha256_uncompressed": sha256_bytes(log_raw),
        },
    }


def apply_outcomes(doc: dict) -> None:
    rows = doc["rows"]
    summary = {
        "accepted_rows": len(rows),
        "static_scanned_rows": sum(1 for r in rows if r["static_scan"]["status"] != "none"),
        "static_self_contained_rows": sum(
            1 for r in rows if r["static_scan"]["status"] == "self_contained"
        ),
        "static_unbound_rows": sum(
            1 for r in rows if r["static_scan"]["status"] == "unbound"
        ),
        "static_committed_report_matches": sum(
            1 for r in rows if r["static_scan"].get("matches_committed_report")
        ),
        "evidence_observation_pass_rows": sum(
            1
            for r in rows
            if r["evidence"]["source"] == "observation"
            and r["evidence"]["status"] == "pass"
        ),
        "evidence_refusal_fail_rows": sum(
            1
            for r in rows
            if r["evidence"]["source"] == "refusal"
            and r["evidence"]["status"] == "fail"
        ),
        "evidence_invalid_rows": sum(
            1 for r in rows if r["evidence"]["status"] == "invalid"
        ),
        "evidence_none_rows": sum(
            1 for r in rows if r["evidence"]["status"] == "none"
        ),
        "replay_verified_rows": sum(
            1 for r in rows if r["replay"]["status"] == "replay-verified"
        ),
        "replay_verified_pass_rows": sum(
            1
            for r in rows
            if r["replay"]["status"] == "replay-verified"
            and r["replay"]["result"] == "pass"
        ),
        "replay_verified_fail_rows": sum(
            1
            for r in rows
            if r["replay"]["status"] == "replay-verified"
            and r["replay"]["result"] not in ("pass", "blocked")
        ),
        "replay_verified_blocked_rows": sum(
            1
            for r in rows
            if r["replay"]["status"] == "replay-verified"
            and r["replay"]["result"] == "blocked"
        ),
        "evidence_derived_rows": sum(
            1 for r in rows if r["replay"]["status"] == "evidence-derived"
        ),
        "unrun_rows": sum(1 for r in rows if r["replay"]["status"] == "unrun"),
        "overall_pass_rows": sum(
            1
            for r in rows
            if (
                r["replay"]["status"] == "replay-verified"
                and r["replay"]["result"] == "pass"
            )
            or (
                r["replay"]["status"] != "replay-verified"
                and r["evidence"]["status"] == "pass"
            )
        ),
        "overall_fail_rows": sum(
            1
            for r in rows
            if (
                r["replay"]["status"] == "replay-verified"
                and r["replay"]["result"] not in ("pass", "blocked")
            )
            or (
                r["replay"]["status"] != "replay-verified"
                and r["evidence"]["status"] in ("fail", "invalid")
            )
        ),
    }
    unbound_review = []
    for row in rows:
        if row["static_scan"]["status"] != "unbound":
            continue
        evidence = row["evidence"]
        unbound_review.append(
            {
                "task": row["task"],
                "unbound_identifiers": row["static_scan"]["unbound_identifiers"],
                "answer_sha256": row["answer"]["sha256"],
                "query_sha256": row["query"]["sha256"],
                "object_sha256": row["object"]["recorded_sha256"],
                "evidence_status": evidence["status"],
                "refusal_reason": evidence.get("reason", ""),
                "evidence_refusals_helper": (
                    evidence.get("evidence_refusals", {}) or {}
                ).get("helper", ""),
                "evidence_refusals_class": (
                    evidence.get("evidence_refusals", {}) or {}
                ).get("class", ""),
                "evidence_refusals_disposition": (
                    evidence.get("evidence_refusals", {}) or {}
                ).get("disposition", ""),
                "action": "repair-or-removal-review; not auto-deleted; coverage unchanged",
            }
        )
    doc["summary"] = summary
    doc["unbound_review"] = unbound_review
    doc["replay_verified_rows"] = sorted(
        r["task"] for r in rows if r["replay"]["status"] == "replay-verified"
    )


def render_markdown(doc: dict) -> str:
    s = doc["summary"]
    lines = [
        "# No-prefix sealed replay and self-containment matrix (T11.118.2)",
        "",
        "Generated by `tools/self_containment_replay.py` from committed answer/query/",
        "object bytes, committed observations/refusals and real no-prefix sealed",
        "replays. No proof file is read.",
        "",
        f"- schema: `{doc['schema']}`",
        f"- coverage sha256: `{doc['coverage_sha256']}`",
        f"- allowlist sha256: `{doc['allowlist_sha256']}`",
        f"- accepted rows: **{s['accepted_rows']}**",
        f"- static scanner: self-contained **{s['static_self_contained_rows']}**, "
        f"unbound **{s['static_unbound_rows']}**, committed-report matches "
        f"**{s['static_committed_report_matches']}**",
        f"- committed evidence: observation-pass **{s['evidence_observation_pass_rows']}**, "
        f"refusal-fail **{s['evidence_refusal_fail_rows']}**, invalid "
        f"**{s['evidence_invalid_rows']}**, none **{s['evidence_none_rows']}**",
        f"- real replay: replay-verified **{s['replay_verified_rows']}** "
        f"(pass **{s['replay_verified_pass_rows']}**, fail/unbound **{s['replay_verified_fail_rows']}**, "
        f"blocked **{s['replay_verified_blocked_rows']}**), evidence-derived "
        f"**{s['evidence_derived_rows']}**, unrun **{s['unrun_rows']}**",
        f"- overall: pass **{s['overall_pass_rows']}**, fail **{s['overall_fail_rows']}**",
        "",
        "## Replay runs (real no-prefix sealed captures)",
        "",
        "| task | result | rc | elapsed s | cap | peak VmHWM kB | log sha256 |",
        "|---|---|---:|---:|---|---:|---|",
    ]
    for row in doc["rows"]:
        replay = row["replay"]
        if replay.get("status") != "replay-verified":
            continue
        peak = replay.get("peak") or {}
        log_info = replay.get("log") or {}
        lines.append(
            f"| `{row['task']}` | {replay['result']} | {replay.get('returncode')} | "
            f"{replay.get('elapsed_s')} | {replay.get('cap')} | "
            f"{peak.get('max_process_vmhwm_kb', '—')} | "
            f"`{log_info.get('sha256_compressed', '—')}` |"
        )
    lines += [
        "",
        "## Static self-containment results",
        "",
        "| status | rows |",
        "|---|---:|",
        f"| self_contained | {s['static_self_contained_rows']} |",
        f"| unbound | {s['static_unbound_rows']} |",
        "",
        "## Unbound / failing rows for repair or removal review (not deleted)",
        "",
        "| task | unbound identifiers | refusal evidence | action |",
        "|---|---|---|---|",
    ]
    for item in doc["unbound_review"]:
        names = ", ".join(f"`{n}`" for n in item["unbound_identifiers"])
        lines.append(
            f"| `{item['task']}` | {names} | {item['evidence_status']} | "
            f"{item['action']} |"
        )
    lines += [
        "",
        "## Per-row matrix",
        "",
        "| task | static | evidence | replay | result | answer sha256 | query sha256 | object sha256 |",
        "|---|---|---|---|---|---|---|---|",
    ]
    for row in doc["rows"]:
        lines.append(
            f"| `{row['task']}` | {row['static_scan']['status']} | "
            f"{row['evidence']['source']}:{row['evidence']['status']} | "
            f"{row['replay']['status']} | {row['replay']['result']} | "
            f"`{row['answer']['sha256']}` | `{row['query']['sha256']}` | "
            f"`{row['object']['recorded_sha256']}` |"
        )
    lines += [
        "",
        "## Method and limits",
        "",
        "- Static scan: `tools/answer_self_containment.py` over committed",
        "  `answer.fed` and `statement.txt`, against the committed allowlist.",
        "- Evidence-derived rows verify the committed `observation.json` capture log",
        "  and transcript bytes, CheckedVerdict, manifest answer/query/object/expected",
        "  identities, sealed mode and `upstream_proof=... reachable=no read=no`;",
        "  refusal rows verify the committed sealed refusal's `Unbound value` name",
        "  against the static scan and `evidence-refusals.csv`.",
        "- Replay-verified rows were run sequentially through",
        "  `tools/sealed_capture.sh` with a fresh workdir, no prefix, no",
        "  `--allow-preloaded-image-dev-corpus`, proof tree locked, exposure log",
        "  count unchanged, and the recorded cap/timeout.",
        "- Rows outside the replay-verified subset remain evidence-derived from the",
        "  committed no-prefix sealed observation/refusal bytes; they were not",
        "  re-executed in this bounded audit.",
        "",
    ]
    return "\n".join(lines)


def build_report(
    replay_tasks: list[str],
    cap: str,
    timeout: int,
    symbols: set[str] | None = None,
) -> dict:
    if symbols is None:
        symbols, _cfg = asc.load_allowlist_cached(ROOT)
    doc = collect_rows(symbols)
    by_task = {row["task"]: row for row in doc["rows"]}
    proof_before = proof_access_status()
    exposure_before = exposure_lines()
    free_lines_before, available_before = free_g()
    replay_tasks = list(dict.fromkeys(replay_tasks))
    for task in replay_tasks:
        if task not in by_task:
            raise SystemExit(f"self_containment_replay: not an accepted row: {task}")
        row = by_task[task]
        row["replay"] = replay_one(task, row, cap, timeout)
    proof_after = proof_access_status()
    exposure_after = exposure_lines()
    free_lines_after, available_after = free_g()
    doc["environment"] = {
        "cap": cap,
        "timeout_s": timeout,
        "free_g_before": free_lines_before,
        "available_g_before": available_before,
        "free_g_after": free_lines_after,
        "available_g_after": available_after,
        "proof_access_before": proof_before,
        "proof_access_after": proof_after,
        "exposure_lines_before": exposure_before,
        "exposure_lines_after": exposure_after,
        "exposure_log_unchanged": exposure_before == exposure_after,
        "preloaded_image_allowed": False,
        "no_prefix": True,
        "human_proof_files_read": False,
    }
    apply_outcomes(doc)
    doc["environment_ok"] = bool(
        proof_before.get("locked") is True
        and proof_before.get("content_read") is False
        and proof_after.get("locked") is True
        and proof_after.get("content_read") is False
        and exposure_before == exposure_after
    )
    return doc


def check_committed() -> int:
    if not REPORT_JSON.is_file() or not REPORT_MD.is_file():
        print("self_containment_replay: REFUSED: committed report missing", file=sys.stderr)
        return 2
    committed = json.loads(REPORT_JSON.read_text(encoding="utf-8"))
    symbols, _cfg = asc.load_allowlist_cached(ROOT)
    fresh = collect_rows(symbols)
    fresh_by = {row["task"]: row for row in fresh["rows"]}
    drift: list[str] = []
    if committed.get("schema") != SCHEMA:
        drift.append("schema")
    if committed.get("coverage_sha256") != fresh["coverage_sha256"]:
        drift.append("coverage_sha256")
    if committed.get("allowlist_sha256") != fresh["allowlist_sha256"]:
        drift.append("allowlist_sha256")
    committed_rows = {row["task"]: row for row in committed.get("rows", [])}
    if set(committed_rows) != set(fresh_by):
        drift.append("row-set")
    for task in sorted(set(committed_rows) & set(fresh_by)):
        c = committed_rows[task]
        f = fresh_by[task]
        for field in (
            "answer",
            "query",
            "object",
            "expected_statement_sha256",
            "static_scan",
            "evidence",
        ):
            if c.get(field) != f.get(field):
                drift.append(f"{task}:{field}")
        replay = c.get("replay") or {}
        if replay.get("status") == "replay-verified":
            log_info = replay.get("log") or {}
            log_path = resolve(log_info.get("path", ""))
            if not log_info.get("path") or not log_path.is_file():
                drift.append(f"{task}:replay-log-missing")
            else:
                data = log_path.read_bytes()
                if sha256_bytes(data) != log_info.get("sha256_compressed"):
                    drift.append(f"{task}:replay-log-sha-mismatch")
                try:
                    text = gzip.decompress(data).decode("utf-8", "replace")
                except (OSError, gzip.BadGzipFile, EOFError):
                    text = ""
                result = replay.get("result")
                if result == "pass":
                    if not CHECKED_RE.search(text) or f"answer_sha256={f['answer']['sha256']}" not in text:
                        drift.append(f"{task}:replay-log-pass-mismatch")
                elif result == "unbound":
                    if not UNBOUND_RE.search(text):
                        drift.append(f"{task}:replay-log-unbound-mismatch")
                if replay.get("exposure_log_unchanged") is not True:
                    drift.append(f"{task}:replay-exposure-changed")
        elif replay.get("status") != "evidence-derived":
            if replay.get("status") != "unrun":
                drift.append(f"{task}:replay-status:{replay.get('status')}")
    env = committed.get("environment") or {}
    if env.get("exposure_log_unchanged") is not True or env.get("preloaded_image_allowed"):
        drift.append("environment")
    if committed.get("environment_ok") is not True:
        drift.append("environment_ok")
    expected_md = render_markdown(committed)
    if committed.get("rows") and REPORT_MD.read_text(encoding="utf-8") != expected_md:
        drift.append("markdown")
    if drift:
        print("self_containment_replay: DRIFT: " + ", ".join(drift[:10]), file=sys.stderr)
        return 1
    s = committed["summary"]
    print(
        "self_containment_replay: OK "
        f"accepted={s['accepted_rows']} self_contained={s['static_self_contained_rows']} "
        f"unbound={s['static_unbound_rows']} replay_verified={s['replay_verified_rows']} "
        f"evidence_derived={s['evidence_derived_rows']} unrun={s['unrun_rows']} "
        f"overall_pass={s['overall_pass_rows']} overall_fail={s['overall_fail_rows']}"
    )
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="write JSON and Markdown reports")
    parser.add_argument("--check", action="store_true", help="verify committed report freshness")
    parser.add_argument("--replay-task", action="append", default=[])
    parser.add_argument("--replay-tasks-file")
    parser.add_argument("--cap", default="16G")
    parser.add_argument("--timeout", type=int, default=1800)
    parser.add_argument("--json", default=str(REPORT_JSON))
    parser.add_argument("--md", default=str(REPORT_MD))
    args = parser.parse_args(argv)

    if args.check:
        return check_committed()
    replay_tasks = list(args.replay_task)
    if args.replay_tasks_file:
        with open(args.replay_tasks_file, "r", encoding="utf-8") as handle:
            replay_tasks += [
                line.strip()
                for line in handle
                if line.strip() and not line.lstrip().startswith("#")
            ]
    if args.write:
        if not replay_tasks and REPORT_JSON.is_file():
            parser.error("--write with no --replay-task would drop committed replay rows")
        doc = build_report(replay_tasks, args.cap, args.timeout)
        json_text = json.dumps(doc, indent=1, sort_keys=True) + "\n"
        md_text = render_markdown(doc)
        Path(args.json).write_text(json_text, encoding="utf-8")
        Path(args.md).write_text(md_text, encoding="utf-8")
        s = doc["summary"]
        print(
            f"self_containment_replay: wrote {args.json} ({len(json_text.encode('utf-8'))} bytes), "
            f"{args.md} ({len(md_text.encode('utf-8'))} bytes); "
            f"accepted={s['accepted_rows']} self_contained={s['static_self_contained_rows']} "
            f"unbound={s['static_unbound_rows']} replay_verified={s['replay_verified_rows']} "
            f"evidence_derived={s['evidence_derived_rows']} unrun={s['unrun_rows']}"
        )
        return 0
    doc = build_report(replay_tasks, args.cap, args.timeout)
    s = doc["summary"]
    print(
        f"self_containment_replay: accepted={s['accepted_rows']} "
        f"self_contained={s['static_self_contained_rows']} "
        f"unbound={s['static_unbound_rows']} evidence_pass={s['evidence_observation_pass_rows']} "
        f"evidence_fail={s['evidence_refusal_fail_rows']} "
        f"invalid={s['evidence_invalid_rows']} replay_verified={s['replay_verified_rows']}"
    )
    return 0 if s["evidence_invalid_rows"] == 0 and s["unrun_rows"] == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
