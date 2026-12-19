#!/usr/bin/env python3
"""tools/commit_attribution.py — enforce the commit-trailer policy.

The project does not use ``Co-authored-by:`` trailers in commit messages.  The
commit-msg hook refuses any proposed message containing one, and the
deterministic mirror helper deletes all such trailer lines while preserving the
tree, mirror parent, author, committer and every other message line.

Usage:
    python3 tools/commit_attribution.py check --message-file .git/COMMIT_EDITMSG
    python3 tools/commit_attribution.py check --message-text "$MSG"
    python3 tools/commit_attribution.py mirror-commit --git-dir .bench/github-mirror5.git --canonical-commit SHA --parent REF
    python3 tools/commit_attribution.py check-refs --git-dir .bench/github-mirror5.git --all-refs
"""

from __future__ import annotations

import argparse
import io
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

TRAILER_RE = re.compile(r"^[ \t]*co-authored-by[ \t]*:(.*)$", re.IGNORECASE)


class AttributionError(RuntimeError):
    """A trailer or mirror invariant failed."""


def forbidden_trailers(message: str) -> list[tuple[int, str]]:
    """Return ``(line_number, line)`` for every co-author trailer."""
    return [
        (number, line)
        for number, line in enumerate(message.splitlines(), start=1)
        if TRAILER_RE.match(line)
    ]


def check_message(message: str) -> list[tuple[int, str]]:
    return forbidden_trailers(message)


def filter_mirror_message(message: str) -> str:
    """Delete every co-author trailer line, preserving all other bytes."""
    kept = []
    for line in message.splitlines(keepends=True):
        bare = line.rstrip("\r\n")
        if TRAILER_RE.match(bare):
            continue
        kept.append(line)
    return "".join(kept)


def _git(git_dir: str | None, *args: str, input_bytes: bytes | None = None) -> bytes:
    cmd = ["git"]
    if git_dir is not None:
        cmd.append(f"--git-dir={git_dir}")
    cmd.extend(args)
    result = subprocess.run(cmd, input=input_bytes, capture_output=True)
    if result.returncode != 0:
        raise AttributionError(
            f"git {' '.join(args)} failed: "
            f"{result.stderr.decode('utf-8', 'replace').strip()}"
        )
    return result.stdout


def split_commit_object(raw: bytes) -> tuple[str, str]:
    text = raw.decode("utf-8", "surrogateescape")
    header, separator, message = text.partition("\n\n")
    if not separator:
        raise AttributionError("commit object has no header/message separator")
    return header, message


def _parse_identity(value: str, role: str) -> tuple[str, str, str, str]:
    match = re.match(r"^(.*) <([^<>]*)> ([0-9]+) ([+-][0-9]{4})$", value)
    if not match:
        raise AttributionError(f"unparseable {role} identity: {value!r}")
    name, email, timestamp, tz = match.groups()
    return name, email, timestamp, tz


def create_filtered_commit(
    git_dir: str,
    canonical_commit: str,
    parents: list[str] | None = None,
    update_refs: list[str] | None = None,
) -> str:
    """Create and optionally point refs at the filtered mirror commit."""
    raw = _git(git_dir, "cat-file", "commit", canonical_commit)
    header, message = split_commit_object(raw)
    lines = header.splitlines()
    trees = [line[5:].strip() for line in lines if line.startswith("tree ")]
    if len(trees) != 1:
        raise AttributionError(f"commit {canonical_commit} has no single tree line")
    tree = trees[0]
    canonical_parents = [line[7:].strip() for line in lines if line.startswith("parent ")]
    chosen_parents = canonical_parents if parents is None else parents
    authors = [line[7:].strip() for line in lines if line.startswith("author ")]
    committers = [line[10:].strip() for line in lines if line.startswith("committer ")]
    if len(authors) != 1 or len(committers) != 1:
        raise AttributionError(f"commit {canonical_commit} lacks author/committer")
    author_name, author_email, author_ts, author_tz = _parse_identity(authors[0], "author")
    committer_name, committer_email, committer_ts, committer_tz = _parse_identity(
        committers[0], "committer"
    )
    filtered = filter_mirror_message(message)
    if forbidden_trailers(filtered):
        raise AttributionError("filtered message still contains a trailer")
    with tempfile.NamedTemporaryFile("wb", delete=False) as handle:
        handle.write(filtered.encode("utf-8", "surrogateescape"))
        message_path = handle.name
    try:
        env = os.environ.copy()
        env.update(
            {
                "GIT_AUTHOR_NAME": author_name,
                "GIT_AUTHOR_EMAIL": author_email,
                "GIT_AUTHOR_DATE": f"{author_ts} {author_tz}",
                "GIT_COMMITTER_NAME": committer_name,
                "GIT_COMMITTER_EMAIL": committer_email,
                "GIT_COMMITTER_DATE": f"{committer_ts} {committer_tz}",
            }
        )
        cmd = ["git", f"--git-dir={git_dir}", "commit-tree", tree]
        for parent in chosen_parents:
            cmd.extend(["-p", parent])
        cmd.extend(["-F", message_path])
        result = subprocess.run(cmd, env=env, capture_output=True)
        if result.returncode != 0:
            raise AttributionError(
                "git commit-tree failed: "
                + result.stderr.decode("utf-8", "replace").strip()
            )
        mirror_commit = result.stdout.decode().strip()
    finally:
        os.unlink(message_path)
    check = _git(git_dir, "cat-file", "commit", mirror_commit)
    _, check_message_text = split_commit_object(check)
    if forbidden_trailers(check_message_text):
        raise AttributionError("created mirror commit has a trailer")
    for ref in update_refs or []:
        _git(git_dir, "update-ref", ref, mirror_commit)
    return mirror_commit


def reachable_commit_messages(git_dir: str, refs: list[str]) -> list[tuple[str, str]]:
    hashes = _git(git_dir, "rev-list", *refs).decode().splitlines()
    if not hashes:
        return []
    payload = "".join(commit + "\n" for commit in hashes).encode()
    result = subprocess.run(
        ["git", f"--git-dir={git_dir}", "cat-file", "--batch"],
        input=payload,
        capture_output=True,
    )
    if result.returncode != 0:
        raise AttributionError(
            "git cat-file --batch failed: "
            + result.stderr.decode("utf-8", "replace").strip()
        )
    stream = io.BytesIO(result.stdout)
    records: list[tuple[str, str]] = []
    for commit in hashes:
        header = stream.readline()
        if not header:
            break
        parts = header.split()
        if len(parts) < 3 or parts[1] != b"commit":
            continue
        size = int(parts[2])
        raw = stream.read(size)
        stream.read(1)
        _, message = split_commit_object(raw)
        records.append((commit, message))
    return records


def all_refs(git_dir: str) -> list[str]:
    out = _git(git_dir, "for-each-ref", "--format=%(refname)", "refs/heads", "refs/tags")
    return [line for line in out.decode().splitlines() if line]


def check_refs(git_dir: str, refs: list[str]) -> list[tuple[str, int, str]]:
    failures: list[tuple[str, int, str]] = []
    for commit, message in reachable_commit_messages(git_dir, refs):
        for number, line in forbidden_trailers(message):
            failures.append((commit, number, line))
    return failures


def _read_text_file(path: str) -> str:
    return Path(path).read_text(encoding="utf-8", errors="surrogateescape")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)

    check = sub.add_parser("check", help="refuse trailers in a proposed message")
    group = check.add_mutually_exclusive_group(required=True)
    group.add_argument("--message-file")
    group.add_argument("--message-text")

    mirror = sub.add_parser(
        "mirror-commit", help="create a deterministic filtered mirror commit"
    )
    mirror.add_argument("--git-dir", required=True)
    mirror.add_argument("--canonical-commit", required=True)
    mirror.add_argument("--parent", action="append", default=None)
    mirror.add_argument("--update-ref", action="append", default=None)

    refs = sub.add_parser("check-refs", help="scan reachable commits for trailers")
    refs.add_argument("--git-dir", required=True)
    refs.add_argument("--ref", action="append", default=None)
    refs.add_argument("--all-refs", action="store_true")

    args = parser.parse_args(argv)
    if args.command == "check":
        message = (
            _read_text_file(args.message_file)
            if args.message_file is not None
            else args.message_text
        )
        found = check_message(message)
        if found:
            for number, line in found:
                print(
                    f"commit_attribution: forbidden co-author trailer at line {number}: {line.strip()}",
                    file=sys.stderr,
                )
            print(
                "commit_attribution: remove co-author trailers before committing",
                file=sys.stderr,
            )
            return 1
        return 0
    if args.command == "mirror-commit":
        commit = create_filtered_commit(
            args.git_dir,
            args.canonical_commit,
            args.parent,
            args.update_ref,
        )
        print(commit)
        return 0
    if args.command == "check-refs":
        refs_to_check = list(args.ref or [])
        if args.all_refs:
            refs_to_check.extend(all_refs(args.git_dir))
        refs_to_check = list(dict.fromkeys(refs_to_check))
        if not refs_to_check:
            print("commit_attribution: no refs selected", file=sys.stderr)
            return 2
        failures = check_refs(args.git_dir, refs_to_check)
        if failures:
            for commit, number, line in failures:
                print(
                    f"commit_attribution: {commit} line {number}: {line.strip()}",
                    file=sys.stderr,
                )
            return 1
        print(f"commit_attribution: clean refs={len(refs_to_check)}")
        return 0
    return 2


if __name__ == "__main__":
    try:
        sys.exit(main())
    except AttributionError as error:
        print(f"commit_attribution: {error}", file=sys.stderr)
        sys.exit(2)
