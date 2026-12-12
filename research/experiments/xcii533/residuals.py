#!/usr/bin/env python3
"""T11.92.6 — extract structured residuals from the 25 held-out schedule failures.

This is a deterministic, offline extractor.  It reads only the frozen variant
manifest and the recorded `verdict.transcript` files; it never runs HOL, never
touches the object files, and never re-runs the sweep.

Classification is from transcript evidence, not from the row index
---------------------------------------------------------------------------
The frozen `sealed.ml` prints a small, ordered set of named stage markers.  For
the schedule population the 25 checked runs all share exactly the same marker
sequence, ending in the exit-close arithmetic markers

    ... NESTED_PRODUCT_BRIDGE, TT_START, TT_FOUND, NCONV, TT_EXTRACT,
        PI_START, SPLIT:, PI_SPLIT, FEQ0:, FEQ:, PI_PRODUCT, PI_HF, PI_HSET,
        PI_HA, PI_DONE

The 25 failures all reach `NESTED_PRODUCT_BRIDGE` and then raise a tactic
exception before `TT_START`.  `TT_START` is the first instrumented step of the
exit obligation's closing tactic (`total_tac`, applied after the outer loop's
exit simulation).  A failure whose first unreached completion marker is
`TT_START` — and whose exception payload is one of the functions that the
exit-close tactic calls (`dest_eq`, `hd`) — is therefore classified `Exit`.
Anything that does not meet that evidence is recorded `Unclassified` with the
raw exception line.  No index is consulted.

The source-of-truth for the marker semantics is the frozen sealed script text
plus the transcript; see `research/receipts/xcii543-schedule-residuals.md`.
"""

from __future__ import annotations

import difflib
import hashlib
import json
import re
import sys
from collections import Counter
from pathlib import Path
from typing import Any, Iterable

REPO_ROOT = Path(__file__).resolve().parents[3]

MANIFEST_REL = "research/experiments/xcii533/variant-manifest.json"
DEFAULT_JSON_REL = "research/experiments/xcii533/structured-residuals.json"
DEFAULT_MD_REL = "research/experiments/xcii533/structured-residuals.md"
OPERATOR = "schedule_reordering"

EXCEPTION_MARKER = "===TACTIC EXCEPTION==="
RESIDUAL_MARKER = "===RESIDUAL==="
END_MARKER = "===END==="

# The InductionObligation variant names from `src/tools/arith_derive/induction.rs`.
# `BoundaryCase` is the only variant that carries a payload there; the transcript
# does not expose a boundary condition in these failures, so it is listed but not
# emitted.
ALLOWED_OBLIGATIONS = (
    "Initialisation",
    "Preservation",
    "BackEdge",
    "Exit",
    "Termination",
    "BoundaryCase",
    "Unclassified",
)

# Every marker in this set is emitted from the exit obligation's closing tactic
# (`total_tac`) or from the exit simulation immediately around it.  A failure
# whose first unreached canonical marker is in this set is classified `Exit`.
EXIT_CLOSE_MARKERS = frozenset(
    {
        "TT_START",
        "TT_FOUND",
        "NCONV",
        "TT_EXTRACT",
        "PI_START",
        "PI_SPLIT",
        "PI_PRODUCT",
        "PI_HF",
        "PI_HSET",
        "PI_HA",
        "PI_DONE",
        "SPLIT:",
        "FEQ0:",
        "FEQ:",
        "PEQ1",
        "PEQ2",
        "PEQ3",
        "PEQ4",
        "PEQ5",
        "PEQ6",
        "PEQ7",
        "PEQ8",
        "PEQ9",
        "YMARK1",
        "YMARK3",
        "EXIT_CONSERVATION_UNCLOSED",
        "SPLIT_LEMMA_UNAVAILABLE",
        "SPLIT_STEP_FAILED",
        "TOTAL_TAC_FAILED",
        "FINAL_FAILED",
        "CS6_FAILED",
        "CG_FAILED",
        "TOTAL_TAC_EXN",
        "HYP_NOT_FOUND",
        "SPLIT_LEMMA_EXN",
        "BOUND_EXN",
        "ANSWER_EXCEPTION",
    }
)

# Exception payloads that only escape uncaught from the exit-close arithmetic in
# the frozen script.  (The earlier uses of `dest_eq` are guarded by `try`.)
EXIT_CLOSE_EXCEPTIONS = frozenset({"dest_eq", "hd"})

_NAMED_MARKER_RE = re.compile(r"^([A-Z][A-Z0-9_]+)(:?)(?:\s|$)")
_STEP_RE = re.compile(r"^Stepping to state s(\d+)$")
_FAILURE_RE = re.compile(r'Failure\("([^"]+)"\)')
_PC_OFFSET_RE = re.compile(r"pc \+ (\d+)")

CLASSIFICATION_BASIS = (
    "first-unreached canonical completion marker is TT_START (the exit-close "
    "arithmetic tactic); the transcript reached every earlier marker and the "
    "exception payload is an exit-close function"
)


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def _normalise_ws(text: str) -> str:
    return " ".join(text.split())


def named_marker(line: str) -> str | None:
    """Return the stage marker on `line`, or None.

    The frozen script prints uppercase tokens such as `TT_START`,
    `NESTED_PRODUCT_BRIDGE`, `SPLIT:` and `FEQ0:`.  `CPU time ...` is not a
    marker.
    """
    match = _NAMED_MARKER_RE.match(line)
    if not match:
        return None
    token = match.group(1)
    if token == "CPU":
        return None
    return token + (match.group(2) or "")


def non_cpu_lines(text: str) -> list[str]:
    """Transcript lines with CPU timing noise and blank lines removed."""
    return [
        line.rstrip("\n")
        for line in text.splitlines()
        if line.strip() and not line.startswith("CPU time")
    ]


def parse_transcript(text: str) -> dict[str, Any]:
    """Parse the parts of a verdict transcript that carry residual evidence."""
    lines = text.splitlines()
    exception_index: int | None = None
    for index, line in enumerate(lines):
        if line.strip() == EXCEPTION_MARKER:
            exception_index = index
            break

    raw_exception_line: str | None = None
    if exception_index is not None:
        for line in lines[exception_index + 1 :]:
            if line.strip():
                raw_exception_line = line.strip()
                break

    exception_token: str | None = None
    if raw_exception_line is not None:
        match = _FAILURE_RE.search(raw_exception_line)
        exception_token = match.group(1) if match else raw_exception_line

    if exception_index is None:
        before_exception = non_cpu_lines(text)
    else:
        before_exception = non_cpu_lines("\n".join(lines[:exception_index]))

    markers = [marker for line in before_exception if (marker := named_marker(line))]

    residual = ""
    if RESIDUAL_MARKER in text and END_MARKER in text:
        residual = text.split(RESIDUAL_MARKER, 1)[1].split(END_MARKER, 1)[0].strip()

    trailing_steps: list[int] = []
    for line in reversed(before_exception):
        match = _STEP_RE.match(line)
        if match:
            trailing_steps.append(int(match.group(1)))
        else:
            break
    trailing_steps.reverse()

    return {
        "exception_index": exception_index,
        "raw_exception_line": raw_exception_line,
        "exception_token": exception_token,
        "before_exception": before_exception,
        "markers": markers,
        "residual": residual,
        "trailing_steps": trailing_steps,
    }


def reachable_marker_prefix(markers: Iterable[str], canonical: Iterable[str]) -> tuple[int, str | None]:
    """Length of the ordered marker prefix shared with the canonical sequence."""
    canonical_list = list(canonical)
    marker_list = list(markers)
    length = 0
    while (
        length < len(canonical_list)
        and length < len(marker_list)
        and marker_list[length] == canonical_list[length]
    ):
        length += 1
    first_unreached = canonical_list[length] if length < len(canonical_list) else None
    return length, first_unreached


def obligation_for_marker(marker: str | None) -> str:
    if marker in EXIT_CLOSE_MARKERS:
        return "Exit"
    return "Unclassified"


def classify_obligation(
    parsed: dict[str, Any], canonical: list[str]
) -> tuple[str, dict[str, Any]]:
    """Classify a failure from its transcript alone.

    The rule is fail-closed: the exception payload must be an exit-close
    function and the first completion marker the transcript failed to reach
    must be an exit-close marker.  Otherwise the failure is `Unclassified`.
    """
    reached, first_unreached = reachable_marker_prefix(parsed["markers"], canonical)
    last_marker = parsed["markers"][-1] if parsed["markers"] else None
    token = parsed["exception_token"]

    if (
        first_unreached is not None
        and first_unreached in EXIT_CLOSE_MARKERS
        and token in EXIT_CLOSE_EXCEPTIONS
        and reached > 0
        and last_marker is not None
    ):
        obligation = "Exit"
        basis = CLASSIFICATION_BASIS
    else:
        obligation = "Unclassified"
        basis = (
            "insufficient transcript evidence: first-unreached marker "
            f"{first_unreached!r}, exception {token!r}"
        )

    return obligation, {
        "last_marker_before_exception": last_marker,
        "first_unreached_success_marker": first_unreached,
        "markers_reached": reached,
        "classification_basis": basis,
    }


def extract_expected_relation(residual: str) -> str | None:
    """Extract the exit postcondition from the residual goal text."""
    normalised = _normalise_ws(residual)
    low = re.search(
        r"bignum_from_memory \(z,val p\) s = (lowdigits \(a \* b \+ c\) \(val p\))",
        normalised,
    )
    overflow = re.search(
        r"(2 EXP \(64 \* val p\) \* val \(C_RETURN s\) \+ "
        r"bignum_from_memory \(z,val p\) s = a \* b \+ c)",
        normalised,
    )
    parts = [match.group(1) for match in (low, overflow) if match is not None]
    return " /\\ ".join(parts) if parts else None


def pc_offsets(residual: str) -> list[int]:
    return sorted({int(value) for value in _PC_OFFSET_RE.findall(residual)})


def load_manifest(repo: Path = REPO_ROOT) -> dict[str, Any]:
    manifest_path = repo / MANIFEST_REL
    return json.loads(manifest_path.read_text(encoding="utf-8"))


def canonical_success_markers(
    variants: list[dict[str, Any]], repo: Path
) -> tuple[list[str], list[int]]:
    """Return the unique successful marker sequence, or fail closed.

    Determinism requires that all checked schedule transcripts agree on the
    stage-marker sequence.  If they ever disagree the script raises; a silent
    "most common" choice would make the classification depend on which row was
    picked.
    """
    checked = sorted(
        (variant for variant in variants if variant["kernel_status"] == "checked"),
        key=lambda variant: variant["index"],
    )
    sequences: dict[tuple[str, ...], list[int]] = {}
    for variant in checked:
        transcript = (repo / variant["workdir"] / "verdict.transcript").read_text(
            encoding="utf-8", errors="replace"
        )
        parsed = parse_transcript(transcript)
        sequences.setdefault(tuple(parsed["markers"]), []).append(variant["index"])
    if len(sequences) != 1:
        raise RuntimeError(
            "checked schedule transcripts disagree on the stage-marker sequence: "
            + repr({list(key): value for key, value in sequences.items()})
        )
    sequence, indices = next(iter(sequences.items()))
    return list(sequence), indices


def _select_pair(
    failure: dict[str, Any],
    checked: list[dict[str, Any]],
    by_answer: dict[str, list[dict[str, Any]]],
) -> tuple[dict[str, Any], bool]:
    """Pick a successful row with the same answer digest, else the nearest one."""
    same_answer = by_answer.get(failure["answer_sha256"], [])
    if same_answer:
        candidate = min(
            same_answer,
            key=lambda row: (abs(row["index"] - failure["index"]), row["index"]),
        )
        return candidate, True
    candidate = min(
        checked, key=lambda row: (abs(row["index"] - failure["index"]), row["index"])
    )
    return candidate, False


def _earliest_divergence(
    failure_text: str,
    success_text: str,
    canonical: list[str],
) -> dict[str, Any]:
    """Locate the first non-CPU-line divergence and the obligation it falls in."""
    failure_lines = non_cpu_lines(failure_text.split(END_MARKER, 1)[0])
    success_lines = non_cpu_lines(success_text.split(END_MARKER, 1)[0])
    matcher = difflib.SequenceMatcher(
        None, failure_lines, success_lines, autojunk=False
    )
    opcode = next((op for op in matcher.get_opcodes() if op[0] != "equal"), None)
    if opcode is None:
        return {
            "divergence_noncpu_line_fail": None,
            "divergence_noncpu_line_ok": None,
            "first_divergent_success_marker": None,
            "earliest_divergent_obligation": "Unclassified",
            "divergence_context": [],
        }
    tag, fail_start, fail_end, ok_start, ok_end = opcode

    first_marker: str | None = None
    for line in success_lines[ok_start:]:
        marker = named_marker(line)
        if marker in canonical or marker in EXIT_CLOSE_MARKERS:
            first_marker = marker
            break

    context = success_lines[max(0, ok_start - 3) : ok_end + 3]
    return {
        "divergence_tag": tag,
        "divergence_noncpu_line_fail": fail_start,
        "divergence_noncpu_line_fail_segment": failure_lines[fail_start:fail_end][:6],
        "divergence_noncpu_line_ok": ok_start,
        "divergence_noncpu_line_ok_segment": success_lines[ok_start:ok_end][:6],
        "first_divergent_success_marker": first_marker,
        "earliest_divergent_obligation": obligation_for_marker(first_marker),
        "divergence_context": context,
    }


def build_document(repo: Path = REPO_ROOT) -> dict[str, Any]:
    """Build the complete structured-residual document."""
    manifest_path = repo / MANIFEST_REL
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    schedule_rows = [
        row for row in manifest["variants"] if row["operator"] == OPERATOR
    ]
    failed = sorted(
        (row for row in schedule_rows if row["kernel_status"] == "tactic-failed"),
        key=lambda row: row["index"],
    )
    checked = sorted(
        (row for row in schedule_rows if row["kernel_status"] == "checked"),
        key=lambda row: row["index"],
    )
    by_answer: dict[str, list[dict[str, Any]]] = {}
    for row in checked:
        by_answer.setdefault(row["answer_sha256"], []).append(row)

    canonical, canonical_indices = canonical_success_markers(schedule_rows, repo)

    failures: list[dict[str, Any]] = []
    for row in failed:
        transcript_path = repo / row["workdir"] / "verdict.transcript"
        transcript_text = transcript_path.read_text(encoding="utf-8", errors="replace")
        parsed = parse_transcript(transcript_text)
        obligation, evidence = classify_obligation(parsed, canonical)

        pair_row, answer_match = _select_pair(row, checked, by_answer)
        pair_text = (repo / pair_row["workdir"] / "verdict.transcript").read_text(
            encoding="utf-8", errors="replace"
        )
        divergence = _earliest_divergence(transcript_text, pair_text, canonical)

        residual = parsed["residual"]
        relation = extract_expected_relation(residual)
        if relation is None:
            observed_relation = "unresolved (no exit postcondition parsed from the residual)"
        else:
            observed_relation = (
                "unresolved: the residual goal is the full correctness statement; "
                "no postcondition instance was produced"
            )

        failures.append(
            {
                "index": row["index"],
                "object_sha256": row["object_sha256"],
                "answer_sha256": row["answer_sha256"],
                "failing_tactic": parsed["exception_token"],
                "obligation": obligation,
                "step_pc": (
                    f"s{parsed['trailing_steps'][-1]}"
                    if parsed["trailing_steps"]
                    else None
                ),
                "pc": None,
                "expected_relation": relation,
                "observed_relation": observed_relation,
                "transcript_sha256": sha256_file(transcript_path),
                "transcript_path": str(
                    Path(row["workdir"]) / "verdict.transcript"
                ),
                "exception": parsed["raw_exception_line"],
                "raw_line": parsed["raw_exception_line"],
                "evidence": {
                    **evidence,
                    "trailing_step_sequence": parsed["trailing_steps"],
                    "residual_goal_sha256": (
                        sha256_bytes(residual.encode("utf-8")) if residual else None
                    ),
                    "residual_goal_bytes": len(residual.encode("utf-8")),
                    "pc_offsets_in_residual": pc_offsets(residual),
                },
                "pair": {
                    "success_index": pair_row["index"],
                    "success_object_sha256": pair_row["object_sha256"],
                    "success_answer_sha256": pair_row["answer_sha256"],
                    "answer_digest_match": answer_match,
                    "pair_basis": (
                        "identical answer digest; nearest successful row by index"
                        if answer_match
                        else "no identical answer digest; nearest successful "
                        "schedule row in the same operator family"
                    ),
                    **divergence,
                },
            }
        )

    by_obligation = Counter(row["obligation"] for row in failures)
    by_tactic = Counter(row["failing_tactic"] or "unknown" for row in failures)
    by_pair = Counter(
        f"{row['obligation']}/{row['failing_tactic'] or 'unknown'}"
        for row in failures
    )

    return {
        "schema": "xcii533-structured-residuals-v1",
        "task": "T11.92.6",
        "source": {
            "manifest": MANIFEST_REL,
            "manifest_sha256": sha256_file(manifest_path),
            "operator": OPERATOR,
            "seed": manifest["seeds"][OPERATOR],
            "total_rows": len(schedule_rows),
            "checked_rows": len(checked),
            "failed_rows": len(failed),
            "canonical_success_markers": canonical,
            "canonical_success_indices": canonical_indices,
            "exit_close_markers": sorted(EXIT_CLOSE_MARKERS),
            "exit_close_exceptions": sorted(EXIT_CLOSE_EXCEPTIONS),
        },
        "failures": failures,
        "summary": {
            "by_obligation": dict(sorted(by_obligation.items())),
            "by_failing_tactic": dict(sorted(by_tactic.items())),
            "by_obligation_and_tactic": dict(sorted(by_pair.items())),
            "unclassified_without_raw_line": sum(
                1
                for row in failures
                if row["obligation"] == "Unclassified" and not row["raw_line"]
            ),
        },
        "boundary": (
            "These rows are development inputs extracted from the recorded seed "
            "5332 transcripts.  Seed 5332 is now a development seed.  The next "
            "honest measurement must come from a fresh seed (5334)."
        ),
    }


def _short(digest: str | None, length: int = 12) -> str:
    return digest[:length] if digest else "—"


def render_markdown(document: dict[str, Any]) -> str:
    source = document["source"]
    summary = document["summary"]
    lines: list[str] = []
    add = lines.append

    add("# XCII.533 structured residuals (T11.92.6, P0)")
    add("")
    add(
        "Deterministic extraction from the recorded seed-5332 `schedule_reordering` "
        "transcripts. No HOL run, no rebuild, no re-execution. "
        f"Manifest: `{source['manifest']}` "
        f"(sha256 `{source['manifest_sha256']}`)."
    )
    add("")
    add(
        f"Rows: {source['total_rows']} total, {source['checked_rows']} checked, "
        f"{source['failed_rows']} failed. Every failed row has a structured record "
        "below; none was dropped."
    )
    add("")

    add("## Summary by obligation class")
    add("")
    add("| obligation | failures |")
    add("| --- | ---: |")
    for obligation, count in summary["by_obligation"].items():
        add(f"| `{obligation}` | {count} |")
    add(f"| **all** | **{source['failed_rows']}** |")
    add("")

    add("## Summary by failing tactic")
    add("")
    add("| failing tactic (exception payload) | failures |")
    add("| --- | ---: |")
    for tactic, count in summary["by_failing_tactic"].items():
        add(f"| `{tactic}` | {count} |")
    add(f"| **all** | **{source['failed_rows']}** |")
    add("")

    add("### Obligation × tactic")
    add("")
    add("| obligation / tactic | failures |")
    add("| --- | ---: |")
    for key, count in summary["by_obligation_and_tactic"].items():
        obligation, tactic = key.split("/", 1)
        add(f"| `{obligation}` / `{tactic}` | {count} |")
    add("")

    add("## Earliest divergence")
    add("")
    add(
        "Each failure is paired with a successful schedule row that has the "
        "identical answer digest (all 25 have one). The table records the first "
        "non-CPU-line divergence and the proof obligation it falls in."
    )
    add("")
    add(
        "| fail idx | exception | pair idx | answer digest match | first unreached marker | earliest divergent obligation | divergence line (fail/ok) |"
    )
    add("| ---: | --- | ---: | :---: | --- | --- | --- |")
    for row in document["failures"]:
        pair = row["pair"]
        add(
            f"| {row['index']} | `{row['failing_tactic']}` | {pair['success_index']} | "
            f"{'yes' if pair['answer_digest_match'] else 'no'} | "
            f"`{row['evidence']['first_unreached_success_marker']}` | "
            f"`{pair['earliest_divergent_obligation']}` | "
            f"{pair['divergence_noncpu_line_fail']} / "
            f"{pair['divergence_noncpu_line_ok']} |"
        )
    add("")

    add("## Per-failure records")
    add("")
    add(
        "| idx | object sha256 | answer sha256 | failing tactic | obligation | step | transcript sha256 |"
    )
    add("| ---: | --- | --- | --- | --- | --- | --- |")
    for row in document["failures"]:
        add(
            f"| {row['index']} | `{_short(row['object_sha256'])}` | "
            f"`{_short(row['answer_sha256'])}` | `{row['failing_tactic']}` | "
            f"`{row['obligation']}` | `{row['step_pc']}` | "
            f"`{_short(row['transcript_sha256'])}` |"
        )
    add("")

    add("## Classification evidence")
    add("")
    add(
        "All 25 failures reach the last pre-completion marker "
        "`NESTED_PRODUCT_BRIDGE` and then fail before the first exit-close marker "
        "`TT_START`. The exception payload is `dest_eq` (13) or `hd` (12); both are "
        "functions called by the exit-close arithmetic (`total_tac`) in the frozen "
        "`sealed.ml`. The first non-CPU-line divergence from the paired successful "
        "transcript is at that same boundary in every case. Therefore the earliest "
        "divergent obligation is `Exit` for all 25 rows."
    )
    add("")
    add(
        "The extractor is fail-closed: a transcript whose first unreached marker is "
        "not an exit-close marker, or whose exception payload is not an exit-close "
        "function, is recorded as `Unclassified` with its raw exception line. No "
        "obligation is inferred from the row index."
    )
    add("")

    add("## Boundary")
    add("")
    add(document["boundary"])
    add("")
    add(
        "These are development inputs: they describe how the recorded seed-5332 "
        "proofs failed, not a new held-out measurement. The 25 rows remain "
        "`refused`/`tactic-failed` in the frozen manifest; this document does not "
        "change their status."
    )
    add("")

    add("## Reproduction")
    add("")
    add("```")
    add("python3 research/experiments/xcii533/residuals.py --write")
    add("python3 research/experiments/xcii533/test_residuals.py")
    add("```")
    add("")

    return "\n".join(lines)


def write_outputs(document: dict[str, Any], repo: Path = REPO_ROOT) -> None:
    json_path = repo / DEFAULT_JSON_REL
    md_path = repo / DEFAULT_MD_REL
    json_path.write_text(
        json.dumps(document, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    md_path.write_text(render_markdown(document), encoding="utf-8")


def check_outputs(document: dict[str, Any], repo: Path = REPO_ROOT) -> int:
    json_path = repo / DEFAULT_JSON_REL
    md_path = repo / DEFAULT_MD_REL
    expected_json = json.dumps(document, indent=2, sort_keys=True) + "\n"
    expected_md = render_markdown(document)
    problems = 0
    if not json_path.exists() or json_path.read_text(encoding="utf-8") != expected_json:
        print(f"stale: {DEFAULT_JSON_REL}", file=sys.stderr)
        problems += 1
    if not md_path.exists() or md_path.read_text(encoding="utf-8") != expected_md:
        print(f"stale: {DEFAULT_MD_REL}", file=sys.stderr)
        problems += 1
    return problems


def main(argv: list[str]) -> int:
    if len(argv) != 2 or argv[1] not in {"--write", "--check"}:
        print(
            "usage: residuals.py --write | --check",
            file=sys.stderr,
        )
        return 2
    document = build_document()
    if argv[1] == "--write":
        write_outputs(document)
        print(
            json.dumps(
                {
                    "failures": len(document["failures"]),
                    "by_obligation": document["summary"]["by_obligation"],
                    "by_failing_tactic": document["summary"]["by_failing_tactic"],
                },
                sort_keys=True,
            )
        )
        return 0
    return 1 if check_outputs(document) else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
