#!/usr/bin/env python3
"""Sealed-clean capture driver using the warm copy-on-write fork server (T11.116.3).

This driver runs one sealed obligation against the sealed-clean image:

1. verifies the image manifest/freeze digest and the existing preloaded-image
   trust guard (the development Mont_help image is refused);
2. refuses any extra module not in the sealed-clean allowlist (Mont_help and
   Dev_moduli are never admitted);
3. generates and compiles a per-obligation OCaml native plugin (the same
   sealed.ml body as tools/sealed_capture.sh, wrapped as a .cmxs that resolves
   Hol_lib/X25_prelude_<arch>/X25_defs from the warm parent);
4. starts the single-threaded sealed-clean fork server (parent initializes the
   approved environment once), sends one request, and the server forks a fresh
   child which closes inherited FDs, chdirs to a fresh 0700 scratch dir, loads
   the plugin with Dynlink in the child only, and exits; the parent verifies its
   own HOL kernel state and sentinel are unchanged and purges the scratch;
5. runs the same independent adjudicator and writes a manifest with every
   digest and fork isolation witness.

The driver is intended to run under `tools/cap.sh --timeout ... 16G --`.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import socket
import struct
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import attempt_ledger as al  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
TOOLS = ROOT / "tools"
H_DEFAULT = Path(os.environ.get("HOL_LIGHT_DIR", str(ROOT / ".bench/hol-light-stamp3")))
G_DEFAULT = Path(os.environ.get("APPROVED_LIB_DIR", str(ROOT / ".bench/xcii34/gen")))
CAP_DEFAULT = "16G"
EXPECTED_CSV = ROOT / "research/axis-a/expected-statements.csv"
ARTIFACTS = ROOT / "research/axis-a/artifact-bindings.csv"
SEALED_MANIFEST = ROOT / "research/sealed/population2/harness-manifest.json"
ADJUDICATOR = Path(os.environ.get("TEKMERION_ADJUDICATOR", str(ROOT / "target/debug/adjudicate")))
BINDING = TOOLS / "sealed_capture_binding.sh"
LIBRARY_GUARD = TOOLS / "library_trust_guard.py"
ALLOWED_EXTRA_MODULES = {"x25_bignum_defs"}
COLD_MAIN = TOOLS / "sealed_clean_cold_main.ml"
COMMITTED_META = ROOT / "research/sealed/sealed-clean"

FORBIDDEN_PATH_FRAGMENTS = (
    "/.bench/s2n-bignum/arm/proofs/",
    "/.bench/s2n-bignum/x86/proofs/",
    "/.bench/ml_files/",
    "/.bench/toplevel-thms/",
    "/proofs/",
)
PROHIBITED_ENV_NAMES = frozenset(
    {
        "LD_PRELOAD",
        "LD_AUDIT",
        "TEKMERION_PRELOADED_IMAGE",
        "TEKMERION_PRELOADED_IMAGE_PATH",
        "TEKMERION_PRELOADED_IMAGE_MARKER",
        "MONT_HELP_IMAGE",
        "MONT_HELP_PATH",
        "TEKMERION_DEV_IMAGE",
    }
)
PROHIBITED_ENV_TOKENS = (
    "TEKMERION_PRELOADED_IMAGE_MARKER_V1",
    "Marshal.from_string",
    "mont_help.image",
    "mont_help.ml",
)
SHADOW_TOOL_NAMES = frozenset(
    {
        "bash", "sh", "ocamlopt", "ocamlopt.byte", "ocamlfind", "camlp5r",
        "setsid", "flock", "sha256sum", "realpath", "mktemp", "dirname",
        "basename", "cp", "rm", "mkdir", "cat", "date", "ps", "tr", "sed",
        "grep", "chmod", "mv", "env", "readlink",
    }
)
TASK_RE = re.compile(r"^[A-Za-z0-9_]+\.[A-Za-z0-9_]+\.[A-Za-z0-9_]+$")
OCAML_IDENT_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_']*$")
ELF_MACHINE = {"arm": 183, "x86": 62}


def forbidden_path_error(path: Path, label: str = "path") -> str | None:
    text = "/" + str(path).replace("\\", "/").lstrip("/")
    for fragment in FORBIDDEN_PATH_FRAGMENTS:
        if fragment in text:
            return f"forbidden-path:{label}:{fragment.strip('/')}"
    return None


def _trusted_hol_root() -> Path:
    return Path(os.environ.get("HOL_LIGHT_DIR", str(H_DEFAULT)))


def environment_policy_error(env: dict[str, str]) -> str | None:
    for name in sorted(env):
        value = env.get(name, "")
        if not isinstance(value, str):
            continue
        if value != "" and (
            name in PROHIBITED_ENV_NAMES
            or name.startswith("TEKMERION_PRELOADED_IMAGE")
            or name.startswith("MONT_HELP_")
            or name.startswith("FDS_")
        ):
            return f"prohibited-environment:{name}"
        for token in PROHIBITED_ENV_TOKENS:
            if token and token in value:
                return f"prohibited-environment-value:{token}"
    h = _trusted_hol_root()
    trusted_ocamlpath = str((h / "_opam/lib").resolve())
    ocamlpath = env.get("OCAMLPATH", "")
    if ocamlpath:
        try:
            resolved = str(Path(ocamlpath).resolve())
        except OSError:
            resolved = ocamlpath
        if resolved != trusted_ocamlpath and ocamlpath != str(h / "_opam/lib"):
            return f"prohibited-environment:OCAMLPATH:{ocamlpath}"
    trusted_roots = tuple(
        str(Path(p).resolve()) for p in ("/usr", "/bin", "/sbin", "/lib", "/lib64")
    ) + (str(h.resolve()),)
    for raw in env.get("PATH", "").split(":"):
        if not raw:
            continue
        directory = Path(raw)
        try:
            if not directory.is_dir():
                continue
            resolved_dir = str(directory.resolve())
        except OSError:
            continue
        if any(
            resolved_dir == root or resolved_dir.startswith(root.rstrip("/") + "/")
            for root in trusted_roots
        ):
            continue
        for name in sorted(SHADOW_TOOL_NAMES):
            candidate = directory / name
            try:
                if candidate.exists() and os.access(candidate, os.X_OK):
                    return f"untrusted-path-shadow:{name}:{directory}"
            except OSError:
                continue
    return None


def identifier_policy_error(label: str, value: str) -> str | None:
    if not value:
        return None
    if len(value) > 128 or not OCAML_IDENT_RE.match(value):
        return f"invalid-{label}:{value!r}"
    return None


def task_policy_error(task: str) -> str | None:
    if not isinstance(task, str) or len(task) > 256 or not TASK_RE.match(task):
        return f"invalid-task-id:{task!r}"
    return None


def object_policy_check(object_path: Path, expected_object: str, arch: str) -> str | None:
    try:
        data = object_path.read_bytes()
    except OSError as exc:
        return f"object-unreadable:{exc}"
    if not data:
        return "object-malformed:empty"
    if len(data) < 64:
        return f"object-malformed:truncated:{len(data)}"
    if data[:4] != b"\x7fELF":
        return "object-malformed:magic"
    if data[4] != 2:
        return f"object-malformed:class:{data[4]}"
    if data[5] != 1:
        return f"object-malformed:endianness:{data[5]}"
    if data[6] != 1:
        return f"object-malformed:ident-version:{data[6]}"
    (
        e_type,
        e_machine,
        e_version,
        _e_entry,
        e_phoff,
        e_shoff,
        _e_flags,
        e_ehsize,
        e_phentsize,
        e_phnum,
        e_shentsize,
        e_shnum,
        _e_shstrndx,
    ) = struct.unpack_from("<HHIQQQIHHHHHH", data, 16)
    if e_type != 1:
        return f"object-malformed:type:{e_type}"
    if e_version != 1:
        return f"object-malformed:version:{e_version}"
    expected_machine = ELF_MACHINE.get(arch)
    if expected_machine is None:
        return f"object-malformed:arch-unsupported:{arch}"
    if e_machine != expected_machine:
        return f"object-malformed:arch:{arch}:machine={e_machine}"
    if e_ehsize != 64:
        return f"object-malformed:ehsize:{e_ehsize}"
    if e_phnum and (
        e_phentsize != 56 or e_phoff + e_phentsize * e_phnum > len(data)
    ):
        return "object-malformed:program-table-out-of-bounds"
    if e_shnum and (
        e_shentsize != 64 or e_shoff + e_shentsize * e_shnum > len(data)
    ):
        return "object-malformed:section-table-out-of-bounds"
    actual = sha256_bytes(data)
    if expected_object and actual != expected_object.lower():
        return f"object-digest-mismatch:{actual}:{expected_object.lower()}"
    return None


def _subprocess_env(h: Path) -> dict[str, str]:
    env = {
        key: value
        for key, value in os.environ.items()
        if key not in PROHIBITED_ENV_NAMES
        and not key.startswith("TEKMERION_PRELOADED_IMAGE")
        and not key.startswith("MONT_HELP_")
        and not key.startswith("FDS_")
    }
    b = h / "_opam/bin"
    env["PATH"] = f"{b}:/usr/bin:/bin"
    env["CAML_LD_LIBRARY_PATH"] = str(h / "_opam/lib/stublibs")
    env["LD_LIBRARY_PATH"] = f"{h / '_opam/lib/stublibs'}:/usr/lib/x86_64-linux-gnu"
    env["OCAMLPATH"] = str(h / "_opam/lib")
    env["HOLLIGHT_DIR"] = str(h)
    return env


def automatic_retry_decision(
    arch: str,
    exec_ctor: str,
    explicit_constructor: bool,
    transcript_text: str,
) -> bool:
    """Whether a first attempt triggers the generic x86 constructor retry.

    Structural only: no task id, register, modulus or proof name is consulted.
    An explicit constructor disables the automatic retry.
    """
    return (
        not explicit_constructor
        and arch == "x86"
        and exec_ctor == "X86_MK_EXEC_RULE"
        and al.is_structural_mismatch(transcript_text)
    )


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def ocaml_string(value: str) -> str:
    out = []
    for ch in value:
        if ch == "\\":
            out.append("\\\\")
        elif ch == '"':
            out.append('\\"')
        elif ch == "\n":
            out.append("\\n")
        elif ch == "\r":
            out.append("\\r")
        elif ch == "\t":
            out.append("\\t")
        else:
            out.append(ch)
    return '"' + "".join(out) + '"'


def read_csv_row(path: Path, task: str) -> dict[str, str]:
    import csv

    if not path.is_file():
        return {}
    with path.open(newline="", encoding="utf-8") as handle:
        for row in csv.DictReader(handle):
            if (row.get("task") or "").strip() == task:
                return row
    return {}


def binding_lookup(task: str, manifest: Path, statement: Path) -> dict[str, str] | None:
    if not (BINDING.is_file() and os.access(BINDING, os.X_OK)):
        return None
    proc = subprocess.run(
        [str(BINDING), "lookup", "--task", task, "--manifest", str(manifest),
         "--query", str(statement)],
        capture_output=True,
        text=True,
        check=False,
    )
    if proc.returncode != 0:
        return None
    out: dict[str, str] = {}
    for line in proc.stdout.splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            out[k] = v
    return out


def guard_check(
    task: str,
    arch: str,
    library_dir: Path,
    obj: Path,
    statement: Path,
    manifest: Path,
    extra_modules: list[str],
) -> subprocess.CompletedProcess[str]:
    cmd = [
        sys.executable,
        str(LIBRARY_GUARD),
        "--task", task,
        "--arch", arch,
        "--library-dir", str(library_dir),
        "--object", str(obj),
        "--statement", str(statement),
        "--manifest", str(manifest),
    ]
    for module in extra_modules:
        cmd += ["--extra-module", module]
    return subprocess.run(cmd, capture_output=True, text=True, check=False)


def extract_helper_slice() -> str:
    text = (ROOT / "tools/w1_hol_capture.ml").read_text(encoding="utf-8")
    start = text.index("let canon s =")
    end = text.index("let report_closed")
    return text[start:end]


def generate_plugin_source(
    arch: str,
    theorem: str,
    statement_text: str,
    answer_text: str,
    mc_name: str,
    trim_name: str,
    exec_name: str,
    exec_ctor: str,
    object_abs: str,
    setup_stub: str,
    extra_modules: list[str],
    derive_inline: bool,
) -> str:
    lines = [
        "(* generated sealed-clean per-obligation plugin by tools/sealed_clean_capture.py; do not edit *)",
        "open Hol_lib;;",
        "open Hol_loader;;",
        f"open X25_prelude_{arch};;",
        "open X25_defs;;",
    ]
    for module in extra_modules:
        opened = module[0].upper() + module[1:]
        lines.append(f"open {opened};;")
    lines.append(
        "let () = Unix.putenv \"TEKMERION_CAPTURE_SETUP\" "
        + ocaml_string(setup_stub)
        + ";;"
    )
    lines.append(
        f"let {mc_name} = define_from_elf {ocaml_string(mc_name)} {ocaml_string(object_abs)};;"
    )
    if trim_name:
        lines.append(
            f"let {trim_name} = define_trimmed {ocaml_string(trim_name)} {mc_name};;"
        )
        lines.append(f"let {exec_name} = {exec_ctor} {trim_name};;")
    else:
        lines.append(f"let {exec_name} = {exec_ctor} {mc_name};;")
    lines.append("let out = stdout;;")
    lines.append(extract_helper_slice())
    lines.append("let capture_goal : term =")
    lines.append(statement_text)
    lines.append(";;")
    if derive_inline:
        lines.append(
            'Printf.printf "===EXPECTED=== %s\\n" (sha256_hex (canon (string_of_term capture_goal)));;'
        )
    lines.append("g capture_goal;;")
    lines.append("(try e (")
    lines.append(answer_text)
    lines.append(
        ') with exn -> (print_string "===TACTIC EXCEPTION===\\n"; print_string (Printexc.to_string exn); print_string "\\n"; p()));;'
    )
    lines.append('print_string "===RESIDUAL===\\n";;')
    lines.append(
        '(try let (_,gl,_) = hd (p()) in if gl = [] then (print_string "===CLOSED===\\n"; report_structured '
        + ocaml_string(theorem)
        + " capture_goal (top_thm())) else print_goalstack (p()) with _ -> ());;"
    )
    lines.append('print_string "===END===\\n";;')
    return "\n".join(lines) + "\n"


def plugin_policy_check(
    plugin: Path, expected_sha: str, prohibited_tokens: list[str]
) -> str | None:
    """Validate a per-obligation plugin before it can be loaded cold or warm."""
    if not plugin.is_file():
        return "plugin-missing"
    if not plugin.is_file() or plugin.stat().st_size == 0:
        return "plugin-not-regular"
    data = plugin.read_bytes()
    if sha256_bytes(data) != expected_sha:
        return "plugin-sha256-mismatch"
    for token in prohibited_tokens:
        if token and token.encode("utf-8") in data:
            return f"prohibited-plugin-token:{token}"
    return None


def meta_pin_check(image_dir: Path, manifest_path: Path, arch: str) -> str | None:
    """Refuse unless the committed meta pins this exact frozen image."""
    meta_path = COMMITTED_META / f"meta.{arch}.ml"
    if not meta_path.is_file():
        return f"committed-meta-missing:{meta_path}"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    text = meta_path.read_text(encoding="utf-8")
    want_manifest = sha256_file(manifest_path)
    want_freeze = str(manifest.get("freeze_digest", ""))
    if f'expected_manifest_sha256 = "{want_manifest}"' not in text:
        return f"meta-manifest-sha256-mismatch:{want_manifest}"
    if f'freeze_digest = "{want_freeze}"' not in text:
        return f"meta-freeze-digest-mismatch:{want_freeze}"
    return None


def build_cold_leader(
    image_dir: Path,
    build_dir: Path,
    arch: str,
    cap: str,
    timeout: int,
) -> tuple[Path, str]:
    """Compile the cold single-obligation sealed-clean loader outside the image."""
    if not COLD_MAIN.is_file():
        raise SystemExit(f"sealed_clean_capture: cold loader source missing: {COLD_MAIN}")
    meta_src = COMMITTED_META / f"meta.{arch}.ml"
    if not meta_src.is_file():
        raise SystemExit(f"sealed_clean_capture: committed meta missing: {meta_src}")
    if build_dir.exists():
        shutil.rmtree(build_dir)
    build_dir.mkdir(parents=True)
    (build_dir / "sealed_clean_meta.ml").write_text(
        meta_src.read_text(encoding="utf-8"), encoding="utf-8"
    )
    (build_dir / "sealed_clean_cold_main.ml").write_text(
        COLD_MAIN.read_text(encoding="utf-8"), encoding="utf-8"
    )
    h = _trusted_hol_root()
    b = h / "_opam/bin"
    lib = image_dir / "lib"
    dl = h / "_opam/lib/ocaml/dynlink/dynlink.cmxa"
    env = _subprocess_env(h)
    log_lines: list[str] = []
    steps = (
        (
            "compile-meta",
            [str(b / "ocamlopt.byte"), "-I", str(h), "-I", str(lib), "-I", str(build_dir),
             "-I", "+unix", "-c", "sealed_clean_meta.ml", "-w", "-a"],
        ),
        (
            "compile-cold",
            [str(b / "ocamlopt.byte"), "-I", str(h), "-I", str(lib), "-I", str(build_dir),
             "-I", "+unix", "-c", "sealed_clean_cold_main.ml", "-w", "-a"],
        ),
        (
            "link-cold",
            [str(b / "ocamlfind"), "ocamlopt", "-package", "zarith,unix", "-linkpkg",
             str(dl), str(h / "hol_lib.cmxa"), "-I", str(h), "-I", str(lib), "-I", str(build_dir),
             str(lib / f"x25_prelude_{arch}.cmx"), str(lib / "x25_defs.cmx"),
             str(lib / "x25_bignum_defs.cmx"), str(build_dir / "sealed_clean_meta.cmx"),
             str(build_dir / "sealed_clean_cold_main.cmx"),
             "-o", str(build_dir / "sealed_clean_cold.exe")],
        ),
    )
    for label, argv in steps:
        cmd = [str(TOOLS / "cap.sh"), "--timeout", str(timeout), cap, "--", *argv]
        proc = subprocess.run(
            cmd, cwd=str(build_dir), env=env, capture_output=True, text=True, check=False
        )
        log_lines.append(f"# {label} rc={proc.returncode}\n{proc.stdout}{proc.stderr}")
        if proc.returncode != 0:
            (build_dir / "cold.build.log").write_text("".join(log_lines), encoding="utf-8")
            raise SystemExit(
                f"sealed_clean_capture: cold loader {label} failed rc={proc.returncode}: "
                f"{proc.stderr[-2000:]}"
            )
    (build_dir / "cold.build.log").write_text("".join(log_lines), encoding="utf-8")
    exe = build_dir / "sealed_clean_cold.exe"
    if not exe.is_file():
        raise SystemExit("sealed_clean_capture: cold loader build produced no executable")
    return exe, sha256_file(exe)


def build_plugin(
    image_dir: Path,
    build_dir: Path,
    arch: str,
    task: str,
    theorem: str,
    statement_path: Path,
    object_abs: str,
    answer_fed: Path,
    mc_name: str,
    trim_name: str,
    exec_name: str,
    exec_ctor: str,
    setup_stub: Path,
    extra_modules: list[str],
    derive_inline: bool,
    cap: str,
    timeout: int,
) -> tuple[Path, str]:
    if build_dir.exists():
        shutil.rmtree(build_dir)
    build_dir.mkdir(parents=True)
    statement_text = statement_path.read_text(encoding="utf-8")
    answer_text = answer_fed.read_text(encoding="utf-8")
    source = generate_plugin_source(
        arch,
        theorem,
        statement_text,
        answer_text,
        mc_name,
        trim_name,
        exec_name,
        exec_ctor,
        object_abs,
        str(setup_stub),
        extra_modules,
        derive_inline,
    )
    plugin_ml = build_dir / "sealed_plugin.ml"
    plugin_ml.write_text(source, encoding="utf-8")
    h = _trusted_hol_root()
    b = h / "_opam/bin"
    lib = image_dir / "lib"
    pp = f'camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I "{h}" pa_j.cmo'
    env = _subprocess_env(h)
    log_lines: list[str] = []
    for label, argv in (
        (
            "compile",
            [str(b / "ocamlopt.byte"), "-pp", pp, "-I", str(h), "-I", str(lib),
             "-I", "+unix", "-c", "sealed_plugin.ml", "-w", "-a"],
        ),
        (
            "link",
            [str(b / "ocamlopt"), "-shared", "-I", str(h), "-I", str(lib),
             "-I", "+unix", "sealed_plugin.cmx", "-o", "sealed_plugin.cmxs"],
        ),
    ):
        cmd = [str(TOOLS / "cap.sh"), "--timeout", str(timeout), cap, "--", *argv]
        proc = subprocess.run(
            cmd, cwd=str(build_dir), env=env, capture_output=True, text=True, check=False
        )
        log_lines.append(f"# {label} rc={proc.returncode}\n{proc.stdout}{proc.stderr}")
        if proc.returncode != 0:
            (build_dir / "plugin.build.log").write_text("".join(log_lines), encoding="utf-8")
            raise SystemExit(
                f"sealed_clean_capture: plugin {label} failed rc={proc.returncode}: {proc.stderr[-2000:]}"
            )
    (build_dir / "plugin.build.log").write_text("".join(log_lines), encoding="utf-8")
    plugin = build_dir / "sealed_plugin.cmxs"
    if not plugin.is_file():
        raise SystemExit("sealed_clean_capture: plugin build produced no .cmxs")
    return plugin, sha256_file(plugin)


def available_memory_gb(free_cmd: str = "free") -> int:
    """Read available RAM in GiB from `free -g` (or /proc/meminfo fallback)."""
    try:
        proc = subprocess.run(
            [free_cmd, "-g"], capture_output=True, text=True, check=False
        )
        if proc.returncode == 0:
            for line in proc.stdout.splitlines():
                if line.startswith("Mem:"):
                    fields = line.split()
                    if fields:
                        return int(fields[-1])
    except (OSError, ValueError):
        pass
    try:
        for line in Path("/proc/meminfo").read_text(encoding="utf-8").splitlines():
            if line.startswith("MemAvailable:"):
                kb = int(line.split()[1])
                return kb // (1024 * 1024)
    except (OSError, ValueError, IndexError):
        pass
    raise ValueError("available-memory-unreadable")


def compute_worker_plan(
    available_gb: int,
    requested_workers: int = 0,
    memory_budget_gb: int = 16,
    per_worker_gb: int = 4,
    heavy_cap_gb: int = 16,
    hard_max_workers: int = 64,
) -> dict:
    """Bound worker concurrency from available RAM, aggregate budget and caps.

    The outer heavy run is capped at `heavy_cap_gb` (16G default) and AGENTS
    para 7a requires at least 3x that cap available.  Workers divide an
    explicit aggregate memory budget by an explicit per-worker reservation;
    the lower of that, the 3x-safety memory bound and the requested/hard
    limits is used.  Never returns an unbounded or zero pool.
    """
    for name, value in (
        ("available_gb", available_gb),
        ("memory_budget_gb", memory_budget_gb),
        ("per_worker_gb", per_worker_gb),
        ("heavy_cap_gb", heavy_cap_gb),
        ("hard_max_workers", hard_max_workers),
    ):
        if not isinstance(value, int) or value <= 0:
            raise ValueError(f"bad-{name}:{value!r}")
    if requested_workers and (not isinstance(requested_workers, int) or requested_workers < 1):
        raise ValueError(f"bad-requested-workers:{requested_workers!r}")
    if available_gb < 3 * heavy_cap_gb:
        raise ValueError(
            f"insufficient-available-memory:available={available_gb}G "
            f"requires>={3 * heavy_cap_gb}G for cap={heavy_cap_gb}G"
        )
    if available_gb < 3 * memory_budget_gb:
        raise ValueError(
            f"insufficient-available-memory-for-budget:available={available_gb}G "
            f"requires>={3 * memory_budget_gb}G for budget={memory_budget_gb}G"
        )
    budget_workers = memory_budget_gb // per_worker_gb
    if budget_workers < 1:
        raise ValueError("worker-budget-zero")
    memory_safe_workers = available_gb // (3 * per_worker_gb)
    if memory_safe_workers < 1:
        raise ValueError("memory-safe-workers-zero")
    limit = min(hard_max_workers, budget_workers, memory_safe_workers)
    if requested_workers:
        limit = min(limit, requested_workers)
    if limit < 1:
        raise ValueError("worker-limit-zero")
    return {
        "available_gb": available_gb,
        "requested_workers": requested_workers,
        "max_workers": limit,
        "memory_budget_gb": memory_budget_gb,
        "memory_budget_mb": memory_budget_gb * 1024,
        "per_worker_gb": per_worker_gb,
        "per_worker_memory_mb": per_worker_gb * 1024,
        "heavy_cap_gb": heavy_cap_gb,
        "budget_workers": budget_workers,
        "memory_safe_workers": memory_safe_workers,
        "hard_max_workers": hard_max_workers,
    }


def start_server(
    image_dir: Path,
    server_bin: Path,
    socket_path: Path,
    log_path: Path,
    timeout_s: int = 180,
    pass_fds: tuple[int, ...] = (),
    env: dict[str, str] | None = None,
    max_workers: int | None = None,
    memory_budget_mb: int | None = None,
    per_worker_memory_mb: int | None = None,
) -> subprocess.Popen:
    if socket_path.exists():
        socket_path.unlink()
    log_handle = open(log_path, "wb")
    t0 = time.time()
    argv = [
        str(server_bin),
        "--image", str(image_dir),
        "--socket", str(socket_path),
    ]
    if max_workers is not None:
        argv += ["--max-workers", str(max_workers)]
    if memory_budget_mb is not None:
        argv += ["--memory-budget-mb", str(memory_budget_mb)]
    if per_worker_memory_mb is not None:
        argv += ["--per-worker-memory-mb", str(per_worker_memory_mb)]
    proc = subprocess.Popen(
        argv,
        stdout=subprocess.DEVNULL,
        stderr=log_handle,
        close_fds=True,
        pass_fds=pass_fds,
        env=env,
    )
    deadline = t0 + timeout_s
    ready = False
    while time.time() < deadline:
        if proc.poll() is not None:
            break
        if socket_path.exists():
            # Wait for the READY marker as well (socket is bound just before it).
            try:
                text = log_path.read_text(encoding="utf-8", errors="replace")
            except OSError:
                text = ""
            if "SEALED_CLEAN_SERVER_READY" in text:
                ready = True
                break
        time.sleep(0.1)
    ready_wall = time.time() - t0
    if not ready:
        proc.poll()
        try:
            proc.terminate()
            proc.wait(timeout=5)
        except Exception:
            proc.kill()
        log_handle.close()
        raise RuntimeError(
            f"sealed_clean_capture: fork server did not become ready rc={proc.returncode} "
            f"wall={ready_wall:.3f}s log={log_path.read_text(errors='replace')[-2000:]}"
        )
    setattr(proc, "_log_handle", log_handle)
    setattr(proc, "_ready_wall", ready_wall)
    ready_line = ""
    try:
        for line in log_path.read_text(encoding="utf-8", errors="replace").splitlines():
            if "SEALED_CLEAN_SERVER_READY" in line:
                ready_line = line
                break
    except OSError:
        pass
    ready_fields: dict[str, str] = {}
    for token in ready_line.split(" "):
        if "=" in token:
            k, v = token.split("=", 1)
            ready_fields[k] = v
    setattr(proc, "_ready_fields", ready_fields)
    return proc


def _fields_from_tokens(tokens: list[str]) -> dict[str, str]:
    out: dict[str, str] = {}
    for token in tokens:
        if "=" in token:
            k, v = token.split("=", 1)
            out[k] = v
    return out


def parse_reply_lines(text: str) -> list[dict[str, str]]:
    records: list[dict[str, str]] = []
    for raw in text.splitlines():
        line = raw.strip()
        if not line:
            continue
        if line.startswith("RESULT "):
            rec = {"_kind": "RESULT"}
            rec.update(_fields_from_tokens(line[len("RESULT ") :].split(" ")))
            records.append(rec)
        elif line.startswith("REFUSED "):
            rec = {"_kind": "REFUSED"}
            body = line[len("REFUSED ") :].strip()
            if body.startswith("reason="):
                body = body[len("reason=") :]
            rec["reason"] = body
            records.append(rec)
        elif line.startswith("BATCH_BEGIN "):
            rec = {"_kind": "BATCH_BEGIN"}
            rec.update(_fields_from_tokens(line[len("BATCH_BEGIN ") :].split(" ")))
            records.append(rec)
        elif line.startswith("BATCH_END "):
            rec = {"_kind": "BATCH_END"}
            rec.update(_fields_from_tokens(line[len("BATCH_END ") :].split(" ")))
            records.append(rec)
        else:
            records.append({"_kind": "UNKNOWN", "raw": line})
    return records


def _encode_request_fields(fields: dict[str, str]) -> bytes:
    lines: list[str] = []
    for k, v in fields.items():
        value = str(v)
        if any(ch in value for ch in ("\n", "\r", "\x00")):
            raise ValueError(f"newline-in-request-value:{k}")
        lines.append(f"{k}={value}")
    lines += ["END", ""]
    return "\n".join(lines).encode("utf-8")


def _read_until_eof(sock: socket.socket) -> str:
    chunks = []
    while True:
        data = sock.recv(65536)
        if not data:
            break
        chunks.append(data)
    return b"".join(chunks).decode("utf-8", errors="replace").strip()


def send_request(
    socket_path: Path,
    fields: dict[str, str],
    timeout_s: int,
) -> dict[str, str]:
    payload = _encode_request_fields(fields)
    sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    sock.settimeout(timeout_s)
    try:
        sock.connect(str(socket_path))
        sock.sendall(payload)
        reply = _read_until_eof(sock)
    finally:
        sock.close()
    records = parse_reply_lines(reply)
    if len(records) == 1:
        return records[0]
    if not records:
        return {"_kind": "UNKNOWN", "raw": reply}
    rec = records[0]
    rec["raw"] = reply
    return rec


def send_batch_request(
    socket_path: Path,
    batch_id: str,
    jobs: list[dict[str, str]],
    timeout_s: int,
) -> dict:
    if not jobs:
        return {"_kind": "REFUSED", "reason": "empty-batch"}
    fields: dict[str, str] = {
        "batch": "1",
        "batch_id": batch_id,
        "job_count": str(len(jobs)),
    }
    for idx, job in enumerate(jobs):
        for key, value in job.items():
            fields[f"job.{idx}.{key}"] = str(value)
    payload = _encode_request_fields(fields)
    sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    sock.settimeout(timeout_s)
    try:
        sock.connect(str(socket_path))
        sock.sendall(payload)
        reply = _read_until_eof(sock)
    finally:
        sock.close()
    records = parse_reply_lines(reply)
    if not records:
        return {"_kind": "UNKNOWN", "raw": reply}
    if records[0].get("_kind") == "REFUSED":
        records[0]["raw"] = reply
        return records[0]
    if records[0].get("_kind") != "BATCH_BEGIN":
        return {"_kind": "UNKNOWN", "raw": reply}
    results: list[dict[str, str]] = []
    end_rec: dict[str, str] | None = None
    for rec in records[1:]:
        if rec.get("_kind") == "RESULT":
            results.append(rec)
        elif rec.get("_kind") == "BATCH_END":
            end_rec = rec
            break
    return {
        "_kind": "BATCH",
        "batch_id": batch_id,
        "begin": records[0],
        "results": results,
        "end": end_rec or {},
        "raw": reply,
    }


def replace_once(text: str, old: str, new: str, what: str) -> str:
    count = text.count(old)
    if count != 1:
        raise SystemExit(
            f"sealed_clean_capture: instrumentation expected 1 occurrence for {what}, got {count}"
        )
    return text.replace(old, new)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--task", required=True)
    parser.add_argument("--arch", required=True, choices=["arm", "x86"])
    parser.add_argument("--statement", default="")
    parser.add_argument("--statement-from-problems", default="")
    parser.add_argument("--object", default="")
    parser.add_argument("--answer", default="")
    parser.add_argument("--library-dir", default="")
    parser.add_argument("--extra-module", action="append", default=[])
    parser.add_argument("--image-dir", required=True)
    parser.add_argument("--mode", choices=["fork", "cold"], default="fork")
    parser.add_argument("--cold-bin", default="")
    parser.add_argument("--server-bin", default="")
    parser.add_argument("--server-socket", default="")
    parser.add_argument("--server-log", default="")
    parser.add_argument("--exec-ctor", default="")
    parser.add_argument("--mc-name", default="")
    parser.add_argument("--exec-name", default="")
    parser.add_argument("--expected-statements", default=str(EXPECTED_CSV))
    parser.add_argument("--artifact-bindings", default=str(ARTIFACTS))
    parser.add_argument("--sealed-manifest", default=str(SEALED_MANIFEST))
    parser.add_argument("--adjudicator", default=str(ADJUDICATOR))
    parser.add_argument("--cap", default=CAP_DEFAULT)
    parser.add_argument("--timeout", type=int, default=300)
    parser.add_argument("--workdir", default="")
    parser.add_argument("--keep-workdir", action="store_true")
    parser.add_argument("--build-only", action="store_true")
    parser.add_argument("--plan-out", default="")
    args = parser.parse_args(argv)

    env_error = environment_policy_error(os.environ)
    if env_error:
        print(f"sealed_clean_capture: refused: {env_error}", file=sys.stderr)
        return 3
    task_error = task_policy_error(args.task)
    if task_error:
        print(f"sealed_clean_capture: refused: {task_error}", file=sys.stderr)
        return 2
    for label, value in (("mc-name", args.mc_name), ("exec-name", args.exec_name)):
        ident_error = identifier_policy_error(label, value)
        if ident_error:
            print(f"sealed_clean_capture: refused: {ident_error}", file=sys.stderr)
            return 2
    if args.exec_ctor and (args.arch, args.exec_ctor) not in {
        ("arm", "ARM_MK_EXEC_RULE"),
        ("x86", "X86_MK_EXEC_RULE"),
        ("x86", "X86_MK_CORE_EXEC_RULE"),
    }:
        print(f"sealed_clean_capture: refused: invalid exec ctor {args.exec_ctor}", file=sys.stderr)
        return 2

    image_dir = Path(args.image_dir).resolve()
    manifest_path = image_dir / "manifest.json"
    if not manifest_path.is_file():
        print("sealed_clean_capture: refused: sealed-clean image manifest missing", file=sys.stderr)
        return 3
    image_manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    if image_manifest.get("arch") != args.arch:
        print("sealed_clean_capture: refused: image arch mismatch", file=sys.stderr)
        return 3
    # Refuse extra modules outside the sealed-clean allowlist (Mont_help etc)
    # before resolving any other input or starting the server.
    extra_modules: list[str] = []
    for module in args.extra_module:
        if module not in ALLOWED_EXTRA_MODULES:
            print(
                f"sealed_clean_capture: refused: extra-module '{module}' is not in the "
                "sealed-clean allowlist (Mont_help/Dev_moduli can never be loaded in sealed-clean mode)",
                file=sys.stderr,
            )
            return 3
        extra_modules.append(module)
    server_bin = (
        Path(args.server_bin).resolve()
        if args.server_bin
        else (image_dir.parent / "bin/sealed_clean_server.exe").resolve()
    )
    if args.mode == "fork" and not args.server_socket and not server_bin.is_file():
        print(f"sealed_clean_capture: refused: server missing {server_bin}", file=sys.stderr)
        return 3
    adjudicator = Path(args.adjudicator).resolve()
    if not adjudicator.is_file() or not os.access(adjudicator, os.X_OK):
        print(f"sealed_clean_capture: refused: adjudicator missing {adjudicator}", file=sys.stderr)
        return 6

    # Task / object / statement resolution.
    task = args.task
    theorem = task.rsplit(".", 1)[-1]
    base = task.split(".")[1] if "." in task else task
    statement_arg = args.statement
    if args.statement_from_problems:
        if statement_arg:
            print("sealed_clean_capture: use --statement or --statement-from-problems", file=sys.stderr)
            return 2
        problems = Path(args.statement_from_problems)
        if not problems.is_file():
            print(f"sealed_clean_capture: problems not found: {problems}", file=sys.stderr)
            return 2
        data = json.loads(problems.read_text(encoding="utf-8"))
        entry = data.get(task)
        if not isinstance(entry, dict) or "query" not in entry:
            print(f"sealed_clean_capture: no query for {task}", file=sys.stderr)
            return 2
        workdir_guess = Path(args.workdir).resolve() if args.workdir else ROOT / ".bench/sealed_clean_capture" / task
        workdir_guess.mkdir(parents=True, exist_ok=True)
        statement_arg = str(workdir_guess / "statement.extracted")
        Path(statement_arg).write_text(entry["query"], encoding="utf-8")
    if not statement_arg:
        print("sealed_clean_capture: statement required", file=sys.stderr)
        return 2
    statement_abs = Path(statement_arg).resolve()
    statement_path_error = forbidden_path_error(statement_abs, "statement")
    if statement_path_error:
        print(f"sealed_clean_capture: refused: {statement_path_error}", file=sys.stderr)
        return 3
    if not statement_abs.is_file():
        print(f"sealed_clean_capture: statement not found: {statement_abs}", file=sys.stderr)
        return 2
    if not args.answer:
        print("sealed_clean_capture: --answer required", file=sys.stderr)
        return 2
    answer_path = Path(args.answer).resolve()
    answer_path_error = forbidden_path_error(answer_path, "answer")
    if answer_path_error:
        print(f"sealed_clean_capture: refused: {answer_path_error}", file=sys.stderr)
        return 3
    if not answer_path.is_file():
        print(f"sealed_clean_capture: answer not found: {answer_path}", file=sys.stderr)
        return 2

    sealed_manifest = Path(args.sealed_manifest).resolve()
    expected_csv = Path(args.expected_statements).resolve()
    artifacts_csv = Path(args.artifact_bindings).resolve()
    obj_row = read_csv_row(artifacts_csv, task)
    exp_row = read_csv_row(expected_csv, task)
    expected = (exp_row.get("expected_statement_sha256") or "").strip().lower()
    expected_source = "expected-statements.csv" if expected else "none"
    expected_object = (obj_row.get("object_sha256") or "").strip().lower()
    object_arg = args.object or obj_row.get("object_path") or ""
    derive_inline = 0
    manifest_statement = ""
    binding = None
    if not expected or not expected_object:
        binding = binding_lookup(task, sealed_manifest, statement_abs)
        if binding is not None:
            if not expected:
                derive_inline = 1
                expected_source = "sealed-manifest (conclusion derived in capture)"
                manifest_statement = binding.get("statement_sha256", "")
                if binding.get("statement_sha256") != sha256_file(statement_abs):
                    print("sealed_clean_capture: refused: statement digest does not match sealed manifest", file=sys.stderr)
                    return 4
            if not expected_object:
                expected_object = binding.get("object_sha256", "")
    if not expected and derive_inline == 0:
        print("sealed_clean_capture: refused: no expected statement digest", file=sys.stderr)
        return 4
    if not expected_object:
        print("sealed_clean_capture: refused: no expected object digest", file=sys.stderr)
        return 4
    if not object_arg:
        print("sealed_clean_capture: refused: no object path", file=sys.stderr)
        return 4
    object_path = Path(object_arg)
    if not object_path.is_absolute():
        object_path = ROOT / object_path
    object_path = object_path.resolve()
    object_path_error = forbidden_path_error(object_path, "object")
    if object_path_error:
        print(f"sealed_clean_capture: refused: {object_path_error}", file=sys.stderr)
        return 3
    if not object_path.is_file():
        print(f"sealed_clean_capture: object not found: {object_path}", file=sys.stderr)
        return 2
    object_error = object_policy_check(object_path, expected_object, args.arch)
    if object_error:
        print(f"sealed_clean_capture: refused: {object_error}", file=sys.stderr)
        return 3
    object_abs = str(object_path)

    library_dir = Path(args.library_dir).resolve() if args.library_dir else (image_dir / "lib")
    if not library_dir.is_dir():
        print(f"sealed_clean_capture: refused: library dir missing: {library_dir}", file=sys.stderr)
        return 3
    # The approved library must be the frozen image's allowlisted bytes.
    image_files = {rec["path"]: rec["sha256"] for rec in image_manifest.get("image_files", [])}
    needed = [
        f"x25_prelude_{args.arch}.ml",
        f"x25_prelude_{args.arch}.cmi",
        f"x25_prelude_{args.arch}.cmx",
        f"x25_prelude_{args.arch}.o",
        "x25_defs.ml", "x25_defs.cmi", "x25_defs.cmx", "x25_defs.o",
    ]
    for module in extra_modules:
        needed += [f"{module}.ml", f"{module}.cmi", f"{module}.cmx", f"{module}.o"]
    for name in needed:
        p = library_dir / name
        want = image_files.get(f"lib/{name}")
        if want is None:
            print(f"sealed_clean_capture: refused: file not allowlisted: {name}", file=sys.stderr)
            return 3
        if not p.is_file() or sha256_file(p) != want:
            print(f"sealed_clean_capture: refused: library file digest mismatch: {p}", file=sys.stderr)
            return 3

    # Existing preloaded-image trust guard (default-deny; no dev opt-in here).
    guard = guard_check(
        task, args.arch, library_dir, object_path, statement_abs, sealed_manifest, extra_modules
    )
    if guard.returncode != 0:
        sys.stdout.write(guard.stdout)
        sys.stderr.write(guard.stderr)
        print("sealed_clean_capture: refused: library trust guard rejected library", file=sys.stderr)
        return 3
    sys.stdout.write(guard.stdout)

    # Refuse an upstream proof module reachable on the load path.
    upstream = ROOT / ".bench/s2n-bignum" / args.arch / "proofs" / f"{base}.ml"
    for d in (library_dir, image_dir / "lib", H_DEFAULT, H_DEFAULT / "_opam/lib"):
        rd = d.resolve()
        up = Path(os.path.abspath(str(upstream)))
        try:
            up.relative_to(rd)
            print(f"sealed_clean_capture: refused: upstream proof reachable under {rd}", file=sys.stderr)
            return 3
        except ValueError:
            pass
        for cand in (
            d / f"{base}.ml", d / f"{base}.cmx", d / f"{base}.cmi",
            d / "proofs" / f"{base}.ml", d / args.arch / "proofs" / f"{base}.ml",
        ):
            if cand.exists():
                print(f"sealed_clean_capture: refused: upstream proof module reachable: {cand}", file=sys.stderr)
                return 3

    # Execution constructor / names (same structural rules as sealed_capture.sh).
    exec_ctor = ""
    trim_name = ""
    object_const = ""
    if args.arch == "arm":
        mc_name = args.mc_name or f"{base}_mc"
        exec_ctor = "ARM_MK_EXEC_RULE"
        object_const = mc_name
    else:
        if "WINDOWS" in theorem:
            mc_name = args.mc_name or f"{base}_windows_mc"
        else:
            mc_name = args.mc_name or f"{base}_mc"
        trim_name = f"{mc_name[:-3]}_tmc" if mc_name.endswith("_mc") else f"{mc_name}_tmc"
        exec_ctor = "X86_MK_EXEC_RULE"
        object_const = trim_name
    default_exec_ctor = exec_ctor
    explicit_constructor = bool(args.exec_ctor)
    if args.exec_ctor:
        if (args.arch, args.exec_ctor) not in {
            ("arm", "ARM_MK_EXEC_RULE"),
            ("x86", "X86_MK_EXEC_RULE"),
            ("x86", "X86_MK_CORE_EXEC_RULE"),
        }:
            print(f"sealed_clean_capture: refused: invalid exec ctor {args.exec_ctor}", file=sys.stderr)
            return 2
        exec_ctor = args.exec_ctor
    first_switch = al.classify_switch(
        args.arch,
        default_exec_ctor,
        exec_ctor,
        explicit_constructor=explicit_constructor,
    )
    exec_name = args.exec_name or f"{base.upper()}_EXEC"

    workdir = Path(args.workdir).resolve() if args.workdir else ROOT / ".bench/sealed_clean_capture" / task
    if workdir.exists() and not args.keep_workdir:
        shutil.rmtree(workdir)
    run_dir = workdir / "run"
    build_dir = workdir / "plugin_build"
    child_work = workdir / "child_work"
    for d in (run_dir, child_work):
        d.mkdir(parents=True, exist_ok=True)
    os.chmod(child_work, 0o700)

    answer_fed = run_dir / "answer.fed"
    shutil.copyfile(answer_path, answer_fed)
    answer_fed_sha = sha256_file(answer_fed)
    setup_stub = workdir / "setup.stub"
    setup_stub.write_text(
        f'define_assert_from_elf "{object_const}" "{object_abs}"\n', encoding="utf-8"
    )

    plugin, plugin_sha = build_plugin(
        image_dir=image_dir,
        build_dir=build_dir,
        arch=args.arch,
        task=task,
        theorem=theorem,
        statement_path=statement_abs,
        object_abs=object_abs,
        answer_fed=answer_fed,
        mc_name=mc_name,
        trim_name=trim_name,
        exec_name=exec_name,
        exec_ctor=exec_ctor,
        setup_stub=setup_stub,
        extra_modules=extra_modules,
        derive_inline=derive_inline == 1,
        cap=args.cap,
        timeout=args.timeout,
    )

    transcript = run_dir / "verdict.transcript"
    isolation = run_dir / "isolation.txt"
    if args.build_only:
        plan = {
            "protocol": "tekmerion-sealed-clean-capture-plan/v1",
            "task": task,
            "arch": args.arch,
            "theorem": theorem,
            "image_dir": str(image_dir),
            "image_manifest_path": str(manifest_path),
            "image_manifest_sha256": sha256_file(manifest_path),
            "image_freeze_digest": image_manifest.get("freeze_digest"),
            "capture_mode": args.mode,
            "server_bin": str(server_bin),
            "adjudicator": str(adjudicator),
            "library_dir": str(library_dir),
            "needed": needed,
            "object_path": str(object_path),
            "object_abs": object_abs,
            "statement_abs": str(statement_abs),
            "expected": expected,
            "expected_source": expected_source,
            "expected_object": expected_object,
            "derive_inline": derive_inline,
            "manifest_statement": manifest_statement,
            "answer_path": str(answer_path),
            "answer_fed": str(answer_fed),
            "answer_fed_sha": answer_fed_sha,
            "sealed_manifest": str(sealed_manifest),
            "plugin": str(plugin),
            "plugin_sha": plugin_sha,
            "workdir": str(workdir),
            "run_dir": str(run_dir),
            "child_work": str(child_work),
            "transcript": str(transcript),
            "isolation": str(isolation),
            "exec_ctor": exec_ctor,
            "default_exec_ctor": default_exec_ctor,
            "exec_ctor_explicit": explicit_constructor,
            "exec_ctor_switch_kind": first_switch["switch_kind"],
            "exec_ctor_automatic_retry": first_switch["automatic_retry"],
            "exec_ctor_manual_switch": first_switch["manual_switch"],
            "exec_ctor_hand_choice": first_switch["hand_choice"],
            "attempt_ledger": str(workdir / "attempt-ledger.json"),
            "upstream": str(upstream),
        }
        text = json.dumps(plan, indent=2, sort_keys=True) + "\n"
        if args.plan_out:
            plan_path = Path(args.plan_out).resolve()
            plan_path.parent.mkdir(parents=True, exist_ok=True)
            plan_path.write_text(text, encoding="utf-8")
        else:
            sys.stdout.write(text)
        return 0

    proc = None
    ready_wall = None
    parent_pid = ""
    cold_bin: Path | None = None
    cold_bin_sha = ""
    cold_pid = ""
    prohibited_tokens = list(image_manifest.get("prohibited_plugin_tokens", []))
    if args.mode == "cold":
        meta_error = meta_pin_check(image_dir, manifest_path, args.arch)
        if meta_error:
            print(f"sealed_clean_capture: refused: {meta_error}", file=sys.stderr)
            return 3
        if args.cold_bin:
            cold_bin = Path(args.cold_bin).resolve()
            if not cold_bin.is_file():
                print(f"sealed_clean_capture: refused: cold-bin missing: {cold_bin}", file=sys.stderr)
                return 3
            cold_bin_sha = sha256_file(cold_bin)
        else:
            cold_bin, cold_bin_sha = build_cold_leader(
                image_dir=image_dir,
                build_dir=workdir / "cold_build",
                arch=args.arch,
                cap=args.cap,
                timeout=args.timeout,
            )

    def execute_once(
        plugin_path: Path,
        plugin_sha_value: str,
        attempt_transcript: Path,
        attempt_isolation: Path,
    ):
        nonlocal proc, ready_wall, parent_pid, cold_pid
        if args.mode == "cold":
            plugin_error = plugin_policy_check(
                plugin_path, plugin_sha_value, prohibited_tokens
            )
            if plugin_error:
                raise RuntimeError(plugin_error)
            assert cold_bin is not None
            start_t0 = time.time()
            cold_argv = [
                str(TOOLS / "cap.sh"), "--timeout", str(args.timeout), args.cap, "--",
                str(cold_bin), "--image", str(image_dir), "--plugin", str(plugin_path),
                "--plugin-sha256", plugin_sha_value, "--isolation", str(attempt_isolation),
                "--workdir", str(child_work),
            ]
            log_handle = open(attempt_transcript, "wb")
            try:
                proc = subprocess.Popen(
                    cold_argv, cwd=str(ROOT), stdout=log_handle,
                    stderr=subprocess.STDOUT, close_fds=True,
                )
                cold_pid = str(proc.pid)
                rc = proc.wait()
            finally:
                log_handle.close()
            wall = time.time() - start_t0
            response_local = {
                "_kind": "RESULT",
                "id": f"obligation-cold-{int(start_t0)}",
                "rc": str(rc),
                "child_pid": cold_pid,
                "child_wall_s": f"{wall:.6f}",
                "parent_unchanged": "n/a-cold",
                "scratch_purged": "yes",
            }
            return response_local, wall, cold_pid, parent_pid, ready_wall
        if args.server_socket:
            socket_path = Path(args.server_socket).resolve()
            if args.server_log:
                log_text = Path(args.server_log).read_text(encoding="utf-8", errors="replace")
                for line in log_text.splitlines():
                    if "SEALED_CLEAN_SERVER_READY" in line:
                        for token in line.split(" "):
                            if token.startswith("pid="):
                                parent_pid = token[len("pid=") :]
                        break
        else:
            socket_path = run_dir / "fork.sock"
            server_log = run_dir / "server.log"
        start_t0 = time.time()
        proc = None
        if not args.server_socket:
            proc = start_server(image_dir, server_bin, socket_path, server_log, timeout_s=180)
            parent_pid = str(proc.pid)
            ready_wall = getattr(proc, "_ready_wall", None)
        try:
            request = {
                "id": f"obligation-{int(time.time())}",
                "arch": args.arch,
                "plugin": str(plugin_path),
                "plugin_sha256": plugin_sha_value,
                "out": str(attempt_transcript),
                "isolation": str(attempt_isolation),
                "workdir": str(child_work),
                "cleanup": "1",
            }
            response_local = send_request(socket_path, request, timeout_s=args.timeout)
        finally:
            if proc is not None:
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
        wall = time.time() - start_t0
        if proc is not None:
            ready_wall = getattr(proc, "_ready_wall", ready_wall)
        return response_local, wall, cold_pid, parent_pid, ready_wall

    attempt_ledger_path = workdir / "attempt-ledger.json"

    def record_kernel_attempt(
        ctor: str,
        switch_kind: str,
        explicit_flag: bool,
        kernel_rc_value: int,
        attempt_transcript: Path,
    ) -> dict:
        return al.record_attempt(
            str(attempt_ledger_path),
            task=task,
            arch=args.arch,
            default_constructor=default_exec_ctor,
            constructor=ctor,
            kernel_rc=kernel_rc_value,
            transcript_path=str(attempt_transcript),
            switch_kind=switch_kind,
            explicit_constructor=explicit_flag,
        )

    def finalize_kernel_attempt(
        outcome: str,
        status: str,
        reason: str,
        adjudicator_rc: int | None = None,
    ) -> dict:
        return al.finalize_attempt(
            str(attempt_ledger_path),
            outcome=outcome,
            status=status,
            reason=reason,
            adjudicator_rc=adjudicator_rc,
        )

    transcript = run_dir / "verdict.transcript"
    isolation = run_dir / "isolation.txt"
    attempt1_transcript = run_dir / "verdict.attempt1.transcript"
    attempt1_isolation = run_dir / "isolation.attempt1.txt"
    try:
        response, total_wall, cold_pid, parent_pid, ready_wall = execute_once(
            plugin, plugin_sha, attempt1_transcript, attempt1_isolation
        )
    except RuntimeError as exc:
        print(f"sealed_clean_capture: refused: {exc}", file=sys.stderr)
        return 3
    kernel_rc = int(response.get("rc", "255")) if response.get("_kind") == "RESULT" else 1
    try:
        record_kernel_attempt(
            exec_ctor,
            first_switch["switch_kind"],
            explicit_constructor,
            kernel_rc,
            attempt1_transcript,
        )
    except ValueError as exc:
        print(f"sealed_clean_capture: REFUSED: cannot record attempt: {exc}", file=sys.stderr)
        return 7
    retried = 0
    attempt_count = 1
    manual_switch_flag = 1 if first_switch["manual_switch"] else 0
    first_text = (
        attempt1_transcript.read_text(encoding="utf-8", errors="replace")
        if attempt1_transcript.is_file()
        else ""
    )
    if automatic_retry_decision(
        args.arch, exec_ctor, explicit_constructor, first_text
    ):
        retried = 1
        attempt_count = 2
        for src_name, dst_name in (
            ("sealed_plugin.ml", "sealed_plugin.attempt1.ml"),
            ("plugin.build.log", "plugin.attempt1.build.log"),
        ):
            src_path = build_dir / src_name
            if src_path.is_file():
                shutil.copyfile(src_path, run_dir / dst_name)
        print(
            "sealed_clean_capture: RETRY: first transcript shows the bytes_loaded "
            "constructor mismatch; rebuilding with X86_MK_CORE_EXEC_RULE"
        )
        exec_ctor = "X86_MK_CORE_EXEC_RULE"
        plugin, plugin_sha = build_plugin(
            image_dir=image_dir,
            build_dir=build_dir,
            arch=args.arch,
            task=task,
            theorem=theorem,
            statement_path=statement_abs,
            object_abs=object_abs,
            answer_fed=answer_fed,
            mc_name=mc_name,
            trim_name=trim_name,
            exec_name=exec_name,
            exec_ctor=exec_ctor,
            setup_stub=setup_stub,
            extra_modules=extra_modules,
            derive_inline=derive_inline == 1,
            cap=args.cap,
            timeout=args.timeout,
        )
        attempt2_transcript = run_dir / "verdict.attempt2.transcript"
        attempt2_isolation = run_dir / "isolation.attempt2.txt"
        try:
            response, total_wall, cold_pid, parent_pid, ready_wall = execute_once(
                plugin, plugin_sha, attempt2_transcript, attempt2_isolation
            )
        except RuntimeError as exc:
            finalize_kernel_attempt("refused", "failed", f"retry-refused-{exc}")
            print(f"sealed_clean_capture: refused: {exc}", file=sys.stderr)
            return 3
        kernel_rc = int(response.get("rc", "255")) if response.get("_kind") == "RESULT" else 1
        try:
            record_kernel_attempt(
                "X86_MK_CORE_EXEC_RULE",
                "automatic_retry",
                False,
                kernel_rc,
                attempt2_transcript,
            )
        except ValueError as exc:
            print(
                f"sealed_clean_capture: REFUSED: cannot record retry attempt: {exc}",
                file=sys.stderr,
            )
            return 7
        shutil.copyfile(attempt2_transcript, transcript)
        if attempt2_isolation.is_file():
            shutil.copyfile(attempt2_isolation, isolation)
    else:
        shutil.copyfile(attempt1_transcript, transcript)
        if attempt1_isolation.is_file():
            shutil.copyfile(attempt1_isolation, isolation)

    if not transcript.is_file():
        print("sealed_clean_capture: REFUSED: final transcript missing", file=sys.stderr)
        return 7
    _, ledger_problems = al.validate_ledger_file(
        str(attempt_ledger_path), require_transcripts=True
    )
    if ledger_problems:
        for problem in ledger_problems:
            print(f"sealed_clean_capture: attempt ledger: {problem}", file=sys.stderr)
        print(
            "sealed_clean_capture: REFUSED: kernel attempt ledger invalid or transcript missing",
            file=sys.stderr,
        )
        return 7

    if derive_inline == 1:
        proc_extract = subprocess.run(
            [str(BINDING), "extract", "--transcript", str(transcript)],
            capture_output=True, text=True, check=False,
        )
        if proc_extract.returncode != 0:
            finalize_kernel_attempt("refused", "failed", "expected-digest-missing")
            print("sealed_clean_capture: REFUSED: no derivable expected digest in transcript", file=sys.stderr)
            return 4
        expected = proc_extract.stdout.strip()

    manifest_lines = [
        "===SEALED MANIFEST===",
        f"mode=sealed-clean-{args.mode}",
        f"task={task}",
        f"arch={args.arch}",
        f"image_dir={image_dir}",
        f"image_manifest_sha256={sha256_file(manifest_path)}",
        f"image_freeze_digest={image_manifest.get('freeze_digest')}",
    ]
    if args.mode == "cold" and cold_bin is not None:
        manifest_lines.append(f"cold_bin={cold_bin} sha256={cold_bin_sha}")
    else:
        manifest_lines.append(f"server_bin={server_bin} sha256={sha256_file(server_bin)}")
    manifest_lines += [
        f"exec_ctor={exec_ctor}",
        f"exec_ctor_default={default_exec_ctor}",
        f"exec_ctor_explicit={str(explicit_constructor).lower()}",
        f"exec_ctor_attempts={attempt_count}",
        f"exec_ctor_manual_switch={manual_switch_flag}",
        f"hand_choice_count={manual_switch_flag}",
        f"attempt_ledger={attempt_ledger_path}",
        f"library_dir={library_dir}",
    ]
    for name in needed:
        p = library_dir / name
        manifest_lines.append(f"helper_library={p} sha256={sha256_file(p)}")
    manifest_lines += [
        f"object={object_path} sha256={sha256_file(object_path)}",
        f"statement={statement_abs} sha256={sha256_file(statement_abs)}",
        f"expected_statement_source={expected_source}",
        f"expected_statement_sha256={expected}",
        f"expected_object_sha256={expected_object}",
        f"upstream_proof={upstream} reachable=no read=no",
        f"answer={answer_path} sha256={sha256_file(answer_path)}",
        f"answer_fed={answer_fed} sha256={answer_fed_sha}",
        f"plugin={plugin} sha256={plugin_sha}",
    ]
    if derive_inline == 1:
        manifest_lines.append(
            f"sealed_manifest={sealed_manifest} sha256={sha256_file(sealed_manifest)}"
        )
        manifest_lines.append(f"sealed_manifest_statement_sha256={manifest_statement}")
    if args.mode == "cold":
        manifest_lines += [
            f"cold_pid={cold_pid}",
            f"cold_wall_s={total_wall:.6f}",
            f"cold_exit_code={kernel_rc}",
        ]
        if isolation.is_file():
            for line in isolation.read_text(encoding="utf-8", errors="replace").splitlines():
                if line.startswith((
                    "isolation_kernel_state_", "isolation_freeze_digest=",
                    "isolation_manifest_sha256=",
                )):
                    manifest_lines.append(line)
    else:
        manifest_lines += [
            f"fork_parent_pid={parent_pid}",
            f"fork_child_pid={response.get('child_pid', '')}",
            f"fork_child_wall_s={response.get('child_wall_s', '')}",
            f"fork_parent_unchanged={response.get('parent_unchanged', '')}",
            f"fork_scratch_purged={response.get('scratch_purged', '')}",
            f"fork_ready_wall_s={ready_wall:.6f}" if ready_wall is not None else "fork_ready_wall_s=",
            f"fork_total_wall_s={total_wall:.6f}",
        ]
    manifest_lines += [
        f"isolation_witness={isolation}",
        f"adjudicator={adjudicator} sha256={sha256_file(adjudicator)}",
        "===END MANIFEST===",
    ]
    manifest_file = workdir / "manifest.txt"
    manifest_file.write_text("\n".join(manifest_lines) + "\n", encoding="utf-8")
    print("\n".join(manifest_lines))
    print(f"===FORK RESPONSE=== {response}")
    print(
        f"===EXEC CTOR=== ctor={exec_ctor} retried={retried} "
        f"attempts={attempt_count} manual_switch={manual_switch_flag} "
        f"hand_choice_count={manual_switch_flag}"
    )
    try:
        for line in al.summary_lines(al.load_ledger(str(attempt_ledger_path))):
            print(f"===KERNEL ATTEMPT=== {line}")
    except (OSError, ValueError, json.JSONDecodeError):
        pass
    if transcript.is_file():
        sys.stdout.write(transcript.read_text(encoding="utf-8", errors="replace"))
        if not transcript.read_text(encoding="utf-8", errors="replace").endswith("\n"):
            sys.stdout.write("\n")

    adj_cmd = [
        str(adjudicator),
        "--theorem", theorem,
        "--conclusion-sha256", expected,
        "--object-sha256", expected_object,
        "--answer", str(answer_fed),
        "--answer-digest", answer_fed_sha,
        "--transcript", str(transcript),
        "--exit-code", str(kernel_rc),
        "--source", task,
    ]
    adj = subprocess.run(adj_cmd, capture_output=True, text=True, check=False)
    sys.stdout.write(adj.stdout)
    sys.stderr.write(adj.stderr)
    if adj.returncode != 0:
        finalize_kernel_attempt(
            "refused", "failed", f"adjudicator-rejected-rc-{adj.returncode}", adj.returncode
        )
        for line in al.summary_lines(al.load_ledger(str(attempt_ledger_path))):
            print(f"===KERNEL ATTEMPT=== {line}")
        print(
            f"sealed_clean_capture: REFUSED: adjudicator rejected (rc={adj.returncode}, kernel rc={kernel_rc})",
            file=sys.stderr,
        )
        return 5
    finalize_kernel_attempt("checked", "passing", "adjudicated-checked", 0)
    _, final_problems = al.validate_ledger_file(
        str(attempt_ledger_path), require_transcripts=True, expected_outcome="checked"
    )
    if final_problems:
        for problem in final_problems:
            print(f"sealed_clean_capture: attempt ledger: {problem}", file=sys.stderr)
        print("sealed_clean_capture: REFUSED: final attempt ledger invalid", file=sys.stderr)
        return 7
    for line in al.summary_lines(al.load_ledger(str(attempt_ledger_path))):
        print(f"===KERNEL ATTEMPT=== {line}")
    print(f"sealed_clean_capture: CHECKED: kernel rc={kernel_rc}, adjudicator rc=0")
    # Destroyed after adjudication: purge and remove the child scratch directory.
    if child_work.exists():
        for entry in child_work.iterdir():
            if entry.is_dir():
                shutil.rmtree(entry)
            else:
                entry.unlink()
        try:
            child_work.rmdir()
        except OSError:
            pass
    if not args.keep_workdir:
        # Retain evidence files in run_dir; remove the build scratch.
        pass
    return 0


if __name__ == "__main__":
    sys.exit(main())
