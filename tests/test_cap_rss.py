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

import os
import re
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CAP_RSS = ROOT / "tools" / "cap_rss.sh"
CAP = ROOT / "tools" / "cap.sh"

CAP_128M = 128 * 1024 * 1024
CAP_6G = 6 * 1024 * 1024 * 1024


def write_fake_free(directory: Path) -> Path:
    path = directory / "free"
    path.write_text(
        "#!/bin/sh\n"
        "printf '              total        used        free      shared  buff/cache   available\\n'\n"
        "printf 'Mem:             125          17          92           0          16         108\\n'\n"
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
