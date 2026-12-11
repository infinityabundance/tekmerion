#!/usr/bin/env python3
"""Tekmerion sealed-pilot refusal census (T11.89.9).

The sealed pilot (`research/axis-a/sealed-results.csv`) recorded only the
harness summary line for each refusal, so ten of the twelve refusals were
uninformative.  This tool re-runs the *frozen* dispatcher
(`tools/sealed_compiler.sh`) directly -- not `tools/sealed_bench.py` -- once
per manifest task, captures stdout + stderr + the exit code, and classifies
the **stage** at which the emitter stopped from the emitted text alone.

It writes two artefacts, both generated (never hand-edited):

  * `research/axis-a/sealed-refusals.json` -- one structured record per task;
  * `research/axis-a/sealed-refusals.md`   -- a ranked, grouped, human table.

This is a *diagnostic* census.  It makes no proof claim and no kernel verdict;
the pilot's 0/12 outcome and the coverage figure are unchanged.

Stage rule (conservative, documented)
-------------------------------------
The stage is decided from the typed text, using the first matching rule in
this fixed order (so an explicit emitter prefix always wins over a substring
heuristic):

  1. ``emit``      exit code 0 and a non-empty answer file was written.
  2. ``close``     a line begins ``REFUSED at close``.
  3. ``structure`` a line begins ``REFUSED by structure`` /
                   ``REFUSED by representation`` / ``REFUSED by branch
                   selection`` / ``REFUSED:`` (the unknown-operation
                   placeholder), or a line begins ``cannot derive`` and names
                   an object ``family`` (lifting/decoding of the object).
  4. ``parse``     a ``ROUTE_REASON`` line names ``whole-body-dialect-
                   malformed``, or a line reports a statement/form/dialect
                   parse refusal (``did not parse``, ``cannot parse``,
                   ``parse error``, ``unparseable``/``unparsable``).
  5. ``registry``  a line reports ``not a bignum ... task:`` or that an
                   operation/route is not registered (``no registered route``,
                   ``not in the registry``, ``unsupported arch``).
  6. ``unknown``   none of the above.  The task is **never** guessed: the raw
                   last emitter stderr line is retained and the stage stays
                   ``unknown``.

``cap.sh``'s own summary line (``cap.sh: group=...``) is harness noise, not
emitter output, and is excluded from every diagnostic.

Paths in the manifest are resolved relative to the manifest's own directory,
exactly as `tools/sealed_bench.py` does.  Object and statement SHA-256 digests
are re-verified before anything runs; a missing file or a digest mismatch makes
the tool refuse to write its outputs.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

PROTOCOL = "tekmerion-sealed"
CENSUS_PROTOCOL = "tekmerion-sealed-refusal-census"
CENSUS_VERSION = 1

# Fixed display/ranking order; also makes the JSON deterministic.
STAGE_ORDER = ["emit", "close", "structure", "parse", "registry", "unknown"]

# cap.sh prints this on stderr after every run.  It is not emitter output.
CAP_PREFIX = "cap.sh:"

CLOSE_RE = re.compile(r"^REFUSED at close\b")
STRUCTURE_RE = re.compile(r"^REFUSED by (?:structure|representation|branch selection)\b")
PLACEHOLDER_RE = re.compile(r"^REFUSED:")
PARSE_RE = re.compile(
    r"(?i)(?:did not parse|cannot parse|parse error|unparseable|unparsable)"
)
REGISTRY_RE = re.compile(
    r"(?i)(not a bignum .* task:|has no registered route|no registered route|"
    r"not in the registry|unsupported arch)"
)

NEXT_ACTION = {
    "registry": (
        "Capability gap: the operation is not in the emitter's registry/route "
        "table. Add the routine's operation family (or record it out of scope); "
        "the object and query are not the blocker. Diagnostics only."
    ),
    "close": (
        "The statement parsed and the loop decoded, but no structural close is "
        "registered. Implement the close named in the reason's `needs ...` "
        "clause. Diagnostics only."
    ),
    "structure": (
        "Decoding/lifting refused before the close. Reconcile the named "
        "structural mismatch (offset / idiom / phase / operand) against the "
        "object. Diagnostics only."
    ),
    "parse": (
        "The statement/form did not parse. Re-extract the query and check the "
        "statement syntax. Diagnostics only."
    ),
    "emit": (
        "A candidate was written (exit 0). Adjudicate it separately; the census "
        "makes no kernel claim."
    ),
    "unknown": (
        "No typed rule matched. Retain the raw last emitter stderr line; add a "
        "classifier rule only after inspecting it."
    ),
}


class CensusError(Exception):
    """A manifest / digest / I-O error that must stop the census."""


# ---------------------------------------------------------------------------
# Hashing and manifest loading
# ---------------------------------------------------------------------------


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def resolve(base_dir: Path, value: str) -> Path:
    path = Path(value)
    return path if path.is_absolute() else (base_dir / path)


def load_manifest(path: Path) -> dict:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError:
        raise CensusError(f"manifest not found: {path}")
    except json.JSONDecodeError as error:
        raise CensusError(f"manifest is not valid JSON: {error}")

    if data.get("protocol") != PROTOCOL:
        raise CensusError(
            f"manifest protocol is {data.get('protocol')!r}, expected {PROTOCOL!r}"
        )
    tasks = data.get("tasks")
    if not isinstance(tasks, list) or not tasks:
        raise CensusError("manifest must contain a non-empty 'tasks' list")

    seen: set[str] = set()
    for index, task in enumerate(tasks):
        where = f"tasks[{index}]"
        if not isinstance(task, dict):
            raise CensusError(f"{where} is not an object")
        for field in ("task", "arch", "object_path", "object_sha256",
                      "statement_path", "statement_sha256"):
            if not isinstance(task.get(field), str) or not task[field]:
                raise CensusError(f"{where} is missing string field {field!r}")
        if task["arch"] not in ("arm", "x86"):
            raise CensusError(f"{where} unsupported arch {task['arch']!r}")
        if task["task"] in seen:
            raise CensusError(f"duplicate task id {task['task']!r}")
        seen.add(task["task"])
    return data


def verify_inputs(tasks: list[dict], base_dir: Path) -> list[dict]:
    """Resolve and digest-check every object and statement before running."""
    verified: list[dict] = []
    errors: list[str] = []
    for task in tasks:
        record = {"task": task["task"]}
        for field, digest_field in (
            ("object_path", "object_sha256"),
            ("statement_path", "statement_sha256"),
        ):
            path = resolve(base_dir, task[field])
            if not path.is_file():
                errors.append(
                    f"missing {field} task={task['task']} path={path}"
                )
                continue
            actual = sha256_file(path)
            expected = task[digest_field].lower()
            if actual != expected:
                errors.append(
                    "digest-mismatch task={} {} expected={} actual={}".format(
                        task["task"], field, expected, actual
                    )
                )
                continue
            record[field] = path
            record[digest_field] = actual
        verified.append(record)
    if errors:
        raise CensusError("\n".join(errors))
    return verified


# ---------------------------------------------------------------------------
# Classification
# ---------------------------------------------------------------------------


def diagnostic_lines(text: str) -> list[str]:
    lines = []
    for raw in text.splitlines():
        line = raw.strip()
        if line and not line.startswith(CAP_PREFIX):
            lines.append(line)
    return lines


def first_match(items, predicate):
    for line, source in items:
        if predicate(line):
            return line, source
    return None


def classify(exit_code: int, answer: Path, stdout_text: str, stderr_text: str):
    """Return (stage, reason, diagnostic_source) from the emitted text."""
    out_lines = diagnostic_lines(stdout_text)
    err_lines = diagnostic_lines(stderr_text)
    items = [(line, "stdout") for line in out_lines]
    items += [(line, "stderr") for line in err_lines]

    # 1. A written candidate is the only success signal.
    if exit_code == 0 and answer.is_file() and answer.stat().st_size > 0:
        wrote = next((line for line in out_lines if line.startswith("wrote ")), "")
        return "emit", wrote, ("stdout" if wrote else "stderr")

    # 2-5. Fixed precedence; the first predicate that matches wins.
    rules = [
        ("close", lambda line: bool(CLOSE_RE.match(line))),
        ("structure", lambda line: bool(STRUCTURE_RE.match(line))),
        ("structure", lambda line: bool(PLACEHOLDER_RE.match(line))),
        ("structure", lambda line: line.startswith("cannot derive")
         and "family" in line),
        ("parse", lambda line: "whole-body-dialect-malformed" in line),
        ("parse", lambda line: bool(PARSE_RE.search(line))),
        ("registry", lambda line: bool(REGISTRY_RE.search(line))),
    ]
    for stage, predicate in rules:
        match = first_match(items, predicate)
        if match is not None:
            return stage, match[0], match[1]

    # 6. Never guess: keep the raw last emitter stderr line.
    reason = err_lines[-1] if err_lines else ""
    return "unknown", reason, "stderr"


def route_reasons(stdout_text: str, stderr_text: str) -> list[str]:
    lines = diagnostic_lines(stdout_text) + diagnostic_lines(stderr_text)
    return [line for line in lines if line.startswith("ROUTE_REASON")]


# ---------------------------------------------------------------------------
# Running one task
# ---------------------------------------------------------------------------


def run_task(task: dict, record: dict, repo: Path, compiler: Path,
             cap_sh: Path, cap: str, work_root: Path) -> dict:
    slug = task["task"].replace("/", "_").replace(" ", "_")
    run_dir = work_root / slug
    run_dir.mkdir(parents=True, exist_ok=True)
    answer = run_dir / "answer.txt"
    if answer.exists():
        answer.unlink()

    argv = [
        str(cap_sh), cap, "--", str(compiler),
        task["task"], task["arch"],
        str(record["object_path"]), str(record["statement_path"]),
        str(answer), str(run_dir),
    ]
    try:
        completed = subprocess.run(
            argv, cwd=str(repo),
            stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        )
        exit_code = completed.returncode
        stdout_text = completed.stdout.decode("utf-8", "replace")
        stderr_text = completed.stderr.decode("utf-8", "replace")
    except OSError as error:
        exit_code = -1
        stdout_text = ""
        stderr_text = f"census: cannot run compiler: {error}"

    stage, reason, source = classify(exit_code, answer, stdout_text, stderr_text)
    answer_bytes = answer.stat().st_size if answer.is_file() else 0
    answer_sha256 = sha256_file(answer) if answer.is_file() else ""
    return {
        "task": task["task"],
        "arch": task["arch"],
        "exit_code": exit_code,
        "stage": stage,
        "reason": reason,
        "route_reasons": route_reasons(stdout_text, stderr_text),
        "answer_bytes": answer_bytes,
        "answer_sha256": answer_sha256,
        "diagnostic_source": source,
    }


# ---------------------------------------------------------------------------
# Rendering
# ---------------------------------------------------------------------------


def normalize_reason(reason: str, task: str) -> str:
    if not reason:
        return "(no typed reason)"
    return reason.replace(task, "<task>")


def md_cell(text: str) -> str:
    return (text or "").replace("|", "\\|").replace("\n", " ").strip()


def stage_counts(results: list[dict]) -> dict[str, int]:
    counts = {stage: 0 for stage in STAGE_ORDER}
    for row in results:
        counts[row["stage"]] += 1
    return counts


def ranked_groups(results: list[dict]):
    groups: dict[tuple[str, str], list[str]] = {}
    for row in results:
        key = (row["stage"], normalize_reason(row["reason"], row["task"]))
        groups.setdefault(key, []).append(row["task"])
    return sorted(
        groups.items(),
        key=lambda item: (
            -len(item[1]),
            STAGE_ORDER.index(item[0][0]),
            item[0][1],
        ),
    )


def render_markdown(results: list[dict], manifest_label: str) -> str:
    counts = stage_counts(results)
    lines: list[str] = []
    lines.append("# Sealed pilot refusal census (T11.89.9)")
    lines.append("")
    lines.append(
        "Generated by `tools/sealed_refusal_census.py` from "
        f"`{manifest_label}`. This is a **diagnostic** census: it claims no "
        "proof and asserts no kernel verdict, and the pilot's 0/12 outcome is "
        "unchanged."
    )
    lines.append("")
    lines.append("## Stage counts")
    lines.append("")
    lines.append("| Stage | Tasks |")
    lines.append("| --- | ---: |")
    for stage in STAGE_ORDER:
        lines.append(f"| {stage} | {counts[stage]} |")
    lines.append(f"| **total** | **{len(results)}** |")
    lines.append("")
    lines.append("## Ranked groups (by tasks affected)")
    lines.append("")
    lines.append("| Rank | Stage | Tasks | Reason (task-normalised) | Next action |")
    lines.append("| ---: | --- | ---: | --- | --- |")
    for rank, ((stage, reason), tasks) in enumerate(ranked_groups(results), 1):
        lines.append(
            "| {} | {} | {} | {} | {} |".format(
                rank, stage, len(tasks), md_cell(reason),
                md_cell(NEXT_ACTION[stage]),
            )
        )
    lines.append("")
    lines.append("## Per-task records")
    lines.append("")
    lines.append(
        "| Task | Arch | Exit | Stage | Source | Answer bytes | Answer sha256 "
        "| Reason (verbatim) |"
    )
    lines.append("| --- | --- | ---: | --- | --- | ---: | --- | --- |")
    for row in results:
        lines.append(
            "| {} | {} | {} | {} | {} | {} | {} | {} |".format(
                row["task"], row["arch"], row["exit_code"], row["stage"],
                row["diagnostic_source"], row["answer_bytes"],
                row["answer_sha256"] or "-", md_cell(row["reason"]),
            )
        )
    lines.append("")
    lines.append("## Classification rule")
    lines.append("")
    lines.append(
        "The stage is the first matching rule in this fixed order: `emit` "
        "(exit 0 + non-empty answer), `close` (`REFUSED at close`), "
        "`structure` (`REFUSED by structure|representation|branch selection`, "
        "`REFUSED:` placeholder, or an object-family derivation refusal), "
        "`parse` (statement/form/dialect parse refusal), `registry` "
        "(`not a bignum ... task`, or an operation/route not registered), "
        "`unknown` (none of the above; the raw last stderr line is retained). "
        "`cap.sh` summary lines are excluded. The stage is decided from the "
        "emitted text, never from the task name."
    )
    lines.append("")
    return "\n".join(lines)


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Tekmerion sealed-pilot refusal census (T11.89.9)."
    )
    parser.add_argument("--manifest", required=True,
                        help="sealed harness manifest (JSON)")
    parser.add_argument(
        "--out-json", default="research/axis-a/sealed-refusals.json",
        help="structured census output (default: %(default)s)",
    )
    parser.add_argument(
        "--out-md", default="research/axis-a/sealed-refusals.md",
        help="human-readable census (default: %(default)s)",
    )
    parser.add_argument("--cap", default="8G",
                        help="memory cap passed to tools/cap.sh (default: %(default)s)")
    parser.add_argument(
        "--compiler", default="tools/sealed_compiler.sh",
        help="dispatcher to run (default: %(default)s)",
    )
    return parser


def main(argv: list[str]) -> int:
    args = build_parser().parse_args(argv)
    repo = Path(__file__).resolve().parent.parent
    manifest_path = Path(args.manifest)
    if not manifest_path.is_absolute():
        manifest_path = (Path.cwd() / manifest_path)
    manifest_path = manifest_path.resolve()

    try:
        manifest = load_manifest(manifest_path)
        base_dir = manifest_path.parent
        tasks = sorted(manifest["tasks"], key=lambda task: task["task"])

        cap_sh = repo / "tools/cap.sh"
        compiler = Path(args.compiler)
        if not compiler.is_absolute():
            compiler = (repo / compiler)
        if not cap_sh.is_file():
            raise CensusError(f"cap wrapper not found: {cap_sh}")
        if not compiler.is_file():
            raise CensusError(f"compiler dispatcher not found: {compiler}")

        verified = verify_inputs(tasks, base_dir)
    except CensusError as error:
        print(f"census: {error}", file=sys.stderr)
        return 2

    work_root = Path(tempfile.mkdtemp(prefix="refusal-census-"))
    results: list[dict] = []
    try:
        for task, record in zip(tasks, verified):
            row = run_task(task, record, repo, compiler, cap_sh, args.cap, work_root)
            results.append(row)
            print(
                "CENSUS task={} arch={} exit={} stage={} source={}".format(
                    row["task"], row["arch"], row["exit_code"],
                    row["stage"], row["diagnostic_source"],
                )
            )
    finally:
        import shutil
        shutil.rmtree(work_root, ignore_errors=True)

    results.sort(key=lambda row: row["task"])

    # Refuse to write if any manifest task has no record.
    present = {row["task"] for row in results}
    missing = [task["task"] for task in tasks if task["task"] not in present]
    if missing:
        print(
            "census: refusing to write: manifest tasks have no record: "
            + ", ".join(missing),
            file=sys.stderr,
        )
        return 2

    counts = stage_counts(results)
    for stage in STAGE_ORDER:
        print(f"CENSUS_STAGE stage={stage} count={counts[stage]}")

    document = {
        "protocol": CENSUS_PROTOCOL,
        "version": CENSUS_VERSION,
        "generated_by": "tools/sealed_refusal_census.py",
        "manifest": args.manifest,
        "cap": args.cap,
        "compiler": args.compiler,
        "stage_order": STAGE_ORDER,
        "tasks": results,
    }

    out_json = Path(args.out_json)
    out_md = Path(args.out_md)
    out_json.parent.mkdir(parents=True, exist_ok=True)
    out_md.parent.mkdir(parents=True, exist_ok=True)
    with out_json.open("w", encoding="utf-8") as handle:
        json.dump(document, handle, indent=2, sort_keys=False)
        handle.write("\n")
    out_md.write_text(
        render_markdown(results, args.manifest), encoding="utf-8"
    )
    print(f"CENSUS_WROTE json={out_json} md={out_md} tasks={len(results)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
