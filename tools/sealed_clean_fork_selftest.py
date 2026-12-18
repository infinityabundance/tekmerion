#!/usr/bin/env python3
"""Live isolation/adversarial selftest for the sealed-clean fork server (T11.116.3).

Run under `tools/cap.sh --timeout ... 16G -- python3 tools/sealed_clean_fork_selftest.py`
after building the image with tools/build_sealed_clean_image.sh.

The driver starts ONE warm parent server (with an extra inherited fd injected
deliberately), runs several fresh children sequentially through the same
parent, measures cold parent-init wall vs warm fork/load wall, verifies COW
cross-child isolation and parent state immutability, exercises adversarial
requests against the live server, and then runs fast policy/adversarial checks
for poisoned manifests, prohibited plugin tokens, the preloaded Mont_help trust
fence, extra-module refusal, and workdir hygiene.  It also runs two startup
refusal cases (prohibited environment and tampered image manifest) against the
real server binary.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOLS = ROOT / "tools"
sys.path.insert(0, str(TOOLS))
import sealed_clean_capture as scc  # type: ignore

DEFAULT_IMAGE_DIR = ROOT / ".bench/sealed-clean/arm/image"


def sha256_file(path: Path) -> str:
    return scc.sha256_file(path)


def compile_plugin(
    image_dir: Path,
    build_dir: Path,
    name: str,
    source: str,
    cap: str,
    timeout: int,
) -> tuple[Path, str]:
    if build_dir.exists():
        shutil.rmtree(build_dir)
    build_dir.mkdir(parents=True)
    (build_dir / f"{name}.ml").write_text(source, encoding="utf-8")
    h = Path(os.environ.get("HOL_LIGHT_DIR", str(scc.H_DEFAULT)))
    b = h / "_opam/bin"
    lib = image_dir / "lib"
    parent_build = image_dir.parent / "build"
    pp = f'camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I "{h}" pa_j.cmo'
    env = os.environ.copy()
    env["PATH"] = f"{b}:/usr/bin:/bin"
    env["CAML_LD_LIBRARY_PATH"] = str(h / "_opam/lib/stublibs")
    env["LD_LIBRARY_PATH"] = f"{h / '_opam/lib/stublibs'}:/usr/lib/x86_64-linux-gnu"
    env["OCAMLPATH"] = str(h / "_opam/lib")
    env["HOLLIGHT_DIR"] = str(h)
    logs = []
    for label, argv in (
        (
            "compile",
            [str(b / "ocamlopt.byte"), "-pp", pp, "-I", str(h), "-I", str(lib),
             "-I", str(parent_build), "-I", "+unix", "-c", f"{name}.ml", "-w", "-a"],
        ),
        (
            "link",
            [str(b / "ocamlopt"), "-shared", "-I", str(h), "-I", str(lib),
             "-I", str(parent_build), "-I", "+unix", f"{name}.cmx", "-o", f"{name}.cmxs"],
        ),
    ):
        cmd = [str(TOOLS / "cap.sh"), "--timeout", str(timeout), cap, "--", *argv]
        proc = subprocess.run(
            cmd, cwd=str(build_dir), env=env, capture_output=True, text=True, check=False
        )
        logs.append(f"# {label} rc={proc.returncode}\n{proc.stdout}{proc.stderr}")
        if proc.returncode != 0:
            raise RuntimeError(f"compile {name} failed: {proc.stderr[-2000:]}")
    (build_dir / "build.log").write_text("".join(logs), encoding="utf-8")
    plugin = build_dir / f"{name}.cmxs"
    return plugin, sha256_file(plugin)


def fresh_dir(path: Path, mode: int = 0o700) -> Path:
    if path.exists():
        shutil.rmtree(path)
    path.mkdir(parents=True)
    os.chmod(path, mode)
    return path


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--image-dir", default=str(DEFAULT_IMAGE_DIR))
    parser.add_argument("--workdir", default=str(ROOT / ".bench/t1111163/selftest"))
    parser.add_argument("--cap", default="16G")
    parser.add_argument("--timeout", type=int, default=180)
    parser.add_argument("--skip-startup-refusals", action="store_true")
    args = parser.parse_args(argv)

    image_dir = Path(args.image_dir).resolve()
    work = Path(args.workdir).resolve()
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)
    server_bin = image_dir.parent / "bin/sealed_clean_server.exe"
    if not server_bin.is_file():
        raise SystemExit(f"selftest: missing server binary {server_bin}")
    manifest = json.loads((image_dir / "manifest.json").read_text(encoding="utf-8"))
    checks: list[dict] = []
    failures: list[str] = []

    def check(name: str, ok: bool, detail: dict | None = None) -> None:
        checks.append({"name": name, "ok": bool(ok), "detail": detail or {}})
        if not ok:
            failures.append(name)
        print(f"SELFTEST_CHECK name={name} ok={'yes' if ok else 'no'} {json.dumps(detail, sort_keys=True)}")

    # --- compile test plugins before starting the heavy parent -------------
    object_abs = str((ROOT / ".bench/s2n-bignum/arm/generic/bignum_add.o").resolve())
    decode_src = (
        "open Hol_lib;;\nopen Hol_loader;;\nopen X25_prelude_arm;;\nopen X25_defs;;\n"
        "let () =\n"
        "  let t0 = Unix.gettimeofday () in\n"
        f"  let mc = define_from_elf \"selftest_decode_mc\" {scc.ocaml_string(object_abs)} in\n"
        "  let t1 = Unix.gettimeofday () in\n"
        "  let th0 = ARM_MK_EXEC_RULE mc in\n"
        "  let t2 = Unix.gettimeofday () in\n"
        "  ignore th0;\n"
        "  Printf.printf \"PLUGIN_DECODE_OK define=%.6f decode=%.6f\\n%!\" (t1 -. t0) (t2 -. t1)\n"
    )
    mutate_src = (
        "open Hol_lib;;\n"
        "let () =\n"
        "  let th0 = new_definition `sealed_clean_child_probe = 42` in\n"
        "  let present = List.mem_assoc \"sealed_clean_child_probe\" (constants ()) in\n"
        "  Sealed_clean_meta.sentinel := 12345;\n"
        "  Printf.printf \"PLUGIN_MUTATE present=%b sentinel=%d\\n%!\" present !Sealed_clean_meta.sentinel\n"
    )
    clean_src = (
        "open Hol_lib;;\n"
        "let () =\n"
        "  let present = List.mem_assoc \"sealed_clean_child_probe\" (constants ()) in\n"
        "  Printf.printf \"PLUGIN_CLEAN present=%b sentinel=%d\\n%!\" present !Sealed_clean_meta.sentinel\n"
    )
    trivial_src = "let () = Printf.printf \"PLUGIN_TRIVIAL pid=%d\\n%!\" (Unix.getpid ())\n"
    bad_token_src = (
        "let () = Printf.printf \"PLUGIN_BAD %s\\n%!\" \"Marshal.from_string\"\n"
    )

    plugins = {}
    for name, src in (
        ("decode", decode_src),
        ("mutate", mutate_src),
        ("clean", clean_src),
        ("trivial", trivial_src),
        ("bad_token", bad_token_src),
    ):
        p, sha = compile_plugin(
            image_dir, work / "plugins" / name, name, src, args.cap, args.timeout
        )
        plugins[name] = (p, sha)

    # Inject one inherited fd (9-like) into the server to prove it is closed.
    inherited_path = work / "inherited_fd_probe"
    inherited_fd = os.open(inherited_path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    os.set_inheritable(inherited_fd, True)
    socket_path = work / "fork.sock"
    server_log = work / "server.log"
    t0 = time.time()
    proc = scc.start_server(
        image_dir,
        server_bin,
        socket_path,
        server_log,
        timeout_s=args.timeout,
        pass_fds=(inherited_fd,),
    )
    os.close(inherited_fd)
    parent_init_wall = time.time() - t0
    log_text = server_log.read_text(encoding="utf-8", errors="replace")
    ready_line = next((l for l in log_text.splitlines() if "SERVER_READY" in l), "")
    server_pid = ""
    for token in ready_line.split(" "):
        if token.startswith("pid="):
            server_pid = token[len("pid=") :]
    check(
        "server_ready_and_inherited_fd_closed",
        "SEALED_CLEAN_SERVER_READY" in log_text
        and "inherited_fds_closed=1" in log_text,
        {"parent_init_wall_s": round(parent_init_wall, 6),
         "ready_line": ready_line, "server_pid": server_pid},
    )

    def run_child(label: str, plugin_name: str, *, workdir_mode: int = 0o700,
                  wrong_sha: bool = False, wrong_arch: bool = False,
                  make_nonfresh: bool = False, out_inside_image: bool = False) -> dict:
        cdir = fresh_dir(work / f"child_{label}", workdir_mode)
        if make_nonfresh:
            (cdir / "stale").write_text("stale\n", encoding="utf-8")
        transcript = work / f"{label}.transcript"
        isolation = work / f"{label}.isolation"
        plugin, sha = plugins[plugin_name]
        if wrong_sha:
            sha = "0" * 64
        fields = {
            "id": f"selftest-{label}",
            "arch": "x86" if wrong_arch else "arm",
            "plugin": str(plugin),
            "plugin_sha256": sha,
            "out": str(image_dir / "manifest.json") if out_inside_image else str(transcript),
            "isolation": str(isolation),
            "workdir": str(cdir),
            "cleanup": "1",
        }
        t_start = time.time()
        resp = scc.send_request(socket_path, fields, timeout_s=args.timeout)
        elapsed = time.time() - t_start
        resp["_elapsed_s"] = elapsed
        resp["_child_dir"] = str(cdir)
        resp["_transcript"] = transcript.read_text(encoding="utf-8", errors="replace") if transcript.exists() else ""
        resp["_isolation"] = isolation.read_text(encoding="utf-8", errors="replace") if isolation.exists() else ""
        resp["_child_dir_entries_after"] = sorted(os.listdir(cdir)) if cdir.exists() else []
        return resp

    # Child 1: decode obligation through the warm parent.
    r1 = run_child("decode1", "decode")
    check(
        "child1_decode_ok",
        r1.get("_kind") == "RESULT" and r1.get("rc") == "0"
        and "PLUGIN_DECODE_OK" in r1["_transcript"]
        and r1.get("parent_unchanged") == "yes"
        and r1.get("scratch_purged") == "yes"
        and r1["_child_dir_entries_after"] == [],
        {"response": {k: v for k, v in r1.items() if not k.startswith("_")},
         "child_wall_s": r1.get("child_wall_s"), "elapsed_s": round(r1["_elapsed_s"], 6)},
    )
    iso1 = dict(
        line.split("=", 1) for line in r1["_isolation"].splitlines() if "=" in line
    )
    check(
        "child1_isolation_fds_and_group",
        iso1.get("isolation_open_fds_after_close") == "0,1,2"
        and iso1.get("isolation_open_fds_at_work") == "0,1,2"
        and iso1.get("isolation_ppid") == server_pid
        and iso1.get("isolation_pid") != server_pid
        and iso1.get("isolation_pgid") == iso1.get("isolation_sid"),
        {"isolation": iso1, "server_pid": server_pid},
    )

    # Child 2: second decode obligation, same warm parent, distinct PID.
    r2 = run_child("decode2", "decode")
    check(
        "child2_second_obligation_ok",
        r2.get("_kind") == "RESULT" and r2.get("rc") == "0"
        and r2.get("parent_unchanged") == "yes"
        and r2.get("child_pid") != r1.get("child_pid"),
        {"child1_pid": r1.get("child_pid"), "child2_pid": r2.get("child_pid"),
         "child2_wall_s": r2.get("child_wall_s"), "parent_init_wall_s": round(parent_init_wall, 6)},
    )

    # Child 3: mutate HOL kernel state and the cross-module sentinel.
    r3 = run_child("mutate", "mutate")
    check(
        "child3_mutation_in_child_only",
        r3.get("_kind") == "RESULT" and r3.get("rc") == "0"
        and "PLUGIN_MUTATE present=true sentinel=12345" in r3["_transcript"]
        and r3.get("parent_unchanged") == "yes",
        {"response": {k: v for k, v in r3.items() if not k.startswith("_")},
         "transcript_tail": r3["_transcript"][-300:]},
    )

    # Child 4: fresh child must not see child 3's definition or sentinel mutation.
    r4 = run_child("clean", "clean")
    check(
        "child4_no_cross_task_state",
        r4.get("_kind") == "RESULT" and r4.get("rc") == "0"
        and "PLUGIN_CLEAN present=false sentinel=0" in r4["_transcript"]
        and r4.get("parent_unchanged") == "yes",
        {"transcript": r4["_transcript"].strip(),
         "child3_pid": r3.get("child_pid"), "child4_pid": r4.get("child_pid")},
    )

    # Trivial children: measure warm fork+load overhead.
    trivial_walls = []
    for idx in (1, 2):
        rt = run_child(f"trivial{idx}", "trivial")
        trivial_walls.append(float(rt.get("child_wall_s", "nan")))
        check(
            f"trivial_child{idx}_ok",
            rt.get("_kind") == "RESULT" and rt.get("rc") == "0"
            and "PLUGIN_TRIVIAL" in rt["_transcript"]
            and rt.get("parent_unchanged") == "yes",
            {"child_wall_s": rt.get("child_wall_s")},
        )

    # Adversarial live-server requests.
    bad = run_child("bad_sha", "trivial", wrong_sha=True)
    check("refuse_plugin_sha_mismatch", bad.get("_kind") == "REFUSED"
          and bad.get("reason") == "plugin-sha256-mismatch", bad)
    bad = run_child("bad_token", "bad_token")
    check("refuse_prohibited_plugin_token",
          bad.get("_kind") == "REFUSED"
          and str(bad.get("reason", "")).startswith("prohibited-plugin-token:"), bad)
    bad = run_child("nonfresh", "trivial", make_nonfresh=True)
    check("refuse_nonfresh_workdir", bad.get("_kind") == "REFUSED"
          and bad.get("reason") == "workdir-not-fresh", bad)
    bad = run_child("perm", "trivial", workdir_mode=0o755)
    check("refuse_non0700_workdir", bad.get("_kind") == "REFUSED"
          and bad.get("reason") == "workdir-not-0700", bad)
    bad = run_child("inside_image", "trivial", out_inside_image=True)
    check("refuse_path_inside_frozen_image", bad.get("_kind") == "REFUSED"
          and bad.get("reason") == "path-inside-frozen-image", bad)
    bad = run_child("wrong_arch", "trivial", wrong_arch=True)
    check("refuse_wrong_arch", bad.get("_kind") == "REFUSED"
          and bad.get("reason") == "arch-mismatch", bad)

    # Shut the warm server down cleanly.
    try:
        proc.terminate()
        proc.wait(timeout=10)
    except Exception:
        try:
            proc.kill()
        except Exception:
            pass
    try:
        proc._log_handle.close()  # type: ignore[attr-defined]
    except Exception:
        pass
    server_log_text = server_log.read_text(encoding="utf-8", errors="replace")
    check(
        "warm_server_no_parent_mutation_logged",
        server_log_text.count("parent_unchanged=yes") >= 6,
        {"parent_unchanged_count": server_log_text.count("parent_unchanged=yes")},
    )

    # --- fast policy/adversarial checks without another HOL init -----------
    # Image audit clean and tampered copies.
    audit = subprocess.run(
        [sys.executable, str(TOOLS / "sealed_clean_image.py"), "audit",
         "--image", str(image_dir), "--meta", str(image_dir.parent / "build/sealed_clean_meta.ml")],
        capture_output=True, text=True, check=False,
    )
    check("image_audit_clean", audit.returncode == 0 and "SEALED_CLEAN_IMAGE_AUDIT_OK" in audit.stdout,
          {"stdout": audit.stdout.strip()})
    tampered = work / "tampered_image"
    shutil.copytree(image_dir, tampered)
    manifest_obj = json.loads((tampered / "manifest.json").read_text(encoding="utf-8"))
    manifest_obj["arch"] = "x86"
    (tampered / "manifest.json").write_text(
        json.dumps(manifest_obj, sort_keys=True, indent=2) + "\n", encoding="utf-8"
    )
    audit_bad = subprocess.run(
        [sys.executable, str(TOOLS / "sealed_clean_image.py"), "audit", "--image", str(tampered)],
        capture_output=True, text=True, check=False,
    )
    check("image_audit_refuses_tampered_manifest",
          audit_bad.returncode != 0 and "SEALED_CLEAN_IMAGE_AUDIT_FAIL" in audit_bad.stderr,
          {"stderr": audit_bad.stderr.strip()})

    extra = work / "extra_image"
    shutil.copytree(image_dir, extra)
    (extra / "lib/mont_help.ml").write_text("let x = 1;;\n", encoding="utf-8")
    audit_extra = subprocess.run(
        [sys.executable, str(TOOLS / "sealed_clean_image.py"), "audit", "--image", str(extra)],
        capture_output=True, text=True, check=False,
    )
    check("image_audit_refuses_extra_mont_help_file",
          audit_extra.returncode != 0 and "image-file-set-mismatch" in audit_extra.stderr,
          {"stderr": audit_extra.stderr.strip()})

    # Preloaded Mont_help fixture is refused by the existing trust guard while
    # the sealed-clean library directory is accepted.
    preloaded = work / "preloaded_fixture"
    preloaded.mkdir()
    shutil.copyfile(image_dir / "lib/x25_prelude_arm.ml", preloaded / "x25_prelude_arm.ml")
    (preloaded / "x25_prelude_arm.cmx").write_bytes(b"")
    (preloaded / "x25_defs.cmx").write_bytes(b"")
    (preloaded / "TEKMERION_PRELOADED_IMAGE_MARKER").write_text(
        "format=tekmerion-preloaded-image-marker/v1\n"
        "marker=TEKMERION_PRELOADED_IMAGE_MARKER_V1\n"
        "kernel_replay=no\n",
        encoding="utf-8",
    )
    (preloaded / "mont_help.ml").write_text(
        'let tekmerion_preloaded_image_marker = "TEKMERION_PRELOADED_IMAGE_MARKER_V1";;\n'
        'let entries = Marshal.from_string "x" 0;;\n',
        encoding="utf-8",
    )
    (preloaded / "mont_help.cmx").write_bytes(b"")
    (preloaded / "mont_help.cmi").write_bytes(b"")
    guard_common = [
        sys.executable, str(TOOLS / "library_trust_guard.py"),
        "--task", "arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT",
        "--arch", "arm",
        "--object", str(ROOT / "research/dev-corpus/mont/bignum_montmul_dev_n4.o"),
        "--statement", str(ROOT / "research/dev-corpus/mont/query_montmul_n4.txt"),
        "--manifest", str(ROOT / "research/dev-corpus/mont/sealed-manifest.json"),
        "--extra-module", "mont_help",
    ]
    g_pre = subprocess.run(
        guard_common + ["--library-dir", str(preloaded)],
        capture_output=True, text=True, check=False,
    )
    check("trust_guard_refuses_preloaded_mont_help_library",
          g_pre.returncode == 3 and "preloaded-image-forbidden" in g_pre.stderr,
          {"rc": g_pre.returncode, "stderr_tail": g_pre.stderr.strip().splitlines()[-1:]})
    g_clean = subprocess.run(
        guard_common + ["--library-dir", str(image_dir / "lib")],
        capture_output=True, text=True, check=False,
    )
    check("trust_guard_accepts_sealed_clean_library",
          g_clean.returncode == 0 and "reason=no-preloaded-image-marker" in g_clean.stdout,
          {"rc": g_clean.returncode, "stdout": g_clean.stdout.strip()})

    # Capture driver refuses Mont_help as an extra module and refuses a
    # library dir carrying the preloaded marker, both before starting HOL.
    driver_cmd = [
        sys.executable, str(TOOLS / "sealed_clean_capture.py"),
        "--task", "arm.bignum_add.BIGNUM_ADD_CORRECT",
        "--arch", "arm",
        "--statement", str(ROOT / "research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/statement.txt"),
        "--object", str(ROOT / ".bench/s2n-bignum/arm/generic/bignum_add.o"),
        "--answer", str(ROOT / "research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/emitted.answer"),
        "--image-dir", str(image_dir),
        "--workdir", str(work / "capture_refusal"),
        "--cap", args.cap, "--timeout", str(args.timeout),
    ]
    d_extra = subprocess.run(
        driver_cmd + ["--extra-module", "mont_help"],
        capture_output=True, text=True, check=False,
    )
    check("capture_driver_refuses_mont_help_extra_module",
          d_extra.returncode == 3 and "not in the sealed-clean allowlist" in d_extra.stderr,
          {"rc": d_extra.returncode, "stderr": d_extra.stderr.strip()})
    poisoned_lib = work / "poisoned_lib"
    shutil.copytree(image_dir / "lib", poisoned_lib)
    (poisoned_lib / "TEKMERION_PRELOADED_IMAGE_MARKER").write_text(
        "format=tekmerion-preloaded-image-marker/v1\n"
        "marker=TEKMERION_PRELOADED_IMAGE_MARKER_V1\n",
        encoding="utf-8",
    )
    (poisoned_lib / "mont_help.ml").write_text(
        'let x = Marshal.from_string "x" 0;;\n', encoding="utf-8"
    )
    d_lib = subprocess.run(
        driver_cmd + ["--library-dir", str(poisoned_lib)],
        capture_output=True, text=True, check=False,
    )
    check("capture_driver_refuses_preloaded_library",
          d_lib.returncode == 3 and "library trust guard rejected" in d_lib.stderr,
          {"rc": d_lib.returncode, "stderr": d_lib.stderr.strip()[-400:]})

    # Existing sealed_capture.sh still refuses the preloaded library (plan-only).
    sc = subprocess.run(
        [
            "bash", str(TOOLS / "sealed_capture.sh"),
            "--task", "arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT",
            "--arch", "arm",
            "--statement", str(ROOT / "research/dev-corpus/mont/query_montmul_n4.txt"),
            "--library-dir", str(preloaded),
            "--extra-module", "mont_help",
            "--answer", str(ROOT / "research/dev-corpus/mont/montmul_n4_base.tactic"),
            "--object", str(ROOT / "research/dev-corpus/mont/bignum_montmul_dev_n4.o"),
            "--sealed-manifest", str(ROOT / "research/dev-corpus/mont/sealed-manifest.json"),
            "--plan-only",
        ],
        capture_output=True, text=True, check=False,
    )
    check("sealed_capture_still_refuses_preloaded_image",
          sc.returncode == 3 and "preloaded-image" in sc.stderr,
          {"rc": sc.returncode, "stderr_tail": sc.stderr.strip().splitlines()[-1:]})

    # --- startup refusal cases against the real server binary --------------
    if not args.skip_startup_refusals:
        env = os.environ.copy()
        env["LD_PRELOAD"] = "/nonexistent/tekmerion-poison.so"
        poison_sock = work / "poison_env.sock"
        poison_log = work / "poison_env.log"
        p = subprocess.run(
            [str(server_bin), "--image", str(image_dir), "--socket", str(poison_sock)],
            env=env, capture_output=True, text=True, check=False, timeout=args.timeout,
        )
        check("server_refuses_prohibited_environment",
              p.returncode == 3 and "prohibited-env:LD_PRELOAD" in p.stderr,
              {"rc": p.returncode, "stderr_tail": p.stderr.strip().splitlines()[-2:]})

        tamper_sock = work / "tamper.sock"
        tamper_log = work / "tamper.log"
        p2 = subprocess.run(
            [str(server_bin), "--image", str(tampered), "--socket", str(tamper_sock)],
            capture_output=True, text=True, check=False, timeout=args.timeout,
        )
        check("server_refuses_tampered_manifest",
              p2.returncode == 3 and "manifest-sha256-mismatch" in p2.stderr,
              {"rc": p2.returncode, "stderr_tail": p2.stderr.strip().splitlines()[-2:]})

    report = {
        "protocol": "tekmerion-sealed-clean-fork-selftest/v1",
        "image_dir": str(image_dir),
        "freeze_digest": manifest.get("freeze_digest"),
        "manifest_sha256": manifest.get("manifest_sha256")
        or sha256_file(image_dir / "manifest.json"),
        "parent_init_wall_s": round(parent_init_wall, 6),
        "trivial_child_wall_s": trivial_walls,
        "checks": checks,
        "failures": failures,
        "ok": not failures,
    }
    report_path = work / "report.json"
    report_path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(f"sealed_clean_fork_selftest: checks={len(checks)} failures={len(failures)} report={report_path}")
    if failures:
        print("sealed_clean_fork_selftest: FAIL " + ",".join(failures), file=sys.stderr)
        return 1
    print("SEALED_CLEAN_FORK_SELFTEST_OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
