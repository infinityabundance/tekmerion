#!/usr/bin/env python3
"""Select 12 sealed-pilot targets from the Axis A ledger (XCII.218 / T11.42.3).

The pilot needs targets that nobody on the team has read.  Local evidence cannot
prove that no one has read a routine, so this tool only narrows the pool: it
excludes the ops Tekmerion has already worked on and every op the receipts name,
then picks a deterministic cross-architecture sample from what remains.

Inputs
------
* ``research/axis-a/coverage.csv`` -- the 898-row Axis A ledger
  (``task,arch,op,family,status,solver,provenance,construction``).
* ``research/receipts/`` -- the receipts are used, as text only, to derive the
  "touched" op set and a per-op receipt-mention count.  Only *freeze-epoch*
  evidence is used: a receipt whose XCII number is ``>= 218`` is excluded from
  both derivations, because the selection was frozen at XCII.218 and later
  records (the strata pre-registration, the engine freeze, the selection
  receipt itself, and any future ``xcii2xx`` record that merely names a sealed
  target) describe the frozen selection rather than prior reading.  Files under
  ``research/sealed/`` (``targets.json``, ``strata.json``, ``frozen.json``,
  ``queries.json``, ``STRATA.md``, ``SELECTION.md``) are never evidence and are
  excluded too.  Receipts without an XCII number are historical and kept.
* ``.bench/s2n-bignum/`` -- the local upstream tree.  A target is admissible only
  if its object (``<arch>/**/<basename>.o``) exists locally.  The upstream
  ``<arch>/proofs/<basename>.ml`` is hashed if present; its content is never
  inspected.

Stable recheck
--------------
Because the manifest stores ``touched_ops`` and the per-target
``receipt_mentions``, the frozen selection can be audited without re-deriving
its evidence from the live tree.  ``--recheck`` reads the recorded
``touched_ops`` from the manifest, re-runs the deterministic selection with
that recorded set and the freeze-epoch receipt ordering, and fails if the
resulting target list differs from the recorded ``targets``.  Later receipts
are reported as *ignored contamination*, never applied, so a new record cannot
move the selection.

``--receipts DIR`` overrides the receipts root (default ``research/receipts``).
In generation mode the cutoff is still applied; in ``--recheck`` mode ``DIR`` is
only used for the contamination report, while the re-selection always uses the
repository's freeze-epoch receipts.  This override exists for testability.

Selection rule
--------------
A row is a *candidate* when

    status != "official_accepted"
      and op not in touched_ops
      and a local object exists.

Then choose 6 ARM + 6 x86 with at least 6 distinct ops and no two rows sharing
an (op, family) pair.  Groups are ordered by

    (group has no canonical task, receipt_mentions(op), op, family)

where *canonical* means the task suffix does not start with ``LOCAL_`` and does
not contain ``_UNOPT_``.  Within a group and architecture the first row is chosen
by ``(not canonical, task)``.  The chosen rows are emitted sorted by task id.

Output
------
``research/sealed/targets.json`` (or ``--out``).  The file is byte-identical
across runs: every list is sorted and no timestamp is written.

Exit status is non-zero if a 6/6 selection cannot be made, so a shrunken pool is
reported rather than silently widened.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import re
import sys
from collections import defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
COVERAGE = REPO / "research/axis-a/coverage.csv"
RECEIPTS = REPO / "research/receipts"
SEALED_DIR = REPO / "research/sealed"
OBJECT_ROOT = REPO / ".bench/s2n-bignum"
DEFAULT_OUT = REPO / "research/sealed/targets.json"
# XCII.321: freeze-epoch selection inputs.  The pilot was frozen at XCII.218;
# the live ledger and receipts are allowed to move afterwards (later admissions,
# later receipt appends), so the selection reads the frozen ledger snapshot and
# the frozen derived touched/mention evidence.  Both files are committed and
# documented; their absence falls back to the live inputs.
FREEZE_COVERAGE = SEALED_DIR / "coverage-at-freeze.csv"
FREEZE_EVIDENCE = SEALED_DIR / "freeze-epoch-evidence.json"

# The selection was frozen at XCII.218.  Any receipt numbered at or after the
# freeze is a *record of the frozen selection* or a later development, not
# evidence about what was unread at selection time.  Excluding them keeps the
# touched set and the receipt-mention ordering invariant to Tekmerion's own
# later records (XCII.218 selection, XCII.227 strata, XCII.228 freeze,
# XCII.229 certificate, and any future ``xcii2xx`` record).  The literal
# selection receipt is kept as an explicit guard in case the numbering changes.
FREEZE_NUMBER = 218
SELECTION_RECEIPT = "research/receipts/xcii218-sealed-targets.md"
XCII_NUMBER = re.compile(r"^xcii(\d+)-")

N_PER_ARCH = 6
MIN_DISTINCT_OPS = 6

ALNUM_TOKEN = re.compile(r"[A-Za-z0-9]+")
IDENT_TOKEN = re.compile(r"[A-Za-z0-9_]+")
TASK_REF = re.compile(r"(?:arm|x86)\.[A-Za-z0-9_]+\.[A-Za-z0-9_]+")


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def load_rows() -> list[dict[str, str]]:
    with open(COVERAGE, newline="", encoding="utf-8") as handle:
        return list(csv.DictReader(handle))


def load_frozen_rows() -> list[dict[str, str]] | None:
    """The freeze-epoch coverage ledger, when the committed snapshot exists."""
    if not FREEZE_COVERAGE.is_file():
        return None
    with open(FREEZE_COVERAGE, newline="", encoding="utf-8") as handle:
        return list(csv.DictReader(handle))


def load_frozen_evidence() -> dict[str, object] | None:
    """The freeze-epoch touched/mention evidence, when committed."""
    if not FREEZE_EVIDENCE.is_file():
        return None
    with open(FREEZE_EVIDENCE, encoding="utf-8") as handle:
        return json.load(handle)


def display_path(path: Path) -> str:
    try:
        return path.relative_to(REPO).as_posix()
    except ValueError:
        return path.as_posix()


def receipt_is_excluded(path: Path, apply_cutoff: bool) -> bool:
    """True when ``path`` must not count as prior-work evidence.

    ``research/sealed/**`` is never evidence.  The selection receipt is never
    evidence.  With ``apply_cutoff`` (the default) every XCII record numbered at
    or after the XCII.218 freeze is excluded as well.  ``apply_cutoff=False``
    reproduces the old naive rule and is used only for the ``--recheck``
    contamination report.
    """
    try:
        path.resolve().relative_to(SEALED_DIR.resolve())
        return True
    except ValueError:
        pass
    try:
        rel = path.relative_to(REPO).as_posix()
    except ValueError:
        rel = None
    if rel == SELECTION_RECEIPT:
        return True
    if apply_cutoff:
        match = XCII_NUMBER.match(path.name)
        if match and int(match.group(1)) >= FREEZE_NUMBER:
            return True
    return False


def load_receipts(
    receipts_root: Path = RECEIPTS, apply_cutoff: bool = True
) -> list[dict[str, object]]:
    """Read every non-excluded receipt as text; keep token sets, never prose."""
    receipts = []
    paths = sorted(p for p in receipts_root.rglob("*") if p.is_file())
    for path in paths:
        if receipt_is_excluded(path, apply_cutoff):
            continue
        try:
            text = path.read_text(encoding="utf-8", errors="ignore")
        except OSError:
            continue
        alnum = {token.lower() for token in ALNUM_TOKEN.findall(text)}
        ident = {token.lower() for token in IDENT_TOKEN.findall(text)}
        name_alnum = {token.lower() for token in ALNUM_TOKEN.findall(path.name)}
        name_ident = {token.lower() for token in IDENT_TOKEN.findall(path.name)}
        receipts.append(
            {
                "path": display_path(path),
                "alnum": alnum,
                "ident": ident,
                "name_alnum": name_alnum,
                "name_ident": name_ident,
                "task_refs": set(TASK_REF.findall(text)),
            }
        )
    return receipts


def derive_touched(rows: list[dict[str, str]], receipts: list[dict[str, object]]) -> set[str]:
    """The ops Tekmerion has already worked on, derived from the repository.

    Four sources, all deterministic:

    1. a coverage row with any of ``solver``/``provenance``/``construction`` set
       (these are the 253 retrospective answers);
    2. a coverage task id that appears in a receipt;
    3. a coverage object basename that appears as a whole identifier token in a
       receipt (``bignum_add`` matches ``bignum_add.ml`` but not ``bignum_add_p256``
       because ``_`` is part of the identifier);
    4. an op token that appears as a whole identifier token in a receipt filename
       (e.g. ``xcii18-official-eval-amontmul.csv`` names ``amontmul``).
    """
    content_ident: set[str] = set()
    name_ident: set[str] = set()
    referenced_tasks: set[str] = set()
    for receipt in receipts:
        content_ident |= receipt["ident"]  # type: ignore[operator]
        name_ident |= receipt["name_ident"]  # type: ignore[operator]
        referenced_tasks |= receipt["task_refs"]  # type: ignore[operator]

    touched: set[str] = set()
    base_to_ops: dict[str, set[str]] = defaultdict(set)
    for row in rows:
        op = row["op"]
        if row["solver"] or row["provenance"] or row["construction"]:
            touched.add(op)
        if row["task"] in referenced_tasks:
            touched.add(op)
        base_to_ops[row["task"].split(".")[1]].add(op)

    for base, ops in base_to_ops.items():
        if base.lower() in content_ident:
            touched |= ops

    for op in {row["op"] for row in rows}:
        if op.lower() in name_ident:
            touched.add(op)

    return touched


def receipt_mentions(op: str, receipts: list[dict[str, object]]) -> int:
    """Number of receipt files naming ``op`` as an alphanumeric token.

    ``_`` is a boundary here, so ``bignum_inv_p256`` counts as a mention of
    ``inv``.  This is an ordering preference only; it is never used to admit or
    reject a row.
    """
    needle = op.lower()
    count = 0
    for receipt in receipts:
        if (
            needle in receipt["alnum"]  # type: ignore[operator]
            or needle in receipt["name_alnum"]  # type: ignore[operator]
        ):
            count += 1
    return count


def is_canonical(row: dict[str, str]) -> bool:
    suffix = row["task"].split(".")[2]
    return not (suffix.startswith("LOCAL_") or "_UNOPT_" in suffix)


def resolve_object(arch: str, base: str) -> Path | None:
    """Pick the local object deterministically (prefer the non-``unopt`` copy)."""
    hits = sorted(
        (OBJECT_ROOT / arch).glob(f"**/{base}.o"),
        key=lambda p: (p.as_posix().count("/unopt/"), len(p.as_posix()), p.as_posix()),
    )
    return hits[0] if hits else None


def resolve_spec(arch: str, base: str) -> Path | None:
    direct = OBJECT_ROOT / arch / "proofs" / f"{base}.ml"
    if direct.is_file():
        return direct
    hits = sorted((OBJECT_ROOT / arch / "proofs").glob(f"**/{base}.ml"))
    return hits[0] if hits else None


def rel(path: Path | None) -> str | None:
    return path.relative_to(REPO).as_posix() if path is not None else None


def select(
    rows: list[dict[str, str]],
    touched: set[str],
    receipts: list[dict[str, object]],
    op_mentions: dict[str, int] | None = None,
) -> tuple[list[dict[str, object]], list[dict[str, object]], int, int, int]:
    candidates: list[dict[str, object]] = []
    for row in rows:
        if row["status"] == "official_accepted":
            continue
        if row["op"] in touched:
            continue
        base = row["task"].split(".")[1]
        obj = resolve_object(row["arch"], base)
        if obj is None:
            continue
        spec = resolve_spec(row["arch"], base)
        candidates.append(
            {
                "task": row["task"],
                "arch": row["arch"],
                "op": row["op"],
                "family": row["family"],
                "object": obj,
                "spec": spec,
                "canonical": is_canonical(row),
            }
        )

    groups: dict[tuple[str, str], dict[str, list[dict[str, object]]]] = defaultdict(
        lambda: {"arm": [], "x86": []}
    )
    for candidate in candidates:
        groups[(str(candidate["op"]), str(candidate["family"]))][str(candidate["arch"])].append(
            candidate
        )
    for group in groups.values():
        for arch in ("arm", "x86"):
            group[arch].sort(key=lambda c: (not bool(c["canonical"]), str(c["task"])))

    def group_is_canonical(key: tuple[str, str]) -> bool:
        return any(bool(c["canonical"]) for arch in ("arm", "x86") for c in groups[key][arch])

    def mentions(op: str) -> int:
        if op_mentions is not None:
            return int(op_mentions.get(op, 0))
        return receipt_mentions(op, receipts)

    order = sorted(
        groups,
        key=lambda key: (
            not group_is_canonical(key),
            mentions(key[0]),
            key[0],
            key[1],
        ),
    )

    selected_arm: list[dict[str, object]] = []
    selected_x86: list[dict[str, object]] = []
    for key in order:
        if len(selected_arm) == N_PER_ARCH and len(selected_x86) == N_PER_ARCH:
            break
        can_arm = len(selected_arm) < N_PER_ARCH and bool(groups[key]["arm"])
        can_x86 = len(selected_x86) < N_PER_ARCH and bool(groups[key]["x86"])
        if not can_arm and not can_x86:
            continue
        if can_arm and can_x86:
            pick = "arm" if len(selected_arm) <= len(selected_x86) else "x86"
        elif can_arm:
            pick = "arm"
        else:
            pick = "x86"
        (selected_arm if pick == "arm" else selected_x86).append(groups[key][pick][0])

    selected = sorted(selected_arm + selected_x86, key=lambda c: str(c["task"]))
    candidate_count = len(candidates)
    candidate_arm = sum(1 for c in candidates if c["arch"] == "arm")
    candidate_x86 = candidate_count - candidate_arm
    return selected, candidates, candidate_count, candidate_arm, candidate_x86


def build_manifest(
    selected: list[dict[str, object]],
    candidates: list[dict[str, object]],
    touched: set[str],
    candidate_count: int,
    candidate_arm: int,
    candidate_x86: int,
    receipts: list[dict[str, object]],
    op_mentions: dict[str, int] | None = None,
) -> dict[str, object]:
    selected_tasks = {str(c["task"]) for c in selected}
    selected_keys = {(str(c["op"]), str(c["family"])) for c in selected}

    def mentions(op: str) -> int:
        if op_mentions is not None:
            return int(op_mentions.get(op, 0))
        return receipt_mentions(op, receipts)

    targets = []
    for candidate in selected:
        obj = candidate["object"]
        spec = candidate["spec"]
        assert isinstance(obj, Path)
        assert spec is None or isinstance(spec, Path)
        targets.append(
            {
                "task": candidate["task"],
                "arch": candidate["arch"],
                "op": candidate["op"],
                "family": candidate["family"],
                "object": rel(obj),
                "object_sha256": sha256_file(obj),
                "spec": rel(spec),
                "spec_sha256": sha256_file(spec) if spec is not None else None,
                "receipt_mentions": mentions(str(candidate["op"])),
                "excluded_reason": None,
            }
        )

    exclusions = []
    for candidate in sorted(candidates, key=lambda c: str(c["task"])):
        if str(candidate["task"]) in selected_tasks:
            continue
        key = (str(candidate["op"]), str(candidate["family"]))
        exclusions.append(
            {
                "task": candidate["task"],
                "arch": candidate["arch"],
                "op": candidate["op"],
                "family": candidate["family"],
                "excluded_reason": (
                    "duplicate_op_family" if key in selected_keys else "arch_quota_full"
                ),
            }
        )

    return {
        "generated_by": "tools/select_sealed_targets.py",
        "selection_rule": {
            "source": "research/axis-a/coverage.csv",
            "object_root": ".bench/s2n-bignum",
            "candidate": "status != 'official_accepted' AND op not in touched_ops AND local object exists",
            "per_arch": {"arm": N_PER_ARCH, "x86": N_PER_ARCH},
            "min_distinct_ops": MIN_DISTINCT_OPS,
            "unique_op_family": True,
            "preference": "group has a canonical task; then fewer receipt_mentions(op); then op; then family",
            "within_group": "first by (not canonical, task id)",
            "ordering": "targets sorted by task id",
            "touched_ops_rule": (
                "coverage rows with non-empty solver/provenance/construction, "
                "plus ops whose exact task id or object basename appears in research/receipts "
                "(excluding research/receipts/xcii218-sealed-targets.md, the selection record itself), "
                "plus ops whose token appears in a receipt filename"
            ),
            "receipt_mentions_rule": (
                "number of receipt files naming op as an alphanumeric token (case-insensitive); "
                "ordering preference only"
            ),
        },
        "touched_ops": sorted(touched),
        "candidate_count": candidate_count,
        "candidate_by_arch": {"arm": candidate_arm, "x86": candidate_x86},
        "targets": targets,
        "exclusions": exclusions,
    }


def recheck(args: argparse.Namespace) -> int:
    """Audit the frozen manifest against the *recorded* evidence.

    The touched-op set is read from the manifest (`touched_ops`), never
    re-derived from the live receipt tree.  The selection is re-run with that
    recorded set and the freeze-epoch receipt ordering and must reproduce the
    recorded target list exactly.  Receipts in ``--receipts`` are read with the
    old naive rule only to *report* contamination that is ignored.
    """
    manifest_path = args.manifest
    try:
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        print(f"select_sealed_targets: cannot read {manifest_path}: {exc}", file=sys.stderr)
        return 2

    recorded_touched = {str(op) for op in manifest.get("touched_ops", [])}
    recorded_targets = manifest.get("targets", [])
    if not isinstance(recorded_targets, list):
        print("select_sealed_targets: manifest targets is not a list", file=sys.stderr)
        return 2
    recorded_tasks = [str(target["task"]) for target in recorded_targets]

    frozen_rows = load_frozen_rows()
    rows = frozen_rows if frozen_rows is not None else load_rows()
    frozen_evidence = load_frozen_evidence()
    frozen_mentions = (
        {str(op): int(count) for op, count in dict(frozen_evidence.get("op_mentions", {})).items()}
        if frozen_evidence is not None
        else None
    )
    # Stable ordering evidence: the repository's freeze-epoch receipts.  The
    # caller's --receipts root is deliberately not used here, so a later record
    # cannot reorder the selection.
    evidence_receipts = load_receipts(RECEIPTS, apply_cutoff=True)
    selected, _candidates, _cc, _ca, _cx = select(
        rows, recorded_touched, evidence_receipts, frozen_mentions
    )
    recomputed_tasks = [str(candidate["task"]) for candidate in selected]

    print(
        f"recheck: recorded touched ops {len(recorded_touched)} "
        f"(from {display_path(manifest_path)})"
    )

    # Report what a naive live derivation would have added.  This is
    # informational: the recorded set is authoritative.
    probe_receipts = load_receipts(args.receipts, apply_cutoff=False)
    naive_touched = derive_touched(rows, probe_receipts)
    ignored = sorted(naive_touched - recorded_touched)
    if ignored:
        print(
            f"recheck: live receipts under {display_path(args.receipts)} would add "
            f"{len(ignored)} touched op(s), ignored: {', '.join(ignored)}"
        )
    else:
        print(
            f"recheck: live receipts under {display_path(args.receipts)} add no touched ops"
        )

    if recomputed_tasks != recorded_tasks:
        print("select_sealed_targets: recheck FAILED: selection changed", file=sys.stderr)
        recorded_set = set(recorded_tasks)
        recomputed_set = set(recomputed_tasks)
        for task in sorted(recorded_set - recomputed_set):
            print(f"  missing {task}", file=sys.stderr)
        for task in sorted(recomputed_set - recorded_set):
            print(f"  added   {task}", file=sys.stderr)
        return 1

    arm = sum(1 for candidate in selected if candidate["arch"] == "arm")
    x86 = len(selected) - arm
    ops = {str(candidate["op"]) for candidate in selected}
    families = {(str(candidate["op"]), str(candidate["family"])) for candidate in selected}
    if arm != N_PER_ARCH or x86 != N_PER_ARCH or len(ops) < MIN_DISTINCT_OPS:
        print("select_sealed_targets: recheck FAILED: quota or op-diversity", file=sys.stderr)
        return 1
    if len(families) != len(selected):
        print("select_sealed_targets: recheck FAILED: duplicate (op, family)", file=sys.stderr)
        return 1

    print(
        f"recheck: selection unchanged: {len(selected)} targets "
        f"({arm} arm + {x86} x86, {len(ops)} distinct ops)"
    )
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--out",
        type=Path,
        default=DEFAULT_OUT,
        help=f"manifest path written in generation mode (default: {DEFAULT_OUT.relative_to(REPO)})",
    )
    parser.add_argument(
        "--manifest",
        type=Path,
        default=DEFAULT_OUT,
        help=f"manifest audited by --recheck (default: {DEFAULT_OUT.relative_to(REPO)})",
    )
    parser.add_argument(
        "--receipts",
        type=Path,
        default=RECEIPTS,
        help=f"receipts root (default: {RECEIPTS.relative_to(REPO)}); override for tests",
    )
    parser.add_argument(
        "--recheck",
        action="store_true",
        help="verify the recorded selection against the recorded touched set; write nothing",
    )
    args = parser.parse_args(argv)

    if args.recheck:
        return recheck(args)

    frozen_rows = load_frozen_rows()
    frozen_evidence = load_frozen_evidence()
    rows = frozen_rows if frozen_rows is not None else load_rows()
    receipts = load_receipts(args.receipts, apply_cutoff=True)
    if frozen_evidence is not None:
        touched = {str(op) for op in frozen_evidence.get("touched_ops", [])}
        op_mentions = {
            str(op): int(count)
            for op, count in dict(frozen_evidence.get("op_mentions", {})).items()
        }
    else:
        touched = derive_touched(rows, receipts)
        op_mentions = None

    selected, candidates, candidate_count, candidate_arm, candidate_x86 = select(
        rows, touched, receipts, op_mentions
    )

    arm = sum(1 for c in selected if c["arch"] == "arm")
    x86 = len(selected) - arm
    ops = {str(c["op"]) for c in selected}
    families = {(str(c["op"]), str(c["family"])) for c in selected}

    if len(selected) != 2 * N_PER_ARCH or arm != N_PER_ARCH or x86 != N_PER_ARCH:
        print(
            f"select_sealed_targets: only {len(selected)} targets "
            f"(arm={arm}, x86={x86}); need {N_PER_ARCH}+{N_PER_ARCH}",
            file=sys.stderr,
        )
        return 2
    if len(ops) < MIN_DISTINCT_OPS:
        print(
            f"select_sealed_targets: only {len(ops)} distinct ops; "
            f"need at least {MIN_DISTINCT_OPS}",
            file=sys.stderr,
        )
        return 2
    if len(families) != len(selected):
        print("select_sealed_targets: duplicate (op, family) pair", file=sys.stderr)
        return 2

    manifest = build_manifest(
        selected, candidates, touched, candidate_count, candidate_arm, candidate_x86, receipts,
        op_mentions,
    )
    text = json.dumps(manifest, indent=2, sort_keys=True, ensure_ascii=True) + "\n"

    out = args.out
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(text, encoding="utf-8")

    print(
        f"selected {len(selected)} targets ({arm} arm + {x86} x86, "
        f"{len(ops)} distinct ops)"
    )
    print(
        f"candidates {candidate_count} (arm {candidate_arm}, x86 {candidate_x86}); "
        f"touched ops {len(touched)}"
    )
    print(f"manifest {out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
