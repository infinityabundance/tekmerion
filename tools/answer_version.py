#!/usr/bin/env python3
"""Record a new version of an admitted answer (T11.94.1).

The problem this solves: a better proof constructor can change the bytes of the
standard answer.  Byte-identity with the previously admitted certificate is a
useful regression alarm, but it must not veto a mathematically better
constructor.  The rule implemented here is:

    A new certificate version is admissible when

      1. the new standard answer has a kernel verdict
         (`status=checked`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3`);
      2. every development variant in the supplied manifest still carries its
         own checked verdict bound to its object digest; and
      3. the previous certificate is preserved and recorded as superseded with
         both digests.

Nothing is deleted.  The registry is append-only, and a repeated
(supersedes, certificate) pair is refused.

Usage:
    python3 tools/answer_version.py --task T --old-digest D --new-answer F \
        --transcript TR --variants research/experiments/xcii533/variant-manifest.json \
        --out research/axis-a/answer-versions.json [--dry-run]

Exit status: 0 on success (or a passing dry run), 2 on refusal.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

VERDICT = re.compile(
    r"===VERDICT=== status=(?P<status>\w+)"
    r"(?:.*?conclusion_sha256=(?P<conclusion>[0-9a-f]{64}))?"
    r".*?hyp=(?P<hyp>\d+).*?frees=(?P<frees>\d+).*?axiom_mask=(?P<mask>[0-9,]+)"
)
HEX64 = re.compile(r"^[0-9a-f]{64}$")


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def refusal(message: str) -> int:
    print(f"answer_version: REFUSED: {message}", file=sys.stderr)
    return 2


def parse_verdict(text: str) -> dict | None:
    matches = list(VERDICT.finditer(text))
    if not matches:
        return None
    m = matches[-1]
    return {
        "status": m.group("status"),
        "conclusion_sha256": m.group("conclusion"),
        "hyp": m.group("hyp"),
        "frees": m.group("frees"),
        "axiom_mask": m.group("mask"),
    }


def variants_checked(path: Path) -> tuple[int, int, list[str]]:
    """Return (checked, total, problems) for a manifest with per-variant rows."""
    doc = json.loads(path.read_text(encoding="utf-8"))
    rows = doc.get("variants") or doc.get("entries") or []
    problems: list[str] = []
    checked = 0
    for row in rows:
        if row.get("kernel_status") != "checked":
            problems.append(f"{row.get('operator')}/{row.get('index')}: {row.get('kernel_status')}")
            continue
        ok = (
            row.get("hyp") == "0"
            and row.get("frees") == "0"
            and row.get("axiom_mask") == "1,2,3"
            and row.get("verdict_object_sha256") == row.get("object_sha256")
        )
        if not ok:
            problems.append(
                f"{row.get('operator')}/{row.get('index')}: verdict not bound to object"
            )
            continue
        checked += 1
    return checked, len(rows), problems


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--task", required=True)
    p.add_argument("--old-digest", required=True)
    p.add_argument("--new-answer", required=True, type=Path)
    p.add_argument("--transcript", required=True, type=Path)
    p.add_argument("--variants", required=True, type=Path)
    p.add_argument("--out", type=Path, default=Path("research/axis-a/answer-versions.json"))
    p.add_argument("--dry-run", action="store_true")
    args = p.parse_args(argv)

    if not HEX64.match(args.old_digest):
        return refusal("--old-digest is not a 64-character lowercase hex digest")
    if not args.new_answer.is_file():
        return refusal(f"new answer is missing: {args.new_answer}")
    if not args.transcript.is_file():
        return refusal(f"transcript is missing: {args.transcript}")

    new_digest = sha256_file(args.new_answer)
    if new_digest == args.old_digest:
        return refusal("the new answer is byte-identical to the old one; nothing to version")

    verdict = parse_verdict(args.transcript.read_text(encoding="utf-8", errors="replace"))
    if verdict is None:
        return refusal("the transcript carries no ===VERDICT=== line")
    if verdict["status"] != "checked":
        return refusal(f"kernel status is {verdict['status']!r}, not 'checked'")
    if (verdict["hyp"], verdict["frees"], verdict["axiom_mask"]) != ("0", "0", "1,2,3"):
        return refusal(
            "verdict is not hyp=0 frees=0 axiom_mask=1,2,3 "
            f"(got hyp={verdict['hyp']} frees={verdict['frees']} mask={verdict['axiom_mask']})"
        )

    checked, total, problems = variants_checked(args.variants)
    if problems:
        shown = "; ".join(problems[:5])
        return refusal(f"{len(problems)} development variants are not individually checked: {shown}")
    if total == 0:
        return refusal("the variant manifest has no rows")

    registry = {"schema": "tekmerion.answer-versions/1", "versions": []}
    if args.out.exists():
        registry = json.loads(args.out.read_text(encoding="utf-8"))
        registry.setdefault("versions", [])

    key = (args.task, args.old_digest, new_digest)
    for row in registry["versions"]:
        if (row.get("task"), row.get("supersedes"), row.get("certificate")) == key:
            return refusal("this exact version is already recorded")

    number = 1 + max(
        [row.get("version", 0) for row in registry["versions"] if row.get("task") == args.task]
        or [0]
    )
    record = {
        "task": args.task,
        "version": number,
        "supersedes": args.old_digest,
        "certificate": new_digest,
        "bytes": args.new_answer.stat().st_size,
        "verdict": verdict,
        "variants_checked": checked,
        "variants_total": total,
        "transcript_sha256": sha256_file(args.transcript),
        "claim": f"{args.task}:certificate-v{number}",
    }

    print(json.dumps(record, indent=1))
    if args.dry_run:
        print("answer_version: DRY RUN — nothing written")
        return 0

    registry["versions"].append(record)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(registry, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(f"answer_version: wrote {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
