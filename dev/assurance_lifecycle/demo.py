#!/usr/bin/env python3
"""End-to-end demonstration of the development-only assurance lifecycle.

It admits three evidence records, modifies the bytes of the root artefact,
shows that exactly the dependent cone is invalidated while the independent
control is preserved, restores assurance with newly checked and admitted
evidence in dependency order, and prints the reconstructed audit trail.

The script exits non-zero if any invariant is violated.  It performs no proof
checking and calls no kernel; it records and enforces evidence state.
"""

from __future__ import annotations

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import lifecycle as lc  # noqa: E402


def T(second: int) -> str:
    """A caller-supplied logical timestamp; no wall clock is read."""
    return f"2026-12-11T00:00:{second:02d}Z"


def dg(text: str) -> str:
    return lc.digest_text(text)


def record(**kwargs) -> dict:
    return lc.make_record(
        statement_digest=dg(kwargs["statement"]),
        object_digest=dg(kwargs["obj"]),
        certificate_digest=dg(kwargs["cert"]),
        semantics=kwargs.get("semantics", "isa-v1"),
        checker=kwargs.get("checker", "checker-1"),
        assumptions=kwargs.get("assumptions", ()),
        defeaters=kwargs.get("defeaters", ()),
        dependencies=kwargs.get("dependencies", ()),
        declared_status=kwargs.get("declared_status", lc.STATE_CONSTRUCTED),
        supersedes=kwargs.get("supersedes"),
        artifact=kwargs.get("artifact"),
        created_at=kwargs["created_at"],
        note=kwargs.get("note", ""),
    )


def short(record_id: str | None) -> str:
    if record_id is None:
        return "-"
    return record_id[:12]


def require(condition: bool, message: str) -> None:
    if not condition:
        print(f"INVARIANT VIOLATED: {message}", file=sys.stderr)
        raise SystemExit(1)


def admit(life: lc.Lifecycle, body: dict, at: str) -> str:
    record_id = life.register(body)
    life.check(record_id, lc.verdict_for(body), at)
    life.admit(record_id, lc.admission_for(body), at)
    return record_id


def main() -> int:
    life = lc.Lifecycle()

    # --- admit evidence ---------------------------------------------------
    root_body = record(
        statement="add-correctness",
        obj="add-machine-code-v1",
        cert="add-certificate-v1",
        assumptions=("isa-arm-v1",),
        created_at=T(1),
    )
    root = admit(life, root_body, T(2))

    composed_body = record(
        statement="add-composition",
        obj="composition-v1",
        cert="composition-cert-v1",
        dependencies=(root,),
        created_at=T(3),
    )
    composed = admit(life, composed_body, T(4))

    control_body = record(
        statement="independent-property",
        obj="independent-object",
        cert="independent-cert",
        semantics="isa-other",
        checker="checker-other",
        created_at=T(5),
    )
    control = admit(life, control_body, T(6))

    require(life.is_valid(root), "root evidence is not admitted")
    require(life.is_valid(composed), "composed evidence is not admitted")
    require(life.is_valid(control), "control evidence is not admitted")
    require(
        set(life.valid_records()) == {root, composed, control},
        "initial valid set is wrong",
    )

    print("=== admitted evidence ===")
    for row in life.audit_rows():
        print(
            f"  {short(row['record'])}  state={row['state']:<12} "
            f"obligation={short(row['obligation'])} object={short(row['object'])}"
        )
    order = [node for node in life.topological_order() if not node.startswith("assumption:")]
    print(f"  topological order (records): {[short(node) for node in order]}")
    print()

    # --- modify the root artefact ----------------------------------------
    before_seq = life.events()[-1]["seq"]
    result = life.invalidate_change(
        "artifact",
        dg("add-machine-code-v1"),
        T(10),
        reason="root machine-code bytes modified",
    )
    print("=== after modifying the root artefact bytes ===")
    print(f"  direct invalidation:     {[short(r) for r in result['direct']]}")
    print(f"  transitive invalidation: {[short(r) for r in result['transitive']]}")
    print(f"  preserved:               {[short(r) for r in result['preserved']]}")

    require(set(result["affected"]) == {root, composed}, "wrong invalidation cone")
    require(control in result["preserved"], "control was not preserved")
    require(not life.is_valid(root), "root is still reported valid")
    require(not life.is_valid(composed), "composed evidence is still reported valid")
    require(life.is_valid(control), "unaffected control was invalidated")
    require(root not in life.valid_records(), "stale root is in the valid set")
    require(composed not in life.valid_records(), "stale composed is in the valid set")
    require(
        set(life.dirty_obligations()) == {dg("add-correctness"), dg("add-composition")},
        "wrong dirty obligation set",
    )
    require(
        dg("independent-property") not in life.dirty_obligations(),
        "unaffected obligation was dirtied",
    )
    require(life.stale_records() == sorted([root, composed]), "wrong stale set")
    require(life.why(root)[0]["cause"] == lc.CAUSE_MODIFIED_BYTES, "root cause is wrong")
    require(
        life.why(composed)[0]["cause"] == lc.CAUSE_TRANSITIVE_INVALIDATION,
        "composed cause is wrong",
    )

    print("  audit reasons:")
    for record_id in (root, composed):
        for reason in life.why(record_id):
            print(
                f"    {short(record_id)} seq={reason['seq']} kind={reason['kind']} "
                f"cause={reason['cause']} reason={reason['reason']!r}"
            )

    # --- stale evidence cannot be re-admitted ----------------------------
    stale_refused = False
    try:
        life.admit(root, lc.admission_for(root_body), T(11))
    except lc.LifecycleError as exc:
        stale_refused = exc.cause == lc.CAUSE_STALE_EVIDENCE
        print(f"  old evidence re-admission refused: {exc.code} ({exc.cause})")
    require(stale_refused, "old evidence was not refused as stale")
    require(not life.is_valid(root), "old evidence became valid after refusal")
    print()

    # --- restore the root with new evidence ------------------------------
    new_root_body = record(
        statement="add-correctness",
        obj="add-machine-code-v2",
        cert="add-certificate-v2",
        assumptions=("isa-arm-v1",),
        created_at=T(12),
    )
    new_root = admit(life, new_root_body, T(13))
    require(new_root != root, "restoration reused the old record id")
    require(life.is_valid(new_root), "new root evidence is not admitted")
    require(not life.is_valid(root), "old root became valid again")
    require(dg("add-correctness") in life.restored_obligations(), "root not restored")
    require(
        dg("add-composition") in life.dirty_obligations(),
        "composed obligation was restored without new evidence",
    )
    require(not life.is_valid(composed), "composed evidence is valid without re-admission")
    require(life.is_valid(control), "control was not preserved")

    print("=== restored the root obligation with newly admitted evidence ===")
    print(f"  new root record: {short(new_root)}  old root: {short(root)} state={life.state(root)}")
    print(f"  restored obligations: {[short(o) for o in life.restored_obligations()]}")
    print(f"  still dirty:          {[short(o) for o in life.dirty_obligations()]}")
    print()

    # --- restore the composed evidence in dependency order ---------------
    new_composed_body = record(
        statement="add-composition",
        obj="composition-v2",
        cert="composition-cert-v2",
        dependencies=(new_root,),
        created_at=T(14),
    )
    new_composed = admit(life, new_composed_body, T(15))
    require(life.is_valid(new_composed), "new composed evidence is not admitted")
    require(not life.is_valid(composed), "old composed evidence became valid again")
    require(
        dg("add-composition") in life.restored_obligations(),
        "composed obligation not restored",
    )
    require(life.is_valid(control), "control was not preserved")
    require(
        all(life.is_valid(r) for r in (new_root, new_composed, control)),
        "restored set is incomplete",
    )
    require(
        all(not life.is_valid(r) for r in (root, composed)),
        "a stale record is reported valid",
    )
    print("=== restored the composed obligation with newly admitted evidence ===")
    print(f"  new composed record: {short(new_composed)}  old composed: {short(composed)} state={life.state(composed)}")
    print(f"  valid set: {[short(r) for r in life.valid_records()]}")
    print(f"  dirty obligations: {[short(o) for o in life.dirty_obligations()]}")
    print()

    # --- audit reconstruction --------------------------------------------
    earlier = life.replay(upto=before_seq)
    current = life.snapshot()
    print("=== audit reconstruction ===")
    print(f"  at seq {before_seq}: root={earlier.state(root)} composed={earlier.state(composed)} control={earlier.state(control)}")
    print(
        f"  now:          root={current.state(root)} composed={current.state(composed)} "
        f"control={current.state(control)}"
    )
    require(earlier.state(root) == lc.STATE_ADMITTED, "historical root state wrong")
    require(current.state(root) == lc.STATE_INVALIDATED, "current root state wrong")
    require(current.state(control) == lc.STATE_ADMITTED, "control state changed")
    require(earlier.state(composed) == lc.STATE_ADMITTED, "historical composed state wrong")
    require(current.state(composed) == lc.STATE_INVALIDATED, "current composed state wrong")

    print("  event trail:")
    for event in life.events():
        reason = event["reason"]
        if len(reason) > 64:
            reason = reason[:61] + "..."
        print(
            f"    seq={event['seq']:>2} kind={event['kind']:<10} "
            f"record={short(event['record'])} cause={str(event['cause']):<24} {reason}"
        )

    # --- final invariants ------------------------------------------------
    for record_id in life.stale_records():
        require(
            record_id not in life.valid_records(),
            "stale evidence is reported as currently valid",
        )
    require(
        "modified-bytes" == life.why(root)[0]["cause"],
        "the audit trail lost the root's invalidation cause",
    )
    require(
        all(record["state"] != lc.STATE_ADMITTED for record in life.audit_rows() if record["record"] in (root, composed)),
        "an old record is still admitted",
    )

    print()
    print("DEMO OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
