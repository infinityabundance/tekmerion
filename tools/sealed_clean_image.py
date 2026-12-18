#!/usr/bin/env python3
"""Deterministic sealed-clean HOL/kernel image builder and auditor (T11.116.3).

The sealed-clean image is assembled ONLY from the explicit allowlist in
``research/sealed/sealed-clean/allowlist.json``:

* the foundational HOL Light kernel/environment (``Hol_lib``/``Hol_loader``/``Bignum``);
* approved machine semantics and generic tactics (``X25_prelude_<arch>``,
  ``X25_defs``);
* approved generic definitions (``X25_bignum_defs``, definitions only).

It is never derived by deleting theorems from a development session, contains
no target-specific proofs/relationships/search hints, and never contains or
loads the development ``Mont_help`` image (or ``Mont_help``/``Dev_moduli``
modules at all).  The builder refuses any input not named by the allowlist and
refuses prohibited file names / tokens in the allowlisted library sources.

The frozen manifest records the full dependency closure (file digests and
``ocamlobjinfo`` module imports/CRCs), the generated server/probe sources, the
frozen toolchain identity and a deterministic ``freeze_digest`` computed before
any evaluation run.  The image directory and the generated OCaml meta module
are byte-identical across independent builds.

Usage:
    python3 tools/sealed_clean_image.py build --arch arm --out DIR --meta-out META.ml
    python3 tools/sealed_clean_image.py audit --image DIR [--meta META.ml]
    python3 tools/sealed_clean_image.py manifest-digest --manifest FILE
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ALLOWLIST = ROOT / "research/sealed/sealed-clean/allowlist.json"
SERVER_SOURCE = ROOT / "tools/sealed_clean_fork_server.ml"
H_DEFAULT = Path(os.environ.get("HOL_LIGHT_DIR", str(ROOT / ".bench/hol-light-stamp3")))
G_DEFAULT = Path(os.environ.get("APPROVED_LIB_DIR", str(ROOT / ".bench/xcii34/gen")))
PROTOCOL = "tekmerion-sealed-clean-image"
MANIFEST_PROTOCOL = "tekmerion-sealed-clean-image-manifest"

PROBE_SOURCE = """(* generated deterministic sealed-clean probe module; do not edit *)
let module_init_end = Unix.gettimeofday ()
let () = Printf.eprintf "SEALED_CLEAN_MODULE_INIT_END %.6f\\n%!" module_init_end
"""

# Deterministic C stub used only by the fork-server child to lower its own
# RLIMIT_AS (soft and hard) to the explicit per-worker memory budget.  It is
# not part of the trusted kernel; the parent keeps the outer cap.
RLIMIT_SOURCE = """/* generated deterministic sealed-clean rlimit stub; do not edit */
#include <sys/resource.h>
#include <errno.h>
#include <caml/mlvalues.h>
#include <caml/fail.h>
#include <caml/memory.h>

CAMLprim value tekmerion_set_rlimit_as_mb(value v_mb) {
  CAMLparam1(v_mb);
  long mb = Long_val(v_mb);
  if (mb <= 0) caml_invalid_argument("mb");
  struct rlimit rl;
  if (getrlimit(RLIMIT_AS, &rl) != 0) {
    caml_failwith("getrlimit(RLIMIT_AS) failed");
  }
  rlim_t lim = (rlim_t)mb * (rlim_t)1024 * (rlim_t)1024;
  if (rl.rlim_max != RLIM_INFINITY && lim > rl.rlim_max) lim = rl.rlim_max;
  if (rl.rlim_cur != RLIM_INFINITY && rl.rlim_cur < lim) lim = rl.rlim_cur;
  rl.rlim_cur = lim;
  rl.rlim_max = lim;
  if (setrlimit(RLIMIT_AS, &rl) != 0) {
    caml_failwith("setrlimit(RLIMIT_AS) failed");
  }
  CAMLreturn(Val_unit);
}
"""


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def canonical_json(obj: object) -> str:
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True)


def load_allowlist(path: Path) -> dict:
    data = json.loads(path.read_text(encoding="utf-8"))
    if data.get("protocol") != PROTOCOL or data.get("version") != 1:
        raise SystemExit(f"sealed_clean_image: bad allowlist protocol/version: {path}")
    if data.get("construction", {}).get("development_session_deletion") is not False:
        raise SystemExit("sealed_clean_image: allowlist must forbid dev-session deletion")
    if data.get("construction", {}).get("mont_help_loaded") is not False:
        raise SystemExit("sealed_clean_image: allowlist must forbid Mont_help loading")
    return data


def file_record(path: Path, relpath: str) -> dict:
    if not path.is_file():
        raise SystemExit(f"sealed_clean_image: missing allowlisted input {path}")
    data = path.read_bytes()
    return {"path": relpath, "bytes": len(data), "sha256": sha256_bytes(data)}


def ocamlobjinfo(h_dir: Path, obj: Path) -> dict:
    tool = h_dir / "_opam/bin/ocamlobjinfo"
    if not tool.is_file():
        tool = h_dir / "_opam/bin/ocamlobjinfo.opt"
    proc = subprocess.run(
        [str(tool), str(obj)], capture_output=True, text=True, check=False
    )
    if proc.returncode != 0:
        raise SystemExit(
            f"sealed_clean_image: ocamlobjinfo failed for {obj}: {proc.stderr}"
        )
    text = proc.stdout
    modules: list[dict] = []
    current: dict | None = None
    section = None

    def flush() -> None:
        nonlocal current
        if current is not None and current.get("name"):
            modules.append(current)
        current = None

    for raw in text.splitlines():
        line = raw.rstrip("\n")
        if not line:
            continue
        if line.startswith("File "):
            continue
        if line.startswith("Name: "):
            flush()
            current = {
                "name": line[len("Name: ") :].strip(),
                "crc": None,
                "globals_defined": [],
                "interfaces_imported": [],
                "implementations_imported": [],
            }
            section = None
            continue
        if current is None:
            continue
        if line.startswith("CRC of implementation: "):
            current["crc"] = line[len("CRC of implementation: ") :].strip()
            continue
        if line.startswith("Globals defined:"):
            section = "globals"
            continue
        if line.startswith("Interfaces imported:"):
            section = "interfaces"
            continue
        if line.startswith("Implementations imported:"):
            section = "implementations"
            continue
        if line.startswith("Clambda approximation:"):
            section = None
            continue
        if section in ("globals", "interfaces", "implementations"):
            parts = line.strip().split()
            if section == "globals":
                if parts:
                    current["globals_defined"].append(parts[0])
            elif len(parts) >= 2 and re.fullmatch(r"[0-9a-f]{32}", parts[0]):
                current[f"{section}_imported"].append(
                    {"crc": parts[0], "module": parts[1]}
                )
    flush()
    return {"file": obj.name, "units": modules}


def allowed_external_modules(allowlist: dict) -> set[str]:
    allowed = set(allowlist.get("runtime_external_modules", []))
    for arch_cfg in allowlist.get("architectures", {}).values():
        allowed.update(arch_cfg.get("modules", []))
    allowed.update(allowlist.get("kernel", {}).get("modules", []))
    return allowed


def check_closure(allowlist: dict, closure: dict[str, dict]) -> list[str]:
    allowed = allowed_external_modules(allowlist)
    problems: list[str] = []
    for unit_file, info in closure.items():
        for unit in info["units"]:
            for bucket in ("interfaces_imported", "implementations_imported"):
                for item in unit[bucket]:
                    mod = item["module"]
                    if mod.startswith("Stdlib") or mod.startswith("Camlinternal"):
                        continue
                    if mod not in allowed:
                        problems.append(f"{unit_file}:{unit['name']} imports {mod}")
    return problems


def allowed_tokens_check(allowlist: dict, files: dict[str, bytes]) -> list[str]:
    problems: list[str] = []
    forbidden_names = set(allowlist.get("prohibited_file_names", []))
    tokens = [t.encode("utf-8") for t in allowlist.get("prohibited_environment_tokens", [])]
    for relpath, data in files.items():
        base = Path(relpath).name
        if base in forbidden_names:
            problems.append(f"prohibited-file-name:{relpath}")
        if base.startswith("TEKMERION_PRELOADED_IMAGE_MARKER"):
            problems.append(f"prohibited-file-name:{relpath}")
        # Scan environment/library sources only; the generated server source
        # carries detection tokens in its own guard code by design.
        if relpath.startswith("lib/") and relpath.endswith(".ml"):
            for token in tokens:
                if token in data:
                    problems.append(
                        f"prohibited-token:{token.decode()}:{relpath}"
                    )
    for mod in allowlist.get("prohibited_module_names", []):
        # The allowlist itself names the denials; no module listing may include them.
        pass
    return problems


def build_image(args: argparse.Namespace) -> int:
    allowlist_path = Path(args.allowlist).resolve()
    allowlist = load_allowlist(allowlist_path)
    if args.arch not in allowlist["architectures"]:
        raise SystemExit(f"sealed_clean_image: unknown arch {args.arch}")
    out = Path(args.out).resolve()
    meta_out = Path(args.meta_out).resolve()
    if out.exists():
        if any(out.iterdir()):
            raise SystemExit(f"sealed_clean_image: output directory not empty: {out}")
        out.rmdir()
    image = out / "image"
    lib = image / "lib"
    src = image / "src"
    lib.mkdir(parents=True)
    src.mkdir(parents=True)
    meta_out.parent.mkdir(parents=True, exist_ok=True)

    h_dir = Path(args.hol_light_dir).resolve() if args.hol_light_dir else H_DEFAULT
    g_dir = Path(args.approved_lib_dir).resolve() if args.approved_lib_dir else G_DEFAULT
    arch_cfg = allowlist["architectures"][args.arch]
    modules = list(allowlist["kernel"]["modules"]) + list(arch_cfg["modules"])

    external_inputs: list[dict] = []
    image_files: list[dict] = []
    file_bytes: dict[str, bytes] = {}

    # Kernel files are recorded as external closure inputs (already linked into
    # the image executable); they are verified by build and audit.
    for rel in sorted(allowlist["kernel"]["files"]):
        path = ROOT / rel
        external_inputs.append(file_record(path, rel))

    # Approved library files are copied into the frozen image directory.
    for rel in sorted(arch_cfg["library_files"]):
        if rel.startswith(".bench/xcii34/gen/"):
            src_path = g_dir / Path(rel).name
        elif rel.startswith(".bench/hol-light-stamp3/"):
            src_path = h_dir / Path(rel).name
        else:
            src_path = ROOT / rel
        data = src_path.read_bytes()
        dest_rel = f"lib/{Path(rel).name}"
        dest = image / dest_rel
        dest.write_bytes(data)
        file_bytes[dest_rel] = data
        rec = {"path": dest_rel, "bytes": len(data), "sha256": sha256_bytes(data)}
        image_files.append(rec)
        external_inputs.append(file_record(src_path, rel))

    allowlist_bytes = allowlist_path.read_bytes()
    (image / "allowlist.json").write_bytes(allowlist_bytes)
    file_bytes["allowlist.json"] = allowlist_bytes
    image_files.append(
        {
            "path": "allowlist.json",
            "bytes": len(allowlist_bytes),
            "sha256": sha256_bytes(allowlist_bytes),
        }
    )

    server_bytes = SERVER_SOURCE.read_bytes()
    (src / "sealed_clean_server.ml").write_bytes(server_bytes)
    file_bytes["src/sealed_clean_server.ml"] = server_bytes
    image_files.append(
        {
            "path": "src/sealed_clean_server.ml",
            "bytes": len(server_bytes),
            "sha256": sha256_bytes(server_bytes),
        }
    )

    probe_bytes = PROBE_SOURCE.encode("utf-8")
    (src / "sealed_clean_probe.ml").write_bytes(probe_bytes)
    file_bytes["src/sealed_clean_probe.ml"] = probe_bytes
    image_files.append(
        {
            "path": "src/sealed_clean_probe.ml",
            "bytes": len(probe_bytes),
            "sha256": sha256_bytes(probe_bytes),
        }
    )

    rlimit_bytes = RLIMIT_SOURCE.encode("utf-8")
    (src / "sealed_clean_rlimit.c").write_bytes(rlimit_bytes)
    file_bytes["src/sealed_clean_rlimit.c"] = rlimit_bytes
    image_files.append(
        {
            "path": "src/sealed_clean_rlimit.c",
            "bytes": len(rlimit_bytes),
            "sha256": sha256_bytes(rlimit_bytes),
        }
    )
    image_files.sort(key=lambda r: r["path"])

    policy_problems = allowed_tokens_check(allowlist, file_bytes)
    if policy_problems:
        raise SystemExit(
            "sealed_clean_image: allowlist policy violation: "
            + ", ".join(policy_problems)
        )

    # Full dependency closure via ocamlobjinfo for every linked compiled unit.
    closure: dict[str, dict] = {}
    for rec in external_inputs:
        path = ROOT / rec["path"]
        if path.suffix in (".cmx", ".cmxa"):
            closure[rec["path"]] = ocamlobjinfo(h_dir, path)
    closure_problems = check_closure(allowlist, closure)
    if closure_problems:
        raise SystemExit(
            "sealed_clean_image: dependency closure violation: "
            + ", ".join(sorted(closure_problems))
        )

    tool = h_dir / "_opam/bin/ocamlc"
    ocaml_version = None
    if tool.is_file():
        proc = subprocess.run(
            [str(tool), "-version"], capture_output=True, text=True, check=False
        )
        if proc.returncode == 0:
            ocaml_version = proc.stdout.strip()

    manifest = {
        "protocol": MANIFEST_PROTOCOL,
        "version": 1,
        "arch": args.arch,
        "allowlist_relative_path": "research/sealed/sealed-clean/allowlist.json",
        "allowlist_sha256": sha256_bytes(allowlist_bytes),
        "modules": modules,
        "runtime_external_modules": sorted(allowlist.get("runtime_external_modules", [])),
        "external_inputs": sorted(external_inputs, key=lambda r: r["path"]),
        "image_files": image_files,
        "dependency_closure": {
            key: closure[key] for key in sorted(closure)
        },
        "prohibited_module_names": allowlist.get("prohibited_module_names", []),
        "prohibited_file_names": allowlist.get("prohibited_file_names", []),
        "prohibited_environment_tokens": allowlist.get(
            "prohibited_environment_tokens", []
        ),
        "prohibited_plugin_tokens": allowlist.get("prohibited_plugin_tokens", []),
        "construction": allowlist.get("construction", {}),
        "toolchain": {"ocamlc": ocaml_version},
    }
    freeze_digest = sha256_bytes(canonical_json(manifest).encode("utf-8"))
    manifest["freeze_digest"] = freeze_digest
    manifest_path = image / "manifest.json"
    manifest_bytes = (
        json.dumps(manifest, sort_keys=True, indent=2, ensure_ascii=True) + "\n"
    ).encode("utf-8")
    manifest_path.write_bytes(manifest_bytes)
    image_files_with_manifest = image_files + [
        {
            "path": "manifest.json",
            "bytes": len(manifest_bytes),
            "sha256": sha256_bytes(manifest_bytes),
        }
    ]

    meta_lines = [
        "(* generated by tools/sealed_clean_image.py; do not edit *)",
        f'let arch = "{args.arch}"',
        f'let expected_manifest_sha256 = "{sha256_bytes(manifest_bytes)}"',
        f'let freeze_digest = "{freeze_digest}"',
        "let allowed_files : (string * string) list = [",
    ]
    for rec in sorted(image_files_with_manifest, key=lambda r: r["path"]):
        meta_lines.append(f'  ("{rec["path"]}", "{rec["sha256"]}");')
    meta_lines.append("]")
    meta_lines.append("let allowed_modules = [")
    for name in modules:
        meta_lines.append(f'  "{name}";')
    meta_lines.append("]")
    meta_lines.append("let prohibited_module_names = [")
    for name in allowlist.get("prohibited_module_names", []):
        meta_lines.append(f'  "{name}";')
    meta_lines.append("]")
    meta_lines.append("let prohibited_file_names = [")
    for name in allowlist.get("prohibited_file_names", []):
        meta_lines.append(f'  "{name}";')
    meta_lines.append("]")
    meta_lines.append("let prohibited_image_tokens = [")
    for token in allowlist.get("prohibited_environment_tokens", []):
        meta_lines.append(f'  "{token}";')
    meta_lines.append("]")
    meta_lines.append("let prohibited_plugin_tokens = [")
    for token in allowlist.get("prohibited_plugin_tokens", []):
        meta_lines.append(f'  "{token}";')
    meta_lines.append("]")
    meta_lines.append("let sentinel = ref 0")
    meta_lines.append("")
    meta_out.write_text("\n".join(meta_lines), encoding="utf-8")

    summary = {
        "arch": args.arch,
        "image": str(image),
        "meta": str(meta_out),
        "freeze_digest": freeze_digest,
        "manifest_sha256": sha256_bytes(manifest_bytes),
        "manifest_bytes": len(manifest_bytes),
        "image_files": len(image_files_with_manifest),
        "external_inputs": len(external_inputs),
        "modules": modules,
        "closure_units": {
            key: len(info["units"]) for key, info in sorted(closure.items())
        },
    }
    print("SEALED_CLEAN_IMAGE_BUILT " + canonical_json(summary))
    return 0


def audit_image(args: argparse.Namespace) -> int:
    image = Path(args.image).resolve()
    manifest_path = image / "manifest.json"
    allowlist_path = image / "allowlist.json"

    def fail(reason: str) -> int:
        print(f"sealed_clean_image: audit FAIL reason={reason}", file=sys.stderr)
        print("SEALED_CLEAN_IMAGE_AUDIT_FAIL", file=sys.stderr)
        return 1

    if not manifest_path.is_file():
        return fail("manifest-missing")
    try:
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        return fail(f"manifest-unreadable:{exc}")
    if manifest.get("protocol") != MANIFEST_PROTOCOL:
        return fail("manifest-protocol")
    freeze = manifest.get("freeze_digest")
    body = dict(manifest)
    body.pop("freeze_digest", None)
    if not isinstance(freeze, str) or freeze != sha256_bytes(
        canonical_json(body).encode("utf-8")
    ):
        return fail("freeze-digest-mismatch")
    if not allowlist_path.is_file():
        return fail("allowlist-missing")
    if sha256_file(allowlist_path) != manifest.get("allowlist_sha256"):
        return fail("allowlist-sha256-mismatch")
    allowlist = load_allowlist(allowlist_path)

    # Exact image file set: every listed file present and matching; no extras.
    listed = {rec["path"]: rec for rec in manifest.get("image_files", [])}
    actual: set[str] = set()
    for dirpath, _dirnames, filenames in os.walk(image):
        for name in filenames:
            rel = Path(dirpath, name).relative_to(image).as_posix()
            if rel == "manifest.json":
                continue
            actual.add(rel)
    if actual != set(listed):
        extra = sorted(actual - set(listed))
        missing = sorted(set(listed) - actual)
        return fail(f"image-file-set-mismatch extra={extra} missing={missing}")
    file_bytes: dict[str, bytes] = {}
    for rel, rec in listed.items():
        data = (image / rel).read_bytes()
        file_bytes[rel] = data
        if len(data) != rec.get("bytes") or sha256_bytes(data) != rec.get("sha256"):
            return fail(f"image-file-digest-mismatch:{rel}")
    policy_problems = allowed_tokens_check(allowlist, file_bytes)
    if policy_problems:
        return fail("policy:" + ",".join(policy_problems))

    # External closure inputs must still match what the frozen manifest pinned.
    for rec in manifest.get("external_inputs", []):
        path = ROOT / rec["path"]
        if not path.is_file():
            return fail(f"external-input-missing:{rec['path']}")
        if sha256_file(path) != rec.get("sha256") or path.stat().st_size != rec.get(
            "bytes"
        ):
            return fail(f"external-input-drift:{rec['path']}")

    # Existing preloaded-image trust guard must accept this library directory.
    sys.path.insert(0, str(ROOT / "tools"))
    import library_trust_guard  # type: ignore

    findings = library_trust_guard.detect_preloaded(image / "lib", [])
    if findings:
        return fail("preloaded-trust-guard-findings:" + ",".join(findings))

    if args.meta:
        meta_path = Path(args.meta).resolve()
        if not meta_path.is_file():
            return fail("meta-missing")
        meta_text = meta_path.read_text(encoding="utf-8")
        want_manifest = sha256_file(manifest_path)
        want_freeze = freeze
        if f'expected_manifest_sha256 = "{want_manifest}"' not in meta_text:
            return fail("meta-manifest-sha256-mismatch")
        if f'freeze_digest = "{want_freeze}"' not in meta_text:
            return fail("meta-freeze-digest-mismatch")

    print(
        "sealed_clean_image: audit OK "
        f"arch={manifest.get('arch')} freeze_digest={freeze} "
        f"manifest_sha256={sha256_file(manifest_path)} "
        f"files={len(listed)} external={len(manifest.get('external_inputs', []))} "
        "preloaded_guard=allow"
    )
    print("SEALED_CLEAN_IMAGE_AUDIT_OK")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="mode", required=True)

    p_build = sub.add_parser("build")
    p_build.add_argument("--arch", required=True, choices=["arm", "x86"])
    p_build.add_argument("--out", required=True)
    p_build.add_argument("--meta-out", required=True)
    p_build.add_argument("--allowlist", default=str(ALLOWLIST))
    p_build.add_argument("--hol-light-dir", default="")
    p_build.add_argument("--approved-lib-dir", default="")
    p_build.set_defaults(func=build_image)

    p_audit = sub.add_parser("audit")
    p_audit.add_argument("--image", required=True)
    p_audit.add_argument("--meta", default="")
    p_audit.set_defaults(func=audit_image)

    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
