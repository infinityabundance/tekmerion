# Semantic coverage and capability metrics (T11.139.22)

- schema: `tekmerion.semantic-coverage-metrics/1`
- scope: derived read-only metric report over committed repository files; not on the verdict path; no coverage, admission or soundness change.

## Headline

- ledger: 288/898 official_accepted; 610 unsupported; 0 official_failure; 0 superseded
- strict self-contained accepted: 255; pending repair: 33
- autonomous construction ledger: generated 244 / transplanted 44; solver-free 212 / solver-assisted 76; provenance structural 138 / mixed 72 / ported 78
- construction records: 16; methods emitter 14 / hand-guided 1 / templated 1; emitter_reproduces=true 16; independently_constructed=false 16; hand_choice_count sum 3; routine-specific hand-authored texts 3
- bound observations: 255 files; verdict.status checked 255; nhyps=0 255; nfrees=0 255; axiom_mask=[1,2,3] 255; peak RSS measured 255 (max 1636632 KiB)
- instructions→relationships (bounded): 5 routines; accumulate steps 216 / span positions 359 = 0.601671
- FWD_MISSING_EQUATION: per_routine_counts=null (not measured from committed evidence); documentation occurrences 1, transcript files with token 0 of 14 scanned
- residual independent atoms: tracked 6; latest closed 6; latest residual sum 0
- computational expenditure: measured construction receipts 5/288 rows; observation peak RSS 255/288 rows; reported aggregate measured sessions 2795 (106201.075 s)

## Semantic coverage: instructions→relationships (bounded)

Definition: `span_positions = last_step_index + 1`; `accumulate_steps` is the emitted `accumulate=[...]` equation list length; fraction is `accumulate_steps / span_positions`. Only the five fixed saved emitter logs are measured.

| task | last | span | accumulate steps | fraction | source |
|---|---:|---:|---:|---:|---|
| `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` | 41 | 42 | 25 | 0.595238 | `research/receipts/t11_139_certificate_substitution_measurements/emitted_tactics/emit_p256.out` |
| `x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT` | 53 | 54 | 29 | 0.537037 | `research/receipts/t11_139_certificate_substitution_measurements/emitted_tactics/emit_p256_alt.out` |
| `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT` | 64 | 65 | 35 | 0.538462 | `research/receipts/t11_139_certificate_substitution_measurements/emitted_tactics/emit_p384_alt.out` |
| `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT` | 79 | 80 | 37 | 0.462500 | `research/receipts/t11_139_certificate_substitution_measurements/emitted_tactics/emit_p521_alt.out` |
| `x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` | 117 | 118 | 90 | 0.762712 | `research/receipts/t11_138_mulx_adcx_and_amontsqr_measurements/emit_tomont_p256.out` |

`mulx` verification: `mulx_steps_total=24`, `accumulate_steps_total=90`, `missing_mulx_count=0` (`research/receipts/t11_138_mulx_adcx_and_amontsqr_measurements/mulx_coverage_verification.txt`).

`FWD_MISSING_EQUATION`: not measured per routine from committed evidence; no scanned transcript records the token. See JSON `semantic_coverage.fwd_missing_equation` for the exact scan counts.

## Residual independent atoms

Latest observed for tracked routines (parsed from committed capture logs; `===CLOSED===` = 0):

| task | status | residual atoms | inner elapsed s | inner peak RSS KiB | source |
|---|---|---:|---:|---:|---|
| `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` | closed | 0 | 69.911 | 405208 | `research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p256_outer.out` |
| `x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT` | closed | 0 | 79.648 | 415484 | `research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p256_alt_outer.out` |
| `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT` | closed | 0 | 66.825 | 417364 | `research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p384_alt_outer.out` |
| `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT` | closed | 0 | 731.177 | 538796 | `research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p521_alt_outer.out` |
| `x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` | closed | 0 | 67.430 | 421948 | `research/receipts/t11_139_seven_construction_verification_measurements/p256_gate.out` |
| `x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT` | closed | 0 | 71.889 | 428228 | `research/receipts/t11_139_seven_construction_verification_measurements/p256_alt_gate.out` |

Historical observed residual counts (saved dumps/refusal lines/residual systems):

| task | source kind | residual atoms | source |
|---|---|---:|---|
| `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT` | quotient_atom_refusal_line | 4 | `research/receipts/t11_139_shld_sbb_mask_measurements/refusal_p384_alt.txt` |
| `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT` | quotient_atom_refusal_line | 4 | `research/receipts/t11_139_shld_sbb_mask_measurements/refusal_p521_alt.txt` |
| `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` | stage_a_residual_system_tsv | 12 | `research/receipts/t11_139_p384_p521_quotient_envelope_measurements/p256_residual.tsv` |
| `x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT` | stage_a_residual_system_tsv | 14 | `research/receipts/t11_139_p384_p521_quotient_envelope_measurements/p256_alt_residual.tsv` |
| `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT` | stage_a_residual_system_tsv | 6 | `research/receipts/t11_139_p384_p521_quotient_envelope_measurements/p384_alt_residual.tsv` |
| `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT` | stage_a_residual_system_tsv | 7 | `research/receipts/t11_139_p384_p521_quotient_envelope_measurements/p521_alt_residual.tsv` |
| `x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` | split_limit_refusal_dump_header | 5 | `research/receipts/t11_138_mulx_adcx_and_amontsqr_measurements/tomont_p256_refusal_dump.txt` |
| `x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` | split_limit_refusal_token | 5 | `research/receipts/t11_138_mulx_adcx_and_amontsqr_measurements/kernel_tomont_p256.out` |

## Computational expenditure

Aggregate measured receipt footer (from `research/axis-a/marginal-cost.json`):

- measured kernel sessions: 2795; elapsed: 106201.075 s; max session: 901.026 s; nonzero rc: 513
- receipts with measured footer: 63; construction-linked measured rows: 5; rows without measured construction receipt: 283; per-row full table: `research/axis-a/semantic-coverage-metrics.json`

Latest bounded capture measurements (inner capture line):

| task | residual atoms | inner elapsed s | inner peak RSS KiB | source |
|---|---:|---:|---:|---|
| `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` | 0 | 69.911 | 405208 | `research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p256_outer.out` |
| `x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT` | 0 | 79.648 | 415484 | `research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p256_alt_outer.out` |
| `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT` | 0 | 66.825 | 417364 | `research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p384_alt_outer.out` |
| `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT` | 0 | 731.177 | 538796 | `research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p521_alt_outer.out` |
| `x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` | 0 | 67.430 | 421948 | `research/receipts/t11_139_seven_construction_verification_measurements/p256_gate.out` |
| `x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT` | 0 | 71.889 | 428228 | `research/receipts/t11_139_seven_construction_verification_measurements/p256_alt_gate.out` |

## Autonomous construction records

| task | method | sealed verdict | hand choices | routine-specific texts | exposure |
|---|---|---|---:|---:|---|
| `arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT` | emitter | CHECKED | 0 | 0 | not-recorded |
| `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT` | templated | CHECKED | 2 | 2 | development-exposed |
| `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` | emitter | CHECKED | 0 | 0 | not-recorded |
| `x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT` | emitter | CHECKED | 0 | 0 | not-recorded |
| `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT` | emitter | CHECKED | 0 | 0 | not-recorded |
| `x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT` | emitter | CHECKED | 0 | 0 | development-exposed |
| `x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT` | emitter | CHECKED | 0 | 0 | development-exposed |
| `x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT` | emitter | CHECKED | 0 | 0 | development-exposed |
| `x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` | emitter | CHECKED | 0 | 0 | development-exposed |
| `x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT` | emitter | CHECKED | 0 | 0 | development-exposed |
| `x86.bignum_madd.BIGNUM_MADD_CORRECT` | hand-guided | CHECKED | 1 | 1 | not-recorded |
| `x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT` | emitter | CHECKED | 0 | 0 | not-recorded |
| `x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` | emitter | CHECKED | 0 | 0 | not-recorded |
| `x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT` | emitter | CHECKED | 0 | 0 | not-recorded |
| `x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` | emitter | CHECKED | 0 | 0 | not-recorded |
| `x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT` | emitter | CHECKED | 0 | 0 | not-recorded |

## Provenance (committed inputs)

| path | sha256 | bytes | role |
|---|---|---:|---|
| `research/axis-a/answer-self-containment.json` | `714d4d91c17599ac2c57df7833e3133dd4ccf9a79b04ad8bb1d8e61f139190bf` | 198791 | answer-self-containment |
| `research/axis-a/clean-provenance-status.json` | `3530e5f2f9f4bb33031678f805721f4d317667e47593da39b43abd5dbbecc6c5` | 42949 | clean-provenance-status |
| `research/axis-a/construction-records/arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT.construction.json` | `52fb2e220d3045bc18559a14898b491cbfc315cbfa3f8105a5308e3c7844a598` | 9188 | construction-record |
| `research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json` | `65e199587bfc238d1209bdd1d6ffe012b81df7107bcf2aeaf460d78ea211d801` | 38064 | construction-record |
| `research/axis-a/construction-records/x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT.construction.json` | `4b2ba3e96c97da3d3fb92506c6021be57a0000fce7113d5d05fdf337fc97ae0d` | 6439 | construction-record |
| `research/axis-a/construction-records/x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT.construction.json` | `104a500c4db493ae0a5dc430cdc7744e36fa49968626b144643bcc628817e284` | 6483 | construction-record |
| `research/axis-a/construction-records/x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT.construction.json` | `f462e68dcc056e792182e527b7829b9d2fc43b064928ccc4ffaf73e52e9a5d35` | 6483 | construction-record |
| `research/axis-a/construction-records/x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT.construction.json` | `ca55f0126fee3dd56cfaec7224b52cf021ce3d434e2122aade05077dccf02683` | 21377 | construction-record |
| `research/axis-a/construction-records/x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT.construction.json` | `3daab1fc2ee5c3124281743224cb35f22e30553ff3a1ebf137e2a24b6f10e48e` | 26438 | construction-record |
| `research/axis-a/construction-records/x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT.construction.json` | `2b30fd1f720a0d0039337ea6003ed38b9bfb0b77adceaabf89c79c3e61a2f066` | 26526 | construction-record |
| `research/axis-a/construction-records/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json` | `2891aa43c50abd8b790034581942cc5bdbdd77f6de073b7fdff6d4f1f1198b45` | 21578 | construction-record |
| `research/axis-a/construction-records/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json` | `1324b87d03abee34d8dd7a9f0c07e70c35222d9e3f7dae3eb4ef690ec10b44e2` | 21666 | construction-record |
| `research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json` | `bd61f560587ae6190a5a0ccf8db338e61a5ebbcf37c452807e7be43df056c9a2` | 49976 | construction-record |
| `research/axis-a/construction-records/x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT.construction.json` | `e3ed462197e93cda9440265e5e74eaf2a70d701e4fcbc89ae695f9e29f3fb3e1` | 10611 | construction-record |
| `research/axis-a/construction-records/x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT.construction.json` | `5bffa63adc5d7526029df5d7d58860044e912c9299010f0b98fafa1c3d978906` | 6461 | construction-record |
| `research/axis-a/construction-records/x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT.construction.json` | `2a2cb67586d11dddeedcbec716bdc1439dcd11904ef2e5c24643ef553ebc9983` | 6505 | construction-record |
| `research/axis-a/construction-records/x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.construction.json` | `7ea2d1e7783b702596e90f1fd0c716e0c4bdefdd1f9934db3bafaecc64d64d6d` | 6461 | construction-record |
| `research/axis-a/construction-records/x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT.construction.json` | `f6e300a74ca2e20ca6e31fe3b262298b30562b6964ca852756479a9cb3877d2c` | 6505 | construction-record |
| `research/axis-a/coverage-summary.json` | `19a8d65b67509fecf6084bdd805f1946467ef5f2edfd60a1326458fcc3178560` | 4198 | coverage-summary |
| `research/axis-a/coverage.csv` | `fdc493e6fea76ef45158550d60781093be2334d427c7cb09a8a992357da56609` | 111021 | coverage-ledger |
| `research/axis-a/marginal-cost.json` | `66db1c0042f19ef05df1a1630e42281eda222a6d3bf1692b40b707004899c6b5` | 533821 | marginal-cost |
| `research/axis-a/observations/*/observation.json` | `253eb5169a1f062695ee66f65cf068f70fe32ecf75d55ce89de636d921791198` | 3422858 | bound-observation-verdicts |
| `research/receipts/t11_138_mulx_adcx_and_amontsqr.md` | `89485e1e3a7bd7ee0f5a19505c754febe513593209b400141afb6e5595c64239` | 22411 | fwd-missing-doc |
| `research/receipts/t11_138_mulx_adcx_and_amontsqr_measurements/emit_tomont_p256.out` | `14a9b45bab7c2163754b5011c355b2373a0f9eaabe6830b9fcca5207e008a246` | 949 | emit-log,evidence-transcript |
| `research/receipts/t11_138_mulx_adcx_and_amontsqr_measurements/kernel_tomont_p256.out` | `238ef9ca7299054ea31229b0d732849339565581553e18d03c438a5a0649ad18` | 2762 | evidence-transcript,split-refusal-transcript |
| `research/receipts/t11_138_mulx_adcx_and_amontsqr_measurements/mulx_coverage_verification.txt` | `cda89c6166f2fb921d55cbd5a781281a02d8dd442f22752ee722f255e584da23` | 148 | mulx-coverage-verification |
| `research/receipts/t11_138_mulx_adcx_and_amontsqr_measurements/tomont_p256_refusal_dump.txt` | `d23dea1c489419c6d2284a629350d2934b7df1b22b4472fa709e9b1238fcb827` | 31450 | evidence-transcript,split-refusal-dump |
| `research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p256_alt_console.out` | `0c7835a467d47ff570453e3d4f732c2fb15f3f9add50bbfe9f66536b94a45db2` | 789261 | evidence-transcript |
| `research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p256_alt_outer.out` | `0ed4e49aa21f58f9821991130b1139c893f7948e1530f24006f53c4a2b2e22ee` | 1526 | latest-capture-log |
| `research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p256_console.out` | `6e712409341589fca49570cc5d7a8ab8ff32fd54eaf5a38de36890dff982dfb4` | 788690 | evidence-transcript |
| `research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p256_outer.out` | `2728c5c0d44a8bcac03719408da3bdd03d222e99261ec9183e3602dff1b96f49` | 1527 | evidence-transcript,latest-capture-log |
| `research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p384_alt_console.out` | `0a29267b9613edec09fa19c3661ad0f11dfe369aa54cb66eda861dfad7a79d05` | 789773 | evidence-transcript |
| `research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p384_alt_outer.out` | `0e9b927346551e8f4606bc0aefc3c47a87f6869f9a7734e142cea7ff900072ab` | 1525 | latest-capture-log |
| `research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p521_alt_console.out` | `4166a4795b5dea92b0d4ed7393f83427c35df4cf2c0dc239768fd6dcfbbac239` | 790479 | evidence-transcript |
| `research/receipts/t11_139_certificate_substitution_measurements/capture_primary/capture_p521_alt_outer.out` | `6acbfe7f8314921447b334f94f4e68f2aa7a70338459d1646bff98a53159827e` | 1527 | latest-capture-log |
| `research/receipts/t11_139_certificate_substitution_measurements/emitted_tactics/emit_p256.out` | `6b809849d4595ec9a060fb1f7225f9f8cea5444e56ec9cb013aa7b1fe054805a` | 813 | emit-log |
| `research/receipts/t11_139_certificate_substitution_measurements/emitted_tactics/emit_p256_alt.out` | `8b33d6a08be217e4c7bca4db3e2e3044e933b6eb74a50ce995ca39e2c9ee98fd` | 845 | emit-log |
| `research/receipts/t11_139_certificate_substitution_measurements/emitted_tactics/emit_p384_alt.out` | `ad6c8940bcc66292161999e4fd31feece3114668e1908c62e977321df835f444` | 868 | emit-log |
| `research/receipts/t11_139_certificate_substitution_measurements/emitted_tactics/emit_p521_alt.out` | `0199bc993befc1d6c93eba1cac913d6cee5237daeef9cf2a9ddb072d32e13a67` | 877 | emit-log |
| `research/receipts/t11_139_certificate_substitution_measurements/finalize/gate_286.tsv` | `8d9c3e72c0f7fa40b2beab0df6dd333f964b25a557eeebecc4a77a114096c1cc` | 142313 | evidence-transcript |
| `research/receipts/t11_139_p384_p521_quotient_envelope_measurements/p256_alt_residual.tsv` | `ac7dbbea7a45f8bb9545d4a2e3c427ed87da88a8e3436cd53aee55d116e1aa31` | 1382 | stage-a-residual-system |
| `research/receipts/t11_139_p384_p521_quotient_envelope_measurements/p256_residual.tsv` | `14c84bddab990852709167dc75e2ed26914cbcfd92e84b1e272bc4eb38422e3d` | 1181 | stage-a-residual-system |
| `research/receipts/t11_139_p384_p521_quotient_envelope_measurements/p384_alt_residual.tsv` | `1ba51f8b56e14a7bc42a60723bc66c0792915464e8da247c7384723578e85e3e` | 666 | stage-a-residual-system |
| `research/receipts/t11_139_p384_p521_quotient_envelope_measurements/p521_alt_residual.tsv` | `36db41e0d6b4c665d344e7b7053be9aba28c1471ef21c71f5a5e2223faeb4426` | 1029 | stage-a-residual-system |
| `research/receipts/t11_139_seven_construction_verification_measurements/gate_279.tsv` | `0f5ae14f84159e53bb053c7d1e9404182759fa69b0dda79a44f17a3a85a28670` | 140945 | evidence-transcript |
| `research/receipts/t11_139_seven_construction_verification_measurements/p256_alt_gate.out` | `dd2e592c36f26eeeaf0b9349d875d6764398e042aa4c5531731eb3a4fd3efcf3` | 4608 | evidence-transcript,latest-capture-log |
| `research/receipts/t11_139_seven_construction_verification_measurements/p256_gate.out` | `cf2300953e957a212f7595defdf870fffad27ffff7783447f7badfcb23c39e43` | 3518 | evidence-transcript,latest-capture-log |
| `research/receipts/t11_139_shld_sbb_mask_measurements/refusal_p384_alt.txt` | `098511d3c2057934cf2ef42e520e2044a5b24144799993df71f79b81e2e514a9` | 598 | evidence-transcript,quotient-refusal-line |
| `research/receipts/t11_139_shld_sbb_mask_measurements/refusal_p521_alt.txt` | `4de2b3dd5a000eec3154632ac0c56b9d190823b7ed2e58811a55bafc50e82190` | 694 | evidence-transcript,quotient-refusal-line |

## Limitations

- Per-routine FWD_MISSING_EQUATION counts are not available from the fixed committed evidence: zero of 14 scanned transcripts contain the token, and the token appears only in the T11.138 documentation receipt. No code-path count is substituted.
- Instructions-to-relationships coverage is measured on 5 routines with saved complete emitter logs (last= and accumulate=[...]); the remaining 282 accepted rows and 611 unsupported rows have no complete saved log in the fixed evidence set.
- Computational expenditure is sparse per routine: 5/287 accepted rows have measured construction-receipt elapsed/kernel sessions; 254/287 have bound-observation peak RSS; 33 pending-repair rows have neither measured construction receipt nor observation peak.
- Observed peak RSS is the single bound-observation kernel capture peak (max_process_vmhwm_kb), not total development cost; aggregate measured session elapsed/sessions are historical receipt footer totals across development history, not per-row attributable.
- Residual independent atom counts come from saved CMUL/tomont refusal dumps and Stage-A residual systems; they are not a census of all 611 unsupported rows.
- research/axis-a/observations/index.json is a historical partial index (256 entries: 223 admitted, 33 refused) and is not used as the denominator; the report reads the 254 committed */observation.json files directly.
- This report makes no coverage, admission, soundness or capability-claim change; it is a derived measurement summary and is not on the verdict path.
