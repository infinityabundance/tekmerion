# XCII.747 — T11.117.8 theorem/specification mutation evidence

Row: `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT` (private dev-corpus, committed object/source/statement; generated answer `.bench/t111142/emit_arm_n6.answer` sha256 `ebffdb9fb1897702a87835eb0986602e2948edb8be50036528b64f5eccf78009`).

## Instruction mutation score (fast concrete search)

- Generated mutants: 100 (excluded dead instructions: 1)
- Fast concrete search killed: 91/100 (mutation score `91/100`)
- Baseline correct routine: `no_counterexample_found`, `proves_correct=False`, `cases_run=260`, `total_ms=9.5128`
- Survivors recorded as defect-ledger entries: 9
  - `M011` drop drop instruction 10: adc	x22, x22, xzr — equivalent survivor: first limb runs after mov x20,xzr with x20=0 and adds of a low product plus zero cannot set carry, so the adc/add/drop/order change in the first-limb carry block is unobservable; recorded as a defect-ledger entry, not a spec gap
  - `M039` drop drop instruction 38: umulh	x22, x8, x1 — equivalent survivor: top input limb is 0 under the stated guard a < 2 EXP 320, and the final carry register x22/x20 writes are not stored, so this top-limb high/mul/adc/order change is unobservable; recorded as a defect-ledger entry, not a spec gap
  - `M041` drop drop instruction 40: adc	x22, x22, xzr — equivalent survivor: top input limb is 0 under the stated guard a < 2 EXP 320, and the final carry register x22/x20 writes are not stored, so this top-limb high/mul/adc/order change is unobservable; recorded as a defect-ledger entry, not a spec gap
  - `M053` flip flip instruction 10: adc	x22, x22, xzr -> add x22, x22, xzr — equivalent survivor: first limb runs after mov x20,xzr with x20=0 and adds of a low product plus zero cannot set carry, so the adc/add/drop/order change in the first-limb carry block is unobservable; recorded as a defect-ledger entry, not a spec gap
  - `M080` flip flip instruction 37: mul	x21, x8, x1 -> umulh x21, x8, x1 — equivalent survivor: top input limb is 0 under the stated guard a < 2 EXP 320, and the final carry register x22/x20 writes are not stored, so this top-limb high/mul/adc/order change is unobservable; recorded as a defect-ledger entry, not a spec gap
  - `M081` flip flip instruction 38: umulh	x22, x8, x1 -> mul x22, x8, x1 — equivalent survivor: top input limb is 0 under the stated guard a < 2 EXP 320, and the final carry register x22/x20 writes are not stored, so this top-limb high/mul/adc/order change is unobservable; recorded as a defect-ledger entry, not a spec gap
  - `M083` flip flip instruction 40: adc	x22, x22, xzr -> add x22, x22, xzr — equivalent survivor: top input limb is 0 under the stated guard a < 2 EXP 320, and the final carry register x22/x20 writes are not stored, so this top-limb high/mul/adc/order change is unobservable; recorded as a defect-ledger entry, not a spec gap
  - `M086` swap swap dependent instructions 10,11: adc	x22, x22, xzr ; mov	x20, x22 — equivalent survivor: first limb runs after mov x20,xzr with x20=0 and adds of a low product plus zero cannot set carry, so the adc/add/drop/order change in the first-limb carry block is unobservable; recorded as a defect-ledger entry, not a spec gap
  - `M100` swap swap dependent instructions 39,40: adds	x21, x21, x20 ; adc	x22, x22, xzr — equivalent survivor: top input limb is 0 under the stated guard a < 2 EXP 320, and the final carry register x22/x20 writes are not stored, so this top-limb high/mul/adc/order change is unobservable; recorded as a defect-ledger entry, not a spec gap

## Bounded kernel/adjudicator subset (sequential, capped)

| mutant | operator | definition | source sha256 | object sha256 | sealed_capture_rc | adjudicator refused | status |
|---|---|---|---|---|---|---|---|
| M013 | drop | drop instruction 12: str	x21, [x0] | `1990fadfcb12e7b8d87e8b945ae7de078791b1f5d588f280863a03e5247d7da5` | `cbfd824795a51e347ba23a73c0b77aadead056ee122fee9f5d95431b4d5d65f3` | 5 | True | `killed_kernel_or_adjudicator` |
| M043 | flip | flip instruction 0: ldr	x3, [x2] -> ldr x3, [x2, #0x8] | `06ed8a4dbde8ba62253bbbd6cbcb00f356b1dbb31647f9e52373da67e95606d4` | `7afc550987a6ce78b3a17261db2306889b0a51947583c8023643cdb07e43feee` | 5 | True | `killed_kernel_or_adjudicator` |
| M050 | flip | flip instruction 7: mul	x21, x3, x1 -> umulh x21, x3, x1 | `02dd90a9cc2dbb44c68712e82b3f57801f83efab5739eb3ad1d4a4bd18204a26` | `7f150b341e8642664644073d1124b4869774ede981aa3f156e80a5eb79314dbd` | 5 | True | `killed_kernel_or_adjudicator` |
| M052 | flip | flip instruction 9: adds	x21, x21, x20 -> subs x21, x21, x20 | `26876a92b622b43cc2e6cf77f416d677813ff74a7e6b1090dbd751e10862e17f` | `e309f9f3d99720bf1562435597af00a3fa3ad17b4a1677955da481aab2094759` | 5 | True | `killed_kernel_or_adjudicator` |
| M059 | flip | flip instruction 16: adc	x22, x22, xzr -> add x22, x22, xzr | `01650e6a50813e805d720f326ce413721213c1205c6a263e88b6dedee2f32eb7` | `bbf5fdff3aa766c6ab466afa077f5c140b90f3605283dcf0d55b922c21b029f9` | 5 | True | `killed_kernel_or_adjudicator` |

## Specification statement mutants

- Refused by local digest check and binding lookup: 2/2 (refusal score `2/2`)
  - `S1` weaken_conclusion (5f7a2671ebbab78158d0c8aa16012a0835eca484164171ea81b18c7bf2e530a7): binding rc=4; adjudicator rc=1 ConclusionMismatch=True
  - `S2` loosen_precondition (c957c6e415b7c7996eb41df97dce90ef0825befc92136a3e75d8186b2f4d22b9): binding rc=4; adjudicator rc=1 ConclusionMismatch=True

No human proof file was opened or read; proof exposure log remains 0 lines. No coverage, reserve, admission, or soundness claim is made.
