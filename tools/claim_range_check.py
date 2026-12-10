#!/usr/bin/env python3
"""tools/claim_range_check.py — audit every commit in a git range for claims.

The local hooks and ``tools/commit_subject_check.py`` refuse an unsupported
claim when it is *written*.  That only binds commits made on a machine where the
hook is installed.  This tool makes the same authority mandatory for a whole
range, so a commit that bypassed the hook (or was made before it) cannot land on
the published branch unnoticed.

Policy
------
Audit **every commit since the latest release tag matching ``v*``** (found with
``git describe --tags --abbrev=0 --match 'v*'``), i.e. the range
``<tag>..HEAD``.  The tag is the published state; everything after it is
enforced.  If no such tag exists, audit every commit reachable from ``HEAD``.

There is no grandfather list and no implicit skip:

* a merge commit whose subject carries no claim word passes naturally;
* if any commit's subject is refused by ``tools/commit_subject_check.py`` the
  job fails and names the commit.

For each revision the tool runs the shipped checker exactly as a developer
would::

    python3 tools/commit_subject_check.py --repo <root> --commit <rev>

The checker reads the subject and the receipts from that commit (never the
working tree), so the audit is reproducible.  This tool is offline: it only
invokes ``git`` and the local Python interpreter.

Shallow clones are refused, because a truncated history would silently omit
commits from the audit.  CI must use ``actions/checkout@v4`` with
``fetch-depth: 0``.

Usage
-----
    python3 tools/claim_range_check.py --since-tag
    python3 tools/claim_range_check.py --base v0.5.1 --head HEAD
    python3 tools/claim_range_check.py --base <sha> --head <sha> --repo <dir>

Exit status:
    0  every audited commit passed
    1  at least one commit was refused (the sha, subject and reason are printed)
    2  usage, repository or shallow-clone error
"""

from __future__ import annotations

import argparse
import os
import subprocess
import sys

DEFAULT_CHECKER = os.path.join(os.path.dirname(os.path.abspath(__file__)), "commit_subject_check.py")


def git(root: str, *args: str, check: bool = True) -> subprocess.CompletedProcess:
    proc = subprocess.run(
        ["git", "-C", root, *args],
        capture_output=True,
        text=True,
        check=False,
    )
    if check and proc.returncode != 0:
        raise RuntimeError(
            f"git {' '.join(args)} failed (rc={proc.returncode}): {proc.stderr.strip()}"
        )
    return proc


def resolve_root(path: str) -> str | None:
    try:
        out = git(path, "rev-parse", "--show-toplevel", check=False)
    except FileNotFoundError:
        return None
    if out.returncode == 0 and out.stdout.strip():
        return out.stdout.strip()
    return None


def is_shallow(root: str) -> bool:
    out = git(root, "rev-parse", "--is-shallow-repository", check=False)
    return out.returncode == 0 and out.stdout.strip().lower() == "true"


def latest_release_tag(root: str) -> str | None:
    out = git(root, "describe", "--tags", "--abbrev=0", "--match", "v*", check=False)
    if out.returncode != 0:
        return None
    tag = out.stdout.strip()
    return tag or None


def resolve_rev(root: str, rev: str) -> str | None:
    out = git(root, "rev-parse", "--verify", f"{rev}^{{commit}}", check=False)
    if out.returncode != 0:
        return None
    return out.stdout.strip()


def range_commits(root: str, base: str | None, head: str) -> list[str]:
    spec = f"{base}..{head}" if base else head
    out = git(root, "rev-list", "--reverse", spec)
    return [line for line in out.stdout.splitlines() if line]


def commit_subject(root: str, rev: str) -> str:
    out = git(root, "log", "-1", "--format=%s", rev, check=False)
    return out.stdout.strip() if out.returncode == 0 else ""


def run_checker(checker: str, root: str, rev: str) -> subprocess.CompletedProcess:
    cmd = [sys.executable, checker, "--repo", root, "--commit", rev]
    return subprocess.run(cmd, capture_output=True, text=True, check=False)


def refusal_reason(output: str) -> str | None:
    for line in output.splitlines():
        stripped = line.strip()
        if stripped.startswith("REFUSED "):
            return stripped.split(None, 1)[1]
    return None


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description=(
            "Refuse any commit in a git range whose subject claims a verification "
            "step or an admission without a bound receipt."
        )
    )
    parser.add_argument(
        "--repo",
        default=".",
        metavar="DIR",
        help="repository or directory inside it (default: .)",
    )
    parser.add_argument(
        "--base",
        metavar="REV",
        help="audit commits in REV..HEAD (default: the latest v* tag, or all history)",
    )
    parser.add_argument(
        "--head",
        default="HEAD",
        metavar="REV",
        help="the upper bound of the range (default: HEAD)",
    )
    parser.add_argument(
        "--since-tag",
        action="store_true",
        help="audit since the latest tag matching v* (the default when --base is absent)",
    )
    parser.add_argument(
        "--checker",
        default=DEFAULT_CHECKER,
        metavar="PATH",
        help="the commit_subject_check.py to run (default: the sibling tool)",
    )
    return parser


def main(argv: list[str]) -> int:
    args = build_parser().parse_args(argv[1:])

    root = resolve_root(args.repo)
    if root is None:
        print(f"claim_range_check: not a git repository: {args.repo}", file=sys.stderr)
        return 2

    if is_shallow(root):
        print(
            "claim_range_check: refusing to audit a shallow clone: the commit "
            "range is incomplete.",
            file=sys.stderr,
        )
        print(
            "  CI must check out full history: actions/checkout@v4 with "
            "fetch-depth: 0.",
            file=sys.stderr,
        )
        print(
            "  Locally, run `git fetch --unshallow` (or `git fetch --deepen=<n>`) "
            "and retry.",
            file=sys.stderr,
        )
        return 2

    if not os.path.isfile(args.checker):
        print(f"claim_range_check: checker not found: {args.checker}", file=sys.stderr)
        return 2

    head_sha = resolve_rev(root, args.head)
    if head_sha is None:
        print(f"claim_range_check: no such commit: {args.head}", file=sys.stderr)
        return 2

    if args.base and args.since_tag:
        print(
            "claim_range_check: give either --base or --since-tag, not both",
            file=sys.stderr,
        )
        return 2

    if args.base:
        base_sha = resolve_rev(root, args.base)
        if base_sha is None:
            print(f"claim_range_check: no such baseline: {args.base}", file=sys.stderr)
            return 2
        base_label = args.base
        base_basis = f"since {base_label}"
    else:
        tag = latest_release_tag(root)
        if tag is None:
            base_sha = None
            base_label = None
            base_basis = "no release tag; audited all reachable commits"
        else:
            base_sha = resolve_rev(root, tag)
            if base_sha is None:
                print(f"claim_range_check: cannot resolve tag: {tag}", file=sys.stderr)
                return 2
            base_label = tag
            base_basis = f"since {tag}"

    commits = range_commits(root, base_sha, head_sha)

    failures: list[str] = []
    for rev in commits:
        subject = commit_subject(root, rev)
        proc = run_checker(args.checker, root, rev)
        if proc.returncode == 0:
            print(f"ok   {rev[:12]}  {subject}")
            continue

        combined = (proc.stdout or "") + (proc.stderr or "")
        reason = refusal_reason(combined) or f"checker-exit-{proc.returncode}"
        failures.append(rev)
        print(f"FAIL {rev[:12]}  {subject}")
        printed_reason = False
        for line in combined.splitlines():
            stripped = line.strip()
            if not stripped:
                continue
            printed_reason = printed_reason or stripped.startswith("REFUSED ")
            print(f"     {stripped}")
        if not printed_reason:
            print(f"     refusal: {reason}")

    if base_label is not None:
        print(f"checked {len(commits)} commit(s) {base_basis}")
    else:
        print(f"checked {len(commits)} commit(s) ({base_basis})")

    if failures:
        print(f"FAIL: {len(failures)} commit(s) refused: {' '.join(rev[:12] for rev in failures)}")
        return 1

    print("PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
