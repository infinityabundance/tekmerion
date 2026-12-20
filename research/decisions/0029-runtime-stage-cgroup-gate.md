# 0029 — Permanent overall-cgroup gate scope and supplemental runtime-stage cgroup scope

- **Status:** Accepted (T11.126.13 implementation decision under the
  repository-owner review brief, 2026-12-20)
- **Date:** 2026-12-20
- **Author:** T11.126.13 implementation subagent under the repository-owner
  review brief
- **Decision record:** `research/decisions/0029-runtime-stage-cgroup-gate.md`
- **Related decisions:**
  - `research/decisions/0026-cgroup-only-memory-enforcement-and-continuation.md`
    (cgroup-only enforcement and `no_verdict_resource`; unchanged)
  - `research/decisions/0028-development-tomont-p384-memory-diagnosis-cap.md`
    (development-only 23G diagnostic cap; unchanged)
- **Tasks:** T11.126.13 (decision record and gate scope for runtime-stage
  cgroup memory).

## Context

`tools/memory_ledger.py` holds the permanent pinned pre-programme witness
baseline `PINNED_BASELINES["dev_real_p384"]`: receipt sha256
`bcb203564e959445e0d87353e164e11502a53bdc07cc9ecf8d9ad27ea531875a`,
`peak_cgroup_bytes = 404,275,200` B. That historical measurement predates the
current programme and carries no `rss_stage_attribution` field and no recorded
`compile_memory_policy`. Its whole-capture cgroup high-water mark includes the
measurement harness's compile setup.

T11.126.12 (`research/receipts/t11_126_12-matched-policy-cgroup-gap.md`)
recorded the matched-policy old-answer/current-witness pair after the
compile-flag fix:

- whole-capture `peak_cgroup_bytes`: 268,271,616 B -> 333,594,624 B
  (ratio 1.243496, honest overall-gate fail at the unchanged 1.10 factor);
- runtime-stage sampled `memory.current` maximum: 267,190,272 B ->
  271,958,016 B (runtime stage essentially matched; receipts reports +1.78 %);
- node/live/RSS/allocation/sharing gate metrics pass.

Stage attribution (`rss_stage_attribution`, schema
`tekmerion.rss-stage-summary/v1`, split at the `capture/sealed.exe` link
completion) showed the residual whole-capture gap is intrinsic compile-stage
growth of the larger proof answer, dominated by `ocamlopt.byte` and the
concurrent `as` child. The receipt stated that comparing runtime-stage cgroup
memory requires a decision record and that silently changing the pin or gate
thresholds would not be honest.

## Decision

### 1. Permanent gate scope is the whole-capture cgroup high-water mark

The permanent cgroup regression gate scope remains **overall**: the default
`comparison_mode=permanent_pin` gate compares `peak_cgroup_bytes` (whole
capture, including harness compile setup) against the permanent pin
404,275,200 B with the unchanged `peak_cgroup_factor = 1.10`. The pin, its
sha256, its `expected_metrics`, and every existing threshold are unchanged.
There is no re-baselining, silent threshold change, or waiver of an overall
cgroup failure.

### 2. Add an explicit supplemental runtime-stage gate scope

The gate accepts `gate_scope` (`--gate-scope overall|runtime_stage`, default
`overall`). `--gate-scope runtime_stage` is a clearly labelled **supplemental**
scope that:

- replaces only the gating cgroup metric with
  `runtime_stage_cgroup_peak_bytes` = `parsed.rss_stage_attribution.
  runtime_stage_max_current_bytes`, the maximum sampled cgroup
  `memory.current` strictly after the `capture/sealed.exe` link-completion
  boundary (runtime stage only; excludes the harness compile stage);
- keeps the same threshold `peak_cgroup_factor = 1.10`, and the same other
  metrics (`peak_live_bytes`, `peak_rss_kb`, `allocated_in_run_bytes`,
  `peak_sharing_ratio`) and the same matched-workload/instrumentation/taxonomy
  and compile-policy requirements;
- records `gate_scope`, `gate_scope_info` (`supplemental=true`,
  `cgroup_scope`, `cgroup_metric`, decision path), and per-side
  `cgroup_stage_attribution` provenance (schema, source field, boundary,
  sample counts, compile/runtime stage peaks, caveats);
- records the overall `peak_cgroup_bytes` pair as a non-gating
  `reference_metrics` entry (`gating=false`, status
  `informational_excluded_from_runtime_stage_scope`) so the compile-stage
  residual is never hidden;
- never replaces or waives the permanent overall-cgroup pin or the default
  overall gate. A runtime-stage pass is only a claim about sampled
  runtime-stage cgroup memory under matched workload, instrumentation and
  compile policy; the overall gate remains authoritative for whole-capture
  cgroup memory and both results must be reported together.

### 3. Fail-closed stage validation and historical measurements

Runtime-stage attribution is accepted only when both sides carry a valid
`parsed.rss_stage_attribution`:

- schema exactly `tekmerion.rss-stage-summary/v1`, no `error`;
- valid positive `boundary_epoch_s` and non-empty `boundary_source`;
- integer `runtime_stage_samples > 0` and integer `compile_stage_samples >= 0`;
- positive integer `runtime_stage_max_current_bytes`;
- sample counts consistent with `parsed.rss_summary.n_samples` and matching
  stage/summary input path when both are recorded;
- `runtime_stage_max_current_bytes` does not exceed the recorded overall
  `cgroup_peak_bytes`.

Any missing, malformed, stale or inconsistent stage field (including
historical measurements such as the permanent pin that predate
`rss_stage_attribution`) yields `comparable=false`,
`overall="not_comparable"`, metric status `not_comparable`, and explicit
`comparability_reasons`; the gate exits non-zero (3). Stage values are never
inferred from the overall cgroup peak or marker data and are never fabricated
or back-filled. Mismatched or unrecorded compile policy remains fail closed: the
explicit `matched_policy_pair` mode refuses (exit 2) and `permanent_pin` mode
classifies the mismatch as `not_comparable`. The permanent pin comparison
stays honest on its unchanged overall-cgroup scope.

### 4. Taxonomy reporting

The measurement taxonomy describes `runtime_stage_cgroup_peak_bytes` as a
sampled, runtime-stage-only cgroup metric with its own provenance and
unavailable/null semantics. Historical measurements without stage attribution
report it as `status=unavailable` with an explicit reason; they are not
silently zero-filled or inferred.

### 5. Scope and honesty conditions

- The runtime-stage metric is sampled at the 1 s `rss_sampler` interval and
  can miss sub-second peaks; the first post-build sample also carries the
  cumulative `memory.peak_bytes` high-water mark in
  `first_runtime_sample_peak_bytes`, which is why the runtime scope uses the
  sampled `memory.current` maximum and records the caveat explicitly.
- A runtime-stage pass does not claim that compile-stage memory fell, that
  the whole-capture cgroup peak passed, or that the permanent pin passed.
- This decision creates no sealed attempt, retry, coverage/admission/reserve
  change, or mathematical verdict. Answer text and protected proof paths are
  never read; pinned answer pins remain hash/size only.

## What did not change

- `PINNED_BASELINES["dev_real_p384"]` expected `peak_cgroup_bytes` remains
  404,275,200 B and its pinned receipt sha256 remains
  `bcb203564e959445e0d87353e164e11502a53bdc07cc9ecf8d9ad27ea531875a`.
- All gate thresholds remain unchanged (`peak_rss_factor`,
  `peak_live_factor`, `alloc_factor`, `min_sharing_factor`,
  `peak_cgroup_factor` = 1.10).
- No frozen/sealed evidence, historical receipt, `.ots` anchor, proof code,
  compile flags, pinned attempt-2 answer, `TODO.md`, or generated axis-a
  ledger/dashboard was modified.
- No evidence blob over 8,388,608 bytes is committed.

## Consequences

- The matched-policy pair can be evaluated honestly under the supplemental
  runtime-stage scope when both sides carry valid stage attribution, while the
  default overall gate still reports its unchanged `peak_cgroup_bytes`
  failure (1.243496 for the T11.126.12 fixed pair).
- Requesting the runtime-stage scope against the historical permanent pin or
  older measurements without stage attribution returns an explicit
  `not_comparable` classification rather than a fabricated value.
- Reducing the whole-capture or permanent-pin cgroup high-water mark still
  requires compile-stage remediation or a separate future decision; this
  record does not alter the pin, thresholds, or overall gate verdict.

## Verification

Receipt `research/receipts/t11_126_13-runtime-stage-cgroup-gate.md` records
the implementation, focused tests, actual gate commands and outputs for the
permanent pin, the overall matched-policy pair, the supplemental runtime-stage
pair, and the historical missing-stage classification, plus receipt lint.
The decision record itself contains no claim of a mathematical verdict.
