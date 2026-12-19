#!/usr/bin/env python3
"""Tests for tools/cap_rss.sh -- cgroup v2 memory.max RSS cap wrapper.

Covers:
  * argument/limit refusals (>16G, invalid limit, missing command)
  * default cap (6G) is applied as cgroup memory.max
  * a bounded small Python allocation succeeds with oom_kill=0
  * a bounded Python allocation over the cap is OOM-killed (cgroup bite)
  * command arguments and exit status are passed through unchanged
  * unavailable cgroup enforcement refuses without running the command
  * at most one heavy process: a concurrent invocation is refused by the
    cap.sh heavy-session lock (exit 75)

The tests use a small cgroup cap (128M) and a bounded Python allocation, and a
deterministic fake `free` via CAP_GUARD_FREE.  If cgroup v2 user-scope
enforcement or systemd-run is unavailable on the host, the cgroup-dependent
tests are skipped with the probe output; the refusal tests still run.
"""

from __future__ import annotations

import json
import os
import re
import resource
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CAP_RSS = ROOT / "tools" / "cap_rss.sh"
CAP = ROOT / "tools" / "cap.sh"
DECISION_0025 = ROOT / "research" / "decisions" / "0025-attempt2-final-memory-cap.md"
DECISION_0026 = ROOT / "research" / "decisions" / "0026-cgroup-only-memory-enforcement-and-continuation.md"

CAP_128M = 128 * 1024 * 1024
CAP_6G = 6 * 1024 * 1024 * 1024
CAP_17G = 17 * 1024 * 1024 * 1024
CAP_200G = 200 * 1024 * 1024 * 1024


def write_fake_free(directory: Path) -> Path:
    path = directory / "free"
    path.write_text(
        "#!/bin/sh\n"
        "printf '              total        used        free      shared  buff/cache   available\\n'\n"
        "printf 'Mem:             125          17          92           0          16         %s\\n' \"${CAP_FAKE_AVAIL:-108}\"\n"
        "printf 'Swap:            125          23         102\\n'\n",
        encoding="utf-8",
    )
    path.chmod(0o755)
    return path


def parse_int(stderr: str, key: str) -> int | None:
    match = re.search(rf"\b{re.escape(key)}=(\d+)\b", stderr)
    return int(match.group(1)) if match else None


def outer_cap_session_active() -> bool:
    """True when this test process runs inside an outer tools/cap.sh session."""
    owner = os.environ.get("TEKMERION_CAP_LOCK_OWNER_PID", "")
    repo = os.environ.get("TEKMERION_CAP_LOCK_REPO", "")
    if not owner.isdigit() or not repo:
        return False
    try:
        os.kill(int(owner), 0)
    except OSError:
        return False
    return Path(repo).resolve() == ROOT.resolve()


class CapRssTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.tmpdir = Path(tempfile.mkdtemp(prefix="cap-rss-test-"))
        cls.env = os.environ.copy()
        cls.env["CAP_GUARD_FREE"] = str(write_fake_free(cls.tmpdir))
        cls.env["CAP_FAKE_AVAIL"] = "108"

        probe = subprocess.run(
            [
                str(CAP_RSS),
                "--as-cap",
                "1G",
                "128M",
                "--",
                sys.executable,
                "-c",
                "print('probe-ok')",
            ],
            cwd=ROOT,
            env=cls.env,
            text=True,
            capture_output=True,
            timeout=120,
        )
        cls.probe = probe
        cls.cgroup_available = (
            probe.returncode == 0
            and "probe-ok" in probe.stdout
            and "rss_cap_bytes=134217728" in probe.stderr
            and "memory.max=134217728" in probe.stderr
            and "memory.events.oom_kill=0" in probe.stderr
        )

    @classmethod
    def tearDownClass(cls) -> None:
        import shutil

        shutil.rmtree(cls.tmpdir, ignore_errors=True)

    def require_cgroup(self) -> None:
        if not self.cgroup_available:
            self.skipTest(
                "cgroup v2 user-scope enforcement unavailable; probe rc="
                f"{self.probe.returncode} stderr={self.probe.stderr.strip()!r}"
            )

    def run_rss(
        self,
        args: list[str],
        env_extra: dict[str, str] | None = None,
        timeout: int = 120,
    ) -> subprocess.CompletedProcess:
        env = self.env.copy()
        if env_extra:
            env.update(env_extra)
        return subprocess.run(
            [str(CAP_RSS), *args],
            cwd=ROOT,
            env=env,
            text=True,
            capture_output=True,
            timeout=timeout,
        )

    def test_refuses_limit_above_16g(self) -> None:
        marker = self.tmpdir / "above-16g-ran"
        result = self.run_rss(["17G", "--", "touch", str(marker)])
        self.assertEqual(result.returncode, 2, result.stderr)
        self.assertIn("exceeds the 16G maximum", result.stderr)
        self.assertFalse(marker.exists(), "command ran despite refused limit")

        marker2 = self.tmpdir / "above-16g-as-cap-ran"
        result2 = self.run_rss(
            ["--as-cap", "20G", "128M", "--", "touch", str(marker2)]
        )
        self.assertEqual(result2.returncode, 2, result2.stderr)
        self.assertIn("exceeds the 16G maximum", result2.stderr)
        self.assertFalse(marker2.exists(), "command ran despite refused --as-cap")

    def test_invalid_limit_or_missing_command_refused(self) -> None:
        bad = self.run_rss(["0G", "--", "true"])
        self.assertEqual(bad.returncode, 2)
        malformed = self.run_rss(["12X", "--", "true"])
        self.assertEqual(malformed.returncode, 2)
        missing = self.run_rss(["128M", "--"])
        self.assertEqual(missing.returncode, 2)
        self.assertIn("usage:", missing.stderr)

    def test_refuses_above_16g_without_decision_and_above_28g_always(self) -> None:
        marker = self.tmpdir / "decision-refused-ran"
        no_decision = self.run_rss(["17G", "--", "touch", str(marker)])
        self.assertEqual(no_decision.returncode, 2, no_decision.stderr)
        self.assertIn("exceeds the 16G maximum without an authorization decision", no_decision.stderr)
        self.assertFalse(marker.exists(), "command ran without 17G authorization")

        as_cap = self.run_rss(
            ["--as-cap", "17G", "128M", "--", "touch", str(marker)]
        )
        self.assertEqual(as_cap.returncode, 2, as_cap.stderr)
        self.assertIn("exceeds the 16G maximum without an authorization decision", as_cap.stderr)
        self.assertFalse(marker.exists(), "command ran with un-authorized --as-cap")

        above_hard = self.run_rss(
            ["--decision", str(DECISION_0025), "29G", "--", "touch", str(marker)]
        )
        self.assertEqual(above_hard.returncode, 2, above_hard.stderr)
        self.assertIn("exceeds the hard 28G maximum", above_hard.stderr)
        self.assertFalse(marker.exists(), "command ran above the 28G hard maximum")

    def test_decision_validation_fail_closed(self) -> None:
        marker = self.tmpdir / "bad-decision-ran"
        missing = self.run_rss(
            ["--decision", str(self.tmpdir / "missing.md"), "17G", "--", "touch", str(marker)]
        )
        self.assertEqual(missing.returncode, 2, missing.stderr)
        self.assertIn("missing or unreadable", missing.stderr)
        self.assertFalse(marker.exists())

        malformed_path = self.tmpdir / "malformed-decision.md"
        malformed_path.write_text("no authorization line here\n", encoding="utf-8")
        malformed = self.run_rss(
            ["--decision", str(malformed_path), "17G", "--", "touch", str(marker)]
        )
        self.assertEqual(malformed.returncode, 2, malformed.stderr)
        self.assertIn("has no valid 'authorized-max-gb", malformed.stderr)
        self.assertFalse(marker.exists())

        too_high_path = self.tmpdir / "too-high-decision.md"
        too_high_path.write_text("authorized-max-gb: 29\n", encoding="utf-8")
        too_high = self.run_rss(
            ["--decision", str(too_high_path), "17G", "--", "touch", str(marker)]
        )
        self.assertEqual(too_high.returncode, 2, too_high.stderr)
        self.assertIn("above the hard 28G maximum", too_high.stderr)
        self.assertFalse(marker.exists())

        low_path = self.tmpdir / "low-decision.md"
        low_path.write_text("authorized-max-gb: 14\n", encoding="utf-8")
        low = self.run_rss(
            ["--decision", str(low_path), "17G", "--", "touch", str(marker)]
        )
        self.assertEqual(low.returncode, 2, low.stderr)
        self.assertIn("exceeds the 14G maximum authorized by decision", low.stderr)
        self.assertFalse(marker.exists())

    def test_decision_0026_authorizes_200g_cgroup_only(self) -> None:
        self.require_cgroup()
        base = resource.getrlimit(resource.RLIMIT_AS)
        result = self.run_rss(
            [
                "--decision",
                str(DECISION_0026),
                "200G",
                "--",
                sys.executable,
                "-c",
                "import resource; print(resource.getrlimit(resource.RLIMIT_AS))",
            ],
            env_extra={"CAP_FAKE_AVAIL": "700"},
            timeout=90,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), str(base))
        self.assertIn(f"rss_cap_bytes={CAP_200G}", result.stderr)
        self.assertIn(f"memory.max={CAP_200G}", result.stderr)
        self.assertIn("memory.swap.max=0", result.stderr)
        self.assertIn("rlimit_as=", result.stderr)
        self.assertIn("rlimit_as=disabled", result.stderr)

        above = self.run_rss(
            ["--decision", str(DECISION_0026), "201G", "--", "true"],
            env_extra={"CAP_FAKE_AVAIL": "700"},
        )
        self.assertEqual(above.returncode, 2, above.stderr)
        self.assertIn("exceeds the hard 200G maximum", above.stderr)

        bad_path = self.tmpdir / "bad-hard-decision.md"
        bad_path.write_text(
            "authorized-max-gb: 200\nauthorized-hard-max-gb: abc\n",
            encoding="utf-8",
        )
        malformed = self.run_rss(
            ["--decision", str(bad_path), "200G", "--", "true"],
            env_extra={"CAP_FAKE_AVAIL": "700"},
        )
        self.assertEqual(malformed.returncode, 2, malformed.stderr)
        self.assertIn("malformed 'authorized-hard-max-gb' line", malformed.stderr)

        too_high_path = self.tmpdir / "too-high-hard-decision.md"
        too_high_path.write_text(
            "authorized-max-gb: 600\nauthorized-hard-max-gb: 600\n",
            encoding="utf-8",
        )
        above_absolute = self.run_rss(
            ["--decision", str(too_high_path), "600G", "--", "true"],
            env_extra={"CAP_FAKE_AVAIL": "2000"},
        )
        self.assertEqual(above_absolute.returncode, 2, above_absolute.stderr)
        self.assertIn("above the absolute 512G maximum", above_absolute.stderr)

    def test_decision_authorizes_17g_up_to_28g(self) -> None:
        self.require_cgroup()
        result = self.run_rss(
            [
                "--as-cap", "17G",
                "--decision", str(DECISION_0025),
                "17G",
                "--",
                sys.executable,
                "-c",
                "print('authorized-ok')",
            ]
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("authorized-ok", result.stdout)
        self.assertIn(f"rss_cap_bytes={CAP_17G}", result.stderr)
        self.assertIn("rss_cap=17G", result.stderr)
        self.assertIn(f"memory.max={CAP_17G}", result.stderr)
        self.assertIn("memory.swap.max=0", result.stderr)
        self.assertIn(f"decision={DECISION_0025.resolve()}", result.stderr)

    def test_rss_log_samples_once_per_second_and_reports_peak(self) -> None:
        self.require_cgroup()
        log_path = self.tmpdir / "rss-samples.jsonl"
        if log_path.exists():
            log_path.unlink()
        code = (
            "import time; time.sleep(2.35); "
            "b = bytearray(8 * 1024 * 1024); print('sampled-ok', len(b))"
        )
        result = self.run_rss(
            [
                "--as-cap", "1G",
                "--rss-log", str(log_path),
                "128M",
                "--",
                sys.executable,
                "-c",
                code,
            ],
            timeout=60,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("sampled-ok 8388608", result.stdout)
        self.assertTrue(log_path.is_file(), "rss log was not written")
        lines = [
            json.loads(line)
            for line in log_path.read_text(encoding="utf-8").splitlines()
            if line.strip()
        ]
        self.assertGreaterEqual(len(lines), 3, lines)
        for record in lines:
            self.assertIn("epoch_s", record)
            self.assertIn("elapsed_s", record)
            self.assertIn("memory_current_bytes", record)
            self.assertIsInstance(record["memory_current_bytes"], int)
            self.assertGreaterEqual(record["memory_current_bytes"], 0)
        elapsed = [float(r["elapsed_s"]) for r in lines]
        self.assertEqual(elapsed, sorted(elapsed))
        self.assertLessEqual(elapsed[0], 0.5)
        self.assertGreaterEqual(elapsed[-1], 2.0)
        gaps = [elapsed[i + 1] - elapsed[i] for i in range(len(elapsed) - 1)]
        # The middle gaps should be about one second (final gap is short).
        self.assertTrue(
            any(0.7 <= gap <= 1.5 for gap in gaps),
            f"no ~1s sampling gap in {gaps}",
        )
        self.assertIn("rss_samples=", result.stderr)
        self.assertIn("rss_sampler_rc=0", result.stderr)
        self.assertIn(f"rss_log={log_path.resolve()}", result.stderr)
        self.assertIn("memory.events.oom_kill=0", result.stderr)
        peak = parse_int(result.stderr, "memory.peak_bytes")
        self.assertIsNotNone(peak)
        assert peak is not None
        self.assertGreaterEqual(peak, 8 * 1024 * 1024)

    def test_rss_log_survives_workload_oom_and_records_final_sample(self) -> None:
        self.require_cgroup()
        log_path = self.tmpdir / "rss-oom.jsonl"
        if log_path.exists():
            log_path.unlink()
        code = (
            "b = bytearray(300 * 1024 * 1024); "
            "print('should-not-print', len(b))"
        )
        result = self.run_rss(
            [
                "--timeout", "60",
                "--rss-log", str(log_path),
                "128M",
                "--",
                sys.executable, "-c", code,
            ],
            timeout=90,
        )
        self.assertNotEqual(result.returncode, 0, result.stderr)
        self.assertNotIn("should-not-print", result.stdout)
        self.assertIn("rss_sampler_rc=0", result.stderr)
        self.assertTrue(log_path.is_file(), "rss log missing after OOM run")
        lines = [
            json.loads(line)
            for line in log_path.read_text(encoding="utf-8").splitlines()
            if line.strip()
        ]
        self.assertGreaterEqual(len(lines), 2, lines)
        self.assertIn("rss_samples=", result.stderr)
        samples = parse_int(result.stderr, "rss_samples")
        self.assertIsNotNone(samples)
        assert samples is not None
        self.assertEqual(samples, len(lines))
        peak_seen = max(
            (r.get("memory_peak_bytes") or r["memory_current_bytes"] for r in lines),
            default=0,
        )
        self.assertGreaterEqual(peak_seen, CAP_128M // 2)
        peak = parse_int(result.stderr, "memory.peak_bytes")
        self.assertIsNotNone(peak)
        assert peak is not None
        self.assertGreaterEqual(peak, CAP_128M // 2)
        self.assertLessEqual(peak, CAP_128M)

    def test_outer_group_sampler_sees_nested_cap_session(self) -> None:
        self.require_cgroup()
        code = (
            "import time; "
            "b = bytearray(64 * 1024 * 1024); "
            "time.sleep(1.2); "
            "print('nested-ok', len(b))"
        )
        result = self.run_rss(
            [
                "256M",
                "--",
                str(CAP), "256M", "--",
                sys.executable, "-c", code,
            ],
            timeout=60,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("nested-ok 67108864", result.stdout)
        cap_lines = [
            line for line in result.stderr.splitlines()
            if line.startswith("cap.sh: group=")
        ]
        self.assertGreaterEqual(len(cap_lines), 2, cap_lines)
        # The outer cap.sh line is printed after its nested command completes;
        # its tree sampler must include the nested setsid session's allocation.
        outer = cap_lines[-1]
        self.assertIn("rlimit_as=disabled", outer)
        outer_peak = parse_int(outer, "sampled_group_peak_rss_kb")
        self.assertIsNotNone(outer_peak, outer)
        assert outer_peak is not None
        self.assertGreaterEqual(
            outer_peak,
            50 * 1024,
            f"outer tree sampler missed nested allocation: {outer!r}",
        )

    def test_rss_log_unwritable_refuses_before_command(self) -> None:
        self.require_cgroup()
        marker = self.tmpdir / "unwritable-log-ran"
        result = self.run_rss(
            [
                "--as-cap", "1G",
                "--rss-log", str(self.tmpdir / "no-such-dir" / "rss.jsonl"),
                "128M",
                "--",
                "touch",
                str(marker),
            ]
        )
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertIn("REFUSE: cannot open RSS log", result.stderr)
        self.assertFalse(marker.exists(), "command ran despite unwritable rss log")

    def test_small_allocation_succeeds_under_128m(self) -> None:
        self.require_cgroup()
        code = (
            "b = bytearray(16 * 1024 * 1024); "
            "print('alloc-ok', len(b))"
        )
        result = self.run_rss(["128M", "--", sys.executable, "-c", code])
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("alloc-ok 16777216", result.stdout)
        self.assertIn("rss_cap_bytes=134217728", result.stderr)
        self.assertIn("rss_cap=128M", result.stderr)
        self.assertIn("memory.max=134217728", result.stderr)
        self.assertIn("memory.swap.max=0", result.stderr)
        self.assertEqual(parse_int(result.stderr, "memory.events.oom_kill"), 0)
        if not outer_cap_session_active():
            self.assertIn("cap.sh: group=", result.stderr)
        peak = parse_int(result.stderr, "memory.peak_bytes")
        self.assertIsNotNone(peak)
        assert peak is not None
        self.assertGreaterEqual(peak, 16 * 1024 * 1024)
        self.assertLessEqual(peak, CAP_128M)

    def test_allocation_over_cap_is_oom_killed(self) -> None:
        self.require_cgroup()
        code = (
            "b = bytearray(300 * 1024 * 1024); "
            "print('should-not-print', len(b))"
        )
        result = self.run_rss(
            ["--timeout", "60", "128M", "--", sys.executable, "-c", code],
            timeout=90,
        )
        self.assertNotEqual(result.returncode, 0, result.stderr)
        self.assertIn(result.returncode, (137, -9), result.stderr)
        self.assertNotIn("should-not-print", result.stdout)
        oom_kill = parse_int(result.stderr, "memory.events.oom_kill")
        self.assertIsNotNone(oom_kill)
        assert oom_kill is not None
        self.assertGreaterEqual(oom_kill, 1)
        peak = parse_int(result.stderr, "memory.peak_bytes")
        self.assertIsNotNone(peak)
        assert peak is not None
        self.assertGreaterEqual(peak, CAP_128M // 2)
        self.assertLessEqual(peak, CAP_128M)

    def test_default_cap_is_6g(self) -> None:
        self.require_cgroup()
        result = self.run_rss(
            ["--as-cap", "1G", "--", sys.executable, "-c", "print('ok')"]
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("rss_cap_bytes=6442450944", result.stderr)
        self.assertIn("rss_cap=6G", result.stderr)
        self.assertIn(f"memory.max={CAP_6G}", result.stderr)
        self.assertIn("memory.swap.max=0", result.stderr)

    def test_arguments_and_exit_status_passthrough(self) -> None:
        self.require_cgroup()
        ok = self.run_rss(
            [
                "128M",
                "--",
                sys.executable,
                "-c",
                "import sys; print(repr(sys.argv[1:]))",
                "--flag",
                "a b",
            ]
        )
        self.assertEqual(ok.returncode, 0, ok.stderr)
        self.assertIn("['--flag', 'a b']", ok.stdout)

        exit42 = self.run_rss(
            ["128M", "--", sys.executable, "-c", "raise SystemExit(42)"]
        )
        self.assertEqual(exit42.returncode, 42, exit42.stderr)
        self.assertEqual(parse_int(exit42.stderr, "rc"), 42)

    def test_unavailable_enforcement_refuses_without_running(self) -> None:
        marker = self.tmpdir / "unavailable-ran"
        result = self.run_rss(
            ["--as-cap", "1G", "128M", "--", "touch", str(marker)],
            env_extra={"CAP_RSS_SYSTEMD_RUN": "/bin/false"},
        )
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertIn("REFUSE", result.stderr)
        self.assertFalse(marker.exists(), "command ran without cgroup enforcement")

    def test_nested_cap_sh_under_cap_rss_has_no_rlimit_as(self) -> None:
        self.require_cgroup()
        base = resource.getrlimit(resource.RLIMIT_AS)
        code = "import resource; print(resource.getrlimit(resource.RLIMIT_AS))"
        result = self.run_rss(
            [
                "128M",
                "--",
                str(CAP),
                "64M",
                "--",
                sys.executable,
                "-c",
                code,
            ]
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), str(base))
        self.assertIn("cap.sh: cgroup-only mode: RLIMIT_AS is NOT applied", result.stderr)
        self.assertIn("rlimit_as=disabled", result.stderr)
        self.assertIn(f"memory.max={CAP_128M}", result.stderr)
        self.assertIn("memory.swap.max=0", result.stderr)

        expected_ulimit = "unlimited" if base[0] == resource.RLIM_INFINITY else str(base[0] // 1024)
        ulimit = self.run_rss(
            ["128M", "--", str(CAP), "64M", "--", "bash", "-c", "ulimit -v"]
        )
        self.assertEqual(ulimit.returncode, 0, ulimit.stderr)
        self.assertEqual(ulimit.stdout.strip(), expected_ulimit)

    def test_legacy_as_cap_is_not_applied_as_rlimit_as(self) -> None:
        self.require_cgroup()
        base = resource.getrlimit(resource.RLIMIT_AS)
        code = "import resource; print(resource.getrlimit(resource.RLIMIT_AS))"
        result = self.run_rss(
            ["--as-cap", "64M", "128M", "--", sys.executable, "-c", code]
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), str(base))
        self.assertIn("rlimit_as=", result.stderr)
        self.assertNotIn(f"({64 * 1024 * 1024},", result.stdout)

    def test_nested_cap_sh_under_cap_rss_still_enforces_cgroup_oom(self) -> None:
        self.require_cgroup()
        code = (
            "b = bytearray(300 * 1024 * 1024); "
            "print('should-not-print', len(b))"
        )
        result = self.run_rss(
            [
                "--timeout",
                "60",
                "128M",
                "--",
                str(CAP),
                "64M",
                "--",
                sys.executable,
                "-c",
                code,
            ],
            timeout=90,
        )
        # If RLIMIT_AS 64M had been applied, Python would raise MemoryError
        # (rc=1) instead of being OOM-killed by the 128M cgroup (rc=137/-9).
        self.assertIn(result.returncode, (137, -9), result.stderr)
        self.assertNotIn("should-not-print", result.stdout)
        self.assertIn("rlimit_as=disabled", result.stderr)
        oom_kill = parse_int(result.stderr, "memory.events.oom_kill")
        self.assertIsNotNone(oom_kill)
        assert oom_kill is not None
        self.assertGreaterEqual(oom_kill, 1)

    def test_normal_cap_sh_still_applies_rlimit_as(self) -> None:
        env = {
            k: v for k, v in self.env.items() if not k.startswith("TEKMERION_CAP_CGROUP_")
        }
        code = "import resource; print(resource.getrlimit(resource.RLIMIT_AS))"
        result = subprocess.run(
            [str(CAP), "256M", "--", sys.executable, "-c", code],
            cwd=ROOT,
            env=env,
            text=True,
            capture_output=True,
            timeout=60,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        limit = 256 * 1024 * 1024
        self.assertEqual(result.stdout.strip(), str((limit, limit)))
        self.assertNotIn("rlimit_as=disabled", result.stderr)
        self.assertNotIn("cgroup-only mode", result.stderr)
        self.assertIn("cap.sh: group=", result.stderr)

    def test_normal_cap_sh_ignores_invalid_inherited_contract(self) -> None:
        env = {
            k: v for k, v in self.env.items() if not k.startswith("TEKMERION_CAP_CGROUP_")
        }
        env.update(
            {
                "TEKMERION_CAP_CGROUP_ONLY": "1",
                "TEKMERION_CAP_CGROUP_REPO": "/nonexistent/repo",
                "TEKMERION_CAP_CGROUP_OWNER_PID": str(os.getpid()),
            }
        )
        code = "import resource; print(resource.getrlimit(resource.RLIMIT_AS))"
        result = subprocess.run(
            [str(CAP), "256M", "--", sys.executable, "-c", code],
            cwd=ROOT,
            env=env,
            text=True,
            capture_output=True,
            timeout=60,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        limit = 256 * 1024 * 1024
        self.assertEqual(result.stdout.strip(), str((limit, limit)))
        self.assertNotIn("rlimit_as=disabled", result.stderr)

    def test_standalone_cap_rss_keeps_3x_preflight_fail_closed(self) -> None:
        marker = self.tmpdir / "preflight-refused-ran"
        if marker.exists():
            marker.unlink()
        # 16G needs 48G available under the 3x rule; 47G must refuse before run.
        result = self.run_rss(
            ["16G", "--", "touch", str(marker)],
            env_extra={"CAP_FAKE_AVAIL": "47"},
        )
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertIn("REFUSE: available=47G", result.stderr)
        self.assertIn("preflight memory", result.stderr)
        self.assertIn("verdict=refuse", result.stderr)
        self.assertFalse(marker.exists(), "command ran despite failed 3x preflight")

    def test_at_most_one_heavy_session(self) -> None:
        self.require_cgroup()
        if outer_cap_session_active():
            self.skipTest("outer cap.sh session already holds the single heavy-session lock")
        started = self.tmpdir / "first-started"
        second_marker = self.tmpdir / "second-ran"
        code = (
            "import pathlib, time; "
            f"pathlib.Path({str(started)!r}).write_text('started'); "
            "time.sleep(2)"
        )
        first = subprocess.Popen(
            [
                str(CAP_RSS),
                "--as-cap",
                "1G",
                "--timeout",
                "20",
                "128M",
                "--",
                sys.executable,
                "-c",
                code,
            ],
            cwd=ROOT,
            env=self.env,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        try:
            deadline = time.time() + 15
            while not started.exists() and time.time() < deadline:
                if first.poll() is not None:
                    break
                time.sleep(0.05)
            if not started.exists():
                out, err = first.communicate(timeout=5)
                if "heavy-session lock busy" in err:
                    self.skipTest("another heavy session already holds the lock")
                self.fail(
                    f"first capped session did not start (rc={first.returncode}): "
                    f"stderr={err!r}"
                )

            second = self.run_rss(
                ["--as-cap", "1G", "128M", "--", "touch", str(second_marker)]
            )
            self.assertEqual(second.returncode, 75, second.stderr)
            self.assertIn("heavy-session lock busy", second.stderr)
            self.assertFalse(
                second_marker.exists(), "second concurrent session ran its command"
            )
            out, err = first.communicate(timeout=25)
            self.assertEqual(first.returncode, 0, err)
        finally:
            if first.poll() is None:
                first.kill()
                first.communicate(timeout=10)


if __name__ == "__main__":
    unittest.main(verbosity=2)
