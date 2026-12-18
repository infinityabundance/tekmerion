#!/usr/bin/env python3
"""Fixture-only tests for the T11.113.1 cargo guard.

Covers:
* tools/cap_cargo_direct.sh argument translation to cap_cargo.sh;
* TEKMERION_CARGO_TIMEOUT / TEKMERION_CARGO_CAP overrides;
* rejection of invalid timeout/cap and a missing helper, without launching;
* no recursion through an exported shell function named cargo;
* tools/cargo_guard.sh defines a `cargo` function that calls the direct wrapper.

No real cargo invocation is made: TEKMERION_CAP_CARGO_HELPER points at a fake
executable that records its argv.
"""

from __future__ import annotations

import json
import os
import stat
import subprocess
import tempfile
import textwrap
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DIRECT = ROOT / "tools" / "cap_cargo_direct.sh"
GUARD = ROOT / "tools" / "cargo_guard.sh"
ZED_SETTINGS = ROOT / ".zed" / "settings.json"


def write_executable(path: Path, text: str) -> None:
    path.write_text(text, encoding="utf-8")
    path.chmod(path.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)


class CargoGuardTests(unittest.TestCase):
    def make_fake(self, tmp: Path, body: str = "") -> tuple[Path, Path]:
        record = tmp / "argv.json"
        fake = tmp / "fake_cap_cargo.sh"
        write_executable(
            fake,
            textwrap.dedent(
                f"""\
                #!/usr/bin/env bash
                set -u
                if [ "$(type -t cargo 2>/dev/null || true)" = "function" ]; then
                  echo "leaked cargo function" >&2
                  exit 99
                fi
                python3 - "$@" <<'PY'
                import json, sys
                open({str(record)!r}, "w", encoding="utf-8").write(
                    json.dumps({{"argv": sys.argv[1:]}})
                )
                PY
                """
            )
            + body,
        )
        return fake, record

    def run_direct(self, env_extra: dict[str, str], *args: str) -> subprocess.CompletedProcess:
        env = {k: v for k, v in os.environ.items() if not k.startswith("TEKMERION_CARGO_") and not k.startswith("TEKMERION_CAP_CARGO_")}
        env.update(env_extra)
        return subprocess.run(
            [str(DIRECT), *args],
            cwd=ROOT,
            env=env,
            capture_output=True,
            text=True,
            check=False,
        )

    def test_translates_plain_cargo_arguments(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            fake, record = self.make_fake(tmp_path)
            completed = self.run_direct(
                {"TEKMERION_CAP_CARGO_HELPER": str(fake)},
                "test",
                "--offline",
                "--test",
                "name with spaces",
            )
            self.assertEqual(completed.returncode, 0, completed.stderr)
            argv = json.loads(record.read_text(encoding="utf-8"))["argv"]
            self.assertEqual(
                argv,
                [
                    "--timeout",
                    "1200",
                    "16G",
                    "--",
                    "cargo",
                    "test",
                    "--offline",
                    "--test",
                    "name with spaces",
                ],
            )

    def test_env_overrides_timeout_and_cap(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            fake, record = self.make_fake(tmp_path)
            completed = self.run_direct(
                {
                    "TEKMERION_CAP_CARGO_HELPER": str(fake),
                    "TEKMERION_CARGO_TIMEOUT": "300",
                    "TEKMERION_CARGO_CAP": "12G",
                },
                "build",
                "--release",
            )
            self.assertEqual(completed.returncode, 0, completed.stderr)
            argv = json.loads(record.read_text(encoding="utf-8"))["argv"]
            self.assertEqual(
                argv,
                ["--timeout", "300", "12G", "--", "cargo", "build", "--release"],
            )

    def test_invalid_inputs_refuse_without_launch(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            fake, record = self.make_fake(tmp_path)
            cases = [
                ({"TEKMERION_CARGO_TIMEOUT": "abc"}, "integer seconds"),
                ({"TEKMERION_CARGO_TIMEOUT": "0"}, "must be positive"),
                ({"TEKMERION_CARGO_CAP": "lots"}, "bad TEKMERION_CARGO_CAP"),
                ({"TEKMERION_CAP_CARGO_HELPER": str(tmp_path / "missing")}, "missing executable"),
            ]
            for extra, needle in cases:
                env = {"TEKMERION_CAP_CARGO_HELPER": str(fake)}
                env.update(extra)
                completed = self.run_direct(env, "test")
                self.assertEqual(completed.returncode, 2, (extra, completed.stderr))
                self.assertIn(needle, completed.stderr)
                self.assertFalse(record.exists(), f"helper ran for {extra}")

    def test_exit_status_is_propagated(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            fake, _ = self.make_fake(tmp_path, body="exit 7\n")
            completed = self.run_direct(
                {"TEKMERION_CAP_CARGO_HELPER": str(fake)}, "test"
            )
            self.assertEqual(completed.returncode, 7)

    def test_no_recursion_with_exported_cargo_function(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            fake, record = self.make_fake(tmp_path)
            marker = tmp_path / "recursive_cargo_called"
            script = (
                "cargo() { touch " + str(marker) + "; }\n"
                "export -f cargo\n"
                "exec " + str(DIRECT) + " test --offline\n"
            )
            env = {
                k: v
                for k, v in os.environ.items()
                if not k.startswith("TEKMERION_CARGO_")
                and not k.startswith("TEKMERION_CAP_CARGO_")
            }
            env["TEKMERION_CAP_CARGO_HELPER"] = str(fake)
            completed = subprocess.run(
                ["bash", "-c", script],
                cwd=ROOT,
                env=env,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(completed.returncode, 0, completed.stderr)
            self.assertFalse(marker.exists(), "exported cargo function was invoked")
            argv = json.loads(record.read_text(encoding="utf-8"))["argv"]
            self.assertEqual(
                argv, ["--timeout", "1200", "16G", "--", "cargo", "test", "--offline"]
            )

    def test_guard_defines_cargo_function_delegating_to_direct_wrapper(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            fake, record = self.make_fake(tmp_path)
            script = (
                f'. "{GUARD}"\n'
                "type -t cargo\n"
                'cargo test --offline\n'
            )
            env = {
                k: v
                for k, v in os.environ.items()
                if not k.startswith("TEKMERION_CARGO_")
                and not k.startswith("TEKMERION_CAP_CARGO_")
            }
            env["TEKMERION_CAP_CARGO_HELPER"] = str(fake)
            completed = subprocess.run(
                ["bash", "-c", script],
                cwd=ROOT,
                env=env,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(completed.returncode, 0, completed.stderr)
            self.assertEqual(completed.stdout.splitlines()[0], "function")
            argv = json.loads(record.read_text(encoding="utf-8"))["argv"]
            self.assertEqual(
                argv, ["--timeout", "1200", "16G", "--", "cargo", "test", "--offline"]
            )

    def test_project_zed_settings_exclude_large_trees_and_rust_analyzer_dirs(self) -> None:
        data = json.loads(ZED_SETTINGS.read_text(encoding="utf-8"))
        exclusions = data["file_scan_exclusions"]
        for needle in (
            "**/.bench",
            "**/target",
            "**/.git",
            "**/research/sealed/artifacts",
            "**/research/evidence",
            "**/research/axis-a/observations",
            "**/__pycache__",
            "**/.pytest_cache",
        ):
            self.assertIn(needle, exclusions)
        self.assertIn("...", exclusions)
        ra = data["lsp"]["rust-analyzer"]["initialization_options"]["files"]["exclude"]
        for needle in (
            ".bench",
            "target",
            "research/sealed/artifacts",
            "research/evidence",
            "research/axis-a/observations",
        ):
            self.assertIn(needle, ra)


if __name__ == "__main__":
    unittest.main()
