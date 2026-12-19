#!/usr/bin/env python3
"""rss_sampler.py -- 1-second cgroup v2 memory.current sampler and summariser.

Used by `tools/cap_rss.sh --rss-log <path>` inside the verified transient
systemd user scope.  The sampler reads the exact scope cgroup's `memory.current`
(and optional `memory.peak`) every `--interval` seconds (1.0 in the wrapper)
and appends one JSON object per sample to the JSONL output:

    {"elapsed_s": 0.0, "epoch_s": 1766..., "memory_current_bytes": 123,
     "memory_peak_bytes": 456, "sample_index": 0}

It writes an initial sample at elapsed 0, samples at elapsed
interval, 2*interval, ... while the stop file does not exist, and writes a
final sample when the stop file appears.  The sampler never writes to stdout
or touches the measured command; `cap_rss.sh` runs it in the background inside
the scope and waits for it after the command exits.

`summarize --input <jsonl>` reads such a log and prints a canonical JSON
summary (start/end/min/max, overall slope and tail slope in bytes/s).

Fail-closed: an unreadable cgroup `memory.current`, an unwritable output path,
or a malformed log exits non-zero without fabricating a sample.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import signal
import sys
import time
from pathlib import Path


def read_int(path: Path) -> int:
    text = path.read_text(encoding="utf-8").strip()
    if not text.isdigit():
        raise ValueError(f"not an unsigned integer: {text!r}")
    return int(text)


def read_cgroup(cgroup_dir: Path) -> tuple[int, int | None]:
    current = read_int(cgroup_dir / "memory.current")
    peak_path = cgroup_dir / "memory.peak"
    peak: int | None = None
    if peak_path.exists():
        try:
            peak = read_int(peak_path)
        except (OSError, ValueError):
            peak = None
    return current, peak


def write_sample(handle, index: int, start_mono: float, cgroup_dir: Path) -> None:
    now_epoch = time.time()
    elapsed = max(0.0, time.monotonic() - start_mono)
    current, peak = read_cgroup(cgroup_dir)
    record = {
        "elapsed_s": round(elapsed, 3),
        "epoch_s": round(now_epoch, 3),
        "memory_current_bytes": current,
        "memory_peak_bytes": peak,
        "sample_index": index,
    }
    handle.write(json.dumps(record, sort_keys=True) + "\n")
    handle.flush()


def cmd_sample(args: argparse.Namespace) -> int:
    cgroup_dir = Path(args.cgroup_dir)
    output = Path(args.output)
    ready_file = Path(args.ready_file)
    stop_file = Path(args.stop_file)
    done_file = Path(args.done_file) if args.done_file else None
    interval = float(args.interval)
    if not math.isfinite(interval) or interval <= 0:
        print("rss_sampler: interval must be a positive number", file=sys.stderr)
        return 2
    # Fail closed before touching output if the cgroup is unavailable.
    try:
        read_cgroup(cgroup_dir)
    except (OSError, ValueError) as exc:
        print(f"rss_sampler: REFUSE: cgroup memory.current unreadable: {exc}", file=sys.stderr)
        return 3
    try:
        handle = output.open("w", encoding="utf-8")
    except OSError as exc:
        print(f"rss_sampler: REFUSE: cannot open rss log {output}: {exc}", file=sys.stderr)
        return 3

    stopping = False

    def on_signal(signum, frame):  # noqa: ARG001
        nonlocal stopping
        stopping = True

    signal.signal(signal.SIGTERM, on_signal)
    signal.signal(signal.SIGINT, on_signal)

    start_mono = time.monotonic()
    index = 0
    rc = 0
    try:
        write_sample(handle, index, start_mono, cgroup_dir)
        index += 1
        try:
            ready_file.write_text("ready\n", encoding="utf-8")
        except OSError as exc:
            print(f"rss_sampler: REFUSE: cannot write ready file: {exc}", file=sys.stderr)
            rc = 3
            return rc
        next_sample = start_mono + interval
        while not stopping and not stop_file.exists():
            now = time.monotonic()
            if now >= next_sample:
                write_sample(handle, index, start_mono, cgroup_dir)
                index += 1
                while next_sample <= now:
                    next_sample += interval
            else:
                time.sleep(min(0.05, max(0.001, next_sample - now)))
        # Final sample at stop so the log ends at command completion.
        write_sample(handle, index, start_mono, cgroup_dir)
    except (OSError, ValueError) as exc:
        print(f"rss_sampler: ERROR: sampling failed: {exc}", file=sys.stderr)
        rc = 4
        return rc
    finally:
        try:
            handle.close()
        finally:
            if done_file is not None:
                try:
                    done_file.write_text(f"done rc={rc}\n", encoding="utf-8")
                except OSError:
                    pass
    return rc


def linear_slope(points: list[tuple[float, int]]) -> float:
    if len(points) < 2:
        return 0.0
    n = len(points)
    sum_x = sum(x for x, _ in points)
    sum_y = sum(y for _, y in points)
    sum_xx = sum(x * x for x, _ in points)
    sum_xy = sum(x * y for x, y in points)
    denom = n * sum_xx - sum_x * sum_x
    if denom == 0:
        return 0.0
    return (n * sum_xy - sum_x * sum_y) / denom


def cmd_summarize(args: argparse.Namespace) -> int:
    path = Path(args.input)
    samples: list[dict] = []
    try:
        for line in path.read_text(encoding="utf-8").splitlines():
            line = line.strip()
            if not line:
                continue
            record = json.loads(line)
            if not isinstance(record, dict):
                raise ValueError("sample is not an object")
            for key in ("elapsed_s", "epoch_s", "memory_current_bytes"):
                if key not in record:
                    raise ValueError(f"sample missing {key}")
            for key in ("elapsed_s", "epoch_s"):
                val = record[key]
                if isinstance(val, bool) or not isinstance(val, (int, float)):
                    raise ValueError(f"sample {key} is not numeric")
                if not math.isfinite(float(val)) or float(val) < 0:
                    raise ValueError(f"sample {key} is not a finite non-negative number")
            cur = record["memory_current_bytes"]
            if isinstance(cur, bool) or not isinstance(cur, int) or cur < 0:
                raise ValueError("sample memory_current_bytes is not a non-negative integer")
            peak = record.get("memory_peak_bytes")
            if peak is not None and (
                isinstance(peak, bool) or not isinstance(peak, int) or peak < 0
            ):
                raise ValueError("sample memory_peak_bytes is not a non-negative integer")
            samples.append(record)
    except (OSError, ValueError, json.JSONDecodeError) as exc:
        print(f"rss_sampler: cannot summarize {path}: {exc}", file=sys.stderr)
        return 2
    if not samples:
        print(f"rss_sampler: cannot summarize empty log {path}", file=sys.stderr)
        return 2
    ordered = sorted(samples, key=lambda r: float(r["elapsed_s"]))
    elapsed = [float(r["elapsed_s"]) for r in ordered]
    current = [int(r["memory_current_bytes"]) for r in ordered]
    peaks = [int(r["memory_peak_bytes"]) for r in ordered if r.get("memory_peak_bytes") is not None]
    points = list(zip(elapsed, current))
    span = elapsed[-1] - elapsed[0]
    overall_slope = linear_slope(points)
    tail_span = max(1.0, 0.25 * span)
    tail_points = [(x, y) for x, y in points if x >= elapsed[-1] - tail_span]
    if len(tail_points) < 2:
        tail_points = points[-2:]
    tail_slope = linear_slope(tail_points)
    summary = {
        "schema": "tekmerion.rss-sample-summary/v1",
        "input": str(path),
        "n_samples": len(ordered),
        "first_epoch_s": float(ordered[0]["epoch_s"]),
        "last_epoch_s": float(ordered[-1]["epoch_s"]),
        "first_elapsed_s": elapsed[0],
        "last_elapsed_s": elapsed[-1],
        "span_s": round(span, 3),
        "first_bytes": current[0],
        "last_bytes": current[-1],
        "delta_first_last_bytes": current[-1] - current[0],
        "min_bytes": min(current),
        "max_bytes": max(current),
        "max_peak_bytes": max(peaks) if peaks else None,
        "overall_slope_bytes_per_s": round(overall_slope, 3),
        "overall_slope_mib_per_s": round(overall_slope / (1024.0 * 1024.0), 6),
        "tail_slope_bytes_per_s": round(tail_slope, 3),
        "tail_slope_mib_per_s": round(tail_slope / (1024.0 * 1024.0), 6),
        "tail_window_s": round(tail_span, 3),
        "tail_samples": len(tail_points),
    }
    text = json.dumps(summary, indent=2, sort_keys=True) + "\n"
    if args.json_out:
        out = Path(args.json_out)
        try:
            out.write_text(text, encoding="utf-8")
        except OSError as exc:
            print(f"rss_sampler: cannot write {out}: {exc}", file=sys.stderr)
            return 2
    sys.stdout.write(text)
    return 0


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="cmd", required=True)

    sample = sub.add_parser("sample", help="sample a cgroup v2 directory to JSONL")
    sample.add_argument("--cgroup-dir", required=True)
    sample.add_argument("--output", required=True)
    sample.add_argument("--interval", default="1.0")
    sample.add_argument("--ready-file", required=True)
    sample.add_argument("--stop-file", required=True)
    sample.add_argument("--done-file", default="")
    sample.set_defaults(func=cmd_sample)

    summ = sub.add_parser("summarize", help="summarize a JSONL sample log")
    summ.add_argument("--input", required=True)
    summ.add_argument("--json-out", default="")
    summ.set_defaults(func=cmd_summarize)
    return parser


def main(argv: list[str]) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
