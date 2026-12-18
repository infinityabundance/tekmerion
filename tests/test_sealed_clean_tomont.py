#!/usr/bin/env python3
"""Sealed-clean private tomont-real witness and cold-capture tests (T11.117.2).

These tests exercise the sealed-clean plugin/capture configuration for the
private tomont-real corpus without running a HOL proof: the corpus uses the
approved X25_defs constants p_384/p_521 (no private modulus helper module),
plugin generation is deterministic and clean, the preloaded-image and
Mont_help/Dev_moduli fences still refuse, missing/poisoned plugins are refused,
and the cold-mode driver builds the same per-obligation plugin under the frozen
image.  The live kernel re-closes are recorded in the receipt.
"""

from __future__ import annotations

import hashlib
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOLS = REPO / "tools"
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))
import sealed_clean_capture as scc  # type: ignore

CORPUS = REPO / "research/dev-corpus/tomont-real"
IMAGE_TOOL = TOOLS / "sealed_clean_image.py"
CAPTURE = TOOLS / "sealed_clean_capture.py"
COLD_MAIN = TOOLS / "sealed_clean_cold_main.ml"
ALLOWLIST = REPO / "research/sealed/sealed-clean/allowlist.json"
H = REPO / ".bench/hol-light-stamp3"
G = REPO / ".bench/xcii34/gen"
MARKER_TOKEN = "TEKMERION_PRELOADED_IMAGE_MARKER_V1"


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def has_hol_inputs() -> bool:
    return (
        (H / "hol_lib.cmxa").is_file()
        and (G / "x25_prelude_arm.ml").is_file()
        and (G / "x25_defs.ml").is_file()
        and (G / "x25_bignum_defs.ml").is_file()
    )


def cat(path: Path) -> str:
    return subprocess.run(
        ["cat", str(path)], capture_output=True, text=True, check=True
    ).stdout


def write_external(path: Path, text: str) -> None:
    proc = subprocess.run(
        [
            sys.executable, "-c",
            "import pathlib,sys; pathlib.Path(sys.argv[1]).write_text(sys.argv[2], encoding='utf-8')",
            str(path), text,
        ],
        capture_output=True, text=True, check=False,
    )
    if proc.returncode != 0:
        raise RuntimeError(proc.stderr)


class SealedCleanTomontTests(unittest.TestCase):
    def test_tomont_corpus_uses_approved_x25_defs_constants(self) -> None:
        manifest = json.loads((CORPUS / "manifest.json").read_text(encoding="utf-8"))
        public = json.loads(
            (REPO / "research/axis-a/public-modulus-definitions.json").read_text(
                encoding="utf-8"
            )
        )["moduli"]
        self.assertIn("X25_defs", manifest.get("modulus_source", ""))
        self.assertNotIn("dev_moduli_file", manifest)
        self.assertFalse((CORPUS / "dev_moduli_tomont_real.ml").exists())
        self.assertEqual(len(manifest["widths"]), 3)
        sealed = json.loads(
            (CORPUS / "sealed-manifest.json").read_text(encoding="utf-8")
        )
        sealed_by_task = {row["task"]: row for row in sealed["tasks"]}
        for width in manifest["widths"]:
            name = width["modulus_name"]
            self.assertIn(name, ("p_384", "p_521"))
            self.assertEqual(str(public[name]["decimal"]), width["modulus_decimal"])
            query_path = CORPUS / width["query"]
            query = query_path.read_text(encoding="utf-8")
            self.assertEqual(sha256_file(query_path), width["query_sha256"])
            self.assertIn(f"MOD {name})", query)
            self.assertNotIn("p_tomont_real", query)
            self.assertNotIn("dev_moduli", query)
            self.assertNotIn("Mont_help", query)
            task = f"{width['arch']}.{width['symbol']}.{width['theorem']}"
            row = sealed_by_task[task]
            self.assertEqual(row["statement_sha256"], width["query_sha256"])
            self.assertEqual(row["object_sha256"], width["object_sha256"])
            self.assertEqual(
                sha256_file(CORPUS / width["object"]), row["object_sha256"]
            )
        template = (TOOLS / "dev_corpus_tomont_real.py").read_text(encoding="utf-8")
        self.assertNotIn("render_dev_moduli", template)
        self.assertNotIn("dev_moduli_tomont_real.ml", template)

    def test_tomont_plugin_generation_is_clean_and_successful(self) -> None:
        query = (CORPUS / "query_bignum_tomont_real_p384.txt").read_text(
            encoding="utf-8"
        )
        code = (
            "import json,sys; sys.path.insert(0,sys.argv[1]); "
            "import sealed_clean_capture as scc; "
            "kw=json.loads(sys.argv[2]); print(scc.generate_plugin_source(**kw), end='')"
        )
        kwargs = {
            "arch": "arm",
            "theorem": "P_TOMONT_REAL_P384_CORRECT",
            "statement_text": query,
            "answer_text": "REFL_TAC\n",
            "mc_name": "bignum_tomont_real_p384_mc",
            "trim_name": "",
            "exec_name": "P_TOMONT_REAL_P384_EXEC",
            "exec_ctor": "ARM_MK_EXEC_RULE",
            "object_abs": str(CORPUS / "bignum_tomont_real_p384.o"),
            "setup_stub": "/tmp/setup.stub",
            "extra_modules": [],
            "derive_inline": True,
        }
        proc = subprocess.run(
            [sys.executable, "-c", code, str(TOOLS), json.dumps(kwargs)],
            capture_output=True, text=True, check=False,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        source = proc.stdout
        self.assertIn("open X25_prelude_arm;;", source)
        self.assertIn("open X25_defs;;", source)
        self.assertIn("define_from_elf \"bignum_tomont_real_p384_mc\"", source)
        self.assertIn("MOD p_384", source)
        for bad in ("Mont_help", "mont_help", "Dev_moduli", "dev_moduli", "p_tomont_real"):
            self.assertNotIn(bad, source)

    def test_plugin_policy_refuses_missing_and_poisoned_plugins(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            t = Path(tmp)
            missing = t / "missing.cmxs"
            self.assertEqual(
                scc.plugin_policy_check(missing, "0" * 64, [MARKER_TOKEN]),
                "plugin-missing",
            )
            good = t / "good.cmxs"
            good.write_bytes(b"clean-plugin-bytes")
            good_sha = sha256_file(good)
            self.assertIsNone(
                scc.plugin_policy_check(good, good_sha, [MARKER_TOKEN])
            )
            self.assertEqual(
                scc.plugin_policy_check(good, "0" * 64, [MARKER_TOKEN]),
                "plugin-sha256-mismatch",
            )
            poisoned = t / "poisoned.cmxs"
            poisoned.write_bytes(b"payload Marshal.from_string payload")
            self.assertEqual(
                scc.plugin_policy_check(
                    poisoned, sha256_file(poisoned), ["Marshal.from_string"]
                ),
                "prohibited-plugin-token:Marshal.from_string",
            )

    def test_cold_loader_and_allowlist_fences(self) -> None:
        cold = cat(COLD_MAIN)
        for needle in (
            "Sealed_clean_meta.expected_manifest_sha256",
            "Sealed_clean_meta.freeze_digest",
            "Sealed_clean_meta.prohibited_module_names",
            "Sealed_clean_meta.prohibited_file_names",
            "Sealed_clean_meta.prohibited_plugin_tokens",
            "prohibited-plugin-token:",
            "plugin-missing",
            "plugin-sha256-mismatch",
            "plugin-not-cmxs",
            "Dynlink.loadfile",
            "isolation_kernel_state_constants",
        ):
            self.assertIn(needle, cold)
        for forbidden in ("Unix.fork", "Unix.setsid", "Marshal.from_string"):
            self.assertNotIn(forbidden, cold)
        allow = json.loads(ALLOWLIST.read_text(encoding="utf-8"))
        self.assertEqual(scc.ALLOWED_EXTRA_MODULES, {"x25_bignum_defs"})
        self.assertIn("Mont_help", allow["prohibited_module_names"])
        self.assertIn("Dev_moduli", allow["prohibited_module_names"])
        self.assertNotIn("dev_moduli_tomont_real", allow["extras_allowed_in_plugin_open"])
        driver = CAPTURE.read_text(encoding="utf-8")
        self.assertIn("--mode", driver)
        self.assertIn("build_cold_leader", driver)
        self.assertIn("meta_pin_check", driver)
        self.assertNotIn("--allow-preloaded-image-dev-corpus", driver)

    def test_capture_driver_refuses_mont_help_private_moduli_and_preloaded_library(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            t = Path(tmp)
            image = t / "image"
            image.mkdir()
            manifest = {
                "arch": "arm",
                "freeze_digest": "0" * 64,
                "image_files": [],
            }
            (image / "manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
            base = [
                sys.executable, str(CAPTURE),
                "--task", "arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT",
                "--arch", "arm",
                "--statement", str(CORPUS / "query_bignum_tomont_real_p384.txt"),
                "--object", str(CORPUS / "bignum_tomont_real_p384.o"),
                "--answer", str(CORPUS / "query_bignum_tomont_real_p384.txt"),
                "--image-dir", str(image),
                "--sealed-manifest", str(CORPUS / "sealed-manifest.json"),
                "--mode", "cold",
            ]
            for module in ("mont_help", "dev_moduli", "dev_moduli_tomont_real"):
                res = subprocess.run(
                    base + ["--extra-module", module, "--workdir", str(t / f"wd_{module}")],
                    capture_output=True, text=True, check=False,
                )
                self.assertEqual(res.returncode, 3, res.stdout + res.stderr)
                self.assertIn("not in the sealed-clean allowlist", res.stderr)
            # A synthetic allowlisted library with a marker file is still
            # refused by the existing preloaded-image trust guard.
            lib = t / "lib"
            lib.mkdir()
            files = [
                "x25_prelude_arm.ml", "x25_prelude_arm.cmi", "x25_prelude_arm.cmx",
                "x25_prelude_arm.o", "x25_defs.ml", "x25_defs.cmi",
                "x25_defs.cmx", "x25_defs.o",
            ]
            for name in files:
                write_external(lib / name, "clean\n")
            write_external(
                lib / "TEKMERION_PRELOADED_IMAGE_MARKER",
                f"format=tekmerion-preloaded-image-marker/v1\nmarker={MARKER_TOKEN}\n",
            )
            manifest2 = {
                "arch": "arm",
                "freeze_digest": "0" * 64,
                "image_files": [
                    {
                        "path": f"lib/{name}",
                        "bytes": len(b"clean\n"),
                        "sha256": hashlib.sha256(b"clean\n").hexdigest(),
                    }
                    for name in files
                ],
            }
            (image / "manifest.json").write_text(
                json.dumps(manifest2), encoding="utf-8"
            )
            res = subprocess.run(
                base + ["--library-dir", str(lib), "--workdir", str(t / "wd_preloaded")],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(res.returncode, 3, res.stdout + res.stderr)
            self.assertIn("preloaded-image-forbidden", res.stderr)

    def test_cold_tomont_build_only_plan_and_poisoned_plugin_refusal(self) -> None:
        if not has_hol_inputs():
            self.skipTest("HOL Light / approved prelude inputs are not present")
        with tempfile.TemporaryDirectory() as tmp:
            t = Path(tmp)
            image_root = t / "sealed-clean"
            image = image_root / "arm/image"
            meta = image_root / "arm/build/sealed_clean_meta.ml"
            res = subprocess.run(
                [
                    sys.executable, str(IMAGE_TOOL), "build", "--arch", "arm",
                    "--out", str(image_root / "arm"), "--meta-out", str(meta),
                    "--hol-light-dir", str(H), "--approved-lib-dir", str(G),
                ],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(res.returncode, 0, res.stderr)
            plan_dir = t / "plan"
            answer = t / "answer.txt"
            answer.write_text("REFL_TAC\n", encoding="utf-8")
            plan = subprocess.run(
                [
                    sys.executable, str(CAPTURE), "--mode", "cold", "--build-only",
                    "--task", "arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT",
                    "--arch", "arm",
                    "--statement", str(CORPUS / "query_bignum_tomont_real_p384.txt"),
                    "--object", str(CORPUS / "bignum_tomont_real_p384.o"),
                    "--answer", str(answer),
                    "--image-dir", str(image),
                    "--sealed-manifest", str(CORPUS / "sealed-manifest.json"),
                    "--workdir", str(plan_dir),
                    "--mc-name", "bignum_tomont_real_p384_mc",
                    "--exec-name", "P_TOMONT_REAL_P384_EXEC",
                    "--cap", "4G", "--timeout", "120",
                ],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(plan.returncode, 0, plan.stderr[-2000:])
            doc = json.loads(plan.stdout[plan.stdout.index("{") :])
            self.assertEqual(doc["capture_mode"], "cold")
            self.assertNotIn("dev_moduli", " ".join(doc["needed"]))
            self.assertEqual(
                doc["image_freeze_digest"],
                json.loads((image / "manifest.json").read_text(encoding="utf-8"))[
                    "freeze_digest"
                ],
            )
            # Poisoned answer bytes compile to a plugin that the cold-mode
            # policy check refuses before any kernel process starts.
            poison_dir = t / "poison"
            poison_dir.mkdir()
            answer = t / "poisoned.answer"
            answer.write_text('(failwith "Marshal.from_string")\n', encoding="utf-8")
            res = subprocess.run(
                [
                    sys.executable, str(CAPTURE), "--mode", "cold",
                    "--task", "arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT",
                    "--arch", "arm",
                    "--statement", str(CORPUS / "query_bignum_tomont_real_p384.txt"),
                    "--object", str(CORPUS / "bignum_tomont_real_p384.o"),
                    "--answer", str(answer),
                    "--image-dir", str(image),
                    "--sealed-manifest", str(CORPUS / "sealed-manifest.json"),
                    "--workdir", str(poison_dir),
                    "--mc-name", "bignum_tomont_real_p384_mc",
                    "--exec-name", "P_TOMONT_REAL_P384_EXEC",
                    "--cap", "4G", "--timeout", "120",
                ],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(res.returncode, 3, res.stdout + res.stderr)
            self.assertIn("prohibited-plugin-token:Marshal.from_string", res.stderr)


if __name__ == "__main__":
    unittest.main()
