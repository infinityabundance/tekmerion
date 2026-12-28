# T11.139.29 — domain-specific certificate substitution

Date: 2026-12-28
Branch: `staging`
HEAD: `728a2650c397e6cd9bc7d12e1ee389b46bdc453b` (tree locally modified; no commit made)

## 1. Scope and anchors

This item audits expensive general-purpose arithmetic/search callsites in
`tools/bridge*.ml` and replaces the runtime variable-hypothesis
`INT_ARITH_TAC` callsites in `tools/bridge.ml` (and two direct runtime
`INT_ARITH_TAC` bridge callsites in `tools/bridge_cmul.ml`) with the existing
exact rational Farkas + bounded Chvatal-Gomory integer certificate calculus.
No target, routine, register, modulus or atom literal was added to the new
code. No guard, split or resource limit was increased.

Anchors before the work (recorded from the handoff/initial tree):

```text
28e4800c9d38e8e45afe683fd77ea46d7cf8ca8228314e1c33d59726d72b60c6  research/sealed/frozen.json
a24ac4c6c2095e290da5855a404eae5f7a637ba012cc1e8242ae19129a1bef3a  tools/bridge.ml (HEAD, before edits)
306d637d2e0b3968a7877d242d9e898410d79820fe239c05645a0e0cf54014ea  tools/bridge_cmul.ml (HEAD, before edits)
57bbddf2214d4e4ce66269ed7546ad66f18a2d6cd6cab46c77e757c47287d1e2  tools/bridge_fwd_mont.ml
freeze_sealed_engine --verify: verify=ok
```

Anchors after the work:

```text
535daf1bf1ef065d1386225064e8be4362a97637a425f7fc5b00140abc165d68  research/sealed/frozen.json
7c03dd793a6c853fab8092302debd79b83ad9c456fadfc8ec8d72b9bd01a8989  construction_source_closure_sha256
d361e6a415dc766f9bac08ab6e6963f03c6969946b63fbc9205ce1c5e484997e  tools/bridge.ml (349071 bytes)
c5eb5b67d93da45c68736227d673ed1d52d2a043477495930d6db6485be93b27  tools/bridge_cmul.ml (202337 bytes)
57bbddf2214d4e4ce66269ed7546ad66f18a2d6cd6cab46c77e757c47287d1e2  tools/bridge_fwd_mont.ml
8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75  target/release/emit (9474824 bytes)
bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f  target/release/emit_x86 (9615824 bytes)
```

## 2. Complete callsite audit

The machine-generated full enumeration is in
`research/receipts/t11_139_certificate_substitution_measurements/audit/callsites.tsv`
(comment/string/backtick-opaque lexical scan of every `tools/bridge*.ml`;
521 rows including header) and the classified version is
`audit/callsites_classified.tsv`. Tactic identifier references that are not
solver callsites (for example `BRIDGE_CSAT_TAC` name references) were removed
from the classified list.

Classification counts (current tree, all `tools/bridge*.ml`; frozen
construction sources are marked in the TSV):

| class | current callsites | definition |
|---|---:|---|
| (a) | 382 | constant/fixed-statement kernel lemma proof at library load (381 top-level lemma occurrences plus one constant fixed `ARITH_RULE` tiny formula in `BRIDGE_AND_MASK_FACTS_TAC`) |
| (b) | 134 | bounded runtime proof (exact conversion/ring/rewrite, ground/numeral side condition, fixed small guard implication, or guarded `INT_ARITH_TAC` with limit 8) |
| (c) | 0 remaining | variable/large-hypothesis general arithmetic-search callsite |

By file (classified occurrences, A/B):

```text
tools/bridge.ml        100 A, 58 B   (frozen construction source)
tools/bridge_cmul.ml    72 A, 14 B   (frozen)
tools/bridge_fwd_mont.ml 55 A, 24 B  (frozen)
tools/bridge_half.ml    23 A,  0 B   (frozen)
tools/bridge_half_ref.ml 20 A, 4 B   (frozen)
tools/bridge_seeded.ml  15 A, 24 B   (frozen)
tools/bridge_signed.ml   8 A,  0 B   (frozen)
tools/bridge_triple_ref.ml 13 A, 10 B (frozen)
non-frozen bridge*.ml   76 A,  0 B   (legacy/check/dev files)
```

Pattern counts after comment/string scanning:
`ASM_ARITH_TAC` 209, `ASM_INT_ARITH_TAC` 36, `ASM_MESON_TAC` 17,
`ASM_REAL_ARITH_TAC` 12, `ARITH_TAC` 75, `ARITH_RULE` 11, `ARITH` 4,
`INT_ARITH_TAC` 13, `INT_ARITH` 15, `MESON_TAC` 5, `REAL_ARITH_TAC` 4,
`REAL_ARITH` 1, `prove(`/`prove (` 113, `CSAT_TAC` 1 solver callsite.
All 381 top-level lemma occurrences are class (a): fixed statements evaluated
when the library is loaded, not runtime-variable obligations.

### 2.1 Runtime callsites and guards (class b)

Exact-enough table for every non-lemma runtime occurrence (the complete rows
with snippets are in `audit/callsites_classified.tsv`):

- `blc_guarded_int_arith` (`tools/bridge.ml:1932`): assumption guard
  `blc_int_arith_guard_limit = 8`; exact certificate is attempted first by
  `blc_prove_imps`, and this guarded `INT_ARITH_TAC` is used only at `n <= 8`.
  Above 8 it refuses with `BLC_ARITH_GUARD` / `BLC_CERT_NOMATCH`.
- `cmr_guarded_int_arith` (`tools/bridge_cmul.ml:435`): limit 8;
  `cmr_prove_imps` uses the exact certificate above the guard and refuses
  closed on no certificate.
- `fwd_guarded_int_arith` (`tools/bridge_fwd_mont.ml:485`): limit 8;
  `fwd_prove_imps` uses the exact certificate above the guard and refuses
  closed on no certificate.
- `bridge_split_close` (`tools/bridge.ml:2718-2738`): now rejects `> 8`
  assumptions before its case-split `INT_ARITH_TAC`; no callers exist in the
  tree (dead helper; `grep` shows the definition only).
- `BRIDGE_ORACLE_TAC` ground Farkas step (`tools/bridge.ml:5414`): fixed ground
  constant comparison `lit < &0`; fixed statement shape, no hypothesis bundle.
- `bridge_sub_residue_plan` (`tools/bridge.ml:6879`): fixed two hypotheses
  (`concl hm`, `concl hn`) after rewriting; fixed residue identity shape.
- All remaining runtime `prove(...)` callsites are class (b): exact
  `INT_RING`/`INT_REDUCE_CONV`/`NUM_REDUCE_CONV`/`NUM_LT_CONV` conversions or
  ground/numeral side conditions, `prove(List.nth ants k, ...)` fixed numeral
  side conditions (`bridge.ml`, `bridge_half_ref.ml`, `bridge_triple_ref.ml`,
  `bridge_seeded.ml`, `bridge_cmul.ml`, `bridge_fwd_mont.ml`), fixed branch
  guard implications, or fixed finite word/bitval identities (`MESON_TAC` at
  `bridge.ml:6593`; `REAL_ARITH_TAC` at `bridge.ml:6886`). None receives a
  variable/large linear-arithmetic hypothesis bundle.
- `BRIDGE_CSAT_TAC` (`tools/bridge.ml:963`) is the existing proof-producing
  SAT (Cadical/LRAT) path on the sliced component with `bridge_slice_retry`
  failure taxonomy; it is not a linear-arithmetic search and a
  rational/Farkas certificate does not replace propositional SAT. It is kept
  unchanged and classified (b) by its existing slice/control machinery.

### 2.2 Historical class-(c) callsites replaced

Historical measured cost evidence (from existing receipts on earlier trees):

- `research/receipts/xxvii-sub-add-branch-classification.md`: slim closes
  72,644–109,733 inferences; full closes 168,496 / 175,772 / 178,866; add slim
  56,296–109,733; full 126,614. The 58-antecedent full close was the expensive
  variable bundle.
- `research/receipts/xxviii-neg-per-branch-cost.md`: aggregate-fact phase
  1,511,696 inferences total, individual facts 22,159–629,243 (B3 629,173,
  B5 629,243), premise sets 29–32 hypotheses.
- `research/receipts/ix92-slim-close.md`: slim close introduced to avoid the
  full-set `INT_ARITH` work.

Replaced callsites (full old/new lines and evidence in
`audit/replaced_callsites.tsv`):

| old file:line | old function | old class | replacement (new line) |
|---|---|---|---|
| `tools/bridge.ml:1910-1911` | `bridge_split_close` | C (unguarded, dead) | explicit guard `n <= 8` (`2718-2738`) |
| `tools/bridge.ml:1914` | `bridge_prove_from` | C | `blc_prove_imps "bridge_prove_from"` (`2739`) |
| `tools/bridge.ml:1922` | `bridge_try_value` | C | `blc_prove_imps "bridge_try_value"` (`2747`) |
| `tools/bridge.ml:3424` | `bridge_carry_certificate` fallback | C | `blc_prove_imps "bridge_carry_certificate"` (`4250`) |
| `tools/bridge.ml:3497-3499` | `bridge_aggregate_facts`/`prove_zero_lt` | C | `blc_prove_imps "bridge_aggregate_band"` (`4322-4323`) |
| `tools/bridge.ml:3518-3519` | `bridge_aggregate_facts`/`prove_fact` | C | `blc_prove_imps "bridge_aggregate_fact"` (`4343-4344`) |
| `tools/bridge.ml:4639` | `BRIDGE_ORACLE_TAC` slim close | C | `blc_prove_imps "bridge_oracle_slim"` (`5464`) |
| `tools/bridge.ml:4652` | `BRIDGE_ORACLE_TAC` full close | C | `blc_prove_imps "bridge_oracle_full"` (`5477`) |
| `tools/bridge_cmul.ml:2693` | `cmr_forced_eqs` (2 hyps) | B | `cmr_linear_cert_prove [lth; hth] goal` |
| `tools/bridge_cmul.ml:4589-4590` | `cmr_close_branch_tac` linear-certificate bridge (1 hyp) | B | `cmr_linear_cert_prove [combined] want_int_tm` |

Existing exact-certificate machinery found and reused (unchanged where
already present):

- `tools/bridge_cmul.ml`: `cmr_guarded_int_arith` (limit 8),
  `cmr_linear_cert_prove` (rational Phase-I simplex, Bland rule, bounded
  Chvatal-Gomory cuts, exact denominator clearing and derived-rule replay),
  `cmr_prove_imps`, `cmr_cert_nonneg`, `cmr_prove_int_ring`.
- `tools/bridge_fwd_mont.ml`: `fwd_guarded_int_arith` (limit 8),
  `fwd_linear_cert_prove`, `fwd_prove_imps`, `fwd_cert_nonneg`,
  `fwd_prove_int_ring`, `fwd_lc_contradiction`.
- `tools/bridge.ml`: the new standalone port shares the same calculus with
  prefix `blc_`: `blc_int_arith_guard_limit = 8`, `blc_guarded_int_arith`,
  `blc_prove_int_ring`, `blc_cert_lp_feasible`, `blc_cert_nonneg`,
  `blc_linear_cert_prove`, `blc_prove_imps`, `blc_cert_hyps`,
  `blc_reclaim_after_failure`, `BLC_NOT_NEG_GE`, `BLC_INT_LT_SUC_LE`.
  `blc_cert_hyps` normalises `int_le`, `int_lt`, `int =`, negated comparisons
  via `INT_NOT_LE`/`INT_NOT_LT`, negated disjunctions via `NOT_OR`
  introduction (`blc_not_or_left/right`), double negation and conjunctions;
  non-linear hypotheses are ignored as sound weakening. `blc_prove_imps`
  tries the exact certificate first, falls back to guarded `INT_ARITH_TAC`
  only at `n <= 8`, and fails closed above 8. `blc_cert_nonneg` uses exact
  rational Phase-I simplex + bounded CG cuts (max 64 cuts / 512 pairs / 3
  rounds) and replay with derived kernel rules only. `blc_intring_cache` is
  bounded at 1024 and cleared by `bridge_clear_attempt_caches`.

No separate modular/divisibility certificate was needed for the audited
callsites beyond the integer Chvatal-Gomory rounding already in the shared
calculus: the replaced obligations are integer linear systems whose rational
infeasibility/integrality gaps are handled by the existing bounded CG cuts
(for example `2*x <= 1` rounding, equality integrality, coefficient `2^256`
in the selftest). The audit did not find a remaining class-(c) callsite that
requires a division/modulus rule not present in the calculus.

## 3. Code changes

Files changed in the working tree:

- `tools/bridge.ml`: new standalone exact certificate block inserted after
  `bridge_mk_imps` (`(* BEGIN BRIDGE_LC_STANDALONE *)` at line 1869),
  `bridge_split_close` guard, `blc_intring_cache_reset` added to
  `bridge_clear_attempt_caches`, and the class-(c) callsites above replaced
  with `blc_prove_imps`.
- `tools/bridge_cmul.ml`: the two direct runtime `prove(..., INT_ARITH_TAC)`
  bridge callsites (`cmr_forced_eqs` 2-hyp forced equality and
  `cmr_close_branch_tac` 1-hyp linear-certificate bridge) now call
  `cmr_linear_cert_prove`; no guard limit changed.
- `src/tools/emit.rs`: `BRIDGE_EDITS` anchor for `bridge:pre-close` updated
  to the new `blc_prove_imps "bridge_oracle_full" ants w'` line. (The file
  also contains pre-existing rustfmt-only diffs from the earlier working
  tree; they were retained and are included in the emitter source digest.)
- `tests/ix89/instr_gen.pl`: anchors 4, 6, 7 updated to the new
  `blc_prove_imps` lines while retaining the legacy marker names.
- `tests/bridge_cache_retention_selftest_driver.ml`: section 7 added 12
  exact-certificate cases (rational equality over 9 hyps, negated
  disjunction, negated `<=`, conjunction hypothesis, integer rounding
  strict/equality, 2^256 coefficient, `F` contradiction, transitive `<=`,
  fail-closed `BLC_CERT_NOMATCH`, guard refusal `BLC_ARITH_GUARD` at 9,
  non-linear fail-closed); total checks 24 -> 69.
- `tests/bridge_cmul_cert_selftest_driver.ml`: section 5 added direct
  `cmr_linear_cert_prove` positive tests for the replaced 2-hyp forced
  equality and 1-hyp linear bridge plus a refusal case; total checks 68 -> 79.
- `tests/fixtures/emit/bridge_min.ml`: oracle close line updated to
  `blc_prove_imps`.
- `tests/fixtures/curve_check_bridge.txt`, `tests/tools_receipt.rs`: updated
  `BRIDGE_DIGEST` to `d361e6a4…`, curve_check statements 118 -> 120,
  instrumented phrases 351 -> 384 and new digest, inline answer part count
  395 -> 428 and four digests, with T11.139.29 boundary notes.
- `tests/fixtures/answers/arm/*.answer.txt` (18) and
  `tests/fixtures/answers/x86/*.answer.txt` (9): re-recorded through the
  existing compiled `tools_emit` test binary with
  `TEKMERION_RECORD_ANSWERS=1` (see section 5).
- `research/sealed/frozen.json` (native refreeze) and the native ripple files
  listed in section 6.

No `TODO.md`, `README.md`, `CHANGELOG.md`, `research/decisions/**`,
`research/sealed/**` (other than native refreeze output), coverage/admission
ledgers, historical receipts (other than the listed digest-pin fields), or
protected query/sealed evidence was edited.

## 4. Selftests

All HOL Light selftests were launched through `tools/python_free_launch.sh`
and the selftest scripts' own capped runs; `free -g` was recorded before
each.

```text
OK: bridge_cache_retention_selftest (#     BRIDGE_CACHE_RETENTION_OK checks=69 failures=0)
OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)
OK: bridge_cmul_cert_selftest (#   #   BRIDGE_CMUL_CERT_OK checks=79 failures=0)
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=445 failures=0)
OK: bridge_failure_selftest
carry-cert bound checks: 34, failures: 0
OK: cert_bounds_selftest
OK: certcut_cutpoint_selftest
bound_pairs=4356 points=360000 failures=0
cases=330 failures=0
OK: interval_engine_selftest
```

Logs are in
`research/receipts/t11_139_certificate_substitution_measurements/selftests/`.
Baselines required by the brief (`bridge_cmul_quot_selftest.sh` 170/0,
`bridge_cmul_cert_selftest.sh` 68/0 plus 11 new -> 79/0,
`bridge_fwd_cert_selftest.sh` 445/0) all pass/are preserved.

## 5. CMUL re-emission, captures and answer fixtures

Each target was re-emitted with `target/release/emit_x86` and captured
sequentially through the documented capture driver under
`tools/cap.sh --timeout <outer> 4G -- bash .../run_capture.sh ... --cap 4G
--timeout 900` (caps unchanged at 4G). `free -g` was recorded before each.

```text
x86.bignum_cmul_p256
  tactic sha256 70f69900c3183ab0914b4fa2b11956c480c497dd4b9b175e434c4dd738caa553 bytes=586465
  ===CLOSED===
  cap.sh: group=1624 rc=0 sampled_group_peak_rss_kb=405072 max_process_vmhwm_kb=405208 elapsed_s=69.911
  cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=717572 max_process_vmhwm_kb=673160 elapsed_s=90.165

x86.bignum_cmul_p256_alt
  tactic sha256 f96b508ec5f86a5f240c870fe1b500a609238af7110af3c0d856fcae636d1170 bytes=586485
  ===CLOSED===
  cap.sh: group=1558 rc=0 sampled_group_peak_rss_kb=415484 max_process_vmhwm_kb=415484 elapsed_s=79.648
  cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=661804 max_process_vmhwm_kb=639420 elapsed_s=98.854

x86.bignum_cmul_p384_alt
  tactic sha256 e4e36eaf3453dba109ddfcc5a13dd2d22a479ca709e5fca2bd141043d1998d88 bytes=586503
  ===CLOSED===
  cap.sh: group=1526 rc=0 sampled_group_peak_rss_kb=417364 max_process_vmhwm_kb=417364 elapsed_s=66.825
  cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=743608 max_process_vmhwm_kb=674368 elapsed_s=85.533

x86.bignum_cmul_p521_alt
  tactic sha256 9fff6ee6c8e6efcf60f1d784ebca30d7faffa07861483ad690b328942737050a bytes=586509
  ===CLOSED===
  cap.sh: group=1526 rc=0 sampled_group_peak_rss_kb=538796 max_process_vmhwm_kb=538796 elapsed_s=731.177
  cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=660884 max_process_vmhwm_kb=638436 elapsed_s=749.810
```

All four reach `===CLOSED===`. Compared with the prior capture receipt
(`t11_139_quotient_envelope_implementation.md`: p256 68.946 s, p256_alt
77.139 s, p384_alt 65.971 s, p521_alt 704.907 s inner), the inner deltas are
+0.965 s, +2.509 s, +0.854 s, +26.270 s; the larger p521_alt time is the only
notable increase. The captures were not instrumented per phase; the existing
console logs contain only HOL accumulator/execution messages and the total
`cap.sh` elapsed line, so the 704.9 s/731.2 s p521_alt time could not be
localised further from available evidence without another instrumented run.
The source hashes/objects/queries are unchanged; full outer/console logs and
emitted tactics are under `capture_primary/` and `emitted_tactics/`.

Answer fixtures: the existing compiled `tools_emit` test binary
(`target/debug/deps/tools_emit-8e223f1945bb65b2`, built from the same answer
path; the emit.rs delta is the phase-marker anchor plus formatting only) was
run with `TEKMERION_RECORD_ANSWERS=1` under a 1G cap (10,436 kB peak):

```text
running 2 tests
test arm_answers_are_byte_identical ... ok
test x86_answers_are_byte_identical ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 16 filtered out; finished in 0.65s
```

This re-recorded 27 tracked answer fixtures. Because the Rust test build
could not run under the host memory blocker below, the re-recorded fixtures
were not re-checked by a freshly built `tools_emit` test in this session;
that verification remains blocked.

## 6. Native refreeze and digest ripple

Refreeze and verification:

```text
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 120 2G -- \
    target/debug/freeze_sealed_engine --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ target/debug/freeze_sealed_engine --verify
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
```

Frozen SHA-256 moved `28e4800c…` -> `535daf1b…`; construction-source closure
moved `535c680d…` -> `7c03dd79…`. Logs are in `refreeze/refreeze_write.out`
and `refreeze/refreeze_verify.out`.

Native ripple performed:

1. `target/debug/template_provenance --root . --refresh-evidence
   research/sealed/frozen.json` refreshed 7 construction records and
   regenerated `hand-choices.csv`; `--write` reported 5 construction-record
   updates (the bridge.ml line shift changed template source offsets) and
   wrote the four template-provenance documents (204868/114064/884524/166350
   bytes). Logs: `refreeze/template_provenance_refresh.out`,
   `refreeze/template_provenance_write.out`.
2. `tests/fixtures/t11_131_7h/xcii703.json` `freeze_state` fields updated to
   the new frozen digest and new release `emit`/`emit_x86` hashes/bytes;
   `cli_refusals.json` three refusal strings updated to the new frozen digest.
3. `research/receipts/t11_118_18-entrypoint-rehearsal.json` both
   `frozen_sha256` fields updated to `535daf1b…` and both `emitter_sha256`
   fields updated to the new release `emit` hash `8e1a911e…` so the native
   audit's emitter pin agrees with refrozen.json. Native
   `target/debug/reserve_entrypoint_reachability audit --root .` exits 0 with
   `"eligible": 1`, `"protected_targets_probed": false`,
   `"reserve_spend_applied": false` (`refreeze/rehearsal_audit.json`).
   Native `rehearse` was not run because nested bubblewrap is unavailable in
   the mandated launch sandbox; the two digest fields were propagated from
   the native freeze manifest as in T11.139.38.
4. `target/debug/evidence_dimensions --historical-audit --out ... --evidence-keys-out ...`
   produced 286 rows (287 lines); keys file byte-identical to
   `tests/fixtures/t11_131_2b/generation_keys.csv`; the new source snapshot
   was placed at `tests/fixtures/t11_136_7_refresh_sources/generation_ed.csv`.
   The CSV changed 240 data rows because both the 7 construction-record
   evidence digests and the current emitter source identity in
   `currently_reproducible_reason` moved (src/tools/emit.rs edit); header,
   row set and schema unchanged. Native `fixture_refresh --root . --manifest
   research/fixture-refresh-manifest.json --apply` reported
   `applied entries=12 updated=2 unchanged=10`; `--check` reports
   `fixture_refresh: OK entries=12`. New fixture SHA-256
   `df97451c5a403cf4605880768e4f885380e436daa73b3a906c6264c2319b56b7`.
5. `target/debug/experiment_xcii708_report` regenerated
   `research/experiments/xcii708/report.json` and `.md`; the fixture
   `tests/fixtures/t11_131_7h/xcii708_report.json` and its refresh-source
   snapshot were regenerated (emit.rs lines 46497 -> 46507, bytes 2114486 ->
   2114643; new fixture sha256 `766801e3…`), and the manifest reason was
   updated while preserving all 12 entries and the original-five citation
   `246e1c006ed785c844abd6b7935b4fbef1a7ac67`.
6. `target/debug/failure_store --root research/failures verify` was refreshed
   for the new `src/tools/emit.rs` current digest
   `83f3e1c75e2bcf8b227d32f295eb599551c7e3632a6e070db0a1014534fcd0aa`;
   source snapshot and manifest reason updated; new fixture sha256
   `8b3977c6…`.
7. Native `target/debug/port_acceptance --root . --write`,
   `port_parity --root . --write`, and their `--check` commands report:

```text
PORT_ACCEPTANCE_CHECK_OK rows=322 ported=29 retired=293 pending=0 json_bytes=1162800 markdown_bytes=56278
PORT_PARITY_CHECK_OK rows=322 byte_identical=58 json_bytes=1026034 markdown_bytes=70569
```

8. `fixture_refresh --check` prints `fixture_refresh: OK entries=12`.

## 7. Targeted/full Rust validation and host memory blocker

The sanctioned reserve-policy 16G command was attempted before launching
any Rust test build. The host `MemAvailable` had fallen to about 2.7 GiB
with swap exhausted (`SwapFree` 0), `MemAvailable < 24 GiB` required by
`cap + 8G reserve`, and `/proc/pressure/memory` full high. Verbatim refusal
(`free/cap_rss_reserve_16g_attempt.out`):

```text
mem_policy: policy=reserve exclusive_host=0 cap_bytes=17179869184 cap_kb=16777216 available_bytes=2927194112 available_kib=2858588 available_gib=2.726 reserve_bytes=8589934592 reserve_kb=8388608 margin_bytes=8589934592 margin_kb=8388608 required_available_bytes=25769803776 required_available_kb=25165824 max_safe_cap_bytes=0 max_safe_cap_gb=0 psi_some_avg10=14.86 psi_full_avg10=14.73 psi_full_max=10.00 psi_some_max=50.00 psi_state=high_full cgroup_v2=yes cgroup_memory_controller=yes cgroup_path=/user.slice/user-1000.slice/user@1000.service/app.slice/app-dev.zed.Zed@b8ff9264b4e24aa683aab3a605ccb1d9.service cgroup_current_bytes=77617778688 cgroup_effective_max=max containment=cgroup_only swap_active=yes swap_devices=/dev/zram0 lock_state=not_checked lock_detail=none heavy_threshold_bytes=1073741824 heavy_competitors=0 heavy_pids=none baseline_pids=none exclusive_intent=none verdict=refuse reason=psi_full_high blockers=psi_full_high,available_lt_cap_plus_reserve
mem_policy: REFUSE: reason=psi_full_high blockers=psi_full_high,available_lt_cap_plus_reserve (see line above; refusing to launch)
```

No `CAP_GUARD_OVERRIDE` was used and no cap was reduced. Therefore the
required targeted Rust tests (`t11_139_quotient_envelope_fixtures`,
`t11_139_private_x86_fixtures`, `t11_139_shld_sbb_fixtures`,
`t11_139_25_freeze_completeness`, `tools_freeze`, `xcii228_sealed_freeze`,
`t11_118_18_entrypoint_reachability`, `t11_131_7h_experiments_batch3`,
`t11_131_2b_evidence_dimensions`,
`t11_131_6f_template_provenance_sealed_reports`, `t11_131_9_port_parity`,
`t11_136_7_fixture_refresh`, `t11_131_3_measurement_tools`, `receipt_lint`,
`todo_lint`) and the full no-fail-fast suite were **not run** in this
session; this is a host-memory blocker, not a passing test report. The
pre-final p25519 add/neg regression logs from the earlier working-tree
revision (`44664e28…`) are preserved under `regression/` with explicit
`prefinal_44664e` names and are not claimed for the final `d361e6a4…` tree.

Lightweight native diagnostics that did complete after refreeze/ripple:
`target/debug/performance_ambitions_report --root . --check` ->
`performance_ambitions_report: check=ok ...` and `target/debug/memory_ledger build ...`
output matches `tests/fixtures/t11_131_3/memory_ledger/{ledger.expected.json,ledger.expected.md}`
(logs under `.bench/`, not required evidence).

## 8. Lints and final verification

Final lint and verification outputs are recorded in
`research/receipts/t11_139_certificate_substitution_measurements/lints/`
after this receipt was written:

- `target/debug/receipt_lint research/receipts` — expected 0 offenders;
  see `lints/receipt_lint.out`.
- `target/debug/todo_lint --root .` — expected `OK`; see
  `lints/todo_lint.out`.
- `target/debug/freeze_sealed_engine --verify` — expected `verify=ok`; see
  `lints/freeze_verify_final.out`.

## 9. Honest limits / negative results

- The host memory exhaustion blocker prevented the required Rust build and
  test suite after the code/refreeze/capture work. The only Rust test
  execution that occurred was the already-compiled answer-recording binary
  (2 passed, 0 failed) for the 27 answer fixtures; no fresh compilation of
  `src/tools/emit.rs` or the changed test files was done.
- The p521_alt capture took 731.177 s inner (vs 704.907 s prior); no
  per-phase timer instrumentation exists in the capture driver output to
  localise it beyond the HOL state stepping messages and total elapsed.
- The audit found no remaining current class-(c) runtime arithmetic-search
  callsite in `tools/bridge*.ml`; all remaining runtime proofs are bounded
  class (b) and all top-level proofs are class (a). `bridge_split_close` is
  dead code and was only guarded, not removed, to keep the library text
  minimal.
- One accidental `python3 -V` version check was executed during scratch
  script editing (logged here; no Python was used for any editing,
  generation, measurement or verification, and no `.py` file was edited).
- No commit, branch change, push, TODO/docs/decisions edit was made.

## 10. Orchestrator finalisation

- Orchestrator recorded decision
  `research/decisions/0050-certificate-substitution-and-refreeze.md`, moved
  T11.139.29 from `TODO.md` to `research/todo-archive/T11.139.md`, and
  updated `README.md` and `CHANGELOG.md`.
- `target/debug/frozen_artifact store --manifest research/sealed/frozen.json`
  stored the two new emitter blobs (`store=ok stored=2
  total_store_bytes=129055316 budget_bytes=20971520`; `verify=ok artifacts=2
  store=research/sealed/artifacts`), resolving the initial
  `xcii228_sealed_freeze` missing-artifact failure. Both `.xz` blobs are under
  8 MiB (3,053,420 B and 3,078,540 B).
- Live-state records moved by the legitimate engine rebuild were refreshed
  through their native paths: `research/receipts/t11_118_20_preregistration.json`
  via `cross_family_transfer --write-prereg` (only the `src/tools/emit.rs`
  source digest changed to `83f3e1c7…`), the reserve3 live-parity literal in
  `tests/t11_131_6a_corpus_sealed_tools.rs` (`fc202581…` → `8b0eed8b…`;
  reserve2 `8fc35860…` unchanged), and the `xcii263` `arm.bignum_add` anchor
  (`377860`/`aecc02aa…` → `412597`/`402759c5…`).
- Native derived-output regeneration and fixture refresh ran after the source
  and documentation changes, then the full no-fail-fast suite (memory 81–96
  GiB available): 573 `test result:` lines, 4,737 passed, 0 failed, 9 ignored,
  0 measured; cap line
  `cap.sh: group=3184033 rc=0 sampled_group_peak_rss_kb=1485108
  max_process_vmhwm_kb=1402676 elapsed_s=1135.021`.
- Accepted-row gate (measurement only):
  `TOTAL=286 RC0=286 EMITTED=286 MATCHES_CURRENT=192 MATCHES_FROZEN=206
  DIFFS=94 FAILED=0` (`FROZEN_ACCEPTED_ROWS=279`; 73 frozen rows changed,
  because the inlined bridge library grew and the replaced callsites changed
  the emitted tactic text). Historical evidence files and admitted proof
  artifacts are untouched; no fresh kernel replay of the changed re-emissions
  is claimed. Gate outputs: `finalize/gate_286.{out,tsv}`.
- Final checks: `research/sealed/frozen.json`
  `535daf1bf1ef065d1386225064e8be4362a97637a425f7fc5b00140abc165d68`,
  `freeze_sealed_engine --verify` `verify=ok`,
  `frozen_artifact verify` `verify=ok artifacts=2`, `fixture_refresh --check`
  `OK entries=12`, `receipt_lint` 0 offenders, `todo_lint` OK. No file written
  or modified exceeds 8,388,608 bytes. No coverage or admission ledger
  changed; no protected query or sealed outcome was accessed.
