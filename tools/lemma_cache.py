#!/usr/bin/env python3
"""Content-addressed lemma cache and incremental re-checking (T11.116.6).

This is an isolated cache/re-checking layer.  It is not part of the sealed-clean
kernel image and does not change the trusted base, any frozen emitter, the
kernel, the approved prelude/definitions or any verdict path.

Lemma identity
--------------
A proved lemma is stored under a key derived from the SHA-256 of canonical JSON
containing the full identity:

* ``statement_digest`` -- SHA-256 of the exact canonical statement UTF-8 bytes;
* ``semantics_digest`` -- formal semantics context;
* ``type_context_digest`` -- type context;
* ``definition_context_digest`` -- definition context;
* ``dependency_closure`` -- sorted unique dependency identities (lemma keys or
  artifact identities);
* ``axiom_policy`` -- sorted unique axiom names;
* ``checker_id`` / ``checker_digest`` -- checker identity;
* ``protocol`` / ``schema_version`` / ``algorithm_version`` / ``algorithm_digest``
  -- cache protocol and schema/algorithm version.

Any change to any component changes the key and is a miss.  There is no
lookup fallback to an older identity.

Storage, provenance and sealed policy
-------------------------------------
* Entries live under a task-local, immutable namespace:
  ``<root>/<mode>/task-<task_id>/entries/lemma-<key>.json``.  The
  ``.namespace.json`` identity file binds protocol, schema version, mode,
  namespace and task id, and is verified on open.  Entries are write-once
  (``O_CREAT|O_EXCL|O_NOFOLLOW``, mode 0444); identical re-store is idempotent
  and conflicting content is refused (``immutable-entry-conflict``).
* On every load the entry is strictly parsed (duplicate keys refused),
  schema-checked, its ``entry_sha256`` and ``payload_sha256`` are recomputed,
  its key is recomputed from the stored key material and matched against the
  requested key material, and the payload is matched against the requested
  identity.  Corrupt, tampered, schema-poisoned, non-canonical-key or symlinked
  entries are refused fail-closed, never silently recomputed.
* Capabilities and provenance are explicit: capability
  ``content-addressed-lemma``, basis ``full-lemma-identity``.  Development and
  production entries carry provenance source ``local-recheck``; sealed entries
  carry ``sealed-task-local-recheck``.  Prohibited provenance terms (target
  certificates, obstructions, dev/search hints, Mont_help/Dev_moduli/preloaded
  image, answers) are refused in all modes.
* ``sealed`` mode requires the exact task-local namespace, refuses non-sealed or
  cross-task scopes (``sealed-cross-task-reuse``), refuses a wrong sealed
  provenance source (``sealed-provenance-refused``), and refuses shared
  namespaces.  Task-local reuse within one sealed task remains permitted.

Incremental re-checking
-----------------------
``tools/lemma_cache.py recheck`` reads a lemma/obligation/artifact graph, takes
one or more changed node ids, computes the reverse-reachable affected set,
reuses only verified cache entries for unaffected nodes with a current identity,
and re-runs the local re-checker for affected nodes (and any unaffected node
missing from the cache).  With ``--admit-only`` no revalidation is allowed:
affected nodes and missing current identities refuse admission, so an
invalidated or cross-context cache entry can never satisfy admission.

The local re-checker is a deterministic isolated re-checker that derives a
proof-record digest from the identity material; it does not invoke HOL Light or
claim a kernel proof.  The measured ``demo`` command exercises reuse and
incremental impact on committed evidence-key/lemma records and records wall
time honestly as an isolated tool-level measurement, not a kernel speedup.

Usage
-----
    python3 tools/lemma_cache.py context
    python3 tools/lemma_cache.py recheck --graph graph.json --changed NODE \
      --workdir .bench/t1111166/recheck --mode development \
      --task-id t11.116.6-recheck --out report.json
    python3 tools/lemma_cache.py demo --workdir .bench/t1111166/demo_dev \
      --mode development --task-id t11.116.6-demo --out demo-report.json
"""

from __future__ import annotations

import argparse
import copy
import csv
import hashlib
import heapq
import json
import os
import re
import sys
import time
from collections import Counter
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Callable, Iterable, Mapping, Sequence

ROOT_DEFAULT = Path(__file__).resolve().parent.parent
PROTOCOL = "tekmerion-lemma-cache/v1"
SCHEMA_VERSION = 1
ALGORITHM_VERSION = "lemma-cache-incremental-v1"
KIND_LEMMA = "lemma"
CAP_LEMMA = "content-addressed-lemma"
PROVENANCE_BASIS = "full-lemma-identity"
PROVENANCE_SOURCE_LOCAL = "local-recheck"
PROVENANCE_SOURCE_SEALED = "sealed-task-local-recheck"
MODES = ("development", "production", "sealed")
GRAPH_SCHEMA = "tekmerion.lemma-graph/v1"
REPORT_SCHEMA = "tekmerion.lemma-recheck-report/v1"
DEMO_SCHEMA = "tekmerion.lemma-cache-demo-report/1"
SAFE_TOKEN_RE = re.compile(r"^[A-Za-z0-9._-]+$")
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
PROHIBITED_PROVENANCE_TERMS = (
    "certificate",
    "obstruction",
    "hint",
    "mont_help",
    "dev_moduli",
    "preloaded",
    "target-proof",
    "target_proof",
    "search",
    "answer",
)
MAX_ENTRY_BYTES = 8 * 1024 * 1024
RESULT_KEYS = {"status", "proof_digest", "steps", "axioms_used"}
MATERIAL_KEYS = {
    "protocol",
    "schema_version",
    "algorithm_version",
    "kind",
    "statement_digest",
    "dependency_closure",
    "semantics_digest",
    "type_context_digest",
    "definition_context_digest",
    "axiom_policy",
    "checker_id",
    "checker_digest",
    "algorithm_digest",
}


class CacheRefusal(Exception):
    """A cache load/store or admission operation is refused fail-closed."""

    def __init__(self, reason: str, detail: str = "") -> None:
        self.reason = reason
        self.detail = detail
        super().__init__(f"{reason}: {detail}" if detail else reason)


def _sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _sha256_text(text: str) -> str:
    return _sha256_bytes(text.encode("utf-8"))


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def canonical_json(obj: Any) -> str:
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True)


def _validate_hex64(value: str, label: str) -> str:
    if not isinstance(value, str) or not HEX64_RE.match(value):
        raise ValueError(f"{label} must be a lower-case 64-hex SHA-256 digest")
    return value


def _validate_token(value: str, label: str) -> str:
    if (
        not isinstance(value, str)
        or not value
        or len(value) > 128
        or not SAFE_TOKEN_RE.match(value)
        or value in (".", "..")
    ):
        raise ValueError(f"{label} must be a safe token, got {value!r}")
    return value


def canonical_statement_digest(statement: str) -> str:
    """SHA-256 of the exact UTF-8 statement text (no normalisation)."""
    if not isinstance(statement, str) or not statement.strip():
        raise ValueError("statement must be a non-empty string")
    return _sha256_text(statement)


def resolve_statement_digest(
    *,
    statement: str | None = None,
    statement_digest: str | None = None,
) -> str:
    if statement is not None and statement_digest is not None:
        computed = canonical_statement_digest(statement)
        _validate_hex64(statement_digest, "statement_digest")
        if computed != statement_digest:
            raise ValueError("statement and statement_digest disagree")
        return computed
    if statement is not None:
        return canonical_statement_digest(statement)
    if statement_digest is not None:
        return _validate_hex64(statement_digest, "statement_digest")
    raise ValueError("one of statement or statement_digest is required")


def normalize_dependencies(dependencies: Iterable[str] | None) -> tuple[str, ...]:
    if dependencies is None:
        return ()
    if isinstance(dependencies, (str, bytes)):
        raise ValueError("dependency_closure must be a sequence of digests")
    seen: set[str] = set()
    for value in dependencies:
        seen.add(_validate_hex64(value, "dependency"))
    return tuple(sorted(seen))


@dataclass(frozen=True)
class LemmaContext:
    """Digests/policy that fence a cache namespace to one formal world."""

    semantics_digest: str
    type_context_digest: str
    definition_context_digest: str
    axiom_policy: tuple[str, ...]
    checker_id: str
    checker_digest: str
    algorithm_digest: str
    algorithm_version: str = ALGORITHM_VERSION

    def __post_init__(self) -> None:
        for label in (
            "semantics_digest",
            "type_context_digest",
            "definition_context_digest",
            "checker_digest",
            "algorithm_digest",
        ):
            _validate_hex64(getattr(self, label), label)
        _validate_token(self.checker_id, "checker_id")
        _validate_token(self.algorithm_version, "algorithm_version")
        policy = self.axiom_policy
        if isinstance(policy, (str, bytes)) or not isinstance(policy, (tuple, list)):
            raise ValueError("axiom_policy must be a sequence of names")
        normalized = tuple(sorted(policy))
        if any(not isinstance(item, str) for item in normalized):
            raise ValueError("axiom_policy entries must be strings")
        for item in normalized:
            _validate_token(item, "axiom_policy entry")
        if len(set(normalized)) != len(normalized):
            raise ValueError("axiom_policy entries must be unique")
        object.__setattr__(self, "axiom_policy", normalized)

    def as_dict(self) -> dict[str, Any]:
        return {
            "semantics_digest": self.semantics_digest,
            "type_context_digest": self.type_context_digest,
            "definition_context_digest": self.definition_context_digest,
            "axiom_policy": list(self.axiom_policy),
            "checker_id": self.checker_id,
            "checker_digest": self.checker_digest,
            "algorithm_digest": self.algorithm_digest,
            "algorithm_version": self.algorithm_version,
        }


def lemma_context_from_dict(data: Mapping[str, Any]) -> LemmaContext:
    return LemmaContext(
        semantics_digest=data["semantics_digest"],
        type_context_digest=data["type_context_digest"],
        definition_context_digest=data["definition_context_digest"],
        axiom_policy=tuple(data["axiom_policy"]),
        checker_id=data["checker_id"],
        checker_digest=data["checker_digest"],
        algorithm_digest=data["algorithm_digest"],
        algorithm_version=data.get("algorithm_version", ALGORITHM_VERSION),
    )


def default_context(root: Path = ROOT_DEFAULT) -> dict[str, Any]:
    """Compute default context pins from real committed repository files.

    These are identity pins only: this isolated tool never invokes the Rust
    checker, HOL or the sealed-clean kernel.
    """
    sources = {
        "semantics_digest": "src/tools/derive.rs",
        "type_context_digest": "src/obligations.rs",
        "definition_context_digest": "research/sealed/sealed-clean/allowlist.json",
        "checker_digest": "src/tools/verdict.rs",
        "algorithm_digest": "tools/lemma_cache.py",
    }
    digests: dict[str, str] = {}
    for key, rel in sources.items():
        path = root / rel
        if not path.is_file():
            raise FileNotFoundError(f"default context source missing: {path}")
        digests[key] = sha256_file(path)
    axiom_source = root / "research/axis-a/kernel-lemmas.json"
    if not axiom_source.is_file():
        raise FileNotFoundError(f"axiom policy source missing: {axiom_source}")
    axiom_doc = json.loads(axiom_source.read_text(encoding="utf-8"))
    axiom_ids = axiom_doc.get("axiom_ids")
    if not isinstance(axiom_ids, dict) or not axiom_ids:
        raise ValueError("kernel-lemmas.json has no axiom_ids mapping")
    policy = sorted({str(value) for value in axiom_ids.values()})
    context = {
        "semantics_digest": digests["semantics_digest"],
        "type_context_digest": digests["type_context_digest"],
        "definition_context_digest": digests["definition_context_digest"],
        "axiom_policy": policy,
        "checker_id": "verdict-checker-contract",
        "checker_digest": digests["checker_digest"],
        "algorithm_digest": digests["algorithm_digest"],
        "algorithm_version": ALGORITHM_VERSION,
    }
    return {
        "context": context,
        "sources": {**sources, "axiom_policy": "research/axis-a/kernel-lemmas.json"},
        "axiom_policy_source": "research/axis-a/kernel-lemmas.json",
    }


def build_identity_material(
    statement_digest: str,
    dependencies: Iterable[str] | None,
    context: LemmaContext,
    *,
    schema_version: int = SCHEMA_VERSION,
) -> dict[str, Any]:
    _validate_hex64(statement_digest, "statement_digest")
    deps = normalize_dependencies(dependencies)
    if not isinstance(schema_version, int) or isinstance(schema_version, bool) or schema_version < 1:
        raise ValueError("schema_version must be a positive integer")
    material = {
        "protocol": PROTOCOL,
        "schema_version": schema_version,
        "algorithm_version": context.algorithm_version,
        "kind": KIND_LEMMA,
        "statement_digest": statement_digest,
        "dependency_closure": list(deps),
        "semantics_digest": context.semantics_digest,
        "type_context_digest": context.type_context_digest,
        "definition_context_digest": context.definition_context_digest,
        "axiom_policy": list(context.axiom_policy),
        "checker_id": context.checker_id,
        "checker_digest": context.checker_digest,
        "algorithm_digest": context.algorithm_digest,
    }
    if set(material) != MATERIAL_KEYS:
        raise AssertionError("identity material schema drift")
    return material


def key_for_material(material: Mapping[str, Any]) -> str:
    return _sha256_text(canonical_json(dict(material)))


def canonical_result(result: Any, axiom_policy: Sequence[str]) -> dict[str, Any]:
    """Validate and canonicalise a local re-check result."""
    if not isinstance(result, dict) or set(result) != RESULT_KEYS:
        raise ValueError(f"result must have keys {sorted(RESULT_KEYS)}")
    if result["status"] != "proved":
        raise ValueError(f"result status must be 'proved', got {result['status']!r}")
    proof_digest = _validate_hex64(result["proof_digest"], "proof_digest")
    steps = result["steps"]
    if not isinstance(steps, int) or isinstance(steps, bool) or steps < 0:
        raise ValueError("steps must be a non-negative integer")
    axioms = result["axioms_used"]
    if isinstance(axioms, (str, bytes)) or not isinstance(axioms, (list, tuple)):
        raise ValueError("axioms_used must be a list")
    normalized_axioms = sorted(axioms)
    if any(not isinstance(item, str) for item in normalized_axioms):
        raise ValueError("axioms_used entries must be strings")
    if len(set(normalized_axioms)) != len(normalized_axioms):
        raise ValueError("axioms_used entries must be unique")
    policy = set(axiom_policy)
    for item in normalized_axioms:
        _validate_token(item, "axioms_used entry")
        if item not in policy:
            raise ValueError(f"axiom {item!r} is outside the axiom policy")
    return {
        "status": "proved",
        "proof_digest": proof_digest,
        "steps": steps,
        "axioms_used": normalized_axioms,
    }


# ---------------------------------------------------------------------------
# Cache storage / policy (mirrors the XCII.724 isolation discipline)
# ---------------------------------------------------------------------------


def _strict_json_loads(text: str) -> Any:
    def no_duplicates(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
        out: dict[str, Any] = {}
        for key, value in pairs:
            if key in out:
                raise CacheRefusal("malformed-entry", f"duplicate key {key!r}")
            out[key] = value
        return out

    try:
        return json.loads(text, object_pairs_hook=no_duplicates)
    except CacheRefusal:
        raise
    except (json.JSONDecodeError, UnicodeDecodeError, ValueError) as exc:
        raise CacheRefusal("malformed-entry", str(exc)) from exc


def _check_not_symlink(path: Path) -> None:
    try:
        st = os.lstat(path)
    except FileNotFoundError:
        return
    import stat as stat_module

    if stat_module.S_ISLNK(st.st_mode):
        raise CacheRefusal("symlink-refused", str(path))


def _read_regular_file(path: Path, max_bytes: int = MAX_ENTRY_BYTES) -> bytes:
    _check_not_symlink(path)
    flags = os.O_RDONLY
    if hasattr(os, "O_NOFOLLOW"):
        flags |= os.O_NOFOLLOW
    try:
        fd = os.open(str(path), flags)
    except FileNotFoundError:
        raise
    except OSError as exc:
        raise CacheRefusal("unreadable-entry", f"{path}: {exc}") from exc
    try:
        import stat as stat_module

        st = os.fstat(fd)
        if not stat_module.S_ISREG(st.st_mode):
            raise CacheRefusal("not-regular-file", str(path))
        if st.st_size > max_bytes:
            raise CacheRefusal("entry-too-large", f"{path}: {st.st_size}")
        chunks: list[bytes] = []
        total = 0
        while True:
            chunk = os.read(fd, 65536)
            if not chunk:
                break
            total += len(chunk)
            if total > max_bytes:
                raise CacheRefusal("entry-too-large", str(path))
            chunks.append(chunk)
        return b"".join(chunks)
    finally:
        os.close(fd)


def _mkdir_safe(path: Path, mode: int = 0o700) -> None:
    if path.exists() or path.is_symlink():
        _check_not_symlink(path)
        if not path.is_dir():
            raise CacheRefusal("not-a-directory", str(path))
        return
    path.mkdir(parents=True, mode=mode)
    try:
        os.chmod(path, mode)
    except OSError:
        pass


def _write_exclusive(path: Path, data: bytes, mode: int = 0o444) -> None:
    flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL
    if hasattr(os, "O_NOFOLLOW"):
        flags |= os.O_NOFOLLOW
    fd = os.open(str(path), flags, 0o600)
    try:
        view = memoryview(data)
        written = 0
        while written < len(view):
            written += os.write(fd, view[written:])
        os.fchmod(fd, mode)
    except BaseException:
        try:
            os.unlink(str(path))
        except OSError:
            pass
        raise
    finally:
        os.close(fd)


class CacheStats:
    def __init__(self) -> None:
        self.lookups = 0
        self.hits = 0
        self.misses = 0
        self.writes = 0
        self.idempotent_writes = 0

    def snapshot(self) -> dict[str, int]:
        return {
            "lookups": self.lookups,
            "hits": self.hits,
            "misses": self.misses,
            "writes": self.writes,
            "idempotent_writes": self.idempotent_writes,
        }


class LemmaCache:
    """Task-local, verified, immutable content-addressed lemma cache."""

    def __init__(
        self,
        root: Path,
        *,
        context: LemmaContext,
        mode: str = "development",
        task_id: str = "local",
        namespace: str | None = None,
    ) -> None:
        if mode not in MODES:
            raise ValueError(f"unsupported cache mode {mode!r}")
        _validate_token(task_id, "task_id")
        if namespace is None:
            namespace = f"task-{task_id}"
        _validate_token(namespace, "namespace")
        derived = f"task-{task_id}"
        if mode == "sealed" and namespace != derived:
            raise CacheRefusal(
                "sealed-namespace-refused",
                f"sealed mode requires task-local namespace {derived!r}",
            )
        if namespace != derived:
            if not namespace.startswith(f"task-{task_id}-"):
                raise CacheRefusal(
                    "namespace-outside-task",
                    f"namespace {namespace!r} does not bind task {task_id!r}",
                )
        if not isinstance(context, LemmaContext):
            raise ValueError("context must be a LemmaContext")
        self.root = Path(root).resolve()
        self.context = context
        self.mode = mode
        self.task_id = task_id
        self.namespace = namespace
        _mkdir_safe(self.root, 0o700)
        self.mode_dir = self.root / mode
        _mkdir_safe(self.mode_dir, 0o700)
        self.namespace_dir = self.mode_dir / namespace
        _mkdir_safe(self.namespace_dir, 0o700)
        self._ensure_namespace_identity()
        self.entries_dir = self.namespace_dir / "entries"
        _mkdir_safe(self.entries_dir, 0o700)
        self.stats = CacheStats()

    # -- namespace identity ------------------------------------------------

    def _namespace_identity(self) -> dict[str, Any]:
        return {
            "protocol": PROTOCOL,
            "schema_version": SCHEMA_VERSION,
            "mode": self.mode,
            "namespace": self.namespace,
            "task_id": self.task_id,
        }

    def _ensure_namespace_identity(self) -> None:
        identity_path = self.namespace_dir / ".namespace.json"
        expected = self._namespace_identity()
        expected_bytes = (canonical_json(expected) + "\n").encode("utf-8")
        if identity_path.exists() or identity_path.is_symlink():
            raw = _read_regular_file(identity_path, max_bytes=65536)
            actual = _strict_json_loads(raw.decode("utf-8"))
            if actual != expected:
                raise CacheRefusal(
                    "namespace-identity-mismatch", str(identity_path)
                )
            return
        try:
            _write_exclusive(identity_path, expected_bytes, mode=0o444)
        except FileExistsError:
            self._ensure_namespace_identity()

    # -- key construction --------------------------------------------------

    def _material(
        self,
        *,
        statement: str | None = None,
        statement_digest: str | None = None,
        dependencies: Iterable[str] | None = (),
    ) -> tuple[str, dict[str, Any]]:
        digest = resolve_statement_digest(
            statement=statement, statement_digest=statement_digest
        )
        material = build_identity_material(digest, dependencies, self.context)
        if set(material) != MATERIAL_KEYS:
            raise AssertionError("identity material schema drift")
        return key_for_material(material), material

    @staticmethod
    def key_for_material(material: Mapping[str, Any]) -> str:
        return key_for_material(material)

    def lemma_key(
        self,
        *,
        statement: str | None = None,
        statement_digest: str | None = None,
        dependencies: Iterable[str] | None = (),
    ) -> tuple[str, dict[str, Any]]:
        return self._material(
            statement=statement,
            statement_digest=statement_digest,
            dependencies=dependencies,
        )

    def _entry_path(self, key: str) -> Path:
        _validate_hex64(key, "key")
        return self.entries_dir / f"{KIND_LEMMA}-{key}.json"

    # -- entry validation --------------------------------------------------

    def _expected_capability(self) -> str:
        return CAP_LEMMA

    def _expected_basis(self) -> str:
        return PROVENANCE_BASIS

    def _expected_source(self) -> str:
        return (
            PROVENANCE_SOURCE_SEALED
            if self.mode == "sealed"
            else PROVENANCE_SOURCE_LOCAL
        )

    def _validate_provenance(
        self, provenance: Mapping[str, Any], capability: str
    ) -> None:
        if set(provenance) != {"source", "basis", "tags"}:
            raise CacheRefusal("entry-schema-mismatch", "provenance keys")
        source = provenance["source"]
        basis = provenance["basis"]
        tags = provenance["tags"]
        if not isinstance(source, str) or not isinstance(basis, str):
            raise CacheRefusal("entry-schema-mismatch", "provenance types")
        if not isinstance(tags, list) or any(not isinstance(t, str) for t in tags):
            raise CacheRefusal("entry-schema-mismatch", "provenance tags")
        haystack = " ".join([source, basis, *tags]).lower()
        for term in PROHIBITED_PROVENANCE_TERMS:
            if term in haystack:
                raise CacheRefusal(
                    "prohibited-provenance", f"term {term!r} is forbidden"
                )
        if basis != self._expected_basis():
            raise CacheRefusal(
                "provenance-basis-mismatch",
                f"expected {self._expected_basis()!r}, got {basis!r}",
            )
        if capability != self._expected_capability():
            raise CacheRefusal(
                "capability-refused",
                f"expected {self._expected_capability()!r}, got {capability!r}",
            )
        if source != self._expected_source():
            reason = (
                "sealed-provenance-refused"
                if self.mode == "sealed"
                else "provenance-source-refused"
            )
            raise CacheRefusal(reason, f"source {source!r}")

    def _validate_scope(self, scope: Mapping[str, Any]) -> None:
        if set(scope) != {"mode", "namespace", "task_id"}:
            raise CacheRefusal("entry-schema-mismatch", "scope keys")
        scope_mode = scope["mode"]
        scope_namespace = scope["namespace"]
        scope_task = scope["task_id"]
        if not all(isinstance(v, str) for v in (scope_mode, scope_namespace, scope_task)):
            raise CacheRefusal("entry-schema-mismatch", "scope types")
        if self.mode == "sealed":
            if scope_mode != "sealed":
                raise CacheRefusal(
                    "sealed-cross-task-reuse",
                    f"non-sealed scope {scope_mode!r} refused in sealed mode",
                )
            if scope_task != self.task_id or scope_namespace != self.namespace:
                raise CacheRefusal(
                    "sealed-cross-task-reuse",
                    f"scope task={scope_task!r} namespace={scope_namespace!r} "
                    f"!= current task={self.task_id!r} namespace={self.namespace!r}",
                )
            return
        if (
            scope_mode != self.mode
            or scope_task != self.task_id
            or scope_namespace != self.namespace
        ):
            raise CacheRefusal(
                "scope-mismatch",
                f"scope {scope!r} does not match mode={self.mode!r} "
                f"task={self.task_id!r} namespace={self.namespace!r}",
            )

    def _validate_payload(
        self, payload: Mapping[str, Any], material: Mapping[str, Any]
    ) -> None:
        if set(payload) != {"statement_digest", "result"}:
            raise CacheRefusal("payload-schema-mismatch", "payload keys")
        if payload["statement_digest"] != material["statement_digest"]:
            raise CacheRefusal("payload-mismatch", "statement digest")
        result = payload["result"]
        try:
            canonical_result(result, material["axiom_policy"])
        except ValueError as exc:
            raise CacheRefusal("payload-schema-mismatch", str(exc)) from exc
        if canonical_json(result) != canonical_json(
            canonical_result(result, material["axiom_policy"])
        ):
            raise CacheRefusal("payload-schema-mismatch", "result not canonical")

    def _validate_entry(
        self,
        entry: Any,
        expected_key: str,
        expected_material: Mapping[str, Any],
    ) -> dict[str, Any]:
        if not isinstance(entry, dict):
            raise CacheRefusal("entry-schema-mismatch", "root")
        required = {
            "protocol",
            "schema_version",
            "kind",
            "key",
            "key_material",
            "scope",
            "capability",
            "provenance",
            "payload",
            "payload_sha256",
            "entry_sha256",
        }
        if set(entry) != required:
            raise CacheRefusal(
                "entry-schema-mismatch",
                f"keys={sorted(set(entry) ^ required)}",
            )
        if entry["protocol"] != PROTOCOL:
            raise CacheRefusal("protocol-mismatch", str(entry["protocol"]))
        if entry["schema_version"] != SCHEMA_VERSION:
            raise CacheRefusal(
                "schema-version-mismatch", str(entry["schema_version"])
            )
        if entry["kind"] != KIND_LEMMA:
            raise CacheRefusal("kind-mismatch", str(entry["kind"]))
        body = {k: v for k, v in entry.items() if k != "entry_sha256"}
        if entry["entry_sha256"] != _sha256_text(canonical_json(body)):
            raise CacheRefusal("entry-hash-mismatch", expected_key)
        if entry["key"] != expected_key:
            raise CacheRefusal("key-mismatch", expected_key)
        material = entry["key_material"]
        if not isinstance(material, dict) or material != dict(expected_material):
            raise CacheRefusal("key-material-mismatch", expected_key)
        if key_for_material(material) != expected_key:
            raise CacheRefusal("key-digest-mismatch", expected_key)
        scope = entry["scope"]
        if not isinstance(scope, dict):
            raise CacheRefusal("entry-schema-mismatch", "scope type")
        self._validate_scope(scope)
        capability = entry["capability"]
        if not isinstance(capability, str):
            raise CacheRefusal("entry-schema-mismatch", "capability type")
        provenance = entry["provenance"]
        if not isinstance(provenance, dict):
            raise CacheRefusal("entry-schema-mismatch", "provenance type")
        self._validate_provenance(provenance, capability)
        payload = entry["payload"]
        if not isinstance(payload, dict):
            raise CacheRefusal("payload-schema-mismatch", "payload type")
        if entry["payload_sha256"] != _sha256_text(canonical_json(payload)):
            raise CacheRefusal("payload-hash-mismatch", expected_key)
        self._validate_payload(payload, material)
        return payload

    def _read_payload(
        self, key: str, material: Mapping[str, Any]
    ) -> dict[str, Any] | None:
        path = self._entry_path(key)
        _check_not_symlink(path)
        try:
            raw = _read_regular_file(path)
        except FileNotFoundError:
            return None
        try:
            text = raw.decode("utf-8")
        except UnicodeDecodeError as exc:
            raise CacheRefusal("malformed-entry", str(exc)) from exc
        entry = _strict_json_loads(text)
        return self._validate_entry(entry, key, material)

    def _store_payload(
        self,
        key: str,
        material: Mapping[str, Any],
        payload: Mapping[str, Any],
    ) -> bool:
        self._validate_payload(payload, material)
        entry_body = {
            "protocol": PROTOCOL,
            "schema_version": SCHEMA_VERSION,
            "kind": KIND_LEMMA,
            "key": key,
            "key_material": dict(material),
            "scope": {
                "mode": self.mode,
                "namespace": self.namespace,
                "task_id": self.task_id,
            },
            "capability": self._expected_capability(),
            "provenance": {
                "source": self._expected_source(),
                "basis": self._expected_basis(),
                "tags": [],
            },
            "payload": dict(payload),
            "payload_sha256": _sha256_text(canonical_json(dict(payload))),
        }
        entry = dict(entry_body)
        entry["entry_sha256"] = _sha256_text(canonical_json(entry_body))
        data = (canonical_json(entry) + "\n").encode("utf-8")
        path = self._entry_path(key)
        if path.exists() or path.is_symlink():
            existing_payload = self._read_payload(key, material)
            assert existing_payload is not None
            existing_raw = _read_regular_file(path)
            existing_entry = _strict_json_loads(existing_raw.decode("utf-8"))
            if canonical_json(existing_entry) != canonical_json(entry):
                raise CacheRefusal("immutable-entry-conflict", key)
            self.stats.idempotent_writes += 1
            return False
        try:
            _write_exclusive(path, data, mode=0o444)
        except FileExistsError:
            existing_payload = self._read_payload(key, material)
            assert existing_payload is not None
            existing_raw = _read_regular_file(path)
            existing_entry = _strict_json_loads(existing_raw.decode("utf-8"))
            if canonical_json(existing_entry) != canonical_json(entry):
                raise CacheRefusal("immutable-entry-conflict", key)
            self.stats.idempotent_writes += 1
            return False
        self.stats.writes += 1
        return True

    # -- public API --------------------------------------------------------

    def get_material(self, material: Mapping[str, Any]) -> dict[str, Any] | None:
        key = key_for_material(material)
        self.stats.lookups += 1
        payload = self._read_payload(key, material)
        if payload is None:
            self.stats.misses += 1
            return None
        self.stats.hits += 1
        return payload

    def get(
        self,
        *,
        statement: str | None = None,
        statement_digest: str | None = None,
        dependencies: Iterable[str] | None = (),
    ) -> dict[str, Any] | None:
        _, material = self._material(
            statement=statement,
            statement_digest=statement_digest,
            dependencies=dependencies,
        )
        return self.get_material(material)

    def store_result_material(
        self, material: Mapping[str, Any], result: Mapping[str, Any]
    ) -> tuple[bool, dict[str, Any]]:
        key = key_for_material(material)
        try:
            normalized = canonical_result(result, material["axiom_policy"])
        except (ValueError, KeyError) as exc:
            raise CacheRefusal("invalid-recheck-result", str(exc)) from exc
        payload = {
            "statement_digest": material["statement_digest"],
            "result": normalized,
        }
        written = self._store_payload(key, material, payload)
        return written, payload

    def put_result(
        self,
        *,
        statement: str | None = None,
        statement_digest: str | None = None,
        dependencies: Iterable[str] | None = (),
        result: Mapping[str, Any],
    ) -> bool:
        _, material = self._material(
            statement=statement,
            statement_digest=statement_digest,
            dependencies=dependencies,
        )
        written, _ = self.store_result_material(material, result)
        return written


# ---------------------------------------------------------------------------
# Incremental re-checking
# ---------------------------------------------------------------------------


def local_rechecker(
    node: Mapping[str, Any], material: Mapping[str, Any]
) -> dict[str, Any]:
    """Deterministic isolated re-checker (not a kernel proof run)."""
    _ = node
    proof_material = {
        "protocol": "tekmerion-isolated-lemma-recheck/v1",
        "identity_material": dict(material),
    }
    return {
        "status": "proved",
        "proof_digest": _sha256_text(canonical_json(proof_material)),
        "steps": 1 + len(material["dependency_closure"]),
        "axioms_used": list(material["axiom_policy"]),
    }


def validate_graph(graph: Any) -> dict[str, Any]:
    if not isinstance(graph, dict) or set(graph) != {"schema", "nodes"}:
        raise ValueError("graph must be an object with exact keys schema, nodes")
    if graph["schema"] != GRAPH_SCHEMA:
        raise ValueError(f"unsupported graph schema {graph['schema']!r}")
    raw_nodes = graph["nodes"]
    if not isinstance(raw_nodes, list) or not raw_nodes:
        raise ValueError("graph nodes must be a non-empty list")
    nodes: dict[str, dict[str, Any]] = {}
    for index, raw in enumerate(raw_nodes):
        if not isinstance(raw, dict):
            raise ValueError(f"node {index} must be an object")
        node_id = _validate_token(raw.get("id"), f"node[{index}].id")
        if node_id in nodes:
            raise ValueError(f"duplicate node id {node_id!r}")
        kind = raw.get("kind")
        if kind not in ("lemma", "obligation", "artifact"):
            raise ValueError(f"node {node_id!r} has invalid kind {kind!r}")
        if kind == "artifact":
            if set(raw) != {"id", "kind", "digest"}:
                raise ValueError(f"artifact node {node_id!r} has invalid keys")
            digest = _validate_hex64(raw["digest"], f"node {node_id!r} digest")
            nodes[node_id] = {"id": node_id, "kind": kind, "digest": digest}
            continue
        allowed = {"id", "kind", "statement", "statement_digest", "depends_on"}
        extra = set(raw) - allowed
        if extra:
            raise ValueError(f"node {node_id!r} has unknown keys {sorted(extra)}")
        statement = raw.get("statement")
        statement_digest = raw.get("statement_digest")
        if statement is None and statement_digest is None:
            raise ValueError(f"node {node_id!r} needs statement or statement_digest")
        digest = resolve_statement_digest(
            statement=statement, statement_digest=statement_digest
        )
        depends = raw.get("depends_on", [])
        if not isinstance(depends, list) or any(not isinstance(d, str) for d in depends):
            raise ValueError(f"node {node_id!r} depends_on must be a list of ids")
        normalized_deps = sorted(set(depends))
        if node_id in normalized_deps:
            raise ValueError(f"node {node_id!r} depends on itself")
        normalized_node: dict[str, Any] = {
            "id": node_id,
            "kind": kind,
            "statement_digest": digest,
            "depends_on": normalized_deps,
        }
        if statement is not None:
            normalized_node["statement"] = statement
        nodes[node_id] = normalized_node
    for node in nodes.values():
        for dep in node.get("depends_on", []):
            if dep not in nodes:
                raise ValueError(
                    f"node {node['id']!r} depends on unknown node {dep!r}"
                )
            if nodes[dep]["kind"] == "artifact" and node["kind"] == "artifact":
                raise ValueError("artifact nodes cannot depend on artifacts")
    # Deterministic cycle check / topological order.
    _topological_order(nodes)
    return {"schema": GRAPH_SCHEMA, "nodes": [nodes[k] for k in sorted(nodes)]}


def _topological_order(nodes: Mapping[str, Mapping[str, Any]]) -> list[str]:
    indegree = {node_id: 0 for node_id in nodes}
    dependents: dict[str, set[str]] = {node_id: set() for node_id in nodes}
    for node_id, node in nodes.items():
        for dep in node.get("depends_on", []):
            indegree[node_id] += 1
            dependents[dep].add(node_id)
    heap = [node_id for node_id, count in indegree.items() if count == 0]
    heapq.heapify(heap)
    order: list[str] = []
    while heap:
        current = heapq.heappop(heap)
        order.append(current)
        for child in sorted(dependents[current]):
            indegree[child] -= 1
            if indegree[child] == 0:
                heapq.heappush(heap, child)
    if len(order) != len(nodes):
        raise ValueError("graph has a dependency cycle")
    return order


def graph_identities(
    graph: Mapping[str, Any], context: LemmaContext
) -> tuple[dict[str, dict[str, Any]], dict[str, str], dict[str, dict[str, Any]], list[str]]:
    node_map = {node["id"]: node for node in graph["nodes"]}
    order = _topological_order(node_map)
    identities: dict[str, str] = {}
    materials: dict[str, dict[str, Any]] = {}
    for node_id in order:
        node = node_map[node_id]
        if node["kind"] == "artifact":
            identities[node_id] = _sha256_text(
                canonical_json(
                    {
                        "protocol": PROTOCOL,
                        "schema_version": SCHEMA_VERSION,
                        "kind": "artifact",
                        "digest": node["digest"],
                    }
                )
            )
            continue
        dep_ids = normalize_dependencies(
            [identities[dep] for dep in node.get("depends_on", [])]
        )
        material = build_identity_material(
            node["statement_digest"], dep_ids, context
        )
        materials[node_id] = material
        identities[node_id] = key_for_material(material)
    return node_map, identities, materials, order


def _affected_nodes(
    node_map: Mapping[str, Mapping[str, Any]], changed_ids: Sequence[str]
) -> set[str]:
    dependents: dict[str, set[str]] = {node_id: set() for node_id in node_map}
    for node_id, node in node_map.items():
        for dep in node.get("depends_on", []):
            dependents[dep].add(node_id)
    affected: set[str] = set()
    stack = list(changed_ids)
    while stack:
        current = stack.pop()
        if current in affected:
            continue
        affected.add(current)
        stack.extend(dependents[current])
    return affected


def recheck_graph(
    cache: LemmaCache,
    graph: Mapping[str, Any],
    changed_ids: Sequence[str] = (),
    *,
    rechecker: Callable[[Mapping[str, Any], Mapping[str, Any]], Mapping[str, Any]] | None = None,
    allow_revalidate: bool = True,
) -> dict[str, Any]:
    graph_doc = validate_graph(dict(graph))
    node_map, identities, materials, order = graph_identities(
        graph_doc, cache.context
    )
    changed = sorted(set(changed_ids))
    for node_id in changed:
        if node_id not in node_map:
            raise ValueError(f"changed node {node_id!r} is not in the graph")
    affected = _affected_nodes(node_map, changed)
    if rechecker is None:
        rechecker = local_rechecker
    counts = {
        "cache_lookups": 0,
        "cache_hits": 0,
        "cache_misses": 0,
        "forced_revalidations": 0,
        "rechecker_calls": 0,
        "reused": 0,
        "revalidated": 0,
    }
    reused_ids: list[str] = []
    revalidated_ids: list[str] = []
    nodes_report: list[dict[str, Any]] = []
    for node_id in order:
        node = node_map[node_id]
        if node["kind"] == "artifact":
            nodes_report.append(
                {
                    "id": node_id,
                    "kind": "artifact",
                    "affected": node_id in affected,
                    "action": "artifact",
                    "reused": False,
                    "identity": identities[node_id],
                }
            )
            continue
        material = materials[node_id]
        key = identities[node_id]
        is_affected = node_id in affected
        if not allow_revalidate:
            if is_affected:
                raise CacheRefusal(
                    "admission-refused-affected-node",
                    f"{node_id} key={key}",
                )
            counts["cache_lookups"] += 1
            payload = cache.get_material(material)
            if payload is None:
                counts["cache_misses"] += 1
                raise CacheRefusal(
                    "admission-refused-cache-miss",
                    f"{node_id} key={key}",
                )
            counts["cache_hits"] += 1
            counts["reused"] += 1
            action = "reused"
            reused_ids.append(node_id)
        elif is_affected:
            counts["forced_revalidations"] += 1
            result = rechecker(node, material)
            _, payload = cache.store_result_material(material, result)
            counts["rechecker_calls"] += 1
            counts["revalidated"] += 1
            action = "revalidated"
            revalidated_ids.append(node_id)
        else:
            counts["cache_lookups"] += 1
            payload = cache.get_material(material)
            if payload is not None:
                counts["cache_hits"] += 1
                counts["reused"] += 1
                action = "reused"
                reused_ids.append(node_id)
            else:
                counts["cache_misses"] += 1
                result = rechecker(node, material)
                _, payload = cache.store_result_material(material, result)
                counts["rechecker_calls"] += 1
                counts["revalidated"] += 1
                action = "revalidated"
                revalidated_ids.append(node_id)
        nodes_report.append(
            {
                "id": node_id,
                "kind": node["kind"],
                "affected": is_affected,
                "action": action,
                "reused": action == "reused",
                "identity": key,
                "proof_digest": payload["result"]["proof_digest"],
            }
        )

    def select(kind: str, impacted: bool) -> list[str]:
        return sorted(
            node["id"]
            for node in node_map.values()
            if node["kind"] == kind and ((node["id"] in affected) == impacted)
        )

    report = {
        "schema": REPORT_SCHEMA,
        "protocol": PROTOCOL,
        "schema_version": SCHEMA_VERSION,
        "algorithm_version": ALGORITHM_VERSION,
        "mode": cache.mode,
        "task_id": cache.task_id,
        "context": cache.context.as_dict(),
        "changed_nodes": changed,
        "affected_obligations": select("obligation", True),
        "affected_lemmas": select("lemma", True),
        "unaffected_obligations": select("obligation", False),
        "unaffected_lemmas": select("lemma", False),
        "affected_artifacts": select("artifact", True),
        "unaffected_artifacts": select("artifact", False),
        "reused": sorted(reused_ids),
        "revalidated": sorted(revalidated_ids),
        "counts": counts,
        "nodes": nodes_report,
        "admission_ok": True,
    }
    report["report_digest"] = _sha256_text(canonical_json(report))
    return report


# ---------------------------------------------------------------------------
# Measured demo on committed evidence-key and lemma records
# ---------------------------------------------------------------------------

EVIDENCE_KEYS_REL = "research/axis-a/evidence-keys.csv"
KERNEL_LEMMAS_REL = "research/axis-a/kernel-lemmas.json"
CONSERVATION_LEMMAS_REL = "research/axis-a/conservation-lemmas.json"


def build_demo_graph(root: Path = ROOT_DEFAULT) -> dict[str, Any]:
    root = Path(root)
    evidence_path = root / EVIDENCE_KEYS_REL
    with evidence_path.open(newline="", encoding="utf-8") as handle:
        rows = list(csv.DictReader(handle))
    if not rows:
        raise ValueError("evidence-keys.csv has no rows")
    artifacts = sorted(
        {_validate_hex64(row["artifact"], "evidence artifact") for row in rows}
    )
    nodes: list[dict[str, Any]] = [
        {"id": f"artifact-{digest}", "kind": "artifact", "digest": digest}
        for digest in artifacts
    ]
    for row in rows:
        task = _validate_token(row["task"], "evidence task")
        statement_digest = _validate_hex64(row["statement"], "evidence statement")
        artifact = _validate_hex64(row["artifact"], "evidence artifact")
        nodes.append(
            {
                "id": task,
                "kind": "obligation",
                "statement_digest": statement_digest,
                "depends_on": [f"artifact-{artifact}"],
            }
        )
    lemma_records: list[tuple[str, dict[str, Any], str | None]] = []
    kernel = json.loads((root / KERNEL_LEMMAS_REL).read_text(encoding="utf-8"))
    for lemma in kernel.get("lemmas", []):
        lemma_id = f"kernel-{lemma['id']}"
        derived = lemma.get("derived_from")
        depends = [f"kernel-{derived}"] if derived else []
        lemma_records.append(
            (
                lemma_id,
                {
                    "id": lemma_id,
                    "kind": "lemma",
                    "statement": lemma["statement"],
                    "depends_on": depends,
                },
                lemma.get("statement_sha256"),
            )
        )
    conservation = json.loads(
        (root / CONSERVATION_LEMMAS_REL).read_text(encoding="utf-8")
    )
    for lemma in conservation.get("lemmas", []):
        lemma_id = f"conservation-{lemma['name']}"
        lemma_records.append(
            (
                lemma_id,
                {
                    "id": lemma_id,
                    "kind": "lemma",
                    "statement": lemma["statement"],
                    "depends_on": [],
                },
                lemma.get("statement_sha256"),
            )
        )
    for lemma_id, node, declared_digest in lemma_records:
        digest = canonical_statement_digest(node["statement"])
        if declared_digest is not None:
            _validate_hex64(declared_digest, f"{lemma_id} statement_sha256")
            if digest != declared_digest:
                raise ValueError(
                    f"{lemma_id} statement digest disagrees with committed record"
                )
        node["statement_digest"] = digest
        nodes.append(node)
    return validate_graph({"schema": GRAPH_SCHEMA, "nodes": nodes})


def _strip_timings(report: Mapping[str, Any]) -> Any:
    if isinstance(report, Mapping):
        return {
            key: _strip_timings(value)
            for key, value in report.items()
            if key not in ("elapsed_s", "deterministic_digest")
        }
    if isinstance(report, list):
        return [_strip_timings(value) for value in report]
    return report


def run_demo(
    *,
    root: Path = ROOT_DEFAULT,
    workdir: Path,
    mode: str = "development",
    task_id: str = "t11.116.6-demo",
) -> dict[str, Any]:
    root = Path(root).resolve()
    workdir = Path(workdir).resolve()
    cache_root = workdir / "cache"
    if cache_root.exists() or cache_root.is_symlink():
        raise CacheRefusal(
            "demo-workdir-not-fresh",
            f"{cache_root} already exists; use a fresh workdir",
        )
    workdir.mkdir(parents=True, exist_ok=True)
    context_doc = default_context(root)
    context = lemma_context_from_dict(context_doc["context"])
    graph = build_demo_graph(root)
    nodes = graph["nodes"]
    artifact_count = sum(1 for node in nodes if node["kind"] == "artifact")
    obligation_count = sum(1 for node in nodes if node["kind"] == "obligation")
    lemma_count = sum(1 for node in nodes if node["kind"] == "lemma")
    total_cached = obligation_count + lemma_count

    cache = LemmaCache(cache_root, context=context, mode=mode, task_id=task_id)
    started = time.perf_counter()
    report_cold = recheck_graph(cache, graph)
    elapsed_cold = time.perf_counter() - started

    warm_cache = LemmaCache(cache_root, context=context, mode=mode, task_id=task_id)
    started = time.perf_counter()
    report_warm = recheck_graph(warm_cache, graph)
    elapsed_warm = time.perf_counter() - started

    dependents: Counter[str] = Counter()
    for node in nodes:
        if node["kind"] == "artifact":
            continue
        for dep in node.get("depends_on", []):
            if dep.startswith("artifact-"):
                dependents[dep] += 1
    artifact_id, dependent_count = sorted(
        dependents.items(), key=lambda item: (-item[1], item[0])
    )[0]
    artifact_graph = copy.deepcopy(graph)
    artifact_node = next(
        node for node in artifact_graph["nodes"] if node["id"] == artifact_id
    )
    old_artifact_digest = artifact_node["digest"]
    new_artifact_digest = _sha256_text(
        "T11.116.6 demo artifact change:" + old_artifact_digest
    )
    artifact_node["digest"] = new_artifact_digest
    started = time.perf_counter()
    report_artifact = recheck_graph(
        warm_cache, artifact_graph, changed_ids=[artifact_id]
    )
    elapsed_artifact = time.perf_counter() - started

    lemma_candidates = [
        node
        for node in nodes
        if node["kind"] == "lemma"
        and any(
            other["kind"] == "lemma" and node["id"] in other.get("depends_on", [])
            for other in nodes
        )
    ]
    lemma_id = sorted(node["id"] for node in lemma_candidates)[0]
    lemma_graph = copy.deepcopy(graph)
    lemma_node = next(
        node for node in lemma_graph["nodes"] if node["id"] == lemma_id
    )
    lemma_node["statement"] = (
        lemma_node["statement"] + " (* T11.116.6 demo lemma change *)"
    )
    lemma_node["statement_digest"] = canonical_statement_digest(
        lemma_node["statement"]
    )
    started = time.perf_counter()
    report_lemma = recheck_graph(
        warm_cache, lemma_graph, changed_ids=[lemma_id]
    )
    elapsed_lemma = time.perf_counter() - started

    def scenario(
        report: Mapping[str, Any], elapsed: float, changed: Sequence[str]
    ) -> dict[str, Any]:
        return {
            "changed_nodes": list(changed),
            "counts": dict(report["counts"]),
            "affected_obligations": len(report["affected_obligations"]),
            "affected_lemmas": len(report["affected_lemmas"]),
            "unaffected_obligations": len(report["unaffected_obligations"]),
            "unaffected_lemmas": len(report["unaffected_lemmas"]),
            "affected_obligation_ids": list(report["affected_obligations"]),
            "affected_lemma_ids": list(report["affected_lemmas"]),
            "admission_ok": report["admission_ok"],
            "report_digest": report["report_digest"],
            "elapsed_s": elapsed,
        }

    report = {
        "schema": DEMO_SCHEMA,
        "protocol": PROTOCOL,
        "schema_version": SCHEMA_VERSION,
        "algorithm_version": ALGORITHM_VERSION,
        "mode": mode,
        "task_id": task_id,
        "context": context.as_dict(),
        "context_sources": context_doc["sources"],
        "axiom_policy_source": context_doc["axiom_policy_source"],
        "graph": {
            "sources": [
                EVIDENCE_KEYS_REL,
                KERNEL_LEMMAS_REL,
                CONSERVATION_LEMMAS_REL,
            ],
            "nodes": len(nodes),
            "artifacts": artifact_count,
            "obligations": obligation_count,
            "lemmas": lemma_count,
            "cached_obligations_and_lemmas": total_cached,
        },
        "changes": {
            "artifact_node": artifact_id,
            "artifact_dependents": dependent_count,
            "artifact_old_digest": old_artifact_digest,
            "artifact_new_digest": new_artifact_digest,
            "lemma_node": lemma_id,
        },
        "scenarios": {
            "cold": scenario(report_cold, elapsed_cold, []),
            "warm": scenario(report_warm, elapsed_warm, []),
            "incremental_artifact": scenario(
                report_artifact, elapsed_artifact, [artifact_id]
            ),
            "incremental_lemma": scenario(
                report_lemma, elapsed_lemma, [lemma_id]
            ),
        },
        "reuse_savings": {
            "cached_obligations_and_lemmas": total_cached,
            "cold_rechecker_calls": report_cold["counts"]["rechecker_calls"],
            "warm_rechecker_calls": report_warm["counts"]["rechecker_calls"],
            "incremental_artifact_rechecker_calls": report_artifact["counts"][
                "rechecker_calls"
            ],
            "incremental_lemma_rechecker_calls": report_lemma["counts"][
                "rechecker_calls"
            ],
            "warm_rechecker_calls_avoided": total_cached
            - report_warm["counts"]["rechecker_calls"],
            "incremental_artifact_rechecker_calls_avoided": total_cached
            - report_artifact["counts"]["rechecker_calls"],
            "incremental_lemma_rechecker_calls_avoided": total_cached
            - report_lemma["counts"]["rechecker_calls"],
        },
    }
    report["deterministic_digest"] = _sha256_text(
        canonical_json(_strip_timings(report))
    )
    return report


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument(
        "--root",
        default=str(ROOT_DEFAULT),
        help="repository root (default: checkout containing this tool)",
    )
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("context", help="print default context pins and their sources")

    recheck = sub.add_parser(
        "recheck", help="incrementally re-check a lemma/obligation graph"
    )
    recheck.add_argument("--graph", required=True, help="graph JSON path")
    recheck.add_argument(
        "--changed",
        action="append",
        default=[],
        help="changed node id (repeatable)",
    )
    recheck.add_argument("--workdir", required=True, help="cache root directory")
    recheck.add_argument("--mode", choices=MODES, default="development")
    recheck.add_argument("--task-id", default="t11.116.6-recheck")
    recheck.add_argument(
        "--admit-only",
        action="store_true",
        help="refuse if any node is affected or lacks a current valid cache entry",
    )
    recheck.add_argument("--out", default="", help="optional JSON report path")

    demo = sub.add_parser(
        "demo",
        help="run the measured isolated reuse/incremental-impact demo",
    )
    demo.add_argument("--workdir", required=True, help="fresh demo directory")
    demo.add_argument("--mode", choices=MODES, default="development")
    demo.add_argument("--task-id", default="t11.116.6-demo")
    demo.add_argument("--out", default="", help="optional JSON report path")
    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    root = Path(args.root).resolve()
    if args.command == "context":
        try:
            print(canonical_json(default_context(root)))
        except (FileNotFoundError, ValueError, OSError) as exc:
            print(f"lemma_cache: error: {exc}", file=sys.stderr)
            return 2
        return 0
    if args.command == "recheck":
        try:
            graph = json.loads(Path(args.graph).read_text(encoding="utf-8"))
            context = lemma_context_from_dict(default_context(root)["context"])
            cache = LemmaCache(
                Path(args.workdir),
                context=context,
                mode=args.mode,
                task_id=args.task_id,
            )
            report = recheck_graph(
                cache,
                graph,
                changed_ids=args.changed,
                allow_revalidate=not args.admit_only,
            )
        except (CacheRefusal, ValueError, OSError, KeyError, json.JSONDecodeError) as exc:
            print(f"lemma_cache: refused/error: {exc}", file=sys.stderr)
            return 3
        text = json.dumps(report, indent=2, sort_keys=True) + "\n"
        if args.out:
            out = Path(args.out)
            out.parent.mkdir(parents=True, exist_ok=True)
            out.write_text(text, encoding="utf-8")
        sys.stdout.write(text)
        return 0 if report["admission_ok"] else 1
    if args.command == "demo":
        try:
            report = run_demo(
                root=root,
                workdir=Path(args.workdir),
                mode=args.mode,
                task_id=args.task_id,
            )
        except (CacheRefusal, ValueError, OSError, KeyError) as exc:
            print(f"lemma_cache: refused/error: {exc}", file=sys.stderr)
            return 3
        text = json.dumps(report, indent=2, sort_keys=True) + "\n"
        if args.out:
            out = Path(args.out)
            out.parent.mkdir(parents=True, exist_ok=True)
            out.write_text(text, encoding="utf-8")
        sys.stdout.write(text)
        return 0
    parser.error("unknown command")
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
