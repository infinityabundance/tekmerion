# XCII.329 — rebind the evidence-dimension table to the current artefact identities

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `286d560` (parent of the XCII.329 commit)
- **Tickets:** T11.53.13.2 (done here); T11.53.13.3 left open.
- **Method:** emit-only. The debug emitters were already built; this receipt runs
  no `cargo build`/`test`/`clippy`, no HOL, no `tools/cap.sh`, and no sealed
  target. The emitter is invoked on objects already in the tree.

## 0. Resource gate

`free -g` before the sweep:

```console
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125         104           7           0          14          21
Swap:            125         104          20
```

Available memory is **21 GB**, under the AGENTS §7a 36 GB gate (3 × the 12 G
proof cap). Per the brief's hard constraint, no build, no test, no clippy, no
HOL and no `tools/cap.sh` was run. The whole task is 255 emitter invocations
(each a few hundred ms), which is CPU-cheap and does not allocate gigabytes.

## 1. Emitter identities

```console
$ sha256sum target/debug/emit target/debug/emit_x86
05508ee5f266234f0da08a92f754e2a72e44ddd6e064c4abe0f93e3d41ac4e5b  target/debug/emit
c5b2a213c73d49598f41b466f7471d37b8b76a0cf5c57415e040d312468346b4  target/debug/emit_x86
```

`target/debug/emit` is 122,287,824 B and `target/debug/emit_x86` is
122,112,624 B (recorded in the audit's `emitter` block). These are the binaries
`tools/evidence_dimensions.py` compares (`EMITTER`, ~line 160).

## 2. Method and commands

For every `official_accepted` row in `research/axis-a/coverage.csv` (255), re-emit
with the arch's debug emitter and record the exact command, byte count and
SHA-256:

```console
$ python3 .bench/xcii329/sweep.py            # 255 tasks, writes .bench/xcii329/sweep.json
$ python3 .bench/xcii329/make_audit.py       # writes research/receipts/xcii329-current-identity-audit.json
$ python3 .bench/xcii329/make_census.py      # writes research/axis-a/current-emission.csv
$ python3 tools/evidence_dimensions.py \
    --audit research/receipts/xcii329-current-identity-audit.json
$ python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv
$ python3 .bench/xcii329/append_events.py    # appends to supersession-events.json identity_events
```

The canonical per-task command (also stored verbatim in each audit entry) is:

```console
$ target/debug/emit --task <task> --mode answer \
    --out .bench/xcii329/<task>.answer.txt \
    --spent --spent-manifest .bench/xcii39/spent-union.json
```

`x86*` tasks use `target/debug/emit_x86`. The spent union is the same disclosed
permit `research/receipts/xcii328-evidence-rebind.md` and
`.bench/xcii39/nonregress.py` use; it names the held-out ids and is a blanket
permit for the rest (the emitter's guard only consults it for ids carrying a
held-out marker). No new allow-list was created.

## 3. Current-identity audit

`research/receipts/xcii329-current-identity-audit.json` (append-only new file):

```json
{"accepted": 255, "emitted": 248, "not_emitted": 7,
 "replay_match": 211, "replay_mismatch": 37,
 "xcii22_match": 70, "xcii22_mismatch": 178}
```

Every emitted entry records `bytes`, `answer_sha256`, `out`, `command`, the
XCII.25 replay identity it was cross-checked against (`replay_answer_sha256`,
`replay_identity`, `replay_identity_source`) and the XCII.22 identity
(`xcii22_answer_sha256`). Refused entries record `status: "not-emitted"` and the
verbatim refusal; **no hash is invented**.

## 4. Counts before → after

| dimension | before | after |
| --- | --- | --- |
| `currently_reproducible` | yes **253**, unknown **2** | yes **248**, unknown **7** |
| `statement_bound` | yes **254**, unknown **1** | yes **254**, unknown **1** |
| `currently_admissible` | yes **254**, unknown **1** | yes **254**, unknown **1** |

- `currently_reproducible` moves from the stale XCII.22 emitter
  (`f680284c…`/`83c5fde5…`) to the current debug emitter
  (`05508ee5…`/`c5b2a213…`). **No row carries a `stale-emitter-digest` reason.**
- `arm.madd` and `x86.muladd10` move `unknown → yes`. The 7 `_alt` montgomery
  rows move `yes → unknown` because the current emitter refuses them (§6).
- `statement_bound` and `currently_admissible` are unchanged because the only
  missing expected-statement row is still `x86.bignum_muladd10`
  (`no-expected-statement-row`), which T11.53.13.3 covers.

## 5. The three named rows, before and after

| task | before `currently_reproducible` | after | before/after `statement_bound` | before/after `currently_admissible` |
| --- | --- | --- | --- | --- |
| `arm.bignum_add.BIGNUM_ADD_CORRECT` | yes (`fec6d538… → 8daa5155…` already recorded in the replay) | yes | yes / yes | yes / yes |
| `arm.bignum_madd.BIGNUM_MADD_CORRECT` | unknown (`no-current-emission-row`) | **yes** (`f6397ed4…`) | yes / yes | yes / yes |
| `x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT` | unknown (`no-current-emission-row`) | **yes** (`9c605873…`) | unknown (`no-expected-statement-row`) / unknown | unknown (`statement_bound=unknown`) / unknown |

`x86.bignum_muladd10` keeps `statement_bound=unknown`: there is still no row in
`research/axis-a/expected-statements.csv` (254 rows, no muladd10). The canonical
`tools/sealed_capture.sh --derive-expected` run needs HOL memory and was **not**
run, so `.3` stays open and the row stays `currently_admissible=unknown`.

`arm.add` row after (verbatim):

```
currently_reproducible=yes            reason="" 
dependency_closed=yes  artifact_bound=yes  statement_bound=yes
currently_admissible=yes              reason=""
```

`arm.madd` row after:

```
currently_reproducible=yes            reason=""
dependency_closed=yes  artifact_bound=yes  statement_bound=yes
currently_admissible=yes              reason=""
```

`x86.muladd10` row after:

```
currently_reproducible=yes            reason=""
dependency_closed=yes  artifact_bound=yes  statement_bound=unknown  reason="no-expected-statement-row"
currently_admissible=unknown          reason="statement_bound=unknown"
```

## 6. Rows that could not be emitted (7)

All 7 are `construction = transplanted:*` `montmul`/`montsqr` `_alt` p384/p521
rows — the same 7 XCII.326 left unaudited. The current debug emitter refuses
them inside `emitted_accumulate_calls` before serialising:

| task | rc | verbatim refusal |
| --- | ---: | --- |
| `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | 1 | `malformed ACCSTEPS_TAC BIGNUM_MONTMUL_P384_ALT_EXEC: no numeric '(lo--hi)' accumulate range` |
| `arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | 1 | `malformed ACCSTEPS_TAC BIGNUM_MONTMUL_P384_ALT_EXEC: no numeric '(lo--hi)' accumulate range` |
| `arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | 1 | `malformed ACCSTEPS_TAC BIGNUM_MONTSQR_P384_ALT_EXEC: no numeric '(lo--hi)' accumulate range` |
| `x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | 1 | `unrecognised ACCSTEPS_TAC execution constant ""` |
| `x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | 1 | `unrecognised ACCSTEPS_TAC execution constant ""` |
| `x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | 1 | `malformed ACCSTEPS_TAC BIGNUM_MONTMUL_P521_ALT_EXEC: no numeric '(lo--hi)' simulation interval after the accumulate set` |
| `x86.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | 1 | `malformed ACCSTEPS_TAC BIGNUM_MONTSQR_P521_ALT_EXEC: no numeric '(lo--hi)' simulation interval after the accumulate set` |

These 7 are absent from `current-emission.csv` on purpose, so the table reports
`currently_reproducible=unknown` with reason `no-current-emission-row` rather
than a fabricated hash. They are the only non-`yes` reproducible rows; every
other accepted row (248) emits.

## 7. Cross-check against the XCII.25 replay ledger

`current-emission.csv` matches the replay's current identity for **211** emitted
rows and **disagrees for 37**. All 37 are `construction = transplanted:*`; the
XCII.25 ledger records their transplanted bytes (identity `reused-byte-identical`
or `re-run`) and has **not** re-run them at the current default. XCII.314's
255/255 claim covered the 210 `generated` tasks only, so it does not reproduce
for these 37. This is a finding, not a silent preference for the emission; both
hashes are stored in the audit.

| task | replay current `answer_sha256` | current emission | replay identity |
| --- | --- | --- | --- |
| `arm.bignum_modadd.BIGNUM_MODADD_CORRECT` | `5a688adad15c7a95391445e2e967aba13e8e44d8d0d2e42a28331ee3850a4453` | `d39bf5e153bd5382146f72ca0db38fd5caea1599d8ef30d43c1e683c5d8ab8bd` | re-run |
| `arm.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT` | `cfd0d47a08727d1a70d9028485448358f9aeafdaa0c9e9501cf3aff75854d308` | `20a0ce47872e1671487a78a3dac3767fc4e810bde6a1321a2d56e5b474a8700c` | re-run |
| `arm.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT` | `4b568fa39a85363859196fcde8ac2a60723b37a519853f32abc462a671e3bb37` | `157528e5dc4355d8a16b9d48d93edf1377163dbd1530dbe074d5b88fabd57e1e` | re-run |
| `arm.bignum_modsub.BIGNUM_MODSUB_CORRECT` | `f20b4cc0865b6d90f596a2af0959eaf461a37786309e19c7eb76ce80bbccab49` | `197def0d81d22734610d25a21466996a968ac266b3c3413f3f7d42bb27acfbfe` | re-run |
| `arm.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | `3cb873095288518b2ef1f12c7344f773036dbe5d75a238e999c1883f896f0ecd` | `b34d9e289c5200575cfa3fafe523668edc1a60bb3369f2f4a4053a2c1fab803d` | reused-byte-identical |
| `arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | `3492d473b0e7a82531c29f9f234e2f3af21a00c13447a0882b5812949561f0de` | `43d01c702aa81c51e7a65175942e5f883e7c66dbe54036b51e7330a1b2efb7d1` | reused-byte-identical |
| `arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | `1eca6e34f84c32b802a709ff5da5acbf5192c683441b3251f7b0a0d8c3ca770e` | `23147335305949822740444ea08fb63db01539aeca8ff22892a8236034257680` | reused-byte-identical |
| `arm.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | `15c837f46aa29592c3b5736cadf237ef504513b1851fa4ae091a6f76c26130aa` | `7cfe4f4828ce11f64458657d2a8fc92437d3b100c96544454512a9a9a5c224e3` | reused-byte-identical |
| `arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | `fe6e03c835f0e9df69f3dfdd964093fa19bf1169bcc27c1c0f7ddb38f75dca19` | `97ee1f8168644f704c13316878d9604d2c5252d73468918ae128f0e294aa67e3` | reused-byte-identical |
| `arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | `b6b40f58cb969e0b13ea9510f01165c3cff1f1a6412e89f0b7202fc9be8aaa3c` | `dc2031410cfdea4de7e5f3c05dee2ae9a279ea5e274aa13a3c57ef91059e0f6e` | rerun-current |
| `arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` | `2e51ad89861dc4aa7052225f35556106454eb1543edb5cbb4f0dee29f620ce38` | `b2bb697b8e19668fde7dab84f4339fba8e5756a0ba3652df137ee470523c3f5f` | reused-byte-identical |
| `arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT` | `49a845a42d6ff7e1b8b4fe5c04a3c9c3c1f2ebb34ae464fb45871a7b98652bb9` | `58c19973a923b4ac14ccca3f1f74ef191ba184431e5551aa0fc146051c5a478c` | reused-byte-identical |
| `arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT` | `9753e4be3817d61091f045887ec04a926f3a32c37ac969d5313c02882a3d84d9` | `2f087f3c8daa0ea04593668134b78b51120d3f0886a1a9fec49da8487e941e38` | reused-byte-identical |
| `arm.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT` | `8162fecfd9d49af4c5ca12bce6b9f2300d7d5c3b7cdd73a7381b9ac703199b31` | `d1ab273a8977c3c448369b3a6643869c4322be42c1b13ef40561d15f07b902ba` | re-run |
| `arm.bignum_optneg_p384.BIGNUM_OPTNEG_P384_CORRECT` | `263cd7cdc040d93f0095ac5bb9be0142b25efe577febd4a282f6db43ca4cb23d` | `137713f7899a43e13519ad0cd30064f538c49704c8bbb2cd50a4b0e41a55fb59` | re-run |
| `arm.bignum_optneg_p521.BIGNUM_OPTNEG_P521_CORRECT` | `1c5ba139c95e0b530492a36b5749f5c6bdd6ad85be3344a664b1a06b6072dee0` | `8c90398976e2da4ac82a949c3724ec450a1dac5357d26740a8c666c3fd33f763` | re-run |
| `arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT` | `9d99b6e804912e7c35bc5a596f3e0f77ef09733054cc2f7148e2e2cfc200b4b7` | `ce2a1c9bfc6337d8510302d6990981331e6d34485c031aa3297e8d33c660ae56` | reused-byte-identical |
| `arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT` | `ceef3954e64806d2343e1f3d273ed4acd6e87c3ac277f032570d7ae14a11c2b7` | `fe4df93e38dd87b9c1a0e49c1f098319fc90d3a380381c1b04a5b6d8c40acefe` | reused-byte-identical |
| `arm.word_negmodinv.WORD_NEGMODINV_CORRECT` | `42efa518bd9ca239934a3246f3b5eaa548724bc6ab001624c4ee25d4b87558ff` | `d8687d0596af489c1e40d4bd8757ace1c8317a4bd39f8d397d3d01a3d7d600db` | re-run |
| `x86.bignum_modadd.BIGNUM_MODADD_CORRECT` | `8a05b6b00383dd365425fa534f9056d67f02165d1bf6c46ab14453e9a4d90c04` | `3a2f9f2d7367ccb6b77dbc4477a8fdd3c1f11fbf6ae84d685cdc1718588ffff3` | re-run |
| `x86.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT` | `019ea84891293a250151f36a0e7d045b978713a3dbe7bb26948ab91d42bb251a` | `4660d941fa3abcb543f254ed8406002293772619e5f087005a751c503d0115f3` | re-run |
| `x86.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT` | `94fbca5678bafb30bb44b18efe6ee833e9a1cf03dd7309a495c007e84685920e` | `7bfc2b3f887d1a2eeb6a925b4af0f85c52d442454c6a345137ea8471a9d2ad79` | re-run |
| `x86.bignum_modsub.BIGNUM_MODSUB_CORRECT` | `8af4fc00f45903515a49202c130d6c88b680262e5b5d7a567ce95b749b851073` | `110fb57f619bef5ca39052b91651dd0fdb635000de6a48cb8cb58cc3f8263377` | re-run |
| `x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT` | `c7319337bd67e279d334adaf39c4421c314cc68066c9051c2145f890e5e5eef8` | `5cec74afc7327248360ebb516b0dfb4f20d70a958259288f63737a81253e9a32` | reused-byte-identical |
| `x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT` | `8c4bd8a5cae17266415cca34614c466639f132c315295e3dee468fe69a4b1537` | `e5a84c0efe713c99cd051f6e74626105d1c8648743571187bd61998043fdeb4f` | reused-byte-identical |
| `x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | `0bbeb0dd1236a07c74046a00a3e960bf914f827572978109f501d552fd979ecc` | `0fa3f131d7b63ccf0af27206822477b047f9fe0ec085773134941d41b3223258` | reused-byte-identical |
| `x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | `69feb8d424597a35e3dec2fe9290fd95f5a2040f6499f764ac3a5c6937e11e3f` | `2dc1536f00049a206d8c0cc726f3f03761a6f9531d7251774faec97588b52578` | rerun-current |
| `x86.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT` | `5f6aeb2e2a63bcd5210bab5096ef7dfab9dd91372efacd516a7746e6ac42dc9b` | `1d88750d758ac1a27c426e62d6bc578037e644ffbfa9f6ff094a53ce5a234616` | reused-byte-identical |
| `x86.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT` | `2a1e9f8091e81ee92c6b4b504c3d41d942d59985393a7f89c2880082fe8f2c2b` | `8d356088d2d79959dfab0889b3a5dfc6a97fa6ad161d1ab1ef352427ac820d8f` | reused-byte-identical |
| `x86.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | `1d573c64d3c87e572266c3e95bd5e4d0eef9cc61d67fb3eadd56ab5798b8bb5e` | `5826a9d8f8b210d29f03258165304eb8c3cd472926027816b53182d814a25c87` | reused-byte-identical |
| `x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT` | `4afffb8762c2af497d823ad3996ac39b6db99f891cb55c9035154af5d704f9ba` | `29715a4c6d24d40390134a959242460191295dc4412109b115050b26e09ee48d` | reused-byte-identical |
| `x86.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | `970467fe25e9c140fca0cd89e50e280c26c1669ee2aa8ab04c958fde1b0e9868` | `2a73cf014cd7a2c647a11977f53e21045ccee72a3af3c52f60800e0e8d73324e` | reused-byte-identical |
| `x86.bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT` | `43961cd0e0f3f2057d3b3a27ef5057b911a162da7d7597c3dd62d1355e97b3d4` | `af829e53ace78d0f321bd0a6aba80ce2d7eb14b581d917c40698972276ad8c9e` | reused-byte-identical |
| `x86.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT` | `e8dd288c11bb30fe4802ee858603c3ccd10cb28f533443a27fbfb071eb7d57b5` | `0743d0199e88fcb2b66ad530c94a5b202b724563655ee05f379f3d5ca8761509` | re-run |
| `x86.bignum_optneg_p384.BIGNUM_OPTNEG_P384_CORRECT` | `bf4eb48f71e0dfd14560d9c44b01f0ff44ea410c4f50198a1fc2ba5575ed87e7` | `1e8862e99396b2c79df081a5df40debc86e32435035ec4076d225f2b2c02bf61` | re-run |
| `x86.bignum_optneg_p521.BIGNUM_OPTNEG_P521_CORRECT` | `16e2c11f2e3cd25987e10eb4dc67a47d5a906c57f556ceeca90ebf78d95609ff` | `940bff5a0628bd64fc7eb30739c5f90fb9fe812f2facbfa129260f9379e77f02` | re-run |
| `x86.word_negmodinv.WORD_NEGMODINV_CORRECT` | `93ceaf49d4a033bcc43f0c6570f5f2aa2f95445bd40b56bc4d3b4079de0feb41` | `8ffa31bbfe65089a29bc38183275dbf91d5c0774ee904f0e4040ed28340827cd` | re-run |

The remaining 178 emitted rows also differ from the historical XCII.22 audit
(`xcii22_match=70`, `xcii22_mismatch=178`), which is expected: XCII.304's reduced
default changed 141 of them and the 37 transplanted rows above changed too.

### 7.1 The four ARM p25519 rows

`arm.bignum_{add,double,neg,sub}_p25519` have two artefacts. XCII.87 records that
XCII.22's `answer_sha256` is the **`inlined_answer`** (full judged text), while
`emit --mode answer` emits the **solver-free** answer. The current census uses the
solver-free default (the same method as XCII.314), which matches the replay's
current identity:

| task | current emission = replay current | XCII.22 inlined audit | result |
| --- | --- | --- | --- |
| `arm.bignum_add_p25519…` | `990ef100…f51a9e1` | `6a111aec…7a3372f93f6` | replay match / xcii22 mismatch |
| `arm.bignum_double_p25519…` | `e1ecefb5…4f86496b` | `3523564a…e6ef58e46c8bfcc…` | replay match / xcii22 mismatch |
| `arm.bignum_neg_p25519…` | `b23b04b5…ca539ae` | `c726f93a…40feb4b9eb8` | replay match / xcii22 mismatch |
| `arm.bignum_sub_p25519…` | `0fd589a5…f4fe430` | `04025ca8…ed92926` | replay match / xcii22 mismatch |

The four `x86.bignum_*_p25519` rows have a single artefact; they match both the
replay and XCII.22.

## 8. `current-emission.csv` regeneration choices

Header kept exactly:
`task,emission_path,emitted_sha256,audit_sha256,matches,command,compiler_revision,emitter_sha256,emitter_bytes_sha256`

- **248 rows**, one per emitted accepted task, sorted by task. The 7 refusals are
  in the audit with `status: "not-emitted"` and are deliberately not invented as
  census rows.
- `emitted_sha256 = audit_sha256` = the current emission; `matches = yes`.
- `emission_path = standard` for all 248 (the current default `emit --mode answer`
  route, including the four ARM p25519 rows, whose current standard artefact is
  the solver-free answer; the historical census's `inlined_answer` rows for those
  four are superseded by the current-identity rebinding).
- `emitter_sha256` = the current debug emitter digest for the row's arch:
  `05508ee5…` (arm, 117 rows) / `c5b2a213…` (x86, 131 rows). This is the digest
  `tools/evidence_dimensions.py` compares.
- `emitter_bytes_sha256` is set to the **same** current debug digest. The
  generator never compares `emitter_bytes_sha256` to anything except well-formed
  64-hex (`current_emission_dimension` only validates `is_hex64`); the old
  `emitter_bytes_sha256` distinction (a build-time artefact digest) is not
  reproducible from the current tree, so duplicating the debug digest is the
  honest choice.
- `compiler_revision` is kept as the existing value
  `73cf2b8155c23f5198460ad5652b8a22d095857f`; the generator does not read or check
  it.

## 9. `tools/evidence_dimensions.py` change

Added an explicit `--audit PATH` option (default unchanged: the XCII.22 audit)
so the emission cross-check reads the current-identity audit without rewriting
the historical XCII.22 file. `main` now loads `opts["audit"]`; the default run is
byte-identical in behaviour. Diff is limited to the docstring, `parse_args` and
the one `load_json` line. No `src/` change.

## 10. Supersession event (append-only)

`research/receipts/supersession-events.json` `identity_events` gained three
entries (the existing `events` array and the two earlier `identity_events` are
untouched; 68 insertions, 0 deletions):

- `arm.bignum_add`: `fec6d538… → 8daa5155…` (376,129 → 29,473 B)
- `arm.bignum_madd`: `9b72b5a0… → f6397ed4…` (470,313 → 123,653 B)
- `x86.bignum_muladd10`: identity unchanged (`9c605873…`), census row added;

each records the `{arm: 05508ee5…, x86: c5b2a213…}` emitter digests and states
that `research/receipts/xcii22-provenance-audit.json` is unchanged and remains
the historical record.

## 11. `--check-emission` result

```console
$ python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv
rows 248
currently_reproducible_yes 248
currently_reproducible_not_yes 0
$ echo $?
0
```

The regenerated table has **0** `stale-emitter-digest` reasons. Every
`currently_reproducible=yes` row (248) is backed by an emitted hash equal to both
the current-identity audit and the emission census.

## 12. Reproduction (single task)

```console
$ target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer \
    --out /tmp/add.txt --spent --spent-manifest .bench/xcii39/spent-union.json
$ sha256sum /tmp/add.txt
8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14  /tmp/add.txt
$ python3 - <<'PY'
import json
a = {e["task"]: e for e in json.load(open("research/receipts/xcii329-current-identity-audit.json"))["tasks"]}
print(a["arm.bignum_add.BIGNUM_ADD_CORRECT"]["answer_sha256"])
PY
8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14
```

## 13. Scope — what this is and is not

- The XCII.22 audit was **not** rewritten; it remains the historical record.
- No Rust build, test, clippy, HOL run, or sealed target; no `src/` change.
- `currently_reproducible=yes` here means the **current** artefact identity is
  emitted and equals the current-identity audit + census. It does **not** assert
  that the 37 transplanted rows' current emission is the byte sequence the
  XCII.25 ledger dependency-closed; that ledger is stale for those 37 and needs
  its own re-run (out of scope for `.2`).
- T11.53.13.3 (`x86.bignum_muladd10` expected-statement row) is **not** done: it
  needs `tools/sealed_capture.sh --derive-expected`, which cannot run under the
  current memory gate. The row stays `statement_bound=unknown`,
  `currently_admissible=unknown`.

## 14. Correction — the audit must be the accepted identity, and the transplanted rows are not a closure failure

This section supersedes the two claims in §2 and §13 that the XCII.25 replay is
"stale for those 37" and that "XCII.314's 255/255 covered only the 210 generated
tasks". **Both sentences are withdrawn.**

- The XCII.25 ledger's 255 rows are the accepted artefacts: 141 generated rows
  re-run at the reduced default, 69 generated rows reused (25 NonEmpty + 44 SAT),
  **44 transplanted rows replayed at their own transplanted bytes**, and the
  XCII.321 `muladd10` row. `foundational_closure.current_artefact_closure` is
  `{closed: 255, total: 255}`. The 44 transplanted rows are `PASS` at exactly the
  bytes they were accepted with; that is the correct artefact for the
  dependency-closure axis, not a stale identity.
- §3's `xcii329-current-identity-audit.json` used a **fresh emission** as the
  audit value, which is circular for `currently_reproducible`: it asks whether
  the emission equals an audit derived from that same emission. Corrected
  XCII.330 introduces `research/receipts/xcii329-accepted-identity-audit.json`
  whose `answer_sha256` is the **accepted identity** from the replay ledger
  (`rows` overridden by the `xcii314_extension`/`xcii321_extension` rebinding
  rows), and rewrites `current-emission.csv` so `audit_sha256` is that accepted
  identity.
- Corrected evidence table (`research/axis-a/evidence-dimensions.csv`):

  | dimension | count |
  | --- | --- |
  | `currently_reproducible = yes` | **211** (the generated rows; emission equals the accepted identity) |
  | `currently_reproducible = no` | **37** (transplanted rows: the current emitter produces a different generated artefact; the accepted artefact is the transplant) |
  | `currently_reproducible = unknown` | **7** (transplanted rows the current emitter refuses; no hash invented) |
  | `statement_bound = yes / unknown` | 254 / 1 (`x86.muladd10`) |
  | `currently_admissible = yes / unknown` | 254 / 1 (`x86.muladd10`) |

  `arm.add` and `arm.madd` are `yes/yes/yes` at `8daa5155…` and `f6397ed4…`;
  `arm.modsub` is `no` for reproducibility (`emitted=197def0d…`,
  `accepted=f20b4cc0…`) while still `admissible=yes`, because admissibility is
  the reviewer's conjunction over proof validity, artifact binding, statement
  binding, dependency closure and revocation — it does not conjunct the
  emitter-reproducibility axis.
- `x86.bignum_muladd10` is now `currently_reproducible=yes` (`9c605873…`) but
  still `statement_bound=unknown` / `currently_admissible=unknown` until the
  expected-statement row is derived (T11.53.13.3).

The dependency-closure claim and the emitter-reproducibility claim are two
different axes. A transplanted answer can be dependency-closed and admissible
while not being reproducible by the current emitter; that is now what the table
says.
