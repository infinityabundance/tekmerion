#!/usr/bin/env python3
"""Re-adjudicate accepted tasks and write contemporaneously bound observations.

For each task the driver:

1. refuses unless the task is `official_accepted`, has an independent artifact
   binding and an independently derived expected-statement digest, and the
   current emitter reproduces the audited answer byte-for-byte;
2. extracts the specification statement from the benchmark problem set into the
   observation directory and copies the answer bytes that will be fed;
3. runs the *real* capture path -- `tools/sealed_capture.sh`, which compiles the
   sealed HOL unit, runs `target/debug/adjudicate` and writes
   `verdict.transcript` -- with the 16 G cap, one task at a time;
4. binds, at adjudication time, the artifact, statement, answer, ISA semantics,
   dependency closure, frozen target manifest, the exact engine binaries used,
   the HOL entry/library/script digests actually loaded, and the transcript
   digests;
5. recomputes `K_proof` and `K_observation` with `tools/evidence_dimensions.py`
   and writes one `bound-observation/v1` record per task;
6. runs the production admission path
   (`tools/evidence_dimensions.py --admit-observation RECORD`) and records its
   exit status.

The driver never runs two captures at once, never runs a capture in the
foreground of a shell pipeline without a cap, and refuses to start when
available memory is below three times the cap.  A refusal is recorded as a
refusal; it is never dressed up as an admission.

Usage:
    tools/re_adjudicate.py --sample
    tools/re_adjudicate.py --tasks arm.bignum_add.BIGNUM_ADD_CORRECT ...
    tools/re_adjudicate.py --tasks-file tasks.txt [--limit N]
    tools/re_adjudicate.py --admit-only [--out-dir DIR]

Options:
    --out-dir DIR   where the observation records are written
                    (default research/axis-a/observations)
    --cap MEM       per-process cap passed to sealed_capture.sh (default 16G)
    --timeout SECS  per-capture timeout (default 1800)
    --force         re-capture even when an admitted record exists
    --admit-only    do not capture; re-run admission on every existing record
"""

from __future__ import annotations

import argparse
import datetime
import gzip
import hashlib
import json
import os
import re
import shlex
import shutil
import subprocess
import sys

TOOLS = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(TOOLS)
sys.path.insert(0, TOOLS)

import attempt_ledger as al  # noqa: E402
import current_evidence  # noqa: E402
import evidence_dimensions as ed  # noqa: E402

SAMPLE = [
    "arm.bignum_add.BIGNUM_ADD_CORRECT",
    "arm.bignum_madd.BIGNUM_MADD_CORRECT",
    "arm.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT",
    "x86.bignum_add.BIGNUM_ADD_CORRECT",
    "x86.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT",
]

PROBLEMS = os.path.join(ROOT, ".bench", "problems.json")
LIBRARY_DIR = os.path.join(ROOT, ".bench", "xcii34", "gen")
HOL = os.path.join(ROOT, ".bench", "hol-light-stamp3")
S2N = os.path.join(ROOT, ".bench", "s2n-bignum")
CAPTURE_WORK = os.path.join(ROOT, ".bench", "x364", "capture")
CAPTURE = os.path.join(TOOLS, "sealed_capture.sh")
ADJUDICATOR = os.path.join(ROOT, "target", "debug", "adjudicate")
PEAK_RE = re.compile(
    r"cap\.sh: group=\S+ rc=\S+ sampled_group_peak_rss_kb=(\d+) "
    r"max_process_vmhwm_kb=(\d+)"
)
# Historical capture logs printed `sealed: ADMITTED:` on success; from
# T11.105.1 a kernel verdict prints `sealed: CHECKED:`.  Accept both.
ADMITTED_LINE = "sealed: ADMITTED:"
CHECKED_LINE = "sealed: CHECKED:"


def has_verdict_line(capture_log: str) -> bool:
    """True when the capture log carries a successful kernel-verdict line."""
    return ADMITTED_LINE in capture_log or CHECKED_LINE in capture_log

# Targets whose specification statement names a mathematical constant that the
# frozen prelude does not define.  The constant is an approved general
# definition (not a helper theorem and not the target's proof), compiled once
# into the approved library directory and opened explicitly for these tasks.
HELPER_MODULE = {
    "arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT": "x25_bignum_defs",
    "arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT": "x25_bignum_defs",
    "x86.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT": "x25_bignum_defs",
    "x86.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT": "x25_bignum_defs",
}


def rel(path: str) -> str:
    """Repository-relative path when the file lives under the root."""
    absolute = os.path.abspath(path)
    if absolute == ROOT or absolute.startswith(ROOT + os.sep):
        return os.path.relpath(absolute, ROOT)
    return absolute


def sha256_file(path: str) -> str:
    return ed.file_sha256(path)


def entry(path: str, **extra) -> dict:
    """A `{path, bytes, sha256, present}` artifact record."""
    return {
        "path": rel(path),
        "bytes": os.path.getsize(path),
        "sha256": sha256_file(path),
        "present": True,
        **extra,
    }


def free_g() -> tuple[str, int | None]:
    out = subprocess.run(
        ["free", "-g"], capture_output=True, text=True, check=False
    ).stdout
    available = None
    for line in out.splitlines():
        if line.startswith("Mem:"):
            fields = line.split()
            if len(fields) >= 7:
                try:
                    available = int(fields[6])
                except ValueError:
                    available = None
    return out.strip(), available


def cap_gb(cap: str) -> int:
    value = cap.strip().upper()
    if value.endswith("G"):
        return int(value[:-1])
    if value.endswith("M"):
        return max(1, int(value[:-1]) // 1024)
    return int(value)


def slug(task: str) -> str:
    return task.replace(".", "__")


def load_inputs():
    coverage = {}
    with open(
        os.path.join(ROOT, "research", "axis-a", "coverage.csv"),
        encoding="utf-8",
        newline="",
    ) as handle:
        for row in ed.csv.DictReader(handle):
            coverage[row["task"]] = row
    audit_doc = ed.load_json(ed.AUDIT)
    audit = {row["task"]: row for row in audit_doc["tasks"]}
    replay_base = ed.load_json(ed.REPLAY)
    resolved, _events, rejections = current_evidence.resolve(replay_base)
    if rejections:
        raise SystemExit(
            "re_adjudicate: current-evidence resolver rejected "
            + ", ".join(rejections[:5])
        )
    artifacts = ed.load_csv_map(ed.ARTIFACTS)
    expected = ed.load_csv_map(ed.EXPECTED_STATEMENTS)
    emission = ed.load_csv_map(ed.CURRENT_EMISSION)
    with open(ed.FROZEN, "rb") as handle:
        frozen = json.loads(handle.read())
    return coverage, audit, resolved, artifacts, expected, emission, frozen


def emit_answer(task: str, arch: str, out_path: str, log_path: str, emission_row: dict):
    """Emit with the exact command the committed emission record names.

    `current-emission.csv` records the command that produced the audited bytes,
    including `--spent --spent-manifest ...` for held-out tasks.  Reconstructing
    the command from the task name would use the wrong path for those tasks, so
    the recorded command is used structurally; only `--out` is redirected.
    """
    recorded = (emission_row.get("command") or "").strip()
    command = None
    if recorded:
        argv = shlex.split(recorded)
        name = os.path.basename(argv[0]) if argv else ""
        if name not in ("emit", "emit_x86"):
            raise ValueError(f"unrecognised emitter command: {recorded}")
        if "--task" not in argv or argv[argv.index("--task") + 1] != task:
            raise ValueError(f"recorded command names a different task: {recorded}")
        if "--mode" not in argv or argv[argv.index("--mode") + 1] != "answer":
            raise ValueError(f"recorded command is not an answer emission: {recorded}")
        command = list(argv)
    if command is None:
        command = [ed.EMITTER[arch], "--task", task, "--mode", "answer"]
    if "--out" in command:
        command[command.index("--out") + 1] = out_path
    else:
        command += ["--out", out_path]
    with open(log_path, "w", encoding="utf-8") as log:
        log.write("$ " + " ".join(command) + "\n")
        log.flush()
        completed = subprocess.run(
            command, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT, check=False
        )
    return completed.returncode, command


def copy_statement(task: str, out_path: str):
    with open(PROBLEMS, "r", encoding="utf-8") as handle:
        problems = json.load(handle)
    record = problems.get(task)
    if not isinstance(record, dict) or "query" not in record:
        raise ValueError(f"no query field for {task}")
    with open(out_path, "w", encoding="utf-8") as handle:
        handle.write(record["query"])


def write_refusal(obs_dir: str, payload: dict):
    path = os.path.join(obs_dir, "refusal.json")
    with open(path, "w", encoding="utf-8") as handle:
        json.dump(payload, handle, indent=1, sort_keys=True)
        handle.write("\n")
    return path


def read_refusal(obs_dir: str):
    path = os.path.join(obs_dir, "refusal.json")
    if not os.path.isfile(path):
        return None
    try:
        with open(path, "r", encoding="utf-8") as handle:
            return json.load(handle)
    except (OSError, json.JSONDecodeError):
        return None


def exec_ctor_from_manifest(workdir: str):
    path = os.path.join(workdir, "manifest.txt")
    if not os.path.isfile(path):
        return None
    with open(path, "r", encoding="utf-8", errors="replace") as handle:
        for line in handle:
            if line.startswith("exec_ctor="):
                return line.split("=", 1)[1].strip()
    return None


def persist_attempt_evidence(
    obs_dir: str,
    workdir: str,
    *,
    require_valid: bool = False,
    expected_outcome: str | None = None,
):
    """Preserve the kernel attempt ledger and every attempt transcript.

    Returns `(record, problems)`.  The committed copy is the ledger JSON plus
    one gzipped transcript per attempt, so a failed attempt is never silently
    discarded.
    """
    ledger_path = os.path.join(workdir, "attempt-ledger.json")
    if not os.path.isfile(ledger_path):
        return None, [f"attempt-ledger-missing:{ledger_path}"]
    ledger, problems = al.validate_ledger_file(
        ledger_path,
        base_dir=workdir,
        require_transcripts=require_valid,
        expected_outcome=expected_outcome,
    )
    if problems and require_valid:
        return None, problems
    try:
        shutil.copyfile(ledger_path, os.path.join(obs_dir, "attempt-ledger.json"))
    except OSError as exc:
        return None, [f"attempt-ledger-copy-failed:{exc}"]
    dest_ledger = os.path.join(obs_dir, "attempt-ledger.json")
    raw_attempts = []
    if isinstance(ledger, dict) and isinstance(ledger.get("attempts"), list):
        raw_attempts = ledger["attempts"]
    attempts_out = []
    for attempt in raw_attempts:
        if not isinstance(attempt, dict):
            continue
        index = attempt.get("attempt_index")
        src = str(attempt.get("transcript") or "")
        if src and not os.path.isabs(src):
            src = os.path.join(workdir, src)
        transcript_record = None
        if src and os.path.isfile(src):
            with open(src, "rb") as handle:
                raw = handle.read()
            dst = os.path.join(obs_dir, f"attempt-{index}.transcript.gz")
            with open(dst, "wb") as handle:
                handle.write(gzip.compress(raw, 9))
            transcript_record = {
                "path": rel(dst),
                "encoding": "gzip",
                "bytes": len(raw),
                "sha256": hashlib.sha256(raw).hexdigest(),
            }
        attempts_out.append(
            {
                "attempt_index": index,
                "constructor": attempt.get("constructor"),
                "default_constructor": attempt.get("default_constructor"),
                "explicit_constructor": attempt.get("explicit_constructor"),
                "switch_kind": attempt.get("switch_kind"),
                "automatic_retry": attempt.get("automatic_retry"),
                "manual_switch": attempt.get("manual_switch"),
                "hand_choice": attempt.get("hand_choice"),
                "hand_choice_kind": attempt.get("hand_choice_kind"),
                "status": attempt.get("status"),
                "kernel_rc": attempt.get("kernel_rc"),
                "adjudicator_rc": attempt.get("adjudicator_rc"),
                "reason": attempt.get("reason"),
                "transcript": transcript_record
                if transcript_record is not None
                else {
                    "unavailable": True,
                    "recorded_sha256": attempt.get("transcript_sha256"),
                },
            }
        )
    record = {
        "path": rel(dest_ledger),
        "bytes": os.path.getsize(dest_ledger),
        "sha256": sha256_file(dest_ledger),
        "hand_choice_count": (
            ledger.get("hand_choice_count") if isinstance(ledger, dict) else None
        ),
        "attempts": attempts_out,
    }
    return record, problems


def persist_capture_evidence(obs_dir: str, workdir: str, capture_log_path: str):
    """Keep a refusal's transcript and log, gzipped, for the record."""
    transcript_record = None
    transcript_path = os.path.join(workdir, "verdict.transcript")
    if os.path.isfile(transcript_path):
        with open(transcript_path, "rb") as handle:
            raw = handle.read()
        record_path = os.path.join(obs_dir, "verdict.transcript.gz")
        with open(record_path, "wb") as handle:
            handle.write(gzip.compress(raw, 9))
        transcript_record = {
            "path": rel(record_path),
            "encoding": "gzip",
            "bytes": len(raw),
            "sha256": hashlib.sha256(raw).hexdigest(),
        }
    persist_attempt_evidence(obs_dir, workdir)
    if os.path.isfile(capture_log_path):
        with open(capture_log_path, "rb") as handle:
            log = handle.read()
        with open(capture_log_path + ".gz", "wb") as handle:
            handle.write(gzip.compress(log, 9))
        os.remove(capture_log_path)
    return transcript_record


def peek_observation(path: str):
    if not os.path.isfile(path):
        return None
    try:
        with open(path, "r", encoding="utf-8") as handle:
            return json.load(handle)
    except (OSError, json.JSONDecodeError):
        return None


def admit(path: str):
    command = [
        sys.executable,
        os.path.join(TOOLS, "evidence_dimensions.py"),
        "--admit-observation",
        path,
    ]
    completed = subprocess.run(
        command, cwd=ROOT, capture_output=True, text=True, check=False
    )
    return completed.returncode, completed.stdout + completed.stderr


def load_exec_ctor(workdir: str, capture_log: str, require_ledger: bool = False):
    ledger_path = os.path.join(workdir, "attempt-ledger.json")
    if os.path.isfile(ledger_path):
        ledger, problems = al.validate_ledger_file(
            ledger_path, base_dir=workdir, require_transcripts=True
        )
        if problems:
            raise ValueError("attempt-ledger-invalid:" + ";".join(problems[:3]))
        attempts = ledger["attempts"]
        last = attempts[-1]
        return {
            "exec_ctor": last["constructor"],
            "exec_ctor_retried": bool(last["automatic_retry"]),
            "exec_ctor_attempts": len(attempts),
            "exec_ctor_switch_kind": last["switch_kind"],
            "exec_ctor_automatic_retry": any(
                item.get("automatic_retry") for item in attempts
            ),
            "exec_ctor_manual_switch": any(
                item.get("manual_switch") for item in attempts
            ),
            "exec_ctor_hand_choice": any(
                item.get("hand_choice") for item in attempts
            ),
            "exec_ctor_hand_choice_count": ledger.get("hand_choice_count", 0),
            "attempt_ledger": rel(ledger_path),
            "attempt_ledger_sha256": sha256_file(ledger_path),
        }
    if require_ledger:
        raise ValueError(f"attempt-ledger-missing:{ledger_path}")
    # Historical captures predate the attempt ledger; keep their parser as a
    # fallback for forensic rebuilds, but new captures must carry the ledger.
    ctor = exec_ctor_from_manifest(workdir)
    retried = 0
    attempts = 1
    for match in re.findall(r"===EXEC CTOR=== ctor=(\S+) retried=(\d+)", capture_log):
        ctor, retried = match[0], int(match[1])
        attempts = 1 + retried
    return {"exec_ctor": ctor, "exec_ctor_retried": bool(retried), "exec_ctor_attempts": attempts}


def capture_task(task: str, args, inputs, out_dir: str) -> dict:
    coverage, audit, replay, artifacts, expected, emission, frozen = inputs
    arch = task.split(".", 1)[0]
    obs_dir = os.path.join(out_dir, slug(task))
    os.makedirs(obs_dir, exist_ok=True)
    observation_path = os.path.join(obs_dir, "observation.json")

    def refuse(reason: str, **extra) -> dict:
        print(f"  refuse {task}: {reason}")
        payload = {
            "task": task,
            "status": "refused",
            "reason": reason,
            "observation": rel(observation_path) if os.path.exists(observation_path) else None,
            **extra,
        }
        write_refusal(obs_dir, payload)
        return payload

    if task not in coverage or coverage[task].get("status") != "official_accepted":
        return refuse("not-official-accepted")
    if task not in artifacts:
        return refuse("no-artifact-binding")
    if task not in expected or not ed.is_hex64(
        expected[task].get("expected_statement_sha256", "")
    ):
        return refuse("no-expected-statement-digest")
    source = expected[task].get("statement_source", "")
    if not source.startswith(".bench/problems.json#"):
        return refuse(f"unsupported-statement-source:{source}")
    if task not in audit or not ed.is_hex64(audit[task].get("answer_sha256", "")):
        return refuse("no-audited-answer-identity")
    if arch not in ("arm", "x86"):
        return refuse(f"unsupported-arch:{arch}")
    replay_row = replay.get(task)
    if not replay_row or replay_row.get("status") != "PASS":
        return refuse("no-dependency-closed-replay-row")
    if replay_row.get("axiom_mask_ids") != ed.FOUNDATIONAL_MASK:
        return refuse(f"replay-mask:{replay_row.get('axiom_mask_ids')!r}")
    if replay_row.get("nhyps") != 0 or replay_row.get("nfrees") != 0:
        return refuse("replay-not-hypothesis-free")

    artifact_path = os.path.join(ROOT, artifacts[task]["object_path"])
    if not os.path.isfile(artifact_path):
        return refuse(f"artifact-missing:{artifacts[task]['object_path']}")
    artifact_sha = sha256_file(artifact_path)
    if artifact_sha != artifacts[task]["object_sha256"].strip().lower():
        return refuse(
            "artifact-sha256-mismatch:"
            f"recorded={artifacts[task]['object_sha256']}:actual={artifact_sha}"
        )

    # The certificate is the audited answer, byte for byte, unless the caller
    # explicitly asks to re-adjudicate the *current* emission for the
    # current-artifact claim.  A different emission is never silently
    # substituted: the census must already record it as a reproducible-but
    # different emission (`matches = no`), and the historical audited answer
    # and replay row are left untouched.
    emitted_path = os.path.join(obs_dir, "emitted.answer")
    try:
        emit_rc, emit_command = emit_answer(
            task,
            arch,
            emitted_path,
            os.path.join(obs_dir, "emit.log"),
            emission.get(task, {}),
        )
    except ValueError as exc:
        return refuse(f"emitter-command-unusable:{exc}")
    if emit_rc != 0:
        return refuse(f"emitter-refused:rc={emit_rc}")
    answer_sha = sha256_file(emitted_path)
    audited = audit[task]["answer_sha256"].strip().lower()
    certificate_origin = "audited"
    certificate_supersedes = None
    if answer_sha != audited:
        if not getattr(args, "current_artifact", False):
            return refuse(
                f"emitted-answer-differs-from-audit:emitted={answer_sha}:audit={audited}"
            )
        census = emission.get(task, {})
        census_marks = (census.get("matches") or "").strip()
        census_emitted = (census.get("emitted_sha256") or "").strip().lower()
        census_audit = (census.get("audit_sha256") or "").strip().lower()
        if census_marks != "no":
            return refuse(
                "emitted-answer-differs-without-different-emission-census:"
                f"census-matches={census_marks!r}:emitted={answer_sha}:audit={audited}"
            )
        if census_emitted != answer_sha:
            return refuse(
                "current-emission-disagrees-with-census:"
                f"live={answer_sha}:census={census_emitted}"
            )
        if census_audit != audited:
            return refuse(
                "census-audit-disagrees-with-audit:"
                f"census={census_audit}:audit={audited}"
            )
        certificate_origin = "current-emission"
        certificate_supersedes = {
            "historical_audit_answer_sha256": audited,
            "current_emission_sha256": answer_sha,
            "emission_row_matches": census_marks,
            "claim": "E11.60.1-current-artifact",
            "reason": (
                "the audited certificate is not reproduced by the current "
                "emitter; the current emission was re-adjudicated against the "
                "same approved statement and object, and supersedes only for "
                "the current-artifact claim"
            ),
        }
    replay_answer = (replay_row.get("answer_sha256") or "").strip().lower()
    if replay_answer and replay_answer != audited:
        return refuse(
            f"replay-answer-differs-from-audit:replay={replay_answer}:audit={audited}"
        )

    answer_path = os.path.join(obs_dir, "answer.fed")
    shutil.copyfile(emitted_path, answer_path)
    if sha256_file(answer_path) != answer_sha:
        return refuse("answer-copy-changed-bytes")

    statement_path = os.path.join(obs_dir, "statement.txt")
    try:
        copy_statement(task, statement_path)
    except (OSError, ValueError) as exc:
        return refuse(f"statement-extraction-failed:{exc}")

    statement_sha = sha256_file(statement_path)
    expected_sha = expected[task]["expected_statement_sha256"].strip().lower()

    # Memory rule: never start a proof when the host has less than 3x the cap.
    free_text, available_g = free_g()
    if available_g is None:
        return refuse("free-g-unreadable")
    if available_g < 3 * cap_gb(args.cap):
        return refuse(
            f"insufficient-memory:available={available_g}G:cap={args.cap}:need>={3 * cap_gb(args.cap)}G"
        )

    workdir = os.path.join(CAPTURE_WORK, slug(task))
    if os.path.isdir(workdir):
        shutil.rmtree(workdir)
    os.makedirs(workdir, exist_ok=True)

    capture_command = [
        CAPTURE,
        "--task",
        task,
        "--arch",
        arch,
        "--statement",
        statement_path,
        "--library-dir",
        LIBRARY_DIR,
        "--answer",
        answer_path,
        "--cap",
        args.cap,
        "--timeout",
        str(args.timeout),
        "--workdir",
        workdir,
    ]
    extra_module = HELPER_MODULE.get(task)
    if extra_module:
        capture_command += ["--extra-module", extra_module]
    capture_log_path = os.path.join(obs_dir, "capture.log")
    print("  $ " + " ".join(capture_command))
    with open(capture_log_path, "w", encoding="utf-8") as log:
        log.write("$ " + " ".join(capture_command) + "\n")
        log.flush()
        try:
            completed = subprocess.run(
                capture_command,
                cwd=ROOT,
                stdout=log,
                stderr=subprocess.STDOUT,
                timeout=args.timeout + 300,
                check=False,
            )
            capture_rc = completed.returncode
        except subprocess.TimeoutExpired:
            capture_rc = None
    if capture_rc != 0:
        tail = ""
        try:
            with open(capture_log_path, "r", encoding="utf-8", errors="replace") as h:
                tail = " | ".join(h.read().strip().splitlines()[-3:])
        except OSError:
            pass
        transcript_record = persist_capture_evidence(
            obs_dir, workdir, capture_log_path
        )
        return refuse(
            f"capture-refused:rc={capture_rc}:{tail}",
            **({"refusal_transcript": transcript_record} if transcript_record else {}),
        )
    with open(capture_log_path, "r", encoding="utf-8", errors="replace") as handle:
        capture_log = handle.read()
    if not has_verdict_line(capture_log):
        persist_capture_evidence(obs_dir, workdir, capture_log_path)
        return refuse("capture-log-without-admission-line")
    ledger_path = os.path.join(workdir, "attempt-ledger.json")
    if not os.path.isfile(ledger_path):
        persist_capture_evidence(obs_dir, workdir, capture_log_path)
        return refuse("capture-wrote-no-attempt-ledger")
    ledger_doc, ledger_problems = al.validate_ledger_file(
        ledger_path,
        base_dir=workdir,
        require_transcripts=True,
        expected_outcome="checked",
    )
    if ledger_problems:
        persist_capture_evidence(obs_dir, workdir, capture_log_path)
        return refuse("attempt-ledger-invalid:" + ";".join(ledger_problems[:3]))
    with open(capture_log_path + ".gz", "wb") as handle:
        handle.write(gzip.compress(capture_log.encode("utf-8"), 9))
    os.remove(capture_log_path)

    transcript_path = os.path.join(workdir, "verdict.transcript")
    if not os.path.isfile(transcript_path):
        return refuse("capture-wrote-no-transcript")
    with open(transcript_path, "rb") as handle:
        transcript_raw = handle.read()
    transcript_text = transcript_raw.decode("utf-8", "replace")
    transcript_sha = hashlib.sha256(transcript_raw).hexdigest()
    # Persist the transcript before any further check, so a refusal still has
    # its actual execution record next to it.
    transcript_record_path = os.path.join(obs_dir, "verdict.transcript.gz")
    with open(transcript_record_path, "wb") as handle:
        handle.write(gzip.compress(transcript_raw, 9))
    verdict_line = ed.parse_verdict_line(transcript_text)
    if verdict_line is None:
        return refuse("transcript-without-verdict-line")
    if verdict_line.get("status") != "checked":
        return refuse(f"verdict-status:{verdict_line.get('status')!r}")
    if verdict_line.get("conclusion_sha256", "").lower() != expected_sha:
        return refuse(
            "verdict-conclusion-mismatch:"
            f"transcript={verdict_line.get('conclusion_sha256')}:expected={expected_sha}"
        )
    if verdict_line.get("object_sha256", "").lower() != artifact_sha:
        return refuse(
            "verdict-object-mismatch:"
            f"transcript={verdict_line.get('object_sha256')}:artifact={artifact_sha}"
        )
    if verdict_line.get("hyp") != "0" or verdict_line.get("frees") != "0":
        return refuse(
            f"verdict-not-closed:hyp={verdict_line.get('hyp')}:frees={verdict_line.get('frees')}"
        )
    if verdict_line.get("axiom_mask") != "1,2,3":
        return refuse(f"verdict-mask:{verdict_line.get('axiom_mask')}")
    if verdict_line.get("theorem") != task.rsplit(".", 1)[-1]:
        return refuse(f"verdict-theorem:{verdict_line.get('theorem')}")

    peaks = PEAK_RE.findall(capture_log)
    peak = (
        {
            "sampled_group_peak_rss_kb": int(peaks[-1][0]),
            "max_process_vmhwm_kb": int(peaks[-1][1]),
        }
        if peaks
        else None
    )

    # Persist the generated kernel script next to the record; `.bench/` scratch
    # itself is not durable.
    run_dir = os.path.join(obs_dir, "run")
    os.makedirs(run_dir, exist_ok=True)
    for name in (
        "sealed.ml",
        "sealed.mli",
        "setup.stub",
        "manifest.txt",
        "sealed.attempt1.ml",
        "manifest.attempt1.txt",
        "sealed.attempt2.ml",
        "manifest.attempt2.txt",
    ):
        source = os.path.join(workdir, name)
        if os.path.isfile(source):
            shutil.copyfile(source, os.path.join(run_dir, name))
    attempt_evidence, attempt_problems = persist_attempt_evidence(
        obs_dir,
        workdir,
        require_valid=True,
        expected_outcome="checked",
    )
    if attempt_problems:
        return refuse("attempt-evidence-invalid:" + ";".join(attempt_problems[:3]))

    # ---------------------------------------------------------------- engine
    engine_binaries = [
        entry(ADJUDICATOR, name="adjudicate", role="verdict-adjudicator"),
        entry(
            os.path.join(HOL, "_opam", "bin", "ocamlc"),
            name="ocamlc",
            role="unit-typechecker",
        ),
        entry(
            os.path.join(HOL, "_opam", "bin", "ocamlopt.byte"),
            name="ocamlopt.byte",
            role="kernel-compiler",
        ),
        entry(
            os.path.join(HOL, "_opam", "bin", "ocamlfind"),
            name="ocamlfind",
            role="linker-driver",
        ),
        entry(os.path.join(workdir, "sealed.exe"), name="sealed", role="kernel-runner"),
        entry(os.path.join(TOOLS, "cap.sh"), name="cap.sh", role="resource-wrapper"),
    ]
    cargo_lock = entry(os.path.join(ROOT, "Cargo.lock"))
    engine_doc = {
        "engine_binaries": engine_binaries,
        "cargo_lock": cargo_lock,
        "dependency_closure": frozen.get("dependency_closure") or [],
    }
    engine_sha = current_evidence.engine_identity_from_doc(engine_doc)
    if not ed.is_hex64(engine_sha or ""):
        return refuse("engine-identity-unavailable")
    # The capture driver orchestrates; it is not part of the proof-computing
    # engine.  Record it as provenance so a driver fix cannot invalidate a proof
    # about the same adjudicator, compilers, kernel runner and HOL units.
    driver = entry(CAPTURE, name="sealed_capture", role="capture-driver", in_identity=False)
    driver["sha256_at_capture"] = driver["sha256"]
    driver["sha256_current"] = sha256_file(CAPTURE)

    # T11.61.2: preserve the exact constructor identities this capture ran.  The
    # emitter is construction provenance like the driver: it answers what was
    # run, not what makes the theorem true, so it is recorded outside the engine
    # identity and outside K_construction.
    emitter_path = emit_command[0]
    if not os.path.isabs(emitter_path):
        emitter_path = os.path.join(ROOT, emitter_path)
    emitter_record = (
        entry(emitter_path, name=os.path.basename(emitter_path), role="answer-emitter")
        if os.path.isfile(emitter_path)
        else {
            "path": rel(emitter_path),
            "present": False,
            "name": os.path.basename(emitter_path),
            "role": "answer-emitter",
        }
    )

    # T11.61.2: the authoritative adjudication event must bind the certificate
    # digest the adjudicator consumed, alongside the statement, object, task and
    # adjudicator identity.  The event is the capture log written above; its
    # gzip bytes are hashed by the record and re-hashed at admission.
    capture_log_record_path = capture_log_path + ".gz"
    adjudication_entry, adjudication_problems = ed.adjudication_event_entry(
        rel(capture_log_record_path),
        capture_log,
        task=task,
        certificate_sha=answer_sha,
        statement_sha=expected_sha,
        artifact_sha=artifact_sha,
        statement_file_sha=statement_sha,
        adjudicator_sha=engine_binaries[0]["sha256"],
    )
    if adjudication_problems:
        return refuse(
            "adjudication-event-mismatch:"
            + "; ".join(adjudication_problems[:3])
        )

    # ---------------------------------------------------------------- kernel
    def hol_entry(*parts, **extra):
        return entry(os.path.join(HOL, *parts), **extra)

    arch = task.split(".", 1)[0]
    hol = {
        "entry_point": hol_entry("hol.sh", name="hol.sh"),
        "library": [
            hol_entry("hol_lib.cmxa", name="hol_lib.cmxa"),
            entry(os.path.join(LIBRARY_DIR, "x25_defs.cmx"), name="x25_defs.cmx"),
            entry(os.path.join(LIBRARY_DIR, "x25_defs.cmi"), name="x25_defs.cmi"),
            entry(os.path.join(LIBRARY_DIR, "x25_defs.ml"), name="x25_defs.ml"),
            entry(
                os.path.join(LIBRARY_DIR, f"x25_prelude_{arch}.cmx"),
                name=f"x25_prelude_{arch}.cmx",
            ),
            entry(
                os.path.join(LIBRARY_DIR, f"x25_prelude_{arch}.cmi"),
                name=f"x25_prelude_{arch}.cmi",
            ),
            entry(
                os.path.join(LIBRARY_DIR, f"x25_prelude_{arch}.ml"),
                name=f"x25_prelude_{arch}.ml",
            ),
        ],
    }
    if extra_module:
        for extension in ("cmx", "cmi", "ml"):
            helper_path = os.path.join(LIBRARY_DIR, f"{extra_module}.{extension}")
            if os.path.isfile(helper_path):
                hol["library"].append(
                    entry(helper_path, name=f"{extra_module}.{extension}", role="approved-helper-definitions")
                )
    kernel_library = [
        entry(
            os.path.join(TOOLS, "w1_hol_capture.ml"),
            name="w1_hol_capture.ml",
            role="structured-verdict-producer-source",
        ),
        entry(os.path.join(run_dir, "sealed.ml"), name="sealed.ml", role="run-script"),
        entry(os.path.join(run_dir, "sealed.mli"), name="sealed.mli", role="run-interface"),
        entry(os.path.join(run_dir, "setup.stub"), name="setup.stub", role="object-binding"),
    ]
    kernel_doc = {"hol": hol, "kernel_library": kernel_library}
    kernel_sha = current_evidence.kernel_identity_from_doc(kernel_doc)
    if not ed.is_hex64(kernel_sha or ""):
        return refuse("kernel-identity-unavailable")
    manifest_target = (frozen.get("manifest_sha256") or "").strip().lower()
    if engine_sha == manifest_target or kernel_sha == manifest_target:
        return refuse("identity-borrows-target-manifest")

    # ------------------------------------------------------------ components
    semantics_path = os.path.join(S2N, ed.SEMANTICS_FILE[arch])
    if not os.path.isfile(semantics_path):
        return refuse(f"semantics-model-missing:{ed.SEMANTICS_FILE[arch]}")
    semantics_sha = sha256_file(semantics_path)

    targets_path = os.path.join(ROOT, "research", "sealed", "targets.json")
    targets_sha = sha256_file(targets_path)
    if targets_sha != manifest_target:
        return refuse(
            f"target-manifest-sha256-mismatch:actual={targets_sha}:frozen={manifest_target}"
        )

    dependency_sha = ed._dependency_closure_digest(
        ed.FOUNDATIONAL_MASK, 0, 0
    )

    components = {
        "artifact": artifact_sha,
        "statement": expected_sha,
        "certificate": answer_sha,
        "semantics": semantics_sha,
        "dependencies": dependency_sha,
        "target_manifest": targets_sha,
        "engine": engine_sha,
        "kernel": kernel_sha,
    }
    proof_key, proof_reason = ed.compute_evidence_key(components)
    if not ed.is_hex64(proof_key):
        return refuse(f"K_proof-unavailable:{proof_reason}")

    observation_fields = {
        "task": task,
        "status": "checked",
        "answer_sha256": answer_sha,
        "axiom_mask_ids": list(ed.FOUNDATIONAL_MASK),
        "nhyps": 0,
        "nfrees": 0,
        "arch": arch,
        "identity": "sealed-capture-adjudication",
    }
    observation_sha = current_evidence.observation_identity(observation_fields)
    if not ed.is_hex64(observation_sha or ""):
        return refuse("observation-digest-unavailable")
    verdict_fields = {
        "status": "checked",
        "axiom_mask_ids": list(ed.FOUNDATIONAL_MASK),
        "nhyps": 0,
        "nfrees": 0,
        "sha256": current_evidence.verdict_identity(
            {"status": "checked", "axiom_mask_ids": list(ed.FOUNDATIONAL_MASK),
             "nhyps": 0, "nfrees": 0}
        ),
    }
    try:
        ctor_info = load_exec_ctor(workdir, capture_log, require_ledger=True)
    except ValueError as exc:
        return refuse(str(exc))
    configuration_source = {
        "arch": arch,
        "emission_path": emission.get(task, {}).get("emission_path", ""),
        "engine": {"capture_driver": driver},
        "kernel": ctor_info,
    }
    configuration_sha = ed.configuration_identity(configuration_source)
    if not ed.is_hex64(configuration_sha or ""):
        return refuse("configuration-identity-unavailable")
    construction_key, construction_reason = ed.compute_construction_key(
        {"engine": engine_sha, "configuration": configuration_sha}
    )
    if not ed.is_hex64(construction_key):
        return refuse(f"K_construction-unavailable:{construction_reason}")
    observation_key, observation_reason = ed.compute_observation_key(
        {
            "proof_key": proof_key,
            "construction_key": construction_key,
            "observation_sha256": observation_sha,
            "transcript_sha256": transcript_sha,
            "verdict": verdict_fields["sha256"],
        }
    )
    if not ed.is_hex64(observation_key):
        return refuse(f"K_observation-unavailable:{observation_reason}")

    document = {
        "schema": ed.BOUND_OBSERVATION_SCHEMA,
        "task": task,
        "arch": arch,
        "adjudicated_at_utc": datetime.datetime.now(datetime.timezone.utc)
        .replace(microsecond=0)
        .isoformat(),
        "command": " ".join(capture_command),
        "workdir": rel(workdir),
        "resource": {
            "cap": args.cap,
            "timeout_s": args.timeout,
            "free_g": free_text.splitlines(),
            "available_g_before": available_g,
            **({"peak": peak} if peak else {}),
        },
        "artifact": entry(artifact_path, role="compiled-object"),
        "statement": entry(
            statement_path,
            role="specification-statement",
            file_sha256=statement_sha,
            source=expected[task].get("statement_source", ""),
            expected_statement_sha256=expected_sha,
        ),
        "certificate": entry(
            answer_path,
            role="answer-certificate",
            emitted=entry(emitted_path),
            emission_path=emission.get(task, {}).get("emission_path", ""),
            audit_answer_sha256=audited,
            origin=certificate_origin,
            **(
                {"supersedes": certificate_supersedes}
                if certificate_supersedes
                else {}
            ),
        ),
        "certificate_origin": certificate_origin,
        **({"certificate_supersedes": certificate_supersedes} if certificate_supersedes else {}),
        "semantics": entry(semantics_path, role="isa-semantics-model"),
        "dependencies": {
            "axiom_mask_ids": list(ed.FOUNDATIONAL_MASK),
            "nhyps": 0,
            "nfrees": 0,
            "sha256": dependency_sha,
        },
        "target_manifest": entry(targets_path, role="frozen-target-manifest"),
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
        "attempt_ledger": attempt_evidence,
        "configuration": {
            "sha256": configuration_sha,
            "source": configuration_source,
        },
        "transcript": {
            "path": rel(transcript_record_path),
            "encoding": "gzip",
            "bytes": len(transcript_raw),
            "sha256": transcript_sha,
            "workdir_path": rel(transcript_path),
            "verdict_line": verdict_line,
        },
        "adjudication": adjudication_entry,
        "construction_binaries": {
            "adjudicator": engine_binaries[0],
            "emitter": emitter_record,
            "capture_driver": driver,
        },
        "verdict": {
            "status": "checked",
            "theorem": verdict_line.get("theorem"),
            "conclusion_sha256": verdict_line.get("conclusion_sha256", "").lower(),
            "object_sha256": verdict_line.get("object_sha256", "").lower(),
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
    }
    with open(observation_path, "w", encoding="utf-8") as handle:
        json.dump(document, handle, indent=1, sort_keys=True)
        handle.write("\n")
    stale = os.path.join(obs_dir, "refusal.json")
    if os.path.isfile(stale):
        os.remove(stale)

    admission_rc, admission_out = admit(observation_path)
    print("  " + admission_out.strip().replace("\n", "\n  "))
    if admission_rc != 0:
        return refuse(
            f"admission-refused:rc={admission_rc}",
            admission=admission_out.strip(),
        )
    return {
        "task": task,
        "status": "admitted",
        "observation": rel(observation_path),
        "certificate_origin": certificate_origin,
        "transcript_sha256": transcript_sha,
        "transcript_bytes": len(transcript_raw),
        "K_proof": proof_key,
        "K_observation": observation_key,
        "peak": peak,
        "admission": admission_out.strip(),
    }


def main(argv):
    parser = argparse.ArgumentParser(add_help=True)
    parser.add_argument("--tasks", nargs="*", default=[])
    parser.add_argument("--tasks-file")
    parser.add_argument("--sample", action="store_true")
    parser.add_argument(
        "--out-dir", default=os.path.join(ROOT, "research", "axis-a", "observations")
    )
    parser.add_argument("--cap", default="16G")
    parser.add_argument("--timeout", type=int, default=1800)
    parser.add_argument("--limit", type=int)
    parser.add_argument("--force", action="store_true")
    parser.add_argument(
        "--current-artifact",
        action="store_true",
        help=(
            "when the current emitter produces a different certificate from the "
            "audited one, re-adjudicate that current certificate against the same "
            "approved statement and object (claim E11.60.1 only); the historical "
            "replay row is not rewritten"
        ),
    )
    parser.add_argument("--admit-only", action="store_true")
    args = parser.parse_args(argv)

    tasks = list(args.tasks)
    if args.tasks_file:
        with open(args.tasks_file, "r", encoding="utf-8") as handle:
            tasks += [
                line.strip()
                for line in handle
                if line.strip() and not line.lstrip().startswith("#")
            ]
    if args.sample:
        tasks += SAMPLE
    tasks = list(dict.fromkeys(tasks))
    if args.limit is not None:
        tasks = tasks[: args.limit]

    os.makedirs(args.out_dir, exist_ok=True)

    if args.admit_only:
        records = sorted(
            os.path.join(args.out_dir, name, "observation.json")
            for name in os.listdir(args.out_dir)
            if os.path.isfile(os.path.join(args.out_dir, name, "observation.json"))
        )
        results = []
        for path in records:
            rc, out = admit(path)
            task = peek_observation(path).get("task", "?")
            results.append(
                {
                    "task": task,
                    "status": "admitted" if rc == 0 else "refused",
                    "observation": rel(path),
                    "admission": out.strip(),
                }
            )
        admitted = sum(1 for r in results if r["status"] == "admitted")
        refused = len(results) - admitted
        for result in results:
            print(f"{result['status']:8s} {result['task']}")
        print(f"observations {len(results)}")
        print(f"admitted {admitted} refused {refused}")
        return 0 if refused == 0 else 1

    if not tasks:
        parser.error("give --sample, --tasks or --tasks-file")

    inputs = load_inputs()
    coverage = inputs[0]
    accepted_all = sorted(
        task for task, row in coverage.items() if row.get("status") == "official_accepted"
    )
    free_text, available = free_g()
    index_path = os.path.join(args.out_dir, "index.json")
    results_map: dict[str, dict] = {}
    invocation: list[dict] = []
    if os.path.isfile(index_path):
        try:
            with open(index_path, "r", encoding="utf-8") as handle:
                previous = json.load(handle)
            for entry in previous.get("tasks") or []:
                if isinstance(entry, dict) and entry.get("task"):
                    results_map[entry["task"]] = entry
        except (OSError, json.JSONDecodeError):
            pass

    def record(entry: dict):
        results_map[entry["task"]] = entry
        invocation.append(entry)

    def write_index(complete: bool | None = None):
        """Merge this run into index.json after every task (resumable)."""
        entries = [results_map[task] for task in sorted(results_map)]
        admitted = sum(1 for r in entries if r["status"] == "admitted")
        refused = len(entries) - admitted
        done = set(results_map) >= set(accepted_all)
        summary = {
            "schema": "bound-observation-index/v1",
            "generated_at_utc": datetime.datetime.now(datetime.timezone.utc)
            .replace(microsecond=0)
            .isoformat(),
            "cap": args.cap,
            "timeout_s": args.timeout,
            "free_g_before": free_text.splitlines(),
            "tasks": entries,
            "processed": len(entries),
            "total_requested": len(accepted_all) if accepted_all else len(tasks),
            "complete": done if complete is None else complete,
            "admitted": admitted,
            "refused": refused,
            "run_tasks": len(invocation),
        }
        temporary = index_path + ".tmp"
        with open(temporary, "w", encoding="utf-8") as handle:
            json.dump(summary, handle, indent=1, sort_keys=True)
            handle.write("\n")
        os.replace(temporary, index_path)
        return admitted, refused

    print("=== free -g ===")
    print(free_text)
    for task in tasks:
        print(f"=== {task}")
        observation_path = os.path.join(args.out_dir, slug(task), "observation.json")
        if not args.force and os.path.isfile(observation_path):
            rc, out = admit(observation_path)
            existing = peek_observation(observation_path) or {}
            if rc == 0:
                print(f"  admitted (existing record) {task}")
                record(
                    {
                        "task": task,
                        "status": "admitted",
                        "observation": rel(observation_path),
                        "transcript_sha256": (existing.get("transcript") or {}).get("sha256"),
                        "transcript_bytes": (existing.get("transcript") or {}).get("bytes"),
                        "K_proof": (existing.get("keys") or {}).get("K_proof"),
                        "K_observation": (existing.get("keys") or {}).get("K_observation"),
                        "peak": (existing.get("resource") or {}).get("peak"),
                        "admission": out.strip(),
                    }
                )
                write_index()
                continue
        if not args.force:
            cached = read_refusal(os.path.join(args.out_dir, slug(task)))
            if cached is not None:
                print(f"  refused (cached) {task}: {cached.get('reason', '')}")
                record({**cached, "cached": True})
                write_index()
                continue
        record(capture_task(task, args, inputs, args.out_dir))
        write_index()

    admitted, refused = write_index()
    print(f"=== summary")
    for result in invocation:
        detail = result.get("reason", "")
        print(f"{result['status']:8s} {result['task']} {detail}".rstrip())
    print(f"this_run {len(invocation)}")
    print(f"index processed {len(results_map)} admitted {admitted} refused {refused}")
    print(f"wrote {rel(index_path)}")
    return 0 if refused == 0 else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
