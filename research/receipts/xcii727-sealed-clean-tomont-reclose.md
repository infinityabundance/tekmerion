# XCII.727 — Sealed-clean cold re-close of the three private `tomont-real` witnesses

T11.117.2 (P0).  This receipt records the re-close of all three private
`tomont-real` witnesses in the sealed-clean configuration the reserve run will
use (cold single-obligation kernel replay, frozen XCII.722/T11.116.4
sealed-clean image, same per-obligation plugin path, same statement/query
shape) rather than the earlier development `sealed_capture.sh` +
`dev_moduli_tomont_real` helper configuration of XCII.719.  The private moduli
are identical to the approved `X25_defs` generic definitions `p_384`/`p_521`;
the private corpus now references those constants and the excluded helper
module is removed.  No allowlist entry, image file, freeze digest, kernel
source, prelude or `src/**` emitter file changed; the preloaded-image trust
fence and Mont_help/Dev_moduli/target-proof exclusions are unchanged.  No
reserve id was spent and no coverage, admission, synthesis or benchmark claim
is made.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commit `95dbff37eea66cec3d4cc876438a9398b6e61182`
- supersedes: ["xcii719-tomont-real-witnesses"] (for the three witness verdict
  configurations; the XCII.719 historical development-helper capture record is
  left unedited and its arithmetic corpus description remains historical)
- superseded_by: null
- Task: T11.117.2 (P0), under decision 0013 and decision 0010 (`16G` heavy cap)
- Related decisions: `research/decisions/0011-sealed-clean-image-and-fork-server.md`,
  `research/decisions/0012-bounded-parallel-sealed-batch.md`,
  `research/decisions/0009-preloaded-image-trust-fence.md`,
  `research/decisions/0013-sealed-clean-cold-runner-and-private-tomont-reclose.md`

Repository state line generated with `tools/receipt_state.sh` after the
implementation commit and before this receipt was added:

```text
base=95dbff37eea66cec3d4cc876438a9398b6e61182 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Blocker discovery and resolution

The earlier XCII.719 witnesses referenced `p_tomont_real_p384` /
`p_tomont_real_p521` defined in the private helper `dev_moduli_tomont_real.ml`.
That helper is absent from the sealed-clean allowlist and its name falls under
the allowlist's `dev_moduli` prohibition, so the earlier helper configuration
cannot be loaded in sealed-clean mode.

The discovery on the private routines is that those two moduli are
bit-for-bit identical to the already-approved generic definitions `p_384` and
`p_521` in `X25_defs`, which is a foundational module inside the frozen
sealed-clean image:

```text
$ grep -n "p_384\|p_521" .bench/sealed-clean/arm/image/lib/x25_defs.ml
.bench/sealed-clean/arm/image/lib/x25_defs.ml:7:let p_384 = new_definition `p_384 = 39402006196394479212279040100143613805079739270465446667948293404245721771496870329047266088258938001861606973112319`;;
.bench/sealed-clean/arm/image/lib/x25_defs.ml:8:let p_521 = new_definition `p_521 = 6864797660130609714981900799081393217269435300143305409394463459185543183397656052122559640661454554977296311391480858037121987999716643812574028291115057151`;;
```

Therefore no audited allowlist addition is needed and no fence is weakened:
the private generator emits `MOD p_384`/`MOD p_521` (the public reserve query
shape), the helper `dev_moduli_tomont_real.ml` is deleted, and the private
routine instruction bytes and object digests are unchanged (verified by the
generator selfcheck).  The answer emitter (`emit` for ARM, `emit_x86` for x86)
reproduces the answers deterministically with only the modulus theorem name
updated.

## 2. Private corpus after the change

Generator: `tools/dev_corpus_tomont_real.py` (no private modulus module).  The
corpus root is `research/dev-corpus/tomont-real/`.

- `manifest.json` sha256
  `6b243037a4b67542e69e8b771581a88948a7cbf1b93965236bd43f06d6fa76d3`
- `sealed-manifest.json` sha256
  `37fcc3e781dba81c7844f066a281ee152da8167a2e7ace64b8b68df75d907285`
- ARM p384 query sha256
  `c417de2a5c04301292e06191c281e4e3014b763555461a1f8126248827c628f0`
  (object `b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338`,
  unchanged)
- ARM p521 query sha256
  `5cb09d46681aee6592392b1631c82e844fc93fd165297bf33ac9b272942fe524`
  (object `cccee769a29654dd10e789d51e2cc2bf4292fb7017ff4fe0834576fcfe95ca10`,
  unchanged)
- x86 p384 query sha256
  `aff04fd85149356bf489ae530f5621bdec0f73a17ee60144e32079ed87519d18`
  (object `5e6701920150a407e3cff845523dc16fbf8a634d2d3b2e1a79d2b0d6b1fabd93`,
  unchanged)

Generator selfcheck (capped 4G, rc=0):

```text
$ tools/cap.sh --timeout 300 4G -- python3 tools/dev_corpus_tomont_real.py --assemble --selfcheck --trials 32
cap.sh: preflight memory available_gb=66 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
wrote /mnt/1tb_kingston/Tekmerion/research/dev-corpus/tomont-real/manifest.json (3 routines)
  arm n=6 bignum_tomont_real_p384 instr=225 exec=224 span=0x384 exit=0x380
  arm n=9 bignum_tomont_real_p521 instr=168 exec=167 span=0x2a0 exit=0x29c
  x86 n=6 bignum_tomont_real_x86_p384 instr=354 exec=340 span=0x556 exit=0x54b
tomont-real arm n=6 symbol=bignum_tomont_real_p384 instructions=225 cases=43 ok=43
tomont-real arm n=9 symbol=bignum_tomont_real_p521 instructions=168 cases=43 ok=43
tomont-real x86 n=6 symbol=bignum_tomont_real_x86_p384 instructions=354 cases=43 ok=all
cap.sh: group=1013725 rc=0 sampled_group_peak_rss_kb=27488 max_process_vmhwm_kb=27888 elapsed_s=0.191
```

## 3. Sealed-clean image, cold runner and plugin path

Image audit (unchanged frozen pins; no allowlist/image change):

```text
$ python3 tools/sealed_clean_image.py audit --image .bench/sealed-clean/arm/image --meta research/sealed/sealed-clean/meta.arm.ml
sealed_clean_image: audit OK arch=arm freeze_digest=3dd9b87d8d715d67ea7e1386ed3a073402ef36b9521e52b0934a571dc32b4d01 manifest_sha256=6a11b3ea68b2367914fa0ec31d31fb40474dfd0392ddde38fceed1d0701cc56e files=16 external=27 preloaded_guard=allow
SEALED_CLEAN_IMAGE_AUDIT_OK
$ python3 tools/sealed_clean_image.py audit --image .bench/sealed-clean/x86/image --meta research/sealed/sealed-clean/meta.x86.ml
sealed_clean_image: audit OK arch=x86 freeze_digest=df2c5b8a42039e0a98bb7ee074ff074329daf5ed8916293989973ebb40e740bc manifest_sha256=e2536457b75a45cee58e10986ae57fe5cfa7c03c56dd2f756d08c0959f0f131e files=16 external=27 preloaded_guard=allow
SEALED_CLEAN_IMAGE_AUDIT_OK
```

- arm image manifest sha256
  `6a11b3ea68b2367914fa0ec31d31fb40474dfd0392ddde38fceed1d0701cc56e`,
  freeze digest
  `3dd9b87d8d715d67ea7e1386ed3a073402ef36b9521e52b0934a571dc32b4d01`
- x86 image manifest sha256
  `e2536457b75a45cee58e10986ae57fe5cfa7c03c56dd2f756d08c0959f0f131e`,
  freeze digest
  `df2c5b8a42039e0a98bb7ee074ff074329daf5ed8916293989973ebb40e740bc`
- cold loader source `tools/sealed_clean_cold_main.ml` is compiled outside the
  image directory from the committed `meta.<arch>.ml` pin; the image file set
  and freeze digest are unchanged.  Compiled cold loader sha256:
  arm `57b5711e3e78985af8c8f1433992ef03e793ef6b55369d83bf37be394cf56bd2`
  (identical across both arm captures), x86
  `4f465c551e5536172cc633f43d8b58d06510526451e30f80b555c2f3a9d7a806`.

The plugin path is the same generated per-obligation
`sealed_plugin.cmxs`: generated from the query, object, answer and
`w1_hol_capture.ml` verdict producer, compiled against the frozen image
library, SHA/token-checked, then loaded with `Dynlink`.  No extra module was
passed (`needed` contains only `x25_prelude_<arch>` and `x25_defs` files).

Answer generation commands (emitters checked against the old answers with
only the modulus theorem name differing):

```text
$ tools/cap.sh --timeout 120 4G -- ./target/debug/emit --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --op tomont --mode answer --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o --theorem P_TOMONT_REAL_P384_CORRECT --dev-object-root research/dev-corpus/tomont-real --out .bench/t111172/answers/bignum_tomont_real_p384.answer
$ tools/cap.sh --timeout 120 4G -- ./target/debug/emit --task arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT --op tomont --mode answer --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p521.txt --object research/dev-corpus/tomont-real/bignum_tomont_real_p521.o --theorem P_TOMONT_REAL_P521_CORRECT --dev-object-root research/dev-corpus/tomont-real --out .bench/t111172/answers/bignum_tomont_real_p521.answer
$ tools/cap.sh --timeout 120 4G -- ./target/debug/emit_x86 --task x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT --op tomont --mode answer --query research/dev-corpus/tomont-real/query_bignum_tomont_real_x86_p384.txt --object research/dev-corpus/tomont-real/bignum_tomont_real_x86_p384.o --theorem P_TOMONT_REAL_X86_P384_CORRECT --dev-object-root research/dev-corpus/tomont-real --out .bench/t111172/answers/bignum_tomont_real_x86_p384.answer
```

Answer sha256: ARM p384
`9c759dfca8826f02d94198804576dc34ff0465bfb63cf0ca9aea2dbdc1977824`
(428,113 B), ARM p521
`5c418e83b680d87a8e73e2bbb512d8d250b4679f270472f3de4145ef14c815e2`
(427,882 B), x86 p384
`9061691b5e8ea250f2a544403b005d7aa1a19854e7c2ac22040c1863fed4432e`
(396,139 B).

## 4. Kernel re-closes (cold, sequential, capped 16G)

Resource record before the runs (`free -g`, `df -h .`; available 66–71 GB ≥
3 × 16 GB = 48 GB preflight, 102 GB disk free):

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          59          17           0          46          66
Swap:            125           4         121
$ df -h .
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.2T  102G  92% /mnt/1tb_kingston
```

Each capture ran one at a time through `tools/cap.sh --timeout ... 16G --` with
an inner timeout of 900 s and cap 16G; no cap fired.  The x86 attempt with the
default `X86_MK_EXEC_RULE` was rejected by the adjudicator (tactic exception
`X86_CONV: can't find bytes_loaded ...`, kernel rc=0, adjudicator rc=1) and the
same command was re-run with the structural `--exec-ctor X86_MK_CORE_EXEC_RULE`
override (matching the XCII.719 retry); only the admitted attempt is recorded.

### ARM p384-like multi-limb (width 6)

```text
$ tools/cap.sh --timeout 1200 16G -- python3 tools/sealed_clean_capture.py --mode cold --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o --answer .bench/t111172/answers/bignum_tomont_real_p384.answer --image-dir .bench/sealed-clean/arm/image --sealed-manifest research/dev-corpus/tomont-real/sealed-manifest.json --workdir .bench/t111172/cold_arm_p384 --mc-name bignum_tomont_real_p384_mc --exec-name P_TOMONT_REAL_P384_EXEC --cap 16G --timeout 900
mode=sealed-clean-cold
image_manifest_sha256=6a11b3ea68b2367914fa0ec31d31fb40474dfd0392ddde38fceed1d0701cc56e
image_freeze_digest=3dd9b87d8d715d67ea7e1386ed3a073402ef36b9521e52b0934a571dc32b4d01
cold_bin=.../cold_arm_p384/cold_build/sealed_clean_cold.exe sha256=57b5711e3e78985af8c8f1433992ef03e793ef6b55369d83bf37be394cf56bd2
plugin=.../cold_arm_p384/plugin_build/sealed_plugin.cmxs sha256=f93e3adc1f73069216f6ccc359f565d4e9f2daac953978a07970770fcb664bc9
isolation_kernel_state_constants=1108
isolation_kernel_state_axioms=3
isolation_kernel_state_definitions=1050
isolation_kernel_state_constants_sha256=f9d0346a600504633ada69d094786b90c43d018c4a4d1119886a7b1411e2cd8e
isolation_kernel_state_axioms_sha256=5098ca5623fcb547ddb6c799d3c6a1a29f2a3e2635891cbaaa1511f15b6bf023
isolation_kernel_state_definitions_sha256=ccd18f006bfee0d1cf56ada032cb8705e2c28769c1f6de6acbcdc60908c18417
cold_pid=1015875
cold_wall_s=42.214115
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
CheckedVerdict theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 answer_sha256=9c759dfca8826f02d94198804576dc34ff0465bfb63cf0ca9aea2dbdc1977824 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT
sealed_clean_capture: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=1015905 rc=0 sampled_group_peak_rss_kb=315196 max_process_vmhwm_kb=315196 elapsed_s=42.211
cap.sh: group=1015111 rc=0 sampled_group_peak_rss_kb=86124 max_process_vmhwm_kb=30860 elapsed_s=51.609
```

### ARM p521-like shift (width 9)

```text
$ tools/cap.sh --timeout 1200 16G -- python3 tools/sealed_clean_capture.py --mode cold --task arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT --arch arm --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p521.txt --object research/dev-corpus/tomont-real/bignum_tomont_real_p521.o --answer .bench/t111172/answers/bignum_tomont_real_p521.answer --image-dir .bench/sealed-clean/arm/image --sealed-manifest research/dev-corpus/tomont-real/sealed-manifest.json --workdir .bench/t111172/cold_arm_p521 --mc-name bignum_tomont_real_p521_mc --exec-name P_TOMONT_REAL_P521_EXEC --cap 16G --timeout 900
mode=sealed-clean-cold
image_freeze_digest=3dd9b87d8d715d67ea7e1386ed3a073402ef36b9521e52b0934a571dc32b4d01
plugin_sha256=df5aef0f38050825a5f208d24d1ed2f8fb9a78a0a8e012b4415343d72c43c8b5
isolation_kernel_state_constants=1108 axioms=3 definitions=1050
isolation_kernel_state_constants_sha256=f9d0346a600504633ada69d094786b90c43d018c4a4d1119886a7b1411e2cd8e
isolation_kernel_state_axioms_sha256=5098ca5623fcb547ddb6c799d3c6a1a29f2a3e2635891cbaaa1511f15b6bf023
isolation_kernel_state_definitions_sha256=ccd18f006bfee0d1cf56ada032cb8705e2c28769c1f6de6acbcdc60908c18417
cold_pid=1019912
cold_wall_s=37.214071
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P521_CORRECT conclusion_sha256=98ca83d52d400aec33297f38d79f3339ec54054727cde756df6184a73305a837 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=cccee769a29654dd10e789d51e2cc2bf4292fb7017ff4fe0834576fcfe95ca10
CheckedVerdict theorem=P_TOMONT_REAL_P521_CORRECT conclusion_sha256=98ca83d52d400aec33297f38d79f3339ec54054727cde756df6184a73305a837 answer_sha256=5c418e83b680d87a8e73e2bbb512d8d250b4679f270472f3de4145ef14c815e2 object_sha256=cccee769a29654dd10e789d51e2cc2bf4292fb7017ff4fe0834576fcfe95ca10 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT
sealed_clean_capture: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=1019942 rc=0 sampled_group_peak_rss_kb=406760 max_process_vmhwm_kb=406760 elapsed_s=37.211
cap.sh: group=1019122 rc=0 sampled_group_peak_rss_kb=78200 max_process_vmhwm_kb=30748 elapsed_s=46.409
```

### x86 p384-like multi-limb (width 6)

```text
$ tools/cap.sh --timeout 1500 16G -- python3 tools/sealed_clean_capture.py --mode cold --task x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT --arch x86 --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_x86_p384.txt --object research/dev-corpus/tomont-real/bignum_tomont_real_x86_p384.o --answer .bench/t111172/answers/bignum_tomont_real_x86_p384.answer --image-dir .bench/sealed-clean/x86/image --sealed-manifest research/dev-corpus/tomont-real/sealed-manifest.json --workdir .bench/t111172/cold_x86_p384 --mc-name bignum_tomont_real_x86_p384_mc --exec-name P_TOMONT_REAL_X86_P384_EXEC --exec-ctor X86_MK_CORE_EXEC_RULE --cap 16G --timeout 900
mode=sealed-clean-cold
image_manifest_sha256=e2536457b75a45cee58e10986ae57fe5cfa7c03c56dd2f756d08c0959f0f131e
image_freeze_digest=df2c5b8a42039e0a98bb7ee074ff074329daf5ed8916293989973ebb40e740bc
cold_bin=.../cold_x86_p384/cold_build/sealed_clean_cold.exe sha256=4f465c551e5536172cc633f43d8b58d06510526451e30f80b555c2f3a9d7a806
plugin=.../cold_x86_p384/plugin_build/sealed_plugin.cmxs sha256=d681aa5a917a0e22e56726ef2cd48fdbb7cb3f890966a5e74ab4e36dba6d8e33
isolation_kernel_state_constants=1740
isolation_kernel_state_axioms=3
isolation_kernel_state_definitions=1662
isolation_kernel_state_constants_sha256=baf4d2b13d866ee3fc76589aed13dc2fb39d1ea90d42986328167bad18759d4d
isolation_kernel_state_axioms_sha256=5098ca5623fcb547ddb6c799d3c6a1a29f2a3e2635891cbaaa1511f15b6bf023
isolation_kernel_state_definitions_sha256=af065416fbe2a501eaf251761a74f03ee86c1cd5723e82994749dae18c2615a9
cold_pid=1029303
cold_wall_s=70.171509
===VERDICT=== status=checked theorem=P_TOMONT_REAL_X86_P384_CORRECT conclusion_sha256=bef834eb4add1d336be1174ae2a1a021782ecb634a802e52311bc6f3122b3bac hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5e6701920150a407e3cff845523dc16fbf8a634d2d3b2e1a79d2b0d6b1fabd93
CheckedVerdict theorem=P_TOMONT_REAL_X86_P384_CORRECT conclusion_sha256=bef834eb4add1d336be1174ae2a1a021782ecb634a802e52311bc6f3122b3bac answer_sha256=9061691b5e8ea250f2a544403b005d7aa1a19854e7c2ac22040c1863fed4432e object_sha256=5e6701920150a407e3cff845523dc16fbf8a634d2d3b2e1a79d2b0d6b1fabd93 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT
sealed_clean_capture: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=1029333 rc=0 sampled_group_peak_rss_kb=471404 max_process_vmhwm_kb=471404 elapsed_s=70.169
cap.sh: group=1028528 rc=0 sampled_group_peak_rss_kb=73792 max_process_vmhwm_kb=30344 elapsed_s=79.219
```

## 5. Construction provenance (honest accounting)

The provenance is unchanged and remains **templated, not independent
synthesis, non-zero hand choices**: `method=templated`,
`independently_constructed=false`, `emitter_reproduces=true`,
`hand_choices.count=3` (1 routine-specific hand-authored generic template text
`tools/bridge_fwd_mont.ml` + 2 historical premises/terminal-stitch facts).
`tools/hand_choices.py --records research/dev-corpus/tomont-real/construction-records`
still reports `TOTAL: 9 hand choice(s) across 3 record(s)` and each record
reports 3.  The construction records were updated only for the changed
statement/answer/conclusion digests, the new receipt pointer/hashes and the
removed private modulus helper; the hand-choice inventory and the generic
route description are unchanged.  No claim of zero hand choices or independent
synthesis is made.

## 6. Tests and checks

New tests: `tests/test_sealed_clean_tomont.py` (6 deterministic tests): corpus
uses approved `p_384`/`p_521`, clean tomont plugin generation, plugin policy
missing/poisoned refusals, cold loader/allowlist/fence source policy,
Mont_help/Dev_moduli/private-module and preloaded-image trust-guard refusals in
cold mode, and a cold `--build-only` plan plus poisoned-plugin refusal.

```text
$ tools/cap.sh --timeout 600 16G -- python3 -m unittest tests.test_sealed_clean_tomont -v
Ran 6 tests in 1.050s
OK (cap.sh rc=0)
```

Focused/related tests and full Python suite:

```text
$ tools/cap.sh --timeout 600 16G -- python3 -m unittest tests.test_sealed_clean_tomont -v
Ran 6 tests in 1.050s

OK
cap.sh: group=1035508 rc=0 sampled_group_peak_rss_kb=82748 max_process_vmhwm_kb=29436 elapsed_s=1.098
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t111172/sessions_full.jsonl tools/cap.sh --timeout 1200 16G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 256 tests in 26.125s

OK (skipped=1)
cap.sh: group=1054055 rc=0 sampled_group_peak_rss_kb=240784 max_process_vmhwm_kb=240784 elapsed_s=26.192
```

`receipt_lint.py`, dashboard and marginal-cost checks:

```text
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

The marginal-cost refresh/check is performed in the separate follow-up commit
that reads committed blobs (same convention as XCII.721-XCII.726); it reports
`marginal_cost: check=ok` with the new receipt/revision in the committed
tree.

No `src/**` file changed (frozen emitter manifest unchanged); the image
allowlist, manifests and metas are byte-unchanged; no `Mont_help`/`Dev_moduli`
or preloaded image was loaded.  Proof-exposure log remains 0 lines:

```text
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

## 7. Scope and honesty

- Three private `tomont-real` witnesses were actually re-closed cold under the
  sealed-clean allowlist, plugin path, image manifest/freeze digest and frozen
  emitter, with `hyp=0 frees=0 axiom_mask=1,2,3`.
- No allowlist/plugin entry was added because the private moduli duplicate
  already-approved `X25_defs` `p_384`/`p_521`; the excluded
  `dev_moduli_tomont_real` helper was removed rather than admitted, and no
  fence or target-proof exclusion was weakened.
- The private corpus and construction records are not benchmark proofs; no
  benchmark proof was read or listed; no reserve id was spent; no coverage,
  admission or synthesis claim is made.
- T11.117.3+ remain untouched; the warm fork server remains the
  development-only path and the reserve path is the cold mode exercised here.
