#!/usr/bin/env python3
"""Focused tests for the T11.122.1 memory policy (decision 0027).

Covers the opt-in validated reserve model, exclusive-host gates, cgroup-only
containment/no-RLIMIT behavior, the unchanged Decision 0026 200G limit, and the
legacy 3x default remaining unchanged (existing cap tests are run separately).
All tests are light and use temporary fake host files.
"""

from __future__ import annotations

import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
HELPER = ROOT / "tools" / "mem_policy.py"
CAP = ROOT / "tools" / "cap.sh"
CAP_RSS = ROOT / "tools" / "cap_rss.sh"
MEM_GUARD = ROOT / "tools" / "mem_guard.sh"
DECISION_0026 = ROOT / "research" / "decisions" / "0026-cgroup-only-memory-enforcement-and-continuation.md"
GIB = 1024 * 1024 * 1024
KIB = 1024


def parse_fields(text: str) -> dict[str, str]:
    for line in text.splitlines():
        if line.startswith("mem_policy:"):
            fields = {}
            for token in line.split()[1:]:
                if "=" in token:
                    key, value = token.split("=", 1)
                    fields[key] = value
            return fields
    return {}


class FakeHost:
    """Temporary fake host inputs addressed through the helper's test seams."""

    def __init__(self, available_kb: int = 100 * 1024 * 1024) -> None:
        self.tmp = Path(tempfile.mkdtemp(prefix="mem-policy-test-"))
        self.meminfo = self.tmp / "meminfo"
        self.pressure = self.tmp / "pressure"
        self.swaps = self.tmp / "swaps"
        self.mounts = self.tmp / "mounts"
        self.self_cgroup = self.tmp / "self_cgroup"
        self.cgroup_root = self.tmp / "cgroup"
        self.proc = self.tmp / "proc"
        self.lock_file = self.tmp / "heavy.lock"
        self.lock_dir = self.tmp / "heavy.lock.d"
        self.proc.mkdir()
        (self.cgroup_root / "testcg").mkdir(parents=True)
        (self.cgroup_root / "cgroup.controllers").write_text(
            "cpuset cpu io memory pids\n", encoding="utf-8"
        )
        (self.cgroup_root / "testcg" / "memory.current").write_text(
            str(64 * 1024 * 1024) + "\n", encoding="utf-8"
        )
        (self.cgroup_root / "testcg" / "memory.max").write_text("max\n", encoding="utf-8")
        self.self_cgroup.write_text("0::/testcg\n", encoding="utf-8")
        self.mounts.write_text(
            "cgroup2 /sys/fs/cgroup cgroup2 rw,nosuid,nodev,noexec,relatime 0 0\n",
            encoding="utf-8",
        )
        self.set_available(available_kb)
        self.set_pressure(full=0.0, some=0.0)
        self.set_swap(False)
        self.lock_file.write_text("", encoding="utf-8")
        # By default pretend a live heavy-session lock directory is held by the
        # test process; individual tests can remove/replace it.
        self.lock_dir.mkdir()
        (self.lock_dir / "pid").write_text(str(os.getpid()) + "\n", encoding="utf-8")

    def cleanup(self) -> None:
        shutil.rmtree(self.tmp, ignore_errors=True)

    def set_available(self, available_kb: int) -> None:
        self.meminfo.write_text(
            "MemTotal:       131564140 kB\n"
            f"MemAvailable:   {available_kb} kB\n"
            "MemFree:        50000000 kB\n"
            "SwapTotal:      0 kB\n"
            "SwapFree:       0 kB\n",
            encoding="utf-8",
        )

    def set_swap(self, active: bool) -> None:
        if active:
            self.swaps.write_text(
                "Filename\tType\tSize\tUsed\tPriority\n"
                "/dev/zram0\tpartition\t131563516\t2876\t100\n",
                encoding="utf-8",
            )
            text = self.meminfo.read_text(encoding="utf-8")
            text = re.sub(r"SwapTotal:.*", "SwapTotal:      131563516 kB", text)
            self.meminfo.write_text(text, encoding="utf-8")
        else:
            self.swaps.write_text(
                "Filename\tType\tSize\tUsed\tPriority\n", encoding="utf-8"
            )
            text = self.meminfo.read_text(encoding="utf-8")
            text = re.sub(r"SwapTotal:.*", "SwapTotal:      0 kB", text)
            self.meminfo.write_text(text, encoding="utf-8")

    def set_pressure(self, full: float, some: float) -> None:
        self.pressure.write_text(
            f"some avg10={some:.2f} avg60={some:.2f} avg300={some:.2f} total=0\n"
            f"full avg10={full:.2f} avg60={full:.2f} avg300={full:.2f} total=0\n",
            encoding="utf-8",
        )

    def add_process(self, pid: int, comm: str, rss_kb: int, pss_kb: int | None = None) -> None:
        pdir = self.proc / str(pid)
        pdir.mkdir(parents=True, exist_ok=True)
        (pdir / "status").write_text(
            f"Name:\t{comm}\nState:\tS (sleeping)\nVmRSS:\t{rss_kb} kB\n",
            encoding="utf-8",
        )
        if pss_kb is not None:
            (pdir / "smaps_rollup").write_text(
                f"Rss: {rss_kb} kB\nPss: {pss_kb} kB\n", encoding="utf-8"
            )

    def env(self) -> dict[str, str]:
        env = os.environ.copy()
        env.update(
            {
                "MEM_POLICY_MEMINFO": str(self.meminfo),
                "MEM_POLICY_PRESSURE": str(self.pressure),
                "MEM_POLICY_SWAPS": str(self.swaps),
                "MEM_POLICY_SELF_CGROUP": str(self.self_cgroup),
                "MEM_POLICY_MOUNTS": str(self.mounts),
                "MEM_POLICY_CGROUP_ROOT": str(self.cgroup_root),
                "MEM_POLICY_PROC": str(self.proc),
                "MEM_POLICY_LOCK_FILE": str(self.lock_file),
                "MEM_POLICY_LOCK_DIR": str(self.lock_dir),
            }
        )
        return env

    def helper_args(self) -> list[str]:
        return [
            sys.executable,
            str(HELPER),
        ]

    def run_helper(
        self,
        cap_kb: int,
        *,
        reserve_kb: int | None = 8 * 1024 * 1024,
        margin_kb: int | None = None,
        exclusive: bool = False,
        intent: str | None = "test-exclusive-intent",
        cgroup_only: bool = True,
        baseline_pids: list[int] | None = None,
        extra: list[str] | None = None,
    ) -> subprocess.CompletedProcess:
        args = self.helper_args() + [
            "check",
            "--policy",
            "reserve",
            "--cap-kb",
            str(cap_kb),
            "--meminfo",
            str(self.meminfo),
            "--pressure",
            str(self.pressure),
            "--swaps",
            str(self.swaps),
            "--self-cgroup",
            str(self.self_cgroup),
            "--mounts",
            str(self.mounts),
            "--cgroup-root",
            str(self.cgroup_root),
            "--proc",
            str(self.proc),
            "--lock-file",
            str(self.lock_file),
            "--lock-dir",
            str(self.lock_dir),
        ]
        if reserve_kb is not None:
            args += ["--reserve-kb", str(reserve_kb)]
        if margin_kb is not None:
            args += ["--margin-kb", str(margin_kb)]
        if cgroup_only:
            args += ["--cgroup-only"]
        if exclusive:
            args += ["--exclusive-host"]
            if intent is not None:
                args += ["--exclusive-intent", intent]
        for pid in baseline_pids or []:
            args += ["--baseline-pid", str(pid)]
        if extra:
            args += extra
        return subprocess.run(
            args, cwd=ROOT, env=self.env(), text=True, capture_output=True, timeout=30
        )


class ReservePolicyTests(unittest.TestCase):
    def setUp(self) -> None:
        self.host = FakeHost()

    def tearDown(self) -> None:
        self.host.cleanup()

    def test_explicit_reserve_calculation_and_max_safe_cap(self) -> None:
        result = self.host.run_helper(16 * 1024 * 1024)
        self.assertEqual(result.returncode, 0, result.stderr)
        fields = parse_fields(result.stdout)
        self.assertEqual(fields["policy"], "reserve")
        self.assertEqual(fields["verdict"], "allow")
        self.assertEqual(fields["cap_bytes"], str(16 * GIB))
        self.assertEqual(fields["reserve_bytes"], str(8 * GIB))
        self.assertEqual(fields["required_available_bytes"], str(24 * GIB))
        self.assertEqual(fields["available_gib"], "100.000")
        self.assertEqual(fields["max_safe_cap_gb"], "92")
        self.assertEqual(fields["containment"], "cgroup_only")
        self.assertEqual(fields["cgroup_v2"], "yes")
        self.assertEqual(fields["cgroup_memory_controller"], "yes")

    def test_explicit_reserve_changes_threshold(self) -> None:
        self.host.set_available(27 * 1024 * 1024)
        result = self.host.run_helper(
            16 * 1024 * 1024, reserve_kb=12 * 1024 * 1024
        )
        self.assertEqual(result.returncode, 3, result.stderr)
        fields = parse_fields(result.stdout)
        self.assertEqual(fields["verdict"], "refuse")
        self.assertEqual(fields["reason"], "available_lt_cap_plus_reserve")
        self.assertEqual(fields["required_available_bytes"], str(28 * GIB))

        self.host.set_available(28 * 1024 * 1024)
        result = self.host.run_helper(
            16 * 1024 * 1024, reserve_kb=12 * 1024 * 1024
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(parse_fields(result.stdout)["verdict"], "allow")

    def test_refuses_when_available_below_cap_plus_reserve(self) -> None:
        self.host.set_available(24 * 1024 * 1024)
        boundary = self.host.run_helper(16 * 1024 * 1024)
        self.assertEqual(boundary.returncode, 0, boundary.stderr)
        self.assertEqual(parse_fields(boundary.stdout)["verdict"], "allow")

        self.host.set_available(23 * 1024 * 1024)
        result = self.host.run_helper(16 * 1024 * 1024)
        self.assertEqual(result.returncode, 3, result.stderr)
        fields = parse_fields(result.stdout)
        self.assertEqual(fields["verdict"], "refuse")
        self.assertEqual(fields["reason"], "available_lt_cap_plus_reserve")
        self.assertIn("REFUSE", result.stderr)

    def test_fail_closed_on_pressure_and_containment(self) -> None:
        self.host.set_pressure(full=20.0, some=20.0)
        result = self.host.run_helper(16 * 1024 * 1024)
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertEqual(parse_fields(result.stdout)["reason"], "psi_full_high")

        self.host.set_pressure(full=0.0, some=0.0)
        result = self.host.run_helper(16 * 1024 * 1024, cgroup_only=False)
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertEqual(parse_fields(result.stdout)["reason"], "containment_unverified")

        self.host.pressure.unlink()
        result = self.host.run_helper(16 * 1024 * 1024)
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertEqual(parse_fields(result.stdout)["reason"], "psi_unavailable")

    def test_cgroup_v2_controller_and_current_fail_closed(self) -> None:
        (self.host.cgroup_root / "cgroup.controllers").write_text(
            "cpu io pids\n", encoding="utf-8"
        )
        result = self.host.run_helper(16 * 1024 * 1024)
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertEqual(
            parse_fields(result.stdout)["reason"],
            "cgroup_memory_controller_unavailable",
        )

        (self.host.cgroup_root / "cgroup.controllers").write_text(
            "memory\n", encoding="utf-8"
        )
        (self.host.cgroup_root / "testcg" / "memory.current").unlink()
        result = self.host.run_helper(16 * 1024 * 1024)
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertEqual(
            parse_fields(result.stdout)["reason"], "cgroup_current_unreadable"
        )

        (self.host.cgroup_root / "testcg" / "memory.current").write_text(
            "1024\n", encoding="utf-8"
        )
        (self.host.cgroup_root / "testcg" / "memory.max").write_text(
            str(8 * GIB) + "\n", encoding="utf-8"
        )
        result = self.host.run_helper(16 * 1024 * 1024)
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertEqual(
            parse_fields(result.stdout)["reason"], "ancestor_cgroup_max_lt_cap"
        )


class ExclusiveHostTests(unittest.TestCase):
    def setUp(self) -> None:
        self.host = FakeHost()

    def tearDown(self) -> None:
        self.host.cleanup()

    def test_exclusive_host_all_gates_satisfied_allows(self) -> None:
        result = self.host.run_helper(16 * 1024 * 1024, exclusive=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        fields = parse_fields(result.stdout)
        self.assertEqual(fields["exclusive_host"], "1")
        self.assertEqual(fields["lock_state"], "held")
        self.assertEqual(fields["swap_active"], "no")
        self.assertEqual(fields["heavy_competitors"], "0")
        self.assertEqual(fields["exclusive_intent"], "test-exclusive-intent")
        self.assertEqual(fields["verdict"], "allow")

    def test_exclusive_requires_explicit_intent(self) -> None:
        result = self.host.run_helper(16 * 1024 * 1024, exclusive=True, intent="")
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertEqual(
            parse_fields(result.stdout)["reason"], "exclusive_intent_missing"
        )

    def test_exclusive_requires_lock_held(self) -> None:
        shutil.rmtree(self.host.lock_dir)
        result = self.host.run_helper(16 * 1024 * 1024, exclusive=True)
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertEqual(parse_fields(result.stdout)["reason"], "lock_not_held")

        self.host.lock_file.unlink()
        result = self.host.run_helper(16 * 1024 * 1024, exclusive=True)
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertEqual(parse_fields(result.stdout)["reason"], "lock_state_unknown")

    def test_exclusive_requires_swap_off(self) -> None:
        self.host.set_swap(True)
        result = self.host.run_helper(16 * 1024 * 1024, exclusive=True)
        self.assertEqual(result.returncode, 3, result.stderr)
        fields = parse_fields(result.stdout)
        self.assertEqual(fields["reason"], "swap_on")
        self.assertEqual(fields["swap_active"], "yes")
        self.assertIn("/dev/zram0", fields["swap_devices"])

    def test_exclusive_rejects_heavy_competitor_unless_baseline_declared(self) -> None:
        self.host.add_process(4242, "heavy-worker", 2 * 1024 * 1024, 2 * 1024 * 1024)
        result = self.host.run_helper(16 * 1024 * 1024, exclusive=True)
        self.assertEqual(result.returncode, 3, result.stderr)
        fields = parse_fields(result.stdout)
        self.assertEqual(fields["reason"], "heavy_competitors")
        self.assertEqual(fields["heavy_competitors"], "1")
        self.assertIn("4242:heavy-worker", fields["heavy_pids"])

        allowed = self.host.run_helper(
            16 * 1024 * 1024, exclusive=True, baseline_pids=[4242]
        )
        self.assertEqual(allowed.returncode, 0, allowed.stderr)
        fields = parse_fields(allowed.stdout)
        self.assertEqual(fields["verdict"], "allow")
        self.assertEqual(fields["heavy_competitors"], "0")
        self.assertIn("4242:heavy-worker", fields["baseline_pids"])

    def test_exclusive_requires_available_at_least_cap_plus_margin(self) -> None:
        self.host.set_available(23 * 1024 * 1024)
        result = self.host.run_helper(16 * 1024 * 1024, exclusive=True)
        self.assertEqual(result.returncode, 3, result.stderr)
        fields = parse_fields(result.stdout)
        self.assertEqual(fields["reason"], "available_lt_cap_plus_margin")
        self.assertEqual(fields["margin_bytes"], str(8 * GIB))

        self.host.set_available(31 * 1024 * 1024)
        result = self.host.run_helper(
            16 * 1024 * 1024,
            exclusive=True,
            reserve_kb=8 * 1024 * 1024,
            margin_kb=16 * 1024 * 1024,
        )
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertEqual(
            parse_fields(result.stdout)["reason"], "available_lt_cap_plus_margin"
        )

        self.host.set_available(32 * 1024 * 1024)
        result = self.host.run_helper(
            16 * 1024 * 1024,
            exclusive=True,
            reserve_kb=8 * 1024 * 1024,
            margin_kb=16 * 1024 * 1024,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(parse_fields(result.stdout)["verdict"], "allow")


class WrapperIntegrationTests(unittest.TestCase):
    def setUp(self) -> None:
        self.host = FakeHost()

    def tearDown(self) -> None:
        self.host.cleanup()

    def run_cap(
        self,
        args: list[str],
        *,
        env_extra: dict[str, str] | None = None,
    ) -> subprocess.CompletedProcess:
        env = self.host.env()
        env["TEKMERION_CAP_RSS_PENDING"] = "1"
        if env_extra:
            env.update(env_extra)
        return subprocess.run(
            [str(CAP), *args],
            cwd=ROOT,
            env=env,
            text=True,
            capture_output=True,
            timeout=30,
        )

    def test_cap_reserve_cgroup_only_runs_without_rlimit_as(self) -> None:
        result = self.run_cap(
            [
                "--no-rlimit",
                "--policy",
                "reserve",
                "--reserve",
                "8G",
                "1G",
                "--",
                "bash",
                "-c",
                "ulimit -v",
            ]
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("unlimited", result.stdout)
        self.assertIn("mem_policy: policy=reserve", result.stderr)
        self.assertIn("verdict=allow", result.stderr)
        self.assertIn("cgroup-only mode: RLIMIT_AS is NOT applied", result.stderr)
        self.assertIn("rlimit_as=disabled", result.stderr)

    def test_cap_reserve_refuses_without_cgroup_containment(self) -> None:
        marker = self.host.tmp / "marker"
        result = self.run_cap(
            ["--reserve", "8G", "1G", "--", "touch", str(marker)],
        )
        self.assertEqual(result.returncode, 2, result.stderr)

        result = self.run_cap(
            [
                "--policy",
                "reserve",
                "--reserve",
                "8G",
                "1G",
                "--",
                "touch",
                str(marker),
            ]
        )
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertIn("requires cgroup-only containment", result.stderr)
        self.assertFalse(marker.exists())

    def test_cap_reserve_refuses_below_cap_plus_reserve(self) -> None:
        self.host.set_available(8 * 1024 * 1024)
        marker = self.host.tmp / "marker"
        result = self.run_cap(
            [
                "--no-rlimit",
                "--policy",
                "reserve",
                "--reserve",
                "8G",
                "1G",
                "--",
                "touch",
                str(marker),
            ]
        )
        self.assertEqual(result.returncode, 3, result.stderr)
        fields = parse_fields(result.stderr)
        self.assertEqual(fields["reason"], "available_lt_cap_plus_reserve")
        self.assertFalse(marker.exists())

    def test_cap_exclusive_host_requires_intent_and_no_competitor(self) -> None:
        marker = self.host.tmp / "marker"
        allowed = self.run_cap(
            [
                "--no-rlimit",
                "--policy",
                "reserve",
                "--exclusive-host",
                "--exclusive-intent",
                "T11.122.4-test",
                "1G",
                "--",
                "touch",
                str(marker),
            ]
        )
        self.assertEqual(allowed.returncode, 0, allowed.stderr)
        self.assertIn("exclusive_host=1", allowed.stderr)
        self.assertIn("lock_state=held", allowed.stderr)
        self.assertIn("verdict=allow", allowed.stderr)
        self.assertTrue(marker.exists())

        marker2 = self.host.tmp / "marker2"
        missing_intent = self.run_cap(
            [
                "--no-rlimit",
                "--policy",
                "reserve",
                "--exclusive-host",
                "1G",
                "--",
                "touch",
                str(marker2),
            ]
        )
        self.assertEqual(missing_intent.returncode, 3, missing_intent.stderr)
        self.assertEqual(
            parse_fields(missing_intent.stderr)["reason"], "exclusive_intent_missing"
        )
        self.assertFalse(marker2.exists())

        self.host.add_process(4343, "competitor", 2 * 1024 * 1024, 2 * 1024 * 1024)
        marker3 = self.host.tmp / "marker3"
        competitor = self.run_cap(
            [
                "--no-rlimit",
                "--policy",
                "reserve",
                "--exclusive-host",
                "--exclusive-intent",
                "T11.122.4-test",
                "1G",
                "--",
                "touch",
                str(marker3),
            ]
        )
        self.assertEqual(competitor.returncode, 3, competitor.stderr)
        self.assertEqual(
            parse_fields(competitor.stderr)["reason"], "heavy_competitors"
        )
        self.assertFalse(marker3.exists())

    def test_nested_cap_sh_under_cgroup_only_contract_has_no_rlimit_as(self) -> None:
        script = (
            "set -u\n"
            "export TEKMERION_CAP_CGROUP_ONLY=1\n"
            f"export TEKMERION_CAP_CGROUP_REPO={str(ROOT)!r}\n"
            "export TEKMERION_CAP_CGROUP_OWNER_PID=\"$BASHPID\"\n"
            f"export MEM_POLICY_MEMINFO={str(self.host.meminfo)!r}\n"
            f"export MEM_POLICY_PRESSURE={str(self.host.pressure)!r}\n"
            f"export MEM_POLICY_SWAPS={str(self.host.swaps)!r}\n"
            f"export MEM_POLICY_SELF_CGROUP={str(self.host.self_cgroup)!r}\n"
            f"export MEM_POLICY_MOUNTS={str(self.host.mounts)!r}\n"
            f"export MEM_POLICY_CGROUP_ROOT={str(self.host.cgroup_root)!r}\n"
            f"export MEM_POLICY_PROC={str(self.host.proc)!r}\n"
            f"export MEM_POLICY_LOCK_FILE={str(self.host.lock_file)!r}\n"
            f"export MEM_POLICY_LOCK_DIR={str(self.host.lock_dir)!r}\n"
            f"{str(CAP)} --policy reserve --reserve 8G 1G -- "
            f"{str(CAP)} --policy reserve --reserve 8G 1G -- "
            "bash -c 'ulimit -v'\n"
            "rc=$?\nexit \"$rc\"\n"
        )
        env = os.environ.copy()
        result = subprocess.run(
            ["bash", "-c", script],
            cwd=ROOT,
            env=env,
            text=True,
            capture_output=True,
            timeout=30,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("unlimited", result.stdout)
        self.assertGreaterEqual(result.stderr.count("rlimit_as=disabled"), 2)
        self.assertNotIn("cannot set RLIMIT_AS", result.stderr)

    def test_decision_0026_200g_limit_and_refusals_unchanged(self) -> None:
        marker = self.host.tmp / "rss-marker"
        above = subprocess.run(
            [
                str(CAP_RSS),
                "--policy",
                "reserve",
                "--decision",
                str(DECISION_0026),
                "201G",
                "--",
                "touch",
                str(marker),
            ],
            cwd=ROOT,
            env=self.host.env(),
            text=True,
            capture_output=True,
            timeout=30,
        )
        self.assertEqual(above.returncode, 2, above.stderr)
        self.assertIn("exceeds the hard 200G maximum", above.stderr)
        self.assertFalse(marker.exists())

        no_decision_200 = subprocess.run(
            [str(CAP_RSS), "200G", "--", "touch", str(marker)],
            cwd=ROOT,
            env=self.host.env(),
            text=True,
            capture_output=True,
            timeout=30,
        )
        self.assertEqual(no_decision_200.returncode, 2, no_decision_200.stderr)
        self.assertIn("exceeds the hard 28G maximum", no_decision_200.stderr)
        self.assertFalse(marker.exists())

        no_decision_17 = subprocess.run(
            [str(CAP_RSS), "17G", "--", "touch", str(marker)],
            cwd=ROOT,
            env=self.host.env(),
            text=True,
            capture_output=True,
            timeout=30,
        )
        self.assertEqual(no_decision_17.returncode, 2, no_decision_17.stderr)
        self.assertIn(
            "exceeds the 16G maximum without an authorization decision",
            no_decision_17.stderr,
        )
        self.assertFalse(marker.exists())

        decision_text = DECISION_0026.read_text(encoding="utf-8")
        self.assertIn("authorized-max-gb: 200", decision_text)
        self.assertIn("authorized-hard-max-gb: 200", decision_text)

    def test_cap_rss_forwards_reserve_exclusive_flags_fail_closed(self) -> None:
        marker = self.host.tmp / "rss-forward-marker"
        result = subprocess.run(
            [
                str(CAP_RSS),
                "--policy",
                "reserve",
                "--reserve",
                "8G",
                "--exclusive-host",
                "128M",
                "--",
                "touch",
                str(marker),
            ],
            cwd=ROOT,
            env=self.host.env(),
            text=True,
            capture_output=True,
            timeout=30,
        )
        self.assertEqual(result.returncode, 3, result.stderr)
        fields = parse_fields(result.stderr)
        self.assertEqual(fields["reason"], "exclusive_intent_missing")
        self.assertIn("mem_policy:", result.stderr)
        self.assertFalse(marker.exists())

    def test_mem_guard_exclusive_mode_uses_same_gates(self) -> None:
        env = self.host.env()
        env["MEMGUARD_MEMINFO"] = str(self.host.meminfo)
        env["MEMGUARD_PRESSURE"] = str(self.host.pressure)
        result = subprocess.run(
            [
                str(MEM_GUARD),
                "--policy",
                "reserve",
                "--cgroup-only",
                "--reserve",
                "8G",
                "--exclusive-host",
                "--exclusive-intent",
                "memguard-exclusive-test",
                "--cap",
                "16G",
            ],
            cwd=ROOT,
            env=env,
            text=True,
            capture_output=True,
            timeout=30,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        fields = parse_fields(result.stdout)
        self.assertEqual(fields["exclusive_host"], "1")
        self.assertEqual(fields["verdict"], "allow")

        self.host.set_swap(True)
        result = subprocess.run(
            [
                str(MEM_GUARD),
                "--policy",
                "reserve",
                "--cgroup-only",
                "--reserve",
                "8G",
                "--exclusive-host",
                "--exclusive-intent",
                "memguard-exclusive-test",
                "--cap",
                "16G",
            ],
            cwd=ROOT,
            env=env,
            text=True,
            capture_output=True,
            timeout=30,
        )
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertEqual(parse_fields(result.stdout)["reason"], "swap_on")

    def test_mem_guard_reserve_mode_uses_explicit_reserve(self) -> None:
        env = self.host.env()
        env["MEMGUARD_MEMINFO"] = str(self.host.meminfo)
        env["MEMGUARD_PRESSURE"] = str(self.host.pressure)
        result = subprocess.run(
            [
                str(MEM_GUARD),
                "--policy",
                "reserve",
                "--cgroup-only",
                "--reserve",
                "8G",
                "--cap",
                "16G",
            ],
            cwd=ROOT,
            env=env,
            text=True,
            capture_output=True,
            timeout=30,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        fields = parse_fields(result.stdout)
        self.assertEqual(fields["required_available_bytes"], str(24 * GIB))
        self.assertEqual(fields["verdict"], "allow")

        self.host.set_available(23 * 1024 * 1024)
        result = subprocess.run(
            [
                str(MEM_GUARD),
                "--policy",
                "reserve",
                "--cgroup-only",
                "--reserve",
                "8G",
                "--cap",
                "16G",
            ],
            cwd=ROOT,
            env=env,
            text=True,
            capture_output=True,
            timeout=30,
        )
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertEqual(
            parse_fields(result.stdout)["reason"], "available_lt_cap_plus_reserve"
        )


if __name__ == "__main__":
    unittest.main(verbosity=2)
