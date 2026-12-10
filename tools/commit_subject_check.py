#!/usr/bin/env python3
"""tools/commit_subject_check.py — refuse unsupported claim/admission subjects (T11.77.5).

Two kinds of subject word are treated differently:

* **closure words** — ``prove``/``proves``/``proved``/``close``/``closes``/
  ``closed``/``completes``/``completed`` — require a staged receipt under
  ``research/receipts/`` that quotes a ``CheckedVerdict`` record or a
  kernel-theorem line (``hyps=0`` with a theorem name, or a ``prove (`` block);
* **admission words** — ``admit``/``admits``/``admitted``/``admission`` (a
  standalone ``admission``; ``strict-admission`` is a hyphenated task label, not
  a claim) — require a staged receipt that quotes a strict-admission line,
  ``sealed: ADMITTED`` or ``status=admitted``.  A ``CheckedVerdict`` alone is
  insufficient.

When the subject names a theorem (an uppercase identifier with an underscore,
e.g. ``BIGNUM_MADD_CORRECT``) or a known candidate (e.g. ``madd``, ``x86``),
every qualifying evidence line must name that same theorem/candidate.

Refusal names:

* ``subject-claim-without-verdict`` — a closure word has no verdict/kernel line;
* ``subject-admission-without-strict-admission`` — an admission word has no
  ``sealed: ADMITTED`` / ``status=admitted`` line (a ``CheckedVerdict`` alone is
  not enough);
* ``subject-verdict-theorem-mismatch`` — the qualifying line does not name the
  subject's theorem/candidate.

A subject with no closure or admission word always passes.

The four historical overclaims the check was written for:

* ``0543aa2`` — "close the terminal exit stitch architecture-neutrally"
* ``2490c5a`` — "close the emitted loop obligations"
* ``67a7bb0`` — "prove the last-term product; one acceptance formality remains"
* ``a34713e`` — "… the emitter-only x86 madd answer is admitted"

Usage
-----
    python3 tools/commit_subject_check.py "T11.x: close the thing"      # no receipt -> refuse
    python3 tools/commit_subject_check.py --staged                      # index + stdin/COMMIT_EDITMSG
    python3 tools/commit_subject_check.py --staged --message-file FILE  # commit-msg hook
    python3 tools/commit_subject_check.py --staged --message-text TEXT  # pre-commit hook
    python3 tools/commit_subject_check.py --commit REV                  # audit a historical commit
    python3 tools/commit_subject_check.py --subject "…" --receipt R     # test fixture
    python3 tools/commit_subject_check.py --selftest

Use ``--receipt PATH`` / ``--receipt-dir DIR`` to supply receipts for an explicit
subject.  An explicit subject does **not** scan the repository implicitly: with no
receipt argument it is checked against none, which is what the historical fixtures
require.

In ``--staged`` and ``--commit`` modes the receipt text is read from git (the index
or the named commit), not from the working tree, so a later edit to a receipt
cannot retroactively satisfy an earlier commit.  The check is offline and
reproducible.

``--staged`` falls back to ``.git/COMMIT_EDITMSG`` when stdin is empty, as
specified.  At *pre-commit* time that file may hold the previous or an aborted
message, so hooks should pass ``--message-file`` (the ``commit-msg`` hook does)
or ``--message-text`` rather than rely on the fallback.

Candidate matching is deliberately conservative: the subject must name an
uppercase theorem identifier or a candidate in the known vocabulary
(``KNOWN_CANDIDATES`` plus the ``theorem=``/``source=``/``task=`` components of
the staged receipts), and generic words are excluded.  A subject-only candidate
that appears in no receipt and is not in the vocabulary cannot be recognised.
"""

from __future__ import annotations

import argparse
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
PROVE_BLOCK = re.compile(r"\bprove\s*\(")

# Strict admission: a line that actually admits an answer, not a checked verdict.
STRICT_SEALED = re.compile(r"\bsealed\s*:\s*ADMITTED\b", re.IGNORECASE)
STRICT_STATUS = re.compile(r"\bstatus\s*=\s*admitted\b", re.IGNORECASE)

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


def is_strict_admission(line: str) -> bool:
    text = clean_line(line)
    return bool(STRICT_SEALED.search(text) or STRICT_STATUS.search(text))


def receipt_evidence(text: str) -> dict[str, list[tuple[str, str]]]:
    """Classify a receipt's qualifying lines.

    ``verdict`` lines satisfy a closure claim; ``admission`` lines satisfy an
    admission claim.  A line may be both (e.g. a strict-admission banner that
    also names a theorem).
    """
    verdicts: list[tuple[str, str]] = []
    admissions: list[tuple[str, str]] = []
    for line in text.splitlines():
        cleaned = clean_line(line)
        if not cleaned:
            continue
        if is_verdict_record(cleaned):
            verdicts.append(("CheckedVerdict", cleaned))
        elif KERNEL_RECORD.match(cleaned) or PROVE_BLOCK.search(cleaned):
            verdicts.append(("kernel-theorem", cleaned))
        if is_strict_admission(cleaned):
            admissions.append(("strict-admission", cleaned))
    # Prefer a genuine CheckedVerdict over a kernel-theorem line in the report.
    verdicts.sort(key=lambda item: 0 if item[0] == "CheckedVerdict" else 1)
    return {"verdict": verdicts, "admission": admissions}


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


def collect_evidence(
    receipts: list[tuple[str, str]],
) -> tuple[list[tuple[str, str, str]], list[tuple[str, str, str]]]:
    verdicts: list[tuple[str, str, str]] = []
    admissions: list[tuple[str, str, str]] = []
    for label, text in receipts:
        evidence = receipt_evidence(text)
        for kind, line in evidence["verdict"]:
            verdicts.append((label, kind, line))
        for kind, line in evidence["admission"]:
            admissions.append((label, kind, line))
    return verdicts, admissions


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


def decide(subject: str, receipts: list[tuple[str, str]]) -> dict:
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

    verdict_lines, admission_lines = collect_evidence(receipts)
    known_candidates = build_known_candidates(receipts)
    targets = subject_targets(subject, known_candidates)
    decision["targets"] = targets

    # Missing evidence is more fundamental than a target mismatch.
    if closure and not verdict_lines:
        decision.update(status="refuse", reason="subject-claim-without-verdict")
        return decision
    if admission and not admission_lines:
        decision.update(
            status="refuse", reason="subject-admission-without-strict-admission"
        )
        return decision

    verdict_match = find_matching_evidence(verdict_lines, targets) if closure else None
    admission_match = (
        find_matching_evidence(admission_lines, targets) if admission else None
    )

    if closure and verdict_match is None:
        decision.update(
            status="refuse",
            reason="subject-verdict-theorem-mismatch",
            evidence_lines=verdict_lines,
        )
        return decision
    if admission and admission_match is None:
        decision.update(
            status="refuse",
            reason="subject-verdict-theorem-mismatch",
            evidence_lines=admission_lines,
        )
        return decision

    decision.update(
        status="pass",
        reason="evidence-matched",
        verdict_evidence=verdict_match,
        admission_evidence=admission_match,
    )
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

    hint = {
        "subject-claim-without-verdict": (
            "no staged research/receipts/** file quotes a CheckedVerdict record "
            "or a kernel-theorem line"
        ),
        "subject-admission-without-strict-admission": (
            "no staged research/receipts/** file quotes a strict-admission line "
            "(`sealed: ADMITTED` or `status=admitted`)"
        ),
    }.get(decision["reason"])
    if hint:
        print(f"  {hint}", file=sys.stderr)
    elif decision["reason"] == "subject-verdict-theorem-mismatch":
        missing = [
            text
            for kind, text in decision["targets"]
            if not any(
                line_names_target(line, (kind, text))
                for _, _, line in decision["evidence_lines"]
            )
        ]
        print(
            f"  the qualifying line(s) do not name: {', '.join(missing)}",
            file=sys.stderr,
        )
        for label, kind, line in decision["evidence_lines"]:
            print(f"  {label}: [{kind}] {line}", file=sys.stderr)
    return 1


# --- self-test --------------------------------------------------------------

SELF_TEST_CASES = [
    # (name, subject, [(label, body)], expect_pass, expect_reason)
    (
        "benign-subject-passes",
        "T11.77: record the subject rule and advance the queue",
        [],
        True,
        None,
    ),
    (
        "hyphenated-strict-admission-is-not-a-claim",
        "T11.77: add the fresh-name and strict-admission items",
        [],
        True,
        None,
    ),
    (
        "standalone-admission-is-a-claim",
        "T11.x: record the admission gate",
        [],
        False,
        "subject-admission-without-strict-admission",
    ),
    (
        "admits-is-an-admission-claim",
        "T11.x: the answer admits the claim",
        [],
        False,
        "subject-admission-without-strict-admission",
    ),
    (
        "close-without-receipt-refused",
        "T11.66.3b: close the terminal exit stitch architecture-neutrally",
        [],
        False,
        "subject-claim-without-verdict",
    ),
    (
        "close-with-verdict-passes",
        "T11.66.3b: close the terminal exit stitch architecture-neutrally",
        [
            (
                "r.md",
                "CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=abc hyp=0\n",
            )
        ],
        True,
        None,
    ),
    (
        "admitted-without-receipt-refused",
        "T11.66.3b: the emitter-only x86 madd answer is admitted",
        [],
        False,
        "subject-admission-without-strict-admission",
    ),
    (
        "admitted-with-only-checkedverdict-refused",
        "T11.66.3b: the emitter-only x86 madd answer is admitted",
        [
            (
                "r.md",
                "CheckedVerdict theorem=BIGNUM_MADD_CORRECT "
                "source=x86.bignum_madd.BIGNUM_MADD_CORRECT\n",
            )
        ],
        False,
        "subject-admission-without-strict-admission",
    ),
    (
        "admitted-with-strict-sealed-passes",
        "T11.66.3b: the emitter-only x86 madd answer is admitted",
        [
            (
                "r.md",
                "sealed: ADMITTED theorem=BIGNUM_MADD_CORRECT "
                "source=x86.bignum_madd.BIGNUM_MADD_CORRECT\n",
            )
        ],
        True,
        None,
    ),
    (
        "admitted-with-status-admitted-passes",
        "T11.66.3b: the emitter-only x86 madd answer is admitted",
        [
            (
                "r.md",
                "status=admitted theorem=BIGNUM_MADD_CORRECT "
                "source=x86.bignum_madd.BIGNUM_MADD_CORRECT\n",
            )
        ],
        True,
        None,
    ),
    (
        "admission-line-without-target-is-a-mismatch",
        "T11.66.3b: the emitter-only x86 madd answer is admitted",
        [("r.md", "sealed: ADMITTED: kernel rc=0, adjudicator rc=0\n")],
        False,
        "subject-verdict-theorem-mismatch",
    ),
    (
        "admission-line-with-wrong-target-is-a-mismatch",
        "T11.66.3b: the emitter-only x86 madd answer is admitted",
        [
            (
                "r.md",
                "sealed: ADMITTED theorem=BIGNUM_ADD_CORRECT "
                "source=arm.bignum_add.BIGNUM_ADD_CORRECT\n",
            )
        ],
        False,
        "subject-verdict-theorem-mismatch",
    ),
    (
        "prove-with-kernel-record-passes",
        "T11.73: prove the last-term product",
        [("r.md", "MADD_PASS_CARRIES hyps=0 stamp=[1; 2; 3]\n")],
        True,
        None,
    ),
    (
        "prove-with-prove-block-passes",
        "T11.73: prove the last-term product",
        [("r.md", "let th = prove (concl, NUM_RING) in\n")],
        True,
        None,
    ),
    (
        "theorem-match-passes",
        "T11.x: close BIGNUM_MADD_CORRECT",
        [("r.md", "CheckedVerdict theorem=BIGNUM_MADD_CORRECT hyp=0\n")],
        True,
        None,
    ),
    (
        "theorem-mismatch-refused",
        "T11.x: close BIGNUM_MADD_CORRECT",
        [("r.md", "CheckedVerdict theorem=BIGNUM_ADD_CORRECT hyp=0\n")],
        False,
        "subject-verdict-theorem-mismatch",
    ),
    (
        "candidate-match-passes",
        "T11.x: close the madd candidate",
        [
            (
                "r.md",
                "CheckedVerdict theorem=BIGNUM_MADD_CORRECT "
                "source=x86.bignum_madd.BIGNUM_MADD_CORRECT\n",
            )
        ],
        True,
        None,
    ),
    (
        "candidate-mismatch-refused",
        "T11.x: close the madd candidate",
        [
            (
                "r.md",
                "CheckedVerdict theorem=BIGNUM_ADD_CORRECT "
                "source=arm.bignum_add.BIGNUM_ADD_CORRECT\n",
            )
        ],
        False,
        "subject-verdict-theorem-mismatch",
    ),
    (
        "both-closure-and-admission-pass",
        "T11.x: close the madd candidate and the answer is admitted",
        [
            (
                "v.md",
                "CheckedVerdict theorem=BIGNUM_MADD_CORRECT "
                "source=x86.bignum_madd.BIGNUM_MADD_CORRECT\n",
            ),
            (
                "a.md",
                "sealed: ADMITTED theorem=BIGNUM_MADD_CORRECT "
                "source=x86.bignum_madd.BIGNUM_MADD_CORRECT\n",
            ),
        ],
        True,
        None,
    ),
    (
        "closure-without-admission-refused",
        "T11.x: close the madd candidate and the answer is admitted",
        [
            (
                "v.md",
                "CheckedVerdict theorem=BIGNUM_MADD_CORRECT "
                "source=x86.bignum_madd.BIGNUM_MADD_CORRECT\n",
            )
        ],
        False,
        "subject-admission-without-strict-admission",
    ),
    (
        "negative-prose-is-not-a-verdict",
        "T11.x: close the candidate",
        [("r.md", "The sealed path returns no `CheckedVerdict`; the residual is 6.\n")],
        False,
        "subject-claim-without-verdict",
    ),
    (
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
    (
        "hyps-alone-is-not-a-record",
        "T11.73: prove the last-term product",
        [("r.md", "# hyps=0\n")],
        False,
        "subject-claim-without-verdict",
    ),
    (
        "fabricated-receipt-refused",
        "T11.x: close the candidate",
        [("r.md", "This receipt intends to close the candidate later.\n")],
        False,
        "subject-claim-without-verdict",
    ),
]


def self_test() -> int:
    failures = 0
    for name, subject, receipts, expect_pass, expect_reason in SELF_TEST_CASES:
        decision = decide(subject, receipts)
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
    """Read a staged blob; fall back to the working tree only if git cannot."""
    out = git(root, "show", f":{path}", check=False)
    if out.returncode == 0:
        return out.stdout
    full = os.path.join(root, path)
    return read_text(full) if os.path.isfile(full) else ""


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

    decision = decide(subject, dedupe(receipts))
    return report(subject, decision)


if __name__ == "__main__":
    sys.exit(main(sys.argv))
