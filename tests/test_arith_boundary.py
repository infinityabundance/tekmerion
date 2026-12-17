#!/usr/bin/env python3
"""Tests for tools/arith_boundary.py (T11.112.9).

Fixture-based tests create a throwaway tree under a temp directory; they never
touch the repository's proof tree or network.  Run:

    python3 -m unittest tests.test_arith_boundary -v
"""

from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOL = REPO / "tools" / "arith_boundary.py"


def load_tool():
    spec = importlib.util.spec_from_file_location("arith_boundary_tool", TOOL)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def write(root: Path, rel: str, content: str) -> None:
    path = root / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content, encoding="utf-8")


PROOF_BODY = "let L = prove (`x = x`, REWRITE_TAC[]) in\n" * 40
EMIT_PROOF = 'const PROOF: &str = r#"' + PROOF_BODY + '"#;\n'


def minimal_fixture(root: Path, tool, emit_text: str | None = None) -> None:
    write(root, "src/tools/emit.rs", emit_text if emit_text is not None else EMIT_PROOF)
    stems = []
    for rel in tool.DEDICATED_MODULES:
        stem = Path(rel).stem
        stems.append(stem)
        write(root, rel, "pub enum Placeholder { A }\n")
    mod_lines = [f"mod {stem};" for stem in sorted(stems)]
    write(root, "src/tools/arith_derive/mod.rs", "\n".join(mod_lines) + "\n")


class ArithBoundaryTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tool = load_tool()

    def baseline_for(self, root: Path) -> Path:
        report = self.tool.audit(root)
        baseline = self.tool.build_baseline(report, "fixture")
        path = root / "tools/arith_boundary_baseline.json"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(
            json.dumps(baseline, indent=2, sort_keys=True) + "\n",
            encoding="utf-8",
        )
        return path

    def test_clean_fixture_passes_and_json_is_deterministic(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            minimal_fixture(root, self.tool)
            baseline = self.baseline_for(root)
            report, refusals = self.tool.evaluate(
                root, json.loads(baseline.read_text(encoding="utf-8"))
            )
            self.assertEqual(refusals, [])
            self.assertEqual(report["emit"]["proof_string_blocks"], 1)
            args = [
                sys.executable,
                str(TOOL),
                "--root",
                str(root),
                "--baseline",
                str(baseline),
                "--json",
            ]
            first = subprocess.run(args, capture_output=True, text=True, check=True)
            second = subprocess.run(args, capture_output=True, text=True, check=True)
            self.assertEqual(first.stdout, second.stdout)
            payload = json.loads(first.stdout)
            self.assertEqual(payload["check"], "ok")
            check = subprocess.run(
                [sys.executable, str(TOOL), "--root", str(root), "--baseline", str(baseline), "--check"],
                capture_output=True,
                text=True,
            )
            self.assertEqual(check.returncode, 0, check.stdout + check.stderr)

    def test_new_opaque_proof_block_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            minimal_fixture(root, self.tool)
            baseline = self.baseline_for(root)
            second = 'const PROOF2: &str = r#"' + PROOF_BODY.replace("x = x", "y = y") + '"#;\n'
            write(root, "src/tools/emit.rs", EMIT_PROOF + second)
            _, refusals = self.tool.evaluate(
                root, json.loads(baseline.read_text(encoding="utf-8"))
            )
            codes = {item["code"] for item in refusals}
            self.assertIn("emit-proof-block-count-growth", codes)
            self.assertIn("emit-new-opaque-proof-block", codes)

    def test_edited_opaque_proof_block_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            minimal_fixture(root, self.tool)
            baseline = self.baseline_for(root)
            edited = 'const PROOF: &str = r#"' + PROOF_BODY.replace("x = x", "y = y") + '"#;\n'
            write(root, "src/tools/emit.rs", edited)
            _, refusals = self.tool.evaluate(
                root, json.loads(baseline.read_text(encoding="utf-8"))
            )
            codes = {item["code"] for item in refusals}
            self.assertIn("emit-new-opaque-proof-block", codes)

    def test_macro_rules_and_foreign_proof_include_are_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            minimal_fixture(root, self.tool)
            baseline = self.baseline_for(root)
            write(
                root,
                "src/tools/emit.rs",
                EMIT_PROOF
                + 'macro_rules! new_recipe { () => { "" } }\n'
                + 'const EXTRA: &str = include_str!("proof.ml");\n',
            )
            _, refusals = self.tool.evaluate(
                root, json.loads(baseline.read_text(encoding="utf-8"))
            )
            codes = {item["code"] for item in refusals}
            self.assertIn("emit-macro-rules-growth", codes)
            self.assertIn("emit-foreign-proof-include", codes)

    def test_unregistered_and_missing_typed_modules_are_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            minimal_fixture(root, self.tool)
            baseline = self.baseline_for(root)
            write(root, "src/tools/arith_derive/extra_recipe.rs", "pub fn f() {}\n")
            (root / "src/tools/arith_derive/carry_graph.rs").unlink()
            _, refusals = self.tool.evaluate(
                root, json.loads(baseline.read_text(encoding="utf-8"))
            )
            codes = {item["code"] for item in refusals}
            self.assertIn("unregistered-arith-module", codes)
            self.assertIn("missing-typed-module", codes)

    def test_repository_check_passes(self) -> None:
        result = subprocess.run(
            [sys.executable, str(TOOL), "--check"],
            capture_output=True,
            text=True,
            cwd=str(REPO),
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("arith_boundary: check=ok", result.stdout)


if __name__ == "__main__":
    unittest.main()
