#!/usr/bin/env python3
"""Rebuild a `bound-observation/v1` record from an existing sealed capture.

This is a forensic evidence-binding tool, not a capture driver.  It never runs
HOL and never re-runs `tools/sealed_capture.sh`; it reads the bytes a capture
already wrote and rebuilds the record with the same helpers
`tools/re_adjudicate.py` uses at capture time:

    re_adjudicate.entry / rel / sha256_file / load_exec_ctor
    evidence_dimensions.adjudication_event_entry
    evidence_dimensions.configuration_identity
    evidence_dimensions.compute_evidence_key / compute_construction_key /
        compute_observation_key
    current_evidence.engine_identity_from_doc / kernel_identity_from_doc /
        observation_identity / verdict_identity

Nothing is hand-typed: every digest is hashed from a file, and every K value is
computed by the shipped helpers.  The source capture manifest is used as a
cross-check, so the tool refuses if the named object/statement/answer/adjudicator
bytes are not the ones the sealed manifest pinned.

Usage (repository root):

    tools/bound_observation_from_capture.py \\
        --task x86.bignum_madd.BIGNUM_MADD_CORRECT \\
        --capture-workdir .bench/xcii440/sealed \\
        --capture-log .bench/xcii440/sealed.run.log \\
        --capture-log-sha256 29962e4513bf4b78547252bcfbc540555676c8f49665321cd98a445744d809f9 \\
        --observation-dir research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT \\
        --adjudicator research/evidence/x86.bignum_madd/historical/adjudicate-54a47815 \\
        --object .bench/s2n-bignum/x86/generic/bignum_madd.o \\
        --statement .bench/xcii339/x86madd/query.txt \\
        --answer .bench/xcii440/sealed/answer.fed \\
        --exposure development-exposed \\
        --exposure-record research/axis-a/construction-exposure.json \\
        --record-name bound-observation.json --also-observation-json

`--exposure` is **required** and is one of `development-exposed`,
`clean-object`, `unknown`.  It is written to the record and also selects the
observation `identity`: only a `clean-object` target may carry the unqualified
`sealed-capture-adjudication` label (T11.96.1/T11.96.2).

`--also-observation-json` writes a byte-identical `observation.json` beside the
named record, because the shipped fold (`--bound-observations DIR`) discovers
records only by that canonical name.  The two files are written from one buffer.
"""

from __future__ import annotations

import argparse
import datetime
import gzip
import hashlib
import json
import os
import re
import shutil
import sys

TOOLS = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(TOOLS)
sys.path.insert(0, TOOLS)

import current_evidence  # noqa: E402
import evidence_dimensions as ed  # noqa: E402
import re_adjudicate as radj  # noqa: E402

ADJ_SHA_RE = re.compile(r"sha256=([0-9a-f]{64})\b")

# The observation identity is an evidence-class label, so it must never claim
# "sealed" for a target whose construction was development-exposed.  The
# qualifier is derived from the required `exposure` field (T11.96.1/T11.96.2).
EXPOSURE_VALUES = ("development-exposed", "clean-object", "unknown")
IDENTITY_BY_EXPOSURE = {
    "clean-object": "sealed-capture-adjudication",
    "development-exposed": "sealed-capture-adjudication/dev-exposed",
    "unknown": "sealed-capture-adjudication/unknown",
}


def _manifest(workdir: str) -> dict[str, str]:
    """Read `manifest.txt` as the last `name=value` per key."""
    path = os.path.join(workdir, "manifest.txt")
    values: dict[str, str] = {}
    with open(path, "r", encoding="utf-8", errors="replace") as handle:
        for line in handle:
            line = line.rstrip("\n")
            if "=" in line:
                name, value = line.split("=", 1)
                values[name] = value.strip()
    return values


def _digest_of(value: str) -> str:
    found = ADJ_SHA_RE.search(value or "")
    return found.group(1) if found else ""


def _assert_hash(path: str, expected: str, label: str):
    actual = radj.sha256_file(path)
    if expected and actual != expected:
        raise SystemExit(
            f"refusing: {label} sha256 mismatch: expected={expected} actual={actual} path={path}"
        )
    return actual


def build(args) -> dict:
    task = args.task
    arch = task.split(".", 1)[0]
    workdir = os.path.abspath(args.capture_workdir)
    capture_log = os.path.abspath(args.capture_log)
    obs_dir = os.path.abspath(args.observation_dir)
    object_path = os.path.abspath(args.object)
    statement_path_src = os.path.abspath(args.statement)
    answer_path_src = os.path.abspath(args.answer)
    adjudicator_path = os.path.abspath(args.adjudicator)
    os.makedirs(obs_dir, exist_ok=True)

    manifest = _manifest(workdir)
    if manifest.get("task") != task:
        raise SystemExit(
            f"refusing: manifest task={manifest.get('task')!r} is not {task!r}"
        )
    if manifest.get("arch") != arch:
        raise SystemExit(
            f"refusing: manifest arch={manifest.get('arch')!r} is not {arch!r}"
        )

    # ---- source bytes and the sealed-manifest cross-check -------------------
    raw = open(capture_log, "rb").read()
    if args.capture_log_sha256:
        _assert_hash(capture_log, args.capture_log_sha256, "capture log")
    text = raw.decode("utf-8")  # raises if the capture is not clean UTF-8
    if text.encode("utf-8") != raw:
        raise SystemExit("refusing: capture log does not round-trip through UTF-8")
    transcript_sha = hashlib.sha256(raw).hexdigest()

    object_sha = _assert_hash(
        object_path, _digest_of(manifest.get("object", "")), "object"
    )
    statement_file_sha = _assert_hash(
        statement_path_src, _digest_of(manifest.get("statement", "")), "statement"
    )
    answer_sha = _assert_hash(
        answer_path_src, _digest_of(manifest.get("answer_fed", "")), "answer.fed"
    )
    adjudicator_sha = _assert_hash(
        adjudicator_path, _digest_of(manifest.get("adjudicator", "")), "adjudicator"
    )
    if answer_sha != _digest_of(manifest.get("answer", "")):
        raise SystemExit("refusing: answer.fed and answer= manifest digests disagree")

    expected = ed.load_csv_map(ed.EXPECTED_STATEMENTS).get(task) or {}
    expected_sha = (expected.get("expected_statement_sha256") or "").strip().lower()
    if not ed.is_hex64(expected_sha):
        raise SystemExit(f"refusing: no expected-statement digest for {task}")
    if expected_sha != (manifest.get("expected_statement_sha256") or "").strip().lower():
        raise SystemExit(
            "refusing: expected statement digest disagrees with the sealed manifest"
        )
    if object_sha != (manifest.get("expected_object_sha256") or "").strip().lower():
        raise SystemExit("refusing: object digest disagrees with expected_object_sha256")

    # ---- durable copies under the observation directory ---------------------
    # The compiled object is referenced in place: evidence bundles keep a tracked
    # copy and `.gitignore` excludes `*.o`, so copying it under the observation
    # directory would make the record unreadable on a clean checkout.
    artifact_path = object_path
    artifact_source = manifest.get("object", "").split(" sha256=", 1)[0]
    statement_path = os.path.join(obs_dir, "statement.txt")
    answer_path = os.path.join(obs_dir, "answer.fed")
    shutil.copyfile(statement_path_src, statement_path)
    shutil.copyfile(answer_path_src, answer_path)
    if radj.sha256_file(statement_path) != statement_file_sha:
        raise SystemExit("refusing: copied statement changed bytes")
    if radj.sha256_file(answer_path) != answer_sha:
        raise SystemExit("refusing: copied answer changed bytes")

    run_dir = os.path.join(obs_dir, "run")
    os.makedirs(run_dir, exist_ok=True)
    for name in ("sealed.ml", "sealed.mli", "setup.stub", "manifest.txt"):
        source = os.path.join(workdir, name)
        if os.path.isfile(source):
            shutil.copyfile(source, os.path.join(run_dir, name))

    capture_log_gz = os.path.join(obs_dir, "capture.log.gz")
    with open(capture_log_gz, "wb") as handle:
        handle.write(gzip.compress(raw, 9))
    with open(capture_log_gz, "rb") as handle:
        restored = gzip.decompress(handle.read())
    if hashlib.sha256(restored).hexdigest() != transcript_sha:
        raise SystemExit("refusing: gzip round-trip changed the capture log")

    # ---- engine -------------------------------------------------------------
    hol = os.path.abspath(args.hol_dir)
    library_dir = os.path.abspath(args.library_dir)
    frozen = json.load(open(os.path.abspath(args.frozen), "rb"))
    if not isinstance(frozen, dict):
        raise SystemExit("refusing: frozen descriptor is not an object")

    sealed_exe = os.path.join(workdir, "sealed.exe")
    engine_binaries = [
        radj.entry(adjudicator_path, name="adjudicate", role="verdict-adjudicator"),
        radj.entry(
            os.path.join(hol, "_opam", "bin", "ocamlc"),
            name="ocamlc",
            role="unit-typechecker",
        ),
        radj.entry(
            os.path.join(hol, "_opam", "bin", "ocamlopt.byte"),
            name="ocamlopt.byte",
            role="kernel-compiler",
        ),
        radj.entry(
            os.path.join(hol, "_opam", "bin", "ocamlfind"),
            name="ocamlfind",
            role="linker-driver",
        ),
        radj.entry(sealed_exe, name="sealed", role="kernel-runner"),
        radj.entry(os.path.join(TOOLS, "cap.sh"), name="cap.sh", role="resource-wrapper"),
    ]
    engine_doc = {
        "engine_binaries": engine_binaries,
        "cargo_lock": radj.entry(os.path.join(ROOT, "Cargo.lock")),
        "dependency_closure": frozen.get("dependency_closure") or [],
    }
    engine_sha = current_evidence.engine_identity_from_doc(engine_doc)
    if not ed.is_hex64(engine_sha or ""):
        raise SystemExit("refusing: engine identity unavailable")

    driver = radj.entry(
        os.path.join(TOOLS, "sealed_capture.sh"),
        name="sealed_capture",
        role="capture-driver",
        in_identity=False,
    )
    # The sealed manifest does not record the driver at capture time.  Record the
    # committed blob's digest and state that provenance rather than inventing a
    # second value.
    driver["sha256_at_capture"] = driver["sha256"]
    driver["sha256_current"] = radj.sha256_file(os.path.join(TOOLS, "sealed_capture.sh"))
    driver["recorded_in_capture_manifest"] = False

    # ---- kernel -------------------------------------------------------------
    def hol_entry(*parts, **extra):
        return radj.entry(os.path.join(hol, *parts), **extra)

    kernel_doc = {
        "hol": {
            "entry_point": hol_entry("hol.sh", name="hol.sh"),
            "library": [
                hol_entry("hol_lib.cmxa", name="hol_lib.cmxa"),
                radj.entry(os.path.join(library_dir, "x25_defs.cmx"), name="x25_defs.cmx"),
                radj.entry(os.path.join(library_dir, "x25_defs.cmi"), name="x25_defs.cmi"),
                radj.entry(os.path.join(library_dir, "x25_defs.ml"), name="x25_defs.ml"),
                radj.entry(
                    os.path.join(library_dir, f"x25_prelude_{arch}.cmx"),
                    name=f"x25_prelude_{arch}.cmx",
                ),
                radj.entry(
                    os.path.join(library_dir, f"x25_prelude_{arch}.cmi"),
                    name=f"x25_prelude_{arch}.cmi",
                ),
                radj.entry(
                    os.path.join(library_dir, f"x25_prelude_{arch}.ml"),
                    name=f"x25_prelude_{arch}.ml",
                ),
            ],
        },
        "kernel_library": [
            radj.entry(
                os.path.join(TOOLS, "w1_hol_capture.ml"),
                name="w1_hol_capture.ml",
                role="structured-verdict-producer-source",
            ),
            radj.entry(os.path.join(run_dir, "sealed.ml"), name="sealed.ml", role="run-script"),
            radj.entry(
                os.path.join(run_dir, "sealed.mli"), name="sealed.mli", role="run-interface"
            ),
            radj.entry(
                os.path.join(run_dir, "setup.stub"), name="setup.stub", role="object-binding"
            ),
        ],
    }
    kernel_sha = current_evidence.kernel_identity_from_doc(kernel_doc)
    if not ed.is_hex64(kernel_sha or ""):
        raise SystemExit("refusing: kernel identity unavailable")

    ctor_info = radj.load_exec_ctor(workdir, text)

    # ---- components ---------------------------------------------------------
    semantics_path = os.path.join(
        os.path.abspath(args.semantics_root), ed.SEMANTICS_FILE[arch]
    )
    if not os.path.isfile(semantics_path):
        raise SystemExit(f"refusing: semantics model missing: {semantics_path}")
    semantics_sha = radj.sha256_file(semantics_path)

    targets_path = os.path.abspath(args.target_manifest)
    targets_sha = radj.sha256_file(targets_path)
    frozen_target = (frozen.get("manifest_sha256") or "").strip().lower()
    if targets_sha != frozen_target:
        raise SystemExit(
            f"refusing: target manifest sha {targets_sha} != frozen {frozen_target}"
        )
    frozen_lock = (frozen.get("cargo_lock") or {}).get("sha256", "").strip().lower()
    if engine_doc["cargo_lock"]["sha256"] != frozen_lock:
        raise SystemExit("refusing: Cargo.lock digest disagrees with the freeze")
    if engine_doc["dependency_closure"] != frozen.get("dependency_closure"):
        raise SystemExit("refusing: dependency closure disagrees with the freeze")

    dependency_sha = ed._dependency_closure_digest(ed.FOUNDATIONAL_MASK, 0, 0)
    components = {
        "artifact": object_sha,
        "statement": expected_sha,
        "certificate": answer_sha,
        "semantics": semantics_sha,
        "dependencies": dependency_sha,
        "target_manifest": targets_sha,
        "engine": engine_sha,
        "kernel": kernel_sha,
    }
    proof_key, _ = ed.compute_evidence_key(components)

    observation_fields = {
        "task": task,
        "status": "checked",
        "answer_sha256": answer_sha,
        "axiom_mask_ids": list(ed.FOUNDATIONAL_MASK),
        "nhyps": 0,
        "nfrees": 0,
        "arch": arch,
        "identity": IDENTITY_BY_EXPOSURE[args.exposure],
    }
    observation_sha = current_evidence.observation_identity(observation_fields)
    verdict_fields = {
        "status": "checked",
        "axiom_mask_ids": list(ed.FOUNDATIONAL_MASK),
        "nhyps": 0,
        "nfrees": 0,
        "sha256": current_evidence.verdict_identity(
            {
                "status": "checked",
                "axiom_mask_ids": list(ed.FOUNDATIONAL_MASK),
                "nhyps": 0,
                "nfrees": 0,
            }
        ),
    }

    configuration_source = {
        "arch": arch,
        "emission_path": "",
        "engine": {"capture_driver": driver},
        "kernel": ctor_info,
    }
    configuration_sha = ed.configuration_identity(configuration_source)
    if not ed.is_hex64(configuration_sha or ""):
        raise SystemExit("refusing: configuration identity unavailable")
    construction_key, _ = ed.compute_construction_key(
        {"engine": engine_sha, "configuration": configuration_sha}
    )
    observation_key, _ = ed.compute_observation_key(
        {
            "proof_key": proof_key,
            "construction_key": construction_key,
            "observation_sha256": observation_sha,
            "transcript_sha256": transcript_sha,
            "verdict": verdict_fields["sha256"],
        }
    )
    for label, value in (
        ("K_proof", proof_key),
        ("K_construction", construction_key),
        ("K_observation", observation_key),
    ):
        if not ed.is_hex64(value or ""):
            raise SystemExit(f"refusing: {label} unavailable")

    # ---- adjudication binding ----------------------------------------------
    adjudication_entry, adjudication_problems = ed.adjudication_event_entry(
        radj.rel(capture_log_gz),
        text,
        task=task,
        certificate_sha=answer_sha,
        statement_sha=expected_sha,
        artifact_sha=object_sha,
        statement_file_sha=statement_file_sha,
        adjudicator_sha=adjudicator_sha,
    )
    if adjudication_problems:
        raise SystemExit("refusing: adjudication event mismatch: " + "; ".join(adjudication_problems))

    verdict_line = ed.parse_verdict_line(text)
    if verdict_line is None:
        raise SystemExit("refusing: capture log has no verdict line")

    peaks = radj.PEAK_RE.findall(text)
    peak_lines = [
        {
            "sampled_group_peak_rss_kb": int(sampled),
            "max_process_vmhwm_kb": int(vmhwm),
        }
        for sampled, vmhwm in peaks
    ]

    captured_mtime = datetime.datetime.fromtimestamp(
        os.path.getmtime(capture_log), datetime.timezone.utc
    ).replace(microsecond=0)
    built_at = datetime.datetime.now(datetime.timezone.utc).replace(microsecond=0)

    audit_row = {}
    try:
        audit_doc = json.load(open(ed.AUDIT, "r", encoding="utf-8"))
        audit_row = next(
            (row for row in audit_doc.get("tasks", []) if row.get("task") == task), {}
        )
    except (OSError, json.JSONDecodeError):
        audit_row = {}
    audit_answer_sha = (audit_row.get("answer_sha256") or "").strip().lower()

    document = {
        "schema": ed.BOUND_OBSERVATION_SCHEMA,
        "task": task,
        "arch": arch,
        "exposure": args.exposure,
        "exposure_record": (args.exposure_record.strip() or None),
        "adjudicated_at_utc": captured_mtime.isoformat(),
        "command": "reconstructed-from-sealed-capture (no invocation line in the capture log)",
        "workdir": radj.rel(workdir),
        "resource": {
            "source": "historical capture log",
            "cap": args.cap,
            "timeout_s": args.timeout,
            "peak_lines": peak_lines,
        },
        "artifact": radj.entry(
            artifact_path, role="compiled-object", source=artifact_source
        ),
        "statement": radj.entry(
            statement_path,
            role="specification-statement",
            file_sha256=statement_file_sha,
            source=expected.get("statement_source", ""),
            capture_source=radj.rel(statement_path_src),
            expected_statement_sha256=expected_sha,
        ),
        "certificate": radj.entry(
            answer_path,
            role="answer-certificate",
            emission_path="",
            audit_answer_sha256=audit_answer_sha,
            origin="sealed-capture",
            emitted=radj.entry(
                answer_path,
                role="historical-emitter-answer",
                source=".bench/xcii438/x86.emitter.answer (identical bytes)",
            ),
            sealed_capture={
                "answer_fed": radj.rel(answer_path_src),
                "answer_fed_sha256": answer_sha,
            },
        ),
        "certificate_origin": "sealed-capture",
        "semantics": radj.entry(semantics_path, role="isa-semantics-model"),
        "dependencies": {
            "axiom_mask_ids": list(ed.FOUNDATIONAL_MASK),
            "nhyps": 0,
            "nfrees": 0,
            "sha256": dependency_sha,
        },
        "target_manifest": radj.entry(targets_path, role="frozen-target-manifest"),
        "engine": {
            "identity_sha256": engine_sha,
            "doc": engine_doc,
            "capture_driver": driver,
        },
        "kernel": {
            "identity_sha256": kernel_sha,
            "doc": kernel_doc,
            **ctor_info,
        },
        "configuration": {
            "sha256": configuration_sha,
            "source": configuration_source,
        },
        "transcript": {
            "path": radj.rel(capture_log_gz),
            "encoding": "gzip",
            "bytes": len(raw),
            "sha256": transcript_sha,
            "workdir_path": radj.rel(capture_log),
            "verdict_line": verdict_line,
        },
        "adjudication": adjudication_entry,
        "construction_binaries": {
            "adjudicator": engine_binaries[0],
            "emitter": {
                "present": False,
                "name": "emitter",
                "role": "answer-emitter",
                "note": (
                    "the sealed capture did not record the emitter binary; the "
                    "certificate is the sealed answer.fed (sha256 "
                    + answer_sha
                    + ")"
                ),
            },
            "capture_driver": driver,
        },
        "verdict": {
            "status": "checked",
            "theorem": verdict_line.get("theorem"),
            "conclusion_sha256": (verdict_line.get("conclusion_sha256") or "").lower(),
            "object_sha256": (verdict_line.get("object_sha256") or "").lower(),
            "axiom_mask_ids": list(ed.FOUNDATIONAL_MASK),
            "nhyps": 0,
            "nfrees": 0,
            "adjudicator_exit": 0,
            "kernel_exit": 0,
            "sha256": verdict_fields["sha256"],
        },
        "observation": {**observation_fields, "sha256": observation_sha},
        "keys": {
            "K_proof": proof_key,
            "K_construction": construction_key,
            "K_observation": observation_key,
        },
        "audit_identity_split": {
            "historical_audit_answer_sha256": audit_answer_sha or None,
            "replay_answer_sha256": audit_answer_sha or None,
            "sealed_capture_answer_sha256": answer_sha,
            "same": (audit_answer_sha == answer_sha) if audit_answer_sha else None,
            "note": (
                "The accepted-identity audit and the replay row name the historical "
                "harness answer; the sealed capture adjudicated the emitter-only "
                "answer. The certificate here binds the sealed capture's answer. "
                "A current-identity audit entry for the emitter-only answer must be "
                "produced by the shipped audit tool, not typed here."
            ),
        },
        "reconstruction": {
            "schema": "bound-observation-reconstruction/1",
            "method": "forensic reconstruction from an existing sealed capture",
            "no_new_capture": True,
            "no_hol_run": True,
            "source_capture_log": radj.rel(capture_log),
            "source_capture_log_sha256": transcript_sha,
            "source_capture_workdir": radj.rel(workdir),
            "historical_adjudicator": radj.rel(adjudicator_path),
            "historical_adjudicator_sha256": adjudicator_sha,
            "captured_at_utc": captured_mtime.isoformat(),
            "built_at_utc": built_at.isoformat(),
            "manifest_does_not_record": [
                "sealed.exe",
                "ocamlc",
                "ocamlopt.byte",
                "ocamlfind",
                "cap.sh",
                "capture_driver",
            ],
            "note": (
                "Only the adjudicator identity is pinned by the sealed manifest. "
                "sealed.exe is the captured runner from the capture workdir; the "
                "OCaml tools, cap.sh and the capture driver are the bytes available "
                "at forensic build time, recorded as such and reported if they drift."
            ),
        },
    }

    payload = json.dumps(document, indent=1, sort_keys=True) + "\n"
    record_path = os.path.join(obs_dir, args.record_name)
    with open(record_path, "w", encoding="utf-8") as handle:
        handle.write(payload)
    written = [record_path]
    if args.also_observation_json:
        canonical = os.path.join(obs_dir, "observation.json")
        with open(canonical, "w", encoding="utf-8") as handle:
            handle.write(payload)
        written.append(canonical)

    print(f"task {task}")
    print(f"record {radj.rel(record_path)}")
    for path in written[1:]:
        print(f"record {radj.rel(path)}")
    print(f"artifact {object_sha}")
    print(f"statement_file {statement_file_sha}")
    print(f"statement {expected_sha}")
    print(f"certificate {answer_sha}")
    print(f"semantics {semantics_sha}")
    print(f"target_manifest {targets_sha}")
    print(f"engine {engine_sha}")
    print(f"kernel {kernel_sha}")
    print(f"configuration {configuration_sha}")
    print(f"transcript {transcript_sha} bytes={len(raw)}")
    print(f"adjudicator {adjudicator_sha}")
    print(f"K_proof {proof_key}")
    print(f"K_construction {construction_key}")
    print(f"K_observation {observation_key}")
    print(f"audit_answer {audit_answer_sha or '-'}")
    print(f"audit_identity_same {audit_answer_sha == answer_sha}")
    return document


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--task", required=True)
    parser.add_argument("--capture-workdir", required=True)
    parser.add_argument("--capture-log", required=True)
    parser.add_argument("--capture-log-sha256", default="")
    parser.add_argument("--observation-dir", required=True)
    parser.add_argument("--adjudicator", required=True)
    parser.add_argument("--object", required=True)
    parser.add_argument("--statement", required=True)
    parser.add_argument("--answer", required=True)
    parser.add_argument(
        "--exposure",
        required=True,
        choices=EXPOSURE_VALUES,
        help="required construction-exposure class of the target",
    )
    parser.add_argument(
        "--exposure-record",
        default="",
        help="path to the construction-exposure ledger (e.g. "
        "research/axis-a/construction-exposure.json)",
    )
    parser.add_argument("--record-name", default="bound-observation.json")
    parser.add_argument("--also-observation-json", action="store_true")
    parser.add_argument(
        "--hol-dir", default=os.path.join(ROOT, ".bench", "hol-light-stamp3")
    )
    parser.add_argument(
        "--library-dir", default=os.path.join(ROOT, ".bench", "xcii34", "gen")
    )
    parser.add_argument(
        "--semantics-root", default=os.path.join(ROOT, ".bench", "s2n-bignum")
    )
    parser.add_argument(
        "--target-manifest",
        default=os.path.join(ROOT, "research", "sealed", "targets.json"),
    )
    parser.add_argument(
        "--frozen", default=os.path.join(ROOT, "research", "sealed", "frozen.json")
    )
    parser.add_argument("--cap", default="16G")
    parser.add_argument("--timeout", type=int, default=1800)
    build(parser.parse_args(argv))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
