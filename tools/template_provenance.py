#!/usr/bin/env python3
"""Template provenance map and row-level exposure tags (T11.119.6).

This tool builds a deterministic, offline map from every proof/template
string constant in ``src/tools/emit.rs`` (and the related Rust template/lemma
sources) to:

* the commit that introduced it (read-only ``git log --reverse -S``),
* its origin exposure class (consulted-proof-derived, pre-lock-unknown,
  pre-lock-local-source, post-lock-no-human-proof-recorded),
* the evidence (committed receipts/decisions) inspected, and
* whether it emits proof-local helper names (``mmlemma``, ``swlemma``, ...).

It writes:

* ``research/axis-a/template-provenance.json`` / ``.md``
* ``research/axis-a/template-provenance-rows.json`` / ``.md``
* ``template_provenance`` objects in the seven construction records and the
  regenerated ``hand-choices.csv`` ledger.

Source tagging is done by ``--apply-tags``: a single comment line

    // TEMPLATE_PROVENANCE id=<id> commit=<sha> exposure=<class> \
    //   proof_local_helpers=<names|none> source=<receipt-ref>

is inserted immediately above every scanned template declaration/function in
the tagged Rust sources.  Template string contents are never changed.

No proof file, network, HOL, cargo or OCaml operation is used.  No coverage,
evidence-dimensions or answer ledger cell is written.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT_DEFAULT = Path(__file__).resolve().parent.parent

EMIT_REL = "src/tools/emit.rs"
SCAN_FILES = (
    "src/tools/emit.rs",
    "src/tools/arith_derive/exit_frame.rs",
    "src/tools/arith_derive/pass_conservation.rs",
    "src/tools/arith_derive/pass_close.rs",
    "src/tools/arith_derive/mont_unguarded_primitives.rs",
    "src/tools/mod_loop_templates.rs",
    "src/tools/inline_answer.rs",
)

TAG_FILES = (
    "src/tools/emit.rs",
    "src/tools/arith_derive/exit_frame.rs",
    "src/tools/arith_derive/pass_conservation.rs",
    "src/tools/arith_derive/pass_close.rs",
    "src/tools/arith_derive/mont_unguarded_primitives.rs",
    "src/tools/mod_loop_templates.rs",
    "src/tools/inline_answer.rs",
)

MAP_JSON_REL = "research/axis-a/template-provenance.json"
MAP_MD_REL = "research/axis-a/template-provenance.md"
ROWS_JSON_REL = "research/axis-a/template-provenance-rows.json"
ROWS_MD_REL = "research/axis-a/template-provenance-rows.md"
COVERAGE_REL = "research/axis-a/coverage.csv"
SCANNER_REPORT_REL = "research/axis-a/answer-self-containment.json"
RECORDS_DIR_REL = "research/axis-a/construction-records"
HAND_CHOICES_REL = RECORDS_DIR_REL + "/hand-choices.csv"
SCHEMA_REL = RECORDS_DIR_REL + "/schema.json"
CURRENT_EMISSION_REL = "research/axis-a/current-emission.csv"
DECISION_0002_REL = "research/decisions/0002-constructor-development-without-human-proofs.md"
CONSTRUCTION_EXPOSURE_REL = "research/axis-a/construction-exposure.json"
DISCLOSED_ALLOWLIST_REL = "research/axis-a/disclosed-development-allowlist.json"

SCHEMA_ID = "tekmerion.template-provenance.v1"
ROWS_SCHEMA_ID = "tekmerion.template-provenance-rows.v1"
CONSTRUCTION_TAG_SCHEMA = "tekmerion.template-provenance-tag/1"

ORIGIN_EXPOSURE_CLASSES = (
    "consulted-proof-derived",
    "pre-lock-unknown",
    "pre-lock-local-source",
    "post-lock-no-human-proof-recorded",
    "unknown-needs-review",
)
LEGACY_EXPOSURE_CLASSES = ("development-exposed", "candidate-clean", "unknown")
LEGACY_BY_ORIGIN = {
    "consulted-proof-derived": "development-exposed",
    "pre-lock-unknown": "unknown",
    "pre-lock-local-source": "unknown",
    "post-lock-no-human-proof-recorded": "candidate-clean",
    "unknown-needs-review": "unknown",
}

# Proof-local helper names taken from the pending-repair ledger / XCII.747.
KNOWN_HELPERS = (
    "ADK_36_TAC",
    "BIGNUM_FROMBEBYTES_4_CORRECT",
    "BIGNUM_FROMBEBYTES_6_CORRECT",
    "BIGNUM_FROMLEBYTES_4_CORRECT",
    "BIGNUM_FROMLEBYTES_6_CORRECT",
    "BIGNUM_FROM_MEMORY_LT_P521",
    "WORD_NEGMODINV_SEED_LEMMA_16",
    "lemma1",
    "lemma2",
    "mmlemma",
    "mmlemma_comm",
    "p256k1redlemma",
    "swlemma",
    "trivsublemma",
)

# Dynamic (function-generated) templates in emit.rs.
DYNAMIC_TEMPLATES = (
    {
        "id": "emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS",
        "name": "MONT_SHIFT_CANCEL_LEMMAS",
        "symbol": "mont_shift_cancel_lemmas",
        "file": EMIT_REL,
        "introducing_token": "fn mont_shift_cancel_lemmas",
        "introducing_paths": [EMIT_REL],
        "exposure_class": "consulted-proof-derived",
        "human_proof_consulted": "yes",
        "evidence": [
            ("research/receipts/xcii667-x86-demont-p384.md",
             "§2 lines 126-142: both p384 human proof files were read read-only during the decoded shift-cancel construction; the identities match swlemma/trivsublemma/mmlemma"),
            ("research/receipts/xcii747-answer-self-containment-audit.md",
             "provenance trace; shift-cancel generator added in de86d5fb (T11.108.1)"),
            ("research/receipts/xcii681-x86-deamont-dis-ch-tac.md",
             "§2 records the dynamic generator as the shift-cancel source for the deamont rows"),
            ("research/decisions/0002-constructor-development-without-human-proofs.md",
             "XCII.667 is the last consulted case; consulted construction is development-exposed"),
        ],
        "notes": "Dynamic template (format! in mont_shift_cancel_lemmas); emits local swlemma/trivsublemma/mmlemma/mmlemma_comm definitions. Origin is the consulted XCII.667 shift-cancel work.",
    },
    {
        "id": "emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION",
        "name": "MONT_SHIFT_CANCEL_SIMULATION",
        "symbol": "mont_reduction_simulation",
        "file": EMIT_REL,
        "introducing_token": "REWRITE_RULE[trivsublemma]",
        "introducing_paths": [EMIT_REL],
        "exposure_class": "consulted-proof-derived",
        "human_proof_consulted": "yes",
        "evidence": [
            ("research/receipts/xcii667-x86-demont-p384.md",
             "§3 shift-cancel simulation branch added in de86d5fb; §2 records the read-only human-proof inspection"),
            ("research/receipts/xcii747-answer-self-containment-audit.md",
             "provenance trace of swlemma/mmlemma in the p384 templates and the XCII.667 generator"),
        ],
        "notes": "Dynamic shift-cancel branch inside mont_reduction_simulation; emitted only when plan.shift_cancel is Some.",
    },
    {
        "id": "emit.rs::dynamic::MONT_SHIFT_CANCEL_CLOSE",
        "name": "MONT_SHIFT_CANCEL_CLOSE",
        "symbol": "mont_shift_cancel_close",
        "file": EMIT_REL,
        "introducing_token": "fn mont_shift_cancel_close",
        "introducing_paths": [EMIT_REL],
        "exposure_class": "consulted-proof-derived",
        "human_proof_consulted": "yes",
        "evidence": [
            ("research/receipts/xcii667-x86-demont-p384.md",
             "§3 the decoded shift-cancel close added in de86d5fb; §2 records the read-only human-proof inspection"),
            ("research/receipts/xcii747-answer-self-containment-audit.md",
             "provenance trace of the p384 close templates"),
        ],
        "notes": "Dynamic close for the decoded shift-cancel route; selected when plan.shift_cancel is Some.",
    },
    {
        "id": "emit.rs::dynamic::MONT_UNGUARDED_CLOSE",
        "name": "MONT_UNGUARDED_CLOSE",
        "symbol": "mont_reduction_close_unguarded",
        "file": EMIT_REL,
        "introducing_token": "fn mont_reduction_close_unguarded",
        "introducing_paths": [EMIT_REL],
        "exposure_class": "post-lock-no-human-proof-recorded",
        "human_proof_consulted": "no",
        "evidence": [
            ("research/receipts/xcii681-x86-deamont-dis-ch-tac.md",
             "§1/§10: no human proof file was opened or read during the XCII.681 unguarded construction (decision 0002)"),
            ("research/receipts/xcii700-mont-unguarded-primitives.md",
             "T11.112.2 extracted the unguarded closes into typed primitives; no human proof was read"),
            ("research/decisions/0002-constructor-development-without-human-proofs.md",
             "standing rule after XCII.667"),
        ],
        "notes": "Dynamic dispatch/close function; delegates to the typed primitives in src/tools/arith_derive/mont_unguarded_primitives.rs. Post-lock with no human-proof consultation recorded; not an independence claim.",
    },
)

# File-level related lemma/template sources (macro-generated primitives and
# emitted .ml templates).  They are content-addressed here but not source-tagged
# with comments: an inserted comment in a .ml template would change emitted
# answer bytes.
FILE_GROUPS = (
    {
        "id": "tools/cmadd_tactic_template.ml",
        "path": "tools/cmadd_tactic_template.ml",
        "introducing_token": "cmadd_tactic_template.ml",
        "introducing_paths": ["tools/cmadd_tactic_template.ml"],
        "exposure_class": "pre-lock-unknown",
        "human_proof_consulted": "unknown",
        "evidence": [
            ("research/receipts/xcii635-cmadd-emitter.md",
             "T11.105.9 cmadd emitter route; iterative construction against the benchmark object"),
            ("research/receipts/xcii636-cmadd-coverage.md",
             "XCII.636 provenance audit: structural classification, 0.683333 token-LCS"),
            ("research/decisions/0002-constructor-development-without-human-proofs.md",
             "no withholding protocol was in force before the lock"),
        ],
        "notes": "Routine-specific hand-authored route template inlined by the cmadd emitter. Not edited by this tool because its bytes are emitted into answer.fed.",
    },
    {
        "id": "tools/cmadd_library_check.ml",
        "path": "tools/cmadd_library_check.ml",
        "introducing_token": "cmadd_library_check.ml",
        "introducing_paths": ["tools/cmadd_library_check.ml"],
        "exposure_class": "pre-lock-unknown",
        "human_proof_consulted": "unknown",
        "evidence": [
            ("research/receipts/xcii635-cmadd-emitter.md",
             "T11.105.9 hand-authored outer library inlined by the cmadd route"),
            ("research/decisions/0002-constructor-development-without-human-proofs.md",
             "no withholding protocol was in force before the lock"),
        ],
        "notes": "Hand-authored outer library script; content-addressed, not comment-tagged.",
    },
    {
        "id": "tools/cmadd_m1_library_check.ml",
        "path": "tools/cmadd_m1_library_check.ml",
        "introducing_token": "cmadd_m1_library_check.ml",
        "introducing_paths": ["tools/cmadd_m1_library_check.ml"],
        "exposure_class": "pre-lock-unknown",
        "human_proof_consulted": "unknown",
        "evidence": [
            ("research/receipts/xcii634-cmadd-min-case.md",
             "XCII.634 MIN p n = 1 helper script"),
            ("research/receipts/xcii635-cmadd-emitter.md",
             "T11.105.9 cmadd emitter route"),
        ],
        "notes": "Historical MIN p n = 1 helper script; later extracted into typed primitives in cmadd_primitives.rs. Content-addressed, not comment-tagged.",
    },
    {
        "id": "src/tools/arith_derive/cmadd.rs",
        "path": "src/tools/arith_derive/cmadd.rs",
        "introducing_token": "cmadd_route_tactic_from_repo",
        "introducing_paths": ["src/tools/arith_derive/cmadd.rs"],
        "exposure_class": "pre-lock-unknown",
        "human_proof_consulted": "unknown",
        "evidence": [
            ("research/receipts/xcii635-cmadd-emitter.md",
             "T11.105.9 cmadd emitter assembly module"),
            ("research/receipts/xcii689-typed-cmadd-operators.md",
             "typed construction operators extraction"),
        ],
        "notes": "Emitter assembly module that expands tools/cmadd_tactic_template.ml; file-level provenance entry, not a template-string constant.",
    },
    {
        "id": "src/tools/arith_derive/cmadd_primitives.rs",
        "path": "src/tools/arith_derive/cmadd_primitives.rs",
        "introducing_token": "CMADD_ROUTE0_LOW",
        "introducing_paths": ["src/tools/arith_derive/cmadd_primitives.rs"],
        "exposure_class": "pre-lock-unknown",
        "human_proof_consulted": "unknown",
        "evidence": [
            ("research/receipts/xcii636-cmadd-coverage.md",
             "XCII.636 cmadd provenance and coverage"),
            ("research/receipts/xcii689-typed-cmadd-operators.md",
             "typed single-source m1 primitives extracted in XCII.689"),
        ],
        "notes": "Macro-generated proof primitives used by the cmadd route; group-level provenance entry.",
    },
    {
        "id": "src/tools/arith_derive/structured_answer.rs",
        "path": "src/tools/arith_derive/structured_answer.rs",
        "introducing_token": "StructuredAnswer",
        "introducing_paths": ["src/tools/arith_derive/structured_answer.rs"],
        "exposure_class": "pre-lock-unknown",
        "human_proof_consulted": "unknown",
        "evidence": [
            ("research/receipts/xcii635-cmadd-emitter.md",
             "T11.105.9 cmadd emitter route assembly"),
            ("research/receipts/xcii689-typed-cmadd-operators.md",
             "typed construction operators extracted in XCII.689"),
        ],
        "notes": "Typed answer-assembly operators used by cmadd; group-level provenance entry.",
    },
    {
        "id": "src/tools/arith_derive/pass_close_primitives.rs",
        "path": "src/tools/arith_derive/pass_close_primitives.rs",
        "introducing_token": "MADD_PASS_CARRIES",
        "introducing_paths": ["src/tools/arith_derive/pass_close_primitives.rs"],
        "exposure_class": "pre-lock-local-source",
        "human_proof_consulted": "no: local programme lemma script (.bench/xcii437/closing_v6.ml; XCII.437/438)",
        "evidence": [
            ("research/receipts/xcii437-pass-contribution.md",
             "§16: verified local closing_v6.ml lemmas and shape selectors"),
            ("research/receipts/xcii438-emitter-closing.md",
             "§3: PASS_CLOSE_TACTIC is the verified local closing embedded verbatim; upstream proof read=no"),
            ("research/receipts/xcii650-pass-close-primitives.md",
             "typed extraction of the pass-close arithmetic primitives"),
        ],
        "notes": "14 macro-generated proof primitives assembled into PASS_CLOSE_TACTIC; local programme source, pre-decision-0002 so no withholding record.",
    },
    {
        "id": "src/tools/arith_derive/mont_unguarded_primitives.rs",
        "path": "src/tools/arith_derive/mont_unguarded_primitives.rs",
        "introducing_token": "MontUnguardedRecipe",
        "introducing_paths": ["src/tools/arith_derive/mont_unguarded_primitives.rs"],
        "exposure_class": "post-lock-no-human-proof-recorded",
        "human_proof_consulted": "no",
        "evidence": [
            ("research/receipts/xcii700-mont-unguarded-primitives.md",
             "T11.112.2 extracted 74 typed primitives from the XCII.681 unguarded closes; no human proof was read"),
            ("research/receipts/xcii681-x86-deamont-dis-ch-tac.md",
             "§10: no human proof file was opened or read"),
        ],
        "notes": "Macro-generated primary primitives (file group) plus the two explicit composed template constants MONT_UNGUARDED_MASK_TACTIC and MONT_UNGUARDED_CONDITIONAL_TACTIC scanned as templates above.",
    },
)


def _e(path: str, role: str) -> dict:
    return {"path": path, "role": role}


CONSULTED_0002 = _e(
    "research/decisions/0002-constructor-development-without-human-proofs.md",
    "standing rule: consulted-proof construction is permanently development-exposed; XCII.667 is the last consulted case",
)
AUDIT_747 = _e(
    "research/receipts/xcii747-answer-self-containment-audit.md",
    "T11.118.1 provenance trace for mmlemma/swlemma and the p384 templates",
)


def _const_spec(
    *,
    names=(),
    file,
    exposure,
    human,
    evidence,
    notes,
    introducing_token=None,
    introducing_paths=None,
    owners=None,
    legacy=None,
):
    out = []
    if owners:
        for name, owner, token in owners:
            out.append(
                {
                    "file": file,
                    "name": name,
                    "owner": owner,
                    "kind": "const",
                    "exposure_class": exposure,
                    "legacy_exposure_class": legacy or LEGACY_BY_ORIGIN[exposure],
                    "human_proof_consulted": human,
                    "evidence": list(evidence),
                    "notes": notes,
                    "introducing_token": token,
                    "introducing_paths": list(introducing_paths or [file]),
                }
            )
        return out
    for name in names:
        out.append(
            {
                "file": file,
                "name": name,
                "owner": None,
                "kind": "const",
                "exposure_class": exposure,
                "legacy_exposure_class": legacy or LEGACY_BY_ORIGIN[exposure],
                "human_proof_consulted": human,
                "evidence": list(evidence),
                "notes": notes,
                "introducing_token": introducing_token
                if introducing_token is not None
                else f"const {name}",
                "introducing_paths": list(introducing_paths or [file]),
            }
        )
    return out


def build_registry():
    """Return (const_specs_by_key, dynamic_specs_by_id, file_group_specs_by_id)."""
    specs = []

    # --- consult-proof-derived upstream ports -------------------------------
    evidence_karatsuba = [
        _e("research/receipts/xcii14-karatsuba-3limb.md",
           "§intro lines 9-12 and §2/§4: mul_6_12 is the ported upstream staged proof, not a from-scratch derivation"),
        CONSULTED_0002,
    ]
    specs += _const_spec(
        names=["KARATSUBA_MUL_6_12_CLOSE"],
        file=EMIT_REL,
        exposure="consulted-proof-derived",
        human="yes",
        evidence=evidence_karatsuba,
        notes="Ported upstream staged Karatsuba mul_6_12 close (XCII.14).",
    )
    evidence_modmul = [
        _e("research/receipts/xcii16-compositional-modp.md",
           "§4 lines 179-204: the arithmetic tail is ported from the upstream staged proof; lines 347-348 state the port"),
        CONSULTED_0002,
    ]
    specs += _const_spec(
        names=[
            "MODMUL_P256K1_MUL_CLOSE",
            "MODMUL_P256K1_SQR_CLOSE",
            "MODMUL_P521_MUL_CLOSE",
            "MODMUL_P521_SQR_CLOSE",
        ],
        file=EMIT_REL,
        exposure="consulted-proof-derived",
        human="yes",
        evidence=evidence_modmul,
        notes="Ported upstream staged MOD p close (XCII.16); recogniser-gated port.",
    )
    evidence_mont_arm = [
        _e("research/receipts/xcii17-montgomery.md",
           "§4 lines 210-234 and lines 399-403: the entire applied proof text is a port of the pinned upstream proof"),
        _e("research/receipts/xcii747-answer-self-containment-audit.md",
           "line 64: mmlemma entered the ARM p384 close templates in commit 8c05be4f (T4.1)"),
        CONSULTED_0002,
    ]
    specs += _const_spec(
        names=[
            "MONT_P256_MUL_CLOSE",
            "MONT_P256_SQR_CLOSE",
            "MONT_P384_MUL_CLOSE",
            "MONT_P384_SQR_CLOSE",
            "MONT_P521_MUL_CLOSE",
            "MONT_P521_SQR_CLOSE",
        ],
        file=EMIT_REL,
        exposure="consulted-proof-derived",
        human="yes",
        evidence=evidence_mont_arm,
        notes="ARM Montgomery staged close ported from the upstream proof (XCII.17). The p384 pair references mmlemma without a local definition.",
    )
    evidence_mont_nonalt = [
        _e("research/receipts/xcii18-montgomery-nonalt.md",
           "§intro lines 19-27 and §3 lines 174-196: full port of the upstream almost-Montgomery script; regions/route structural"),
        CONSULTED_0002,
    ]
    specs += _const_spec(
        names=["MONT_AMONTMUL_P256_ALT_CLOSE", "MONT_AMONTMUL_P384_ALT_CLOSE"],
        file=EMIT_REL,
        exposure="consulted-proof-derived",
        human="yes",
        evidence=evidence_mont_nonalt,
        notes="ARM almost-Montgomery staged close, full port of the upstream script (XCII.18).",
    )
    evidence_mont_x86 = [
        _e("research/receipts/xcii19-x86-montgomery.md",
           "§5 lines 193-207: all six are staged closes with the entire applied arithmetic body ported from the upstream proof"),
        _e("research/receipts/xcii747-answer-self-containment-audit.md",
           "line 65: swlemma entered the x86 p384 close templates in commit c91ba8fb (T4.3)"),
        CONSULTED_0002,
    ]
    specs += _const_spec(
        names=[
            "MONT_X86_P256_MUL_CLOSE",
            "MONT_X86_P256_SQR_CLOSE",
            "MONT_X86_P384_MUL_CLOSE",
            "MONT_X86_P384_SQR_CLOSE",
            "MONT_X86_P521_MUL_CLOSE",
            "MONT_X86_P521_SQR_CLOSE",
        ],
        file=EMIT_REL,
        exposure="consulted-proof-derived",
        human="yes",
        evidence=evidence_mont_x86,
        notes="x86 Montgomery staged close, full port of the upstream proof (XCII.19). The p384 pair defines mmlemma locally but references swlemma without a local definition.",
    )
    evidence_mont_x86_amont = [
        _e("research/receipts/xcii20-x86-amontmul.md",
           "§intro lines 13-27 and lines 62-65: applied arithmetic body is a port of the genuine upstream proof/tails"),
        CONSULTED_0002,
    ]
    specs += _const_spec(
        names=[
            "MONT_X86_AMONTMUL_P256_ALT_CLOSE",
            "MONT_X86_AMONTMUL_P384_ALT_CLOSE",
            "MONT_X86_MULX_P256_MONTMUL_CLOSE",
            "MONT_X86_MULX_P256_MONTSQR_CLOSE",
            "MONT_X86_MULX_P384_MONTMUL_CLOSE",
            "MONT_X86_MULX_P384_MONTSQR_CLOSE",
            "MONT_X86_MULX_P521_MONTMUL_CLOSE",
            "MONT_X86_MULX_P521_MONTSQR_CLOSE",
        ],
        file=EMIT_REL,
        exposure="consulted-proof-derived",
        human="yes",
        evidence=evidence_mont_x86_amont,
        notes="x86 AMONTMUL and mulx direct close ports from the genuine upstream proofs (XCII.20).",
    )
    evidence_amontsqr = [
        _e("research/receipts/xcii712-amontsqr-production-generalisation.md",
           "§1 line 104: four ported closes added; §7 lines 474-480: no new human proof text was read or copied, reusing the mmlemma/swlemma convention"),
        _e("research/receipts/xcii747-answer-self-containment-audit.md",
           "line 66: XCII.712 reuses the consulted-proof p384 mmlemma/swlemma convention without new human-proof text"),
        CONSULTED_0002,
    ]
    specs += _const_spec(
        names=[
            "MONT_AMONTSQR_P256_ALT_CLOSE",
            "MONT_AMONTSQR_P384_ALT_CLOSE",
            "MONT_X86_AMONTSQR_P256_ALT_CLOSE",
            "MONT_X86_AMONTSQR_P384_ALT_CLOSE",
        ],
        file=EMIT_REL,
        exposure="consulted-proof-derived",
        human="inherited: XCII.712 records no new human proof file opened or read; the templates are ported closes reusing the consulted-proof-derived p384 mmlemma/swlemma convention",
        evidence=evidence_amontsqr,
        notes="XCII.712 almost-Montgomery square close; post-lock port reusing the consulted-proof-derived template family/convention. Exposure is inherited; not an independence claim.",
    )
    evidence_arm_tactic = [
        _e("src/tools/emit.rs",
           "TEKMERION_ARM_TACTIC doc comment: copy of arm/proofs/arm.ml:ARM_STEP_TAC with two substitutions"),
        _e("research/receipts/ix103-supersede-state-update.md",
           "lines 15-19: TEKMERION_ARM_STEP_TAC mirrors the framework's ARM_STEP_TAC; TEKMERION_ARM_ACCSTEPS_TAC mirrors ARM_ACCSTEPS_TAC"),
        _e("research/receipts/xxx-state-propagation-feasibility.md",
           "framework-derived state propagation feasibility record"),
        CONSULTED_0002,
    ]
    specs += _const_spec(
        names=["TEKMERION_ARM_SIMULATION", "TEKMERION_ARM_TACTIC"],
        file=EMIT_REL,
        exposure="consulted-proof-derived",
        human="yes",
        evidence=evidence_arm_tactic,
        notes="Tekmerion-owned ARM simulation tactic copied/mirrored from the upstream framework proof file arm/proofs/arm.ml (IX.103).",
    )

    # --- modular loop templates (disclosed upstream port) --------------------
    evidence_mod_loop = [
        _e("research/receipts/xcii53-modular-loops.md",
           "§2 lines 98-131 and §4 lines 368-406: all eight are disclosed ports of the pinned upstream tactic bodies (lcs 0.993802-1.0)"),
        CONSULTED_0002,
    ]
    specs += _const_spec(
        names=[
            "ARM_MODADD", "ARM_MODSUB", "ARM_MODDOUBLE", "ARM_MODOPTNEG",
            "X86_MODADD", "X86_MODSUB", "X86_MODDOUBLE", "X86_MODOPTNEG",
        ],
        file="src/tools/mod_loop_templates.rs",
        exposure="consulted-proof-derived",
        human="yes",
        evidence=evidence_mod_loop,
        notes="Disclosed port of the pinned upstream modular-correction tactic (XCII.53).",
    )

    # --- pre-lock local-source / pre-lock-unknown ----------------------------
    specs += _const_spec(
        names=["MULADD_FOLD_N_HELPER"],
        file=EMIT_REL,
        exposure="pre-lock-local-source",
        human="no: copied verbatim from the local kernel-checked tools/muladd_check.ml",
        evidence=[
            _e("research/receipts/xcii318-muladd-partial.md",
               "lines 109-112: MULADD_FOLD_N and its proof are copied verbatim from tools/muladd_check.ml into a HOL comment"),
            CONSULTED_0002,
        ],
        notes="Copied from the local kernel-checked lemma script (XCII.317/318), not a human proof; pre-decision-0002 so no withholding record.",
    )
    specs += _const_spec(
        names=["NEG_CF_REWRITE"],
        file=EMIT_REL,
        exposure="pre-lock-unknown",
        human="unknown",
        evidence=[
            _e("research/receipts/slice-b-rust-emitters.md",
               "Rust emitter port of the Python proof-production chain (27/27 byte-identical); no human proof consultation recorded for this fragment"),
            CONSULTED_0002,
        ],
        notes="Pre-lock tactic fragment introduced in the Rust emitter port (d19388d1); no committed receipt decides human-proof exposure.",
    )
    specs += _const_spec(
        names=["PHASE_PREFIX", "INIT_MARK"],
        file=EMIT_REL,
        exposure="pre-lock-unknown",
        human="unknown",
        evidence=[
            _e("research/receipts/ix65-same-obligation-and-phases.md",
               "IX.65 measurement phase markers; instrumentation text, no proof lemma content"),
            CONSULTED_0002,
        ],
        notes="Measurement-mode csat_mark instrumentation; pre-lock with no withholding record.",
    )
    specs += _const_spec(
        names=["MEASURE_PREAMBLE_PORTABLE", "MEASURE_PREAMBLE_INSTRUMENTED"],
        file=EMIT_REL,
        exposure="pre-lock-unknown",
        human="unknown",
        evidence=[
            _e("research/receipts/xxx-state-propagation-feasibility.md",
               "portable measurement hooks discussion; instrumentation preamble, not proof text"),
            CONSULTED_0002,
        ],
        notes="Measurement-hook OCaml preamble; pre-lock with no withholding record.",
    )
    specs += _const_spec(
        names=["WORD_BYTE_REVERSE_ARM_CLOSE", "WORD_BYTE_REVERSE_X86_CLOSE"],
        file=EMIT_REL,
        exposure="pre-lock-unknown",
        human="unknown",
        evidence=[
            _e("research/receipts/xcii35-word-functional.md",
               "§3.3 and §6 lines 243-272: the byte-reverse closes share at most a simulation line with upstream; structural classification, no human-proof consultation recorded"),
            CONSULTED_0002,
        ],
        notes="Structural word-byte-reverse close (XCII.35); pre-lock, no committed statement that the human proof was not read, so exposure remains unknown.",
    )
    specs += _const_spec(
        owners=[
            ("TAIL", "break_p3_chain", "fn break_p3_chain"),
            ("TAIL", "break_accumulator_chain", "fn break_accumulator_chain"),
            ("TAIL", "break_zero_trip_close", "fn break_zero_trip_close"),
        ],
        file=EMIT_REL,
        exposure="pre-lock-unknown",
        human="unknown",
        evidence=[
            _e("research/receipts/xcii236-strict-controls.md",
               "negative-control tail strings for the strict tests; no proof lemma content"),
            _e("research/receipts/xcii245-zero-trip.md",
               "break_zero_trip_close negative control"),
            CONSULTED_0002,
        ],
        notes="Local negative-control literal used by strict/break controls; pre-lock unknown exposure.",
    )
    specs += _const_spec(
        names=["MADD_PROLOGUE_BRANCH_HELPERS"],
        file=EMIT_REL,
        exposure="pre-lock-unknown",
        human="unknown",
        evidence=[
            _e("research/receipts/xcii224-ensures.md",
               "§2: generic inline lemmas (MADD_VAL_CSEL_MIN/SUB/LS_PURE) added for the decoded b.ls residual; no human proof cited"),
            CONSULTED_0002,
        ],
        notes="Residual/decoded-derivation helpers (XCII.224); pre-decision-0002, no withholding record, exposure unknown.",
    )
    specs += _const_spec(
        names=["MADD_ACC_CLOSE_HELPERS"],
        file=EMIT_REL,
        exposure="pre-lock-unknown",
        human="unknown",
        evidence=[
            _e("research/receipts/xcii239-close.md",
               "§2/§3: MADD_ADC_CARRY and MADD_ACC_FOLD added from the prologue residual; proved in the local probe"),
            CONSULTED_0002,
        ],
        notes="Residual-derived madd accumulator helpers (XCII.239); pre-lock unknown exposure.",
    )
    specs += _const_spec(
        names=["MADD_ZERO_TRIP_HELPERS", "MADD_ZERO_TRIP_CLOSE_TEMPLATE"],
        file=EMIT_REL,
        exposure="pre-lock-unknown",
        human="unknown",
        evidence=[
            _e("research/receipts/xcii245-zero-trip.md",
               "§1/§2: verified probe proofs MADD_ACC_FOLD/ZT_FOLD/NSUM_APPEND_I and the goal-1 close template"),
            CONSULTED_0002,
        ],
        notes="Zero-trip probe/residual close (XCII.245); pre-lock unknown exposure.",
    )
    specs += _const_spec(
        names=["MADD_ZERO_TRIP_X86_CLOSE_TEMPLATE"],
        file=EMIT_REL,
        exposure="pre-lock-unknown",
        human="unknown",
        evidence=[
            _e("research/receipts/xcii428-store-frame.md",
               "§2/§3: general STORE_FRAME_CONSERVATION lemma and register-only store-frame instantiation derived from decoded operations"),
            CONSULTED_0002,
        ],
        notes="Register-only store-frame close derived from the decoded operations (XCII.428); pre-lock unknown exposure.",
    )
    specs += _const_spec(
        names=[
            "X86_EXIT_CONSERVATION_CLOSE_TEMPLATE",
            "EXIT_BITVAL_CONG_LEMMA",
            "EXIT_STORE_CARRY_LEMMA",
            "EXIT_SHIFT_CARRY_LEMMA",
            "EXIT_SHIFT_NO_TOP_LEMMA",
            "EXIT_TOP_BOUND_LEMMA",
            "EXIT_SUM_BOUND_LEMMA",
        ],
        file=EMIT_REL,
        exposure="pre-lock-unknown",
        human="unknown",
        evidence=[
            _e("research/receipts/xcii435-exit-carrier.md",
               "§5: decoded x86 exit conservation close corrected from sealed residual errors; general kernel lemmas"),
            CONSULTED_0002,
        ],
        notes="Decoded x86 exit-conservation close and general lemmas (T11.71.3f / XCII.435); pre-lock unknown exposure.",
    )
    specs += _const_spec(
        names=["MADD_X86_INIT_HELPERS"],
        file=EMIT_REL,
        exposure="pre-lock-unknown",
        human="unknown",
        evidence=[
            _e("research/receipts/xcii427-zero-trip-routing.md",
               "§2/§3: INNER_INIT_WORD_ADD/RBX etc. derived from the zero-trip initialisation residual"),
            CONSULTED_0002,
        ],
        notes="Zero-trip routing helpers derived from the residual (XCII.427); pre-lock unknown exposure.",
    )
    specs += _const_spec(
        names=["X86_PADOWN_BRANCH_HELPERS"],
        file=EMIT_REL,
        exposure="pre-lock-unknown",
        human="unknown",
        evidence=[
            _e("research/receipts/xcii364-x86-madd.md",
               "T11.63.5 generic x86 branch-resolution obligation (INNER_JBE_WORD/TAKEN_*)"),
            CONSULTED_0002,
        ],
        notes="Generic x86 branch-resolution helpers (XCII.364); pre-lock unknown exposure.",
    )
    specs += _const_spec(
        names=["PASS_CLOSE_TACTIC", "PASS_CLOSE_TACTIC_DIAGNOSTIC"],
        file="src/tools/arith_derive/pass_close.rs",
        exposure="pre-lock-local-source",
        human="no: ported verbatim from the programme's own verified .bench/xcii437/closing_v6.ml; upstream proof read=no",
        evidence=[
            _e("research/receipts/xcii437-pass-contribution.md",
               "§16: local closing_v6.ml verified closing"),
            _e("research/receipts/xcii438-emitter-closing.md",
               "§3 lines 50-96: PASS_CLOSE_TACTIC embedded verbatim from closing_v6.ml; line 340 upstream proof was not read"),
            _e("research/receipts/xcii442-hand-authored-texts.md",
               "PASS_CLOSE_TACTIC recorded as hand-authored closing template"),
            CONSULTED_0002,
        ],
        notes="Local programme closing, not a human proof; pre-decision-0002 so no withholding record. PASS_CLOSE_TACTIC_DIAGNOSTIC is the same closing with diagnostic wrapping.",
    )
    specs += _const_spec(
        names=["PRODUCT_BRIDGE_LEMMA"],
        file="src/tools/arith_derive/exit_frame.rs",
        exposure="pre-lock-unknown",
        human="unknown",
        evidence=[
            _e("research/receipts/xcii429-nested-conservation.md",
               "NESTED_PRODUCT_BRIDGE from the nested conservation work"),
            CONSULTED_0002,
        ],
        notes="General product-bridge lemma (T11.71.3b); pre-lock unknown exposure.",
    )
    specs += _const_spec(
        names=["PASS_TRANSPORT_LEMMA", "PASS_STEP_LEMMA"],
        file="src/tools/arith_derive/pass_conservation.rs",
        exposure="pre-lock-unknown",
        human="unknown",
        evidence=[
            _e("research/receipts/xcii429-nested-conservation.md",
               "nested pass-transport/step lemmas (T11.71.3)"),
            _e("research/receipts/xcii435-exit-carrier.md",
               "exit carrier consumes the nested pass transport"),
            CONSULTED_0002,
        ],
        notes="Nested pass conservation lemmas (T11.71.3); pre-lock unknown exposure.",
    )
    specs += _const_spec(
        names=[
            "MONT_UNGUARDED_MASK_TACTIC",
            "MONT_UNGUARDED_CONDITIONAL_TACTIC",
        ],
        file="src/tools/arith_derive/mont_unguarded_primitives.rs",
        exposure="post-lock-no-human-proof-recorded",
        human="no",
        evidence=[
            _e("research/receipts/xcii681-x86-deamont-dis-ch-tac.md",
               "§10: no human proof file was opened or read during the XCII.681 unguarded construction"),
            _e("research/receipts/xcii700-mont-unguarded-primitives.md",
               "T11.112.2 extracted the closes into typed primitives; no human proof read"),
            CONSULTED_0002,
        ],
        notes="Post-lock unguarded close templates; XCII.681 introduced the text, XCII.700 moved it into typed primitives. No human proof consultation recorded; not an independence claim.",
        introducing_token="MONT_UNGUARDED_MASK_TACTIC",
        introducing_paths=[
            EMIT_REL,
            "src/tools/arith_derive/mont_unguarded_primitives.rs",
        ],
    )
    specs += _const_spec(
        names=["TACTIC_ADD_REF", "TACTIC_SUB", "TACTIC_NEG", "TACTIC_ADD_P384"],
        file="src/tools/inline_answer.rs",
        exposure="pre-lock-unknown",
        human="unknown",
        evidence=[
            _e("research/receipts/slice-b-rust-emitters.md",
               "Slice D Rust port of the research Python files; no human proof consultation recorded"),
            CONSULTED_0002,
        ],
        notes="Inline-answer phrase tactics ported in Slice D; not emitted by the current accepted route templates (scanned related source).",
    )

    by_key = {}
    for spec in specs:
        key = (spec["file"], spec["name"], spec["owner"])
        if key in by_key:
            raise SystemExit(f"template_provenance: duplicate registry key {key}")
        by_key[key] = spec

    dynamic_by_id = {}
    for item in DYNAMIC_TEMPLATES:
        spec = dict(item)
        spec["legacy_exposure_class"] = LEGACY_BY_ORIGIN[spec["exposure_class"]]
        spec["evidence"] = [{"path": p, "role": r} for p, r in spec["evidence"]]
        spec["kind"] = "dynamic-template-fn"
        dynamic_by_id[spec["id"]] = spec

    groups = {}
    for item in FILE_GROUPS:
        spec = dict(item)
        spec["legacy_exposure_class"] = LEGACY_BY_ORIGIN[spec["exposure_class"]]
        spec["evidence"] = [{"path": p, "role": r} for p, r in spec["evidence"]]
        spec["kind"] = "file-group"
        groups[spec["id"]] = spec
    return by_key, dynamic_by_id, groups


# ---------------------------------------------------------------------------
# Source parsing
# ---------------------------------------------------------------------------

CONST_DECL_RE = re.compile(
    r"^([ \t]*)(pub[ \t]+)?const[ \t]+([A-Za-z0-9_]+)[ \t]*:[ \t]*&str[ \t]*=[ \t]*",
    re.MULTILINE,
)
FUNC_RE_CACHE: dict[str, re.Pattern] = {}

PROOF_MARKERS = (
    "prove",
    "TAC",
    "THEN",
    "MAP_EVERY",
    "REWRITE",
    "SUBGOAL_THEN",
    "MATCH_MP_TAC",
    "GEN_TAC",
    "DISCH",
    "CONJ_TAC",
    "ARITH_TAC",
)


def _sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _line_of(text: str, index: int) -> int:
    return text.count("\n", 0, index) + 1


def _skip_trivia(text: str, i: int) -> int:
    n = len(text)
    while i < n:
        if text[i] in " \t\r\n":
            i += 1
        elif text.startswith("//", i):
            j = text.find("\n", i)
            i = n if j < 0 else j + 1
        elif text.startswith("/*", i):
            depth = 1
            i += 2
            while i < n and depth:
                if text.startswith("/*", i):
                    depth += 1
                    i += 2
                elif text.startswith("*/", i):
                    depth -= 1
                    i += 2
                else:
                    i += 1
        else:
            break
    return i


def _scan_rust_string(text: str, i: int):
    """If a Rust string/raw-string starts at i, return (decoded, next_index)."""
    n = len(text)
    # raw string: r"..." or r#"..."# (also br#? not expected)
    if text.startswith("r", i):
        j = i + 1
        hashes = 0
        while j < n and text[j] == "#":
            hashes += 1
            j += 1
        if j < n and text[j] == '"':
            start = j + 1
            end_marker = '"' + "#" * hashes
            k = text.find(end_marker, start)
            if k < 0:
                raise ValueError("unterminated raw string")
            return text[start:k], k + len(end_marker)
    if text.startswith('"', i):
        j = i + 1
        out = []
        while j < n:
            c = text[j]
            if c == "\\":
                nxt = text[j + 1] if j + 1 < n else ""
                mapping = {
                    "n": "\n",
                    "t": "\t",
                    "r": "\r",
                    '"': '"',
                    "'": "'",
                    "\\": "\\",
                    "\n": "",
                }
                out.append(mapping.get(nxt, nxt))
                j += 2
            elif c == '"':
                return "".join(out), j + 1
            else:
                out.append(c)
                j += 1
        raise ValueError("unterminated string")
    return None, i


def _find_statement_end(text: str, start: int) -> int:
    """Index of the top-level ';' after a const initializer."""
    i = start
    n = len(text)
    depth = 0
    while i < n:
        if text.startswith("//", i):
            j = text.find("\n", i)
            i = n if j < 0 else j + 1
            continue
        if text.startswith("/*", i):
            depth_comment = 1
            i += 2
            while i < n and depth_comment:
                if text.startswith("/*", i):
                    depth_comment += 1
                    i += 2
                elif text.startswith("*/", i):
                    depth_comment -= 1
                    i += 2
                else:
                    i += 1
            continue
        if text[i] == "r" and i + 1 < n and (text[i + 1] == '"' or text[i + 1] == "#"):
            _, nxt = _scan_rust_string(text, i)
            i = nxt
            continue
        if text[i] == '"':
            _, nxt = _scan_rust_string(text, i)
            i = nxt
            continue
        c = text[i]
        if c in "([{":
            depth += 1
        elif c in ")]}":
            depth = max(0, depth - 1)
        elif c == ";" and depth == 0:
            return i
        i += 1
    raise ValueError("unterminated statement")


def _is_proof_string(name: str, value: str, kind: str, expr_src: str) -> bool:
    if name.endswith("_QUERY") or name in ("ML", "UNOPT_QUERY", "OPT_QUERY"):
        return False
    if name in (
        "PHASE_PREFIX",
        "INIT_MARK",
        "MEASURE_PREAMBLE_PORTABLE",
        "MEASURE_PREAMBLE_INSTRUMENTED",
    ):
        return True
    if value is not None and value.lstrip().startswith("`!"):
        return False
    if value is not None:
        if kind == "raw" and "\n" in value:
            return True
        return any(marker in value for marker in PROOF_MARKERS)
    # macro/concat/expression initializer: only known explicit template forms
    if name in (
        "PASS_CLOSE_TACTIC",
        "PASS_CLOSE_TACTIC_DIAGNOSTIC",
        "MONT_UNGUARDED_MASK_TACTIC",
        "MONT_UNGUARDED_CONDITIONAL_TACTIC",
    ):
        return True
    return any(marker in expr_src for marker in PROOF_MARKERS)


def _enclosing_fn(lines: list[str], line_no: int) -> str | None:
    for j in range(line_no - 2, -1, -1):
        m = re.match(r"^[ \t]*fn[ \t]+([A-Za-z0-9_]+)\b", lines[j])
        if m:
            return m.group(1)
    return None


def scan_file_templates(root: Path, rel: str) -> list[dict]:
    path = root / rel
    text = path.read_text(encoding="utf-8")
    lines = text.splitlines()
    found = []
    for m in CONST_DECL_RE.finditer(text):
        name = m.group(3)
        indent = m.group(1)
        start_line = _line_of(text, m.start())
        value_start = _skip_trivia(text, m.end())
        decoded, after_literal = _scan_rust_string(text, value_start)
        kind = "raw" if text.startswith("r", value_start) else "normal"
        if decoded is None:
            # expression (macro/concat/include_str): find statement end
            kind = "expr"
            stmt_end = _find_statement_end(text, value_start)
            expr_src = text[value_start:stmt_end]
            if not _is_proof_string(name, None, "expr", expr_src):
                continue
            end_line = _line_of(text, stmt_end)
            span = text[m.start() : stmt_end + 1]
            entry = {
                "name": name,
                "file": rel,
                "kind": "const",
                "owner": _enclosing_fn(lines, start_line) if indent else None,
                "start_line": start_line,
                "end_line": end_line,
                "bytes": len(span.encode("utf-8")),
                "text_sha256": _sha256(span.encode("utf-8")),
                "hash_kind": "source-span",
                "source_span_sha256": _sha256(span.encode("utf-8")),
                "source_literal": None,
            }
        else:
            stmt_end = _find_statement_end(text, after_literal)
            end_line = _line_of(text, stmt_end)
            if not _is_proof_string(name, decoded, kind, ""):
                continue
            span = text[m.start() : stmt_end + 1]
            entry = {
                "name": name,
                "file": rel,
                "kind": "const",
                "owner": _enclosing_fn(lines, start_line) if indent else None,
                "start_line": start_line,
                "end_line": end_line,
                "bytes": len(decoded.encode("utf-8")),
                "text_sha256": _sha256(decoded.encode("utf-8")),
                "hash_kind": "decoded-literal",
                "source_span_sha256": _sha256(span.encode("utf-8")),
                "source_literal": decoded,
            }
        found.append(entry)
    return found


def _brace_end(lines: list[str], start_line: int) -> int:
    """Return 1-based end line of the function starting at/after start_line."""
    depth = 0
    seen = False
    in_block_comment = False
    for idx in range(start_line - 1, len(lines)):
        line = lines[idx]
        i = 0
        while i < len(line):
            if in_block_comment:
                end = line.find("*/", i)
                if end < 0:
                    break
                in_block_comment = False
                i = end + 2
                continue
            if line.startswith("//", i):
                break
            if line.startswith("/*", i):
                in_block_comment = True
                i += 2
                continue
            c = line[i]
            if c == '"':
                # naive string skip; enough for brace counting in these fns
                i += 1
                while i < len(line):
                    if line[i] == "\\":
                        i += 2
                    elif line[i] == '"':
                        i += 1
                        break
                    else:
                        i += 1
                continue
            if c == "{":
                depth += 1
                seen = True
            elif c == "}":
                depth -= 1
                if seen and depth == 0:
                    return idx + 1
            i += 1
    raise ValueError(f"unterminated function at line {start_line}")


def scan_dynamic_templates(root: Path, dynamic_specs: dict[str, dict]) -> list[dict]:
    text = (root / EMIT_REL).read_text(encoding="utf-8")
    lines = text.splitlines()
    found = []
    for tid in sorted(dynamic_specs):
        spec = dynamic_specs[tid]
        symbol = spec["symbol"]
        pat = re.compile(r"^[ \t]*fn[ \t]+" + re.escape(symbol) + r"\b")
        hit = None
        for idx, line in enumerate(lines):
            if pat.match(line):
                hit = idx + 1
                break
        if hit is None:
            raise SystemExit(f"template_provenance: dynamic symbol missing: {symbol}")
        end_line = _brace_end(lines, hit)
        span = "\n".join(lines[hit - 1 : end_line]) + "\n"
        found.append(
            {
                "id": tid,
                "name": spec["name"],
                "file": EMIT_REL,
                "kind": "dynamic-template-fn",
                "symbol": symbol,
                "owner": None,
                "start_line": hit,
                "end_line": end_line,
                "bytes": len(span.encode("utf-8")),
                "text_sha256": _sha256(span.encode("utf-8")),
                "hash_kind": "function-source-span",
                "source_span_sha256": _sha256(span.encode("utf-8")),
                "source_literal": None,
            }
        )
    return found


def template_id_for(entry: dict) -> str:
    if entry.get("kind") == "dynamic-template-fn":
        return entry["id"]
    if entry.get("id"):
        return entry["id"]
    rel = entry["file"]
    if rel == EMIT_REL:
        rel = "emit.rs"
    name = entry["name"]
    if entry.get("owner"):
        return f"{rel}::{name}#{entry['owner']}"
    return f"{rel}::{name}"


def _helpers_in(text: str) -> tuple[list[str], list[str]]:
    refs = sorted({h for h in KNOWN_HELPERS if re.search(r"\b" + re.escape(h) + r"\b", text)})
    defs = sorted(
        set(re.findall(r"let\s+([A-Za-z_][A-Za-z0-9_']*)\s*=\s*(?:prove|WORD_RULE)", text))
        & set(KNOWN_HELPERS)
    )
    return refs, defs


def git_introducing_file(root: Path, rel: str) -> dict:
    argv = [
        "git",
        "--no-pager",
        "log",
        "--reverse",
        "--format=%H|%ad|%s",
        "--date=short",
        "--diff-filter=A",
        "--",
        rel,
    ]
    method = " ".join(argv)
    try:
        proc = subprocess.run(
            argv, cwd=str(root), capture_output=True, text=True, timeout=60
        )
    except (OSError, subprocess.SubprocessError) as exc:
        return {
            "commit": "unknown",
            "date": "unknown",
            "subject": "unknown",
            "method": method,
            "output": f"error: {exc}",
            "history_status": "unknown",
        }
    lines = [ln for ln in proc.stdout.splitlines() if ln.strip()]
    if proc.returncode != 0 or not lines:
        return {
            "commit": "unknown",
            "date": "unknown",
            "subject": "unknown",
            "method": method,
            "output": (proc.stderr or proc.stdout).strip() or "(no output)",
            "history_status": "unknown",
        }
    parts = lines[0].split("|", 2)
    commit = parts[0] if parts else "unknown"
    date = parts[1] if len(parts) > 1 else "unknown"
    subject = parts[2] if len(parts) > 2 else "unknown"
    return {
        "commit": commit,
        "date": date,
        "subject": subject,
        "method": method,
        "output": lines[0],
        "history_status": "determined" if re.fullmatch(r"[0-9a-f]{40}", commit) else "unknown",
    }


def git_introducing_file_iso(root: Path, rel: str) -> dict:
    """Introducing commit of a path with full ISO commit timestamp."""
    argv = [
        "git",
        "--no-pager",
        "log",
        "--reverse",
        "--format=%H|%cI|%s",
        "--diff-filter=A",
        "--",
        rel,
    ]
    method = " ".join(argv)
    try:
        proc = subprocess.run(
            argv, cwd=str(root), capture_output=True, text=True, timeout=60
        )
    except (OSError, subprocess.SubprocessError) as exc:
        return {
            "commit": "unknown",
            "timestamp": "unknown",
            "date": "unknown",
            "subject": "unknown",
            "method": method,
            "output": f"error: {exc}",
            "history_status": "unknown",
        }
    lines = [ln for ln in proc.stdout.splitlines() if ln.strip()]
    if proc.returncode != 0 or not lines:
        return {
            "commit": "unknown",
            "timestamp": "unknown",
            "date": "unknown",
            "subject": "unknown",
            "method": method,
            "output": (proc.stderr or proc.stdout).strip() or "(no output)",
            "history_status": "unknown",
        }
    parts = lines[0].split("|", 2)
    commit = parts[0] if parts else "unknown"
    timestamp = parts[1] if len(parts) > 1 else "unknown"
    subject = parts[2] if len(parts) > 2 else "unknown"
    return {
        "commit": commit,
        "timestamp": timestamp,
        "date": timestamp[:10] if len(timestamp) >= 10 else "unknown",
        "subject": subject,
        "method": method,
        "output": lines[0],
        "history_status": "determined" if re.fullmatch(r"[0-9a-f]{40}", commit) else "unknown",
    }


def git_introducing_token_iso(root: Path, token: str, paths: list[str]) -> dict:
    """First commit adding/removing ``token`` in ``paths``, full ISO time."""
    argv = [
        "git",
        "--no-pager",
        "log",
        "--reverse",
        "--format=%H|%cI|%s",
        "-S",
        token,
        "--",
        *paths,
    ]
    method = " ".join(
        repr(a) if any(ch in a for ch in " []'\"()&|;") else a for a in argv
    )
    try:
        proc = subprocess.run(
            argv, cwd=str(root), capture_output=True, text=True, timeout=120
        )
    except (OSError, subprocess.SubprocessError) as exc:
        return {
            "commit": "unknown",
            "timestamp": "unknown",
            "date": "unknown",
            "subject": "unknown",
            "method": method,
            "output": f"error: {exc}",
            "history_status": "unknown",
        }
    lines = [ln for ln in proc.stdout.splitlines() if ln.strip()]
    if proc.returncode != 0 or not lines:
        return {
            "commit": "unknown",
            "timestamp": "unknown",
            "date": "unknown",
            "subject": "unknown",
            "method": method,
            "output": (proc.stderr or proc.stdout).strip() or "(no output)",
            "history_status": "unknown",
        }
    parts = lines[0].split("|", 2)
    commit = parts[0] if parts else "unknown"
    timestamp = parts[1] if len(parts) > 1 else "unknown"
    subject = parts[2] if len(parts) > 2 else "unknown"
    return {
        "commit": commit,
        "timestamp": timestamp,
        "date": timestamp[:10] if len(timestamp) >= 10 else "unknown",
        "subject": subject,
        "method": method,
        "output": lines[0],
        "history_status": "determined" if re.fullmatch(r"[0-9a-f]{40}", commit) else "unknown",
    }


def git_introducing(root: Path, token: str, paths: list[str]) -> dict:
    argv = [
        "git",
        "--no-pager",
        "log",
        "--reverse",
        "--format=%H|%ad|%s",
        "--date=short",
        "-S",
        token,
        "--",
        *paths,
    ]
    method = " ".join(
        repr(a) if any(ch in a for ch in " []'\"()&|;") else a for a in argv
    )
    try:
        proc = subprocess.run(
            argv, cwd=str(root), capture_output=True, text=True, timeout=60
        )
    except (OSError, subprocess.SubprocessError) as exc:
        return {
            "commit": "unknown",
            "date": "unknown",
            "subject": "unknown",
            "method": method,
            "output": f"error: {exc}",
            "history_status": "unknown",
        }
    lines = [ln for ln in proc.stdout.splitlines() if ln.strip()]
    if proc.returncode != 0 or not lines:
        return {
            "commit": "unknown",
            "date": "unknown",
            "subject": "unknown",
            "method": method,
            "output": (proc.stderr or proc.stdout).strip() or "(no output)",
            "history_status": "unknown",
        }
    first = lines[0]
    parts = first.split("|", 2)
    commit = parts[0] if parts else "unknown"
    date = parts[1] if len(parts) > 1 else "unknown"
    subject = parts[2] if len(parts) > 2 else "unknown"
    return {
        "commit": commit,
        "date": date,
        "subject": subject,
        "method": method,
        "output": first,
        "history_status": "determined" if re.fullmatch(r"[0-9a-f]{40}", commit) else "unknown",
    }


def build_map(root: Path) -> dict:
    root = Path(root)
    const_specs, dynamic_specs, file_groups = build_registry()

    scanned = []
    for rel in SCAN_FILES:
        scanned.extend(scan_file_templates(root, rel))
    scanned.extend(scan_dynamic_templates(root, dynamic_specs))

    used_keys = set()
    templates = []
    for entry in scanned:
        if entry["kind"] == "dynamic-template-fn":
            tid = entry["id"]
            spec = dynamic_specs.get(tid)
        else:
            key = (entry["file"], entry["name"], entry.get("owner"))
            tid = template_id_for(entry)
            spec = const_specs.get(key)
            if spec is not None:
                used_keys.add(key)
        if spec is None:
            raise SystemExit(
                "template_provenance: unmapped template in scanned source: "
                f"{template_id_for(entry)} at {entry['file']}:{entry['start_line']}"
            )
        token = spec.get("introducing_token") or f"const {entry['name']}"
        paths = spec.get("introducing_paths") or [entry["file"]]
        history = git_introducing(root, token, paths)
        exposure = spec["exposure_class"]
        if exposure not in ORIGIN_EXPOSURE_CLASSES:
            raise SystemExit(f"template_provenance: bad exposure class {exposure!r}")
        if history["history_status"] == "unknown":
            exposure = "unknown-needs-review"
            notes = spec.get("notes", "") + " Exposure downgraded to unknown-needs-review because the introducing commit could not be determined."
        else:
            notes = spec.get("notes", "")
        source_text = entry.get("source_literal") or ""
        if not source_text:
            # For macro/dynamic entries, search the function/source span so
            # helper names and definitions are still reported from the source.
            path = root / entry["file"]
            lines = path.read_text(encoding="utf-8").splitlines()
            source_text = "\n".join(lines[entry["start_line"] - 1 : entry["end_line"]])
        refs, defs = _helpers_in(source_text)
        item = {
            "id": tid,
            "name": entry["name"],
            "file": entry["file"],
            "kind": entry["kind"],
            "owner": entry.get("owner"),
            "symbol": entry.get("symbol"),
            "start_line": entry["start_line"],
            "end_line": entry["end_line"],
            "bytes": entry["bytes"],
            "text_sha256": entry["text_sha256"],
            "hash_kind": entry["hash_kind"],
            "source_span_sha256": entry["source_span_sha256"],
            "introducing_commit": history["commit"],
            "introducing_commit_date": history["date"],
            "introducing_subject": history["subject"],
            "introducing_method": history["method"],
            "introducing_output": history["output"],
            "history_status": history["history_status"],
            "exposure_class": exposure,
            "legacy_exposure_class": LEGACY_BY_ORIGIN[exposure],
            "human_proof_consulted": spec["human_proof_consulted"],
            "independently_built": False,
            "source_tagging": "comment"
            if entry["file"] in TAG_FILES
            else "not-tagged-content-addressed",
            "proof_local_helpers": refs,
            "proof_local_helper_defs": defs,
            "evidence": spec["evidence"],
            "notes": notes,
        }
        templates.append(item)

    # Sanity: every curated const spec was matched by the scanner.
    missing = sorted(set(const_specs) - used_keys)
    if missing:
        raise SystemExit(f"template_provenance: curated template not found in source: {missing}")

    # File-level related lemma/template sources.
    related = []
    for gid in sorted(file_groups):
        spec = file_groups[gid]
        path = root / spec["path"]
        if not path.is_file():
            raise SystemExit(f"template_provenance: missing related source {spec['path']}")
        data = path.read_bytes()
        history = git_introducing_file(root, spec["path"])
        exposure = spec["exposure_class"]
        if history["history_status"] == "unknown":
            exposure = "unknown-needs-review"
        related.append(
            {
                "id": gid,
                "name": spec["path"].split("/")[-1],
                "path": spec["path"],
                "kind": "file-group",
                "bytes": len(data),
                "sha256": _sha256(data),
                "introducing_commit": history["commit"],
                "introducing_commit_date": history["date"],
                "introducing_subject": history["subject"],
                "introducing_method": history["method"],
                "introducing_output": history["output"],
                "history_status": history["history_status"],
                "exposure_class": exposure,
                "legacy_exposure_class": LEGACY_BY_ORIGIN[exposure],
                "human_proof_consulted": spec["human_proof_consulted"],
                "independently_built": False,
                "source_tagging": "not-tagged-content-addressed",
                "evidence": spec["evidence"],
                "notes": spec["notes"],
            }
        )

    templates.sort(key=lambda item: (item["file"], item["start_line"], item["id"]))
    related.sort(key=lambda item: item["id"])

    # Ensure evidence paths exist (and are never .bench proof paths).
    for item in templates + related:
        if not item["evidence"]:
            raise SystemExit(f"template_provenance: empty evidence for {item['id']}")
        for ev in item["evidence"]:
            rel = ev["path"]
            if rel.startswith(".bench/") or "/proofs/" in rel or "/ml_files/" in rel:
                raise SystemExit(
                    f"template_provenance: forbidden evidence path {rel!r} for {item['id']}"
                )
            if not (root / rel).exists():
                raise SystemExit(
                    f"template_provenance: missing evidence path {rel!r} for {item['id']}"
                )

    # Template-to-row mapping is attached after row derivation.
    return {
        "schema": SCHEMA_ID,
        "generated_by": "tools/template_provenance.py",
        "scope": {
            "scanned_files": list(SCAN_FILES),
            "tagged_files": list(TAG_FILES),
            "template_definition": (
                "every const &str in the scanned files that is a multiline raw "
                "proof/template string, a proof/tactic-bearing string, or a known "
                "explicit template macro/concat constant; plus the dynamic "
                "template functions in src/tools/emit.rs; queries/statements and "
                "plain config strings are excluded"
            ),
            "hash_definition": (
                "text_sha256 is the SHA-256 of the decoded literal text for "
                "literal constants and of the declaration/function source span "
                "for macro/concat/dynamic templates; bytes is the decoded literal "
                "length or the source-span length"
            ),
        },
        "exposure_classes": {name: LEGACY_BY_ORIGIN[name] for name in ORIGIN_EXPOSURE_CLASSES},
        "counts": {},
        "templates": templates,
        "related_lemma_sources": related,
        "accepted_rows_by_template": {},
        "unknown_or_mixed": {},
    }


# ---------------------------------------------------------------------------
# Row-level propagation
# ---------------------------------------------------------------------------

CONSTRUCTION_RECORD_TEMPLATES = {
    "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT": [
        ("tools/cmadd_tactic_template.ml", "construction-record hand-authored-text CMADD_TACTIC_TEMPLATE"),
        ("tools/cmadd_library_check.ml", "construction-record hand-authored-text CMADD_LIBRARY_CHECK"),
        ("tools/cmadd_m1_library_check.ml", "construction-record hand-authored-text CMADD_M1_LIBRARY_CHECK"),
        ("src/tools/arith_derive/cmadd_primitives.rs", "construction-record hand-authored-text CMADD_M1_LIBRARY_CHECK"),
        ("src/tools/arith_derive/structured_answer.rs", "construction-record hand-authored-text CMADD_ANSWER_ASSEMBLY"),
        ("src/tools/arith_derive/cmadd.rs", "construction-record evidence emitter assembly module"),
    ],
    "x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT": [
        ("src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_CONDITIONAL_TACTIC",
         "construction-record hand-authored-text MONT_UNGUARDED_CONDITIONAL_TACTIC"),
        ("emit.rs::dynamic::MONT_UNGUARDED_CLOSE", "emitter dispatch mont_reduction_close_unguarded"),
    ],
    "x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT": [
        ("src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_MASK_TACTIC",
         "construction-record hand-authored-text MONT_UNGUARDED_MASK_TACTIC"),
        ("emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS", "construction-record hand-authored-text MONT_SHIFT_CANCEL_LEMMAS"),
        ("emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION", "construction-record hand-authored-text MONT_SHIFT_CANCEL_SIMULATION"),
        ("emit.rs::dynamic::MONT_UNGUARDED_CLOSE", "emitter dispatch mont_reduction_close_unguarded"),
    ],
    "x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT": [
        ("src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_MASK_TACTIC",
         "construction-record hand-authored-text MONT_UNGUARDED_MASK_TACTIC"),
        ("emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS", "construction-record hand-authored-text MONT_SHIFT_CANCEL_LEMMAS"),
        ("emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION", "construction-record hand-authored-text MONT_SHIFT_CANCEL_SIMULATION"),
        ("emit.rs::dynamic::MONT_UNGUARDED_CLOSE", "emitter dispatch mont_reduction_close_unguarded"),
    ],
    "x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT": [
        ("emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS", "construction-record hand-authored-text MONT_SHIFT_CANCEL_LEMMAS"),
        ("emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION", "construction-record hand-authored-text MONT_SHIFT_CANCEL_SIMULATION"),
        ("emit.rs::dynamic::MONT_SHIFT_CANCEL_CLOSE", "construction-record hand-authored-text MONT_SHIFT_CANCEL_CLOSE"),
    ],
    "x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT": [
        ("emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS", "construction-record hand-authored-text MONT_SHIFT_CANCEL_LEMMAS"),
        ("emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION", "construction-record hand-authored-text MONT_SHIFT_CANCEL_SIMULATION"),
        ("emit.rs::dynamic::MONT_SHIFT_CANCEL_CLOSE", "construction-record hand-authored-text MONT_SHIFT_CANCEL_CLOSE"),
    ],
    "x86.bignum_madd.BIGNUM_MADD_CORRECT": [
        ("src/tools/arith_derive/pass_close.rs::PASS_CLOSE_TACTIC", "construction-record hand-authored-text PASS_CLOSE_TACTIC"),
        ("src/tools/arith_derive/pass_close_primitives.rs", "construction-record hand-authored-text PASS_CLOSE_PRIMITIVES"),
        ("emit.rs::MADD_PROLOGUE_BRANCH_HELPERS", "answer helper marker MADD_VAL_CSEL_MIN"),
        ("emit.rs::MADD_ZERO_TRIP_HELPERS", "answer helper marker ZT_FOLD/NSUM_APPEND_I"),
        ("emit.rs::MADD_ZERO_TRIP_X86_CLOSE_TEMPLATE", "answer marker STORE_FRAME_CONSERVATION"),
        ("emit.rs::X86_EXIT_CONSERVATION_CLOSE_TEMPLATE", "answer comment marker normalise the two carry bits"),
        ("emit.rs::EXIT_BITVAL_CONG_LEMMA", "answer marker let BITVAL_CONG = prove"),
        ("emit.rs::EXIT_STORE_CARRY_LEMMA", "answer marker let STORE_FRAME_CARRY = prove"),
        ("emit.rs::EXIT_SHIFT_CARRY_LEMMA", "answer marker let STORE_FRAME_SHIFT_CARRY = prove"),
        ("emit.rs::EXIT_SHIFT_NO_TOP_LEMMA", "answer marker let MADD_SHIFT_NO_TOP = prove"),
        ("emit.rs::EXIT_TOP_BOUND_LEMMA", "answer marker let MADD_EXIT_TOP_BOUND_X = prove"),
        ("emit.rs::EXIT_SUM_BOUND_LEMMA", "answer marker let MADD_EXIT_SUM_BOUND = prove"),
        ("emit.rs::MADD_X86_INIT_HELPERS", "answer marker INNER_INIT_WORD_ADD/INNER_INIT_RBX"),
        ("emit.rs::X86_PADOWN_BRANCH_HELPERS", "answer marker INNER_JBE_WORD"),
    ],
}

MONT_ARM_RULES = {
    "arm": {
        "BIGNUM_MONTMUL_P256_ALT_CORRECT": "emit.rs::MONT_P256_MUL_CLOSE",
        "BIGNUM_AMONTMUL_P256_ALT_CORRECT": "emit.rs::MONT_AMONTMUL_P256_ALT_CLOSE",
        "BIGNUM_MONTMUL_P384_ALT_CORRECT": "emit.rs::MONT_P384_MUL_CLOSE",
        "BIGNUM_AMONTMUL_P384_ALT_CORRECT": "emit.rs::MONT_AMONTMUL_P384_ALT_CLOSE",
        "BIGNUM_MONTMUL_P521_ALT_CORRECT": "emit.rs::MONT_P521_MUL_CLOSE",
        "BIGNUM_MONTSQR_P256_ALT_CORRECT": "emit.rs::MONT_P256_SQR_CLOSE",
        "BIGNUM_MONTSQR_P384_ALT_CORRECT": "emit.rs::MONT_P384_SQR_CLOSE",
        "BIGNUM_MONTSQR_P521_ALT_CORRECT": "emit.rs::MONT_P521_SQR_CLOSE",
        "BIGNUM_AMONTSQR_P256_ALT_CORRECT": "emit.rs::MONT_AMONTSQR_P256_ALT_CLOSE",
        "BIGNUM_AMONTSQR_P384_ALT_CORRECT": "emit.rs::MONT_AMONTSQR_P384_ALT_CLOSE",
    },
    "x86": {
        "BIGNUM_MONTMUL_P256_CORRECT": "emit.rs::MONT_X86_MULX_P256_MONTMUL_CLOSE",
        "BIGNUM_MONTSQR_P256_CORRECT": "emit.rs::MONT_X86_MULX_P256_MONTSQR_CLOSE",
        "BIGNUM_MONTMUL_P384_CORRECT": "emit.rs::MONT_X86_MULX_P384_MONTMUL_CLOSE",
        "BIGNUM_MONTSQR_P384_CORRECT": "emit.rs::MONT_X86_MULX_P384_MONTSQR_CLOSE",
        "BIGNUM_MONTMUL_P521_CORRECT": "emit.rs::MONT_X86_MULX_P521_MONTMUL_CLOSE",
        "BIGNUM_MONTSQR_P521_CORRECT": "emit.rs::MONT_X86_MULX_P521_MONTSQR_CLOSE",
        "BIGNUM_MONTMUL_P256_ALT_CORRECT": "emit.rs::MONT_X86_P256_MUL_CLOSE",
        "BIGNUM_MONTSQR_P256_ALT_CORRECT": "emit.rs::MONT_X86_P256_SQR_CLOSE",
        "BIGNUM_AMONTMUL_P256_ALT_CORRECT": "emit.rs::MONT_X86_AMONTMUL_P256_ALT_CLOSE",
        "BIGNUM_AMONTSQR_P256_ALT_CORRECT": "emit.rs::MONT_X86_AMONTSQR_P256_ALT_CLOSE",
        "BIGNUM_MONTMUL_P384_ALT_CORRECT": "emit.rs::MONT_X86_P384_MUL_CLOSE",
        "BIGNUM_MONTSQR_P384_ALT_CORRECT": "emit.rs::MONT_X86_P384_SQR_CLOSE",
        "BIGNUM_AMONTMUL_P384_ALT_CORRECT": "emit.rs::MONT_X86_AMONTMUL_P384_ALT_CLOSE",
        "BIGNUM_AMONTSQR_P384_ALT_CORRECT": "emit.rs::MONT_X86_AMONTSQR_P384_ALT_CLOSE",
        "BIGNUM_MONTMUL_P521_ALT_CORRECT": "emit.rs::MONT_X86_P521_MUL_CLOSE",
        "BIGNUM_MONTSQR_P521_ALT_CORRECT": "emit.rs::MONT_X86_P521_SQR_CLOSE",
    },
}

MODMUL_ARM_RULES = {
    "arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT": "emit.rs::MODMUL_P256K1_MUL_CLOSE",
    "arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT": "emit.rs::MODMUL_P256K1_SQR_CLOSE",
    "arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT": "emit.rs::MODMUL_P521_MUL_CLOSE",
    "arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT": "emit.rs::MODMUL_P521_SQR_CLOSE",
}

KARATSUBA_ROWS = {
    "arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT",
    "arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT",
}

MOD_LOOP_TEMPLATES = {
    ("modadd", "arm"): "src/tools/mod_loop_templates.rs::ARM_MODADD",
    ("modadd", "x86"): "src/tools/mod_loop_templates.rs::X86_MODADD",
    ("modsub", "arm"): "src/tools/mod_loop_templates.rs::ARM_MODSUB",
    ("modsub", "x86"): "src/tools/mod_loop_templates.rs::X86_MODSUB",
    ("moddouble", "arm"): "src/tools/mod_loop_templates.rs::ARM_MODDOUBLE",
    ("moddouble", "x86"): "src/tools/mod_loop_templates.rs::X86_MODDOUBLE",
    ("modoptneg", "arm"): "src/tools/mod_loop_templates.rs::ARM_MODOPTNEG",
    ("modoptneg", "x86"): "src/tools/mod_loop_templates.rs::X86_MODOPTNEG",
}

MADD_MARKERS = (
    ("let MADD_VAL_CSEL_MIN = prove", "emit.rs::MADD_PROLOGUE_BRANCH_HELPERS", "answer helper marker MADD_VAL_CSEL_MIN"),
    ("let MADD_ADC_CARRY = prove", "emit.rs::MADD_ACC_CLOSE_HELPERS", "answer helper marker MADD_ADC_CARRY"),
    ("let ZT_FOLD = prove", "emit.rs::MADD_ZERO_TRIP_HELPERS", "answer helper marker ZT_FOLD"),
    ("(* zero-trip: define the complement ghost at the pre-store state *)", "emit.rs::MADD_ZERO_TRIP_CLOSE_TEMPLATE", "answer comment marker zero-trip"),
    ("let STORE_FRAME_CONSERVATION = prove", "emit.rs::MADD_ZERO_TRIP_X86_CLOSE_TEMPLATE", "answer marker let STORE_FRAME_CONSERVATION = prove"),
    ("(* normalise the two carry bits to the decoded flags *)", "emit.rs::X86_EXIT_CONSERVATION_CLOSE_TEMPLATE", "answer comment marker normalise the two carry bits"),
    ("let BITVAL_CONG = prove", "emit.rs::EXIT_BITVAL_CONG_LEMMA", "answer marker let BITVAL_CONG = prove"),
    ("let STORE_FRAME_CARRY = prove", "emit.rs::EXIT_STORE_CARRY_LEMMA", "answer marker let STORE_FRAME_CARRY = prove"),
    ("let STORE_FRAME_SHIFT_CARRY = prove", "emit.rs::EXIT_SHIFT_CARRY_LEMMA", "answer marker let STORE_FRAME_SHIFT_CARRY = prove"),
    ("let MADD_SHIFT_NO_TOP = prove", "emit.rs::EXIT_SHIFT_NO_TOP_LEMMA", "answer marker let MADD_SHIFT_NO_TOP = prove"),
    ("let MADD_EXIT_TOP_BOUND_X = prove", "emit.rs::EXIT_TOP_BOUND_LEMMA", "answer marker let MADD_EXIT_TOP_BOUND_X = prove"),
    ("let MADD_EXIT_SUM_BOUND = prove", "emit.rs::EXIT_SUM_BOUND_LEMMA", "answer marker let MADD_EXIT_SUM_BOUND = prove"),
    ("let INNER_INIT_WORD_ADD = prove", "emit.rs::MADD_X86_INIT_HELPERS", "answer helper marker INNER_INIT_WORD_ADD"),
    ("let INNER_JBE_WORD = prove", "emit.rs::X86_PADOWN_BRANCH_HELPERS", "answer helper marker INNER_JBE_WORD"),
)


def _parse_task(task: str) -> tuple[str, str, str]:
    parts = task.split(".", 2)
    if len(parts) != 3:
        return "", "", task
    return parts[0], parts[1], parts[2]


def _answer_path(root: Path, task: str) -> Path:
    arch, base, theorem = _parse_task(task)
    return root / "research/axis-a/observations" / f"{arch}__{base}__{theorem}" / "answer.fed"


def _row_templates(root: Path, task: str, answer_text: str, known_ids: set[str]) -> list[tuple[str, str]]:
    arch, base, theorem = _parse_task(task)
    op = base.split("_", 1)[1] if "_" in base and base.startswith("bignum_") else base.split("_", 1)[1] if base.startswith("word_") else ""
    # op from coverage row is more reliable; derived in caller; this helper
    # only gets task + answer text, so parse the conventional base names.
    matches: dict[str, list[str]] = {}

    def add(tid: str, why: str):
        if tid in known_ids:
            matches.setdefault(tid, []).append(why)

    if task in CONSTRUCTION_RECORD_TEMPLATES:
        for tid, why in CONSTRUCTION_RECORD_TEMPLATES[task]:
            add(tid, why)

    # Structural route rules.
    if theorem in MONT_ARM_RULES.get(arch, {}):
        add(MONT_ARM_RULES[arch][theorem], f"task dispatch arch={arch} theorem={theorem}")
    if task in MODMUL_ARM_RULES:
        add(MODMUL_ARM_RULES[task], "task dispatch MODMUL_ARM_RULES")
    if task in KARATSUBA_ROWS:
        add("emit.rs::KARATSUBA_MUL_6_12_CLOSE", "task dispatch arm Karatsuba mul close")
    if base.startswith("word_"):
        if arch == "arm" and (
            "REWRITE_TAC[BIT_WORD_OR; BIT_WORD_AND; BIT_WORD_SUBWORD; BIT_WORD_JOIN] THEN" in answer_text
        ):
            add("emit.rs::WORD_BYTE_REVERSE_ARM_CLOSE", "answer marker word byte-reverse ARM close")
        if arch == "x86" and "CONV_TAC(TOP_DEPTH_CONV BIT_WORD_CONV) THEN REFL_TAC" in answer_text:
            add("emit.rs::WORD_BYTE_REVERSE_X86_CLOSE", "answer marker word byte-reverse x86 close")
    if base in ("bignum_modadd", "bignum_modsub", "bignum_moddouble", "bignum_modoptneg"):
        form = base[len("bignum_"):]
        tid = MOD_LOOP_TEMPLATES.get((form, arch))
        if tid:
            add(tid, f"task dispatch modular loop arch={arch} form={form}")

    # Exact marker rules for shared/emit templates.
    if "TEKMERION_ARM_XACCSTEP_TAC" in answer_text:
        add("emit.rs::TEKMERION_ARM_TACTIC", "answer marker TEKMERION_ARM_XACCSTEP_TAC")
    if "TEKMERION_ARM_ACCSTEPS_TAC" in answer_text:
        add("emit.rs::TEKMERION_ARM_SIMULATION", "answer marker TEKMERION_ARM_ACCSTEPS_TAC")
    if "RULE_ASSUM_TAC(REWRITE_RULE[WORD_NEG_EQ_0; WORD_BITVAL_EQ_0])" in answer_text:
        add("emit.rs::NEG_CF_REWRITE", "answer exact marker NEG_CF_REWRITE")
    if "let MULADD_FOLD_N = prove" in answer_text:
        add("emit.rs::MULADD_FOLD_N_HELPER", "answer marker let MULADD_FOLD_N = prove")
    for marker, tid, why in MADD_MARKERS:
        if marker in answer_text:
            add(tid, why)

    # Dynamic shift-cancel marker rules (the XCII.667 consulted templates).
    if "let mmlemma_comm = prove" in answer_text:
        add("emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS", "answer marker let mmlemma_comm = prove")
    if "REWRITE_RULE[trivsublemma]" in answer_text:
        add("emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION", "answer marker REWRITE_RULE[trivsublemma]")

    return [(tid, "; ".join(sorted(set(why)))) for tid, why in sorted(matches.items())]


def _exposure_summary(classes: list[str]) -> tuple[str, str]:
    if not classes:
        return "unknown-needs-review", "unknown"
    unique = sorted(set(classes))
    summary = unique[0] if len(unique) == 1 else "mixed"
    if "consulted-proof-derived" in unique:
        legacy = "development-exposed"
    elif any(c in ("pre-lock-unknown", "pre-lock-local-source", "unknown-needs-review") for c in unique):
        legacy = "unknown"
    else:
        legacy = "candidate-clean"
    return summary, legacy


def _route_spec(
    route_id: str,
    source_files: list[str],
    token: str,
    token_paths: list[str],
    exposure: str,
    human: str,
    receipt: str,
    notes: str,
    extra_evidence: list[tuple[str, str]] | None = None,
) -> dict:
    evidence = [{"path": receipt, "role": "construction receipt for the row"}]
    for path, role in extra_evidence or []:
        evidence.append({"path": path, "role": role})
    evidence.append({
        "path": DECISION_0002_REL,
        "role": "standing rule: XCII.667 is the last consulted case; pre-lock has no withholding record; post-lock clean means no human proof recorded",
    })
    return {
        "route_id": route_id,
        "source_files": source_files,
        "introducing_token": token,
        "introducing_paths": token_paths,
        "exposure_class": exposure,
        "human_proof_consulted": human,
        "evidence": evidence,
        "notes": notes,
    }


def _unmatched_route_spec(
    root: Path, task: str, arch: str, op: str, base: str, construction: str
) -> dict:
    receipt = construction.split(":", 1)[1] if ":" in construction else construction
    emit = "src/tools/emit.rs"
    shape = "src/tools/shape.rs"
    notes_unrecorded = (
        "Pre-lock construction route; no committed receipt records human-proof "
        "consultation and no withholding protocol existed before decision 0002 "
        "(2026-12-16), so exposure stays unknown rather than clean."
    )

    if receipt == "research/receipts/xcii1-official-eval-48.md":
        if op == "double":
            return _route_spec(
                "src/tools/shape.rs::x86_route::doubling -> emit.rs::build_x86",
                [emit, shape],
                "x86_route",
                [shape],
                "pre-lock-unknown",
                "unknown",
                receipt,
                "XCII.1 x86 doubling D1-D4 structure route; the official-eval batch "
                "re-generated existing answers from the current compiler. " + notes_unrecorded,
                [("research/receipts/xcii1-doubling-cost-ledger.md", "XCII.1 doubling cost ledger")],
            )
        return _route_spec(
            "src/tools/emit.rs::build_x86::fixed-width bridge residue close",
            [emit],
            "build_x86",
            [emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            "Early fixed-width add/sub/neg bridge-residue route in build_x86; XCII.1 "
            "verified the already-accepted 48-task corpus with the current compiler. "
            + notes_unrecorded,
        )

    if receipt in (
        "research/receipts/xcii2-official-eval-half.md",
        "research/receipts/xcii2-official-eval-heldout.md",
    ) and op == "half":
        return _route_spec(
            "tools/bridge_half_ref.ml::BRIDGE_HALF_REF_TAC",
            ["tools/bridge_half_ref.ml", emit],
            "BRIDGE_HALF_REF_TAC",
            ["tools/bridge_half_ref.ml"],
            "pre-lock-unknown",
            "unknown",
            receipt,
            "Reusable halving reference route (TELOS.032); no human-proof consultation "
            "recorded. " + notes_unrecorded,
        )
    if receipt in (
        "research/receipts/xcii2-official-eval-triple.md",
        "research/receipts/xcii2-official-eval-heldout.md",
        "research/receipts/xcii2-official-eval-dualc.md",
    ):
        extra = []
        note = (
            "Reusable tripling reference route (TELOS.032); no human-proof consultation "
            "recorded. " + notes_unrecorded
        )
        if receipt == "research/receipts/xcii2-official-eval-dualc.md":
            extra.append(("src/tools/derive.rs", "x86 semantics table: adox added by a9848ffd (TELOS.032b)"))
            note = (
                "Reusable tripling reference route with the TELOS.032b x86 ADCX/ADOX "
                "dual-carry semantics fix. " + notes_unrecorded
            )
        return _route_spec(
            "tools/bridge_triple_ref.ml::BRIDGE_TRIPLE_REF_TAC",
            ["tools/bridge_triple_ref.ml", emit],
            "BRIDGE_TRIPLE_REF_TAC",
            ["tools/bridge_triple_ref.ml"],
            "pre-lock-unknown",
            "unknown",
            receipt,
            note,
            extra,
        )

    if receipt == "research/receipts/xcii7-x86-schoolbook.md":
        return _route_spec(
            "src/tools/shape.rs::classify_mul_x86 -> emit.rs x86 column-sum schoolbook close",
            [emit, shape],
            "classify_mul_x86",
            [shape],
            "pre-lock-unknown",
            "unknown",
            receipt,
            "Recogniser-gated x86 schoolbook close; the receipt records the relation "
            "rule and upstream x86 ACCSTEPS idiom, with no human-proof consultation "
            "recorded for construction. " + notes_unrecorded,
        )

    if receipt == "research/receipts/xcii9-x86-p521-triple-close.md":
        return _route_spec(
            "tools/bridge_triple_ref.ml::BRIDGE_TRIPLE_RAW_REF_SEED_TAC (p521 overflow-bit lemma)",
            ["tools/bridge_triple_ref.ml", emit],
            "BRIDGE_TRIPLE_RAW_REF_SEED_TAC",
            ["tools/bridge_triple_ref.ml"],
            "consulted-proof-derived",
            "yes: upstream overflowbit8lemma ported verbatim into tools/bridge_triple_ref.ml (XCII.9 §1)",
            receipt,
            "XCII.9 §1 states the lemma is ported verbatim from the upstream human proof; "
            "both p521 siblings inline that support file. Permanent consulted-proof-derived exposure.",
        )

    if receipt == "research/receipts/xcii15-x86-karatsuba.md":
        return _route_spec(
            "src/tools/shape.rs::classify_mulx_dual_carry -> x86 mulx dual-carry close",
            [emit, shape],
            "classify_mulx_dual_carry",
            [shape],
            "pre-lock-unknown",
            "unknown",
            receipt,
            "XCII.15 states the close is recogniser-gated and structural, not a port; "
            "no human-proof consultation recorded. " + notes_unrecorded,
        )

    if receipt == "research/receipts/xcii32-x86-mod-condsub.md":
        return _route_spec(
            "src/tools/emit.rs::mod_condsub_x86_close",
            [emit, shape],
            "mod_condsub_x86_close",
            [emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            "x86 fixed-width modular reduction by decoded mask; receipt reports long "
            "upstream run 8 and no consultation. " + notes_unrecorded,
        )

    if receipt == "research/receipts/xcii33-byte-order.md":
        if base == "bignum_tolebytes_p521":
            return _route_spec(
                "src/tools/emit.rs::byte_order_partial_to_arm/x86 (p521 tolebytes)",
                [emit],
                "byte_order_partial_to_arm",
                [emit],
                "consulted-proof-derived",
                "yes: receipt §9 states the p521 tolebytes close reuses the upstream residue argument (re-laid-out), not an independent derivation",
                receipt,
                "XCII.33 §9 explicitly reports the p521 tolebytes number-theoretic argument "
                "as reusing the upstream argument, not an independent derivation.",
            )
        token = "byte_order_derive" if "TO" in base or "ENDIAN" in base else "byte_order_from_arm"
        return _route_spec(
            f"src/tools/emit.rs::{token} (byte-order conversion)",
            [emit, shape],
            token,
            [emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            "XCII.33 byte-order recogniser/close generated from the decoded permutation; "
            "maximum own-upstream run 9 (below threshold 15). " + notes_unrecorded,
        )

    if receipt == "research/receipts/xcii35-word-functional.md":
        negmodinv = "negmodinv" in base
        return _route_spec(
            f"src/tools/emit.rs::word_{arch}_tactic ({op})",
            [emit, shape],
            f"word_{arch}_tactic",
            [emit],
            "consulted-proof-derived" if negmodinv else "pre-lock-unknown",
            "yes: receipt §6/§9 states the two negmodinv closes reproduce the upstream two-phase structure and are a port of that argument, not an independent derivation"
            if negmodinv
            else "unknown",
            receipt,
            "XCII.35 negmodinv close is explicitly reported as a port of the upstream "
            "argument (max own run 13/14)."
            if negmodinv
            else "XCII.35 reports the word-functional closes share at most a simulation "
            "call or single rewrite line with upstream; no human-proof consultation "
            "recorded. " + notes_unrecorded,
        )

    if receipt == "research/receipts/xcii36-fixed-width-select.md":
        if "optneg" in base:
            return _route_spec(
                "src/tools/emit.rs::fixed_width_neg_complement_close (optneg)",
                [emit, shape],
                "fixed_width_neg_complement_close",
                [emit],
                "consulted-proof-derived",
                "yes: receipt §6 states the six optneg closes are a port of the upstream argument (line-for-line upstream proof before line regroup)",
                receipt,
                "XCII.36 §6 explicitly reports the six optneg closes as a port of the "
                "upstream argument, not an independent derivation.",
            )
        token = "fixed_width_nonzero_close" if op == "nonzero" else "fixed_width_select_close"
        return _route_spec(
            f"src/tools/emit.rs::{token} ({op})",
            [emit, shape],
            token,
            [emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            "XCII.36 mux/nonzero fixed-width closes; receipt reports token overlap as "
            "mixed but no human-proof consultation recorded. " + notes_unrecorded,
        )

    if receipt == "research/receipts/xcii41-loop-invariants.md":
        token = "parity_tactic" if op in ("odd", "even") else "zero_test_tactic"
        return _route_spec(
            f"src/tools/emit.rs::{token} ({op})",
            [emit, shape],
            token,
            [emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            "XCII.41 synthesized loop invariant close (parity/zero-test); "
            "lcs_coverage 0.795-0.864. " + notes_unrecorded,
        )

    if receipt == "research/receipts/xcii42-loop-extensions.md":
        token = {"digit": "digit_tactic", "of_word": "from_word_tactic", "mux": "select_tactic"}.get(op)
        if token is None:
            token = "select_tactic"
        return _route_spec(
            f"src/tools/emit.rs::{token} ({op})",
            [emit, shape],
            token,
            [emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            "XCII.42 synthesized short-loop close (digit/of_word/mux); receipt reports "
            "lcs_coverage < 0.86. " + notes_unrecorded,
        )

    if receipt == "research/receipts/xcii43-copy-compare.md":
        return _route_spec(
            "src/tools/emit.rs::copy_tactic",
            [emit, shape],
            "copy_tactic",
            [emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            "XCII.43 multi-phase copy close; lcs_coverage 0.74-0.76, no upstream "
            "tactic text quoted. " + notes_unrecorded,
        )

    if receipt == "research/receipts/xcii46-comparison-fix.md":
        token = "eq_tactic" if op == "eq" else "order_tactic"
        return _route_spec(
            f"src/tools/emit.rs::{token} ({op})",
            [emit, shape],
            token,
            [emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            "XCII.46 comparison close; lcs_coverage 0.819613-0.879359 (<0.88). "
            + notes_unrecorded,
        )

    if receipt == "research/receipts/xcii48-variable-arithmetic.md":
        token = "opt_add_x86_tactic" if arch == "x86" else "opt_add_tactic"
        return _route_spec(
            f"src/tools/emit.rs::{token}",
            [emit, shape],
            token,
            [emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            "XCII.48 length-parametric optional-add close. " + notes_unrecorded,
        )

    if receipt == "research/receipts/xcii50-borrow-invariants.md":
        if op == "optsub":
            token = "opt_sub_x86_tactic" if arch == "x86" else "opt_sub_tactic"
        else:
            token = "opt_neg_x86_tactic" if arch == "x86" else "opt_neg_tactic"
        return _route_spec(
            f"src/tools/emit.rs::{token}",
            [emit, shape],
            token,
            [emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            "XCII.50 borrow-threaded optsub/optneg close; x86 optneg is measured mixed "
            "but no human-proof consultation recorded. " + notes_unrecorded,
        )

    if receipt == "research/receipts/xcii52-scan-family.md":
        return _route_spec(
            "src/tools/emit.rs::pow2_tactic",
            [emit, shape],
            "pow2_tactic",
            [emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            "XCII.52 power-of-two scan close; lcs_coverage 0.9698-0.9714 (mixed), "
            "synthesised from the decoded plan. " + notes_unrecorded,
        )

    if receipt == "research/receipts/xcii55-scan-witnesses.md":
        return _route_spec(
            "src/tools/emit.rs::scan_tactic",
            [emit, shape],
            "scan_tactic",
            [emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            "XCII.55 recovered witness pair and emitted scan induction; receipt flags "
            "lcs 0.982759-0.994595 as mixed/effectively template-equivalent but states "
            "no upstream body is transcribed or read at emit time. " + notes_unrecorded,
        )

    if receipt == "research/receipts/xcii65-shift-close.md":
        token = "shift_small_x86_tactic" if arch == "x86" else "shift_small_tactic"
        return _route_spec(
            f"src/tools/emit.rs::{token} (shl_small)",
            [emit],
            token,
            [emit],
            "consulted-proof-derived",
            "yes: receipt §6(b) states construction consulted the target human proof (not as an extraction), proof skeleton mirrors the library proof, lcs coverage 0.975 reported ported-like not independent",
            receipt,
            "XCII.65 §6(b) discloses consultation of the target human proof and reports "
            "the 0.975 ported-like coverage; not an independent derivation.",
        )

    if receipt == "research/receipts/xcii67-shr-add-sub.md":
        return _route_spec(
            "src/tools/emit.rs::shift_small_shr_tactic (shr_small)",
            [emit, "src/tools/lowering.rs"],
            "shift_small_shr_tactic",
            [emit],
            "consulted-proof-derived",
            "yes: receipt §5(b) states the upstream human bignum_shr_small.ml was read to understand the mathematics (disclosed), lcs coverage 0.976-0.988 reported ported-like",
            receipt,
            "XCII.67 §5(b) explicitly discloses reading the upstream human "
            "bignum_shr_small.ml for the mathematics; reported ported-like, not independent.",
        )

    if receipt == "research/receipts/xcii85-add-close.md":
        return _route_spec(
            "src/tools/emit.rs::arith_add_close_arm",
            [emit],
            "arith_add_close_arm",
            [emit],
            "consulted-proof-derived",
            "yes: receipt §5.2 states the ARM generic slice bignum_add.ml was read to cross-check loop counts and flag conventions",
            receipt,
            "XCII.85 §5.2 explicitly records reading the ARM generic bignum_add human "
            "slice to cross-check counts and flag conventions.",
        )

    if receipt == "research/receipts/xcii88-arm-sub-close.md":
        return _route_spec(
            "src/tools/emit.rs::arith_close_arm (shared add/sub)",
            [emit, "src/tools/proof_ir.rs"],
            "arith_close_arm",
            [emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            "XCII.88 shared ARM arithmetic close; receipt records no human-proof "
            "consultation for subtraction. " + notes_unrecorded,
        )

    if receipt == "research/receipts/xcii95-x86-arith-close.md":
        return _route_spec(
            "src/tools/emit.rs::arith_close_x86",
            [emit],
            "arith_close_x86",
            [emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            "XCII.95 x86 generic addition close; receipt records no human-proof "
            "consultation. " + notes_unrecorded,
        )

    if receipt == "research/receipts/xcii97-x86-sub-close.md":
        return _route_spec(
            "src/tools/emit.rs::arith_close_x86_sub",
            [emit, "src/tools/proof_ir.rs"],
            "arith_close_x86_sub",
            [emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            "XCII.97 x86 subtraction close; receipt records no human-proof "
            "consultation. " + notes_unrecorded,
        )

    if receipt == "research/receipts/xcii99-windows-regions.md":
        return _route_spec(
            "src/tools/shape.rs::verify_region -> emit.rs::arith_close_x86(_sub) Windows region",
            [emit, shape],
            "verify_region",
            [shape],
            "pre-lock-unknown",
            "unknown",
            receipt,
            "XCII.99 Windows x64 verification region derived from decoded prologue/epilogue "
            "and the statement; no human-proof consultation recorded. " + notes_unrecorded,
        )

    if receipt == "research/receipts/xcii558-montgomery-family.md":
        return _route_spec(
            "src/tools/emit.rs::mont_reduction_tactic / mont_reduction_close",
            [emit],
            "mont_reduction_tactic",
            [emit],
            "consulted-proof-derived",
            "yes: construction-exposure.json records this target human_proof_consulted=yes, exposure_class=development-exposed (XCII.552 §2 hand-proof accumulator ranges compared; XCII.558 §1)",
            receipt,
            "XCII.558 §1 states the ARM demont targets are development-exposed and "
            "construction-exposure.json records human_proof_consulted=yes, "
            "exposure_class=development-exposed.",
            [(CONSTRUCTION_EXPOSURE_REL, "construction-exposure ledger: arm demont target human_proof_consulted=yes, development-exposed")],
        )

    if receipt == "research/receipts/xcii561-p521-montgomery.md":
        return _route_spec(
            "src/tools/emit.rs::decode_mont_shift_fold -> mont_shift_fold_close",
            [emit],
            "decode_mont_shift_fold",
            [emit],
            "consulted-proof-derived",
            "yes: construction-exposure.json records arm.bignum_demont_p521 human_proof_consulted=yes, exposure_class=development-exposed (XCII.552 §2)",
            receipt,
            "XCII.561 adds the shift-fold close; construction-exposure.json permanently "
            "records the ARM demont target development-exposed (human proof consulted).",
            [(CONSTRUCTION_EXPOSURE_REL, "construction-exposure ledger: arm.bignum_demont_p521 human_proof_consulted=yes, development-exposed")],
        )

    if receipt == "research/receipts/xcii570-x86-montgomery.md":
        return _route_spec(
            "src/tools/emit.rs::mont_reduction_simulation x86 neg/cmov per-step route",
            [emit],
            "x86_neg_fold_uses_the_per_step_accumulator_loop",
            [emit],
            "pre-lock-unknown",
            "unknown: receipt §5 and construction-exposure.json keep exposure=unknown, not clean",
            receipt,
            "XCII.570 §5 keeps human_proof_consulted=unknown, exposure_class=unknown, not "
            "clean; measured coverage provenance=ported is token overlap only. " + notes_unrecorded,
            [(CONSTRUCTION_EXPOSURE_REL, "construction-exposure ledger: x86.bignum_demont_p256_alt exposure_class=unknown")],
        )

    if receipt == "research/receipts/xcii583-benchmark-folds.md":
        return _route_spec(
            "src/tools/emit.rs::mont_multiplier_fold_close",
            [emit],
            "mont_multiplier_fold_close",
            [emit],
            "consulted-proof-derived",
            "yes: construction-exposure.json records arm.bignum_demont_p256k1 human_proof_consulted=yes, exposure_class=development-exposed; XCII.583 §1 names the target development-exposed",
            receipt,
            "XCII.583 §1 states the ARM demont_p256k1 target is development-exposed; "
            "the certified-recurrence close does not remove that permanent exposure.",
            [(CONSTRUCTION_EXPOSURE_REL, "construction-exposure ledger: arm.bignum_demont_p256k1 human_proof_consulted=yes, development-exposed")],
        )

    if receipt == "research/receipts/xcii591-disclosed-dev.md":
        if op == "optneg":
            return _route_spec(
                "src/tools/emit.rs::fixed_width_neg_complement_close (optneg)",
                [emit, shape],
                "fixed_width_neg_complement_close",
                [emit],
                "consulted-proof-derived",
                "inherited: the optneg route close is the XCII.36 upstream-argument port (line-for-line upstream proof before regroup); XCII.591 says proof text stayed unreadable and the target is also disclosed development-exposed",
                receipt,
                "XCII.591/XCII.592/XCII.593 emitted and admitted the optneg targets as "
                "development-exposed through the disclosed allow-list; the close template "
                "itself is the XCII.36 upstream-argument port.",
                [
                    ("research/receipts/xcii36-fixed-width-select.md", "XCII.36 §6: the optneg close is a port of the upstream argument"),
                    (DISCLOSED_ALLOWLIST_REL, "disclosed development allow-list: target is development-exposed"),
                ],
            )
        if op == "mod":
            return _route_spec(
                "src/tools/emit.rs::mod_condsub_x86_close (x86 modular reduction)",
                [emit, shape],
                "mod_condsub_x86_close",
                [emit],
                "pre-lock-unknown",
                "unknown: XCII.591 receipt records no human-proof read and the disclosed allow-list marks the target development-exposed",
                receipt,
                "XCII.591 emitted the x86 mod closes under a disclosed development allow-list "
                "(proof text unreadable); origin route human-proof exposure is not recorded. "
                + notes_unrecorded,
                [(DISCLOSED_ALLOWLIST_REL, "disclosed development allow-list: target is development-exposed")],
            )
        return _route_spec(
            "src/tools/emit.rs::mont_reduction_simulation / mont_reduction_close (x86 demont)",
            [emit],
            "mont_reduction_close",
            [emit],
            "pre-lock-unknown",
            "unknown: XCII.591 receipt records no human-proof read and the disclosed allow-list marks the target development-exposed",
            receipt,
            "XCII.591 emitted x86 demont_sm2 under a disclosed development allow-list "
            "(proof text unreadable); construction-exposure.json records exposure_class "
            "development-exposed with human_proof_consulted=unknown. " + notes_unrecorded,
            [(DISCLOSED_ALLOWLIST_REL, "disclosed development allow-list: target is development-exposed")],
        )

    if receipt == "research/receipts/xcii649-demont-p256-coverage.md":
        return _route_spec(
            "src/tools/emit.rs::mont_reduction_tactic / mont_reduction_close (x86 demont)",
            [emit],
            "mont_reduction_close",
            [emit],
            "pre-lock-unknown",
            "unknown: receipt §5 records exposure=unknown and construction-exposure.json keeps the x86 demont target unknown, not clean",
            receipt,
            "XCII.649 §5 records exposure=unknown (not clean) and measured coverage "
            "provenance=mixed; no human-proof consultation is established either way. "
            + notes_unrecorded,
            [(CONSTRUCTION_EXPOSURE_REL, "construction-exposure ledger: x86 demont census targets remain unknown, not clean")],
        )

    return {
        "route_id": "unresolved",
        "source_files": [],
        "introducing_token": None,
        "introducing_paths": [],
        "exposure_class": "unknown-needs-review",
        "human_proof_consulted": "unknown",
        "evidence": [],
        "notes": f"No deterministic route mapping for construction receipt {receipt!r}.",
        "unresolved_reason": f"no route mapping for receipt {receipt!r}",
    }


def _exposure_overrides(root: Path) -> dict[str, dict]:
    overrides: dict[str, dict] = {}
    ledger_path = root / CONSTRUCTION_EXPOSURE_REL
    if ledger_path.is_file():
        try:
            doc = json.loads(ledger_path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            doc = {}
        for target in doc.get("targets") or []:
            task = target.get("task")
            if isinstance(task, str) and target.get("exposure_class") in LEGACY_EXPOSURE_CLASSES:
                overrides[task] = {
                    "exposure_class": target["exposure_class"],
                    "source": CONSTRUCTION_EXPOSURE_REL,
                    "human_proof_consulted": target.get("human_proof_consulted", "unknown"),
                    "reason": "construction-exposure ledger target entry",
                }
    allow_path = root / DISCLOSED_ALLOWLIST_REL
    if allow_path.is_file():
        try:
            doc = json.loads(allow_path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            doc = {}
        spent = doc.get("spent") or {}
        if isinstance(spent, dict):
            for task in spent:
                overrides.setdefault(
                    task,
                    {
                        "exposure_class": "development-exposed",
                        "source": DISCLOSED_ALLOWLIST_REL,
                        "human_proof_consulted": "unknown",
                        "reason": "disclosed development allow-list entry (permanent development-exposed)",
                    },
                )
    return overrides


def _lock_meta(root: Path) -> dict:
    decision = git_introducing_file_iso(root, DECISION_0002_REL)
    return {
        "decision_record": DECISION_0002_REL,
        "commit": decision["commit"],
        "timestamp": decision["timestamp"],
        "date": decision["date"],
        "subject": decision["subject"],
        "history_status": decision["history_status"],
        "rule": (
            "Decision 0002 standing rule: constructors are developed without human-proof "
            "consultation; XCII.667 is the last consulted case; a consulted constructor is "
            "permanently development-exposed. Pre-lock rows have no withholding record. "
            "The lock boundary used here is the decision-record commit timestamp."
        ),
    }


def build_rows(root: Path, map_doc: dict) -> dict:
    entries = {item["id"]: item for item in map_doc["templates"]}
    for item in map_doc["related_lemma_sources"]:
        entries[item["id"]] = item
    known_ids = set(entries)

    coverage_path = root / COVERAGE_REL
    if not coverage_path.is_file():
        raise SystemExit(f"template_provenance: missing coverage ledger {COVERAGE_REL}")
    with coverage_path.open(newline="", encoding="utf-8") as handle:
        coverage_rows = list(csv.DictReader(handle))
    accepted = [r for r in coverage_rows if (r.get("status") or "").strip() == "official_accepted"]

    scanner_path = root / SCANNER_REPORT_REL
    scan_by_task = {}
    if scanner_path.is_file():
        doc = json.loads(scanner_path.read_text(encoding="utf-8"))
        for row in doc.get("rows", []):
            task = row.get("task")
            if task:
                scan_by_task[task] = {
                    "status": row.get("status"),
                    "unbound_count": row.get("unbound_count", len(row.get("unbound_identifiers") or [])),
                    "unbound_identifiers": sorted(
                        u.get("name") for u in (row.get("unbound_identifiers") or [])
                    ),
                }

    record_dir = root / RECORDS_DIR_REL
    records_by_task = {}
    for path in sorted(record_dir.glob("*.construction.json")):
        try:
            rec = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            continue
        if isinstance(rec, dict) and rec.get("task"):
            records_by_task[str(rec["task"])] = {
                "path": path.relative_to(root).as_posix(),
                "exposure_class": (rec.get("exposure") or {}).get("exposure_class"),
                "method": rec.get("method"),
            }

    lock = _lock_meta(root)
    exposure_overrides = _exposure_overrides(root)
    receipt_meta_cache: dict[str, dict] = {}
    route_meta_cache: dict[tuple, dict] = {}

    def receipt_meta(receipt: str) -> dict:
        if receipt not in receipt_meta_cache:
            receipt_meta_cache[receipt] = git_introducing_file_iso(root, receipt)
        return receipt_meta_cache[receipt]

    def route_meta(token: str, paths: list[str]) -> dict:
        key = (token, tuple(paths))
        if key not in route_meta_cache:
            route_meta_cache[key] = git_introducing_token_iso(root, token, paths)
        return route_meta_cache[key]

    def lock_relation(timestamp: str) -> str:
        if lock["timestamp"] == "unknown" or timestamp == "unknown":
            return "unknown"
        return "post-lock" if timestamp > lock["timestamp"] else "pre-lock"

    rows = []
    for r in accepted:
        task = str(r.get("task") or "").strip()
        arch, base, theorem = _parse_task(task)
        op = (r.get("op") or "").strip()
        construction = (r.get("construction") or "").strip()
        if ":" in construction:
            construction_kind, construction_receipt = construction.split(":", 1)
        else:
            construction_kind, construction_receipt = "unrecorded", construction
        rmeta = receipt_meta(construction_receipt) if construction_receipt else {
            "commit": "unknown", "timestamp": "unknown", "date": "unknown", "subject": "unknown"
        }
        ans_path = _answer_path(root, task)
        answer_text = ans_path.read_text(encoding="utf-8", errors="replace") if ans_path.is_file() else ""
        matches = _row_templates(root, task, answer_text, known_ids)
        template_ids = [tid for tid, _ in matches]
        classes = [entries[tid]["exposure_class"] for tid in template_ids]
        summary, legacy = _exposure_summary(classes)
        record = records_by_task.get(task)
        origin_classification = None
        if not template_ids:
            spec = _unmatched_route_spec(root, task, arch, op, base, construction)
            token = spec.get("introducing_token")
            unresolved_reason = spec.get("unresolved_reason")
            if token and not unresolved_reason:
                smeta = route_meta(token, spec["introducing_paths"])
                if smeta.get("history_status") != "determined":
                    unresolved_reason = (
                        f"route token {token!r} in {spec['introducing_paths']} has no "
                        "determined introducing commit in git history"
                    )
            else:
                smeta = {
                    "commit": "unknown", "timestamp": "unknown", "date": "unknown",
                    "subject": "unknown", "method": "", "history_status": "unknown",
                }
            if unresolved_reason:
                summary, legacy = "unknown-needs-review", "unknown"
                classes = []
                origin_classification = {
                    "status": "unresolved",
                    "unresolved_reason": unresolved_reason,
                    "route_id": "unresolved",
                    "source_files": spec.get("source_files", []),
                    "introducing_commit": "unknown",
                    "introducing_commit_date": "unknown",
                    "build_date": rmeta.get("date", "unknown"),
                    "lock_relation": lock_relation(rmeta.get("timestamp", "unknown")),
                    "exposure_class": "unknown-needs-review",
                    "human_proof_consulted": "unknown",
                    "evidence": spec.get("evidence", []),
                    "notes": spec.get("notes", ""),
                }
            else:
                summary = spec["exposure_class"]
                legacy = LEGACY_BY_ORIGIN[summary]
                classes = [summary]
                origin_classification = {
                    "status": "classified",
                    "route_id": spec["route_id"],
                    "source_files": spec["source_files"],
                    "introducing_token": token,
                    "introducing_paths": spec["introducing_paths"],
                    "introducing_commit": smeta["commit"],
                    "introducing_commit_timestamp": smeta["timestamp"],
                    "introducing_commit_date": smeta["date"],
                    "introducing_subject": smeta["subject"],
                    "introducing_method": smeta["method"],
                    "build_commit": rmeta.get("commit", "unknown"),
                    "build_date": rmeta.get("date", "unknown"),
                    "build_timestamp": rmeta.get("timestamp", "unknown"),
                    "lock_relation": lock_relation(rmeta.get("timestamp", "unknown")),
                    "exposure_class": summary,
                    "human_proof_consulted": spec["human_proof_consulted"],
                    "evidence": spec["evidence"],
                    "notes": spec["notes"],
                }
        if record and record.get("exposure_class") in LEGACY_EXPOSURE_CLASSES:
            construction_exposure = record["exposure_class"]
        elif not template_ids and task in exposure_overrides:
            construction_exposure = exposure_overrides[task]["exposure_class"]
        else:
            construction_exposure = legacy
        if not template_ids and task in exposure_overrides and origin_classification is not None:
            ov = exposure_overrides[task]
            origin_classification["construction_exposure_override"] = {
                "exposure_class": ov["exposure_class"],
                "source": ov["source"],
                "human_proof_consulted": ov["human_proof_consulted"],
                "reason": ov["reason"],
            }
            origin_classification["evidence"] = list(origin_classification.get("evidence") or []) + [
                {"path": ov["source"], "role": ov["reason"]}
            ]
        scan = scan_by_task.get(task) or {}
        rows.append(
            {
                "task": task,
                "arch": arch,
                "base": base,
                "theorem": theorem,
                "op": op,
                "family": (r.get("family") or "").strip(),
                "construction_kind": construction_kind,
                "construction_receipt": construction_receipt or None,
                "construction_receipt_commit": rmeta.get("commit", "unknown"),
                "construction_receipt_timestamp": rmeta.get("timestamp", "unknown"),
                "construction_receipt_date": rmeta.get("date", "unknown"),
                "construction_receipt_subject": rmeta.get("subject", "unknown"),
                "construction_lock_relation": lock_relation(rmeta.get("timestamp", "unknown")),
                "answer_path": ans_path.relative_to(root).as_posix() if ans_path.is_file() else None,
                "answer_sha256": _sha256(ans_path.read_bytes()) if ans_path.is_file() else None,
                "template_ids": template_ids,
                "template_tags": [
                    {
                        "id": tid,
                        "name": entries[tid].get("name"),
                        "file": entries[tid].get("file") or entries[tid].get("path"),
                        "introducing_commit": entries[tid]["introducing_commit"],
                        "exposure_class": entries[tid]["exposure_class"],
                        "legacy_exposure_class": entries[tid]["legacy_exposure_class"],
                        "proof_local_helpers": entries[tid].get("proof_local_helpers", []),
                        "matched_by": why,
                    }
                    for tid, why in matches
                ],
                "template_origin_exposure_classes": sorted(set(classes)),
                "template_origin_exposure_summary": summary,
                "template_origin_legacy_exposure_class": legacy,
                "origin_classification": origin_classification,
                "origin_resolution": (
                    "matched-template" if template_ids
                    else ("unresolved" if summary == "unknown-needs-review" else "classified-from-construction-receipt")
                ),
                "construction_record": record["path"] if record else None,
                "row_construction_exposure_class": construction_exposure,
                "independently_constructed_claim": False,
                "self_contained_status": scan.get("status", "unknown"),
                "strict_admission_eligible": scan.get("status") == "self_contained",
                "unbound_identifiers": scan.get("unbound_identifiers", []),
            }
        )

    rows.sort(key=lambda item: item["task"])
    by_template = {}
    for row in rows:
        for tid in row["template_ids"]:
            by_template.setdefault(tid, []).append(row["task"])
    for tid in by_template:
        by_template[tid] = sorted(set(by_template[tid]))

    class_counts = {}
    summary_counts = {}
    for row in rows:
        key = row["template_origin_exposure_summary"]
        summary_counts[key] = summary_counts.get(key, 0) + 1
        for c in row["template_origin_exposure_classes"]:
            class_counts[c] = class_counts.get(c, 0) + 1

    resolution_counts = {}
    lock_counts = {}
    unmatched_counts = {}
    for row in rows:
        resolution_counts[row["origin_resolution"]] = resolution_counts.get(row["origin_resolution"], 0) + 1
        lock_counts[row["construction_lock_relation"]] = lock_counts.get(row["construction_lock_relation"], 0) + 1
        if not row["template_ids"]:
            key = row["template_origin_exposure_summary"]
            unmatched_counts[key] = unmatched_counts.get(key, 0) + 1

    return {
        "schema": ROWS_SCHEMA_ID,
        "generated_by": "tools/template_provenance.py",
        "scope": {
            "accepted_rows": len(rows),
            "source_ledger": COVERAGE_REL,
            "self_containment_source": SCANNER_REPORT_REL,
            "lock": lock,
            "note": (
                "Row-level construction-provenance view.  template_ids are matched "
                "from the template map by structural task dispatch, committed "
                "construction-record hand choices, and exact answer markers.  "
                "Rows with no scanned template match are classified from their "
                "committed construction receipt, source route and read-only git "
                "history; a genuine unknown stays unknown-needs-review with an "
                "explicit reason.  independently_constructed_claim is false for "
                "every row; self-containment is reported separately and does not "
                "imply independent construction."
            ),
        },
        "counts": {
            "accepted_rows": len(rows),
            "rows_with_template_match": sum(1 for r in rows if r["template_ids"]),
            "rows_without_template_match": sum(1 for r in rows if not r["template_ids"]),
            "rows_by_origin_resolution": dict(sorted(resolution_counts.items())),
            "rows_by_construction_lock_relation": dict(sorted(lock_counts.items())),
            "rows_without_template_match_by_origin_exposure": dict(sorted(unmatched_counts.items())),
            "rows_by_template_origin_exposure_summary": dict(sorted(summary_counts.items())),
            "rows_by_template_origin_exposure_class": dict(sorted(class_counts.items())),
            "rows_by_row_construction_exposure_class": {
                k: sum(1 for r in rows if r["row_construction_exposure_class"] == k)
                for k in sorted({r["row_construction_exposure_class"] for r in rows})
            },
            "rows_by_self_contained_status": {
                k: sum(1 for r in rows if r["self_contained_status"] == k)
                for k in sorted({r["self_contained_status"] for r in rows})
            },
            "templates_with_accepted_rows": len(by_template),
        },
        "accepted_rows_by_template": by_template,
        "rows": rows,
    }


def render_map_json(doc: dict) -> str:
    return json.dumps(doc, indent=2, sort_keys=True, ensure_ascii=False) + "\n"


def render_rows_json(doc: dict) -> str:
    return json.dumps(doc, indent=2, sort_keys=True, ensure_ascii=False) + "\n"


def render_map_md(doc: dict) -> str:
    lines = []
    lines.append("# Template provenance map (T11.119.6)")
    lines.append("")
    lines.append("Deterministic output of `tools/template_provenance.py --write`; do not hand-edit.")
    lines.append("")
    lines.append("Exposure classes are origin-exposure classes over the emitter template text. They")
    lines.append("are separate from answer self-containment and from any independent-synthesis")
    lines.append("claim: `independently_built` is `false` for every template and every row.")
    lines.append("")
    lines.append("## Scope and definition")
    lines.append("")
    lines.append("- Scanned files: " + ", ".join(f"`{p}`" for p in doc["scope"]["scanned_files"]))
    lines.append("- Tagged Rust files: " + ", ".join(f"`{p}`" for p in doc["scope"]["tagged_files"]))
    lines.append("- " + doc["scope"]["template_definition"])
    lines.append("- " + doc["scope"]["hash_definition"])
    lines.append("")
    counts = doc["counts"]
    lines.append("## Counts")
    lines.append("")
    lines.append(f"- templates: **{counts.get('templates_total', 0)}**")
    lines.append(f"- constants: **{counts.get('const_templates', 0)}**; dynamic template functions: **{counts.get('dynamic_templates', 0)}**")
    lines.append(f"- related lemma/template source groups: **{counts.get('related_lemma_sources', 0)}**")
    lines.append(f"- unknown-needs-review templates: **{counts.get('unknown_needs_review', 0)}**; pre-lock-unknown templates: **{counts.get('pre_lock_unknown', 0)}**")
    rows_by_resolution = doc.get("row_origin_resolution_counts") or {}
    if rows_by_resolution:
        lines.append("- row origin resolution: " + ", ".join(f"`{k}`={v}" for k, v in sorted(rows_by_resolution.items())))
    lines.append("- exposure classes: " + ", ".join(
        f"`{k}`={v}" for k, v in sorted(counts.get("by_exposure_class", {}).items())
    ))
    lines.append("- legacy exposure classes: " + ", ".join(
        f"`{k}`={v}" for k, v in sorted(counts.get("by_legacy_exposure_class", {}).items())
    ))
    lines.append("- template rows with proof-local helper names: " + str(counts.get("with_proof_local_helpers", 0)))
    lines.append("")
    lines.append("## Complete template table")
    lines.append("")
    lines.append("| id | file | lines | bytes | introducing commit | date | exposure | legacy | proof-local helpers |")
    lines.append("|---|---|---|---:|---|---|---|---|---|")
    for item in doc["templates"]:
        helpers = ",".join(item.get("proof_local_helpers") or []) or "none"
        lines.append(
            f"| `{item['id']}` | `{item['file']}` | {item['start_line']}-{item['end_line']} | "
            f"{item['bytes']} | `{item['introducing_commit']}` | {item['introducing_commit_date']} | "
            f"`{item['exposure_class']}` | `{item['legacy_exposure_class']}` | {helpers} |"
        )
    lines.append("")
    lines.append("## Related lemma/template source groups")
    lines.append("")
    lines.append("| id | bytes | sha256 | introducing commit | date | exposure | legacy | tagging |")
    lines.append("|---|---:|---|---|---|---|---|---|")
    for item in doc["related_lemma_sources"]:
        lines.append(
            f"| `{item['id']}` | {item['bytes']} | `{item['sha256']}` | "
            f"`{item['introducing_commit']}` | {item['introducing_commit_date']} | "
            f"`{item['exposure_class']}` | `{item['legacy_exposure_class']}` | {item['source_tagging']} |"
        )
    lines.append("")
    lines.append("## Template-to-accepted-row counts")
    lines.append("")
    lines.append("| template | accepted rows | rows sample |")
    lines.append("|---|---:|---|")
    by_template = doc.get("accepted_rows_by_template", {})
    for item in doc["templates"]:
        tid = item["id"]
        rows = by_template.get(tid, [])
        sample = ", ".join(rows[:4]) + (" …" if len(rows) > 4 else "")
        lines.append(f"| `{tid}` | {len(rows)} | {sample or '—'} |")
    lines.append("")
    lines.append("## Provenance evidence and notes")
    lines.append("")
    for item in doc["templates"]:
        lines.append(f"### `{item['id']}`")
        lines.append("")
        lines.append(f"- introducing commit: `{item['introducing_commit']}` ({item['introducing_commit_date']}): {item['introducing_subject']}")
        lines.append(f"- discovery: `{item['introducing_method']}` in {item['introducing_paths'] if 'introducing_paths' in item else item['file']}")
        lines.append(f"- origin exposure: `{item['exposure_class']}` (legacy `{item['legacy_exposure_class']}`); human_proof_consulted: {item['human_proof_consulted']}")
        lines.append(f"- proof-local helpers: {', '.join(item.get('proof_local_helpers') or []) or 'none'}")
        lines.append("- evidence: " + "; ".join(f"`{e['path']}` ({e['role']})" for e in item["evidence"]))
        lines.append(f"- notes: {item['notes']}")
        lines.append("")
    return "\n".join(lines) + "\n"


def render_rows_md(doc: dict) -> str:
    lines = []
    lines.append("# Template provenance by accepted row (T11.119.6)")
    lines.append("")
    lines.append("Deterministic output of `tools/template_provenance.py --write`; do not hand-edit.")
    lines.append("")
    lines.append("Self-containment and template-origin exposure are separate questions. No row is")
    lines.append("claimed independently constructed (`independently_constructed_claim=false`).")
    lines.append("")
    c = doc["counts"]
    lines.append("## Counts")
    lines.append("")
    lines.append(f"- accepted rows: **{c['accepted_rows']}**")
    lines.append(f"- rows with a scanned-template match: **{c['rows_with_template_match']}**")
    lines.append(f"- rows without a scanned-template match: **{c['rows_without_template_match']}**")
    lines.append("- rows by origin resolution: " + ", ".join(
        f"`{k}`={v}" for k, v in sorted(c.get("rows_by_origin_resolution", {}).items())
    ))
    lines.append("- rows by construction-receipt lock relation: " + ", ".join(
        f"`{k}`={v}" for k, v in sorted(c.get("rows_by_construction_lock_relation", {}).items())
    ))
    lines.append("- unmatched rows by origin exposure: " + ", ".join(
        f"`{k}`={v}" for k, v in sorted(c.get("rows_without_template_match_by_origin_exposure", {}).items())
    ))
    lines.append("- rows by template-origin exposure summary: " + ", ".join(
        f"`{k}`={v}" for k, v in sorted(c["rows_by_template_origin_exposure_summary"].items())
    ))
    lines.append("- rows by template-origin exposure class: " + ", ".join(
        f"`{k}`={v}" for k, v in sorted(c["rows_by_template_origin_exposure_class"].items())
    ))
    lines.append("- rows by row construction exposure class: " + ", ".join(
        f"`{k}`={v}" for k, v in sorted(c["rows_by_row_construction_exposure_class"].items())
    ))
    lines.append("- rows by self-containment status: " + ", ".join(
        f"`{k}`={v}" for k, v in sorted(c["rows_by_self_contained_status"].items())
    ))
    lines.append("")
    lock = doc["scope"].get("lock") or {}
    if lock:
        lines.append("## Post-lock rule boundary")
        lines.append("")
        lines.append(
            f"- lock decision: `{lock.get('decision_record')}` at commit "
            f"`{lock.get('commit')}` ({lock.get('timestamp')})"
        )
        lines.append(f"- {lock.get('rule')}")
        lines.append("")
    lines.append("## Per-row table")
    lines.append("")
    lines.append(
        "| task | origin exposure | classes | construction exposure | self-contained | resolution | route / templates | route commit | build date | lock |"
    )
    lines.append("|---|---|---|---|---|---|---|---|---|---|")
    for row in doc["rows"]:
        templates = ", ".join(f"`{t}`" for t in row["template_ids"]) or "—"
        oc = row.get("origin_classification")
        if row["template_ids"]:
            route = templates
            route_commit = "—"
        elif isinstance(oc, dict) and oc.get("status") == "classified":
            route = f"`{oc.get('route_id')}`"
            route_commit = f"`{oc.get('introducing_commit')}`"
        else:
            route = (oc or {}).get("unresolved_reason", "—") if isinstance(oc, dict) else "—"
            route_commit = "—"
        lines.append(
            f"| `{row['task']}` | `{row['template_origin_exposure_summary']}` | "
            f"{', '.join(f'`{c}`' for c in row['template_origin_exposure_classes']) or '—'} | "
            f"`{row['row_construction_exposure_class']}` | `{row['self_contained_status']}` | "
            f"`{row.get('origin_resolution')}` | {route} | {route_commit} | "
            f"`{row.get('construction_receipt_date')}` | `{row.get('construction_lock_relation')}` |"
        )
    lines.append("")
    lines.append("## Unmatched-row classification detail")
    lines.append("")
    lines.append(
        "| task | route | source files | route introducing commit | route date | build receipt | build date | lock | exposure | human proof consulted | evidence |"
    )
    lines.append("|---|---|---|---|---|---|---|---|---|---|---|")
    for row in doc["rows"]:
        if row["template_ids"]:
            continue
        oc = row.get("origin_classification") or {}
        evidence = "; ".join(
            f"`{e.get('path')}`" for e in (oc.get("evidence") or []) if isinstance(e, dict)
        ) or "—"
        lines.append(
            f"| `{row['task']}` | `{oc.get('route_id', 'unresolved')}` | "
            f"{', '.join(f'`{p}`' for p in (oc.get('source_files') or [])) or '—'} | "
            f"`{oc.get('introducing_commit', 'unknown')}` | `{oc.get('introducing_commit_date', 'unknown')}` | "
            f"`{row.get('construction_receipt')}` | `{row.get('construction_receipt_date')}` | "
            f"`{oc.get('lock_relation', 'unknown')}` | `{oc.get('exposure_class')}` | "
            f"{oc.get('human_proof_consulted', 'unknown')} | {evidence} |"
        )
    lines.append("")
    return "\n".join(lines) + "\n"


def finalize_map(root: Path, map_doc: dict, rows_doc: dict) -> dict:
    templates = map_doc["templates"]
    related = map_doc["related_lemma_sources"]
    by_class = {}
    by_legacy = {}
    by_file = {}
    by_commit = {}
    for item in templates:
        by_class[item["exposure_class"]] = by_class.get(item["exposure_class"], 0) + 1
        by_legacy[item["legacy_exposure_class"]] = by_legacy.get(item["legacy_exposure_class"], 0) + 1
        by_file[item["file"]] = by_file.get(item["file"], 0) + 1
        by_commit[item["introducing_commit"]] = by_commit.get(item["introducing_commit"], 0) + 1
    map_doc["counts"] = {
        "templates_total": len(templates),
        "const_templates": sum(1 for t in templates if t["kind"] == "const"),
        "dynamic_templates": sum(1 for t in templates if t["kind"] == "dynamic-template-fn"),
        "related_lemma_sources": len(related),
        "by_exposure_class": dict(sorted(by_class.items())),
        "by_legacy_exposure_class": dict(sorted(by_legacy.items())),
        "by_file": dict(sorted(by_file.items())),
        "by_introducing_commit": dict(sorted(by_commit.items())),
        "unknown_needs_review": by_class.get("unknown-needs-review", 0),
        "pre_lock_unknown": by_class.get("pre-lock-unknown", 0),
        "consulted_proof_derived": by_class.get("consulted-proof-derived", 0),
        "pre_lock_local_source": by_class.get("pre-lock-local-source", 0),
        "post_lock_no_human_proof_recorded": by_class.get("post-lock-no-human-proof-recorded", 0),
        "with_proof_local_helpers": sum(1 for t in templates if t.get("proof_local_helpers")),
        "unknown_introducing_commit": sum(
            1 for t in templates if t.get("history_status") != "determined"
        ),
    }
    map_doc["accepted_rows_by_template"] = rows_doc["accepted_rows_by_template"]
    map_doc["row_origin_resolution_counts"] = rows_doc["counts"].get(
        "rows_by_origin_resolution", {}
    )
    summary = rows_doc["counts"]["rows_by_template_origin_exposure_summary"]
    map_doc["unknown_or_mixed"] = {
        "row_exposure_summary_counts": summary,
        "row_origin_resolution_counts": rows_doc["counts"].get("rows_by_origin_resolution", {}),
        "row_unmatched_lock_relation_counts": {
            k: sum(
                1 for row in rows_doc["rows"]
                if not row.get("template_ids") and row.get("construction_lock_relation") == k
            )
            for k in sorted({row.get("construction_lock_relation") for row in rows_doc["rows"] if not row.get("template_ids")})
        },
        "templates_unknown_needs_review": [
            t["id"] for t in templates if t["exposure_class"] == "unknown-needs-review"
        ],
        "templates_pre_lock_unknown": [
            t["id"] for t in templates if t["exposure_class"] == "pre-lock-unknown"
        ],
        "note": (
            "Rows with a scanned-template match carry the template origin class; "
            "rows without a scanned-template match are classified from their "
            "committed construction receipt, source route and read-only git "
            "history. Genuine unknowns stay unknown-needs-review with an explicit "
            "reason. No row is implied independent."
        ),
    }
    return map_doc


# ---------------------------------------------------------------------------
# Source tagging
# ---------------------------------------------------------------------------

TAG_LINE_RE = re.compile(r"^([ \t]*)// TEMPLATE_PROVENANCE\b")


def _tag_line(indent: str, item: dict) -> str:
    helpers = ",".join(item.get("proof_local_helpers") or []) or "none"
    evidence = item["evidence"][0]["path"] if item.get("evidence") else "none"
    return (
        f"{indent}// TEMPLATE_PROVENANCE id={item['id']} "
        f"commit={item['introducing_commit']} exposure={item['exposure_class']} "
        f"proof_local_helpers={helpers} source={evidence}"
    )


def apply_tags(root: Path) -> int:
    root = Path(root)
    map_doc = build_map(root)
    by_loc = {}
    for item in map_doc["templates"]:
        if item["source_tagging"] != "comment":
            continue
        by_loc.setdefault(item["file"], []).append(item)

    changed_files = 0
    for rel in TAG_FILES:
        items = sorted(by_loc.get(rel, []), key=lambda x: x["start_line"], reverse=True)
        path = root / rel
        lines = path.read_text(encoding="utf-8").splitlines()
        changed = False
        for item in items:
            line_idx = item["start_line"] - 1
            decl_line = lines[line_idx]
            indent = re.match(r"^([ \t]*)", decl_line).group(1)
            new_tag = _tag_line(indent, item)
            # If a provenance line already sits immediately above, replace it.
            if line_idx > 0 and TAG_LINE_RE.match(lines[line_idx - 1]):
                if lines[line_idx - 1] != new_tag:
                    lines[line_idx - 1] = new_tag
                    changed = True
            else:
                lines.insert(line_idx, new_tag)
                changed = True
        if changed:
            path.write_text("\n".join(lines) + "\n", encoding="utf-8")
            changed_files += 1
            print(f"template_provenance: tagged {rel} ({len(items)} template(s))")
    print(f"template_provenance: apply-tags changed_files={changed_files}")
    return 0


def check_tags(root: Path, map_doc: dict) -> int:
    root = Path(root)
    problems = []
    by_file = {}
    for item in map_doc["templates"]:
        if item["source_tagging"] == "comment":
            by_file.setdefault(item["file"], []).append(item)
    for rel, items in sorted(by_file.items()):
        path = root / rel
        lines = path.read_text(encoding="utf-8").splitlines()
        for item in items:
            idx = item["start_line"] - 1
            if idx <= 0:
                problems.append(f"{rel}:{item['start_line']}: missing tag line above {item['id']}")
                continue
            prev = lines[idx - 1]
            expected_prefix = (
                f"// TEMPLATE_PROVENANCE id={item['id']} commit={item['introducing_commit']} "
                f"exposure={item['exposure_class']} "
                f"proof_local_helpers={','.join(item.get('proof_local_helpers') or []) or 'none'} "
            )
            if expected_prefix not in prev:
                problems.append(
                    f"{rel}:{item['start_line']}: tag mismatch for {item['id']}: {prev.strip()!r}"
                )
            if not lines[idx].startswith((" ", "\t")) and not lines[idx].startswith(("const ", "pub const ")):
                const_line = next(
                    (ln for ln in lines[idx : idx + 3] if re.match(r"^[ \t]*(pub[ \t]+)?const[ \t]+", ln)),
                    "",
                )
                if not const_line and not re.match(r"^[ \t]*fn[ \t]+", lines[idx]):
                    problems.append(f"{rel}:{item['start_line']}: declaration not found for {item['id']}")
    if problems:
        for p in problems:
            print(f"template_provenance: TAG ERROR {p}", file=sys.stderr)
        return 1
    return 0


# ---------------------------------------------------------------------------
# Construction records
# ---------------------------------------------------------------------------

def _record_template_entries(rows_doc: dict, map_doc: dict) -> dict[str, list[dict]]:
    entries = {item["id"]: item for item in map_doc["templates"]}
    for item in map_doc["related_lemma_sources"]:
        entries[item["id"]] = item
    out = {}
    for row in rows_doc["rows"]:
        if not row.get("construction_record"):
            continue
        tags = []
        for tid in row["template_ids"]:
            item = entries[tid]
            tags.append(
                {
                    "id": item["id"],
                    "name": item.get("name"),
                    "source": item.get("file") or item.get("path"),
                    "kind": item.get("kind"),
                    "introducing_commit": item["introducing_commit"],
                    "introducing_commit_date": item["introducing_commit_date"],
                    "introducing_subject": item["introducing_subject"],
                    "exposure_class": item["exposure_class"],
                    "legacy_exposure_class": item["legacy_exposure_class"],
                    "human_proof_consulted": item["human_proof_consulted"],
                    "proof_local_helpers": item.get("proof_local_helpers", []),
                    "source_sha256": item.get("text_sha256") or item.get("sha256"),
                    "evidence": item["evidence"],
                    "notes": item.get("notes", ""),
                }
            )
        out[row["task"]] = tags
    return out


def _tag_object(task: str, tags: list[dict], record: dict, map_sha256: str) -> dict:
    classes = sorted({t["exposure_class"] for t in tags})
    summary, legacy = _exposure_summary(classes)
    existing = (record.get("exposure") or {}).get("exposure_class")
    return {
        "schema": CONSTRUCTION_TAG_SCHEMA,
        "map": MAP_JSON_REL,
        "map_sha256": map_sha256,
        "templates": tags,
        "origin_exposure_classes": classes,
        "origin_exposure_summary": summary,
        "legacy_template_exposure_class": legacy,
        "row_construction_exposure_class": existing if existing in LEGACY_EXPOSURE_CLASSES else legacy,
        "self_contained_claim_separate": True,
        "independently_built_claim": False,
        "notes": (
            "Template-origin exposure carried into the construction level. "
            "Self-containment is a separate audit (research/axis-a/answer-self-containment.json). "
            "No row is claimed independently constructed; no coverage/admission change is made."
        ),
    }


def write_construction_records(root: Path, map_doc: dict, rows_doc: dict, map_sha256: str) -> int:
    root = Path(root)
    tags_by_task = _record_template_entries(rows_doc, map_doc)
    record_dir = root / RECORDS_DIR_REL
    updated = 0
    for path in sorted(record_dir.glob("*.construction.json")):
        record = json.loads(path.read_text(encoding="utf-8"))
        task = str(record.get("task") or "")
        tags = tags_by_task.get(task)
        if not tags:
            raise SystemExit(
                f"template_provenance: no matched template provenance for construction record {path.name}"
            )
        # Refresh evidence digests for any tagged Rust source that is listed.
        changed_evidence = False
        for item in record.get("evidence", []):
            if not isinstance(item, dict):
                continue
            rel = str(item.get("path") or "")
            if rel in TAG_FILES:
                current = _sha256((root / rel).read_bytes())
                if item.get("sha256") != current:
                    item["sha256"] = current
                    changed_evidence = True
        record["template_provenance"] = _tag_object(task, tags, record, map_sha256)
        text = json.dumps(record, indent=2, ensure_ascii=False) + "\n"
        if path.read_text(encoding="utf-8") != text:
            path.write_text(text, encoding="utf-8")
            updated += 1
            print(f"template_provenance: updated construction record {path.name}")
        elif changed_evidence:
            print(f"template_provenance: refreshed evidence digest in {path.name}")
    # Regenerate hand-choices ledger with current record digests.
    sys.path.insert(0, str(root / "tools"))
    import evidence_dimensions as ed  # noqa: E402

    ed._regenerate_hand_choices_ledger(str(record_dir), str(record_dir / "hand-choices.csv"))
    print(f"template_provenance: regenerated {HAND_CHOICES_REL}; records updated={updated}")
    return 0


def check_construction_records(root: Path, map_doc: dict, rows_doc: dict, map_sha256: str) -> int:
    root = Path(root)
    tags_by_task = _record_template_entries(rows_doc, map_doc)
    record_dir = root / RECORDS_DIR_REL
    problems = []
    record_digests = {}
    for path in sorted(record_dir.glob("*.construction.json")):
        try:
            data = path.read_bytes()
            record = json.loads(data)
        except (OSError, json.JSONDecodeError) as exc:
            problems.append(f"{path.name}: unreadable: {exc}")
            continue
        record_digests[str(record.get("task") or "")] = _sha256(data)
        task = str(record.get("task") or "")
        tags = tags_by_task.get(task)
        if not tags:
            problems.append(f"{path.name}: no matched template tags")
            continue
        expected = _tag_object(task, tags, record, map_sha256)
        actual = record.get("template_provenance")
        if not isinstance(actual, dict):
            problems.append(f"{path.name}: missing template_provenance")
            continue
        if actual != expected:
            # provide a short diagnosis without dumping the whole object
            for key in sorted(set(expected) | set(actual)):
                if expected.get(key) != actual.get(key):
                    problems.append(f"{path.name}: template_provenance.{key} stale/mismatch")
        for item in record.get("evidence", []):
            if not isinstance(item, dict):
                continue
            rel = str(item.get("path") or "")
            if rel in TAG_FILES:
                current = _sha256((root / rel).read_bytes())
                if item.get("sha256") != current:
                    problems.append(
                        f"{path.name}: evidence {rel} sha256 stale (recorded={item.get('sha256')}, current={current})"
                    )
    ledger_path = root / HAND_CHOICES_REL
    if not ledger_path.is_file():
        problems.append("hand-choices.csv missing")
    else:
        with ledger_path.open(newline="", encoding="utf-8") as handle:
            for row in csv.DictReader(handle):
                task = str(row.get("task") or "")
                if task not in record_digests:
                    problems.append(f"hand-choices.csv: unknown task {task}")
                elif row.get("record_sha256") != record_digests[task]:
                    problems.append(f"hand-choices.csv: record_sha256 stale for {task}")
    if problems:
        for p in problems:
            print(f"template_provenance: RECORD ERROR {p}", file=sys.stderr)
        return 1
    return 0


def check_schema(root: Path) -> int:
    path = root / SCHEMA_REL
    if not path.is_file():
        print(f"template_provenance: missing schema {SCHEMA_REL}", file=sys.stderr)
        return 1
    try:
        schema = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        print(f"template_provenance: unreadable schema: {exc}", file=sys.stderr)
        return 1
    props = (schema.get("properties") or {})
    if "template_provenance" not in props:
        print("template_provenance: schema missing template_provenance property", file=sys.stderr)
        return 1
    tp = props["template_provenance"]
    if tp.get("type") != "object":
        print("template_provenance: schema template_provenance is not an object", file=sys.stderr)
        return 1
    return 0


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------

def _write_text(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def _census_freshness_problems(root: Path) -> list[str]:
    problems = []
    census_path = root / CURRENT_EMISSION_REL
    if not census_path.is_file():
        return ["current-emission.csv missing"]
    try:
        sys.path.insert(0, str(root / "tools"))
        import evidence_dimensions as ed  # noqa: E402

        current_source = ed.emitter_source_identity(str(root))
    except Exception as exc:  # pragma: no cover - defensive
        return [f"cannot compute emitter source identity: {exc}"]
    with census_path.open(newline="", encoding="utf-8") as handle:
        rows = list(csv.DictReader(handle))
    values = {str(r.get("emitter_source_sha256") or "").strip().lower() for r in rows}
    if values != {current_source}:
        problems.append(
            "current-emission.csv emitter_source_sha256 is stale: "
            f"recorded={sorted(values)} current={current_source}"
        )
    return problems


def main(argv: list[str] | None = None) -> int:
    argv = list(sys.argv[1:] if argv is None else argv)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default=str(ROOT_DEFAULT))
    parser.add_argument("--apply-tags", action="store_true",
                        help="insert/replace TEMPLATE_PROVENANCE comments in tagged Rust sources")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--write", action="store_true",
                       help="write reports and tag construction records")
    group.add_argument("--check", action="store_true",
                       help="verify source tags, reports, schema, construction records, census freshness")
    args = parser.parse_args(argv)
    root = Path(args.root).resolve()

    if args.apply_tags:
        return apply_tags(root)

    map_doc = build_map(root)
    rows_doc = build_rows(root, map_doc)
    map_doc = finalize_map(root, map_doc, rows_doc)
    map_json = render_map_json(map_doc)
    map_md = render_map_md(map_doc)
    rows_json = render_rows_json(rows_doc)
    rows_md = render_rows_md(rows_doc)
    map_sha = _sha256(map_json.encode("utf-8"))

    if args.write:
        _write_text(root / MAP_JSON_REL, map_json)
        _write_text(root / MAP_MD_REL, map_md)
        _write_text(root / ROWS_JSON_REL, rows_json)
        _write_text(root / ROWS_MD_REL, rows_md)
        write_construction_records(root, map_doc, rows_doc, map_sha)
        print(
            "template_provenance: wrote "
            f"{MAP_JSON_REL} ({len(map_json.encode('utf-8'))} bytes), "
            f"{MAP_MD_REL} ({len(map_md.encode('utf-8'))} bytes), "
            f"{ROWS_JSON_REL} ({len(rows_json.encode('utf-8'))} bytes), "
            f"{ROWS_MD_REL} ({len(rows_md.encode('utf-8'))} bytes); "
            f"templates={map_doc['counts']['templates_total']} "
            f"consulted={map_doc['counts']['consulted_proof_derived']} "
            f"pre_lock_unknown={map_doc['counts']['pre_lock_unknown']} "
            f"unknown_needs_review={map_doc['counts']['unknown_needs_review']} "
            f"rows={rows_doc['counts']['accepted_rows']} "
            f"rows_matched={rows_doc['counts']['rows_with_template_match']} "
            f"rows_classified={rows_doc['counts'].get('rows_by_origin_resolution', {}).get('classified-from-construction-receipt', 0)} "
            f"rows_unresolved={rows_doc['counts'].get('rows_by_origin_resolution', {}).get('unresolved', 0)}"
        )
        return 0

    if args.check:
        ok = True
        # Fresh reports must match exactly.
        for rel, expected in (
            (MAP_JSON_REL, map_json),
            (MAP_MD_REL, map_md),
            (ROWS_JSON_REL, rows_json),
            (ROWS_MD_REL, rows_md),
        ):
            path = root / rel
            if not path.is_file():
                print(f"template_provenance: missing report {rel}", file=sys.stderr)
                ok = False
                continue
            actual = path.read_text(encoding="utf-8")
            if actual != expected:
                print(f"template_provenance: stale report {rel}", file=sys.stderr)
                ok = False
        if check_tags(root, map_doc) != 0:
            ok = False
        if check_schema(root) != 0:
            ok = False
        if check_construction_records(root, map_doc, rows_doc, map_sha) != 0:
            ok = False
        for problem in _census_freshness_problems(root):
            print(f"template_provenance: CENSUS ERROR {problem}", file=sys.stderr)
            ok = False
        if not ok:
            return 1
        print(
            "template_provenance: OK "
            f"templates={map_doc['counts']['templates_total']} "
            f"consulted={map_doc['counts']['consulted_proof_derived']} "
            f"pre_lock_unknown={map_doc['counts']['pre_lock_unknown']} "
            f"unknown_needs_review={map_doc['counts']['unknown_needs_review']} "
            f"rows={rows_doc['counts']['accepted_rows']} "
            f"rows_matched={rows_doc['counts']['rows_with_template_match']} "
            f"rows_classified={rows_doc['counts'].get('rows_by_origin_resolution', {}).get('classified-from-construction-receipt', 0)} "
            f"rows_unresolved={rows_doc['counts'].get('rows_by_origin_resolution', {}).get('unresolved', 0)} "
            f"tags=ok schema=ok records=ok census=ok"
        )
        return 0

    parser.error("use --write, --check or --apply-tags")
    return 2


if __name__ == "__main__":
    sys.exit(main())
