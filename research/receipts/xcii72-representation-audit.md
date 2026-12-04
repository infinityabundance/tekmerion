# XCII.72 — proof-representation audit (TODO T6.1.3)

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base `7754aea`.
- **Question (T6.1.3):** does any code path change proof *representation* in order to change a
  provenance metric? The review named `regroup_lines` and `sim_expansion` as the two
  suspects.

## 1. Method

Static audit only. No proof was run (the host was below the AGENTS.md §7a memory gate; see
§4). The audit is therefore a source-level finding plus the evidence of the existing
layout-invariance test, not an execution result.

```
$ grep -rn 'regroup_lines\|sim_expansion' src/tools/*.rs
src/tools/emit.rs:5360:fn regroup_lines(text: &str, per: usize) -> String {
src/tools/emit.rs:12278:            regroup_lines(&close, 6)
src/tools/emit.rs:6645:fn sim_expansion(arch: &str, exec: &str, steps: &str) -> String {
... 17 further calls, all inside loop-close builders ...

$ grep -n 'provenance\|lcs_coverage\|token_run' src/tools/emit.rs src/tools/shift_ir.rs src/tools/proof_ir.rs
src/tools/emit.rs:5355:/// unchanged. The provenance detector (`src/tools/provenance.rs`) compares
src/tools/emit.rs:10415:/// execution constant is derived from the theorem.  The provenance audit
```

Both hits are doc comments; **no emitter, IR or shift-assembly path reads a provenance
metric, a coverage value or a token count.** No code can therefore select a rendering
*because* of a classification.

## 2. `regroup_lines`

- Implemented at `emit.rs:5360`, called once, at `emit.rs:12278`, on the `optneg` close.
- It joins six source lines into one. Its doc comment already records that the token-level
  detector in `src/tools/provenance.rs` (XCII.37) removes comments and splits on
  whitespace/punctuation, so **line layout cannot affect a classification**; the
  layout-invariance property is covered by `provenance.rs`'s unit test
  (`two layouts of the same token stream measure identically`).
- Consequence: the function is now *cosmetic only*. It has no proof-engineering purpose, but
  it also has no provenance effect. Removing it would change the answer bytes of the six
  `optneg` tasks, forcing re-evaluation and replay for no mathematical gain, so it is
  retained and disclosed here rather than silently removed.
- Historical note, for the record: before XCII.37 this function *did* evade the line
  detector, and that evasion is recorded in XCII.37 §"negative finding". The detector was
  replaced, not the function removed, and the classification was corrected from
  `structural` to `ported` for those six rows.

## 3. `sim_expansion`

- It expands a compact simulation tactic into per-step calls. Eighteen call sites, all in
  loop-close builders, where per-step control is required to place an invariant or a
  lowering lemma at a specific obligation.
- **Correction of record (4 December review).** This receipt originally claimed that expansion
  "increases the token count … so it works against a low-overlap classification. It cannot be
  used to obtain a favourable one." That argument is false, and the review supplied the
  counterexample: 100 tokens with 90 matching is 0.90 coverage; expanding to 200 tokens while
  the same 90 still match gives 0.45. Expansion can therefore *lower* apparent overlap and thus
  can, in principle, be used to obtain a favourable classification. The directional argument is
  withdrawn.
- What is actually established: no call site is conditional on a measurement (grep evidence in
  §1), so no *code path* selects expansion for that purpose. That is a weaker statement and is
  the only one this audit supports.
- The requirement that follows (TODO T7.25): provenance must be **invariant under
  semantics-preserving representation changes** — the same token multiset must classify
  identically — and textual overlap is a diagnostic, never evidence of construction origin.
  The authoritative evidence remains the `construction` field and the frozen protocol.

## 4. Resource note (why this receipt has no execution evidence)

`free -g` at audit time: total 125, used 113, available 11 GB; swap 117/125 used. AGENTS.md
§7a requires available ≥ 3× the 12 G cap (36 GB) before a long run. The gate was therefore
closed for this receipt and for the pending `InductiveStep` work (XCII.71). A 7-day-stuck
orphan HOL replay process (`ix88-hol-replay`, PID 925287) was stopped for hygiene; it held
one core and ~0.3 GB of swap, not enough to reopen the gate.

## 5. Verdict

- **T6.1.3 is satisfied only in the narrow sense:** no code path *currently* chooses a rendering
  because of a provenance metric (grep evidence, §1), and the historical evasion is documented
  with its classifications corrected.
- **The stronger claim in the original version of this receipt — that representation changes
  cannot help a classification — was false and is withdrawn (§3).** Provenance invariance under
  representation changes is open (T7.25).
- **Residual risk:** the audit is static. It does not prove that no *future* change introduces
  such a path.
