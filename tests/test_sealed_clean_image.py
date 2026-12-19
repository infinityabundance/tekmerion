#!/usr/bin/env python3
"""Deterministic tests for the sealed-clean image and fork-server policy (T11.116.3).

These tests do not run HOL Light and do not start the fork server.  They
exercise the explicit allowlist, deterministic image build/audit, dependency
closure checks, preloaded-image trust-fence compatibility, generated plugin
determinism and the capture driver's refusal of Mont_help/Dev_moduli.  The live
fork-server isolation/adversarial suite is tools/sealed_clean_fork_selftest.py,
recorded in the receipt.
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOLS = REPO / "tools"
ALLOWLIST = REPO / "research/sealed/sealed-clean/allowlist.json"
IMAGE_TOOL = TOOLS / "sealed_clean_image.py"
SERVER = TOOLS / "sealed_clean_fork_server.ml"
CAPTURE = TOOLS / "sealed_clean_capture.py"
BUILD = TOOLS / "build_sealed_clean_image.sh"
GUARD = TOOLS / "library_trust_guard.py"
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


def ext_cat(path: Path) -> str:
    proc = subprocess.run(["cat", str(path)], capture_output=True, text=True, check=True)
    return proc.stdout


def ext_write(path: Path, text: str) -> None:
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


def ext_cmp(a: Path, b: Path) -> bool:
    return subprocess.run(["cmp", "-s", str(a), str(b)], check=False).returncode == 0


def ext_copy(src: Path, dst: Path) -> None:
    proc = subprocess.run(["cp", "-a", str(src), str(dst)], capture_output=True, text=True)
    if proc.returncode != 0:
        raise RuntimeError(proc.stderr)


class SealedCleanImageTests(unittest.TestCase):
    def test_allowlist_is_explicit_and_excludes_target_help(self) -> None:
        data = json.loads(ALLOWLIST.read_text(encoding="utf-8"))
        self.assertEqual(data["protocol"], "tekmerion-sealed-clean-image")
        self.assertEqual(data["version"], 1)
        self.assertFalse(data["construction"]["development_session_deletion"])
        self.assertFalse(data["construction"]["mont_help_loaded"])
        self.assertFalse(data["construction"]["mont_help_image_loaded"])
        self.assertFalse(data["construction"]["target_specific_proofs"])
        kernel_modules = set(data["kernel"]["modules"])
        self.assertTrue({"Hol_lib", "Hol_loader", "Bignum"} <= kernel_modules)
        for arch in ("arm", "x86"):
            cfg = data["architectures"][arch]
            mods = set(cfg["modules"])
            self.assertIn(f"X25_prelude_{arch}", mods)
            self.assertIn("X25_defs", mods)
            self.assertIn("X25_bignum_defs", mods)
            self.assertFalse(any("mont_help" in m.lower() or "dev_moduli" in m.lower() for m in mods))
            for rel in cfg["library_files"]:
                self.assertNotIn("mont_help", rel.lower())
                self.assertNotIn("dev_moduli", rel.lower())
                self.assertNotIn("dev-corpus", rel.lower())
        self.assertEqual(data["extras_allowed_in_plugin_open"], ["X25_bignum_defs"])
        self.assertIn("Mont_help", data["prohibited_module_names"])
        self.assertIn("mont_help", data["prohibited_module_names"])
        self.assertIn("Dev_moduli", data["prohibited_module_names"])
        self.assertIn("TEKMERION_PRELOADED_IMAGE_MARKER", data["prohibited_file_names"])
        self.assertIn("Marshal.from_string", data["prohibited_environment_tokens"])
        self.assertIn("Marshal.from_string", data["prohibited_plugin_tokens"])
        self.assertLessEqual(data["max_evidence_blob_bytes"], 8_388_608)

    def test_tool_sources_have_no_forbidden_shortcuts(self) -> None:
        server = ext_cat(SERVER)
        self.assertIn("Unix.fork ()", server)
        self.assertNotIn("Unix.setsid", server)
        self.assertNotIn("Marshal.from_string", server)
        capture_text = ext_cat(CAPTURE)
        # The capture driver may name `Marshal.from_string` only as a prohibited
        # environment/plugin token in its policy tuple; it must never call or
        # otherwise embed it as executable material.
        self.assertEqual(capture_text.count("Marshal.from_string"), 1)
        self.assertIn("PROHIBITED_ENV_TOKENS = (", capture_text)
        self.assertNotIn("Marshal.from_string(", capture_text)
        self.assertIn("close_fds_above_two", server)
        self.assertIn("purge_contents", server)
        self.assertIn("parent_unchanged", server)
        self.assertIn("scratch_purged", server)
        self.assertIn("Dynlink.loadfile", server)
        self.assertIn("Sealed_clean_meta.expected_manifest_sha256", server)
        self.assertIn("check_environment", server)
        capture = ext_cat(CAPTURE)
        self.assertNotIn("--allow-preloaded-image-dev-corpus", capture)
        self.assertIn('ALLOWED_EXTRA_MODULES = {"x25_bignum_defs"}', capture)
        self.assertIn("library_trust_guard.py", capture)
        build = ext_cat(BUILD)
        self.assertIn("sealed_clean_fork_server", build)
        self.assertIn("tools/cap.sh", build)

    def test_generated_plugin_is_deterministic_and_scoped(self) -> None:
        kwargs = dict(
            arch="arm",
            theorem="BIGNUM_ADD_CORRECT",
            statement_text="`!x. x = x`",
            answer_text="REFL_TAC\n",
            mc_name="bignum_add_mc",
            trim_name="",
            exec_name="BIGNUM_ADD_EXEC",
            exec_ctor="ARM_MK_EXEC_RULE",
            object_abs="/tmp/object.o",
            setup_stub="/tmp/setup.stub",
            extra_modules=[],
            derive_inline=False,
        )
        code = (
            "import json,sys; sys.path.insert(0,sys.argv[1]); "
            "import sealed_clean_capture as scc; "
            "kw=json.loads(sys.argv[2]); print(scc.generate_plugin_source(**kw), end='')"
        )
        outs = []
        for _ in range(2):
            proc = subprocess.run(
                [sys.executable, "-c", code, str(TOOLS), json.dumps(kwargs)],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(proc.returncode, 0, proc.stderr)
            outs.append(proc.stdout)
        a, b = outs
        self.assertEqual(a, b)
        self.assertIn('open X25_prelude_arm;;', a)
        self.assertIn('open X25_defs;;', a)
        self.assertIn('Unix.putenv "TEKMERION_CAPTURE_SETUP"', a)
        self.assertIn('define_from_elf "bignum_add_mc"', a)
        self.assertIn("ARM_MK_EXEC_RULE", a)
        self.assertIn('report_structured "BIGNUM_ADD_CORRECT"', a)
        self.assertNotIn("Mont_help", a)
        self.assertNotIn("mont_help", a)
        self.assertNotIn("Dev_moduli", a)
        self.assertNotIn("dev_moduli", a)
        extra_kwargs = dict(kwargs, extra_modules=["x25_bignum_defs"])
        proc = subprocess.run(
            [sys.executable, "-c", code, str(TOOLS), json.dumps(extra_kwargs)],
            capture_output=True, text=True, check=False,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("open X25_bignum_defs;;", proc.stdout)

    def test_build_script_syntax(self) -> None:
        res = subprocess.run(["bash", "-n", str(BUILD)], capture_output=True, text=True)
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertTrue(SERVER.is_file())

    def test_deterministic_image_build_audit_and_closure(self) -> None:
        if not has_hol_inputs():
            self.skipTest("HOL Light / approved prelude inputs are not present")
        with tempfile.TemporaryDirectory() as tmp:
            t = Path(tmp)
            outs = []
            for idx in (1, 2):
                out = t / f"build{idx}"
                meta = out / "build/sealed_clean_meta.ml"
                res = subprocess.run(
                    [
                        sys.executable, str(IMAGE_TOOL), "build",
                        "--arch", "arm",
                        "--out", str(out),
                        "--meta-out", str(meta),
                        "--hol-light-dir", str(H),
                        "--approved-lib-dir", str(G),
                    ],
                    capture_output=True, text=True, check=False,
                )
                self.assertEqual(res.returncode, 0, res.stderr)
                self.assertIn("SEALED_CLEAN_IMAGE_BUILT", res.stdout)
                outs.append((out / "image", meta))
            img1, meta1 = outs[0]
            img2, meta2 = outs[1]
            self.assertEqual((img1 / "manifest.json").read_bytes(), (img2 / "manifest.json").read_bytes())
            self.assertTrue(ext_cmp(meta1, meta2))
            self.assertTrue(
                ext_cmp(img1 / "manifest.json", REPO / "research/sealed/sealed-clean/manifest.arm.json")
            )
            self.assertTrue(
                ext_cmp(meta1, REPO / "research/sealed/sealed-clean/meta.arm.ml")
            )
            self.assertEqual(
                sorted(p.relative_to(img1).as_posix() for p in img1.rglob("*") if p.is_file()),
                sorted(p.relative_to(img2).as_posix() for p in img2.rglob("*") if p.is_file()),
            )
            diff = subprocess.run(["diff", "-rq", str(img1), str(img2)], capture_output=True, text=True)
            self.assertEqual(diff.returncode, 0, diff.stdout + diff.stderr)
            manifest = json.loads((img1 / "manifest.json").read_text(encoding="utf-8"))
            self.assertEqual(manifest["protocol"], "tekmerion-sealed-clean-image-manifest")
            self.assertEqual(manifest["construction"]["mont_help_loaded"], False)
            self.assertEqual(manifest["construction"]["development_session_deletion"], False)
            self.assertNotIn("Mont_help", manifest["modules"])
            self.assertNotIn("mont_help", manifest["modules"])
            self.assertTrue(manifest["freeze_digest"])
            # Dependency closure must have been recorded for compiled units.
            self.assertIn(".bench/hol-light-stamp3/hol_lib.cmxa", manifest["dependency_closure"])
            self.assertIn(".bench/xcii34/gen/x25_prelude_arm.cmx", manifest["dependency_closure"])
            # Audit passes clean, fails on tampered manifest and extra Mont_help file.
            audit = subprocess.run(
                [sys.executable, str(IMAGE_TOOL), "audit", "--image", str(img1), "--meta", str(meta1)],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(audit.returncode, 0, audit.stderr)
            self.assertIn("SEALED_CLEAN_IMAGE_AUDIT_OK", audit.stdout)
            self.assertIn("preloaded_guard=allow", audit.stdout)
            bad = t / "bad_image"
            ext_copy(img1, bad)
            data = json.loads((bad / "manifest.json").read_text(encoding="utf-8"))
            data["arch"] = "x86"
            (bad / "manifest.json").write_text(json.dumps(data, sort_keys=True, indent=2) + "\n", encoding="utf-8")
            res = subprocess.run(
                [sys.executable, str(IMAGE_TOOL), "audit", "--image", str(bad)],
                capture_output=True, text=True, check=False,
            )
            self.assertNotEqual(res.returncode, 0)
            self.assertIn("SEALED_CLEAN_IMAGE_AUDIT_FAIL", res.stderr)
            extra = t / "extra_image"
            ext_copy(img1, extra)
            ext_write(extra / "lib/mont_help.ml", "let x = 1;;\n")
            res = subprocess.run(
                [sys.executable, str(IMAGE_TOOL), "audit", "--image", str(extra)],
                capture_output=True, text=True, check=False,
            )
            self.assertNotEqual(res.returncode, 0)
            self.assertIn("image-file-set-mismatch", res.stderr)

    def test_preloaded_trust_guard_still_refuses_dev_image_and_accepts_clean_lib(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            t = Path(tmp)
            clean = t / "clean"
            clean.mkdir()
            ext_write(clean / "x25_prelude_arm.ml", "let x = 1;;\n")
            ext_write(clean / "x25_defs.ml", "let y = 2;;\n")
            preloaded = t / "preloaded"
            preloaded.mkdir()
            ext_write(preloaded / "x25_prelude_arm.ml", "let x = 1;;\n")
            (preloaded / "TEKMERION_PRELOADED_IMAGE_MARKER").write_text(
                f"format=tekmerion-preloaded-image-marker/v1\nmarker={MARKER_TOKEN}\nkernel_replay=no\n",
                encoding="utf-8",
            )
            ext_write(
                preloaded / "mont_help.ml",
                f'let m = "{MARKER_TOKEN}";;\nlet x = Marshal.from_string "x" 0;;\n',
            )
            common = [
                sys.executable, str(GUARD),
                "--task", "arm.bignum_add.BIGNUM_ADD_CORRECT",
                "--arch", "arm",
                "--object", str(REPO / ".bench/s2n-bignum/arm/generic/bignum_add.o"),
                "--statement", str(REPO / "research/sealed/queries/arm.bignum_add.BIGNUM_ADD_CORRECT.txt"),
                "--manifest", str(REPO / "research/sealed/harness-manifest.json"),
                "--extra-module", "mont_help",
            ]
            res = subprocess.run(common + ["--library-dir", str(preloaded)], capture_output=True, text=True)
            self.assertEqual(res.returncode, 3, res.stdout + res.stderr)
            self.assertIn("preloaded-image-forbidden", res.stderr)
            res = subprocess.run(common + ["--library-dir", str(clean)], capture_output=True, text=True)
            self.assertEqual(res.returncode, 0, res.stdout + res.stderr)
            self.assertIn("reason=no-preloaded-image-marker", res.stdout)

    def test_capture_driver_refuses_mont_help_extra_module(self) -> None:
        if not (H / "hol_lib.cmxa").is_file():
            self.skipTest("HOL Light inputs are not present")
        # A prebuilt image is not required for the extra-module refusal only if
        # the manifest exists; use the committed allowlist rejection path with a
        # synthetic image manifest to avoid a heavy build.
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
            res = subprocess.run(
                [
                    sys.executable, str(CAPTURE),
                    "--task", "arm.bignum_add.BIGNUM_ADD_CORRECT",
                    "--arch", "arm",
                    "--statement", str(REPO / "research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/statement.txt"),
                    "--object", str(REPO / ".bench/s2n-bignum/arm/generic/bignum_add.o"),
                    "--answer", str(REPO / "research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/emitted.answer"),
                    "--image-dir", str(image),
                    "--extra-module", "mont_help",
                    "--workdir", str(t / "wd"),
                ],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(res.returncode, 3, res.stdout + res.stderr)
            self.assertIn("not in the sealed-clean allowlist", res.stderr)
            res = subprocess.run(
                [
                    sys.executable, str(CAPTURE),
                    "--task", "arm.bignum_add.BIGNUM_ADD_CORRECT",
                    "--arch", "arm",
                    "--statement", str(REPO / "research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/statement.txt"),
                    "--object", str(REPO / ".bench/s2n-bignum/arm/generic/bignum_add.o"),
                    "--answer", str(REPO / "research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/emitted.answer"),
                    "--image-dir", str(image),
                    "--extra-module", "dev_moduli",
                    "--workdir", str(t / "wd2"),
                ],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(res.returncode, 3)
            self.assertIn("not in the sealed-clean allowlist", res.stderr)


if __name__ == "__main__":
    unittest.main()
