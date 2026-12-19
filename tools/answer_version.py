#!/usr/bin/env python3
"""Record a new version of an admitted answer, bound to adjudication evidence (T11.95.5).

The problem this solves: a better proof constructor can change the bytes of the
standard answer.  Byte-identity with the previously admitted certificate is a
useful regression alarm, but it must not veto a mathematically better
constructor.  The rule implemented here is:

    A new certificate version is recorded when

      1. the new standard answer has a kernel/adjudicator verdict that is bound
         to *this* answer and *this* theorem: the verdict's `theorem` is the
         final dotted component of `--task`, its `object_sha256` is the
         `--expected-object` digest, its answer digest (`answer_sha256` or
         `answer_fed_sha256`) is the sha256 of `--new-answer`, and it carries a
         `conclusion_sha256` with `status=checked`, `hyp=0`, `frees=0`,
         `axiom_mask=1,2,3`;
      2. the previous certificate exists: `--old-certificate` hashes to
         `--old-digest`;
      3. the development variant manifest declares its population identity
         (`experiment_id`) equal to `--experiment-id`, and every variant in it
         carries a checked verdict bound to its object digest under that same
         identity; and
      4. the previous certificate is preserved and recorded as superseded with
         both digests.

Evidence must be authenticated, not free text.  The preferred input is a
structured `--adjudication-record` JSON produced by the adjudicator.  A
`--transcript` is accepted only when its `===VERDICT===` line itself carries an
answer digest; a transcript without one is refused, and the caller must supply
the adjudicator's record instead.

**This tool records a version and its evidence; it does not confer admission on
its own.**  Recording a version here is not an admission decision, and an
admission must still go through the existing observation/adjudication path.  A
record written here is evidence for that path, not a substitute for it.

Nothing is deleted.  The registry is append-only, and a repeated
(supersedes, certificate) pair is refused.

Usage:
    python3 tools/answer_version.py --task T --old-digest D \
        --old-certificate OLD --new-answer F --expected-object OBJ \
        --experiment-id EID --adjudication-record REC.json \
        --variants research/experiments/xcii548/variant-manifest.json \
        --out research/axis-a/answer-versions.json [--dry-run]

    # or, if the verdict line carries answer_sha256:
    python3 tools/answer_version.py ... --transcript TR ...

Exit status: 0 on success (or a passing dry run), 2 on refusal.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

HEX64 = re.compile(r"^[0-9a-f]{64}$")
VERDICT_MARK = "===VERDICT==="
PAIR = re.compile(r"([A-Za-z0-9_]+)=(\S+)")
ACCEPTED_MASK = "1,2,3"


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
    """Parse the single ===VERDICT=== line, including its theorem/object/answer bindings.

    More than one verdict line, or a repeated field within one line, is refused
    as ambiguous rather than letting the last occurrence win.
    """
    lines = [ln.strip() for ln in text.splitlines() if VERDICT_MARK in ln]
    if not lines:
        return None
    if len(lines) != 1:
        return {"_error": "multiple-verdict-lines", "_count": len(lines)}
    raw = lines[0]
    body = raw.split(VERDICT_MARK, 1)[1]
    pairs: dict[str, str] = {}
    for key, value in PAIR.findall(body):
        if key in pairs:
            return {"_error": "duplicate-verdict-field", "_field": key}
        pairs[key] = value
    return {
        "status": pairs.get("status"),
        "theorem": pairs.get("theorem"),
        "object_sha256": pairs.get("object_sha256"),
        "answer_sha256": pairs.get("answer_sha256") or pairs.get("answer_fed_sha256"),
        "conclusion_sha256": pairs.get("conclusion_sha256") or pairs.get("conclusion"),
        "hyp": pairs.get("hyp"),
        "frees": pairs.get("frees"),
        "axiom_mask": pairs.get("axiom_mask"),
        "raw": raw,
    }


def _first(node: dict, doc: dict, names: tuple[str, ...]):
    for name in names:
        if node.get(name) is not None:
            return node.get(name)
        if doc is not node and doc.get(name) is not None:
            return doc.get(name)
    return None


def _text(value) -> str | None:
    return None if value is None else str(value)


def _mask(value) -> str | None:
    if value is None:
        return None
    if isinstance(value, (list, tuple)):
        return ",".join(str(v) for v in value)
    return str(value)


def _strict_json_loads(text: str):
    def no_duplicates(pairs: list[tuple[str, object]]) -> dict[str, object]:
        out: dict[str, object] = {}
        for key, value in pairs:
            if key in out:
                raise ValueError(f"duplicate JSON key {key!r}")
            out[key] = value
        return out

    return json.loads(text, object_pairs_hook=no_duplicates)


def parse_adjudication_record(path: Path) -> dict:
    """Normalise the adjudicator's structured record into the evidence fields we bind.

    The record may be flat or nest the verdict under `adjudication` / `verdict` /
    `record`.  Both the nested node and the envelope are searched for each field.
    """
    doc = _strict_json_loads(path.read_text(encoding="utf-8"))
    node = doc
    for key in ("adjudication", "verdict", "record"):
        inner = doc.get(key)
        if isinstance(inner, dict):
            node = inner
            break
    return {
        "status": _text(_first(node, doc, ("status", "kernel_status", "conclusion_status"))),
        "theorem": _text(_first(node, doc, ("theorem", "theorem_name"))),
        "object_sha256": _text(_first(node, doc, ("object_sha256", "verdict_object_sha256"))),
        "answer_sha256": _text(
            _first(node, doc, ("answer_sha256", "answer_fed_sha256", "new_answer_sha256"))
        ),
        "conclusion_sha256": _text(_first(node, doc, ("conclusion_sha256", "conclusion"))),
        "hyp": _text(_first(node, doc, ("hyp",))),
        "frees": _text(_first(node, doc, ("frees",))),
        "axiom_mask": _mask(_first(node, doc, ("axiom_mask",))),
        "raw": json.dumps(doc, indent=1, sort_keys=True),
    }


def manifest_experiment_id(doc: dict) -> str | None:
    value = doc.get("experiment_id")
    return value if isinstance(value, str) and value else None


def variants_checked(doc: dict, expected_experiment_id: str) -> tuple[int, int, list[str]]:
    """Return (checked, total, problems) for a manifest with per-variant rows.

    A row counts only when it belongs to the declared population identity, has a
    checked kernel verdict, and that verdict is bound to the row's object digest.
    """
    rows = doc.get("variants") or doc.get("entries") or []
    problems: list[str] = []
    checked = 0
    for row in rows:
        label = f"{row.get('operator')}/{row.get('index')}"
        if row.get("experiment_id") != expected_experiment_id:
            problems.append(f"{label}: population identity mismatch")
            continue
        if row.get("kernel_status") != "checked":
            problems.append(f"{label}: {row.get('kernel_status')}")
            continue
        ok = (
            _text(row.get("hyp")) == "0"
            and _text(row.get("frees")) == "0"
            and _mask(row.get("axiom_mask")) == ACCEPTED_MASK
            and row.get("verdict_object_sha256") == row.get("object_sha256")
        )
        if not ok:
            problems.append(f"{label}: verdict not bound to object")
            continue
        checked += 1
    return checked, len(rows), problems


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--task", required=True)
    p.add_argument("--old-digest", required=True)
    p.add_argument("--old-certificate", required=True, type=Path)
    p.add_argument("--new-answer", required=True, type=Path)
    p.add_argument("--expected-object", required=True)
    p.add_argument("--experiment-id", required=True)
    p.add_argument("--transcript", type=Path, default=None)
    p.add_argument("--adjudication-record", type=Path, default=None)
    p.add_argument("--variants", required=True, type=Path)
    p.add_argument("--out", type=Path, default=Path("research/axis-a/answer-versions.json"))
    p.add_argument("--dry-run", action="store_true")
    args = p.parse_args(argv)

    if not HEX64.match(args.old_digest):
        return refusal("--old-digest is not a 64-character lowercase hex digest")
    if not HEX64.match(args.expected_object):
        return refusal("--expected-object is not a 64-character lowercase hex digest")
    if not args.old_certificate.is_file():
        return refusal(f"old certificate is missing: {args.old_certificate}")
    old_cert_digest = sha256_file(args.old_certificate)
    if old_cert_digest != args.old_digest:
        return refusal(
            f"old certificate digest {old_cert_digest} does not match --old-digest"
        )
    if not args.new_answer.is_file():
        return refusal(f"new answer is missing: {args.new_answer}")
    if not args.variants.is_file():
        return refusal(f"variants manifest is missing: {args.variants}")
    if args.adjudication_record is None and args.transcript is None:
        return refusal(
            "no adjudication evidence: supply --adjudication-record or --transcript"
        )
    if args.adjudication_record is not None and not args.adjudication_record.is_file():
        return refusal(f"adjudication record is missing: {args.adjudication_record}")
    if args.transcript is not None and not args.transcript.is_file():
        return refusal(f"transcript is missing: {args.transcript}")

    new_digest = sha256_file(args.new_answer)
    if new_digest == args.old_digest:
        return refusal("the new answer is byte-identical to the old one; nothing to version")

    try:
        manifest = _strict_json_loads(args.variants.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        return refusal(f"variants manifest is unreadable or ambiguous: {exc}")
    if not isinstance(manifest, dict):
        return refusal("the variants manifest is not a JSON object")
    manifest_id = manifest_experiment_id(manifest)
    if manifest_id is None:
        return refusal(
            "the variants manifest has no experiment_id (population identity missing)"
        )
    if args.experiment_id != manifest_id:
        return refusal(
            f"--experiment-id {args.experiment_id} does not match manifest "
            f"experiment_id {manifest_id}"
        )

    if args.adjudication_record is not None:
        try:
            evidence = parse_adjudication_record(args.adjudication_record)
        except (OSError, ValueError) as exc:
            return refusal(f"adjudication record is unreadable or ambiguous: {exc}")
        source = "adjudication-record"
    else:
        evidence = parse_verdict(args.transcript.read_text(encoding="utf-8", errors="replace"))
        source = "transcript"
        if evidence is None:
            return refusal("the transcript carries no ===VERDICT=== line")
        if evidence.get("_error") == "multiple-verdict-lines":
            return refusal(
                "the transcript carries %s ===VERDICT=== lines (multiple-verdict-lines); "
                "a single unambiguous verdict is required" % evidence.get("_count")
            )
        if evidence.get("_error") == "duplicate-verdict-field":
            return refusal(
                "the verdict line repeats field %r (duplicate-verdict-field)"
                % evidence.get("_field")
            )

    if evidence.get("answer_sha256") is None:
        if source == "transcript":
            return refusal(
                "the transcript has no answer digest; supply --adjudication-record "
                "produced by the adjudicator"
            )
        return refusal("the adjudication record has no answer digest")

    expected_theorem = args.task.rsplit(".", 1)[-1]
    if evidence.get("theorem") != expected_theorem:
        return refusal(
            f"theorem {evidence.get('theorem')!r} does not match task component "
            f"{expected_theorem!r}"
        )
    if evidence.get("object_sha256") != args.expected_object:
        return refusal(
            f"object {evidence.get('object_sha256')!r} does not match "
            f"--expected-object {args.expected_object!r}"
        )
    if evidence.get("answer_sha256") != new_digest:
        return refusal("answer digest does not match sha256(--new-answer)")
    if evidence.get("conclusion_sha256") is None:
        return refusal("adjudication evidence has no conclusion_sha256")
    if evidence.get("status") != "checked":
        return refusal(f"kernel status is {evidence.get('status')!r}, not 'checked'")
    if (
        evidence.get("hyp"),
        evidence.get("frees"),
        evidence.get("axiom_mask"),
    ) != ("0", "0", ACCEPTED_MASK):
        return refusal(
            "verdict is not hyp=0 frees=0 axiom_mask=1,2,3 "
            f"(got hyp={evidence.get('hyp')} frees={evidence.get('frees')} "
            f"mask={evidence.get('axiom_mask')})"
        )

    checked, total, problems = variants_checked(manifest, manifest_id)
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
        "expected_object_sha256": args.expected_object,
        "experiment_id": manifest_id,
        "old_certificate_sha256": old_cert_digest,
        "evidence_source": source,
        "verdict": evidence,
        "variants_checked": checked,
        "variants_total": total,
        "transcript_sha256": sha256_file(args.transcript) if args.transcript else None,
        "adjudication_record_sha256": (
            sha256_file(args.adjudication_record) if args.adjudication_record else None
        ),
        "claim": f"{args.task}:certificate-v{number}",
        "admission": (
            "recorded evidence only; this record does not confer admission and must "
            "still pass the observation/adjudication path"
        ),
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
