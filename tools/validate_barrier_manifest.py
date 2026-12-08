#!/usr/bin/env python3
"""Strict, fail-closed validator for the sealed read-barrier manifest (T11.57.1.5).

A manifest is a JSON object with these keys and no others:

    {
      "allow":    [ "<absolute path>", ... ],   # required, non-empty
      "allow_rw": [ "<absolute path>", ... ],   # optional, defaults to []
      "deny":     [ "<absolute path>", ... ],   # optional, defaults to []
      "note":     "<string>",                   # optional, ignored
      "run_id":   "<string>"                    # optional, ignored
    }

It is refused (exit status 2) if the file is missing, unreadable, not valid
JSON, not a JSON object, carries an unknown key, gives a non-list for a
collection, gives a non-string element, gives a path that is not absolute
(does not start with "/"), supplies no allow path, or has an overlap between
the allow/allow-rw set and the deny set in *either* direction (an allow path
inside a deny path, or a deny path inside an allow path).

Paths are canonicalised with ``os.path.realpath`` (non-strict), which matches
``realpath -m``.  The canonicalised sets are what the shell wrapper mounts, so
the overlap test is performed on exactly the paths that will be bound.

Command line::

    python3 tools/validate_barrier_manifest.py <manifest.json>       # prints OK
    python3 tools/validate_barrier_manifest.py --nul <manifest.json> # NUL records

``--nul`` is the machine-readable form used by ``tools/sealed_readbarrier.sh``.
It writes records terminated by NUL, in the order ``S <sha256>`` (the digest of
the exact bytes that were parsed), then ``A <path>`` for each allow path,
``R <path>`` for each allow-rw path, and ``D <path>`` for each deny path.  Emit
and validate happen in one pass over one read of the file, so the recorded
digest cannot diverge from the validated set.

No third-party packages are used.
"""

from __future__ import annotations

import hashlib
import json
import os
import sys

COLLECTION_KEYS = ("allow", "allow_rw", "deny")
OPTIONAL_KEYS = ("note", "run_id")
ALLOWED_KEYS = frozenset(COLLECTION_KEYS + OPTIONAL_KEYS)


class ManifestError(Exception):
    """A manifest is invalid; the message says why."""


def _canon(path: str) -> str:
    """Canonicalise like ``realpath -m``: resolve what exists, keep the rest."""
    return os.path.realpath(path)


def _is_within(child: str, parent: str) -> bool:
    """True when ``child`` is ``parent`` or lies below it (path-component wise)."""
    if child == parent:
        return True
    return child.startswith(parent.rstrip("/") + "/")


def _dedupe(seq):
    seen = set()
    out = []
    for item in seq:
        if item not in seen:
            seen.add(item)
            out.append(item)
    return out


def _check_collection(doc, key, *, required, require_nonempty=False):
    if key not in doc:
        if required:
            raise ManifestError(f"missing required key {key!r}")
        return []
    value = doc[key]
    if not isinstance(value, list):
        raise ManifestError(
            f"key {key!r} must be a list, got {type(value).__name__}"
        )
    out = []
    for index, item in enumerate(value):
        if not isinstance(item, str):
            raise ManifestError(
                f"{key}[{index}] must be a string, got {type(item).__name__}"
            )
        if not item.startswith("/"):
            raise ManifestError(
                f"{key}[{index}] = {item!r} is not an absolute path "
                f"(must start with '/')"
            )
        out.append(_canon(item))
    if require_nonempty and not out:
        raise ManifestError(
            f"key {key!r} must not be empty (a run must allow at least one path)"
        )
    return out


def validate_manifest(doc):
    """Validate a parsed manifest and return canonicalised allow/allow_rw/deny.

    Raises :class:`ManifestError` on any refusal.
    """
    if not isinstance(doc, dict):
        raise ManifestError(
            f"manifest must be a JSON object, got {type(doc).__name__}"
        )
    unknown = sorted(set(doc) - ALLOWED_KEYS)
    if unknown:
        raise ManifestError("unknown key(s): " + ", ".join(unknown))

    allow = _check_collection(doc, "allow", required=True, require_nonempty=True)
    allow_rw = _check_collection(doc, "allow_rw", required=False)
    deny = _check_collection(doc, "deny", required=False)

    for allow_path in allow + allow_rw:
        for deny_path in deny:
            if _is_within(allow_path, deny_path):
                raise ManifestError(
                    f"allow path {allow_path} is inside deny path {deny_path}"
                )
            if _is_within(deny_path, allow_path):
                raise ManifestError(
                    f"deny path {deny_path} is inside allow path {allow_path}"
                )

    return {
        "allow": _dedupe(allow),
        "allow_rw": _dedupe(allow_rw),
        "deny": _dedupe(deny),
    }


def load_manifest(path):
    """Read, parse and validate ``path``; return (canonical sets, sha256 hex)."""
    try:
        with open(path, "rb") as handle:
            raw = handle.read()
    except FileNotFoundError:
        raise ManifestError(f"manifest file not found: {path}")
    except OSError as exc:
        raise ManifestError(f"cannot read manifest {path}: {exc}")
    digest = hashlib.sha256(raw).hexdigest()
    try:
        doc = json.loads(raw.decode("utf-8"))
    except UnicodeDecodeError as exc:
        raise ManifestError(f"manifest {path} is not valid UTF-8: {exc}")
    except json.JSONDecodeError as exc:
        raise ManifestError(f"manifest {path} is not valid JSON: {exc}")
    return validate_manifest(doc), digest


def _emit_nul(sets, digest):
    out = sys.stdout.buffer
    out.write(b"S\0" + digest.encode("ascii") + b"\0")
    for record, key in (("A", "allow"), ("R", "allow_rw"), ("D", "deny")):
        for path in sets[key]:
            out.write(record.encode("ascii") + b"\0" + os.fsencode(path) + b"\0")
    out.flush()


def main(argv):
    args = list(argv)
    nul = False
    if args and args[0] == "--nul":
        nul = True
        args = args[1:]
    if len(args) != 1:
        print(
            "usage: validate_barrier_manifest.py [--nul] <manifest.json>",
            file=sys.stderr,
        )
        return 2
    try:
        sets, digest = load_manifest(args[0])
    except ManifestError as exc:
        print(f"validate_barrier_manifest: refused: {exc}", file=sys.stderr)
        return 2
    if nul:
        _emit_nul(sets, digest)
    else:
        print("OK")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
