#!/usr/bin/env python3
"""Freeze the sealed-pilot engine, library and permitted dependency closure (XCII.228 / T11.43.7).

The pilot manifest (`research/sealed/targets.json`) already freezes *what* may be
verified.  It does not freeze *with what*.  This tool records SHA-256 and byte
length for every executable, library and source script that a sealed run is
allowed to use, so that a run whose inputs are not covered here is void.

Recorded
--------
* the engine binaries ``target/release/emit`` and ``target/release/emit_x86``;
  if either is absent from ``target/release`` the ``target/debug`` build is
  used instead and the profile is recorded;
* ``Cargo.lock`` and the declared dependency closure (every ``[[package]]``
  entry, name plus version, parsed from ``Cargo.lock``);
* the kernel library scripts ``tools/madd_prelude_check.ml``,
  ``tools/madd_prelude_x86_check.ml``, ``tools/muladd_check.ml``,
  ``tools/montredc_check.ml``, ``tools/mul_forms_check.ml`` and
  ``tools/telescope_check.ml``. The x86 support library is a runtime-read
  dependency of the supported x86 routes, so an ARM-only kernel-script set
  would understate what a sealed run reads;
* the stamped HOL image entry point (``.bench/hol-light-stamp3/hol.sh``) and
  library (``hol_lib.cmxa``), plus the prelude/defs objects used by the capture
  (``.bench/xcii34/gen/x25_prelude_*.{cmx,cmi,o}`` and ``x25_defs.*``);
* the Rust compiler version and the OCaml compiler version taken from the
  stamp (``.bench/hol-light-stamp3/_opam/bin/ocamlc -version``).

Determinism
-----------
Every path is repository-relative, every list is sorted, and no timestamp is
written.  Two runs on the same host produce byte-identical output.  A missing
optional file is recorded as ``present: false`` with null digest and length, so
absence is explicit rather than silently skipped.

The output deliberately says ``egress: unverified``: this file can pin the
bytes, but it cannot prove where they were sent.
"""

from __future__ import annotations

import argparse
import glob
import hashlib
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "research/sealed/targets.json"
MANIFEST_PREFIX = "4437f90f"

KERNEL_SCRIPTS = [
    "tools/madd_prelude_check.ml",
    "tools/madd_prelude_x86_check.ml",
    "tools/muladd_check.ml",
    "tools/montredc_check.ml",
    "tools/mul_forms_check.ml",
    "tools/telescope_check.ml",
]

HOL_ENTRY = ".bench/hol-light-stamp3/hol.sh"
HOL_LIB = ".bench/hol-light-stamp3/hol_lib.cmxa"
HOL_GLOBS = [
    ".bench/xcii34/gen/x25_prelude_*.cmx",
    ".bench/xcii34/gen/x25_prelude_*.cmi",
    ".bench/xcii34/gen/x25_prelude_*.o",
    ".bench/xcii34/gen/x25_defs.*",
]

ENGINE = ["emit", "emit_x86"]


def rel(path: Path) -> str:
    return path.relative_to(ROOT).as_posix()


def record(relpath: str) -> dict:
    """Return a deterministic digest record for a repository-relative path."""
    path = ROOT / relpath
    if path.is_file():
        data = path.read_bytes()
        return {
            "path": relpath,
            "present": True,
            "bytes": len(data),
            "sha256": hashlib.sha256(data).hexdigest(),
        }
    return {"path": relpath, "present": False, "bytes": None, "sha256": None}


def pick_engine(name: str) -> tuple[str, str]:
    """Pick the highest available profile for an engine binary."""
    for profile in ("release", "debug"):
        candidate = f"target/{profile}/{name}"
        if (ROOT / candidate).is_file():
            return profile, candidate
    raise SystemExit(
        f"freeze_sealed_engine: no engine binary {name!r} under "
        "target/release or target/debug; build it once with "
        "cargo build --release (capped) and re-run"
    )


def cargo_packages() -> list[dict]:
    """Parse the ``[[package]]`` entries of Cargo.lock into name/version pairs."""
    text = (ROOT / "Cargo.lock").read_text(encoding="utf-8")
    packages: list[dict] = []
    current: dict | None = None

    def flush() -> None:
        nonlocal current
        if current is not None and "name" in current and "version" in current:
            packages.append({"name": current["name"], "version": current["version"]})
        current = None

    def unquote(value: str) -> str:
        value = value.strip()
        if len(value) >= 2 and value[0] == '"' and value[-1] == '"':
            return value[1:-1]
        return value

    for raw in text.splitlines():
        line = raw.strip()
        if line == "[[package]]":
            flush()
            current = {}
        elif line.startswith("[") and line.endswith("]"):
            flush()
        elif current is not None:
            if line.startswith("name = "):
                current["name"] = unquote(line[len("name = ") :])
            elif line.startswith("version = "):
                current["version"] = unquote(line[len("version = ") :])
    flush()

    packages.sort(key=lambda item: (item["name"], item["version"]))
    return packages


def run_version(argv: list[str]) -> str | None:
    try:
        out = subprocess.run(
            argv, cwd=str(ROOT), capture_output=True, text=True, timeout=60
        )
    except (OSError, subprocess.SubprocessError):
        return None
    if out.returncode != 0:
        return None
    text = (out.stdout or "").strip() or (out.stderr or "").strip()
    return text or None


def toolchain() -> dict:
    rustc = run_version(["rustc", "--version"])

    ocaml_source = ".bench/hol-light-stamp3/_opam/bin/ocamlc"
    ocamlc = ROOT / ocaml_source
    if ocamlc.is_file():
        ocaml = run_version([str(ocamlc), "-version"])
    else:
        ocaml = run_version(["ocamlc", "-version"])
        ocaml_source = "ocamlc (PATH)"

    return {
        "rustc": rustc,
        "ocaml": ocaml,
        "ocaml_source": ocaml_source,
    }


def hol_library() -> list[dict]:
    paths: set[str] = {HOL_LIB}
    for pattern in HOL_GLOBS:
        for match in glob.glob(str(ROOT / pattern)):
            path = Path(match)
            if path.is_file():
                paths.add(rel(path))
    return [record(path) for path in sorted(paths)]


def manifest_digest() -> tuple[str, str]:
    if not MANIFEST.is_file():
        raise SystemExit(f"freeze_sealed_engine: missing manifest {MANIFEST}")
    text = MANIFEST.read_text(encoding="utf-8")
    digest = hashlib.sha256(text.encode("utf-8")).hexdigest()
    if not digest.startswith(MANIFEST_PREFIX):
        raise SystemExit(
            "freeze_sealed_engine: targets.json digest "
            f"{digest} does not carry the frozen prefix {MANIFEST_PREFIX}"
        )
    return digest, digest[: len(MANIFEST_PREFIX)]


def build_document() -> dict:
    digest, prefix = manifest_digest()

    binaries = []
    profiles = set()
    for name in ENGINE:
        profile, path = pick_engine(name)
        profiles.add(profile)
        entry = record(path)
        entry["name"] = name
        entry["profile"] = profile
        binaries.append(entry)
    binaries.sort(key=lambda item: item["path"])

    closure = cargo_packages()
    kernel = [record(path) for path in sorted(KERNEL_SCRIPTS)]

    hol = {
        "entry_point": record(HOL_ENTRY),
        "library": hol_library(),
    }

    return {
        "schema": "sealed-engine-freeze/v1",
        "generated_by": "tools/freeze_sealed_engine.py",
        "manifest_sha256": digest,
        "manifest_sha256_prefix": prefix,
        "engine_profile": (
            profiles.pop()
            if len(profiles) == 1
            else "mixed (" + ", ".join(sorted(profiles)) + ")"
        ),
        "engine_binaries": binaries,
        "cargo_lock": record("Cargo.lock"),
        "dependency_closure": closure,
        "dependency_count": len(closure),
        "kernel_library": kernel,
        "hol": hol,
        "toolchain": toolchain(),
        "egress": "unverified",
        "note": (
            "This file pins the permitted engine, library, kernel scripts and "
            "dependency closure. Egress of these bytes off the host is not "
            "verified here."
        ),
    }


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--out",
        default=str(ROOT / "research/sealed/frozen.json"),
        help="output path (default: research/sealed/frozen.json)",
    )
    args = parser.parse_args(argv)

    document = build_document()
    text = json.dumps(document, indent=2, sort_keys=True) + "\n"

    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(text, encoding="utf-8")

    binaries = ", ".join(
        f"{entry['name']}@{entry['profile']}" for entry in document["engine_binaries"]
    )
    print(
        f"freeze_sealed_engine: wrote {out} "
        f"(engine={binaries}, dependencies={document['dependency_count']}, "
        f"ocaml={document['toolchain']['ocaml']})"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
