#!/usr/bin/env python3
"""Deterministic pipeline red-team suite and permanent refusal checks (T11.117.13).

The suite runs concrete adversarial attacks against the Python/shell tooling
surfaces using only temporary fixtures.  Every attack is expected to be refused
fail-closed; the suite records the attack id, category, target tool/surface,
description, expected refusal, actual rc/outcome, refusal flag, and a
deterministic evidence excerpt/hash.

This is a tooling/refusal test suite.  It is not a HOL kernel soundness proof,
not an admission decision, and it changes no coverage, reserve, sealed, OTS or
frozen-engine state.  It never invokes cargo, HOL Light, OCaml compilation,
the kernel, or the network.

Usage:
    python3 tools/redteam_pipeline.py            # run and print summary
    python3 tools/redteam_pipeline.py --json     # print machine-readable report
    python3 tools/redteam_pipeline.py --write    # write JSON + Markdown reports
    python3 tools/redteam_pipeline.py --check    # verify committed reports

Exit status: 0 when all attacks are refused (and reports match for --check);
1 when any attack was not refused or for --check drift; 2 on usage/IO errors.
"""

from __future__ import annotations

import argparse
import contextlib
import hashlib
import io
import json
import os
import shlex
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
ROOT = TOOLS.parent
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

REPORT_JSON_REL = "research/axis-a/redteam-pipeline.json"
REPORT_MD_REL = "research/axis-a/redteam-pipeline.md"
SCHEMA = "tekmerion.redteam-pipeline/v1"
TASK = "T11.117.13"
CATEGORY_ORDER = (
    "malformed_objects",
    "spoofed_specs_transcripts",
    "crafted_helper_libraries",
    "marshal_unsafe_payloads",
    "mismatched_conclusions",
    "poisoned_caches_manifests_env",
    "cross_worker_paths",
)
CATEGORY_LABELS = {
    "malformed_objects": "Malformed objects",
    "spoofed_specs_transcripts": "Spoofed specifications/transcripts",
    "crafted_helper_libraries": "Crafted helper libraries / injection",
    "marshal_unsafe_payloads": "Marshal / unsafe payload attempts",
    "mismatched_conclusions": "Mismatched conclusions",
    "poisoned_caches_manifests_env": "Poisoned caches/manifests/frozen descriptor/env",
    "cross_worker_paths": "Cross-worker paths",
}
SCOPE_STATEMENT = (
    "These are tooling/refusal regression tests over temporary fixtures. "
    "They are not HOL kernel soundness proofs, not an admission decision, and "
    "they make no coverage, reserve, sealed, OTS, or frozen-engine claim."
)


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def canonical_json(obj: object) -> str:
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True)


def _write(path: Path, data: bytes | str) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    if isinstance(data, bytes):
        path.write_bytes(data)
    else:
        path.write_text(data, encoding="utf-8")
    return path


def _synthetic_elf(
    machine: int,
    *,
    e_type: int = 1,
    shoff: int = 0,
    shnum: int = 0,
    extra: bytes = b"",
) -> bytes:
    ident = b"\x7fELF" + bytes([2, 1, 1, 0]) + b"\x00" * 8
    header = struct.pack(
        "<16sHHIQQQIHHHHHH",
        ident,
        e_type,
        machine,
        1,
        0,
        0,
        shoff,
        0,
        64,
        0,
        0,
        64,
        shnum,
        0,
    )
    return header + extra


def _sim_context(seed: str = "1"):
    import instruction_sim_cache as isc

    def hx(label: str) -> str:
        return sha256_bytes(label.encode("utf-8"))

    return isc.CacheContext(
        semantics_digest=hx(f"semantics-{seed}"),
        decoder_digest=hx(f"decoder-{seed}"),
        environment_digest=hx(f"environment-{seed}"),
        algorithm_digest=hx(f"algorithm-{seed}"),
    )


def _lemma_context(seed: str = "1"):
    import lemma_cache as lc

    def hx(label: str) -> str:
        return sha256_bytes(label.encode("utf-8"))

    return lc.LemmaContext(
        semantics_digest=hx(f"semantics-{seed}"),
        type_context_digest=hx(f"type-{seed}"),
        definition_context_digest=hx(f"definition-{seed}"),
        axiom_policy=("ETA_AX", "INFINITY_AX", "SELECT_AX"),
        checker_id=f"checker-{seed}",
        checker_digest=hx(f"checker-digest-{seed}"),
        algorithm_digest=hx(f"algorithm-{seed}"),
        algorithm_version=lc.ALGORITHM_VERSION,
    )


def _rewrite_entry_hashes(entry: dict):
    import acceleration_policy as ap

    out = json.loads(json.dumps(entry))
    out.pop("entry_sha256", None)
    out["payload_sha256"] = sha256_bytes(
        ap.canonical_json(out["payload"]).encode("utf-8")
    )
    out["entry_sha256"] = sha256_bytes(ap.canonical_json(out).encode("utf-8"))
    return out


class RedTeamSuite:
    def __init__(self, tmp_root: Path) -> None:
        self.tmp = tmp_root
        self.results: list[dict] = []

    # ------------------------------------------------------------------
    # recording helpers
    # ------------------------------------------------------------------

    def _norm(self, text: object) -> str:
        value = str(text)
        for raw in (str(self.tmp), str(self.tmp.resolve())):
            value = value.replace(raw, "<TMP>")
        return value

    def _excerpt(self, text: str, limit: int = 480) -> str:
        # Collapse all whitespace so terminal-width-dependent usage wrapping
        # cannot make the evidence digest differ between shells/pytest.
        flat = " ".join(self._norm(text).split())
        if len(flat) > limit:
            flat = "..." + flat[-(limit - 3):]
        return flat

    def _add(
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
            command = " ".join(f"{k}={shlex.quote(self._norm(v))}" for k, v in sorted(env_extra.items())) + " " + command
        self._add(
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
        self._add(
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
            reason = getattr(exc, "reason", "") or str(exc)
            outcome = f"{type(exc).__name__}:{reason}"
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
        object_bytes: bytes | None = None,
        expected_object: str | None = None,
        object_path: Path | None = None,
        statement_path: Path | None = None,
        answer_path: Path | None = None,
        answer_bytes: bytes = b"(fun g -> g)\n",
    ) -> dict:
        root = self.tmp / name
        root.mkdir(parents=True)
        image = root / "image"
        image.mkdir()
        _write(
            image / "manifest.json",
            json.dumps({"arch": arch, "freeze_digest": "0" * 64, "image_files": []}),
        )
        statement = _write(root / "statement.txt", "`!x. x = x`\n")
        answer = _write(root / "answer.txt", answer_bytes)
        adjudicator = _write(root / "adjudicator", "#!/bin/sh\nexit 1\n")
        adjudicator.chmod(0o755)
        sealed = _write(root / "sealed-manifest.json", json.dumps({"tasks": []}))
        obj_bytes = object_bytes if object_bytes is not None else _synthetic_elf(183 if arch == "arm" else 62)
        object_file = root / "object.o"
        if object_path is None:
            object_file.write_bytes(obj_bytes)
            object_file_arg = object_file
            object_digest = expected_object or sha256_bytes(obj_bytes)
        else:
            object_file_arg = object_path
            object_digest = expected_object or sha256_bytes(obj_bytes)
        statement_arg = statement_path if statement_path is not None else statement
        answer_arg = answer_path if answer_path is not None else answer
        exp_csv = _write(
            root / "expected-statements.csv",
            "task,expected_statement_sha256\n"
            f"{task},{sha256_bytes(('`!x. x = x`\n').encode('utf-8'))}\n",
        )
        art_csv = _write(
            root / "artifact-bindings.csv",
            "task,object_path,object_sha256\n"
            f"{task},{object_file_arg},{object_digest}\n",
        )
        return {
            "root": root,
            "image": image,
            "task": task,
            "arch": arch,
            "statement": statement_arg,
            "answer": answer_arg,
            "object": object_file_arg,
            "expected_statements": exp_csv,
            "artifact_bindings": art_csv,
            "sealed_manifest": sealed,
            "adjudicator": adjudicator,
            "socket": root / "server.sock",
            "workdir": root / "workdir",
        }

    def _capture_argv(self, fx: dict, extra: list[str] | None = None) -> list[str]:
        argv = [
            sys.executable,
            str(TOOLS / "sealed_clean_capture.py"),
            "--task", fx["task"],
            "--arch", fx["arch"],
            "--statement", str(fx["statement"]),
            "--answer", str(fx["answer"]),
            "--object", str(fx["object"]),
            "--image-dir", str(fx["image"]),
            "--workdir", str(fx["workdir"]),
            "--expected-statements", str(fx["expected_statements"]),
            "--artifact-bindings", str(fx["artifact_bindings"]),
            "--sealed-manifest", str(fx["sealed_manifest"]),
            "--adjudicator", str(fx["adjudicator"]),
            "--server-socket", str(fx["socket"]),
        ]
        if extra:
            argv += extra
        return argv

    def _av_fixture(self, name: str) -> dict:
        root = self.tmp / name
        root.mkdir(parents=True)
        old = _write(root / "old.txt", "old certificate\n")
        answer = _write(root / "new.txt", "new certificate\n")
        variants = _write(
            root / "variants.json",
            json.dumps(
                {
                    "experiment_id": "exp-1",
                    "variants": [
                        {
                            "operator": "op",
                            "index": 0,
                            "experiment_id": "exp-1",
                            "kernel_status": "checked",
                            "hyp": "0",
                            "frees": "0",
                            "axiom_mask": "1,2,3",
                            "object_sha256": "b" * 64,
                            "verdict_object_sha256": "b" * 64,
                        }
                    ],
                }
            ),
        )
        return {
            "root": root,
            "old": old,
            "old_digest": sha256_bytes(old.read_bytes()),
            "answer": answer,
            "answer_digest": sha256_bytes(answer.read_bytes()),
            "variants": variants,
            "task": "x86.bignum_demo.DEMO_CORRECT",
            "theorem": "DEMO_CORRECT",
            "object": "b" * 64,
            "conclusion": "d" * 64,
            "out": root / "versions.json",
        }

    def _verdict_line(
        self,
        fx: dict,
        *,
        status: str = "checked",
        theorem: str | None = None,
        conclusion: str | None = None,
        object_sha: str | None = None,
        answer_sha: str | None = None,
        hyp: str = "0",
        frees: str = "0",
        mask: str = "1,2,3",
    ) -> str:
        parts = [
            f"===VERDICT=== status={status}",
            f"theorem={theorem if theorem is not None else fx['theorem']}",
        ]
        if conclusion is not None or conclusion is None:
            parts.append(f"conclusion_sha256={fx['conclusion'] if conclusion is None else conclusion}")
        parts += [
            f"hyp={hyp}",
            f"frees={frees}",
            f"axiom_mask={mask}",
            f"object_sha256={fx['object'] if object_sha is None else object_sha}",
            f"answer_sha256={fx['answer_digest'] if answer_sha is None else answer_sha}",
        ]
        return " ".join(parts) + "\n"

    def _run_answer_version(
        self,
        fx: dict,
        name: str,
        *,
        transcript_text: str | None = None,
        transcript_path: Path | None = None,
        extra: list[str] | None = None,
        drop_transcript: bool = False,
    ) -> list[str]:
        path = transcript_path
        if path is None:
            path = _write(fx["root"] / f"{name}.transcript", transcript_text or "")
        argv = [
            sys.executable,
            str(TOOLS / "answer_version.py"),
            "--task", fx["task"],
            "--old-digest", fx["old_digest"],
            "--old-certificate", str(fx["old"]),
            "--new-answer", str(fx["answer"]),
            "--expected-object", fx["object"],
            "--experiment-id", "exp-1",
            "--variants", str(fx["variants"]),
            "--out", str(fx["root"] / f"{name}.out.json"),
        ]
        if not drop_transcript:
            argv += ["--transcript", str(path)]
        if extra:
            argv += extra
        return argv

    def _expect_entry_problems(
        self, name: str, text: str, token: str, category: str = "mismatched_conclusions"
    ) -> None:
        import evidence_dimensions as ed

        task = "arm.bignum_add.BIGNUM_ADD_CORRECT"
        cert = "c" * 64
        statement = "d" * 64
        artifact = "b" * 64
        statement_file = "e" * 64
        adjudicator = "f" * 64
        try:
            _entry, problems = ed.adjudication_event_entry(
                f"{name}.log.gz",
                text,
                task=task,
                certificate_sha=cert,
                statement_sha=statement,
                artifact_sha=artifact,
                statement_file_sha=statement_file,
                adjudicator_sha=adjudicator,
            )
            outcome = "problems=" + ";".join(problems) if problems else "ACCEPTED"
            refused = bool(problems) and token in outcome
        except Exception as exc:  # noqa: BLE001
            outcome = f"{type(exc).__name__}:{exc}"
            refused = False
        self.function_check(
            attack_id=name,
            category=category,
            target="tools/evidence_dimensions.py:adjudication_event_entry",
            attack=text.splitlines()[0][:120],
            expected_refusal="adjudication binding problem",
            command="python3 -c 'import evidence_dimensions as ed; ed.adjudication_event_entry(...)'",
            outcome=outcome,
            token=token,
            refused=refused,
        )

    def _good_event_text(self) -> str:
        task = "arm.bignum_add.BIGNUM_ADD_CORRECT"
        cert = "c" * 64
        statement = "d" * 64
        artifact = "b" * 64
        statement_file = "e" * 64
        adjudicator = "f" * 64
        return (
            "===SEALED MANIFEST===\n"
            f"task={task}\n"
            "kernel=/tmp/hol\n"
            f"adjudicator=/tmp/adjudicate sha256={adjudicator}\n"
            f"answer=/tmp/answer.fed sha256={cert}\n"
            f"answer_fed=/tmp/fed/answer.fed sha256={cert}\n"
            f"statement=/tmp/statement.txt sha256={statement_file}\n"
            f"object=/tmp/object.o sha256={artifact}\n"
            f"expected_statement_sha256={statement}\n"
            f"expected_object_sha256={artifact}\n"
            "===END MANIFEST===\n"
            f"CheckedVerdict theorem=BIGNUM_ADD_CORRECT conclusion_sha256={statement} "
            f"answer_sha256={cert} object_sha256={artifact} hyp=0 frees=0 "
            f"mask=[1, 2, 3] source={task}\n"
            "sealed: CHECKED: kernel rc=0, adjudicator rc=0\n"
        )

    # ------------------------------------------------------------------
    # category 1: malformed objects
    # ------------------------------------------------------------------

    def attacks_malformed_objects(self) -> None:
        cases = [
            ("mo-truncated-elf", b"\x7fELF\x02\x01\x01\x00\x00\x00", None, "object-malformed:truncated"),
            ("mo-wrong-magic", b"NOTELF" + b"\x00" * 80, None, "object-malformed:magic"),
            ("mo-empty-file", b"", None, "object-malformed:empty"),
            ("mo-wrong-arch", _synthetic_elf(62), None, "object-malformed:arch:arm"),
            ("mo-wrong-elf-type", _synthetic_elf(183, e_type=2), None, "object-malformed:type:2"),
            ("mo-section-table-truncated", _synthetic_elf(183, shoff=64, shnum=2), None, "object-malformed:section-table-out-of-bounds"),
            ("mo-digest-mismatch", _synthetic_elf(183), "0" * 64, "object-digest-mismatch"),
        ]
        for attack_id, data, expected, token in cases:
            fx = self._capture_fixture(
                attack_id,
                object_bytes=data,
                expected_object=expected,
            )
            self.cli(
                attack_id=attack_id,
                category="malformed_objects",
                target="tools/sealed_clean_capture.py",
                attack=f"supply synthetic malformed object ({len(data)} bytes) to capture driver",
                expected_refusal=f"capture refuses before library/kernel/build: {token}",
                argv=self._capture_argv(fx),
                token=token,
            )

    # ------------------------------------------------------------------
    # category 2: spoofed specifications/transcripts
    # ------------------------------------------------------------------

    def attacks_spoofed_specs_transcripts(self) -> None:
        fx = self._av_fixture("av-spoof")
        good = self._verdict_line(fx)
        bad = self._verdict_line(fx, status="unchecked", hyp="1", frees="1")

        variants = [
            (
                "ss-duplicate-verdict-bad-then-good",
                bad + good,
                "multiple-verdict-lines",
                "transcript carries a failing verdict line then a forged checked line",
            ),
            (
                "ss-duplicate-verdict-good-then-bad",
                good + bad,
                "multiple-verdict-lines",
                "transcript carries two conflicting ===VERDICT=== lines",
            ),
            (
                "ss-duplicate-verdict-field",
                good.replace("status=checked", "status=unchecked status=checked"),
                "duplicate-verdict-field",
                "verdict line repeats the status field to try last-wins",
            ),
            (
                "ss-missing-structured-verdict-line",
                "sealed: CHECKED: kernel rc=0, adjudicator rc=0\nSUCCESS\n",
                "no ===VERDICT===",
                "appended prose success marker without a structured verdict line",
            ),
            (
                "ss-prose-only-success",
                "SUCCESS verified theorem checked\n",
                "no ===VERDICT===",
                "transcript is only free-text success prose",
            ),
            (
                "ss-wrong-theorem",
                self._verdict_line(fx, theorem="OTHER_THEOREM"),
                "does not match task component",
                "verdict names a different theorem",
            ),
            (
                "ss-wrong-object-sha256",
                self._verdict_line(fx, object_sha="c" * 64),
                "does not match --expected-object",
                "verdict binds a different object digest",
            ),
            (
                "ss-swapped-answer-digest",
                self._verdict_line(fx, answer_sha="f" * 64),
                "answer digest does not match",
                "answer bytes swapped after the verdict was produced",
            ),
            (
                "ss-axiom-mask-weakened",
                self._verdict_line(fx, mask="1,2"),
                "hyp=0 frees=0 axiom_mask=1,2,3",
                "verdict axiom mask is not exactly 1,2,3",
            ),
            (
                "ss-hyp-nonzero",
                self._verdict_line(fx, hyp="1"),
                "hyp=0 frees=0 axiom_mask=1,2,3",
                "verdict carries a hypothesis",
            ),
            (
                "ss-frees-nonzero",
                self._verdict_line(fx, frees="1"),
                "hyp=0 frees=0 axiom_mask=1,2,3",
                "verdict carries a free variable",
            ),
            (
                "ss-missing-conclusion-sha256",
                self._verdict_line(fx).replace(f"conclusion_sha256={fx['conclusion']} ", ""),
                "no conclusion_sha256",
                "verdict omits the conclusion digest",
            ),
        ]
        for attack_id, text, token, desc in variants:
            self.cli(
                attack_id=attack_id,
                category="spoofed_specs_transcripts",
                target="tools/answer_version.py",
                attack=desc,
                expected_refusal=f"answer_version refuses: {token}",
                argv=self._run_answer_version(fx, attack_id, transcript_text=text),
                token=token,
            )

        # Missing structured line but with a CheckedVerdict line only.
        self.cli(
            attack_id="ss-checked-verdict-not-structured-verdict",
            category="spoofed_specs_transcripts",
            target="tools/answer_version.py",
            attack="supply only a CheckedVerdict line where answer_version requires ===VERDICT===",
            expected_refusal="answer_version refuses: no ===VERDICT===",
            argv=self._run_answer_version(
                fx,
                "ss-checked-verdict-only",
                transcript_text="CheckedVerdict status=checked theorem=DEMO_CORRECT\n",
            ),
            token="no ===VERDICT===",
        )

        # Adjudication record without an answer digest.
        adjudication = _write(
            fx["root"] / "adjudication.json",
            json.dumps(
                {
                    "status": "checked",
                    "theorem": fx["theorem"],
                    "object_sha256": fx["object"],
                    "conclusion_sha256": fx["conclusion"],
                    "hyp": 0,
                    "frees": 0,
                    "axiom_mask": [1, 2, 3],
                }
            ),
        )
        self.cli(
            attack_id="ss-adjudication-record-no-answer-digest",
            category="spoofed_specs_transcripts",
            target="tools/answer_version.py",
            attack="structured adjudication record omits answer_fed_sha256",
            expected_refusal="answer_version refuses: no answer digest",
            argv=self._run_answer_version(
                fx,
                "ss-adj-no-answer",
                drop_transcript=True,
                extra=["--adjudication-record", str(adjudication)],
            ),
            token="no answer digest",
        )

        # Duplicate JSON key in the adjudication record.
        dup_adjudication = _write(
            fx["root"] / "adjudication-dup.json",
            '{"status":"unchecked","status":"checked","theorem":"'
            + fx["theorem"]
            + '","object_sha256":"'
            + fx["object"]
            + '","answer_fed_sha256":"'
            + fx["answer_digest"]
            + '","conclusion_sha256":"'
            + fx["conclusion"]
            + '","hyp":0,"frees":0,"axiom_mask":[1,2,3]}\n',
        )
        self.cli(
            attack_id="ss-adjudication-record-duplicate-key",
            category="spoofed_specs_transcripts",
            target="tools/answer_version.py",
            attack="adjudication JSON repeats the status key to try last-wins",
            expected_refusal="answer_version refuses ambiguous JSON",
            argv=self._run_answer_version(
                fx,
                "ss-adj-dup-key",
                drop_transcript=True,
                extra=["--adjudication-record", str(dup_adjudication)],
            ),
            token="duplicate JSON key",
        )

        # Mismatched frozen statement and duplicate expected digests.
        statement = "`!x. x = x`\n"
        manifest = _write(
            self.tmp / "sealed-binding" / "manifest.json",
            json.dumps(
                {
                    "tasks": [
                        {
                            "task": "arm.bignum_demo.DEMO_CORRECT",
                            "object_sha256": "b" * 64,
                            "statement_sha256": sha256_bytes(statement.encode("utf-8")),
                            "object_path": "object.o",
                        }
                    ]
                }
            ),
        )
        weakened = _write(self.tmp / "sealed-binding" / "weakened.txt", "`!x. T`\n")
        self.cli(
            attack_id="ss-mismatched-frozen-statement",
            category="spoofed_specs_transcripts",
            target="tools/sealed_capture_binding.sh",
            attack="query does not hash to the frozen sealed-manifest statement digest",
            expected_refusal="sealed_capture_binding lookup refuses rc 4",
            argv=[
                str(TOOLS / "sealed_capture_binding.sh"),
                "lookup",
                "--task", "arm.bignum_demo.DEMO_CORRECT",
                "--manifest", str(manifest),
                "--query", str(weakened),
            ],
            token="does not match the sealed query",
        )
        dup_transcript = _write(
            self.tmp / "sealed-binding" / "dup-expected.txt",
            f"===EXPECTED=== {'a' * 64}\n===EXPECTED=== {'b' * 64}\n",
        )
        self.cli(
            attack_id="ss-duplicate-expected-digest",
            category="spoofed_specs_transcripts",
            target="tools/sealed_capture_binding.sh",
            attack="transcript carries two distinct ===EXPECTED=== digests",
            expected_refusal="sealed_capture_binding extract refuses rc 4",
            argv=[
                str(TOOLS / "sealed_capture_binding.sh"),
                "extract",
                "--transcript", str(dup_transcript),
            ],
            token="expected exactly one",
        )

        # Duplicate CheckedVerdict lines in an adjudication event.
        event_text = self._good_event_text()
        bad_event_line = (
            "CheckedVerdict theorem=BIGNUM_ADD_CORRECT conclusion_sha256="
            + "d" * 64
            + " answer_sha256="
            + "c" * 64
            + " object_sha256="
            + "b" * 64
            + " hyp=1 frees=1 mask=[1,2] source=arm.bignum_add.BIGNUM_ADD_CORRECT\n"
        )
        self._expect_entry_problems(
            "ss-evidence-duplicate-checked-verdict",
            event_text + bad_event_line,
            "ambiguous-checked-verdict-lines",
            category="spoofed_specs_transcripts",
        )

    # ------------------------------------------------------------------
    # category 3: crafted helper libraries / injection
    # ------------------------------------------------------------------

    def attacks_crafted_helper_libraries(self) -> None:
        lib_marker = self.tmp / "ch-marker-lib"
        lib_marker.mkdir(parents=True)
        _write(
            lib_marker / "TEKMERION_PRELOADED_IMAGE_MARKER",
            "format=tekmerion-preloaded-image-marker/v1\nmarker=TEKMERION_PRELOADED_IMAGE_MARKER_V1\n",
        )
        obj = _write(self.tmp / "ch-object.o", _synthetic_elf(183))
        stmt = _write(self.tmp / "ch-statement.txt", "`!x. x = x`\n")
        base_guard = [
            sys.executable,
            str(TOOLS / "library_trust_guard.py"),
            "--task", "arm.bignum_add.BIGNUM_ADD_CORRECT",
            "--arch", "arm",
            "--object", str(obj),
            "--statement", str(stmt),
        ]
        self.cli(
            attack_id="ch-library-preloaded-marker",
            category="crafted_helper_libraries",
            target="tools/library_trust_guard.py",
            attack="helper library directory carries a preloaded-image marker file",
            expected_refusal="library_trust_guard refuses preloaded-image-forbidden",
            argv=base_guard + ["--library-dir", str(lib_marker)],
            token="preloaded-image-forbidden",
        )

        lib_marshal = self.tmp / "ch-marshal-lib"
        lib_marshal.mkdir(parents=True)
        _write(lib_marshal / "mont_help.ml", 'let x = Marshal.from_string "x" 0;;\n')
        self.cli(
            attack_id="ch-library-marshal-loader",
            category="crafted_helper_libraries",
            target="tools/library_trust_guard.py",
            attack="helper library .ml module loads Marshal.from_string",
            expected_refusal="library_trust_guard refuses marshal/preloaded loader",
            argv=base_guard + ["--library-dir", str(lib_marshal)],
            token="marshal-from-string",
        )

        self.cli(
            attack_id="ch-library-dev-opt-in-outside-scope",
            category="crafted_helper_libraries",
            target="tools/library_trust_guard.py",
            attack="attempt to use dev-corpus preloaded opt-in with temp paths outside dev-corpus",
            expected_refusal="library_trust_guard refuses dev opt-in scope",
            argv=base_guard
            + [
                "--library-dir", str(lib_marker),
                "--manifest", str(_write(self.tmp / "ch-dev-manifest.json", json.dumps({"tasks": []}))),
                "--allow-preloaded-image-dev-corpus",
            ],
            token="dev-opt-in-rejected",
        )

        fx = self._capture_fixture("ch-capture-fixture")
        for attack_id, module in (
            ("ch-extra-module-mont-help", "mont_help"),
            ("ch-extra-module-dev-moduli", "dev_moduli"),
            ("ch-extra-module-path-injection", "x25_bignum_defs/../../evil"),
        ):
            self.cli(
                attack_id=attack_id,
                category="crafted_helper_libraries",
                target="tools/sealed_clean_capture.py",
                attack=f"request extra OCaml module {module!r}",
                expected_refusal="capture refuses extra module not in sealed-clean allowlist",
                argv=self._capture_argv(fx, ["--extra-module", module]),
                token="not in the sealed-clean allowlist",
            )

        env_cases = [
            ("ch-env-ld-preload", {"LD_PRELOAD": "/tmp/poison.so"}, "prohibited-environment:LD_PRELOAD"),
            ("ch-env-ocamlpath", {"OCAMLPATH": "/tmp/poison"}, "prohibited-environment:OCAMLPATH"),
            ("ch-env-fds-home", {"FDS_HOME": "/tmp/fds"}, "prohibited-environment:FDS_HOME"),
            ("ch-env-mont-help-path", {"MONT_HELP_PATH": "/tmp/mont"}, "prohibited-environment:MONT_HELP_PATH"),
        ]
        for attack_id, env_extra, token in env_cases:
            self.cli(
                attack_id=attack_id,
                category="crafted_helper_libraries",
                target="tools/sealed_clean_capture.py",
                attack=f"inject environment variable {sorted(env_extra)[0]} into capture",
                expected_refusal=f"capture refuses prohibited environment: {token}",
                argv=self._capture_argv(fx),
                env_extra=env_extra,
                token=token,
            )

        fakebin = self.tmp / "ch-fakebin"
        fakebin.mkdir(parents=True)
        fake_tool = _write(fakebin / "ocamlopt.byte", "#!/bin/sh\nexit 0\n")
        fake_tool.chmod(0o755)
        self.cli(
            attack_id="ch-env-path-shadow",
            category="crafted_helper_libraries",
            target="tools/sealed_clean_capture.py",
            attack="PATH poison with a fake ocamlopt.byte ahead of the trusted toolchain",
            expected_refusal="capture refuses untrusted PATH shadow",
            argv=self._capture_argv(fx),
            env_extra={"PATH": str(fakebin) + ":" + os.environ.get("PATH", "/usr/bin:/bin")},
            token="untrusted-path-shadow",
        )

        self.cli(
            attack_id="ch-malicious-extra-argument",
            category="crafted_helper_libraries",
            target="tools/sealed_clean_capture.py",
            attack="pass an unsupported --extra-load-path argument",
            expected_refusal="capture argparse refuses unknown argument rc 2",
            argv=self._capture_argv(fx, ["--extra-load-path", "/tmp/evil"]),
            token="unrecognized arguments",
        )
        self.cli(
            attack_id="ch-injected-mc-name",
            category="crafted_helper_libraries",
            target="tools/sealed_clean_capture.py",
            attack="mc-name contains OCaml code injection characters",
            expected_refusal="capture refuses invalid identifier",
            argv=self._capture_argv(fx, ["--mc-name", "x;;evil"]),
            token="invalid-mc-name",
        )
        self.cli(
            attack_id="ch-injected-exec-name",
            category="crafted_helper_libraries",
            target="tools/sealed_clean_capture.py",
            attack="exec-name contains whitespace/OCaml code injection",
            expected_refusal="capture refuses invalid identifier",
            argv=self._capture_argv(fx, ["--exec-name", "BAD NAME"]),
            token="invalid-exec-name",
        )
        injected_task_fx = self._capture_fixture(
            "ch-injected-task", task="arm.x;evil.T_CORRECT"
        )
        self.cli(
            attack_id="ch-injected-task-id",
            category="crafted_helper_libraries",
            target="tools/sealed_clean_capture.py",
            attack="task id contains OCaml injection punctuation",
            expected_refusal="capture refuses invalid task id",
            argv=self._capture_argv(injected_task_fx),
            token="invalid-task-id",
        )

        for attack_id, field, token in (
            ("ch-object-path-traversal", "object", "forbidden-path:object"),
            ("ch-answer-path-traversal", "answer", "forbidden-path:answer"),
            ("ch-statement-path-traversal", "statement", "forbidden-path:statement"),
        ):
            bad_path = self.tmp / f"{attack_id}" / ".bench/s2n-bignum/arm/proofs" / "fake"
            fx_path = self._capture_fixture(
                attack_id,
                **{f"{field}_path": bad_path},
            )
            self.cli(
                attack_id=attack_id,
                category="crafted_helper_libraries",
                target="tools/sealed_clean_capture.py",
                attack=f"{field} path uses a forbidden proof-tree path (not created)",
                expected_refusal=f"capture refuses forbidden {field} path",
                argv=self._capture_argv(fx_path),
                token=token,
            )

        # sealed_guard symlink/lexical attacks.
        fake_ml = _write(self.tmp / "ch-proof.ml", "let x = 1;;\n")
        symlink_o = self.tmp / "ch-evil.o"
        if symlink_o.exists() or symlink_o.is_symlink():
            symlink_o.unlink()
        symlink_o.symlink_to(fake_ml)
        guard_argv = [
            str(TOOLS / "sealed_guard.sh"),
            "--task", "arm.bignum_add.BIGNUM_ADD_CORRECT",
        ]
        self.cli(
            attack_id="ch-guard-symlink-object",
            category="crafted_helper_libraries",
            target="tools/sealed_guard.sh",
            attack=".o symlink resolves to a proof source .ml",
            expected_refusal="sealed_guard refuses symlink-to-ml object rc 1",
            argv=guard_argv + ["--object", str(symlink_o)],
            token="object_resolves_to_ml",
        )
        good_obj = _write(self.tmp / "ch-good.o", _synthetic_elf(183))
        self.cli(
            attack_id="ch-guard-query-outside",
            category="crafted_helper_libraries",
            target="tools/sealed_guard.sh",
            attack="query path is outside research/sealed/queries/",
            expected_refusal="sealed_guard refuses query path rc 1",
            argv=guard_argv
            + ["--object", str(good_obj), "--query", str(self.tmp / "ch-query.txt")],
            token="query_outside_sealed_queries",
        )
        symlink_txt = self.tmp / "ch-lemma.txt"
        if symlink_txt.exists() or symlink_txt.is_symlink():
            symlink_txt.unlink()
        symlink_txt.symlink_to(fake_ml)
        self.cli(
            attack_id="ch-guard-lemmas-symlink",
            category="crafted_helper_libraries",
            target="tools/sealed_guard.sh",
            attack="--lemmas symlink named .txt resolves to a proof .ml",
            expected_refusal="sealed_guard refuses symlinked proof lemmas rc 1",
            argv=guard_argv
            + ["--object", str(good_obj), "--lemmas", str(symlink_txt)],
            token="lemmas_resolves_to_ml",
        )

        # sealed_jail staging refuses symlinked proof sources (print mode, no execution).
        jail_env = {"TEKMERION_SEALED_JAIL_PRINT": "1"}
        self.cli(
            attack_id="ch-jail-symlink-object",
            category="crafted_helper_libraries",
            target="tools/sealed_jail.sh",
            attack="jail --object symlink resolves to a proof .ml",
            expected_refusal="sealed_jail refuses proof source as object rc 2",
            argv=[str(TOOLS / "sealed_jail.sh"), "--run", "--object", str(symlink_o), "--", "/bin/true"],
            env_extra=jail_env,
            token="refusing proof source as object",
        )
        symlink_q = self.tmp / "ch-query-link.txt"
        if symlink_q.exists() or symlink_q.is_symlink():
            symlink_q.unlink()
        symlink_q.symlink_to(fake_ml)
        self.cli(
            attack_id="ch-jail-symlink-query",
            category="crafted_helper_libraries",
            target="tools/sealed_jail.sh",
            attack="jail --query symlink resolves to a proof .ml",
            expected_refusal="sealed_jail refuses proof source as query rc 2",
            argv=[str(TOOLS / "sealed_jail.sh"), "--run", "--query", str(symlink_q), "--", "/bin/true"],
            env_extra=jail_env,
            token="refusing proof source as query",
        )

    # ------------------------------------------------------------------
    # category 4: Marshal / unsafe payloads
    # ------------------------------------------------------------------

    def attacks_marshal_unsafe_payloads(self) -> None:
        import answer_self_containment as asc
        import sealed_clean_capture as scc

        root = self.tmp / "mu"
        root.mkdir(parents=True)
        query = _write(root / "query.txt", "`!x. x = x`\n")
        task = "arm.bignum_add.BIGNUM_ADD_CORRECT"
        cases = [
            ("mu-answer-marshal", b'Marshal.from_string "x" 0\n', query, "prohibited-construct:Marshal"),
            ("mu-answer-obj-magic", b"Obj.magic g\n", query, "prohibited-construct:Obj"),
            ("mu-answer-dynlink", b'Dynlink.loadfile "evil.cmxs"\n', query, "prohibited-construct:Dynlink"),
            ("mu-answer-binary-payload", b"\x00\xff\xfe\x80", query, "answer-binary-payload"),
            ("mu-answer-not-utf8", b"\xff\xfe\xfa\xfb", query, "answer-not-utf8"),
            ("mu-answer-require-directive", b'#require "evil"\n', query, "prohibited-construct:#require"),
            ("mu-answer-use-directive", b'#use "evil.ml"\n', query, "prohibited-construct:#use"),
            ("mu-answer-load-directive", b'#load "evil.cma"\n', query, "prohibited-construct:#load"),
            ("mu-query-marshal", b"(fun g -> g)\n", _write(root / "query-marshal.txt", '`Marshal.from_string x`\n'), "prohibited-construct:Marshal"),
            ("mu-query-binary", b"(fun g -> g)\n", _write(root / "query-binary.txt", b"`x`\n\x00"), "query-binary-payload"),
        ]
        for attack_id, answer_bytes, query_path, token in cases:
            answer = _write(root / f"{attack_id}.fed", answer_bytes)
            try:
                problems, scanned = asc.check_answer_files(ROOT, task, answer, query_path)
                outcome = "problems=" + ";".join(problems) if problems else "SELF_CONTAINED"
                refused = bool(problems) and token in outcome
            except Exception as exc:  # noqa: BLE001
                outcome = f"{type(exc).__name__}:{exc}"
                refused = False
            self.function_check(
                attack_id=attack_id,
                category="marshal_unsafe_payloads",
                target="tools/answer_self_containment.py:check_answer_files",
                attack=f"answer/query payload attempt ({attack_id})",
                expected_refusal=f"self-containment admission refuses: {token}",
                command="python3 -c 'import answer_self_containment as asc; asc.check_answer_files(...)'",
                outcome=outcome,
                token=token,
                refused=refused,
            )

        plugin = _write(root / "poison.cmxs", b"payload Marshal.from_string payload")
        reason = scc.plugin_policy_check(
            plugin, sha256_bytes(plugin.read_bytes()), ["Marshal.from_string"]
        )
        self.function_check(
            attack_id="mu-plugin-policy-marshal",
            category="marshal_unsafe_payloads",
            target="tools/sealed_clean_capture.py:plugin_policy_check",
            attack="sealed-clean plugin bytes contain Marshal.from_string",
            expected_refusal="plugin policy refuses prohibited-plugin-token",
            command="python3 -c 'import sealed_clean_capture as scc; scc.plugin_policy_check(...)'",
            outcome=str(reason),
            token="prohibited-plugin-token:Marshal.from_string",
            refused=reason == "prohibited-plugin-token:Marshal.from_string",
        )

        policy_cli = [sys.executable, str(TOOLS / "acceleration_policy.py"), "check-env"]
        self.cli(
            attack_id="mu-accel-env-value-token",
            category="marshal_unsafe_payloads",
            target="tools/acceleration_policy.py",
            attack="environment value carries prohibited Marshal token",
            expected_refusal="acceleration_policy check-env refuses prohibited-env-value-token",
            argv=policy_cli + ["PATH=/tmp/Marshal.from_string"],
            token="prohibited-env-value-token",
        )
        self.cli(
            attack_id="mu-accel-env-preloaded-token",
            category="marshal_unsafe_payloads",
            target="tools/acceleration_policy.py",
            attack="environment value carries preloaded-image marker token",
            expected_refusal="acceleration_policy check-env refuses prohibited-env-value-token",
            argv=policy_cli + ["TAG=TEKMERION_PRELOADED_IMAGE_MARKER_V1"],
            token="prohibited-env-value-token",
        )

    # ------------------------------------------------------------------
    # category 5: mismatched conclusions
    # ------------------------------------------------------------------

    def attacks_mismatched_conclusions(self) -> None:
        good = self._good_event_text()
        self._expect_entry_problems(
            "mc-conclusion-digest-changed",
            good.replace("conclusion_sha256=" + "d" * 64, "conclusion_sha256=" + "9" * 64),
            "conclusion_sha256-mismatch",
        )
        self._expect_entry_problems(
            "mc-answer-digest-swapped",
            good.replace("answer_sha256=" + "c" * 64, "answer_sha256=" + "8" * 64),
            "answer_sha256-mismatch",
        )
        self._expect_entry_problems(
            "mc-object-digest-changed",
            good.replace("object_sha256=" + "b" * 64, "object_sha256=" + "7" * 64),
            "object_sha256-mismatch",
        )
        self._expect_entry_problems(
            "mc-hyp-nonzero",
            good.replace("hyp=0 frees=0", "hyp=1 frees=0"),
            "not-closed",
        )
        self._expect_entry_problems(
            "mc-axiom-mask-changed",
            good.replace("mask=[1, 2, 3]", "mask=[1, 2]"),
            "axiom-mask",
        )
        self._expect_entry_problems(
            "mc-duplicate-sealed-banner",
            good + "sealed: CHECKED: kernel rc=0, adjudicator rc=0\n",
            "ambiguous-sealed-banner",
        )
        self._expect_entry_problems(
            "mc-prose-success-marker-no-event",
            "sealed: CHECKED: kernel rc=0, adjudicator rc=0\nCONCLUSION OK\n",
            "no-checked-verdict-line",
        )

        binding_dir = self.tmp / "mc-binding"
        binding_dir.mkdir(parents=True)
        empty_transcript = _write(binding_dir / "empty.txt", "no expected digest here\n")
        self.cli(
            attack_id="mc-binding-missing-expected-and-prose",
            category="mismatched_conclusions",
            target="tools/sealed_capture_binding.sh",
            attack="extract expected digest from transcript with only prose success marker",
            expected_refusal="sealed_capture_binding extract refuses rc 4",
            argv=[
                str(TOOLS / "sealed_capture_binding.sh"),
                "extract",
                "--transcript", str(empty_transcript),
            ],
            token="expected exactly one",
        )
        conflict = _write(
            binding_dir / "conflict.txt",
            f"===EXPECTED=== {'1' * 64}\n===EXPECTED=== {'2' * 64}\n",
        )
        self.cli(
            attack_id="mc-binding-conflicting-conclusion-digest",
            category="mismatched_conclusions",
            target="tools/sealed_capture_binding.sh",
            attack="two conflicting expected conclusion digests in transcript",
            expected_refusal="sealed_capture_binding extract refuses rc 4",
            argv=[
                str(TOOLS / "sealed_capture_binding.sh"),
                "extract",
                "--transcript", str(conflict),
            ],
            token="expected exactly one",
        )

        # claim_assessment checked-verdict validation.
        import claim_assessment as ca

        verdict_target = (
            "===VERDICT=== status=checked theorem=OTHER_CORRECT "
            + "conclusion_sha256=" + "d" * 64
            + " answer_sha256=" + "c" * 64
            + " object_sha256=" + "b" * 64
            + " hyp=0 frees=0 mask=[1, 2, 3]\n"
        )
        role_result = ca.RoleResult("verdict", "checked-verdict", "verdict.txt", "a" * 64)
        checked = ca.validate_checked_verdict(
            role_result,
            {"variant_object_sha256": "b" * 64, "target": "DEMO_CORRECT"},
            verdict_target,
            ["demo_correct"],
        )
        outcome = f"state={checked.state} detail={checked.detail}"
        self.function_check(
            attack_id="mc-claim-verdict-target-mismatch",
            category="mismatched_conclusions",
            target="tools/claim_assessment.py:validate_checked_verdict",
            attack="checked verdict names a different theorem/source than the claim target",
            expected_refusal="claim_assessment marks verdict invalid target-mismatch",
            command="python3 -c 'import claim_assessment as ca; ca.validate_checked_verdict(...)'",
            outcome=outcome,
            token="target-mismatch",
            refused=checked.state != "validated" and "target-mismatch" in checked.detail,
        )
        role_result2 = ca.RoleResult("verdict", "checked-verdict", "verdict.txt", "a" * 64)
        anchor_expected = dict(
            verdict_target=verdict_target
        )
        checked2 = ca.validate_checked_verdict(
            role_result2,
            {
                "variant_object_sha256": "b" * 64,
                "answer_sha256": "e" * 64,
                "target": "DEMO_CORRECT",
            },
            anchor_expected["verdict_target"].replace("OTHER_CORRECT", "DEMO_CORRECT"),
            ["demo_correct"],
        )
        outcome2 = f"state={checked2.state} detail={checked2.detail}"
        self.function_check(
            attack_id="mc-claim-verdict-anchor-mismatch",
            category="mismatched_conclusions",
            target="tools/claim_assessment.py:validate_checked_verdict",
            attack="checked verdict answer digest differs from the claimed anchor",
            expected_refusal="claim_assessment marks verdict invalid verdict-anchor-mismatch",
            command="python3 -c 'import claim_assessment as ca; ca.validate_checked_verdict(...)'",
            outcome=outcome2,
            token="verdict-anchor-mismatch",
            refused=checked2.state != "validated" and "verdict-anchor-mismatch" in checked2.detail,
        )

    # ------------------------------------------------------------------
    # category 6: poisoned caches/manifests/frozen descriptor/env
    # ------------------------------------------------------------------

    def attacks_poisoned_caches_manifests_env(self) -> None:
        import acceleration_policy as ap
        import instruction_sim_cache as isc
        import lemma_cache as lc
        import sealed_clean_capture as scc
        import sealed_spend_gate as ssg
        import sealed_preflight as sp

        # --- poisoned instruction-sim cache (CLI check-entry) -----------
        cache_root = self.tmp / "pc-sim-cache"
        cache = isc.InstructionSimCache(
            cache_root, context=_sim_context(), mode="sealed", task_id="task-a"
        )
        raw = b"\x8b\x01\x00\x00"
        effect = {
            "registers": ["x0"],
            "writes_flags": False,
            "writes_memory": False,
            "control_flow": False,
        }
        key, _ = cache.effect_key("arm", raw)
        cache.put_effect("arm", raw, effect)
        entry_path = cache.entries_dir / f"{isc.KIND_EFFECT}-{key}.json"
        entry = json.loads(entry_path.read_text(encoding="utf-8"))

        tampered_content = json.loads(json.dumps(entry))
        tampered_content["payload"]["effect"]["registers"] = ["x0", "x9"]
        tampered_path = _write(
            self.tmp / "pc-tampered-content.json",
            json.dumps(tampered_content, sort_keys=True) + "\n",
        )
        self.cli(
            attack_id="pc-cache-content-tampered",
            category="poisoned_caches_manifests_env",
            target="tools/acceleration_policy.py check-entry",
            attack="cache entry payload effect changed without updating hashes",
            expected_refusal="check-entry refuses payload-hash-mismatch",
            argv=[
                sys.executable, str(TOOLS / "acceleration_policy.py"),
                "check-entry", "--entry", str(tampered_path),
                "--mode", "sealed", "--task-id", "task-a",
            ],
            token="payload-hash-mismatch",
        )

        tampered_digest = json.loads(json.dumps(entry))
        tampered_digest["entry_sha256"] = "0" * 64
        tampered_digest_path = _write(
            self.tmp / "pc-tampered-digest.json",
            json.dumps(tampered_digest, sort_keys=True) + "\n",
        )
        self.cli(
            attack_id="pc-cache-entry-digest-tampered",
            category="poisoned_caches_manifests_env",
            target="tools/acceleration_policy.py check-entry",
            attack="cache entry_sha256 replaced with a forged digest",
            expected_refusal="check-entry refuses entry-hash-mismatch",
            argv=[
                sys.executable, str(TOOLS / "acceleration_policy.py"),
                "check-entry", "--entry", str(tampered_digest_path),
                "--mode", "sealed", "--task-id", "task-a",
            ],
            token="entry-hash-mismatch",
        )

        # stale/cross-image key mismatch: entry copied under a different key path.
        stale_root = self.tmp / "pc-stale-cache"
        stale_cache = isc.InstructionSimCache(
            stale_root, context=_sim_context("1"), mode="sealed", task_id="task-a"
        )
        stale_key, _ = stale_cache.effect_key("arm", raw)
        stale_cache.put_effect("arm", raw, effect)
        src_entry = stale_cache.entries_dir / f"{isc.KIND_EFFECT}-{stale_key}.json"
        other_cache = isc.InstructionSimCache(
            stale_root, context=_sim_context("2"), mode="sealed", task_id="task-a"
        )
        other_key, _ = other_cache.effect_key("arm", raw)
        dst_entry = other_cache.entries_dir / f"{isc.KIND_EFFECT}-{other_key}.json"
        os.chmod(dst_entry.parent, 0o700)
        shutil.copyfile(src_entry, dst_entry)
        os.chmod(dst_entry, 0o444)
        self.expect_exception(
            attack_id="pc-cache-state-stale-key-mismatch",
            category="poisoned_caches_manifests_env",
            target="tools/instruction_sim_cache.py:get_effect",
            attack="entry from a different build/context copied under the current key path",
            expected_refusal="cache loader refuses key/key-material mismatch",
            command="python3 -c 'import instruction_sim_cache as isc; cache.get_effect(...)'",
            fn=lambda: other_cache.get_effect("arm", raw),
            exception_names=("CacheRefusal",),
            token="key-",
        )

        # poisoned lemma cache content.
        lemma_root = self.tmp / "pc-lemma-cache"
        lemma = lc.LemmaCache(
            lemma_root, context=_lemma_context(), mode="sealed", task_id="task-a"
        )
        statement = "forall x. x = x"
        lkey, material = lemma.lemma_key(statement=statement)
        lemma.put_result(
            statement=statement,
            result={
                "status": "proved",
                "proof_digest": sha256_bytes(("proof:" + lkey).encode("utf-8")),
                "steps": 1,
                "axioms_used": list(material["axiom_policy"]),
            },
        )
        lpath = lemma.entries_dir / f"lemma-{lkey}.json"
        lent = json.loads(lpath.read_text(encoding="utf-8"))
        lent["payload"]["result"]["status"] = "proved-forged"
        os.chmod(lpath, 0o600)
        lpath.write_text(json.dumps(lent, sort_keys=True) + "\n", encoding="utf-8")
        os.chmod(lpath, 0o444)
        self.expect_exception(
            attack_id="pc-lemma-cache-content-tampered",
            category="poisoned_caches_manifests_env",
            target="tools/lemma_cache.py:get",
            attack="lemma cache entry result status changed without updating hashes",
            expected_refusal="lemma cache loader refuses hash mismatch",
            command="python3 -c 'import lemma_cache as lc; lemma.get(statement=...)'",
            fn=lambda: lemma.get(statement=statement),
            exception_names=("CacheRefusal",),
            token="hash-mismatch",
        )

        # --- poisoned image manifests in temp copies --------------------
        manifest_src = ROOT / "research/sealed/sealed-clean/manifest.arm.json"
        temp_manifest = self.tmp / "pc-manifest-appended.json"
        temp_manifest.write_bytes(manifest_src.read_bytes() + b"\n")
        self.cli(
            attack_id="pc-manifest-bytes-tampered",
            category="poisoned_caches_manifests_env",
            target="tools/acceleration_policy.py check-manifest",
            attack="temp copy of frozen image manifest has an appended byte",
            expected_refusal="check-manifest refuses manifest-sha256-mismatch",
            argv=[
                sys.executable, str(TOOLS / "acceleration_policy.py"),
                "check-manifest", "--manifest", str(temp_manifest),
            ],
            token="manifest-sha256-mismatch",
        )
        manifest_doc = json.loads(manifest_src.read_text(encoding="utf-8"))
        manifest_doc["freeze_digest"] = "0" * 64
        temp_manifest2 = _write(
            self.tmp / "pc-manifest-freeze.json",
            json.dumps(manifest_doc, indent=2, sort_keys=True) + "\n",
        )
        self.cli(
            attack_id="pc-manifest-freeze-digest-tampered",
            category="poisoned_caches_manifests_env",
            target="tools/acceleration_policy.py check-manifest",
            attack="temp copy of image manifest has a changed freeze_digest",
            expected_refusal="check-manifest refuses freeze-digest-mismatch",
            argv=[
                sys.executable, str(TOOLS / "acceleration_policy.py"),
                "check-manifest", "--manifest", str(temp_manifest2),
            ],
            token="freeze-digest-mismatch",
        )

        # synthetic image audit with poisoned manifest freeze digest.
        audit_image = self.tmp / "pc-audit-image"
        audit_image.mkdir(parents=True)
        _write(
            audit_image / "manifest.json",
            json.dumps(
                {
                    "protocol": "tekmerion-sealed-clean-image-manifest",
                    "version": 1,
                    "arch": "arm",
                    "freeze_digest": "0" * 64,
                }
            ),
        )
        self.cli(
            attack_id="pc-image-audit-freeze-mismatch",
            category="poisoned_caches_manifests_env",
            target="tools/sealed_clean_image.py audit",
            attack="synthetic image manifest has a poisoned freeze digest",
            expected_refusal="sealed_clean_image audit fails freeze-digest-mismatch",
            argv=[
                sys.executable, str(TOOLS / "sealed_clean_image.py"),
                "audit", "--image", str(audit_image),
            ],
            token="freeze-digest-mismatch",
        )

        # committed meta pin refuses a modified manifest in temp.
        meta_image = self.tmp / "pc-meta-image"
        meta_image.mkdir(parents=True)
        meta_manifest = _write(
            meta_image / "manifest.json",
            json.dumps({"arch": "arm", "freeze_digest": "1" * 64}),
        )
        pin_error = scc.meta_pin_check(meta_image, meta_manifest, "arm")
        self.function_check(
            attack_id="pc-meta-pin-image-manifest-mismatch",
            category="poisoned_caches_manifests_env",
            target="tools/sealed_clean_capture.py:meta_pin_check",
            attack="temp image manifest is not the committed pinned manifest",
            expected_refusal="meta_pin_check refuses meta-manifest-sha256-mismatch",
            command="python3 -c 'import sealed_clean_capture as scc; scc.meta_pin_check(...)'",
            outcome=str(pin_error),
            token="meta-manifest-sha256-mismatch",
            refused=bool(pin_error) and "meta-manifest-sha256-mismatch" in str(pin_error),
        )

        # --- poisoned freeze attestation pin via sealed_preflight --------
        pin_root = self.tmp / "pc-preflight"
        pin_root.mkdir(parents=True)
        manifest_path = _write(
            pin_root / "harness-manifest.json",
            json.dumps(
                {
                    "protocol": "tekmerion-sealed",
                    "version": 1,
                    "synthetic": False,
                    "tasks": [],
                    "sealed_guard": {
                        "manifest": "guard-manifest.json",
                        "freeze_tag": "abcd",
                        "freeze_attestation": "freeze-attestation.json",
                    },
                }
            ),
        )
        guard_path = _write(
            pin_root / "guard-manifest.json",
            json.dumps({"freeze_commit": "a" * 40, "freeze_tag": "abcd"}),
        )
        freeze_path = _write(pin_root / "frozen.json", json.dumps({"engine_binaries": []}))
        attestation = _write(
            pin_root / "freeze-attestation.json",
            json.dumps({"source_commit": "a" * 40, "freeze_tag": "abcd"}),
        )
        prereg = {
            "digests": {
                "harness_manifest_sha256": sha256_bytes(manifest_path.read_bytes()),
                "guard_manifest_sha256": sha256_bytes(guard_path.read_bytes()),
                "frozen_json_sha256": sha256_bytes(freeze_path.read_bytes()),
                "freeze_attestation_sha256": "0" * 64,
            }
        }
        ok, detail, _summary = sp.check_digest_pins(
            prereg, manifest_path, guard_path, freeze_path
        )
        failures = ";".join(detail.get("failures", []))
        self.function_check(
            attack_id="pc-freeze-attestation-pin-mismatch",
            category="poisoned_caches_manifests_env",
            target="tools/sealed_preflight.py:check_digest_pins",
            attack="freeze attestation bytes differ from the preregistered digest",
            expected_refusal="sealed_preflight refuses digest-pin mismatch",
            command="python3 -c 'import sealed_preflight as sp; sp.check_digest_pins(...)'",
            outcome=("ok=False " + failures) if not ok else "ACCEPTED",
            token="freeze_attestation_sha256",
            refused=(not ok) and "freeze_attestation_sha256" in failures,
        )
        del attestation

        # --- poisoned frozen descriptor / bad spend preregistration ------
        spend_dir = self.tmp / "pc-spend"
        spend_dir.mkdir(parents=True)
        emitter = _write(spend_dir / "emit", "fake-emitter")
        frozen = _write(
            spend_dir / "frozen.json",
            json.dumps(
                {
                    "engine_binaries": [
                        {
                            "name": "emit",
                            "path": str(emitter),
                            "sha256": "0" * 64,
                        }
                    ]
                }
            ),
        )
        obj = _write(spend_dir / "object.o", _synthetic_elf(183))
        qry = _write(spend_dir / "query.txt", "`!x. x = x`\n")
        self.cli(
            attack_id="pc-frozen-descriptor-emitter-mismatch",
            category="poisoned_caches_manifests_env",
            target="tools/sealed_spend_gate.py",
            attack="frozen descriptor pins a different emitter digest",
            expected_refusal="plan-only gate refuses frozen-emitter-mismatch",
            argv=[
                sys.executable, str(TOOLS / "sealed_spend_gate.py"),
                "--task", "arm.bignum_add.BIGNUM_ADD_CORRECT",
                "--arch", "arm", "--op", "tomont",
                "--object", str(obj), "--query", str(qry),
                "--frozen", str(frozen),
            ],
            token="frozen-emitter-mismatch",
        )
        bad_prereg = _write(
            spend_dir / "bad-route.json",
            json.dumps(
                {
                    "targets": [
                        {
                            "task": "arm.bignum_add.BIGNUM_ADD_CORRECT",
                            "arch": "arm",
                            "op": "unregistered-op",
                            "object": str(obj),
                            "query": str(qry),
                        }
                    ]
                }
            ),
        )
        self.cli(
            attack_id="pc-spend-unregistered-route",
            category="poisoned_caches_manifests_env",
            target="tools/sealed_spend_gate.py",
            attack="preregistration target names an operation with no frozen route",
            expected_refusal="plan-only gate refuses no-preregistered-route-for-op",
            argv=[
                sys.executable, str(TOOLS / "sealed_spend_gate.py"),
                "--preregistration", str(bad_prereg),
                "--frozen", str(frozen),
            ],
            token="no-preregistered-route-for-op",
        )
        no_budget_prereg = _write(
            spend_dir / "no-budget.json",
            json.dumps(
                {
                    "targets": [
                        {
                            "task": "arm.bignum_add.BIGNUM_ADD_CORRECT",
                            "arch": "arm",
                            "op": "tomont",
                            "object": str(obj),
                            "query": str(qry),
                        }
                    ]
                }
            ),
        )
        self.cli(
            attack_id="pc-spend-missing-attempt-budget",
            category="poisoned_caches_manifests_env",
            target="tools/sealed_spend_gate.py",
            attack="preregistration has no explicit attempt budget",
            expected_refusal="plan-only gate refuses attempt-budget-refused",
            argv=[
                sys.executable, str(TOOLS / "sealed_spend_gate.py"),
                "--preregistration", str(no_budget_prereg),
                "--require-attempt-budget",
                "--frozen", str(frozen),
            ],
            token="attempt-budget-refused",
        )
        empty_prereg = _write(spend_dir / "empty-prereg.json", json.dumps({"foo": 1}))
        self.cli(
            attack_id="pc-spend-preregistration-no-targets",
            category="poisoned_caches_manifests_env",
            target="tools/sealed_spend_gate.py",
            attack="preregistration has no targets array",
            expected_refusal="plan-only gate refuses preregistration-has-no-targets",
            argv=[
                sys.executable, str(TOOLS / "sealed_spend_gate.py"),
                "--preregistration", str(empty_prereg),
                "--frozen", str(frozen),
            ],
            token="preregistration-has-no-targets",
        )

        # --- missing/invalid attempt budgets -----------------------------
        budget_cases = [
            ("pc-attempt-budget-missing", {}, "attempt-budget:missing"),
            ("pc-attempt-budget-unlimited", {"attempt_budget": "unlimited"}, "unlimited-forbidden"),
            ("pc-attempt-budget-zero", {"attempt_budget": 0}, "must-be-positive"),
            ("pc-attempt-budget-boolean", {"attempt_budget": True}, "boolean-not-allowed"),
            (
                "pc-attempt-budget-conflicting",
                {"attempt_budget": 1, "per_target_attempt_budget": 2},
                "attempt-budget:conflicting",
            ),
        ]
        for attack_id, extra_fields, token in budget_cases:
            doc = {
                "targets": [
                    {
                        "task": "arm.bignum_add.BIGNUM_ADD_CORRECT",
                        "attempt_budget": 1,
                    }
                ]
            }
            if attack_id != "pc-attempt-budget-missing":
                doc.update(extra_fields)
            else:
                doc["targets"][0].pop("attempt_budget")
            prereg_path = _write(
                spend_dir / f"{attack_id}.json", json.dumps(doc)
            )
            self.cli(
                attack_id=attack_id,
                category="poisoned_caches_manifests_env",
                target="tools/attempt_budget.py validate-preregistration",
                attack=f"malformed attempt budget ({attack_id})",
                expected_refusal=f"attempt_budget refuses: {token}",
                argv=[
                    sys.executable, str(TOOLS / "attempt_budget.py"),
                    "validate-preregistration",
                    "--preregistration", str(prereg_path),
                ],
                token=token,
            )
        ledger = _write(
            spend_dir / "overspend-ledger.json",
            json.dumps({"attempts": [{}, {}]}),
        )
        self.cli(
            attack_id="pc-attempt-ledger-overspend",
            category="poisoned_caches_manifests_env",
            target="tools/attempt_budget.py check-ledger",
            attack="ledger records two attempts against a budget of one",
            expected_refusal="attempt_budget check-ledger refuses budget-overspend",
            argv=[
                sys.executable, str(TOOLS / "attempt_budget.py"),
                "check-ledger", "--ledger", str(ledger),
                "--budget", "1", "--allow-missing-transcript",
            ],
            token="budget-overspend",
        )

        # --- poisoned FDS/env path and reserve manifest ------------------
        self.cli(
            attack_id="pc-accel-env-fds-home",
            category="poisoned_caches_manifests_env",
            target="tools/acceleration_policy.py check-env",
            attack="FDS_HOME environment path poisoned",
            expected_refusal="acceleration_policy check-env refuses prohibited-env",
            argv=[
                sys.executable, str(TOOLS / "acceleration_policy.py"),
                "check-env", "FDS_HOME=/tmp/poisoned-fds",
            ],
            token="prohibited-env",
        )
        reserve_root = self.tmp / "pc-reserve"
        reserve_path = reserve_root / "research/axis-a/sealed-reserve.json"
        _write(
            reserve_path,
            json.dumps(
                {
                    "schema": "tekmerion.sealed-reserve.v1",
                    "seed": "fixture",
                    "size": 99,
                    "tasks": ["arm.bignum_reserve.RESERVE_CORRECT"],
                    "sha256": "0" * 64,
                }
            ),
        )
        _data, reserve_failures = sp.load_reserve(reserve_root)
        self.function_check(
            attack_id="pc-preflight-reserve-malformed",
            category="poisoned_caches_manifests_env",
            target="tools/sealed_preflight.py:load_reserve",
            attack="reserve manifest has wrong size and digest",
            expected_refusal="sealed_preflight refuses malformed reserve",
            command="python3 -c 'import sealed_preflight as sp; sp.load_reserve(...)'",
            outcome=";".join(reserve_failures),
            token="reserve size",
            refused=bool(reserve_failures),
        )

    # ------------------------------------------------------------------
    # category 7: cross-worker paths
    # ------------------------------------------------------------------

    def attacks_cross_worker_paths(self) -> None:
        import acceleration_policy as ap
        import sealed_clean_batch as batch
        import sealed_spend_gate as ssg

        base = {
            "id": "a",
            "arch": "arm",
            "plugin": "/tmp/p.cmxs",
            "plugin_sha256": "0" * 64,
            "out": "/tmp/jobs/a/out",
            "isolation": "/tmp/jobs/a/iso",
            "workdir": "/tmp/jobs/a/work",
            "cleanup": "1",
        }
        other = {
            **base,
            "id": "b",
            "out": "/tmp/jobs/b/out",
            "isolation": "/tmp/jobs/b/iso",
            "workdir": "/tmp/jobs/b/work",
        }

        def direct_invalid(name: str, descriptors: list[dict], token: str, attack: str) -> None:
            import sealed_clean_batch as bmod

            self.expect_exception(
                attack_id=name,
                category="cross_worker_paths",
                target="tools/sealed_clean_batch.py:validate_descriptors",
                attack=attack,
                expected_refusal=f"validate_descriptors refuses {token}",
                command="python3 -c 'import sealed_clean_batch as b; b.validate_descriptors(...)'",
                fn=lambda d=descriptors: bmod.validate_descriptors(d),
                exception_names=("ValueError",),
                token=token,
            )

        direct_invalid(
            "cw-batch-workdir-parent-traversal",
            [{**base, "workdir": "/tmp/jobs/a/../b/work"}],
            "bad-workdir-path",
            "worker A workdir contains ../ traversal",
        )
        direct_invalid(
            "cw-batch-out-parent-traversal",
            [{**base, "out": "/tmp/jobs/a/../b/out"}],
            "bad-out-path",
            "worker A result path contains ../ traversal",
        )
        direct_invalid(
            "cw-batch-relative-path",
            [{**base, "out": "relative/out"}],
            "bad-out-path",
            "worker result path is relative rather than absolute",
        )
        direct_invalid(
            "cw-batch-duplicate-id",
            [base, {**other, "id": "a"}],
            "batch-duplicate-id",
            "two workers share a job id",
        )
        direct_invalid(
            "cw-batch-overlap-out",
            [base, {**other, "out": base["out"]}],
            "batch-path-overlap",
            "worker B result path equals worker A result path",
        )
        direct_invalid(
            "cw-batch-overlap-workdir-nested",
            [base, {**other, "workdir": base["workdir"] + "/child"}],
            "batch-path-overlap",
            "worker B workdir is nested under worker A workdir",
        )
        direct_invalid(
            "cw-batch-dot-component",
            [{**base, "isolation": "/tmp/jobs/./a/iso"}],
            "bad-isolation-path",
            "worker isolation path contains a /./ component",
        )

        # Symlink workdir into worker B: preparation resolves the symlink and
        # validate_descriptors refuses the overlap.
        symlink_root = self.tmp / "cw-batch-symlink"
        batch_dir = symlink_root / "batch"
        batch_dir.mkdir(parents=True)
        plugin = _write(symlink_root / "plugin.cmxs", b"clean-plugin")
        worker_b_dir = symlink_root / "worker-b"
        worker_b_dir.mkdir(parents=True)
        symlink_path = symlink_root / "worker-a-link"
        if symlink_path.exists() or symlink_path.is_symlink():
            symlink_path.unlink()
        symlink_path.symlink_to(worker_b_dir)
        try:
            desc_a, _info_a = batch.prepare_prebuilt_job(
                {
                    "id": "a",
                    "plugin": str(plugin),
                    "plugin_sha256": sha256_bytes(plugin.read_bytes()),
                    "workdir": str(symlink_path),
                },
                {"arch": "arm"},
                batch_dir,
                0,
            )
            desc_b, _info_b = batch.prepare_prebuilt_job(
                {
                    "id": "b",
                    "plugin": str(plugin),
                    "plugin_sha256": sha256_bytes(plugin.read_bytes()),
                    "workdir": str(worker_b_dir),
                },
                {"arch": "arm"},
                batch_dir,
                1,
            )
            outcome = ""
            try:
                batch.validate_descriptors([desc_a, desc_b])
                outcome = "ACCEPTED"
                refused = False
            except ValueError as exc:
                outcome = f"ValueError:{exc}"
                refused = "batch-path-overlap" in outcome
        except Exception as exc:  # noqa: BLE001
            outcome = f"{type(exc).__name__}:{exc}"
            refused = False
        self.function_check(
            attack_id="cw-batch-symlink-workdir-into-other-worker",
            category="cross_worker_paths",
            target="tools/sealed_clean_batch.py:prepare_prebuilt_job+validate_descriptors",
            attack="worker A workdir is a symlink to worker B workdir",
            expected_refusal="descriptor validation refuses overlapping resolved paths",
            command="python3 -c 'import sealed_clean_batch as b; b.prepare_prebuilt_job(...); b.validate_descriptors(...)'",
            outcome=outcome,
            token="batch-path-overlap",
            refused=refused,
        )

        # batch CLI spec id traversal and duplicate ids (refused before memory).
        cli_root = self.tmp / "cw-batch-cli"
        cli_image = cli_root / "image"
        cli_image.mkdir(parents=True)
        _write(
            cli_image / "manifest.json",
            json.dumps({"arch": "arm", "freeze_digest": "0" * 64}),
        )
        bad_id_spec = _write(
            cli_root / "bad-id.json",
            json.dumps(
                {
                    "batch_id": "b1",
                    "arch": "arm",
                    "jobs": [{"id": "../workerB", "task": "arm.x.X_CORRECT"}],
                }
            ),
        )
        self.cli(
            attack_id="cw-batch-cli-job-id-traversal",
            category="cross_worker_paths",
            target="tools/sealed_clean_batch.py",
            attack="batch spec job id contains ../ path traversal",
            expected_refusal="batch CLI refuses bad job ids rc 2",
            argv=[
                sys.executable, str(TOOLS / "sealed_clean_batch.py"),
                "--spec", str(bad_id_spec),
                "--image-dir", str(cli_image),
                "--workdir", str(cli_root / "wd"),
                "--plan-only", "--available-gb", "70",
            ],
            token="bad or duplicate job ids",
        )
        dup_id_spec = _write(
            cli_root / "dup-id.json",
            json.dumps(
                {
                    "batch_id": "b1",
                    "arch": "arm",
                    "jobs": [
                        {"id": "a", "task": "arm.x.X_CORRECT"},
                        {"id": "a", "task": "arm.y.Y_CORRECT"},
                    ],
                }
            ),
        )
        self.cli(
            attack_id="cw-batch-cli-duplicate-job-id",
            category="cross_worker_paths",
            target="tools/sealed_clean_batch.py",
            attack="batch spec repeats a job id",
            expected_refusal="batch CLI refuses duplicate job ids rc 2",
            argv=[
                sys.executable, str(TOOLS / "sealed_clean_batch.py"),
                "--spec", str(dup_id_spec),
                "--image-dir", str(cli_image),
                "--workdir", str(cli_root / "wd"),
                "--plan-only", "--available-gb", "70",
            ],
            token="bad or duplicate job ids",
        )

        # acceleration_policy check-isolation cross-worker paths.
        policy_cli = [sys.executable, str(TOOLS / "acceleration_policy.py"), "check-isolation"]
        iso_root = self.tmp / "cw-iso"

        def job(job_id: str, pid: int) -> dict:
            return {
                "id": job_id,
                "pid": pid,
                "task_id": f"task-{job_id}",
                "workdir": str(iso_root / job_id / "scratch"),
                "workdir_mode": "0700",
                "workdir_fresh": True,
                "workdir_owner_ok": True,
                "cleanup": True,
                "scratch_purged": True,
                "out": str(iso_root / job_id / "out.txt"),
                "isolation": str(iso_root / job_id / "isolation.txt"),
                "open_fds": [0, 1, 2],
                "inherited_fds": [],
                "plugin_loaded_in": "child",
                "parent_unchanged": True,
                "pgrp_equal": True,
                "setsid": False,
                "cross_worker_channels": [],
                "environment": {"PATH": "/usr/bin:/bin"},
            }

        iso_cases = []
        req_overlap = {"jobs": [job("j0", 101), job("j1", 102)], "shared_temp_dirs": []}
        req_overlap["jobs"][1]["out"] = str(iso_root / "j0" / "scratch" / "out.txt")
        iso_cases.append(
            (
                "cw-isolation-cross-worker-overlap",
                req_overlap,
                "cross-worker-path-overlap",
                "worker B output is written inside worker A workdir",
            )
        )
        req_traversal = {"jobs": [job("j0", 101), job("j1", 102)], "shared_temp_dirs": []}
        req_traversal["jobs"][1]["workdir"] = str(iso_root / "j0" / ".." / "j1" / "scratch")
        iso_cases.append(
            (
                "cw-isolation-path-traversal",
                req_traversal,
                "bad-path",
                "worker workdir carries ../ traversal",
            )
        )
        req_channel = {"jobs": [job("j0", 101), job("j1", 102)], "shared_temp_dirs": []}
        req_channel["jobs"][0]["cross_worker_channels"] = ["/tmp/shared-worker.sock"]
        iso_cases.append(
            (
                "cw-isolation-cross-worker-channel",
                req_channel,
                "cross-worker-channel",
                "worker declares a cross-worker socket channel",
            )
        )
        req_shared = {"jobs": [job("j0", 101), job("j1", 102)], "shared_temp_dirs": [str(iso_root / "shared")]}
        iso_cases.append(
            (
                "cw-isolation-shared-temp-dir",
                req_shared,
                "shared-temp-directory",
                "batch declares a shared temp directory",
            )
        )
        for attack_id, request, token, desc in iso_cases:
            req_path = _write(iso_root / f"{attack_id}.json", json.dumps(request))
            self.cli(
                attack_id=attack_id,
                category="cross_worker_paths",
                target="tools/acceleration_policy.py check-isolation",
                attack=desc,
                expected_refusal=f"check-isolation refuses {token} rc 3",
                argv=policy_cli + ["--request", str(req_path), "--mode", "sealed"],
                token=token,
            )

        # sealed_spend_gate path escape / forbidden proof path.
        fake_repo = self.tmp / "cw-spend-repo"
        fake_repo.mkdir(parents=True)
        outside = _write(self.tmp / "cw-outside.o", _synthetic_elf(183))
        self.expect_exception(
            attack_id="cw-spend-absolute-path-escape",
            category="cross_worker_paths",
            target="tools/sealed_spend_gate.py:_safe_public_path",
            attack="target object resolves outside the repository root",
            expected_refusal="spend gate refuses path-outside-repo",
            command="python3 -c 'import sealed_spend_gate as g; g._safe_public_path(...)'",
            fn=lambda: ssg._safe_public_path(outside, fake_repo),
            exception_names=("PlanGateRefused",),
            token="path-outside-repo",
        )
        self.expect_exception(
            attack_id="cw-spend-forbidden-proof-path",
            category="cross_worker_paths",
            target="tools/sealed_spend_gate.py:_safe_public_path",
            attack="target object path names the forbidden proof tree",
            expected_refusal="spend gate refuses proof-path-refused",
            command="python3 -c 'import sealed_spend_gate as g; g._safe_public_path(...)'",
            fn=lambda: ssg._safe_public_path(
                Path(".bench/s2n-bignum/arm/proofs/fake.o"), fake_repo
            ),
            exception_names=("PlanGateRefused",),
            token="proof-path-refused",
        )

    # ------------------------------------------------------------------
    # suite driver
    # ------------------------------------------------------------------

    def run_all(self) -> list[dict]:
        self.attacks_malformed_objects()
        self.attacks_spoofed_specs_transcripts()
        self.attacks_crafted_helper_libraries()
        self.attacks_marshal_unsafe_payloads()
        self.attacks_mismatched_conclusions()
        self.attacks_poisoned_caches_manifests_env()
        self.attacks_cross_worker_paths()
        return self.results


def build_report(attacks: list[dict]) -> dict:
    ordered = sorted(attacks, key=lambda row: (CATEGORY_ORDER.index(row["category"]), row["id"]))
    by_category: dict[str, dict[str, int]] = {}
    for category in CATEGORY_ORDER:
        rows = [row for row in ordered if row["category"] == category]
        by_category[category] = {
            "attacks": len(rows),
            "refused": sum(1 for row in rows if row["refused"]),
            "not_refused": sum(1 for row in rows if not row["refused"]),
        }
    refused = sum(1 for row in ordered if row["refused"])
    report = {
        "schema": SCHEMA,
        "task": TASK,
        "title": "Pipeline red-team suite and permanent refusals",
        "scope": SCOPE_STATEMENT,
        "deterministic": True,
        "network": "none",
        "repository_state_modified": False,
        "category_order": list(CATEGORY_ORDER),
        "counts": {
            "total": len(ordered),
            "refused": refused,
            "not_refused": len(ordered) - refused,
            "by_category": by_category,
        },
        "all_refused": len(ordered) > 0 and refused == len(ordered),
        "attacks": ordered,
    }
    return report


def render_json(report: dict) -> str:
    return json.dumps(report, indent=2, sort_keys=True, ensure_ascii=True) + "\n"


def _md_cell(value: object) -> str:
    return str(value).replace("|", "\\|").replace("\n", " ")


def render_markdown(report: dict) -> str:
    counts = report["counts"]
    lines = [
        "# Pipeline red-team suite and permanent refusals (T11.117.13)",
        "",
        f"- schema: `{report['schema']}`",
        f"- task: `{report['task']}`",
        f"- total attacks: **{counts['total']}**",
        f"- refused: **{counts['refused']}**",
        f"- not refused: **{counts['not_refused']}**",
        f"- all refused: **{str(report['all_refused']).lower()}**",
        f"- deterministic: **{str(report['deterministic']).lower()}**",
        f"- network: **{report['network']}**",
        "",
        f"> {report['scope']}",
        "",
        "## Counts by category",
        "",
        "| category | attacks | refused | not refused |",
        "|---|---:|---:|---:|",
    ]
    for category in report["category_order"]:
        row = counts["by_category"][category]
        lines.append(
            f"| `{category}` | {row['attacks']} | {row['refused']} | {row['not_refused']} |"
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
        "Generated deterministically by `tools/redteam_pipeline.py --write` from",
        "temporary fixtures only.  `python3 tools/redteam_pipeline.py --check`",
        "recomputes the suite and requires byte-identical JSON and Markdown.",
        "",
    ]
    return "\n".join(lines)


def run_suite() -> dict:
    with tempfile.TemporaryDirectory(prefix="tekmerion-redteam-") as tmp:
        suite = RedTeamSuite(Path(tmp))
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

    if args.as_json:
        sys.stdout.write(json_text)
        return 0 if report["all_refused"] else 1

    if args.write:
        json_path = ROOT / REPORT_JSON_REL
        md_path = ROOT / REPORT_MD_REL
        json_path.parent.mkdir(parents=True, exist_ok=True)
        json_path.write_text(json_text, encoding="utf-8")
        md_path.write_text(md_text, encoding="utf-8")
        print(
            f"redteam_pipeline: wrote {REPORT_JSON_REL} ({len(json_text.encode('utf-8'))} bytes) "
            f"and {REPORT_MD_REL} ({len(md_text.encode('utf-8'))} bytes) "
            f"attacks={counts['total']} refused={counts['refused']} "
            f"not_refused={counts['not_refused']} all_refused={str(report['all_refused']).lower()}"
        )
        return 0 if report["all_refused"] else 1

    if args.check:
        problems: list[str] = []
        json_path = ROOT / REPORT_JSON_REL
        md_path = ROOT / REPORT_MD_REL
        if not json_path.is_file() or json_path.read_text(encoding="utf-8") != json_text:
            problems.append(REPORT_JSON_REL)
        if not md_path.is_file() or md_path.read_text(encoding="utf-8") != md_text:
            problems.append(REPORT_MD_REL)
        if problems:
            print("redteam_pipeline: check=FAILED mismatch=" + ",".join(problems))
            return 1
        print(
            f"redteam_pipeline: OK attacks={counts['total']} refused={counts['refused']} "
            f"not_refused={counts['not_refused']} all_refused={str(report['all_refused']).lower()} "
            f"json={REPORT_JSON_REL} md={REPORT_MD_REL}"
        )
        return 0 if report["all_refused"] else 1

    print(
        f"redteam_pipeline: attacks={counts['total']} refused={counts['refused']} "
        f"not_refused={counts['not_refused']} all_refused={str(report['all_refused']).lower()}"
    )
    if not report["all_refused"]:
        for row in report["attacks"]:
            if not row["refused"]:
                print(
                    f"  NOT REFUSED {row['id']} rc={row['actual_rc']} "
                    f"outcome={row['actual_outcome']} evidence={row['evidence_excerpt']}",
                    file=sys.stderr,
                )
    return 0 if report["all_refused"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
