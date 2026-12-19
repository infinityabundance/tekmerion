#!/usr/bin/env python3
"""Build a small synthetic bound-observation/v1 fixture in a temp directory.

This test helper exercises the real admission/recompute code in
``tools/evidence_dimensions.py`` without reading the human proof tree.  Every
artifact it references (including the semantics model at
``<root>/<arch>/proofs/base.ml``) is a small file created under ``<root>``; the
target manifest is a copy of the committed ``research/sealed/targets.json``
(metadata, not proof content).

Used by ``tests/test_dependency_closure.py`` and ``tests/evidence_lifecycle.rs``.
"""

from __future__ import annotations

import argparse
import csv
import gzip
import hashlib
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "tools"))

import evidence_dimensions as ed  # noqa: E402
import current_evidence as ce  # noqa: E402

EXPECTED_STATEMENTS = os.path.join(ROOT, "research", "axis-a", "expected-statements.csv")
TARGETS = os.path.join(ROOT, "research", "sealed", "targets.json")


def _expected_statement_sha(task: str) -> str:
    with open(EXPECTED_STATEMENTS, "r", encoding="utf-8", newline="") as handle:
        for row in csv.DictReader(handle):
            if (row.get("task") or "").strip() == task:
                digest = (row.get("expected_statement_sha256") or "").strip().lower()
                if len(digest) == 64:
                    return digest
                break
    raise SystemExit(f"fixture: no expected-statement digest for task {task}")


def _write(root: str, rel: str, data: bytes):
    path = os.path.join(root, rel)
    parent = os.path.dirname(path)
    if parent:
        os.makedirs(parent, exist_ok=True)
    with open(path, "wb") as handle:
        handle.write(data)
    return path, hashlib.sha256(data).hexdigest(), len(data)


def build(root: str, task: str, observations_root: str | None = None) -> str:
    os.makedirs(root, exist_ok=True)
    arch = task.split(".", 1)[0]
    if arch not in ("arm", "x86"):
        raise SystemExit(f"fixture: unsupported arch in task {task}")
    theorem = task.rsplit(".", 1)[-1]
    statement_term = _expected_statement_sha(task)

    sem_path, sem_sha, sem_bytes = _write(
        root, f"{arch}/proofs/base.ml", b"semantics-fixture"
    )
    obj_path, obj_sha, obj_bytes = _write(root, "object.o", b"compiled-object-fixture")
    # Self-contained answer/query bytes so the T11.118.2 admission condition
    # admits the fixture (the scanner sees no unbound identifier).
    answer_bytes = b"(fun g -> g)\n"
    query_bytes = b"`!x. x = x`\n"
    stmt_path, stmt_file_sha, stmt_bytes = _write(
        root, "statement.txt", query_bytes
    )
    cert_path, cert_sha, cert_bytes = _write(root, "answer.fed", answer_bytes)
    emit_path, emit_sha, emit_bytes = _write(
        root, "emitted.answer", answer_bytes
    )
    adj_path, adj_sha, adj_bytes = _write(root, "adjudicate", b"adjudicator-fixture")
    runner_path, runner_sha, runner_bytes = _write(
        root, "sealed.exe", b"runner-fixture"
    )
    hol_path, hol_sha, hol_bytes = _write(root, "hol.sh", b"hol-fixture")
    lib_path, lib_sha, lib_bytes = _write(root, "hol_lib.cmxa", b"lib-fixture")
    kscript_path, kscript_sha, kscript_bytes = _write(
        root, "sealed.ml", b"script-fixture"
    )
    cargo_path, cargo_sha, cargo_bytes = _write(root, "Cargo.lock", b"lock-fixture")

    with open(TARGETS, "rb") as handle:
        targets_bytes = handle.read()
    targets_path, targets_sha, targets_bytes_len = _write(
        root, "targets.json", targets_bytes
    )
    del targets_bytes_len

    closure = [{"name": "tekmerion", "version": "0.4.1"}]

    engine_doc = {
        "engine_binaries": [
            {
                "name": "adjudicate",
                "path": adj_path,
                "bytes": adj_bytes,
                "sha256": adj_sha,
                "present": True,
                "role": "verdict-adjudicator",
            },
            {
                "name": "sealed",
                "path": runner_path,
                "bytes": runner_bytes,
                "sha256": runner_sha,
                "present": True,
            },
        ],
        "cargo_lock": {
            "path": cargo_path,
            "bytes": cargo_bytes,
            "sha256": cargo_sha,
            "present": True,
        },
        "dependency_closure": closure,
    }
    engine_sha = ce.engine_identity_from_doc(engine_doc)

    kernel_doc = {
        "hol": {
            "entry_point": {
                "path": hol_path,
                "bytes": hol_bytes,
                "sha256": hol_sha,
                "present": True,
            },
            "library": [
                {
                    "path": lib_path,
                    "bytes": lib_bytes,
                    "sha256": lib_sha,
                    "present": True,
                }
            ],
        },
        "kernel_library": [
            {
                "path": kscript_path,
                "bytes": kscript_bytes,
                "sha256": kscript_sha,
                "present": True,
            }
        ],
    }
    kernel_sha = ce.kernel_identity_from_doc(kernel_doc)

    verdict_text = (
        f"===VERDICT=== status=checked theorem={theorem} "
        f"conclusion_sha256={statement_term} hyp=0 frees=0 "
        f"axiom_mask=1,2,3 object_sha256={obj_sha}\n"
        "===RESIDUAL===\n===CLOSED===\n===END===\n"
    )
    raw_transcript = verdict_text.encode("utf-8")
    transcript_path = os.path.join(root, "verdict.transcript.gz")
    with open(transcript_path, "wb") as handle:
        handle.write(gzip.compress(raw_transcript, 9))

    capture_text = (
        "===SEALED MANIFEST===\n"
        f"task={task}\n"
        f"kernel={root}/hol\n"
        f"adjudicator={adj_path} sha256={adj_sha}\n"
        f"answer={cert_path} sha256={cert_sha}\n"
        f"answer_fed={root}/fed/answer.fed sha256={cert_sha}\n"
        f"statement={stmt_path} sha256={stmt_file_sha}\n"
        f"object={obj_path} sha256={obj_sha}\n"
        f"expected_statement_sha256={statement_term}\n"
        f"expected_object_sha256={obj_sha}\n"
        "===END MANIFEST===\n"
        "===EXEC CTOR=== ctor=ARM_MK_EXEC_RULE retried=0\n"
        f"CheckedVerdict theorem={theorem} "
        f"conclusion_sha256={statement_term} answer_sha256={cert_sha} "
        f"object_sha256={obj_sha} hyp=0 frees=0 mask=[1, 2, 3] "
        f"source={task}\n"
        "sealed: CHECKED: kernel rc=0, adjudicator rc=0\n"
    )
    capture_path = os.path.join(root, "capture.log.gz")
    with open(capture_path, "wb") as handle:
        handle.write(gzip.compress(capture_text.encode("utf-8"), 9))

    verdict = {
        "status": "checked",
        "theorem": theorem,
        "conclusion_sha256": statement_term,
        "object_sha256": obj_sha,
        "axiom_mask_ids": list(ed.FOUNDATIONAL_MASK),
        "nhyps": 0,
        "nfrees": 0,
        "adjudicator_exit": 0,
        "kernel_exit": 0,
    }
    verdict["sha256"] = ce.verdict_identity(verdict)
    observation = {
        "task": task,
        "status": "checked",
        "answer_sha256": cert_sha,
        "axiom_mask_ids": list(ed.FOUNDATIONAL_MASK),
        "nhyps": 0,
        "nfrees": 0,
        "arch": arch,
        "identity": ed.SEALED_OBSERVATION_IDENTITY,
    }
    observation["sha256"] = ce.observation_identity(observation)

    record = {
        "schema": ed.BOUND_OBSERVATION_SCHEMA,
        "task": task,
        "arch": arch,
        "exposure": "clean-object",
        "exposure_record": "research/axis-a/construction-exposure.json",
        "artifact": {
            "path": obj_path,
            "bytes": obj_bytes,
            "sha256": obj_sha,
            "present": True,
            "role": "compiled-object",
        },
        "statement": {
            "path": stmt_path,
            "bytes": stmt_bytes,
            "sha256": stmt_file_sha,
            "file_sha256": stmt_file_sha,
            "present": True,
            "expected_statement_sha256": statement_term,
            "source": "spec",
        },
        "certificate": {
            "path": cert_path,
            "bytes": cert_bytes,
            "sha256": cert_sha,
            "present": True,
            "emitted": {
                "path": emit_path,
                "bytes": emit_bytes,
                "sha256": emit_sha,
                "present": True,
            },
            "emission_path": "standard",
            "audit_answer_sha256": cert_sha,
            "origin": "audited",
        },
        "semantics": {
            "path": sem_path,
            "bytes": sem_bytes,
            "sha256": sem_sha,
            "present": True,
        },
        "dependencies": {
            "axiom_mask_ids": list(ed.FOUNDATIONAL_MASK),
            "nhyps": 0,
            "nfrees": 0,
            "sha256": ed._dependency_closure_digest(ed.FOUNDATIONAL_MASK, 0, 0),
        },
        "target_manifest": {
            "path": targets_path,
            "bytes": len(targets_bytes),
            "sha256": targets_sha,
            "present": True,
        },
        "engine": {
            "identity_sha256": engine_sha,
            "doc": engine_doc,
            "capture_driver": {
                "name": "sealed_capture",
                "role": "capture-driver",
                "in_identity": False,
                "path": "tools/sealed_capture.sh",
                "bytes": 1,
                "sha256": "b" * 64,
                "present": True,
                "sha256_at_capture": "b" * 64,
            },
        },
        "kernel": {
            "identity_sha256": kernel_sha,
            "doc": kernel_doc,
            "exec_ctor": "ARM_MK_EXEC_RULE",
            "exec_ctor_retried": False,
            "exec_ctor_attempts": 1,
        },
        "transcript": {
            "path": transcript_path,
            "encoding": "gzip",
            "bytes": len(raw_transcript),
            "sha256": hashlib.sha256(raw_transcript).hexdigest(),
            "verdict_line": ed.parse_verdict_line(verdict_text),
        },
        "verdict": verdict,
        "observation": observation,
    }
    record["configuration"] = {"sha256": ed.configuration_identity(record)}
    entry, entry_problems = ed.adjudication_event_entry(
        capture_path,
        capture_text,
        task=task,
        certificate_sha=cert_sha,
        statement_sha=statement_term,
        artifact_sha=obj_sha,
        statement_file_sha=stmt_file_sha,
        adjudicator_sha=adj_sha,
    )
    if entry_problems:
        raise SystemExit(
            "fixture: adjudication event did not build: " + "; ".join(entry_problems)
        )
    record["adjudication"] = entry

    problems, recomputed = ed.recompute_bound_observation(
        record, check_recorded_keys=False
    )
    if problems:
        raise SystemExit("fixture: record did not recompute: " + "; ".join(problems))
    record["keys"] = {
        "K_proof": recomputed.get("K_proof"),
        "K_construction": recomputed.get("K_construction"),
        "K_observation": recomputed.get("K_observation"),
    }
    problems, _ = ed.recompute_bound_observation(record)
    if problems:
        raise SystemExit(
            "fixture: record keys did not recompute: " + "; ".join(problems)
        )

    if observations_root:
        target_dir = os.path.join(observations_root, task.replace(".", "__"))
        os.makedirs(target_dir, exist_ok=True)
        record_path = os.path.join(target_dir, "observation.json")
    else:
        record_path = os.path.join(root, "observation.json")
    with open(record_path, "w", encoding="utf-8") as handle:
        json.dump(record, handle, indent=1, sort_keys=True)
        handle.write("\n")
    return record_path


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", required=True)
    parser.add_argument("--task", required=True)
    parser.add_argument("--observations-root", default=None)
    args = parser.parse_args(argv)
    print(build(args.root, args.task, args.observations_root))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
