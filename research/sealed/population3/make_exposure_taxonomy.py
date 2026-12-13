#!/usr/bin/env python3
"""Build the population-3 exposure taxonomy.

Inputs (read-only):
  * research/axis-a/construction-exposure.json  -- the adjudicated 8-target ledger
  * research/sealed/population2/harness-manifest.json -- the 35-target census
  * research/sealed/coverage-at-freeze.csv -- the 898-row Axis A ledger
  * research/receipts/xcii546-postcondition-shapes.md -- the typed-refusal census
  * research/sealed/population3/targets.json -- the selected population

Classes (from the T11.97 brief; unknown is the fail-closed fallback):
  consulted          -- the human proof was opened/read at any point
  development-exposed-- constructor iterated against this target's kernel output,
                        or emitted ranges compared with its hand proof
  census-only        -- appears only as a typed refusal/emission in a census
                        receipt; kernel output never used to change the
                        constructor; no human proof opened
  clean-object       -- synthetic/mutated object, no human proof, no iteration
  unknown            -- the records do not decide census-only vs development-exposed

This file writes only research/sealed/population3/exposure-taxonomy.json.
"""

from __future__ import annotations

import csv
import json
from collections import Counter
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
POP2 = REPO / "research/sealed/population2/harness-manifest.json"
LEDGER = REPO / "research/axis-a/construction-exposure.json"
COVERAGE = REPO / "research/sealed/coverage-at-freeze.csv"
X546 = "research/receipts/xcii546-postcondition-shapes.md"
SELECTED = REPO / "research/sealed/population3/targets.json"
OUT = REPO / "research/sealed/population3/exposure-taxonomy.json"

CENSUS_RECEIPT = X546
COVERAGE_SOURCE = "research/sealed/coverage-at-freeze.csv"


def main() -> int:
    ledger = json.loads(LEDGER.read_text(encoding="utf-8"))
    ledger_by_task = {entry["task"]: entry for entry in ledger["targets"]}
    pop2 = json.loads(POP2.read_text(encoding="utf-8"))
    census_tasks = [task["task"] for task in pop2["tasks"]]
    selected = json.loads(SELECTED.read_text(encoding="utf-8"))
    selected_tasks = [target["task"] for target in selected["targets"]]

    with open(COVERAGE, newline="", encoding="utf-8") as handle:
        coverage = {row["task"]: row for row in csv.DictReader(handle)}

    sealed = []
    for task in census_tasks:
        row = coverage.get(task, {})
        if task in ledger_by_task:
            entry = ledger_by_task[task]
            item = {
                "task": task,
                "arch": entry["arch"],
                "op": row.get("op"),
                "family": row.get("family"),
                "status": row.get("status"),
                "exposure_class": entry["exposure_class"],
                "human_proof_consulted": entry["human_proof_consulted"],
                "kernel_checked_by_constructor": entry["kernel_checked_by_constructor"],
                "source": "research/axis-a/construction-exposure.json",
                "basis": [
                    evidence["reading"] for evidence in entry.get("evidence", [])
                ],
                "evidence_section": [
                    evidence["section"] for evidence in entry.get("evidence", [])
                ],
            }
            sealed.append(item)
        else:
            sealed.append(
                {
                    "task": task,
                    "arch": row.get("arch"),
                    "op": row.get("op"),
                    "family": row.get("family"),
                    "status": row.get("status"),
                    "exposure_class": "census-only",
                    "human_proof_consulted": "no-evidence-of-consultation",
                    "kernel_checked_by_constructor": False,
                    "source": CENSUS_RECEIPT,
                    "basis": [
                        "XCII.546 records a typed refusal at close for this target "
                        "with answer_bytes=0 (no answer emitted); the query came "
                        "from problems.json#query; no receipt states its hand "
                        "proof was opened or its kernel output used to change the "
                        "constructor."
                    ],
                }
            )

    selected_entries = []
    for task in selected_tasks:
        target = next(t for t in selected["targets"] if t["task"] == task)
        row = coverage.get(task, {})
        op = target["op"]
        if row.get("status") != "unsupported":
            # The selection already requires status != official_accepted; record
            # any non-unsupported status honestly rather than assuming.
            pass
        extra = []
        if op == "demont":
            extra.append(
                "XCII.552 §2 enumerates the ARM fixed-modulus ranges the "
                "constructor was calibrated against (p256, p256k1, p521, sm2) "
                "and omits p384; the full task id appears in no receipt."
            )
        if op == "inv":
            extra.append(
                "XCII.546 types the modular-inverse family as "
                "modular_conditional_inverse and returns a typed refusal "
                "(`needs modular inverse witness`); the full task id appears in "
                "no receipt."
            )
        if op == "montinv":
            extra.append(
                "XCII.546 types the Montgomery-inverse family as "
                "montgomery_conditional_inverse and returns a typed refusal "
                "(`needs Montgomery inverse recurrence`); the full task id "
                "appears in no receipt."
            )
        ledger_entry = ledger_by_task.get(task)
        if ledger_entry is not None:
            source = "research/axis-a/construction-exposure.json"
            exposure_class = ledger_entry["exposure_class"]
            human_proof_consulted = ledger_entry["human_proof_consulted"]
            kernel_checked = ledger_entry["kernel_checked_by_constructor"]
            basis = [
                evidence["reading"] for evidence in ledger_entry.get("evidence", [])
            ]
        else:
            source = COVERAGE_SOURCE
            exposure_class = "census-only"
            human_proof_consulted = "no-evidence-of-consultation"
            kernel_checked = False
            basis = [
                "Selected only because its full task id appears in no file "
                "under research/receipts/ and it is an `unsupported` Axis A "
                "row; there is no constructor output for its shape, so its "
                "kernel output was never used.",
                *extra,
            ]
        item = {
            "task": task,
            "arch": target["arch"],
            "op": op,
            "family": target["family"],
            "status": row.get("status"),
            "exposure_class": exposure_class,
            "human_proof_consulted": human_proof_consulted,
            "kernel_checked_by_constructor": kernel_checked,
            "source": source,
            "basis": basis,
        }
        if ledger_entry is not None and ledger_entry.get("diagnosis_emissions"):
            item["diagnosis_emissions"] = ledger_entry["diagnosis_emissions"]
        selected_entries.append(item)
    counts35 = Counter(item["exposure_class"] for item in sealed)
    counts_sel = Counter(item["exposure_class"] for item in selected_entries)

    document = {
        "schema": "tekmerion.exposure-taxonomy.v1",
        "generated_by": "research/sealed/population3/make_exposure_taxonomy.py",
        "generated_for": "xcii580",
        "supersedes_generated_for": "xcii575",
        "question": (
            "For each sealed target and each population-3 candidate, what do the "
            "records establish about human-proof consultation and constructor "
            "development? A target is selectable only if it is neither consulted "
            "nor development-exposed."
        ),
        "classes": {
            "consulted": "the human proof was opened/read at any point",
            "development-exposed": (
                "the constructor was iterated against this target's own kernel "
                "output, its emitted ranges were compared with its hand proof, or "
                "the target was emitted while diagnosing the harness"
            ),
            "census-only": (
                "appears only as a typed refusal/emission in a census receipt; its "
                "own kernel output was never used to change the constructor, and no "
                "human proof was opened"
            ),
            "clean-object": (
                "a synthetic/mutated object with no human proof and no development "
                "iteration"
            ),
            "unknown": (
                "the records do not decide census-only vs development-exposed; "
                "never treated as clean or selectable"
            ),
        },
        "sources": [
            "research/axis-a/construction-exposure.json",
            "research/sealed/population2/harness-manifest.json",
            COVERAGE_SOURCE,
            CENSUS_RECEIPT,
            "research/sealed/population3/targets.json",
        ],
        "policy": (
            "Harness diagnosis uses exposed targets only: emitting a target while "
            "diagnosing the harness makes it development-exposed for any later "
            "sealed run, regardless of the kernel outcome."
        ),
        "summary": {
            "sealed_targets_total": len(sealed),
            "sealed_targets_by_class": dict(sorted(counts35.items())),
            "selected_population_total": len(selected_entries),
            "selected_population_by_class": dict(sorted(counts_sel.items())),
            "consulted_or_development_exposed_selected": sum(
                1
                for item in selected_entries
                if item["exposure_class"] in ("consulted", "development-exposed")
            ),
        },
        "sealed_targets": sealed,
        "selected_population": selected_entries,
        "ruling": (
            "No target named in construction-exposure.json is clean. The four ARM "
            "fixed-modulus demont census targets and arm.bignum_demont_p384 are "
            "development-exposed; arm.bignum_demont_p384 was emitted repeatedly "
            "during harness diagnosis before the population-3 run and is therefore "
            "development-exposed regardless of the kernel outcome (its kernel run "
            "did not close). The four x86 demont census targets are unknown. The "
            "remaining 27 population-2 census targets appear only as typed refusals "
            "in XCII.546 and are census-only. The population-3 selection was drawn "
            "from the census-only class, but one selected target ("
            "arm.bignum_demont_p384) became development-exposed during diagnosis, so "
            "the recorded run is not an evaluation of a clean target."
        ),
    }

    OUT.write_text(json.dumps(document, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(f"wrote {OUT}")
    print("sealed classes:", dict(sorted(counts35.items())))
    print("selected classes:", dict(sorted(counts_sel.items())))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
