#!/usr/bin/env python3
"""Count capped harness sessions and wall time from a cap.sh ledger.

`tools/cap.sh` appends one JSONL record per invocation when the caller sets
`TEKMERION_CAP_LEDGER=<file>`:

    {"elapsed_s":1.234,"epoch_s":1765...,"group":12345,
     "max_process_vmhwm_kb":100,"rc":0,"sampled_group_peak_rss_kb":200}

This tool reads that ledger (JSONL, or TSV/key=value for callers that produce
those) and reports the deterministic summary line

    kernel_sessions=<n> elapsed_s=<sum to 3dp> max_session_s=<n> nonzero_rc=<n>

With `--receipt FILE` it writes the line into a marked block near the end of a
receipt, preserving all existing prose:

    <!-- TEKMERION_HARNESS_SESSIONS -->
    kernel_sessions=... elapsed_s=... max_session_s=... nonzero_rc=...
    <!-- END TEKMERION_HARNESS_SESSIONS -->

The update is idempotent: markers exactly once means only the content between
them is replaced; absent markers mean the block is appended at the end. A
malformed or duplicated marker is refused rather than guessed. `--check` makes
no edits and exits non-zero when the ledger cannot be parsed or the receipt
block is absent or does not match the current summary.

Scope note
----------
A ledger counts every command wrapped by `cap.sh`. That includes compile, link,
kernel run and retry invocations made by `tools/sealed_capture.sh`, so
`kernel_sessions` is capped harness sessions, not a separate count of kernel
verdict attempts. `sealed_capture.sh` continues to report its own
`===EXEC CTOR=== ctor=... retried=...` line (and the `sealed:` verdict line)
as the kernel-attempt source; `retried=1` means one extra kernel attempt, and
each attempt is also a capped session in the ledger when the environment
variable is exported to the capture.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import tempfile
from decimal import Decimal, InvalidOperation, ROUND_HALF_UP

START_MARKER = "<!-- TEKMERION_HARNESS_SESSIONS -->"
END_MARKER = "<!-- END TEKMERION_HARNESS_SESSIONS -->"
QUANTUM = Decimal("0.001")
DEFAULT_TSV_COLUMNS = [
    "elapsed_s",
    "rc",
    "group",
    "sampled_group_peak_rss_kb",
    "max_process_vmhwm_kb",
    "epoch_s",
]


class LedgerError(Exception):
    """The ledger cannot be parsed unambiguously."""


class ReceiptError(Exception):
    """The receipt's marker block is missing, duplicated or malformed."""


def _decimal(value: object, label: str, lineno: int | None = None) -> Decimal:
    try:
        number = Decimal(str(value))
    except (InvalidOperation, ValueError):
        raise LedgerError(f"line {lineno}: {label} is not a decimal: {value!r}")
    if not number.is_finite():
        raise LedgerError(f"line {lineno}: {label} is not finite: {value!r}")
    return number


def _integer(value: object, label: str, lineno: int | None = None) -> int:
    if isinstance(value, bool):
        raise LedgerError(f"line {lineno}: {label} is not an integer: {value!r}")
    try:
        return int(str(value).strip())
    except (TypeError, ValueError):
        raise LedgerError(f"line {lineno}: {label} is not an integer: {value!r}")


def _normalize(record: dict, lineno: int) -> dict:
    if "elapsed_s" not in record:
        raise LedgerError(f"line {lineno}: missing elapsed_s")
    elapsed = _decimal(record["elapsed_s"], "elapsed_s", lineno)
    if elapsed < 0:
        raise LedgerError(f"line {lineno}: elapsed_s is negative: {elapsed}")
    rc = _integer(record.get("rc", 0), "rc", lineno)
    return {"elapsed_s": elapsed, "rc": rc}


def _parse_kv(line: str, lineno: int) -> dict | None:
    tokens = line.split()
    if not tokens or not all("=" in token for token in tokens):
        return None
    record: dict = {}
    for token in tokens:
        key, value = token.split("=", 1)
        record[key] = value
    return _normalize(record, lineno)


def parse_ledger_text(text: str) -> list[dict]:
    records: list[dict] = []
    header: list[str] | None = None
    for lineno, raw in enumerate(text.splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("{"):
            try:
                obj = json.loads(line)
            except json.JSONDecodeError as error:
                raise LedgerError(f"line {lineno}: invalid JSON: {error}")
            if not isinstance(obj, dict):
                raise LedgerError(f"line {lineno}: JSON record is not an object")
            records.append(_normalize(obj, lineno))
            header = None
            continue

        kv = _parse_kv(line, lineno)
        if kv is not None:
            records.append(kv)
            header = None
            continue

        fields = line.split("\t") if "\t" in line else line.split()
        if header is None and "elapsed_s" in fields:
            header = fields
            continue
        columns = header if header is not None else DEFAULT_TSV_COLUMNS
        if len(fields) < len(columns):
            raise LedgerError(
                f"line {lineno}: expected {len(columns)} columns, got {len(fields)}"
            )
        obj = dict(zip(columns, fields))
        records.append(_normalize(obj, lineno))
    return records


def read_ledger(path: str) -> list[dict]:
    try:
        with open(path, "r", encoding="utf-8") as handle:
            text = handle.read()
    except OSError as error:
        raise LedgerError(f"cannot read ledger {path}: {error}")
    return parse_ledger_text(text)


def _format_seconds(value: Decimal) -> str:
    rounded = value.quantize(QUANTUM, rounding=ROUND_HALF_UP)
    return f"{rounded:.3f}"


def summarize(records: list[dict]) -> str:
    total = sum((record["elapsed_s"] for record in records), Decimal(0))
    longest = max((record["elapsed_s"] for record in records), default=Decimal(0))
    nonzero = sum(1 for record in records if record["rc"] != 0)
    return (
        f"kernel_sessions={len(records)} "
        f"elapsed_s={_format_seconds(total)} "
        f"max_session_s={_format_seconds(longest)} "
        f"nonzero_rc={nonzero}"
    )


def _block(summary_line: str) -> str:
    return f"{START_MARKER}\n{summary_line}\n{END_MARKER}"


def _marker_span(text: str) -> tuple[int, int] | None:
    starts = text.count(START_MARKER)
    ends = text.count(END_MARKER)
    if starts == 0 and ends == 0:
        return None
    if starts != 1 or ends != 1:
        raise ReceiptError(
            f"expected one start and one end marker, found start={starts} end={ends}"
        )
    start = text.index(START_MARKER)
    end = text.index(END_MARKER)
    if end < start:
        raise ReceiptError("end marker appears before start marker")
    return start, end + len(END_MARKER)


def updated_receipt_text(existing: str, summary_line: str) -> str:
    block = _block(summary_line)
    span = _marker_span(existing)
    if span is not None:
        start, end = span
        return existing[:start] + block + existing[end:]
    if not existing:
        return block + "\n"
    prefix = existing
    if not prefix.endswith("\n"):
        prefix += "\n"
    if not prefix.endswith("\n\n"):
        prefix += "\n"
    return prefix + block + "\n"


def update_receipt(path: str, summary_line: str) -> None:
    try:
        with open(path, "r", encoding="utf-8") as handle:
            existing = handle.read()
    except FileNotFoundError:
        existing = ""
    except OSError as error:
        raise ReceiptError(f"cannot read receipt {path}: {error}")
    new_text = updated_receipt_text(existing, summary_line)
    directory = os.path.dirname(os.path.abspath(path))
    os.makedirs(directory, exist_ok=True)
    handle, temporary = tempfile.mkstemp(
        dir=directory, prefix=".session-budget-", suffix=".tmp"
    )
    try:
        with os.fdopen(handle, "w", encoding="utf-8", newline="") as out:
            out.write(new_text)
        os.replace(temporary, path)
    except BaseException:
        if os.path.exists(temporary):
            os.unlink(temporary)
        raise


def check_receipt(path: str, summary_line: str) -> tuple[bool, str]:
    try:
        with open(path, "r", encoding="utf-8") as handle:
            existing = handle.read()
    except OSError as error:
        return False, f"cannot read receipt {path}: {error}"
    try:
        span = _marker_span(existing)
    except ReceiptError as error:
        return False, str(error)
    if span is None:
        return False, "session markers are absent"
    start, end = span
    expected = _block(summary_line)
    actual = existing[start:end]
    if actual != expected:
        return False, "receipt block does not match the current ledger summary"
    return True, "ok"


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument(
        "--ledger",
        required=True,
        help="cap.sh ledger file (JSONL, TSV or key=value records)",
    )
    parser.add_argument(
        "--receipt",
        default=None,
        help="receipt markdown file to update or check",
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="do not edit; require the receipt block to match the ledger summary",
    )
    args = parser.parse_args(argv)

    try:
        records = read_ledger(args.ledger)
    except LedgerError as error:
        print(f"session_budget: {error}", file=sys.stderr)
        return 2

    summary_line = summarize(records)
    print(summary_line)

    if args.receipt is not None:
        if args.check:
            ok, message = check_receipt(args.receipt, summary_line)
            if not ok:
                print(f"session_budget: check=FAIL {message}", file=sys.stderr)
                return 1
            print(f"session_budget: check=ok path={args.receipt}", file=sys.stderr)
        else:
            try:
                update_receipt(args.receipt, summary_line)
            except ReceiptError as error:
                print(f"session_budget: {error}", file=sys.stderr)
                return 1
            print(f"session_budget: receipt=updated path={args.receipt}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
