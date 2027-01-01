# T11.151.1b — Route the new mask-case arithmetic step through the guarded prover

Date: 2026-12-31. Follow-up to `t11_151_1_arm_tomont_missing_links_and_stepwise_closure.md`.
Repository publication is handled by the orchestrator.

## 1. Failure found by the clean suite re-run

After the T11.151.1 bridge edit and refreeze, the capped full suite failed one
test:

```text
test bridge_fwd_cert::bridge_call_sites_route_through_dispatcher ... FAILED
direct INT_ARITH_TAC outside a closed lemma after END FWD_CERT_STANDALONE: fwd_mask_d_case_core :: (MP_TAC val_th' THEN ASM_INT_ARITH_TAC) (asl,w)
```

The new lowercase helper `fwd_mask_d_case_core` (added in T11.151.1 to replay
the mask row case) called `ASM_INT_ARITH_TAC` directly, bypassing the guarded
prover that every call site after the standalone block must route through.

## 2. Fix

`tools/bridge_fwd_mont.ml` now collects the integer assumptions from `asl`
(integer `int_le`, `int_lt` and integer equalities), adds `val_th'`, and calls

```ocaml
let imp = fwd_prove_imps "fwd_mask_d_case" ths w in
let th = List.fold_left (fun acc h -> MP acc h) imp ths in
ACCEPT_TAC th (asl,w)
```

This routes the arithmetic step through the existing guarded dispatcher
(`fwd_prove_imps` -> `fwd_guarded_int_arith`) without weakening the test. The
test file and no other test was modified. Final `tools/bridge_fwd_mont.ml`
SHA-256: `823306b65f85b6b2367ba02e7f8cfc3ea7be0ebaa8ee297d4803216d3c4a8bf8`;
`tools/bridge_cmul.ml` unchanged at `b9b3b30184b0438b8e9b68f0cf595b16f5cc30109b4532c2fa2effa37aa2ce81`
(shared `WS_SAMPLER_STANDALONE` block untouched and byte-identical).

## 3. Re-verification

- `tests/bridge_fwd_cert_selftest.sh` standalone block unaffected; full suite
  re-run below.
- ARM `tomont_p256` production capture after the fix (same command/caps as
  T11.151.1, `free -g` available 66, 4G cap; output
  `research/receipts/t11_151_1_measurements/capture_after_guard_route_fix.out`):

```text
===TACTIC EXCEPTION===
Failure("FWD_SPLIT_LIMIT: refusing to split 35 residual binary atoms (limit 4) [wc caps: wc_quot_empty=0,fwd_wc_lookahead_max_atoms=63,wc_sim_eval:FWD_WC_SIM_UNASSIGNED=1]")
CAPTURE_OUTCOME={"outcome":"TacticFailed",...}
EMITTED_SUBGOALS=unknown reason=the emitted tactic raised (TacticFailed)
cap.sh: group=27 rc=21 sampled_group_peak_rss_kb=1034800 max_process_vmhwm_kb=951088 elapsed_s=123.265
```

  The compiled bridge is unchanged in behaviour at the tactic level (identical
  obstruction; the new guard path is exercised by `FWD_VAL_AND_MASK_D` at load
  time in the capture).
- Native refreeze: `research/sealed/frozen.json` SHA-256
  `a737a068c5e4d8a09db64fccbe916e7b8d508db13660cad19df752ae58a1c1cb`
  (`freeze_sealed_engine --verify` = ok; `frozen_artifact verify` = ok);
  `template_provenance --refresh-evidence`/`--write` run; rehearsal records
  updated to the new manifest.

## 4. Fixtures and ripple

- `tests/fixtures/t11_131_7h/xcii703.json` and `cli_refusals.json`: frozen
  manifest digest `66652c38…` -> `a737a068…`.
- `tests/fixtures/t11_131_2b/generation_ed.csv`, its mirror
  `tests/fixtures/t11_136_7_refresh_sources/generation_ed.csv` and
  `generation_stdout.txt` regenerated from live
  `evidence_dimensions --historical-audit` after the template-evidence
  refresh (`generation_keys.csv` unchanged byte-identical).
- Full ripple chain (`ripple_chain.sh`) completed RC=0; `semantic_coverage_metrics`,
  `research_dashboard --root . --check` (OK), `fixture_refresh --check` (OK),
  `template_provenance --check` (`census=ok`), `todo_lint` (OK) and
  `receipt_lint research/receipts` (0 offenders) pass.

## 5. Final validation

Full capped single-threaded debug-disabled suite on this tree (16G cap,
`free -g` available 65 GiB):

```text
cap.sh: group=1684308 rc=0 sampled_group_peak_rss_kb=1461628 max_process_vmhwm_kb=1376588 elapsed_s=1172.154
test_result_lines=584 passed=4820 failed=0 ignored=9
RC=0
```

(`research/receipts/t11_151_1_measurements/full_suite_clean.log.gz`.) No test
was weakened or deleted.

## 6. Limitations

The step-wise four-reduction-step construction of `tomont_p256` is still the
open blocker (see T11.151.1); the routine remains at `FWD_SPLIT_LIMIT` 35
residual binary atoms and no `CheckedVerdict` is claimed.
