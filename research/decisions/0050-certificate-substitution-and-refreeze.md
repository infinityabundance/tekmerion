# 0050 — Domain-specific certificate substitution in the bridges and refreeze (T11.139.29)

- **Status:** Accepted (orchestrator finalised) for the T11.139.29 implementation
- **Date:** 2026-12-28
- **Author:** T11.139.29 implementation agent; orchestrator finalisation
- **Related:**
  - `TODO.md` T11.139.29 (P1 domain-specific certificate substitution)
  - `research/receipts/t11_139_certificate_substitution.md` and
    `research/receipts/t11_139_certificate_substitution_measurements/`
  - `tools/bridge.ml` (new standalone `blc_*` exact rational Farkas + bounded
    Chvátal–Gomory certificate block; runtime variable-hypothesis
    `INT_ARITH_TAC`/oracle callsites replaced; `bridge_split_close` guarded at
    `n <= 8`; cache reset hook)
  - `tools/bridge_cmul.ml` (`cmr_forced_eqs` and the close-branch linear
    certificate bridge now use `cmr_linear_cert_prove`)
  - `tools/bridge_fwd_mont.ml` (already on `fwd_linear_cert_prove`; unchanged)
  - `src/tools/emit.rs` (`BRIDGE_EDITS` anchor), `tests/ix89/instr_gen.pl`,
    `tests/bridge_cache_retention_selftest_driver.ml` (69/0),
    `tests/bridge_cmul_cert_selftest_driver.ml` (79/0)
  - Decisions 0044 (freeze v2), 0045, 0047, 0048, 0049

## Defect

The bridge libraries still contained runtime callsites that handed
variable-size bundles of integer hypotheses (branch closes up to ~60
assumptions, aggregate facts up to ~50) to general-purpose `INT_ARITH_TAC`,
the same class of search whose transient allocation was diagnosed in the CMUL
allocation investigation. T11.139.29 required an audit of every
general-purpose arithmetic/search callsite in `tools/bridge*.ml` and
substitution by exact rational/integer/modular certificate construction
wherever such a certificate exists, reusing the existing certificate calculus
without adding target literals or raising guards/caps.

## Decision

1. **Complete audit.** 516 actual callsites across all `tools/bridge*.ml` were
   classified from a machine-generated lexical scan (`audit/callsites.tsv`,
   `audit/callsites_classified.tsv`): **382 class (a)** fixed/constant
   kernel-lemma proofs at library load, **134 class (b)** bounded runtime
   proofs (exact conversions, ground/numeral side conditions, fixed small
   guard implications, or guarded `INT_ARITH_TAC` with limit 8), and **0
   remaining class (c)** variable/large-hypothesis general-search callsites.

2. **Exact certificate substitution in `tools/bridge.ml`.** A standalone
   abstract `blc_*` block provides exact rational Phase-I simplex with Bland
   rule and iteration budget, bounded Chvátal–Gomory integer rounding cuts,
   exact denominator clearing and kernel replay through derived rules only;
   negated comparisons/conjunctions normalise through derived rules, non-linear
   hypotheses are soundly ignored, and the path fails closed above the
   assumption guard with no fallback to general search. The previous runtime
   variable-hypothesis callsites were replaced: `bridge_prove_from`,
   `bridge_try_value`, `bridge_carry_certificate`, the
   `bridge_aggregate_facts` band/fact provers, and the `BRIDGE_ORACLE_TAC`
   slim/full closes. `bridge_split_close` (dead helper) is guarded at `n <= 8`.
   No target, task, register, modulus or atom literal is introduced, and no
   guard, split or resource limit is raised.

3. **Exact substitution in `tools/bridge_cmul.ml`.** The two direct runtime
   `INT_ARITH_TAC` callsites (`cmr_forced_eqs`, and the close-branch linear
   certificate bridge) now use the existing `cmr_linear_cert_prove` path.
   `tools/bridge_fwd_mont.ml` already used `fwd_linear_cert_prove` and is
   unchanged. No separate modular/divisibility rule was needed beyond the
   existing CG integer-rounding step.

4. **Selftests and captures.** Kernel selftests:
   `BRIDGE_CACHE_RETENTION_OK checks=69 failures=0` (12 new certificate cases),
   `BRIDGE_CMUL_CERT_OK checks=79 failures=0` (new positive/refusal cases),
   `BRIDGE_CMUL_QUOT_OK checks=170 failures=0`,
   `BRIDGE_FWD_CERT_OK checks=445 failures=0`, plus failure/cert-bound/cutpoint/
   interval selftests with 0 failures. All four CMUL primary captures remain
   `===CLOSED===` under the unchanged 4 GiB caps: `p256` 69.911 s inner,
   `p256_alt` 79.648 s, `p384_alt` 66.825 s, `p521_alt` 731.177 s (no
   per-phase timer exists to localise the p521 time further). The 27 answer
   fixtures under `tests/fixtures/answers/{arm,x86}` and the emit/curve-check
   fixtures were re-recorded natively.

5. **Native refreeze, artifact store and live-state records.** Because freeze
   v2 binds `tools/bridge*.ml`, the native refreeze produced:
   - frozen digest `28e4800c…` → `535daf1bf1ef065d1386225064e8be4362a97637a425f7fc5b00140abc165d68`;
   - construction-source closure `535c680d…` → `7c03dd793a6c853fab8092302debd79b83ad9c456fadfc8ec8d72b9bd01a8989`;
   - `tools/bridge.ml` `a24ac4c6…` (314,341 B) → `d361e6a4…` (349,071 B);
   - `tools/bridge_cmul.ml` `306d637d…` (202,367 B) → `c5eb5b67…` (202,337 B);
   - release `emit` `8e1a911ef…` (9,474,824 B) and `emit_x86`
     `bbc2eae169…` (9,615,824 B), rebuilt from the changed `src/tools/emit.rs`.
   `frozen_artifact store --manifest research/sealed/frozen.json` stored and
   verified the two new emitter blobs
   (`research/sealed/artifacts/sha256/{8e1a911e…,bbc2eae1…}.xz`, 3,053,420 B
   and 3,078,540 B; both < 8 MiB); `verify=ok artifacts=2`. The digest ripple
   was propagated natively (construction records, `hand-choices.csv`,
   `t11_131_7h` digest pins, rehearsal digest fields, `generation_ed.csv`,
   `failure_store_verify.txt`, `xcii708` fixtures, fixture-refresh reasons
   with 12 entries and original-five citation preserved). Live-state anchors
   moved by the legitimate engine rebuild were refreshed through their native
   mechanisms: `t11_118_20_preregistration.json` via
   `cross_family_transfer --write-prereg` (only `src/tools/emit.rs` digest),
   the reserve3 preregistration live-parity literal in
   `tests/t11_131_6a_corpus_sealed_tools.rs` (`fc202581…` → `8b0eed8b…`;
   reserve2 `8fc35860…` unchanged), and the `xcii263` `arm.bignum_add`
   default-answer anchor (`377860`/`aecc02aa…` → `412597`/`402759c5…`).

6. **Validation.** Targeted tests all pass, including
   `t11_131_6a_corpus_sealed_tools` 20/0, `xcii228_sealed_freeze` 5/0,
   `t11_118_20_cross_family_transfer` 5/0, `xcii263_generic_strict` 9/0,
   `tools_emit` 18/0, `tools_arith_derive` 186/0, `tools_receipt` 10/0. The full
   no-fail-fast suite returns rc=0 with **573 targets, 4,737 passed, 0 failed,
   9 ignored**. The accepted-row regression gate re-emitted all 286 accepted
   rows (`TOTAL=286 RC0=286 EMITTED=286 MATCHES_CURRENT=192 MATCHES_FROZEN=206
   DIFFS=94 FAILED=0`): 73 of the 279 historical frozen rows changed byte
   content because the inlined bridge library grew and the replaced callsites
   changed the emitted tactic text. The historical 279-row evidence files and
   the admitted proof artifacts are untouched; this decision makes no claim
   that the changed re-emissions have been freshly kernel-replayed, and any
   future use of them for admission must verify them first.

## Honest limits

- No coverage or admission ledger change; coverage remains 286/898 and the
  three admitted-candidate records are untouched.
- The p521_alt CMUL capture is slightly slower (731.2 s vs 704.9 s); the
  substitution was made for exactness/economy of reasoning, not to speed up
  that capture, and no per-phase timer exists to localise it.
- `bridge_split_close` is dead code and was guarded rather than removed to
  keep the library change minimal.
- One accidental `python3 -V` probe by the implementation agent is recorded
  in the receipt; no Python was used for any work and no `.py` file was edited.
- The pre-existing `template_provenance --check` emitter-source census drift
  was not hand-edited and is not a cargo test.
