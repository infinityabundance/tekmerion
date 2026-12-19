#!/usr/bin/env python3
"""Tests for per-target kernel attempt budgets and failure-information logging (T11.117.10).

Standard library + pytest/unittest only.  All synthetic ledgers/transcripts live
under temporary directories; the only committed evidence read is the protocol
file and the committed attempt table.  No proof file, anchored reserve record or
OTS file is opened.

Run:
    python3 -m pytest tests/test_attempt_budget.py -q
"""

from __future__ import annotations

import hashlib
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOLS = REPO / "tools"
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import attempt_budget as ab  # noqa: E402
import attempt_ledger as al  # noqa: E402
import sealed_spend_gate as gate  # noqa: E402

BUDGET_TOOL = TOOLS / "attempt_budget.py"
PROTOCOL_PATH = REPO / "research/sealed/attempt-budget-protocol.json"
TABLE_JSON = REPO / "research/axis-a/kernel-attempt-budget-table.json"
TABLE_MD = REPO / "research/axis-a/kernel-attempt-budget-table.md"
FAILURE_TEXT = (
    "Error: can't find `bytes_loaded` in the current theory\n"
    "some unrelated trailing line\n"
)
PASS_TEXT = (
    "===VERDICT=== status=checked theorem=FIXTURE_CORRECT\n"
    "===END===\n"
)


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_tmp(root: Path, name: str, text: str) -> Path:
    root.mkdir(parents=True, exist_ok=True)
    path = root / name
    path.write_text(text, encoding="utf-8")
    return path


def make_ledger(
    root: Path,
    *,
    arch: str = "arm",
    default_ctor: str = "ARM_MK_EXEC_RULE",
    ctor: str = "ARM_MK_EXEC_RULE",
    attempt_budget: int | None = None,
    attempts: int = 1,
    x86_retry: bool = False,
    manual_switch: bool = False,
) -> tuple[Path, list[Path]]:
    """Create a synthetic ledger with one or more recorded attempts."""
    root.mkdir(parents=True, exist_ok=True)
    ledger = root / "attempt-ledger.json"
    paths: list[Path] = []
    for index in range(1, attempts + 1):
        transcript = write_tmp(
            root,
            f"verdict.attempt{index}.transcript",
            FAILURE_TEXT if index == 1 or (x86_retry and index == 1) else PASS_TEXT,
        )
        paths.append(transcript)
        if index == 1:
            al.record_attempt(
                str(ledger),
                task=f"{arch}.fixture.FIXTURE_CORRECT",
                arch=arch,
                default_constructor=default_ctor,
                constructor=default_ctor,
                kernel_rc=0,
                transcript_path=str(transcript),
                switch_kind="default",
                attempt_budget=attempt_budget,
            )
        elif x86_retry:
            al.record_attempt(
                str(ledger),
                task=f"{arch}.fixture.FIXTURE_CORRECT",
                arch=arch,
                default_constructor=default_ctor,
                constructor="X86_MK_CORE_EXEC_RULE",
                kernel_rc=0,
                transcript_path=str(transcript),
                switch_kind="automatic_retry",
                attempt_budget=attempt_budget,
            )
        elif manual_switch:
            al.record_attempt(
                str(ledger),
                task=f"{arch}.fixture.FIXTURE_CORRECT",
                arch=arch,
                default_constructor=default_ctor,
                constructor="X86_MK_CORE_EXEC_RULE",
                kernel_rc=0,
                transcript_path=str(transcript),
                switch_kind="manual_switch",
                explicit_constructor=True,
                attempt_budget=attempt_budget,
            )
    return ledger, paths


class AttemptBudgetTests(unittest.TestCase):
    def test_budget_allow_at_limit_and_refuse_overspend(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            ledger_path, paths = make_ledger(root, attempt_budget=1, attempts=1)
            ledger = json.loads(ledger_path.read_text(encoding="utf-8"))
            result = ab.validate_budgeted_ledger(
                ledger, budget=1, ledger_path=str(ledger_path)
            )
            self.assertTrue(result["ok"], result)
            self.assertEqual(result["budget"], 1)
            self.assertEqual(result["attempts"], 1)
            self.assertEqual(result["failure_class_counts"], {"structural_signature": 1})
            # Recording a second attempt against budget=1 is refused at write time.
            second = write_tmp(root, "second.transcript", PASS_TEXT)
            with self.assertRaisesRegex(ValueError, "attempt-budget-exhausted"):
                al.record_attempt(
                    str(ledger_path),
                    task="arm.fixture.FIXTURE_CORRECT",
                    arch="arm",
                    default_constructor="ARM_MK_EXEC_RULE",
                    constructor="ARM_MK_EXEC_RULE",
                    kernel_rc=0,
                    transcript_path=str(second),
                    switch_kind="default",
                    attempt_budget=1,
                )
        # separate temp root for two-attempt ledger
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            ledger_path, _ = make_ledger(
                root, arch="x86", default_ctor="X86_MK_EXEC_RULE", attempts=2, x86_retry=True
            )
            ledger = json.loads(ledger_path.read_text(encoding="utf-8"))
            refused = ab.validate_budgeted_ledger(
                ledger, budget=1, ledger_path=str(ledger_path)
            )
            self.assertFalse(refused["ok"])
            self.assertTrue(
                any("budget-overspend" in p for p in refused["problems"]),
                refused["problems"],
            )
            self.assertTrue(
                any("attempt-after-budget-exhausted" in p for p in refused["problems"]),
                refused["problems"],
            )
            allowed = ab.validate_budgeted_ledger(
                ledger, budget=2, ledger_path=str(ledger_path)
            )
            self.assertTrue(allowed["ok"], allowed)
            self.assertEqual(allowed["attempts"], 2)

    def test_refuse_unlimited_zero_negative_bool_missing_and_invalid_budget(self) -> None:
        self.assertFalse(ab.check_budget_value(None)["ok"])
        self.assertIn("missing", ab.check_budget_value(None)["problems"][0])
        for value in (0, -1, -5):
            result = ab.check_budget_value(value)
            self.assertFalse(result["ok"], value)
            self.assertTrue(any("positive" in p for p in result["problems"]), result)
        for value in ("unlimited", "Unlimited", "infinity", "*"):
            result = ab.check_budget_value(value)
            self.assertFalse(result["ok"], value)
            self.assertTrue(any("unlimited-forbidden" in p for p in result["problems"]), result)
        for value in (True, False, 1.5, "1", [1], {"max_attempts": 1}):
            result = ab.check_budget_value(value)
            self.assertFalse(result["ok"], value)
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            ledger_path, _ = make_ledger(root, attempts=1)
            ledger = json.loads(ledger_path.read_text(encoding="utf-8"))
            for bad in (None, 0, -1, "unlimited", True):
                result = ab.validate_budgeted_ledger(
                    ledger, budget=bad, ledger_path=str(ledger_path)
                )
                self.assertFalse(result["ok"], bad)
                self.assertTrue(result["problems"])
            # Preregistrations with missing/invalid/conflicting budgets are refused.
            missing = {"targets": [{"task": "arm.fixture.FIXTURE_CORRECT"}]}
            self.assertFalse(
                ab.validate_preregistration_budget(missing)["ok"]
            )
            for bad_doc in (
                {"attempt_budget": 0},
                {"attempt_budget": "unlimited"},
                {"attempt_budget": True},
                {"attempt_budget": {"max_attempts": -1}},
                {"attempt_budget": {"max_attempts": 1, "unlimited": True}},
                {"attempt": {"attempt_budget": 0}},
            ):
                result = ab.validate_preregistration_budget(bad_doc)
                self.assertFalse(result["ok"], bad_doc)
            conflict = {
                "targets": [{"task": "arm.fixture.FIXTURE_CORRECT", "attempt_budget": 1}],
                "attempt_budget": {"max_attempts": 2},
            }
            result = ab.validate_preregistration_budget(conflict)
            self.assertFalse(result["ok"])
            self.assertTrue(any("conflict" in p for p in result["problems"]), result)
            valid = {
                "targets": [{"task": "arm.fixture.FIXTURE_CORRECT", "attempt_budget": 1}]
            }
            result = ab.validate_preregistration_budget(valid)
            self.assertTrue(result["ok"], result)
            self.assertEqual(result["budget"], 1)
            attempt_style = {"attempt": {"attempt_budget": 1}}
            result = ab.validate_preregistration_budget(attempt_style)
            self.assertTrue(result["ok"], result)
            self.assertEqual(result["budget"], 1)
            partial = {
                "targets": [
                    {"task": "arm.fixture.A", "attempt_budget": 1},
                    {"task": "arm.fixture.B"},
                ]
            }
            result = ab.validate_preregistration_budget(partial)
            self.assertFalse(result["ok"])
            self.assertTrue(
                any("missing-for-target" in p for p in result["problems"]), result
            )

    def test_retry_counts_against_budget_and_manual_switch_counts(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            ledger_path, _ = make_ledger(
                root, arch="x86", default_ctor="X86_MK_EXEC_RULE", attempts=2, x86_retry=True
            )
            ledger = json.loads(ledger_path.read_text(encoding="utf-8"))
            self.assertEqual(len(ledger["attempts"]), 2)
            self.assertEqual(ledger["attempts"][1]["switch_kind"], "automatic_retry")
            refused = ab.validate_budgeted_ledger(
                ledger, budget=1, ledger_path=str(ledger_path)
            )
            self.assertFalse(refused["ok"])
            self.assertTrue(
                any("attempt-after-budget-exhausted" in p for p in refused["problems"]),
                refused["problems"],
            )
            allowed = ab.validate_budgeted_ledger(
                ledger, budget=2, ledger_path=str(ledger_path)
            )
            self.assertTrue(allowed["ok"], allowed)
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            ledger_path, _ = make_ledger(
                root, arch="x86", default_ctor="X86_MK_EXEC_RULE", attempts=2, manual_switch=True
            )
            ledger = json.loads(ledger_path.read_text(encoding="utf-8"))
            self.assertEqual(ledger["attempts"][1]["switch_kind"], "manual_switch")
            refused = ab.validate_budgeted_ledger(
                ledger, budget=1, ledger_path=str(ledger_path)
            )
            self.assertFalse(refused["ok"])
            # Recording an automatic retry with attempt_budget=1 is refused.
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            t1 = write_tmp(root, "a1.transcript", FAILURE_TEXT)
            t2 = write_tmp(root, "a2.transcript", PASS_TEXT)
            ledger = root / "budgeted.json"
            al.record_attempt(
                str(ledger),
                task="x86.fixture.FIXTURE_CORRECT",
                arch="x86",
                default_constructor="X86_MK_EXEC_RULE",
                constructor="X86_MK_EXEC_RULE",
                kernel_rc=0,
                transcript_path=str(t1),
                switch_kind="default",
                attempt_budget=1,
            )
            with self.assertRaisesRegex(ValueError, "attempt-budget-exhausted"):
                al.record_attempt(
                    str(ledger),
                    task="x86.fixture.FIXTURE_CORRECT",
                    arch="x86",
                    default_constructor="X86_MK_EXEC_RULE",
                    constructor="X86_MK_CORE_EXEC_RULE",
                    kernel_rc=0,
                    transcript_path=str(t2),
                    switch_kind="automatic_retry",
                    attempt_budget=1,
                )

    def test_adversarial_budget_increase_after_results_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            ledger_path, _ = make_ledger(root, attempt_budget=1, attempts=1)
            ledger = json.loads(ledger_path.read_text(encoding="utf-8"))
            # Adversary edits the recorded ledger budget upward after results.
            tampered = json.loads(json.dumps(ledger))
            tampered["attempt_budget"] = 2
            result = ab.validate_budgeted_ledger(
                tampered, budget=1, ledger_path=str(ledger_path)
            )
            self.assertFalse(result["ok"])
            self.assertTrue(
                any("attempt-budget-increase-refused" in p for p in result["problems"]),
                result["problems"],
            )
            # Adversary asks record_attempt to switch the budget to 2.
            second = write_tmp(root, "second.transcript", PASS_TEXT)
            with self.assertRaisesRegex(ValueError, "attempt-budget-mismatch"):
                al.record_attempt(
                    str(ledger_path),
                    task="arm.fixture.FIXTURE_CORRECT",
                    arch="arm",
                    default_constructor="ARM_MK_EXEC_RULE",
                    constructor="ARM_MK_EXEC_RULE",
                    kernel_rc=0,
                    transcript_path=str(second),
                    switch_kind="default",
                    attempt_budget=2,
                )
            # Adversary adds a second attempt by editing the JSON after exhausted.
            tampered2 = json.loads(json.dumps(ledger))
            extra = json.loads(json.dumps(tampered2["attempts"][0]))
            extra["attempt_index"] = 2
            extra["switch_kind"] = "manual_switch"
            extra["manual_switch"] = True
            extra["hand_choice"] = True
            extra["hand_choice_kind"] = al.HAND_CHOICE_KIND
            extra["constructor"] = "ARM_MK_EXEC_RULE"
            tampered2["attempts"].append(extra)
            tampered2["final_attempt_index"] = 2
            tampered2["outcome"] = "exhausted"
            tampered2["attempt_budget"] = 2
            result = ab.validate_budgeted_ledger(
                tampered2, budget=1, ledger_path=str(ledger_path)
            )
            self.assertFalse(result["ok"])
            joined = "\n".join(result["problems"])
            self.assertIn("attempt-budget-increase-refused", joined)
            self.assertIn("budget-overspend", joined)
            # Exhausted outcome with the budget spent is accepted; before limit refused.
            ledger2_path, _ = make_ledger(root / "ok", attempt_budget=1, attempts=1)
            al.finalize_attempt(str(ledger2_path), outcome="exhausted")
            ledger2 = json.loads(ledger2_path.read_text(encoding="utf-8"))
            ok = ab.validate_budgeted_ledger(
                ledger2, budget=1, ledger_path=str(ledger2_path)
            )
            self.assertTrue(ok["ok"], ok)
            early = json.loads(json.dumps(ledger2))
            early["attempt_budget"] = 2
            early_result = ab.validate_budgeted_ledger(
                early, budget=2, ledger_path=str(ledger2_path)
            )
            self.assertFalse(early_result["ok"])
            self.assertTrue(
                any("budget-exhausted-before-limit" in p for p in early_result["problems"]),
                early_result["problems"],
            )

    def test_failure_information_validation_hash_bounds_class_and_unbounded(self) -> None:
        info = al.build_failure_information(text=FAILURE_TEXT, reason="", kernel_rc=0)
        self.assertEqual(info["failure_class"], "structural_signature")
        self.assertEqual(
            set(info),
            {
                "failure_class",
                "message_sha256",
                "message_bytes",
                "message_lines",
                "message_truncated",
            },
        )
        self.assertTrue(ab.validate_failure_information(info) == [])
        self.assertTrue(
            ab.validate_failure_information(info, transcript_raw=FAILURE_TEXT.encode("utf-8"))
            == []
        )
        # Unknown classification refused; builder maps unknown to other.
        bad_class = dict(info, failure_class="mystery")
        self.assertTrue(
            any(
                "failure-information-class" in p
                for p in ab.validate_failure_information(bad_class)
            )
        )
        self.assertEqual(
            al.build_failure_information(
                text=FAILURE_TEXT, failure_class="mystery"
            )["failure_class"],
            "other",
        )
        # Hash mismatch against the transcript refused.
        wrong_hash = dict(info, message_sha256="0" * 64)
        self.assertTrue(
            any(
                "message-sha256-mismatch" in p
                for p in ab.validate_failure_information(
                    wrong_hash, transcript_raw=FAILURE_TEXT.encode("utf-8")
                )
            )
        )
        # Bounded fields: oversize byte/line claims and unbounded raw fields refused.
        oversize_bytes = dict(info, message_bytes=al.MAX_FAILURE_MESSAGE_BYTES + 1)
        self.assertTrue(
            any(
                "message-bytes-unbounded" in p
                for p in ab.validate_failure_information(oversize_bytes)
            )
        )
        oversize_lines = dict(info, message_lines=al.MAX_FAILURE_MESSAGE_LINES + 1)
        self.assertTrue(
            any(
                "message-lines-unbounded" in p
                for p in ab.validate_failure_information(oversize_lines)
            )
        )
        raw_dump = dict(info, message="full transcript text")
        self.assertTrue(
            any(
                "unbounded-or-unknown-field" in p
                for p in ab.validate_failure_information(raw_dump)
            )
        )
        # Many long failure lines produce a bounded, truncated message.
        huge = "\n".join("error " + ("x" * 200) + f" line {i}" for i in range(200)) + "\n"
        big_info = al.build_failure_information(text=huge, reason="failed", kernel_rc=1)
        self.assertLessEqual(big_info["message_bytes"], al.MAX_FAILURE_MESSAGE_BYTES)
        self.assertLessEqual(big_info["message_lines"], al.MAX_FAILURE_MESSAGE_LINES)
        self.assertTrue(big_info["message_truncated"])
        self.assertTrue(
            ab.validate_failure_information(big_info, transcript_raw=huge.encode("utf-8"))
            == []
        )
        # A failed attempt without failure_information is refused by budget validation
        # and by attempt_ledger when explicitly required, but old v1 stays valid by default.
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            ledger_path, _ = make_ledger(root, attempt_budget=1, attempts=1)
            ledger = json.loads(ledger_path.read_text(encoding="utf-8"))
            self.assertTrue(
                ab.validate_budgeted_ledger(
                    ledger, budget=1, ledger_path=str(ledger_path)
                )["ok"]
            )
            stripped = json.loads(json.dumps(ledger))
            stripped["attempts"][0].pop("failure_information", None)
            required = ab.validate_budgeted_ledger(
                stripped, budget=1, ledger_path=str(ledger_path)
            )
            self.assertFalse(required["ok"])
            self.assertTrue(
                any("failure-information-missing" in p for p in required["problems"]),
                required["problems"],
            )
            optional = al.validate_ledger_data(
                stripped, ledger_path=str(ledger_path), require_transcripts=True
            )
            self.assertEqual(optional, [])

    def test_cli_ledger_budget_and_preregistration_checks(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            ledger_path, _ = make_ledger(root, attempt_budget=1, attempts=1)
            prereg = write_tmp(
                root,
                "prereg.json",
                json.dumps(
                    {
                        "targets": [
                            {
                                "task": "arm.fixture.FIXTURE_CORRECT",
                                "attempt_budget": 1,
                            }
                        ]
                    }
                ),
            )
            ok = subprocess.run(
                [
                    sys.executable,
                    str(BUDGET_TOOL),
                    "check-ledger",
                    "--ledger",
                    str(ledger_path),
                    "--preregistration",
                    str(prereg),
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(ok.returncode, 0, ok.stdout + ok.stderr)
            payload = json.loads(ok.stdout)
            self.assertTrue(payload["ok"], payload)
            missing = subprocess.run(
                [
                    sys.executable,
                    str(BUDGET_TOOL),
                    "check-ledger",
                    "--ledger",
                    str(ledger_path),
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertNotEqual(missing.returncode, 0)
            self.assertIn("attempt_budget:missing", missing.stdout)
            too_small = subprocess.run(
                [
                    sys.executable,
                    str(BUDGET_TOOL),
                    "check-ledger",
                    "--ledger",
                    str(ledger_path),
                    "--budget",
                    "1",
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(too_small.returncode, 0, too_small.stdout + too_small.stderr)
            # CLI validate-preregistration refuses missing budget.
            bad_prereg = write_tmp(root, "bad-prereg.json", json.dumps({"targets": []}))
            bad = subprocess.run(
                [
                    sys.executable,
                    str(BUDGET_TOOL),
                    "validate-preregistration",
                    "--preregistration",
                    str(bad_prereg),
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertNotEqual(bad.returncode, 0)
            self.assertIn("attempt-budget:missing", bad.stdout)
            # attempt_ledger CLI records and validates budget + failure information.
            t1 = write_tmp(root, "cli1.transcript", FAILURE_TEXT)
            cli_ledger = root / "cli-ledger.json"
            rec = subprocess.run(
                [
                    sys.executable,
                    str(TOOLS / "attempt_ledger.py"),
                    "record",
                    "--ledger",
                    str(cli_ledger),
                    "--task",
                    "arm.fixture.FIXTURE_CORRECT",
                    "--arch",
                    "arm",
                    "--default-constructor",
                    "ARM_MK_EXEC_RULE",
                    "--constructor",
                    "ARM_MK_EXEC_RULE",
                    "--switch-kind",
                    "default",
                    "--kernel-rc",
                    "0",
                    "--transcript",
                    str(t1),
                    "--attempt-budget",
                    "1",
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(rec.returncode, 0, rec.stdout + rec.stderr)
            self.assertIn("failure_class=structural_signature", rec.stdout)
            val = subprocess.run(
                [
                    sys.executable,
                    str(TOOLS / "attempt_ledger.py"),
                    "validate",
                    "--ledger",
                    str(cli_ledger),
                    "--require-failure-information",
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(val.returncode, 0, val.stdout + val.stderr)

    def test_protocol_validation(self) -> None:
        result = ab.validate_protocol(PROTOCOL_PATH)
        self.assertTrue(result["ok"], result)
        self.assertEqual(result["default_attempt_budget"], 1)
        cli = subprocess.run(
            [
                sys.executable,
                str(BUDGET_TOOL),
                "validate-protocol",
                "--protocol",
                str(PROTOCOL_PATH),
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(cli.returncode, 0, cli.stdout + cli.stderr)
        payload = json.loads(cli.stdout)
        self.assertTrue(payload["ok"], payload)
        base = json.loads(PROTOCOL_PATH.read_text(encoding="utf-8"))
        mutations = []
        bad_schema = json.loads(json.dumps(base))
        bad_schema["schema"] = "wrong"
        mutations.append(bad_schema)
        unlimited = json.loads(json.dumps(base))
        unlimited["budget"]["unlimited_allowed"] = True
        mutations.append(unlimited)
        zero_default = json.loads(json.dumps(base))
        zero_default["budget"]["default"] = 0
        mutations.append(zero_default)
        retry_free = json.loads(json.dumps(base))
        retry_free["budget"]["retry_counts_toward_budget"] = False
        mutations.append(retry_free)
        bad_classes = json.loads(json.dumps(base))
        bad_classes["failure_information"]["failure_classes"] = ["other"]
        mutations.append(bad_classes)
        unbounded = json.loads(json.dumps(base))
        unbounded["failure_information"]["max_message_bytes"] = 10**9
        mutations.append(unbounded)
        for mutated in mutations:
            self.assertFalse(ab.validate_protocol(mutated)["ok"], mutated)

    def test_sealed_spend_gate_budget_hook_integration(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "target/release").mkdir(parents=True, exist_ok=True)
            (root / "tools").mkdir(parents=True, exist_ok=True)
            emitter = root / "target/release/emit"
            emitter.write_bytes(b"fake-frozen-emit")
            frozen = root / "research/sealed/frozen.json"
            frozen.parent.mkdir(parents=True, exist_ok=True)
            frozen.write_text(
                json.dumps(
                    {
                        "engine_binaries": [
                            {
                                "name": "emit",
                                "path": "target/release/emit",
                                "sha256": hashlib.sha256(emitter.read_bytes()).hexdigest(),
                            }
                        ]
                    }
                ),
                encoding="utf-8",
            )
            (root / "tools/sealed_jail.sh").write_text("#!/bin/sh\nexit 2\n", encoding="utf-8")
            obj = root / "obj.o"
            obj.write_bytes(b"object")
            query = root / "query.txt"
            query.write_text("query\n", encoding="utf-8")
            task = "arm.fixture.FIXTURE_CORRECT"

            missing_prereg = write_tmp(
                root,
                "missing-budget-prereg.json",
                json.dumps(
                    {
                        "targets": [
                            {
                                "task": task,
                                "arch": "arm",
                                "op": "tomont",
                                "object": str(obj),
                                "query": str(query),
                            }
                        ]
                    }
                ),
            )
            calls: list[list[str]] = []

            def runner(argv, cwd, env):
                calls.append(argv)
                return subprocess.CompletedProcess(
                    args=argv,
                    returncode=0,
                    stdout=(
                        "ROUTE_SELECTION basis=conclusion class=forward-mont\n"
                        "ROUTE_REASON reason=forward-mont limbs=6 last=1\n"
                        f"PLAN_ONLY arch=arm task={task} op=tomont out=unwritten\n"
                    ),
                    stderr="",
                )

            refused = gate.evaluate_preregistration_gate(
                missing_prereg,
                repo=root,
                frozen_json=frozen,
                runner=runner,
                require_attempt_budget=True,
            )
            self.assertFalse(refused["ok"])
            self.assertIn("attempt-budget-refused", refused["reason"])
            self.assertEqual(calls, [])
            self.assertEqual(refused["results"], [])

            good_prereg = write_tmp(
                root,
                "good-budget-prereg.json",
                json.dumps(
                    {
                        "attempt_budget": 1,
                        "targets": [
                            {
                                "task": task,
                                "arch": "arm",
                                "op": "tomont",
                                "object": str(obj),
                                "query": str(query),
                            }
                        ],
                    }
                ),
            )
            approved = gate.evaluate_preregistration_gate(
                good_prereg,
                repo=root,
                frozen_json=frozen,
                runner=runner,
                require_attempt_budget=True,
            )
            self.assertTrue(approved["ok"], approved)
            self.assertEqual(approved["attempt_budget"]["budget"], 1)
            self.assertEqual(len(calls), 1)
            # Historical callers without the opt-in flag are unchanged.
            legacy = gate.evaluate_preregistration_gate(
                missing_prereg, repo=root, frozen_json=frozen, runner=runner
            )
            self.assertTrue(legacy["ok"], legacy)

    def test_recorded_table_is_deterministic_canonical_and_sourced(self) -> None:
        self.assertTrue(TABLE_JSON.exists())
        self.assertTrue(TABLE_MD.exists())
        doc = json.loads(TABLE_JSON.read_text(encoding="utf-8"))
        self.assertEqual(doc["schema"], ab.TABLE_SCHEMA)
        recomputed = (
            json.dumps(doc, sort_keys=True, indent=2, ensure_ascii=True, allow_nan=False) + "\n"
        )
        self.assertEqual(TABLE_JSON.read_text(encoding="utf-8"), recomputed)
        built = ab.build_table(REPO)
        self.assertEqual(doc, built)
        self.assertEqual(
            ab.render_table_json(built), TABLE_JSON.read_text(encoding="utf-8")
        )
        self.assertEqual(ab.render_table_md(built), TABLE_MD.read_text(encoding="utf-8"))
        # Totals are derived from rows.
        rows = doc["rows"]
        numeric = [r for r in rows if isinstance(r["attempts_taken"], int)]
        self.assertEqual(
            doc["totals"]["attempts_total"],
            sum(r["attempts_taken"] for r in numeric),
        )
        self.assertEqual(doc["totals"]["closes_total"], sum(r["closes"] for r in rows))
        self.assertEqual(
            doc["totals"]["rows_total"], len(rows)
        )
        gt_ids = [r["id"] for r in rows if r["attempts_gt_closes"] is True]
        self.assertEqual(doc["totals"]["rows_attempts_gt_closes_ids"], gt_ids)
        # Every row's source path exists and every line is in range.
        for row in rows:
            self.assertTrue(row["sources"], row["id"])
            for source in row["sources"]:
                path = REPO / source["path"]
                self.assertTrue(path.exists(), source)
                line_count = len(path.read_text(encoding="utf-8").splitlines())
                self.assertGreaterEqual(source["line"], 1, source)
                self.assertLessEqual(source["line"], line_count, source)
            self.assertIn(row["budget_status"], ("recorded", "budget_not_recorded"))
            for failure_class in row["failure_classes"]:
                self.assertIn(failure_class, al.FAILURE_CLASSES)
        ids = {row["id"] for row in rows}
        self.assertIn("reserve3:attempt2", ids)
        for mutant in ("M013", "M043", "M050", "M052", "M059"):
            self.assertIn(f"xcii747:kernel/{mutant}", ids)
        for mutant in ("M011", "M039", "M041", "M053", "M080", "M081", "M083", "M086", "M100"):
            row = next(r for r in rows if r["id"] == f"xcii771:kernel/{mutant}")
            self.assertEqual(row["outcome"], "refused")
            self.assertEqual(row["attempts_taken"], 1)
            self.assertEqual(row["attempt_budget"], 1)
            self.assertEqual(row["budget_status"], "recorded")
            self.assertTrue(row["failure_information_present"])
            self.assertEqual(row["failure_classes"], ["tactic_exception"])
        # CLI --check passes, and a tampered copy fails.
        cli = subprocess.run(
            [sys.executable, str(BUDGET_TOOL), "table", "--check"],
            cwd=str(REPO),
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(cli.returncode, 0, cli.stdout + cli.stderr)
        self.assertIn("check=ok", cli.stdout)
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            out_json = root / "table.json"
            out_md = root / "table.md"
            write = subprocess.run(
                [
                    sys.executable,
                    str(BUDGET_TOOL),
                    "table",
                    "--write",
                    "--json",
                    str(out_json),
                    "--md",
                    str(out_md),
                ],
                cwd=str(REPO),
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(write.returncode, 0, write.stdout + write.stderr)
            self.assertEqual(out_json.read_text(encoding="utf-8"), recomputed)
            check = subprocess.run(
                [
                    sys.executable,
                    str(BUDGET_TOOL),
                    "table",
                    "--check",
                    "--json",
                    str(out_json),
                    "--md",
                    str(out_md),
                ],
                cwd=str(REPO),
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(check.returncode, 0, check.stdout + check.stderr)
            out_json.write_text(recomputed + " ", encoding="utf-8")
            tampered = subprocess.run(
                [
                    sys.executable,
                    str(BUDGET_TOOL),
                    "table",
                    "--check",
                    "--json",
                    str(out_json),
                    "--md",
                    str(out_md),
                ],
                cwd=str(REPO),
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertNotEqual(tampered.returncode, 0)
            self.assertIn("check=FAILED", tampered.stdout)
        # Markdown mentions each row and the totals/source sections.
        md = TABLE_MD.read_text(encoding="utf-8")
        for row in rows:
            self.assertIn(f"`{row['id']}`", md)
        self.assertIn("## Totals", md)
        self.assertIn("Closes vs attempts", md)
        self.assertIn("Refusal vs attempt", md)
        self.assertIn("## Row details and sources", md)


if __name__ == "__main__":  # pragma: no cover
    unittest.main()
