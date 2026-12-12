# XCII.523 — Evidence source-identity refresh after `src/tools/emit.rs` change at HEAD `e6d8c9d`

Date: 2026-12-12  
Repository: `/mnt/1tb_kingston/Tekmerion`  
Branch: `staging` (not switched)  
HEAD: `e6d8c9d` = `e6d8c9d9d46de713a954f2a1039c89f8e2698583`  
Scope: T11.90.1/T11.90.2 residual — evidence source-identity refresh.
The orchestrator owns the commit and the push; this record was produced before either.

## Preconditions / resource record

- `free -g` before the run: total 125, used 77, free 32, buff/cache 16, **available 47–48**; swap 94/125 used.
  The 8 G cap ×3 = 24 G; available ≥ 24 G, so the run was permitted under AGENTS §7a.
- Project volume: **73 G** available (≥ 3 G).
- `/tmp/accepted.txt` was present (256 lines). It was checked against the `task` column of
  `research/axis-a/current-emission.csv`: **same set, same order** (first `arm.bignum_add.BIGNUM_ADD_CORRECT`,
  last `x86.word_popcount.WORD_POPCOUNT_CORRECT`). No reconstruction was needed.
- Baseline working tree before any change: only ` M TODO.md` (pre-existing; not touched by this task).

## Source identity: before vs after

- Recorded in the HEAD census (all 256 rows): `aecfd12786df3ee03024e1e3321d59126ca339b1226a2a4e34f24cc1af7541fc`
- Freshly measured at HEAD `e6d8c9d`: `f384396c9c05228d377f1acac9af1b1934b11bfcfba5dd207cbd4528c7b964d4`
- The change is a **source identity** change only (`src/tools/emit.rs` at HEAD), not an answer change.

## Step 1 — release build (through `tools/cap.sh`)

Command: `tools/cap.sh --timeout 1800 8G -- cargo build --release --offline --bin emit --bin emit_x86`

```
Compiling tekmerion v0.5.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized] target(s) in 19.58s
cap.sh: group=2719981 rc=0 sampled_group_peak_rss_kb=2342492 max_process_vmhwm_kb=2319284
```

## Step 2 — debug build (through `tools/cap.sh`)

Command: `tools/cap.sh --timeout 1800 8G -- cargo build --offline --bin emit --bin emit_x86`

The census executes `target/debug/emit` and `target/debug/emit_x86` (`EMITTER` map), so this debug build is
the one the census consumes.

```
Compiling tekmerion v0.5.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.27s
cap.sh: group=2720687 rc=0 sampled_group_peak_rss_kb=630980 max_process_vmhwm_kb=454836
```

## Step 3 — emission census over all 256 accepted tasks

Command: `tools/cap.sh --timeout 1800 8G -- python3 tools/emission_census.py --tasks-file /tmp/accepted.txt --audit research/receipts/xcii478-current-identity-audit.json`

```
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/current-emission.csv rows=256
compiler_revision e6d8c9d9d46de713a954f2a1039c89f8e2698583
emitter_source_sha256 f384396c9c05228d377f1acac9af1b1934b11bfcfba5dd207cbd4528c7b964d4
cap.sh: group=2720807 rc=0 sampled_group_peak_rss_kb=216072 max_process_vmhwm_kb=190440
```

Post-census invariant check (`emitter_source_sha256` and `matches` distribution):

```
rows 256
distinct_source_identities 1
   256 f384396c9c05228d377f1acac9af1b1934b11bfcfba5dd207cbd4528c7b964d4
matches {'yes': 210, 'no': 46}
```

## Step 4 — full fold

Command: `tools/cap.sh --timeout 1800 8G -- python3 tools/evidence_dimensions.py --audit research/receipts/xcii478-current-identity-audit.json --bound-observations research/axis-a/observations --out research/axis-a/evidence-dimensions.csv --evidence-keys-out /tmp/xcii523-evidence-keys.csv`

`--evidence-keys-out` was redirected to `/tmp` so `research/axis-a/evidence-keys.csv` stayed byte-unchanged.

```
wrote research/axis-a/evidence-dimensions.csv
wrote /tmp/xcii523-evidence-keys.csv
rows 256
observation_denominator 223 admitted, 34 refused, of 256 (historical 223/255)
current_emission_rows 256
policy_differences 0 rows 0 negative-preservation
construction_records 1 invalid 0
historically_accepted: yes=256 no=0 unknown=0
valid_proof: yes=256 no=0 unknown=0
currently_reproducible: yes=210 no=46 unknown=0
dependency_closed: yes=256 no=0 unknown=0
artifact_bound: yes=256 no=0 unknown=0
independently_constructed: yes=0 no=45 unknown=211
statement_bound: yes=256 no=0 unknown=0
revoked: yes=0 no=256 unknown=0
currently_admissible: yes=256 no=0 unknown=0
evidence_key: available=223 unavailable=33
proof_key: available=223 unavailable=33
construction_key: available=223 unavailable=33
observation_key: available=223 unavailable=33
collection_key: unknown reason=unavailable-observation-key n=256 type=ordered-log
evidence_key_admitted 223 refused 33
inventory_policy undeclared
statement_unknown 0: -
certificate_unavailable 15 transplanted 44 sets_equal=False subset_of_transplanted=True
bound_observations: used=223 unavailable=0 current_artifact_superseded=31
freeze_authenticity: no
  freeze engine_binaries target/release/emit: no digest-mismatch:recorded=1c6bb2ec49b0ab6adee6c189b5bec19768df6f59385201f2ce42b936512be134:actual=6151a664b3b63f0a9a2e16fb4b9ee7a372d233a3321d26165e75af6f7474d24a
  freeze engine_binaries target/release/emit_x86: no digest-mismatch:recorded=d5377018ff2f91093ddd27abe9cfe7d7de1311b9c83f95dd815000f1af458108:actual=2f074b9a712f26af7f5ec86d2b4d761d91906f555f2b6db7958defd18e58b238
bindings: statement=256/256 executable=256/256 certificate=241/256 semantics=256/256 dependencies=256/256 target_manifest=256/256 kernel=223/256 engine=223/256 configuration=223/256 ledger=256/256 observation=256/256 transcript=223/256 verdict=256/256
cap.sh: group=2736658 rc=0 sampled_group_peak_rss_kb=66200 max_process_vmhwm_kb=67740
```

Raw note: `freeze_authenticity: no` is because step 1 rebuilt the `target/release/emit` and
`target/release/emit_x86` binaries, whose bytes now differ from the frozen release digests. It did
not fail the fold (`rc=0`); the debug emitters the census uses are reported separately below.

## Step 5 — `--check-emission`

Command: `python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv`

```
emitter_source_sha256 f384396c9c05228d377f1acac9af1b1934b11bfcfba5dd207cbd4528c7b964d4
emitter_binary_sha256 arm=b373f54c53a8c635c36ad6025d3d999974fd202f66160f81f1540741b67bdfb7
emitter_binary_sha256 x86=988c4d833b3233c86f3720b3790d499ef654352b8cf013ee74421deb86a5f502
rows 256
currently_reproducible_yes 210
currently_reproducible_not_yes 46
rc=1
```

`rc=1` is expected: the check exits non-zero because `currently_reproducible_not_yes > 0`.
Reason tally over the not-yes lines:

```
--- not-yes lines ---
46
--- reason classes ---
     46 reason=current-emission-sha256-mismatch
```

The 46 not-yes rows, verbatim (from the captured `--check-emission` output):

```
  arm.bignum_madd.BIGNUM_MADD_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f:audit=f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05
  arm.bignum_modadd.BIGNUM_MODADD_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=d39bf5e153bd5382146f72ca0db38fd5caea1599d8ef30d43c1e683c5d8ab8bd:audit=5a688adad15c7a95391445e2e967aba13e8e44d8d0d2e42a28331ee3850a4453
  arm.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=20a0ce47872e1671487a78a3dac3767fc4e810bde6a1321a2d56e5b474a8700c:audit=cfd0d47a08727d1a70d9028485448358f9aeafdaa0c9e9501cf3aff75854d308
  arm.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=157528e5dc4355d8a16b9d48d93edf1377163dbd1530dbe074d5b88fabd57e1e:audit=4b568fa39a85363859196fcde8ac2a60723b37a519853f32abc462a671e3bb37
  arm.bignum_modsub.BIGNUM_MODSUB_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=197def0d81d22734610d25a21466996a968ac266b3c3413f3f7d42bb27acfbfe:audit=f20b4cc0865b6d90f596a2af0959eaf461a37786309e19c7eb76ce80bbccab49
  arm.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=b34d9e289c5200575cfa3fafe523668edc1a60bb3369f2f4a4053a2c1fab803d:audit=3cb873095288518b2ef1f12c7344f773036dbe5d75a238e999c1883f896f0ecd
  arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=43d01c702aa81c51e7a65175942e5f883e7c66dbe54036b51e7330a1b2efb7d1:audit=3492d473b0e7a82531c29f9f234e2f3af21a00c13447a0882b5812949561f0de
  arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=cedd63fb37276dc2f3cdb9e31d3d02527a141077a399a6447270eeeefdc71233:audit=5e87da8fc145faf1f95ea9a6668f3b9cd05dfebaa9d779b661f1a88c65d920df
  arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=a0c35c3bebba7eb2a26d32fb6406fa90580608bce47282c71aa37ea2960426cb:audit=8e8c3f890e5386dd78f83ee2a32b72ad7aae2c5ba42a9f15c64cc4dcbd8f8844
  arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=23147335305949822740444ea08fb63db01539aeca8ff22892a8236034257680:audit=1eca6e34f84c32b802a709ff5da5acbf5192c683441b3251f7b0a0d8c3ca770e
  arm.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=7cfe4f4828ce11f64458657d2a8fc92437d3b100c96544454512a9a9a5c224e3:audit=15c837f46aa29592c3b5736cadf237ef504513b1851fa4ae091a6f76c26130aa
  arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=43b39f76d745a531daf11ef3fcc622003e331870f33c83f0b5512e17826a3929:audit=4249ce54bb7936688eeceedde88138d3a095f694dbcdde333f2751a9a51ea0d1
  arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=97ee1f8168644f704c13316878d9604d2c5252d73468918ae128f0e294aa67e3:audit=fe6e03c835f0e9df69f3dfdd964093fa19bf1169bcc27c1c0f7ddb38f75dca19
  arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=dc2031410cfdea4de7e5f3c05dee2ae9a279ea5e274aa13a3c57ef91059e0f6e:audit=b6b40f58cb969e0b13ea9510f01165c3cff1f1a6412e89f0b7202fc9be8aaa3c
  arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=b2bb697b8e19668fde7dab84f4339fba8e5756a0ba3652df137ee470523c3f5f:audit=2e51ad89861dc4aa7052225f35556106454eb1543edb5cbb4f0dee29f620ce38
  arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=58c19973a923b4ac14ccca3f1f74ef191ba184431e5551aa0fc146051c5a478c:audit=49a845a42d6ff7e1b8b4fe5c04a3c9c3c1f2ebb34ae464fb45871a7b98652bb9
  arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=2f087f3c8daa0ea04593668134b78b51120d3f0886a1a9fec49da8487e941e38:audit=9753e4be3817d61091f045887ec04a926f3a32c37ac969d5313c02882a3d84d9
  arm.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=d1ab273a8977c3c448369b3a6643869c4322be42c1b13ef40561d15f07b902ba:audit=8162fecfd9d49af4c5ca12bce6b9f2300d7d5c3b7cdd73a7381b9ac703199b31
  arm.bignum_optneg_p384.BIGNUM_OPTNEG_P384_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=137713f7899a43e13519ad0cd30064f538c49704c8bbb2cd50a4b0e41a55fb59:audit=263cd7cdc040d93f0095ac5bb9be0142b25efe577febd4a282f6db43ca4cb23d
  arm.bignum_optneg_p521.BIGNUM_OPTNEG_P521_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=8c90398976e2da4ac82a949c3724ec450a1dac5357d26740a8c666c3fd33f763:audit=1c5ba139c95e0b530492a36b5749f5c6bdd6ad85be3344a664b1a06b6072dee0
  arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=ce2a1c9bfc6337d8510302d6990981331e6d34485c031aa3297e8d33c660ae56:audit=9d99b6e804912e7c35bc5a596f3e0f77ef09733054cc2f7148e2e2cfc200b4b7
  arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=fe4df93e38dd87b9c1a0e49c1f098319fc90d3a380381c1b04a5b6d8c40acefe:audit=ceef3954e64806d2343e1f3d273ed4acd6e87c3ac277f032570d7ae14a11c2b7
  arm.word_negmodinv.WORD_NEGMODINV_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=d8687d0596af489c1e40d4bd8757ace1c8317a4bd39f8d397d3d01a3d7d600db:audit=42efa518bd9ca239934a3246f3b5eaa548724bc6ab001624c4ee25d4b87558ff
  x86.bignum_madd.BIGNUM_MADD_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927:audit=1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278
  x86.bignum_modadd.BIGNUM_MODADD_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=3a2f9f2d7367ccb6b77dbc4477a8fdd3c1f11fbf6ae84d685cdc1718588ffff3:audit=8a05b6b00383dd365425fa534f9056d67f02165d1bf6c46ab14453e9a4d90c04
  x86.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=4660d941fa3abcb543f254ed8406002293772619e5f087005a751c503d0115f3:audit=019ea84891293a250151f36a0e7d045b978713a3dbe7bb26948ab91d42bb251a
  x86.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=7bfc2b3f887d1a2eeb6a925b4af0f85c52d442454c6a345137ea8471a9d2ad79:audit=94fbca5678bafb30bb44b18efe6ee833e9a1cf03dd7309a495c007e84685920e
  x86.bignum_modsub.BIGNUM_MODSUB_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=110fb57f619bef5ca39052b91651dd0fdb635000de6a48cb8cb58cc3f8263377:audit=8af4fc00f45903515a49202c130d6c88b680262e5b5d7a567ce95b749b851073
  x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=5cec74afc7327248360ebb516b0dfb4f20d70a958259288f63737a81253e9a32:audit=c7319337bd67e279d334adaf39c4421c314cc68066c9051c2145f890e5e5eef8
  x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=ed01a350fc9770aecc7ec8793c183d3f762d396721048c741081632016a0fc0e:audit=ecb8c725a6714e99d7a231b8b5e6dcc6063010af6008922f3d5459c78ef430e2
  x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=70a892a0dd3d279c60d09f8dc20c08881342e5ab9d4eee8aafad7c2ed6215818:audit=213dd82b9bb80c446b0964e761e4461c804da2391b12aedd41fb42b49a1faea7
  x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=e5a84c0efe713c99cd051f6e74626105d1c8648743571187bd61998043fdeb4f:audit=8c4bd8a5cae17266415cca34614c466639f132c315295e3dee468fe69a4b1537
  x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=0fa3f131d7b63ccf0af27206822477b047f9fe0ec085773134941d41b3223258:audit=0bbeb0dd1236a07c74046a00a3e960bf914f827572978109f501d552fd979ecc
  x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=2dc1536f00049a206d8c0cc726f3f03761a6f9531d7251774faec97588b52578:audit=69feb8d424597a35e3dec2fe9290fd95f5a2040f6499f764ac3a5c6937e11e3f
  x86.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=1d88750d758ac1a27c426e62d6bc578037e644ffbfa9f6ff094a53ce5a234616:audit=5f6aeb2e2a63bcd5210bab5096ef7dfab9dd91372efacd516a7746e6ac42dc9b
  x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=a6e6b835314a7a89b15054a273955d145a13d7f0921ccfa5be2b4e70e47e0971:audit=5d5eb109317d95fd65e268ae05ca944e4c2da98bf9f390be1f8a7b64b5b8d068
  x86.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=8d356088d2d79959dfab0889b3a5dfc6a97fa6ad161d1ab1ef352427ac820d8f:audit=2a1e9f8091e81ee92c6b4b504c3d41d942d59985393a7f89c2880082fe8f2c2b
  x86.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=5826a9d8f8b210d29f03258165304eb8c3cd472926027816b53182d814a25c87:audit=1d573c64d3c87e572266c3e95bd5e4d0eef9cc61d67fb3eadd56ab5798b8bb5e
  x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=29715a4c6d24d40390134a959242460191295dc4412109b115050b26e09ee48d:audit=4afffb8762c2af497d823ad3996ac39b6db99f891cb55c9035154af5d704f9ba
  x86.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=2a73cf014cd7a2c647a11977f53e21045ccee72a3af3c52f60800e0e8d73324e:audit=970467fe25e9c140fca0cd89e50e280c26c1669ee2aa8ab04c958fde1b0e9868
  x86.bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=af829e53ace78d0f321bd0a6aba80ce2d7eb14b581d917c40698972276ad8c9e:audit=43961cd0e0f3f2057d3b3a27ef5057b911a162da7d7597c3dd62d1355e97b3d4
  x86.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=87392c39fa202c6c4a5b9d6fcc5332cbd28683693c8bf241114484006a21cc51:audit=6a3eb3431d56de78a2ce3af6b995cee5e983a1f2ee9a604f50365287e4ff1d9b
  x86.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=0743d0199e88fcb2b66ad530c94a5b202b724563655ee05f379f3d5ca8761509:audit=e8dd288c11bb30fe4802ee858603c3ccd10cb28f533443a27fbfb071eb7d57b5
  x86.bignum_optneg_p384.BIGNUM_OPTNEG_P384_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=1e8862e99396b2c79df081a5df40debc86e32435035ec4076d225f2b2c02bf61:audit=bf4eb48f71e0dfd14560d9c44b01f0ff44ea410c4f50198a1fc2ba5575ed87e7
  x86.bignum_optneg_p521.BIGNUM_OPTNEG_P521_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=940bff5a0628bd64fc7eb30739c5f90fb9fe812f2facbfa129260f9379e77f02:audit=16e2c11f2e3cd25987e10eb4dc67a47d5a906c57f556ceeca90ebf78d95609ff
  x86.word_negmodinv.WORD_NEGMODINV_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=8ffa31bbfe65089a29bc38183275dbf91d5c0774ee904f0e4040ed28340827cd:audit=93ceaf49d4a033bcc43f0c6570f5f2aa2f95445bd40b56bc4d3b4079de0feb41
```

## Step 6 — `--check-dimensions`

Command: `python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv`

```
rows 256
dimensions_checked 2304
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
rc=0
```

`dimensions_checked 2304` = 256 rows × 9 dimensions. The tool's default `--authoritative-dimensions`
is the same committed path, so this is a self-consistency check; independently, the folded file is
byte-identical to HEAD (same sha256 `d74e4d75272a5ba3d23036f253116687bdc0c48f1176b2b26d1f72f9851f608c`), so
preservation also holds against the committed HEAD table.

## Step 7 — working tree

```
=== git status --porcelain=v1 ===
 M TODO.md
 M research/axis-a/current-emission.csv
=== git diff --stat ===
 TODO.md                              |   8 +
 research/axis-a/current-emission.csv | 512 +++++++++++++++++++++++++++----------------------------
 2 files changed, 264 insertions(+), 256 deletions(-)
```

`TODO.md` was already ` M` before this task began (baseline status) and was not modified here.
`research/axis-a/evidence-dimensions.csv` is **not** in `git status` because the fold rewrote it
byte-identically (hash unchanged).

## Census column diff vs HEAD

Per-column diff of `research/axis-a/current-emission.csv` (HEAD vs regenerated). Only the identity
columns moved; every answer-bearing column is identical in all 256 rows:

```
task: 0 differ
emission_path: 0 differ
emitted_sha256: 0 differ
audit_sha256: 0 differ
matches: 0 differ
command: 0 differ
compiler_revision: 256 differ
emitter_sha256: 256 differ
emitter_bytes_sha256: 256 differ
emitter_source_sha256: 256 differ
```

In particular `x86.bignum_madd.BIGNUM_MADD_CORRECT` still emits
`ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` (unchanged), and all 150
mutation-variant answers are unchanged. `matches` remains 210 `yes` / 46 `no` on the same task set.

## Hashes (before → after)

```
current-emission.csv    2da8caf679f7a8e5b406a9ac10c6e06b5ad5739d5ec26e3a98ed4d05f9e84636 -> 8dba7574899eb47ed1a907cbe02bf41e17b8b9c15a46e2d9385f601386bb457a
evidence-dimensions.csv d74e4d75272a5ba3d23036f253116687bdc0c48f1176b2b26d1f72f9851f608c -> d74e4d75272a5ba3d23036f253116687bdc0c48f1176b2b26d1f72f9851f608c (unchanged)
evidence-keys.csv       0bda643683b7021d16a4e0517d56f4452f0025671f8fab1ef3dd239e398bcab0 -> 0bda643683b7021d16a4e0517d56f4452f0025671f8fab1ef3dd239e398bcab0 (unchanged)
```

## Changed-file list (this task)

- `research/axis-a/current-emission.csv` — regenerated (allowed).
- `research/axis-a/evidence-dimensions.csv` — folded (allowed); byte-identical to HEAD.
- `research/receipts/xcii523-evidence-refresh.md` — this receipt (allowed).
- `/tmp/xcii523-evidence-keys.csv`, `/tmp/xcii523-check-emission.txt`, `/tmp/ce_head.csv`, `/tmp/accepted.txt` — `/tmp` only.
- Unchanged: `research/axis-a/evidence-keys.csv`, `research/axis-a/observations/**`, `src/**`, `proofs/**`, `.bench/**`.
- `TODO.md` — pre-existing modification, not touched.

## Acceptance

- Census records one `emitter_source_sha256` (`f384396c…`) for all 256 rows, equal to the freshly computed identity: **MET**.
- `--check-emission`: `currently_reproducible_yes 210`, `not_yes 46`, all 46 with reason `current-emission-sha256-mismatch`: **MET**.
- `--check-dimensions`: `policy_regressions 0`, `rc=0`: **MET**.
- No file outside the allowed list changed: **MET** (only `current-emission.csv` differs; `evidence-dimensions.csv` byte-identical; `TODO.md` pre-existing).

