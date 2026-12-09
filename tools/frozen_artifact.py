#!/usr/bin/env python3
"""Content-addressed store for frozen runtime artifacts (T11.65.15).

A digest in ``research/sealed/frozen.json`` names the bytes a sealed run used,
but it does not keep them: the next ``cargo build --release`` replaces
``target/release/emit`` and ``target/release/emit_x86``, and the recorded digest
can no longer be materialised.  This tool keeps the bytes themselves in a
content-addressed store under ``research/sealed/artifacts/``:

    research/sealed/artifacts/sha256/<sha256>.xz

Each file is the XZ-compressed original artifact, and its name is the SHA-256
of the *uncompressed* bytes.  Decompressing a file and hashing it must return
the file name; that is the store's integrity check.  The descriptor
(``frozen.json``) remains the authority on *which* artifacts a run needs: it is
not re-minted here and its semantics are unchanged.

The HOL image is deliberately **not** stored: it is multi-gigabyte and is
reconstructed from the stamped tree at ``.bench/hol-light-stamp3``.  The store
holds the executable engine binaries that a routine rebuild destroys.

Commands
--------
    python3 tools/frozen_artifact.py store   --manifest research/sealed/frozen.json
    python3 tools/frozen_artifact.py verify  --manifest research/sealed/frozen.json
    python3 tools/frozen_artifact.py list    --manifest research/sealed/frozen.json
    python3 tools/frozen_artifact.py restore --manifest research/sealed/frozen.json \
                                             --name emit_x86 --to /tmp/emit_x86
    python3 tools/frozen_artifact.py --self-test

``verify`` is offline and deterministic: it reads the descriptor and the store,
decompresses each expected artifact, and fails when a stored artifact is
missing or when its bytes hash to something other than the descriptor's digest.
It also refuses a store file whose own content does not hash to its name.

``restore`` materialises the exact frozen bytes at ``--to``, re-hashes the
result and compares it with the descriptor.  That is how an experiment is
re-run against the bytes the freeze pinned rather than against whatever the
last build left in ``target/release``.

The store is additive.  ``frozen.json`` is read, never written, and the freeze
is not re-minted.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import lzma
import os
import shutil
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DEFAULT_MANIFEST = os.path.join(ROOT, "research", "sealed", "frozen.json")
DEFAULT_STORE = os.path.join(ROOT, "research", "sealed", "artifacts")
DEFAULT_BUDGET_MB = 20.0
SHA_DIR = "sha256"
EXTENSION = ".xz"
PRESET = 9


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: str) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def is_hex64(value: object) -> bool:
    if not isinstance(value, str) or len(value) != 64:
        return False
    return all(character in "0123456789abcdef" for character in value.lower())


def rel(path: str) -> str:
    absolute = os.path.abspath(path)
    if absolute == ROOT or absolute.startswith(ROOT + os.sep):
        return os.path.relpath(absolute, ROOT)
    return absolute


def resolve(path: str) -> str:
    """Resolve a repository-relative path, or honour an absolute path."""
    return path if os.path.isabs(path) else os.path.join(ROOT, path)


def artifact_path(store: str, digest: str) -> str:
    return os.path.join(store, SHA_DIR, digest + EXTENSION)


def load_manifest(path: str) -> dict:
    with open(path, "r", encoding="utf-8") as handle:
        return json.load(handle)


def engine_artifacts(manifest: dict) -> list[dict]:
    """The freeze-critical executables the descriptor names, in stable order."""
    entries = []
    for item in manifest.get("engine_binaries", []):
        if not isinstance(item, dict):
            continue
        entries.append(
            {
                "name": item.get("name"),
                "path": item.get("path"),
                "sha256": item.get("sha256"),
                "bytes": item.get("bytes"),
                "present": bool(item.get("present")),
            }
        )
    entries.sort(key=lambda item: str(item["name"]))
    return entries


def compress(data: bytes) -> bytes:
    return lzma.compress(data, format=lzma.FORMAT_XZ, preset=PRESET)


def decompress(data: bytes) -> bytes:
    return lzma.decompress(data, format=lzma.FORMAT_XZ)


def store_size(store: str) -> int:
    directory = os.path.join(store, SHA_DIR)
    if not os.path.isdir(directory):
        return 0
    total = 0
    for name in os.listdir(directory):
        if name.endswith(EXTENSION):
            total += os.path.getsize(os.path.join(directory, name))
    return total


def write_atomic(path: str, data: bytes, mode: int | None = None) -> None:
    os.makedirs(os.path.dirname(path), exist_ok=True)
    directory = os.path.dirname(path)
    handle, temporary = tempfile.mkstemp(dir=directory, prefix=".tmp-", suffix=EXTENSION)
    try:
        with os.fdopen(handle, "wb") as out:
            out.write(data)
        if mode is not None:
            os.chmod(temporary, mode)
        os.replace(temporary, path)
    except BaseException:
        if os.path.exists(temporary):
            os.unlink(temporary)
        raise


def do_store(manifest_path: str, store: str, budget_mb: float) -> int:
    manifest = load_manifest(manifest_path)
    entries = engine_artifacts(manifest)
    if not entries:
        print("store: descriptor names no engine_binaries", file=sys.stderr)
        return 2

    planned: list[tuple[dict, bytes, str]] = []
    errors: list[str] = []
    for entry in entries:
        if not entry["present"]:
            errors.append(f"{entry['name']}: descriptor marks it absent")
            continue
        digest = entry["sha256"]
        if not is_hex64(digest):
            errors.append(f"{entry['name']}: descriptor digest is not 64-hex")
            continue
        source = resolve(entry["path"] or "")
        if os.path.isfile(source):
            data = open(source, "rb").read()
            live = sha256_bytes(data)
            if live != digest:
                errors.append(
                    f"{entry['name']}: source {rel(source)} hashes to {live}, "
                    f"descriptor says {digest}; refusing to store the wrong bytes"
                )
                continue
            planned.append((entry, data, digest))
        else:
            # The source may already have been destroyed by a rebuild; the
            # store can still be verified from an existing artifact.
            stored = artifact_path(store, digest)
            if os.path.isfile(stored):
                data = decompress(open(stored, "rb").read())
                if sha256_bytes(data) != digest:
                    errors.append(
                        f"{entry['name']}: existing store file {rel(stored)} is corrupt"
                    )
                # Nothing to write; already preserved.
            else:
                errors.append(
                    f"{entry['name']}: source {rel(source)} is missing and no "
                    f"stored artifact for {digest} exists"
                )

    if errors:
        for message in errors:
            print(f"store: {message}", file=sys.stderr)
        return 1

    # Pre-compress in memory so the budget is decided before anything is written.
    compressed = [(entry, data, digest, compress(data)) for entry, data, digest in planned]
    all_size = sum(len(blob) for _, _, _, blob in compressed)
    budget_bytes = int(budget_mb * 1024 * 1024)

    selected = compressed
    skipped: list[tuple[dict, int]] = []
    if all_size > budget_bytes:
        # Fall back to the run-critical binary when the full set does not fit.
        priority = [item for item in compressed if item[0]["name"] == "emit_x86"]
        fallback_size = sum(len(item[3]) for item in priority)
        if not priority or fallback_size > budget_bytes:
            print(
                f"store: compressed size {all_size} B exceeds the "
                f"{budget_mb:.1f} MB budget and no smaller run-critical subset fits",
                file=sys.stderr,
            )
            return 1
        selected = priority
        chosen = {item[0]["name"] for item in priority}
        skipped = [(item[0], len(item[3])) for item in compressed if item[0]["name"] not in chosen]

    for entry, data, digest, blob in selected:
        target = artifact_path(store, digest)
        if os.path.isfile(target):
            existing = sha256_bytes(decompress(open(target, "rb").read()))
            if existing != digest:
                print(
                    f"store: {rel(target)} exists but is corrupt; rewriting",
                    file=sys.stderr,
                )
                write_atomic(target, blob)
        else:
            write_atomic(target, blob)
        round_trip = sha256_bytes(decompress(open(target, "rb").read()))
        if round_trip != digest:
            print(
                f"store: round-trip mismatch for {entry['name']}: "
                f"{round_trip} != {digest}",
                file=sys.stderr,
            )
            return 1
        print(
            f"store: {entry['name']} digest={digest} "
            f"uncompressed={len(data)} stored={len(blob)} path={rel(target)}"
        )

    for entry, size in skipped:
        print(
            f"store: skipped {entry['name']} (compressed {size} B): full set exceeds "
            f"the {budget_mb:.1f} MB budget; only the run-critical emit_x86 is stored"
        )

    total = store_size(store)
    print(
        f"store=ok stored={len(selected)} total_store_bytes={total} "
        f"budget_bytes={budget_bytes}"
    )
    return 0


def verify_store(manifest: dict, store: str) -> list[str]:
    """Return the list of problems; empty means every expected artifact checks out."""
    problems: list[str] = []
    entries = engine_artifacts(manifest)
    if not entries:
        problems.append("descriptor names no engine_binaries")

    seen: set[str] = set()
    for entry in entries:
        name = entry["name"] or "<unnamed>"
        if not entry["present"]:
            # An absent engine is a descriptor fact, not a store obligation.
            print(f"verify: {name} absent in descriptor, not checked")
            continue
        digest = entry["sha256"]
        if not is_hex64(digest):
            problems.append(f"{name}: descriptor digest is not 64-hex")
            continue
        seen.add(digest)
        stored = artifact_path(store, digest)
        if not os.path.isfile(stored):
            problems.append(f"{name}: missing stored artifact {rel(stored)}")
            print(f"verify: {name} MISSING digest={digest}")
            continue
        blob = open(stored, "rb").read()
        try:
            data = decompress(blob)
        except lzma.LZMAError as error:
            problems.append(f"{name}: {rel(stored)} does not decompress: {error}")
            print(f"verify: {name} BAD-ARCHIVE digest={digest}")
            continue
        actual = sha256_bytes(data)
        if actual != digest:
            problems.append(
                f"{name}: stored bytes hash to {actual}, descriptor says {digest}"
            )
            print(f"verify: {name} MISMATCH digest={digest} actual={actual}")
            continue
        print(
            f"verify: {name} ok digest={digest} bytes={len(data)} "
            f"stored={len(blob)} path={rel(stored)}"
        )

    # The store must also be internally consistent: every file's name is the
    # digest of its decompressed content, whether or not the descriptor names it.
    directory = os.path.join(store, SHA_DIR)
    if os.path.isdir(directory):
        for name in sorted(os.listdir(directory)):
            if not name.endswith(EXTENSION):
                problems.append(f"{rel(os.path.join(directory, name))}: unexpected file")
                continue
            stem = name[: -len(EXTENSION)]
            if not is_hex64(stem):
                problems.append(f"{rel(os.path.join(directory, name))}: non-digest name")
                continue
            try:
                data = decompress(open(os.path.join(directory, name), "rb").read())
            except lzma.LZMAError as error:
                problems.append(f"{rel(os.path.join(directory, name))}: {error}")
                continue
            actual = sha256_bytes(data)
            if actual != stem:
                problems.append(
                    f"{rel(os.path.join(directory, name))}: content hashes to {actual}"
                )
    return problems


def do_verify(manifest_path: str, store: str) -> int:
    manifest = load_manifest(manifest_path)
    problems = verify_store(manifest, store)
    if problems:
        for problem in problems:
            print(f"verify: {problem}", file=sys.stderr)
        print(f"verify=FAIL problems={len(problems)}")
        return 1
    count = len([e for e in engine_artifacts(manifest) if e["present"]])
    print(f"verify=ok artifacts={count} store={rel(store)}")
    return 0


def do_list(manifest_path: str, store: str) -> int:
    manifest = load_manifest(manifest_path)
    entries = engine_artifacts(manifest)
    directory = os.path.join(store, SHA_DIR)
    for entry in entries:
        name = entry["name"]
        digest = entry["sha256"]
        stored = artifact_path(store, digest) if is_hex64(digest) else ""
        status = "stored" if stored and os.path.isfile(stored) else "missing"
        size = os.path.getsize(stored) if status == "stored" else 0
        print(f"{name}\t{status}\t{digest}\tstored_bytes={size}")
    print(f"store={rel(store)} total_store_bytes={store_size(store)}")
    if os.path.isdir(directory):
        known = {e["sha256"] for e in entries}
        for name in sorted(os.listdir(directory)):
            stem = name[: -len(EXTENSION)]
            if stem not in known:
                print(f"extra\t{stem}\tstored_bytes={os.path.getsize(os.path.join(directory, name))}")
    return 0


def do_restore(
    manifest_path: str,
    store: str,
    name: str | None,
    digest: str | None,
    destination: str,
    executable: bool,
) -> int:
    manifest = load_manifest(manifest_path)
    entries = engine_artifacts(manifest)

    if digest is None:
        if not name:
            print("restore: pass --name or --digest", file=sys.stderr)
            return 2
        matches = [entry for entry in entries if entry["name"] == name]
        if not matches:
            print(f"restore: descriptor names no artifact {name!r}", file=sys.stderr)
            return 2
        if len(matches) > 1:
            print(f"restore: descriptor names {name!r} more than once", file=sys.stderr)
            return 2
        digest = matches[0]["sha256"]

    if not is_hex64(digest):
        print(f"restore: {digest!r} is not a SHA-256 digest", file=sys.stderr)
        return 2

    if name is not None:
        named = [entry for entry in entries if entry["name"] == name]
        if named and named[0]["sha256"] != digest:
            print(
                f"restore: {name} descriptor digest {named[0]['sha256']} "
                f"does not match requested {digest}",
                file=sys.stderr,
            )
            return 1

    stored = artifact_path(store, digest)
    if not os.path.isfile(stored):
        print(f"restore: missing stored artifact {rel(stored)}", file=sys.stderr)
        return 1

    data = decompress(open(stored, "rb").read())
    actual = sha256_bytes(data)
    if actual != digest:
        print(
            f"restore: {rel(stored)} hashes to {actual}, expected {digest}",
            file=sys.stderr,
        )
        return 1

    write_atomic(destination, data, mode=0o755 if executable else None)
    restored = sha256_file(destination)
    if restored != digest:
        print(
            f"restore: wrote {destination} but it hashes to {restored}, "
            f"expected {digest}",
            file=sys.stderr,
        )
        return 1

    print(
        f"restore=ok name={name or '-'} digest={digest} "
        f"bytes={len(data)} to={destination}"
    )
    return 0


SELF_TEST_BYTES = b"tekmerion frozen artifact self-test\n" * 64


def self_test() -> int:
    failures = 0

    def check(condition: bool, label: str) -> None:
        nonlocal failures
        if not condition:
            failures += 1
        print(f"frozen_artifact self-test {'ok' if condition else 'FAIL'} {label}")

    digest = sha256_bytes(SELF_TEST_BYTES)
    manifest = {
        "engine_binaries": [
            {
                "name": "emit_x86",
                "path": "target/release/emit_x86",
                "sha256": digest,
                "bytes": len(SELF_TEST_BYTES),
                "present": True,
            }
        ]
    }

    with tempfile.TemporaryDirectory(prefix="frozen-artifact-selftest-") as tmp:
        store = os.path.join(tmp, "store")
        target = artifact_path(store, digest)
        write_atomic(target, compress(SELF_TEST_BYTES))

        # 1. A correct store verifies.
        check(verify_store(manifest, store) == [], "valid store verifies")

        # 2. A missing artifact fails.
        os.unlink(target)
        problems = verify_store(manifest, store)
        check(any("missing" in problem for problem in problems), "missing artifact fails")
        write_atomic(target, compress(SELF_TEST_BYTES))

        # 3. A mismatched artifact fails.
        write_atomic(target, compress(b"wrong bytes"))
        problems = verify_store(manifest, store)
        check(any("MISMATCH" in problem or "hash" in problem for problem in problems),
              "mismatched artifact fails")
        write_atomic(target, compress(SELF_TEST_BYTES))

        # 4. Restore materialises the exact bytes.
        destination = os.path.join(tmp, "restored")
        rc = do_restore(
            _write_manifest(tmp, manifest), store, "emit_x86", None, destination, True
        )
        check(rc == 0 and sha256_file(destination) == digest, "restore reproduces the digest")

    print(f"frozen_artifact self-test {'ok' if failures == 0 else 'FAILED'} ({failures} failure(s))")
    return 1 if failures else 0


def _write_manifest(directory: str, manifest: dict) -> str:
    path = os.path.join(directory, "frozen.json")
    with open(path, "w", encoding="utf-8") as handle:
        json.dump(manifest, handle, indent=2, sort_keys=True)
        handle.write("\n")
    return path


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true", help="run the store self-test")
    subparsers = parser.add_subparsers(dest="command")

    def common(sub: argparse.ArgumentParser) -> None:
        sub.add_argument("--manifest", default=DEFAULT_MANIFEST)
        sub.add_argument("--store", default=DEFAULT_STORE)

    store_parser = subparsers.add_parser("store", help="populate the store from live artifacts")
    common(store_parser)
    store_parser.add_argument("--budget-mb", type=float, default=DEFAULT_BUDGET_MB)

    verify_parser = subparsers.add_parser("verify", help="check stored artifacts against the descriptor")
    common(verify_parser)

    list_parser = subparsers.add_parser("list", help="list descriptor artifacts and store state")
    common(list_parser)

    restore_parser = subparsers.add_parser("restore", help="materialise a frozen artifact")
    common(restore_parser)
    restore_parser.add_argument("--name", default=None)
    restore_parser.add_argument("--digest", default=None)
    restore_parser.add_argument("--to", required=True)
    restore_parser.add_argument(
        "--no-executable",
        action="store_false",
        dest="executable",
        help="do not mark the restored file executable",
    )
    restore_parser.set_defaults(executable=True)

    args = parser.parse_args(argv)

    if args.self_test:
        return self_test()

    if args.command == "store":
        return do_store(args.manifest, args.store, args.budget_mb)
    if args.command == "verify":
        return do_verify(args.manifest, args.store)
    if args.command == "list":
        return do_list(args.manifest, args.store)
    if args.command == "restore":
        return do_restore(
            args.manifest, args.store, args.name, args.digest, args.to, args.executable
        )

    parser.print_help()
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
