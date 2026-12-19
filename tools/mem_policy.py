#!/usr/bin/env python3
"""mem_policy.py -- evidence-based host memory policy for Tekmerion (T11.122.1).

This helper evaluates the opt-in validated reserve policy and the stricter
exclusive-host mode described in research/decisions/0027-memory-accounting-model-and-exclusive-host-mode.md.

The legacy 3x rule in tools/cap.sh / tools/mem_guard.sh is unchanged unless a
caller explicitly opts in with `--policy reserve` or `--exclusive-host`.

Model:
  effective_margin = margin (exclusive-host) or reserve (reserve policy)
  required         = cap + effective_margin
  max_safe_cap     = max(0, MemAvailable - effective_margin)
  allow            <=> MemAvailable >= required AND all containment/pressure gates pass

It does not claim that a cgroup caps system-wide memory.  cgroup v2
`memory.max` is the aggregate limit for the cgroup (and descendants) that will
be enforced by tools/cap_rss.sh; host safety is provided by the explicit
reserve/margin, the host MemAvailable preflight, PSI, and fail-closed checks.

Exit codes for `check`: 0 allow, 3 refuse, 2 usage/config error.
`audit` prints the same line and exits 0 (read-only host audit).

Test seams (environment variables):
  MEM_POLICY_MEMINFO       path to meminfo (default /proc/meminfo)
  MEM_POLICY_PRESSURE      path to memory PSI file (default /proc/pressure/memory)
  MEM_POLICY_SWAPS         path to swaps file (default /proc/swaps)
  MEM_POLICY_SELF_CGROUP   path to self cgroup file (default /proc/self/cgroup)
  MEM_POLICY_MOUNTS        path to mounts file (default /proc/mounts)
  MEM_POLICY_CGROUP_ROOT   cgroup v2 mount root (default /sys/fs/cgroup)
  MEM_POLICY_PROC          proc directory for process scan (default /proc)
  MEM_POLICY_LOCK_FILE     flock heavy-session lock file
  MEM_POLICY_LOCK_DIR      mkdir heavy-session lock directory
  MEM_POLICY_BASELINE_PIDS comma-separated baseline PIDs for exclusive mode
"""

from __future__ import annotations

import argparse
import fcntl
import os
import sys
from pathlib import Path

GIB = 1024 * 1024 * 1024
KIB = 1024
DEFAULT_RESERVE_KB = 8 * 1024 * 1024  # 8 GiB
DEFAULT_HEAVY_BYTES = GIB  # 1 GiB PSS (RSS fallback)
DEFAULT_PSI_FULL_MAX = 10.0
DEFAULT_PSI_SOME_MAX = 50.0


def env_path(name: str, default: str) -> str:
    value = os.environ.get(name)
    return value if value else default


def read_text(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def parse_meminfo(path: Path) -> tuple[dict[str, int], str | None]:
    try:
        text = read_text(path)
    except OSError as exc:
        return {}, f"meminfo_unreadable:{exc}"
    values: dict[str, int] = {}
    for line in text.splitlines():
        if ":" not in line:
            continue
        key, rest = line.split(":", 1)
        parts = rest.split()
        if not parts:
            continue
        try:
            values[key.strip()] = int(parts[0])
        except ValueError:
            continue
    return values, None


def parse_pressure(path: Path) -> tuple[dict[str, float], str | None]:
    try:
        text = read_text(path)
    except OSError:
        return {}, "psi_unavailable"
    result: dict[str, float] = {}
    for line in text.splitlines():
        parts = line.split()
        if not parts or parts[0] not in ("some", "full"):
            continue
        for part in parts[1:]:
            if part.startswith("avg10="):
                try:
                    result[parts[0]] = float(part.split("=", 1)[1])
                except ValueError:
                    return {}, "psi_unavailable"
                break
    if "some" not in result or "full" not in result:
        return {}, "psi_unavailable"
    return result, None


def cgroup_v2_checks(
    mounts_path: Path,
    root: Path,
    self_cgroup_path: Path,
    cap_bytes: int,
) -> tuple[dict[str, object], list[str]]:
    info: dict[str, object] = {
        "mount": "unknown",
        "controller": "unknown",
        "path": "unknown",
        "current_bytes": "unknown",
        "effective_max": "unknown",
    }
    blockers: list[str] = []

    try:
        mounts = read_text(mounts_path)
        v2_mounted = False
        for line in mounts.splitlines():
            fields = line.split()
            if len(fields) >= 3 and fields[2] == "cgroup2":
                v2_mounted = True
                break
        if v2_mounted:
            info["mount"] = "yes"
        else:
            info["mount"] = "no"
            blockers.append("cgroup_v2_mount_missing")
    except OSError:
        info["mount"] = "unknown"
        blockers.append("cgroup_v2_mount_missing")

    try:
        controllers = read_text(root / "cgroup.controllers").split()
        if "memory" in controllers:
            info["controller"] = "yes"
        else:
            info["controller"] = "no"
            blockers.append("cgroup_memory_controller_unavailable")
    except OSError:
        info["controller"] = "unknown"
        blockers.append("cgroup_memory_controller_unavailable")

    cg_path = ""
    try:
        for line in read_text(self_cgroup_path).splitlines():
            if line.startswith("0::"):
                cg_path = line.split("::", 1)[1]
                break
    except OSError:
        cg_path = ""
    if not cg_path.startswith("/"):
        info["path"] = "unknown"
        blockers.append("cgroup_v2_not_found")
        return info, blockers
    info["path"] = cg_path

    cgdir = root / cg_path.lstrip("/")
    try:
        current = read_text(cgdir / "memory.current").strip()
        current_bytes = int(current)
        info["current_bytes"] = current_bytes
    except (OSError, ValueError):
        info["current_bytes"] = "unknown"
        blockers.append("cgroup_current_unreadable")
        return info, blockers

    # Effective finite maximum along this cgroup and its ancestors (root cgroup
    # may omit memory.max on some kernels; missing files at a prefix are not a
    # reason to invent a limit, but the process's own cgroup memory.current must
    # have been readable above).
    finite: list[int] = []
    parts = [p for p in cg_path.split("/") if p]
    prefixes = [root / "/".join(parts[:i]) for i in range(len(parts), 0, -1)]
    prefixes.append(root)
    for prefix in prefixes:
        max_path = prefix / "memory.max"
        if not max_path.exists():
            continue
        try:
            value = read_text(max_path).strip()
        except OSError:
            continue
        if value == "max":
            continue
        try:
            finite.append(int(value))
        except ValueError:
            continue
    if finite:
        effective = min(finite)
        info["effective_max"] = effective
        if effective < cap_bytes:
            blockers.append("ancestor_cgroup_max_lt_cap")
    else:
        info["effective_max"] = "max"

    return info, blockers


def parse_swaps(path: Path, swap_total_kb: int | None) -> tuple[bool | None, list[str], str | None]:
    try:
        text = read_text(path)
    except OSError:
        return None, [], "swap_state_unknown"
    devices: list[str] = []
    for line in text.splitlines():
        stripped = line.strip()
        if not stripped:
            continue
        if stripped.lower().startswith("filename"):
            continue
        fields = stripped.split()
        if fields:
            devices.append(fields[0])
    if swap_total_kb is None:
        return None, devices, "swap_state_unknown"
    if devices or swap_total_kb > 0:
        return True, devices, None
    return False, [], None


def pid_alive(pid: int) -> bool:
    try:
        os.kill(pid, 0)
        return True
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    except OSError:
        return False


def lock_state(lock_file: Path, lock_dir: Path) -> tuple[str, str]:
    """Return (state, detail) with state in held/free/unknown."""
    if lock_dir.exists():
        try:
            raw = read_text(lock_dir / "pid").strip()
        except OSError:
            return "unknown", "lock_dir_pid_unreadable"
        if not raw.isdigit() or int(raw) <= 0:
            return "unknown", "lock_dir_pid_invalid"
        pid = int(raw)
        if pid_alive(pid):
            return "held", f"dir_pid={pid}"
        return "free", f"dir_stale_pid={pid}"
    if not lock_file.exists():
        return "unknown", "lock_file_missing"
    try:
        fd = os.open(str(lock_file), os.O_RDWR)
    except OSError:
        try:
            fd = os.open(str(lock_file), os.O_RDONLY)
        except OSError:
            return "unknown", "lock_file_unreadable"
    try:
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return "held", "flock_busy"
        except OSError:
            return "unknown", "flock_error"
        else:
            try:
                fcntl.flock(fd, fcntl.LOCK_UN)
            except OSError:
                pass
            return "free", "flock_free"
    finally:
        os.close(fd)


def sanitize(text: str) -> str:
    cleaned = "".join(ch if ch.isalnum() or ch in "._:-" else "_" for ch in text.strip())
    return cleaned[:80] if cleaned else "none"


def scan_competitors(
    proc_dir: Path,
    threshold_bytes: int,
    exclude_pids: set[int],
    baseline_pids: list[int],
) -> tuple[list[tuple[int, str, int, int]], list[tuple[int, str, int, int]], str | None]:
    """Return (competitors, baselines, error).

    Each tuple is (pid, comm, metric_kb, rss_kb). The metric is PSS when
    smaps_rollup is readable, otherwise RSS.
    """
    if not proc_dir.is_dir():
        return [], [], "proc_unreadable"
    seen_baseline: set[int] = set()
    competitors: list[tuple[int, str, int, int]] = []
    baseline_info: list[tuple[int, str, int, int]] = []
    try:
        entries = list(proc_dir.iterdir())
    except OSError:
        return [], [], "proc_unreadable"
    for entry in entries:
        if not entry.name.isdigit():
            continue
        pid = int(entry.name)
        if pid in exclude_pids:
            continue
        try:
            status_text = read_text(entry / "status")
        except FileNotFoundError:
            continue
        except OSError:
            continue
        comm = "unknown"
        rss_kb = 0
        for line in status_text.splitlines():
            if line.startswith("Name:"):
                comm = line.split(":", 1)[1].strip() or "unknown"
            elif line.startswith("VmRSS:"):
                try:
                    rss_kb = int(line.split()[1])
                except (ValueError, IndexError):
                    rss_kb = 0
        metric_kb = rss_kb
        try:
            for line in read_text(entry / "smaps_rollup").splitlines():
                if line.startswith("Pss:"):
                    metric_kb = int(line.split()[1])
                    break
        except (OSError, ValueError, IndexError):
            pass
        metric_bytes = metric_kb * KIB
        if pid in baseline_pids:
            seen_baseline.add(pid)
            baseline_info.append((pid, comm, metric_kb, rss_kb))
            continue
        if metric_bytes >= threshold_bytes:
            competitors.append((pid, comm, metric_kb, rss_kb))
    missing = [p for p in baseline_pids if p not in seen_baseline]
    if missing:
        return competitors, baseline_info, f"baseline_pid_missing:{','.join(map(str, missing))}"
    competitors.sort(key=lambda item: item[2], reverse=True)
    return competitors, baseline_info, None


def fmt_bytes(value: int) -> int:
    return max(0, int(value))


def evaluate(args: argparse.Namespace) -> tuple[dict[str, object], list[str]]:
    policy = args.policy
    exclusive = bool(args.exclusive_host)
    if exclusive and policy != "reserve":
        raise ValueError("--exclusive-host requires policy=reserve")
    if args.reserve_kb is None:
        reserve_kb = DEFAULT_RESERVE_KB
    else:
        reserve_kb = args.reserve_kb
    if reserve_kb <= 0:
        raise ValueError("--reserve-kb must be positive")
    if exclusive:
        margin_kb = reserve_kb if args.margin_kb is None else args.margin_kb
    else:
        if args.margin_kb is not None:
            raise ValueError("--margin-kb requires --exclusive-host")
        margin_kb = reserve_kb
    if margin_kb <= 0:
        raise ValueError("margin must be positive")
    if args.cap_kb <= 0:
        raise ValueError("--cap-kb must be positive")
    if args.psi_full_max < 0 or args.psi_some_max < 0:
        raise ValueError("PSI thresholds must be non-negative")
    if args.heavy_threshold_bytes <= 0:
        raise ValueError("--heavy-threshold-bytes must be positive")

    meminfo_path = Path(args.meminfo or env_path("MEM_POLICY_MEMINFO", "/proc/meminfo"))
    pressure_path = Path(args.pressure or env_path("MEM_POLICY_PRESSURE", "/proc/pressure/memory"))
    swaps_path = Path(args.swaps or env_path("MEM_POLICY_SWAPS", "/proc/swaps"))
    self_cgroup_path = Path(
        args.self_cgroup or env_path("MEM_POLICY_SELF_CGROUP", "/proc/self/cgroup")
    )
    mounts_path = Path(args.mounts or env_path("MEM_POLICY_MOUNTS", "/proc/mounts"))
    cgroup_root = Path(args.cgroup_root or env_path("MEM_POLICY_CGROUP_ROOT", "/sys/fs/cgroup"))
    proc_dir = Path(args.proc or env_path("MEM_POLICY_PROC", "/proc"))
    lock_file = Path(
        args.lock_file
        or env_path(
            "MEM_POLICY_LOCK_FILE",
            str(Path(__file__).resolve().parent.parent / ".bench" / ".heavy.lock"),
        )
    )
    lock_dir = Path(
        args.lock_dir
        or env_path(
            "MEM_POLICY_LOCK_DIR",
            str(Path(__file__).resolve().parent.parent / ".bench" / ".heavy.lock.d"),
        )
    )

    cap_bytes = args.cap_kb * KIB
    reserve_bytes = reserve_kb * KIB
    margin_bytes = margin_kb * KIB
    required_bytes = cap_bytes + margin_bytes
    blockers: list[str] = []
    meminfo, meminfo_err = parse_meminfo(meminfo_path)
    available_kb = meminfo.get("MemAvailable")
    swap_total_kb = meminfo.get("SwapTotal")
    if meminfo_err or available_kb is None or available_kb < 0:
        blockers.append("meminfo_unavailable")
        available_bytes = 0
    else:
        available_bytes = available_kb * KIB
    max_safe_bytes = max(0, available_bytes - margin_bytes)
    max_safe_cap_gb = max_safe_bytes // GIB

    psi, psi_err = parse_pressure(pressure_path)
    psi_state = "ok"
    if psi_err:
        psi_state = "unavailable"
        blockers.append(psi_err)
    else:
        if psi.get("full", 0.0) > args.psi_full_max:
            psi_state = "high_full"
            blockers.append("psi_full_high")
        if psi.get("some", 0.0) > args.psi_some_max:
            psi_state = "high_some"
            blockers.append("psi_some_high")

    cg_info, cg_blockers = cgroup_v2_checks(
        mounts_path, cgroup_root, self_cgroup_path, cap_bytes
    )
    blockers.extend(cg_blockers)
    containment = "cgroup_only" if args.cgroup_only else "unverified"
    if not args.cgroup_only:
        blockers.append("containment_unverified")

    if available_bytes >= required_bytes:
        pass
    else:
        blockers.append(
            "available_lt_cap_plus_margin" if exclusive else "available_lt_cap_plus_reserve"
        )

    # Swap state is reported in both modes; it is a hard gate only in exclusive mode.
    swap_active, swap_devices, swap_err = parse_swaps(swaps_path, swap_total_kb)
    if exclusive:
        if swap_err:
            blockers.append(swap_err)
        elif swap_active:
            blockers.append("swap_on")

    lock_val = "not_checked"
    lock_detail = "none"
    heavy_competitors: list[tuple[int, str, int, int]] = []
    baseline_info: list[tuple[int, str, int, int]] = []
    heavy_pids_text = "none"
    baseline_pids_text = "none"
    intent_text = "none"

    if exclusive:
        intent_raw = (args.exclusive_intent or "").strip()
        if not intent_raw:
            blockers.append("exclusive_intent_missing")
        intent_text = sanitize(intent_raw) if intent_raw else "none"

        lock_val, lock_detail = lock_state(lock_file, lock_dir)
        if lock_val == "free":
            blockers.append("lock_not_held")
        elif lock_val == "unknown":
            blockers.append("lock_state_unknown")

        baseline_pids = list(args.baseline_pid or [])
        env_baseline = os.environ.get("MEM_POLICY_BASELINE_PIDS", "")
        if env_baseline:
            for token in env_baseline.split(","):
                token = token.strip()
                if token.isdigit():
                    baseline_pids.append(int(token))
        exclude = {os.getpid()}
        for pid in args.exclude_pid or []:
            exclude.add(pid)
        competitors, b_info, scan_err = scan_competitors(
            proc_dir, args.heavy_threshold_bytes, exclude, baseline_pids
        )
        heavy_competitors = competitors
        baseline_info = b_info
        if scan_err:
            if scan_err.startswith("baseline_pid_missing:"):
                blockers.append("baseline_pid_missing")
            else:
                blockers.append(scan_err)
        if competitors:
            blockers.append("heavy_competitors")
            heavy_pids_text = ",".join(
                f"{pid}:{sanitize(comm)}:{metric_kb}"
                for pid, comm, metric_kb, _ in competitors[:12]
            )
            if len(competitors) > 12:
                heavy_pids_text += f",+{len(competitors) - 12}_more"
        if baseline_info:
            baseline_pids_text = ",".join(
                f"{pid}:{sanitize(comm)}:{metric_kb}"
                for pid, comm, metric_kb, _ in baseline_info
            )

    swap_state_text = "unknown"
    if swap_err is None:
        swap_state_text = "yes" if swap_active else "no"
    swap_devices_text = ",".join(swap_devices) if swap_devices else "none"

    line: dict[str, object] = {
        "policy": policy,
        "exclusive_host": 1 if exclusive else 0,
        "cap_bytes": cap_bytes,
        "cap_kb": args.cap_kb,
        "available_bytes": available_bytes,
        "available_kib": available_kb if available_kb is not None else "unknown",
        "available_gib": f"{available_bytes / GIB:.3f}",
        "reserve_bytes": reserve_bytes,
        "reserve_kb": reserve_kb,
        "margin_bytes": margin_bytes,
        "margin_kb": margin_kb,
        "required_available_bytes": required_bytes,
        "required_available_kb": required_bytes // KIB,
        "max_safe_cap_bytes": max_safe_bytes,
        "max_safe_cap_gb": max_safe_cap_gb,
        "psi_some_avg10": f"{psi.get('some', 0.0):.2f}" if psi else "unavailable",
        "psi_full_avg10": f"{psi.get('full', 0.0):.2f}" if psi else "unavailable",
        "psi_full_max": f"{args.psi_full_max:.2f}",
        "psi_some_max": f"{args.psi_some_max:.2f}",
        "psi_state": psi_state,
        "cgroup_v2": cg_info["mount"],
        "cgroup_memory_controller": cg_info["controller"],
        "cgroup_path": cg_info["path"],
        "cgroup_current_bytes": cg_info["current_bytes"],
        "cgroup_effective_max": cg_info["effective_max"],
        "containment": containment,
        "swap_active": swap_state_text,
        "swap_devices": swap_devices_text,
        "lock_state": lock_val,
        "lock_detail": lock_detail,
        "heavy_threshold_bytes": args.heavy_threshold_bytes,
        "heavy_competitors": len(heavy_competitors),
        "heavy_pids": heavy_pids_text,
        "baseline_pids": baseline_pids_text,
        "exclusive_intent": intent_text,
    }
    return line, blockers


def format_line(fields: dict[str, object], blockers: list[str]) -> str:
    verdict = "allow" if not blockers else "refuse"
    reason = blockers[0] if blockers else "ok"
    values = dict(fields)
    values["verdict"] = verdict
    values["reason"] = reason
    values["blockers"] = ",".join(blockers) if blockers else "none"
    order = [
        "policy",
        "exclusive_host",
        "cap_bytes",
        "cap_kb",
        "available_bytes",
        "available_kib",
        "available_gib",
        "reserve_bytes",
        "reserve_kb",
        "margin_bytes",
        "margin_kb",
        "required_available_bytes",
        "required_available_kb",
        "max_safe_cap_bytes",
        "max_safe_cap_gb",
        "psi_some_avg10",
        "psi_full_avg10",
        "psi_full_max",
        "psi_some_max",
        "psi_state",
        "cgroup_v2",
        "cgroup_memory_controller",
        "cgroup_path",
        "cgroup_current_bytes",
        "cgroup_effective_max",
        "containment",
        "swap_active",
        "swap_devices",
        "lock_state",
        "lock_detail",
        "heavy_threshold_bytes",
        "heavy_competitors",
        "heavy_pids",
        "baseline_pids",
        "exclusive_intent",
        "verdict",
        "reason",
        "blockers",
    ]
    return "mem_policy: " + " ".join(f"{key}={values[key]}" for key in order)


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("check", "audit"))
    parser.add_argument("--policy", choices=("reserve",), default="reserve")
    parser.add_argument("--cap-kb", type=int, required=True)
    parser.add_argument("--reserve-kb", type=int, default=None)
    parser.add_argument("--margin-kb", type=int, default=None)
    parser.add_argument("--exclusive-host", action="store_true")
    parser.add_argument("--exclusive-intent", default="")
    parser.add_argument("--baseline-pid", type=int, action="append", default=[])
    parser.add_argument("--exclude-pid", type=int, action="append", default=[])
    parser.add_argument("--cgroup-only", action="store_true")
    parser.add_argument("--psi-full-max", type=float, default=DEFAULT_PSI_FULL_MAX)
    parser.add_argument("--psi-some-max", type=float, default=DEFAULT_PSI_SOME_MAX)
    parser.add_argument(
        "--heavy-threshold-bytes", type=int, default=DEFAULT_HEAVY_BYTES
    )
    parser.add_argument("--meminfo", default=None)
    parser.add_argument("--pressure", default=None)
    parser.add_argument("--swaps", default=None)
    parser.add_argument("--self-cgroup", default=None)
    parser.add_argument("--mounts", default=None)
    parser.add_argument("--cgroup-root", default=None)
    parser.add_argument("--proc", default=None)
    parser.add_argument("--lock-file", default=None)
    parser.add_argument("--lock-dir", default=None)
    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    try:
        fields, blockers = evaluate(args)
    except ValueError as exc:
        print(f"mem_policy.py: {exc}", file=sys.stderr)
        return 2
    print(format_line(fields, blockers))
    if args.command == "check":
        if blockers:
            print(
                "mem_policy: REFUSE: reason="
                + blockers[0]
                + " blockers="
                + ",".join(blockers)
                + " (see line above; refusing to launch)",
                file=sys.stderr,
            )
            return 3
        return 0
    return 0


if __name__ == "__main__":
    sys.exit(main())
