#!/usr/bin/env python3
"""tools/hf_direct_sync.py — direct canonical-ref sync and verification for HF.

Decision 0003 (`research/decisions/0003-hf-direct-canonical-sync.md`) replaces
the rewritten/mapped Hugging Face mirror with direct canonical refs: Hugging
Face `refs/heads/staging` must equal canonical `refs/heads/staging` by commit
hash, with no commit replay, no hash rewrite and no mirror map for future
history.

This tool has three jobs:

* ``preflight`` — scan every blob reachable from the canonical staging ref and
  refuse if any non-LFS blob exceeds Hugging Face's 10 MiB push limit.  The
  current canonical history contains the historical 14.8 MiB blob
  ``research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz``, so
  the preflight refuses honestly until that history question is resolved.
* ``sync`` — after a clean preflight, push canonical ``refs/heads/staging``
  directly to the remote.  A normal fast-forward push is the default; the one
  transition from a rewritten mirror requires the explicit
  ``--transition-force --expect-old-staging <sha>`` pair, which uses a leased
  force update and never touches ``main``.  ``main`` is not pushed here:
  releases handle it per AGENTS.md §5.
* ``verify`` / ``--check`` — deterministic post-push check: remote staging hash
  equals canonical staging hash, remote has only ``main`` and ``staging``
  heads (plus symbolic ``HEAD``), and zero tags.

All operations use only committed git objects and ``git ls-remote`` output, so
the checks are fixture-testable with local bare repositories and no network.
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DEFAULT_REMOTE = "huggingface"
DEFAULT_STAGING_REF = "refs/heads/staging"
DEFAULT_MAIN_REF = "refs/heads/main"
# Hugging Face pre-receive hook says "files larger than 10 MiB".
HF_MAX_NON_LFS_BYTES = 10 * 1024 * 1024
ALLOWED_HEAD_REFS = (DEFAULT_MAIN_REF, DEFAULT_STAGING_REF)
LFS_POINTER_PREFIX = b"version https://git-lfs.github.com/spec/v1"
DECISION_RECORD = "research/decisions/0003-hf-direct-canonical-sync.md"


class SyncError(RuntimeError):
    """A precondition or verification invariant failed."""


def _run(args: list[str], cwd: str, timeout: int | None = None) -> subprocess.CompletedProcess:
    return subprocess.run(
        args,
        cwd=cwd,
        capture_output=True,
        timeout=timeout,
    )


def _git_text(repo: str, *args: str, timeout: int | None = None) -> str:
    result = _run(["git", "--no-optional-locks", "-C", repo, *args], repo, timeout)
    if result.returncode != 0:
        raise SyncError(
            f"git {' '.join(args)} failed in {repo}: "
            f"{result.stderr.decode('utf-8', 'replace').strip() or result.stdout.decode('utf-8', 'replace').strip()}"
        )
    return result.stdout.decode("utf-8", "replace")


def resolve_ref(repo: str, ref: str) -> str:
    value = _git_text(repo, "rev-parse", "--verify", ref).strip()
    if not re.fullmatch(r"[0-9a-f]{40}", value):
        raise SyncError(f"unexpected object id for {ref} in {repo}: {value!r}")
    return value


def is_lfs_pointer_bytes(data: bytes) -> bool:
    return data.startswith(LFS_POINTER_PREFIX)


def find_oversized_non_lfs_blobs(
    repo: str,
    ref: str = DEFAULT_STAGING_REF,
    limit: int = HF_MAX_NON_LFS_BYTES,
) -> list[dict]:
    """Return blobs reachable from `ref` that exceed `limit` and are not LFS pointers.

    `git rev-list --objects` lists each reachable blob once with its path;
    `git cat-file --batch-check` reports type and size.  LFS pointer blobs are
    small by construction but are still checked for content, so a malformed or
    raw blob is never mistaken for a pointer.
    """
    listing = _git_text(repo, "rev-list", "--objects", ref)
    entries = []
    for line in listing.splitlines():
        parts = line.split(" ", 1)
        if not parts or not parts[0]:
            continue
        oid = parts[0]
        path = parts[1] if len(parts) > 1 else ""
        entries.append((oid, path))
    if not entries:
        raise SyncError(f"no objects reachable from {ref} in {repo}")

    unique = {oid: path for oid, path in entries}

    proc = subprocess.run(
        ["git", "--no-optional-locks", "-C", repo, "cat-file", "--batch-check=%(objecttype) %(objectsize) %(objectname)"],
        input=("\n".join(unique) + "\n").encode("ascii"),
        cwd=repo,
        capture_output=True,
    )
    if proc.returncode != 0:
        raise SyncError(
            "git cat-file --batch-check failed: "
            + proc.stderr.decode("utf-8", "replace").strip()
        )
    oversized = []
    for line in proc.stdout.decode("utf-8", "replace").splitlines():
        fields = line.split()
        if len(fields) != 3 or fields[0] != "blob":
            continue
        size = int(fields[1])
        oid = fields[2]
        if size <= limit:
            continue
        content = _run(["git", "--no-optional-locks", "-C", repo, "cat-file", "blob", oid], repo)
        if content.returncode != 0:
            raise SyncError(f"cannot read blob {oid}")
        if is_lfs_pointer_bytes(content.stdout):
            continue
        oversized.append(
            {
                "oid": oid,
                "size": size,
                "path": unique.get(oid, ""),
            }
        )
    oversized.sort(key=lambda item: (-item["size"], item["path"], item["oid"]))
    return oversized


def preflight(
    repo: str,
    staging_ref: str = DEFAULT_STAGING_REF,
    limit: int = HF_MAX_NON_LFS_BYTES,
) -> dict:
    staging = resolve_ref(repo, staging_ref)
    oversized = find_oversized_non_lfs_blobs(repo, staging_ref, limit)
    return {
        "repo": repo,
        "staging_ref": staging_ref,
        "staging": staging,
        "limit_bytes": limit,
        "oversized_non_lfs": oversized,
        "ok": not oversized,
    }


def parse_remote_refs(output: str) -> tuple[list[tuple[str, str]], list[tuple[str, str]], list[tuple[str, str]]]:
    """Split `git ls-remote` output into (heads, tags, other)."""
    heads: list[tuple[str, str]] = []
    tags: list[tuple[str, str]] = []
    other: list[tuple[str, str]] = []
    for line in output.splitlines():
        line = line.strip()
        if not line:
            continue
        parts = line.split("\t", 1)
        if len(parts) != 2:
            raise SyncError(f"unparseable ls-remote line: {line!r}")
        sha, ref = parts
        if ref == "HEAD":
            continue
        if ref.startswith("refs/heads/"):
            heads.append((sha, ref))
        elif ref.startswith("refs/tags/"):
            tags.append((sha, ref))
        else:
            other.append((sha, ref))
    return heads, tags, other


def ls_remote(remote: str, repo: str, timeout: int | None = None) -> tuple[list[tuple[str, str]], list[tuple[str, str]], list[tuple[str, str]]]:
    result = _run(
        ["git", "--no-optional-locks", "ls-remote", remote],
        repo,
        timeout,
    )
    if result.returncode != 0:
        raise SyncError(
            f"git ls-remote {remote} failed: "
            + result.stderr.decode("utf-8", "replace").strip()
        )
    return parse_remote_refs(result.stdout.decode("utf-8", "replace"))


def verify_remote(
    repo: str,
    remote: str = DEFAULT_REMOTE,
    staging_ref: str = DEFAULT_STAGING_REF,
    main_ref: str = DEFAULT_MAIN_REF,
    expect_main: str | None = None,
    timeout: int | None = None,
) -> dict:
    canonical_staging = resolve_ref(repo, staging_ref)
    heads, tags, other = ls_remote(remote, repo, timeout)
    head_map = dict((ref, sha) for sha, ref in heads)
    tag_map = dict((ref, sha) for sha, ref in tags)

    errors: list[str] = []
    remote_staging = head_map.get(staging_ref)
    if remote_staging != canonical_staging:
        errors.append(
            f"staging hash mismatch: canonical {canonical_staging} != remote {remote_staging}"
        )
    if tags:
        errors.append(f"remote has {len(tags)} tag(s): {sorted(tag_map)}")
    if other:
        errors.append(f"remote has unexpected refs: {sorted(ref for _, ref in other)}")
    unexpected_heads = sorted(set(head_map) - set(ALLOWED_HEAD_REFS))
    if unexpected_heads:
        errors.append(f"remote has unexpected branches: {unexpected_heads}")
    missing_heads = sorted(set(ALLOWED_HEAD_REFS) - set(head_map))
    if missing_heads:
        errors.append(f"remote is missing branches: {missing_heads}")
    if expect_main is not None and head_map.get(main_ref) != expect_main:
        errors.append(
            f"main hash mismatch: expected {expect_main}, remote {head_map.get(main_ref)}"
        )
    return {
        "canonical_staging": canonical_staging,
        "remote_staging": remote_staging,
        "remote_main": head_map.get(main_ref),
        "heads": sorted(head_map.items()),
        "tags": sorted(tag_map.items()),
        "other": sorted(other),
        "ok": not errors,
        "errors": errors,
    }


def build_push_command(
    remote: str,
    staging_ref: str,
    old_remote_staging: str | None = None,
    transition_force: bool = False,
) -> list[str]:
    refspec = f"{staging_ref}:{staging_ref}"
    cmd = ["git", "--no-optional-locks", "push"]
    if transition_force:
        if not old_remote_staging:
            raise SyncError(
                "--transition-force requires --expect-old-staging <sha>"
            )
        cmd.append(
            f"--force-with-lease={staging_ref}:{old_remote_staging}"
        )
    cmd.extend([remote, refspec])
    return cmd


def sync(
    repo: str,
    remote: str = DEFAULT_REMOTE,
    staging_ref: str = DEFAULT_STAGING_REF,
    transition_force: bool = False,
    expect_old_staging: str | None = None,
    expect_main: str | None = None,
    limit_bytes: int = HF_MAX_NON_LFS_BYTES,
    timeout: int | None = None,
) -> dict:
    result = preflight(repo, staging_ref, limit_bytes)
    if not result["ok"]:
        details = ", ".join(
            f"{item['path']} ({item['size']} bytes, {item['oid']})"
            for item in result["oversized_non_lfs"]
        )
        raise SyncError(
            "HF direct push blocked by non-LFS blob(s) larger than "
            f"{result['limit_bytes']} bytes: {details}; "
            "do not rewrite canonical history or replay the mirror"
        )
    # Read the remote's current staging hash for lease/safety checks.
    heads, tags, other = ls_remote(remote, repo, timeout)
    head_map = dict((ref, sha) for sha, ref in heads)
    remote_staging = head_map.get(staging_ref)
    if transition_force:
        if not expect_old_staging:
            raise SyncError("--transition-force requires --expect-old-staging <sha>")
        if remote_staging != expect_old_staging:
            raise SyncError(
                f"lease precondition failed: remote staging {remote_staging} != expected {expect_old_staging}"
            )
    elif remote_staging is not None:
        # Fast-forward check: the remote staging must be an ancestor of the
        # canonical staging commit.  We can only evaluate this when the remote
        # commit object is available locally; otherwise let the remote reject.
        probe = _run(
            ["git", "--no-optional-locks", "-C", repo, "cat-file", "-e", remote_staging + "^{commit}"],
            repo,
        )
        if probe.returncode == 0:
            merge = _run(
                ["git", "--no-optional-locks", "-C", repo, "merge-base", "--is-ancestor", remote_staging, resolve_ref(repo, staging_ref)],
                repo,
            )
            if merge.returncode != 0:
                raise SyncError(
                    "non-fast-forward staging push requires explicit "
                    "--transition-force --expect-old-staging <sha>"
                )
    cmd = build_push_command(
        remote,
        staging_ref,
        old_remote_staging=remote_staging,
        transition_force=transition_force,
    )
    pushed = _run(cmd, repo, timeout)
    output = (pushed.stdout + pushed.stderr).decode("utf-8", "replace")
    if pushed.returncode != 0:
        raise SyncError(f"push failed (rc={pushed.returncode}):\n{output}")
    verification = verify_remote(
        repo,
        remote=remote,
        staging_ref=staging_ref,
        expect_main=expect_main,
        timeout=timeout,
    )
    return {
        "push_output": output,
        "preflight": result,
        "verification": verification,
    }


def format_preflight(result: dict) -> str:
    if result["ok"]:
        return (
            f"hf_direct_sync: preflight OK staging={result['staging']} "
            f"limit_bytes={result['limit_bytes']} oversized_non_lfs=0"
        )
    first = result["oversized_non_lfs"][0]
    return (
        f"hf_direct_sync: preflight BLOCKED staging={result['staging']} "
        f"limit_bytes={result['limit_bytes']} "
        f"oversized_non_lfs={len(result['oversized_non_lfs'])} "
        f"largest={first['path']} size={first['size']} oid={first['oid']}"
    )


def format_verify(result: dict) -> str:
    if result["ok"]:
        return (
            f"hf_direct_sync: verify OK canonical_staging={result['canonical_staging']} "
            f"remote_staging={result['remote_staging']} remote_main={result['remote_main']} "
            f"heads={[ref for _, ref in result['heads']]} tags=0"
        )
    return (
        f"hf_direct_sync: verify FAIL canonical_staging={result['canonical_staging']} "
        f"remote_staging={result['remote_staging']} remote_main={result['remote_main']} "
        f"errors={' | '.join(result['errors'])}"
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--canonical", default=ROOT, help="canonical repository path")
    parser.add_argument("--remote", default=DEFAULT_REMOTE, help="git remote name or URL")
    parser.add_argument("--staging-ref", default=DEFAULT_STAGING_REF)
    parser.add_argument("--main-ref", default=DEFAULT_MAIN_REF)
    parser.add_argument("--expect-main", default=None, help="required remote main hash")
    parser.add_argument("--limit-bytes", type=int, default=HF_MAX_NON_LFS_BYTES)
    parser.add_argument("--timeout", type=int, default=900, help="subprocess timeout seconds")
    parser.add_argument("--transition-force", action="store_true")
    parser.add_argument("--expect-old-staging", default=None)
    parser.add_argument(
        "--check",
        action="store_true",
        help="verify remote staging equals canonical staging and only main/staging, zero tags",
    )
    parser.add_argument(
        "--preflight",
        action="store_true",
        help="scan canonical history for oversized non-LFS blobs only",
    )
    args = parser.parse_args(argv)
    try:
        if args.check:
            result = verify_remote(
                args.canonical,
                remote=args.remote,
                staging_ref=args.staging_ref,
                main_ref=args.main_ref,
                expect_main=args.expect_main,
                timeout=args.timeout,
            )
            print(format_verify(result))
            return 0 if result["ok"] else 1
        if args.preflight:
            result = preflight(args.canonical, args.staging_ref, args.limit_bytes)
            print(format_preflight(result))
            if not result["ok"]:
                for item in result["oversized_non_lfs"]:
                    print(
                        f"hf_direct_sync: blocker path={item['path']} "
                        f"size={item['size']} oid={item['oid']}"
                    )
            return 0 if result["ok"] else 2
        result = sync(
            args.canonical,
            remote=args.remote,
            staging_ref=args.staging_ref,
            transition_force=args.transition_force,
            expect_old_staging=args.expect_old_staging,
            expect_main=args.expect_main,
            limit_bytes=args.limit_bytes,
            timeout=args.timeout,
        )
        print(result["push_output"].rstrip())
        print(format_preflight(result["preflight"]))
        print(format_verify(result["verification"]))
        return 0 if result["verification"]["ok"] else 1
    except SyncError as exc:
        print(f"hf_direct_sync: FAIL: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
