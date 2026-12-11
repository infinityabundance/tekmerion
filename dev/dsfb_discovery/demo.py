#!/usr/bin/env python3
"""Runnable trace for the DSFB discovery prototype (T11.89.20) — DEVELOPMENT ONLY.

Run with::

    python3 dev/dsfb_discovery/demo.py

Exit status is non-zero if any invariant fails.  Output is deterministic: no
wall-clock value enters the printed content or the content-addressed trace id.
"""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import discovery as dsfb  # noqa: E402


class DemoInvariantError(Exception):
    """An invariant of the discovery trace did not hold."""


def require(condition: bool, message: str) -> None:
    if not condition:
        raise DemoInvariantError(message)


def _pct(coverage: dsfb.Coverage) -> str:
    return f"{coverage.covered}/{coverage.failures} ({coverage.ratio * 100:.1f}%)"


def _indices(indices: tuple[int, ...]) -> str:
    return ",".join(f"{index:03d}" for index in indices) if indices else "-"


def run() -> int:
    trace = dsfb.discover()
    rules = {rule.name: rule for rule in dsfb.rule_library()}

    print("DSFB discovery prototype (T11.89.20) - DEVELOPMENT ONLY")
    print("Specification-level replay over a known variant population.")
    print(
        "Mechanisms were implemented by guided engineering; "
        "no proof/kernel verdict is claimed."
    )
    print()

    print("== 1. Failure store: R0-R4 classification (10 events) ==")
    for failure in trace.store_failures:
        print(
            f"  {failure.r_level} {failure.level_name:<14} "
            f"{failure.key:<20} {failure.reason}"
        )
    counts = " ".join(f"{level}={count}" for level, count in trace.level_counts)
    print(f"  counts: {counts}")
    print()

    print("== 2. Recorded failure: lea / two-operand (R2) ==")
    recorded = trace.recorded_failure
    print(f"  source:   {recorded.source}")
    print(f"  variant:  substitution index {recorded.index:03d} ({recorded.split})")
    print("  R0 obligation      : the substituted address must reconstruct the lea pointer")
    print("  R1 structural      : (not the residual; the loop pair resolves)")
    print("  R2 derivation      : <- recorded residual")
    print(f"                       {recorded.detail}")
    print("  R3 representation  : (not reached at this stage)")
    print("  R4 capability      : (not reached at this stage)")
    print("  higher-order residual:")
    print(f"    {trace.higher_order_residual}")
    print()

    print("== 3. Candidate reusable mechanism and certification obligation ==")
    for position, name in enumerate(trace.selection.selected):
        rule = rules[name]
        certificate = trace.certificates[position]
        role = "addressing rule" if name in trace.selection.addressing else "prerequisite"
        print(f"  {role}: {rule.name} ({rule.r_level})")
        print(f"    predicate: {rule.predicate_doc}")
        for obligation in rule.obligations:
            print(f"    obligation: {obligation}")
        print(
            f"    certificate: {certificate.id} ({certificate.kind}): "
            f"{certificate.statement}"
        )
        for evidence in rule.evidence:
            print(f"    evidence receipt (existence-checked, not read): {evidence}")
    print()

    print("== 4. Split (substitution variants) ==")
    split_counts = dict(trace.split_counts)
    print("  even index -> development; odd index -> held out")
    print(
        f"  development variants: {split_counts['development_variants']}; "
        f"held-out variants: {split_counts['heldout_variants']}"
    )
    print(
        f"  development failures (lea-substituted): "
        f"{split_counts['development_failures']}"
    )
    print(f"  held-out failures: {split_counts['heldout_failures']}")
    print(f"  xor-only non-failures: {split_counts['xor_only_non_failures']}")
    print()

    print("== 5. Development coverage (selector input) ==")
    print(f"  covered {_pct(trace.development)}")
    print(f"  indices: {_indices(trace.development.covered_indices)}")
    print()

    print("== 6. Held-out coverage (evaluated after selection) ==")
    print(f"  covered {_pct(trace.heldout)}")
    print(f"  indices: {_indices(trace.heldout.covered_indices)}")
    print()

    print("== 7. Negative control: uncertified rule ==")
    control_name, control_reason = trace.uncertified_control
    print(f"  REFUSED {control_name}: {control_reason}")
    print(f"  selected? {'yes' if control_name in trace.selection.selected else 'no'}")
    print()

    print("== 8. Leakage control ==")
    print(f"  {trace.leakage_control}")
    print("  a held-out outcome is not an input to select_rules; mutating it cannot")
    print("  change the selected set (also covered by test_heldout_isolation)")
    print()

    print("== 9. Boundary ==")
    print("  - specification-level discovery/transfer demo over a known variant population")
    print("  - mechanisms were implemented by guided engineering (XCII.482/483/489/490/491/492/495)")
    print("  - coverage is unchanged; no kernel verdict is claimed")
    print(f"  - deterministic trace id: {trace.trace_id}")
    print()

    # Invariants ---------------------------------------------------------
    require(bool(trace.selection.selected), "no rule was selected")
    require(
        "two_operand_address_build" in trace.selection.addressing,
        "the two-operand address build was not selected as an addressing rule",
    )
    require(
        control_name not in trace.selection.selected,
        "an uncertified rule was selected",
    )
    require(control_name in trace.selection.refused_names, "the uncertified control was not refused")
    require(trace.development.failures > 0, "no development failures")
    require(trace.development.covered == trace.development.failures, "development not fully covered")
    require(trace.heldout.failures > 0, "no held-out failures")
    require(trace.heldout.covered == trace.heldout.failures, "held-out not fully covered")
    for name in trace.selection.selected:
        dsfb.validate_certificate(rules[name].certificate)
    require(
        "non-development failure" in trace.leakage_control,
        "the leakage control did not fire",
    )

    # Determinism: a second run must produce the same content address.
    second = dsfb.discover()
    require(second.trace_id == trace.trace_id, "the trace is not deterministic")
    require(second.selection.selected == trace.selection.selected, "selection is not deterministic")

    print("ALL INVARIANTS HELD")
    return 0


def main() -> int:
    try:
        return run()
    except DemoInvariantError as error:
        print(f"INVARIANT VIOLATION: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
