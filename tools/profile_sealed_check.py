#!/usr/bin/env python3
"""Profile one sealed development-corpus check end to end (T11.116.2).

This is a profiling-only harness.  It does not change `tools/sealed_capture.sh`,
any frozen emitter, the kernel, the approved library, or any verdict logic.  It
runs the normal kernel-replay sealed capture path on the committed dev-corpus
width-4 Montgomery task with three additive measurements:

* a profiling-only extra OCaml module (`tek_probe.ml`, compiled into a
  throw-away copy of the kernel-replay helper library) shadows
  `define_from_elf` and `ARM_MK_EXEC_RULE` with timing wrappers and timestamps
  the end of module initialization (end of helper loading);
* a disposable copy of the committed width-4 tactic (`variant=profile` from
  `research/dev-corpus/mont/gen_tactics.py`) gets wall-clock `TIMED_TACTIC`
  markers at existing probe boundaries plus identity-tactic markers around the
  256-step symbolic simulation; the proof text is otherwise the constructor's
  deterministic profile variant;
* `sealed_capture.sh` runs under `bash -x` with `PS4='+@${EPOCHREALTIME} '` and a
  separate xtrace fd, giving shell wall timestamps around validation, compile,
  link, kernel launch, transcript echo and adjudication with no change to the
  script.

Every measurement is derived from an emitted timestamp or a cap.sh summary line;
missing phases are reported as unmeasured, never guessed.

Usage:
    python3 tools/profile_sealed_check.py --workdir .bench/t111116/profile_run
    python3 tools/profile_sealed_check.py --check-instrumentation --workdir ...
    python3 tools/profile_sealed_check.py --parse-only --workdir ...

The heavy capture should be launched under the outer cap and session ledger:

    TEKMERION_CAP_LEDGER=.bench/t111116/sessions.jsonl \
    tools/cap.sh --timeout 1800 16G -- python3 tools/profile_sealed_check.py ...
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import resource
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
H = ROOT / ".bench/hol-light-stamp3"
B = H / "_opam/bin"
DEFAULT_LIBRARY = ROOT / ".bench/xcii657/gen_lib"
MONT = ROOT / "research/dev-corpus/mont"
DEFAULT_TASK = "arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT"
DEFAULT_STATEMENT = MONT / "query_montmul_n4.txt"
DEFAULT_OBJECT = MONT / "bignum_montmul_dev_n4.o"
DEFAULT_ANSWER = MONT / "montmul_n4_base.tactic"
DEFAULT_MANIFEST = MONT / "sealed-manifest.json"
CAPTURE = ROOT / "tools/sealed_capture.sh"
CAP = ROOT / "tools/cap.sh"

LIB_FILES = [
    "x25_prelude_arm.cmi",
    "x25_prelude_arm.cmx",
    "x25_prelude_arm.ml",
    "x25_prelude_arm.o",
    "x25_defs.cmi",
    "x25_defs.cmx",
    "x25_defs.ml",
    "x25_defs.o",
    "dev_moduli.cmi",
    "dev_moduli.cmx",
    "dev_moduli.ml",
    "dev_moduli.o",
    "mont_help.cmi",
    "mont_help.cmx",
    "mont_help.ml",
    "mont_help.o",
]

PROBE_SOURCE = """\
(* Profiling-only probe extra module (T11.116.2).
   No theorem, proof text, or preloaded-image data.  It timestamps the end of
   module initialization (after the real kernel-replay helper library) and
   wraps define_from_elf / ARM_MK_EXEC_RULE with wall-clock timers. *)

let () =
  Printf.eprintf "TIMED_HOL module_init_end %.6f\\n%!" (Unix.gettimeofday ())

let define_from_elf name file =
  let t0 = Unix.gettimeofday () in
  let r = X25_prelude_arm.define_from_elf name file in
  let t1 = Unix.gettimeofday () in
  Printf.eprintf "TIMED_HOL define_from_elf %.6f %.6f\\n%!" t1 (t1 -. t0);
  r

let ARM_MK_EXEC_RULE th0 =
  let t0 = Unix.gettimeofday () in
  let r = X25_prelude_arm.ARM_MK_EXEC_RULE th0 in
  let t1 = Unix.gettimeofday () in
  Printf.eprintf "TIMED_HOL arm_mk_exec_rule %.6f %.6f\\n%!" t1 (t1 -. t0);
  r
"""


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def replace_once(text: str, old: str, new: str, what: str) -> str:
    count = text.count(old)
    if count != 1:
        raise RuntimeError(f"instrumentation: expected 1 occurrence for {what}, got {count}")
    return text.replace(old, new)


def load_profile_tactic() -> str:
    sys.path.insert(0, str(MONT))
    import gen_tactics  # type: ignore

    return gen_tactics.generate_tactic(4, variant="profile")


def instrument_answer() -> str:
    """Return the disposable profiling answer text (semantics unchanged)."""
    text = load_profile_tactic()
    # Timestamp every existing profile probe.
    text = replace_once(
        text,
        "  let prof tag =\n",
        '  let prof tag =\n    Printf.eprintf "TIMED_TACTIC %s %.6f\\n%!" tag (Unix.gettimeofday ());\n',
        "prof timestamp",
    )
    # Mark attempt entry/exit around the existing try/tac call.
    text = replace_once(
        text,
        "  let attempt name tac =\n"
        "    fun g ->\n"
        "      try\n"
        "        let r = tac g in\n"
        '        print_string ("===TACTIC_OK " ^ name ^ "===\\n"); r\n',
        "  let attempt name tac =\n"
        "    fun g ->\n"
        '      Printf.eprintf "TIMED_TACTIC attempt_begin_%s %.6f\\n%!" name (Unix.gettimeofday ());\n'
        "      try\n"
        "        let r = tac g in\n"
        '        Printf.eprintf "TIMED_TACTIC attempt_end_%s %.6f\\n%!" name (Unix.gettimeofday ());\n'
        '        print_string ("===TACTIC_OK " ^ name ^ "===\\n"); r\n',
        "attempt markers",
    )
    # Mark end of lemma setup and start of the main goal tactic.
    text = replace_once(
        text,
        '  print_string "GENERIC_PROD_OK\\n";\n',
        '  Printf.eprintf "TIMED_TACTIC lemmas_setup_done %.6f\\n%!" (Unix.gettimeofday ());\n'
        '  print_string "GENERIC_PROD_OK\\n";\n'
        '  Printf.eprintf "TIMED_TACTIC main_tactic_begin %.6f\\n%!" (Unix.gettimeofday ());\n',
        "main tactic markers",
    )
    # Mark the 256-step symbolic simulation boundaries with identity tactics.
    old_chain = (
        '   BIGNUM_DIGITIZE_TAC "y_" `bignum_from_memory (y,4) s0` THEN\n'
        "   ARM_ACCSTEPS_TAC BIGNUM_MONTMUL_DEV_N4_EXEC (1--256) (1--256) THEN\n"
        "   ENSURES_FINAL_STATE_TAC"
    )
    new_chain = (
        '   BIGNUM_DIGITIZE_TAC "y_" `bignum_from_memory (y,4) s0` THEN\n'
        '   (fun tek_g -> Printf.eprintf "TIMED_TACTIC before_accsteps %.6f\\n%!" '
        "(Unix.gettimeofday ()); ALL_TAC tek_g) THEN\n"
        "   ARM_ACCSTEPS_TAC BIGNUM_MONTMUL_DEV_N4_EXEC (1--256) (1--256) THEN\n"
        '   (fun tek_g -> Printf.eprintf "TIMED_TACTIC after_accsteps %.6f\\n%!" '
        "(Unix.gettimeofday ()); ALL_TAC tek_g) THEN\n"
        "   ENSURES_FINAL_STATE_TAC"
    )
    text = replace_once(text, old_chain, new_chain, "accsteps markers")
    body = text.rstrip()
    if not (body.startswith("(") and body.endswith(")")):
        raise RuntimeError("instrumentation: profile tactic is not parenthesized as expected")
    wrapped = (
        "(fun tek_g ->\n"
        '  Printf.eprintf "TIMED_TACTIC answer_start %.6f\\n%!" (Unix.gettimeofday ());\n'
        "  let tek_r = (\n"
        f"{body}\n"
        "  ) tek_g in\n"
        '  Printf.eprintf "TIMED_TACTIC answer_end %.6f\\n%!" (Unix.gettimeofday ());\n'
        "  tek_r)\n"
    )
    return wrapped


def prepare_library(library_dir: Path, prof_lib: Path, compile_probe: bool,
                    cap: str, timeout: int) -> dict:
    if prof_lib.exists():
        shutil.rmtree(prof_lib)
    prof_lib.mkdir(parents=True)
    # Refuse a preloaded-image helper library before copying anything.
    if (library_dir / "TEKMERION_PRELOADED_IMAGE_MARKER").exists():
        raise RuntimeError("refusing preloaded-image helper library (marker file present)")
    copied = {}
    for name in LIB_FILES:
        src = library_dir / name
        if not src.is_file():
            raise RuntimeError(f"missing helper library file: {src}")
        data = src.read_bytes()
        if name.endswith(".ml") and (
            b"TEKMERION_PRELOADED_IMAGE_MARKER_V1" in data or b"Marshal.from_string" in data
        ):
            raise RuntimeError(f"refusing helper source with preloaded/marshal token: {src}")
        dst = prof_lib / name
        dst.write_bytes(data)
        copied[name] = sha256_bytes(data)
    probe_ml = prof_lib / "tek_probe.ml"
    probe_ml.write_text(PROBE_SOURCE, encoding="utf-8")
    copied["tek_probe.ml"] = sha256_file(probe_ml)
    compile_record = None
    if compile_probe:
        env = os.environ.copy()
        env["PATH"] = f"{B}:/usr/bin:/bin"
        env["CAML_LD_LIBRARY_PATH"] = str(H / "_opam/lib/stublibs")
        env["LD_LIBRARY_PATH"] = f"{H / '_opam/lib/stublibs'}:/usr/lib/x86_64-linux-gnu"
        env["OCAMLPATH"] = str(H / "_opam/lib")
        env["HOLLIGHT_DIR"] = str(H)
        pp = f'camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I "{H}" pa_j.cmo'
        cmd = [
            str(CAP), "--timeout", str(timeout), cap, "--",
            str(B / "ocamlopt.byte"), "-pp", pp,
            "-I", str(H), "-I", str(prof_lib),
            "-I", "+unix", "-c", "tek_probe.ml", "-w", "-a",
        ]
        proc = subprocess.run(cmd, cwd=prof_lib, env=env, text=True,
                              capture_output=True)
        compile_record = {
            "command": cmd,
            "rc": proc.returncode,
            "stdout": proc.stdout,
            "stderr": proc.stderr,
        }
        if proc.returncode != 0:
            raise RuntimeError(f"probe compile failed rc={proc.returncode}: {proc.stderr}")
        for ext in (".cmi", ".cmx", ".o"):
            copied[f"tek_probe{ext}"] = sha256_file(prof_lib / f"tek_probe{ext}")
    return {"files": copied, "compile": compile_record}


def run_capture(workdir: Path, prof_lib: Path, profile_answer: Path,
                manifest: Path, cap: str, timeout: int) -> dict:
    capture_dir = workdir / "capture"
    if capture_dir.exists():
        shutil.rmtree(capture_dir)
    xtrace_path = workdir / "xtrace.log"
    capture_log = workdir / "capture.log"
    env = os.environ.copy()
    env["PS4"] = "+@${EPOCHREALTIME} "
    cmd = [
        "bash", "-x", str(CAPTURE),
        "--task", DEFAULT_TASK,
        "--arch", "arm",
        "--statement", str(DEFAULT_STATEMENT),
        "--library-dir", str(prof_lib),
        "--extra-module", "dev_moduli",
        "--extra-module", "mont_help",
        "--extra-module", "tek_probe",
        "--answer", str(profile_answer),
        "--object", str(DEFAULT_OBJECT),
        "--sealed-manifest", str(manifest),
        "--exec-ctor", "ARM_MK_EXEC_RULE",
        "--cap", cap,
        "--timeout", str(timeout),
        "--workdir", str(capture_dir),
    ]
    with xtrace_path.open("w", encoding="utf-8") as xtrace, capture_log.open("w", encoding="utf-8") as out:
        env["BASH_XTRACEFD"] = str(xtrace.fileno())
        started = time.time()
        proc = subprocess.run(cmd, cwd=ROOT, env=env, stdout=out, stderr=subprocess.STDOUT,
                              pass_fds=(xtrace.fileno(),))
        finished = time.time()
    return {
        "command": cmd,
        "rc": proc.returncode,
        "started_epoch": started,
        "finished_epoch": finished,
        "wall_s": finished - started,
        "xtrace": str(xtrace_path),
        "capture_log": str(capture_log),
        "capture_dir": str(capture_dir),
    }


TRACE_RE = re.compile(r"^\++@(\d+(?:\.\d+)?) (.*)$")


def parse_xtrace(path: Path) -> list[tuple[float, str]]:
    events: list[tuple[float, str]] = []
    if not path.is_file():
        return events
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        m = TRACE_RE.match(line)
        if m:
            events.append((float(m.group(1)), m.group(2)))
    return events


def find_event(events: list[tuple[float, str]], pred, label: str):
    for i, (ts, cmd) in enumerate(events):
        if pred(cmd):
            end_ts = events[i + 1][0] if i + 1 < len(events) else None
            return {"label": label, "index": i, "start": ts, "end": end_ts, "command": cmd}
    return None


def span(evt):
    if not evt or evt.get("end") is None:
        return None
    return evt["end"] - evt["start"]


def parse_timed(transcript: Path) -> dict:
    timed_hol = {}
    timed_tactic = {}
    prof = []
    prof_re = re.compile(
        r"^PROF (.+?) vmhwm_kb=(\d+) kB heap=(\d+) live=(\d+) "
        r"top=(\d+) minor=(\d+) major=(\d+)$"
    )
    cpu_re = re.compile(r"^CPU time \(user\): ([0-9.eE+-]+)$")
    cpu_times = []
    sim_cpu_times = []
    pending_step = False
    if transcript.is_file():
        for line in transcript.read_text(encoding="utf-8", errors="replace").splitlines():
            if line.startswith("TIMED_HOL "):
                parts = line.split()
                tag = parts[1]
                if len(parts) == 3:
                    timed_hol[tag] = {"epoch": float(parts[2])}
                elif len(parts) == 4:
                    timed_hol[tag] = {"epoch": float(parts[2]), "duration_s": float(parts[3])}
            elif line.startswith("TIMED_TACTIC "):
                body = line[len("TIMED_TACTIC "):]
                tag, _, stamp = body.rpartition(" ")
                if tag:
                    try:
                        timed_tactic[tag] = float(stamp)
                    except ValueError:
                        pass
            else:
                m = prof_re.match(line.strip())
                if m:
                    prof.append({
                        "tag": m.group(1),
                        "vmhwm_kb": int(m.group(2)),
                        "heap_words": int(m.group(3)),
                        "live_words": int(m.group(4)),
                        "top_heap_words": int(m.group(5)),
                        "minor_words": int(m.group(6)),
                        "major_words": int(m.group(7)),
                    })
                    continue
                if line.startswith("Stepping to state s"):
                    pending_step = True
                    continue
                cm = cpu_re.match(line.strip())
                if cm:
                    value = float(cm.group(1))
                    cpu_times.append(value)
                    if pending_step:
                        sim_cpu_times.append(value)
                    pending_step = False
    return {
        "timed_hol": timed_hol,
        "timed_tactic": timed_tactic,
        "prof": prof,
        "cpu_times": cpu_times,
        "sim_cpu_times": sim_cpu_times,
    }


CAP_LINE_RE = re.compile(
    r"^cap\.sh: group=(\d+) rc=(-?\d+) sampled_group_peak_rss_kb=(\d+) "
    r"max_process_vmhwm_kb=(\d+) elapsed_s=([0-9.]+)$"
)


def parse_cap_lines(path: Path) -> list[dict]:
    out = []
    if not path.is_file():
        return out
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        m = CAP_LINE_RE.match(line.strip())
        if m:
            out.append({
                "group": int(m.group(1)),
                "rc": int(m.group(2)),
                "sampled_group_peak_rss_kb": int(m.group(3)),
                "max_process_vmhwm_kb": int(m.group(4)),
                "elapsed_s": float(m.group(5)),
            })
    return out


def parse_verdict(capture_log: Path, transcript: Path) -> dict:
    info = {"verdict_line": None, "checked_verdict": None, "checked": False, "error": None}
    text = capture_log.read_text(encoding="utf-8", errors="replace") if capture_log.is_file() else ""
    for line in text.splitlines():
        if line.startswith("===VERDICT=== "):
            info["verdict_line"] = line.strip()
        if line.startswith("CheckedVerdict "):
            info["checked_verdict"] = line.strip()
        if line.startswith("sealed: CHECKED:"):
            info["checked"] = True
    if info["verdict_line"] is None and transcript.is_file():
        ttext = transcript.read_text(encoding="utf-8", errors="replace")
        for line in ttext.splitlines():
            if line.startswith("===VERDICT=== "):
                info["verdict_line"] = line.strip()
    return info


def build_report(workdir: Path, run_record: dict | None, meta: dict) -> dict:
    capture_dir = workdir / "capture"
    transcript = capture_dir / "verdict.transcript"
    if not transcript.is_file():
        # fallback to attempt1 transcript if present
        alt = capture_dir / "verdict.attempt1.transcript"
        if alt.is_file():
            transcript = alt
    events = parse_xtrace(workdir / "xtrace.log")
    timed = parse_timed(transcript)
    kernel_caps = parse_cap_lines(transcript)
    compile_caps = parse_cap_lines(capture_dir / "sealed.compile.log")
    verdict = parse_verdict(workdir / "capture.log", transcript)

    first_ts = events[0][0] if events else None
    last_ts = events[-1][0] if events else None

    ev_build = find_event(events, lambda c: c.startswith("build_unit "), "build_unit")
    ev_guard = find_event(
        events,
        lambda c: c.startswith("python3 ") and "library_trust_guard.py" in c,
        "library_trust_guard",
    )
    ev_mli = find_event(events, lambda c: "ocamlc" in c and "sealed.mli" in c, "compile_mli")
    ev_ml = find_event(events, lambda c: "ocamlopt.byte" in c and "sealed.ml" in c, "compile_ml")
    ev_link = find_event(events, lambda c: "ocamlfind" in c and "sealed.cmx" in c, "link")
    if ev_build is not None and ev_link is not None and ev_link.get("end") is not None:
        ev_build["end"] = ev_link["end"]
    ev_kernel = find_event(
        events,
        lambda c: "sealed.exe" in c and "ocamlfind" not in c and "-o sealed.exe" not in c,
        "kernel",
    )
    ev_adj = find_event(
        events,
        lambda c: "adjudicate" in c and "--conclusion-sha256" in c,
        "adjudicator",
    )
    ev_cat = find_event(events, lambda c: c.startswith("cat ") and "verdict." in c,
                        "cat_transcript")

    report = {
        "meta": meta,
        "run": run_record,
        "verdict": verdict,
        "cap_summaries": {
            "kernel": kernel_caps[-1] if kernel_caps else None,
            "compile_ml": compile_caps[-1] if compile_caps else None,
        },
        "timed_hol": timed["timed_hol"],
        "timed_tactic": timed["timed_tactic"],
        "prof": timed["prof"],
        "cpu_time_lines": {
            "count": len(timed["cpu_times"]),
            "sum_user_s": sum(timed["cpu_times"]),
            "max_user_s": max(timed["cpu_times"]) if timed["cpu_times"] else None,
            "simulation_count": len(timed["sim_cpu_times"]),
            "simulation_sum_user_s": sum(timed["sim_cpu_times"]),
            "simulation_max_user_s": max(timed["sim_cpu_times"]) if timed["sim_cpu_times"] else None,
        },
        "xtrace": {
            "events": len(events),
            "first_ts": first_ts,
            "last_ts": last_ts,
            "shell_total_s": (last_ts - first_ts) if first_ts is not None and last_ts is not None else None,
            "guard": ev_guard,
            "build_unit": ev_build,
            "compile_mli": ev_mli,
            "compile_ml": ev_ml,
            "link": ev_link,
            "kernel": ev_kernel,
            "adjudicator": ev_adj,
            "cat_transcript": ev_cat,
        },
    }
    return report


def summarize(report: dict) -> dict:
    """Derive measured wall-clock buckets; None means not measured, never guessed."""
    xt = report["xtrace"]
    hol = report["timed_hol"]
    tt = report["timed_tactic"]
    buckets = {}
    first = xt.get("first_ts")
    build = xt.get("build_unit")
    kernel_ev = xt.get("kernel")
    kernel_end = kernel_ev.get("end") if kernel_ev else None
    kernel_start = kernel_ev.get("start") if kernel_ev else None

    if first is not None and build is not None:
        buckets["shell_validation_before_build"] = build["start"] - first
    if xt.get("guard") and xt["guard"].get("end") is not None:
        buckets["guard_invocation"] = span(xt["guard"])
        if build is not None:
            buckets["shell_validation_other"] = (
                build["start"] - first - span(xt["guard"])
            )
    if xt.get("compile_mli"):
        buckets["compile_sealed_mli"] = span(xt["compile_mli"])
    if xt.get("compile_ml"):
        buckets["compile_sealed_ml"] = span(xt["compile_ml"])
    if xt.get("link"):
        buckets["link_sealed_exe"] = span(xt["link"])
    if build is not None and build.get("end") is not None and kernel_start is not None:
        buckets["manifest_pre_kernel"] = kernel_start - build["end"]
    if xt.get("kernel"):
        buckets["kernel_xtrace_wall"] = span(xt["kernel"])

    module_init_end = hol.get("module_init_end", {}).get("epoch")
    define = hol.get("define_from_elf", {})
    decode = hol.get("arm_mk_exec_rule", {})
    answer_start = tt.get("answer_start")
    answer_end = tt.get("answer_end")

    if kernel_start is not None and module_init_end is not None:
        buckets["environment_startup_and_helper_loading"] = module_init_end - kernel_start
    if define.get("duration_s") is not None:
        buckets["hol_define_from_elf"] = define["duration_s"]
    if decode.get("duration_s") is not None:
        buckets["hol_arm_mk_exec_rule_instruction_decode"] = decode["duration_s"]
    if module_init_end is not None and answer_start is not None:
        validation_total = answer_start - module_init_end
        buckets["hol_validation_goal_setup_total"] = validation_total
        sub = (define.get("duration_s") or 0.0) + (decode.get("duration_s") or 0.0)
        buckets["hol_validation_statement_goal_residual"] = validation_total - sub
    if answer_start is not None and tt.get("tactic_entry") is not None:
        buckets["hol_tactic_helper_lemma_setup"] = tt["tactic_entry"] - answer_start
    if tt.get("main_tactic_begin") is not None and tt.get("before_accsteps") is not None:
        buckets["hol_goal_intro_digitize"] = tt["before_accsteps"] - tt["main_tactic_begin"]
    if tt.get("before_accsteps") is not None and tt.get("after_accsteps") is not None:
        buckets["hol_symbolic_simulation_instruction_effects"] = (
            tt["after_accsteps"] - tt["before_accsteps"]
        )
    if tt.get("after_accsteps") is not None and tt.get("attempt_begin_recurrence") is not None:
        buckets["hol_final_state_rewrite"] = (
            tt["attempt_begin_recurrence"] - tt["after_accsteps"]
        )
    if tt.get("attempt_begin_recurrence") is not None and tt.get("attempt_end_recurrence") is not None:
        buckets["hol_recurrence_arithmetic_proof_construction"] = (
            tt["attempt_end_recurrence"] - tt["attempt_begin_recurrence"]
        )
    if tt.get("attempt_end_recurrence") is not None and tt.get("attempt_begin_correction") is not None:
        buckets["hol_branch_switch"] = (
            tt["attempt_begin_correction"] - tt["attempt_end_recurrence"]
        )
    if tt.get("attempt_begin_correction") is not None and tt.get("attempt_end_correction") is not None:
        buckets["hol_correction_arithmetic_proof_construction"] = (
            tt["attempt_end_correction"] - tt["attempt_begin_correction"]
        )
    if tt.get("attempt_end_correction") is not None and answer_end is not None:
        buckets["hol_final_kernel_justification_reconstruction"] = (
            answer_end - tt["attempt_end_correction"]
        )
    if answer_start is not None and answer_end is not None:
        buckets["hol_tactic_total"] = answer_end - answer_start
    if answer_end is not None and kernel_end is not None:
        buckets["kernel_final_residual_verdict_serialization"] = kernel_end - answer_end
    if kernel_end is not None and xt.get("adjudicator"):
        buckets["post_kernel_shell_before_adjudicator"] = (
            xt["adjudicator"]["start"] - kernel_end
        )
        if xt.get("cat_transcript"):
            buckets["evidence_transcript_echo_cat"] = span(xt["cat_transcript"])
            buckets["post_kernel_evidence_manifest_binding"] = (
                xt["adjudicator"]["start"] - kernel_end - span(xt["cat_transcript"])
            )
    if xt.get("adjudicator"):
        buckets["adjudicator_replay"] = span(xt["adjudicator"])

    # Tactic sub-phases are derived from the unique TIMED_TACTIC markers
    # (excluding the repeated per-probe linear_* markers).
    timeline = [
        (name, ts) for name, ts in tt.items()
        if not name.startswith("linear_") and name not in ("lemmas_setup_done",)
    ]
    timeline.sort(key=lambda item: item[1])
    subphases = {}
    for (name_a, ts_a), (name_b, ts_b) in zip(timeline, timeline[1:]):
        subphases[f"{name_a}->{name_b}"] = ts_b - ts_a
    report["buckets"] = buckets
    report["tactic_marker_spans"] = subphases
    # GC/allocation stats across the tactic from the first to last prof probe.
    prof = report.get("prof", [])
    by_tag = {p["tag"]: p for p in prof}
    if prof:
        first = by_tag.get("tactic_entry", prof[0])
        last = by_tag.get("correction_done", prof[-1])
        report["gc_stats"] = {
            "probes": len(prof),
            "peak_vmhwm_kb": max(p["vmhwm_kb"] for p in prof),
            "first_tag": first["tag"],
            "last_tag": last["tag"],
            "first_minor_words": first["minor_words"],
            "last_minor_words": last["minor_words"],
            "first_major_words": first["major_words"],
            "last_major_words": last["major_words"],
            "first_heap_words": first["heap_words"],
            "last_heap_words": last["heap_words"],
            "peak_heap_words": max(p["heap_words"] for p in prof),
            "peak_top_heap_words": max(p["top_heap_words"] for p in prof),
        }
    return report


def write_report(workdir: Path, report: dict) -> None:
    path = workdir / "profile-report.json"
    path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(f"profile_sealed_check: wrote {path}")
    print("profile_sealed_check: measured buckets (s):")
    for key, value in report.get("buckets", {}).items():
        if value is None:
            print(f"  {key}: UNMEASURED")
        else:
            print(f"  {key}: {value:.3f}")
    checked = report["verdict"].get("checked")
    print(f"profile_sealed_check: verdict_checked={checked} rc={report['run']['rc'] if report.get('run') else None}")
    if report["verdict"].get("verdict_line"):
        print("profile_sealed_check: " + report["verdict"]["verdict_line"])
    if report["verdict"].get("checked_verdict"):
        print("profile_sealed_check: " + report["verdict"]["checked_verdict"])


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--workdir", type=Path, default=ROOT / ".bench/t111116/profile_run")
    parser.add_argument("--library-dir", type=Path, default=DEFAULT_LIBRARY)
    parser.add_argument("--cap", default="16G")
    parser.add_argument("--timeout", type=int, default=1200)
    parser.add_argument("--check-instrumentation", action="store_true",
                        help="generate/validate instrumentation only; no compile or kernel run")
    parser.add_argument("--parse-only", action="store_true",
                        help="parse existing logs in --workdir; no capture run")
    args = parser.parse_args(argv)

    workdir = args.workdir.resolve()
    workdir.mkdir(parents=True, exist_ok=True)

    if args.check_instrumentation:
        answer = instrument_answer()
        (workdir / "profile_answer.preview.tactic").write_text(answer, encoding="utf-8")
        (workdir / "tek_probe.preview.ml").write_text(PROBE_SOURCE, encoding="utf-8")
        meta = {
            "profile_answer_sha256": sha256_bytes(answer.encode()),
            "profile_answer_bytes": len(answer.encode()),
            "commitment": "instrumentation-only preview; no capture run",
        }
        (workdir / "instrumentation-check.json").write_text(
            json.dumps(meta, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        print(json.dumps(meta, indent=2, sort_keys=True))
        return 0

    if args.parse_only:
        meta_path = workdir / "meta.json"
        meta = json.loads(meta_path.read_text()) if meta_path.is_file() else {}
        run_path = workdir / "run.json"
        run_record = json.loads(run_path.read_text()) if run_path.is_file() else None
        report = summarize(build_report(workdir, run_record, meta))
        write_report(workdir, report)
        return 0

    # Real profiling run.
    profile_answer_text = instrument_answer()
    profile_answer = workdir / "profile_answer.tactic"
    profile_answer.write_text(profile_answer_text, encoding="utf-8")
    prof_lib = workdir / "prof_lib"
    usage_before = resource.getrusage(resource.RUSAGE_CHILDREN)
    lib_record = prepare_library(args.library_dir, prof_lib, True, args.cap, args.timeout)
    meta = {
        "task": DEFAULT_TASK,
        "library_source": str(args.library_dir),
        "library_files": lib_record["files"],
        "probe_compile": lib_record["compile"],
        "profile_answer": str(profile_answer),
        "profile_answer_sha256": sha256_bytes(profile_answer_text.encode()),
        "profile_answer_bytes": len(profile_answer_text.encode()),
        "base_answer": str(DEFAULT_ANSWER),
        "base_answer_sha256": sha256_file(DEFAULT_ANSWER),
        "statement": str(DEFAULT_STATEMENT),
        "statement_sha256": sha256_file(DEFAULT_STATEMENT),
        "object": str(DEFAULT_OBJECT),
        "object_sha256": sha256_file(DEFAULT_OBJECT),
        "manifest": str(DEFAULT_MANIFEST),
        "manifest_sha256": sha256_file(DEFAULT_MANIFEST),
        "cap": args.cap,
        "inner_timeout_s": args.timeout,
    }
    run_record = run_capture(workdir, prof_lib, profile_answer, DEFAULT_MANIFEST,
                             args.cap, args.timeout)
    usage_after = resource.getrusage(resource.RUSAGE_CHILDREN)
    run_record["children_rusage"] = {
        "user_s": usage_after.ru_utime - usage_before.ru_utime,
        "system_s": usage_after.ru_stime - usage_before.ru_stime,
        "maxrss_kb": usage_after.ru_maxrss,
    }
    (workdir / "meta.json").write_text(json.dumps(meta, indent=2, sort_keys=True) + "\n",
                                       encoding="utf-8")
    (workdir / "run.json").write_text(json.dumps(run_record, indent=2, sort_keys=True) + "\n",
                                      encoding="utf-8")
    report = summarize(build_report(workdir, run_record, meta))
    write_report(workdir, report)
    return 0 if run_record["rc"] == 0 and report["verdict"].get("checked") else 1


if __name__ == "__main__":
    sys.exit(main())
