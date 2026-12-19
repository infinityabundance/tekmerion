#!/usr/bin/env python3
"""Kernel attempt ledger for sealed captures (T11.118.7).

Every kernel attempt is recorded, including a failed attempt that was followed
by a constructor retry.  The ledger is a JSON document with schema
``tekmerion.kernel-attempt-ledger/v1``.  Each attempt carries:

    attempt_index, constructor, default_constructor, explicit_constructor,
    switch_kind (default | automatic_retry | manual_switch), switch_reason,
    automatic_retry, manual_switch, hand_choice, hand_choice_kind,
    status (failed | passing | unknown), kernel_rc, adjudicator_rc, reason,
    transcript, transcript_sha256, transcript_bytes, transcript_retained

The x86 constructor dispatch is structural and generic: when no explicit
``--exec-ctor`` was supplied and an x86 transcript contains the
``can't find `bytes_loaded`` failure signature, the capture retries once with
``X86_MK_CORE_EXEC_RULE``.  The retry is labelled ``automatic_retry``.  An
explicit override that differs from the architecture default is labelled
``manual_switch`` and is counted as a hand choice (``hand_choice=true``,
``hand_choice_kind=exec-ctor-manual-switch``); the validator refuses a manual
switch whose hand-choice accounting is missing.  No task id, register name,
modulus or proof name is consulted.

Failed attempts also carry a bounded ``failure_information`` object (T11.117.10)
with a generic ``failure_class`` and the SHA-256, byte count and line count of a
deterministic bounded failure-message excerpt, plus a ``message_truncated``
flag.  Raw transcripts are never copied into the ledger; the existing
transcript path/digest/retention fields are unchanged.  An optional positive
integer ``attempt_budget`` may be recorded on the ledger; when present, a new
attempt that would exceed it is refused and the final outcome may be
``exhausted``.  Existing v1 ledgers without budget or failure information keep
validating.

Usage:

    python3 tools/attempt_ledger.py init --ledger FILE --task T --arch A \
        --default-constructor C [--attempt-budget N]
    python3 tools/attempt_ledger.py record --ledger FILE ... --transcript FILE
    python3 tools/attempt_ledger.py finalize --ledger FILE --outcome checked ...
    python3 tools/attempt_ledger.py validate --ledger FILE [--expect-outcome checked]
    python3 tools/attempt_ledger.py summary --ledger FILE
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import sys
import tempfile

SCHEMA = "tekmerion.kernel-attempt-ledger/v1"
SWITCH_KINDS = ("default", "automatic_retry", "manual_switch")
STATUSES = ("failed", "passing", "unknown")
OUTCOMES = ("incomplete", "checked", "refused", "exhausted")
FAILURE_CLASSES = (
    "structural_signature",
    "tactic_exception",
    "adjudicator_rejection",
    "process_failure",
    "other",
)
MAX_FAILURE_MESSAGE_BYTES = 4096
MAX_FAILURE_MESSAGE_LINES = 64
FAILURE_INFORMATION_KEYS = (
    "failure_class",
    "message_sha256",
    "message_bytes",
    "message_lines",
    "message_truncated",
)
TACTIC_EXCEPTION_RE = re.compile(r"tactic\s*exception|tacticexception", re.IGNORECASE)
PROCESS_FAILURE_RE = re.compile(
    r"processfailed|allocation failure|cap\.sh:.*rc=|cap fired|timeout|timed out|"
    r"compile fail|link fail|launch error|exec format|segmentation fault|core dumped|"
    r"out of memory|aborted",
    re.IGNORECASE,
)
ADJUDICATOR_REJECTION_RE = re.compile(
    r"adjudicator[-_ ]?(?:rejected|rejection)|adjudication rejected|adjudicator rc|"
    r"rejection:",
    re.IGNORECASE,
)
FAILURE_LINE_RE = re.compile(
    r"tacticexception|tactic\s*exception|processfailed|failure|failed|exception|"
    r"error|refused|reject|cap(?:\.sh)?:|traceback|timeout|out of memory|abort|"
    r"bytes_loaded|missing|mismatch",
    re.IGNORECASE,
)
DEFAULT_CONSTRUCTORS = {
    "arm": "ARM_MK_EXEC_RULE",
    "x86": "X86_MK_EXEC_RULE",
}
VALID_CONSTRUCTORS = {
    "arm": {"ARM_MK_EXEC_RULE"},
    "x86": {"X86_MK_EXEC_RULE", "X86_MK_CORE_EXEC_RULE"},
}
AUTOMATIC_RETRY_CONSTRUCTORS = {"x86": "X86_MK_CORE_EXEC_RULE"}
STRUCTURAL_MISMATCH_RE = re.compile(r"can['\u2019]?t find [^\r\n]*bytes_loaded", re.IGNORECASE)
REASON_STRUCTURAL_MISMATCH = "bytes_loaded-constructor-mismatch"
REASON_ADJUDICATED_CHECKED = "adjudicated-checked"
HAND_CHOICE_KIND = "exec-ctor-manual-switch"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: str) -> str:
    with open(path, "rb") as handle:
        return sha256_bytes(handle.read())


def is_structural_mismatch(text: str) -> bool:
    """True when a transcript shows the generic bytes_loaded constructor mismatch.

    The signature is structural: it does not name a task, register, modulus or
    proof.  The same failure text appears for every x86 task whose step rule is
    built with the other constructor.
    """
    return bool(STRUCTURAL_MISMATCH_RE.search(text or ""))


def transcript_reason(text: str, kernel_rc: int) -> str:
    if is_structural_mismatch(text):
        return REASON_STRUCTURAL_MISMATCH
    return f"kernel-exit-{int(kernel_rc)}"


def initial_status(text: str, kernel_rc: int) -> str:
    if is_structural_mismatch(text) or int(kernel_rc) != 0:
        return "failed"
    return "unknown"


def _count_message_lines(data: bytes) -> int:
    if not data:
        return 0
    return data.count(b"\n") + (0 if data.endswith(b"\n") else 1)


def _bounded_failure_message(raw_text: str, failure_class: str) -> tuple[bytes, bool]:
    """Return a deterministic bounded failure-message excerpt as UTF-8 bytes.

    The excerpt is derived only from failure-signature lines (or a bounded tail
    when no signature matches), capped by both line count and byte count.  It is
    never the full transcript, and no transcript text is stored in the ledger.
    """
    lines = (raw_text or "").splitlines()
    truncated = False
    if failure_class == "structural_signature":
        selected = [line for line in lines if STRUCTURAL_MISMATCH_RE.search(line)]
        if not selected:
            selected = [line for line in lines if FAILURE_LINE_RE.search(line)]
    else:
        selected = [line for line in lines if FAILURE_LINE_RE.search(line)]
    if not selected:
        if len(lines) > MAX_FAILURE_MESSAGE_LINES:
            truncated = True
        selected = lines[-MAX_FAILURE_MESSAGE_LINES:]
        if not selected:
            return b"", False
    elif len(selected) > MAX_FAILURE_MESSAGE_LINES:
        selected = selected[:MAX_FAILURE_MESSAGE_LINES]
        truncated = True
    data = ("\n".join(selected) + "\n").encode("utf-8")
    if len(data) > MAX_FAILURE_MESSAGE_BYTES:
        data = data[:MAX_FAILURE_MESSAGE_BYTES]
        truncated = True
    return data, truncated


def classify_failure(
    *,
    text: str = "",
    reason: str = "",
    kernel_rc: int = 0,
    adjudicator_rc: int | None = None,
) -> str:
    """Map failure evidence to one generic, task-agnostic class."""
    haystack = f"{reason}\n{text}"
    if is_structural_mismatch(text) or "bytes_loaded" in reason or "bytes-loaded" in reason:
        return "structural_signature"
    if TACTIC_EXCEPTION_RE.search(haystack):
        return "tactic_exception"
    if (
        isinstance(kernel_rc, int)
        and not isinstance(kernel_rc, bool)
        and kernel_rc != 0
    ) or PROCESS_FAILURE_RE.search(haystack):
        return "process_failure"
    if (
        isinstance(adjudicator_rc, int)
        and not isinstance(adjudicator_rc, bool)
        and adjudicator_rc != 0
    ) or ADJUDICATOR_REJECTION_RE.search(haystack):
        return "adjudicator_rejection"
    return "other"


def build_failure_information(
    *,
    text: str = "",
    reason: str = "",
    kernel_rc: int = 0,
    adjudicator_rc: int | None = None,
    failure_class: str | None = None,
) -> dict:
    """Build the bounded failure-information object for one failed attempt."""
    cls = failure_class or classify_failure(
        text=text,
        reason=reason,
        kernel_rc=kernel_rc,
        adjudicator_rc=adjudicator_rc,
    )
    if cls not in FAILURE_CLASSES:
        cls = "other"
    data, truncated = _bounded_failure_message(text, cls)
    return {
        "failure_class": cls,
        "message_sha256": sha256_bytes(data),
        "message_bytes": len(data),
        "message_lines": _count_message_lines(data),
        "message_truncated": bool(truncated),
    }


def validate_failure_information(
    info,
    *,
    transcript_raw: bytes | None = None,
) -> list[str]:
    """Validate a failure-information object; recompute from transcript if given."""
    if not isinstance(info, dict):
        return ["failure-information-not-an-object"]
    problems: list[str] = []
    for key in sorted(info):
        if key not in FAILURE_INFORMATION_KEYS:
            problems.append(f"failure-information-unbounded-or-unknown-field:{key}")
    failure_class = info.get("failure_class")
    if failure_class not in FAILURE_CLASSES:
        problems.append(f"failure-information-class:{failure_class!r}")
    message_sha = info.get("message_sha256")
    if not isinstance(message_sha, str) or not re.fullmatch(
        r"[0-9a-f]{64}", message_sha.strip().lower()
    ):
        problems.append("failure-information-message-sha256-malformed")
    message_bytes = info.get("message_bytes")
    if not _is_int(message_bytes) or message_bytes < 0:
        problems.append(f"failure-information-message-bytes:{message_bytes!r}")
    elif message_bytes > MAX_FAILURE_MESSAGE_BYTES:
        problems.append(
            "failure-information-message-bytes-unbounded:"
            f"{message_bytes}>{MAX_FAILURE_MESSAGE_BYTES}"
        )
    message_lines = info.get("message_lines")
    if not _is_int(message_lines) or message_lines < 0:
        problems.append(f"failure-information-message-lines:{message_lines!r}")
    elif message_lines > MAX_FAILURE_MESSAGE_LINES:
        problems.append(
            "failure-information-message-lines-unbounded:"
            f"{message_lines}>{MAX_FAILURE_MESSAGE_LINES}"
        )
    truncated = info.get("message_truncated")
    if not isinstance(truncated, bool):
        problems.append("failure-information-message-truncated-not-a-boolean")
    if transcript_raw is not None and isinstance(failure_class, str) and failure_class in FAILURE_CLASSES:
        text = transcript_raw.decode("utf-8", "replace")
        data, expected_truncated = _bounded_failure_message(text, failure_class)
        expected_sha = sha256_bytes(data)
        expected_bytes = len(data)
        expected_lines = _count_message_lines(data)
        if isinstance(message_sha, str) and message_sha.strip().lower() != expected_sha:
            problems.append(
                "failure-information-message-sha256-mismatch:"
                f"recorded={message_sha}:actual={expected_sha}"
            )
        if _is_int(message_bytes) and message_bytes != expected_bytes:
            problems.append(
                "failure-information-message-bytes-mismatch:"
                f"recorded={message_bytes}:actual={expected_bytes}"
            )
        if _is_int(message_lines) and message_lines != expected_lines:
            problems.append(
                "failure-information-message-lines-mismatch:"
                f"recorded={message_lines}:actual={expected_lines}"
            )
        if isinstance(truncated, bool) and truncated != expected_truncated:
            problems.append(
                "failure-information-message-truncated-mismatch:"
                f"recorded={truncated}:actual={expected_truncated}"
            )
    return problems


def _validate_budget_value(value) -> int:
    if isinstance(value, bool) or not isinstance(value, int) or value < 1:
        raise ValueError(f"invalid-attempt-budget:{value!r}")
    return value


def classify_switch(
    arch: str,
    default_constructor: str,
    constructor: str,
    *,
    switch_kind: str | None = None,
    explicit_constructor: bool = False,
    hand_choice: bool | None = None,
) -> dict:
    """Classify how an attempt's constructor relates to the default.

    Returns the switch fields shared by the ledger attempt and the construction
    record attempt accounting.  A manual switch is a hand choice by definition;
    asking for ``manual_switch`` with ``hand_choice=False`` is refused rather
    than silently recorded without accounting.
    """
    if arch not in DEFAULT_CONSTRUCTORS:
        raise ValueError(f"unsupported-arch:{arch}")
    if default_constructor != DEFAULT_CONSTRUCTORS[arch]:
        raise ValueError(
            f"default-constructor-mismatch:{default_constructor}:expected={DEFAULT_CONSTRUCTORS[arch]}"
        )
    if constructor not in VALID_CONSTRUCTORS[arch]:
        raise ValueError(f"invalid-constructor-for-{arch}:{constructor}")
    if switch_kind is None:
        if constructor != default_constructor:
            switch_kind = "manual_switch" if explicit_constructor else "automatic_retry"
        else:
            switch_kind = "default"
    if switch_kind not in SWITCH_KINDS:
        raise ValueError(f"invalid-switch-kind:{switch_kind}")
    if switch_kind == "automatic_retry":
        expected = AUTOMATIC_RETRY_CONSTRUCTORS.get(arch)
        if expected is None or constructor != expected:
            raise ValueError(
                f"automatic-retry-constructor:{constructor}:expected={expected}"
            )
        if constructor == default_constructor:
            raise ValueError("automatic-retry-constructor-is-default")
        if explicit_constructor:
            raise ValueError("automatic-retry-cannot-be-explicit")
        if hand_choice:
            raise ValueError("automatic-retry-is-not-a-hand-choice")
        return {
            "switch_kind": "automatic_retry",
            "switch_reason": "automatic-retry-after-bytes_loaded-constructor-mismatch",
            "automatic_retry": True,
            "manual_switch": False,
            "hand_choice": False,
            "hand_choice_kind": "",
        }
    if switch_kind == "manual_switch":
        if constructor == default_constructor:
            raise ValueError("manual-switch-constructor-is-default")
        if not explicit_constructor:
            raise ValueError("manual-switch-must-be-explicit")
        if hand_choice is False:
            raise ValueError("manual-switch-without-hand-choice")
        return {
            "switch_kind": "manual_switch",
            "switch_reason": "manual-explicit-override",
            "automatic_retry": False,
            "manual_switch": True,
            "hand_choice": True,
            "hand_choice_kind": HAND_CHOICE_KIND,
        }
    # default
    if constructor != default_constructor:
        raise ValueError(
            f"default-constructor-mismatch:{constructor}:expected={default_constructor}"
        )
    if hand_choice:
        raise ValueError("hand-choice-without-manual-switch")
    return {
        "switch_kind": "default",
        "switch_reason": "explicit-default" if explicit_constructor else "default",
        "automatic_retry": False,
        "manual_switch": False,
        "hand_choice": False,
        "hand_choice_kind": "",
    }


def _write_ledger(path: str, ledger: dict) -> None:
    directory = os.path.dirname(os.path.abspath(path)) or "."
    os.makedirs(directory, exist_ok=True)
    handle = tempfile.NamedTemporaryFile(
        "w", encoding="utf-8", dir=directory, delete=False
    )
    try:
        with handle:
            json.dump(ledger, handle, indent=2, sort_keys=True)
            handle.write("\n")
        os.replace(handle.name, path)
    except Exception:
        try:
            os.unlink(handle.name)
        except OSError:
            pass
        raise


def load_ledger(path: str) -> dict:
    with open(path, "r", encoding="utf-8") as handle:
        ledger = json.load(handle)
    if not isinstance(ledger, dict):
        raise ValueError("ledger-not-an-object")
    return ledger


def _new_ledger(
    task: str,
    arch: str,
    default_constructor: str,
    attempt_budget: int | None = None,
) -> dict:
    if arch not in DEFAULT_CONSTRUCTORS:
        raise ValueError(f"unsupported-arch:{arch}")
    if default_constructor != DEFAULT_CONSTRUCTORS[arch]:
        raise ValueError(
            f"default-constructor-mismatch:{default_constructor}:expected={DEFAULT_CONSTRUCTORS[arch]}"
        )
    ledger = {
        "schema": SCHEMA,
        "task": task,
        "arch": arch,
        "default_constructor": default_constructor,
        "attempts": [],
        "final_attempt_index": 0,
        "outcome": "incomplete",
        "hand_choice_count": 0,
        "hand_choices": [],
    }
    if attempt_budget is not None:
        ledger["attempt_budget"] = _validate_budget_value(attempt_budget)
    return ledger


def init_ledger(
    ledger_path: str,
    *,
    task: str,
    arch: str,
    default_constructor: str,
    attempt_budget: int | None = None,
) -> dict:
    """Create an empty ledger, optionally preregistering its attempt budget.

    Refuses to overwrite an existing ledger so a budget can never be changed
    after results exist.  A bounded kernel run may call this before launching
    the kernel; the first recorded attempt then validates against it.
    """
    if not task:
        raise ValueError("task-missing")
    if os.path.isfile(ledger_path):
        raise ValueError(f"ledger-exists:{ledger_path}")
    ledger = _new_ledger(task, arch, default_constructor, attempt_budget)
    _write_ledger(ledger_path, ledger)
    return ledger


def record_attempt(
    ledger_path: str,
    *,
    task: str,
    arch: str,
    default_constructor: str,
    constructor: str,
    kernel_rc: int,
    transcript_path: str,
    switch_kind: str | None = None,
    explicit_constructor: bool = False,
    adjudicator_rc: int | None = None,
    reason: str | None = None,
    status: str | None = None,
    hand_choice: bool | None = None,
    attempt_budget: int | None = None,
) -> dict:
    """Append one kernel attempt to the ledger and write it atomically.

    Refuses (ValueError) when the transcript is missing/unreadable, the
    constructor/switch classification is invalid, a manual switch lacks
    hand-choice accounting, the attempt budget is invalid or already exhausted,
    or a recorded budget would be changed after results.
    """
    if not task:
        raise ValueError("task-missing")
    if not transcript_path:
        raise ValueError("transcript-path-missing")
    if not os.path.isfile(transcript_path):
        raise ValueError(f"transcript-missing:{transcript_path}")
    with open(transcript_path, "rb") as handle:
        raw = handle.read()
    text = raw.decode("utf-8", "replace")
    switch = classify_switch(
        arch,
        default_constructor,
        constructor,
        switch_kind=switch_kind,
        explicit_constructor=explicit_constructor,
        hand_choice=hand_choice,
    )
    if os.path.isfile(ledger_path):
        ledger = load_ledger(ledger_path)
        if ledger.get("schema") != SCHEMA:
            raise ValueError(
                f"ledger-schema-mismatch:{ledger.get('schema')!r}:expected={SCHEMA}"
            )
        if ledger.get("task") != task:
            raise ValueError(
                f"ledger-task-mismatch:{ledger.get('task')!r}:{task!r}"
            )
        if ledger.get("arch") != arch:
            raise ValueError(f"ledger-arch-mismatch:{ledger.get('arch')!r}:{arch!r}")
        if ledger.get("default_constructor") != default_constructor:
            raise ValueError(
                "ledger-default-constructor-mismatch:"
                f"{ledger.get('default_constructor')!r}:{default_constructor!r}"
            )
    else:
        ledger = _new_ledger(task, arch, default_constructor, attempt_budget)
    attempts = ledger.setdefault("attempts", [])
    if not isinstance(attempts, list):
        raise ValueError("ledger-attempts-not-a-list")
    if attempt_budget is not None:
        _validate_budget_value(attempt_budget)
        existing_budget = ledger.get("attempt_budget")
        if existing_budget is None:
            if attempts:
                raise ValueError("attempt-budget-missing-on-existing-ledger")
            ledger["attempt_budget"] = attempt_budget
        else:
            if _validate_budget_value(existing_budget) != attempt_budget:
                raise ValueError(
                    "attempt-budget-mismatch:"
                    f"ledger={existing_budget}:requested={attempt_budget}"
                )
    if ledger.get("outcome") == "exhausted":
        raise ValueError("attempt-after-budget-exhaustion")
    effective_budget = ledger.get("attempt_budget")
    if effective_budget is not None and _validate_budget_value(effective_budget) < len(attempts) + 1:
        raise ValueError(
            f"attempt-budget-exhausted:attempt={len(attempts) + 1}:budget={effective_budget}"
        )
    attempt_index = len(attempts) + 1
    if switch["automatic_retry"]:
        if attempt_index < 2:
            raise ValueError("automatic-retry-without-prior-attempt")
        previous = attempts[-1]
        if previous.get("switch_kind") != "default":
            raise ValueError("automatic-retry-does-not-follow-default-attempt")
        if previous.get("reason") != REASON_STRUCTURAL_MISMATCH:
            raise ValueError(
                "automatic-retry-without-structural-mismatch:"
                f"{previous.get('reason')!r}"
            )
        if previous.get("status") != "failed":
            raise ValueError("automatic-retry-after-nonfailed-attempt")
    if attempt_index > 1 and switch["switch_kind"] == "default":
        raise ValueError("retry-attempt-must-be-classified-as-switch")
    if reason is None or reason == "":
        reason = transcript_reason(text, kernel_rc)
    if status is None or status == "":
        status = initial_status(text, kernel_rc)
    if status not in STATUSES:
        raise ValueError(f"invalid-status:{status}")
    if isinstance(kernel_rc, bool) or not isinstance(kernel_rc, int):
        raise ValueError(f"kernel-rc-not-an-integer:{kernel_rc!r}")
    if adjudicator_rc is not None and (
        isinstance(adjudicator_rc, bool) or not isinstance(adjudicator_rc, int)
    ):
        raise ValueError(f"adjudicator-rc-not-an-integer:{adjudicator_rc!r}")
    attempt = {
        "attempt_index": attempt_index,
        "constructor": constructor,
        "default_constructor": default_constructor,
        "explicit_constructor": bool(explicit_constructor),
        "switch_kind": switch["switch_kind"],
        "switch_reason": switch["switch_reason"],
        "automatic_retry": switch["automatic_retry"],
        "manual_switch": switch["manual_switch"],
        "hand_choice": switch["hand_choice"],
        "hand_choice_kind": switch["hand_choice_kind"],
        "status": status,
        "kernel_rc": kernel_rc,
        "adjudicator_rc": adjudicator_rc,
        "reason": reason,
        "transcript": transcript_path,
        "transcript_sha256": sha256_bytes(raw),
        "transcript_bytes": len(raw),
        "transcript_retained": True,
    }
    if status == "failed":
        attempt["failure_information"] = build_failure_information(
            text=text,
            reason=reason,
            kernel_rc=kernel_rc,
            adjudicator_rc=adjudicator_rc,
        )
    attempts.append(attempt)
    ledger["final_attempt_index"] = len(attempts)
    ledger["hand_choice_count"] = sum(
        1 for item in attempts if isinstance(item, dict) and item.get("manual_switch")
    )
    ledger["hand_choices"] = [
        {
            "attempt_index": item.get("attempt_index"),
            "kind": item.get("hand_choice_kind") or HAND_CHOICE_KIND,
            "choice": (
                f"execution constructor {item.get('constructor')} chosen manually "
                f"instead of default {item.get('default_constructor')}"
            ),
            "evidence": item.get("transcript") or "",
        }
        for item in attempts
        if isinstance(item, dict) and item.get("manual_switch")
    ]
    _write_ledger(ledger_path, ledger)
    return ledger


def finalize_attempt(
    ledger_path: str,
    *,
    attempt_index: int | None = None,
    outcome: str,
    status: str | None = None,
    reason: str | None = None,
    adjudicator_rc: int | None = None,
    kernel_rc: int | None = None,
) -> dict:
    """Set the final outcome on the named (or last) attempt and rewrite."""
    if outcome not in ("checked", "refused", "exhausted"):
        raise ValueError(f"invalid-final-outcome:{outcome}")
    ledger = load_ledger(ledger_path)
    attempts = ledger.get("attempts")
    if not isinstance(attempts, list) or not attempts:
        raise ValueError("ledger-has-no-attempts")
    if attempt_index is None:
        attempt_index = len(attempts)
    matches = [
        item
        for item in attempts
        if isinstance(item, dict) and item.get("attempt_index") == attempt_index
    ]
    if len(matches) != 1:
        raise ValueError(f"attempt-index-not-found:{attempt_index}")
    target = matches[0]
    if outcome == "checked":
        if status is None:
            status = "passing"
        if reason is None:
            reason = REASON_ADJUDICATED_CHECKED
        if adjudicator_rc is None:
            adjudicator_rc = 0
        if kernel_rc is None:
            kernel_rc = target.get("kernel_rc", 0)
    elif outcome == "exhausted":
        if status is None:
            status = "failed"
        if reason is None:
            reason = "budget-exhausted"
        if kernel_rc is not None:
            target["kernel_rc"] = kernel_rc
    else:
        if status is None:
            status = "failed"
        if reason is None:
            reason = "refused"
        if kernel_rc is not None:
            target["kernel_rc"] = kernel_rc
    target["status"] = status
    target["reason"] = reason
    if adjudicator_rc is not None:
        target["adjudicator_rc"] = adjudicator_rc
    if kernel_rc is not None:
        target["kernel_rc"] = kernel_rc
    if outcome in ("refused", "exhausted") and target.get("status") == "failed":
        if not isinstance(target.get("failure_information"), dict):
            transcript_text = ""
            transcript_value = str(target.get("transcript") or "")
            if transcript_value:
                resolved = _resolve_transcript_path(ledger_path, None, transcript_value)
                if os.path.isfile(resolved):
                    try:
                        with open(resolved, "rb") as handle:
                            transcript_text = handle.read().decode("utf-8", "replace")
                    except OSError:
                        transcript_text = ""
            target["failure_information"] = build_failure_information(
                text=transcript_text,
                reason=str(target.get("reason") or ""),
                kernel_rc=target.get("kernel_rc") if _is_int(target.get("kernel_rc")) else 0,
                adjudicator_rc=(
                    target.get("adjudicator_rc")
                    if _is_int(target.get("adjudicator_rc"))
                    else None
                ),
            )
    ledger["final_attempt_index"] = attempt_index
    ledger["outcome"] = outcome
    _write_ledger(ledger_path, ledger)
    return ledger


def _is_int(value) -> bool:
    return isinstance(value, int) and not isinstance(value, bool)


def _resolve_transcript_path(ledger_path: str, base_dir: str | None, path: str) -> str:
    if os.path.isabs(path):
        return path
    root = base_dir or os.path.dirname(os.path.abspath(ledger_path)) or "."
    return os.path.join(root, path)


def validate_ledger_data(
    ledger: dict,
    *,
    ledger_path: str = "",
    base_dir: str | None = None,
    require_transcripts: bool = True,
    expected_outcome: str | None = None,
    require_failure_information: bool = False,
) -> list[str]:
    """Return a list of problems with a ledger (empty when valid).

    Every attempt must be present with a contiguous index, constructor, rc,
    reason, switch classification and transcript digest.  Missing transcripts
    or attempt entries are refused.  A manual switch must carry hand-choice
    accounting, and an automatic retry must follow a failed default x86 attempt
    whose reason is the structural bytes_loaded mismatch.
    """
    problems: list[str] = []
    if not isinstance(ledger, dict):
        return ["ledger-not-an-object"]
    if ledger.get("schema") != SCHEMA:
        problems.append(f"schema:{ledger.get('schema')!r}")
    task = str(ledger.get("task") or "").strip()
    if not task:
        problems.append("task-missing")
    arch = str(ledger.get("arch") or "").strip()
    if arch not in DEFAULT_CONSTRUCTORS:
        problems.append(f"arch:{arch!r}")
        return problems
    default_constructor = str(ledger.get("default_constructor") or "").strip()
    if default_constructor != DEFAULT_CONSTRUCTORS[arch]:
        problems.append(
            f"default-constructor:{default_constructor!r}:expected={DEFAULT_CONSTRUCTORS[arch]}"
        )
    attempts = ledger.get("attempts")
    if not isinstance(attempts, list) or not attempts:
        return problems + ["attempts-missing-or-empty"]
    final_index = ledger.get("final_attempt_index")
    if not _is_int(final_index) or final_index != len(attempts):
        problems.append(
            f"final-attempt-index:{final_index!r}:attempt-count={len(attempts)}"
        )
    outcome = ledger.get("outcome")
    if outcome not in OUTCOMES:
        problems.append(f"outcome:{outcome!r}")
    if expected_outcome is not None and outcome != expected_outcome:
        problems.append(f"outcome:{outcome!r}:expected={expected_outcome!r}")
    if "attempt_budget" in ledger:
        budget = ledger.get("attempt_budget")
        if not _is_int(budget) or budget < 1:
            problems.append(f"attempt-budget:{budget!r}")
        elif len(attempts) > budget:
            problems.append(
                f"attempt-budget-overspend:attempts={len(attempts)}:budget={budget}"
            )
    manual_switch_count = 0
    hand_choices = ledger.get("hand_choices")
    for position, attempt in enumerate(attempts, 1):
        label = f"attempt[{position}]"
        if not isinstance(attempt, dict):
            problems.append(f"{label}:not-an-object")
            continue
        index = attempt.get("attempt_index")
        if not _is_int(index) or index != position:
            problems.append(f"{label}:attempt-index:{index!r}")
        constructor = str(attempt.get("constructor") or "").strip()
        if constructor not in VALID_CONSTRUCTORS[arch]:
            problems.append(f"{label}:constructor:{constructor!r}")
        if str(attempt.get("default_constructor") or "").strip() != default_constructor:
            problems.append(f"{label}:default-constructor-mismatch")
        explicit = attempt.get("explicit_constructor")
        if not isinstance(explicit, bool):
            problems.append(f"{label}:explicit-constructor-not-a-boolean")
        switch_kind = str(attempt.get("switch_kind") or "").strip()
        if switch_kind not in SWITCH_KINDS:
            problems.append(f"{label}:switch-kind:{switch_kind!r}")
        automatic = attempt.get("automatic_retry")
        manual = attempt.get("manual_switch")
        hand = attempt.get("hand_choice")
        for name, value in (
            ("automatic_retry", automatic),
            ("manual_switch", manual),
            ("hand_choice", hand),
        ):
            if not isinstance(value, bool):
                problems.append(f"{label}:{name}-not-a-boolean")
        if not str(attempt.get("switch_reason") or "").strip():
            problems.append(f"{label}:switch-reason-missing")
        if isinstance(automatic, bool) and automatic != (switch_kind == "automatic_retry"):
            problems.append(f"{label}:automatic-retry-flag-disagrees-with-switch-kind")
        if isinstance(manual, bool) and manual != (switch_kind == "manual_switch"):
            problems.append(f"{label}:manual-switch-flag-disagrees-with-switch-kind")
        if isinstance(manual, bool) and isinstance(hand, bool):
            if manual != hand:
                problems.append(f"{label}:manual-switch-without-hand-choice")
        hand_kind = str(attempt.get("hand_choice_kind") or "").strip()
        if manual:
            manual_switch_count += 1
            if hand_kind != HAND_CHOICE_KIND:
                problems.append(f"{label}:hand-choice-kind:{hand_kind!r}")
            if constructor == default_constructor:
                problems.append(f"{label}:manual-switch-constructor-is-default")
            if explicit is not True:
                problems.append(f"{label}:manual-switch-not-explicit")
        elif hand:
            problems.append(f"{label}:hand-choice-without-manual-switch")
        if switch_kind == "default":
            if constructor != default_constructor:
                problems.append(f"{label}:default-switch-constructor:{constructor!r}")
            if position > 1:
                problems.append(f"{label}:retry-attempt-must-be-classified-as-switch")
        if switch_kind == "automatic_retry":
            expected = AUTOMATIC_RETRY_CONSTRUCTORS.get(arch)
            if constructor != expected:
                problems.append(
                    f"{label}:automatic-retry-constructor:{constructor!r}:expected={expected}"
                )
            if explicit is not False:
                problems.append(f"{label}:automatic-retry-must-not-be-explicit")
            if position < 2:
                problems.append(f"{label}:automatic-retry-without-prior-attempt")
            else:
                previous = attempts[position - 2]
                if isinstance(previous, dict):
                    if previous.get("switch_kind") != "default":
                        problems.append(
                            f"{label}:automatic-retry-does-not-follow-default-attempt"
                        )
                    if previous.get("reason") != REASON_STRUCTURAL_MISMATCH:
                        problems.append(
                            f"{label}:automatic-retry-without-structural-mismatch:"
                            f"{previous.get('reason')!r}"
                        )
                    if previous.get("status") != "failed":
                        problems.append(
                            f"{label}:automatic-retry-after-nonfailed-attempt"
                        )
        status = str(attempt.get("status") or "").strip()
        if status not in STATUSES:
            problems.append(f"{label}:status:{status!r}")
        kernel_rc = attempt.get("kernel_rc")
        if not _is_int(kernel_rc):
            problems.append(f"{label}:kernel-rc:{kernel_rc!r}")
        elif kernel_rc != 0 and status == "passing":
            problems.append(f"{label}:passing-attempt-with-nonzero-kernel-rc")
        adjudicator_rc = attempt.get("adjudicator_rc")
        if adjudicator_rc is not None and not _is_int(adjudicator_rc):
            problems.append(f"{label}:adjudicator-rc:{adjudicator_rc!r}")
        reason = str(attempt.get("reason") or "").strip()
        if not reason:
            problems.append(f"{label}:reason-missing")
        if position < len(attempts) and outcome in ("checked", "refused"):
            if status == "passing":
                problems.append(f"{label}:earlier-attempt-marked-passing")
        retained = attempt.get("transcript_retained")
        if not isinstance(retained, bool):
            problems.append(f"{label}:transcript-retained-not-a-boolean")
        transcript_path = str(attempt.get("transcript") or "").strip()
        transcript_sha = str(attempt.get("transcript_sha256") or "").strip().lower()
        transcript_bytes = attempt.get("transcript_bytes")
        transcript_raw: bytes | None = None
        if retained is False:
            if require_transcripts:
                problems.append(f"{label}:transcript-not-retained:{transcript_path or '-'}")
            if transcript_sha and not re.fullmatch(r"[0-9a-f]{64}", transcript_sha):
                problems.append(f"{label}:transcript-sha256-malformed")
        else:
            if not transcript_path:
                problems.append(f"{label}:transcript-path-missing")
            if not re.fullmatch(r"[0-9a-f]{64}", transcript_sha):
                problems.append(f"{label}:transcript-sha256-malformed")
            if not _is_int(transcript_bytes) or transcript_bytes < 0:
                problems.append(f"{label}:transcript-bytes:{transcript_bytes!r}")
            if require_transcripts and transcript_path:
                resolved = _resolve_transcript_path(
                    ledger_path, base_dir, transcript_path
                )
                if not os.path.isfile(resolved):
                    problems.append(f"{label}:transcript-missing:{transcript_path}")
                else:
                    try:
                        with open(resolved, "rb") as handle:
                            raw = handle.read()
                    except OSError as exc:
                        problems.append(f"{label}:transcript-unreadable:{exc}")
                    else:
                        transcript_raw = raw
                        actual_sha = sha256_bytes(raw)
                        if actual_sha != transcript_sha:
                            problems.append(
                                f"{label}:transcript-sha256-mismatch:"
                                f"recorded={transcript_sha}:actual={actual_sha}"
                            )
                        if _is_int(transcript_bytes) and len(raw) != transcript_bytes:
                            problems.append(
                                f"{label}:transcript-bytes-mismatch:"
                                f"recorded={transcript_bytes}:actual={len(raw)}"
                            )
        failure_info = attempt.get("failure_information")
        if failure_info is not None:
            if status == "passing":
                problems.append(f"{label}:failure-information-on-passing-attempt")
            for failure_problem in validate_failure_information(
                failure_info, transcript_raw=transcript_raw
            ):
                problems.append(f"{label}:{failure_problem}")
        elif require_failure_information and status == "failed":
            problems.append(f"{label}:failure-information-missing")
    last = attempts[-1] if isinstance(attempts[-1], dict) else {}
    if outcome == "checked":
        if last.get("status") != "passing":
            problems.append(f"final-attempt:not-passing:{last.get('status')!r}")
        if last.get("reason") != REASON_ADJUDICATED_CHECKED:
            problems.append(
                f"final-attempt:reason:{last.get('reason')!r}:expected={REASON_ADJUDICATED_CHECKED}"
            )
        if last.get("adjudicator_rc") != 0:
            problems.append(
                f"final-attempt:adjudicator-rc:{last.get('adjudicator_rc')!r}:expected=0"
            )
        if last.get("kernel_rc") != 0:
            problems.append(
                f"final-attempt:kernel-rc:{last.get('kernel_rc')!r}:expected=0"
            )
    elif outcome in ("refused", "exhausted"):
        if last.get("status") != "failed":
            problems.append(f"final-attempt:not-failed:{last.get('status')!r}")
    declared = ledger.get("hand_choice_count")
    if not _is_int(declared) or declared < 0:
        problems.append(f"hand-choice-count:{declared!r}")
    elif declared != manual_switch_count:
        problems.append(
            f"hand-choice-count:{declared}:manual-switches={manual_switch_count}"
        )
    if not isinstance(hand_choices, list) or len(hand_choices) != manual_switch_count:
        problems.append(
            f"hand-choices-array:length={len(hand_choices) if isinstance(hand_choices, list) else None}:"
            f"manual-switches={manual_switch_count}"
        )
    return problems


def validate_ledger_file(
    ledger_path: str,
    *,
    base_dir: str | None = None,
    require_transcripts: bool = True,
    expected_outcome: str | None = None,
    require_failure_information: bool = False,
):
    """Load and validate a ledger file.

    Returns `(ledger, problems)`.  When the file is unreadable or malformed the
    ledger is None and problems names the reason.
    """
    if not os.path.isfile(ledger_path):
        return None, [f"ledger-missing:{ledger_path}"]
    try:
        ledger = load_ledger(ledger_path)
    except (OSError, json.JSONDecodeError, ValueError) as exc:
        return None, [f"ledger-unreadable:{exc}"]
    problems = validate_ledger_data(
        ledger,
        ledger_path=ledger_path,
        base_dir=base_dir,
        require_transcripts=require_transcripts,
        expected_outcome=expected_outcome,
        require_failure_information=require_failure_information,
    )
    return ledger, problems


def summary_lines(ledger: dict) -> list[str]:
    attempts = ledger.get("attempts") if isinstance(ledger, dict) else None
    attempts = attempts if isinstance(attempts, list) else []
    lines = [
        "attempts={n} final={final} outcome={outcome} hand_choice_count={hand}".format(
            n=len(attempts),
            final=ledger.get("final_attempt_index"),
            outcome=ledger.get("outcome"),
            hand=ledger.get("hand_choice_count"),
        )
    ]
    for attempt in attempts:
        if not isinstance(attempt, dict):
            continue
        failure_info = attempt.get("failure_information")
        failure_class = "-"
        message_bytes = "-"
        message_lines = "-"
        if isinstance(failure_info, dict):
            failure_class = failure_info.get("failure_class") or "-"
            message_bytes = failure_info.get("message_bytes")
            message_lines = failure_info.get("message_lines")
        lines.append(
            "attempt {index} constructor={ctor} rc={rc} adjudicator_rc={adj} "
            "status={status} reason={reason} switch_kind={switch} "
            "automatic_retry={auto} manual_switch={manual} hand_choice={hand} "
            "transcript={transcript} sha256={sha} failure_class={fc} "
            "message_bytes={mb} message_lines={ml}".format(
                index=attempt.get("attempt_index"),
                ctor=attempt.get("constructor"),
                rc=attempt.get("kernel_rc"),
                adj=attempt.get("adjudicator_rc"),
                status=attempt.get("status"),
                reason=attempt.get("reason"),
                switch=attempt.get("switch_kind"),
                auto=attempt.get("automatic_retry"),
                manual=attempt.get("manual_switch"),
                hand=attempt.get("hand_choice"),
                transcript=attempt.get("transcript"),
                sha=attempt.get("transcript_sha256"),
                fc=failure_class,
                mb=message_bytes,
                ml=message_lines,
            )
        )
    return lines


def _cmd_init(args: argparse.Namespace) -> int:
    try:
        ledger = init_ledger(
            args.ledger,
            task=args.task,
            arch=args.arch,
            default_constructor=args.default_constructor,
            attempt_budget=args.attempt_budget,
        )
    except (OSError, ValueError) as exc:
        print(f"attempt_ledger: REFUSED: {exc}", file=sys.stderr)
        return 1
    print(
        "attempts={n} final={final} outcome={outcome} hand_choice_count={hand} "
        "attempt_budget={budget}".format(
            n=0,
            final=ledger.get("final_attempt_index"),
            outcome=ledger.get("outcome"),
            hand=ledger.get("hand_choice_count"),
            budget=ledger.get("attempt_budget", "-"),
        )
    )
    return 0


def _cmd_record(args: argparse.Namespace) -> int:
    try:
        ledger = record_attempt(
            args.ledger,
            task=args.task,
            arch=args.arch,
            default_constructor=args.default_constructor,
            constructor=args.constructor,
            kernel_rc=args.kernel_rc,
            transcript_path=args.transcript,
            switch_kind=args.switch_kind,
            explicit_constructor=args.explicit_constructor,
            adjudicator_rc=args.adjudicator_rc,
            reason=args.reason or None,
            status=args.status or None,
            attempt_budget=args.attempt_budget,
        )
    except ValueError as exc:
        print(f"attempt_ledger: REFUSED: {exc}", file=sys.stderr)
        return 1
    for line in summary_lines(ledger):
        print(line)
    return 0


def _cmd_finalize(args: argparse.Namespace) -> int:
    try:
        ledger = finalize_attempt(
            args.ledger,
            attempt_index=args.attempt_index,
            outcome=args.outcome,
            status=args.status or None,
            reason=args.reason or None,
            adjudicator_rc=args.adjudicator_rc,
            kernel_rc=args.kernel_rc,
        )
    except (OSError, json.JSONDecodeError, ValueError) as exc:
        print(f"attempt_ledger: REFUSED: {exc}", file=sys.stderr)
        return 1
    _, problems = validate_ledger_file(
        args.ledger,
        require_transcripts=not args.allow_missing_transcript,
        expected_outcome=args.outcome,
        require_failure_information=args.require_failure_information,
    )
    for problem in problems:
        print(f"attempt_ledger: problem: {problem}", file=sys.stderr)
    for line in summary_lines(ledger):
        print(line)
    return 1 if problems else 0


def _cmd_validate(args: argparse.Namespace) -> int:
    ledger, problems = validate_ledger_file(
        args.ledger,
        base_dir=args.base_dir or None,
        require_transcripts=not args.allow_missing_transcript,
        expected_outcome=args.expect_outcome or None,
        require_failure_information=args.require_failure_information,
    )
    for problem in problems:
        print(f"attempt_ledger: problem: {problem}", file=sys.stderr)
    if ledger is not None:
        for line in summary_lines(ledger):
            print(line)
    if problems:
        print(f"attempt_ledger: FAILED ({len(problems)} problem(s))")
        return 1
    print("attempt_ledger: OK")
    return 0


def _cmd_summary(args: argparse.Namespace) -> int:
    try:
        ledger = load_ledger(args.ledger)
    except (OSError, json.JSONDecodeError, ValueError) as exc:
        print(f"attempt_ledger: REFUSED: {exc}", file=sys.stderr)
        return 1
    for line in summary_lines(ledger):
        print(line)
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="command", required=True)

    init = sub.add_parser("init", help="create an empty ledger with an optional attempt budget")
    init.add_argument("--ledger", required=True)
    init.add_argument("--task", required=True)
    init.add_argument("--arch", required=True, choices=sorted(DEFAULT_CONSTRUCTORS))
    init.add_argument("--default-constructor", required=True)
    init.add_argument("--attempt-budget", type=int, default=None)
    init.set_defaults(func=_cmd_init)

    record = sub.add_parser("record", help="append one kernel attempt")
    record.add_argument("--ledger", required=True)
    record.add_argument("--task", required=True)
    record.add_argument("--arch", required=True, choices=sorted(DEFAULT_CONSTRUCTORS))
    record.add_argument("--default-constructor", required=True)
    record.add_argument("--constructor", required=True)
    record.add_argument("--switch-kind", choices=SWITCH_KINDS, default=None)
    record.add_argument("--explicit-constructor", action="store_true")
    record.add_argument("--kernel-rc", type=int, required=True)
    record.add_argument("--adjudicator-rc", type=int, default=None)
    record.add_argument("--reason", default="")
    record.add_argument("--status", choices=STATUSES, default="")
    record.add_argument("--transcript", required=True)
    record.add_argument("--attempt-budget", type=int, default=None)
    record.set_defaults(func=_cmd_record)

    finalize = sub.add_parser("finalize", help="record the final adjudication outcome")
    finalize.add_argument("--ledger", required=True)
    finalize.add_argument("--attempt-index", type=int, default=None)
    finalize.add_argument("--outcome", choices=("checked", "refused", "exhausted"), required=True)
    finalize.add_argument("--status", choices=STATUSES, default="")
    finalize.add_argument("--reason", default="")
    finalize.add_argument("--adjudicator-rc", type=int, default=None)
    finalize.add_argument("--kernel-rc", type=int, default=None)
    finalize.add_argument("--allow-missing-transcript", action="store_true")
    finalize.add_argument("--require-failure-information", action="store_true")
    finalize.set_defaults(func=_cmd_finalize)

    validate = sub.add_parser("validate", help="validate a ledger and its transcripts")
    validate.add_argument("--ledger", required=True)
    validate.add_argument("--base-dir", default="")
    validate.add_argument("--allow-missing-transcript", action="store_true")
    validate.add_argument("--expect-outcome", choices=OUTCOMES, default="")
    validate.add_argument("--require-failure-information", action="store_true")
    validate.set_defaults(func=_cmd_validate)

    summary = sub.add_parser("summary", help="print a ledger summary")
    summary.add_argument("--ledger", required=True)
    summary.set_defaults(func=_cmd_summary)

    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
