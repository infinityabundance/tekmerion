#!/usr/bin/env python3
"""Preserve the exact constructor binaries a capture actually ran (T11.61.2).

A sealed capture binds its verdict to the *bytes* of the adjudicator, the
emitter and the capture driver.  Those programs are rebuilt as the tree moves,
so the historical bytes are not recoverable from `target/debug/` after the
next build.  This tool:

* collects every historical constructor identity recorded by the bound
  observations (adjudicator, capture driver) and by
  `research/axis-a/current-emission.csv` (the ARM/x86 emitters);
* records its SHA-256 and size, from the capture record where one exists and
  from the matching file otherwise;
* finds a file that still hashes to that identity (including an earlier
  committed version of a text script), copies it to a **content-addressed**
  store under `.bench/historical-binaries/<sha256>` (git-ignored), and verifies
  the copy;
* writes `research/axis-a/construction-binaries.csv` with
  `role,arch,identity_sha256,size_bytes,source_path,records,preserved_path,
  available,retrievable,note`.

`available` means the historical bytes were found somewhere now.  `retrievable`
means a verified content-addressed copy exists.  A missing identity is reported
`available=no, retrievable=no`; preservation is never claimed for bytes that
are not in hand.

Usage:
    python3 tools/preserve_binaries.py
    python3 tools/preserve_binaries.py --check
    python3 tools/preserve_binaries.py --self-test
    python3 tools/preserve_binaries.py --out PATH --store-dir DIR
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OBSERVATIONS = os.path.join(ROOT, "research", "axis-a", "observations")
CENSUS = os.path.join(ROOT, "research", "axis-a", "current-emission.csv")
OUT = os.path.join(ROOT, "research", "axis-a", "construction-binaries.csv")
STORE = os.path.join(ROOT, ".bench", "historical-binaries")
DRIVER_PATH = os.path.join(ROOT, "tools", "sealed_capture.sh")

MANIFEST_COLUMNS = [
    "role",
    "arch",
    "identity_sha256",
    "size_bytes",
    "source_path",
    "records",
    "preserved_path",
    "available",
    "retrievable",
    "note",
]


def sha256_file(path: str) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def is_hex64(value: str) -> bool:
    if not isinstance(value, str) or len(value) != 64:
        return False
    return all(character in "0123456789abcdef" for character in value.lower())


def rel(path: str) -> str:
    absolute = os.path.abspath(path)
    if absolute == ROOT or absolute.startswith(ROOT + os.sep):
        return os.path.relpath(absolute, ROOT)
    return absolute


def _live_digest(path: str) -> str:
    return sha256_file(path) if os.path.isfile(path) else ""


def collect_identities():
    """Every historical constructor identity the records and census name."""
    items: dict[tuple[str, str], dict] = {}

    def add(role, arch, sha, size, count, note):
        sha = (sha or "").strip().lower()
        if not is_hex64(sha):
            return
        key = (role, sha)
        entry = items.setdefault(
            key,
            {
                "role": role,
                "arch": arch,
                "identity_sha256": sha,
                "size_bytes": size,
                "records": 0,
                "note": note,
            },
        )
        entry["records"] += count
        if size and not entry.get("size_bytes"):
            entry["size_bytes"] = size

    if os.path.isdir(OBSERVATIONS):
        for name in sorted(os.listdir(OBSERVATIONS)):
            path = os.path.join(OBSERVATIONS, name, "observation.json")
            if not os.path.isfile(path):
                continue
            try:
                with open(path, "r", encoding="utf-8") as handle:
                    record = json.load(handle)
            except (OSError, ValueError):
                continue
            engine = record.get("engine") or {}
            doc = engine.get("doc") or {}
            for entry in doc.get("engine_binaries") or []:
                if not isinstance(entry, dict):
                    continue
                if entry.get("name") == "adjudicate":
                    add(
                        "adjudicate",
                        "all",
                        entry.get("sha256") or "",
                        entry.get("bytes"),
                        1,
                        "verdict-adjudicator recorded at capture",
                    )
            driver = engine.get("capture_driver") or {}
            at_capture = driver.get("sha256_at_capture") or driver.get("sha256") or ""
            add(
                "capture-driver",
                "all",
                at_capture,
                driver.get("bytes"),
                1,
                "capture driver recorded at capture",
            )

    if os.path.isfile(CENSUS):
        counts: dict[tuple[str, str], int] = {}
        with open(CENSUS, "r", encoding="utf-8", newline="") as handle:
            for row in csv.DictReader(handle):
                task = row.get("task") or ""
                arch = task.split(".", 1)[0]
                sha = (row.get("emitter_sha256") or "").strip().lower()
                if not is_hex64(sha):
                    continue
                counts[(arch, sha)] = counts.get((arch, sha), 0) + 1
        for (arch, sha), count in sorted(counts.items()):
            role = "emit" if arch == "arm" else "emit_x86"
            add(role, arch, sha, None, count, "answer emitter recorded in the emission census")

    return items


def _candidate_paths(role: str, expected_path: str | None):
    paths = []
    if expected_path:
        paths.append(
            expected_path if os.path.isabs(expected_path) else os.path.join(ROOT, expected_path)
        )
    if role == "adjudicate":
        names = ["adjudicate"]
    elif role in ("emit", "emit_x86"):
        names = [role]
    elif role == "capture-driver":
        names = ["sealed_capture.sh"]
    else:
        names = [role]
    for base in (
        os.path.join(ROOT, "target", "debug"),
        os.path.join(ROOT, "target", "release"),
        os.path.join(ROOT, "target", "debug", "deps"),
        os.path.join(ROOT, "target", "release", "deps"),
    ):
        for name in names:
            direct = os.path.join(base, name)
            if os.path.isfile(direct):
                paths.append(direct)
            try:
                for entry in sorted(os.listdir(base)):
                    if entry == name or entry.startswith(name + "-"):
                        candidate = os.path.join(base, entry)
                        if os.path.isfile(candidate):
                            paths.append(candidate)
            except OSError:
                pass
    if role == "capture-driver":
        paths.append(DRIVER_PATH)
    seen = set()
    unique = []
    for path in paths:
        absolute = os.path.abspath(path)
        if absolute not in seen:
            seen.add(absolute)
            unique.append(path)
    return unique


def _git_driver_versions():
    """Every committed version of the capture driver as `(source, bytes)`."""
    versions = []
    try:
        revisions = subprocess.run(
            ["git", "-C", ROOT, "rev-list", "--all", "--", "tools/sealed_capture.sh"],
            capture_output=True,
            text=True,
            check=False,
        ).stdout.split()
    except OSError:
        return versions
    for revision in revisions[:200]:
        completed = subprocess.run(
            ["git", "-C", ROOT, "show", f"{revision}:tools/sealed_capture.sh"],
            capture_output=True,
            check=False,
        )
        if completed.returncode == 0:
            versions.append((f"git:{revision[:12]}:tools/sealed_capture.sh", completed.stdout))
    return versions


def find_source(role: str, sha: str, size):
    """A path or an in-memory blob whose bytes hash to `sha`, or None."""
    for path in _candidate_paths(role, None):
        try:
            if size and os.path.getsize(path) != int(size):
                continue
            if sha256_file(path) == sha:
                return ("path", path)
        except OSError:
            continue
    if role == "capture-driver":
        for source, data in _git_driver_versions():
            if hashlib.sha256(data).hexdigest() == sha:
                return ("bytes", (source, data))
    return None


def preserve(store: str, sha: str, found):
    """Copy `found` into `<store>/<sha>` and verify it; return (path, ok, reason)."""
    os.makedirs(store, exist_ok=True)
    destination = os.path.join(store, sha)
    if os.path.isfile(destination) and sha256_file(destination) == sha:
        return destination, True, "already-preserved"
    temporary = destination + ".tmp"
    try:
        kind, payload = found
        if kind == "path":
            shutil.copyfile(payload, temporary)
        else:
            with open(temporary, "wb") as handle:
                handle.write(payload[1])
        if sha256_file(temporary) != sha:
            os.remove(temporary)
            return "", False, "copy-digest-mismatch"
        os.replace(temporary, destination)
    except OSError as exc:
        if os.path.exists(temporary):
            try:
                os.remove(temporary)
            except OSError:
                pass
        return "", False, f"copy-failed:{exc}"
    if sha256_file(destination) != sha:
        return "", False, "preserved-digest-mismatch"
    return destination, True, "preserved"


def _live_notes():
    return {
        "adjudicate": _live_digest(os.path.join(ROOT, "target", "debug", "adjudicate")),
        "emit": _live_digest(os.path.join(ROOT, "target", "debug", "emit")),
        "emit_x86": _live_digest(os.path.join(ROOT, "target", "debug", "emit_x86")),
        "capture-driver": _live_digest(DRIVER_PATH),
    }


def build_manifest(store: str = STORE):
    """Collect, preserve and return the manifest rows."""
    live = _live_notes()
    rows = []
    items = collect_identities()
    for key in sorted(items):
        item = items[key]
        role = item["role"]
        sha = item["identity_sha256"]
        size = item["size_bytes"]
        found = find_source(role, sha, size)
        preserved_path = ""
        available = "no"
        retrievable = "no"
        source_path = ""
        if found is not None:
            available = "yes"
            kind, payload = found
            source_path = payload if kind == "path" else payload[0]
            if kind == "path":
                source_path = rel(payload)
            destination, ok, reason = preserve(store, sha, found)
            if ok:
                retrievable = "yes"
                preserved_path = rel(destination)
                if not size:
                    size = os.path.getsize(destination)
            note_suffix = reason
        else:
            note_suffix = "historical-bytes-not-found"
        if size and isinstance(size, str):
            try:
                size = int(size)
            except ValueError:
                size = None
        live_sha = live.get(role, "")
        current = (
            f"current-live-sha256={live_sha} (rebuilt after capture)"
            if live_sha and live_sha != sha
            else (
                f"current-live-sha256={live_sha}"
                if live_sha
                else "current-live-binary-absent"
            )
        )
        note = f"{item['note']}; {current}; {note_suffix}"
        if role in ("adjudicate", "capture-driver"):
            note += "; size-recorded-at-capture"
        elif size is not None:
            note += "; size-measured-from-digest-matching-bytes (census records the digest only)"
        rows.append(
            [
                role,
                item["arch"],
                sha,
                "" if size is None else int(size),
                source_path,
                item["records"],
                preserved_path,
                available,
                retrievable,
                note,
            ]
        )
    return rows


def validate_manifest(path: str, root: str = ROOT, store: str | None = None):
    """Validate a `construction-binaries.csv`; never trusts a claimed digest."""
    root = os.path.abspath(root)
    store = os.path.abspath(store or os.path.join(root, ".bench", "historical-binaries"))
    problems: list[str] = []
    if not os.path.isfile(path):
        return False, [f"manifest-missing:{path}"]
    with open(path, "r", encoding="utf-8", newline="") as handle:
        reader = csv.reader(handle)
        try:
            header = next(reader)
        except StopIteration:
            return False, ["manifest-empty"]
        if header != MANIFEST_COLUMNS:
            problems.append("header-mismatch:" + ",".join(header))
            return False, problems
        seen = set()
        rows = 0
        for line, row in enumerate(reader, start=2):
            if not row or all(not field.strip() for field in row):
                continue
            rows += 1
            if len(row) != len(MANIFEST_COLUMNS):
                problems.append(f"row-{line}:column-count:{len(row)}")
                continue
            data = dict(zip(MANIFEST_COLUMNS, row))
            role = data["role"].strip()
            sha = data["identity_sha256"].strip().lower()
            size_text = data["size_bytes"].strip()
            available = data["available"].strip()
            retrievable = data["retrievable"].strip()
            preserved = data["preserved_path"].strip()
            if not role:
                problems.append(f"row-{line}:role-empty")
            if not is_hex64(sha):
                problems.append(f"row-{line}:identity-not-64-hex:{sha!r}")
                continue
            key = (role, sha)
            if key in seen:
                problems.append(f"row-{line}:duplicate-identity:{role}:{sha}")
            seen.add(key)
            size = None
            if size_text:
                try:
                    size = int(size_text)
                except ValueError:
                    problems.append(f"row-{line}:size-not-an-integer:{size_text!r}")
                else:
                    if size <= 0:
                        problems.append(f"row-{line}:size-not-positive:{size}")
            if available not in ("yes", "no"):
                problems.append(f"row-{line}:available-not-yes-no:{available!r}")
            if retrievable not in ("yes", "no"):
                problems.append(f"row-{line}:retrievable-not-yes-no:{retrievable!r}")
            if available == "no" and retrievable == "yes":
                problems.append(
                    f"row-{line}:claims-retrievable-but-unavailable:{role}:{sha}"
                )
            if available == "no":
                if preserved:
                    problems.append(f"row-{line}:unavailable-row-names-preserved-path")
                if size is None:
                    # A capture record normally gives the size; an emitter with
                    # no recorded size stays explicit rather than invented.
                    pass
            if retrievable == "yes":
                if not preserved:
                    problems.append(f"row-{line}:retrievable-without-preserved-path")
                    continue
                full = preserved if os.path.isabs(preserved) else os.path.join(root, preserved)
                full = os.path.abspath(full)
                if os.path.commonpath([full, store]) != store:
                    problems.append(
                        f"row-{line}:preserved-path-not-content-addressed:{preserved}"
                    )
                if os.path.basename(full) != sha:
                    problems.append(
                        f"row-{line}:preserved-name-is-not-the-identity:{preserved}"
                    )
                if not os.path.isfile(full):
                    problems.append(f"row-{line}:preserved-bytes-missing:{preserved}")
                    continue
                actual = sha256_file(full)
                if actual != sha:
                    problems.append(
                        f"row-{line}:preserved-digest-mismatch:"
                        f"recorded={sha}:actual={actual}"
                    )
                if size is not None and os.path.getsize(full) != size:
                    problems.append(
                        f"row-{line}:preserved-size-mismatch:"
                        f"recorded={size}:actual={os.path.getsize(full)}"
                    )
        if rows == 0:
            problems.append("manifest-no-rows")
    return not problems, problems


def write_manifest(path: str, rows) -> None:
    with open(path, "w", encoding="utf-8", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(MANIFEST_COLUMNS)
        writer.writerows(rows)


def self_test() -> int:
    cases = []

    def check(name, condition):
        cases.append((name, bool(condition)))

    with tempfile.TemporaryDirectory() as tmp:
        store = os.path.join(tmp, ".bench", "historical-binaries")
        os.makedirs(store)
        blob = b"historical-constructor"
        sha = hashlib.sha256(blob).hexdigest()
        preserved = os.path.join(store, sha)
        with open(preserved, "wb") as handle:
            handle.write(blob)
        manifest = os.path.join(tmp, "construction-binaries.csv")
        good = [
            "emit",
            "arm",
            sha,
            len(blob),
            "target/debug/emit",
            "120",
            os.path.join(".bench", "historical-binaries", sha),
            "yes",
            "yes",
            "test row",
        ]
        write_manifest(manifest, [good])
        ok, problems = validate_manifest(manifest, root=tmp, store=store)
        check("a valid manifest validates", ok and problems == [])

        with open(preserved, "wb") as handle:
            handle.write(b"changed")
        ok, _ = validate_manifest(manifest, root=tmp, store=store)
        check("a changed preserved binary fails", not ok)

        os.remove(preserved)
        ok, _ = validate_manifest(manifest, root=tmp, store=store)
        check("a missing preserved binary fails", not ok)

        dishonest = list(good)
        dishonest[7] = "no"
        dishonest[8] = "yes"
        write_manifest(manifest, [dishonest])
        ok, _ = validate_manifest(manifest, root=tmp, store=store)
        check("unavailable-but-retrievable is refused", not ok)

        malformed = list(good)
        malformed[2] = "not-a-digest"
        write_manifest(manifest, [malformed])
        ok, _ = validate_manifest(manifest, root=tmp, store=store)
        check("a malformed identity is refused", not ok)

        with open(manifest, "w", encoding="utf-8", newline="") as handle:
            handle.write("role,arch\n")
        ok, _ = validate_manifest(manifest, root=tmp, store=store)
        check("a malformed header is refused", not ok)

    failed = [name for name, ok in cases if not ok]
    for name, ok in cases:
        print(f"self-test {'ok' if ok else 'FAIL'} {name}")
    if failed:
        print(f"self-test FAILED: {len(failed)} case(s)")
        return 1
    print(f"self-test ok: {len(cases)} cases")
    return 0


def main(argv) -> int:
    parser = argparse.ArgumentParser(add_help=True)
    parser.add_argument("--out", default=OUT)
    parser.add_argument("--store-dir", default=STORE)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args(argv)

    if args.self_test:
        return self_test()
    if args.check:
        ok, problems = validate_manifest(args.out, root=ROOT, store=args.store_dir)
        print(f"manifest {rel(args.out)}")
        print(f"valid {'yes' if ok else 'no'}")
        for problem in problems:
            print(f"  problem {problem}")
        return 0 if ok else 1

    rows = build_manifest(args.store_dir)
    write_manifest(args.out, rows)
    available = sum(1 for row in rows if row[7] == "yes")
    retrievable = sum(1 for row in rows if row[8] == "yes")
    print(f"wrote {rel(args.out)}")
    print(f"rows {len(rows)}")
    print(f"available {available} unavailable {len(rows) - available}")
    print(f"retrievable {retrievable} not_retrievable {len(rows) - retrievable}")
    for row in rows:
        print(
            f"  {row[0]:15s} {row[2]} size={row[3] or 'unknown'} "
            f"records={row[5]} available={row[7]} retrievable={row[8]}"
        )
    ok, problems = validate_manifest(args.out, root=ROOT, store=args.store_dir)
    if not ok:
        print("manifest validation refused:")
        for problem in problems:
            print(f"  problem {problem}")
        return 1
    print("manifest validation ok")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
