# 0015 — Answer self-containment audit and provenance of `mmlemma`/`swlemma` (T11.118.1)

- **Date:** 2026-12-18
- **Status:** accepted for audit/tooling; no coverage, ledger or admission change
- **Task:** T11.118.1 (P0)
- **Receipt:** `research/receipts/xcii747-answer-self-containment-audit.md`

## Context

XCII.746 found that two no-prefix sealed kernel replays of the p384
almost-Montgomery square answers fail at compile time: ARM p384
`BIGNUM_AMONTSQR_P384_ALT_CORRECT` uses `mmlemma` without defining it, and x86
p384 uses `swlemma` without defining it. This decision records the provenance
trace and the audit rule for unbound identifiers across the 279 accepted rows.

## Decision

1. **Provenance is recorded honestly, including the evidence gap.**
   - `mmlemma` entered the emitter as a reference in the hand-written/ported ARM
     p384 close templates in commit `8c05be4f` (T4.1, 2026-12-02), lines 5344 and
     5450 of that commit's `src/tools/emit.rs`; it was not defined there.
   - `swlemma` entered the emitter as a reference in the hand-written/ported x86
     p384 close templates in commit `c91ba8fb` (T4.3, 2026-12-02), lines 6477 and
     6606 of that commit's `src/tools/emit.rs`; it was not defined there either.
   - Both names come from the upstream human proof text that those templates
     port (XCII.17 §8, XCII.19 §5, XCII.20 §2). The benchmark harness prefix
     supplied the missing bindings: committed receipt XCII.20 §2 records
     `swlemma` as a genuine `WORD_RULE` at
     `ml_files/x86/bignum_montmul_p384.ml:38851`; XCII.17 §4 records ARM
     `mmlemma` as defined by the benchmark template prefix. The exact ARM
     harness file/line is not recorded in a committed permitted file (the
     `.bench/ml_files` tree is forbidden proof-environment input), so the
     strongest supported class is: earlier consulted-proof work introduced the
     names into hand-written/ported emitter templates, and the harness template
     supplied the bindings; the ARM line number is an explicit evidence gap.
   - XCII.712/746 reused the same convention for the almost-square templates
     (`MONT_AMONTSQR_P384_ALT_CLOSE` and
     `MONT_X86_AMONTSQR_P384_ALT_CLOSE`, added by commit `3827a048`). No new
     human proof text was read for XCII.712 (receipt §7).
   - A separate emitter-local definition of both names was added in commit
     `de86d5fb` (T11.108.1) inside `mont_shift_cancel_lemmas` for the decoded
     x86 shift-cancel route; accepted x86 `demont`/`deamont` p384 answers
     therefore define `swlemma`/`mmlemma` locally and are self-contained. The
     `montmul`/`montsqr`/`almost` p384 templates still rely on the harness
     prefix for `swlemma` (x86) and `mmlemma` (ARM).

2. **Self-containment audit is a static, deterministic, fail-closed scan.**
   `tools/answer_self_containment.py` scans every accepted row's committed
   `answer.fed` against its committed public query and an allowlist drawn only
   from committed generic HOL files (`tools/**/*.ml`,
   `research/dev-corpus/**/*.ml`, `tests/**/*.ml`) plus the reviewed base
   environment symbol list in
   `tools/answer_self_containment_allowlist.json`. It never reads `.bench`,
   `proofs/`, `ml_files/` or `toplevel-thms/`. Every unresolved identifier is
   reported as `unbound-proof-local` and the row fails closed.

3. **No admission, coverage or ledger change.** This audit is provenance and
   self-containment reporting only. Coverage remains 279/898. No row is removed,
   rewritten or re-admitted here; repair/replay is T11.118.2.

4. **Proof exposure remains zero.** No proof file was opened or listed; the
   proof-access state reports `content_read: false`, `locked: true`, and
   `research/axis-a/proof-consultations.jsonl` stays at 0 lines.

## Consequences

- T11.118.2 can consume the committed report
  (`research/axis-a/answer-self-containment.json`) to reproduce the all-rows
  matrix and make self-containment an admission condition.
- The scanner's limits are explicit: it audits the OCaml answer-script surface
  outside backtick HOL quotations and uses heuristic binder recognition; it is
  not a complete OCaml/HOL parser. Unresolved identifiers fail closed rather
  than being exempted.
