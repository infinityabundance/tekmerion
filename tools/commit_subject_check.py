#!/usr/bin/env python3
"""tools/commit_subject_check.py — refuse unsupported claim/admission subjects.

T11.77.5 introduced the check; T11.83 hardens it so that a proof attempt or a
bare banner can never stand in for a receipted result.

Two kinds of subject word are treated differently.

* **closure words** — ``prove``/``proves``/``proved``/``close``/``closes``/
  ``closed``/``completes``/``completed`` — require a receipt block that binds
  the exact evidence file: ``claim_evidence=<path>`` with
  ``claim_evidence_sha256=<64 hex>``, ``transition=checked`` and a ``target=``
  matching the subject.  The evidence file itself must contain a
  ``CheckedVerdict`` record or a kernel-theorem line (``THEOREM hyps=0 ...``).
  A ``let th = prove (...)`` block is **not** closure evidence (T11.83.1).
* **admission words** — ``admit``/``admits``/``admitted``/``admission`` (a
  standalone ``admission``; ``strict-admission`` is a hyphenated task label, not
  a claim) — require a receipt block that names a validated admission record:
  ``admission_record=<path>`` with ``record_sha256=<64 hex>``,
  ``answer_sha256=<64 hex>``, ``object_sha256=<64 hex>``,
  ``transition=admitted`` (or ``status=admitted``) and a matching ``target=``
  (T11.83.2).  The record is a JSON object under the repository — for example a
  ``bound-observation/v1`` record under ``research/axis-a/observations/`` — whose
  shape and identities are checked here.  A bare ``sealed: ADMITTED`` or
  ``status=admitted`` banner is never authority.

The canonical statement of the rule, repeated verbatim in
``research/receipts/README.md`` and ``.githooks/README.md``:

    A claim-bearing subject requires a receipt block that names the exact evidence file and its SHA-256; a bare `sealed: ADMITTED`/`status=admitted` banner, a `prove (` block, or a `CheckedVerdict` in an unrelated receipt is not authority.

When the subject names a theorem (an uppercase identifier with an underscore,
e.g. ``BIGNUM_MADD_CORRECT``) or a known candidate (e.g. ``madd``, ``x86``),
the qualifying line and the block's ``target=`` must name the same
theorem/candidate.  No routine name is special-cased.

A ``CheckedVerdict`` (or kernel-theorem) line in a receipt other than the named
``claim_evidence`` file does not authorise the claim, and a claim with no
binding block is refused rather than falling back to any staged verdict
(T11.83.3).

Refusal names:

* ``subject-claim-without-verdict`` — a closure word has no complete
  ``claim_evidence`` binding block;
* ``subject-claim-evidence-unreadable`` — the named ``claim_evidence`` is not a
  readable repository file (or index blob in ``--staged`` mode);
* ``subject-claim-evidence-digest-mismatch`` — its bytes do not match
  ``claim_evidence_sha256``;
* ``subject-claim-evidence-without-verdict`` — it contains no
  ``CheckedVerdict``/kernel-theorem line;
* ``subject-verdict-theorem-mismatch`` — the qualifying line or ``target=`` does
  not name the subject's theorem/candidate;
* ``subject-admission-without-strict-admission`` — an admission word has no
  complete ``admission_record`` binding block (a banner alone refuses here);
* ``subject-admission-record-unreadable`` — the named record is not a readable
  repository file or is not a JSON object;
* ``subject-admission-record-digest-mismatch`` — its bytes do not match
  ``record_sha256``;
* ``subject-admission-record-identity-mismatch`` — its ``answer_sha256`` /
  ``object_sha256`` / ``task`` fields do not match the block;
* ``subject-admission-record-refused`` — the record itself says
  ``admitted``/``admission`` is false or reports a refused status;
* ``subject-admission-record-target-mismatch`` — the record's task/theorem does
  not match ``target=`` or the subject.

A subject with no closure or admission word always passes.

The four historical overclaims the check was written for are all refused by the
binding rule now (their receipts carry no ``claim_evidence``/``admission_record``
block):

* ``0543aa2`` — "close the terminal exit stitch architecture-neutrally"
* ``2490c5a`` — "close the emitted loop obligations"
* ``67a7bb0`` — "prove the last-term product; one acceptance formality remains"
* ``a34713e`` — "… the emitter-only x86 madd answer is admitted"

Usage
-----
    python3 tools/commit_subject_check.py "T11.x: close the thing"      # no block -> refuse
    python3 tools/commit_subject_check.py --staged                      # index + stdin/COMMIT_EDITMSG
    python3 tools/commit_subject_check.py --staged --message-file FILE  # commit-msg hook
    python3 tools/commit_subject_check.py --staged --message-text TEXT  # pre-commit hook
    python3 tools/commit_subject_check.py --commit REV                  # audit a historical commit
    python3 tools/commit_subject_check.py --subject "…" --receipt R     # test fixture
    python3 tools/commit_subject_check.py --selftest

The binding block lives in a receipt, usually under ``research/receipts/``.  Use
``--receipt PATH`` / ``--receipt-dir DIR`` to supply receipts for an explicit
subject.  An explicit subject does **not** scan the repository implicitly: with
no receipt argument it is checked against none.

In ``--staged`` and ``--commit`` modes both the receipt text and the evidence it
names are read from git (the index or the named commit), not from the working
tree, so a later edit to a receipt or an evidence file cannot retroactively
satisfy an earlier commit.  In ``--staged`` mode a path that is not in the index
is unreadable; the working tree is never consulted.  The check is offline and
reproducible.

``--staged`` falls back to ``.git/COMMIT_EDITMSG`` when stdin is empty, as
specified.  At *pre-commit* time that file may hold the previous or an aborted
message, so hooks should pass ``--message-file`` (the ``commit-msg`` hook does)
or ``--message-text`` rather than rely on the fallback.

Historical commits written before the binding block are reported honestly: an
``--commit`` audit refuses them with a named reason instead of crashing.  The
new path is not weakened to accommodate them.

Candidate matching is deliberately conservative: the subject must name an
uppercase theorem identifier or a candidate in the known vocabulary
(``KNOWN_CANDIDATES`` plus the ``theorem=``/``source=``/``task=`` components of
the staged receipts), and generic words are excluded.  A subject-only candidate
that appears in no receipt and is not in the vocabulary cannot be recognised.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import select
import subprocess
import sys

# --- claim and admission words ---------------------------------------------

CLAIM_WORDS = (
    "prove",
    "proves",
    "proved",
    "close",
    "closes",
    "closed",
    "completes",
    "completed",
)

# A standalone `admission` is a claim; `strict-admission` / `admission-gate`
# are hyphenated task labels.  The other forms keep the normal word boundary.
ADMISSION_WORDS = ("admit", "admits", "admitted", "admission")


def _word_re(words: tuple[str, ...]) -> re.Pattern[str]:
    return re.compile(
        "|".join(
            r"(?<![A-Za-z0-9_])" + re.escape(word) + r"(?![A-Za-z0-9_])"
            for word in sorted(words, key=len, reverse=True)
        ),
        re.IGNORECASE,
    )


CLAIM_WORD_RE = _word_re(CLAIM_WORDS)
ADMISSION_WORD_RE = re.compile(
    r"(?:(?<![A-Za-z0-9_-])admission(?![A-Za-z0-9_-])"
    r"|(?<![A-Za-z0-9_])admitted(?![A-Za-z0-9_])"
    r"|(?<![A-Za-z0-9_])admits(?![A-Za-z0-9_])"
    r"|(?<![A-Za-z0-9_])admit(?![A-Za-z0-9_]))",
    re.IGNORECASE,
)

# --- receipt evidence -------------------------------------------------------

# Fields that make a `CheckedVerdict` mention a record rather than prose.
VERDICT_FIELDS = re.compile(
    r"\b(?:theorem|conclusion_sha256|answer_sha256|object_sha256|hyp|mask|status)\s*="
)
# A record-shaped kernel line: theorem name, optional key=value fields, hyps=0.
# This deliberately does not accept a prose sentence that merely mentions a
# theorem and `hyps=0` somewhere on the line.
KERNEL_RECORD = re.compile(
    r"^[A-Z][A-Z0-9_]*(?:\s+[A-Za-z_][A-Za-z0-9_]*=\S+)*\s+hyps\s*=\s*0\b"
)
# --- binding blocks ---------------------------------------------------------

# A receipt block is a run of `key=value` lines that names and binds the exact
# evidence for a claim.  `claim_evidence` anchors a closure claim;
# `admission_record` anchors an admission claim.  `status` is accepted as an
# alias for `transition` inside an admission block.
BINDING_ANCHORS = ("claim_evidence", "admission_record")
BINDING_FIELD = re.compile(
    r"^(claim_evidence|claim_evidence_sha256|admission_record|record_sha256"
    r"|target|answer_sha256|object_sha256|transition|status)\s*=\s*(.+)$",
    re.IGNORECASE,
)
HEX64 = re.compile(r"^[0-9a-fA-F]{64}$")

# --- theorem / candidate matching ------------------------------------------

THEOREM_TOKEN = re.compile(r"\b[A-Z][A-Z0-9]*(?:_[A-Z0-9]+)+\b")
WORD_TOKEN = re.compile(r"[A-Za-z][A-Za-z0-9]*")
FIELD_VALUE = re.compile(r"\b(?:theorem|source|task|object|name)\s*=\s*([^\s,;]+)")

# Distinctive candidate/operation names in this repository.  Generic words
# (`add`, `sub`, `exit`, `product`, …) are deliberately absent so that an
# ordinary subject is not mistaken for a candidate claim.
KNOWN_CANDIDATES = frozenset(
    {
        "madd",
        "muladd",
        "cmadd",
        "addmulvvw",
        "unopt",
        "montredc",
        "montgomery",
        "karatsuba",
        "schoolbook",
        "sqr48",
        "mod_condsub",
        "optadd",
        "optsub",
        "p25519",
        "p256",
        "p256k1",
        "p384",
        "p521",
        "sm2",
        "x86",
        "arm",
        "adx",
        "bigdigit",
        "montinv",
        "demont",
        "tomont",
        "amontmul",
        "amontsqr",
        "amontredc",
        "amontifier",
        "bigendian",
        "bitfield",
        "bitsize",
        "cdiv",
        "cmnegadd",
        "cmod",
        "cmul",
        "coprime",
        "liveness",
        "fence",
        "ghost",
        "reciprocal",
        "prologue",
        "epilogue",
        "bignum",
    }
)

# Components that are too generic to identify a theorem/candidate, or that are
# claim/verification vocabulary themselves.
GENERIC_COMPONENTS = frozenset(
    {
        "prove",
        "proves",
        "proved",
        "close",
        "closes",
        "closed",
        "complete",
        "completes",
        "completed",
        "admit",
        "admits",
        "admitted",
        "admission",
        "theorem",
        "lemma",
        "proof",
        "kernel",
        "checked",
        "verdict",
        "correct",
        "total",
        "product",
        "sum",
        "eq",
        "id",
        "pass",
        "carries",
        "carry",
        "bound",
        "zero",
        "exit",
        "body",
        "loop",
        "frame",
        "store",
        "point",
        "load",
        "read",
        "write",
        "memory",
        "word",
        "digits",
        "limb",
        "limit",
        "range",
        "value",
        "state",
        "step",
        "goal",
        "result",
        "answer",
        "claim",
        "candidate",
        "subject",
        "receipt",
        "staged",
        "emitted",
        "emitter",
        "closing",
        "verified",
        "acceptance",
        "formality",
        "architecture",
        "neutrally",
        "terminal",
        "stitch",
        "last",
        "term",
        "test",
        "check",
        "true",
        "false",
        "all",
        "any",
        "new",
        "old",
        "next",
        "previous",
        "current",
        "full",
        "whole",
        "part",
        "case",
        "form",
        "kind",
        "type",
        "level",
        "line",
        "more",
        "most",
        "less",
        "least",
        "very",
        "much",
        "many",
        "some",
        "such",
        "same",
        "other",
        "another",
        "each",
        "every",
        "both",
        "either",
        "neither",
        "the",
        "and",
        "for",
        "with",
        "from",
        "that",
        "this",
        "these",
        "those",
        "into",
        "over",
        "under",
        "than",
        "then",
        "when",
        "where",
        "which",
        "while",
        "have",
        "has",
        "had",
        "was",
        "were",
        "are",
        "been",
        "being",
        "can",
        "may",
        "will",
        "would",
        "should",
        "could",
        "does",
        "did",
        "done",
        "just",
        "only",
        "also",
        "not",
        "but",
        "its",
        "our",
        "their",
        "there",
        "here",
        "emit",
        "add",
        "sub",
        "mul",
        "div",
        "mod",
        "double",
        "triple",
        "half",
        "copy",
        "cmp",
        "neg",
        "scan",
        "shifts",
    }
)


def clean_line(line: str) -> str:
    """Strip markdown quoting/emphasis so a record can be recognised inside a block."""
    text = line.strip()
    text = text.lstrip(">*-+ \t")
    text = text.replace("`", "").replace("*", "")
    return text.strip()


def is_verdict_record(line: str) -> bool:
    text = clean_line(line)
    if not text:
        return False
    if text == "CheckedVerdict":
        return True
    if re.match(r"CheckedVerdict\b", text) and VERDICT_FIELDS.search(text):
        return True
    if re.match(r"===VERDICT===(?:\s|$)", text) and re.search(r"\bstatus=checked\b", text):
        return True
    return False


def receipt_evidence(text: str) -> dict[str, list[tuple[str, str]]]:
    """Classify a receipt's closure evidence lines.

    Only a ``CheckedVerdict`` record or a kernel-theorem line (``THEOREM hyps=0
    ...``) is closure evidence.  A ``let th = prove (...)`` block is a proof
    attempt, not a closure record (T11.83.1), and is deliberately not matched.
    """
    verdicts: list[tuple[str, str]] = []
    for line in text.splitlines():
        cleaned = clean_line(line)
        if not cleaned:
            continue
        if is_verdict_record(cleaned):
            verdicts.append(("CheckedVerdict", cleaned))
        elif KERNEL_RECORD.match(cleaned):
            verdicts.append(("kernel-theorem", cleaned))
    # Prefer a genuine CheckedVerdict over a kernel-theorem line in the report.
    verdicts.sort(key=lambda item: 0 if item[0] == "CheckedVerdict" else 1)
    return {"verdict": verdicts}


def _components(value: str) -> set[str]:
    """Lower-case components of a theorem/source/task name."""
    out: set[str] = set()
    for part in re.split(r"[._:/\\-]+", value):
        if not part:
            continue
        for piece in re.split(r"_+", part):
            if not piece:
                continue
            low = piece.lower()
            if re.fullmatch(r"[a-z0-9]+", low):
                out.add(low)
    return out


def build_known_candidates(receipts: list[tuple[str, str]]) -> set[str]:
    candidates: set[str] = set(KNOWN_CANDIDATES)
    for _, text in receipts:
        for match in THEOREM_TOKEN.finditer(text):
            candidates.update(_components(match.group(0)))
        for match in FIELD_VALUE.finditer(text):
            value = match.group(1).strip("\"'`")
            candidates.update(_components(value))
    return candidates - GENERIC_COMPONENTS


def subject_targets(subject: str, known_candidates: set[str]) -> list[tuple[str, str]]:
    """Theorem/candidate names in the subject, in first-appearance order."""
    targets: list[tuple[str, str]] = []
    seen: set[str] = set()
    for match in THEOREM_TOKEN.finditer(subject):
        token = match.group(0)
        if token not in seen:
            seen.add(token)
            targets.append(("theorem", token))
    for match in WORD_TOKEN.finditer(subject):
        low = match.group(0).lower()
        if low in seen:
            continue
        if low in known_candidates and low not in GENERIC_COMPONENTS:
            seen.add(low)
            targets.append(("candidate", low))
    return targets


def line_names_target(line: str, target: tuple[str, str]) -> bool:
    kind, text = target
    if kind == "theorem":
        return (
            re.search(
                r"(?<![A-Za-z0-9_])" + re.escape(text) + r"(?![A-Za-z0-9_])",
                line,
            )
            is not None
        )
    return (
        re.search(
            r"(?i)(?<![A-Za-z0-9])" + re.escape(text) + r"(?![A-Za-z0-9])",
            line,
        )
        is not None
    )


def line_matches_targets(line: str, targets: list[tuple[str, str]]) -> bool:
    return all(line_names_target(line, target) for target in targets)


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def parse_binding_blocks(text: str) -> list[dict[str, str]]:
    """Split a receipt into runs of binding ``key=value`` lines.

    A blank line or a non-field line ends the current run, so prose that merely
    mentions a field cannot create a block.  A repeated key, or the presence of
    the other anchor, starts a new block, which keeps a closure block and an
    admission block in the same file separate.
    """
    blocks: list[dict[str, str]] = []
    current: dict[str, str] = {}

    def flush() -> None:
        nonlocal current
        if current:
            blocks.append(current)
            current = {}

    for raw in text.splitlines():
        cleaned = clean_line(raw)
        if not cleaned:
            flush()
            continue
        match = BINDING_FIELD.match(cleaned)
        if not match:
            flush()
            continue
        key = match.group(1).lower()
        value = match.group(2).strip()
        if key in current:
            flush()
        elif key in BINDING_ANCHORS:
            other = (
                "admission_record" if key == "claim_evidence" else "claim_evidence"
            )
            if other in current:
                flush()
        current[key] = value
    flush()
    return blocks


def block_transition(block: dict[str, str]) -> str:
    return (block.get("transition") or block.get("status") or "").strip().lower()


def evidence_blocks(
    receipts: list[tuple[str, str]],
) -> list[tuple[str, dict[str, str]]]:
    blocks: list[tuple[str, dict[str, str]]] = []
    for label, text in receipts:
        for block in parse_binding_blocks(text):
            blocks.append((label, block))
    return blocks


def _dig(value) -> str:
    return value.strip().lower() if isinstance(value, str) else ""


def _path_value(record: dict, path: tuple[str, ...]) -> str:
    node: object = record
    for key in path:
        node = node.get(key) if isinstance(node, dict) else None
    return _dig(node)


def record_answer_sha256(record: dict) -> str:
    for path in (
        ("answer_sha256",),
        ("observation", "answer_sha256"),
        ("certificate", "answer_sha256"),
        ("adjudication", "answer_sha256"),
        ("digests", "answer_sha256"),
    ):
        value = _path_value(record, path)
        if value:
            return value
    return ""


def record_object_sha256(record: dict) -> str:
    for path in (
        ("object_sha256",),
        ("verdict", "object_sha256"),
        ("adjudication", "object_sha256"),
        ("artifact", "sha256"),
        ("digests", "object_sha256"),
    ):
        value = _path_value(record, path)
        if value:
            return value
    return ""


def record_target(record: dict) -> str:
    for path in (
        ("task",),
        ("observation", "task"),
        ("adjudication", "task"),
        ("verdict", "theorem"),
        ("transcript", "verdict_line", "theorem"),
        ("theorem",),
    ):
        node: object = record
        for key in path:
            node = node.get(key) if isinstance(node, dict) else None
        if isinstance(node, str) and node.strip():
            return node.strip()
    return ""


def record_not_admitted(record: dict) -> bool:
    """True when the record itself denies admission.

    A record may carry a boolean ``admission``/``admitted`` field (for example
    ``verdict.admitted``); a false value refuses the claim.  A ``status`` or
    ``transition`` of ``refused``/``rejected``/``failed`` also refuses.
    """

    def walk(node: object) -> bool:
        if isinstance(node, dict):
            for key, value in node.items():
                low = str(key).lower()
                if low in ("admitted", "admission") and isinstance(value, bool):
                    if not value:
                        return True
                if low in ("status", "transition") and isinstance(value, str):
                    if value.strip().lower() in {"refused", "rejected", "failed"}:
                        return True
                if walk(value):
                    return True
        elif isinstance(node, list):
            return any(walk(item) for item in node)
        return False

    return walk(record)


def value_names_value(haystack: str, needle: str) -> bool:
    """True when ``haystack`` names ``needle`` (a theorem token or a task)."""
    needle = needle.strip()
    if not needle:
        return True
    if THEOREM_TOKEN.fullmatch(needle):
        return (
            re.search(
                r"(?<![A-Za-z0-9_])" + re.escape(needle) + r"(?![A-Za-z0-9_])",
                haystack,
            )
            is not None
        )
    return (
        re.search(
            r"(?i)(?<![A-Za-z0-9])" + re.escape(needle) + r"(?![A-Za-z0-9])",
            haystack,
        )
        is not None
    )


def block_target_matches_subject(
    block_target: str, targets: list[tuple[str, str]]
) -> bool:
    return all(line_names_target(block_target, target) for target in targets)


def evaluate_closure(
    blocks: list[tuple[str, dict[str, str]]],
    targets: list[tuple[str, str]],
    reader,
) -> dict:
    claim_blocks = [(label, block) for label, block in blocks if "claim_evidence" in block]
    if not claim_blocks:
        return {"ok": False, "reason": "subject-claim-without-verdict"}
    first_failure: dict | None = None
    for _label, block in claim_blocks:
        path = block.get("claim_evidence", "").strip()
        digest = block.get("claim_evidence_sha256", "").strip().lower()
        target = block.get("target", "").strip()
        if not path or not HEX64.match(digest) or block_transition(block) != "checked":
            first_failure = first_failure or {
                "reason": "subject-claim-without-verdict",
                "block": block,
            }
            continue
        data = reader(path) if reader is not None else None
        if data is None:
            first_failure = first_failure or {
                "reason": "subject-claim-evidence-unreadable",
                "block": block,
            }
            continue
        if sha256_hex(data) != digest:
            first_failure = first_failure or {
                "reason": "subject-claim-evidence-digest-mismatch",
                "block": block,
            }
            continue
        text = data.decode("utf-8", errors="replace")
        if targets and not (target and block_target_matches_subject(target, targets)):
            first_failure = first_failure or {
                "reason": "subject-verdict-theorem-mismatch",
                "block": block,
            }
            continue
        verdicts = [(path, kind, line) for kind, line in receipt_evidence(text)["verdict"]]
        if not verdicts:
            first_failure = first_failure or {
                "reason": "subject-claim-evidence-without-verdict",
                "block": block,
            }
            continue
        match = find_matching_evidence(verdicts, targets)
        if match is None:
            first_failure = first_failure or {
                "reason": "subject-verdict-theorem-mismatch",
                "block": block,
                "evidence_lines": verdicts,
            }
            continue
        return {"ok": True, "evidence": match, "block": block}
    return first_failure or {"ok": False, "reason": "subject-claim-without-verdict"}


def evaluate_admission(
    blocks: list[tuple[str, dict[str, str]]],
    targets: list[tuple[str, str]],
    reader,
) -> dict:
    admission_blocks = [
        (label, block) for label, block in blocks if "admission_record" in block
    ]
    if not admission_blocks:
        return {"ok": False, "reason": "subject-admission-without-strict-admission"}
    first_failure: dict | None = None
    for _label, block in admission_blocks:
        path = block.get("admission_record", "").strip()
        digest = block.get("record_sha256", "").strip().lower()
        answer = block.get("answer_sha256", "").strip().lower()
        obj = block.get("object_sha256", "").strip().lower()
        target = block.get("target", "").strip()
        if (
            not path
            or not HEX64.match(digest)
            or not HEX64.match(answer)
            or not HEX64.match(obj)
            or block_transition(block) != "admitted"
        ):
            first_failure = first_failure or {
                "reason": "subject-admission-without-strict-admission",
                "block": block,
            }
            continue
        data = reader(path) if reader is not None else None
        if data is None:
            first_failure = first_failure or {
                "reason": "subject-admission-record-unreadable",
                "block": block,
            }
            continue
        if sha256_hex(data) != digest:
            first_failure = first_failure or {
                "reason": "subject-admission-record-digest-mismatch",
                "block": block,
            }
            continue
        try:
            record = json.loads(data.decode("utf-8", errors="replace"))
        except json.JSONDecodeError:
            record = None
        if not isinstance(record, dict):
            first_failure = first_failure or {
                "reason": "subject-admission-record-unreadable",
                "block": block,
            }
            continue
        record_answer = record_answer_sha256(record)
        record_object = record_object_sha256(record)
        record_task = record_target(record)
        if not record_answer or not record_object or not record_task:
            first_failure = first_failure or {
                "reason": "subject-admission-record-identity-mismatch",
                "block": block,
            }
            continue
        if record_answer != answer or record_object != obj:
            first_failure = first_failure or {
                "reason": "subject-admission-record-identity-mismatch",
                "block": block,
            }
            continue
        if record_not_admitted(record):
            first_failure = first_failure or {
                "reason": "subject-admission-record-refused",
                "block": block,
            }
            continue
        if targets:
            if not target or not block_target_matches_subject(target, targets):
                first_failure = first_failure or {
                    "reason": "subject-admission-record-target-mismatch",
                    "block": block,
                }
                continue
            if not value_names_value(record_task, target):
                first_failure = first_failure or {
                    "reason": "subject-admission-record-target-mismatch",
                    "block": block,
                }
                continue
            if not block_target_matches_subject(record_task, targets):
                first_failure = first_failure or {
                    "reason": "subject-admission-record-target-mismatch",
                    "block": block,
                }
                continue
        elif target and not value_names_value(record_task, target):
            first_failure = first_failure or {
                "reason": "subject-admission-record-target-mismatch",
                "block": block,
            }
            continue
        summary = (
            f"record={record_task} answer_sha256={record_answer} "
            f"object_sha256={record_object} transition=admitted"
        )
        return {"ok": True, "evidence": (path, "admission-record", summary), "block": block}
    return first_failure or {
        "ok": False,
        "reason": "subject-admission-without-strict-admission",
    }


def find_matching_evidence(
    lines: list[tuple[str, str, str]], targets: list[tuple[str, str]]
) -> tuple[str, str, str] | None:
    for label, kind, line in lines:
        if line_matches_targets(line, targets):
            return (label, kind, line)
    return None


# --- subject word extraction ------------------------------------------------


def _words_present(subject: str, regex: re.Pattern[str]) -> list[str]:
    found: list[tuple[int, str]] = []
    for match in regex.finditer(subject):
        found.append((match.start(), match.group(0).lower()))
    found.sort()
    words: list[str] = []
    for _, word in found:
        if word not in words:
            words.append(word)
    return words


def claim_words(subject: str) -> list[str]:
    return _words_present(subject, CLAIM_WORD_RE)


def admission_words(subject: str) -> list[str]:
    return _words_present(subject, ADMISSION_WORD_RE)


# --- the decision -----------------------------------------------------------


def decide(subject: str, receipts: list[tuple[str, str]], reader=None) -> dict:
    closure = claim_words(subject)
    admission = admission_words(subject)
    decision = {
        "status": "pass",
        "reason": "no-claim-word",
        "closure_words": closure,
        "admission_words": admission,
        "targets": [],
        "verdict_evidence": None,
        "admission_evidence": None,
        "evidence_lines": [],
    }
    if not closure and not admission:
        return decision

    known_candidates = build_known_candidates(receipts)
    targets = subject_targets(subject, known_candidates)
    decision["targets"] = targets
    blocks = evidence_blocks(receipts)

    if closure:
        result = evaluate_closure(blocks, targets, reader)
        if not result.get("ok"):
            decision.update(status="refuse", reason=result["reason"])
            decision["detail"] = result.get("block")
            decision["evidence_lines"] = result.get("evidence_lines", [])
            return decision
        decision["verdict_evidence"] = result["evidence"]

    if admission:
        result = evaluate_admission(blocks, targets, reader)
        if not result.get("ok"):
            decision.update(status="refuse", reason=result["reason"])
            decision["detail"] = result.get("block")
            return decision
        decision["admission_evidence"] = result["evidence"]

    decision.update(status="pass", reason="evidence-matched")
    return decision


def quote(text: str) -> str:
    return json.dumps(text, ensure_ascii=False)


def report(subject: str, decision: dict) -> int:
    if decision["status"] == "pass":
        if decision["reason"] == "no-claim-word":
            print(f"PASS subject={quote(subject)} reason=no-claim-word")
            return 0
        parts = [f"PASS subject={quote(subject)}"]
        if decision["closure_words"]:
            parts.append(f"words={','.join(decision['closure_words'])}")
        if decision["admission_words"]:
            parts.append(f"admission_words={','.join(decision['admission_words'])}")
        if decision["targets"]:
            parts.append(f"targets={','.join(text for _, text in decision['targets'])}")
        if decision["verdict_evidence"]:
            label, kind, line = decision["verdict_evidence"]
            parts.append(f"receipt={label} evidence={kind} line={quote(line)}")
        if decision["admission_evidence"]:
            label, kind, line = decision["admission_evidence"]
            parts.append(
                f"admission_receipt={label} admission_evidence={kind} "
                f"admission_line={quote(line)}"
            )
        print(" ".join(parts))
        return 0

    parts = [f"REFUSED {decision['reason']}"]
    if decision["closure_words"]:
        parts.append(f"words={','.join(decision['closure_words'])}")
    if decision["admission_words"]:
        parts.append(f"admission_words={','.join(decision['admission_words'])}")
    if decision["targets"]:
        parts.append(f"targets={','.join(text for _, text in decision['targets'])}")
    parts.append(f"subject={quote(subject)}")
    print(" ".join(parts))

    hints = {
        "subject-claim-without-verdict": (
            "a closure claim needs a receipt block: claim_evidence=<path> "
            "claim_evidence_sha256=<64 hex> transition=checked [target=...]"
        ),
        "subject-claim-evidence-unreadable": (
            "the named claim_evidence is not a readable repository file"
        ),
        "subject-claim-evidence-digest-mismatch": (
            "claim_evidence bytes do not match claim_evidence_sha256"
        ),
        "subject-claim-evidence-without-verdict": (
            "the named claim_evidence contains no CheckedVerdict or kernel-theorem line"
        ),
        "subject-admission-without-strict-admission": (
            "an admission claim needs a receipt block: admission_record=<path> "
            "record_sha256=<64 hex> answer_sha256=<64 hex> object_sha256=<64 hex> "
            "transition=admitted [target=...]; a banner alone is not authority"
        ),
        "subject-admission-record-unreadable": (
            "the named admission_record is not a readable JSON object"
        ),
        "subject-admission-record-digest-mismatch": (
            "admission_record bytes do not match record_sha256"
        ),
        "subject-admission-record-identity-mismatch": (
            "the record's answer_sha256/object_sha256/task do not match the block"
        ),
        "subject-admission-record-refused": (
            "the record says admitted/admission is false or reports a refused status"
        ),
        "subject-admission-record-target-mismatch": (
            "the record's task/theorem does not match target= or the subject"
        ),
    }
    hint = hints.get(decision["reason"])
    if hint:
        print(f"  {hint}", file=sys.stderr)
    elif decision["reason"] == "subject-verdict-theorem-mismatch":
        if decision["targets"]:
            missing = [text for _, text in decision["targets"]]
            print(
                f"  the qualifying line/block does not name: {', '.join(missing)}",
                file=sys.stderr,
            )
        for _label, _kind, line in decision.get("evidence_lines") or []:
            print(f"  evidence: {line}", file=sys.stderr)
    return 1


# --- self-test --------------------------------------------------------------

TASK = "x86.bignum_madd.BIGNUM_MADD_CORRECT"
THEOREM = "BIGNUM_MADD_CORRECT"
ANSWER = "a" * 64
OBJECT = "b" * 64
RECORD_PATH = (
    "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/"
    "observation.json"
)
VERDICT_TEXT = (
    "CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e49 "
    "hyp=0 mask=[1, 2, 3]\n"
)
KERNEL_TEXT = "MADD_PASS_CARRIES hyps=0 stamp=[1; 2; 3]\n"
PROVE_TEXT = "let th = prove (concl, NUM_RING) in\n"


def _hash(text: str) -> str:
    return sha256_hex(text.encode("utf-8"))


def _closure_block(
    evidence: str,
    text: str,
    *,
    target: str | None = None,
    digest: str | None = None,
    transition: str = "checked",
) -> str:
    lines = [
        f"claim_evidence={evidence}",
        f"claim_evidence_sha256={digest if digest is not None else _hash(text)}",
        f"transition={transition}",
    ]
    if target is not None:
        lines.append(f"target={target}")
    return "\n".join(lines) + "\n"


def _admission_json(*, admitted: bool | None = None, status: str = "checked") -> str:
    record = {
        "schema": "bound-observation/v1",
        "task": TASK,
        "observation": {"status": status, "answer_sha256": ANSWER, "task": TASK},
        "verdict": {
            "status": status,
            "object_sha256": OBJECT,
            "theorem": THEOREM,
        },
        "adjudication": {
            "answer_sha256": ANSWER,
            "object_sha256": OBJECT,
            "task": TASK,
        },
    }
    if admitted is not None:
        record["verdict"]["admitted"] = admitted
    return json.dumps(record, sort_keys=True)


def _admission_block(
    record_text: str,
    *,
    target: str = TASK,
    digest: str | None = None,
    answer: str = ANSWER,
    obj: str = OBJECT,
    transition: str = "admitted",
) -> str:
    return "\n".join(
        [
            f"admission_record={RECORD_PATH}",
            f"record_sha256={digest if digest is not None else _hash(record_text)}",
            f"answer_sha256={answer}",
            f"object_sha256={obj}",
            f"transition={transition}",
            f"target={target}",
        ]
    ) + "\n"


def _case(
    name: str,
    subject: str,
    receipts: list[tuple[str, str]],
    expect_pass: bool,
    expect_reason: str | None = None,
    records: dict[str, str] | None = None,
) -> dict:
    return {
        "name": name,
        "subject": subject,
        "receipts": receipts,
        "expect_pass": expect_pass,
        "expect_reason": expect_reason,
        "records": records or {},
    }


ADMISSION_SUBJECT = "T11.66.3b: the emitter-only x86 madd answer is admitted"
VALID_RECORD = _admission_json()
VALID_ADMISSION_RECEIPT = _admission_block(VALID_RECORD)

SELF_TEST_CASES = [
    _case(
        "benign-subject-passes",
        "T11.77: record the subject rule and advance the queue",
        [],
        True,
    ),
    _case(
        "hyphenated-strict-admission-is-not-a-claim",
        "T11.77: add the fresh-name and strict-admission items",
        [],
        True,
    ),
    _case(
        "standalone-admission-is-a-claim",
        "T11.x: record the admission gate",
        [],
        False,
        "subject-admission-without-strict-admission",
    ),
    _case(
        "admits-is-an-admission-claim",
        "T11.x: the answer admits the claim",
        [],
        False,
        "subject-admission-without-strict-admission",
    ),
    _case(
        "close-without-receipt-refused",
        "T11.66.3b: close the terminal exit stitch architecture-neutrally",
        [],
        False,
        "subject-claim-without-verdict",
    ),
    _case(
        "close-with-bound-verdict-passes",
        "T11.x: close BIGNUM_MADD_CORRECT",
        [("r.md", _closure_block("evidence.md", VERDICT_TEXT, target=THEOREM))],
        True,
        records={"evidence.md": VERDICT_TEXT},
    ),
    _case(
        "close-with-kernel-record-passes",
        "T11.73: prove the last-term product",
        [("r.md", _closure_block("kernel.md", KERNEL_TEXT))],
        True,
        records={"kernel.md": KERNEL_TEXT},
    ),
    _case(
        "close-with-prove-block-alone-refused",
        "T11.73: prove the last-term product",
        [("r.md", PROVE_TEXT)],
        False,
        "subject-claim-without-verdict",
    ),
    _case(
        "prove-block-as-claim-evidence-refused",
        "T11.73: prove the last-term product",
        [("r.md", _closure_block("prove.md", PROVE_TEXT))],
        False,
        "subject-claim-evidence-without-verdict",
        records={"prove.md": PROVE_TEXT},
    ),
    _case(
        "claim-evidence-digest-mismatch-refused",
        "T11.x: close BIGNUM_MADD_CORRECT",
        [("r.md", _closure_block("evidence.md", VERDICT_TEXT, target=THEOREM, digest="0" * 64))],
        False,
        "subject-claim-evidence-digest-mismatch",
        records={"evidence.md": VERDICT_TEXT},
    ),
    _case(
        "claim-evidence-unreadable-refused",
        "T11.x: close BIGNUM_MADD_CORRECT",
        [("r.md", _closure_block("missing.md", VERDICT_TEXT, target=THEOREM))],
        False,
        "subject-claim-evidence-unreadable",
    ),
    _case(
        "unrelated-receipt-verdict-refused",
        "T11.x: close BIGNUM_MADD_CORRECT",
        [("r.md", "CheckedVerdict theorem=BIGNUM_MADD_CORRECT hyp=0\n")],
        False,
        "subject-claim-without-verdict",
    ),
    _case(
        "unrelated-claim-evidence-refused",
        "T11.x: close BIGNUM_MADD_CORRECT",
        [
            ("r.md", _closure_block("unrelated.md", "no verdict here\n", target=THEOREM)),
            ("other.md", VERDICT_TEXT),
        ],
        False,
        "subject-claim-evidence-without-verdict",
        records={"unrelated.md": "no verdict here\n"},
    ),
    _case(
        "theorem-match-passes",
        "T11.x: close BIGNUM_MADD_CORRECT",
        [("r.md", _closure_block("evidence.md", VERDICT_TEXT, target=THEOREM))],
        True,
        records={"evidence.md": VERDICT_TEXT},
    ),
    _case(
        "theorem-mismatch-refused",
        "T11.x: close BIGNUM_MADD_CORRECT",
        [
            (
                "r.md",
                _closure_block(
                    "add.md",
                    "CheckedVerdict theorem=BIGNUM_ADD_CORRECT hyp=0\n",
                    target=THEOREM,
                ),
            )
        ],
        False,
        "subject-verdict-theorem-mismatch",
        records={"add.md": "CheckedVerdict theorem=BIGNUM_ADD_CORRECT hyp=0\n"},
    ),
    _case(
        "candidate-match-passes",
        "T11.x: close the madd candidate",
        [("r.md", _closure_block("evidence.md", VERDICT_TEXT, target=TASK))],
        True,
        records={"evidence.md": VERDICT_TEXT},
    ),
    _case(
        "candidate-mismatch-refused",
        "T11.x: close the madd candidate",
        [
            (
                "r.md",
                _closure_block(
                    "add.md",
                    "CheckedVerdict theorem=BIGNUM_ADD_CORRECT source=arm.bignum_add.BIGNUM_ADD_CORRECT\n",
                    target=TASK,
                ),
            )
        ],
        False,
        "subject-verdict-theorem-mismatch",
        records={"add.md": "CheckedVerdict theorem=BIGNUM_ADD_CORRECT source=arm.bignum_add.BIGNUM_ADD_CORRECT\n"},
    ),
    _case(
        "admitted-without-receipt-refused",
        ADMISSION_SUBJECT,
        [],
        False,
        "subject-admission-without-strict-admission",
    ),
    _case(
        "admitted-with-only-checkedverdict-refused",
        ADMISSION_SUBJECT,
        [("r.md", VERDICT_TEXT)],
        False,
        "subject-admission-without-strict-admission",
    ),
    _case(
        "admitted-with-sealed-banner-only-refused",
        ADMISSION_SUBJECT,
        [
            (
                "r.md",
                "sealed: ADMITTED theorem=BIGNUM_MADD_CORRECT "
                "source=x86.bignum_madd.BIGNUM_MADD_CORRECT\n",
            )
        ],
        False,
        "subject-admission-without-strict-admission",
    ),
    _case(
        "admitted-with-status-banner-only-refused",
        ADMISSION_SUBJECT,
        [
            (
                "r.md",
                "status=admitted theorem=BIGNUM_MADD_CORRECT "
                "source=x86.bignum_madd.BIGNUM_MADD_CORRECT\n",
            )
        ],
        False,
        "subject-admission-without-strict-admission",
    ),
    _case(
        "admitted-with-valid-record-passes",
        ADMISSION_SUBJECT,
        [("r.md", VALID_ADMISSION_RECEIPT)],
        True,
        records={RECORD_PATH: VALID_RECORD},
    ),
    _case(
        "admission-record-digest-mismatch-refused",
        ADMISSION_SUBJECT,
        [("r.md", _admission_block(VALID_RECORD, digest="0" * 64))],
        False,
        "subject-admission-record-digest-mismatch",
        records={RECORD_PATH: VALID_RECORD},
    ),
    _case(
        "admission-record-identity-mismatch-refused",
        ADMISSION_SUBJECT,
        [("r.md", _admission_block(VALID_RECORD, answer="c" * 64))],
        False,
        "subject-admission-record-identity-mismatch",
        records={RECORD_PATH: VALID_RECORD},
    ),
    _case(
        "admission-record-target-mismatch-refused",
        ADMISSION_SUBJECT,
        [("r.md", _admission_block(VALID_RECORD, target="BIGNUM_ADD_CORRECT"))],
        False,
        "subject-admission-record-target-mismatch",
        records={RECORD_PATH: VALID_RECORD},
    ),
    _case(
        "admission-record-refused-if-admitted-false",
        ADMISSION_SUBJECT,
        [("r.md", _admission_block(_admission_json(admitted=False)))],
        False,
        "subject-admission-record-refused",
        records={RECORD_PATH: _admission_json(admitted=False)},
    ),
    _case(
        "admission-record-unreadable-refused",
        ADMISSION_SUBJECT,
        [("r.md", _admission_block(VALID_RECORD))],
        False,
        "subject-admission-record-unreadable",
    ),
    _case(
        "both-closure-and-admission-pass",
        "T11.x: close the madd candidate and the answer is admitted",
        [
            ("v.md", _closure_block("evidence.md", VERDICT_TEXT, target=TASK)),
            ("a.md", VALID_ADMISSION_RECEIPT),
        ],
        True,
        records={"evidence.md": VERDICT_TEXT, RECORD_PATH: VALID_RECORD},
    ),
    _case(
        "closure-without-admission-refused",
        "T11.x: close the madd candidate and the answer is admitted",
        [
            ("v.md", _closure_block("evidence.md", VERDICT_TEXT, target=TASK)),
            ("a.md", "sealed: ADMITTED theorem=BIGNUM_MADD_CORRECT\n"),
        ],
        False,
        "subject-admission-without-strict-admission",
        records={"evidence.md": VERDICT_TEXT},
    ),
    _case(
        "negative-prose-is-not-a-verdict",
        "T11.x: close the candidate",
        [("r.md", "The sealed path returns no `CheckedVerdict`; the residual is 6.\n")],
        False,
        "subject-claim-without-verdict",
    ),
    _case(
        "prose-mentioning-hyps-is-not-a-record",
        "T11.73: prove the last-term product",
        [
            (
                "r.md",
                "The constructor `MADD_PASS_CARRIES` is proved with `hyps=0` in the "
                "stamped kernel.\n",
            )
        ],
        False,
        "subject-claim-without-verdict",
    ),
    _case(
        "hyps-alone-is-not-a-record",
        "T11.73: prove the last-term product",
        [("r.md", "# hyps=0\n")],
        False,
        "subject-claim-without-verdict",
    ),
    _case(
        "fabricated-receipt-refused",
        "T11.x: close the candidate",
        [("r.md", "This receipt intends to close the candidate later.\n")],
        False,
        "subject-claim-without-verdict",
    ),
]


def self_test() -> int:
    failures = 0
    for case in SELF_TEST_CASES:
        name = case["name"]
        expect_pass = case["expect_pass"]
        expect_reason = case["expect_reason"]
        records = case["records"]

        def reader(path: str, records: dict[str, str] = records) -> bytes | None:
            return records[path].encode("utf-8") if path in records else None

        decision = decide(case["subject"], case["receipts"], reader)
        got_pass = decision["status"] == "pass"
        reason_ok = expect_pass or decision["reason"] == expect_reason
        ok = got_pass == expect_pass and reason_ok
        detail = ""
        if not ok:
            detail = (
                f" (got {decision['status']}/{decision['reason']}, "
                f"expected pass={expect_pass}/{expect_reason})"
            )
        print(f"commit_subject_check self-test {'ok' if ok else 'FAIL'} {name}{detail}")
        if not ok:
            failures += 1
    if failures:
        print(f"commit_subject_check self-test FAILED: {failures} case(s)")
        return 1
    print(f"commit_subject_check self-test ok: {len(SELF_TEST_CASES)} cases")
    return 0


# --- git and file inputs ----------------------------------------------------


def git(repo: str, *args: str, check: bool = True) -> subprocess.CompletedProcess:
    return subprocess.run(
        ["git", "-C", repo, *args],
        capture_output=True,
        text=True,
        check=check,
    )


def resolve_root(path: str) -> str | None:
    try:
        out = git(path, "rev-parse", "--show-toplevel", check=False)
    except FileNotFoundError:
        return None
    if out.returncode == 0:
        return out.stdout.strip()
    return os.path.abspath(path) if os.path.isdir(path) else None


def read_text(path: str) -> str:
    with open(path, "r", encoding="utf-8", errors="replace") as handle:
        return handle.read()


def stdin_text() -> str:
    """Read stdin only when it is actually ready, so a hook cannot block."""
    try:
        if sys.stdin is None or sys.stdin.isatty():
            return ""
        try:
            ready, _, _ = select.select([sys.stdin], [], [], 0.0)
        except (OSError, ValueError):
            ready = [sys.stdin]
        if not ready:
            return ""
        return sys.stdin.read()
    except (OSError, ValueError):
        return ""


def commit_message(root: str) -> str:
    try:
        out = git(root, "rev-parse", "--git-path", "COMMIT_EDITMSG", check=False)
    except FileNotFoundError:
        return ""
    if out.returncode != 0:
        return ""
    path = out.stdout.strip()
    if not path:
        return ""
    if not os.path.isabs(path):
        path = os.path.join(root, path)
    if os.path.isfile(path):
        return read_text(path)
    return ""


def index_text(root: str, path: str) -> str:
    """Read a staged blob.  The working tree is never consulted."""
    out = git(root, "show", f":{path}", check=False)
    return out.stdout if out.returncode == 0 else ""


def git_bytes(root: str, *args: str) -> subprocess.CompletedProcess:
    """Run git and keep the raw bytes, so an evidence digest is reproducible."""
    return subprocess.run(
        ["git", "-C", root, *args],
        capture_output=True,
        check=False,
    )


class RepoView:
    """Resolve a repo-relative evidence path in the authoritative tree.

    ``working`` reads the working tree; ``index`` reads the staged blob only
    (never the working tree); ``commit`` reads the named commit.  A path that is
    not present in the authoritative tree is unreadable, so a post-stage or
    post-commit edit cannot satisfy a claim.
    """

    def __init__(self, root: str, mode: str = "working", rev: str | None = None):
        self.root = root
        self.mode = mode
        self.rev = rev

    def read(self, path: str) -> bytes | None:
        rel = path.strip()
        if not rel or os.path.isabs(rel):
            return None
        normalized = os.path.normpath(rel)
        if normalized == "." or normalized.startswith(".."):
            return None
        if self.mode == "index":
            out = git_bytes(self.root, "show", f":{normalized}")
            return out.stdout if out.returncode == 0 else None
        if self.mode == "commit":
            out = git_bytes(self.root, "show", f"{self.rev}:{normalized}")
            return out.stdout if out.returncode == 0 else None
        full = os.path.join(self.root, normalized)
        if os.path.isfile(full):
            with open(full, "rb") as handle:
                return handle.read()
        return None


def commit_text(root: str, rev: str, path: str) -> str:
    out = git(root, "show", f"{rev}:{path}", check=False)
    return out.stdout if out.returncode == 0 else ""


def staged_receipts(root: str) -> list[tuple[str, str]]:
    out = git(
        root,
        "diff",
        "--cached",
        "--name-only",
        "--diff-filter=ACMRT",
        check=False,
    )
    paths = [
        line
        for line in out.stdout.splitlines()
        if line.startswith("research/receipts/")
    ]
    return [(path, index_text(root, path)) for path in paths]


def commit_receipts(root: str, rev: str) -> list[tuple[str, str]]:
    out = git(
        root,
        "diff-tree",
        "--no-commit-id",
        "--name-only",
        "-r",
        "--root",
        rev,
        check=False,
    )
    paths = [
        line
        for line in out.stdout.splitlines()
        if line.startswith("research/receipts/")
    ]
    return [(path, commit_text(root, rev, path)) for path in paths]


def explicit_receipts(files: list[str], dirs: list[str]) -> list[tuple[str, str]]:
    receipts: list[tuple[str, str]] = []
    for path in files:
        if not os.path.isfile(path):
            raise FileNotFoundError(path)
        receipts.append((path, read_text(path)))
    for directory in dirs:
        if not os.path.isdir(directory):
            raise NotADirectoryError(directory)
        for base, _, names in os.walk(directory):
            for name in sorted(names):
                path = os.path.join(base, name)
                if os.path.isfile(path):
                    receipts.append((path, read_text(path)))
    return receipts


def dedupe(receipts: list[tuple[str, str]]) -> list[tuple[str, str]]:
    seen: set[str] = set()
    unique: list[tuple[str, str]] = []
    for label, text in receipts:
        if label in seen:
            continue
        seen.add(label)
        unique.append((label, text))
    return unique


def subject_from_message(text: str) -> str:
    """The commit subject: the first non-empty, non-comment line."""
    for line in text.splitlines():
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        return stripped
    return ""


# --- main -------------------------------------------------------------------


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description=(
            "Refuse a commit subject that claims a verification step or an "
            "admission without a staged qualifying receipt."
        )
    )
    parser.add_argument("subject", nargs="?", help="the subject to check")
    parser.add_argument(
        "--staged",
        action="store_true",
        help="read receipts from the index and the message from stdin/COMMIT_EDITMSG",
    )
    parser.add_argument("--commit", metavar="REV", help="audit the subject and receipts of REV")
    parser.add_argument("--message-file", metavar="PATH", help="read the message from PATH")
    parser.add_argument("--message-text", metavar="TEXT", help="use TEXT as the commit message")
    parser.add_argument(
        "--receipt",
        action="append",
        default=[],
        metavar="PATH",
        help="a receipt file to consider (repeatable)",
    )
    parser.add_argument(
        "--receipt-dir",
        action="append",
        default=[],
        metavar="DIR",
        help="a directory of receipt files to consider (repeatable)",
    )
    parser.add_argument(
        "--repo",
        default=".",
        metavar="DIR",
        help="repository or directory (default: .)",
    )
    parser.add_argument("--selftest", action="store_true", help="run the built-in cases")
    return parser


def main(argv: list[str]) -> int:
    args = build_parser().parse_args(argv[1:])
    if args.selftest:
        return self_test()

    root = resolve_root(args.repo)

    if args.commit:
        if args.subject or args.message_file or args.message_text:
            print(
                "commit_subject_check: give either --commit or a subject/message, not both",
                file=sys.stderr,
            )
            return 2
        if root is None:
            print(f"commit_subject_check: not a git repository: {args.repo}", file=sys.stderr)
            return 2
        subject_out = git(root, "log", "-1", "--format=%s", args.commit, check=False)
        if subject_out.returncode != 0:
            print(f"commit_subject_check: no such commit: {args.commit}", file=sys.stderr)
            return 2
        subject = subject_out.stdout.strip()
        receipts = commit_receipts(root, args.commit)
    else:
        if args.subject is not None:
            subject = args.subject
        elif args.message_text is not None:
            subject = subject_from_message(args.message_text)
        elif args.message_file is not None:
            subject = subject_from_message(read_text(args.message_file))
        elif args.staged:
            if root is None:
                print(f"commit_subject_check: not a git repository: {args.repo}", file=sys.stderr)
                return 2
            text = stdin_text()
            if not text:
                text = commit_message(root)
            subject = subject_from_message(text)
        else:
            print(
                "commit_subject_check: give a subject, or use --staged/--commit/--message-file",
                file=sys.stderr,
            )
            return 2
        receipts = []
        if args.staged:
            if root is None:
                print(f"commit_subject_check: not a git repository: {args.repo}", file=sys.stderr)
                return 2
            receipts.extend(staged_receipts(root))

    try:
        receipts.extend(explicit_receipts(args.receipt, args.receipt_dir))
    except FileNotFoundError as error:
        print(f"commit_subject_check: no such receipt: {error}", file=sys.stderr)
        return 2
    except NotADirectoryError as error:
        print(f"commit_subject_check: not a directory: {error}", file=sys.stderr)
        return 2

    if not subject:
        print(
            "commit_subject_check: no commit subject found "
            "(give one, or use --staged/--message-file/--commit)",
            file=sys.stderr,
        )
        return 2

    if args.commit:
        view: RepoView | None = RepoView(root, "commit", args.commit)
    elif args.staged:
        view = RepoView(root, "index")
    elif root is not None:
        view = RepoView(root, "working")
    else:
        view = None

    decision = decide(
        subject, dedupe(receipts), view.read if view is not None else None
    )
    return report(subject, decision)


if __name__ == "__main__":
    sys.exit(main(sys.argv))
