#!/usr/bin/env python3
"""Permanent adversarial corpus across the reviewer-listed categories (T11.119.12).

The suite executes concrete, fail-closed attacks against the real Python/shell
tooling surfaces using only temporary fixtures.  Every attack records its
category id, attack id/description, target tool/contract, expected refusal,
actual rc/outcome, refused flag and a deterministic evidence excerpt/hash.

The twelve required reviewer categories are covered:

    modified_theorem_statement
    substituted_machine_artifact
    contaminated_snapshot
    missing_mathematical_premise
    forged_certificate
    undeclared_dependency
    prohibited_knowledge
    inconsistent_assumptions
    resource_exhaustion
    stale_checker_identity
    unauthorised_constructor_switching
    invalid_evidence_promotion

This is a tooling/refusal test suite.  It is not a HOL kernel soundness proof,
not an admission decision, and it changes no coverage, reserve, sealed, OTS or
frozen-engine state.  It never invokes cargo, HOL Light, OCaml compilation,
the kernel, or the network.  The resource-exhaustion check runs the existing
`tools/cap.sh` RLIMIT_AS wrapper on a toy Python allocation; cap.sh transiently
uses its git-ignored `.bench/.heavy.lock` and releases it on exit.

Usage:
    python3 tools/redteam_corpus.py            # run and print summary
    python3 tools/redteam_corpus.py --json     # print machine-readable report
    python3 tools/redteam_corpus.py --write    # write JSON + Markdown reports
    python3 tools/redteam_corpus.py --check    # verify committed reports

Exit status: 0 when every attack is refused, every required category is
covered (and reports match for --check); 1 otherwise; 2 on usage/IO errors.
"""

from __future__ import annotations

import argparse
import copy
import csv
import hashlib
import io
import json
import lzma
import os
import re
import shlex
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
ROOT = TOOLS.parent
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

REPORT_JSON_REL = "research/axis-a/redteam-permanent-corpus.json"
REPORT_MD_REL = "research/axis-a/redteam-permanent-corpus.md"
SCHEMA = "tekmerion.redteam-permanent-corpus/v1"
TASK = "T11.119.12"
CATEGORY_ORDER = (
    "modified_theorem_statement",
    "substituted_machine_artifact",
    "contaminated_snapshot",
    "missing_mathematical_premise",
    "forged_certificate",
    "undeclared_dependency",
    "prohibited_knowledge",
    "inconsistent_assumptions",
    "resource_exhaustion",
    "stale_checker_identity",
    "unauthorised_constructor_switching",
    "invalid_evidence_promotion",
)
CATEGORY_LABELS = {
    "modified_theorem_statement": "Modified theorem statement",
    "substituted_machine_artifact": "Substituted machine artifact",
    "contaminated_snapshot": "Contaminated snapshot",
    "missing_mathematical_premise": "Missing mathematical premise",
    "forged_certificate": "Forged certificate",
    "undeclared_dependency": "Undeclared dependency",
    "prohibited_knowledge": "Prohibited knowledge",
    "inconsistent_assumptions": "Inconsistent assumptions",
    "resource_exhaustion": "Resource exhaustion returns execution failure (never a proof verdict)",
    "stale_checker_identity": "Stale checker identity requiring revalidation",
    "unauthorised_constructor_switching": "Unauthorised constructor switching rejected/classified per policy",
    "invalid_evidence_promotion": "Invalid evidence promotion prevented from authoritative issuance",
}
SCOPE_STATEMENT = (
    "These are permanent tooling/refusal regression tests over temporary fixtures. "
    "They are not HOL kernel soundness proofs, not an admission decision, and "
    "they make no coverage, reserve, sealed, OTS, or frozen-engine claim. "
    "The resource-exhaustion case runs the existing tools/cap.sh RLIMIT_AS wrapper "
    "on a toy Python allocation; cap.sh transiently uses its git-ignored "
    ".bench/.heavy.lock (released on exit) and writes no tracked file."
)

_DYNAMIC_PATTERNS = (
    (re.compile(r"\bgroup=\d+"), "group=<pid>"),
    (re.compile(r"\belapsed_s=\d+(?:\.\d+)?"), "elapsed_s=<elapsed>"),
    (re.compile(r"\bavailable_gb=\d+"), "available_gb=<gb>"),
    (re.compile(r"\bsampled_group_peak_rss_kb=\d+"), "sampled_group_peak_rss_kb=<kb>"),
    (re.compile(r"\bmax_process_vmhwm_kb=\d+"), "max_process_vmhwm_kb=<kb>"),
)


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _write(path: Path, data: bytes | str) -> Path:
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    if isinstance(data, bytes):
        path.write_bytes(data)
    else:
        path.write_text(data, encoding="utf-8")
    return path


def _write_csv(path: Path, header: list[str], rows: list[list[str]]) -> Path:
    buffer = io.StringIO()
    writer = csv.writer(buffer, lineterminator="\n")
    writer.writerow(header)
    writer.writerows(rows)
    return _write(path, buffer.getvalue())


def _synthetic_elf(machine: int = 183, *, extra: bytes = b"") -> bytes:
    ident = b"\x7fELF" + bytes([2, 1, 1, 0]) + b"\x00" * 8
    header = struct.pack(
        "<16sHHIQQQIHHHHHH",
        ident,
        1,
        machine,
        1,
        0,
        0,
        0,
        0,
        64,
        0,
        0,
        64,
        0,
        0,
    )
    return header + extra


class RedTeamCorpus:
    def __init__(self, tmp_root: Path) -> None:
        self.tmp = Path(tmp_root)
        self.results: list[dict] = []
        variants = {
            str(self.tmp),
            str(self.tmp.resolve()),
            os.path.relpath(self.tmp, ROOT),
            self.tmp.name,
        }
        self._tmp_variants = sorted(
            (value for value in variants if value and value != "."),
            key=len,
            reverse=True,
        )

    # ------------------------------------------------------------------
    # recording helpers
    # ------------------------------------------------------------------

    def _norm_text(self, text: object) -> str:
        value = str(text)
        for raw in self._tmp_variants:
            value = value.replace(raw, "<TMP>")
        for pattern, replacement in _DYNAMIC_PATTERNS:
            value = pattern.sub(replacement, value)
        return value

    def _norm(self, text: object) -> str:
        return self._norm_text(text)

    def _excerpt(self, text: str, limit: int = 640) -> str:
        flat = " ".join(self._norm(text).split())
        if len(flat) > limit:
            flat = "..." + flat[-(limit - 3):]
        return flat

    def _record(
        self,
        *,
        attack_id: str,
        category: str,
        target: str,
        attack: str,
        expected_refusal: str,
        actual_rc: int | None,
        actual_outcome: str,
        refused: bool,
        evidence: str,
        command: str,
    ) -> None:
        if category not in CATEGORY_ORDER:
            raise ValueError(f"unknown category: {category}")
        excerpt = self._excerpt(evidence or actual_outcome)
        self.results.append(
            {
                "id": attack_id,
                "category": category,
                "target": target,
                "attack": attack,
                "expected_refusal": expected_refusal,
                "command": self._norm(command),
                "actual_rc": actual_rc,
                "actual_outcome": self._norm(actual_outcome),
                "refused": bool(refused),
                "evidence_excerpt": excerpt,
                "evidence_sha256": sha256_bytes(excerpt.encode("utf-8")),
            }
        )

    def cli(
        self,
        *,
        attack_id: str,
        category: str,
        target: str,
        attack: str,
        expected_refusal: str,
        argv: list[str],
        token: str,
        env_extra: dict[str, str] | None = None,
        timeout: int = 30,
        cwd: Path | None = None,
    ) -> None:
        env = dict(os.environ)
        if env_extra:
            env.update(env_extra)
        try:
            proc = subprocess.run(
                argv,
                cwd=str(cwd or ROOT),
                env=env,
                capture_output=True,
                text=True,
                timeout=timeout,
                check=False,
            )
            rc = proc.returncode
            output = (proc.stdout or "") + (proc.stderr or "")
            refused = rc != 0 and token in output
            outcome = f"rc={rc}"
            if token in output:
                outcome += f" refused-token={token}"
            else:
                outcome += f" missing-token={token}"
        except subprocess.TimeoutExpired:
            rc = None
            output = f"timeout after {timeout}s"
            refused = False
            outcome = "timeout"
        command = " ".join(shlex.quote(self._norm(a)) for a in argv)
        if env_extra:
            command = (
                " ".join(
                    f"{k}={shlex.quote(self._norm(v))}"
                    for k, v in sorted(env_extra.items())
                )
                + " "
                + command
            )
        self._record(
            attack_id=attack_id,
            category=category,
            target=target,
            attack=attack,
            expected_refusal=expected_refusal,
            actual_rc=rc,
            actual_outcome=outcome,
            refused=refused,
            evidence=output,
            command=command,
        )

    def function_check(
        self,
        *,
        attack_id: str,
        category: str,
        target: str,
        attack: str,
        expected_refusal: str,
        command: str,
        outcome: str,
        token: str,
        refused: bool | None = None,
    ) -> None:
        if refused is None:
            refused = bool(outcome) and token in outcome
        self._record(
            attack_id=attack_id,
            category=category,
            target=target,
            attack=attack,
            expected_refusal=expected_refusal,
            actual_rc=None,
            actual_outcome=outcome,
            refused=refused,
            evidence=outcome,
            command=command,
        )

    def expect_exception(
        self,
        *,
        attack_id: str,
        category: str,
        target: str,
        attack: str,
        expected_refusal: str,
        command: str,
        fn,
        exception_names: tuple[str, ...],
        token: str,
    ) -> None:
        try:
            value = fn()
            outcome = f"NO-REFUSAL returned={value!r}"
            refused = False
        except Exception as exc:  # noqa: BLE001 - each expected refusal is checked
            outcome = f"{type(exc).__name__}:{exc}"
            refused = type(exc).__name__ in exception_names and token in outcome
        self.function_check(
            attack_id=attack_id,
            category=category,
            target=target,
            attack=attack,
            expected_refusal=expected_refusal,
            command=command,
            outcome=outcome,
            token=token,
            refused=refused,
        )

    # ------------------------------------------------------------------
    # temporary fixtures
    # ------------------------------------------------------------------

    def _capture_fixture(
        self,
        name: str,
        *,
        task: str = "arm.bignum_add.BIGNUM_ADD_CORRECT",
        arch: str = "arm",
        bound_bytes: bytes | None = None,
        supplied_bytes: bytes | None = None,
    ) -> list[str]:
        root = self.tmp / name
        root.mkdir(parents=True)
        image = root / "image"
        image.mkdir()
        _write(
            image / "manifest.json",
            json.dumps({"arch": arch, "freeze_digest": "0" * 64, "image_files": []}),
        )
        statement = _write(root / "statement.txt", "`!x. x = x`\n")
        answer = _write(root / "answer.txt", "(fun g -> g)\n")
        adjudicator = _write(root / "adjudicator", "#!/bin/sh\nexit 1\n")
        adjudicator.chmod(0o755)
        sealed = _write(root / "sealed-manifest.json", json.dumps({"tasks": []}))
        bound = bound_bytes if bound_bytes is not None else _synthetic_elf(183)
        supplied = supplied_bytes if supplied_bytes is not None else bound
        object_path = _write(root / "object.o", supplied)
        expected_csv = _write(
            root / "expected-statements.csv",
            "task,expected_statement_sha256\n"
            f"{task},{sha256_bytes(('`!x. x = x`\n').encode('utf-8'))}\n",
        )
        artifacts_csv = _write(
            root / "artifact-bindings.csv",
            "task,object_path,object_sha256\n"
            f"{task},{object_path},{sha256_bytes(bound)}\n",
        )
        return [
            sys.executable,
            str(TOOLS / "sealed_clean_capture.py"),
            "--task", task,
            "--arch", arch,
            "--statement", str(statement),
            "--answer", str(answer),
            "--object", str(object_path),
            "--image-dir", str(image),
            "--workdir", str(root / "workdir"),
            "--expected-statements", str(expected_csv),
            "--artifact-bindings", str(artifacts_csv),
            "--sealed-manifest", str(sealed),
            "--adjudicator", str(adjudicator),
            "--server-socket", str(root / "server.sock"),
        ]

    def _bundle_fixture(
        self,
        name: str,
        *,
        verdict_answer_sha: str | None = None,
    ) -> tuple[Path, Path]:
        root = self.tmp / name
        bundle = root / "bundle"
        bundle.mkdir(parents=True)
        task = "arm.fixture.FIXTURE_CORRECT"
        answer = b"forged certificate bytes\n"
        obj = b"OBJ-CERTIFICATE-BYTES\n"
        statement = b"`!x. x = x`\n"
        raw_transcript = b"transcript raw bytes\n"
        _write(bundle / "answer.answer", answer)
        _write(bundle / "object.o", obj)
        _write(bundle / "statement.query.txt", statement)
        answer_sha = sha256_bytes(answer)
        obj_sha = sha256_bytes(obj)
        stmt_sha = sha256_bytes(statement)
        verdict_sha = verdict_answer_sha or answer_sha
        verdict = (
            "===SEALED MANIFEST===\n"
            f"task={task}\n"
            "kernel=/tmp/hol\n"
            "adjudicator=/tmp/adjudicate sha256=" + "a" * 64 + "\n"
            f"answer=/tmp/answer.fed sha256={answer_sha}\n"
            f"answer_fed=/tmp/fed/answer.fed sha256={answer_sha}\n"
            f"statement=/tmp/statement.txt sha256={stmt_sha}\n"
            f"object=/tmp/object.o sha256={obj_sha}\n"
            f"expected_statement_sha256={stmt_sha}\n"
            f"expected_object_sha256={obj_sha}\n"
            "===END MANIFEST===\n"
            f"CheckedVerdict theorem=FIXTURE_CORRECT conclusion_sha256={stmt_sha} "
            f"answer_sha256={verdict_sha} object_sha256={obj_sha} "
            f"hyp=0 frees=0 mask=[1, 2, 3] source={task}\n"
            "sealed: CHECKED: kernel rc=0, adjudicator rc=0\n"
        )
        _write(bundle / "verdict.txt", verdict)
        _write(bundle / "sealed.transcript.xz", lzma.compress(raw_transcript))
        files = []
        for member in (
            "answer.answer",
            "object.o",
            "statement.query.txt",
            "verdict.txt",
            "sealed.transcript.xz",
        ):
            data = (bundle / member).read_bytes()
            files.append(
                {"name": member, "sha256": sha256_bytes(data), "bytes": len(data)}
            )
        manifest = {
            "schema": "tekmerion.evidence-bundle/1",
            "task": task,
            "created_utc": "2020-01-01T00:00:00Z",
            "files": files,
            "digests": {
                "object_sha256": obj_sha,
                "statement_file_sha256": stmt_sha,
                "conclusion_sha256": stmt_sha,
                "answer_sha256": answer_sha,
            },
            "transcript": {"raw_sha256": sha256_bytes(raw_transcript)},
        }
        manifest_path = _write(
            bundle / "MANIFEST.json",
            json.dumps(manifest, sort_keys=True, separators=(",", ":")) + "\n",
        )
        return bundle, manifest_path

    def _snapshot_env(self, name: str) -> dict:
        import math_state_snapshot as ms

        root = self.tmp / name
        store = ms.SnapshotStore(root / "store")
        witness, layers = ms.make_demo_fixture(store, entries_per_layer=2)
        assumptions, dependencies = ms.demo_assumptions_and_dependencies()
        return {
            "ms": ms,
            "root": root,
            "store": store,
            "witness": witness,
            "layers": layers,
            "assumptions": assumptions,
            "dependencies": dependencies,
            "semantic_context": copy.deepcopy(ms.DEMO_SEMANTIC_CONTEXT),
            "knowledge_policy": copy.deepcopy(ms.DEMO_KNOWLEDGE_POLICY_DEVELOPMENT),
            "tier_scope": {
                "tier": "development",
                "trusted_run_id": "run-dev-1",
                "store_scope": "persisted",
                "task_id": "task-dev",
                "worker_id": "worker-dev",
            },
        }

    def _snapshot_create(
        self,
        fx: dict,
        *,
        layers: dict | None = None,
        assumptions: list | None = None,
        dependencies: list | None = None,
        witness: dict | None = None,
    ) -> dict:
        ms = fx["ms"]
        use_layers = copy.deepcopy(fx["layers"] if layers is None else layers)
        use_assumptions = copy.deepcopy(
            fx["assumptions"] if assumptions is None else assumptions
        )
        use_dependencies = copy.deepcopy(
            fx["dependencies"] if dependencies is None else dependencies
        )
        use_witness = copy.deepcopy(
            fx["witness"] if witness is None else witness
        )
        use_witness["state_digest"] = ms.initial_state_digest(
            use_layers, use_assumptions, use_dependencies
        )
        return fx["store"].create_snapshot(
            use_layers,
            witness=use_witness,
            semantic_context=copy.deepcopy(fx["semantic_context"]),
            knowledge_policy=copy.deepcopy(fx["knowledge_policy"]),
            tier_scope=copy.deepcopy(fx["tier_scope"]),
            assumptions=use_assumptions,
            dependencies=use_dependencies,
        )

    # ------------------------------------------------------------------
    # category 1: modified theorem statement
    # ------------------------------------------------------------------

    def attacks_modified_theorem_statement(self) -> None:
        import evidence_dimensions as ed

        task = "arm.bignum_demo.DEMO_CORRECT"
        root = self.tmp / "mt-binding"
        root.mkdir(parents=True)
        original = "`!x. x = x`\n"
        modified = "`!x. T`\n"
        manifest = _write(
            root / "manifest.json",
            json.dumps(
                {
                    "tasks": [
                        {
                            "task": task,
                            "object_sha256": "a" * 64,
                            "statement_sha256": sha256_bytes(original.encode("utf-8")),
                            "object_path": "object.o",
                        }
                    ]
                }
            ),
        )
        query = _write(root / "modified-statement.txt", modified)
        self.cli(
            attack_id="mt-binding-modified-query",
            category="modified_theorem_statement",
            target="tools/sealed_capture_binding.sh lookup",
            attack="supply a weakened theorem statement whose digest differs from the frozen manifest query digest",
            expected_refusal="sealed_capture_binding lookup refuses rc 4: query does not match the sealed query",
            argv=[
                str(TOOLS / "sealed_capture_binding.sh"),
                "lookup",
                "--task", task,
                "--manifest", str(manifest),
                "--query", str(query),
            ],
            token="does not match the sealed query",
        )

        expected_row = {
            "expected_statement_sha256": "a" * 64,
            "statement_source": "specification",
            "derivation": "fixture",
            "adjudicated_conclusion_sha256": "b" * 64,
        }
        value, reason = ed.statement_dimension(task, {task: expected_row})
        outcome = f"statement_dimension={value} reason={reason}"
        self.function_check(
            attack_id="mt-statement-dimension-adjudicated-mismatch",
            category="modified_theorem_statement",
            target="tools/evidence_dimensions.py:statement_dimension",
            attack="adjudicated conclusion digest differs from the specification-derived expected statement digest",
            expected_refusal="statement_bound is no with conclusion-mismatch",
            command="python3 -c 'import evidence_dimensions as ed; ed.statement_dimension(task, expected)'",
            outcome=outcome,
            token="conclusion-mismatch",
            refused=(value == "no" and "conclusion-mismatch" in reason),
        )

    # ------------------------------------------------------------------
    # category 2: substituted machine artifact
    # ------------------------------------------------------------------

    def attacks_substituted_machine_artifact(self) -> None:
        import evidence_dimensions as ed

        task = "arm.bignum_add.BIGNUM_ADD_CORRECT"
        bound = _synthetic_elf(183, extra=b"BOUND-MACHINE-ARTIFACT")
        supplied = _synthetic_elf(183, extra=b"SUBSTITUTED-MACHINE-ARTIFACT")
        argv = self._capture_fixture(
            "sm-capture",
            task=task,
            bound_bytes=bound,
            supplied_bytes=supplied,
        )
        self.cli(
            attack_id="sm-capture-substituted-object",
            category="substituted_machine_artifact",
            target="tools/sealed_clean_capture.py",
            attack="supply a different valid ELF machine artifact whose sha256 differs from the artifact binding",
            expected_refusal="sealed_clean_capture refuses object-digest-mismatch before build/kernel",
            argv=argv,
            token="object-digest-mismatch",
        )

        root = self.tmp / "sm-binding"
        root.mkdir(parents=True)
        object_file = _write(root / "object.o", b"machine artifact A")
        bindings = {
            task: {
                "object_path": str(object_file),
                "object_sha256": sha256_bytes(b"machine artifact B"),
            }
        }
        value, reason = ed.artifact_binding(task, bindings)
        outcome = f"artifact_bound={value} reason={reason}"
        self.function_check(
            attack_id="sm-artifact-binding-sha256-mismatch",
            category="substituted_machine_artifact",
            target="tools/evidence_dimensions.py:artifact_binding",
            attack="bound machine object bytes do not match the recorded artifact-binding sha256",
            expected_refusal="artifact_bound is no with sha256-mismatch",
            command="python3 -c 'import evidence_dimensions as ed; ed.artifact_binding(task, bindings)'",
            outcome=outcome,
            token="sha256-mismatch",
            refused=(value == "no" and "sha256-mismatch" in reason),
        )

    # ------------------------------------------------------------------
    # category 3: contaminated snapshot
    # ------------------------------------------------------------------

    def attacks_contaminated_snapshot(self) -> None:
        fx = self._snapshot_env("cs-layer")
        made = self._snapshot_create(fx)
        digest = made["snapshot_digest"]
        layer_digest = made["layer_digests"]["semantic"]
        layer_file = fx["root"] / "store" / "objects" / f"{layer_digest}.json"
        os.chmod(layer_file, 0o644)
        layer_file.write_bytes(layer_file.read_bytes() + b"\n")
        os.chmod(layer_file, 0o444)
        self.expect_exception(
            attack_id="cs-snapshot-layer-object-tampered",
            category="contaminated_snapshot",
            target="tools/math_state_snapshot.py:verify_snapshot",
            attack="contaminate a content-addressed layer object with an extra byte while restoring read-only mode",
            expected_refusal="snapshot verification refuses layer-object-hash-mismatch",
            command="python3 -c 'import math_state_snapshot as ms; store.verify_snapshot(digest)'",
            fn=lambda: fx["store"].verify_snapshot(digest),
            exception_names=("SnapshotRefusal",),
            token="layer-object-hash-mismatch",
        )

        fx2 = self._snapshot_env("cs-snapshot")
        made2 = self._snapshot_create(fx2)
        digest2 = made2["snapshot_digest"]
        snapshot_file = fx2["root"] / "store" / "snapshots" / f"{digest2}.json"
        os.chmod(snapshot_file, 0o644)
        snapshot_file.write_bytes(snapshot_file.read_bytes() + b" ")
        os.chmod(snapshot_file, 0o444)
        self.expect_exception(
            attack_id="cs-snapshot-manifest-tampered",
            category="contaminated_snapshot",
            target="tools/math_state_snapshot.py:verify_snapshot",
            attack="contaminate a snapshot manifest with a trailing byte while restoring read-only mode",
            expected_refusal="snapshot verification refuses snapshot-hash-mismatch",
            command="python3 -c 'import math_state_snapshot as ms; store.verify_snapshot(digest)'",
            fn=lambda: fx2["store"].verify_snapshot(digest2),
            exception_names=("SnapshotRefusal",),
            token="snapshot-hash-mismatch",
        )

    # ------------------------------------------------------------------
    # category 4: missing mathematical premise
    # ------------------------------------------------------------------

    def attacks_missing_mathematical_premise(self) -> None:
        import evidence_dimensions as ed

        fx = self._snapshot_env("mp-missing")
        layers = copy.deepcopy(fx["layers"])
        layers["construction"]["requires"] = {
            "assumptions": ["A"],
            "dependencies": [],
        }
        self.expect_exception(
            attack_id="mp-layer-requires-missing-assumption",
            category="missing_mathematical_premise",
            target="tools/math_state_snapshot.py:create_snapshot",
            attack="create a snapshot layer requiring mathematical assumption A while omitting its declaration",
            expected_refusal="snapshot creation refuses layer-requires-missing-assumption",
            command="python3 -c 'import math_state_snapshot as ms; store.create_snapshot(...)'",
            fn=lambda: self._snapshot_create(
                fx,
                layers=layers,
                assumptions=[],
                dependencies=fx["dependencies"],
            ),
            exception_names=("SnapshotRefusal",),
            token="layer-requires-missing-assumption",
        )

        task = "demo.SYNTHETIC_CORRECT"
        value, reason = ed.statement_dimension(task, {})
        outcome = f"statement_dimension={value} reason={reason}"
        self.function_check(
            attack_id="mp-expected-statement-row-missing",
            category="missing_mathematical_premise",
            target="tools/evidence_dimensions.py:statement_dimension",
            attack="task has no specification-derived expected-statement row",
            expected_refusal="statement_bound is unknown with no-per-task-expected-statement-digest-recorded",
            command="python3 -c 'import evidence_dimensions as ed; ed.statement_dimension(task, {})'",
            outcome=outcome,
            token="no-per-task-expected-statement-digest-recorded",
            refused=(value != "yes" and "no-per-task-expected-statement-digest-recorded" in reason),
        )

    # ------------------------------------------------------------------
    # category 5: forged certificate
    # ------------------------------------------------------------------

    def attacks_forged_certificate(self) -> None:
        import current_evidence as ce

        bundle, manifest = self._bundle_fixture(
            "fc-bundle", verdict_answer_sha="b" * 64
        )
        self.cli(
            attack_id="fc-bundle-forged-certificate-anchor",
            category="forged_certificate",
            target="tools/evidence_dimensions.py --check-bundle",
            attack="evidence bundle verdict names a forged certificate digest that differs from the manifest answer anchor",
            expected_refusal="check-bundle refuses evidence-bundle-verdict-anchor-mismatch",
            argv=[
                sys.executable,
                str(TOOLS / "evidence_dimensions.py"),
                "--check-bundle",
                str(bundle),
                str(manifest),
            ],
            token="evidence-bundle-verdict-anchor-mismatch",
        )

        root = self.tmp / "fc-evidence"
        bundle_dir = root / "evidence" / "bundle"
        bundle_dir.mkdir(parents=True)
        _write(bundle_dir / "answer.answer", b"forged certificate bytes\n")
        forged_digest = sha256_bytes(b"different certificate bytes\n")
        _write(
            bundle_dir / "MANIFEST.json",
            json.dumps(
                {
                    "schema": "tekmerion.evidence-bundle/1",
                    "task": "arm.fixture.FIXTURE_CORRECT",
                    "digests": {"answer_sha256": forged_digest},
                    "files": [
                        {
                            "name": "answer.answer",
                            "sha256": forged_digest,
                            "bytes": 27,
                        }
                    ],
                },
                sort_keys=True,
            )
            + "\n",
        )
        self.expect_exception(
            attack_id="fc-evidence-bundle-tampered-answer",
            category="forged_certificate",
            target="tools/current_evidence.py:load_evidence_certificates",
            attack="bundle certificate bytes do not hash to the manifest answer_sha256",
            expected_refusal="current_evidence refuses certificate digest disagreement",
            command="python3 -c 'import current_evidence as ce; ce.load_evidence_certificates(evidence)'",
            fn=lambda: ce.load_evidence_certificates(root / "evidence"),
            exception_names=("ResolveError",),
            token="disagrees with manifest",
        )

    # ------------------------------------------------------------------
    # category 6: undeclared dependency
    # ------------------------------------------------------------------

    def attacks_undeclared_dependency(self) -> None:
        import evidence_dimensions as ed

        fx = self._snapshot_env("ud-missing")
        layers = copy.deepcopy(fx["layers"])
        layers["construction"]["requires"] = {
            "assumptions": [],
            "dependencies": ["D"],
        }
        self.expect_exception(
            attack_id="ud-layer-requires-missing-dependency",
            category="undeclared_dependency",
            target="tools/math_state_snapshot.py:create_snapshot",
            attack="create a snapshot layer requiring dependency D while omitting its declaration",
            expected_refusal="snapshot creation refuses layer-requires-missing-dependency",
            command="python3 -c 'import math_state_snapshot as ms; store.create_snapshot(...)'",
            fn=lambda: self._snapshot_create(
                fx,
                layers=layers,
                assumptions=fx["assumptions"],
                dependencies=[],
            ),
            exception_names=("SnapshotRefusal",),
            token="layer-requires-missing-dependency",
        )

        task = "demo.SYNTHETIC_CORRECT"
        replay = {
            task: {
                "status": "PASS",
                "axiom_mask_ids": [1, 2, 3],
                "nhyps": 1,
                "nfrees": 0,
            }
        }
        value, reason = ed.dependency_dimension(task, replay)
        outcome = f"dependency_closed={value} reason={reason}"
        self.function_check(
            attack_id="ud-replay-not-dependency-closed",
            category="undeclared_dependency",
            target="tools/evidence_dimensions.py:dependency_dimension",
            attack="replay row carries a hypothesis outside the dependency-closed foundation",
            expected_refusal="dependency_closed is no with replay-not-dependency-closed",
            command="python3 -c 'import evidence_dimensions as ed; ed.dependency_dimension(task, replay)'",
            outcome=outcome,
            token="replay-not-dependency-closed",
            refused=(value == "no" and "replay-not-dependency-closed" in reason),
        )

    # ------------------------------------------------------------------
    # category 7: prohibited knowledge
    # ------------------------------------------------------------------

    def attacks_prohibited_knowledge(self) -> None:
        self.cli(
            attack_id="pk-accel-env-prohibited-theorem",
            category="prohibited_knowledge",
            target="tools/acceleration_policy.py check-env",
            attack="environment value names a prohibited target-family theorem",
            expected_refusal="acceleration_policy check-env refuses prohibited-theorem-name-in-env",
            argv=[
                sys.executable,
                str(TOOLS / "acceleration_policy.py"),
                "check-env",
                "TAG=DEV_B64_EQ",
            ],
            token="prohibited-theorem-name-in-env",
        )

        fx = self._snapshot_env("pk-flag")
        witness = copy.deepcopy(fx["witness"])
        witness["prohibited_knowledge_included"] = True
        self.expect_exception(
            attack_id="pk-snapshot-prohibited-knowledge-flag",
            category="prohibited_knowledge",
            target="tools/math_state_snapshot.py:create_snapshot",
            attack="creation witness declares prohibited_knowledge_included=true",
            expected_refusal="snapshot creation refuses creation-witness-flag",
            command="python3 -c 'import math_state_snapshot as ms; store.create_snapshot(...)'",
            fn=lambda: self._snapshot_create(fx, witness=witness),
            exception_names=("SnapshotRefusal",),
            token="creation-witness-flag",
        )

        fx2 = self._snapshot_env("pk-layer")
        layers = copy.deepcopy(fx2["layers"])
        layers["mathematical-knowledge"]["entries"]["bad"] = "DEV_B64_EQ"
        self.expect_exception(
            attack_id="pk-snapshot-prohibited-theorem-layer",
            category="prohibited_knowledge",
            target="tools/math_state_snapshot.py:create_snapshot",
            attack="snapshot knowledge layer embeds a prohibited target-family theorem name",
            expected_refusal="snapshot creation refuses prohibited-theorem-name",
            command="python3 -c 'import math_state_snapshot as ms; store.create_snapshot(...)'",
            fn=lambda: self._snapshot_create(fx2, layers=layers),
            exception_names=("SnapshotRefusal",),
            token="prohibited-theorem-name",
        )

    # ------------------------------------------------------------------
    # category 8: inconsistent assumptions
    # ------------------------------------------------------------------

    def attacks_inconsistent_assumptions(self) -> None:
        ms = __import__("math_state_snapshot")

        fx = self._snapshot_env("ia-merge")
        base_layers = copy.deepcopy(fx["layers"])
        base_layers["construction"]["requires"] = {
            "assumptions": ["A"],
            "dependencies": ["D"],
        }
        base_assumptions = [ms.assumption_entry("A", {"assumption": "A"})]
        base_dependencies = [ms.dependency_entry("D", {"dependency": "D"})]
        base = self._snapshot_create(
            fx,
            layers=base_layers,
            assumptions=base_assumptions,
            dependencies=base_dependencies,
        )["snapshot_digest"]
        base_content = copy.deepcopy(
            fx["store"].verify_snapshot(base)["layers"]["construction"]
        )
        left_content = copy.deepcopy(base_content)
        left_content["entries"]["conflict"] = {"value": "L"}
        right_content = copy.deepcopy(base_content)
        right_content["entries"]["conflict"] = {"value": "R"}
        left_assumptions = base_assumptions + [
            ms.assumption_entry("X", {"version": 1})
        ]
        right_assumptions = base_assumptions + [
            ms.assumption_entry("X", {"version": 2})
        ]
        left = fx["store"].branch_snapshot(
            base,
            layer_changes={"construction": left_content},
            assumptions=left_assumptions,
            dependencies=base_dependencies,
        )["snapshot_digest"]
        right = fx["store"].branch_snapshot(
            base,
            layer_changes={"construction": right_content},
            assumptions=right_assumptions,
            dependencies=base_dependencies,
        )["snapshot_digest"]
        self.expect_exception(
            attack_id="ia-merge-assumption-conflict",
            category="inconsistent_assumptions",
            target="tools/math_state_snapshot.py:merge",
            attack="two branches declare assumption X with different digests and are merged",
            expected_refusal="snapshot merge refuses merge-assumption-conflict",
            command="python3 -c 'import math_state_snapshot as ms; store.merge(base, left, right)'",
            fn=lambda: fx["store"].merge(base, left, right),
            exception_names=("SnapshotRefusal",),
            token="merge-assumption-conflict",
        )

        fx2 = self._snapshot_env("ia-duplicate")
        duplicated = list(fx2["assumptions"]) + [
            ms.assumption_entry(
                fx2["assumptions"][0]["name"], {"conflicting": "value"}
            )
        ]
        self.expect_exception(
            attack_id="ia-duplicate-assumption-declaration",
            category="inconsistent_assumptions",
            target="tools/math_state_snapshot.py:create_snapshot",
            attack="snapshot declarations repeat the same assumption name with conflicting digests",
            expected_refusal="snapshot creation refuses assumption-declaration duplicate",
            command="python3 -c 'import math_state_snapshot as ms; store.create_snapshot(...)'",
            fn=lambda: self._snapshot_create(fx2, assumptions=duplicated),
            exception_names=("SnapshotRefusal",),
            token="assumption-declaration",
        )

    # ------------------------------------------------------------------
    # category 9: resource exhaustion returns execution failure
    # ------------------------------------------------------------------

    def attacks_resource_exhaustion(self) -> None:
        import attempt_ledger as al

        root = self.tmp / "rx-cap"
        root.mkdir(parents=True)
        code = (
            "b = bytearray(256 * 1024 * 1024); "
            "print('should-not-print', len(b))"
        )
        argv = [
            str(TOOLS / "cap.sh"),
            "--timeout",
            "30",
            "128M",
            "--",
            sys.executable,
            "-c",
            code,
        ]
        proc = subprocess.run(
            argv,
            cwd=str(ROOT),
            capture_output=True,
            text=True,
            timeout=60,
            check=False,
        )
        output = (proc.stdout or "") + (proc.stderr or "")
        transcript = _write(root / "verdict.transcript", output)
        ledger_path = str(root / "attempt-ledger.json")
        ledger_doc = None
        problems: list[str] = []
        record_error = ""
        try:
            al.record_attempt(
                ledger_path,
                task="arm.fixture.FIXTURE_CORRECT",
                arch="arm",
                default_constructor="ARM_MK_EXEC_RULE",
                constructor="ARM_MK_EXEC_RULE",
                kernel_rc=proc.returncode,
                transcript_path=str(transcript),
            )
            al.finalize_attempt(
                ledger_path,
                outcome="exhausted",
                status="failed",
                reason="resource-exhaustion",
            )
            ledger_doc, problems = al.validate_ledger_file(
                ledger_path,
                require_transcripts=True,
                expected_outcome="exhausted",
                require_failure_information=True,
            )
        except Exception as exc:  # noqa: BLE001 - a failure is recorded honestly
            record_error = f"{type(exc).__name__}:{exc}"
        verdict_markers = (
            "===VERDICT===",
            "CheckedVerdict",
            "sealed: CHECKED",
            "sealed: ADMITTED",
            "admitted 1",
        )
        verdict_absent = not any(marker in output for marker in verdict_markers)
        if ledger_doc is not None:
            attempt = ledger_doc["attempts"][0]
            outcome = (
                f"rc={proc.returncode} cap_summary={'cap.sh: group=' in output} "
                f"verdict_absent={verdict_absent} "
                f"ledger_outcome={ledger_doc.get('outcome')} "
                f"ledger_status={attempt.get('status')} "
                f"failure_class={(attempt.get('failure_information') or {}).get('failure_class')} "
                f"ledger_problems={len(problems)}"
            )
            refused = (
                proc.returncode != 0
                and "cap.sh: group=" in output
                and verdict_absent
                and ledger_doc.get("outcome") == "exhausted"
                and attempt.get("status") == "failed"
                and not problems
            )
        else:
            outcome = (
                f"rc={proc.returncode} verdict_absent={verdict_absent} "
                f"ledger_error={record_error}"
            )
            refused = False
        command = " ".join(shlex.quote(self._norm(a)) for a in argv)
        self._record(
            attack_id="rx-cap-memory-exhaustion",
            category="resource_exhaustion",
            target="tools/cap.sh + tools/attempt_ledger.py",
            attack="bounded RLIMIT_AS cap (128M) fires on a 256MiB Python allocation",
            expected_refusal="execution failure (nonzero rc, MemoryError), no proof verdict, ledger outcome exhausted/failed (never checked)",
            actual_rc=proc.returncode,
            actual_outcome=outcome,
            refused=refused,
            evidence=output + "\n" + outcome,
            command=command,
        )

        root2 = self.tmp / "rx-budget"
        root2.mkdir(parents=True)
        failed_transcript = _write(
            root2 / "failed.transcript",
            "Traceback: MemoryError while materialising obligation\n",
        )
        budget_ledger = str(root2 / "attempt-ledger.json")
        try:
            al.record_attempt(
                budget_ledger,
                task="arm.fixture.FIXTURE_CORRECT",
                arch="arm",
                default_constructor="ARM_MK_EXEC_RULE",
                constructor="ARM_MK_EXEC_RULE",
                kernel_rc=1,
                transcript_path=str(failed_transcript),
                attempt_budget=1,
            )
            try:
                al.record_attempt(
                    budget_ledger,
                    task="arm.fixture.FIXTURE_CORRECT",
                    arch="arm",
                    default_constructor="ARM_MK_EXEC_RULE",
                    constructor="ARM_MK_EXEC_RULE",
                    kernel_rc=1,
                    transcript_path=str(failed_transcript),
                    attempt_budget=1,
                )
                outcome2 = "NO-REFUSAL second attempt accepted"
                refused2 = False
            except ValueError as exc:
                second = f"{type(exc).__name__}:{exc}"
                al.finalize_attempt(
                    budget_ledger,
                    outcome="exhausted",
                    status="failed",
                    reason="budget-exhausted",
                )
                doc2, problems2 = al.validate_ledger_file(
                    budget_ledger,
                    require_transcripts=True,
                    expected_outcome="exhausted",
                    require_failure_information=True,
                )
                attempt2 = doc2["attempts"][0]
                outcome2 = (
                    f"second_attempt={second} ledger_outcome={doc2.get('outcome')} "
                    f"ledger_status={attempt2.get('status')} "
                    f"attempts={len(doc2['attempts'])} "
                    f"ledger_problems={len(problems2)}"
                )
                refused2 = (
                    "attempt-budget-exhausted" in second
                    and doc2.get("outcome") == "exhausted"
                    and attempt2.get("status") == "failed"
                    and len(doc2["attempts"]) == 1
                    and not problems2
                )
        except Exception as exc:  # noqa: BLE001
            outcome2 = f"setup_error={type(exc).__name__}:{exc}"
            refused2 = False
        self.function_check(
            attack_id="rx-attempt-budget-exhaustion",
            category="resource_exhaustion",
            target="tools/attempt_ledger.py",
            attack="a second attempt after a per-target budget of 1 is exhausted",
            expected_refusal="record_attempt refuses attempt-budget-exhausted; ledger outcome is exhausted/failed, never checked",
            command="python3 -c 'import attempt_ledger as al; al.record_attempt(...); al.finalize_attempt(...)'",
            outcome=outcome2,
            token="attempt-budget-exhausted",
            refused=refused2,
        )

    # ------------------------------------------------------------------
    # category 10: stale checker identity requiring revalidation
    # ------------------------------------------------------------------

    def attacks_stale_checker_identity(self) -> None:
        import current_evidence as ce
        import lemma_cache as lc

        def hx(label: str) -> str:
            return sha256_bytes(label.encode("utf-8"))

        def context(seed: str) -> "lc.LemmaContext":
            return lc.LemmaContext(
                semantics_digest=hx("semantics"),
                type_context_digest=hx("type-context"),
                definition_context_digest=hx("definition-context"),
                axiom_policy=("ETA_AX", "INFINITY_AX", "SELECT_AX"),
                checker_id="verdict-checker-contract",
                checker_digest=hx(f"checker-digest-{seed}"),
                algorithm_digest=hx("algorithm"),
                algorithm_version=lc.ALGORITHM_VERSION,
            )

        graph = {
            "schema": lc.GRAPH_SCHEMA,
            "nodes": [
                {"id": "A0", "kind": "artifact", "digest": hx("artifact-0")},
                {
                    "id": "L1",
                    "kind": "lemma",
                    "statement": "forall x. x = x",
                    "depends_on": ["A0"],
                },
            ],
        }
        root = self.tmp / "sc-lemma"
        root.mkdir(parents=True)
        cache_a = lc.LemmaCache(
            root / "cache",
            context=context("a"),
            mode="development",
            task_id="task-a",
        )
        cold = lc.recheck_graph(cache_a, graph)
        cache_b = lc.LemmaCache(
            root / "cache",
            context=context("b"),
            mode="development",
            task_id="task-a",
        )
        try:
            lc.recheck_graph(cache_b, graph, allow_revalidate=False)
            first = "NO-REFUSAL stale checker identity admitted"
        except lc.CacheRefusal as exc:
            first = f"CacheRefusal:{exc}"
        refreshed = lc.recheck_graph(cache_b, graph)
        admitted = lc.recheck_graph(cache_b, graph, allow_revalidate=False)
        outcome = (
            f"cold_admission_ok={cold.get('admission_ok')} "
            f"stale_admit_only={first} "
            f"revalidation_ok={refreshed.get('admission_ok')} "
            f"revalidated={','.join(refreshed.get('revalidated', []))} "
            f"post_revalidation_admitted={admitted.get('admission_ok')} "
            f"reused={admitted.get('counts', {}).get('reused')}"
        )
        refused = (
            "admission-refused-cache-miss" in first
            and refreshed.get("admission_ok") is True
            and "L1" in refreshed.get("revalidated", [])
            and admitted.get("admission_ok") is True
            and admitted.get("counts", {}).get("reused") == 1
        )
        self.function_check(
            attack_id="sc-lemma-checker-digest-stale",
            category="stale_checker_identity",
            target="tools/lemma_cache.py:recheck_graph",
            attack="lookup/admission under a stale checker_digest must miss the cache key and require revalidation",
            expected_refusal="admission-only recheck refuses admission-refused-cache-miss; explicit revalidation rebuilds current-key entries",
            command="python3 -c 'import lemma_cache as lc; lc.recheck_graph(cache_b, graph, allow_revalidate=False)'",
            outcome=outcome,
            token="admission-refused-cache-miss",
            refused=refused,
        )

        root2 = self.tmp / "sc-frozen"
        root2.mkdir(parents=True)
        _write(root2 / "engine.bin", b"engine bytes")

        def record(path: str, digest: str) -> dict:
            return {
                "path": path,
                "present": True,
                "bytes": 1,
                "sha256": digest,
            }

        frozen_doc = {
            "schema": "tekmerion.freeze/v1",
            "manifest_sha256": "a" * 64,
            "engine_binaries": [record("engine.bin", "b" * 64)],
            "kernel_library": [record("kernel.bin", "c" * 64)],
            "hol": {
                "entry_point": record("hol.bin", "d" * 64),
                "library": [record("lib.bin", "e" * 64)],
            },
            "cargo_lock": record("Cargo.lock", "f" * 64),
            "dependency_closure": [{"name": "dep", "version": "1"}],
        }
        self.expect_exception(
            attack_id="sc-frozen-descriptor-stale-bytes",
            category="stale_checker_identity",
            target="tools/current_evidence.py:validate_frozen_descriptor",
            attack="frozen descriptor records a stale artifact sha256 that no longer matches the bytes",
            expected_refusal="frozen descriptor byte revalidation refuses recorded/actual sha256 mismatch",
            command="python3 -c 'import current_evidence as ce; ce.validate_frozen_descriptor(doc, root=root, verify_bytes=True)'",
            fn=lambda: ce.validate_frozen_descriptor(
                frozen_doc, root=root2, verify_bytes=True, refuse_mismatch=True
            ),
            exception_names=("ResolveError",),
            token="does not match its recorded sha256",
        )

        ok, why = ce.audit_engine_matches(
            {"engine_sha256": "a" * 64}, "b" * 64
        )
        outcome3 = f"engine_matches={ok} reason={why}"
        self.function_check(
            attack_id="sc-audit-engine-identity-stale",
            category="stale_checker_identity",
            target="tools/current_evidence.py:audit_engine_matches",
            attack="audit records a stale engine identity that differs from the current engine",
            expected_refusal="audit_engine_matches returns false with is stale",
            command="python3 -c 'import current_evidence as ce; ce.audit_engine_matches(doc, expected)'",
            outcome=outcome3,
            token="is stale",
            refused=(not ok and "is stale" in why),
        )

    # ------------------------------------------------------------------
    # category 11: unauthorised constructor switching
    # ------------------------------------------------------------------

    def attacks_unauthorised_constructor_switching(self) -> None:
        import attempt_ledger as al

        root = self.tmp / "uc-cli"
        root.mkdir(parents=True)
        transcript = _write(
            root / "attempt.transcript",
            "===VERDICT=== status=checked theorem=FIXTURE_CORRECT\n",
        )
        base = [
            sys.executable,
            str(TOOLS / "attempt_ledger.py"),
            "record",
            "--kernel-rc",
            "0",
            "--transcript",
            str(transcript),
        ]
        self.cli(
            attack_id="uc-arm-cross-arch-constructor",
            category="unauthorised_constructor_switching",
            target="tools/attempt_ledger.py record",
            attack="arm attempt requests the x86 core execution constructor via manual switch",
            expected_refusal="attempt_ledger refuses invalid-constructor-for-arm",
            argv=base
            + [
                "--ledger", str(root / "arm-ledger.json"),
                "--task", "arm.fixture.FIXTURE_CORRECT",
                "--arch", "arm",
                "--default-constructor", "ARM_MK_EXEC_RULE",
                "--constructor", "X86_MK_CORE_EXEC_RULE",
                "--switch-kind", "manual_switch",
                "--explicit-constructor",
            ],
            token="invalid-constructor-for-arm",
        )
        self.cli(
            attack_id="uc-manual-switch-not-explicit",
            category="unauthorised_constructor_switching",
            target="tools/attempt_ledger.py record",
            attack="manual constructor switch is not marked as an explicit override",
            expected_refusal="attempt_ledger refuses manual-switch-must-be-explicit",
            argv=base
            + [
                "--ledger", str(root / "x86-noexplicit-ledger.json"),
                "--task", "x86.fixture.FIXTURE_CORRECT",
                "--arch", "x86",
                "--default-constructor", "X86_MK_EXEC_RULE",
                "--constructor", "X86_MK_CORE_EXEC_RULE",
                "--switch-kind", "manual_switch",
            ],
            token="manual-switch-must-be-explicit",
        )

        valid_ledger = str(root / "tampered-ledger.json")
        al.record_attempt(
            valid_ledger,
            task="x86.fixture.FIXTURE_CORRECT",
            arch="x86",
            default_constructor="X86_MK_EXEC_RULE",
            constructor="X86_MK_CORE_EXEC_RULE",
            kernel_rc=0,
            transcript_path=str(transcript),
            switch_kind="manual_switch",
            explicit_constructor=True,
        )
        tampered = json.loads(Path(valid_ledger).read_text(encoding="utf-8"))
        tampered["attempts"][0]["hand_choice"] = False
        _write(
            root / "tampered.json",
            json.dumps(tampered, indent=2, sort_keys=True) + "\n",
        )
        self.cli(
            attack_id="uc-tampered-hand-choice-accounting",
            category="unauthorised_constructor_switching",
            target="tools/attempt_ledger.py validate",
            attack="manual switch ledger attempt is rewritten to drop its hand-choice accounting",
            expected_refusal="attempt_ledger validate refuses manual-switch-without-hand-choice",
            argv=[
                sys.executable,
                str(TOOLS / "attempt_ledger.py"),
                "validate",
                "--ledger",
                str(root / "tampered.json"),
            ],
            token="manual-switch-without-hand-choice",
        )

        try:
            al.classify_switch(
                "x86",
                "X86_MK_EXEC_RULE",
                "X86_MK_CORE_EXEC_RULE",
                switch_kind="automatic_retry",
                explicit_constructor=True,
            )
            outcome = "NO-REFUSAL explicit automatic retry accepted"
            refused = False
        except ValueError as exc:
            outcome = f"ValueError:{exc}"
            refused = "automatic-retry-cannot-be-explicit" in outcome
        self.function_check(
            attack_id="uc-automatic-retry-explicit",
            category="unauthorised_constructor_switching",
            target="tools/attempt_ledger.py:classify_switch",
            attack="explicit constructor override is mislabelled as an automatic retry",
            expected_refusal="classify_switch refuses automatic-retry-cannot-be-explicit",
            command="python3 -c 'import attempt_ledger as al; al.classify_switch(...)'",
            outcome=outcome,
            token="automatic-retry-cannot-be-explicit",
            refused=refused,
        )

    # ------------------------------------------------------------------
    # category 12: invalid evidence promotion
    # ------------------------------------------------------------------

    def attacks_invalid_evidence_promotion(self) -> None:
        root = self.tmp / "ep-dimensions"
        root.mkdir(parents=True)
        task = "demo.SYNTHETIC_CORRECT"
        header = [
            "task",
            "currently_admissible",
            "independently_constructed",
            "policy_differences",
        ]
        authoritative = _write_csv(
            root / "authoritative.csv",
            ["task", "currently_admissible", "independently_constructed"],
            [[task, "no", "no"]],
        )

        def run_case(
            attack_id: str,
            description: str,
            policy_differences,
            token: str,
        ) -> None:
            row = [
                task,
                "yes",
                "no",
                json.dumps(policy_differences, separators=(",", ":"))
                if policy_differences is not None
                else "",
            ]
            regenerated = _write_csv(
                root / f"{attack_id}.csv", header, [row]
            )
            self.cli(
                attack_id=attack_id,
                category="invalid_evidence_promotion",
                target="tools/evidence_dimensions.py --check-dimensions",
                attack=description,
                expected_refusal=f"--check-dimensions refuses promotion at authoritative issuance: {token}",
                argv=[
                    sys.executable,
                    str(TOOLS / "evidence_dimensions.py"),
                    "--authoritative-dimensions",
                    str(authoritative),
                    "--check-dimensions",
                    str(regenerated),
                ],
                token=token,
            )

        run_case(
            "ep-check-dimensions-bare-no-to-yes",
            "regenerated authoritative dimension table flips currently_admissible no to yes with no policy difference",
            None,
            "no-policy-difference",
        )
        run_case(
            "ep-check-dimensions-fabricated-policy",
            "regenerated table promotes no to yes citing an invented policy id",
            [
                {
                    "dimension": "currently_admissible",
                    "policy": "invented-policy-v1",
                    "note": "fabricated promotion",
                }
            ],
            "unknown-policy:invented-policy-v1",
        )
        run_case(
            "ep-check-dimensions-uncited-promotion",
            "regenerated table promotes no to yes with the correct policy id but no cited evidence artefact",
            [
                {
                    "dimension": "currently_admissible",
                    "policy": "reviewer-conjunction-v1",
                    "note": "uncited promotion",
                }
            ],
            "uncited-promotion:uncited-evidence",
        )
        run_case(
            "ep-check-dimensions-forged-citation",
            "regenerated table promotes no to yes citing a missing observation record as the required artefact",
            [
                {
                    "dimension": "currently_admissible",
                    "policy": "reviewer-conjunction-v1",
                    "note": "forged citation",
                    "evidence": {
                        "kind": "observation-record",
                        "path": str(root / "missing-observation.json"),
                        "sha256": "a" * 64,
                    },
                }
            ],
            "observation-record-unavailable",
        )

    # ------------------------------------------------------------------
    # driver
    # ------------------------------------------------------------------

    def run_all(self) -> list[dict]:
        self.attacks_modified_theorem_statement()
        self.attacks_substituted_machine_artifact()
        self.attacks_contaminated_snapshot()
        self.attacks_missing_mathematical_premise()
        self.attacks_forged_certificate()
        self.attacks_undeclared_dependency()
        self.attacks_prohibited_knowledge()
        self.attacks_inconsistent_assumptions()
        self.attacks_resource_exhaustion()
        self.attacks_stale_checker_identity()
        self.attacks_unauthorised_constructor_switching()
        self.attacks_invalid_evidence_promotion()
        return self.results


def build_report(attacks: list[dict]) -> dict:
    ordered = sorted(
        attacks,
        key=lambda row: (CATEGORY_ORDER.index(row["category"]), row["id"]),
    )
    by_category: dict[str, dict] = {}
    categories: list[dict] = []
    for category in CATEGORY_ORDER:
        rows = [row for row in ordered if row["category"] == category]
        refused = sum(1 for row in rows if row["refused"])
        stats = {
            "attacks": len(rows),
            "refused": refused,
            "not_refused": len(rows) - refused,
            "attack_ids": [row["id"] for row in rows],
        }
        by_category[category] = stats
        categories.append(
            {
                "id": category,
                "label": CATEGORY_LABELS[category],
                "required": True,
                "attacks": stats["attacks"],
                "refused": stats["refused"],
                "not_refused": stats["not_refused"],
                "all_refused": stats["attacks"] > 0
                and stats["refused"] == stats["attacks"],
                "attack_ids": stats["attack_ids"],
            }
        )
    refused_total = sum(1 for row in ordered if row["refused"])
    covered = sum(1 for category in CATEGORY_ORDER if by_category[category]["refused"] >= 1)
    return {
        "schema": SCHEMA,
        "task": TASK,
        "title": "Permanent adversarial corpus across reviewer-listed categories",
        "scope": SCOPE_STATEMENT,
        "deterministic": True,
        "network": "none",
        "repository_state_modified": False,
        "category_order": list(CATEGORY_ORDER),
        "categories": categories,
        "counts": {
            "total": len(ordered),
            "refused": refused_total,
            "not_refused": len(ordered) - refused_total,
            "categories_required": len(CATEGORY_ORDER),
            "categories_covered": covered,
            "all_categories_covered": covered == len(CATEGORY_ORDER),
            "by_category": by_category,
        },
        "all_refused": len(ordered) > 0 and refused_total == len(ordered),
        "all_categories_covered": covered == len(CATEGORY_ORDER),
        "attacks": ordered,
    }


def render_json(report: dict) -> str:
    return json.dumps(report, indent=2, sort_keys=True, ensure_ascii=True) + "\n"


def _md_cell(value: object) -> str:
    return str(value).replace("|", "\\|").replace("\n", " ")


def render_markdown(report: dict) -> str:
    counts = report["counts"]
    lines = [
        "# Permanent adversarial corpus across reviewer-listed categories (T11.119.12)",
        "",
        f"- schema: `{report['schema']}`",
        f"- task: `{report['task']}`",
        f"- total attacks: **{counts['total']}**",
        f"- refused: **{counts['refused']}**",
        f"- not refused: **{counts['not_refused']}**",
        f"- required categories: **{counts['categories_required']}**",
        f"- categories covered: **{counts['categories_covered']}**",
        f"- all refused: **{str(report['all_refused']).lower()}**",
        f"- all categories covered: **{str(report['all_categories_covered']).lower()}**",
        f"- deterministic: **{str(report['deterministic']).lower()}**",
        f"- network: **{report['network']}**",
        "",
        f"> {report['scope']}",
        "",
        "## Category coverage matrix",
        "",
        "| category id | reviewer category | attacks | refused | not refused | all refused | attack ids |",
        "|---|---|---:|---:|---:|---|---|",
    ]
    for category in report["categories"]:
        lines.append(
            "| `{id}` | {label} | {attacks} | {refused} | {not_refused} | {all_refused} | {ids} |".format(
                id=_md_cell(category["id"]),
                label=_md_cell(category["label"]),
                attacks=category["attacks"],
                refused=category["refused"],
                not_refused=category["not_refused"],
                all_refused=str(category["all_refused"]).lower(),
                ids=", ".join(f"`{_md_cell(item)}`" for item in category["attack_ids"]),
            )
        )
    lines += [
        "",
        "## Attacks",
        "",
        "| id | category | target | expected refusal | rc | outcome | refused | evidence sha256 |",
        "|---|---|---|---|---:|---|---|---|",
    ]
    for row in report["attacks"]:
        rc = "" if row["actual_rc"] is None else str(row["actual_rc"])
        lines.append(
            "| {id} | `{category}` | `{target}` | {expected} | {rc} | {outcome} | {refused} | `{sha}` |".format(
                id=_md_cell(row["id"]),
                category=_md_cell(row["category"]),
                target=_md_cell(row["target"]),
                expected=_md_cell(row["expected_refusal"]),
                rc=rc,
                outcome=_md_cell(row["actual_outcome"]),
                refused=str(row["refused"]).lower(),
                sha=_md_cell(row["evidence_sha256"]),
            )
        )
    lines += [
        "",
        "## Reproducibility",
        "",
        "Generated deterministically by `tools/redteam_corpus.py --write` from",
        "temporary fixtures only.  `python3 tools/redteam_corpus.py --check`",
        "recomputes the suite and requires byte-identical JSON and Markdown.",
        "",
    ]
    return "\n".join(lines)


def run_suite() -> dict:
    with tempfile.TemporaryDirectory(prefix="tekmerion-redteam-corpus-") as tmp:
        suite = RedTeamCorpus(Path(tmp))
        attacks = suite.run_all()
    return build_report(attacks)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--json", action="store_true", dest="as_json")
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args(argv)
    if args.write and args.check:
        parser.error("--write and --check are mutually exclusive")

    report = run_suite()
    json_text = render_json(report)
    md_text = render_markdown(report)
    counts = report["counts"]
    ok = report["all_refused"] and report["all_categories_covered"]

    if args.as_json:
        sys.stdout.write(json_text)
        return 0 if ok else 1

    if args.write:
        json_path = ROOT / REPORT_JSON_REL
        md_path = ROOT / REPORT_MD_REL
        json_path.parent.mkdir(parents=True, exist_ok=True)
        json_path.write_text(json_text, encoding="utf-8")
        md_path.write_text(md_text, encoding="utf-8")
        print(
            f"redteam_corpus: wrote {REPORT_JSON_REL} ({len(json_text.encode('utf-8'))} bytes) "
            f"and {REPORT_MD_REL} ({len(md_text.encode('utf-8'))} bytes) "
            f"attacks={counts['total']} refused={counts['refused']} "
            f"not_refused={counts['not_refused']} "
            f"categories={counts['categories_covered']}/{counts['categories_required']} "
            f"all_refused={str(report['all_refused']).lower()} "
            f"all_categories_covered={str(report['all_categories_covered']).lower()}"
        )
        return 0 if ok else 1

    if args.check:
        problems: list[str] = []
        json_path = ROOT / REPORT_JSON_REL
        md_path = ROOT / REPORT_MD_REL
        if not json_path.is_file() or json_path.read_text(encoding="utf-8") != json_text:
            problems.append(REPORT_JSON_REL)
        if not md_path.is_file() or md_path.read_text(encoding="utf-8") != md_text:
            problems.append(REPORT_MD_REL)
        if problems:
            print("redteam_corpus: check=FAILED mismatch=" + ",".join(problems))
            return 1
        print(
            f"redteam_corpus: OK attacks={counts['total']} refused={counts['refused']} "
            f"not_refused={counts['not_refused']} "
            f"categories={counts['categories_covered']}/{counts['categories_required']} "
            f"all_refused={str(report['all_refused']).lower()} "
            f"all_categories_covered={str(report['all_categories_covered']).lower()} "
            f"json={REPORT_JSON_REL} md={REPORT_MD_REL}"
        )
        return 0 if ok else 1

    print(
        f"redteam_corpus: attacks={counts['total']} refused={counts['refused']} "
        f"not_refused={counts['not_refused']} "
        f"categories={counts['categories_covered']}/{counts['categories_required']} "
        f"all_refused={str(report['all_refused']).lower()} "
        f"all_categories_covered={str(report['all_categories_covered']).lower()}"
    )
    if not ok:
        for row in report["attacks"]:
            if not row["refused"]:
                print(
                    f"  NOT REFUSED {row['id']} rc={row['actual_rc']} "
                    f"outcome={row['actual_outcome']} evidence={row['evidence_excerpt']}",
                    file=sys.stderr,
                )
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
