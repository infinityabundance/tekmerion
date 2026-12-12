#!/usr/bin/env python3
"""T11.93.2 — the identity refuses on every changed dimension, for both sweeps.

Run: ``python3 research/experiments/test_experiment_identity.py``

Each dimension (seed, population, kernel, configuration, budget) is changed in a
*self-consistent* copy of the freeze (its ``experiment_id`` and scalar mirrors
are recomputed), so the refusal cannot be blamed on a stale id: the live identity
really does differ, and the message must name the changed key.
"""

import importlib.util
import json
import re
import subprocess
import sys
import tempfile
import unittest
from copy import deepcopy
from pathlib import Path

HERE = Path(__file__).resolve()
REPO = HERE.parents[2]
ENGINE_DIR = HERE.parent

sys.path.insert(0, str(ENGINE_DIR))
import experiment_identity  # noqa: E402

MIRRORS = (
    "emitter_sha256",
    "pass_close_sha256",
    "git_revision",
    "src_tree_sha256",
    "src_clean",
    "seeds",
    "population_manifest_sha256",
)


def load_freeze_module(name, engine_dir):
    spec = importlib.util.spec_from_file_location(name, engine_dir / "freeze_run.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def missing_inputs(spec, repo=REPO):
    """Paths the identity needs but a stripped checkout may not have."""
    required = [spec["emitter_path"], spec["pass_close_path"], spec["population_path"]]
    required += list(spec["hol_entry_files"]) + list(spec["library_files"])
    return [rel for rel in required if not (Path(repo) / rel).exists()]


class _IdentityRefusalMixin:
    """Shared refusal/acceptance tests; mixed into a concrete TestCase below."""
    MODULE_NAME = ""
    ENGINE_DIR = None

    @classmethod
    def setUpClass(cls):
        cls.mod = load_freeze_module(cls.MODULE_NAME, cls.ENGINE_DIR)
        missing = missing_inputs(cls.mod.SPEC)
        if missing:
            raise unittest.SkipTest(f"bench inputs absent: {missing[:3]}")
        # Read the 150 MB emitter and the library once per suite.
        cls.live_record = cls.mod.compute_freeze(REPO)
        cls.live_identity = cls.live_record["identity"]

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.path = Path(self.tmp.name) / "sweep-freeze.json"

    def tearDown(self):
        self.tmp.cleanup()

    def _write_identity(self, identity):
        record = deepcopy(self.live_record)
        record["identity"] = identity
        record["experiment_id"] = experiment_identity.experiment_id(identity)
        for key in MIRRORS:
            record[key] = identity[key]
        self.path.write_text(json.dumps(record))
        return record

    def _refusal(self, identity, needle):
        self._write_identity(identity)
        with self.assertRaises(self.mod.FreezeError) as ctx:
            self.mod.check_freeze(self.path, REPO, live=self.live_identity)
        self.assertIn(needle, str(ctx.exception))
        return str(ctx.exception)

    # -- acceptance ---------------------------------------------------------
    def test_a_matching_freeze_is_accepted(self):
        record = self._write_identity(deepcopy(self.live_identity))
        self.assertEqual(
            record["experiment_id"],
            experiment_identity.experiment_id(record["identity"]))
        frozen = self.mod.check_freeze(self.path, REPO, live=self.live_identity)
        self.assertEqual(frozen["experiment_id"], record["experiment_id"])

    def test_written_freeze_records_an_experiment_id(self):
        self.mod.write_freeze(self.path, REPO)
        written = json.loads(self.path.read_text())
        self.assertEqual(written["schema"], "tekmerion-sweep-freeze/2")
        self.assertIn("identity", written)
        self.assertEqual(
            written["experiment_id"],
            experiment_identity.experiment_id(written["identity"]))
        self.assertEqual(
            self.mod.check_freeze(self.path, REPO)["experiment_id"],
            written["experiment_id"])

    # -- each refusal dimension --------------------------------------------
    def test_a_changed_src_tree_is_refused(self):
        identity = deepcopy(self.live_identity)
        identity["src_tree_sha256"] = "0" * 40
        self._refusal(identity, "src_tree_sha256")

    def test_a_changed_src_clean_flag_is_refused(self):
        identity = deepcopy(self.live_identity)
        identity["src_clean"] = not identity["src_clean"]
        self._refusal(identity, "src_clean")

    def test_a_changed_seed_is_refused(self):
        identity = deepcopy(self.live_identity)
        name = next(iter(identity["seeds"]))
        identity["seeds"][name] = identity["seeds"][name] + 1
        self._refusal(identity, f"seeds.{name}")

    def test_a_changed_population_is_refused(self):
        identity = deepcopy(self.live_identity)
        identity["population_manifest_sha256"] = "0" * 64
        self._refusal(identity, "population_manifest_sha256")

    def test_a_changed_kernel_entry_is_refused(self):
        identity = deepcopy(self.live_identity)
        entry = next(iter(identity["kernel"]["hol_entry"]))
        identity["kernel"]["hol_entry"][entry] = "0" * 64
        self._refusal(identity, "kernel.hol_entry")

    def test_a_changed_kernel_library_is_refused(self):
        identity = deepcopy(self.live_identity)
        lib = next(iter(identity["kernel"]["library_digests"]))
        identity["kernel"]["library_digests"][lib] = "0" * 64
        self._refusal(identity, "kernel.library_digests")

    def test_a_changed_configuration_is_refused(self):
        identity = deepcopy(self.live_identity)
        name, value = next(iter(identity["configuration"].items()))
        identity["configuration"][name] = (
            "tampered" if value != "tampered" else "other")
        self._refusal(identity, f"configuration.{name}")

    def test_a_changed_budget_is_refused(self):
        identity = deepcopy(self.live_identity)
        identity["budgets"]["cap"] = "999G"
        self._refusal(identity, "budgets.cap")

        identity = deepcopy(self.live_identity)
        identity["budgets"]["timeout"] = "1"
        self._refusal(identity, "budgets.timeout")

    def test_an_experiment_id_that_does_not_hash_its_identity_is_refused(self):
        record = deepcopy(self.live_record)
        record["experiment_id"] = "f" * 64
        self.path.write_text(json.dumps(record))
        with self.assertRaises(self.mod.FreezeError) as ctx:
            self.mod.check_freeze(self.path, REPO, live=self.live_identity)
        self.assertIn("experiment_id", str(ctx.exception))

    def test_a_missing_freeze_is_refused(self):
        with self.assertRaises(self.mod.FreezeError):
            self.mod.check_freeze(self.path, REPO, live=self.live_identity)


class Xcii533Identity(_IdentityRefusalMixin, unittest.TestCase):
    MODULE_NAME = "freeze_x533"
    ENGINE_DIR = REPO / "research/experiments/xcii533"


class Xcii534Identity(_IdentityRefusalMixin, unittest.TestCase):
    MODULE_NAME = "freeze_x534"
    ENGINE_DIR = REPO / "research/experiments/xcii534"


class DeclaredConfiguration(unittest.TestCase):
    def test_declared_env_matches_config_rs(self):
        source = (REPO / "src/tools/config.rs").read_text()
        block = source.split("pub const ALL_ENV_VARS: &[&str] = &[", 1)[1]
        block = block.split("];", 1)[0]
        names = re.findall(r'"([A-Z0-9_]+)"', block)
        self.assertEqual(names, list(experiment_identity.DECLARED_ENV))


class SrcBinding(unittest.TestCase):
    """The identity binds the whole src/ tree, and a dirty src/ refuses."""

    def test_live_identity_binds_the_head_src_tree(self):
        identity = experiment_identity.build_identity(
            _minimal_spec(), REPO)
        expected = subprocess.run(
            ["git", "--no-optional-locks", "rev-parse", "HEAD:src"],
            cwd=str(REPO), capture_output=True, text=True, check=True,
        ).stdout.strip()
        self.assertEqual(identity["src_tree_sha256"], expected)
        self.assertIs(identity["src_clean"], True)

    def test_a_dirty_src_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            subprocess.run(["git", "init", "-q", str(repo)], check=True)
            src = repo / "src"
            src.mkdir()
            (src / "clean.rs").write_text("// committed\n")
            subprocess.run(
                ["git", "-c", "user.email=t@example.test",
                 "-c", "user.name=t", "add", "src/clean.rs"],
                cwd=str(repo), check=True)
            subprocess.run(
                ["git", "-c", "user.email=t@example.test",
                 "-c", "user.name=t", "commit", "--no-verify", "-q", "-m", "init"],
                cwd=str(repo), check=True)
            self.assertTrue(experiment_identity.src_worktree_clean(repo))
            (src / "dirty.rs").write_text("// uncommitted\n")
            self.assertFalse(experiment_identity.src_worktree_clean(repo))
            with self.assertRaises(experiment_identity.IdentityError) as ctx:
                experiment_identity.require_clean_src(repo)
            self.assertIn("dirty under src/", str(ctx.exception))


def _minimal_spec():
    """A spec with only the fields the src binding needs."""
    return {
        "emitter_path": "target/debug/emit_x86",
        "pass_close_path": "src/tools/arith_derive/pass_close.rs",
        "generator_path": "research/experiments/xcii464/generate_variants.py",
        "population_path": "research/experiments/xcii534/generator-manifest.json",
        "hol_entry_files": [],
        "library_files": [],
        "seeds": {},
        "budgets": {"cap": "3G", "timeout": "900"},
    }


if __name__ == "__main__":
    unittest.main(verbosity=2)
