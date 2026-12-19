#!/usr/bin/env python3
"""Layered immutable mathematical-state snapshots with a trust fence (T11.118.10).

This is a standalone security/architecture prototype requested by T11.118.10.
It does not marshal HOL theorem values, does not weaken or replace the
sealed-clean image, the preloaded-image trust guard, the sealed-clean cold
runner or the fork server, and it makes no coverage, reserve, admission or
HOL kernel-speedup claim.

State layers
------------
A snapshot carries nine immutable, content-addressed layers:

    foundational, semantic, structural, relational, algebraic, dsfb,
    mathematical-knowledge, construction, adjudication

where ``dsfb`` is residual-directed discovery (DSFB) obstruction/residual
state.  Each layer is a canonical JSON object stored once under
``objects/<sha256>.json``; a snapshot manifest references layer digests and is
itself content-addressed under ``snapshots/<sha256>.json``.  Objects are
write-once (0444) and verified by recomputing their SHA-256 and canonical JSON
bytes on every load.

Trust fence
-----------
* Snapshots are created only from a verified ``kernel_replay`` or
  ``approved_deterministic_build`` witness whose ``manifest_sha256`` and
  ``image_freeze_digest`` must match the committed sealed-clean image pins for
  its architecture, and whose ``build_inputs_digest`` must recompute from
  ``build_inputs``.  Development-session deletion, target-specific knowledge
  and prohibited knowledge flags are refused, as are prohibited theorem names,
  module/file names and preloaded-image tokens.
* Every snapshot is bound to a semantic context, a knowledge policy and a
  tier scope.  Restore verifies the snapshot hash/canonical bytes, image
  freeze/build pins, witness digest, layer hashes, transition-chain proof,
  semantic context, knowledge policy, tier policy, worker/task isolation and
  the kernel-state fingerprint (constants/axioms/definitions counts and the
  definitions-table digest) *before* any obligation callback is allowed to
  run.  The fingerprint is recorded in the restore verdict and manifest.
* Tier policy: development snapshots are freely usable with the fence.
  Admitted, reserve and sealed verdicts may use cold replay or a
  same-trusted-run ephemeral snapshot only; a persisted earlier-run snapshot
  is refused.
* Transition sidecars (create/branch/rollback/merge) are proof-carrying:
  verification deterministically replays each transition from its inputs and
  recomputes the resulting snapshot digest.
* A periodic cold-vs-restored firing control replays the snapshot
  independently and fails closed on any mismatch.

Run:
    python3 tools/math_state_snapshot.py validate-policy
    python3 tools/math_state_snapshot.py bench --workdir .bench/t11_118_10/bench \
        --iterations 50 --out research/receipts/xcii757-math-state-snapshot-results.json
"""

from __future__ import annotations

import argparse
import copy
import hashlib
import json
import os
import re
import shutil
import statistics
import stat
import sys
import tempfile
import time
from pathlib import Path
from typing import Any, Callable, Iterable, Mapping

ROOT_DEFAULT = Path(__file__).resolve().parent.parent
POLICY_REL = "research/sealed/math-state-snapshot-policy.json"

LAYER_SCHEMA = "tekmerion.math-state-layer/v1"
SNAPSHOT_PROTOCOL = "tekmerion-math-state-snapshot"
SNAPSHOT_VERSION = 1
SNAPSHOT_SCHEMA = "tekmerion.math-state-snapshot/v1"
TRANSITION_PROTOCOL = "tekmerion-math-state-transition"
TRANSITION_VERSION = 1
TRANSITION_SCHEMA = "tekmerion.math-state-transition/v1"
VERDICT_SCHEMA = "tekmerion.math-state-restore-verdict/v1"
WITNESS_PROTOCOL = "tekmerion-kernel-replay-witness"
WITNESS_VERSION = 1
BENCH_SCHEMA = "tekmerion.math-state-snapshot-bench/v1"

HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
PROHIBITED_TRUE_KEYS = {
    "development_session_deletion",
    "development_session_deleted",
    "target_specific",
    "target_specific_knowledge",
    "prohibited_knowledge",
    "prohibited_knowledge_included",
    "mont_help_loaded",
    "mont_help_image_loaded",
    "target_specific_proofs",
    "preloaded_image",
}
LAYER_KEYS = {"schema", "layer", "entries", "requires"}
REQUIRES_KEYS = {"assumptions", "dependencies"}
MANIFEST_KEYS = {
    "protocol",
    "version",
    "schema",
    "parent",
    "layers",
    "semantic_context",
    "knowledge_policy",
    "tier_scope",
    "assumptions",
    "dependencies",
    "creation",
}
CREATION_KEYS = {
    "source",
    "arch",
    "manifest_sha256",
    "image_freeze_digest",
    "build_inputs_digest",
    "kernel_fingerprint",
    "witness",
    "witness_digest",
}
TIER_SCOPE_KEYS = {"tier", "trusted_run_id", "store_scope", "task_id", "worker_id"}
FINGERPRINT_FIELDS = (
    "constants",
    "axioms",
    "definitions",
    "constants_sha256",
    "axioms_sha256",
    "definitions_table_digest",
)
SENTINEL = object()
_ACTIVE_SCRATCH: set[str] = set()
_SCRATCH_OWNERS: dict[str, str] = {}


class SnapshotRefusal(Exception):
    """A fail-closed snapshot, trust-fence, replay or isolation refusal."""

    def __init__(self, reason: str, detail: str = "") -> None:
        self.reason = reason
        self.detail = detail
        super().__init__(f"{reason}: {detail}" if detail else reason)


def canonical_json(obj: Any) -> str:
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True)


def canonical_json_bytes(obj: Any) -> bytes:
    return canonical_json(obj).encode("utf-8")


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def require(condition: bool, reason: str, detail: str = "") -> None:
    if not condition:
        raise SnapshotRefusal(reason, detail)


def require_hex64(value: Any, reason: str, detail: str = "") -> str:
    require(isinstance(value, str) and bool(HEX64_RE.match(value)), reason, detail or repr(value))
    return value


def strict_json_loads(text: str) -> Any:
    def no_duplicates(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
        out: dict[str, Any] = {}
        for key, value in pairs:
            if key in out:
                raise SnapshotRefusal("duplicate-json-key", str(key))
            out[key] = value
        return out

    def bad_constant(value: str) -> Any:
        raise SnapshotRefusal("non-finite-json", value)

    try:
        return json.loads(text, object_pairs_hook=no_duplicates, parse_constant=bad_constant)
    except SnapshotRefusal:
        raise
    except Exception as exc:  # JSONDecodeError, UnicodeDecodeError, ...
        raise SnapshotRefusal("malformed-json", str(exc)) from exc


def load_json_file(path: Path, reason: str = "json-missing") -> Any:
    require(path.is_file(), reason, str(path))
    try:
        raw = path.read_bytes()
    except OSError as exc:
        raise SnapshotRefusal("json-unreadable", f"{path}: {exc}") from exc
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError as exc:
        raise SnapshotRefusal("json-unreadable", str(exc)) from exc
    return strict_json_loads(text)


def iter_strings(obj: Any, path: str = "$") -> Iterable[tuple[str, str]]:
    if isinstance(obj, str):
        yield path, obj
    elif isinstance(obj, dict):
        for key, value in obj.items():
            if isinstance(key, str):
                yield f"{path}.<key>", key
            yield from iter_strings(value, f"{path}.{key}")
    elif isinstance(obj, list):
        for index, value in enumerate(obj):
            yield from iter_strings(value, f"{path}[{index}]")


def check_forbidden_flags(obj: Any, context: str) -> None:
    if isinstance(obj, dict):
        for key, value in obj.items():
            if isinstance(key, str) and key in PROHIBITED_TRUE_KEYS and value:
                raise SnapshotRefusal("prohibited-creation-flag", f"{key} in {context}")
            check_forbidden_flags(value, f"{context}.{key}")
    elif isinstance(obj, list):
        for index, value in enumerate(obj):
            check_forbidden_flags(value, f"{context}[{index}]")


class Prohibited:
    """Fail-closed prohibited-name/token scanner sourced from committed policy."""

    def __init__(self, accel_policy: Mapping[str, Any], extra_tokens: Iterable[str] = ()) -> None:
        content = accel_policy.get("cache_content")
        require(isinstance(content, dict), "acceleration-policy-schema", "cache_content")
        self.theorem_names = [str(x) for x in content.get("prohibited_theorem_names", [])]
        self.module_names = [str(x) for x in content.get("prohibited_module_names", [])]
        self.file_names = [str(x) for x in content.get("prohibited_file_names", [])]
        tokens = {str(x) for x in content.get("prohibited_environment_value_tokens", [])}
        tokens |= {str(x) for x in extra_tokens}
        tokens |= {
            "TEKMERION_PRELOADED_IMAGE_MARKER_V1",
            "Marshal.from_string",
            "mont_help.image",
            "mont_help.ml",
            "new_axiom",
            "CHEAT_TAC",
        }
        self.tokens = sorted(t for t in tokens if t)
        self.provenance_terms = [str(x) for x in content.get("prohibited_provenance_terms", [])]
        self._theorem_re = (
            re.compile(
                r"(?<![A-Za-z0-9_])(?:"
                + "|".join(re.escape(name) for name in self.theorem_names)
                + r")(?![A-Za-z0-9_])"
            )
            if self.theorem_names
            else None
        )

    def check_text(self, text: str, context: str, *, provenance: bool = False) -> None:
        if self._theorem_re is not None:
            match = self._theorem_re.search(text)
            if match:
                raise SnapshotRefusal(
                    "prohibited-theorem-name", f"{match.group(0)} in {context}"
                )
        lowered = text.lower()
        for name in self.module_names:
            if name and name.lower() in lowered:
                raise SnapshotRefusal("prohibited-module-name", f"{name} in {context}")
        for name in self.file_names:
            if name and name.lower() in lowered:
                raise SnapshotRefusal("prohibited-file-name", f"{name} in {context}")
        for token in self.tokens:
            if token and token.lower() in lowered:
                raise SnapshotRefusal("prohibited-token", f"{token} in {context}")
        if provenance:
            for term in self.provenance_terms:
                if term and term.lower() in lowered:
                    raise SnapshotRefusal("prohibited-provenance", f"{term} in {context}")

    def check_object(self, obj: Any, context: str, *, provenance: bool = False) -> None:
        for path, text in iter_strings(obj):
            self.check_text(text, f"{context}:{path}", provenance=provenance)


def validate_fingerprint(fingerprint: Any) -> dict[str, Any]:
    require(isinstance(fingerprint, dict), "kernel-fingerprint-schema")
    require(
        set(fingerprint) == set(FINGERPRINT_FIELDS),
        "kernel-fingerprint-fields",
        str(sorted(fingerprint)),
    )
    for field in ("constants", "axioms", "definitions"):
        value = fingerprint[field]
        require(
            isinstance(value, int) and not isinstance(value, bool) and value >= 0,
            "kernel-fingerprint-count",
            field,
        )
    for field in ("constants_sha256", "axioms_sha256", "definitions_table_digest"):
        require_hex64(fingerprint[field], "kernel-fingerprint-digest", field)
    return copy.deepcopy(fingerprint)


def fingerprint_digest(fingerprint: Mapping[str, Any]) -> str:
    return sha256_bytes(canonical_json_bytes(validate_fingerprint(fingerprint)))


def layers_state_digest(layers: Mapping[str, Mapping[str, Any]]) -> str:
    digests = {
        name: sha256_bytes(canonical_json_bytes(layers[name])) for name in sorted(layers)
    }
    return sha256_bytes(canonical_json_bytes(digests))


def initial_state_digest(
    layers: Mapping[str, Mapping[str, Any]],
    assumptions: Iterable[Any],
    dependencies: Iterable[Any],
) -> str:
    return sha256_bytes(
        canonical_json_bytes(
            {
                "layers": {
                    name: sha256_bytes(canonical_json_bytes(layers[name]))
                    for name in sorted(layers)
                },
                "assumptions": normalize_assumptions(list(assumptions)),
                "dependencies": normalize_dependencies(list(dependencies)),
            }
        )
    )


def write_immutable(path: Path, data: bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    try:
        fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o444)
    except FileExistsError:
        existing = path.read_bytes()
        if existing != data:
            raise SnapshotRefusal("immutable-object-mismatch", str(path))
        return
    try:
        view = memoryview(data)
        while view:
            written = os.write(fd, view)
            view = view[written:]
        os.fchmod(fd, 0o444)
    finally:
        os.close(fd)


def read_immutable(path: Path, expected_digest: str, kind: str) -> bytes:
    try:
        st = os.lstat(path)
    except FileNotFoundError as exc:
        raise SnapshotRefusal(f"{kind}-missing", str(path)) from exc
    require(stat.S_ISREG(st.st_mode), f"{kind}-not-regular", str(path))
    require(st.st_mode & 0o222 == 0, f"{kind}-writable", f"{path} mode={oct(st.st_mode & 0o777)}")
    raw = path.read_bytes()
    got = sha256_bytes(raw)
    if got != expected_digest:
        raise SnapshotRefusal(f"{kind}-hash-mismatch", f"{path}: got={got}")
    return raw


def decode_canonical(raw: bytes, kind: str) -> Any:
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError as exc:
        raise SnapshotRefusal(f"{kind}-unreadable", str(exc)) from exc
    obj = strict_json_loads(text)
    require(
        canonical_json_bytes(obj) == raw,
        f"{kind}-noncanonical",
        "stored bytes are not canonical JSON",
    )
    return obj


def normalize_named_list(items: Any, key: str, reason: str) -> list[dict[str, str]]:
    require(isinstance(items, list), reason, "not a list")
    out: list[dict[str, str]] = []
    seen: set[str] = set()
    for item in items:
        require(isinstance(item, dict), reason, "item not object")
        require(set(item) == {key, "digest"}, reason, f"item keys {sorted(item)}")
        name = item[key]
        require(isinstance(name, str) and name, reason, "empty name")
        require(name not in seen, reason, f"duplicate {name}")
        seen.add(name)
        require_hex64(item["digest"], reason, f"digest for {name}")
        out.append({key: name, "digest": item["digest"]})
    out.sort(key=lambda item: item[key])
    return out


def normalize_assumptions(items: Any) -> list[dict[str, str]]:
    return normalize_named_list(items, "name", "assumption-declaration")


def normalize_dependencies(items: Any) -> list[dict[str, str]]:
    return normalize_named_list(items, "id", "dependency-declaration")


def assumption_entry(name: str, value: Any) -> dict[str, str]:
    return {"name": name, "digest": sha256_bytes(canonical_json_bytes(value))}


def dependency_entry(dep_id: str, value: Any) -> dict[str, str]:
    return {"id": dep_id, "digest": sha256_bytes(canonical_json_bytes(value))}


def detect_open_fds() -> list[int]:
    fds: list[int] = []
    try:
        names = os.listdir("/proc/self/fd")
    except OSError:
        return fds
    for name in names:
        try:
            number = int(name)
        except ValueError:
            continue
        try:
            target = os.readlink(f"/proc/self/fd/{number}")
        except OSError:
            continue
        # The directory fd opened by listdir may itself be listed.
        if target == f"/proc/{os.getpid()}/fd":
            continue
        fds.append(number)
    return sorted(fds)


def _path_within(path: Path, root: Path) -> bool:
    try:
        return path.resolve().is_relative_to(root.resolve())
    except (OSError, RuntimeError):
        return False


def _validate_scratch_dir(
    path: Path,
    *,
    worker_id: str | None,
    frozen_paths: Iterable[Path],
) -> None:
    if path.is_symlink():
        raise SnapshotRefusal("scratch-symlink", str(path))
    try:
        st = os.lstat(path)
    except FileNotFoundError as exc:
        raise SnapshotRefusal("scratch-missing", str(path)) from exc
    require(stat.S_ISDIR(st.st_mode), "scratch-not-directory", str(path))
    require(st.st_uid == os.getuid(), "scratch-wrong-owner", str(path))
    require((st.st_mode & 0o777) == 0o700, "scratch-not-0700", f"{path} {oct(st.st_mode & 0o777)}")
    require(not any(path.iterdir()), "scratch-not-fresh", str(path))
    for root in frozen_paths:
        if _path_within(path, root):
            raise SnapshotRefusal("scratch-inside-frozen-image", f"{path} under {root}")
    resolved = str(path.resolve())
    owner = None
    for active in _ACTIVE_SCRATCH:
        if resolved == active:
            owner = "active"
            break
    if owner is None:
        prior = _SCRATCH_OWNERS.get(resolved)
        if prior is not None and prior != (worker_id or "default"):
            raise SnapshotRefusal("shared-temp-dir", f"{path} owned by {prior}")
    if resolved in _ACTIVE_SCRATCH:
        raise SnapshotRefusal("shared-temp-dir", str(path))


def create_fresh_scratch(
    parent: Path,
    *,
    worker_id: str | None,
    frozen_paths: Iterable[Path],
) -> Path:
    for root in frozen_paths:
        if _path_within(parent, root):
            raise SnapshotRefusal("temp-inside-frozen-image", f"{parent} under {root}")
    parent.mkdir(parents=True, exist_ok=True)
    label = re.sub(r"[^A-Za-z0-9_.-]", "_", worker_id or "default")
    path = Path(tempfile.mkdtemp(prefix=f"mathsnap-{label}-", dir=str(parent)))
    os.chmod(path, 0o700)
    _validate_scratch_dir(path, worker_id=worker_id, frozen_paths=frozen_paths)
    resolved = str(path.resolve())
    _ACTIVE_SCRATCH.add(resolved)
    _SCRATCH_OWNERS[resolved] = worker_id or "default"
    return path


def purge_scratch(path: Path, *, worker_id: str | None) -> None:
    resolved = str(path.resolve()) if path.exists() else str(path)
    _ = worker_id
    shutil.rmtree(path, ignore_errors=True)
    _ACTIVE_SCRATCH.discard(resolved)


def check_environment(
    env: Mapping[str, str],
    prohibited_vars: Iterable[str],
    tokens: Iterable[str],
) -> None:
    for name in prohibited_vars:
        value = env.get(name)
        if value not in (None, ""):
            raise SnapshotRefusal("prohibited-env", name)
    for name, value in env.items():
        text = str(value).lower()
        for token in tokens:
            if token and token.lower() in text:
                raise SnapshotRefusal("prohibited-env-value-token", f"{name}:{token}")


def check_open_fd_set(open_fds: Iterable[int], allowed: Iterable[int] = (0, 1, 2)) -> None:
    allowed_set = set(int(x) for x in allowed)
    for fd in open_fds:
        require(isinstance(fd, int) and not isinstance(fd, bool), "bad-fd-value", str(fd))
        if fd not in allowed_set:
            raise SnapshotRefusal("inherited-fd", f"fd={fd}")


class SnapshotStore:
    """Content-addressed immutable snapshot store with a fail-closed trust fence."""

    def __init__(
        self,
        root: Path,
        *,
        policy_path: Path | None = None,
        repo_root: Path | None = None,
    ) -> None:
        self.root = Path(root)
        self.repo_root = Path(repo_root) if repo_root is not None else ROOT_DEFAULT
        self.policy_path = Path(policy_path) if policy_path is not None else self.repo_root / POLICY_REL
        self.policy = load_json_file(self.policy_path, "policy-missing")
        self._validate_policy()
        sources = self.policy.get("prohibited_sources", {})
        accel_rel = sources.get("acceleration_policy")
        require(isinstance(accel_rel, str) and accel_rel, "policy-prohibited-source")
        self.accel_policy = load_json_file(self.repo_root / accel_rel, "acceleration-policy-missing")
        self.prohibited = Prohibited(
            self.accel_policy,
            extra_tokens=self.policy.get("isolation", {}).get("extra_prohibited_value_tokens", []),
        )
        self._verify_theorem_table(sources)
        self.layers = list(self.policy["layers"])
        self._pins_cache: dict[str, dict[str, Any]] = {}

    # -- policy -------------------------------------------------------------

    def _validate_policy(self) -> None:
        policy = self.policy
        require(isinstance(policy, dict), "policy-schema")
        require(
            policy.get("protocol") == "tekmerion-math-state-snapshot-policy",
            "policy-protocol",
        )
        require(policy.get("version") == 1, "policy-version")
        require(policy.get("schema") == "tekmerion.math-state-snapshot-policy/v1", "policy-schema-id")
        layers = policy.get("layers")
        expected = [
            "foundational",
            "semantic",
            "structural",
            "relational",
            "algebraic",
            "dsfb",
            "mathematical-knowledge",
            "construction",
            "adjudication",
        ]
        require(isinstance(layers, list) and layers == expected, "policy-layers")
        tiers = policy.get("tier_policy")
        require(isinstance(tiers, dict), "policy-tier-policy")
        for tier in ("development", "production", "admitted", "reserve", "sealed"):
            require(isinstance(tiers.get(tier), dict), "policy-tier-missing", tier)
        fc = policy.get("firing_control")
        require(
            isinstance(fc, dict)
            and isinstance(fc.get("period_restores"), int)
            and fc["period_restores"] >= 1,
            "policy-firing-control",
        )
        require(policy.get("max_evidence_blob_bytes") == 8 * 1024 * 1024, "policy-blob-limit")

    def _verify_theorem_table(self, sources: Mapping[str, Any]) -> None:
        rel = sources.get("prohibited_theorem_name_source")
        require(isinstance(rel, str) and rel, "policy-theorem-source-missing")
        path = self.repo_root / rel
        require(path.is_file(), "prohibited-theorem-source-missing", str(path))
        names = []
        for line in path.read_text(encoding="utf-8").splitlines():
            if line.startswith("thm="):
                names.append(line[len("thm=") :].split(" ", 1)[0])
        require(
            sorted(names) == sorted(self.prohibited.theorem_names)
            and len(names) == len(set(names)),
            "prohibited-theorem-table-mismatch",
            f"source={len(names)} policy={len(self.prohibited.theorem_names)}",
        )

    # -- image pins ---------------------------------------------------------

    def image_pins(self, arch: str) -> dict[str, Any]:
        require(arch in ("arm", "x86"), "unsupported-arch", str(arch))
        if arch in self._pins_cache:
            return self._pins_cache[arch]
        sources = self.policy["prohibited_sources"]
        meta_rel = str(sources["sealed_clean_meta"]).format(arch=arch)
        manifest_rel = str(sources["sealed_clean_manifest"]).format(arch=arch)
        meta_path = self.repo_root / meta_rel
        manifest_path = self.repo_root / manifest_rel
        require(meta_path.is_file(), "sealed-clean-meta-missing", str(meta_path))
        require(manifest_path.is_file(), "sealed-clean-manifest-missing", str(manifest_path))
        meta_text = meta_path.read_text(encoding="utf-8")
        manifest_match = re.search(r'expected_manifest_sha256\s*=\s*"([0-9a-f]{64})"', meta_text)
        freeze_match = re.search(r'freeze_digest\s*=\s*"([0-9a-f]{64})"', meta_text)
        require(manifest_match is not None, "image-pin-parse", "expected_manifest_sha256")
        require(freeze_match is not None, "image-pin-parse", "freeze_digest")
        expected_manifest_sha = manifest_match.group(1)
        expected_freeze = freeze_match.group(1)
        raw = manifest_path.read_bytes()
        actual_manifest_sha = sha256_bytes(raw)
        require(
            actual_manifest_sha == expected_manifest_sha,
            "image-manifest-pin-mismatch",
            f"actual={actual_manifest_sha} pinned={expected_manifest_sha}",
        )
        manifest = strict_json_loads(raw.decode("utf-8"))
        require(isinstance(manifest, dict), "manifest-schema")
        body = dict(manifest)
        body.pop("freeze_digest", None)
        computed_freeze = sha256_bytes(canonical_json_bytes(body))
        require(
            computed_freeze == expected_freeze == manifest.get("freeze_digest"),
            "image-freeze-pin-mismatch",
            f"computed={computed_freeze} pinned={expected_freeze}",
        )
        pinned_build_inputs = {
            "arch": arch,
            "allowlist_sha256": manifest.get("allowlist_sha256"),
            "toolchain": manifest.get("toolchain"),
            "external_inputs_sha256": sha256_bytes(
                canonical_json_bytes(manifest.get("external_inputs", []))
            ),
            "dependency_closure_sha256": sha256_bytes(
                canonical_json_bytes(manifest.get("dependency_closure", {}))
            ),
            "construction": manifest.get("construction", {}),
        }
        pins = {
            "arch": arch,
            "manifest_sha256": expected_manifest_sha,
            "image_freeze_digest": expected_freeze,
            "allowlist_sha256": manifest.get("allowlist_sha256"),
            "build_inputs": pinned_build_inputs,
            "build_inputs_digest": sha256_bytes(
                canonical_json_bytes(pinned_build_inputs)
            ),
            "meta_path": str(meta_path.relative_to(self.repo_root)),
            "manifest_path": str(manifest_path.relative_to(self.repo_root)),
        }
        self._pins_cache[arch] = pins
        return pins

    # -- validation helpers -------------------------------------------------

    def _validate_layer_content(self, layer: str, content: Any) -> dict[str, Any]:
        require(isinstance(content, dict), "layer-schema", layer)
        require(set(content) == LAYER_KEYS, "layer-keys", f"{layer}: {sorted(content)}")
        require(content.get("schema") == LAYER_SCHEMA, "layer-schema-id", layer)
        require(content.get("layer") == layer, "layer-name-mismatch", f"{layer} != {content.get('layer')}")
        require(isinstance(content.get("entries"), dict), "layer-entries-schema", layer)
        requires = content.get("requires")
        require(isinstance(requires, dict), "layer-requires-schema", layer)
        require(set(requires) == REQUIRES_KEYS, "layer-requires-keys", layer)
        for key in ("assumptions", "dependencies"):
            values = requires.get(key)
            require(
                isinstance(values, list) and all(isinstance(v, str) and v for v in values),
                "layer-requires-values",
                f"{layer}.{key}",
            )
            require(len(values) == len(set(values)), "layer-requires-duplicate", f"{layer}.{key}")
        self.prohibited.check_object(content, f"layer:{layer}", provenance=False)
        check_forbidden_flags(content, f"layer:{layer}")
        return content

    def normalize_layer_content(self, layer: str, content: Any, *, from_entries: bool = False) -> dict[str, Any]:
        if from_entries:
            require(isinstance(content, Mapping), "layer-input-schema", layer)
            if set(content) == LAYER_KEYS:
                body = copy.deepcopy(dict(content))
            elif set(content) <= {"entries", "requires"} and "entries" in content:
                body = {
                    "schema": LAYER_SCHEMA,
                    "layer": layer,
                    "entries": copy.deepcopy(content["entries"]),
                    "requires": copy.deepcopy(
                        content.get("requires", {"assumptions": [], "dependencies": []})
                    ),
                }
            else:
                body = {
                    "schema": LAYER_SCHEMA,
                    "layer": layer,
                    "entries": copy.deepcopy(dict(content)),
                    "requires": {"assumptions": [], "dependencies": []},
                }
        else:
            body = copy.deepcopy(content)
        require(isinstance(body, dict), "layer-schema", layer)
        if "requires" in body and isinstance(body.get("requires"), dict):
            for key in ("assumptions", "dependencies"):
                values = body["requires"].get(key, [])
                require(
                    isinstance(values, list) and all(isinstance(v, str) and v for v in values),
                    "layer-requires-values",
                    f"{layer}.{key}",
                )
                body["requires"][key] = sorted(set(values))
        return self._validate_layer_content(layer, body)

    def _validate_semantic_context(self, value: Any) -> dict[str, Any]:
        require(isinstance(value, dict) and set(value) == {"id", "digest"}, "semantic-context-schema")
        require(isinstance(value.get("id"), str) and value["id"], "semantic-context-id")
        require_hex64(value.get("digest"), "semantic-context-digest")
        self.prohibited.check_object(value, "semantic-context", provenance=False)
        return copy.deepcopy(value)

    def _validate_knowledge_policy(self, value: Any) -> dict[str, Any]:
        require(
            isinstance(value, dict) and set(value) == {"mode", "policy_digest"},
            "knowledge-policy-schema",
        )
        require(value.get("mode") in ("development", "production", "sealed"), "knowledge-policy-mode")
        require_hex64(value.get("policy_digest"), "knowledge-policy-digest")
        self.prohibited.check_object(value, "knowledge-policy", provenance=True)
        return copy.deepcopy(value)

    def _validate_tier_scope(
        self,
        value: Any,
        *,
        knowledge_policy: Mapping[str, Any],
    ) -> dict[str, Any]:
        require(isinstance(value, dict) and set(value) == TIER_SCOPE_KEYS, "tier-scope-schema")
        tier = value.get("tier")
        require(isinstance(tier, str) and tier in self.policy["tier_policy"], "tier-unknown", str(tier))
        tier_spec = self.policy["tier_policy"][tier]
        mode = tier_spec.get("knowledge_policy_mode")
        require(
            knowledge_policy.get("mode") == mode,
            "knowledge-policy-mode-mismatch",
            f"tier={tier} mode={knowledge_policy.get('mode')} expected={mode}",
        )
        store_scope = value.get("store_scope")
        require(store_scope in ("persisted", "ephemeral-same-run"), "tier-store-scope")
        for field in ("trusted_run_id", "task_id", "worker_id"):
            item = value.get(field)
            require(item is None or (isinstance(item, str) and item), "tier-scope-field", field)
        if tier_spec.get("require_same_trusted_run") is True:
            require(store_scope == "ephemeral-same-run", "persisted-snapshot-refused-for-tier", tier)
            for field in ("trusted_run_id", "task_id", "worker_id"):
                require(value.get(field) is not None, "tier-scope-required", f"{tier}.{field}")
        self.prohibited.check_object(value, "tier-scope", provenance=False)
        return copy.deepcopy(value)

    def _validate_witness(self, witness: Any) -> dict[str, Any]:
        require(isinstance(witness, dict), "creation-witness-schema")
        require(witness.get("protocol") == WITNESS_PROTOCOL, "creation-witness-protocol")
        require(witness.get("version") == WITNESS_VERSION, "creation-witness-version")
        creation_policy = self.policy["creation"]
        require(
            witness.get("source") in creation_policy["permitted_sources"],
            "creation-source-refused",
            str(witness.get("source")),
        )
        arch = witness.get("arch")
        require(arch in ("arm", "x86"), "creation-arch", str(arch))
        for field in creation_policy["required_hex_fields"]:
            require_hex64(witness.get(field), "creation-witness-hex", field)
        for flag in creation_policy["required_forbidden_false_flags"]:
            require(witness.get(flag) is False, "creation-witness-flag", flag)
        check_forbidden_flags(witness, "creation-witness")
        pins = self.image_pins(arch)
        require(
            witness.get("manifest_sha256") == pins["manifest_sha256"],
            "creation-image-pin-mismatch",
            f"manifest got={witness.get('manifest_sha256')} pinned={pins['manifest_sha256']}",
        )
        require(
            witness.get("image_freeze_digest") == pins["image_freeze_digest"],
            "creation-image-pin-mismatch",
            f"freeze got={witness.get('image_freeze_digest')} pinned={pins['image_freeze_digest']}",
        )
        require("build_inputs" in witness, "creation-build-inputs-missing")
        recomputed = sha256_bytes(canonical_json_bytes(witness["build_inputs"]))
        require(
            recomputed == witness["build_inputs_digest"],
            "creation-build-inputs-digest-mismatch",
            f"computed={recomputed}",
        )
        require(
            witness["build_inputs"] == pins["build_inputs"]
            and witness["build_inputs_digest"] == pins["build_inputs_digest"],
            "creation-build-inputs-pin-mismatch",
            f"got={witness['build_inputs_digest']} pinned={pins['build_inputs_digest']}",
        )
        validate_fingerprint(witness.get("kernel_fingerprint"))
        # build_inputs is pinned byte-equivalent to the committed image
        # manifest's construction/toolchain/external-input summary above (it
        # contains the standard false construction flags), so scan the rest of
        # the witness for prohibited names/tokens and flag-scan build_inputs.
        self.prohibited.check_object(
            {key: value for key, value in witness.items() if key != "build_inputs"},
            "creation-witness",
            provenance=False,
        )
        check_forbidden_flags(witness.get("build_inputs"), "creation-witness.build_inputs")
        return copy.deepcopy(witness)

    def _validate_declarations(
        self,
        manifest_layers: Mapping[str, Any],
        assumptions: Any,
        dependencies: Any,
        layer_contents: Mapping[str, dict[str, Any]],
    ) -> None:
        norm_assumptions = normalize_assumptions(assumptions)
        norm_dependencies = normalize_dependencies(dependencies)
        require(norm_assumptions == assumptions, "assumption-order-or-shape", "not normalized")
        require(norm_dependencies == dependencies, "dependency-order-or-shape", "not normalized")
        assumption_names = {item["name"] for item in norm_assumptions}
        dependency_ids = {item["id"] for item in norm_dependencies}
        for layer in self.layers:
            requires = layer_contents[layer]["requires"]
            for name in requires["assumptions"]:
                require(
                    name in assumption_names,
                    "layer-requires-missing-assumption",
                    f"{layer}:{name}",
                )
            for dep_id in requires["dependencies"]:
                require(
                    dep_id in dependency_ids,
                    "layer-requires-missing-dependency",
                    f"{layer}:{dep_id}",
                )
        require(set(layer_contents) == set(self.layers), "layer-set", str(sorted(layer_contents)))
        require(set(manifest_layers) == set(self.layers), "layer-set", str(sorted(manifest_layers)))

    def _validate_manifest_shape(self, manifest: Any) -> dict[str, Any]:
        require(isinstance(manifest, dict), "snapshot-schema")
        require(set(manifest) == MANIFEST_KEYS, "snapshot-keys", str(sorted(manifest)))
        require(manifest.get("protocol") == SNAPSHOT_PROTOCOL, "snapshot-protocol")
        require(manifest.get("version") == SNAPSHOT_VERSION, "snapshot-version")
        require(manifest.get("schema") == SNAPSHOT_SCHEMA, "snapshot-schema-id")
        parent = manifest.get("parent")
        require(parent is None or (isinstance(parent, str) and HEX64_RE.match(parent)), "snapshot-parent")
        layers = manifest.get("layers")
        require(isinstance(layers, dict) and set(layers) == set(self.layers), "snapshot-layers")
        for name in self.layers:
            ref = layers[name]
            require(isinstance(ref, dict) and set(ref) == {"digest", "schema", "bytes"}, "layer-ref-schema", name)
            require(ref.get("schema") == LAYER_SCHEMA, "layer-ref-schema-id", name)
            require_hex64(ref.get("digest"), "layer-ref-digest", name)
            require(
                isinstance(ref.get("bytes"), int) and not isinstance(ref.get("bytes"), bool) and ref["bytes"] >= 2,
                "layer-ref-bytes",
                name,
            )
        semantic_context = self._validate_semantic_context(manifest.get("semantic_context"))
        knowledge_policy = self._validate_knowledge_policy(manifest.get("knowledge_policy"))
        tier_scope = self._validate_tier_scope(
            manifest.get("tier_scope"), knowledge_policy=knowledge_policy
        )
        assumptions = normalize_assumptions(manifest.get("assumptions"))
        dependencies = normalize_dependencies(manifest.get("dependencies"))
        require(assumptions == manifest.get("assumptions"), "assumption-order", "not sorted")
        require(dependencies == manifest.get("dependencies"), "dependency-order", "not sorted")
        creation = manifest.get("creation")
        require(isinstance(creation, dict) and set(creation) == CREATION_KEYS, "creation-record-schema")
        witness = self._validate_witness(creation.get("witness"))
        require(
            creation.get("witness_digest") == sha256_bytes(canonical_json_bytes(witness)),
            "creation-witness-digest-mismatch",
        )
        for field in (
            "source",
            "arch",
            "manifest_sha256",
            "image_freeze_digest",
            "build_inputs_digest",
            "kernel_fingerprint",
        ):
            require(
                creation.get(field) == witness.get(field),
                "creation-field-mismatch",
                field,
            )
        validate_fingerprint(creation.get("kernel_fingerprint"))
        scan_creation = {
            key: value for key, value in creation.items() if key != "witness"
        }
        scan_witness = {
            key: value
            for key, value in creation["witness"].items()
            if key != "build_inputs"
        }
        scan_creation["witness"] = scan_witness
        self.prohibited.check_object(scan_creation, "creation", provenance=False)
        check_forbidden_flags(creation, "creation")
        _ = semantic_context, tier_scope
        return manifest

    # -- object store -------------------------------------------------------

    def _objects_dir(self) -> Path:
        return self.root / "objects"

    def _snapshots_dir(self) -> Path:
        return self.root / "snapshots"

    def _transitions_dir(self) -> Path:
        return self.root / "transitions"

    def _write_layer(self, content: dict[str, Any], layer: str) -> tuple[str, bytes, dict[str, Any]]:
        body = self.normalize_layer_content(layer, content)
        raw = canonical_json_bytes(body)
        digest = sha256_bytes(raw)
        write_immutable(self._objects_dir() / f"{digest}.json", raw)
        return digest, raw, body

    def _load_layer_by_digest(self, digest: str, layer: str | None = None) -> tuple[dict[str, Any], bytes]:
        require_hex64(digest, "layer-digest")
        path = self._objects_dir() / f"{digest}.json"
        raw = read_immutable(path, digest, "layer-object")
        obj = decode_canonical(raw, "layer-object")
        require(isinstance(obj, dict), "layer-schema")
        require(obj.get("schema") == LAYER_SCHEMA, "layer-schema-id")
        obj_layer = obj.get("layer")
        require(isinstance(obj_layer, str) and obj_layer in self.layers, "layer-name", str(obj_layer))
        if layer is not None:
            require(obj_layer == layer, "layer-name-mismatch", f"{layer} != {obj_layer}")
        self._validate_layer_content(obj_layer, obj)
        return obj, raw

    def _layer_ref(self, digest: str, raw: bytes) -> dict[str, Any]:
        return {"digest": digest, "schema": LAYER_SCHEMA, "bytes": len(raw)}

    def _load_snapshot_manifest(self, digest: str) -> dict[str, Any]:
        require_hex64(digest, "snapshot-digest")
        path = self._snapshots_dir() / f"{digest}.json"
        raw = read_immutable(path, digest, "snapshot")
        obj = decode_canonical(raw, "snapshot")
        self._validate_manifest_shape(obj)
        return obj

    def _load_transition(self, digest: str) -> dict[str, Any]:
        path = self._transitions_dir() / f"{digest}.json"
        require(path.is_file(), "transition-missing", str(path))
        st = os.lstat(path)
        require(stat.S_ISREG(st.st_mode), "transition-not-regular", str(path))
        require(st.st_mode & 0o222 == 0, "transition-writable", str(path))
        raw = path.read_bytes()
        obj = decode_canonical(raw, "transition")
        require(isinstance(obj, dict), "transition-schema")
        require(obj.get("protocol") == TRANSITION_PROTOCOL, "transition-protocol")
        require(obj.get("version") == TRANSITION_VERSION, "transition-version")
        require(obj.get("schema") == TRANSITION_SCHEMA, "transition-schema-id")
        require(obj.get("snapshot_digest") == digest, "transition-digest-mismatch")
        kind = obj.get("kind")
        require(kind in ("create", "branch", "rollback", "merge"), "transition-kind", str(kind))
        require(isinstance(obj.get("rule"), str) and obj["rule"], "transition-rule")
        require(obj.get("before") is None or isinstance(obj.get("before"), str), "transition-before")
        inputs = obj.get("inputs")
        require(
            isinstance(inputs, list)
            and all(isinstance(item, str) and HEX64_RE.match(item) for item in inputs),
            "transition-inputs",
        )
        common = {
            "protocol",
            "version",
            "schema",
            "snapshot_digest",
            "kind",
            "rule",
            "before",
            "inputs",
        }
        if kind == "create":
            require(set(obj) == common, "transition-keys", "create")
            require(obj["rule"] == "create-root/v1", "transition-rule-mismatch")
            require(obj["before"] is None and inputs == [], "transition-create-shape")
        elif kind == "branch":
            require(
                set(obj) == common | {"layer_replaced", "assumptions", "dependencies"},
                "transition-keys",
                "branch",
            )
            require(obj["rule"] == "branch-replace-layers/v1", "transition-rule-mismatch")
            require(isinstance(obj["layer_replaced"], dict) and obj["layer_replaced"], "transition-layer-replaced")
            require(set(obj["layer_replaced"]) <= set(self.layers), "transition-layer-name")
            for name, value in obj["layer_replaced"].items():
                require_hex64(value, "transition-layer-digest", name)
            require(len(inputs) == 1, "transition-branch-inputs")
            require(obj["before"] == inputs[0], "transition-branch-before")
            normalize_assumptions(obj["assumptions"])
            normalize_dependencies(obj["dependencies"])
        elif kind == "rollback":
            require(
                set(obj) == common | {"ancestor", "assumptions", "dependencies"},
                "transition-keys",
                "rollback",
            )
            require(obj["rule"] == "rollback-to-ancestor/v1", "transition-rule-mismatch")
            require_hex64(obj["ancestor"], "transition-ancestor")
            require(len(inputs) == 2 and inputs[1] == obj["ancestor"], "transition-rollback-inputs")
            require(obj["before"] == inputs[0], "transition-rollback-before")
            normalize_assumptions(obj["assumptions"])
            normalize_dependencies(obj["dependencies"])
        else:
            require(set(obj) == common, "transition-keys", "merge")
            require(obj["rule"] == "three-way-entry-merge/v1", "transition-rule-mismatch")
            require(len(inputs) == 3, "transition-merge-inputs")
            require(obj["before"] == inputs[1], "transition-merge-before")
        self.prohibited.check_object(obj, "transition", provenance=False)
        return obj

    def _manifest(
        self,
        *,
        parent: str | None,
        layers: Mapping[str, Any],
        semantic_context: Mapping[str, Any],
        knowledge_policy: Mapping[str, Any],
        tier_scope: Mapping[str, Any],
        assumptions: list[dict[str, str]],
        dependencies: list[dict[str, str]],
        creation: Mapping[str, Any],
    ) -> dict[str, Any]:
        return {
            "protocol": SNAPSHOT_PROTOCOL,
            "version": SNAPSHOT_VERSION,
            "schema": SNAPSHOT_SCHEMA,
            "parent": parent,
            "layers": {name: dict(layers[name]) for name in sorted(layers)},
            "semantic_context": copy.deepcopy(dict(semantic_context)),
            "knowledge_policy": copy.deepcopy(dict(knowledge_policy)),
            "tier_scope": copy.deepcopy(dict(tier_scope)),
            "assumptions": copy.deepcopy(assumptions),
            "dependencies": copy.deepcopy(dependencies),
            "creation": copy.deepcopy(dict(creation)),
        }

    def _write_snapshot(
        self,
        manifest: dict[str, Any],
        transition: dict[str, Any],
    ) -> str:
        require(manifest.get("assumptions") == normalize_assumptions(manifest.get("assumptions")),
                "assumption-normalization")
        require(manifest.get("dependencies") == normalize_dependencies(manifest.get("dependencies")),
                "dependency-normalization")
        self._validate_manifest_shape(manifest)
        manifest_digest = sha256_bytes(canonical_json_bytes(manifest))
        write_immutable(self._snapshots_dir() / f"{manifest_digest}.json", canonical_json_bytes(manifest))
        transition = dict(transition)
        transition["snapshot_digest"] = manifest_digest
        write_immutable(
            self._transitions_dir() / f"{manifest_digest}.json",
            canonical_json_bytes(transition),
        )
        return manifest_digest

    # -- creation / branch / rollback / merge -------------------------------

    def create_snapshot(
        self,
        layers: Mapping[str, Any],
        *,
        witness: Mapping[str, Any],
        semantic_context: Mapping[str, Any],
        knowledge_policy: Mapping[str, Any],
        tier_scope: Mapping[str, Any],
        assumptions: Iterable[Any] = (),
        dependencies: Iterable[Any] = (),
    ) -> dict[str, Any]:
        require(set(layers) == set(self.layers), "layer-set", str(sorted(layers)))
        validated_witness = self._validate_witness(dict(witness))
        semantic_context_v = self._validate_semantic_context(dict(semantic_context))
        knowledge_policy_v = self._validate_knowledge_policy(dict(knowledge_policy))
        tier_scope_v = self._validate_tier_scope(
            dict(tier_scope), knowledge_policy=knowledge_policy_v
        )
        norm_assumptions = normalize_assumptions(list(assumptions))
        norm_dependencies = normalize_dependencies(list(dependencies))
        layer_contents: dict[str, dict[str, Any]] = {}
        layer_raws: dict[str, bytes] = {}
        layer_digests: dict[str, str] = {}
        layer_refs: dict[str, dict[str, Any]] = {}
        for name in self.layers:
            body = self.normalize_layer_content(name, layers[name])
            raw = canonical_json_bytes(body)
            digest = sha256_bytes(raw)
            layer_contents[name] = body
            layer_raws[name] = raw
            layer_digests[name] = digest
            layer_refs[name] = self._layer_ref(digest, raw)
        fingerprint = validated_witness["kernel_fingerprint"]
        foundational_fp = layer_contents["foundational"]["entries"].get("kernel_fingerprint")
        require(
            foundational_fp is not None,
            "foundational-fingerprint-missing",
            "foundational layer entries must record kernel_fingerprint",
        )
        require(
            foundational_fp == fingerprint,
            "foundational-fingerprint-mismatch",
        )
        computed_state_digest = initial_state_digest(
            layer_contents, norm_assumptions, norm_dependencies
        )
        require(
            validated_witness.get("state_digest") == computed_state_digest,
            "creation-state-digest-mismatch",
            f"witness={validated_witness.get('state_digest')} computed={computed_state_digest}",
        )
        self._validate_declarations(layer_refs, norm_assumptions, norm_dependencies, layer_contents)
        for name in self.layers:
            write_immutable(self._objects_dir() / f"{layer_digests[name]}.json", layer_raws[name])
        creation = {
            "source": validated_witness["source"],
            "arch": validated_witness["arch"],
            "manifest_sha256": validated_witness["manifest_sha256"],
            "image_freeze_digest": validated_witness["image_freeze_digest"],
            "build_inputs_digest": validated_witness["build_inputs_digest"],
            "kernel_fingerprint": copy.deepcopy(validated_witness["kernel_fingerprint"]),
            "witness": validated_witness,
            "witness_digest": sha256_bytes(canonical_json_bytes(validated_witness)),
        }
        manifest = self._manifest(
            parent=None,
            layers=layer_refs,
            semantic_context=semantic_context_v,
            knowledge_policy=knowledge_policy_v,
            tier_scope=tier_scope_v,
            assumptions=norm_assumptions,
            dependencies=norm_dependencies,
            creation=creation,
        )
        transition = {
            "protocol": TRANSITION_PROTOCOL,
            "version": TRANSITION_VERSION,
            "schema": TRANSITION_SCHEMA,
            "kind": "create",
            "rule": "create-root/v1",
            "before": None,
            "inputs": [],
        }
        digest = self._write_snapshot(manifest, transition)
        return {
            "snapshot_digest": digest,
            "manifest": manifest,
            "layer_digests": {name: layer_refs[name]["digest"] for name in self.layers},
        }

    def branch_snapshot(
        self,
        parent_digest: str,
        *,
        layer_changes: Mapping[str, Any] | None = None,
        assumptions: Iterable[Any] | None = None,
        dependencies: Iterable[Any] | None = None,
    ) -> dict[str, Any]:
        parent_verified = self.verify_snapshot(parent_digest)
        parent_manifest = parent_verified["manifest"]
        changes = dict(layer_changes or {})
        require(changes, "branch-empty-changes", "at least one layer must change")
        require(set(changes) <= set(self.layers), "branch-layer-name", str(sorted(changes)))
        layer_refs = {name: dict(parent_manifest["layers"][name]) for name in self.layers}
        layer_contents: dict[str, dict[str, Any]] = {}
        for name in self.layers:
            content, _raw = self._load_layer_by_digest(parent_manifest["layers"][name]["digest"], name)
            layer_contents[name] = content
        new_assumptions = (
            normalize_assumptions(list(assumptions))
            if assumptions is not None
            else copy.deepcopy(parent_manifest["assumptions"])
        )
        new_dependencies = (
            normalize_dependencies(list(dependencies))
            if dependencies is not None
            else copy.deepcopy(parent_manifest["dependencies"])
        )
        layer_replaced: dict[str, str] = {}
        for name, content in changes.items():
            body = self.normalize_layer_content(name, content, from_entries=True)
            digest, raw, body = self._write_layer(body, name)
            layer_refs[name] = self._layer_ref(digest, raw)
            layer_contents[name] = body
            layer_replaced[name] = digest
        require(layer_replaced, "branch-empty-changes")
        self._validate_declarations(layer_refs, new_assumptions, new_dependencies, layer_contents)
        manifest = self._manifest(
            parent=parent_digest,
            layers=layer_refs,
            semantic_context=parent_manifest["semantic_context"],
            knowledge_policy=parent_manifest["knowledge_policy"],
            tier_scope=parent_manifest["tier_scope"],
            assumptions=new_assumptions,
            dependencies=new_dependencies,
            creation=parent_manifest["creation"],
        )
        transition = {
            "protocol": TRANSITION_PROTOCOL,
            "version": TRANSITION_VERSION,
            "schema": TRANSITION_SCHEMA,
            "kind": "branch",
            "rule": "branch-replace-layers/v1",
            "before": parent_digest,
            "inputs": [parent_digest],
            "layer_replaced": layer_replaced,
            "assumptions": new_assumptions,
            "dependencies": new_dependencies,
        }
        digest = self._write_snapshot(manifest, transition)
        return {
            "snapshot_digest": digest,
            "manifest": manifest,
            "layer_digests": {name: layer_refs[name]["digest"] for name in self.layers},
            "changed_layers": sorted(layer_replaced),
        }

    def fork_snapshot(self, parent_digest: str, **kwargs: Any) -> dict[str, Any]:
        """Alias for branch_snapshot: a cheap child sharing unchanged layers."""
        return self.branch_snapshot(parent_digest, **kwargs)

    def rollback(
        self,
        current_digest: str,
        ancestor_digest: str,
    ) -> dict[str, Any]:
        current = self.verify_snapshot(current_digest)
        ancestor = self.verify_snapshot(ancestor_digest)
        current_manifest = current["manifest"]
        ancestor_manifest = ancestor["manifest"]
        require(
            self._is_ancestor_explicit(current_digest, ancestor_digest),
            "rollback-not-ancestor",
            f"{ancestor_digest} is not an ancestor of {current_digest}",
        )
        require(
            current_manifest["creation"] == ancestor_manifest["creation"],
            "rollback-creation-mismatch",
        )
        assumptions = copy.deepcopy(ancestor_manifest["assumptions"])
        dependencies = copy.deepcopy(ancestor_manifest["dependencies"])
        layer_refs = {name: dict(ancestor_manifest["layers"][name]) for name in self.layers}
        layer_contents = dict(ancestor["layers"])
        self._validate_declarations(layer_refs, assumptions, dependencies, layer_contents)
        manifest = self._manifest(
            parent=current_digest,
            layers=layer_refs,
            semantic_context=current_manifest["semantic_context"],
            knowledge_policy=current_manifest["knowledge_policy"],
            tier_scope=current_manifest["tier_scope"],
            assumptions=assumptions,
            dependencies=dependencies,
            creation=current_manifest["creation"],
        )
        transition = {
            "protocol": TRANSITION_PROTOCOL,
            "version": TRANSITION_VERSION,
            "schema": TRANSITION_SCHEMA,
            "kind": "rollback",
            "rule": "rollback-to-ancestor/v1",
            "before": current_digest,
            "inputs": [current_digest, ancestor_digest],
            "ancestor": ancestor_digest,
            "assumptions": assumptions,
            "dependencies": dependencies,
        }
        digest = self._write_snapshot(manifest, transition)
        return {
            "snapshot_digest": digest,
            "manifest": manifest,
            "layer_digests": {name: layer_refs[name]["digest"] for name in self.layers},
        }

    def _merge_value(self, base: Any, left: Any, right: Any, path: str) -> Any:
        if left == right:
            return copy.deepcopy(left) if left is not SENTINEL else SENTINEL
        if left is SENTINEL and base is SENTINEL:
            return right if right is SENTINEL else copy.deepcopy(right)
        if right is SENTINEL and base is SENTINEL:
            return left if left is SENTINEL else copy.deepcopy(left)
        if left is not SENTINEL and base is not SENTINEL and left == base:
            return copy.deepcopy(right) if right is not SENTINEL else SENTINEL
        if right is not SENTINEL and base is not SENTINEL and right == base:
            return copy.deepcopy(left) if left is not SENTINEL else SENTINEL
        if (
            isinstance(base, dict)
            and isinstance(left, dict)
            and isinstance(right, dict)
        ):
            keys = sorted(set(base) | set(left) | set(right))
            out: dict[str, Any] = {}
            for key in keys:
                merged = self._merge_value(
                    base.get(key, SENTINEL),
                    left.get(key, SENTINEL),
                    right.get(key, SENTINEL),
                    f"{path}.{key}",
                )
                if merged is not SENTINEL:
                    out[key] = merged
            return out
        raise SnapshotRefusal("merge-conflict", path)

    def _merge_string_set(
        self,
        base_values: list[str],
        left_values: list[str],
        right_values: list[str],
    ) -> list[str]:
        base = set(base_values)
        left = set(left_values)
        right = set(right_values)
        out: list[str] = []
        for item in sorted(base | left | right):
            b = item in base
            l = item in left
            r = item in right
            if l == r:
                present = l
            elif l == b:
                present = r
            elif r == b:
                present = l
            else:
                # Present/absent booleans make this branch unreachable, but
                # keep the fail-closed shape explicit.
                raise SnapshotRefusal("merge-requires-conflict", item)
            if present:
                out.append(item)
        return out

    def _merge_named(
        self,
        base_items: list[dict[str, str]],
        left_items: list[dict[str, str]],
        right_items: list[dict[str, str]],
        key: str,
        reason: str,
    ) -> list[dict[str, str]]:
        base = {item[key]: item for item in base_items}
        left = {item[key]: item for item in left_items}
        right = {item[key]: item for item in right_items}
        out: list[dict[str, str]] = []
        for name in sorted(set(base) | set(left) | set(right)):
            b = base.get(name, SENTINEL)
            l = left.get(name, SENTINEL)
            r = right.get(name, SENTINEL)
            if l == r:
                chosen = l
            elif l == b:
                chosen = r
            elif r == b:
                chosen = l
            else:
                raise SnapshotRefusal(reason, name)
            if chosen is not SENTINEL and chosen is not None:
                out.append(copy.deepcopy(chosen))
        return out

    def _merge_states(
        self,
        base_digest: str,
        base_manifest: Mapping[str, Any],
        base_layers: Mapping[str, dict[str, Any]],
        left_digest: str,
        left_manifest: Mapping[str, Any],
        left_layers: Mapping[str, dict[str, Any]],
        right_digest: str,
        right_manifest: Mapping[str, Any],
        right_layers: Mapping[str, dict[str, Any]],
    ) -> tuple[dict[str, Any], dict[str, dict[str, Any]]]:
        _ = base_digest, left_digest, right_digest
        for field, reason in (
            ("semantic_context", "merge-cross-policy"),
            ("knowledge_policy", "merge-cross-policy"),
            ("tier_scope", "merge-cross-task"),
            ("creation", "merge-incompatible-creation"),
        ):
            require(
                base_manifest[field] == left_manifest[field] == right_manifest[field],
                reason,
                field,
            )
        assumptions = self._merge_named(
            base_manifest["assumptions"],
            left_manifest["assumptions"],
            right_manifest["assumptions"],
            "name",
            "merge-assumption-conflict",
        )
        dependencies = self._merge_named(
            base_manifest["dependencies"],
            left_manifest["dependencies"],
            right_manifest["dependencies"],
            "id",
            "merge-dependency-conflict",
        )
        merged_layers: dict[str, dict[str, Any]] = {}
        layer_refs: dict[str, dict[str, Any]] = {}
        for layer in self.layers:
            base_content = base_layers[layer]
            left_content = left_layers[layer]
            right_content = right_layers[layer]
            require(base_content["layer"] == layer == left_content["layer"] == right_content["layer"],
                    "merge-layer-name", layer)
            entries = self._merge_value(
                base_content["entries"], left_content["entries"], right_content["entries"], f"{layer}.entries"
            )
            reqs = {}
            for key in ("assumptions", "dependencies"):
                reqs[key] = self._merge_string_set(
                    base_content["requires"][key],
                    left_content["requires"][key],
                    right_content["requires"][key],
                )
            merged_content = self.normalize_layer_content(
                layer,
                {
                    "schema": LAYER_SCHEMA,
                    "layer": layer,
                    "entries": entries,
                    "requires": reqs,
                },
            )
            raw = canonical_json_bytes(merged_content)
            digest = sha256_bytes(raw)
            merged_layers[layer] = merged_content
            layer_refs[layer] = self._layer_ref(digest, raw)
        self._validate_declarations(layer_refs, assumptions, dependencies, merged_layers)
        manifest = self._manifest(
            parent=left_digest,
            layers=layer_refs,
            semantic_context=left_manifest["semantic_context"],
            knowledge_policy=left_manifest["knowledge_policy"],
            tier_scope=left_manifest["tier_scope"],
            assumptions=assumptions,
            dependencies=dependencies,
            creation=left_manifest["creation"],
        )
        return manifest, merged_layers

    def merge(
        self,
        base_digest: str,
        left_digest: str,
        right_digest: str,
    ) -> dict[str, Any]:
        base = self.verify_snapshot(base_digest)
        left = self.verify_snapshot(left_digest)
        right = self.verify_snapshot(right_digest)
        require(
            self._is_ancestor_explicit(left_digest, base_digest),
            "merge-base-not-ancestor-of-left",
        )
        require(
            self._is_ancestor_explicit(right_digest, base_digest),
            "merge-base-not-ancestor-of-right",
        )
        manifest, merged_layers = self._merge_states(
            base_digest,
            base["manifest"],
            base["layers"],
            left_digest,
            left["manifest"],
            left["layers"],
            right_digest,
            right["manifest"],
            right["layers"],
        )
        for layer in self.layers:
            _digest, _raw, _body = self._write_layer(merged_layers[layer], layer)
        transition = {
            "protocol": TRANSITION_PROTOCOL,
            "version": TRANSITION_VERSION,
            "schema": TRANSITION_SCHEMA,
            "kind": "merge",
            "rule": "three-way-entry-merge/v1",
            "before": left_digest,
            "inputs": [base_digest, left_digest, right_digest],
        }
        digest = self._write_snapshot(manifest, transition)
        return {
            "snapshot_digest": digest,
            "manifest": manifest,
            "layer_digests": {name: manifest["layers"][name]["digest"] for name in self.layers},
        }

    # -- verification and deterministic replay ------------------------------

    def _verify_loaded_snapshot(self, digest: str) -> tuple[dict[str, Any], dict[str, dict[str, Any]], dict[str, Any]]:
        manifest = self._load_snapshot_manifest(digest)
        layers: dict[str, dict[str, Any]] = {}
        for name in self.layers:
            ref = manifest["layers"][name]
            content, raw = self._load_layer_by_digest(ref["digest"], name)
            require(len(raw) == ref["bytes"], "layer-bytes-mismatch", name)
            layers[name] = content
        creation = manifest["creation"]
        require(
            creation["kernel_fingerprint"]
            == validate_fingerprint(creation["kernel_fingerprint"]),
            "kernel-fingerprint-canonical",
        )
        foundational_fp = layers["foundational"]["entries"].get("kernel_fingerprint")
        require(foundational_fp is not None, "foundational-fingerprint-missing")
        require(foundational_fp == creation["kernel_fingerprint"], "foundational-fingerprint-mismatch")
        self._validate_declarations(
            manifest["layers"], manifest["assumptions"], manifest["dependencies"], layers
        )
        sidecar = self._load_transition(digest)
        return manifest, layers, sidecar

    def _replay(
        self,
        digest: str,
        cache: dict[str, tuple[dict[str, Any], dict[str, dict[str, Any]], dict[str, Any]]],
        stack: set[str],
    ) -> tuple[dict[str, Any], dict[str, dict[str, Any]], dict[str, Any]]:
        if digest in cache:
            return cache[digest]
        if digest in stack:
            raise SnapshotRefusal("transition-cycle", digest)
        manifest, layers, sidecar = self._verify_loaded_snapshot(digest)
        stack.add(digest)
        try:
            kind = sidecar["kind"]
            if kind == "create":
                require(manifest["parent"] is None, "transition-parent-mismatch")
                require(
                    sha256_bytes(canonical_json_bytes(manifest)) == digest,
                    "snapshot-canonical-hash-mismatch",
                )
                require(
                    manifest["creation"]["witness"].get("state_digest")
                    == initial_state_digest(
                        layers, manifest["assumptions"], manifest["dependencies"]
                    ),
                    "creation-state-digest-mismatch",
                )
            elif kind == "branch":
                parent = sidecar["inputs"][0]
                require(
                    manifest["parent"] == parent and sidecar["before"] == parent,
                    "branch-parent-mismatch",
                )
                parent_manifest, parent_layers, _ps = self._replay(parent, cache, stack)
                for field in ("semantic_context", "knowledge_policy", "tier_scope", "creation"):
                    require(
                        manifest[field] == parent_manifest[field],
                        "branch-inherited-field-mismatch",
                        field,
                    )
                expected_layers = {
                    name: copy.deepcopy(parent_manifest["layers"][name]) for name in self.layers
                }
                for name, new_digest in sidecar["layer_replaced"].items():
                    content, raw = self._load_layer_by_digest(new_digest, name)
                    expected_layers[name] = self._layer_ref(new_digest, raw)
                require(manifest["layers"] == expected_layers, "branch-layer-mismatch")
                expected = self._manifest(
                    parent=parent,
                    layers=expected_layers,
                    semantic_context=parent_manifest["semantic_context"],
                    knowledge_policy=parent_manifest["knowledge_policy"],
                    tier_scope=parent_manifest["tier_scope"],
                    assumptions=normalize_assumptions(sidecar["assumptions"]),
                    dependencies=normalize_dependencies(sidecar["dependencies"]),
                    creation=parent_manifest["creation"],
                )
                self._validate_declarations(
                    expected["layers"], expected["assumptions"], expected["dependencies"], layers
                )
                require(
                    expected == manifest and sha256_bytes(canonical_json_bytes(expected)) == digest,
                    "branch-replay-mismatch",
                )
            elif kind == "rollback":
                current, ancestor = sidecar["inputs"]
                require(manifest["parent"] == current and sidecar["before"] == current, "rollback-parent-mismatch")
                current_manifest, current_layers, _cs = self._replay(current, cache, stack)
                ancestor_manifest, ancestor_layers, _as = self._replay(ancestor, cache, stack)
                require(
                    self._is_ancestor_from_cache(current, ancestor, cache),
                    "rollback-not-ancestor",
                )
                require(
                    manifest["creation"] == current_manifest["creation"],
                    "rollback-inherited-field-mismatch",
                )
                for field in ("semantic_context", "knowledge_policy", "tier_scope"):
                    require(
                        manifest[field] == current_manifest[field],
                        "rollback-inherited-field-mismatch",
                        field,
                    )
                expected_layers = {
                    name: copy.deepcopy(ancestor_manifest["layers"][name]) for name in self.layers
                }
                require(manifest["layers"] == expected_layers, "rollback-layer-mismatch")
                require(
                    sidecar["ancestor"] == ancestor
                    and normalize_assumptions(sidecar["assumptions"]) == ancestor_manifest["assumptions"]
                    and normalize_dependencies(sidecar["dependencies"]) == ancestor_manifest["dependencies"],
                    "rollback-declaration-mismatch",
                )
                expected = self._manifest(
                    parent=current,
                    layers=expected_layers,
                    semantic_context=current_manifest["semantic_context"],
                    knowledge_policy=current_manifest["knowledge_policy"],
                    tier_scope=current_manifest["tier_scope"],
                    assumptions=ancestor_manifest["assumptions"],
                    dependencies=ancestor_manifest["dependencies"],
                    creation=current_manifest["creation"],
                )
                require(
                    expected == manifest and sha256_bytes(canonical_json_bytes(expected)) == digest,
                    "rollback-replay-mismatch",
                )
                _ = current_layers, ancestor_layers
            else:  # merge
                base, left, right = sidecar["inputs"]
                require(manifest["parent"] == left and sidecar["before"] == left, "merge-parent-mismatch")
                base_manifest, base_layers, _bs = self._replay(base, cache, stack)
                left_manifest, left_layers, _ls = self._replay(left, cache, stack)
                right_manifest, right_layers, _rs = self._replay(right, cache, stack)
                require(
                    self._is_ancestor_from_cache(left, base, cache)
                    and self._is_ancestor_from_cache(right, base, cache),
                    "merge-base-not-ancestor",
                )
                expected, merged_layers = self._merge_states(
                    base,
                    base_manifest,
                    base_layers,
                    left,
                    left_manifest,
                    left_layers,
                    right,
                    right_manifest,
                    right_layers,
                )
                require(
                    expected == manifest and sha256_bytes(canonical_json_bytes(expected)) == digest,
                    "merge-replay-mismatch",
                )
                _ = merged_layers
        finally:
            stack.remove(digest)
        cache[digest] = (manifest, layers, sidecar)
        return manifest, layers, sidecar

    def _is_ancestor_from_cache(
        self,
        descendant: str,
        ancestor: str,
        cache: Mapping[str, tuple[dict[str, Any], dict[str, dict[str, Any]], dict[str, Any]]],
    ) -> bool:
        current = descendant
        seen: set[str] = set()
        while current is not None:
            if current == ancestor:
                return True
            require(current not in seen, "ancestry-cycle", current)
            seen.add(current)
            if current in cache:
                manifest = cache[current][0]
            else:
                manifest = self._load_snapshot_manifest(current)
            current = manifest["parent"]
        return False

    def _is_ancestor_explicit(self, descendant: str, ancestor: str) -> bool:
        current: str | None = descendant
        seen: set[str] = set()
        while current is not None:
            if current == ancestor:
                return True
            require(current not in seen, "ancestry-cycle", current)
            seen.add(current)
            manifest = self._load_snapshot_manifest(current)
            current = manifest["parent"]
        return False

    def verify_snapshot(self, digest: str) -> dict[str, Any]:
        cache: dict[str, tuple[dict[str, Any], dict[str, dict[str, Any]], dict[str, Any]]] = {}
        manifest, layers, sidecar = self._replay(digest, cache, set())
        # Re-check the canonical snapshot hash and creation binding after replay.
        require(
            sha256_bytes(canonical_json_bytes(manifest)) == digest,
            "snapshot-canonical-hash-mismatch",
        )
        creation = manifest["creation"]
        self._validate_witness(creation["witness"])
        return {
            "snapshot_digest": digest,
            "manifest": manifest,
            "layers": layers,
            "sidecar": sidecar,
            "chain_length": len(cache),
        }

    def deterministic_replay(self, digest: str) -> dict[str, Any]:
        cache: dict[str, tuple[dict[str, Any], dict[str, dict[str, Any]], dict[str, Any]]] = {}
        manifest, layers, sidecar = self._replay(digest, cache, set())
        return {
            "snapshot_digest": digest,
            "manifest": manifest,
            "layers": layers,
            "sidecar": sidecar,
            "replayed_snapshots": sorted(cache),
        }

    # -- diff ---------------------------------------------------------------

    def _diff_values(self, left: Any, right: Any, path: str) -> list[dict[str, Any]]:
        if left == right:
            return []
        if isinstance(left, dict) and isinstance(right, dict):
            out: list[dict[str, Any]] = []
            for key in sorted(set(left) | set(right)):
                if key not in left:
                    out.append({"path": f"{path}.{key}", "kind": "added"})
                elif key not in right:
                    out.append({"path": f"{path}.{key}", "kind": "removed"})
                else:
                    out.extend(self._diff_values(left[key], right[key], f"{path}.{key}"))
            return out
        return [{"path": path, "kind": "changed"}]

    def diff(self, left_digest: str, right_digest: str) -> dict[str, Any]:
        left = self.verify_snapshot(left_digest)
        right = self.verify_snapshot(right_digest)
        lm = left["manifest"]
        rm = right["manifest"]
        layer_diffs: dict[str, Any] = {}
        for name in self.layers:
            if lm["layers"][name]["digest"] == rm["layers"][name]["digest"]:
                layer_diffs[name] = {"status": "same", "digest": lm["layers"][name]["digest"]}
            else:
                changes = self._diff_values(left["layers"][name], right["layers"][name], name)
                layer_diffs[name] = {
                    "status": "changed",
                    "left_digest": lm["layers"][name]["digest"],
                    "right_digest": rm["layers"][name]["digest"],
                    "changes": changes,
                }
        return {
            "left": left_digest,
            "right": right_digest,
            "metadata_equal": {
                "semantic_context": lm["semantic_context"] == rm["semantic_context"],
                "knowledge_policy": lm["knowledge_policy"] == rm["knowledge_policy"],
                "tier_scope": lm["tier_scope"] == rm["tier_scope"],
                "creation": lm["creation"] == rm["creation"],
            },
            "assumptions": {
                "left": lm["assumptions"],
                "right": rm["assumptions"],
                "equal": lm["assumptions"] == rm["assumptions"],
            },
            "dependencies": {
                "left": lm["dependencies"],
                "right": rm["dependencies"],
                "equal": lm["dependencies"] == rm["dependencies"],
            },
            "layers": layer_diffs,
            "changed_layers": [name for name in self.layers if layer_diffs[name]["status"] == "changed"],
        }

    # -- state fingerprint / firing control ---------------------------------

    def state_record(self, digest: str, manifest: Mapping[str, Any], layers: Mapping[str, Any]) -> dict[str, Any]:
        return {
            "snapshot_digest": digest,
            "layer_digests": {name: manifest["layers"][name]["digest"] for name in self.layers},
            "layer_content_digests": {
                name: sha256_bytes(canonical_json_bytes(layers[name])) for name in self.layers
            },
            "semantic_context": manifest["semantic_context"],
            "knowledge_policy": manifest["knowledge_policy"],
            "kernel_fingerprint": manifest["creation"]["kernel_fingerprint"],
            "assumptions": manifest["assumptions"],
            "dependencies": manifest["dependencies"],
        }

    def state_digest(self, digest: str, manifest: Mapping[str, Any], layers: Mapping[str, Any]) -> str:
        return sha256_bytes(canonical_json_bytes(self.state_record(digest, manifest, layers)))

    def cold_replay_state(self, digest: str) -> dict[str, Any]:
        replayed = self.deterministic_replay(digest)
        return self.state_record(digest, replayed["manifest"], replayed["layers"])

    def _store_fingerprint(self) -> str:
        entries: list[tuple[str, str]] = []
        for directory in (self._objects_dir(), self._snapshots_dir(), self._transitions_dir()):
            if not directory.is_dir():
                continue
            for path in sorted(directory.iterdir()):
                if path.is_file() and not path.is_symlink():
                    entries.append((str(path.relative_to(self.root)), sha256_file(path)))
        return sha256_bytes(canonical_json_bytes(entries))

    # -- restore ------------------------------------------------------------

    def _frozen_paths(self, isolation: Mapping[str, Any]) -> list[Path]:
        paths = [Path(p) for p in isolation.get("frozen_image_paths", [])]
        paths.append(self.repo_root / ".bench" / "sealed-clean")
        return paths

    def _check_restore_isolation(
        self,
        isolation: Mapping[str, Any],
        *,
        worker_id: str | None,
    ) -> dict[str, Any]:
        iso_policy = self.policy["isolation"]
        env = isolation.get("env")
        if env is None:
            env = os.environ
        summary: dict[str, Any] = {"env_checked": bool(iso_policy.get("require_clean_env", True))}
        if iso_policy.get("require_clean_env", True):
            check_environment(
                env,
                iso_policy.get("prohibited_env_vars", []),
                self.prohibited.tokens,
            )
            summary["environment"] = "clean"
        if isolation.get("inherited_fds") is not None:
            open_fds = list(isolation["inherited_fds"])
            check_open_fd_set(open_fds)
            summary["inherited_fds"] = sorted(int(x) for x in open_fds)
            summary["inherited_fds_check"] = "passed"
        elif isolation.get("check_open_fds") is True:
            open_fds = detect_open_fds()
            check_open_fd_set(open_fds)
            summary["inherited_fds"] = open_fds
            summary["inherited_fds_check"] = "passed"
        else:
            summary["inherited_fds_check"] = "not-requested"
        _ = worker_id
        return summary

    def restore(
        self,
        snapshot_digest: str | None,
        *,
        current_kernel_fingerprint: Mapping[str, Any],
        semantic_context: Mapping[str, Any],
        knowledge_policy: Mapping[str, Any],
        tier: str,
        trusted_run_id: str | None = None,
        task_id: str | None = None,
        worker_id: str | None = None,
        isolation: Mapping[str, Any] | None = None,
        firing_control: "FiringControl | None" = None,
        obligation: Callable[[dict[str, Any]], Any] | None = None,
        write_verdict: Path | None = None,
        cold_replay: bool = False,
    ) -> dict[str, Any]:
        iso = dict(isolation or {})
        tier_policy = self.policy["tier_policy"]
        require(tier in tier_policy, "tier-unknown", str(tier))
        tier_spec = tier_policy[tier]
        if snapshot_digest is None:
            require(cold_replay is True, "cold-replay-required", "snapshot_digest is None")
            verdict = self.cold_replay_verdict(
                tier=tier,
                semantic_context=semantic_context,
                knowledge_policy=knowledge_policy,
                current_kernel_fingerprint=current_kernel_fingerprint,
                task_id=task_id,
                worker_id=worker_id,
            )
            if obligation is not None:
                verdict["obligation_started"] = True
                obligation(verdict)
            if write_verdict is not None:
                out = Path(write_verdict)
                out.parent.mkdir(parents=True, exist_ok=True)
                out.write_text(canonical_json(verdict) + "\n", encoding="utf-8")
            return verdict
        require_hex64(snapshot_digest, "snapshot-digest", "missing snapshot (cold replay must be explicit)")
        if firing_control is not None and firing_control.failed_closed:
            raise SnapshotRefusal("firing-control-failed-closed")
        semantic_context_v = self._validate_semantic_context(dict(semantic_context))
        knowledge_policy_v = self._validate_knowledge_policy(dict(knowledge_policy))
        fingerprint_v = validate_fingerprint(dict(current_kernel_fingerprint))
        iso_summary = self._check_restore_isolation(iso, worker_id=worker_id)
        frozen_paths = self._frozen_paths(iso)
        scratch: Path | None = None
        store_before = self._store_fingerprint()
        try:
            if iso.get("scratch_dir") is not None:
                candidate = Path(iso["scratch_dir"])
                _validate_scratch_dir(
                    candidate, worker_id=worker_id, frozen_paths=frozen_paths
                )
                resolved = str(candidate.resolve())
                _ACTIVE_SCRATCH.add(resolved)
                _SCRATCH_OWNERS[resolved] = worker_id or "default"
                scratch = candidate
                iso_summary["scratch"] = "caller-fresh-0700"
            else:
                parent = Path(iso.get("scratch_parent", tempfile.gettempdir()))
                scratch = create_fresh_scratch(
                    parent, worker_id=worker_id, frozen_paths=frozen_paths
                )
                iso_summary["scratch"] = "created-fresh-0700"
            verified = self.verify_snapshot(snapshot_digest)
            manifest = verified["manifest"]
            layers = verified["layers"]
            tier_scope = manifest["tier_scope"]
            require(tier_scope["tier"] == tier, "tier-mismatch", f"snapshot={tier_scope['tier']} current={tier}")
            require(
                manifest["semantic_context"] == semantic_context_v,
                "semantic-context-mismatch",
                canonical_json(manifest["semantic_context"]),
            )
            require(
                manifest["knowledge_policy"] == knowledge_policy_v,
                "knowledge-policy-mismatch",
                canonical_json(manifest["knowledge_policy"]),
            )
            if snapshot_task := tier_scope.get("task_id"):
                require(
                    task_id == snapshot_task,
                    "cross-task-restore-refused",
                    f"snapshot={snapshot_task} current={task_id}",
                )
            elif task_id is not None:
                require(False, "cross-task-restore-refused", f"snapshot=None current={task_id}")
            if snapshot_worker := tier_scope.get("worker_id"):
                require(
                    worker_id == snapshot_worker,
                    "cross-worker-restore-refused",
                    f"snapshot={snapshot_worker} current={worker_id}",
                )
            elif worker_id is not None:
                require(False, "cross-worker-restore-refused", f"snapshot=None current={worker_id}")
            if tier_spec.get("require_same_trusted_run") is True:
                require(
                    tier_scope.get("store_scope") == "ephemeral-same-run",
                    "persisted-earlier-run-snapshot-refused",
                    str(tier_scope.get("store_scope")),
                )
                require(
                    isinstance(trusted_run_id, str) and trusted_run_id,
                    "earlier-run-snapshot-refused",
                    "current trusted_run_id missing",
                )
                require(
                    trusted_run_id == tier_scope.get("trusted_run_id"),
                    "earlier-run-snapshot-refused",
                    f"snapshot={tier_scope.get('trusted_run_id')} current={trusted_run_id}",
                )
            else:
                if tier_scope.get("trusted_run_id") is not None:
                    require(
                        trusted_run_id == tier_scope.get("trusted_run_id"),
                        "earlier-run-snapshot-refused",
                        f"snapshot={tier_scope.get('trusted_run_id')} current={trusted_run_id}",
                    )
            stored_fp = manifest["creation"]["kernel_fingerprint"]
            require(
                stored_fp == fingerprint_v,
                "kernel-fingerprint-mismatch",
                f"stored={fingerprint_digest(stored_fp)} current={fingerprint_digest(fingerprint_v)}",
            )
            store_after = self._store_fingerprint()
            require(
                store_before == store_after,
                "parent-state-mutated",
                f"before={store_before} after={store_after}",
            )
            verdict: dict[str, Any] = {
                "schema": VERDICT_SCHEMA,
                "status": "restored",
                "snapshot_digest": snapshot_digest,
                "tier": tier,
                "trusted_run_id": trusted_run_id,
                "task_id": task_id,
                "worker_id": worker_id,
                "semantic_context": semantic_context_v,
                "knowledge_policy": knowledge_policy_v,
                "layer_digests": {
                    name: manifest["layers"][name]["digest"] for name in self.layers
                },
                "state_digest": self.state_digest(snapshot_digest, manifest, layers),
                "kernel_fingerprint": fingerprint_v,
                "definitions_table_digest": fingerprint_v["definitions_table_digest"],
                "kernel_fingerprint_verified_before_obligation": True,
                "firing_control": {"fired": False},
                "isolation": iso_summary,
                "parent_state_unchanged": True,
                "obligation_started": False,
                "manifest_fingerprint": copy.deepcopy(fingerprint_v),
                "creation_source": manifest["creation"]["source"],
                "creation_witness_digest": manifest["creation"]["witness_digest"],
                "image_manifest_sha256": manifest["creation"]["manifest_sha256"],
                "image_freeze_digest": manifest["creation"]["image_freeze_digest"],
                "build_inputs_digest": manifest["creation"]["build_inputs_digest"],
            }
            if firing_control is not None:
                report = firing_control.check(self, snapshot_digest, manifest, layers)
                verdict["firing_control"] = report
            if obligation is not None:
                verdict["obligation_started"] = True
                obligation(verdict)
            if write_verdict is not None:
                out = Path(write_verdict)
                out.parent.mkdir(parents=True, exist_ok=True)
                out.write_text(canonical_json(verdict) + "\n", encoding="utf-8")
            return verdict
        finally:
            if scratch is not None:
                try:
                    purge_scratch(scratch, worker_id=worker_id)
                except Exception:
                    pass

    def cold_replay_verdict(
        self,
        *,
        tier: str,
        semantic_context: Mapping[str, Any],
        knowledge_policy: Mapping[str, Any],
        current_kernel_fingerprint: Mapping[str, Any],
        task_id: str | None = None,
        worker_id: str | None = None,
    ) -> dict[str, Any]:
        require(tier in self.policy["tier_policy"], "tier-unknown", str(tier))
        require(self.policy["tier_policy"][tier].get("cold_replay") is not None, "cold-replay-unavailable")
        semantic_context_v = self._validate_semantic_context(dict(semantic_context))
        knowledge_policy_v = self._validate_knowledge_policy(dict(knowledge_policy))
        tier_spec = self.policy["tier_policy"][tier]
        require(
            knowledge_policy_v["mode"] == tier_spec.get("knowledge_policy_mode"),
            "knowledge-policy-mode-mismatch",
            f"tier={tier} mode={knowledge_policy_v['mode']}",
        )
        if tier_spec.get("require_same_trusted_run") is True:
            require(isinstance(task_id, str) and task_id, "tier-scope-required", f"{tier}.task_id")
            require(isinstance(worker_id, str) and worker_id, "tier-scope-required", f"{tier}.worker_id")
        fingerprint_v = validate_fingerprint(dict(current_kernel_fingerprint))
        return {
            "schema": VERDICT_SCHEMA,
            "status": "cold_replay",
            "tier": tier,
            "snapshot_digest": None,
            "task_id": task_id,
            "worker_id": worker_id,
            "semantic_context": semantic_context_v,
            "knowledge_policy": knowledge_policy_v,
            "kernel_fingerprint": fingerprint_v,
            "definitions_table_digest": fingerprint_v["definitions_table_digest"],
            "kernel_fingerprint_verified_before_obligation": True,
            "persisted_snapshot_used": False,
            "obligation_started": False,
        }


class FiringControl:
    """Periodic cold-vs-restored firing control; fails closed on mismatch."""

    def __init__(
        self,
        interval: int | None = None,
        *,
        cold_provider: Callable[[SnapshotStore, str], dict[str, Any]] | None = None,
    ) -> None:
        self.interval = int(interval) if interval is not None else None
        self.cold_provider = cold_provider
        self.count = 0
        self.failed_closed = False
        self.reports: list[dict[str, Any]] = []

    def _effective_interval(self, store: SnapshotStore) -> int:
        if self.interval is not None:
            require(self.interval >= 1, "firing-control-interval")
            return self.interval
        return int(store.policy["firing_control"]["period_restores"])

    def check(
        self,
        store: SnapshotStore,
        digest: str,
        manifest: Mapping[str, Any],
        layers: Mapping[str, Any],
        *,
        force: bool = False,
    ) -> dict[str, Any]:
        if self.failed_closed:
            raise SnapshotRefusal("firing-control-failed-closed")
        interval = self._effective_interval(store)
        self.count += 1
        fired = force or (self.count % interval == 0)
        if not fired:
            return {"fired": False, "count": self.count, "interval": interval}
        restored_state = store.state_record(digest, manifest, layers)
        restored_digest = sha256_bytes(canonical_json_bytes(restored_state))
        try:
            if self.cold_provider is not None:
                cold_state = self.cold_provider(store, digest)
            else:
                cold_state = store.cold_replay_state(digest)
        except SnapshotRefusal:
            self.failed_closed = True
            raise
        except Exception as exc:
            self.failed_closed = True
            raise SnapshotRefusal("firing-control-cold-failed", str(exc)) from exc
        if not isinstance(cold_state, dict):
            self.failed_closed = True
            raise SnapshotRefusal("firing-control-mismatch", "cold provider returned non-object")
        cold_digest = sha256_bytes(canonical_json_bytes(cold_state))
        match = restored_state == cold_state
        report = {
            "fired": True,
            "count": self.count,
            "interval": interval,
            "match": match,
            "restored_state_digest": restored_digest,
            "cold_state_digest": cold_digest,
            "fail_closed": True,
        }
        self.reports.append(report)
        if not match:
            self.failed_closed = True
            raise SnapshotRefusal(
                "firing-control-mismatch",
                f"restored={restored_digest} cold={cold_digest}",
            )
        return report


# ---------------------------------------------------------------------------
# Fixtures, benchmark and CLI
# ---------------------------------------------------------------------------


def demo_fingerprint() -> dict[str, Any]:
    """Synthetic kernel-state fingerprint fixture (not a HOL kernel run)."""
    return {
        "constants": 128,
        "axioms": 3,
        "definitions": 64,
        "constants_sha256": sha256_bytes(b"synthetic-prototype-constants-table"),
        "axioms_sha256": sha256_bytes(b"synthetic-prototype-axioms-table"),
        "definitions_table_digest": sha256_bytes(b"synthetic-prototype-definitions-table"),
    }


def demo_witness(
    store: SnapshotStore,
    arch: str = "arm",
    *,
    layers: Mapping[str, Any] | None = None,
    fingerprint: Mapping[str, Any] | None = None,
    entries_per_layer: int = 8,
    assumptions: list[dict[str, str]] | None = None,
    dependencies: list[dict[str, str]] | None = None,
) -> dict[str, Any]:
    """Synthetic creation witness using the real committed image pins.

    The kernel fingerprint is a clearly labelled synthetic fixture, not a HOL
    kernel run.  It is used only to exercise the trust fence and replay
    machinery in this standalone prototype.
    """
    pins = store.image_pins(arch)
    fp = copy.deepcopy(dict(fingerprint)) if fingerprint is not None else demo_fingerprint()
    if layers is None:
        layers = demo_layers(fp, entries_per_layer)
    if assumptions is None or dependencies is None:
        default_assumptions, default_dependencies = demo_assumptions_and_dependencies()
        assumptions = default_assumptions if assumptions is None else assumptions
        dependencies = default_dependencies if dependencies is None else dependencies
    state_digest = initial_state_digest(layers, assumptions, dependencies)
    build_inputs = copy.deepcopy(pins["build_inputs"])
    return {
        "protocol": WITNESS_PROTOCOL,
        "version": WITNESS_VERSION,
        "source": "kernel_replay",
        "arch": arch,
        "manifest_sha256": pins["manifest_sha256"],
        "image_freeze_digest": pins["image_freeze_digest"],
        "build_inputs_digest": pins["build_inputs_digest"],
        "build_inputs": build_inputs,
        "kernel_fingerprint": fp,
        "state_digest": state_digest,
        "development_session_deletion": False,
        "target_specific_knowledge": False,
        "prohibited_knowledge_included": False,
        "note": "synthetic-prototype-fixture-not-a-hol-kernel-run",
    }


def make_demo_fixture(
    store: SnapshotStore,
    arch: str = "arm",
    *,
    entries_per_layer: int = 8,
) -> tuple[dict[str, Any], dict[str, dict[str, Any]]]:
    fingerprint = demo_fingerprint()
    layers = demo_layers(fingerprint, entries_per_layer)
    assumptions, dependencies = demo_assumptions_and_dependencies()
    witness = demo_witness(
        store,
        arch,
        layers=layers,
        fingerprint=fingerprint,
        entries_per_layer=entries_per_layer,
        assumptions=assumptions,
        dependencies=dependencies,
    )
    return witness, layers


def demo_layers(fingerprint: Mapping[str, Any], entries_per_layer: int = 8) -> dict[str, dict[str, Any]]:
    def filler(prefix: str, count: int) -> dict[str, Any]:
        return {
            f"{prefix}_{index:04d}": {
                "index": index,
                "value": f"{prefix}-synthetic-{index}",
                "digest": sha256_bytes(f"{prefix}:{index}".encode("utf-8")),
            }
            for index in range(count)
        }

    foundation = {
        "kernel_fingerprint": copy.deepcopy(dict(fingerprint)),
        "type_operators": {"count": 24, "digest": sha256_bytes(b"synthetic-type-operators")},
        "definitions": {
            "count": fingerprint["definitions"],
            "digest": fingerprint["definitions_table_digest"],
        },
    }
    layers: dict[str, dict[str, Any]] = {}
    names = [
        "foundational",
        "semantic",
        "structural",
        "relational",
        "algebraic",
        "dsfb",
        "mathematical-knowledge",
        "construction",
        "adjudication",
    ]
    for name in names:
        if name == "foundational":
            entries = foundation
        else:
            entries = filler(name.replace("-", "_"), entries_per_layer)
        layers[name] = {
            "schema": LAYER_SCHEMA,
            "layer": name,
            "entries": entries,
            "requires": {"assumptions": [], "dependencies": []},
        }
    return layers


DEMO_SEMANTIC_CONTEXT = {
    "id": "x25-arm-synthetic-v1",
    "digest": sha256_bytes(b"synthetic-arm-semantic-context"),
}
DEMO_KNOWLEDGE_POLICY_DEVELOPMENT = {
    "mode": "development",
    "policy_digest": sha256_bytes(b"synthetic-development-knowledge-policy"),
}
DEMO_KNOWLEDGE_POLICY_SEALED = {
    "mode": "sealed",
    "policy_digest": sha256_bytes(b"synthetic-sealed-knowledge-policy"),
}


def demo_assumptions_and_dependencies() -> tuple[list[dict[str, str]], list[dict[str, str]]]:
    assumptions = [
        assumption_entry("kernel_fingerprint_binding", {"foundational": "pinned"}),
        assumption_entry("approved_image_freeze", {"freeze": "pinned"}),
    ]
    dependencies = [
        dependency_entry("approved-sealed-clean-image", {"manifest": "pinned"}),
        dependency_entry("deterministic-replay-rule", {"rule": "create-root/v1"}),
    ]
    return assumptions, dependencies


def _time_ms(func: Callable[[], Any], iterations: int) -> dict[str, Any]:
    samples: list[float] = []
    result = None
    for _ in range(iterations):
        start = time.perf_counter_ns()
        result = func()
        elapsed_ms = (time.perf_counter_ns() - start) / 1_000_000.0
        samples.append(elapsed_ms)
    return {
        "iterations": iterations,
        "median_ms": round(statistics.median(samples), 6),
        "mean_ms": round(statistics.fmean(samples), 6),
        "min_ms": round(min(samples), 6),
        "max_ms": round(max(samples), 6),
        "last_result_digest": result.get("snapshot_digest") if isinstance(result, dict) else None,
    }


def run_benchmark(workdir: Path, *, iterations: int = 50, entries_per_layer: int = 8) -> dict[str, Any]:
    workdir = Path(workdir)
    if workdir.exists() and any(workdir.iterdir()):
        raise SnapshotRefusal("bench-workdir-not-fresh", str(workdir))
    workdir.mkdir(parents=True, exist_ok=True)
    store_root = workdir / "store"
    store = SnapshotStore(store_root)
    witness, layers = make_demo_fixture(store, "arm", entries_per_layer=entries_per_layer)
    assumptions, dependencies = demo_assumptions_and_dependencies()
    tier_scope = {
        "tier": "development",
        "trusted_run_id": "bench-run-1",
        "store_scope": "persisted",
        "task_id": "t1111810-bench",
        "worker_id": "worker-1",
    }
    created = store.create_snapshot(
        layers,
        witness=witness,
        semantic_context=DEMO_SEMANTIC_CONTEXT,
        knowledge_policy=DEMO_KNOWLEDGE_POLICY_DEVELOPMENT,
        tier_scope=tier_scope,
        assumptions=assumptions,
        dependencies=dependencies,
    )
    snapshot_digest = created["snapshot_digest"]
    scratch_parent = workdir / "scratch"
    fingerprint = witness["kernel_fingerprint"]
    restore_iso = {"scratch_parent": str(scratch_parent)}

    def do_restore() -> dict[str, Any]:
        return store.restore(
            snapshot_digest,
            current_kernel_fingerprint=fingerprint,
            semantic_context=DEMO_SEMANTIC_CONTEXT,
            knowledge_policy=DEMO_KNOWLEDGE_POLICY_DEVELOPMENT,
            tier="development",
            trusted_run_id="bench-run-1",
            task_id="t1111810-bench",
            worker_id="worker-1",
            isolation=restore_iso,
        )

    restore_timing = _time_ms(do_restore, iterations)

    def do_startup_pin_verify() -> dict[str, Any]:
        fresh = SnapshotStore(store_root)
        pins = fresh.image_pins("arm")
        return {"snapshot_digest": pins["manifest_sha256"]}

    startup_timing = _time_ms(do_startup_pin_verify, max(2, min(iterations, 30)))

    cold_root = workdir / "cold_store"

    def do_cold_rebuild() -> dict[str, Any]:
        if cold_root.exists():
            shutil.rmtree(cold_root)
        cold_store = SnapshotStore(cold_root)
        made = cold_store.create_snapshot(
            layers,
            witness=witness,
            semantic_context=DEMO_SEMANTIC_CONTEXT,
            knowledge_policy=DEMO_KNOWLEDGE_POLICY_DEVELOPMENT,
            tier_scope=tier_scope,
            assumptions=assumptions,
            dependencies=dependencies,
        )
        return made

    cold_timing = _time_ms(do_cold_rebuild, iterations)
    if cold_root.exists():
        shutil.rmtree(cold_root)

    base_layer = "construction"
    base_content = copy.deepcopy(store.verify_snapshot(snapshot_digest)["layers"][base_layer])
    base_entries = copy.deepcopy(base_content["entries"])

    branch_counter = {"n": 0}

    def do_branch() -> dict[str, Any]:
        branch_counter["n"] += 1
        changed = copy.deepcopy(base_entries)
        changed["branch_marker"] = {"iteration": branch_counter["n"]}
        return store.branch_snapshot(
            snapshot_digest,
            layer_changes={base_layer: {"entries": changed, "requires": base_content["requires"]}},
        )

    branch_timing = _time_ms(do_branch, max(2, min(iterations, 30)))
    left_branch = store.branch_snapshot(
        snapshot_digest,
        layer_changes={
            base_layer: {
                "entries": {**copy.deepcopy(base_entries), "left_change": {"side": "left"}},
                "requires": base_content["requires"],
            }
        },
    )["snapshot_digest"]
    right_branch = store.branch_snapshot(
        snapshot_digest,
        layer_changes={
            base_layer: {
                "entries": {**copy.deepcopy(base_entries), "right_change": {"side": "right"}},
                "requires": base_content["requires"],
            }
        },
    )["snapshot_digest"]
    diff_timing = _time_ms(
        lambda: store.diff(snapshot_digest, left_branch), max(2, min(iterations, 30))
    )
    merge_counter = {"n": 0}

    def do_merge() -> dict[str, Any]:
        merge_counter["n"] += 1
        left_iter = store.branch_snapshot(
            snapshot_digest,
            layer_changes={
                base_layer: {
                    "entries": {
                        **copy.deepcopy(base_entries),
                        "left_marker": {"iteration": merge_counter["n"]},
                    },
                    "requires": base_content["requires"],
                }
            },
        )["snapshot_digest"]
        right_iter = store.branch_snapshot(
            snapshot_digest,
            layer_changes={
                base_layer: {
                    "entries": {
                        **copy.deepcopy(base_entries),
                        "right_marker": {"iteration": merge_counter["n"]},
                    },
                    "requires": base_content["requires"],
                }
            },
        )["snapshot_digest"]
        return store.merge(snapshot_digest, left_iter, right_iter)

    merge_timing = _time_ms(do_merge, max(2, min(iterations, 20)))
    replay_timing = _time_ms(
        lambda: store.deterministic_replay(snapshot_digest), max(2, min(iterations, 30))
    )
    verify_timing = _time_ms(
        lambda: store.verify_snapshot(snapshot_digest), max(2, min(iterations, 30))
    )
    firing = FiringControl(interval=1)
    firing_report = firing.check(
        store,
        snapshot_digest,
        store.verify_snapshot(snapshot_digest)["manifest"],
        store.verify_snapshot(snapshot_digest)["layers"],
        force=True,
    )
    speedup = (
        round(cold_timing["median_ms"] / restore_timing["median_ms"], 4)
        if restore_timing["median_ms"] > 0
        else None
    )
    overhead_ratio = (
        round(restore_timing["median_ms"] / cold_timing["median_ms"], 4)
        if cold_timing["median_ms"] > 0
        else None
    )
    verdict = do_restore()
    return {
        "schema": BENCH_SCHEMA,
        "protocol": "tekmerion-math-state-snapshot-bench",
        "version": 1,
        "fixture": {
            "entries_per_layer": entries_per_layer,
            "layers": len(layers),
            "snapshot_digest": snapshot_digest,
            "kernel_fingerprint_origin": "synthetic-prototype-fixture-not-a-hol-kernel-run",
            "image_pins_used": {
                "arch": "arm",
                "manifest_sha256": witness["manifest_sha256"],
                "image_freeze_digest": witness["image_freeze_digest"],
            },
        },
        "timings_ms": {
            "restore_full_fence": restore_timing,
            "store_startup:image_pin_verify": startup_timing,
            "cold_rebuild_create": cold_timing,
            "branch": branch_timing,
            "diff": diff_timing,
            "merge": merge_timing,
            "deterministic_replay": replay_timing,
            "verify_snapshot": verify_timing,
        },
        "restoration_overhead": {
            "cold_vs_restored_speedup_multiplier": speedup,
            "restore_over_cold_ratio": overhead_ratio,
            "matched_scope": "same synthetic 9-layer state; cold = create fresh content-addressed store from scratch; restored = full trust-fence restore (hashes, witness pins, transition replay, fingerprint, isolation)",
        },
        "firing_control": firing_report,
        "restore_verdict_summary": {
            "status": verdict["status"],
            "snapshot_digest": verdict["snapshot_digest"],
            "state_digest": verdict["state_digest"],
            "definitions_table_digest": verdict["definitions_table_digest"],
            "kernel_fingerprint": verdict["kernel_fingerprint"],
            "parent_state_unchanged": verdict["parent_state_unchanged"],
            "kernel_fingerprint_verified_before_obligation": verdict[
                "kernel_fingerprint_verified_before_obligation"
            ],
        },
        "honest_scope": {
            "hol_kernel_speedup_claimed": False,
            "coverage_reserve_admission_claimed": False,
            "kernel_state_serialization_implemented": False,
            "kernel_fingerprint_is_synthetic_fixture": True,
            "note": "Measurements cover the standalone Python prototype's restore/startup verification and cold rebuild on a synthetic layered fixture. No theorem value is marshaled; the kernel-state fingerprint is supplied by a trusted replay witness and verified for equality. A real HOL end-to-end restoration multiplier is not claimed; kernel-level restore is blocked because marshaling theorem values is forbidden and cold kernel replay remains the only approved source of a kernel fingerprint.",
        },
    }


def validate_policy_cli() -> dict[str, Any]:
    store = SnapshotStore(ROOT_DEFAULT / ".bench" / "t11_118_10" / "policy_check_store")
    return {
        "ok": True,
        "layers": store.layers,
        "layer_count": len(store.layers),
        "tiers": sorted(store.policy["tier_policy"]),
        "prohibited_theorem_names": len(store.prohibited.theorem_names),
        "image_pins": {
            arch: {
                "manifest_sha256": store.image_pins(arch)["manifest_sha256"],
                "image_freeze_digest": store.image_pins(arch)["image_freeze_digest"],
            }
            for arch in ("arm", "x86")
        },
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("validate-policy")
    bench = sub.add_parser("bench")
    bench.add_argument("--workdir", required=True)
    bench.add_argument("--iterations", type=int, default=50)
    bench.add_argument("--entries", type=int, default=8)
    bench.add_argument("--out")
    args = parser.parse_args(argv)
    try:
        if args.command == "validate-policy":
            result = validate_policy_cli()
            print(
                "math_state_snapshot: OK "
                f"layers={result['layer_count']} tiers={','.join(result['tiers'])} "
                f"prohibited_theorem_names={result['prohibited_theorem_names']} "
                f"arm_manifest={result['image_pins']['arm']['manifest_sha256']} "
                f"arm_freeze={result['image_pins']['arm']['image_freeze_digest']}"
            )
            return 0
        if args.command == "bench":
            if args.iterations < 1 or args.entries < 1:
                raise SnapshotRefusal("bad-argument", "iterations and entries must be >= 1")
            report = run_benchmark(
                Path(args.workdir), iterations=args.iterations, entries_per_layer=args.entries
            )
            text = canonical_json(report)
            if args.out:
                out = Path(args.out)
                out.parent.mkdir(parents=True, exist_ok=True)
                out.write_text(text + "\n", encoding="utf-8")
            t = report["timings_ms"]
            print(
                "math_state_snapshot bench: "
                f"snapshot={report['fixture']['snapshot_digest']} "
                f"restore_median_ms={t['restore_full_fence']['median_ms']} "
                f"startup_pin_verify_median_ms={t['store_startup:image_pin_verify']['median_ms']} "
                f"cold_rebuild_median_ms={t['cold_rebuild_create']['median_ms']} "
                f"speedup_multiplier={report['restoration_overhead']['cold_vs_restored_speedup_multiplier']} "
                f"restore_over_cold_ratio={report['restoration_overhead']['restore_over_cold_ratio']} "
                f"branch_median_ms={t['branch']['median_ms']} "
                f"diff_median_ms={t['diff']['median_ms']} "
                f"merge_median_ms={t['merge']['median_ms']} "
                f"replay_median_ms={t['deterministic_replay']['median_ms']} "
                f"verify_median_ms={t['verify_snapshot']['median_ms']} "
                f"firing_match={report['firing_control']['match']} "
                f"state_digest={report['restore_verdict_summary']['state_digest']}"
            )
            return 0
        return 2
    except SnapshotRefusal as exc:
        print(f"math_state_snapshot: REFUSED reason={exc.reason} detail={exc.detail}", file=sys.stderr)
        return 3


if __name__ == "__main__":
    raise SystemExit(main())
