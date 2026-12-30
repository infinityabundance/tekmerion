# T11.141 closure — mentorship 2026-12-29 second cycle (simplex zero-skipping, P521 budget, scalar Karatsuba routing, exposure audit, spent-target admission)

- **Repository and branch:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `ee49e2c539f594947aca83883bfa7d1f83f81351`; substantive work published as `7721a849398b6a3abcd4d7b422af1e928ac53571` (Gitea/Bitbucket `main`), GitHub mirror `60a52362413100929bfc362b7814c58606008cc3`, Hugging Face `28090715c329e896828ba160cc35cb72b288a886`.
- **Date (Coordinated Universal Time, UTC):** 2026-12-30.
- **Scope:** close the T11.141 items with actual command outputs, archive them to `research/todo-archive/T11.141.md`, record the frozen anchors, and preserve the remaining open research with exact next obstructions. No protected target, sealed outcome evidence, reserve entry or `.py` file was touched.

**Abbreviations:** CMUL means constant-multiply modulo; HOL means Higher Order Logic; OCaml means Objective Caml; P256/P384/P521 mean the NIST prime fields; RC means process return code; RSS means resident set size; SHA-256 means Secure Hash Algorithm 256-bit; GiB means gibibyte; KiB means kibibyte; UTC means Coordinated Universal Time; x86 means the Intel x86-64 instruction set family; TOMONT means Montgomery conversion; DSFB means residual-directed discovery as defined in the repository receipts.

## Anchors (final tree)

```text
sha256(research/sealed/frozen.json) = 49b48df623928d3be13b8b07e61e5e486988155690d78cb3fb5c82d245a71349
sha256(tools/bridge_cmul.ml)        = 3bbc71e9b0d43b30b3289a8ae24096414f162ef8ac4491aaefb56df2da7b729a
sha256(tools/bridge_fwd_mont.ml)    = e7bd1a5f10ab52eaede8f4ad19724904618e3814604c60b89a607be1ebb55176
sha256(tools/bridge.ml)             = b3f01a773279bac5aec44a0010ba148f853f95d37221b13984de201bd2de4e3d
sha256(src/tools/emit.rs)           = 78563963e5b2dc239ed482901a88092c4944642c83d81ce0adb085be60c507ba
sha256(src/tools/shape.rs)          = 3a643747a0b03cfb5648bb9041b4951091d12c2c0a200eefb2851d335d6e7091
sha256(src/tools/admit_candidates.rs) = be2248f292b5edac06c7adc51b730ea9f47292a04a010e3dcd86df828bc6ab1f
sha256(research/axis-a/post-spend-admission-allowlist.json) = e9f72246700d5ca86f507d75c8f7438c6e931e514b3c315719640f9fed1cd15f
sha256(research/decisions/0058-post-spend-admission-transition.md) = 8302c7612b4d0da626f7793bbe91fca5641306faa1db30634ee326d693f13288
freeze_sealed_engine --verify        = verify=ok
frozen_artifact verify               = verify=ok artifacts=2 store=research/sealed/artifacts
```

The construction-source closure is `eab1e2a658749c3a6f780a0d137a8ce8328f909191ead5cd351f5109e1f18c52`. Release emitters are unchanged (`8e1a911e…`, `bbc2eae1…`). The frozen digest was `3be2d50367f5fd26ff5207bd4663db863c91232fe06aeb69d6b42d1ab4866a78` before the T11.141.1 bridge change.

## Item closure

| Item | Outcome | Evidence |
|---|---|---|
| T11.141.1 | **Done.** Zero-skipping in all three exact simplex bridges (SHA-256 `3bbc71e9…`, `e7bd1a5f…`, `b3f01a77…`); differential validation 384/0, selftests 79/0, 448/0, 69/0, 170/0, 48 OK; new `tests/simplex_zero_skip_*`; measured 1.85–1.91× on P384/P521-like systems and honest 0.91–0.94× on dense controls; exact tableau equivalence and independent replay preserved; no sparse rewrite. | `research/receipts/t11_141_1_simplex_zero_skipping.md` |
| T11.141.2 | **Done with exact blocker.** Native refreeze `frozen.json` `49b48df6…`, closure `eab1e2a6…`; four CMUL captures all `===CLOSED===`: `p256` 62.271 s, `p256_alt` 66.241 s, `p384_alt` 70.330 s (noise), `p521_alt` **507.222 s** inner / 529.276 s outer (−33.0%/−31.8%, peak 533,808 KiB). Official evaluator judge content **`TIMEOUT`** at 150.026 s (`PROFILE ... 150.026 TIMEOUT`), wrapper rc=0, cap 226.791 s; **not admitted**, coverage 287/898. | `research/receipts/t11_141_2_retime_refreeze.md`; `research/receipts/t11_141_2_official_eval_timeout.md` |
| T11.141.3 | **Done with exact next obstruction.** Certified `ProductReconstruction` interface in `src/tools/shape.rs` replaces the vector-only gate (scalar widening `mul`/`umulh`/madd/msub/smlal/umlal/umull/smull basis, sign-magnitude cross, signed differences, carries; vector partial basis also certified; `half_limbs >= 2`, `limbs == 2*half_limbs`, `limbs*64 >= base_bits`; no routine literals). Both permitted unoptimised P256 targets emit sound tactics (`montmul` 16,106 B `00c743e6…`; `montsqr` 15,823 B `4789de0c…`), but both kernel captures return **`Residual`, subgoals=1, `verified_close=false`** — no `CheckedVerdict`. Next obstruction: stage interleaved product/montreds identities instead of one flat expansion. Tests new 3/0, shape 57/0, `arith_derive` 481/0, signed product 3/0, structure dispatch 33/0 (+5 ignored), `t11_140` 9/0, `t11_139_shared` 13/0. | `research/receipts/t11_141_3_scalar_karatsuba_production.md` |
| T11.141.4 | **Done as metadata-only audit and stop.** 18 proposed: 0 protected-clean, 0 guard-refused, 1 development-exposed, 17 unknown. 57 pool: 0/1/56. 162 pool: 0 clean, 50 dev-exposed, 10 proof-exposed, 9 previously-evaluated (co-occur), 112 unknown; one row already accepted. No target opened/probed; no preregistration; active reserve 31 and spent 9 untouched. | `research/receipts/t11_141_4_protected_population_audit.md` |
| T11.141.5 | **Done.** Spent-manifest `spent` object parsed and guarded; fail-closed post-spend admission-only allowlist and `blind_attempt_guard`; decision 0058; tests lib 14/0, admission lifecycle 9/0, semantics allowlist 4/0. Both P384 TOMONT targets pass policy but lack admission prerequisites; **neither admitted**, coverage 287/898; no official evaluator run. | `research/receipts/t11_141_5_spent_policy_and_tomont_admission.md`; decision 0058 |
| T11.141.6 | **Done as bounded formal status.** All 14 Lean modules build core-only (26.5 s, peak 740,072 KiB; no `sorry`/`axiom`); `t11_125_certificate_ir` 10/0, `t11_128_refinement` 4/0; 29 refinement obligations; **G3 open**; next lemma `ProdEnc`/`Cert.blast` semantic equivalence and translation to `Tnps.Cert.Checked`; no TCB expansion. | `research/receipts/t11_141_6_formal_soundness_reflection_status.md` |
| T11.141.7 | **Done as bounded status with exact obstruction.** `t11_139_counterexample_refinement` 12/0, `t11_139_shared_normal_forms` 13/0, `t11_140_signed_product_recovery` 9/0, `t11_127_progress_search` 3/0, `t11_127_theory_exploration` 6/0; discovery/refinement machinery not production-wired outside tests; `shape` forms are not derived from decoded facts; no DSFB causal ablation yet. Candidate audit is T11.141.4. | `research/receipts/t11_141_7_autonomous_discovery_status.md` |
| T11.141.8 | **Done as per-row census.** 33 rows: 16 `repairable_pending_admission`, 17 `needs_emitter_change_and_refreeze`; probe `self_contained=16 unbound=17`; strict headline unchanged (`254` / `33` / `611`; 287/898); no row repaired, no hand edits. Native ledger refresh recorded in T11.141.9. | `research/receipts/t11_141_8_self_containment_repair_census.md` |
| T11.141.9 | **Done.** Validation and documentation; 12G baseline 4799 passed / 12 stale failed; 3G narrowed-host run 4794/17 (8 environment preflights + 9 then-fixed stale); post-refresh direct reruns 26/0, 12/0, 133/0, 5/0, 10/0, 234/2 (the 2 host-memory preflights passed at 12G). A clean full-suite rerun remains pending until ≥36 GiB available (editor RSS ~96 GB). Published refs verified on all four remotes. | `research/receipts/t11_141_9_final_validation.md`; decision 0059 |

## Honest remaining gaps

- **No new coverage.** Coverage remains 287/898; strict self-containment 254 + 33 pending; no admission occurred.
- **P521 remains over the 150 s budget** (507.222 s capture); the official evaluator returned `TIMEOUT`; do not re-run until a capture is credibly near or below budget.
- **Scalar Karatsuba is routed and emitted but not kernel-closed**; both captures leave one residual goal.
- **No protected-clean population** exists on committed historical evidence; no preregistration was written.
- **Clean full-suite rerun pending** due host-memory availability; the direct reruns cover every previously failing fixture test.
- `template_provenance --check` still reports a pre-existing stale `current-emission.csv` emitter-source digest; the census was not hand-edited (sanctioned `emission_census` refresh is the only admissible repair path).
- **Post-closure documentation correction:** `verification/tnps/README.md` was updated 2026-12-30 to correct the stale single-file 949-line description and the "G2/G3 not addressed at all" statements identified by T11.141.6; the historical receipt `t11_141_6_formal_soundness_reflection_status.md` is preserved unchanged as the record of what was observed.

## Next priorities (unchanged scope, highest leverage)

1. Stage the interleaved product/montreds identities to progress the scalar Karatsuba residual toward a kernel-checked production result.
2. Instrument the P521 certificate-solving calls and test reusable/incremental exact basis state within the existing exact certificate infrastructure.
3. Continue G3 (`ProdEnc`/`Cert.blast` equivalence), production-wire discovery with a causal DSFB ablation, and the 16 repairable self-containment rows.
4. Re-run the clean full suite when memory allows and obtain independently admissible protected assessment without exposing protected implementations.
