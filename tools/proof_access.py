#!/usr/bin/env python3
"""T11.110.4 (XCII.684): default-deny human-proof access with logged unlock.

Default-denied roots (relative to ``--repo``):

  * every ``.bench/s2n-bignum/<arch>/proofs`` directory tree, and
  * ``.bench/ml_files`` when present.

``lock`` sets every directory and file in those roots to mode ``000`` using
filesystem permissions.  The running user owns the tree, so ``open`` fails with
``PermissionError``.  ``status`` derives ``locked`` only from actual
filesystem metadata (``os.lstat`` of each root, and entries where reachable);
it never opens a proof file.  The git-ignored state manifest is never the
source of ``locked`` and is used only as an explicitly labelled count hint
(``counts_source: "state-manifest-hint"``) for mode-000 roots that cannot be
traversed; with no manifest the counts are reported as unknown.

Every access grant (``unlock-run`` or persistent ``unlock``) must carry a
non-empty reason and operator.  Before any permission is relaxed, a JSONL
exposure record is appended automatically to ``research/axis-a/
proof-consultations.jsonl`` with UTC timestamp, git HEAD, reason, operator,
paths/root, and ``human_proof_access: true``.  If the record cannot be written,
the tool fails closed and does not unlock.  ``unlock-run`` always restores the
lock in a ``finally`` block, including when the command fails or raises.

Limits are stated in the receipt: filesystem permission locking is owner-level
and does not prevent a deliberate ``chmod`` back or access through another
copy/git object database; a deliberate override must still be an explicit
unlock through this tool so the exposure record is written.
"""

from __future__ import annotations

import argparse
import json
import os
import stat
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
STATE_SCHEMA = "tekmerion.proof-access-state/v1"
EXPOSURE_SCHEMA = "tekmerion.proof-consultation/v1"
STATUS_SCHEMA = "tekmerion.proof-access-status/v1"
DEFAULT_STATE_REL = ".bench/proof-access-state.json"
DEFAULT_LOG_REL = "research/axis-a/proof-consultations.jsonl"


class ProofAccessError(RuntimeError):
    """Fail-closed error for proof-access lock/unlock operations."""


def _resolve(repo: Path, value: str | None, default_rel: str) -> Path:
    if value:
        path = Path(value)
        return path if path.is_absolute() else repo / path
    return repo / default_rel


def _label(repo: Path, path: Path) -> str:
    try:
        return path.resolve().relative_to(repo.resolve()).as_posix()
    except ValueError:
        return str(path)


def default_roots(repo: Path) -> list[Path]:
    roots: list[Path] = []
    s2n = repo / ".bench/s2n-bignum"
    if s2n.is_dir():
        for candidate in sorted(s2n.glob("*/proofs")):
            if candidate.is_dir():
                roots.append(candidate)
    ml_files = repo / ".bench/ml_files"
    if ml_files.is_dir():
        roots.append(ml_files)
    return roots


def _mode_str(mode: int) -> str:
    return f"{stat.S_IMODE(mode):04o}"


def _collect_entries(repo: Path, root: Path) -> list[dict]:
    """Collect metadata for a root tree without opening any file."""
    entries: list[dict] = []

    def visit(path: Path) -> None:
        st = os.lstat(path)
        rel = _label(repo, path)
        if stat.S_ISLNK(st.st_mode):
            entries.append(
                {"path": rel, "kind": "symlink", "original_mode": _mode_str(st.st_mode)}
            )
            return
        if stat.S_ISDIR(st.st_mode):
            entries.append(
                {"path": rel, "kind": "dir", "original_mode": _mode_str(st.st_mode)}
            )
            with os.scandir(path) as iterator:
                children = sorted(iterator, key=lambda entry: entry.name)
            for child in children:
                visit(Path(child.path))
            return
        if stat.S_ISREG(st.st_mode):
            entries.append(
                {"path": rel, "kind": "file", "original_mode": _mode_str(st.st_mode)}
            )
            return
        entries.append(
            {"path": rel, "kind": "other", "original_mode": _mode_str(st.st_mode)}
        )

    visit(root)
    return entries


def _load_state(state_path: Path) -> dict | None:
    if not state_path.is_file():
        return None
    try:
        document = json.loads(state_path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise ProofAccessError(f"proof-access state unreadable: {state_path}: {exc}") from exc
    if document.get("schema") != STATE_SCHEMA:
        raise ProofAccessError(
            f"proof-access state schema mismatch: {document.get('schema')!r}"
        )
    if not isinstance(document.get("entries"), list):
        raise ProofAccessError("proof-access state has no entries list")
    return document


def _save_state(state_path: Path, document: dict) -> None:
    parent = state_path.parent
    if not parent.is_dir():
        raise ProofAccessError(
            f"cannot write proof-access state, parent missing: {parent}"
        )
    tmp = parent / f".{state_path.name}.tmp.{os.getpid()}"
    text = json.dumps(document, indent=2, sort_keys=True) + "\n"
    try:
        with tmp.open("w", encoding="utf-8") as handle:
            handle.write(text)
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(tmp, state_path)
    except OSError as exc:
        try:
            tmp.unlink(missing_ok=True)
        except OSError:
            pass
        raise ProofAccessError(f"cannot write proof-access state {state_path}: {exc}") from exc


def lock(repo: Path, state_path: Path, roots: list[Path] | None = None) -> dict:
    """Idempotently chmod 000 every directory/file under the proof roots."""
    repo = repo.resolve()
    roots = roots if roots is not None else default_roots(repo)
    existing = None
    try:
        existing = _load_state(state_path)
    except ProofAccessError:
        existing = None

    entries: list[dict] = []
    root_records: list[dict] = []
    newly_locked_roots: list[Path] = []
    seen_paths: set[str] = set()
    for root in roots:
        if not root.exists():
            root_records.append(
                {"path": _label(repo, root), "exists": False, "status": "missing"}
            )
            continue
        mode = stat.S_IMODE(os.lstat(root).st_mode)
        rel_root = _label(repo, root)
        if mode == 0:
            # Already locked (root is 000).  Reuse recorded entries if present;
            # otherwise record only the root with canonical restore modes.
            reused: list[dict] = []
            if existing:
                for entry in existing["entries"]:
                    entry_path = str(entry.get("path", ""))
                    if entry_path == rel_root or entry_path.startswith(rel_root.rstrip("/") + "/"):
                        if entry_path not in seen_paths:
                            reused.append(entry)
                            seen_paths.add(entry_path)
            if not reused:
                reused = [
                    {
                        "path": rel_root,
                        "kind": "dir",
                        "original_mode": "0755",
                    }
                ]
                seen_paths.add(rel_root)
            entries.extend(reused)
            root_records.append(
                {"path": rel_root, "exists": True, "status": "already-locked", "mode": "0000"}
            )
            continue

        root_entries = _collect_entries(repo, root)
        for entry in root_entries:
            if entry["path"] in seen_paths:
                continue
            entries.append(entry)
            seen_paths.add(entry["path"])
        newly_locked_roots.append(root)
        root_records.append(
            {"path": rel_root, "exists": True, "status": "locking", "mode": _mode_str(mode)}
        )

    counts = {
        "files": sum(1 for entry in entries if entry["kind"] == "file"),
        "dirs": sum(1 for entry in entries if entry["kind"] == "dir"),
        "symlinks": sum(1 for entry in entries if entry["kind"] == "symlink"),
        "other": sum(1 for entry in entries if entry["kind"] == "other"),
    }
    state_document = {
        "schema": STATE_SCHEMA,
        "repo": str(repo),
        "roots": [_label(repo, root) for root in roots],
        "entries": entries,
        "counts": counts,
        "locked_mode": "0000",
    }
    _save_state(state_path, state_document)

    # Files first, then directories deepest-first, so each chmod needs its
    # parent still traversable.
    file_entries = [
        entry for entry in entries if entry["kind"] == "file"
    ]
    dir_entries = sorted(
        [entry for entry in entries if entry["kind"] == "dir"],
        key=lambda entry: len(Path(entry["path"]).parts),
        reverse=True,
    )
    locked_set = {_label(repo, root) for root in newly_locked_roots}
    for entry in file_entries + dir_entries:
        entry_path = entry["path"]
        # Skip entries under roots that were already locked (their paths are
        # intentionally unreachable because an ancestor is 000).
        if not any(
            entry_path == prefix or entry_path.startswith(prefix.rstrip("/") + "/")
            for prefix in locked_set
        ):
            continue
        target = repo / entry_path
        try:
            os.chmod(target, 0, follow_symlinks=False)
        except FileNotFoundError:
            continue
        except PermissionError as exc:
            raise ProofAccessError(f"failed to lock {entry_path}: {exc}") from exc

    for root in roots:
        if not root.exists():
            continue
        mode = stat.S_IMODE(os.lstat(root).st_mode)
        if mode != 0:
            raise ProofAccessError(
                f"lock verification failed for {_label(repo, root)}: mode {_mode_str(mode)}"
            )

    return {
        "schema": "tekmerion.proof-access-lock/v1",
        "repo": str(repo),
        "state_file": _label(repo, state_path),
        "roots": root_records,
        "counts": counts,
        "locked": True,
    }


def _restore_defaults(repo: Path, roots: list[Path]) -> None:
    """Fallback when no state manifest exists: restore canonical modes."""
    for root in roots:
        if not root.exists():
            continue
        try:
            os.chmod(root, 0o755)
        except OSError as exc:
            raise ProofAccessError(f"failed to restore directory {root}: {exc}") from exc
        for current, dirnames, filenames in os.walk(root, followlinks=False):
            dirnames.sort()
            filenames.sort()
            base = Path(current)
            for name in dirnames:
                path = base / name
                if not path.is_symlink():
                    os.chmod(path, 0o755)
            for name in filenames:
                path = base / name
                if not path.is_symlink():
                    os.chmod(path, 0o644)


def unlock_internal(repo: Path, state_path: Path, roots: list[Path]) -> None:
    """Restore recorded modes without reading any file content."""
    repo = repo.resolve()
    state = _load_state(state_path)
    if state is None:
        _restore_defaults(repo, roots)
        return
    entries = state["entries"]
    dir_entries = sorted(
        [entry for entry in entries if entry["kind"] == "dir"],
        key=lambda entry: len(Path(entry["path"]).parts),
    )
    file_entries = sorted(
        [entry for entry in entries if entry["kind"] == "file"],
        key=lambda entry: entry["path"],
    )
    for entry in dir_entries:
        target = repo / entry["path"]
        if not target.exists() and not target.is_symlink():
            continue
        try:
            os.chmod(target, int(str(entry["original_mode"]), 8), follow_symlinks=False)
        except (FileNotFoundError, PermissionError) as exc:
            raise ProofAccessError(f"failed to unlock directory {entry['path']}: {exc}") from exc
    for entry in file_entries:
        target = repo / entry["path"]
        if not target.exists() and not target.is_symlink():
            continue
        try:
            os.chmod(target, int(str(entry["original_mode"]), 8), follow_symlinks=False)
        except (FileNotFoundError, PermissionError) as exc:
            raise ProofAccessError(f"failed to unlock file {entry['path']}: {exc}") from exc


def git_head(repo: Path) -> str:
    try:
        completed = subprocess.run(
            ["git", "-C", str(repo), "rev-parse", "HEAD"],
            capture_output=True,
            text=True,
            timeout=10,
        )
    except (OSError, subprocess.SubprocessError):
        return "unknown"
    if completed.returncode != 0:
        return "unknown"
    head = completed.stdout.strip()
    return head or "unknown"


def append_exposure(log_path: Path, record: dict) -> None:
    """Append one JSONL exposure record; fail closed if it cannot be written."""
    parent = log_path.parent
    if not parent.is_dir():
        raise ProofAccessError(
            f"refusing to unlock: exposure log directory missing: {parent}"
        )
    line = json.dumps(record, sort_keys=True, separators=(",", ":")) + "\n"
    try:
        with log_path.open("a", encoding="utf-8") as handle:
            handle.write(line)
            handle.flush()
            os.fsync(handle.fileno())
    except OSError as exc:
        raise ProofAccessError(
            f"refusing to unlock: cannot append exposure record {log_path}: {exc}"
        ) from exc


def build_exposure_record(
    repo: Path,
    reason: str,
    operator: str,
    mode: str,
    roots: list[Path],
    command: list[str] | None,
) -> dict:
    if not isinstance(reason, str) or not reason.strip():
        raise ProofAccessError("refusing to unlock: --reason is required and non-empty")
    if not isinstance(operator, str) or not operator.strip():
        raise ProofAccessError("refusing to unlock: --operator is required and non-empty")
    timestamp = datetime.now(timezone.utc).isoformat(timespec="seconds").replace("+00:00", "Z")
    return {
        "schema": EXPOSURE_SCHEMA,
        "timestamp_utc": timestamp,
        "git_head": git_head(repo),
        "reason": reason.strip(),
        "operator": operator.strip(),
        "mode": mode,
        "root": str(repo.resolve()),
        "paths_opened": [_label(repo, root) for root in roots if root.exists()],
        "command": command if command else None,
        "human_proof_access": True,
        "note": "No proof file content is recorded. Access was granted only after this record was appended.",
    }


def unlock_run(
    repo: Path,
    state_path: Path,
    log_path: Path,
    reason: str | None,
    operator: str | None,
    command: list[str],
) -> int:
    repo = repo.resolve()
    if not command:
        raise ProofAccessError("refusing to unlock-run: no command given after --")
    roots = default_roots(repo)
    record = build_exposure_record(
        repo,
        reason or "",
        operator or "",
        "unlock-run",
        roots,
        command,
    )
    # Mandatory record first; append_exposure raises before any unlock.
    append_exposure(log_path, record)
    rc = 0
    try:
        unlock_internal(repo, state_path, roots)
        try:
            completed = subprocess.run(command)
            rc = completed.returncode
        except OSError as exc:
            print(f"proof_access: command failed to start: {exc}", file=sys.stderr)
            rc = 127
    finally:
        try:
            lock(repo, state_path, roots)
        except ProofAccessError as exc:
            print(f"proof_access: CRITICAL re-lock failed: {exc}", file=sys.stderr)
            rc = rc if rc != 0 else 1
    return rc


def unlock_persistent(
    repo: Path,
    state_path: Path,
    log_path: Path,
    reason: str | None,
    operator: str | None,
) -> int:
    repo = repo.resolve()
    roots = default_roots(repo)
    record = build_exposure_record(
        repo, reason or "", operator or "", "unlock", roots, None
    )
    append_exposure(log_path, record)
    try:
        unlock_internal(repo, state_path, roots)
    except ProofAccessError:
        try:
            lock(repo, state_path, roots)
        except ProofAccessError:
            pass
        raise
    print("proof_access: unlocked; exposure record appended")
    return 0


def _walk_metadata(root: Path) -> dict:
    """Count entries and inspect modes under a reachable root, metadata only.

    Never opens a file.  Returns ``files``/``dirs`` (None when a directory
    cannot be listed) and ``entries_all_locked`` (whether every reachable entry
    has mode 000).
    """
    files = 0
    dirs = 0
    symlinks = 0
    other = 0
    entries_all_locked = True
    reachable = True
    stack = [root]
    while stack:
        current = stack.pop()
        try:
            st = os.lstat(current)
        except OSError:
            reachable = False
            break
        mode = stat.S_IMODE(st.st_mode)
        if mode != 0:
            entries_all_locked = False
        if stat.S_ISLNK(st.st_mode):
            symlinks += 1
            continue
        if stat.S_ISDIR(st.st_mode):
            dirs += 1
            try:
                with os.scandir(current) as iterator:
                    children = sorted(iterator, key=lambda entry: entry.name)
            except OSError:
                reachable = False
                continue
            for child in reversed(children):
                stack.append(Path(child.path))
        elif stat.S_ISREG(st.st_mode):
            files += 1
        else:
            other += 1
    return {
        "files": files if reachable else None,
        "dirs": dirs if reachable else None,
        "symlinks": symlinks if reachable else None,
        "other": other if reachable else None,
        "entries_all_locked": entries_all_locked if reachable else None,
        "reachable": reachable,
    }


def status(repo: Path, state_path: Path, roots: list[Path] | None = None) -> dict:
    """Report lock state from actual filesystem metadata.

    ``locked`` is derived only from ``os.lstat`` of each proof root (and, where
    reachable, the entries beneath it).  The state manifest is never consulted
    for ``locked``; when present it is used only as an explicitly labelled
    count hint (``counts_source: "state-manifest-hint"``) for mode-000 roots
    that cannot be traversed.  With no manifest, an unreachable locked root
    reports ``files``/``dirs`` as ``None`` (JSON null) and
    ``counts_source: "unknown-locked"``.
    """
    repo = repo.resolve()
    roots = roots if roots is not None else default_roots(repo)
    state = None
    try:
        state = _load_state(state_path)
    except ProofAccessError:
        state = None
    entries = state["entries"] if state else []
    roots_info = []
    # An empty root set means there is no reachable human-proof tree (for a
    # fresh checkout with no .bench): report it as default-denied.
    all_locked = True
    counts_known = True
    total_files = 0
    total_dirs = 0
    for root in roots:
        rel_root = _label(repo, root)
        try:
            st = os.lstat(root)
        except FileNotFoundError:
            roots_info.append(
                {
                    "path": rel_root,
                    "exists": False,
                    "locked": False,
                    "mode": None,
                    "files": None,
                    "dirs": None,
                    "counts_source": "missing",
                    "entries_all_locked": None,
                }
            )
            all_locked = False
            counts_known = False
            continue
        mode = stat.S_IMODE(st.st_mode)
        locked = mode == 0
        if not locked:
            all_locked = False
        if locked:
            # A mode-000 root cannot be traversed for counts.  Counts may be
            # shown only as a labelled hint from the state manifest; the hint
            # never changes `locked`.
            matching = [
                entry
                for entry in entries
                if entry.get("path") == rel_root
                or str(entry.get("path", "")).startswith(
                    rel_root.rstrip("/") + "/"
                )
            ]
            if matching:
                files = sum(
                    1 for entry in matching if entry.get("kind") == "file"
                )
                dirs = sum(1 for entry in matching if entry.get("kind") == "dir")
                counts_source = "state-manifest-hint"
            else:
                files = None
                dirs = None
                counts_source = "unknown-locked"
            entries_all_locked = None
        else:
            walk = _walk_metadata(root)
            files = walk["files"]
            dirs = walk["dirs"]
            entries_all_locked = walk["entries_all_locked"]
            counts_source = (
                "metadata-walk" if walk["reachable"] else "unknown-unreadable"
            )
        if isinstance(files, int):
            total_files += files
        else:
            counts_known = False
        if isinstance(dirs, int):
            total_dirs += dirs
        else:
            counts_known = False
        roots_info.append(
            {
                "path": rel_root,
                "exists": True,
                "locked": locked,
                "mode": _mode_str(mode),
                "files": files,
                "dirs": dirs,
                "counts_source": counts_source,
                "entries_all_locked": entries_all_locked,
            }
        )
    return {
        "schema": STATUS_SCHEMA,
        "repo": str(repo),
        "locked": all_locked,
        "roots": roots_info,
        "counts": {
            "files": total_files if counts_known else None,
            "dirs": total_dirs if counts_known else None,
        },
        "state_file": _label(repo, state_path),
        "state_manifest_used_for_locked": False,
        "exposure_log": DEFAULT_LOG_REL,
        "content_read": False,
    }


def _write_exposure_log_default(repo: Path, log_arg: str | None) -> Path:
    return _resolve(repo, log_arg, DEFAULT_LOG_REL)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", default=str(ROOT), help="repository root")
    parser.add_argument(
        "--state",
        default=None,
        help=f"state manifest path (default: <repo>/{DEFAULT_STATE_REL})",
    )
    parser.add_argument(
        "--log",
        default=None,
        help=f"exposure JSONL path (default: <repo>/{DEFAULT_LOG_REL})",
    )
    sub = parser.add_subparsers(dest="action", required=True)
    sub.add_parser("lock", help="default-deny the proof roots (idempotent)")
    sub.add_parser("relock", help="alias for lock")
    sub.add_parser("status", help="report lock state and counts (no content reads)")
    p_unlock = sub.add_parser("unlock", help="persistent logged unlock")
    p_unlock.add_argument("--reason", default=None)
    p_unlock.add_argument("--operator", default=None)
    p_run = sub.add_parser("unlock-run", help="logged temporary unlock around a command")
    p_run.add_argument("--reason", default=None)
    p_run.add_argument("--operator", default=None)
    p_run.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args(argv)

    repo = Path(args.repo).resolve()
    state_path = _resolve(repo, args.state, DEFAULT_STATE_REL)
    log_path = _write_exposure_log_default(repo, args.log)

    try:
        if args.action in ("lock", "relock"):
            result = lock(repo, state_path)
            print(
                "proof_access: locked roots={} files={} dirs={} state={}".format(
                    len([r for r in result["roots"] if r.get("exists")]),
                    result["counts"]["files"],
                    result["counts"]["dirs"],
                    result["state_file"],
                )
            )
            return 0
        if args.action == "status":
            document = status(repo, state_path)
            print(json.dumps(document, indent=2, sort_keys=True))
            return 0 if document["locked"] else 1
        if args.action == "unlock":
            return unlock_persistent(
                repo, state_path, log_path, args.reason, args.operator
            )
        if args.action == "unlock-run":
            command = list(args.command)
            if command and command[0] == "--":
                command = command[1:]
            return unlock_run(
                repo, state_path, log_path, args.reason, args.operator, command
            )
    except ProofAccessError as exc:
        print(f"proof_access: {exc}", file=sys.stderr)
        return 2
    print(f"proof_access: unknown action: {args.action}", file=sys.stderr)
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
