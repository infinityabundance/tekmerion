#!/usr/bin/env python3
"""Tests for the preloaded Mont_help image (T11.112.6).

These tests are deterministic and do not run HOL Light: they check the
committed generator/emitter determinism, the committed image/semantic-table
pins, the axiom-mask/no-new-axiom invariants, and the generated loader source.
The full real-kernel build and two-build byte identity are receipt evidence
(XCII.706), not a unit test (one real load is ~620 s).

Run from the repository root:

    python3 -m unittest tests.test_mont_help_preloaded_image -v
"""

from __future__ import annotations

import hashlib
import json
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
MONT = REPO / "research/dev-corpus/mont"
GEN = MONT / "gen_mont_help_image.py"
BUILD = MONT / "build_mont_help_image.sh"
IMAGE = MONT / "mont_help.image"
SEMANTICS = MONT / "mont_help_image.semantics.txt"
DIGEST = MONT / "mont_help_image.digest"
DEV_MANIFEST = MONT / "sealed-manifest.json"
CHECK_REPLAY = MONT / "check_mont_help_image_replay.sh"
GUARD = REPO / "tools" / "library_trust_guard.py"
CAPTURE = REPO / "tools" / "sealed_capture.sh"
MARKER_TOKEN = "TEKMERION_PRELOADED_IMAGE_MARKER_V1"
SOURCES = [
    REPO / "research/dev-corpus/shared/mont_telescopes.ml",
    MONT / "mont_help_extra.ml",
    MONT / "mont_help_widths.ml",
]
THEOREM_RE = re.compile(r"(?m)^let\s+([A-Z][A-Z0-9_]*)\s*=\s*(?:prove|TAUT|mont_inst_select_mod|mont_inst_correction)\b")


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def digests(path: Path) -> dict[str, str]:
    out: dict[str, str] = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        if "=" in line:
            key, value = line.split("=", 1)
            out[key] = value
    return out


def committed_theorem_names() -> list[str]:
    names: list[str] = []
    for path in SOURCES:
        names.extend(THEOREM_RE.findall(path.read_text(encoding="utf-8")))
    return names


class MontHelpPreloadedImageTests(unittest.TestCase):
    def test_committed_image_and_semantics_pinned(self) -> None:
        self.assertTrue(IMAGE.is_file())
        self.assertTrue(SEMANTICS.is_file())
        self.assertTrue(DIGEST.is_file())
        self.assertLess(IMAGE.stat().st_size, 8_388_608)
        info = digests(DIGEST)
        self.assertEqual(info["format"], "tekmerion-mont-help-image/v1")
        self.assertEqual(info["image_bytes"], str(IMAGE.stat().st_size))
        self.assertEqual(info["image_sha256"], sha256_file(IMAGE))
        self.assertEqual(info["semantics_sha256"], sha256_file(SEMANTICS))
        self.assertEqual(info["theorems"], "118")
        input_lines = [
            line
            for line in DIGEST.read_text(encoding="utf-8").splitlines()
            if line.startswith("input=")
        ]
        self.assertGreaterEqual(len(input_lines), 6)
        for line in input_lines:
            body = line[len("input=") :]
            rel, sha = body.split(" sha256=", 1)
            path = REPO / rel
            self.assertTrue(path.is_file(), rel)
            self.assertEqual(sha, sha256_file(path), rel)

    def test_semantics_table_covers_all_bindings_and_basic_axioms_only(self) -> None:
        text = SEMANTICS.read_text(encoding="utf-8")
        self.assertTrue(text.startswith("MONT_HELP_SEMANTICS_V1\n"))
        lines = text.splitlines()
        thm_lines = [line for line in lines if line.startswith("thm=")]
        names = [line.split(" ", 1)[0][len("thm=") :] for line in thm_lines]
        self.assertEqual(len(names), 118)
        self.assertEqual(len(set(names)), 118)
        self.assertEqual(names, committed_theorem_names())
        for line in thm_lines:
            m = re.match(
                r"^thm=(\w+) mask=([0-9,]*|) hyps=(\d+) "
                r"concl_sha256=([0-9a-f]{64}) hyps_sha256=([0-9a-f]{64})$",
                line,
            )
            self.assertIsNotNone(m, line)
            assert m is not None
            mask = [x for x in m.group(2).split(",") if x]
            self.assertTrue(set(mask) <= {"1", "2", "3"}, line)
        axioms = sorted(line for line in lines if line.startswith("axiom="))
        self.assertEqual(
            [a.split(":", 1)[0] for a in axioms],
            ["axiom=1", "axiom=2", "axiom=3"],
        )
        self.assertNotIn("new_axiom", text)

    def test_emitter_is_deterministic_and_matches_committed_inputs(self) -> None:
        info = digests(DIGEST)
        image_abs = str(IMAGE.resolve())
        with tempfile.TemporaryDirectory() as tmp:
            t = Path(tmp)
            for mode in ("gen", "check"):
                a = t / f"{mode}_a.ml"
                b = t / f"{mode}_b.ml"
                for out in (a, b):
                    res = subprocess.run(
                        [sys.executable, str(GEN), mode, "--out", str(out)],
                        capture_output=True,
                        text=True,
                        check=False,
                    )
                    self.assertEqual(res.returncode, 0, res.stderr)
                self.assertEqual(a.read_bytes(), b.read_bytes(), mode)
            loader_a = t / "loader_a.ml"
            loader_b = t / "loader_b.ml"
            for out in (loader_a, loader_b):
                res = subprocess.run(
                    [
                        sys.executable,
                        str(GEN),
                        "loader",
                        "--out",
                        str(out),
                        "--image",
                        image_abs,
                        "--sha256",
                        info["image_sha256"],
                    ],
                    capture_output=True,
                    text=True,
                    check=False,
                )
                self.assertEqual(res.returncode, 0, res.stderr)
            self.assertEqual(loader_a.read_bytes(), loader_b.read_bytes())
            loader = loader_a.read_text(encoding="utf-8")
            gen = (t / "gen_a.ml").read_text(encoding="utf-8")
            check = (t / "check_a.ml").read_text(encoding="utf-8")
            names = committed_theorem_names()
            self.assertEqual(gen.count("\n  (\""), 118)
            self.assertEqual(check.count("\n  (\""), 118)
            for name in names:
                self.assertIn(f'("{name}", {name})', gen)
                self.assertIn(f'("{name}", {name})', check)
                self.assertIn(f'let {name} : thm = mont_help_assoc_internal "{name}";;', loader)
            self.assertIn(f'let mont_help_image_sha256 = "{info["image_sha256"]}";;', loader)
            self.assertIn(f'let mont_help_image_path = "{image_abs}";;', loader)
            self.assertIn(
                f'let tekmerion_preloaded_image_marker = "{MARKER_TOKEN}";;', loader
            )
            self.assertIn("Marshal.from_string", loader)
            self.assertNotIn(MARKER_TOKEN, gen)
            self.assertNotIn(MARKER_TOKEN, check)
            for text in (gen, check, loader):
                self.assertNotIn(".bench", text)
                self.assertNotIn("proofs/", text)
                self.assertNotIn("new_axiom", text)
            self.assertNotIn("prove(", loader)
            self.assertNotIn("TAUT", loader)
            # The non-theorem helper definitions stay verbatim from committed source.
            for needle in (
                "let r_add_tm = `(+) : real -> real -> real`;;",
                "let mont_val w = mk_comb(r_of_num_tm, mk_comb(val_tm, w));;",
                "let mk_acc_lhs pos k =",
            ):
                self.assertIn(needle, loader)

    def test_build_script_syntax_and_caps(self) -> None:
        res = subprocess.run(
            ["bash", "-n", str(BUILD)], capture_output=True, text=True, check=False
        )
        self.assertEqual(res.returncode, 0, res.stderr)
        text = BUILD.read_text(encoding="utf-8")
        self.assertIn("tools/cap.sh", text)
        self.assertIn("--use-image", text)
        self.assertIn("mont_help_image.digest", text)
        self.assertIn("TEKMERION_PRELOADED_IMAGE_MARKER", text)
        self.assertIn(MARKER_TOKEN, text)
        self.assertNotIn("new_axiom", text)
        # The original unoptimised helper build stays available for comparison.
        replay_build = MONT / "build_mont_help.sh"
        self.assertTrue(replay_build.is_file())
        self.assertIn("TEKMERION_PRELOADED_IMAGE_MARKER", replay_build.read_text(encoding="utf-8"))
        # The replay firing control exists and is syntactically valid.
        self.assertTrue(CHECK_REPLAY.is_file())
        res = subprocess.run(
            ["bash", "-n", str(CHECK_REPLAY)], capture_output=True, text=True, check=False
        )
        self.assertEqual(res.returncode, 0, res.stderr)
        replay_text = CHECK_REPLAY.read_text(encoding="utf-8")
        self.assertIn("tools/cap.sh", replay_text)
        self.assertIn("MONT_HELP_REPLAY_CHECK_OK", replay_text)
        self.assertIn("--compare-only", replay_text)

    def test_dev_corpus_manifest_matches_committed_files(self) -> None:
        data = json.loads(DEV_MANIFEST.read_text(encoding="utf-8"))
        self.assertTrue(data.get("synthetic"))
        tasks = data["tasks"]
        self.assertEqual(len(tasks), 6)
        for entry in tasks:
            obj = MONT / entry["object_path"]
            stmt = MONT / entry["statement_path"]
            self.assertTrue(obj.is_file(), obj)
            self.assertTrue(stmt.is_file(), stmt)
            self.assertEqual(entry["object_sha256"], sha256_file(obj))
            self.assertEqual(entry["statement_sha256"], sha256_file(stmt))
            self.assertIn("_dev_", entry["task"].lower())

    def test_replay_control_compare_only_accepts_and_fails_closed(self) -> None:
        base = [
            "bash",
            str(CHECK_REPLAY),
            "--compare-only",
        ]
        res = subprocess.run(
            base + [str(IMAGE), str(SEMANTICS)],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertIn("MONT_HELP_REPLAY_CHECK_OK", res.stdout)
        with tempfile.TemporaryDirectory() as tmp:
            t = Path(tmp)
            bad_sem = t / "semantics.txt"
            bad_sem.write_bytes(SEMANTICS.read_bytes() + b"# tampered\n")
            res = subprocess.run(
                base + [str(IMAGE), str(bad_sem)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertNotEqual(res.returncode, 0)
            self.assertIn("MONT_HELP_REPLAY_CHECK_FAIL", res.stderr)
            self.assertIn("semantics-sha256-mismatch", res.stderr)
            bad_image = t / "mont_help.image"
            data = bytearray(IMAGE.read_bytes())
            data[-1] ^= 0x01
            bad_image.write_bytes(bytes(data))
            res = subprocess.run(
                base + [str(bad_image), str(SEMANTICS)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertNotEqual(res.returncode, 0)
            self.assertIn("MONT_HELP_REPLAY_CHECK_FAIL", res.stderr)
            self.assertIn("image-sha256-mismatch", res.stderr)
            res = subprocess.run(
                base + [str(IMAGE), str(t / "missing.txt")],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertNotEqual(res.returncode, 0)
            self.assertIn("semantics-missing", res.stderr)

    def _guard_run(
        self,
        root: Path,
        task: str,
        library: Path,
        obj: Path,
        stmt: Path,
        manifest: Path | None,
        *,
        extra: tuple[str, ...] = (),
        allow: bool = False,
    ) -> subprocess.CompletedProcess[str]:
        cmd = [
            sys.executable,
            str(GUARD),
            "--task",
            task,
            "--arch",
            "arm",
            "--library-dir",
            str(library),
            "--object",
            str(obj),
            "--statement",
            str(stmt),
            "--repo-root",
            str(root),
        ]
        if manifest is not None:
            cmd += ["--manifest", str(manifest)]
        for module in extra:
            cmd += ["--extra-module", module]
        if allow:
            cmd.append("--allow-preloaded-image-dev-corpus")
        return subprocess.run(cmd, capture_output=True, text=True, check=False)

    def _guard_fixture(self, tmp: Path):
        root = tmp / "repo"
        dev = root / "research/dev-corpus/fixture"
        dev.mkdir(parents=True)
        obj = dev / "obj.o"
        obj.write_bytes(b"fixture-object\n")
        stmt = dev / "query.txt"
        stmt.write_text("fixture query\n", encoding="utf-8")
        task = "arm.fixture_dev.FIXTURE_DEV_CORRECT"
        manifest = dev / "sealed-manifest.json"
        manifest.write_text(
            json.dumps(
                {
                    "protocol": "tekmerion-sealed",
                    "version": 1,
                    "synthetic": True,
                    "tasks": [
                        {
                            "arch": "arm",
                            "task": task,
                            "object_path": "obj.o",
                            "object_sha256": sha256_file(obj),
                            "statement_path": "query.txt",
                            "statement_sha256": sha256_file(stmt),
                            "status": "valid",
                        }
                    ],
                },
                indent=2,
            )
            + "\n",
            encoding="utf-8",
        )
        (root / "research/axis-a").mkdir(parents=True)
        (root / "research/axis-a/coverage.csv").write_text(
            "task\narm.bignum_add.BIGNUM_ADD_CORRECT\n", encoding="utf-8"
        )
        sealed = root / "research/sealed"
        sealed.mkdir(parents=True)
        (sealed / "reserve-populations.json").write_text(
            json.dumps(
                {"rows": [{"task": "arm.bignum_modinv.BIGNUM_MODINV_CORRECT"}]}
            )
            + "\n",
            encoding="utf-8",
        )
        preloaded = tmp / "preloaded_lib"
        preloaded.mkdir()
        (preloaded / "TEKMERION_PRELOADED_IMAGE_MARKER").write_text(
            f"format=tekmerion-preloaded-image-marker/v1\nmarker={MARKER_TOKEN}\n",
            encoding="utf-8",
        )
        (preloaded / "mont_help.ml").write_text(
            f'let tekmerion_preloaded_image_marker = "{MARKER_TOKEN}";;\n'
            'let x = Marshal.from_string "x" 0;;\n',
            encoding="utf-8",
        )
        (preloaded / "mont_help.cmx").write_bytes(b"")
        (preloaded / "mont_help.cmi").write_bytes(b"")
        source_only = tmp / "source_only_lib"
        source_only.mkdir()
        (source_only / "mont_help.ml").write_text(
            'let x = Marshal.from_string "x" 0;;\n', encoding="utf-8"
        )
        replay = tmp / "replay_lib"
        replay.mkdir()
        (replay / "mont_help.ml").write_text("let x = 1;;\n", encoding="utf-8")
        (replay / "mont_help.cmx").write_bytes(b"")
        (replay / "mont_help.cmi").write_bytes(b"")
        return {
            "root": root,
            "task": task,
            "obj": obj,
            "stmt": stmt,
            "manifest": manifest,
            "preloaded": preloaded,
            "source_only": source_only,
            "replay": replay,
        }

    def test_guard_refuses_preloaded_library_by_default(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            fx = self._guard_fixture(Path(tmp))
            res = self._guard_run(
                fx["root"],
                fx["task"],
                fx["preloaded"],
                fx["obj"],
                fx["stmt"],
                fx["manifest"],
                extra=("mont_help",),
            )
            self.assertEqual(res.returncode, 3, res.stdout + res.stderr)
            self.assertIn("preloaded-image-forbidden", res.stderr)
            self.assertIn("sealed: refused: preloaded-image", res.stderr)
            self.assertIn("marker-file:", res.stderr)
            self.assertIn("preloaded-evidence=", res.stderr)
            src = self._guard_run(
                fx["root"],
                fx["task"],
                fx["source_only"],
                fx["obj"],
                fx["stmt"],
                fx["manifest"],
                extra=("mont_help",),
            )
            self.assertEqual(src.returncode, 3, src.stdout + src.stderr)
            self.assertIn("marshal-from-string:", src.stderr)

    def test_guard_dev_opt_in_is_narrow_and_fails_closed(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            t = Path(tmp)
            fx = self._guard_fixture(t)
            ok = self._guard_run(
                fx["root"],
                fx["task"],
                fx["preloaded"],
                fx["obj"],
                fx["stmt"],
                fx["manifest"],
                extra=("mont_help",),
                allow=True,
            )
            self.assertEqual(ok.returncode, 0, ok.stdout + ok.stderr)
            self.assertIn("preloaded-image-dev-corpus-opt-in", ok.stdout)
            for task, needle in (
                ("arm.bignum_add.BIGNUM_ADD_CORRECT", "task-is-benchmark-or-reserve-id"),
                ("arm.bignum_modinv.BIGNUM_MODINV_CORRECT", "task-is-benchmark-or-reserve-id"),
                ("arm.fixture_dev.NOT_IN_MANIFEST_CORRECT", "task-not-in-dev-corpus-manifest"),
            ):
                res = self._guard_run(
                    fx["root"],
                    task,
                    fx["preloaded"],
                    fx["obj"],
                    fx["stmt"],
                    fx["manifest"],
                    extra=("mont_help",),
                    allow=True,
                )
                self.assertEqual(res.returncode, 3, res.stdout + res.stderr)
                self.assertIn(needle, res.stderr)
            outside_obj = fx["root"] / "outside.o"
            outside_obj.write_bytes(b"outside\n")
            res = self._guard_run(
                fx["root"],
                fx["task"],
                fx["preloaded"],
                outside_obj,
                fx["stmt"],
                fx["manifest"],
                allow=True,
            )
            self.assertEqual(res.returncode, 3)
            self.assertIn("object-outside-dev-corpus", res.stderr)
            outside_stmt = fx["root"] / "outside.txt"
            outside_stmt.write_text("outside\n", encoding="utf-8")
            res = self._guard_run(
                fx["root"],
                fx["task"],
                fx["preloaded"],
                fx["obj"],
                outside_stmt,
                fx["manifest"],
                allow=True,
            )
            self.assertEqual(res.returncode, 3)
            self.assertIn("statement-outside-dev-corpus", res.stderr)
            outside_manifest = fx["root"] / "research/sealed/dev-manifest.json"
            outside_manifest.write_bytes(fx["manifest"].read_bytes())
            res = self._guard_run(
                fx["root"],
                fx["task"],
                fx["preloaded"],
                fx["obj"],
                fx["stmt"],
                outside_manifest,
                allow=True,
            )
            self.assertEqual(res.returncode, 3)
            self.assertIn("manifest-outside-dev-corpus", res.stderr)
            res = self._guard_run(
                fx["root"],
                fx["task"],
                fx["preloaded"],
                fx["obj"],
                fx["stmt"],
                None,
                allow=True,
            )
            self.assertEqual(res.returncode, 3)
            self.assertIn("dev-corpus-manifest-missing", res.stderr)
            # Corrupt benchmark/reserve list fails closed rather than guessing.
            (fx["root"] / "research/sealed/reserve-populations.json").write_text(
                "{not json\n", encoding="utf-8"
            )
            res = self._guard_run(
                fx["root"],
                fx["task"],
                fx["preloaded"],
                fx["obj"],
                fx["stmt"],
                fx["manifest"],
                allow=True,
            )
            self.assertEqual(res.returncode, 3)
            self.assertIn("benchmark-reserve-ids-unverifiable", res.stderr)

    def test_guard_accepts_kernel_replay_library(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            fx = self._guard_fixture(Path(tmp))
            res = self._guard_run(
                fx["root"],
                "arm.bignum_add.BIGNUM_ADD_CORRECT",
                fx["replay"],
                fx["obj"],
                fx["stmt"],
                fx["manifest"],
                extra=("mont_help",),
            )
            self.assertEqual(res.returncode, 0, res.stdout + res.stderr)
            self.assertIn("reason=no-preloaded-image-marker", res.stdout)

    def _capture_fixture_lib(self, path: Path, *, preloaded: bool) -> Path:
        path.mkdir()
        for name in (
            "x25_prelude_arm.cmx",
            "x25_defs.cmx",
            "dev_moduli.cmx",
            "dev_moduli.cmi",
            "mont_help.cmx",
            "mont_help.cmi",
        ):
            (path / name).write_bytes(b"")
        (path / "dev_moduli.ml").write_text("let x = 1;;\n", encoding="utf-8")
        if preloaded:
            (path / "TEKMERION_PRELOADED_IMAGE_MARKER").write_text(
                f"format=tekmerion-preloaded-image-marker/v1\nmarker={MARKER_TOKEN}\n",
                encoding="utf-8",
            )
            (path / "mont_help.ml").write_text(
                f'let tekmerion_preloaded_image_marker = "{MARKER_TOKEN}";;\n'
                'let x = Marshal.from_string "x" 0;;\n',
                encoding="utf-8",
            )
        else:
            (path / "mont_help.ml").write_text(
                "".join(p.read_text(encoding="utf-8") for p in SOURCES),
                encoding="utf-8",
            )
        return path

    def test_sealed_capture_refuses_preloaded_image_and_honours_dev_opt_in(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            t = Path(tmp)
            answer = t / "answer.tactic"
            answer.write_text("ALL_TAC\n", encoding="utf-8")
            preloaded = self._capture_fixture_lib(t / "preloaded", preloaded=True)
            replay = self._capture_fixture_lib(t / "replay", preloaded=False)
            base = [
                "bash",
                str(CAPTURE),
                "--arch",
                "arm",
                "--statement",
                str(MONT / "query_montmul_n4.txt"),
                "--extra-module",
                "dev_moduli",
                "--extra-module",
                "mont_help",
                "--answer",
                str(answer),
                "--object",
                str(MONT / "bignum_montmul_dev_n4.o"),
                "--sealed-manifest",
                str(DEV_MANIFEST),
                "--plan-only",
            ]
            dev_task = "arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT"
            res = subprocess.run(
                base + ["--task", dev_task, "--library-dir", str(preloaded)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(res.returncode, 3, res.stdout + res.stderr)
            self.assertIn("sealed: refused: preloaded-image", res.stderr)
            self.assertNotIn("===CAPTURE PLAN===", res.stdout)
            res = subprocess.run(
                base
                + [
                    "--task",
                    dev_task,
                    "--library-dir",
                    str(preloaded),
                    "--allow-preloaded-image-dev-corpus",
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(res.returncode, 0, res.stdout + res.stderr)
            self.assertIn("===CAPTURE PLAN===", res.stdout)
            self.assertIn("preloaded-image-dev-corpus-opt-in", res.stdout)
            self.assertIn("expected_statement_sha256=derive-in-capture", res.stdout)
            res = subprocess.run(
                base + ["--task", dev_task, "--library-dir", str(replay)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(res.returncode, 0, res.stdout + res.stderr)
            self.assertIn("===CAPTURE PLAN===", res.stdout)
            for task in (
                "arm.bignum_add.BIGNUM_ADD_CORRECT",
                "arm.bignum_modinv.BIGNUM_MODINV_CORRECT",
            ):
                res = subprocess.run(
                    base
                    + [
                        "--task",
                        task,
                        "--library-dir",
                        str(preloaded),
                        "--allow-preloaded-image-dev-corpus",
                    ],
                    capture_output=True,
                    text=True,
                    check=False,
                )
                self.assertEqual(res.returncode, 3, res.stdout + res.stderr)
                self.assertIn("task-is-benchmark-or-reserve-id", res.stderr)
                self.assertNotIn("===CAPTURE PLAN===", res.stdout)

    def test_committed_sources_introduce_no_axioms(self) -> None:
        for path in SOURCES + [MONT / "dev_moduli.ml"]:
            text = path.read_text(encoding="utf-8")
            self.assertNotIn("new_axiom", text, str(path))


if __name__ == "__main__":
    unittest.main()
