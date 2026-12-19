#!/usr/bin/env python3
"""Sealed-safe acceleration policy validator and contamination checker (T11.116.10).

This tool makes the three acceleration modes (``development``, ``production``
and independent ``sealed``) and their cache/content/provenance/isolation
boundary explicit and executable.  It complements, and does not weaken, the
existing isolation layers:

* ``tools/instruction_sim_cache.py`` -- task-local effect/prefix cache,
* ``tools/lemma_cache.py`` -- task-local content-addressed lemma cache,
* ``tools/library_trust_guard.py`` -- default-deny preloaded-image guard,
* ``tools/sealed_clean_image.py`` / ``sealed_clean_fork_server.ml`` -- frozen
  sealed-clean image, fork-child isolation and batch protocol.

Invariant
---------
Acceleration may change execution speed only; it never introduces information
unavailable under the sealed policy.  Content permitted in sealed mode is the
approved immutable kernel image, foundational builds, generic decoder tables
and task-local interning/factorisation.  Target certificates, obstructions,
development hints, cross-task learned relationships, prohibited theorem names,
and the Mont_help/Dev_moduli preloaded image are refused in sealed mode (and
refused as cache content in all modes for defense in depth).

The checker is fail-closed and machine-readable.  It is a policy + executable
test boundary, **not** a MAC and not a mechanised formal proof.

Usage
-----
    python3 tools/acceleration_policy.py validate
    python3 tools/acceleration_policy.py check-entry --entry ENTRY.json --mode sealed
    python3 tools/acceleration_policy.py check-manifest --manifest MANIFEST.json
    python3 tools/acceleration_policy.py check-isolation --request REQ.json --mode sealed
    python3 tools/acceleration_policy.py check-env LD_PRELOAD=...
    python3 tools/acceleration_policy.py firing-control --workdir DIR --out REPORT.json
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import sys
from pathlib import Path
from typing import Any, Iterable, Mapping, Sequence

ROOT_DEFAULT = Path(__file__).resolve().parent.parent
POLICY_REL = "research/sealed/acceleration-policy.json"
PROTOCOL = "tekmerion-sealed-safe-acceleration-policy"
SCHEMA = "tekmerion.sealed-safe-acceleration-policy/v1"
MANIFEST_PROTOCOL = "tekmerion-sealed-clean-image-manifest"
FIRING_SCHEMA = "tekmerion.sealed-safe-acceleration-firing-control/v1"
FIRING_TASK_ID = "t11111610-firing-control"
MAX_EVIDENCE_BLOB_BYTES = 8 * 1024 * 1024
MODES = ("development", "production", "sealed")
MODE_ALIASES = {
    "independent": "sealed",
    "independent-sealed": "sealed",
    "independent_sealed": "sealed",
    "independent sealed": "sealed",
}
REQUIRED_PERMITTED = {
    "approved_immutable_kernel_image",
    "foundational_builds",
    "generic_decoder_tables",
    "task_local_interning_factorisation",
}
REQUIRED_PROHIBITED = {
    "target_certificates",
    "obstructions",
    "dev_hints",
    "cross_task_learned_relationships",
    "prohibited_theorem_names",
    "mont_help_preloaded_image",
    "target_specific_proofs",
}
REQUIRED_CAPABILITIES = {
    "approved-immutable-kernel-image",
    "foundational-build",
    "generic-instruction-effect",
    "task-local-prefix-simulation",
    "content-addressed-lemma",
    "task-local-interning-factorisation",
}
KIND_CAPABILITY = {
    "instruction-effect": "generic-instruction-effect",
    "prefix-simulation": "task-local-prefix-simulation",
    "lemma": "content-addressed-lemma",
}
SAFE_TOKEN_RE = re.compile(r"^[A-Za-z0-9._-]+$")
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
SAMPLE_OBJECTS = (
    "tests/fixtures/bench/s2n-bignum/arm/generic/bignum_add.o",
    "tests/fixtures/bench/s2n-bignum/x86/generic/bignum_add.o",
)
COMMITTED_FIRING_REPORT = "research/receipts/xcii724-instruction-sim-cache-report.json"


class PolicyRefusal(Exception):
    """A policy, cache-entry, manifest, environment or isolation check failed."""

    def __init__(self, reason: str, detail: str = "") -> None:
        self.reason = reason
        self.detail = detail
        super().__init__(f"{reason}: {detail}" if detail else reason)


def canonical_json(obj: Any) -> str:
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True)


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _strict_json_loads(text: str) -> Any:
    def no_duplicates(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
        out: dict[str, Any] = {}
        for key, value in pairs:
            if key in out:
                raise PolicyRefusal("duplicate-json-key", key)
            out[key] = value
        return out

    try:
        return json.loads(text, object_pairs_hook=no_duplicates)
    except PolicyRefusal:
        raise
    except (json.JSONDecodeError, ValueError) as exc:
        raise PolicyRefusal("malformed-json", str(exc)) from exc


def _require(condition: bool, reason: str, detail: str = "") -> None:
    if not condition:
        raise PolicyRefusal(reason, detail)


def normalize_mode(mode: str) -> str:
    value = (mode or "").strip().lower()
    value = MODE_ALIASES.get(value, value)
    if value not in MODES:
        raise PolicyRefusal("bad-mode", f"unsupported mode {mode!r}")
    return value


def load_policy(path: Path | None = None) -> dict[str, Any]:
    policy_path = Path(path) if path is not None else ROOT_DEFAULT / POLICY_REL
    if not policy_path.is_file():
        raise PolicyRefusal("policy-missing", str(policy_path))
    data = _strict_json_loads(policy_path.read_text(encoding="utf-8"))
    _require(isinstance(data, dict), "policy-schema", "root must be an object")
    return data


def _iter_string_values(obj: Any, path: str = "$") -> Iterable[tuple[str, str]]:
    if isinstance(obj, str):
        yield path, obj
    elif isinstance(obj, dict):
        for key, value in obj.items():
            yield f"{path}.{key}", key if isinstance(key, str) else str(key)
            yield from _iter_string_values(value, f"{path}.{key}")
    elif isinstance(obj, list):
        for index, value in enumerate(obj):
            yield from _iter_string_values(value, f"{path}[{index}]")


def _contains_word(text: str, word: str) -> bool:
    return re.search(
        r"(?<![A-Za-z0-9_])" + re.escape(word) + r"(?![A-Za-z0-9_])", text
    ) is not None


def check_prohibited_text(
    policy: dict[str, Any],
    text: str,
    *,
    provenance: bool = False,
    context: str = "",
) -> None:
    """Refuse prohibited theorem/module/file names (and provenance terms)."""
    content = policy["cache_content"]
    for name in content.get("prohibited_theorem_names", []):
        if isinstance(name, str) and name and _contains_word(text, name):
            raise PolicyRefusal("prohibited-theorem-name", f"{name} in {context or 'text'}")
    lowered = text.lower()
    for name in content.get("prohibited_module_names", []):
        if isinstance(name, str) and name and name.lower() in lowered:
            raise PolicyRefusal(
                "prohibited-module-name", f"{name} in {context or 'text'}"
            )
    for name in content.get("prohibited_file_names", []):
        if isinstance(name, str) and name and name.lower() in lowered:
            raise PolicyRefusal(
                "prohibited-file-name", f"{name} in {context or 'text'}"
            )
    if provenance:
        for term in content.get("prohibited_provenance_terms", []):
            if isinstance(term, str) and term and term.lower() in lowered:
                raise PolicyRefusal(
                    "prohibited-provenance", f"term {term!r} in {context or 'text'}"
                )


def check_text_document(policy: dict[str, Any], document: Any, context: str) -> None:
    for path, value in _iter_string_values(document):
        check_prohibited_text(policy, value, provenance=False, context=f"{context}:{path}")


def _theorem_names_from_source(root: Path, policy: dict[str, Any]) -> list[str]:
    rel = policy.get("cache_content", {}).get("prohibited_theorem_name_source", "")
    _require(isinstance(rel, str) and rel, "policy-theorem-source-missing")
    path = root / rel
    _require(path.is_file(), "policy-theorem-source-missing", str(path))
    names: list[str] = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.startswith("thm="):
            names.append(line[len("thm=") :].split(" ", 1)[0])
    return names


def check_manifest(
    policy: dict[str, Any],
    manifest_path: Path,
    *,
    meta_path: Path | None = None,
    allowlist_path: Path | None = None,
    root: Path = ROOT_DEFAULT,
) -> dict[str, Any]:
    """Verify a frozen sealed-clean manifest against allowlist and committed meta."""
    manifest_path = Path(manifest_path)
    _require(manifest_path.is_file(), "manifest-missing", str(manifest_path))
    raw = manifest_path.read_bytes()
    try:
        manifest = _strict_json_loads(raw.decode("utf-8"))
    except UnicodeDecodeError as exc:
        raise PolicyRefusal("manifest-unreadable", str(exc)) from exc
    _require(isinstance(manifest, dict), "manifest-schema", "root must be object")
    _require(manifest.get("protocol") == MANIFEST_PROTOCOL, "manifest-protocol",
             str(manifest.get("protocol")))
    _require(manifest.get("version") == 1, "manifest-version", str(manifest.get("version")))
    arch = manifest.get("arch")
    _require(arch in ("arm", "x86"), "manifest-arch", str(arch))
    freeze = manifest.get("freeze_digest")
    _require(isinstance(freeze, str) and HEX64_RE.match(freeze or ""),
             "manifest-freeze-digest-missing")
    body = dict(manifest)
    body.pop("freeze_digest", None)
    expected_freeze = sha256_bytes(canonical_json(body).encode("utf-8"))
    _require(freeze == expected_freeze, "freeze-digest-mismatch",
             f"manifest={freeze} computed={expected_freeze}")

    boundary = policy.get("image_boundary", {})
    if allowlist_path is None:
        allowlist_path = root / boundary.get("allowlist", "research/sealed/sealed-clean/allowlist.json")
    allowlist_path = Path(allowlist_path)
    _require(allowlist_path.is_file(), "allowlist-missing", str(allowlist_path))
    allow_sha = sha256_file(allowlist_path)
    _require(manifest.get("allowlist_sha256") == allow_sha, "allowlist-sha256-mismatch",
             f"manifest={manifest.get('allowlist_sha256')} actual={allow_sha}")
    allowlist = _strict_json_loads(allowlist_path.read_text(encoding="utf-8"))
    _require(isinstance(allowlist, dict), "allowlist-schema", "root must be object")
    construction = allowlist.get("construction", {})
    for flag in ("development_session_deletion", "mont_help_loaded",
                 "mont_help_image_loaded", "target_specific_proofs"):
        _require(construction.get(flag) is False, "allowlist-construction",
                 f"{flag} must be false")

    content = policy["cache_content"]
    forbidden_names = set(content.get("prohibited_file_names", []))
    forbidden_modules = [str(x) for x in content.get("prohibited_module_names", [])]
    image_files = manifest.get("image_files")
    _require(isinstance(image_files, list) and image_files, "manifest-image-files")
    seen_paths: set[str] = set()
    for rec in image_files:
        _require(isinstance(rec, dict), "manifest-image-record")
        rel = rec.get("path")
        _require(isinstance(rel, str) and rel, "manifest-image-path")
        seen_paths.add(rel)
        base = Path(rel).name
        _require(base not in forbidden_names and not base.startswith(
            "TEKMERION_PRELOADED_IMAGE_MARKER"),
            "prohibited-file-name", rel)
        check_prohibited_text(policy, rel, context="manifest-image-files")
        for module in forbidden_modules:
            if module.lower() in base.lower():
                raise PolicyRefusal("prohibited-module-name", f"{module} in {rel}")
    _require("allowlist.json" in seen_paths, "manifest-allowlist-file-missing")

    if meta_path is None:
        meta_rel = f"research/sealed/sealed-clean/meta.{arch}.ml"
        meta_path = root / meta_rel
    meta_path = Path(meta_path)
    _require(meta_path.is_file(), "meta-missing", str(meta_path))
    meta_text = meta_path.read_text(encoding="utf-8")
    want_manifest = sha256_bytes(raw)
    _require(f'expected_manifest_sha256 = "{want_manifest}"' in meta_text,
             "manifest-sha256-mismatch", want_manifest)
    _require(f'freeze_digest = "{freeze}"' in meta_text,
             "meta-freeze-digest-mismatch", str(freeze))
    _require(f'let arch = "{arch}"' in meta_text or f'arch = "{arch}"' in meta_text,
             "meta-arch-mismatch", str(arch))
    return {
        "ok": True,
        "arch": arch,
        "manifest_sha256": want_manifest,
        "freeze_digest": freeze,
        "allowlist_sha256": allow_sha,
        "image_files": len(image_files),
    }


def check_server_enforcement(
    policy: dict[str, Any], root: Path = ROOT_DEFAULT
) -> dict[str, Any]:
    """Check the executable isolation boundary markers in the existing tools."""
    iso = policy.get("isolation", {})
    server_spec = iso.get("server", {})
    server_path = root / "tools/sealed_clean_fork_server.ml"
    _require(server_path.is_file(), "server-source-missing", str(server_path))
    server = server_path.read_text(encoding="utf-8")
    for marker in server_spec.get("required_markers", []):
        _require(marker in server, "server-enforcement-missing", str(marker))
    for marker in server_spec.get("forbidden_markers", []):
        _require(marker not in server, "server-forbidden-marker", str(marker))

    driver_spec = iso.get("capture_driver", {})
    driver_path = root / "tools/sealed_clean_capture.py"
    _require(driver_path.is_file(), "capture-driver-missing", str(driver_path))
    driver = driver_path.read_text(encoding="utf-8")
    for marker in driver_spec.get("required_markers", []):
        _require(marker in driver, "capture-driver-enforcement-missing", str(marker))
    for marker in driver_spec.get("forbidden_markers", []):
        _require(marker not in driver, "capture-driver-forbidden-marker", str(marker))

    guard_spec = iso.get("library_guard", {})
    guard_path = root / guard_spec.get("path", "tools/library_trust_guard.py")
    _require(guard_path.is_file(), "library-guard-missing", str(guard_path))
    guard = guard_path.read_text(encoding="utf-8")
    for marker in guard_spec.get("required_markers", []):
        _require(marker in guard, "library-guard-enforcement-missing", str(marker))
    return {"ok": True, "server": str(server_path), "driver": str(driver_path),
            "library_guard": str(guard_path)}


def validate_policy(
    policy: dict[str, Any],
    *,
    root: Path = ROOT_DEFAULT,
    check_repo: bool = True,
) -> dict[str, Any]:
    """Fail-closed validation of the policy and its alignment with existing tools."""
    root = Path(root)
    _require(policy.get("protocol") == PROTOCOL, "policy-protocol", str(policy.get("protocol")))
    _require(policy.get("version") == 1, "policy-version", str(policy.get("version")))
    _require(policy.get("schema") == SCHEMA, "policy-schema", str(policy.get("schema")))
    _require(policy.get("status") == "enforced", "policy-status", str(policy.get("status")))
    invariant = policy.get("invariant")
    _require(isinstance(invariant, dict), "policy-invariant-missing")
    _require(invariant.get("id") == "acceleration-speed-only", "policy-invariant-id")
    statement = invariant.get("statement")
    _require(isinstance(statement, str) and "speed only" in statement,
             "policy-invariant-statement")
    _require("not a MAC" in str(invariant.get("formality", "")).lower()
             or "not a mac" in str(invariant.get("formality", "")).lower(),
             "policy-formality-claim")

    modes = policy.get("modes")
    _require(isinstance(modes, dict) and set(modes) == set(MODES), "policy-modes",
             str(sorted(modes) if isinstance(modes, dict) else type(modes).__name__))
    for mode in MODES:
        spec = modes[mode]
        _require(isinstance(spec, dict), "policy-mode-schema", mode)
        _require(spec.get("independent_sealed") is (mode == "sealed"),
                 "policy-independent-sealed", mode)
        permitted = set(spec.get("permitted_content_classes", []))
        prohibited = set(spec.get("prohibited_content_classes", []))
        _require(REQUIRED_PERMITTED <= permitted, "policy-permitted-content", mode)
        _require(REQUIRED_PROHIBITED <= prohibited, "policy-prohibited-content", mode)
        _require(spec.get("cross_task_reuse") is False, "policy-cross-task", mode)
        _require(isinstance(spec.get("namespace_policy"), str)
                 and spec["namespace_policy"], "policy-namespace-policy", mode)
        if mode == "sealed":
            _require("exact" in spec["namespace_policy"].lower()
                     and "task-" in spec["namespace_policy"], "policy-sealed-namespace", mode)
            _require("refused" in str(spec.get("preloaded_image_policy", "")).lower(),
                     "policy-sealed-preloaded", mode)

    content = policy.get("cache_content")
    _require(isinstance(content, dict), "policy-cache-content-missing")
    permitted_map = content.get("permitted")
    _require(isinstance(permitted_map, dict), "policy-permitted-map")
    _require(set(permitted_map) == REQUIRED_PERMITTED, "policy-permitted-set",
             str(sorted(permitted_map)))
    for label, description in permitted_map.items():
        _require(isinstance(description, str) and description, "policy-permitted-desc", label)
    for key in ("prohibited_in_sealed", "prohibited_in_all_modes"):
        values = content.get(key)
        _require(isinstance(values, (dict, list)), "policy-prohibited-map", key)
        names = set(values) if isinstance(values, dict) else set(values)
        _require(REQUIRED_PROHIBITED <= names, "policy-prohibited-set", key)
    terms = set(content.get("prohibited_provenance_terms", []))
    for required in ("certificate", "obstruction", "hint", "mont_help", "dev_moduli",
                     "preloaded", "target-proof", "target_proof", "search", "answer"):
        _require(required in terms, "policy-provenance-term-missing", required)

    theorem_names = content.get("prohibited_theorem_names")
    _require(isinstance(theorem_names, list) and theorem_names, "policy-theorem-names")
    _require(len(theorem_names) == len(set(theorem_names)), "policy-theorem-names-duplicate")
    for name in theorem_names:
        _require(isinstance(name, str) and SAFE_TOKEN_RE.match(name),
                 "policy-theorem-name-token", str(name))
    if check_repo:
        expected_names = _theorem_names_from_source(root, policy)
        _require(theorem_names == expected_names, "policy-theorem-name-drift",
                 f"policy={len(theorem_names)} source={len(expected_names)}")

    provenance = policy.get("provenance")
    _require(isinstance(provenance, dict), "policy-provenance-missing")
    _require(set(provenance.get("required_fields", [])) == {"source", "basis", "tags"},
             "policy-provenance-fields")
    capabilities = provenance.get("capabilities")
    _require(isinstance(capabilities, dict), "policy-capabilities-missing")
    _require(REQUIRED_CAPABILITIES <= set(capabilities), "policy-capabilities-set",
             str(sorted(capabilities)))
    prohibited_caps = set(provenance.get("prohibited_capabilities", []))
    _require(not (set(capabilities) & prohibited_caps), "policy-capability-conflict")
    prohibited_sources = set(provenance.get("prohibited_sources", []))
    for name, spec in capabilities.items():
        _require(isinstance(spec, dict), "policy-capability-schema", name)
        _require(name not in prohibited_caps, "policy-capability-prohibited", name)
        _require(spec.get("content_class") in permitted_map, "policy-capability-content", name)
        _require(isinstance(spec.get("basis"), str) and spec["basis"],
                 "policy-capability-basis", name)
        _require(set(spec.get("allowed_modes", [])) <= set(MODES),
                 "policy-capability-modes", name)
        sources = spec.get("sources")
        _require(isinstance(sources, dict), "policy-capability-sources", name)
        for mode in MODES:
            for source in sources.get(mode, []):
                _require(isinstance(source, str) and source, "policy-source-token", name)
                _require(source not in prohibited_sources, "policy-source-prohibited", source)
    _require(capabilities["generic-instruction-effect"]["basis"] == "instruction-bytes-and-arch",
             "policy-effect-basis")
    _require(capabilities["task-local-prefix-simulation"]["basis"] == "unchanged-prefix",
             "policy-prefix-basis")
    _require(capabilities["content-addressed-lemma"]["basis"] == "full-lemma-identity",
             "policy-lemma-basis")
    _require("local-recheck" in capabilities["content-addressed-lemma"]["sources"]["development"],
             "policy-lemma-dev-source")
    _require(
        capabilities["content-addressed-lemma"]["sources"]["sealed"] == ["sealed-task-local-recheck"],
        "policy-lemma-sealed-source",
    )

    namespace = policy.get("namespace")
    _require(isinstance(namespace, dict), "policy-namespace-missing")
    _require(namespace.get("sealed_exact_namespace") is True, "policy-sealed-exact-namespace")
    _require(namespace.get("cross_task_reuse") is False, "policy-namespace-cross-task")
    _require(namespace.get("immutable_entries") is True, "policy-namespace-immutable")
    flags = set(namespace.get("entry_write", {}).get("flags", []))
    _require({"O_CREAT", "O_EXCL", "O_NOFOLLOW"} <= flags, "policy-namespace-write-flags")
    _require(namespace.get("entry_write", {}).get("mode") == "0444", "policy-namespace-write-mode")

    isolation = policy.get("isolation")
    _require(isinstance(isolation, dict), "policy-isolation-missing")
    _require(isolation.get("required_in_modes") == ["production", "sealed"] or
             set(isolation.get("required_in_modes", [])) == {"production", "sealed"},
             "policy-isolation-modes")
    _require(isolation.get("inherited_fds", {}).get("closed_above") == 2,
             "policy-inherited-fds")
    _require(isolation.get("inherited_fds", {}).get("child_open_fds") == [0, 1, 2],
             "policy-child-open-fds")
    temp = isolation.get("temp_directories", {})
    _require(temp.get("private_per_job") is True and temp.get("fresh") is True
             and temp.get("shared") is False and temp.get("purged_after") is True
             and temp.get("path_overlap_refused") is True, "policy-temp-dirs")
    env = isolation.get("environment", {})
    env_vars = set(env.get("prohibited_variables", []))
    for required in ("LD_PRELOAD", "LD_AUDIT", "TEKMERION_PRELOADED_IMAGE",
                     "TEKMERION_PRELOADED_IMAGE_MARKER", "MONT_HELP_IMAGE"):
        _require(required in env_vars, "policy-env-variable-missing", required)
    _require(env.get("refuse_if_set_nonempty") is True and
             env.get("refuse_if_value_contains_token") is True, "policy-env-flags")
    cross = isolation.get("cross_worker", {})
    for flag in ("fresh_cow_child_per_job", "no_cross_worker_channel",
                 "plugin_loaded_in_child_only", "no_setsid",
                 "ordered_batch_responses", "distinct_pids",
                 "parent_state_verified_unchanged"):
        _require(cross.get(flag) is True, "policy-cross-worker-flag", flag)
    for marker in ("Unix.setsid", "Marshal.from_string"):
        _require(marker in isolation.get("server", {}).get("forbidden_markers", []),
                 "policy-server-forbidden-marker-missing", marker)
    for marker in ("close_fds_above_two", "check_environment", "purge_contents",
                   "paths_conflict", "batch-path-overlap"):
        _require(marker in isolation.get("server", {}).get("required_markers", []),
                 "policy-server-marker-missing", marker)

    _require(policy.get("max_evidence_blob_bytes") == MAX_EVIDENCE_BLOB_BYTES,
             "policy-blob-limit", str(policy.get("max_evidence_blob_bytes")))

    summary: dict[str, Any] = {
        "ok": True,
        "policy": policy.get("source_of_truth", POLICY_REL),
        "modes": list(MODES),
        "permitted_content_classes": sorted(REQUIRED_PERMITTED),
        "prohibited_content_classes": sorted(REQUIRED_PROHIBITED),
        "prohibited_theorem_names": len(theorem_names),
        "capabilities": sorted(capabilities),
    }
    if check_repo:
        # Align with the two existing isolated cache modules and their constants.
        tools_dir = root / "tools"
        if str(tools_dir) not in sys.path:
            sys.path.insert(0, str(tools_dir))
        try:
            import instruction_sim_cache as isc  # type: ignore
            import lemma_cache as lc  # type: ignore
        except Exception as exc:  # pragma: no cover - import failure is a refusal
            raise PolicyRefusal("cache-tool-import-failed", str(exc)) from exc
        _require(tuple(isc.MODES) == MODES, "policy-instruction-cache-modes")
        _require(tuple(lc.MODES) == MODES, "policy-lemma-cache-modes")
        _require("generic-instruction-effect" in capabilities, "policy-effect-capability")
        _require(isc.CAP_EFFECT == "generic-instruction-effect", "policy-effect-cap")
        _require(isc.CAP_PREFIX == "task-local-prefix-simulation", "policy-prefix-cap")
        _require(capabilities["generic-instruction-effect"]["sources"]["sealed"]
                 == ["approved-decoder"], "policy-effect-sealed-source")
        _require(capabilities["task-local-prefix-simulation"]["sources"]["sealed"]
                 == ["task-local-simulation"], "policy-prefix-sealed-source")
        _require(lc.CAP_LEMMA == "content-addressed-lemma", "policy-lemma-cap")
        _require(capabilities["content-addressed-lemma"]["sources"]["development"]
                 == [lc.PROVENANCE_SOURCE_LOCAL], "policy-lemma-local-source")
        _require(capabilities["content-addressed-lemma"]["sources"]["sealed"]
                 == [lc.PROVENANCE_SOURCE_SEALED], "policy-lemma-sealed-source")
        for term in isc.PROHIBITED_PROVENANCE_TERMS:
            _require(term in terms, "policy-instruction-term-missing", term)
        for term in lc.PROHIBITED_PROVENANCE_TERMS:
            _require(term in terms, "policy-lemma-term-missing", term)

        allowlist_path = root / policy["image_boundary"]["allowlist"]
        _require(allowlist_path.is_file(), "allowlist-missing", str(allowlist_path))
        allowlist = _strict_json_loads(allowlist_path.read_text(encoding="utf-8"))
        for key, policy_key in (
            ("prohibited_module_names", "prohibited_module_names"),
            ("prohibited_file_names", "prohibited_file_names"),
            ("prohibited_plugin_tokens", "prohibited_environment_value_tokens"),
        ):
            _require(set(allowlist.get(key, [])) <= set(content.get(policy_key, [])),
                     "policy-allowlist-drift", key)
        for rel in policy["image_boundary"].get("frozen_manifests", []):
            arch = "arm" if ".arm." in rel else "x86"
            check_manifest(
                policy,
                root / rel,
                meta_path=root / f"research/sealed/sealed-clean/meta.{arch}.ml",
                allowlist_path=allowlist_path,
                root=root,
            )
        check_server_enforcement(policy, root)
        summary["manifests_verified"] = len(
            policy["image_boundary"].get("frozen_manifests", [])
        )
    return summary


def check_entry_document(
    policy: dict[str, Any],
    entry: Any,
    *,
    mode: str = "sealed",
    task_id: str | None = None,
    namespace: str | None = None,
) -> dict[str, Any]:
    """Validate a cache entry document against policy provenance/content/scope."""
    mode = normalize_mode(mode)
    _require(isinstance(entry, dict), "entry-schema-mismatch", "root must be object")
    check_text_document(policy, entry, "entry")

    if "payload_sha256" in entry and "payload" in entry:
        got = sha256_bytes(canonical_json(entry["payload"]).encode("utf-8"))
        _require(entry["payload_sha256"] == got, "payload-hash-mismatch",
                 f"entry={entry['payload_sha256']} computed={got}")
    if "entry_sha256" in entry:
        body = {k: v for k, v in entry.items() if k != "entry_sha256"}
        got = sha256_bytes(canonical_json(body).encode("utf-8"))
        _require(entry["entry_sha256"] == got, "entry-hash-mismatch",
                 f"entry={entry['entry_sha256']} computed={got}")

    _require("provenance" in entry and isinstance(entry.get("provenance"), dict),
             "missing-provenance")
    _require("capability" in entry and isinstance(entry.get("capability"), str),
             "missing-capability")
    _require("scope" in entry and isinstance(entry.get("scope"), dict), "missing-scope")

    provenance = entry["provenance"]
    _require(set(provenance) == {"source", "basis", "tags"}, "entry-schema-mismatch",
             "provenance keys")
    source = provenance.get("source")
    basis = provenance.get("basis")
    tags = provenance.get("tags")
    _require(isinstance(source, str) and source, "entry-schema-mismatch", "provenance source")
    _require(isinstance(basis, str) and basis, "entry-schema-mismatch", "provenance basis")
    _require(isinstance(tags, list) and all(isinstance(t, str) for t in tags),
             "entry-schema-mismatch", "provenance tags")
    haystack = " ".join([source, basis, *tags])
    check_prohibited_text(policy, haystack, provenance=True, context="provenance")

    capability = entry["capability"]
    provenance_policy = policy["provenance"]
    _require(capability not in set(provenance_policy.get("prohibited_capabilities", [])),
             "prohibited-capability", capability)
    _require(capability in provenance_policy["capabilities"], "capability-refused",
             capability)
    cap_spec = provenance_policy["capabilities"][capability]
    _require(mode in cap_spec.get("allowed_modes", []), "capability-mode-refused",
             f"{capability} in {mode}")
    allowed_sources = cap_spec.get("sources", {}).get(mode, [])
    _require(source in allowed_sources,
             "sealed-provenance-refused" if mode == "sealed" else "provenance-source-refused",
             f"source {source!r} for {capability} in {mode}")
    _require(source not in set(provenance_policy.get("prohibited_sources", [])),
             "prohibited-provenance-source", source)
    _require(basis == cap_spec.get("basis"), "provenance-basis-mismatch",
             f"expected {cap_spec.get('basis')!r} got {basis!r}")

    content_class = cap_spec.get("content_class")
    _require(content_class in policy["modes"][mode]["permitted_content_classes"],
             "prohibited-cache-content", f"{content_class} in {mode}")
    _require(content_class not in policy["modes"][mode]["prohibited_content_classes"],
             "prohibited-cache-content", f"{content_class} in {mode}")

    kind = entry.get("kind")
    if isinstance(kind, str) and kind in KIND_CAPABILITY:
        _require(capability == KIND_CAPABILITY[kind], "capability-refused",
                 f"kind {kind} requires {KIND_CAPABILITY[kind]}")

    scope = entry["scope"]
    _require(set(scope) == {"mode", "namespace", "task_id"}, "entry-schema-mismatch",
             "scope keys")
    _require(all(isinstance(scope.get(key), str) for key in ("mode", "namespace", "task_id")),
             "entry-schema-mismatch", "scope types")
    try:
        scope_mode = normalize_mode(scope["mode"])
    except PolicyRefusal:
        raise PolicyRefusal("scope-mode-invalid", str(scope["mode"]))
    scope_task = scope["task_id"]
    scope_namespace = scope["namespace"]
    if mode == "sealed":
        _require(scope_mode == "sealed", "sealed-cross-task-reuse",
                 f"non-sealed scope {scope_mode!r} in sealed mode")
        _require(scope_namespace == f"task-{scope_task}", "sealed-namespace-refused",
                 f"namespace {scope_namespace!r} for task {scope_task!r}")
        if task_id is not None:
            _require(scope_task == task_id, "sealed-cross-task-reuse",
                     f"scope task {scope_task!r} != {task_id!r}")
        if namespace is not None:
            _require(scope_namespace == namespace, "sealed-cross-task-reuse",
                     f"scope namespace {scope_namespace!r} != {namespace!r}")
    else:
        _require(scope_mode == mode, "scope-mismatch",
                 f"scope mode {scope_mode!r} != {mode!r}")
        _require(scope_namespace == f"task-{scope_task}"
                 or scope_namespace.startswith(f"task-{scope_task}-"),
                 "namespace-outside-task", scope_namespace)
        if task_id is not None:
            _require(scope_task == task_id, "cross-task-cache-entry",
                     f"scope task {scope_task!r} != {task_id!r}")
        if namespace is not None:
            _require(scope_namespace == namespace, "scope-mismatch", scope_namespace)
    if task_id is not None and scope_task != task_id:
        raise PolicyRefusal("cross-task-cache-entry",
                            f"{scope_task!r} != {task_id!r}")
    return {
        "ok": True,
        "mode": mode,
        "capability": capability,
        "content_class": content_class,
        "source": source,
        "basis": basis,
        "scope": dict(scope),
    }


def _parse_env(env: Mapping[str, str] | Iterable[str]) -> dict[str, str]:
    if isinstance(env, Mapping):
        if not all(isinstance(k, str) and isinstance(v, str) for k, v in env.items()):
            raise PolicyRefusal("bad-environment", "environment must map strings")
        return dict(env)
    out: dict[str, str] = {}
    for item in env:
        if not isinstance(item, str) or "=" not in item:
            raise PolicyRefusal("bad-environment", repr(item))
        key, value = item.split("=", 1)
        out[key] = value
    return out


def check_environment(
    policy: dict[str, Any],
    env: Mapping[str, str] | Iterable[str],
    *,
    mode: str = "sealed",
) -> dict[str, Any]:
    """Refuse prohibited environment variables or prohibited value tokens."""
    mode = normalize_mode(mode)
    mapping = _parse_env(env)
    env_spec = policy["isolation"]["environment"]
    prohibited_vars = set(env_spec.get("prohibited_variables", []))
    extra_prohibited = {"FDS", "FDS_HOME", "FDS_PATH"}
    tokens = [str(t) for t in env_spec.get("prohibited_value_tokens", [])]
    for name, value in mapping.items():
        if (name in prohibited_vars
                or name in extra_prohibited
                or name.startswith("TEKMERION_PRELOADED_IMAGE_MARKER")
                or name.startswith("FDS_")) and value != "":
            raise PolicyRefusal("prohibited-env", name)
        for token in tokens:
            if token and token in value:
                raise PolicyRefusal("prohibited-env-value-token", token)
        for theorem in policy["cache_content"].get("prohibited_theorem_names", []):
            if theorem and theorem in value:
                raise PolicyRefusal("prohibited-theorem-name-in-env", f"{theorem} in {name}")
    return {"ok": True, "mode": mode, "variables": len(mapping)}


def _is_within(child: str, parent: str) -> bool:
    child_n = os.path.normpath(child)
    parent_n = os.path.normpath(parent)
    return child_n == parent_n or child_n.startswith(parent_n.rstrip("/") + "/")


def _paths_overlap(a: str, b: str) -> bool:
    return _is_within(a, b) or _is_within(b, a)


def _abs_clean_path(value: Any, label: str) -> str:
    _require(isinstance(value, str) and value.startswith("/") and "\x00" not in value
             and "/../" not in value and not value.endswith("/..")
             and "/./" not in value, "bad-path", f"{label}={value!r}")
    return os.path.normpath(value)


def _owner_mode(value: Any) -> int:
    if isinstance(value, int):
        return value & 0o777
    if isinstance(value, str):
        text = value.strip().lower()
        try:
            if text.startswith("0o"):
                return int(text, 8) & 0o777
            if all(c in "01234567" for c in text) and len(text) == 4 and text.startswith("0"):
                return int(text, 8) & 0o777
            return int(text, 8) & 0o777
        except ValueError as exc:
            raise PolicyRefusal("bad-workdir-mode", value) from exc
    raise PolicyRefusal("bad-workdir-mode", repr(value))


def check_isolation(
    policy: dict[str, Any],
    request: Mapping[str, Any],
    *,
    mode: str = "sealed",
) -> dict[str, Any]:
    """Validate process/FD/temp/env/cross-worker isolation request or witness."""
    mode = normalize_mode(mode)
    _require(isinstance(request, Mapping), "isolation-schema", "request must be object")
    if request.get("shared_temp_dirs"):
        raise PolicyRefusal("shared-temp-directory", str(request["shared_temp_dirs"][0]))
    jobs = request.get("jobs")
    _require(isinstance(jobs, list) and jobs, "isolation-no-jobs")
    seen_ids: set[str] = set()
    seen_pids: set[int] = set()
    paths_by_job: list[tuple[str, list[str]]] = []
    workdirs: list[str] = []
    for index, job in enumerate(jobs):
        _require(isinstance(job, Mapping), "isolation-job-schema", str(index))
        job_id = job.get("id")
        _require(isinstance(job_id, str) and SAFE_TOKEN_RE.match(job_id),
                 "bad-job-id", repr(job_id))
        _require(job_id not in seen_ids, "duplicate-worker-id", job_id)
        seen_ids.add(job_id)
        if "pid" in job:
            pid = job["pid"]
            _require(isinstance(pid, int) and pid > 0, "bad-pid", repr(pid))
            _require(pid not in seen_pids, "cross-worker-pid-duplicate", str(pid))
            seen_pids.add(pid)

        inherited = job.get("inherited_fds", [])
        _require(isinstance(inherited, list), "bad-inherited-fds", job_id)
        if any(fd != 0 and fd != 1 and fd != 2 for fd in inherited) or inherited:
            # Any reported inherited descriptor is an attack; only 0/1/2 are allowed.
            if inherited:
                raise PolicyRefusal("inherited-fd-open", f"{job_id}:{inherited}")
        open_fds = job.get("open_fds", [0, 1, 2])
        _require(isinstance(open_fds, list) and all(isinstance(fd, int) for fd in open_fds),
                 "bad-open-fds", job_id)
        if any(fd > 2 for fd in open_fds):
            raise PolicyRefusal("inherited-fd-open", f"{job_id}:open_fds={open_fds}")
        _require(sorted(open_fds) == [0, 1, 2], "open-fds-invalid",
                 f"{job_id}:{open_fds}")

        workdir = _abs_clean_path(job.get("workdir"), "workdir")
        _require(_owner_mode(job.get("workdir_mode", "0700")) == 0o700,
                 "workdir-not-0700", f"{job_id}:{job.get('workdir_mode')}")
        _require(job.get("workdir_fresh", True) is True, "workdir-not-fresh", job_id)
        _require(job.get("workdir_owner_ok", True) is True, "workdir-wrong-owner", job_id)
        _require(job.get("cleanup", True) is True, "cleanup-not-requested", job_id)
        _require(job.get("scratch_purged", True) is True, "scratch-not-purged", job_id)
        if workdir in workdirs:
            raise PolicyRefusal("shared-temp-directory", workdir)
        for other in workdirs:
            if _paths_overlap(workdir, other):
                raise PolicyRefusal("shared-temp-directory", f"{workdir} overlaps {other}")
        workdirs.append(workdir)

        out_path = _abs_clean_path(job.get("out", f"{workdir}/out"), "out")
        iso_path = _abs_clean_path(job.get("isolation", f"{workdir}/isolation"), "isolation")
        if job.get("plugin_loaded_in_parent") is True or (
            "plugin_loaded_in" in job and job.get("plugin_loaded_in") != "child"
        ):
            raise PolicyRefusal("plugin-loaded-in-parent", job_id)
        if job.get("parent_unchanged") is False:
            raise PolicyRefusal("parent-state-mutated", job_id)
        if job.get("setsid") is True or job.get("pgrp_equal") is False:
            raise PolicyRefusal("cross-worker-process-group", job_id)
        channels = job.get("cross_worker_channels", [])
        if channels:
            raise PolicyRefusal("cross-worker-channel", f"{job_id}:{channels[0]}")
        if job.get("shared_channel") or job.get("shared_socket"):
            raise PolicyRefusal("cross-worker-channel", job_id)
        if "environment" in job:
            check_environment(policy, job["environment"], mode=mode)
        paths_by_job.append((job_id, [workdir, out_path, iso_path]))

    for i in range(len(paths_by_job)):
        id_a, paths_a = paths_by_job[i]
        for j in range(i + 1, len(paths_by_job)):
            id_b, paths_b = paths_by_job[j]
            for a in paths_a:
                for b in paths_b:
                    if _paths_overlap(a, b):
                        raise PolicyRefusal("cross-worker-path-overlap",
                                            f"{id_a}:{a} vs {id_b}:{b}")
    return {"ok": True, "mode": mode, "jobs": len(jobs),
            "inherited_fds_empty": True, "private_temp_dirs": True}


def _disassemble_and_simulate(root: Path, workdir: Path, mode: str) -> dict[str, Any]:
    tools_dir = root / "tools"
    if str(tools_dir) not in sys.path:
        sys.path.insert(0, str(tools_dir))
    import instruction_sim_cache as isc  # type: ignore

    context_info = isc.default_context(root)
    context = isc.context_from_digests(context_info["context"])
    if (workdir / "sealed").exists():
        shutil.rmtree(workdir / "sealed")
    cache = isc.InstructionSimCache(
        workdir, context=context, mode=mode, task_id=FIRING_TASK_ID
    )
    rows: list[dict[str, Any]] = []
    for rel in SAMPLE_OBJECTS:
        path = root / rel
        _require(path.is_file(), "firing-sample-missing", str(path))
        arch, instructions, _text = isc.disassemble_object(path, arch=None)
        uncached = isc.simulate_uncached(arch, instructions)
        cached = cache.simulate_routine(arch, instructions)
        replay = cache.simulate_routine(arch, instructions)
        uncached_sha = isc.state_digest(uncached)
        cached_sha = isc.state_digest(cached)
        replay_sha = isc.state_digest(replay)
        cached_equal = isc.canonical_json(cached) == isc.canonical_json(uncached)
        replay_equal = isc.canonical_json(replay) == isc.canonical_json(uncached)
        verdict = "identical" if (
            cached_equal and replay_equal and cached_sha == uncached_sha == replay_sha
        ) else "mismatch"
        rows.append({
            "path": rel,
            "sha256": isc.sha256_file(path),
            "arch": arch,
            "instruction_count": len(instructions),
            "cached_state_sha256": cached_sha,
            "uncached_state_sha256": uncached_sha,
            "cached_replay_state_sha256": replay_sha,
            "cached_equals_uncached": cached_equal,
            "cached_replay_equals_uncached": replay_equal,
            "verdict": verdict,
        })
    committed_path = root / COMMITTED_FIRING_REPORT
    committed_objects: dict[str, Any] = {}
    if committed_path.is_file():
        committed = json.loads(committed_path.read_text(encoding="utf-8"))
        committed_objects = {
            row.get("path"): row
            for row in committed.get("objects", [])
            if isinstance(row, dict)
        }
    matches_committed: list[bool] = []
    for row in rows:
        ref = committed_objects.get(row["path"])
        if ref is None:
            row["matches_committed_report"] = None
            continue
        ok = (
            ref.get("cached_state_sha256") == row["cached_state_sha256"]
            and ref.get("uncached_state_sha256") == row["uncached_state_sha256"]
            and ref.get("equal_to_uncached") is True
        )
        row["matches_committed_report"] = ok
        matches_committed.append(ok)
    matching_rows = sum(1 for row in rows if row["verdict"] == "identical")
    all_committed = bool(matches_committed) and all(matches_committed)
    report = {
        "schema": FIRING_SCHEMA,
        "mode": mode,
        "task_id": FIRING_TASK_ID,
        "invariant": "acceleration-speed-only",
        "sample_source": "committed fixture objects; cached path vs uncached reference",
        "committed_baseline": COMMITTED_FIRING_REPORT,
        "context": context.as_dict(),
        "rows": rows,
        "summary": {
            "rows": len(rows),
            "matching_rows": matching_rows,
            "mismatching_rows": len(rows) - matching_rows,
            "verdict_identical": matching_rows == len(rows),
            "matches_committed_report": (
                all_committed if committed_objects else None
            ),
        },
        "limits": (
            "Isolated effect-level cache firing control on committed ELF fixture "
            "objects; it is not a HOL kernel run and makes no kernel-speedup, "
            "coverage, admission or reserve claim."
        ),
    }
    return report


def run_firing_control(
    root: Path = ROOT_DEFAULT,
    *,
    workdir: Path,
    mode: str = "sealed",
    out_path: Path | None = None,
) -> dict[str, Any]:
    mode = normalize_mode(mode)
    workdir = Path(workdir)
    if not workdir.is_absolute():
        workdir = (Path(root) / workdir).resolve()
    workdir.mkdir(parents=True, exist_ok=True)
    report = _disassemble_and_simulate(Path(root), workdir, mode)
    if out_path is not None:
        out = Path(out_path)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return report


def _print_refusal(prefix: str, exc: PolicyRefusal) -> None:
    detail = f" detail={exc.detail}" if exc.detail else ""
    print(f"acceleration_policy: refused reason={exc.reason}{detail}", file=sys.stderr)


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument("--root", default=str(ROOT_DEFAULT))
    parser.add_argument("--policy", default="")
    sub = parser.add_subparsers(dest="command", required=True)

    p_validate = sub.add_parser("validate")
    p_validate.add_argument("--skip-repo", action="store_true")

    p_entry = sub.add_parser("check-entry")
    p_entry.add_argument("--entry", required=True)
    p_entry.add_argument("--mode", default="sealed")
    p_entry.add_argument("--task-id", default="")
    p_entry.add_argument("--namespace", default="")

    p_manifest = sub.add_parser("check-manifest")
    p_manifest.add_argument("--manifest", required=True)
    p_manifest.add_argument("--meta", default="")
    p_manifest.add_argument("--allowlist", default="")

    p_isolation = sub.add_parser("check-isolation")
    p_isolation.add_argument("--request", required=True)
    p_isolation.add_argument("--mode", default="sealed")

    p_env = sub.add_parser("check-env")
    p_env.add_argument("--mode", default="sealed")
    p_env.add_argument("assignments", nargs="*")

    p_firing = sub.add_parser("firing-control")
    p_firing.add_argument("--workdir", required=True)
    p_firing.add_argument("--out", default="")
    p_firing.add_argument("--mode", default="sealed")
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    root = Path(args.root).resolve()
    try:
        policy = load_policy(Path(args.policy) if args.policy else root / POLICY_REL)
        if args.command == "validate":
            result = validate_policy(policy, root=root, check_repo=not args.skip_repo)
            print(json.dumps(result, sort_keys=True))
            return 0
        if args.command == "check-entry":
            path = Path(args.entry)
            _require(path.is_file(), "entry-missing", str(path))
            entry = _strict_json_loads(path.read_text(encoding="utf-8"))
            result = check_entry_document(
                policy,
                entry,
                mode=args.mode,
                task_id=args.task_id or None,
                namespace=args.namespace or None,
            )
            print(json.dumps(result, sort_keys=True))
            return 0
        if args.command == "check-manifest":
            result = check_manifest(
                policy,
                Path(args.manifest),
                meta_path=Path(args.meta) if args.meta else None,
                allowlist_path=Path(args.allowlist) if args.allowlist else None,
                root=root,
            )
            print(json.dumps(result, sort_keys=True))
            return 0
        if args.command == "check-isolation":
            path = Path(args.request)
            _require(path.is_file(), "isolation-request-missing", str(path))
            request = _strict_json_loads(path.read_text(encoding="utf-8"))
            result = check_isolation(policy, request, mode=args.mode)
            print(json.dumps(result, sort_keys=True))
            return 0
        if args.command == "check-env":
            result = check_environment(policy, args.assignments, mode=args.mode)
            print(json.dumps(result, sort_keys=True))
            return 0
        if args.command == "firing-control":
            out = Path(args.out) if args.out else None
            report = run_firing_control(
                root, workdir=Path(args.workdir), mode=args.mode, out_path=out
            )
            summary = report["summary"]
            print(
                "acceleration_policy: firing_control "
                f"rows={summary['rows']} matching={summary['matching_rows']} "
                f"verdict_identical={summary['verdict_identical']} "
                f"matches_committed={summary['matches_committed_report']}"
            )
            return 0 if (
                summary["verdict_identical"] is True
                and summary["matches_committed_report"] is not False
            ) else 1
    except PolicyRefusal as exc:
        _print_refusal("acceleration_policy", exc)
        return 3
    return 2


if __name__ == "__main__":
    sys.exit(main())
