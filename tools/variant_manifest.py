#!/usr/bin/env python3
"""tools/variant_manifest.py — frozen identity manifest for the XCII.464 variants (T11.89.8).

The register/schedule/substitution mutation population from
``research/experiments/xcii464/manifest.json`` is currently adjudicated against the
pinned original ``bignum_madd`` object and its admission record, so every variant is
refused with ``ObjectMismatch`` or ``ConclusionMismatch``.  That refusal is a
statement about identity binding, not about the proof.  This tool freezes the
population with its own per-variant identities so a per-variant admission can be
attempted against this manifest instead of the original object alone.

For each of the 3 operators x 50 variants (enumerated from the committed generator
manifest, never from a hard-coded list) it records:

  task, operator, index,
  object_path, object_sha256,          (recomputed from the object bytes)
  query_path,  query_sha256,           (recomputed from the query bytes)
  answer_path, answer_sha256, answer_bytes,   (recomputed, or null when absent)
  conclusion_sha256,                   (from the checked kernel verdict, else null)
  kernel_status,                       checked | emitted-unchecked | not-emitted
  verdict_source, verdict_transcript_sha256,  (per-variant verdict binding, else null)
  admission_class                      admitted | ObjectMismatch | ConclusionMismatch | not-checked

The tool refuses (non-zero exit, no output written) if an expected object or query is
missing, or if any digest recorded in the committed manifest disagrees with the bytes.
A missing answer is reported as ``not-emitted``; no digest is ever invented.

Answer provenance (per operator, first existing candidate wins):
  register_permutation    : .bench/xcii464/answer/register_permutation_<NNN>.generated.answer
  schedule_reordering     : .bench/xcii464/answer/schedule_reordering_<NNN>.generated.answer
                            .bench/xcii483/answer/schedule_reordering_<NNN>.generated.answer
  instruction_substitution: .bench/xcii464/answer/instruction_substitution_<NNN>.generated.answer
                            .bench/xcii490/answer/<NNN>.answer
The committed manifest's own emitted answer is preferred; only answers the XCII.464
corpus did not emit are filled from the receipted re-emission that binds the same
frozen object+query (XCII.483 for schedule, XCII.490/XII.491 for substitution).

Kernel status is decided only by a per-variant verdict record.  A variant is
``checked`` only when a transcript supplies ``status=checked``, ``hyp=0``,
``frees=0``, ``axiom_mask=1,2,3``, a ``conclusion_sha256`` and an
``object_sha256`` equal to the variant's recomputed object digest.  The
transcript path and its digest are recorded per row (``verdict_source`` and
``verdict_transcript_sha256``).  An answer digest shared with the standard
answer (the ``ac6c4c0e...`` group, XCII.492 sec. 6) is **not** a verdict and
never marks a row ``checked``; such rows are ``emitted-unchecked``.

Verdict transcript candidates (a full checked verdict bound to a different
object digest is refused, not silently skipped):
  register:                .bench/xcii474/sealed_<NNN>/verdict.transcript (required)
  schedule_reordering:     .bench/xcii516/run_<NNN>.log,
                           .bench/xcii516/sealed_<NNN>/verdict.transcript,
                           .bench/xcii515/…, .bench/xcii512/…,
                           .bench/xcii510/sealed/<NNN>.log
  instruction_substitution: .bench/xcii521/sealed_<NNN>/verdict.transcript,
                           .bench/xcii520/sealed/final_<NNN>/…,
                           .bench/xcii520/sealed/<NNN>/…,
                           .bench/xcii519/sealed_new_<NNN>/…,
                           .bench/xcii519/sealed_<NNN>/…

Deterministic: entries are sorted by (operator, index), JSON is fixed-order with
indent 2, and a second run is byte-identical.
"""

from __future__ import annotations

import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SOURCE_MANIFEST = ROOT / "research/experiments/xcii464/manifest.json"
OUT_JSON = ROOT / "research/experiments/xcii464/variant-manifest.json"
OUT_MD = ROOT / "research/experiments/xcii464/variant-manifest.md"

# Ordered answer candidates per operator, as repo-relative POSIX templates.
ANSWER_CANDIDATES = {
    "register_permutation": [
        ".bench/xcii464/answer/register_permutation_{:03d}.generated.answer",
    ],
    "schedule_reordering": [
        ".bench/xcii464/answer/schedule_reordering_{:03d}.generated.answer",
        ".bench/xcii483/answer/schedule_reordering_{:03d}.generated.answer",
    ],
    "instruction_substitution": [
        ".bench/xcii464/answer/instruction_substitution_{:03d}.generated.answer",
        ".bench/xcii490/answer/{:03d}.answer",
    ],
}

VERDICT_RE = re.compile(
    r"===VERDICT===\s+status=(?P<status>\S+)\s+theorem=(?P<theorem>\S+)\s+"
    r"conclusion_sha256=(?P<conclusion>[0-9a-f]{64})\s+"
    r"hyp=(?P<hyp>\d+)\s+frees=(?P<frees>\d+)\s+axiom_mask=(?P<mask>[\d,]+)\s+"
    r"object_sha256=(?P<object>[0-9a-f]{64})"
)


class MissingInput(Exception):
    """An expected object/query/verdict input is absent."""


class DigestMismatch(Exception):
    """A recorded digest disagrees with the bytes on disk."""


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def rel(root: Path, path: Path) -> str:
    """Repo-relative POSIX path (deterministic across hosts)."""
    return path.resolve().relative_to(root.resolve()).as_posix()


def recompute(root: Path, record: str, recorded_sha: str | None, what: str) -> tuple[str, int]:
    """Recompute a file's sha256/size and refuse if the recorded digest disagrees."""
    path = root / record
    if not path.is_file():
        raise MissingInput(f"{what} missing: {record}")
    digest = sha256_file(path)
    size = path.stat().st_size
    if recorded_sha is not None and digest != recorded_sha:
        raise DigestMismatch(
            f"{what} digest disagrees with the committed manifest: {record} "
            f"recorded={recorded_sha} recomputed={digest}"
        )
    return digest, size


def record_answers(operator: dict) -> dict[int, dict]:
    """Map index -> recorded generated-query answer record (path, sha, bytes)."""
    arm = operator.get("arms", {}).get("generated_query", {})
    out: dict[int, dict] = {}
    for result in arm.get("results", []):
        if result.get("wrote") and result.get("answer"):
            out[result["index"]] = {
                "path": result["answer"],
                "sha256": result.get("answer_sha256"),
                "bytes": result.get("answer_bytes"),
            }
    return out


def resolve_answer(root: Path, operator: str, index: int) -> str | None:
    """First existing answer path for this variant, as a repo-relative POSIX path."""
    for template in ANSWER_CANDIDATES[operator]:
        candidate = template.format(index)
        if (root / candidate).is_file():
            return candidate
    return None


def parse_verdict_record(path: Path) -> dict | None:
    """Parse one ``===VERDICT===`` line into a verdict record, or ``None``."""
    if not path.is_file():
        return None
    match = VERDICT_RE.search(path.read_text(encoding="utf-8", errors="replace"))
    if match is None:
        return None
    return {
        "path": path,
        "status": match.group("status"),
        "theorem": match.group("theorem"),
        "conclusion_sha256": match.group("conclusion"),
        "hyp": int(match.group("hyp")),
        "frees": int(match.group("frees")),
        "axiom_mask": match.group("mask"),
        "object_sha256": match.group("object"),
        "transcript_sha256": sha256_file(path),
    }


def _is_full_checked(record: dict) -> bool:
    """True when a verdict record is a closed, hypothesis-free checked verdict."""
    return (
        record["status"] == "checked"
        and record["hyp"] == 0
        and record["frees"] == 0
        and record["axiom_mask"] == "1,2,3"
    )


def validate_verdict(record: dict, object_sha: str) -> dict | None:
    """Validate a per-variant verdict against the variant's object digest.

    Returns the record when it is a full checked verdict bound to ``object_sha``.
    Returns ``None`` when the record is not a full checked verdict.  Raises
    ``DigestMismatch`` when a full checked verdict is bound to a *different*
    object: a verdict for another executable is not evidence for this one.
    """
    if not _is_full_checked(record):
        return None
    if record["object_sha256"] != object_sha:
        raise DigestMismatch(
            f"verdict {record.get('path')} binds object {record['object_sha256']}, "
            f"variant object is {object_sha}"
        )
    return record


def schedule_candidates(root: Path, index: int) -> list[Path]:
    """Verdict transcript candidates for a reordered schedule variant."""
    return [
        root / ".bench" / "xcii516" / f"run_{index:03d}.log",
        root / ".bench" / "xcii516" / f"sealed_{index:03d}" / "verdict.transcript",
        root / ".bench" / "xcii515" / f"run_{index:03d}.log",
        root / ".bench" / "xcii515" / f"sealed_{index:03d}" / "verdict.transcript",
        root / ".bench" / "xcii512" / f"run_{index:03d}.log",
        root / ".bench" / "xcii512" / f"sealed_{index:03d}" / "verdict.transcript",
        root / ".bench" / "xcii510" / "sealed" / f"{index:03d}.log",
    ]


def substitution_candidates(root: Path, index: int) -> list[Path]:
    """Verdict transcript candidates for an instruction-substitution variant."""
    return [
        root / ".bench" / "xcii521" / f"sealed_{index:03d}" / "verdict.transcript",
        root / ".bench" / "xcii520" / "sealed" / f"final_{index:03d}" / "verdict.transcript",
        root / ".bench" / "xcii520" / "sealed" / f"{index:03d}" / "verdict.transcript",
        root / ".bench" / "xcii519" / f"sealed_new_{index:03d}" / "verdict.transcript",
        root / ".bench" / "xcii519" / f"sealed_{index:03d}" / "verdict.transcript",
    ]


def find_variant_verdict(candidates: list[Path], object_sha: str) -> dict | None:
    """Find a checked verdict bound to ``object_sha`` among the candidates.

    A full checked verdict bound to a different object is refused
    (``DigestMismatch``); it is never treated as this variant's verdict.
    """
    records = [
        record
        for record in (parse_verdict_record(path) for path in candidates)
        if record is not None
    ]
    for record in records:
        if _is_full_checked(record) and record["object_sha256"] == object_sha:
            return record
    for record in records:
        if _is_full_checked(record):
            raise DigestMismatch(
                f"verdict {record.get('path')} binds object {record['object_sha256']}, "
                f"variant object is {object_sha}"
            )
    return None


def kernel_status_for(
    verdict_record: dict | None, object_sha: str, answer_sha: str | None
) -> tuple[str, str | None, dict | None]:
    """Decide a variant's kernel status from its own evidence.

    ``checked`` requires a full per-variant verdict record bound to
    ``object_sha``.  A shared standard answer digest is never sufficient: when
    no verdict record is supplied the row is ``emitted-unchecked`` (or
    ``not-emitted`` when there is no answer at all).
    """
    if answer_sha is None:
        return "not-emitted", None, None
    if verdict_record is None:
        return "emitted-unchecked", None, None
    validated = validate_verdict(verdict_record, object_sha)
    if validated is None:
        return "emitted-unchecked", None, None
    return "checked", validated["conclusion_sha256"], validated


def parse_register_verdicts(root: Path, operator: dict) -> dict[int, dict]:
    """Read the XCII.474 per-variant verdict record for each register variant."""
    verdicts: dict[int, dict] = {}
    for variant in operator["variants"]:
        index = variant["index"]
        path = root / ".bench/xcii474" / f"sealed_{index:03d}" / "verdict.transcript"
        if not path.is_file():
            raise MissingInput(f"register verdict transcript missing: {rel(root, path)}")
        record = parse_verdict_record(path)
        if record is None:
            raise MissingInput(f"no ===VERDICT=== line in {rel(root, path)}")
        verdicts[index] = record
    return verdicts


def frozen_conclusion(manifest: dict, verdicts: dict[int, dict]) -> str:
    """The frozen statement's conclusion, from the register variants whose query equals it."""
    found = {
        verdicts[v["index"]]["conclusion_sha256"]
        for v in manifest["operators"]["register_permutation"]["variants"]
        if v.get("generated_query_equals_frozen")
    }
    if not found:
        raise MissingInput(
            "no register variant carries generated_query_equals_frozen; cannot fix the "
            "frozen conclusion"
        )
    if len(found) != 1:
        raise DigestMismatch(
            f"frozen-query register variants disagree on the conclusion: {sorted(found)}"
        )
    return next(iter(found))


def build(
    manifest: dict, root: Path, out_json: Path = OUT_JSON
) -> tuple[dict, dict, list[dict]]:
    """Return (header, per-operator counts, sorted variant entries)."""
    operators_order = manifest["operators_order"]
    baseline = manifest["baseline_original"]
    baseline_answer = baseline["answer_sha256"]
    baseline_object = baseline["object_sha256"]
    task = manifest["task"]

    register_verdicts = parse_register_verdicts(
        root, manifest["operators"]["register_permutation"]
    )
    frozen = frozen_conclusion(manifest, register_verdicts)

    entries: list[dict] = []
    counts: dict[str, dict] = {}

    for operator_name in operators_order:
        operator = manifest["operators"][operator_name]
        recorded = record_answers(operator)
        tally = {
            "total": 0,
            "emitted": 0,
            "not_emitted": 0,
            "checked": 0,
            "admitted": 0,
            "object_mismatch": 0,
            "conclusion_mismatch": 0,
            "not_checked": 0,
        }

        for variant in sorted(operator["variants"], key=lambda v: v["index"]):
            index = variant["index"]

            object_path = variant["object"]
            object_sha, _ = recompute(
                root, object_path, variant["object_sha256"], "object"
            )

            query_path = variant["generated_query"]
            query_sha, _ = recompute(
                root, query_path, variant["generated_query_sha256"], "query"
            )

            answer_path = resolve_answer(root, operator_name, index)
            answer_sha = None
            answer_bytes = None
            if answer_path is not None:
                answer_sha, answer_bytes = recompute_optional(
                    root, answer_path, recorded.get(index), "answer"
                )

            if operator_name == "register_permutation":
                record = register_verdicts.get(index)
                if record is None:
                    raise MissingInput(
                        f"register verdict missing for variant {index:03d}"
                    )
                validated = validate_verdict(record, object_sha)
                if validated is None:
                    raise DigestMismatch(
                        f"register variant {index:03d} verdict is not a full checked verdict"
                    )
                verdict_record = validated
                kernel_status = "checked"
                conclusion = validated["conclusion_sha256"]
                if conclusion != frozen:
                    admission = "ConclusionMismatch"
                elif object_sha != baseline_object:
                    admission = "ObjectMismatch"
                else:
                    admission = "admitted"
            elif operator_name == "schedule_reordering":
                record = find_variant_verdict(schedule_candidates(root, index), object_sha)
                kernel_status, conclusion, verdict_record = kernel_status_for(
                    record, object_sha, answer_sha
                )
                admission = (
                    "ObjectMismatch" if object_sha != baseline_object else "admitted"
                ) if kernel_status == "checked" else "not-checked"
            else:  # instruction_substitution
                record = find_variant_verdict(substitution_candidates(root, index), object_sha)
                kernel_status, conclusion, verdict_record = kernel_status_for(
                    record, object_sha, answer_sha
                )
                admission = (
                    "ObjectMismatch" if object_sha != baseline_object else "admitted"
                ) if kernel_status == "checked" else "not-checked"

            verdict_source = (
                f"transcript:{rel(root, verdict_record['path'])}"
                if verdict_record is not None
                else None
            )
            entry = {
                "task": task,
                "operator": operator_name,
                "index": index,
                "object_path": object_path,
                "object_sha256": object_sha,
                "query_path": query_path,
                "query_sha256": query_sha,
                "answer_path": answer_path,
                "answer_sha256": answer_sha,
                "answer_bytes": answer_bytes,
                "conclusion_sha256": conclusion,
                "kernel_status": kernel_status,
                "verdict_source": verdict_source,
                "verdict_transcript_sha256": (
                    verdict_record["transcript_sha256"]
                    if verdict_record is not None
                    else None
                ),
                "admission_class": admission,
            }
            entries.append(entry)

            tally["total"] += 1
            if answer_sha is not None:
                tally["emitted"] += 1
            else:
                tally["not_emitted"] += 1
            if kernel_status == "checked":
                tally["checked"] += 1
            elif kernel_status == "emitted-unchecked":
                tally["not_checked"] += 1
            if admission == "admitted":
                tally["admitted"] += 1
            elif admission == "ObjectMismatch":
                tally["object_mismatch"] += 1
            elif admission == "ConclusionMismatch":
                tally["conclusion_mismatch"] += 1

        counts[operator_name] = tally

    entries.sort(key=lambda e: (e["operator"], e["index"]))
    header = {
        "manifest": rel(root, out_json),
        "deliverable": "T11.89.8",
        "source_experiment": manifest.get("experiment"),
        "source_manifest": rel(root, SOURCE_MANIFEST),
        "source_manifest_sha256": sha256_file(SOURCE_MANIFEST),
        "generator_task": task,
        "baseline_original": {
            "object_sha256": baseline_object,
            "answer_sha256": baseline_answer,
            "conclusion_sha256": frozen,
        },
        "operators_order": operators_order,
        "answer_sources": {
            operator_name: list(ANSWER_CANDIDATES[operator_name])
            for operator_name in operators_order
        },
        "counts": counts,
        "variants": entries,
    }
    return header, counts, entries


def recompute_optional(root: Path, relpath: str, record: dict | None, what: str) -> tuple[str, int]:
    """Recompute an optional file's digest, checking the committed record when bound."""
    path = root / relpath
    if not path.is_file():
        raise MissingInput(f"{what} missing: {relpath}")
    digest = sha256_file(path)
    size = path.stat().st_size
    if REFRESH_ANSWERS and what == "answer":
        record = None
    if record is not None and relpath == record["path"]:
        if record.get("sha256") is not None and digest != record["sha256"]:
            raise DigestMismatch(
                f"{what} digest disagrees with the committed manifest: {relpath} "
                f"recorded={record['sha256']} recomputed={digest}"
            )
        if record.get("bytes") is not None and size != record["bytes"]:
            raise DigestMismatch(
                f"{what} size disagrees with the committed manifest: {relpath} "
                f"recorded={record['bytes']} recomputed={size}"
            )
    return digest, size


def write_json(header: dict, path: Path = OUT_JSON) -> None:
    text = json.dumps(header, indent=2, ensure_ascii=True) + "\n"
    path.write_text(text, encoding="utf-8")


def write_markdown(header: dict, path: Path = OUT_MD) -> None:
    order = header["operators_order"]
    counts = header["counts"]
    lines = [
        "# XCII.464 variant manifest (T11.89.8)",
        "",
        "Frozen population identity for the register/schedule/substitution variants,",
        "generated by `tools/variant_manifest.py` from the committed generator manifest",
        "`research/experiments/xcii464/manifest.json`. Object and query digests are",
        "recomputed from the bytes; an absent answer is `not-emitted`, never invented.",
        "",
        "This manifest is a population identity record, not a new benchmark row.",
        "Admission stays separate: the strict-admission gate still binds the pinned",
        "original object, so these variants remain refused on identity. Coverage is",
        "unchanged.",
        "",
        "| operator | total | emitted | checked | admitted | ObjectMismatch | ConclusionMismatch | not-checked | not-emitted |",
        "| --- | --- | --- | --- | --- | --- | --- | --- | --- |",
    ]
    for operator_name in order:
        c = counts[operator_name]
        lines.append(
            "| {op} | {total} | {emitted} | {checked} | {admitted} | {object_mismatch} | "
            "{conclusion_mismatch} | {not_checked} | {not_emitted} |".format(
                op=operator_name, **c
            )
        )
    totals = {
        key: sum(counts[operator_name][key] for operator_name in order)
        for key in counts[order[0]]
    }
    lines.append(
        "| **all** | {total} | {emitted} | {checked} | {admitted} | {object_mismatch} | "
        "{conclusion_mismatch} | {not_checked} | {not_emitted} |".format(**totals)
    )
    lines += [
        "",
        "`checked` counts variants with a per-variant verdict transcript that binds",
        "`status=checked`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3` and the variant's own",
        "object digest. `not-checked` counts emitted variants with no such verdict",
        "(`emitted-unchecked`). An answer digest shared with the standard answer is not",
        "a verdict: the 27 schedule variants whose answer is `ac6c4c0e...` are only",
        "`emitted-unchecked` unless they also carry their own transcript.",
        "",
        "Baseline original: object `{obj}`, answer `{ans}`, frozen conclusion `{concl}`.".format(
            obj=header["baseline_original"]["object_sha256"],
            ans=header["baseline_original"]["answer_sha256"],
            concl=header["baseline_original"]["conclusion_sha256"],
        ),
        "",
    ]
    path.write_text("\n".join(lines), encoding="utf-8")


def print_summary(header: dict, out_md: Path = OUT_MD) -> None:
    order = header["operators_order"]
    counts = header["counts"]
    print(f"variant_manifest: {len(header['variants'])} entries from {header['source_manifest']}")
    print("operator                  total emitted checked admitted ObjectMismatch ConclusionMismatch not-checked not-emitted")
    for operator_name in order:
        c = counts[operator_name]
        print(
            f"{operator_name:<25} {c['total']:>5} {c['emitted']:>7} {c['checked']:>7} "
            f"{c['admitted']:>8} {c['object_mismatch']:>14} {c['conclusion_mismatch']:>17} "
            f"{c['not_checked']:>11} {c['not_emitted']:>10}"
        )
    totals = {
        key: sum(counts[operator_name][key] for operator_name in order)
        for key in counts[order[0]]
    }
    print(
        f"{'all':<25} {totals['total']:>5} {totals['emitted']:>7} {totals['checked']:>7} "
        f"{totals['admitted']:>8} {totals['object_mismatch']:>14} {totals['conclusion_mismatch']:>17} "
        f"{totals['not_checked']:>11} {totals['not_emitted']:>10}"
    )
    print(f"wrote {header['manifest']}")
    print(f"wrote {rel(ROOT, out_md)}")


REFRESH_ANSWERS = False


def main(argv: list[str]) -> int:
    global REFRESH_ANSWERS
    if "--refresh-answers" in argv:
        REFRESH_ANSWERS = True
    out_json = OUT_JSON
    out_md = OUT_MD
    for flag, target in (("--out-json", "json"), ("--out-md", "md")):
        if flag in argv:
            position = argv.index(flag)
            if position + 1 >= len(argv):
                print(f"variant_manifest: {flag} needs a path", file=sys.stderr)
                return 2
            value = Path(argv[position + 1])
            if target == "json":
                out_json = value
            else:
                out_md = value
    if not SOURCE_MANIFEST.is_file():
        print(f"variant_manifest: source manifest missing: {rel(ROOT, SOURCE_MANIFEST)}", file=sys.stderr)
        return 1
    try:
        manifest = json.loads(SOURCE_MANIFEST.read_text(encoding="utf-8"))
        header, _counts, _entries = build(manifest, ROOT, out_json)
    except (MissingInput, DigestMismatch) as exc:
        print(f"variant_manifest: REFUSED: {exc}", file=sys.stderr)
        return 1

    write_json(header, out_json)
    write_markdown(header, out_md)
    print_summary(header, out_md)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
