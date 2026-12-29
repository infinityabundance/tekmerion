# 0051 — Semantic coverage and capability metrics report (T11.139.22)

- **Status:** Accepted (orchestrator finalised) for the T11.139.22 implementation
- **Date:** 2026-12-28
- **Author:** T11.139.22 implementation agent; orchestrator finalisation
- **Related:**
  - `TODO.md` T11.139.22 (P1 semantic coverage and capability metrics)
  - `research/receipts/t11_139_semantic_coverage_metrics.md` and
    `research/receipts/t11_139_semantic_coverage_metrics_measurements/`
  - `src/tools/semantic_coverage_metrics.rs`,
    `src/bin/semantic_coverage_metrics.rs`,
    `tests/t11_139_semantic_coverage_metrics.rs`
  - `research/axis-a/semantic-coverage-metrics.json` and
    `research/axis-a/semantic-coverage-metrics.md`
  - Decisions 0036 (production wiring + tests), 0041/0043 (admission/official
    evaluator), 0044 (freeze v2), 0050 (certificate substitution and refreeze)

## Defect

There was no single deterministic, provenance-bound report covering the four
capability dimensions requested by T11.139.22: autonomous construction and
checked outcomes from the live ledger, semantic coverage
(instructions→relationships and `FWD_MISSING_EQUATION`), residual independent
atoms from refusal/closure evidence, and computational expenditure per routine.
Existing tools covered pieces (`coverage_frontier`, `marginal_cost`,
`clean_provenance_status`, `answer_self_containment`, `concrete_model_coverage`,
`research_dashboard`), but no report aggregated them with explicit input
digests and honest nulls for unmeasured submetrics.

## Decision

1. **Native read-only report tool.** Add
   `src/tools/semantic_coverage_metrics.rs` +
   `src/bin/semantic_coverage_metrics.rs` (`--root`, `--out-json`, `--out-md`,
   `--write`, `--check`, `--json`), schema
   `tekmerion.semantic-coverage-metrics/1`. It reads committed inputs only,
   hashes every input into a `provenance` map, fails closed on missing,
   renamed, malformed or mutually inconsistent inputs, and writes the
   deterministic reports `research/axis-a/semantic-coverage-metrics.{json,md}`.
   It is not on the verdict path and changes no coverage, admission or
   soundness result. No bridge or construction source is touched; no refreeze
   is required and the frozen anchors are unchanged.

2. **Metric definitions with explicit provenance.** The report covers:
   - **autonomous construction / checked outcomes** from `coverage.csv`,
     `coverage-summary.json`, `clean-provenance-status.json`,
     `answer-self-containment.json` and the 14 construction records:
     286 accepted / 612 unsupported; 253 strict self-contained + 33 pending
     repair; generated 242 / transplanted 44; solver-free 212 /
     solver-assisted 74; provenance structural 136 / mixed 72 / ported 78;
     14 construction records (emitter 12, hand-guided 1, templated 1;
     emitter_reproduces 14/14); 253 bound observations all checked with
     `nhyps=0`, `nfrees=0`, `axis_mask=[1,2,3]` and a measured peak RSS.
   - **semantic coverage (bounded):** instructions→relationships is reported
     for the five fixed saved emitter logs (`span_positions = last_step_index
     + 1`, `accumulate_steps` from the emitted `accumulate=[...]` list):
     216 accumulate steps over 359 span positions (fraction 0.601671). The
     `mulx` verification `24 mulx steps / 90 accumulate steps /
     missing_mulx_count=0` is cited. `FWD_MISSING_EQUATION` per-routine counts
     are **not available** from committed evidence (0 token occurrences across
     14 scanned transcripts; the token appears only in the T11.138 receipt),
     so the report records `per_routine_counts=null` rather than fabricating
     numbers.
   - **residual independent atoms:** from saved refusal dumps / Stage-A
     residual systems / the latest capture logs — 6 tracked systems, 6 latest
     closed, latest residual sum 0.
   - **computational expenditure:** aggregate from `marginal_cost.json`
     (5 measured construction rows; 2,795 measured kernel sessions; 106,201.075
     s) plus the 253 observation peak-RSS rows (max 1,636,632 KiB), with the
     full 286-row per-routine table in JSON.

3. **Tests and validation.** New `tests/t11_139_semantic_coverage_metrics.rs`
   (3 tests: deterministic write/check parity, refusal on bad/missing inputs,
   tampered-input negative control) passes 3/0. The full no-fail-fast suite
   passes with **575 test results, 4,740 passed, 0 failed, 9 ignored**
   (`cap.sh: group=33878 rc=0 sampled_group_peak_rss_kb=1468256
   max_process_vmhwm_kb=1383792 elapsed_s=1139.546`). A sandboxed cargo run
   recorded two pre-existing nested-bubblewrap failures as a negative control;
   the native run is green.

4. **Receipt and honesty.** The receipt records every metric's source and
   digest, the explicit null for per-routine `FWD_MISSING_EQUATION`, and the
   limits of the five-log semantic-coverage sample. No coverage/admission
   ledger, protected query, sealed outcome or historical 279-row evidence is
   touched.

## Honest limits

- Semantic coverage is a bounded sample of five saved emitter logs, not all
  286 accepted routines; `FWD_MISSING_EQUATION` per-routine counts are null
  because they are not recoverable from committed transcript evidence.
- Only 5/286 rows have measured construction expenditure in
  `marginal-cost.json`; observation peak-RSS covers 253/286 rows; the report
  labels these gaps rather than extrapolating.
- No new admission or coverage change; no fresh kernel replay was performed
  or claimed.
