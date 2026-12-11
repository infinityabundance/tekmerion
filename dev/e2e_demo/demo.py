#!/usr/bin/env python3
"""End-to-end construction/check/failure/repair/reverification demonstration.

THIS IS DEVELOPMENT-ONLY EXPLORATION-PLANE TOOLING.  It is not imported by the
Tekmerion library, checker, compiler, emitter or any public API, it is not in
``Cargo.toml``, and it uses only the Python 3 standard library.

What it does (see ``README.md`` for the 16-step sequence and the boundary):

1.  copies the real tracked evidence bundle ``research/evidence/x86.bignum_madd``
    into a temporary workspace,
2.  runs the real tool ``tools/evidence_dimensions.py --check-bundle`` on the
    copy (real ``admitted 1``),
3.  runs ``--admit-observation`` on the real bound observation record
    ``research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json``
    (real ``admitted 1``),
4.  introduces a controlled defect: it flips exactly one byte of the copied
    ``object.o`` inside the ELF ``.text`` section and records the offset, the old
    byte, the new byte and both digests,
5.  re-runs ``--check-bundle`` and ``--admit-observation`` against the modified
    copy and requires the *real* tool to refuse (an object/artifact digest
    mismatch).  With ``--with-kernel`` it also runs the real
    ``tools/sealed_capture.sh`` (under ``tools/cap.sh`` ``3G``) against the
    modified object and the original answer, and requires a real refusal,
6.  records the failure as a structured ``FailureEvent`` through the real
    ``dev/failure_store`` API (content-addressed, typed, validated) in a
    temporary store, and runs ``store.verify()`` over it,
7.  restores the original bytes from the pristine bundle and re-runs
    ``--check-bundle`` and ``--admit-observation`` (real ``admitted 1`` again),
8.  prints the complete audit trail and writes ``demo-log.json``.

The demo does **not** construct a new proof, produce a new kernel verdict or
change any coverage.  It exercises the real evidence/admission/failure/
restoration path on a *copied* artifact.  It exits non-zero if any expected real
outcome does not occur; nothing is simulated.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[1]

FAILURE_STORE_DIR = REPO_ROOT / "dev" / "failure_store"
if str(FAILURE_STORE_DIR) not in sys.path:
    sys.path.insert(0, str(FAILURE_STORE_DIR))
import store as failure_store  # noqa: E402

BUNDLE_DIR = REPO_ROOT / "research" / "evidence" / "x86.bignum_madd"
OBS_DIR = (
    REPO_ROOT
    / "research"
    / "axis-a"
    / "observations"
    / "x86__bignum_madd__BIGNUM_MADD_CORRECT"
)
OBSERVATION = OBS_DIR / "observation.json"
EVIDENCE_TOOL = REPO_ROOT / "tools" / "evidence_dimensions.py"
SEALED_CAPTURE = REPO_ROOT / "tools" / "sealed_capture.sh"
CAP_TOOL = REPO_ROOT / "tools" / "cap.sh"
LIBRARY_DIR = REPO_ROOT / ".bench" / "xcii34" / "gen"
STATEMENT = OBS_DIR / "statement.txt"
ANSWER = OBS_DIR / "answer.fed"

TASK = "x86.bignum_madd.BIGNUM_MADD_CORRECT"
# Caller-supplied for reproducibility; no wall clock is read.
DEMO_RECORDED_AT = "2026-12-11"
WS_TOKEN = "<workspace>"
KERNEL_CAP = "3G"
KERNEL_TIMEOUT = 2400

BOUNDARY = (
    "Demonstrates invalidation and restoration of the existing accepted x86 "
    "bignum_madd artifact on a copied bundle. It does not construct a new "
    "proof, produce a new kernel verdict, or change any coverage. The pass is "
    "the existing accepted artifact; the failure is a deliberately corrupted "
    "copy; restoration re-copies the original bytes."
)


class DemoFailure(Exception):
    """An expected real outcome did not occur."""

    def __init__(self, message: str, log: dict | None = None) -> None:
        super().__init__(message)
        self.log = log


# ---------------------------------------------------------------------------
# Digests and bytes
# ---------------------------------------------------------------------------


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def elf_section(data: bytes, wanted: str):
    """Return ``(offset, size)`` of an ELF section by name.

    A real parse of the section headers; it raises rather than guessing when the
    object is not ELF or the section is absent.
    """
    if data[:4] != b"\x7fELF":
        raise ValueError("not an ELF object")
    is64 = data[4] == 2
    endian = "<" if data[5] == 1 else ">"
    if is64:
        e_shoff = struct.unpack_from(endian + "Q", data, 0x28)[0]
        e_shentsize = struct.unpack_from(endian + "H", data, 0x3A)[0]
        e_shnum = struct.unpack_from(endian + "H", data, 0x3C)[0]
        e_shstrndx = struct.unpack_from(endian + "H", data, 0x3E)[0]
    else:
        e_shoff = struct.unpack_from(endian + "I", data, 0x20)[0]
        e_shentsize = struct.unpack_from(endian + "H", data, 0x2E)[0]
        e_shnum = struct.unpack_from(endian + "H", data, 0x30)[0]
        e_shstrndx = struct.unpack_from(endian + "H", data, 0x32)[0]

    def header(index: int):
        off = e_shoff + index * e_shentsize
        if is64:
            name, _typ, _flags, _addr, offset, size = struct.unpack_from(
                endian + "IIQQQQ", data, off
            )
        else:
            name, _typ, _flags, _addr, offset, size = struct.unpack_from(
                endian + "IIIIII", data, off
            )
        return name, offset, size

    _n, str_off, str_size = header(e_shstrndx)
    table = data[str_off : str_off + str_size]
    for index in range(e_shnum):
        name_off, offset, size = header(index)
        terminator = table.find(b"\x00", name_off)
        name = (
            table[name_off:terminator].decode("latin1")
            if terminator != -1
            else table[name_off:].decode("latin1")
        )
        if name == wanted:
            return offset, size
    raise ValueError(f"ELF section {wanted!r} not found")


def controlled_flip(object_path) -> dict:
    """Flip one byte of ``.text`` in a real object file and report the facts.

    The defect is a genuine byte change in the copied object; the new digest is
    recomputed from the bytes on disk, never typed.
    """
    path = Path(object_path)
    original = path.read_bytes()
    original_sha = sha256_bytes(original)
    data = bytearray(original)
    offset, size = elf_section(bytes(data), ".text")
    if size < 1:
        raise ValueError(".text section is empty")
    old_byte = data[offset]
    new_byte = old_byte ^ 0xFF
    data[offset] = new_byte
    path.write_bytes(bytes(data))
    return {
        "path": "bundle/object.o",
        "section": ".text",
        "offset": offset,
        "old_byte": old_byte,
        "new_byte": new_byte,
        "original_sha256": original_sha,
        "modified_sha256": sha256_bytes(bytes(data)),
        "original_bytes": len(original),
        "modified_bytes": len(data),
    }


# ---------------------------------------------------------------------------
# Tool invocation and path sanitisation (determinism)
# ---------------------------------------------------------------------------


def _sanitize_tokens(workspace) -> list[str]:
    ws = str(Path(workspace))
    rel = os.path.relpath(ws, REPO_ROOT)
    tokens = [ws]
    if rel and rel != "." and rel not in tokens:
        tokens.append(rel)
    return tokens


def sanitize(text: str, workspace) -> str:
    """Replace every occurrence of the temporary workspace path with a token.

    This is what makes the written log reproducible apart from the temp path;
    the tool outputs and argv carry the workspace only through these tokens.
    """
    if not isinstance(text, str):
        return text
    for token in _sanitize_tokens(workspace):
        if token:
            text = text.replace(token, WS_TOKEN)
    return text


def run_command(display_argv, real_argv, cwd=REPO_ROOT) -> dict:
    proc = subprocess.run(
        real_argv,
        cwd=str(cwd),
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    return {
        "display_argv": list(display_argv),
        "exit_code": proc.returncode,
        "output": proc.stdout or "",
    }


def refusal_lines(output: str, needle: str) -> list[str]:
    return [line.strip() for line in output.splitlines() if needle in line]


def _python() -> str:
    return sys.executable or "python3"


# ---------------------------------------------------------------------------
# Probe records (clones of the real bound observation, no outcome simulated)
# ---------------------------------------------------------------------------


def build_probe_record(
    observation_path,
    artifact_path,
    out_path,
    artifact_sha256=None,
    artifact_bytes=None,
) -> dict:
    """Clone the real bound observation and point its artifact at ``artifact_path``.

    Only the ``artifact`` block is edited.  Every other component still names the
    real committed file, so the real tool recomputes all of them.  The clone is
    the *input* the tool judges; it is not an outcome.
    """
    record = json.loads(Path(observation_path).read_text(encoding="utf-8"))
    artifact = record.setdefault("artifact", {})
    artifact["path"] = os.path.abspath(artifact_path)
    if artifact_sha256 is not None:
        artifact["sha256"] = artifact_sha256
    if artifact_bytes is not None:
        artifact["bytes"] = artifact_bytes
    Path(out_path).write_text(
        json.dumps(record, indent=1, sort_keys=True), encoding="utf-8"
    )
    return record


# ---------------------------------------------------------------------------
# Expectations
# ---------------------------------------------------------------------------


def expects_pass(result: dict) -> bool:
    return result["exit_code"] == 0 and "admitted 1" in result["output"]


def expects_bundle_refusal(result: dict) -> bool:
    return (
        result["exit_code"] != 0
        and "evidence-bundle-file-sha256-mismatch:object.o" in result["output"]
    )


def expects_admission_refusal(result: dict) -> bool:
    return (
        result["exit_code"] != 0
        and "artifact:sha256-mismatch" in result["output"]
    )


# ---------------------------------------------------------------------------
# The demonstration
# ---------------------------------------------------------------------------


def run_demo(workspace, with_kernel: bool = False, kernel_timeout: int = KERNEL_TIMEOUT) -> dict:
    """Run the whole lifecycle in ``workspace`` and return the demo log dict.

    Raises :class:`DemoFailure` (with a partial log attached) if an expected real
    outcome does not occur.
    """
    ws = Path(workspace)
    ws.mkdir(parents=True, exist_ok=True)
    bundle = ws / "bundle"
    pristine = ws / "pristine"
    modified_dir = ws / "modified"
    if bundle.exists():
        shutil.rmtree(bundle)
    if pristine.exists():
        shutil.rmtree(pristine)
    if modified_dir.exists():
        shutil.rmtree(modified_dir)

    steps: list[dict] = []
    facts: dict | None = None
    original_sha = ""

    def add(step: dict) -> dict:
        if "display_argv" in step:
            step["display_argv"] = [sanitize(arg, ws) for arg in step["display_argv"]]
        if "output" in step:
            step["output"] = sanitize(step["output"], ws)
        steps.append(step)
        return step

    def tool_step(sid, description, display_argv, real_argv, predicate) -> dict:
        result = run_command(display_argv, real_argv)
        ok = predicate(result)
        step = add(
            {
                "id": sid,
                "description": description,
                "kind": "tool",
                "tool": display_argv[1] if len(display_argv) > 1 else display_argv[0],
                "display_argv": display_argv,
                "exit_code": result["exit_code"],
                "ok": ok,
                "output": result["output"],
            }
        )
        if not ok:
            raise DemoFailure(
                f"step {sid!r} did not meet its expectation "
                f"(exit={result['exit_code']})",
                _partial_log(ws, steps),
            )
        return step

    try:
        # STEP 1-2: copy the real bundle (real bytes).
        shutil.copytree(BUNDLE_DIR, bundle)
        pristine.mkdir(parents=True, exist_ok=True)
        modified_dir.mkdir(parents=True, exist_ok=True)
        shutil.copy2(BUNDLE_DIR / "object.o", pristine / "object.o")
        original_sha = sha256_file(pristine / "object.o")
        original_bytes = (pristine / "object.o").stat().st_size
        add(
            {
                "id": "copy-bundle",
                "description": "copy the real tracked bundle into the workspace",
                "kind": "orchestration",
                "tool": "shutil.copytree",
                "exit_code": 0,
                "ok": True,
                "observed": f"bundle copied; object.o sha256 {original_sha}",
            }
        )

        # STEP 3: check-bundle on the pristine copy (real tool).
        tool_step(
            "check-bundle-pristine",
            "re-verify every file against MANIFEST.json (pristine copy)",
            [
                "python3",
                "tools/evidence_dimensions.py",
                "--check-bundle",
                str(bundle),
                str(bundle / "MANIFEST.json"),
            ],
            [
                _python(),
                str(EVIDENCE_TOOL),
                "--check-bundle",
                str(bundle),
                str(bundle / "MANIFEST.json"),
            ],
            expects_pass,
        )

        # STEP 4: admit the real bound observation (real tool, real record).
        tool_step(
            "admit-observation-real",
            "recompute and admit the real bound observation record",
            [
                "python3",
                "tools/evidence_dimensions.py",
                "--admit-observation",
                str(OBSERVATION.relative_to(REPO_ROOT)),
            ],
            [
                _python(),
                str(EVIDENCE_TOOL),
                "--admit-observation",
                str(OBSERVATION),
            ],
            expects_pass,
        )

        # STEP 5: the copied object agrees with the manifest and the observation.
        manifest = json.loads((bundle / "MANIFEST.json").read_text(encoding="utf-8"))
        observation = json.loads(OBSERVATION.read_text(encoding="utf-8"))
        manifest_object = manifest["digests"]["object_sha256"]
        observation_object = observation["artifact"]["sha256"]
        consistent = original_sha == manifest_object == observation_object
        add(
            {
                "id": "bind-object-digests",
                "description": "object digest agrees across copy, manifest and observation",
                "kind": "bytes",
                "tool": "hashlib.sha256",
                "exit_code": 0 if consistent else 1,
                "ok": consistent,
                "observed": (
                    f"copy={original_sha} manifest={manifest_object} "
                    f"observation={observation_object}"
                ),
            }
        )
        if not consistent:
            raise DemoFailure(
                "object digest disagrees across copy/manifest/observation",
                _partial_log(ws, steps),
            )

        # STEP 6-8: controlled defect (real byte change), retain the modified copy.
        facts = controlled_flip(bundle / "object.o")
        shutil.copy2(bundle / "object.o", modified_dir / "object.o")
        add(
            {
                "id": "controlled-defect",
                "description": "flip one byte of .text in the copied object.o",
                "kind": "bytes",
                "tool": "demo.controlled_flip",
                "exit_code": 0,
                "ok": True,
                "observed": (
                    f".text offset {facts['offset']}: "
                    f"0x{facts['old_byte']:02x} -> 0x{facts['new_byte']:02x}; "
                    f"{facts['original_sha256']} -> {facts['modified_sha256']}"
                ),
            }
        )

        # STEP 9: check-bundle on the modified copy must be refused by the tool.
        bundle_refusal = tool_step(
            "check-bundle-modified",
            "re-verify the modified copy; the real tool must refuse",
            [
                "python3",
                "tools/evidence_dimensions.py",
                "--check-bundle",
                str(bundle),
                str(bundle / "MANIFEST.json"),
            ],
            [
                _python(),
                str(EVIDENCE_TOOL),
                "--check-bundle",
                str(bundle),
                str(bundle / "MANIFEST.json"),
            ],
            expects_bundle_refusal,
        )

        # STEP 10-11: admit a probe record that points at the modified object.
        probe = ws / "probe-record.json"
        build_probe_record(OBSERVATION, bundle / "object.o", probe)
        admission_refusal = tool_step(
            "admit-observation-probe-modified",
            "re-admit against the modified copy; the real tool must refuse",
            [
                "python3",
                "tools/evidence_dimensions.py",
                "--admit-observation",
                str(probe),
            ],
            [
                _python(),
                str(EVIDENCE_TOOL),
                "--admit-observation",
                str(probe),
            ],
            expects_admission_refusal,
        )

        # STEP 12 (optional): real kernel re-check of the modified object.
        kernel = _run_kernel(ws, with_kernel, kernel_timeout)
        add(
            {
                "id": "kernel-recheck",
                "description": "real sealed_capture re-check of the modified object (optional)",
                "kind": "tool" if with_kernel else "skipped",
                "tool": "tools/sealed_capture.sh",
                "exit_code": kernel.get("exit_code"),
                "ok": kernel["ok"],
                "output": kernel.get("output", ""),
                "observed": kernel["observed"],
            }
        )
        if not kernel["ok"]:
            raise DemoFailure(
                "kernel re-check did not refuse the modified object",
                _partial_log(ws, steps),
            )

        # STEP 13: write the immutable run record that the event will bind.
        run_doc = {
            "schema": "tekmerion.e2e-demo-run/1",
            "task": TASK,
            "workspace_token": WS_TOKEN,
            "source": {
                "bundle": "research/evidence/x86.bignum_madd",
                "manifest_sha256": sha256_file(bundle / "MANIFEST.json"),
                "observation_sha256": sha256_file(OBSERVATION),
                "object_sha256": original_sha,
                "object_bytes": original_bytes,
            },
            "controlled_defect": facts,
            "steps": [dict(step) for step in steps],
        }
        run_path = ws / "demo-run.json"
        run_path.write_text(
            json.dumps(run_doc, indent=1, sort_keys=True) + "\n", encoding="utf-8"
        )
        run_sha = sha256_file(run_path)

        # STEP 14: record the FailureEvent through the real store API.
        outcome = {
            "type": "representation_mismatch",
            "expected": facts["original_sha256"],
            "actual": facts["modified_sha256"],
        }
        derived = failure_store.classify(outcome)
        event_body = {
            "schema": failure_store.SCHEMA_EVENT,
            "record_class": "observation",
            "recorded_at": DEMO_RECORDED_AT,
            "attempt": TASK + "/e2e-demo",
            "parent": None,
            "obligation": (
                "demonstrate invalidation and restoration of the accepted "
                "x86 bignum_madd artifact through the real evidence/admission/"
                "failure path"
            ),
            "context": (
                "x86; compiled-object; development-only end-to-end demo; "
                "boundary: no new proof and no new kernel verdict"
            ),
            "backend": "tools/evidence_dimensions.py (--check-bundle, --admit-observation)",
            "before": {
                "state": (
                    "bundle admitted and the real observation admitted 1; "
                    f"object sha256 {facts['original_sha256']}"
                )
            },
            "outcome": outcome,
            "operation": {
                "name": "re-run the real evidence tools against a one-byte-modified object copy",
                "detail": (
                    f"flipped ELF .text byte at offset {facts['offset']}: "
                    f"0x{facts['old_byte']:02x} -> 0x{facts['new_byte']:02x}"
                ),
            },
            "dependencies": [
                {
                    "obligation": "accepted evidence bundle and bound observation",
                    "description": (
                        "MANIFEST.json and the bound observation are the real "
                        "committed inputs; the modified copy is derived from them"
                    ),
                }
            ],
            "cost": {
                "wall_millis": None,
                "memory_bytes": None,
                "steps": len([step for step in steps if step["kind"] == "tool"]),
            },
            "provenance": [
                {"role": "demo-log", "path": "demo-run.json", "sha256": run_sha},
                {
                    "role": "artifact-pristine",
                    "path": "pristine/object.o",
                    "sha256": facts["original_sha256"],
                },
                {
                    "role": "artifact-modified",
                    "path": "modified/object.o",
                    "sha256": facts["modified_sha256"],
                },
                {
                    "role": "demo-script",
                    "path": str(Path(__file__).resolve()),
                    "sha256": sha256_file(Path(__file__).resolve()),
                },
                {
                    "role": "source-observation",
                    "path": str(OBSERVATION.resolve()),
                    "sha256": sha256_file(OBSERVATION),
                },
            ],
            "retention": {
                "tier": "structured",
                "artifact": "modified/object.o",
            },
            "replay": {
                "status": "artifact-retained",
                "artifacts": [
                    {"path": "modified/object.o", "sha256": facts["modified_sha256"]}
                ],
                "note": (
                    "the modified object is retained; re-run the demo to reproduce "
                    "the byte flip and the tool refusals"
                ),
            },
            "observation": {
                "status": "refused",
                "tool": "tools/evidence_dimensions.py --admit-observation",
                "exit_code": admission_refusal["exit_code"],
                "bundle_refusal": refusal_lines(
                    bundle_refusal["output"], "evidence-bundle-file-sha256-mismatch"
                ),
                "admission_refusal": refusal_lines(
                    admission_refusal["output"], "artifact:sha256-mismatch"
                ),
                "original_object_sha256": facts["original_sha256"],
                "modified_object_sha256": facts["modified_sha256"],
                "byte_offset": facts["offset"],
                "old_byte": f"0x{facts['old_byte']:02x}",
                "new_byte": f"0x{facts['new_byte']:02x}",
            },
            "epistemic": {
                "category": derived["category"],
                "logical_invalidity": derived["logical_invalidity"],
                "note": (
                    "a representation mismatch concerns the artifact bytes, not "
                    "truth; the accepted theorem about the original object is not "
                    "refuted, and the modified object was never proven"
                ),
            },
        }

        store = failure_store.FailureStore(ws / "failures", repo_root=ws)
        event_id, added = store.add_event(event_body)
        verify_problems = store.verify()
        event_ok = not verify_problems
        add(
            {
                "id": "record-failure-event",
                "description": "record the failure via the real dev/failure_store API",
                "kind": "store",
                "tool": "dev/failure_store/store.py",
                "exit_code": 0 if event_ok else 1,
                "ok": event_ok,
                "observed": (
                    f"event id {event_id} added={added}; "
                    f"store.verify problems={verify_problems}"
                ),
            }
        )
        if not event_ok:
            raise DemoFailure(
                f"failure store verify reported problems: {verify_problems}",
                _partial_log(ws, steps),
            )

        # STEP 15: restore the original bytes and re-verify with the real tools.
        shutil.copy2(pristine / "object.o", bundle / "object.o")
        restored_sha = sha256_file(bundle / "object.o")
        tool_step(
            "check-bundle-restored",
            "re-verify the restored copy (real tool, real admitted 1)",
            [
                "python3",
                "tools/evidence_dimensions.py",
                "--check-bundle",
                str(bundle),
                str(bundle / "MANIFEST.json"),
            ],
            [
                _python(),
                str(EVIDENCE_TOOL),
                "--check-bundle",
                str(bundle),
                str(bundle / "MANIFEST.json"),
            ],
            expects_pass,
        )
        tool_step(
            "admit-observation-probe-restored",
            "re-admit against the restored copy (real tool, real admitted 1)",
            [
                "python3",
                "tools/evidence_dimensions.py",
                "--admit-observation",
                str(probe),
            ],
            [
                _python(),
                str(EVIDENCE_TOOL),
                "--admit-observation",
                str(probe),
            ],
            expects_pass,
        )

        # STEP 16: assemble the final log.
        restoration_steps = [step for step in steps if step["id"].endswith("restored")]
        log = {
            "schema": "tekmerion.e2e-demo-log/1",
            "task": TASK,
            "workspace": str(ws),
            "boundary": BOUNDARY,
            "run": run_doc,
            "failure_event": {
                "id": event_id,
                "address_sha256": event_id,
                "added": added,
                "body": event_body,
                "store_verify": "ok" if event_ok else verify_problems,
            },
            "restoration": {
                "original_sha256": facts["original_sha256"],
                "restored_sha256": restored_sha,
                "restored": restored_sha == facts["original_sha256"],
                "steps": restoration_steps,
            },
            "outcome": "PASS",
        }
        return log
    except DemoFailure as failure:
        if failure.log is None:
            failure.log = _partial_log(ws, steps, facts)
        raise


def _partial_log(workspace, steps, facts=None) -> dict:
    return {
        "schema": "tekmerion.e2e-demo-log/1",
        "task": TASK,
        "workspace": str(workspace),
        "boundary": BOUNDARY,
        "run": {
            "schema": "tekmerion.e2e-demo-run/1",
            "task": TASK,
            "workspace_token": WS_TOKEN,
            "controlled_defect": facts,
            "steps": [dict(step) for step in steps],
        },
        "outcome": "FAIL",
    }


def _run_kernel(workspace, with_kernel: bool, kernel_timeout: int) -> dict:
    """Optionally run the real sealed capture against the modified object.

    The whole call is wrapped in ``tools/cap.sh ... 3G`` so it can never take the
    host down; the real ``tools/sealed_capture.sh`` also caps its own children.
    A refusal (non-zero exit) is the expected outcome.
    """
    if not with_kernel:
        return {
            "ok": True,
            "exit_code": None,
            "output": "",
            "observed": "skipped (pass --with-kernel to run the real kernel re-check)",
        }
    ws = Path(workspace)
    modified = ws / "modified" / "object.o"
    workdir = ws / "kernel"
    display_argv = [
        "tools/cap.sh",
        "--timeout",
        str(kernel_timeout),
        KERNEL_CAP,
        "--",
        "tools/sealed_capture.sh",
        "--task",
        TASK,
        "--arch",
        "x86",
        "--statement",
        str(STATEMENT.relative_to(REPO_ROOT)),
        "--library-dir",
        str(LIBRARY_DIR),
        "--answer",
        str(ANSWER.relative_to(REPO_ROOT)),
        "--object",
        str(modified),
        "--cap",
        KERNEL_CAP,
        "--timeout",
        str(kernel_timeout),
        "--workdir",
        str(workdir),
    ]
    real_argv = [
        str(CAP_TOOL),
        "--timeout",
        str(kernel_timeout),
        KERNEL_CAP,
        "--",
        str(SEALED_CAPTURE),
        "--task",
        TASK,
        "--arch",
        "x86",
        "--statement",
        str(STATEMENT),
        "--library-dir",
        str(LIBRARY_DIR),
        "--answer",
        str(ANSWER),
        "--object",
        str(modified),
        "--cap",
        KERNEL_CAP,
        "--timeout",
        str(kernel_timeout),
        "--workdir",
        str(workdir),
    ]
    result = run_command(display_argv, real_argv)
    output = result["output"]
    refused_markers = (
        "sealed: REFUSED",
        "sealed: refused",
        "COMPILE FAILED",
        "LINK FAILED",
        "===TACTIC EXCEPTION===",
    )
    refused = result["exit_code"] != 0 and any(m in output for m in refused_markers)
    tail = "\n".join(output.strip().splitlines()[-8:])
    return {
        "ok": refused,
        "exit_code": result["exit_code"],
        "output": tail + ("\n" if tail else ""),
        "observed": (
            f"exit={result['exit_code']} refused={refused} (cap {KERNEL_CAP}, "
            f"timeout {kernel_timeout}s)"
        ),
    }


# ---------------------------------------------------------------------------
# Audit trail and CLI
# ---------------------------------------------------------------------------


def _print_audit(log: dict) -> None:
    print("=" * 78)
    print("Tekmerion end-to-end evidence lifecycle demonstration (development only)")
    print("=" * 78)
    print(f"task:      {log.get('task')}")
    print(f"workspace: {log.get('workspace')}")
    print(f"boundary:  {log.get('boundary')}")
    print()
    run = log.get("run", {})
    defect = run.get("controlled_defect") or {}
    if defect:
        print("controlled defect (real byte change):")
        print(
            f"  {defect['path']} {defect['section']} offset {defect['offset']}: "
            f"0x{defect['old_byte']:02x} -> 0x{defect['new_byte']:02x}"
        )
        print(f"  object sha256 {defect['original_sha256']} -> {defect['modified_sha256']}")
        print()
    print("steps:")
    for step in run.get("steps", []):
        status = "ok" if step.get("ok") else "FAIL"
        code = step.get("exit_code")
        code_text = "-" if code is None else str(code)
        print(
            f"  [{status:>4}] {step.get('id'):<34} rc={code_text:<4} "
            f"{step.get('tool', '')}"
        )
        observed = step.get("observed")
        if observed:
            print(f"         {observed}")
    event = log.get("failure_event") or {}
    if event:
        body = event.get("body", {})
        outcome = body.get("outcome", {})
        print()
        print("failure event (real dev/failure_store):")
        print(f"  id:        {event.get('id')}")
        print(f"  outcome:   {outcome.get('type')}")
        print(f"  expected:  {outcome.get('expected')}")
        print(f"  actual:    {outcome.get('actual')}")
        print(f"  category:  {body.get('epistemic', {}).get('category')}")
        print(f"  provenance roles: {[p['role'] for p in body.get('provenance', [])]}")
        print(f"  store.verify: {event.get('store_verify')}")
    restoration = log.get("restoration") or {}
    if restoration:
        print()
        print("restoration (real tools, real bytes):")
        print(f"  restored object sha256: {restoration.get('restored_sha256')}")
        print(f"  matches original:       {restoration.get('restored')}")
        for step in restoration.get("steps", []):
            status = "ok" if step.get("ok") else "FAIL"
            print(f"  [{status:>4}] {step.get('id')} rc={step.get('exit_code')}")
    print()
    print(f"OUTCOME: {log.get('outcome')}")


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(
        description="End-to-end evidence lifecycle demo (development only)."
    )
    parser.add_argument(
        "--workspace",
        default=None,
        help="use this empty directory as the workspace (default: a fresh temp dir)",
    )
    parser.add_argument(
        "--with-kernel",
        action="store_true",
        help="also run the real sealed_capture kernel re-check under cap.sh 3G",
    )
    parser.add_argument(
        "--kernel-timeout",
        type=int,
        default=KERNEL_TIMEOUT,
        help="timeout seconds for the optional kernel re-check (default 2400)",
    )
    parser.add_argument(
        "--log",
        default=None,
        help="also write demo-log.json to this path",
    )
    parser.add_argument(
        "--clean",
        action="store_true",
        help="remove the temporary workspace on success",
    )
    args = parser.parse_args(argv)

    if args.workspace:
        ws = Path(args.workspace)
        if ws.exists() and any(ws.iterdir()):
            print(f"workspace is not empty: {ws}", file=sys.stderr)
            return 2
        ws.mkdir(parents=True, exist_ok=True)
        temporary = False
    else:
        ws = Path(tempfile.mkdtemp(prefix="tekmerion-e2e-"))
        temporary = True

    code = 0
    try:
        log = run_demo(ws, with_kernel=args.with_kernel, kernel_timeout=args.kernel_timeout)
    except DemoFailure as failure:
        log = failure.log or _partial_log(ws, [])
        log["error"] = str(failure)
        code = 1
        print(f"DEMO FAILED: {failure}", file=sys.stderr)

    _print_audit(log)

    log_path = ws / "demo-log.json"
    log_path.write_text(
        json.dumps(log, indent=1, sort_keys=True) + "\n", encoding="utf-8"
    )
    print()
    print(f"demo-log.json: {log_path}")
    if args.log:
        Path(args.log).write_text(log_path.read_text(encoding="utf-8"), encoding="utf-8")
        print(f"demo-log.json copy: {args.log}")

    if temporary and args.clean:
        shutil.rmtree(ws, ignore_errors=True)
        print("workspace removed (--clean)")

    return code


if __name__ == "__main__":
    sys.exit(main())
