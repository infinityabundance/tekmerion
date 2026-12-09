#!/usr/bin/env python3
"""tools/receipt_lint.py — fail on hand-typed repository-state claims (T11.64.10).

A receipt under ``research/receipts/`` must not assert the repository state by
hand.  The state is produced by ``tools/receipt_state.sh`` *after* a commit and
pasted verbatim; anything typed from memory goes stale the moment the work is
committed.  Seven receipts had misstated the state before this lint existed (the
named case: a receipt called ``research/specs/go-addmulvvw-statement-r2.txt.ots``
untracked while the commit that carried the receipt listed it as added).

What counts as a repository-state claim
---------------------------------------
A receipt is an **offender** when it carries one of these claims and the claim is
*contradicted by the repository*, and it has not been corrected:

* a hand-typed state line ``head=<sha>`` or ``worktree=<clean|dirty>`` that is
  not the canonical four-field line produced by ``tools/receipt_state.sh``.
  Since T11.65.13 the canonical field is ``base=`` (HEAD at the moment the
  receipt is written, i.e. the parent of the commit that adds it), because a
  file cannot contain the hash of the commit that adds it.  A ``head=`` claim
  is the old self-referential form and is refused even beside commit evidence;
* a ``No commit or push`` / ``was not committed`` claim in a receipt that also
  offers commit evidence (a commit SHA or ``git add``) — the work was committed
  and the negative claim is stale;
* an ``untracked`` claim about a named path that ``git ls-files`` now tracks.

The contradiction with the repository is what makes a claim an offence.  A
description that is explicitly relative to the moment of writing (``at diff
time``, ``appears as untracked once committed``, ``as expected``, ``showed
only``, ...) or that describes creation (``new ... file``, ``additions``,
``written``) is a historical record, not a current-state claim, and is not
flagged.

Exemptions
----------
* the canonical four-field line ``base=… branch=… remote=… worktree=…`` (the
  output of ``tools/receipt_state.sh`` since T11.65.13);
* any line inside a fenced code block (quoted command output), including a block
  that immediately follows a ``tools/receipt_state.sh`` invocation;
* the ``--untracked-files`` git flag, ``git-ignored`` paths, and the commit
  ranges inside ``git diff``/``git show`` invocations;
* a receipt that carries an appended correction, marked
  ``<!-- receipt-state-lint: corrected -->`` or phrased ``were true when
  written`` / ``not the current state`` / ``superseded by`` — the historical
  text keeps its place (append-only), and the correction names the truth.

Usage
-----
    python3 tools/receipt_lint.py            # scan research/receipts, exit 1 on offenders
    python3 tools/receipt_lint.py --list     # print offenders (default)
    python3 tools/receipt_lint.py DIR        # scan another directory (tests)
    python3 tools/receipt_lint.py --self-test

The lint is offline and reproducible: the only external input is ``git ls-files``
in the repository that contains the scanned directory.
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys

# --- claim shapes -----------------------------------------------------------

CANONICAL_STATE = re.compile(
    r"base=[0-9a-f]{6,}\s+branch=\S+\s+remote=\S+\s+worktree=(?:clean|dirty)"
)
HEAD_STATE = re.compile(r"(?<![A-Za-z0-9_])head=[0-9a-f]{6,}")
WORKTREE_STATE = re.compile(r"worktree=(?:clean|dirty)")
BRANCH_FIELD = re.compile(r"\b(?:branch|remote|worktree)=")
NO_COMMIT = re.compile(r"no commit or push", re.IGNORECASE)
WAS_NOT_COMMITTED = re.compile(r"was not committed", re.IGNORECASE)
UNTRACKED = re.compile(r"\buntracked\b", re.IGNORECASE)
COMMIT_SHA = re.compile(r"(?<![0-9a-f])[0-9a-f]{7,40}(?![0-9a-f])")
GIT_ADD = re.compile(r"\bgit\s+add\b")
BACKTICK_PATH = re.compile(
    r"`([A-Za-z0-9_./\-]+\.(?:rs|ml|py|sh|txt|ots|json|md|toml|yml|yaml|lock|log))`"
)

# A claim is historical, not a current-state assertion, when it is relativised
# to the moment of writing or describes creation.
HISTORICAL = re.compile(
    "|".join(
        [
            r"at diff time",
            r"not shown by git diff",
            r"appears as untracked",
            r"as expected",
            r"once (?:it is )?committed",
            r"at write time",
            r"at the time",
            r"was untracked",
            r"were (?:new|untracked)",
            r"at commit time",
            r"before commit",
            r"then showed",
            r"showed only",
            r"in the diff",
            r"not in the diff",
            r"git status",
            r"git diff",
            r"git show",
            r"git-ignored",
            r"ignored",
            r"\bnew\b",
            r"additions?",
            r"\bwritten\b",
            r"\bcreated\b",
            r"\bintroduced\b",
            r"this file",
        ]
    ),
    re.IGNORECASE,
)

# An appended correction acknowledges (and names the truth for) an earlier claim.
CORRECTION = re.compile(
    "|".join(
        [
            r"receipt-state-lint:\s*corrected",
            r"were true when written",
            r"not the current state",
            r"superseded by",
            r"correction:",
        ]
    ),
    re.IGNORECASE,
)

FENCE = re.compile(r"^\s*(```|~~~)")
CORRECTION_MARKER = "<!-- receipt-state-lint: corrected -->"


def git_tracked(root: str) -> set[str] | None:
    """The set of tracked paths (relative to the git root), or None if not git."""
    try:
        top = subprocess.run(
            ["git", "-C", root, "rev-parse", "--show-toplevel"],
            capture_output=True,
            text=True,
            check=True,
        ).stdout.strip()
    except (subprocess.CalledProcessError, FileNotFoundError):
        return None
    try:
        out = subprocess.run(
            ["git", "-C", top, "ls-files"],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
    except (subprocess.CalledProcessError, FileNotFoundError):
        return None
    return set(out.splitlines())


def find_git_root(root: str) -> str | None:
    try:
        return subprocess.run(
            ["git", "-C", root, "rev-parse", "--show-toplevel"],
            capture_output=True,
            text=True,
            check=True,
        ).stdout.strip()
    except (subprocess.CalledProcessError, FileNotFoundError):
        return None


def strip_backticks(line: str) -> str:
    return line.replace("`", "")


def is_git_quoting(text: str) -> bool:
    """True when ``text`` is inside a git flag/range, not a state claim."""
    return (
        "--untracked-files" in text
        or "git-ignored" in text
        or "git diff" in text
        or "git show" in text
        or "git log" in text
        or "git status" in text
    )


def claim_kind(line: str, tracked: set[str] | None) -> str | None:
    """Return the claim kind of ``line`` if it is an unexempted current claim."""
    plain = strip_backticks(line)

    # A canonical generated state line is the one accepted form.
    if CANONICAL_STATE.search(plain):
        return None

    # A hand-typed state line (`head=<sha>` or `worktree=<clean|dirty>`).
    if HEAD_STATE.search(plain) or WORKTREE_STATE.search(plain):
        return "state-line"

    if NO_COMMIT.search(plain) or WAS_NOT_COMMITTED.search(plain):
        return "no-commit-claim"

    if UNTRACKED.search(plain):
        # `--untracked-files`, `git diff`, `git-ignored` are not state claims.
        if is_git_quoting(plain) or HISTORICAL.search(plain):
            return None
        if tracked is None:
            return None
        for path in BACKTICK_PATH.findall(line):
            p = path.lstrip("./")
            if p in tracked:
                return f"untracked-but-tracked:{p}"
    return None


def scan_file(
    path: str, tracked: set[str] | None
) -> tuple[list[tuple[int, str, str]], bool]:
    """Return (offences, corrected)."""
    with open(path, "r", encoding="utf-8", errors="replace") as handle:
        text = handle.read()
    lines = text.splitlines()

    corrected = bool(CORRECTION.search(text)) or CORRECTION_MARKER in text
    has_commit_evidence = bool(COMMIT_SHA.search(text)) or bool(GIT_ADD.search(text))

    offences: list[tuple[int, str, str]] = []
    in_fence = False
    for number, line in enumerate(lines, 1):
        if FENCE.match(line):
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        kind = claim_kind(line, tracked)
        if kind is None:
            continue
        if kind == "no-commit-claim" and not has_commit_evidence:
            continue
        offences.append((number, kind, line.strip()[:120]))
    return offences, corrected


def scan_dir(target: str) -> tuple[list[tuple[str, list[tuple[int, str, str]]]], list[str]]:
    tracked = git_tracked(target)
    offenders: list[tuple[str, list[tuple[int, str, str]]]] = []
    corrected: list[str] = []
    for name in sorted(os.listdir(target)):
        if not name.endswith(".md"):
            continue
        if name == "README.md":
            # The policy document quotes the rule and is not an experiment receipt.
            continue
        path = os.path.join(target, name)
        if not os.path.isfile(path):
            continue
        offences, was_corrected = scan_file(path, tracked)
        if offences and not was_corrected:
            offenders.append((path, offences))
        elif offences and was_corrected:
            corrected.append(path)
    return offenders, corrected


SELF_TEST_CASES = [
    # (name, body, expect_offender)
    (
        "canonical-line-is-exempt",
        "state:\n```\nbase=abcdef1234567890 branch=staging remote=abcdef1234567890 worktree=clean\n```\n",
        False,
    ),
    (
        "canonical-line-inline-is-exempt",
        "base=abcdef1234567890 branch=staging remote=abcdef1234567890 worktree=clean\n",
        False,
    ),
    (
        "self-referential-head-line-is-flagged",
        "head=abcdef1234567890 branch=staging remote=abcdef1234567890 worktree=clean\n"
        "commit fedcba9876543210\n",
        True,
    ),
    (
        "decimal-base-is-not-a-state-line",
        "AGGREGATE limbs=4 base=18446744073709551616 premises=4\n"
        "commit fedcba9876543210\n",
        False,
    ),
    (
        "hand-typed-head-is-flagged",
        "HEAD before the task: head=abcdef123\ncommit fedcba9876543210\n",
        True,
    ),
    (
        "worktree-line-is-flagged",
        "worktree=dirty\ncommit fedcba9876543210\n",
        True,
    ),
    (
        "no-commit-with-commit-evidence-is-flagged",
        "No commit or push was made.\nSee commit fedcba9876543210.\n",
        True,
    ),
    (
        "no-commit-without-evidence-is-not-flagged",
        "No commit or push was made.\n",
        False,
    ),
    (
        "fenced-output-is-exempt",
        "```\nNo commit or push was made.\n```\ncommit fedcba9876543210\n",
        False,
    ),
    (
        "historical-untracked-is-not-flagged",
        "The new file `src/x.rs` was untracked at diff time.\ncommit fedcba9876543210\n",
        False,
    ),
    (
        "correction-marker-exempts",
        "No commit or push was made.\n<!-- receipt-state-lint: corrected -->\ncommit fedcba9876543210\n",
        False,
    ),
]


def self_test() -> int:
    failures = 0
    tracked = {"src/x.rs"}
    for name, body, expect in SELF_TEST_CASES:
        offences: list[tuple[int, str, str]] = []
        corrected = bool(CORRECTION.search(body)) or CORRECTION_MARKER in body
        in_fence = False
        for number, line in enumerate(body.splitlines(), 1):
            if FENCE.match(line):
                in_fence = not in_fence
                continue
            if in_fence:
                continue
            kind = claim_kind(line, tracked)
            if kind is None:
                continue
            if kind == "no-commit-claim" and not (
                COMMIT_SHA.search(body) or GIT_ADD.search(body)
            ):
                continue
            offences.append((number, kind, line.strip()))
        got = bool(offences) and not corrected
        ok = got == expect
        print(f"receipt_lint self-test {'ok' if ok else 'FAIL'} {name}")
        if not ok:
            failures += 1
    if failures:
        print(f"receipt_lint self-test FAILED: {failures} case(s)")
        return 1
    print(f"receipt_lint self-test ok: {len(SELF_TEST_CASES)} cases")
    return 0


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(
        description="Fail on hand-typed repository-state claims in receipts."
    )
    parser.add_argument(
        "directory",
        nargs="?",
        default=os.path.join(os.path.dirname(__file__), "..", "research", "receipts"),
    )
    parser.add_argument("--list", action="store_true", help="print every offender (default)")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args(argv[1:])

    if args.self_test:
        return self_test()

    target = os.path.abspath(args.directory)
    if not os.path.isdir(target):
        print(f"receipt_lint: not a directory: {target}", file=sys.stderr)
        return 2

    offenders, corrected = scan_dir(target)
    for path, offences in offenders:
        rel = os.path.relpath(path, os.path.dirname(target) or ".")
        print(f"REFUSED {rel}")
        for number, kind, snippet in offences:
            print(f"  {number}: [{kind}] {snippet}")
    if corrected:
        print(
            f"receipt_lint: {len(corrected)} receipt(s) carry an appended correction "
            f"(historical claims acknowledged):"
        )
        for path in corrected:
            print(f"  corrected {os.path.basename(path)}")
    print(
        f"receipt_lint: {len(offenders)} offender(s), "
        f"{len(corrected)} corrected receipt(s) in {target}"
    )
    return 1 if offenders else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
