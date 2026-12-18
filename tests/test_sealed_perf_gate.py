#!/usr/bin/env python3
"""Tests for the sealed performance regression and assurance gate (T11.116.16).

These tests exercise the gate's fail-closed decisions, candidate validation,
obligation/G3 regression detection, certificate tamper construction, the
adversarial contamination suite wiring, isolation refusals and one reduced
end-to-end run over the committed incremental-DSFB candidate.  They do not run
HOL Light and do not read human proof files.
"""

from __future__ import annotations

import copy
import hashlib
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOLS = REPO / "tools"
sys.path.insert(0, str(TOOLS))

import sealed_perf_gate as gate  # type: ignore
import acceleration_policy as ap  # type: ignore

CANDIDATE = REPO / "research/sealed/perf-gate-candidate-incremental-dsfb.json"
NATIVE_CERT = REPO / "research/fixtures/native-arith/montmul_n4.cert"


def write_json(path: Path, doc: object) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(doc, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def git(repo: Path, *args: str) -> str:
    completed = subprocess.run(
        [
            "git",
            "-C",
            str(repo),
            "-c",
            "user.name=Gate Test",
            "-c",
            "user.email=gate@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            *args,
        ],
        capture_output=True,
        text=True,
    )
    if completed.returncode != 0:
        raise AssertionError(f"git {' '.join(args)} failed: {completed.stderr}")
    return completed.stdout


def minimal_repo(root: Path) -> None:
    write_json(
        root / "research/assumptions.json",
        {
            "version": 1,
            "classes": ["implementation"],
            "entries": [
                {
                    "id": "A6",
                    "class": "implementation",
                    "meaning": "The compiled checker implements the abstract relations.",
                    "provenance": "research/08-TNPS-SEMANTICS.md section 11 (G3)",
                    "scope": "the native checker binary",
                    "justification": "no executable refinement proof",
                    "invalidation": "a machine-checked counterexample to refinement",
                }
            ],
        },
    )
    write_json(
        root / "research/issuance-gates.json",
        {
            "version": 1,
            "gates": [
                {"id": "G02", "status": "partial", "status_reason": "G3 missing"},
                {"id": "G03", "status": "satisfied", "status_reason": "abstract model only"},
                {"id": "G07", "status": "unsatisfied", "status_reason": "G3 is open"},
            ],
        },
    )
    write_json(
        root / "research/fault-model.json",
        {
            "version": 1,
            "entries": [
                {"id": "F1", "residual_risk": "Not modelled (A2/A6, gap G3)."}
            ],
        },
    )
    write_json(
        root / "research/obligations.json",
        {
            "obligations": [
                {
                    "id": "IX.16",
                    "state": "AWAITING_REVIEW",
                    "acceptance": "G3 executable refinement open",
                    "acceptance_digest": "a" * 64,
                },
                {
                    "id": "OTHER",
                    "state": "OPEN",
                    "acceptance": "unrelated",
                    "acceptance_digest": "b" * 64,
                },
            ]
        },
    )
    write_json(
        root / "research/axis-a/coverage-summary.json",
        {"official_accepted": 1, "official_failure": 0, "superseded": 0},
    )
    (root / "research/axis-a").mkdir(parents=True, exist_ok=True)
    (root / "research/axis-a/coverage.csv").write_text(
        '"task","arch","op","family","status","solver","provenance","construction"\n'
        '"arm.x.X_CORRECT","arm","x","","official_accepted","solver-free","structural","generated:r.md"\n',
        encoding="utf-8",
    )
    git(root, "init", "-q")
    git(root, "add", "-A")
    git(root, "commit", "-q", "-m", "base")


def valid_job(root: Path, job_id: str, pid: int) -> dict:
    base = root / job_id
    return {
        "id": job_id,
        "pid": pid,
        "task_id": "t11111616-test",
        "workdir": str(base / "work"),
        "workdir_mode": "0700",
        "workdir_fresh": True,
        "workdir_owner_ok": True,
        "cleanup": True,
        "scratch_purged": True,
        "out": str(base / "out.cert"),
        "isolation": str(base / "isolation.txt"),
        "open_fds": [0, 1, 2],
        "inherited_fds": [],
        "plugin_loaded_in": "child",
        "parent_unchanged": True,
        "pgrp_equal": True,
        "setsid": False,
        "cross_worker_channels": [],
        "environment": {"PATH": "/usr/bin:/bin"},
    }


class GateDecisionTests(unittest.TestCase):
    def test_required_fields_are_complete_and_unique(self) -> None:
        self.assertEqual(len(gate.REQUIRED_FIELDS), 12)
        self.assertEqual(len(set(gate.REQUIRED_FIELDS)), 12)
        for expected in (
            "accepted_obligations_no_regressions",
            "mathematical_conclusions_unchanged",
            "certificate_validity_independently_checked",
            "canonical_evidence_reproducible",
            "permitted_dependencies_unchanged",
            "sealed_information_flow_no_new_channels",
            "task_isolation_preserved",
            "contamination_tests_pass",
            "cold_and_warm_benchmarks_reported",
            "peak_memory_measured",
            "improvement_statistically_supported",
            "g3_soundness_obligations_preserved_or_strengthened",
        ):
            self.assertIn(expected, gate.REQUIRED_FIELDS)

    def test_decision_fails_closed_on_missing_or_failed_fields(self) -> None:
        fields = {name: gate.field("pass") for name in gate.REQUIRED_FIELDS}
        self.assertTrue(gate.decide(fields, [])["ok"])
        missing = dict(fields)
        missing.pop("peak_memory_measured")
        decision = gate.decide(missing, [])
        self.assertFalse(decision["ok"])
        self.assertEqual(decision["missing"], ["peak_memory_measured"])
        failed = dict(fields)
        failed["certificate_validity_independently_checked"] = gate.field(
            "fail", reason="tampered"
        )
        decision = gate.decide(failed, [])
        self.assertFalse(decision["ok"])
        self.assertIn("certificate_validity_independently_checked", decision["failed"])
        extra_failed = gate.decide(fields, [{"name": "x", "ok": False}])
        self.assertFalse(extra_failed["ok"])
        self.assertEqual(extra_failed["extra_failed"], ["x"])

    def test_no_claim_requires_explicit_null_and_reason(self) -> None:
        with self.assertRaises(gate.GateError):
            gate.field("no-claim", reason="")
        with self.assertRaises(gate.GateError):
            gate.field("no-claim", reason="not significant", claim={"speedup": 1.1})
        no_claim = gate.field("no-claim", reason="not significant", claim=None)
        fields = {name: gate.field("pass") for name in gate.REQUIRED_FIELDS}
        fields["improvement_statistically_supported"] = no_claim
        decision = gate.decide(fields, [])
        self.assertTrue(decision["ok"])
        self.assertEqual(decision["no_claim"], ["improvement_statistically_supported"])
        # A no-claim on any other field is not accepted.
        fields["peak_memory_measured"] = no_claim
        decision = gate.decide(fields, [])
        self.assertFalse(decision["ok"])
        self.assertIn("peak_memory_measured", decision["failed"])

    def test_candidate_validation_refuses_unsafe_manifests(self) -> None:
        base = json.loads(CANDIDATE.read_text(encoding="utf-8"))
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            for mutate in (
                lambda d: d.update({"protocol": "wrong"}),
                lambda d: d.update({"mode": "development"}),
                lambda d: d.update({"cap_gb": 32}),
                lambda d: d.update({"parallel_heavy_processes": True}),
                lambda d: d["optimization"].update({"samples": 2}),
                lambda d: d["optimization"].update({"optimized_mode": d["optimization"]["baseline_mode"]}),
                lambda d: d["optimization"].update({"tool": "/etc/passwd"}),
                lambda d: d["optimization"].update({"system": "does/not/exist.system"}),
            ):
                doc = copy.deepcopy(base)
                mutate(doc)
                path = tmp_path / "candidate.json"
                path.write_text(json.dumps(doc), encoding="utf-8")
                with self.assertRaises(gate.GateError):
                    gate.load_candidate(path, REPO)

    def test_sign_test_and_median(self) -> None:
        p, n = gate.sign_test_p_value(11, 0)
        self.assertEqual(n, 11)
        self.assertAlmostEqual(p, 2 / (2**11))
        p_balanced, _ = gate.sign_test_p_value(5, 5)
        self.assertEqual(p_balanced, 1.0)
        self.assertEqual(gate.median_of([3.0, 1.0, 2.0]), 2.0)
        self.assertEqual(gate.median_of([1.0, 4.0, 2.0, 3.0]), 2.5)

    def test_tampered_resealed_certificate_changes_math_and_reseals(self) -> None:
        text = NATIVE_CERT.read_text(encoding="utf-8")
        tampered = gate._tamper_resealed_certificate(text)
        self.assertNotEqual(text, tampered)
        self.assertIn("digest=sha256:", tampered)
        payload, digest_line = tampered.rsplit("digest=sha256:", 1)
        computed = hashlib.sha256(payload.encode("utf-8")).hexdigest()
        self.assertEqual(digest_line.strip(), computed)
        # The math line really changed, not just the digest.
        orig_coeffs = [line for line in text.splitlines() if line.startswith("coeff=")]
        new_coeffs = [line for line in tampered.splitlines() if line.startswith("coeff=")]
        self.assertNotEqual(orig_coeffs, new_coeffs)


class RepositoryCheckTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory(prefix="tekmerion-perf-gate-")
        self.root = Path(self.tmp.name)
        minimal_repo(self.root)
        self.base = git(self.root, "rev-parse", "HEAD").strip()

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def test_accepted_obligation_regression_is_detected(self) -> None:
        base_result = gate.check_accepted_obligations(self.root, self.base)
        self.assertEqual(base_result["status"], "pass", base_result)
        csv_path = self.root / "research/axis-a/coverage.csv"
        csv_path.write_text(
            csv_path.read_text(encoding="utf-8").replace("official_accepted", "unsupported"),
            encoding="utf-8",
        )
        write_json(
            self.root / "research/axis-a/coverage-summary.json",
            {"official_accepted": 0, "official_failure": 0, "superseded": 0},
        )
        regressed = gate.check_accepted_obligations(self.root, self.base)
        self.assertEqual(regressed["status"], "fail")
        self.assertIn("arm.x.X_CORRECT", regressed["evidence"]["regressions"])

    def test_g3_weakening_is_detected(self) -> None:
        base_result = gate.check_g3(self.root, self.base)
        self.assertEqual(base_result["status"], "pass", base_result)
        assumptions = json.loads((self.root / "research/assumptions.json").read_text(encoding="utf-8"))
        assumptions["entries"][0]["justification"] = "closed by testing"
        write_json(self.root / "research/assumptions.json", assumptions)
        weakened = gate.check_g3(self.root, self.base)
        self.assertEqual(weakened["status"], "fail")
        # Restore and weaken the issuance gate reason instead.
        (self.root / "research/assumptions.json").write_text(
            json.dumps(
                {
                    "version": 1,
                    "classes": ["implementation"],
                    "entries": [
                        {
                            "id": "A6",
                            "class": "implementation",
                            "meaning": "The compiled checker implements the abstract relations.",
                            "provenance": "research/08-TNPS-SEMANTICS.md section 11 (G3)",
                            "scope": "the native checker binary",
                            "justification": "no executable refinement proof",
                            "invalidation": "a machine-checked counterexample to refinement",
                        }
                    ],
                }
            ),
            encoding="utf-8",
        )
        gates = json.loads((self.root / "research/issuance-gates.json").read_text(encoding="utf-8"))
        gates["gates"][2]["status_reason"] = "partially addressed in prose"
        write_json(self.root / "research/issuance-gates.json", gates)
        weakened_gate = gate.check_g3(self.root, self.base)
        self.assertEqual(weakened_gate["status"], "fail")
        self.assertTrue(weakened_gate["evidence"]["issuance_failures"])


class AdversarialGateTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.policy = ap.load_policy(REPO / ap.POLICY_REL)

    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory(prefix="tekmerion-perf-gate-adv-")
        self.root = Path(self.tmp.name)
        self.env = {
            "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
            "HOME": str(self.root),
            "TMPDIR": str(self.root),
        }

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def test_contamination_suite_runs_and_covers_required_attacks(self) -> None:
        commands: list[dict] = []
        result = gate.check_contamination(REPO, dict(os.environ), commands)
        self.assertEqual(result["status"], "pass", result)
        self.assertEqual(result["evidence"]["rc"], 0)
        self.assertGreaterEqual(result["evidence"]["tests_ran"], 13)
        self.assertEqual(result["evidence"]["missing_expected_attack_tests"], [])
        self.assertEqual(result["evidence"]["skipped"], [])
        for name in gate.EXPECTED_ATTACK_TESTS:
            self.assertIn(name, gate.EXPECTED_ATTACK_TESTS)

    def test_gate_isolation_check_refuses_adversarial_witnesses(self) -> None:
        # Run in a fresh interpreter: another repository test installs an
        # in-process audit hook that forbids opening `.ml` sources later in the
        # same process, and the gate legitimately reads the server source to
        # verify its isolation markers.
        good_jobs = [
            valid_job(self.root, "j0", 101),
            valid_job(self.root, "j1", 102),
        ]
        attacks = []
        bad = copy.deepcopy(good_jobs)
        bad[0]["inherited_fds"] = [9]
        attacks.append({"expected": "inherited-fd-open", "jobs": bad})
        bad = copy.deepcopy(good_jobs)
        bad[1]["workdir"] = bad[0]["workdir"]
        attacks.append({"expected": "shared-temp-directory", "jobs": bad})
        bad = copy.deepcopy(good_jobs)
        bad[0]["workdir_mode"] = "0755"
        attacks.append({"expected": "workdir-not-0700", "jobs": bad})
        bad = copy.deepcopy(good_jobs)
        bad[0]["setsid"] = True
        attacks.append({"expected": "cross-worker-process-group", "jobs": bad})
        bad = copy.deepcopy(good_jobs)
        bad[0]["cross_worker_channels"] = ["/tmp/worker.sock"]
        attacks.append({"expected": "cross-worker-channel", "jobs": bad})
        bad = copy.deepcopy(good_jobs)
        bad[0]["environment"] = {"LD_PRELOAD": "/tmp/poison.so"}
        attacks.append({"expected": "prohibited-env", "jobs": bad})
        variants = [{"expected": "pass", "jobs": good_jobs}] + attacks
        input_path = self.root / "variants.json"
        input_path.write_text(
            json.dumps({"variants": variants, "env": self.env}), encoding="utf-8"
        )
        script = (
            "import json, sys\n"
            "from pathlib import Path\n"
            f"sys.path.insert(0, {str(TOOLS)!r})\n"
            "import acceleration_policy as ap\n"
            "import sealed_perf_gate as gate\n"
            "data = json.load(open(sys.argv[1], encoding='utf-8'))\n"
            f"root = Path({str(REPO)!r})\n"
            "policy = ap.load_policy(ap.ROOT_DEFAULT / ap.POLICY_REL)\n"
            "out = []\n"
            "for item in data['variants']:\n"
            "    result = gate.check_task_isolation(root, policy, item['jobs'], [], data['env'])\n"
            "    out.append({'expected': item['expected'], 'status': result['status'], 'detail': result['detail']})\n"
            "print(json.dumps(out))\n"
        )
        proc = subprocess.run(
            [sys.executable, "-c", script, str(input_path)],
            cwd=str(REPO),
            capture_output=True,
            text=True,
            timeout=120,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        results = json.loads(proc.stdout)
        self.assertEqual(results[0]["status"], "pass", results[0])
        for item in results[1:]:
            self.assertEqual(item["status"], "fail", item)
            self.assertIn(item["expected"], item["detail"])

    def test_real_gate_reduced_samples_end_to_end(self) -> None:
        candidate_doc = json.loads(CANDIDATE.read_text(encoding="utf-8"))
        candidate_doc["optimization"]["samples"] = 7
        candidate_doc["optimization"]["warmup"] = 0
        candidate_doc["optimization"]["iterations"] = 2
        candidate_doc["task_id"] = "t11111616-test-gate"
        candidate_path = self.root / "candidate.json"
        candidate_path.write_text(json.dumps(candidate_doc), encoding="utf-8")
        workdir = self.root / "work"
        out_path = self.root / "report.json"
        proc = subprocess.run(
            [
                sys.executable,
                str(TOOLS / "sealed_perf_gate.py"),
                "--root",
                str(REPO),
                "run",
                "--candidate",
                str(candidate_path),
                "--workdir",
                str(workdir),
                "--out",
                str(out_path),
            ],
            cwd=str(REPO),
            capture_output=True,
            text=True,
            timeout=180,
        )
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        self.assertTrue(out_path.is_file())
        report = json.loads(out_path.read_text(encoding="utf-8"))
        self.assertTrue(report["ok"], json.dumps(report["decision"], indent=2))
        self.assertEqual(len(report["fields"]), len(gate.REQUIRED_FIELDS))
        self.assertEqual(report["decision"]["missing"], [])
        self.assertEqual(report["decision"]["failed"], [])
        # All required fields are present and terminal.
        for name in gate.REQUIRED_FIELDS:
            self.assertIn(report["fields"][name]["status"], ("pass", "no-claim"))
        # The independent tamper control refused the resealed wrong coefficient.
        cert_ev = report["fields"]["certificate_validity_independently_checked"]["evidence"]
        self.assertEqual(cert_ev["verify_rc"], 0)
        self.assertTrue(cert_ev["tampered_resealed_refused"])
        # Cold and warm benchmarks and peak memory are actually reported.
        cold_warm = report["fields"]["cold_and_warm_benchmarks_reported"]["evidence"]
        self.assertIn("cold", cold_warm)
        self.assertIn("warm", cold_warm)
        self.assertEqual(report["fields"]["peak_memory_measured"]["status"], "pass")
        self.assertIn(
            report["fields"]["improvement_statistically_supported"]["status"],
            ("pass", "no-claim"),
        )
        self.assertGreater(report["benchmarks"]["statistics"]["median_speedup"], 1.0)


if __name__ == "__main__":
    unittest.main()
