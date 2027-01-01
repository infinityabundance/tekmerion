# Semantic coverage and capability metrics (T11.139.22)

- schema: `tekmerion.semantic-coverage-metrics/1`
- scope: derived read-only metric report over committed repository files; not on the verdict path; no coverage, admission or soundness change.

## Headline

- ledger: 292/898 official_accepted; 606 unsupported; 0 official_failure; 0 superseded
- strict self-contained accepted: 259; pending repair: 33
- autonomous construction ledger: generated 248 / transplanted 44; solver-free 212 / solver-assisted 80; provenance structural 142 / mixed 72 / ported 78
- construction records: 20; methods emitter 18 / hand-guided 1 / templated 1; emitter_reproduces=true 20; independently_constructed=false 20; hand_choice_count sum 3; routine-specific hand-authored texts 3
- bound observations: 259 files; verdict.status checked 259; nhyps=0 259; nfrees=0 259; axiom_mask=[1,2,3] 259; peak RSS measured 259 (max 1636632 KiB)
- instructions→relationships (bounded): 5 routines; accumulate steps 216 / span positions 359 = 0.601671
- FWD_MISSING_EQUATION: per_routine_counts=null (not measured from committed evidence); documentation occurrences 1, transcript files with token 0 of 14 scanned
- residual independent atoms: tracked 6; latest closed 6; latest residual sum 0
- computational expenditure: measured construction receipts 5/292 rows; observation peak RSS 259/292 rows; reported aggregate measured sessions 2795 (106201.075 s)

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
- receipts with measured footer: 63; construction-linked measured rows: 5; rows without measured construction receipt: 287; per-row full table: `research/axis-a/semantic-coverage-metrics.json`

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
| `arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` | emitter | CHECKED | 0 | 0 | not-recorded |
| `arm.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT` | emitter | CHECKED | 0 | 0 | not-recorded |
| `arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT` | emitter | CHECKED | 0 | 0 | not-recorded |
| `arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT` | emitter | CHECKED | 0 | 0 | not-recorded |
| `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT` | templated | CHECKED | 2 | 2 | development-exposed |
| `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` | emitter | CHECKED | 0 | 0 | not-recorded |
| `x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT` | emitter | CHECKED | 0 | 0 | not-recorded |
| `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT` | emitter | CHECKED | 0 | 0 | not-recorded |
| `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT` | emitter | CHECKED | 0 | 0 | not-recorded |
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
| `research/axis-a/answer-self-containment.json` | `fdf3adaaf6759dff754bca6fe9bebd98024beb4bf4696d9fa19c5b5438fbfe2f` | 201507 | answer-self-containment |
| `research/axis-a/clean-provenance-status.json` | `804f1a8aa8b4df3fd8dca95b6ec9a81372945b863bdcf24efcfe23b18db857f1` | 52305 | clean-provenance-status |
| `research/axis-a/construction-records/arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT.construction.json` | `880080b3750eb4544a88369402f2dfe846399462f0592531e1ef1b387debab00` | 10843 | construction-record |
| `research/axis-a/construction-records/arm.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT.construction.json` | `d1c452cbae1e2f795c18e961c7d20456c7d777e187b9b9b26607b17729019a57` | 10843 | construction-record |
| `research/axis-a/construction-records/arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT.construction.json` | `a49477751cfe04cdd5a3914106abeeffa73c1b848348c05220378bfab04d29fc` | 10843 | construction-record |
| `research/axis-a/construction-records/arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT.construction.json` | `b4f0ca0aae9d0c7818134f9424d2380a768538a244c495f4a15c7d6b2da78678` | 9188 | construction-record |
| `research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json` | `7a1c9bf437e154d06f82840bdbc4289900c71986fa54d45cca3a179209a5522a` | 38064 | construction-record |
| `research/axis-a/construction-records/x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT.construction.json` | `0cd10977afecd4d83438629c2fde53d1eb0fd2ed4c3fc8a22f68767ae47a4b8f` | 6439 | construction-record |
| `research/axis-a/construction-records/x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT.construction.json` | `c3c950afe00749acf5f1cb5592e1c12ac1bf386dc08de736e34391054daeb7da` | 6483 | construction-record |
| `research/axis-a/construction-records/x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT.construction.json` | `891383801f2fd0e760c63b785571379c973eb31a31d1e1a3d83881ec8a4d23e1` | 6483 | construction-record |
| `research/axis-a/construction-records/x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT.construction.json` | `1be2c929d6e7ee5b69cd2556b8d3c0e60f5c3be0fb8d01c978ecda8f309d62e4` | 6483 | construction-record |
| `research/axis-a/construction-records/x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT.construction.json` | `656bb6e8713f561d25d5a1fbaed2d66902a78ecd8bf27a286397506e3aee571c` | 21377 | construction-record |
| `research/axis-a/construction-records/x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT.construction.json` | `e2926af4871f5dc1d80fb160f87aa45c9397f858702cce3f086203eb9c0a4385` | 26438 | construction-record |
| `research/axis-a/construction-records/x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT.construction.json` | `8b953472d037c4477f8950e15503ac812c8bff78b9705b53ea552c9573af58e2` | 26526 | construction-record |
| `research/axis-a/construction-records/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json` | `a9dfa104f9d18de97e01e504dd2a96bb0029119f4b698e2cd85dfc030c813bc8` | 21578 | construction-record |
| `research/axis-a/construction-records/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json` | `bcbf8291c41c29c39f040948e7f2b2d29aab41f0c85b7987e9ed615743ca5963` | 21666 | construction-record |
| `research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json` | `2998e3d97ed6f8ac19f5c53ba74d3f3c801907d46072414021b3485dccbb355f` | 49976 | construction-record |
| `research/axis-a/construction-records/x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT.construction.json` | `5ebc5eaa6a335afc19690cb76271236560368459297936073cd984a7e47a8ab8` | 10611 | construction-record |
| `research/axis-a/construction-records/x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT.construction.json` | `7641dd7cb6dff5669b1a18677d9a129530c8467570b6ad7b2ba55a2a84a762ee` | 6461 | construction-record |
| `research/axis-a/construction-records/x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT.construction.json` | `077a0a3b3d2f21dc4e41342a3bd834983f5def3e726414c5ce58ca0ec9c8d513` | 6505 | construction-record |
| `research/axis-a/construction-records/x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.construction.json` | `ae11a29cea05b62c0a3e0a0c5525e6450c5eb5a15bcd71ba1ac72ab457a28367` | 6461 | construction-record |
| `research/axis-a/construction-records/x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT.construction.json` | `926c9be369af8b3f4d82004c1200b33c4a412dc2c12d762c6bfe2f92660361b4` | 6505 | construction-record |
| `research/axis-a/coverage-summary.json` | `6e71bccfb7d1c780598b7e1eeefb50ba24a0e40c4ccd9af7612bbeeb07cecdc4` | 4198 | coverage-summary |
| `research/axis-a/coverage.csv` | `18d4e91e7bb8d131552cb9961a85e71071f55a6ea07e9a88708f43703fa9c1c9` | 111377 | coverage-ledger |
| `research/axis-a/marginal-cost.json` | `4c320a0535ac134eb1f0a8ee71ed6c89a6be3a228a647f4b4eced34591bd9859` | 543553 | marginal-cost |
| `research/axis-a/observations/*/observation.json` | `d2c24d8040ea387908e5284747d92eef7b9709e280374c41dae6e7cb663bfd42` | 3496954 | bound-observation-verdicts |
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
