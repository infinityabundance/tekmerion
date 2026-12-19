#!/usr/bin/env python3
"""tools/rate_confidence_report.py — committed rate report with Wilson CIs (T11.117.11).

Reads committed evidence under research/ and writes (or checks) byte-identical:

    research/axis-a/rate-confidence-intervals.json
    research/axis-a/rate-confidence-intervals.md

Every k/n, source path and line/field reference is derived from the committed
files at generation time; no number is hand-typed.  Every binomial rate carries
the exact 95% Wilson score interval from tools/rate_stats.py.  Counts/censuses,
deterministic subsets and sampled experiments are labelled by kind; rates that
are not binomial proportions (timings, speedup ratios, medians) are listed under
``not_converted`` rather than invented.

Usage:
    python3 tools/rate_confidence_report.py --write
    python3 tools/rate_confidence_report.py --check
"""

from __future__ import annotations

import argparse
import csv
import json
import re
import sys
from pathlib import Path
from typing import Any

REPO = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(Path(__file__).resolve().parent))

import rate_stats as rs  # noqa: E402

JSON_OUT = REPO / "research" / "axis-a" / "rate-confidence-intervals.json"
MD_OUT = REPO / "research" / "axis-a" / "rate-confidence-intervals.md"
CONF = 0.95


def read_json(rel: str) -> Any:
    return json.loads((REPO / rel).read_text(encoding="utf-8"))


def find_lines(rel: str, needle: str) -> list[int]:
    lines = (REPO / rel).read_text(encoding="utf-8").splitlines()
    return [i for i, line in enumerate(lines, 1) if needle in line]


def find_line_one(rel: str, needle: str) -> int:
    hits = find_lines(rel, needle)
    if not hits:
        raise RuntimeError(f"needle not found in {rel}: {needle!r}")
    return hits[0]


def read_csv(rel: str) -> list[dict[str, str]]:
    with (REPO / rel).open(newline="", encoding="utf-8") as fh:
        return list(csv.DictReader(fh))


def src(path: str, *, field: str | None = None, lines: list[int] | None = None, note: str | None = None) -> dict[str, Any]:
    out: dict[str, Any] = {"path": path}
    if field is not None:
        out["field"] = field
    if lines:
        out["lines"] = lines
    if note is not None:
        out["note"] = note
    if field is None and not lines:
        raise ValueError(f"source for {path} needs field or lines")
    return out


def entry(
    *,
    id_: str,
    label: str,
    k: int,
    n: int,
    kind: str,
    scope: str,
    sources: list[dict[str, Any]],
    notes: str | None = None,
) -> dict[str, Any]:
    w = rs.wilson_interval(k, n, CONF)
    if not w["defined"]:
        raise RuntimeError(f"rate {id_} has no trials")
    out: dict[str, Any] = {
        "id": id_,
        "label": label,
        "k": k,
        "n": n,
        "kind": kind,
        "scope": scope,
        "source": sources,
        "wilson_95": {
            "estimate": w["estimate"],
            "low": w["low"],
            "high": w["high"],
            "z": w["z"],
            "defined": w["defined"],
        },
    }
    if notes is not None:
        out["notes"] = notes
    return out


def build_rates() -> tuple[list[dict[str, Any]], list[dict[str, Any]]]:
    rates: list[dict[str, Any]] = []

    # --- mutation evidence (XCII.747) -------------------------------------
    fast_path = "research/experiments/xcii747/fast-results.json"
    fast = read_json(fast_path)
    killed_fast = int(fast["killed_fast"])
    survived_fast = int(fast["survived_fast"])
    mutants = int(fast["mutant_count"])
    if fast["fast_mutation_score"] != f"{killed_fast}/{mutants}":
        raise RuntimeError("fast_mutation_score disagrees with killed_fast/mutant_count")
    if killed_fast + survived_fast != mutants:
        raise RuntimeError("killed_fast + survived_fast != mutant_count")
    m_receipt = "research/receipts/xcii747-mutation-harness.md"
    rates.append(
        entry(
            id_="mutation_fast_killed",
            label="Mutation campaign killed (fast concrete counterexample search)",
            k=killed_fast,
            n=mutants,
            kind="deterministic-campaign",
            scope=(
                "Development fixture arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT; "
                "100 deterministic instruction mutants of the committed private dev-corpus "
                "routine, 91 killed by bounded concrete counterexample search (never a proof)."
            ),
            sources=[
                src(fast_path, field="killed_fast / mutant_count (and fast_mutation_score)"),
                src(m_receipt, lines=[find_line_one(m_receipt, "**91/100 were killed**"), find_line_one(m_receipt, "fast killed=91/100")]),
            ],
            notes="Census of all 100 generated mutants, not a random sample; bounded development oracle.",
        )
    )
    rates.append(
        entry(
            id_="mutation_fast_survivors",
            label="Mutation campaign recorded survivors (equivalence ledger)",
            k=survived_fast,
            n=mutants,
            kind="deterministic-campaign",
            scope=(
                "Same 100-mutant development-fixture campaign; 9 survivors recorded with explicit "
                "equivalence reasons under the row precondition/dead final carry, not silently dropped."
            ),
            sources=[
                src(fast_path, field="survived_fast / mutant_count"),
                src(m_receipt, lines=[find_line_one(m_receipt, "9 recorded equivalent-run survivor entries")]),
            ],
            notes="Complement of killed_fast in the same deterministic mutant set; equivalence reasons in fast-results.json.",
        )
    )

    kernel_files = sorted((REPO / "research/experiments/xcii747/kernel").glob("*.json"))
    kernel_records = [json.loads(p.read_text(encoding="utf-8")) for p in kernel_files]
    kernel_killed = sum(
        1
        for rec in kernel_records
        if rec.get("killed") is True and rec.get("status") == "killed_kernel_or_adjudicator"
    )
    kernel_sources = [
        src(
            str(p.relative_to(REPO)),
            field="killed == true and status == 'killed_kernel_or_adjudicator'",
        )
        for p in kernel_files
    ]
    kernel_sources.append(
        src(m_receipt, lines=[find_line_one(m_receipt, "**5-mutant kernel/adjudicator subset was"), find_line_one(m_receipt, "kernel-subset mutation score is **5/5")])
    )
    rates.append(
        entry(
            id_="mutation_kernel_subset_killed",
            label="Bounded kernel/adjudicator mutation subset refused (killed)",
            k=kernel_killed,
            n=len(kernel_records),
            kind="deterministic-subset",
            scope=(
                "Development fixture arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT; bounded "
                "5-mutant representative subset (M013, M043, M050, M052, M059) run through "
                "sealed_capture -> HOL kernel -> adjudicate; all 5 refused by kernel/adjudicator."
            ),
            sources=kernel_sources,
            notes="Chosen representative subset, not a random sample; the other 95 mutants have fast-counterexample-only evidence.",
        )
    )

    stmt_path = "research/experiments/xcii747/statements.json"
    stmt = read_json(stmt_path)
    stmt_refused = int(stmt["refused_count"])
    stmt_total = int(stmt["total"])
    if stmt["refusal_score"] != f"{stmt_refused}/{stmt_total}":
        raise RuntimeError("statement refusal_score disagrees with refused_count/total")
    rates.append(
        entry(
            id_="mutation_statement_refusal",
            label="Weak/loose statement mutants refused",
            k=stmt_refused,
            n=stmt_total,
            kind="deterministic-subset",
            scope=(
                "Development fixture arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT; two deliberately "
                "weakened/loosened statement mutants (S1 weaken conclusion, S2 loosen precondition) "
                "refused 2/2 by the sealed binding checker (rc=4) and adjudicator ConclusionMismatch (rc=1)."
            ),
            sources=[
                src(stmt_path, field="refused_count / total (and refusal_score)"),
                src(m_receipt, lines=[find_line_one(m_receipt, "mutation_harness: statement refused=2/2"), find_line_one(m_receipt, "Statement refusal score: **2/2**")]),
            ],
            notes="Deterministic two-mutant specification campaign, not a random sample.",
        )
    )

    # --- paired performance gate (XCII.735) -------------------------------
    perf_path = "research/receipts/xcii735-sealed-performance-gate-report.json"
    perf = read_json(perf_path)
    ev = perf["fields"]["improvement_statistically_supported"]["evidence"]
    pos = int(ev["positive_pairs"])
    neg = int(ev["negative_pairs"])
    ties = int(ev["ties"])
    samples = int(ev["samples"])
    if pos + neg + ties != samples:
        raise RuntimeError("paired perf pair counts do not sum to samples")
    perf_receipt = "research/receipts/xcii735-sealed-performance-gate.md"
    rates.append(
        entry(
            id_="paired_perf_wins",
            label="Paired fresh-process performance wins (optimized vs baseline)",
            k=pos,
            n=samples,
            kind="paired-sample",
            scope=(
                "Sealed performance-gate candidate incremental residual-directed discovery (DSFB) "
                "schedule vs full recompute on the committed fixture; 11 paired fresh-process elapsed-time "
                "samples with deterministic alternating order; exact two-sided sign test p=0.0009765625."
            ),
            sources=[
                src(perf_path, field="fields.improvement_statistically_supported.evidence.positive_pairs / .samples (also benchmarks.statistics.positive_pairs / samples)"),
                src(perf_receipt, lines=[find_line_one(perf_receipt, "11/11 paired wins"), find_line_one(perf_receipt, "positive `11`, negative `0`, ties `0`")]),
            ],
            notes="Isolated tool measurement, not a HOL/kernel proof-time claim; all 11 pairs favor optimized.",
        )
    )

    # --- private witness kernel checks (XCII.719, XCII.720) ---------------
    for id_, label, manifest_rel, receipt_rel, theorem_prefix, scope in [
        (
            "tomont_real_private_witnesses_checked",
            "Private tomont-real witnesses kernel-checked",
            "research/dev-corpus/tomont-real/sealed-manifest.json",
            "research/receipts/xcii719-tomont-real-witnesses.md",
            "P_TOMONT_REAL_",
            (
                "Three private synthetic tomont-real development-corpus witnesses (ARM p384-like, "
                "ARM p521-like, x86 p384-like) kernel-checked with ===VERDICT=== status=checked "
                "(kernel/adjudicator rc=0); not benchmark targets and not a random sample."
            ),
        ),
        (
            "cmul_real_private_witnesses_checked",
            "Private cmul-real witnesses kernel-checked",
            "research/dev-corpus/cmul-real/sealed-manifest.json",
            "research/receipts/xcii720-cmul-real-witnesses.md",
            "P_CMUL_REAL_",
            (
                "Two private synthetic full-reduction cmul development-corpus witnesses (x86 p384-like, "
                "x86 p521-like) kernel-checked with ===VERDICT=== status=checked (kernel/adjudicator rc=0); "
                "not benchmark targets and not a random sample."
            ),
        ),
    ]:
        manifest = read_json(manifest_rel)
        n = len(manifest["tasks"])
        checked_lines = find_lines(receipt_rel, "===VERDICT=== status=checked theorem=" + theorem_prefix)
        k = len(checked_lines)
        if n != k:
            raise RuntimeError(f"{id_}: manifest tasks={n} but checked receipt lines={k}")
        if any(t.get("status") != "valid" for t in manifest["tasks"]):
            raise RuntimeError(f"{id_}: manifest task status not valid")
        rates.append(
            entry(
                id_=id_,
                label=label,
                k=k,
                n=n,
                kind="deterministic-subset",
                scope=scope,
                sources=[
                    src(manifest_rel, field="tasks (all status=valid; length)"),
                    src(receipt_rel, lines=checked_lines, field=f"===VERDICT=== status=checked theorem={theorem_prefix}*"),
                ],
                notes="Development corpus witness check; not benchmark coverage or admission.",
            )
        )

    # --- answer self-containment and evidence completeness ---------------
    sc_path = "research/axis-a/answer-self-containment.json"
    sc = read_json(sc_path)
    sc_sum = sc["summary"]
    k_sc = int(sc_sum["self_contained_rows"])
    n_sc = int(sc_sum["scanned_rows"])
    if int(sc_sum["unbound_rows"]) + k_sc != n_sc or int(sc_sum["accepted_rows"]) != n_sc:
        raise RuntimeError("answer self-containment counts inconsistent")
    sc_report = "research/axis-a/answer-self-containment.md"
    rates.append(
        entry(
            id_="answer_self_containment",
            label="Accepted answers self-contained against public query + allowlist",
            k=k_sc,
            n=n_sc,
            kind="census",
            scope=(
                "Static scanner over all 279 accepted rows in research/axis-a/coverage.csv; "
                "answer.fed / statement.txt bytes against committed allowlist; 246 self-contained, 33 unbound. "
                "Not a proof, replay or admission rate."
            ),
            sources=[
                src(sc_path, field="summary.self_contained_rows / summary.scanned_rows (summary.accepted_rows=279, summary.unbound_rows=33)"),
                src(sc_report, lines=[find_line_one(sc_report, "- self-contained rows: **246**"), find_line_one(sc_report, "- accepted rows: **279**")]),
            ],
            notes="Full census of accepted rows; unbound identifiers are fail-closed, not repaired here.",
        )
    )

    comp_path = "research/axis-a/evidence-record-completeness.json"
    comp = read_json(comp_path)
    comp_sum = comp["summary"]
    k_comp = int(comp_sum["fully_complete_rows"])
    n_comp = int(comp_sum["rows"])
    if int(comp_sum["fully_complete_rows"]) != int(comp_sum["rows"]) - int(comp_sum["gap_rows"]):
        raise RuntimeError("evidence-record completeness counts inconsistent")
    comp_report = "research/axis-a/evidence-record-completeness.md"
    rates.append(
        entry(
            id_="evidence_record_completeness",
            label="Evidence records complete (17 recorded components, internal consistency)",
            k=k_comp,
            n=n_comp,
            kind="census",
            scope=(
                "Audit of recorded component presence and internal consistency over 279 accepted rows "
                "and 17 components; 246 fully complete rows, 33 gap rows (246 named gaps). "
                "Establishes recorded digests/internal consistency only, not replay or logical closure."
            ),
            sources=[
                src(comp_path, field="summary.fully_complete_rows / summary.rows (summary.gap_rows=33)"),
                src(comp_report, lines=find_lines(comp_report, "evidence_record_complete 246/279")),
            ],
            notes="Census of recorded evidence metadata, not a re-executed proof rate.",
        )
    )

    replay_path = "research/axis-a/self-containment-replay.json"
    replay = read_json(replay_path)
    r_sum = replay["summary"]
    k_ro = int(r_sum["overall_pass_rows"])
    n_ro = int(r_sum["accepted_rows"])
    if k_ro != int(r_sum["static_self_contained_rows"]):
        raise RuntimeError("replay overall pass differs from static self-contained count")
    rates.append(
        entry(
            id_="self_containment_replay_overall",
            label="Self-containment replay matrix overall pass",
            k=k_ro,
            n=n_ro,
            kind="census",
            scope=(
                "All 279 accepted rows in the deterministic self-containment replay matrix: "
                "246 observation-pass/self-contained, 33 refusal-fail/unbound; 11 rows re-executed with "
                "real no-prefix sealed captures and 268 rows are explicitly evidence-derived."
            ),
            sources=[
                src(replay_path, field="summary.overall_pass_rows / summary.accepted_rows (summary.overall_fail_rows=33)"),
            ],
            notes="Matrix overall count; only the 11-row replay subset is freshly re-executed.",
        )
    )
    k_rp = int(r_sum["replay_verified_pass_rows"])
    n_rp = int(r_sum["replay_verified_rows"])
    if int(r_sum["replay_verified_fail_rows"]) + k_rp != n_rp:
        raise RuntimeError("replay subset counts inconsistent")
    rates.append(
        entry(
            id_="self_containment_replay_subset",
            label="Bounded real no-prefix self-containment replay subset passed",
            k=k_rp,
            n=n_rp,
            kind="deterministic-subset",
            scope=(
                "Bounded 11-row subset re-executed with real sequential no-prefix sealed captures "
                "(8 pass, 3 unbound fail, 0 blocked); the other 268 rows are evidence-derived, not freshly replayed."
            ),
            sources=[
                src(replay_path, field="summary.replay_verified_pass_rows / summary.replay_verified_rows (summary.replay_verified_fail_rows=3)"),
            ],
            notes="Bounded subset selected for re-execution, not a random sample of all 279 rows.",
        )
    )

    # --- coverage ---------------------------------------------------------
    cov_path = "research/axis-a/coverage-summary.json"
    cov = read_json(cov_path)
    k_cov = int(cov["official_accepted"])
    n_cov = int(cov["total"])
    cov_rows = read_csv("research/axis-a/coverage.csv")
    csv_acc = sum(1 for row in cov_rows if row.get("status") == "official_accepted")
    if csv_acc != k_cov or len(cov_rows) != n_cov:
        raise RuntimeError(
            f"coverage-summary ({k_cov}/{n_cov}) disagrees with coverage.csv ({csv_acc}/{len(cov_rows)})"
        )
    rates.append(
        entry(
            id_="coverage_official_accepted",
            label="Official-accepted coverage rows",
            k=k_cov,
            n=n_cov,
            kind="census",
            scope=(
                "Committed benchmark task ledger research/axis-a/coverage.csv: 279 official_accepted "
                "rows out of 898 tasks (619 unsupported, 0 official_failure, 0 superseded). "
                "Census of the full ledger, not a sampled estimate."
            ),
            sources=[
                src(cov_path, field="official_accepted / total"),
                src("research/axis-a/coverage.csv", field="status column: official_accepted count / total rows"),
            ],
            notes="Cross-checked against coverage.csv at generation time; no coverage change is claimed by this task.",
        )
    )
    by_arch = cov["by_arch"]
    for arch in ("arm", "x86"):
        a = by_arch[arch]
        k_a = int(a["accepted"])
        n_a = sum(int(a[key]) for key in ("accepted", "official_failure", "superseded", "unsupported"))
        rates.append(
            entry(
                id_=f"coverage_{arch}_accepted",
                label=f"Official-accepted coverage rows ({arch})",
                k=k_a,
                n=n_a,
                kind="census",
                scope=(
                    f"Committed coverage ledger breakdown for {arch}: {k_a} official_accepted of "
                    f"{n_a} {arch} rows."
                ),
                sources=[
                    src(cov_path, field=f"by_arch.{arch} (accepted / accepted+official_failure+superseded+unsupported)"),
                ],
                notes="Census breakdown of coverage_official_accepted.",
            )
        )

    # --- protected reserve attempts and reserve protocol reports ----------
    r1_path = "research/sealed/reserve1/sealed-results.csv"
    r1_rows = read_csv(r1_path)
    k_r1 = sum(1 for row in r1_rows if row.get("observed_outcome") == "proved")
    n_r1 = len(r1_rows)
    rates.append(
        entry(
            id_="reserve1_proved",
            label="Protected reserve1 jailed run proved",
            k=k_r1,
            n=n_r1,
            kind="protected-reserve-attempt",
            scope=(
                "Reserve1 protected reserve spend: 4 selected targets, one jailed attempt each, "
                "all 4 refused at the classifier/emitter (expected_outcome=proved, observed_outcome=refused). "
                "Protected reserve attempt, not a development sample."
            ),
            sources=[
                src(r1_path, field="observed_outcome column: proved count / 4 rows", lines=list(range(2, 2 + n_r1))),
            ],
            notes="Original record in XCII.641; this report only converts the committed CSV counts.",
        )
    )

    r2_path = "research/sealed/reserve2/sealed-results-normalized.csv"
    r2_rows = read_csv(r2_path)
    k_r2 = sum(1 for row in r2_rows if row.get("observed_outcome") == "emitted")
    n_r2 = len(r2_rows)
    if any(row.get("kernel_verdict") != "residual" for row in r2_rows):
        raise RuntimeError("unexpected reserve2 normalized kernel_verdict")
    r2_md = "research/axis-a/sealed-reserve.md"
    rates.append(
        entry(
            id_="reserve2_emitted",
            label="Protected reserve2 jailed run emitted answers",
            k=k_r2,
            n=n_r2,
            kind="protected-reserve-attempt",
            scope=(
                "Reserve2 protected reserve spend: 3 selected x86 de-Montgomery targets, one jailed "
                "attempt each; all 3 emitted an answer (emitted 3/3) and all 3 left a DISCH_TAC kernel "
                "residual in that run. Emitted is not kernel-checked; later repair/admission is separate history."
            ),
            sources=[
                src(r2_path, field="observed_outcome column: emitted count / 3 rows (kernel_verdict=residual for all 3)", lines=list(range(2, 2 + n_r2))),
                src(r2_md, lines=[find_line_one(r2_md, "jailed run emitted 3/3 answers")]),
            ],
            notes="Protected reserve2 attempt; kernel closure at the recorded run was 0/3 and is not claimed here.",
        )
    )

    rv4_path = "research/axis-a/reserve-target-contracts-v4.json"
    rv4 = read_json(rv4_path)
    k_rv4 = int(rv4["counts"]["v4_supported"])
    n_rv4 = int(rv4["counts"]["total"])
    if k_rv4 + int(rv4["counts"]["v4_unsupported"]) != n_rv4:
        raise RuntimeError("v4 target contract counts inconsistent")
    rates.append(
        entry(
            id_="reserve_v4_contract_supported",
            label="Reserve targets with v4 public-query contracts",
            k=k_rv4,
            n=n_rv4,
            kind="census",
            scope=(
                "Reserve corpus target registry: 5 of 33 reserve targets have a v4 public-query "
                "precondition/modulus-class contract; the other 28 are unsupported/fail-closed. "
                "Contract coverage census, not spend success or eligibility."
            ),
            sources=[
                src(rv4_path, field="counts.v4_supported / counts.total (counts.v4_unsupported=28)"),
            ],
            notes="A v4 contract is a prerequisite for eligibility, not a proof or success rate.",
        )
    )

    # --- arm registry coverage and sealed diagnostic populations ----------
    arm_path = "research/axis-a/arm-registry-coverage.json"
    arm = read_json(arm_path)
    asum = arm["summary"]
    k_arm = int(asum["recognised"])
    n_arm = int(asum["arm_rows"])
    if k_arm + int(asum["missing"]) != n_arm:
        raise RuntimeError("arm registry counts inconsistent")
    arm_md = "research/axis-a/arm-registry-coverage.md"
    rates.append(
        entry(
            id_="arm_registry_recognised",
            label="ARM coverage rows recognised by emitter operation registry",
            k=k_arm,
            n=n_arm,
            kind="census",
            scope=(
                "ARM rows in coverage.csv admitted to the emitter operation registry (not a close "
                "and not a checked theorem): 300 recognised of 463 ARM rows, 163 missing."
            ),
            sources=[
                src(arm_path, field="summary.recognised / summary.arm_rows (summary.missing=163)"),
                src(arm_md, lines=[find_line_one(arm_md, "- Recognised: **300/463**")]),
            ],
            notes="Registry admission census only; no control-flow-close or kernel claim.",
        )
    )
    k_census = int(asum["census_recognised"])
    n_census = int(asum["census_rows"])
    rates.append(
        entry(
            id_="sealed_census_registry_recognised",
            label="Sealed diagnostic census rows recognised by emitter registry",
            k=k_census,
            n=n_census,
            kind="census",
            scope=(
                "Diagnostic sealed census (18 rows) recognised by the operation registry; "
                "this is a registry admission diagnostic, not a proof outcome."
            ),
            sources=[
                src(arm_path, field="summary.census_recognised / summary.census_rows"),
                src(arm_md, lines=[find_line_one(arm_md, "census_registry_recognised 18/18")]),
            ],
            notes="Diagnostic census, not independent synthesis.",
        )
    )

    sealed_path = "research/axis-a/sealed-report.json"
    sealed = read_json(sealed_path)
    for pop, label in [
        ("pilot", "Sealed pilot development-fixture single-attempt success"),
        ("population2", "Sealed population2 development-fixture single-attempt success"),
    ]:
        pobj = sealed["populations"][pop]
        k_s = int(pobj["single_attempt_success"])
        n_s = int(pobj["targets"])
        if int(pobj["emitted"]) != k_s or int(pobj["refused"]) != n_s:
            raise RuntimeError(f"sealed {pop} counts inconsistent")
        rates.append(
            entry(
                id_=f"sealed_{pop}_single_attempt_success",
                label=label,
                k=k_s,
                n=n_s,
                kind="development-fixture-census",
                scope=(
                    f"Recorded sealed {pop} diagnostic population ({n_s} targets, one attempt per target "
                    "at the recorded 8G cap): 0 answers emitted, all refused. Published development fixture; "
                    "not a protected reserve attempt and not independent synthesis."
                ),
                sources=[
                    src(sealed_path, field=f"populations.{pop}.single_attempt_success / populations.{pop}.targets"),
                ],
                notes="Diagnostic census only; no kernel verdict asserted.",
            )
        )

    dep_path = "research/axis-a/dependency-sweep.json"
    dep = read_json(dep_path)
    k_dep = int(dep["totals"]["judge_ok"])
    n_dep = int(dep["evaluator"]["judged"])
    if int(dep["totals"]["judge_fail"]) != 0:
        raise RuntimeError("dependency sweep judge_fail is not zero")
    rates.append(
        entry(
            id_="dependency_sweep_judge_ok",
            label="Opt-in dependency-addressed answers judged OK",
            k=k_dep,
            n=n_dep,
            kind="deterministic-subset",
            scope=(
                "Judge sweep of opt-in dependency-addressed answers for 210 generated accepted tasks: "
                "109 answers reached the official judge and all 109 returned OK; 25 were syntactically "
                "refused and 76 were not run because the 5400 s wall timeout killed the evaluator. "
                "Subset of judged answers, not overall coverage."
            ),
            sources=[
                src(dep_path, field="totals.judge_ok / evaluator.judged (totals.judge_fail=0)"),
            ],
            notes="Historical report snapshot; the subset is the 109 judged answers only; not a coverage revision.",
        )
    )

    # --- disclosure overlap census (MD-derived with line refs) -----------
    disc_md = "research/axis-a/disclosure-overlap.md"
    disc_lines = (REPO / disc_md).read_text(encoding="utf-8").splitlines()
    disc_patterns = [
        ("disclosure_overlap_in_82", "Census targets in the 82", "Census targets in the 82"),
        ("disclosure_already_exposed", "Census targets already in the existing exposure ledger", "Census targets already in the existing exposure ledger"),
        ("disclosure_heldout_marker", "Census targets carrying a default held-out marker", "Census targets carrying a default held-out marker"),
    ]
    for id_, label, anchor in disc_patterns:
        hits = [(i, line) for i, line in enumerate(disc_lines, 1) if anchor in line]
        if len(hits) != 1:
            raise RuntimeError(f"disclosure-overlap anchor {anchor!r} matched {len(hits)} lines")
        lineno, line = hits[0]
        m = re.search(r"\*\*(\d+)/(\d+)\*\*", line)
        if not m:
            m = re.search(r"\b(\d+)/(\d+)\b", line)
        if not m:
            raise RuntimeError(f"no k/n in disclosure-overlap line {lineno}: {line!r}")
        rates.append(
            entry(
                id_=id_,
                label=label,
                k=int(m.group(1)),
                n=int(m.group(2)),
                kind="census",
                scope=(
                    "Disclosure-overlap census of the 35 census targets against the 82-name allowlist, "
                    "existing exposure ledger and default held-out markers; not a success rate."
                ),
                sources=[src(disc_md, field=anchor, lines=[lineno])],
                notes="Derived from the committed diagnostic markdown line with regex-extracted k/n.",
            )
        )

    # --- top-level mutation/lifecycle summary reports ---------------------
    mut_path = "mutation-report.json"
    mut = read_json(mut_path)
    k_mut = int(mut["killed"])
    n_mut = int(mut["valid_mutants"])
    if k_mut + int(mut["survived"]) + int(mut["invalid_mutants"]) != n_mut:
        raise RuntimeError("mutation-report counts inconsistent")
    if abs(float(mut["mutation_score"]) - (k_mut / n_mut)) > 1e-12:
        raise RuntimeError("mutation-report mutation_score inconsistent")
    rates.append(
        entry(
            id_="refusal_site_mutation_killed",
            label="Refusal-site mutation score (top-level mutation report)",
            k=k_mut,
            n=n_mut,
            kind="deterministic-campaign",
            scope=(
                "Committed top-level mutation-report.json refusal-site campaign: 16 valid mutants, "
                "16 killed, 0 survived, 0 invalid; a complete mutant census, not a sampled estimate."
            ),
            sources=[src(mut_path, field="killed / valid_mutants (mutation_score, survived, invalid_mutants)")],
            notes="Small deterministic refusal-site campaign; not a theorem or benchmark coverage rate.",
        )
    )

    life_path = "lifecycle-report.json"
    life = read_json(life_path)
    k_life = int(life["killed"])
    n_life = int(life["valid_mutants"])
    if k_life + int(life["survived"]) + int(life["invalid_mutants"]) != n_life:
        raise RuntimeError("lifecycle-report counts inconsistent")
    if abs(float(life["lifecycle_mutation_score"]) - (k_life / n_life)) > 1e-12:
        raise RuntimeError("lifecycle-report score inconsistent")
    rates.append(
        entry(
            id_="lifecycle_mutation_killed",
            label="Lifecycle mutation score (top-level lifecycle report)",
            k=k_life,
            n=n_life,
            kind="deterministic-campaign",
            scope=(
                "Committed top-level lifecycle-report.json lifecycle mutant campaign: 5 valid mutants, "
                "5 killed, 0 survived, 0 invalid; complete mutant census."
            ),
            sources=[src(life_path, field="killed / valid_mutants (lifecycle_mutation_score, survived, invalid_mutants)")],
            notes="Complete lifecycle mutant set, not a sample.",
        )
    )
    m = re.match(r"^(\d+)/(\d+)", str(life["parser_mutation_score"]))
    if not m:
        raise RuntimeError("cannot parse lifecycle parser_mutation_score")
    rates.append(
        entry(
            id_="parser_mutation_killed",
            label="Parser mutation score (lifecycle report field)",
            k=int(m.group(1)),
            n=int(m.group(2)),
            kind="deterministic-campaign",
            scope=(
                "Parser mutation campaign recorded in lifecycle-report.json parser_mutation_score "
                "('16/16 = 1.000'); complete mutant census, not a sampled estimate."
            ),
            sources=[src(life_path, field="parser_mutation_score")],
            notes="Parsed from the committed lifecycle-report.json string field.",
        )
    )

    not_converted = [
        {
            "path": "research/axis-a/performance-ambitions.json",
            "related_markdown": "research/axis-a/performance-ambitions.md",
            "reason": "No binomial k/n rate: contains isolated timing medians and speedup ratios (not binomial proportions); no interval converted.",
        },
        {
            "path": "research/axis-a/lifecycle-perf-receipt.json",
            "related_markdown": "research/axis-a/lifecycle-perf-receipt.md",
            "reason": "No binomial k/n rate: contains stage wall/CPU/RSS measurements and counts (runs/stages), not a success proportion.",
        },
        {
            "path": "research/axis-a/marginal-cost.json",
            "related_markdown": "research/axis-a/marginal-cost.md",
            "reason": "No binomial k/n rate: contains row/window/session cost summaries and medians, not a binomial proportion.",
        },
        {
            "path": "research/axis-a/route-census.json",
            "reason": "Historical route-census snapshot (accepted=254/898 at an earlier commit) not mixed with the current 279/898 coverage rate; revision mixing is forbidden (AGENTS.md section 8).",
        },
        {
            "path": "research/sealed/reserve3/preregistration.json",
            "reason": "OTS-anchored reserve3 attempt-1 preregistration/run-result, attempt-2 preregistration/run-result and void-attempt1 records are excluded from this task's read scope; no reserve3 outcome rate is converted or asserted.",
        },
        {
            "path": "research/sealed/reserve3/run-result.json",
            "reason": "OTS-anchored reserve3 attempt-1 result excluded from this task's read scope; no outcome rate is converted or asserted.",
        },
        {
            "path": "research/sealed/reserve3/attempt2/preregistration.json",
            "reason": "OTS-anchored reserve3 attempt-2 preregistration excluded from this task's read scope; no outcome rate is converted or asserted.",
        },
        {
            "path": "research/sealed/reserve3/attempt2/run-result.json",
            "reason": "OTS-anchored reserve3 attempt-2 result excluded from this task's read scope; no outcome rate is converted or asserted.",
        },
        {
            "path": "research/sealed/reserve3/void-attempt1.json",
            "reason": "OTS-anchored reserve3 void record excluded from this task's read scope; no outcome rate is converted or asserted.",
        },
    ]
    return rates, not_converted


def render_json(rates: list[dict[str, Any]], not_converted: list[dict[str, Any]]) -> str:
    doc = {
        "schema": "tekmerion.rate-confidence-intervals/v1",
        "generated_by": "tools/rate_confidence_report.py",
        "confidence_level": CONF,
        "method": rs.FORMULA_ID,
        "formula": (
            "For k successes in n trials with p=k/n and z=Phi^{-1}((1+confidence)/2): "
            "centre=(p+z^2/(2n))/(1+z^2/n), "
            "half=z/(1+z^2/n)*sqrt(p(1-p)/n+z^2/(4n^2)), "
            "low=max(0,centre-half), high=min(1,centre+half). n=0 is explicitly undefined."
        ),
        "reference": "Wilson (1927), JASA 22(158):209-212; Newcombe (1998), Statistical Science 13(2):101-133.",
        "rates": rates,
        "not_converted": not_converted,
    }
    return json.dumps(doc, sort_keys=True, indent=2, ensure_ascii=True, allow_nan=False) + "\n"


def fmt(x: float) -> str:
    return f"{x:.6f}"


def render_markdown(rates: list[dict[str, Any]], not_converted: list[dict[str, Any]]) -> str:
    lines: list[str] = []
    lines.append("# Rate confidence intervals (T11.117.11)")
    lines.append("")
    lines.append(
        "Generated deterministically by `tools/rate_confidence_report.py` from committed "
        "repository evidence. Every k/n and every source path/field/line below is derived "
        "from the committed files; no rate is hand-typed."
    )
    lines.append("")
    lines.append(f"- Confidence level: {int(CONF * 100)}% Wilson score interval.")
    lines.append(
        "- Formula: `centre=(p+z^2/(2n))/(1+z^2/n)`, "
        "`half=z/(1+z^2/n)*sqrt(p(1-p)/n+z^2/(4n^2))`, "
        "`low=max(0,centre-half)`, `high=min(1,centre+half)`, with "
        "`z=Phi^{-1}((1+confidence)/2)`."
    )
    lines.append(
        "- Reference: Wilson (1927), Journal of the American Statistical Association "
        "22(158):209-212; Newcombe (1998), Statistical Science 13(2):101-133."
    )
    lines.append(
        "- Scope: counts/censuses (`census`), deterministic campaigns/subsets "
        "(`deterministic-campaign`, `deterministic-subset`), a paired sample (`paired-sample`) "
        "and protected reserve attempts (`protected-reserve-attempt`) are distinguished; "
        "no `census` row is a sampled estimate, and no rate claims coverage/admission/reserve "
        "success beyond its recorded source."
    )
    lines.append("- Reproduce/check: `python3 tools/rate_confidence_report.py --check`.")
    lines.append("")
    lines.append(f"## Rates ({len(rates)})")
    lines.append("")
    lines.append("| id | k/n | estimate | 95% Wilson CI | kind |")
    lines.append("|---|---:|---:|---|---|")
    for r in rates:
        w = r["wilson_95"]
        lines.append(
            f"| `{r['id']}` | {r['k']}/{r['n']} | {fmt(w['estimate'])} | "
            f"[{fmt(w['low'])}, {fmt(w['high'])}] | `{r['kind']}` |"
        )
    lines.append("")
    lines.append("## Details and sources")
    lines.append("")
    for r in rates:
        w = r["wilson_95"]
        lines.append(f"### `{r['id']}` — {r['label']}")
        lines.append("")
        lines.append(
            f"- Rate: **{r['k']}/{r['n']}** = {fmt(w['estimate'])}; "
            f"95% Wilson CI **[{fmt(w['low'])}, {fmt(w['high'])}]** "
            f"(z={w['z']})."
        )
        lines.append(f"- Kind: `{r['kind']}`.")
        lines.append(f"- Scope: {r['scope']}")
        lines.append("- Sources:")
        for s in r["source"]:
            bits = [f"`{s['path']}`"]
            if "field" in s:
                bits.append(f"field {s['field']}")
            if "lines" in s:
                bits.append("line(s) " + ", ".join(str(x) for x in s["lines"]))
            lines.append("  - " + "; ".join(bits))
        if "notes" in r:
            lines.append(f"- Notes: {r['notes']}")
        lines.append("")
    lines.append("## Explicitly not converted")
    lines.append("")
    lines.append(
        "The following committed evidence does not supply a convertible binomial k/n rate "
        "(or is excluded by scope/revision rules); it is listed so the omission is explicit."
    )
    lines.append("")
    for item in not_converted:
        bits = [f"`{item['path']}`"]
        if item.get("related_markdown"):
            bits.append(f"`{item['related_markdown']}`")
        lines.append(f"- {'; '.join(bits)}: {item['reason']}")
    lines.append("")
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate/check rate confidence interval report")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--write", action="store_true", help="write JSON and Markdown reports")
    group.add_argument("--check", action="store_true", help="check committed reports are byte-identical")
    args = parser.parse_args(argv)

    rates, not_converted = build_rates()
    json_text = render_json(rates, not_converted)
    md_text = render_markdown(rates, not_converted)

    if args.write:
        JSON_OUT.parent.mkdir(parents=True, exist_ok=True)
        JSON_OUT.write_text(json_text, encoding="utf-8")
        MD_OUT.write_text(md_text, encoding="utf-8")
        print(
            f"rate_confidence_report: wrote rates={len(rates)} not_converted={len(not_converted)} "
            f"json={JSON_OUT.relative_to(REPO)} md={MD_OUT.relative_to(REPO)}"
        )
        return 0
    if args.check:
        problems = []
        if not JSON_OUT.exists() or JSON_OUT.read_text(encoding="utf-8") != json_text:
            problems.append(str(JSON_OUT.relative_to(REPO)))
        if not MD_OUT.exists() or MD_OUT.read_text(encoding="utf-8") != md_text:
            problems.append(str(MD_OUT.relative_to(REPO)))
        if problems:
            print("rate_confidence_report: check=FAILED mismatch=" + ",".join(problems))
            return 1
        print(
            f"rate_confidence_report: check=ok rates={len(rates)} not_converted={len(not_converted)} "
            f"json={JSON_OUT.relative_to(REPO)} md={MD_OUT.relative_to(REPO)}"
        )
        return 0
    print(
        f"rate_confidence_report: rates={len(rates)} not_converted={len(not_converted)} "
        "(use --write or --check)"
    )
    return 0


if __name__ == "__main__":  # pragma: no cover
    sys.exit(main())
