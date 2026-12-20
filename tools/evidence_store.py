#!/usr/bin/env python3
"""Compact content-addressed evidence store (T11.126.7).

This is a non-destructive prototype for packing large JSON/JSONL/text evidence
into a content-addressed, compressed, deduplicated store while preserving the
original files byte-for-byte.  Existing receipts and measurement files remain
canonical and are never rewritten or moved; the store is a separate tree that
can be placed out-of-band (for example under the git-ignored ``.bench/``) or
committed later as a tiny manifest/index.

Design summary
--------------
* Objects are identified by the SHA-256 of their *uncompressed* chunk bytes
  (``objects/sha256/<00>/<digest>.<codec>``).  The path is the content address,
  so an object is immutable: writing a different byte sequence to the same
  address is refused, and a corrupt object fails decompression/digest checks.
* Files are split by a deterministic Gear rolling-hash content-defined chunker
  (FastCDC-style min/avg/max bounds).  Identical chunks shared by near-duplicate
  measurement files are stored once and referenced by every entry.
* Each chunk is compressed independently with a codec recorded in the manifest
  (default: stdlib ``compression.zstd`` level 15; ``xz``/``gzip``/``none`` are
  also supported for explicit choices and benchmarks).
* ``manifest.json`` is canonical deterministic JSON (sorted keys, compact
  separators) recording provenance (source path, digest, size, media type,
  optional workload/kind/references), the ordered chunk digests and their raw
  sizes.  Re-packing the same inputs with the same settings yields identical
  manifest bytes.  No timestamps or machine-specific data are stored.
* ``verify`` re-hashes every referenced chunk and every reconstructed entry; a
  missing object, corrupt/truncated object, digest mismatch or manifest
  inconsistency is a nonzero failure.  ``get`` restores through a temporary
  file and refuses to replace an existing destination without ``--force``.
* ``index`` builds an optional SQLite index (indexed columns for id, content
  digest, path, workload, references and chunk digest) and ``lookup`` fails
  closed if the index is stale relative to the manifest.
* ``analyze``/``stream-summary`` parses JSON or JSONL incrementally without
  loading the file into memory: it reports top-level keys, container/element
  counts, deduplicated object key-schema signatures, numeric minima/maxima and
  selected peak metrics.  It can read either a path or a store entry (streaming
  decompressed chunks and verifying them on the way).
* Fail-closed policy: protected/forbidden paths are refused for reads and
  writes; any single file written by the tool may not exceed the 8 MiB
  committed-evidence limit (default 8,388,608 bytes, configurable for tests);
  an input larger than ``--max-input-bytes`` (default 64 MiB) is refused before
  reading; oversized restores need ``--allow-large-output``.

The store is intentionally conservative.  It never deletes objects, never
rewrites the manifest of an existing conflicting id, and rolls back objects it
created when a pack fails before the manifest is committed.
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import json
import lzma
import math
import mimetypes
import os
import re
import sqlite3
import stat
import sys
import tempfile
from pathlib import Path
from typing import Any, BinaryIO, Iterable, Iterator

try:  # Python 3.14 stdlib zstd (PEP 784); checked lazily for older Python too.
    from compression import zstd as _zstd
except Exception:  # pragma: no cover - exercised only on older interpreters
    _zstd = None

SCHEMA = "tekmerion.evidence-store/1"
SUMMARY_SCHEMA = "tekmerion.evidence-stream-summary/1"
STATS_SCHEMA = "tekmerion.evidence-store-stats/1"

#: AGENTS.md §7b: no committed evidence blob may be larger than 8 MiB.
MAX_COMMITTED_BLOB_BYTES = 8 * 1024 * 1024  # 8,388,608 bytes
DEFAULT_MAX_INPUT_BYTES = 64 * 1024 * 1024

DEFAULT_CODEC = "zstd"
DEFAULT_LEVELS = {"zstd": 15, "xz": 6, "gzip": 6, "none": 0}
DEFAULT_CHUNK_MIN = 16 * 1024
DEFAULT_CHUNK_AVG_BITS = 16  # expected boundary spacing 64 KiB
DEFAULT_CHUNK_MAX = 128 * 1024

ROOT = Path(__file__).resolve().parent.parent
REPO_ROOT = ROOT

_HEX64 = re.compile(r"^[0-9a-f]{64}$")
_FORBIDDEN_READ_PATTERNS = (
    re.compile(r"(^|/)\.bench/s2n-bignum/[^/]+/proofs(/|$)"),
    re.compile(r"(^|/)\.bench/ml_files(/|$)"),
    re.compile(r"(^|/)\.bench/toplevel-thms/[^/]+\.ml$"),
    re.compile(r"(^|/)research/axis-a/proof-consultations\.jsonl$"),
)
_PROTECTED_WRITE_PATTERNS = (
    re.compile(r"(^|/)\.git(/|$)"),
    re.compile(r"(^|/)research/axis-a(/|$)"),
    re.compile(r"(^|/)research/sealed(/|$)"),
    re.compile(r"\.ots$"),
)


class EvidenceStoreError(Exception):
    """A fail-closed refusal or integrity failure with a stable code."""

    def __init__(self, code: str, message: str, exit_code: int = 2):
        super().__init__(message)
        self.code = code
        self.message = message
        self.exit_code = exit_code

    def __str__(self) -> str:  # pragma: no cover - trivial
        return f"{self.code}: {self.message}"


# ---------------------------------------------------------------------------
# Path policy
# ---------------------------------------------------------------------------


def _path_forms(path: os.PathLike[str] | str, repo_root: Path) -> set[str]:
    p = os.path.abspath(os.fspath(path))
    forms = {p.replace(os.sep, "/")}
    try:
        rp = os.path.realpath(p)
        forms.add(rp.replace(os.sep, "/"))
    except OSError:
        pass
    root = os.path.abspath(os.fspath(repo_root)).replace(os.sep, "/")
    for form in list(forms):
        if form == root:
            forms.add(".")
        elif form.startswith(root + "/"):
            forms.add(form[len(root) + 1 :])
    return forms


def is_forbidden_path(path: os.PathLike[str] | str, repo_root: Path | None = None) -> bool:
    """True when *path* matches a protected read-forbidden evidence path.

    The check is lexical and symlink-resolved; it never lists or opens the
    candidate path.
    """
    root = Path(repo_root) if repo_root is not None else REPO_ROOT
    forms = _path_forms(path, root)
    return any(pat.search(form) for form in forms for pat in _FORBIDDEN_READ_PATTERNS)


def is_protected_write_path(path: os.PathLike[str] | str, repo_root: Path | None = None) -> bool:
    """True when writing *path* would touch protected repository state."""
    root = Path(repo_root) if repo_root is not None else REPO_ROOT
    forms = _path_forms(path, root)
    return any(pat.search(form) for form in forms for pat in _PROTECTED_WRITE_PATTERNS)


def check_readable_path(path: os.PathLike[str] | str, repo_root: Path | None = None) -> None:
    if is_forbidden_path(path, repo_root):
        raise EvidenceStoreError(
            "forbidden-path",
            f"refusing protected read path: {os.fspath(path)}",
        )


def check_writable_path(path: os.PathLike[str] | str, repo_root: Path | None = None) -> None:
    if is_forbidden_path(path, repo_root):
        raise EvidenceStoreError(
            "forbidden-path",
            f"refusing protected write path: {os.fspath(path)}",
        )
    if is_protected_write_path(path, repo_root):
        raise EvidenceStoreError(
            "protected-path",
            f"refusing to write protected repository state: {os.fspath(path)}",
        )


def display_path(path: os.PathLike[str] | str, repo_root: Path | None = None) -> str:
    """Stable provenance path: repository-relative when inside the repository."""
    root = os.path.abspath(os.fspath(Path(repo_root) if repo_root is not None else REPO_ROOT))
    p = os.path.abspath(os.fspath(path))
    try:
        rel = os.path.relpath(p, root).replace(os.sep, "/")
    except ValueError:
        return p.replace(os.sep, "/")
    if rel == ".":
        return "."
    if rel.startswith("../"):
        return p.replace(os.sep, "/")
    return rel


def media_type_for(path: os.PathLike[str] | str) -> str:
    s = os.fspath(path).lower()
    if s.endswith(".jsonl") or s.endswith(".ndjson"):
        return "application/x-ndjson"
    if s.endswith(".json"):
        return "application/json"
    if s.endswith(".md"):
        return "text/markdown"
    if s.endswith((".txt", ".log", ".out", ".stdout", ".stderr")):
        return "text/plain"
    guessed, _ = mimetypes.guess_type(s)
    return guessed or "application/octet-stream"


# ---------------------------------------------------------------------------
# Compression codecs
# ---------------------------------------------------------------------------


def _require_zstd() -> Any:
    if _zstd is None:
        raise EvidenceStoreError(
            "codec-unavailable",
            "stdlib compression.zstd is unavailable on this Python interpreter",
        )
    return _zstd


def compress_bytes(data: bytes, codec: str, level: int) -> bytes:
    if codec == "zstd":
        return _require_zstd().compress(data, level=level)
    if codec == "xz":
        return lzma.compress(data, preset=level)
    if codec == "gzip":
        return gzip.compress(data, compresslevel=level, mtime=0)
    if codec == "none":
        return bytes(data)
    raise EvidenceStoreError("unknown-codec", f"unknown codec: {codec}")


def decompress_bytes(data: bytes, codec: str) -> bytes:
    try:
        if codec == "zstd":
            return _require_zstd().decompress(data)
        if codec == "xz":
            return lzma.decompress(data)
        if codec == "gzip":
            return gzip.decompress(data)
        if codec == "none":
            return bytes(data)
    except EvidenceStoreError:
        raise
    except Exception as exc:
        raise EvidenceStoreError("object-corrupt", f"decompression failed: {exc}", exit_code=1) from exc
    raise EvidenceStoreError("unknown-codec", f"unknown codec: {codec}")


def _validate_codec_level(codec: str, level: int) -> None:
    if codec not in DEFAULT_LEVELS:
        raise EvidenceStoreError("unknown-codec", f"unknown codec: {codec}")
    if codec == "zstd":
        if not (-131072 <= level <= 22):
            raise EvidenceStoreError("bad-level", f"zstd level out of range: {level}")
    elif codec == "xz":
        if not (0 <= level <= 9):
            raise EvidenceStoreError("bad-level", f"xz preset out of range: {level}")
    elif codec == "gzip":
        if not (1 <= level <= 9):
            raise EvidenceStoreError("bad-level", f"gzip level out of range: {level}")
    elif codec == "none":
        if level != 0:
            raise EvidenceStoreError("bad-level", "codec 'none' requires level 0")


# ---------------------------------------------------------------------------
# Deterministic content-defined chunking (Gear rolling hash)
# ---------------------------------------------------------------------------

_GEAR = tuple(
    int.from_bytes(hashlib.sha256(bytes([i])).digest()[:8], "little") for i in range(256)
)
_GEAR_MASK = 0xFFFFFFFFFFFFFFFF


class GearChunker:
    """Streaming Gear-based content-defined chunker (FastCDC-style bounds)."""

    def __init__(self, min_bytes: int, avg_bits: int, max_bytes: int):
        if min_bytes < 1 or max_bytes < min_bytes or not (1 <= avg_bits <= 31):
            raise EvidenceStoreError("bad-chunker", "invalid chunker parameters")
        self.min_bytes = min_bytes
        self.avg_bits = avg_bits
        self.max_bytes = max_bytes
        self.mask = (1 << avg_bits) - 1
        self._h = 0
        self._buf = bytearray()
        self._cur_len = 0

    def feed(self, data: bytes) -> Iterator[bytes]:
        pos = 0
        n = len(data)
        gear = _GEAR
        mask = self.mask
        min_bytes = self.min_bytes
        max_bytes = self.max_bytes
        while pos < n:
            h = self._h
            cur_len = self._cur_len
            remain_cap = max_bytes - cur_len
            limit = min(n, pos + remain_cap)
            start = pos
            boundary = False
            while pos < limit:
                h = ((h << 1) + gear[data[pos]]) & _GEAR_MASK
                pos += 1
                cur_len += 1
                if cur_len >= min_bytes and (h & mask) == 0:
                    boundary = True
                    break
            if pos > start:
                self._buf.extend(data[start:pos])
            self._h = h
            self._cur_len = cur_len
            if cur_len >= max_bytes:
                boundary = True
            if boundary:
                chunk = bytes(self._buf)
                self._buf.clear()
                self._cur_len = 0
                self._h = 0
                yield chunk

    def finish(self) -> bytes | None:
        if self._buf:
            chunk = bytes(self._buf)
            self._buf.clear()
            self._cur_len = 0
            self._h = 0
            return chunk
        return None


def iter_stream_chunks(
    blocks: Iterable[bytes], min_bytes: int, avg_bits: int, max_bytes: int
) -> Iterator[bytes]:
    chunker = GearChunker(min_bytes, avg_bits, max_bytes)
    for block in blocks:
        if block:
            yield from chunker.feed(block)
    tail = chunker.finish()
    if tail is not None:
        yield tail


def iter_file_chunks(
    handle: BinaryIO, min_bytes: int, avg_bits: int, max_bytes: int
) -> Iterator[bytes]:
    def _blocks() -> Iterator[bytes]:
        while True:
            block = handle.read(1 << 20)
            if not block:
                break
            yield block

    yield from iter_stream_chunks(_blocks(), min_bytes, avg_bits, max_bytes)


# ---------------------------------------------------------------------------
# Manifest / store helpers
# ---------------------------------------------------------------------------


def _default_settings(codec: str | None = None, level: int | None = None) -> dict[str, Any]:
    c = codec or DEFAULT_CODEC
    lv = DEFAULT_LEVELS[c] if level is None else level
    _validate_codec_level(c, lv)
    return {
        "codec": c,
        "level": lv,
        "chunker": {
            "algorithm": "gear64-cdc",
            "min_bytes": DEFAULT_CHUNK_MIN,
            "avg_bits": DEFAULT_CHUNK_AVG_BITS,
            "max_bytes": DEFAULT_CHUNK_MAX,
        },
    }


def _manifest_bytes(manifest: dict[str, Any]) -> bytes:
    return (
        json.dumps(manifest, sort_keys=True, ensure_ascii=False, separators=(",", ":")) + "\n"
    ).encode("utf-8")


def _sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: os.PathLike[str] | str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for block in iter(lambda: fh.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def object_path(store: os.PathLike[str] | str, digest: str, codec: str) -> Path:
    return Path(store) / "objects" / "sha256" / digest[:2] / f"{digest}.{codec}"


def _atomic_write_bytes(
    target: Path, data: bytes, max_bytes: int, replace: bool = True
) -> None:
    if len(data) > max_bytes:
        raise EvidenceStoreError(
            "file-too-large",
            f"{target} would be {len(data)} bytes, over limit {max_bytes}",
        )
    target.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp_name = tempfile.mkstemp(dir=str(target.parent), prefix=f".{target.name}.", suffix=".tmp")
    tmp = Path(tmp_name)
    try:
        with os.fdopen(fd, "wb") as fh:
            fh.write(data)
            fh.flush()
            os.fsync(fh.fileno())
        if not replace and target.exists():
            raise EvidenceStoreError("object-conflict", f"refusing to replace {target}")
        os.replace(tmp, target)
    finally:
        try:
            if tmp.exists():
                tmp.unlink()
        except OSError:
            pass


def validate_manifest_structure(manifest: Any) -> list[str]:
    errors: list[str] = []
    if not isinstance(manifest, dict):
        return ["manifest must be a JSON object"]
    if manifest.get("schema") != SCHEMA:
        errors.append(f"unexpected schema: {manifest.get('schema')!r}")
    settings = manifest.get("settings")
    if not isinstance(settings, dict):
        errors.append("missing settings object")
    else:
        codec = settings.get("codec")
        level = settings.get("level")
        if not isinstance(codec, str) or codec not in DEFAULT_LEVELS:
            errors.append(f"bad settings codec: {codec!r}")
        if not isinstance(level, int) or isinstance(level, bool):
            errors.append("settings level must be an integer")
        elif isinstance(codec, str) and codec in DEFAULT_LEVELS:
            try:
                _validate_codec_level(codec, level)
            except EvidenceStoreError as exc:
                errors.append(str(exc))
        chunker = settings.get("chunker")
        if not isinstance(chunker, dict):
            errors.append("missing settings.chunker")
        else:
            if chunker.get("algorithm") != "gear64-cdc":
                errors.append(f"bad chunker algorithm: {chunker.get('algorithm')!r}")
            for name in ("min_bytes", "avg_bits", "max_bytes"):
                v = chunker.get(name)
                if not isinstance(v, int) or isinstance(v, bool):
                    errors.append(f"chunker.{name} must be an integer")
            if all(isinstance(chunker.get(k), int) and not isinstance(chunker.get(k), bool) for k in ("min_bytes", "avg_bits", "max_bytes")):
                if chunker["min_bytes"] < 1 or chunker["max_bytes"] < chunker["min_bytes"] or not (1 <= chunker["avg_bits"] <= 31):
                    errors.append("invalid chunker bounds")
    entries = manifest.get("entries")
    if not isinstance(entries, list):
        errors.append("entries must be a list")
        return errors
    seen_ids: set[str] = set()
    for i, entry in enumerate(entries):
        prefix = f"entries[{i}]"
        if not isinstance(entry, dict):
            errors.append(f"{prefix} must be an object")
            continue
        eid = entry.get("id")
        if not isinstance(eid, str) or not eid:
            errors.append(f"{prefix}.id must be a non-empty string")
        elif eid in seen_ids:
            errors.append(f"{prefix}.id duplicate: {eid}")
        else:
            seen_ids.add(eid)
        digest = entry.get("sha256")
        if not isinstance(digest, str) or not _HEX64.match(digest):
            errors.append(f"{prefix}.sha256 must be lowercase sha256 hex")
        size = entry.get("size")
        if not isinstance(size, int) or isinstance(size, bool) or size < 0:
            errors.append(f"{prefix}.size must be a non-negative integer")
        if not isinstance(entry.get("media_type"), str) or not entry.get("media_type"):
            errors.append(f"{prefix}.media_type must be a non-empty string")
        for label in ("workload", "kind"):
            v = entry.get(label)
            if v is not None and not isinstance(v, str):
                errors.append(f"{prefix}.{label} must be a string or null")
        chunks = entry.get("chunks")
        sizes = entry.get("chunk_sizes")
        if not isinstance(chunks, list) or not all(isinstance(c, str) and _HEX64.match(c) for c in chunks):
            errors.append(f"{prefix}.chunks must be a list of sha256 hex strings")
            chunks = None
        if not isinstance(sizes, list) or not all(isinstance(s, int) and not isinstance(s, bool) and s > 0 for s in sizes):
            errors.append(f"{prefix}.chunk_sizes must be a list of positive integers")
            sizes = None
        if chunks is not None and sizes is not None:
            if len(chunks) != len(sizes):
                errors.append(f"{prefix}.chunks and chunk_sizes length mismatch")
            elif isinstance(size, int) and not isinstance(size, bool):
                if sum(sizes) != size:
                    errors.append(f"{prefix}.chunk_sizes sum {sum(sizes)} != size {size}")
                if size == 0 and chunks:
                    errors.append(f"{prefix} has chunks for an empty file")
                if size > 0 and not chunks:
                    errors.append(f"{prefix} has no chunks for a non-empty file")
        prov = entry.get("provenance")
        if not isinstance(prov, dict):
            errors.append(f"{prefix}.provenance must be an object")
        else:
            if not isinstance(prov.get("source_path"), str) or not prov.get("source_path"):
                errors.append(f"{prefix}.provenance.source_path must be a non-empty string")
            if prov.get("source_sha256") != digest:
                errors.append(f"{prefix}.provenance.source_sha256 does not match sha256")
            if prov.get("source_size") != size:
                errors.append(f"{prefix}.provenance.source_size does not match size")
            refs = prov.get("references")
            if not isinstance(refs, list) or not all(isinstance(r, str) for r in refs):
                errors.append(f"{prefix}.provenance.references must be a list of strings")
    return errors


def load_manifest(
    store: os.PathLike[str] | str, *, require: bool = True
) -> tuple[dict[str, Any] | None, bytes | None]:
    path = Path(store) / "manifest.json"
    if not path.is_file():
        if require:
            raise EvidenceStoreError("missing-manifest", f"no manifest at {path}")
        return None, None
    raw = path.read_bytes()
    try:
        manifest = json.loads(raw.decode("utf-8"))
    except Exception as exc:
        raise EvidenceStoreError("bad-manifest", f"cannot parse {path}: {exc}", exit_code=1) from exc
    errors = validate_manifest_structure(manifest)
    if errors:
        raise EvidenceStoreError(
            "bad-manifest",
            f"{path} failed validation: " + "; ".join(errors[:5]),
            exit_code=1,
        )
    return manifest, raw


def _resolve_settings(
    existing: dict[str, Any] | None,
    codec: str | None,
    level: int | None,
    chunk_min: int | None,
    chunk_avg_bits: int | None,
    chunk_max: int | None,
) -> dict[str, Any]:
    if existing is None:
        settings = _default_settings(codec, level)
        settings["chunker"]["min_bytes"] = DEFAULT_CHUNK_MIN if chunk_min is None else chunk_min
        settings["chunker"]["avg_bits"] = DEFAULT_CHUNK_AVG_BITS if chunk_avg_bits is None else chunk_avg_bits
        settings["chunker"]["max_bytes"] = DEFAULT_CHUNK_MAX if chunk_max is None else chunk_max
        c = settings["chunker"]
        if c["min_bytes"] < 1 or c["max_bytes"] < c["min_bytes"] or not (1 <= c["avg_bits"] <= 31):
            raise EvidenceStoreError("bad-chunker", "invalid chunker parameters")
        return settings
    old = existing["settings"]
    checks = [
        ("codec", codec, old["codec"]),
        ("level", level, old["level"]),
        ("chunker.min_bytes", chunk_min, old["chunker"]["min_bytes"]),
        ("chunker.avg_bits", chunk_avg_bits, old["chunker"]["avg_bits"]),
        ("chunker.max_bytes", chunk_max, old["chunker"]["max_bytes"]),
    ]
    for name, new, cur in checks:
        if new is not None and new != cur:
            raise EvidenceStoreError(
                "settings-mismatch",
                f"store uses {name}={cur!r}; requested {new!r}",
            )
    return old


def _entry_by_id(manifest: dict[str, Any], entry_id: str) -> dict[str, Any] | None:
    for entry in manifest["entries"]:
        if entry["id"] == entry_id:
            return entry
    return None


def resolve_entry(
    manifest: dict[str, Any],
    *,
    entry_id: str | None = None,
    sha256: str | None = None,
    path: str | None = None,
) -> dict[str, Any]:
    if entry_id is not None:
        entry = _entry_by_id(manifest, entry_id)
        if entry is None:
            raise EvidenceStoreError("not-found", f"no entry with id {entry_id!r}", exit_code=1)
        return entry
    matches: list[dict[str, Any]] = []
    if sha256 is not None:
        if not _HEX64.match(sha256):
            raise EvidenceStoreError("bad-digest", "sha256 must be 64 lowercase hex characters")
        matches = [e for e in manifest["entries"] if e["sha256"] == sha256]
    elif path is not None:
        target = display_path(path)
        matches = [
            e
            for e in manifest["entries"]
            if e["provenance"]["source_path"] == target or e["id"] == os.fspath(path)
        ]
    else:
        raise EvidenceStoreError("bad-query", "one of --id, --sha256 or --path is required")
    if not matches:
        raise EvidenceStoreError("not-found", "no matching entry", exit_code=1)
    if len(matches) > 1:
        raise EvidenceStoreError(
            "ambiguous-entry", "multiple entries match; use --id"
        )
    return matches[0]


# ---------------------------------------------------------------------------
# pack / get / verify / stats
# ---------------------------------------------------------------------------


def pack_paths(
    store: os.PathLike[str] | str,
    paths: Iterable[os.PathLike[str] | str],
    *,
    ids: Iterable[str] | None = None,
    workload: str | None = None,
    kind: str | None = None,
    refs: Iterable[str] = (),
    codec: str | None = None,
    level: int | None = None,
    chunk_min: int | None = None,
    chunk_avg_bits: int | None = None,
    chunk_max: int | None = None,
    max_input_bytes: int = DEFAULT_MAX_INPUT_BYTES,
    max_store_file_bytes: int = MAX_COMMITTED_BLOB_BYTES,
) -> dict[str, Any]:
    store_path = Path(store)
    check_writable_path(store_path)
    check_writable_path(store_path / "manifest.json")
    if store_path.exists() and not store_path.is_dir():
        raise EvidenceStoreError("bad-store", f"store path is not a directory: {store_path}")

    manifest, raw_before = load_manifest(store_path, require=False)
    existing_manifest_sha = _sha256_bytes(raw_before) if raw_before is not None else None
    settings = _resolve_settings(manifest, codec, level, chunk_min, chunk_avg_bits, chunk_max)
    chunker_cfg = settings["chunker"]

    path_list = [os.fspath(p) for p in paths]
    if not path_list:
        raise EvidenceStoreError("bad-input", "pack requires at least one path")
    id_list = list(ids) if ids is not None else None
    if id_list is not None and len(id_list) != len(path_list):
        raise EvidenceStoreError("bad-input", "--id count must match path count")
    if id_list is not None and len(path_list) > 1:
        # Multiple paths with one --id is ambiguous; reject rather than guess.
        raise EvidenceStoreError("bad-input", "--id is only supported with a single path")
    if id_list is not None and any(not isinstance(i, str) or not i for i in id_list):
        raise EvidenceStoreError("bad-input", "entry id must be a non-empty string")

    # Preflight all inputs before reading any bytes.
    preflight: list[dict[str, Any]] = []
    batch_ids: set[str] = set()
    for raw_path in path_list:
        check_readable_path(raw_path)
        p = Path(raw_path)
        try:
            st = os.lstat(p)
        except OSError as exc:
            raise EvidenceStoreError("missing-input", f"cannot stat {raw_path}: {exc}") from exc
        if stat.S_ISLNK(st.st_mode):
            raise EvidenceStoreError("symlink-refused", f"refusing symlink input: {raw_path}")
        if not stat.S_ISREG(st.st_mode):
            raise EvidenceStoreError("not-a-file", f"input is not a regular file: {raw_path}")
        if st.st_size > max_input_bytes:
            raise EvidenceStoreError(
                "oversized-input",
                f"{raw_path} is {st.st_size} bytes, over max_input_bytes {max_input_bytes}",
            )
        entry_id = id_list[0] if id_list is not None else display_path(raw_path)
        if entry_id in batch_ids:
            raise EvidenceStoreError("id-conflict", f"duplicate id in batch: {entry_id}")
        batch_ids.add(entry_id)
        preflight.append({"raw_path": raw_path, "id": entry_id})

    refs_sorted = sorted(set(str(r) for r in refs))
    new_manifest_dict = {
        "schema": SCHEMA,
        "settings": settings,
        "entries": list(manifest["entries"]) if manifest is not None else [],
    }
    object_cache: dict[str, bool] = {}
    created_objects: list[Path] = []
    results: list[dict[str, Any]] = []
    changed = False
    try:
        for item in preflight:
            raw_path = item["raw_path"]
            entry_id = item["id"]
            check_readable_path(raw_path)
            p = Path(raw_path)
            whole = hashlib.sha256()
            total = 0
            chunk_digests: list[str] = []
            chunk_sizes: list[int] = []
            with open(p, "rb") as fh:
                st_before = os.fstat(fh.fileno())
                for chunk in iter_file_chunks(
                    fh,
                    chunker_cfg["min_bytes"],
                    chunker_cfg["avg_bits"],
                    chunker_cfg["max_bytes"],
                ):
                    whole.update(chunk)
                    total += len(chunk)
                    digest = _sha256_bytes(chunk)
                    chunk_digests.append(digest)
                    chunk_sizes.append(len(chunk))
                    obj = object_path(store_path, digest, settings["codec"])
                    if obj.exists():
                        if not object_cache.get(digest):
                            # Fail closed if an existing content address holds bad bytes.
                            try:
                                stored = obj.read_bytes()
                                raw_existing = decompress_bytes(stored, settings["codec"])
                            except EvidenceStoreError:
                                raise
                            except OSError as exc:
                                raise EvidenceStoreError("object-corrupt", f"cannot read {obj}: {exc}", exit_code=1) from exc
                            if _sha256_bytes(raw_existing) != digest or len(raw_existing) != len(chunk):
                                raise EvidenceStoreError(
                                    "object-corrupt",
                                    f"existing object {digest} does not match its content address",
                                    exit_code=1,
                                )
                            object_cache[digest] = True
                    else:
                        compressed = compress_bytes(chunk, settings["codec"], settings["level"])
                        if len(compressed) > max_store_file_bytes:
                            raise EvidenceStoreError(
                                "object-too-large",
                                f"compressed object {digest} is {len(compressed)} bytes, "
                                f"over limit {max_store_file_bytes}",
                            )
                        check_writable_path(obj)
                        _atomic_write_bytes(obj, compressed, max_store_file_bytes, replace=False)
                        created_objects.append(obj)
                        object_cache[digest] = True
                st_after = os.fstat(fh.fileno())
            if (st_before.st_size, st_before.st_mtime_ns) != (st_after.st_size, st_after.st_mtime_ns):
                raise EvidenceStoreError("source-changed", f"input changed while reading: {raw_path}")
            if total != st_after.st_size:
                raise EvidenceStoreError(
                    "source-changed",
                    f"read {total} bytes from {raw_path} but stat size is {st_after.st_size}",
                )
            sha = whole.hexdigest()
            provenance = {
                "source_path": display_path(raw_path),
                "source_sha256": sha,
                "source_size": total,
                "references": refs_sorted,
            }
            entry = {
                "id": entry_id,
                "sha256": sha,
                "size": total,
                "media_type": media_type_for(raw_path),
                "workload": workload,
                "kind": kind,
                "chunks": chunk_digests,
                "chunk_sizes": chunk_sizes,
                "provenance": provenance,
            }
            existing_entry = _entry_by_id(new_manifest_dict, entry_id)
            if existing_entry is not None:
                if existing_entry == entry:
                    results.append({"id": entry_id, "status": "present", "bytes": total, "chunks": len(chunk_digests), "sha256": sha})
                    continue
                raise EvidenceStoreError(
                    "id-conflict",
                    f"entry id {entry_id!r} already exists with different content/metadata",
                )
            new_manifest_dict["entries"].append(entry)
            changed = True
            results.append({"id": entry_id, "status": "packed", "bytes": total, "chunks": len(chunk_digests), "sha256": sha})

        new_manifest_dict["entries"].sort(key=lambda e: e["id"])
        errors = validate_manifest_structure(new_manifest_dict)
        if errors:
            raise EvidenceStoreError("bad-manifest", "constructed manifest invalid: " + "; ".join(errors[:5]))
        manifest_blob = _manifest_bytes(new_manifest_dict)
        if len(manifest_blob) > max_store_file_bytes:
            raise EvidenceStoreError(
                "manifest-too-large",
                f"manifest would be {len(manifest_blob)} bytes, over limit {max_store_file_bytes}",
            )
        if changed or manifest is None:
            check_writable_path(store_path / "manifest.json")
            _atomic_write_bytes(store_path / "manifest.json", manifest_blob, max_store_file_bytes)
        else:
            # No semantic change; keep the existing manifest bytes untouched.
            manifest_blob = raw_before or _manifest_bytes(new_manifest_dict)
        return {
            "status": "ok",
            "store": str(store_path),
            "entries_changed": changed,
            "results": results,
            "manifest_sha256": _sha256_bytes(manifest_blob),
            "manifest_bytes": len(manifest_blob),
            "entries": len(new_manifest_dict["entries"]),
            "manifest_changed": changed or manifest is None,
            "previous_manifest_sha256": existing_manifest_sha,
        }
    except BaseException:
        # Roll back only objects created by this failed pack call.  Never delete
        # pre-existing content-addressed objects.
        for obj in created_objects:
            try:
                if obj.exists():
                    obj.unlink()
                parent = obj.parent
                if parent.is_dir() and not any(parent.iterdir()):
                    parent.rmdir()
            except OSError:
                pass
        raise


def _iter_verified_chunks(
    store: Path, manifest: dict[str, Any], entry: dict[str, Any]
) -> Iterator[bytes]:
    codec = manifest["settings"]["codec"]
    expected_sizes = entry["chunk_sizes"]
    for i, digest in enumerate(entry["chunks"]):
        obj = object_path(store, digest, codec)
        if not obj.is_file():
            raise EvidenceStoreError(
                "missing-object",
                f"entry {entry['id']}: missing object {digest}",
                exit_code=1,
            )
        try:
            stored = obj.read_bytes()
        except OSError as exc:
            raise EvidenceStoreError(
                "missing-object", f"cannot read {obj}: {exc}", exit_code=1
            ) from exc
        raw = decompress_bytes(stored, codec)
        if _sha256_bytes(raw) != digest:
            raise EvidenceStoreError(
                "object-corrupt",
                f"entry {entry['id']}: object {digest} failed content digest",
                exit_code=1,
            )
        if len(raw) != expected_sizes[i]:
            raise EvidenceStoreError(
                "object-corrupt",
                f"entry {entry['id']}: object {digest} has {len(raw)} bytes, expected {expected_sizes[i]}",
                exit_code=1,
            )
        yield raw


def get_entry(
    store: os.PathLike[str] | str,
    out_path: os.PathLike[str] | str,
    *,
    entry_id: str | None = None,
    sha256: str | None = None,
    path: str | None = None,
    force: bool = False,
    allow_large_output: bool = False,
    max_output_bytes: int = MAX_COMMITTED_BLOB_BYTES,
) -> dict[str, Any]:
    store_path = Path(store)
    manifest, raw_manifest = load_manifest(store_path)
    assert manifest is not None and raw_manifest is not None
    entry = resolve_entry(manifest, entry_id=entry_id, sha256=sha256, path=path)
    out_str = os.fspath(out_path)
    if out_str == "-":
        h = hashlib.sha256()
        size = 0
        for chunk in _iter_verified_chunks(store_path, manifest, entry):
            sys.stdout.buffer.write(chunk)
            h.update(chunk)
            size += len(chunk)
        sys.stdout.buffer.flush()
        if size != entry["size"] or h.hexdigest() != entry["sha256"]:
            raise EvidenceStoreError(
                "integrity-failure",
                f"entry {entry['id']}: restored bytes do not match manifest",
                exit_code=1,
            )
        return {"id": entry["id"], "bytes": size, "sha256": h.hexdigest(), "out": "-"}

    out_path_obj = Path(out_path)
    check_writable_path(out_path_obj)
    if entry["size"] > max_output_bytes and not allow_large_output:
        raise EvidenceStoreError(
            "oversized-output",
            f"entry {entry['id']} is {entry['size']} bytes, over max_output_bytes "
            f"{max_output_bytes} (use --allow-large-output for out-of-band restore)",
        )
    if out_path_obj.exists():
        if out_path_obj.is_dir():
            raise EvidenceStoreError("bad-output", f"output is a directory: {out_path_obj}")
        if not force:
            raise EvidenceStoreError(
                "output-exists", f"refusing to overwrite {out_path_obj} without --force"
            )
    out_path_obj.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp_name = tempfile.mkstemp(
        dir=str(out_path_obj.parent), prefix=f".{out_path_obj.name}.", suffix=".tmp"
    )
    tmp = Path(tmp_name)
    h = hashlib.sha256()
    size = 0
    try:
        with os.fdopen(fd, "wb") as fh:
            for chunk in _iter_verified_chunks(store_path, manifest, entry):
                fh.write(chunk)
                h.update(chunk)
                size += len(chunk)
            fh.flush()
            os.fsync(fh.fileno())
        if size != entry["size"] or h.hexdigest() != entry["sha256"]:
            raise EvidenceStoreError(
                "integrity-failure",
                f"entry {entry['id']}: restored bytes do not match manifest",
                exit_code=1,
            )
        if size > max_output_bytes and not allow_large_output:
            raise EvidenceStoreError(
                "oversized-output",
                f"restored size {size} over max_output_bytes {max_output_bytes}",
            )
        os.replace(tmp, out_path_obj)
        return {
            "id": entry["id"],
            "bytes": size,
            "sha256": h.hexdigest(),
            "out": str(out_path_obj),
        }
    finally:
        try:
            if tmp.exists():
                tmp.unlink()
        except OSError:
            pass


def verify_store(
    store: os.PathLike[str] | str,
    *,
    ids: Iterable[str] | None = None,
    strict_orphans: bool = False,
    max_store_file_bytes: int = MAX_COMMITTED_BLOB_BYTES,
) -> dict[str, Any]:
    store_path = Path(store)
    manifest, raw_manifest = load_manifest(store_path)
    assert manifest is not None and raw_manifest is not None
    errors: list[dict[str, str]] = []
    manifest_sha = _sha256_bytes(raw_manifest)
    if len(raw_manifest) > max_store_file_bytes:
        errors.append({"code": "manifest-too-large", "message": f"manifest is {len(raw_manifest)} bytes"})
    settings = manifest["settings"]
    codec = settings["codec"]
    entries = manifest["entries"]
    selected: list[dict[str, Any]] = []
    if ids is not None:
        id_set = set(ids)
        for eid in sorted(id_set):
            e = _entry_by_id(manifest, eid)
            if e is None:
                errors.append({"code": "not-found", "message": f"no entry with id {eid!r}"})
            else:
                selected.append(e)
    else:
        selected = list(entries)

    report_entries: list[dict[str, Any]] = []
    referenced: set[str] = set()
    object_hashes: dict[str, str] = {}
    total_bytes = 0
    for entry in selected:
        entry_ok = True
        h = hashlib.sha256()
        size = 0
        try:
            for i, digest in enumerate(entry["chunks"]):
                referenced.add(digest)
                obj = object_path(store_path, digest, codec)
                if not obj.is_file():
                    raise EvidenceStoreError("missing-object", f"entry {entry['id']}: missing object {digest}", exit_code=1)
                stored_size = obj.stat().st_size
                if stored_size > max_store_file_bytes:
                    raise EvidenceStoreError(
                        "object-too-large",
                        f"entry {entry['id']}: object {digest} is {stored_size} bytes over limit",
                        exit_code=1,
                    )
                try:
                    stored_bytes = obj.read_bytes()
                except OSError as exc:
                    raise EvidenceStoreError(
                        "missing-object", f"entry {entry['id']}: cannot read {obj}: {exc}", exit_code=1
                    ) from exc
                if digest not in object_hashes:
                    raw = decompress_bytes(stored_bytes, codec)
                    computed = _sha256_bytes(raw)
                    if computed != digest:
                        raise EvidenceStoreError(
                            "object-corrupt",
                            f"object {digest} decompressed digest {computed}",
                            exit_code=1,
                        )
                    object_hashes[digest] = computed
                    if len(raw) != entry["chunk_sizes"][i]:
                        raise EvidenceStoreError(
                            "object-corrupt",
                            f"entry {entry['id']}: object {digest} raw size {len(raw)} != declared {entry['chunk_sizes'][i]}",
                            exit_code=1,
                        )
                else:
                    raw = decompress_bytes(stored_bytes, codec)
                    if len(raw) != entry["chunk_sizes"][i]:
                        raise EvidenceStoreError(
                            "object-corrupt",
                            f"entry {entry['id']}: object {digest} raw size {len(raw)} != declared {entry['chunk_sizes'][i]}",
                            exit_code=1,
                        )
                h.update(raw)
                size += len(raw)
            if size != entry["size"] or h.hexdigest() != entry["sha256"]:
                raise EvidenceStoreError(
                    "entry-integrity",
                    f"entry {entry['id']}: rebuilt size/digest do not match manifest",
                    exit_code=1,
                )
            total_bytes += size
        except EvidenceStoreError as exc:
            entry_ok = False
            errors.append({"code": exc.code, "message": exc.message})
        report_entries.append(
            {
                "id": entry["id"],
                "ok": entry_ok,
                "bytes": entry["size"],
                "chunks": len(entry["chunks"]),
                "sha256": entry["sha256"],
            }
        )

    all_referenced: set[str] = {c for e in entries for c in e["chunks"]}
    object_files: list[Path] = []
    obj_root = store_path / "objects" / "sha256"
    if obj_root.is_dir():
        for dirpath, _dirnames, filenames in os.walk(obj_root):
            for name in filenames:
                object_files.append(Path(dirpath) / name)
    orphan_bytes = 0
    orphans: list[str] = []
    for obj in sorted(object_files):
        digest = obj.name.split(".", 1)[0]
        if digest not in all_referenced:
            orphans.append(digest)
            try:
                orphan_bytes += obj.stat().st_size
            except OSError:
                pass
    if strict_orphans and orphans:
        errors.append({"code": "orphan-objects", "message": f"{len(orphans)} unreferenced object(s)"})
    return {
        "ok": not errors,
        "store": str(store_path),
        "manifest_sha256": manifest_sha,
        "manifest_bytes": len(raw_manifest),
        "entries_checked": len(report_entries),
        "entries": report_entries,
        "objects_checked": len(object_hashes),
        "bytes_checked": total_bytes,
        "orphans": len(orphans),
        "orphan_bytes": orphan_bytes,
        "errors": errors,
    }


def stats_store(
    store: os.PathLike[str] | str,
    *,
    include_entries: bool = False,
    max_store_file_bytes: int = MAX_COMMITTED_BLOB_BYTES,
) -> dict[str, Any]:
    store_path = Path(store)
    manifest, raw_manifest = load_manifest(store_path)
    assert manifest is not None and raw_manifest is not None
    codec = manifest["settings"]["codec"]
    manifest_bytes = len(raw_manifest)
    manifest_sha = _sha256_bytes(raw_manifest)

    chunk_raw: dict[str, int] = {}
    chunk_refs: dict[str, int] = {}
    input_bytes = 0
    total_chunk_refs = 0
    entry_stats: list[dict[str, Any]] = []
    for entry in manifest["entries"]:
        input_bytes += entry["size"]
        total_chunk_refs += len(entry["chunks"])
        for digest, raw_size in zip(entry["chunks"], entry["chunk_sizes"]):
            prev = chunk_raw.get(digest)
            if prev is None:
                chunk_raw[digest] = raw_size
            elif prev != raw_size:
                raise EvidenceStoreError(
                    "bad-manifest",
                    f"chunk {digest} declared {raw_size} bytes and {prev} bytes by different entries",
                    exit_code=1,
                )
            chunk_refs[digest] = chunk_refs.get(digest, 0) + 1
        if include_entries:
            entry_stats.append(
                {
                    "id": entry["id"],
                    "bytes": entry["size"],
                    "chunks": len(entry["chunks"]),
                    "sha256": entry["sha256"],
                }
            )

    stored_object_bytes = 0
    max_file_seen = manifest_bytes
    missing: list[str] = []
    for digest, raw_size in chunk_raw.items():
        obj = object_path(store_path, digest, codec)
        if not obj.is_file():
            missing.append(digest)
            continue
        try:
            sizes = obj.stat().st_size
        except OSError:
            missing.append(digest)
            continue
        stored_object_bytes += sizes
        max_file_seen = max(max_file_seen, sizes)
    if missing:
        raise EvidenceStoreError(
            "missing-object",
            f"{len(missing)} referenced object(s) missing, first {missing[0]}",
            exit_code=1,
        )
    all_referenced = set(chunk_raw)
    orphan_files = 0
    orphan_bytes = 0
    obj_root = store_path / "objects" / "sha256"
    if obj_root.is_dir():
        for dirpath, _dirnames, filenames in os.walk(obj_root):
            for name in filenames:
                digest = name.split(".", 1)[0]
                if digest not in all_referenced:
                    orphan_files += 1
                    try:
                        orphan_bytes += (Path(dirpath) / name).stat().st_size
                    except OSError:
                        pass
    index_path = store_path / "index.sqlite3"
    index_bytes = index_path.stat().st_size if index_path.is_file() else 0
    if index_path.is_file():
        max_file_seen = max(max_file_seen, index_bytes)
    unique_raw_bytes = sum(chunk_raw.values())
    dedup_saved_raw = input_bytes - unique_raw_bytes
    total_stored = stored_object_bytes + manifest_bytes + index_bytes
    shared_chunks = [d for d, n in chunk_refs.items() if n > 1]
    shared_saved_raw = sum(chunk_raw[d] * (chunk_refs[d] - 1) for d in shared_chunks)
    top_shared = sorted(
        (
            {
                "digest": d,
                "raw_bytes": chunk_raw[d],
                "refs": chunk_refs[d],
                "saved_raw_bytes": chunk_raw[d] * (chunk_refs[d] - 1),
            }
            for d in shared_chunks
        ),
        key=lambda x: (-x["saved_raw_bytes"], x["digest"]),
    )[:5]
    return {
        "schema": STATS_SCHEMA,
        "store": str(store_path),
        "manifest_sha256": manifest_sha,
        "manifest_bytes": manifest_bytes,
        "entries": len(manifest["entries"]),
        "input_bytes": input_bytes,
        "chunk_refs_total": total_chunk_refs,
        "unique_chunks": len(chunk_raw),
        "unique_raw_chunk_bytes": unique_raw_bytes,
        "dedup_saved_raw_bytes": dedup_saved_raw,
        "chunk_dedup_fraction": (dedup_saved_raw / input_bytes) if input_bytes else 0.0,
        "stored_object_bytes": stored_object_bytes,
        "stored_total_bytes": total_stored,
        "index_bytes": index_bytes,
        "compression_ratio": (input_bytes / stored_object_bytes) if stored_object_bytes else None,
        "overall_ratio": (input_bytes / total_stored) if total_stored else None,
        "shared_chunks": len(shared_chunks),
        "shared_saved_raw_bytes": shared_saved_raw,
        "top_shared_chunks": top_shared,
        "orphan_objects": orphan_files,
        "orphan_bytes": orphan_bytes,
        "max_store_file_bytes": max_store_file_bytes,
        "largest_stored_file_bytes": max_file_seen,
        "within_commit_limit": max_file_seen <= max_store_file_bytes,
        "entries_detail": entry_stats if include_entries else None,
    }


# ---------------------------------------------------------------------------
# SQLite index / lookup
# ---------------------------------------------------------------------------


def build_index(
    store: os.PathLike[str] | str,
    *,
    index_path: os.PathLike[str] | str | None = None,
    max_store_file_bytes: int = MAX_COMMITTED_BLOB_BYTES,
) -> dict[str, Any]:
    store_path = Path(store)
    manifest, raw_manifest = load_manifest(store_path)
    assert manifest is not None and raw_manifest is not None
    manifest_sha = _sha256_bytes(raw_manifest)
    idx = Path(index_path) if index_path is not None else store_path / "index.sqlite3"
    check_writable_path(idx)
    idx.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp_name = tempfile.mkstemp(dir=str(idx.parent), prefix=f".{idx.name}.", suffix=".tmp")
    os.close(fd)
    tmp = Path(tmp_name)
    try:
        con = sqlite3.connect(str(tmp))
        try:
            con.executescript(
                """
                PRAGMA journal_mode=OFF;
                PRAGMA synchronous=OFF;
                CREATE TABLE metadata(key TEXT PRIMARY KEY, value TEXT NOT NULL);
                CREATE TABLE entries(
                    id TEXT PRIMARY KEY,
                    sha256 TEXT NOT NULL,
                    size INTEGER NOT NULL,
                    media_type TEXT NOT NULL,
                    workload TEXT,
                    kind TEXT,
                    source_path TEXT NOT NULL
                );
                CREATE TABLE entry_refs(
                    entry_id TEXT NOT NULL,
                    ref TEXT NOT NULL,
                    PRIMARY KEY(entry_id, ref)
                );
                CREATE TABLE chunks(
                    entry_id TEXT NOT NULL,
                    seq INTEGER NOT NULL,
                    digest TEXT NOT NULL,
                    raw_bytes INTEGER NOT NULL,
                    PRIMARY KEY(entry_id, seq)
                );
                CREATE INDEX entries_sha256 ON entries(sha256);
                CREATE INDEX entries_workload ON entries(workload);
                CREATE INDEX entries_source_path ON entries(source_path);
                CREATE INDEX entry_refs_ref ON entry_refs(ref);
                CREATE INDEX chunks_digest ON chunks(digest);
                """
            )
            con.executemany(
                "INSERT INTO metadata(key, value) VALUES (?, ?)",
                [
                    ("schema", SCHEMA),
                    ("manifest_sha256", manifest_sha),
                    ("manifest_bytes", str(len(raw_manifest))),
                    ("entry_count", str(len(manifest["entries"]))),
                ],
            )
            for e in manifest["entries"]:
                con.execute(
                    "INSERT INTO entries(id, sha256, size, media_type, workload, kind, source_path) "
                    "VALUES (?, ?, ?, ?, ?, ?, ?)",
                    (
                        e["id"],
                        e["sha256"],
                        e["size"],
                        e["media_type"],
                        e.get("workload"),
                        e.get("kind"),
                        e["provenance"]["source_path"],
                    ),
                )
                for ref in e["provenance"]["references"]:
                    con.execute(
                        "INSERT OR IGNORE INTO entry_refs(entry_id, ref) VALUES (?, ?)",
                        (e["id"], ref),
                    )
                for seq, (digest, raw_bytes) in enumerate(zip(e["chunks"], e["chunk_sizes"])):
                    con.execute(
                        "INSERT INTO chunks(entry_id, seq, digest, raw_bytes) VALUES (?, ?, ?, ?)",
                        (e["id"], seq, digest, raw_bytes),
                    )
            con.commit()
        finally:
            con.close()
        size = tmp.stat().st_size
        if size > max_store_file_bytes:
            raise EvidenceStoreError(
                "index-too-large",
                f"index would be {size} bytes, over limit {max_store_file_bytes}",
            )
        os.replace(tmp, idx)
        return {
            "status": "ok",
            "index": str(idx),
            "index_bytes": size,
            "entries": len(manifest["entries"]),
            "manifest_sha256": manifest_sha,
            "within_commit_limit": size <= max_store_file_bytes,
        }
    finally:
        try:
            if tmp.exists():
                tmp.unlink()
        except OSError:
            pass


def lookup_index(
    store: os.PathLike[str] | str,
    *,
    entry_id: str | None = None,
    sha256: str | None = None,
    path: str | None = None,
    workload: str | None = None,
    ref: str | None = None,
    chunk_digest: str | None = None,
    digest: str | None = None,
    index_path: os.PathLike[str] | str | None = None,
) -> dict[str, Any]:
    store_path = Path(store)
    manifest_path = store_path / "manifest.json"
    if not manifest_path.is_file():
        raise EvidenceStoreError("missing-manifest", f"no manifest at {manifest_path}")
    manifest_sha = sha256_file(manifest_path)
    idx = Path(index_path) if index_path is not None else store_path / "index.sqlite3"
    if not idx.is_file():
        raise EvidenceStoreError("missing-index", f"no index at {idx}; run 'index' first")
    queries = [entry_id, sha256, path, workload, ref, chunk_digest, digest]
    if sum(q is not None for q in queries) != 1:
        raise EvidenceStoreError(
            "bad-query",
            "lookup requires exactly one of --id, --sha256, --path, --workload, --ref, --chunk-digest, --digest",
        )
    for label, value in (("sha256", sha256), ("chunk-digest", chunk_digest), ("digest", digest)):
        if value is not None and not _HEX64.match(value):
            raise EvidenceStoreError("bad-digest", f"{label} must be 64 lowercase hex characters")
    try:
        con = sqlite3.connect(f"file:{idx.resolve()}?mode=ro", uri=True)
    except sqlite3.Error as exc:
        raise EvidenceStoreError("bad-index", f"cannot open index {idx}: {exc}", exit_code=1) from exc
    try:
        try:
            meta = dict(con.execute("SELECT key, value FROM metadata").fetchall())
        except sqlite3.Error as exc:
            raise EvidenceStoreError("bad-index", f"cannot read index metadata: {exc}", exit_code=1) from exc
        if meta.get("manifest_sha256") != manifest_sha:
            raise EvidenceStoreError(
                "stale-index",
                f"index was built from manifest {meta.get('manifest_sha256')} but current is {manifest_sha}",
                exit_code=1,
            )
        base_sql = (
            "SELECT id, sha256, size, media_type, workload, kind, source_path FROM entries"
        )
        rows: list[tuple[Any, ...]] = []
        try:
            if entry_id is not None:
                rows = con.execute(base_sql + " WHERE id = ?", (entry_id,)).fetchall()
            elif sha256 is not None:
                rows = con.execute(base_sql + " WHERE sha256 = ? ORDER BY id", (sha256,)).fetchall()
            elif path is not None:
                wanted = display_path(path)
                rows = con.execute(
                    base_sql + " WHERE source_path = ? OR id = ? ORDER BY id", (wanted, os.fspath(path))
                ).fetchall()
            elif workload is not None:
                rows = con.execute(
                    base_sql + " WHERE workload = ? ORDER BY id", (workload,)
                ).fetchall()
            elif ref is not None:
                rows = con.execute(
                    base_sql
                    + " WHERE id IN (SELECT entry_id FROM entry_refs WHERE ref = ?) ORDER BY id",
                    (ref,),
                ).fetchall()
            elif chunk_digest is not None:
                rows = con.execute(
                    base_sql
                    + " WHERE id IN (SELECT entry_id FROM chunks WHERE digest = ?) ORDER BY id",
                    (chunk_digest,),
                ).fetchall()
            else:
                assert digest is not None
                rows = con.execute(
                    base_sql
                    + " WHERE sha256 = ? OR id IN (SELECT entry_id FROM chunks WHERE digest = ?) ORDER BY id",
                    (digest, digest),
                ).fetchall()
            results = []
            for row in rows:
                eid, dg, size, media, wl, kd, sp = row
                refs = [
                    r[0]
                    for r in con.execute(
                        "SELECT ref FROM entry_refs WHERE entry_id = ? ORDER BY ref", (eid,)
                    ).fetchall()
                ]
                chunk_count = con.execute(
                    "SELECT COUNT(*) FROM chunks WHERE entry_id = ?", (eid,)
                ).fetchone()[0]
                item: dict[str, Any] = {
                    "id": eid,
                    "sha256": dg,
                    "size": size,
                    "media_type": media,
                    "workload": wl,
                    "kind": kd,
                    "source_path": sp,
                    "references": refs,
                    "chunks": chunk_count,
                }
                if chunk_digest is not None:
                    item["matched_chunk_digest"] = chunk_digest
                results.append(item)
        except sqlite3.Error as exc:
            raise EvidenceStoreError("bad-index", f"index query failed: {exc}", exit_code=1) from exc
        query = {
            k: v
            for k, v in (
                ("id", entry_id),
                ("sha256", sha256),
                ("path", path),
                ("workload", workload),
                ("ref", ref),
                ("chunk_digest", chunk_digest),
                ("digest", digest),
            )
            if v is not None
        }
        return {
            "store": str(store_path),
            "manifest_sha256": manifest_sha,
            "index_bytes": idx.stat().st_size,
            "query": query,
            "results": results,
        }
    finally:
        con.close()


# ---------------------------------------------------------------------------
# Streaming JSON / JSONL summary analysis
# ---------------------------------------------------------------------------

_TOKEN_RE = re.compile(
    rb"\s*(?:"
    rb'(?P<punct>[\{\}\[\]:,])'
    rb'|(?P<string>"(?:[^"\\]|\\.)*")'
    rb"|(?P<number>-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?)"
    rb"|(?P<literal>true|false|null|-?Infinity|NaN)"
    rb")"
)
_VALID_TOKEN_START = set(b'"{[-0123456789tfnIN')
_PEAK_KEY_RE = re.compile(r"(peak|max|rss|hwm|memory|pss|vm)", re.IGNORECASE)


class SummaryAccumulator:
    """Bounded streaming summary state for JSON and JSONL event logs."""

    def __init__(
        self,
        *,
        max_numeric_fields: int = 4096,
        max_schema_defs: int = 128,
        max_distinct_keys: int = 100000,
        max_schemas_per_path: int = 256,
    ):
        self.max_numeric_fields = max_numeric_fields
        self.max_schema_defs = max_schema_defs
        self.max_distinct_keys = max_distinct_keys
        self.max_schemas_per_path = max_schemas_per_path
        self.counts: dict[str, int] = {
            "objects": 0,
            "arrays": 0,
            "strings": 0,
            "numbers": 0,
            "booleans": 0,
            "nulls": 0,
            "non_finite_numbers": 0,
            "max_depth": 0,
        }
        self.top_level_keys: list[str] = []
        self._root_keys_set = False
        self.array_stats: dict[str, dict[str, int]] = {}
        self.schemas: dict[str, dict[str, int]] = {}
        self.schema_defs: dict[str, list[str]] = {}
        self.numeric_fields: dict[str, list[Any]] = {}
        self.keys_seen: set[str] = set()
        self.keys_truncated = False
        self.numeric_truncated = False
        self.schema_truncated = False
        self.records = 0

    def note_key(self, key: str) -> None:
        if key not in self.keys_seen:
            if len(self.keys_seen) < self.max_distinct_keys:
                self.keys_seen.add(key)
            else:
                self.keys_truncated = True

    def note_depth(self, depth: int) -> None:
        if depth > self.counts["max_depth"]:
            self.counts["max_depth"] = depth

    def object_complete(self, path: str, keys: list[str]) -> None:
        self.counts["objects"] += 1
        if path == "" and not self._root_keys_set:
            self.top_level_keys = list(keys)
            self._root_keys_set = True
        canonical = "\x00".join(sorted(keys))
        sig = hashlib.sha256(canonical.encode("utf-8")).hexdigest()
        per_path = self.schemas.setdefault(path, {})
        if sig in per_path:
            per_path[sig] += 1
        elif len(per_path) < self.max_schemas_per_path:
            per_path[sig] = 1
        else:
            self.schema_truncated = True
        if sig not in self.schema_defs:
            if len(self.schema_defs) < self.max_schema_defs:
                self.schema_defs[sig] = sorted(keys)
            else:
                self.schema_truncated = True

    def array_complete(self, path: str, length: int) -> None:
        self.counts["arrays"] += 1
        stat = self.array_stats.setdefault(path, {"arrays": 0, "total_elements": 0, "max_length": 0})
        stat["arrays"] += 1
        stat["total_elements"] += length
        if length > stat["max_length"]:
            stat["max_length"] = length

    def number(self, path: str, value: int | float) -> None:
        self.counts["numbers"] += 1
        finite = not (isinstance(value, float) and not math.isfinite(value))
        if not finite:
            self.counts["non_finite_numbers"] += 1
        fields = self.numeric_fields
        stat = fields.get(path)
        if stat is None:
            if len(fields) >= self.max_numeric_fields:
                self.numeric_truncated = True
                return
            stat = [0, None, None, None, 0]
            fields[path] = stat
        stat[0] += 1
        if finite:
            if stat[1] is None or value < stat[1]:
                stat[1] = value
            if stat[2] is None or value > stat[2]:
                stat[2] = value
            stat[3] = value
        else:
            stat[4] += 1

    def string(self) -> None:
        self.counts["strings"] += 1

    def literal(self, token: bytes) -> None:
        if token == b"null":
            self.counts["nulls"] += 1
        elif token in (b"true", b"false"):
            self.counts["booleans"] += 1

    def to_dict(self, fmt: str) -> dict[str, Any]:
        numeric = {
            path: {
                "count": stat[0],
                "min": stat[1],
                "max": stat[2],
                "last": stat[3],
                "non_finite": stat[4],
            }
            for path, stat in sorted(self.numeric_fields.items())
        }
        peaks = []
        for path, stat in numeric.items():
            leaf = path.rsplit(".", 1)[-1].split("[]")[-1]
            if _PEAK_KEY_RE.search(leaf) and stat["max"] is not None:
                peaks.append(
                    {
                        "path": path,
                        "max": stat["max"],
                        "min": stat["min"],
                        "count": stat["count"],
                    }
                )
        peaks.sort(key=lambda x: (-(x["max"] if isinstance(x["max"], (int, float)) else 0), x["path"]))
        return {
            "schema": SUMMARY_SCHEMA,
            "format": fmt,
            "records": self.records,
            "top_level_keys": self.top_level_keys,
            "counts": dict(self.counts),
            "array_stats": dict(sorted(self.array_stats.items())),
            "schemas": {path: dict(sorted(v.items())) for path, v in sorted(self.schemas.items())},
            "schema_defs": {sig: keys for sig, keys in sorted(self.schema_defs.items())},
            "numeric_fields": numeric,
            "peak_metrics": peaks[:32],
            "distinct_keys": len(self.keys_seen),
            "truncated": {
                "keys": self.keys_truncated,
                "numeric_fields": self.numeric_truncated,
                "schemas": self.schema_truncated,
            },
        }


def _iter_json_tokens(
    blocks: Iterable[bytes], *, max_token_bytes: int = 16 * 1024 * 1024
) -> Iterator[tuple[str, bytes]]:
    buf = b""
    pos = 0
    eof = False
    iterator = iter(blocks)
    while True:
        while True:
            match = _TOKEN_RE.match(buf, pos)
            if not match:
                rem = buf[pos:]
                stripped = rem.lstrip(b" \t\r\n")
                if stripped and not eof:
                    if stripped[0] not in _VALID_TOKEN_START:
                        raise EvidenceStoreError(
                            "json-stream-error",
                            f"unexpected byte at offset: {stripped[:16]!r}",
                            exit_code=1,
                        )
                break
            kind = match.lastgroup
            assert kind is not None
            end = match.end()
            if not eof and kind in ("number", "literal"):
                # A number/literal at the end of the available buffer may be
                # extended by the next block (e.g. "-2" then ".5"); a number
                # followed by '.'/'e'/'E' is an incomplete exponent/fraction.
                if end == len(buf) or (
                    kind == "number" and buf[end : end + 1] in (b".", b"e", b"E")
                ):
                    break
            yield kind, match.group(kind)
            pos = end
        if eof:
            rem = buf[pos:]
            if rem.strip(b" \t\r\n"):
                raise EvidenceStoreError(
                    "json-stream-error",
                    f"invalid/incomplete trailing JSON token: {rem[:32]!r}",
                    exit_code=1,
                )
            return
        if pos:
            buf = buf[pos:]
            pos = 0
        if len(buf) > max_token_bytes:
            raise EvidenceStoreError(
                "token-too-large",
                f"unfinished JSON token exceeds {max_token_bytes} bytes",
                exit_code=1,
            )
        try:
            chunk = next(iterator)
        except StopIteration:
            eof = True
            continue
        if chunk:
            buf = buf + chunk


class JsonStreamSummaryParser:
    """Iterative streaming JSON parser feeding a SummaryAccumulator."""

    def __init__(
        self,
        acc: SummaryAccumulator,
        *,
        max_token_bytes: int = 16 * 1024 * 1024,
    ):
        self.acc = acc
        self.max_token_bytes = max_token_bytes
        self.stack: list[dict[str, Any]] = []
        self.root_done = False
        self.key_cache: dict[bytes, str] = {}

    def _decode_key(self, token: bytes) -> str:
        value = self.key_cache.get(token)
        if value is None:
            try:
                value = json.loads(token.decode("utf-8"))
            except Exception as exc:
                raise EvidenceStoreError(
                    "json-stream-error", f"bad JSON key {token[:80]!r}: {exc}", exit_code=1
                ) from exc
            if not isinstance(value, str):
                raise EvidenceStoreError("json-stream-error", "object key is not a string", exit_code=1)
            if len(self.key_cache) < 100000:
                self.key_cache[token] = value
        return value

    @staticmethod
    def _child_path(frame: dict[str, Any], key: str) -> str:
        p = frame["path"]
        return key if p == "" else f"{p}.{key}"

    @staticmethod
    def _elem_path(frame: dict[str, Any]) -> str:
        p = frame["path"]
        return f"{p}[]" if p else "[]"

    def _value_path(self) -> str:
        if not self.stack:
            return ""
        parent = self.stack[-1]
        if parent["kind"] == "object":
            return self._child_path(parent, parent["pending_key"])
        return self._elem_path(parent)

    def _complete_value(self) -> None:
        if not self.stack:
            self.root_done = True
            return
        top = self.stack[-1]
        if top["kind"] == "array":
            top["count"] += 1
        top["state"] = "comma_or_end"

    def _push_container(self, token: bytes, path: str) -> None:
        kind = "object" if token == b"{" else "array"
        frame = {
            "kind": kind,
            "path": path,
            "state": "key_or_end" if kind == "object" else "value_or_end",
            "keys": [],
            "pending_key": None,
            "count": 0,
        }
        self.stack.append(frame)
        self.acc.note_depth(len(self.stack))

    def _close_object(self) -> None:
        frame = self.stack.pop()
        self.acc.object_complete(frame["path"], frame["keys"])
        self._complete_value()

    def _close_array(self) -> None:
        frame = self.stack.pop()
        self.acc.array_complete(frame["path"], frame["count"])
        self._complete_value()

    def _scalar(self, kind: str, token: bytes, path: str) -> None:
        if kind == "string":
            self.acc.string()
        elif kind == "number":
            text = token.decode("ascii")
            try:
                value: int | float = (
                    float(text) if any(c in text for c in ".eE") else int(text)
                )
            except ValueError as exc:
                raise EvidenceStoreError(
                    "json-stream-error", f"bad number {text!r}", exit_code=1
                ) from exc
            self.acc.number(path, value)
        elif kind == "literal":
            if token in (b"true", b"false", b"null"):
                self.acc.literal(token)
            else:
                # Python's json emits Infinity/-Infinity/NaN by default; treat
                # them as numbers with finite min/max excluded and counted.
                try:
                    value = json.loads(token.decode("ascii"))
                except Exception as exc:
                    raise EvidenceStoreError(
                        "json-stream-error", f"bad literal {token!r}", exit_code=1
                    ) from exc
                self.acc.number(path, value)
        else:  # pragma: no cover - token regex only yields known kinds
            raise EvidenceStoreError("json-stream-error", f"unknown token kind {kind}")
        self._complete_value()

    def _feed_value_token(self, kind: str, token: bytes) -> None:
        if self.root_done:
            raise EvidenceStoreError("json-stream-error", "trailing value after root document", exit_code=1)
        path = self._value_path()
        if kind == "punct":
            if token in (b"{", b"["):
                self._push_container(token, path)
            else:
                raise EvidenceStoreError(
                    "json-stream-error", f"expected value, got {token!r}", exit_code=1
                )
        else:
            self._scalar(kind, token, path)

    def feed_token(self, kind: str, token: bytes) -> None:
        if not self.stack:
            if self.root_done:
                raise EvidenceStoreError("json-stream-error", "trailing JSON content", exit_code=1)
            if kind == "punct" and token not in (b"{", b"["):
                raise EvidenceStoreError(
                    "json-stream-error", f"unexpected root token {token!r}", exit_code=1
                )
            self._feed_value_token(kind, token)
            return
        top = self.stack[-1]
        state = top["state"]
        if top["kind"] == "object":
            if state in ("key_or_end", "key"):
                if kind == "punct" and token == b"}" and state == "key_or_end":
                    self._close_object()
                    return
                if kind != "string":
                    raise EvidenceStoreError(
                        "json-stream-error", f"expected object key, got {token!r}", exit_code=1
                    )
                key = self._decode_key(token)
                top["keys"].append(key)
                self.acc.note_key(key)
                top["pending_key"] = key
                top["state"] = "colon"
            elif state == "colon":
                if kind == "punct" and token == b":":
                    top["state"] = "value"
                else:
                    raise EvidenceStoreError(
                        "json-stream-error", f"expected ':', got {token!r}", exit_code=1
                    )
            elif state == "value":
                if kind == "punct" and token not in (b"{", b"["):
                    raise EvidenceStoreError(
                        "json-stream-error", f"expected value, got {token!r}", exit_code=1
                    )
                # For containers the parent state becomes comma_or_end only
                # after the child closes (via _complete_value).
                if kind == "punct":
                    self._feed_value_token(kind, token)
                else:
                    path = self._child_path(top, top["pending_key"])
                    self._scalar(kind, token, path)
            elif state == "comma_or_end":
                if kind == "punct" and token == b",":
                    top["state"] = "key"
                elif kind == "punct" and token == b"}":
                    self._close_object()
                else:
                    raise EvidenceStoreError(
                        "json-stream-error", f"expected ',' or '}}', got {token!r}", exit_code=1
                    )
        else:  # array
            if state in ("value_or_end", "value"):
                if kind == "punct" and token == b"]" and state == "value_or_end":
                    self._close_array()
                    return
                if kind == "punct" and token not in (b"{", b"["):
                    raise EvidenceStoreError(
                        "json-stream-error", f"expected array value, got {token!r}", exit_code=1
                    )
                if kind == "punct":
                    self._feed_value_token(kind, token)
                else:
                    self._scalar(kind, token, self._elem_path(top))
            elif state == "comma_or_end":
                if kind == "punct" and token == b",":
                    top["state"] = "value"
                elif kind == "punct" and token == b"]":
                    self._close_array()
                else:
                    raise EvidenceStoreError(
                        "json-stream-error", f"expected ',' or ']', got {token!r}", exit_code=1
                    )
            else:  # pragma: no cover
                raise EvidenceStoreError("json-stream-error", "invalid parser state", exit_code=1)

    def run(self, blocks: Iterable[bytes]) -> dict[str, Any]:
        for kind, token in _iter_json_tokens(blocks, max_token_bytes=self.max_token_bytes):
            self.feed_token(kind, token)
        if self.stack:
            raise EvidenceStoreError("json-stream-error", "unterminated JSON container", exit_code=1)
        if not self.root_done:
            raise EvidenceStoreError("json-stream-error", "empty or incomplete JSON document", exit_code=1)
        return self.acc.to_dict("json")


def _visit_jsonl_value(acc: SummaryAccumulator, value: Any, path: str, depth: int) -> None:
    acc.note_depth(depth)
    if isinstance(value, dict):
        keys = list(value.keys())
        for k in keys:
            if not isinstance(k, str):
                raise EvidenceStoreError("json-stream-error", "JSONL object key is not a string", exit_code=1)
            acc.note_key(k)
        acc.object_complete(path, keys)
        for k, v in value.items():
            child = k if path == "" else f"{path}.{k}"
            _visit_jsonl_value(acc, v, child, depth + 1)
    elif isinstance(value, list):
        acc.array_complete(path, len(value))
        elem_path = f"{path}[]" if path else "[]"
        for v in value:
            _visit_jsonl_value(acc, v, elem_path, depth + 1)
    elif isinstance(value, bool):
        acc.counts["booleans"] += 1
    elif value is None:
        acc.counts["nulls"] += 1
    elif isinstance(value, (int, float)):
        acc.number(path, value)
    elif isinstance(value, str):
        acc.string()


def summarize_jsonl_blocks(
    blocks: Iterable[bytes],
    *,
    max_numeric_fields: int = 4096,
    max_schema_defs: int = 128,
    max_distinct_keys: int = 100000,
    max_line_bytes: int = 64 * 1024 * 1024,
) -> dict[str, Any]:
    acc = SummaryAccumulator(
        max_numeric_fields=max_numeric_fields,
        max_schema_defs=max_schema_defs,
        max_distinct_keys=max_distinct_keys,
    )
    # JSONL root objects are counted once per line, not nested via object_complete
    # twice: _visit_jsonl_value counts the root object exactly once.

    def process_line(line: bytes) -> None:
        stripped = line.strip()
        if not stripped:
            return
        try:
            value = json.loads(stripped.decode("utf-8"))
        except Exception as exc:
            raise EvidenceStoreError("json-stream-error", f"bad JSONL line: {exc}", exit_code=1) from exc
        acc.records += 1
        _visit_jsonl_value(acc, value, "", 1)

    buf = b""
    for block in blocks:
        if not block:
            continue
        buf += block
        while True:
            nl = buf.find(b"\n")
            if nl < 0:
                break
            line = buf[:nl]
            buf = buf[nl + 1 :]
            process_line(line)
        if len(buf) > max_line_bytes:
            raise EvidenceStoreError(
                "token-too-large",
                f"JSONL line exceeds {max_line_bytes} bytes",
                exit_code=1,
            )
    process_line(buf)
    return acc.to_dict("jsonl")


def _iter_file_blocks(path: os.PathLike[str] | str, block_size: int = 1 << 16) -> Iterator[bytes]:
    with open(path, "rb") as fh:
        while True:
            block = fh.read(block_size)
            if not block:
                break
            yield block


def _iter_store_blocks(
    store_path: Path,
    manifest: dict[str, Any],
    entry: dict[str, Any],
    block_size: int = 1 << 16,
) -> Iterator[bytes]:
    for raw in _iter_verified_chunks(store_path, manifest, entry):
        for i in range(0, len(raw), block_size):
            yield raw[i : i + block_size]


def analyze_source(
    *,
    path: os.PathLike[str] | str | None = None,
    store: os.PathLike[str] | str | None = None,
    entry_id: str | None = None,
    fmt: str = "auto",
    max_input_bytes: int = DEFAULT_MAX_INPUT_BYTES,
    max_numeric_fields: int = 4096,
) -> dict[str, Any]:
    if (path is None) == (store is None):
        raise EvidenceStoreError("bad-input", "analyze requires either a path or --store/--id")
    if store is not None and entry_id is None:
        raise EvidenceStoreError("bad-input", "--store requires --id")

    expected_sha: str | None = None
    expected_size: int | None = None
    source_meta: dict[str, Any]
    if path is not None:
        check_readable_path(path)
        p = Path(path)
        try:
            st = os.lstat(p)
        except OSError as exc:
            raise EvidenceStoreError("missing-input", f"cannot stat {path}: {exc}") from exc
        if stat.S_ISLNK(st.st_mode):
            raise EvidenceStoreError("symlink-refused", f"refusing symlink input: {path}")
        if not stat.S_ISREG(st.st_mode):
            raise EvidenceStoreError("not-a-file", f"input is not a regular file: {path}")
        if st.st_size > max_input_bytes:
            raise EvidenceStoreError(
                "oversized-input",
                f"{path} is {st.st_size} bytes, over max_input_bytes {max_input_bytes}",
            )
        source_path = os.fspath(path)
        source_meta = {"path": display_path(path), "bytes": st.st_size}
    else:
        assert store is not None and entry_id is not None
        store_path = Path(store)
        manifest, _raw = load_manifest(store_path)
        assert manifest is not None
        entry = resolve_entry(manifest, entry_id=entry_id)
        expected_sha = entry["sha256"]
        expected_size = entry["size"]
        source_path = entry["provenance"]["source_path"]
        source_meta = {
            "store": str(store_path),
            "id": entry["id"],
            "path": source_path,
            "bytes": entry["size"],
            "sha256": entry["sha256"],
        }

    if fmt == "auto":
        lower = source_path.lower()
        fmt = "jsonl" if (lower.endswith(".jsonl") or lower.endswith(".ndjson")) else "json"
    if fmt not in ("json", "jsonl"):
        raise EvidenceStoreError("bad-format", f"unknown format: {fmt}")

    hashed = hashlib.sha256()
    byte_count = 0

    def hashing_blocks() -> Iterator[bytes]:
        nonlocal byte_count
        if path is not None:
            source_blocks = _iter_file_blocks(source_path)
        else:
            assert store is not None and entry_id is not None
            store_path = Path(store)
            manifest, _raw = load_manifest(store_path)
            assert manifest is not None
            entry = resolve_entry(manifest, entry_id=entry_id)
            source_blocks = _iter_store_blocks(store_path, manifest, entry)
        for block in source_blocks:
            hashed.update(block)
            byte_count += len(block)
            yield block

    if fmt == "json":
        acc = SummaryAccumulator(max_numeric_fields=max_numeric_fields)
        parser = JsonStreamSummaryParser(acc)
        summary = parser.run(hashing_blocks())
    else:
        summary = summarize_jsonl_blocks(hashing_blocks(), max_numeric_fields=max_numeric_fields)

    if expected_sha is not None and (byte_count != expected_size or hashed.hexdigest() != expected_sha):
        raise EvidenceStoreError(
            "integrity-failure",
            f"streamed bytes for {entry_id} do not match manifest digest/size",
            exit_code=1,
        )
    summary["source"] = source_meta
    summary["bytes_read"] = byte_count
    summary["source_sha256"] = hashed.hexdigest()
    return summary


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def _print_json(obj: Any) -> None:
    print(json.dumps(obj, sort_keys=True, indent=2, ensure_ascii=False))


def _build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="evidence_store.py",
        description="Content-addressed compact evidence store (T11.126.7).",
    )
    sub = parser.add_subparsers(dest="command", required=True)

    p_pack = sub.add_parser("pack", help="pack files into the content-addressed store")
    p_pack.add_argument("store")
    p_pack.add_argument("paths", nargs="+")
    p_pack.add_argument("--id", dest="entry_id", default=None, help="entry id (single path only)")
    p_pack.add_argument("--workload", default=None)
    p_pack.add_argument("--kind", default=None)
    p_pack.add_argument("--ref", action="append", default=[])
    p_pack.add_argument("--codec", default=None, choices=sorted(DEFAULT_LEVELS))
    p_pack.add_argument("--level", type=int, default=None)
    p_pack.add_argument("--chunk-min", type=int, default=None)
    p_pack.add_argument("--chunk-avg-bits", type=int, default=None)
    p_pack.add_argument("--chunk-max", type=int, default=None)
    p_pack.add_argument("--max-input-bytes", type=int, default=DEFAULT_MAX_INPUT_BYTES)
    p_pack.add_argument("--max-store-file-bytes", type=int, default=MAX_COMMITTED_BLOB_BYTES)

    p_get = sub.add_parser("get", help="restore an entry byte-for-byte")
    p_get.add_argument("store")
    p_get.add_argument("--id", dest="entry_id", default=None)
    p_get.add_argument("--sha256", default=None)
    p_get.add_argument("--path", default=None)
    p_get.add_argument("--out", required=True)
    p_get.add_argument("--force", action="store_true")
    p_get.add_argument("--allow-large-output", action="store_true")
    p_get.add_argument("--max-output-bytes", type=int, default=MAX_COMMITTED_BLOB_BYTES)

    p_verify = sub.add_parser("verify", help="verify manifest, objects and reconstructed entries")
    p_verify.add_argument("store")
    p_verify.add_argument("--id", dest="ids", action="append", default=None)
    p_verify.add_argument("--strict-orphans", action="store_true")
    p_verify.add_argument("--max-store-file-bytes", type=int, default=MAX_COMMITTED_BLOB_BYTES)

    p_stats = sub.add_parser("stats", help="report input/packed/dedup/ratio statistics")
    p_stats.add_argument("store")
    p_stats.add_argument("--entries", action="store_true")
    p_stats.add_argument("--max-store-file-bytes", type=int, default=MAX_COMMITTED_BLOB_BYTES)

    p_index = sub.add_parser("index", help="build the SQLite lookup index")
    p_index.add_argument("store")
    p_index.add_argument("--out", default=None)
    p_index.add_argument("--max-store-file-bytes", type=int, default=MAX_COMMITTED_BLOB_BYTES)

    p_lookup = sub.add_parser("lookup", help="lookup entries through the SQLite index")
    p_lookup.add_argument("store")
    p_lookup.add_argument("--id", dest="entry_id", default=None)
    p_lookup.add_argument("--sha256", default=None)
    p_lookup.add_argument("--path", default=None)
    p_lookup.add_argument("--workload", default=None)
    p_lookup.add_argument("--ref", default=None)
    p_lookup.add_argument("--chunk-digest", default=None)
    p_lookup.add_argument("--digest", default=None)

    p_analyze = sub.add_parser(
        "analyze", aliases=["stream-summary"], help="stream-summarize JSON/JSONL without full load"
    )
    p_analyze.add_argument("path", nargs="?", default=None)
    p_analyze.add_argument("--store", default=None)
    p_analyze.add_argument("--id", dest="entry_id", default=None)
    p_analyze.add_argument("--format", default="auto", choices=["auto", "json", "jsonl"])
    p_analyze.add_argument("--max-input-bytes", type=int, default=DEFAULT_MAX_INPUT_BYTES)
    p_analyze.add_argument("--max-numeric-fields", type=int, default=4096)

    return parser


def main(argv: list[str] | None = None) -> int:
    parser = _build_parser()
    args = parser.parse_args(argv)
    try:
        if args.command == "pack":
            result = pack_paths(
                args.store,
                args.paths,
                ids=[args.entry_id] if args.entry_id is not None else None,
                workload=args.workload,
                kind=args.kind,
                refs=args.ref,
                codec=args.codec,
                level=args.level,
                chunk_min=args.chunk_min,
                chunk_avg_bits=args.chunk_avg_bits,
                chunk_max=args.chunk_max,
                max_input_bytes=args.max_input_bytes,
                max_store_file_bytes=args.max_store_file_bytes,
            )
            for item in result["results"]:
                print(
                    f"{item['status']} {item['id']} bytes={item['bytes']} "
                    f"chunks={item['chunks']} sha256={item['sha256']}"
                )
            print(
                f"manifest_sha256={result['manifest_sha256']} manifest_bytes={result['manifest_bytes']} "
                f"entries={result['entries']} changed={result['manifest_changed']}"
            )
            return 0
        if args.command == "get":
            result = get_entry(
                args.store,
                args.out,
                entry_id=args.entry_id,
                sha256=args.sha256,
                path=args.path,
                force=args.force,
                allow_large_output=args.allow_large_output,
                max_output_bytes=args.max_output_bytes,
            )
            print(f"restored {result['id']} bytes={result['bytes']} sha256={result['sha256']} out={result['out']}")
            return 0
        if args.command == "verify":
            report = verify_store(
                args.store,
                ids=args.ids,
                strict_orphans=args.strict_orphans,
                max_store_file_bytes=args.max_store_file_bytes,
            )
            for item in report["entries"]:
                print(
                    f"{'ok' if item['ok'] else 'FAIL'} {item['id']} bytes={item['bytes']} "
                    f"chunks={item['chunks']} sha256={item['sha256']}"
                )
            for err in report["errors"]:
                print(f"ERROR {err['code']}: {err['message']}", file=sys.stderr)
            print(
                f"verify ok={report['ok']} entries={report['entries_checked']} "
                f"objects={report['objects_checked']} bytes={report['bytes_checked']} "
                f"orphans={report['orphans']} errors={len(report['errors'])} "
                f"manifest_sha256={report['manifest_sha256']}"
            )
            return 0 if report["ok"] else 1
        if args.command == "stats":
            _print_json(
                stats_store(
                    args.store,
                    include_entries=args.entries,
                    max_store_file_bytes=args.max_store_file_bytes,
                )
            )
            return 0
        if args.command == "index":
            result = build_index(
                args.store,
                index_path=args.out,
                max_store_file_bytes=args.max_store_file_bytes,
            )
            print(
                f"index path={result['index']} bytes={result['index_bytes']} "
                f"entries={result['entries']} manifest_sha256={result['manifest_sha256']}"
            )
            return 0
        if args.command == "lookup":
            result = lookup_index(
                args.store,
                entry_id=args.entry_id,
                sha256=args.sha256,
                path=args.path,
                workload=args.workload,
                ref=args.ref,
                chunk_digest=args.chunk_digest,
                digest=args.digest,
            )
            _print_json(result)
            return 0 if result["results"] else 1
        if args.command in ("analyze", "stream-summary"):
            summary = analyze_source(
                path=args.path,
                store=args.store,
                entry_id=args.entry_id,
                fmt=args.format,
                max_input_bytes=args.max_input_bytes,
                max_numeric_fields=args.max_numeric_fields,
            )
            _print_json(summary)
            return 0
        parser.error(f"unknown command: {args.command}")
        return 2
    except EvidenceStoreError as exc:
        print(f"evidence_store: {exc.code}: {exc.message}", file=sys.stderr)
        return exc.exit_code


if __name__ == "__main__":
    raise SystemExit(main())
