# XCII.771 — T11.119.7 settle the nine `cmul` mutation survivors through emission and the kernel

Row: `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT` (private dev corpus, `research/dev-corpus/cmul/`). Branch `staging`, base commit `f7bc8d7a1863f0e147410c9da6453da00088578c`.

Repository state line generated with `sh tools/receipt_state.sh` before this receipt was added:

```text
base=f7bc8d7a1863f0e147410c9da6453da00088578c branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Result in one line

All nine XCII.747 fast-model equivalent survivors (`M011`, `M039`, `M041`, `M053`, `M080`, `M081`, `M083`, `M086`, `M100`) were assembled, emitted, and run through the real sealed capture/adjudicator kernel path with the newly emitted answer under `tools/cap.sh --timeout 900 8G` and a preregistered per-mutant attempt budget of 1. **None closed (0/9).** The survivors remain recorded as defects. Two concrete constructor/specification weaknesses were observed: the current frozen release emitter refuses the row's legacy `a < 2 EXP 320` guard (requires `a < p_cmul_dev_n6`), and the archived XCII.716 emitter emits a different answer (because it inlines the current `tools/bridge_cmul.ml`) which the kernel rejects with a tactic exception.

## 2. Resource and proof-access record

Before heavy work (`free -g` and `df -h .`; available memory 67 GB, above 3 x the 8 GB cap):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          58           1           1          63          67
Swap:            125           0         125
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T   89G  93% /mnt/1tb_kingston
```

After all heavy work:

```text
total        used        free      shared  buff/cache   available
Mem:             125          58           1           1          62          66
Swap:            125           0         125
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T   89G  93% /mnt/1tb_kingston
```

Every kernel command ran sequentially (one at a time) through `tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh ... --cap 8G --timeout 600 --attempt-budget 1`. No cap fired; per-run cap peaks are in the kernel records and inserted in section 5.

Proof access status (`python3 tools/proof_access.py status`, then `wc -l research/axis-a/proof-consultations.jsonl`):

```text
{
  "content_read": false,
  "counts": {
    "dirs": 7,
    "files": 1393
  },
  "exposure_log": "research/axis-a/proof-consultations.jsonl",
  "locked": true,
  "repo": "/mnt/1tb_kingston/Tekmerion",
  "roots": [
    {
      "counts_source": "state-manifest-hint",
      "dirs": 2,
      "entries_all_locked": null,
      "exists": true,
      "files": 362,
      "locked": true,
      "mode": "0000",
      "path": ".bench/s2n-bignum/arm/proofs"
    },
    {
      "counts_source": "state-manifest-hint",
      "dirs": 2,
      "entries_all_locked": null,
      "exists": true,
      "files": 357,
      "locked": true,
      "mode": "0000",
      "path": ".bench/s2n-bignum/x86/proofs"
    },
    {
      "counts_source": "state-manifest-hint",
      "dirs": 3,
      "entries_all_locked": null,
      "exists": true,
      "files": 674,
      "locked": true,
      "mode": "0000",
      "path": ".bench/ml_files"
    }
  ],
  "schema": "tekmerion.proof-access-status/v1",
  "state_file": ".bench/proof-access-state.json",
  "state_manifest_used_for_locked": false
}
```

```text
0 research/axis-a/proof-consultations.jsonl
```

## 3. Emitter identity and the original row

`research/sealed/frozen.json` records `emit` sha256 `70bb149712058088e8b1269361d041bf6db3e00cb4e2d1a0e48a28871f5e893f` (release, `target/release/emit`, matches=True); `target/release/emit` matches it byte-for-byte. `target/debug/emit` is `979de1dce73cf557e78921a3ad6dc123347786865018dcde9d0331fd9bc891f0` (not a frozen identity). Both current binaries refuse the committed legacy query before touching the object:

```text
# current_frozen_release emitter sha256=70bb149712058088e8b1269361d041bf6db3e00cb4e2d1a0e48a28871f5e893f rc=1 answer_sha256=None bytes=None
$ tools/cap.sh --timeout 120 4G -- target/release/emit --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object research/dev-corpus/cmul/bignum_cmul_dev_n6.o --dev-object-root research/dev-corpus/cmul --out .bench/xcii771/orig/probe_current.answer
cap.sh: preflight memory available_gb=67 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
constant-multiply-mod query requires full-reduction guard `a < p_cmul_dev_n6`; found []
cap.sh: group=643146 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.027

# current_debug emitter sha256=979de1dce73cf557e78921a3ad6dc123347786865018dcde9d0331fd9bc891f0 rc=1 answer_sha256=None bytes=None
$ tools/cap.sh --timeout 120 4G -- target/debug/emit --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object research/dev-corpus/cmul/bignum_cmul_dev_n6.o --dev-object-root research/dev-corpus/cmul --out .bench/xcii771/orig/probe_debug.answer
cap.sh: preflight memory available_gb=67 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
constant-multiply-mod query requires full-reduction guard `a < p_cmul_dev_n6`; found []
cap.sh: group=643182 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.027

# archived_xcii716_frozen_release emitter sha256=c4dee837b1164968441e13f8c0ab5a63cc4a2bd68a5e72b444563845932e0f9f rc=0 answer_sha256=b7474e4217837e06c63bdc2bd2acd98348b03beccbb8880253874d46275b83d4 bytes=447961
$ tools/cap.sh --timeout 120 4G -- .bench/xcii771/hist/emit_c4de --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object research/dev-corpus/cmul/bignum_cmul_dev_n6.o --dev-object-root research/dev-corpus/cmul --out .bench/xcii771/orig/answer_c4de.txt
cap.sh: preflight memory available_gb=67 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
cap.sh: group=643219 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.027

```

The archived XCII.716 frozen release emitter (`c4dee837b1164968441e13f8c0ab5a63cc4a2bd68a5e72b444563845932e0f9f`) was restored read-only from `research/sealed/artifacts/sha256/c4dee837b1164968441e13f8c0ab5a63cc4a2bd68a5e72b444563845932e0f9f.xz` (documented in `research/receipts/xcii716-cmul-private-witness.md`) into `.bench/xcii771/hist/emit_c4de`. Original committed answer `.bench/t111142/emit_arm_n6.answer` is sha256 `ebffdb9fb1897702a87835eb0986602e2948edb8be50036528b64f5eccf78009` (409816 B). The archived emitter's re-emission of the *unmutated* original object is sha256 `b7474e4217837e06c63bdc2bd2acd98348b03beccbb8880253874d46275b83d4` (447961 B): byte-different, because the emitted answer inlines the current `tools/bridge_cmul.ml` (44 dependency sources kept, vs 2 in the historical log).

## 4. Per-mutant emission results

Current frozen release emitter (`target/release/emit`) refused every mutant with rc=1: `constant-multiply-mod query requires full-reduction guard `a < p_cmul_dev_n6`; found []`. The archived XCII.716 emitter emitted an answer for every mutant (rc=0); every emitted answer differs from the original committed answer digest.

### M011

- mutation: `drop instruction 10: adc	x22, x22, xzr`
- current frozen release command: `/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 120 4G -- target/release/emit --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object .bench/xcii771/M011/emit_current_work/M011.o --dev-object-root .bench/xcii771 --out .bench/xcii771/M011/emit_current.answer`
- current frozen release rc: `1`; stderr refusal: `constant-multiply-mod query requires full-reduction guard `a < p_cmul_dev_n6`; found []`
- archived XCII.716 release command: `/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 120 4G -- .bench/xcii771/hist/emit_c4de --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object .bench/xcii771/M011/emit_hist_work/M011.o --dev-object-root .bench/xcii771 --out .bench/xcii771/M011/emit_hist.answer`
- archived emission rc: `0`; answer sha256: `f6bd0a8ca54fe1b49a3aa3ac4dbd2d19e24b0dd92c5b2501ec4ebb134bdebf4f`; bytes: `447958`; matches original: `False`

### M039

- mutation: `drop instruction 38: umulh	x22, x8, x1`
- current frozen release command: `/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 120 4G -- target/release/emit --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object .bench/xcii771/M039/emit_current_work/M039.o --dev-object-root .bench/xcii771 --out .bench/xcii771/M039/emit_current.answer`
- current frozen release rc: `1`; stderr refusal: `constant-multiply-mod query requires full-reduction guard `a < p_cmul_dev_n6`; found []`
- archived XCII.716 release command: `/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 120 4G -- .bench/xcii771/hist/emit_c4de --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object .bench/xcii771/M039/emit_hist_work/M039.o --dev-object-root .bench/xcii771 --out .bench/xcii771/M039/emit_hist.answer`
- archived emission rc: `0`; answer sha256: `78520fd13b3b853aea1f4443dd18dbc0c4b98f650d66ce3317e7d0ee9bbb2d8d`; bytes: `447958`; matches original: `False`

### M041

- mutation: `drop instruction 40: adc	x22, x22, xzr`
- current frozen release command: `/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 120 4G -- target/release/emit --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object .bench/xcii771/M041/emit_current_work/M041.o --dev-object-root .bench/xcii771 --out .bench/xcii771/M041/emit_current.answer`
- current frozen release rc: `1`; stderr refusal: `constant-multiply-mod query requires full-reduction guard `a < p_cmul_dev_n6`; found []`
- archived XCII.716 release command: `/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 120 4G -- .bench/xcii771/hist/emit_c4de --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object .bench/xcii771/M041/emit_hist_work/M041.o --dev-object-root .bench/xcii771 --out .bench/xcii771/M041/emit_hist.answer`
- archived emission rc: `0`; answer sha256: `78520fd13b3b853aea1f4443dd18dbc0c4b98f650d66ce3317e7d0ee9bbb2d8d`; bytes: `447958`; matches original: `False`

### M053

- mutation: `flip instruction 10: adc	x22, x22, xzr -> add x22, x22, xzr`
- current frozen release command: `/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 120 4G -- target/release/emit --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object .bench/xcii771/M053/emit_current_work/M053.o --dev-object-root .bench/xcii771 --out .bench/xcii771/M053/emit_current.answer`
- current frozen release rc: `1`; stderr refusal: `constant-multiply-mod query requires full-reduction guard `a < p_cmul_dev_n6`; found []`
- archived XCII.716 release command: `/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 120 4G -- .bench/xcii771/hist/emit_c4de --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object .bench/xcii771/M053/emit_hist_work/M053.o --dev-object-root .bench/xcii771 --out .bench/xcii771/M053/emit_hist.answer`
- archived emission rc: `0`; answer sha256: `0192a91366002abceba16ed14593b73f68797d68e25a26f87f5c73ded1c129cd`; bytes: `447958`; matches original: `False`

### M080

- mutation: `flip instruction 37: mul	x21, x8, x1 -> umulh x21, x8, x1`
- current frozen release command: `/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 120 4G -- target/release/emit --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object .bench/xcii771/M080/emit_current_work/M080.o --dev-object-root .bench/xcii771 --out .bench/xcii771/M080/emit_current.answer`
- current frozen release rc: `1`; stderr refusal: `constant-multiply-mod query requires full-reduction guard `a < p_cmul_dev_n6`; found []`
- archived XCII.716 release command: `/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 120 4G -- .bench/xcii771/hist/emit_c4de --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object .bench/xcii771/M080/emit_hist_work/M080.o --dev-object-root .bench/xcii771 --out .bench/xcii771/M080/emit_hist.answer`
- archived emission rc: `0`; answer sha256: `b7474e4217837e06c63bdc2bd2acd98348b03beccbb8880253874d46275b83d4`; bytes: `447961`; matches original: `False`

### M081

- mutation: `flip instruction 38: umulh	x22, x8, x1 -> mul x22, x8, x1`
- current frozen release command: `/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 120 4G -- target/release/emit --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object .bench/xcii771/M081/emit_current_work/M081.o --dev-object-root .bench/xcii771 --out .bench/xcii771/M081/emit_current.answer`
- current frozen release rc: `1`; stderr refusal: `constant-multiply-mod query requires full-reduction guard `a < p_cmul_dev_n6`; found []`
- archived XCII.716 release command: `/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 120 4G -- .bench/xcii771/hist/emit_c4de --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object .bench/xcii771/M081/emit_hist_work/M081.o --dev-object-root .bench/xcii771 --out .bench/xcii771/M081/emit_hist.answer`
- archived emission rc: `0`; answer sha256: `b7474e4217837e06c63bdc2bd2acd98348b03beccbb8880253874d46275b83d4`; bytes: `447961`; matches original: `False`

### M083

- mutation: `flip instruction 40: adc	x22, x22, xzr -> add x22, x22, xzr`
- current frozen release command: `/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 120 4G -- target/release/emit --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object .bench/xcii771/M083/emit_current_work/M083.o --dev-object-root .bench/xcii771 --out .bench/xcii771/M083/emit_current.answer`
- current frozen release rc: `1`; stderr refusal: `constant-multiply-mod query requires full-reduction guard `a < p_cmul_dev_n6`; found []`
- archived XCII.716 release command: `/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 120 4G -- .bench/xcii771/hist/emit_c4de --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object .bench/xcii771/M083/emit_hist_work/M083.o --dev-object-root .bench/xcii771 --out .bench/xcii771/M083/emit_hist.answer`
- archived emission rc: `0`; answer sha256: `ca1739eef7dc83f1ff52b2489dd3129ae631786273fbdd97c54c5a38846a454f`; bytes: `447958`; matches original: `False`

### M086

- mutation: `swap dependent instructions 10,11: adc	x22, x22, xzr ; mov	x20, x22`
- current frozen release command: `/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 120 4G -- target/release/emit --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object .bench/xcii771/M086/emit_current_work/M086.o --dev-object-root .bench/xcii771 --out .bench/xcii771/M086/emit_current.answer`
- current frozen release rc: `1`; stderr refusal: `constant-multiply-mod query requires full-reduction guard `a < p_cmul_dev_n6`; found []`
- archived XCII.716 release command: `/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 120 4G -- .bench/xcii771/hist/emit_c4de --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object .bench/xcii771/M086/emit_hist_work/M086.o --dev-object-root .bench/xcii771 --out .bench/xcii771/M086/emit_hist.answer`
- archived emission rc: `0`; answer sha256: `a09dcc9165e7e90b8ad979fa429e381d3eb75d99da0c7e670197b65bd6a5e773`; bytes: `447961`; matches original: `False`

### M100

- mutation: `swap dependent instructions 39,40: adds	x21, x21, x20 ; adc	x22, x22, xzr`
- current frozen release command: `/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 120 4G -- target/release/emit --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object .bench/xcii771/M100/emit_current_work/M100.o --dev-object-root .bench/xcii771 --out .bench/xcii771/M100/emit_current.answer`
- current frozen release rc: `1`; stderr refusal: `constant-multiply-mod query requires full-reduction guard `a < p_cmul_dev_n6`; found []`
- archived XCII.716 release command: `/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 120 4G -- .bench/xcii771/hist/emit_c4de --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --op cmul --mode answer --query /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --theorem P_CMUL_DEV_N6_CORRECT --object .bench/xcii771/M100/emit_hist_work/M100.o --dev-object-root .bench/xcii771 --out .bench/xcii771/M100/emit_hist.answer`
- archived emission rc: `0`; answer sha256: `b7474e4217837e06c63bdc2bd2acd98348b03beccbb8880253874d46275b83d4`; bytes: `447961`; matches original: `False`

## 5. Per-mutant kernel outcomes (fresh workdir, newly emitted answer, budget 1)

### M011

```text
$ /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 8G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_capture.sh --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --arch arm --statement /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --library-dir /mnt/1tb_kingston/Tekmerion/.bench/t111142/lib --extra-module dev_moduli_cmul --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M011/emit_hist.answer --object /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M011/kernel/M011.o --mc-name bignum_cmul_dev_n6_mc --exec-name P_CMUL_DEV_N6_EXEC --sealed-manifest /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M011/kernel/sealed-manifest.mutant.json --cap 8G --timeout 600 --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M011/kernel/capture --attempt-budget 1
sealed_capture_rc=5 status=killed_kernel_or_adjudicator closed=False tactic_exception=True adjudicator_rejected=True
cap.sh: preflight memory available_gb=67 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=613439 rc=5 sampled_group_peak_rss_kb=40200 max_process_vmhwm_kb=6356 elapsed_s=41.769
transcript exception: ANSWER_EXCEPTION: Failure("RAND_CONV: Not a combination")
transcript copy: research/experiments/xcii771/transcripts/M011.txt sha256=b8d9ab2886ed97d7b404f7f825d1d7b94581614f955a5913cbb09c2e3f783720
```

```text
$ python3 tools/attempt_ledger.py validate --ledger .bench/xcii771/M011/kernel/capture/attempt-ledger.json
attempts=1 final=1 outcome=refused hand_choice_count=0
attempt 1 constructor=ARM_MK_EXEC_RULE rc=0 adjudicator_rc=1 status=failed reason=adjudicator-rejected-rc-1 switch_kind=default automatic_retry=False manual_switch=False hand_choice=False transcript=/mnt/1tb_kingston/Tekmerion/.bench/xcii771/M011/kernel/capture/verdict.attempt1.transcript sha256=b8d9ab2886ed97d7b404f7f825d1d7b94581614f955a5913cbb09c2e3f783720 failure_class=tactic_exception message_bytes=435 message_lines=6
attempt_ledger: OK
$ python3 tools/attempt_budget.py check-ledger --ledger .bench/xcii771/M011/kernel/capture/attempt-ledger.json --budget 1 --target arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT
{"attempts":1,"budget":1,"failure_class_counts":{"tactic_exception":1},"ok":true,"outcome":"refused","problems":[]}
```

### M039

```text
$ /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 8G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_capture.sh --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --arch arm --statement /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --library-dir /mnt/1tb_kingston/Tekmerion/.bench/t111142/lib --extra-module dev_moduli_cmul --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M039/emit_hist.answer --object /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M039/kernel/M039.o --mc-name bignum_cmul_dev_n6_mc --exec-name P_CMUL_DEV_N6_EXEC --sealed-manifest /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M039/kernel/sealed-manifest.mutant.json --cap 8G --timeout 600 --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M039/kernel/capture --attempt-budget 1
sealed_capture_rc=5 status=killed_kernel_or_adjudicator closed=False tactic_exception=True adjudicator_rejected=True
cap.sh: preflight memory available_gb=67 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=616269 rc=5 sampled_group_peak_rss_kb=40104 max_process_vmhwm_kb=6300 elapsed_s=41.510
transcript exception: ANSWER_EXCEPTION: Failure("RAND_CONV: Not a combination")
transcript copy: research/experiments/xcii771/transcripts/M039.txt sha256=7dd39d0e259f8bc3cb0c581572459dab9ca73c64677055f2de78da3da3095e03
```

```text
$ python3 tools/attempt_ledger.py validate --ledger .bench/xcii771/M039/kernel/capture/attempt-ledger.json
attempts=1 final=1 outcome=refused hand_choice_count=0
attempt 1 constructor=ARM_MK_EXEC_RULE rc=0 adjudicator_rc=1 status=failed reason=adjudicator-rejected-rc-1 switch_kind=default automatic_retry=False manual_switch=False hand_choice=False transcript=/mnt/1tb_kingston/Tekmerion/.bench/xcii771/M039/kernel/capture/verdict.attempt1.transcript sha256=7dd39d0e259f8bc3cb0c581572459dab9ca73c64677055f2de78da3da3095e03 failure_class=tactic_exception message_bytes=435 message_lines=6
attempt_ledger: OK
$ python3 tools/attempt_budget.py check-ledger --ledger .bench/xcii771/M039/kernel/capture/attempt-ledger.json --budget 1 --target arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT
{"attempts":1,"budget":1,"failure_class_counts":{"tactic_exception":1},"ok":true,"outcome":"refused","problems":[]}
```

### M041

```text
$ /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 8G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_capture.sh --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --arch arm --statement /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --library-dir /mnt/1tb_kingston/Tekmerion/.bench/t111142/lib --extra-module dev_moduli_cmul --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M041/emit_hist.answer --object /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M041/kernel/M041.o --mc-name bignum_cmul_dev_n6_mc --exec-name P_CMUL_DEV_N6_EXEC --sealed-manifest /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M041/kernel/sealed-manifest.mutant.json --cap 8G --timeout 600 --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M041/kernel/capture --attempt-budget 1
sealed_capture_rc=5 status=killed_kernel_or_adjudicator closed=False tactic_exception=True adjudicator_rejected=True
cap.sh: preflight memory available_gb=67 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=618940 rc=5 sampled_group_peak_rss_kb=40296 max_process_vmhwm_kb=29576 elapsed_s=41.579
transcript exception: ANSWER_EXCEPTION: Failure("RAND_CONV: Not a combination")
transcript copy: research/experiments/xcii771/transcripts/M041.txt sha256=319a2ab618c28b7671ceceea0643a89864ea3cd778e63cb122719be61bdf784e
```

```text
$ python3 tools/attempt_ledger.py validate --ledger .bench/xcii771/M041/kernel/capture/attempt-ledger.json
attempts=1 final=1 outcome=refused hand_choice_count=0
attempt 1 constructor=ARM_MK_EXEC_RULE rc=0 adjudicator_rc=1 status=failed reason=adjudicator-rejected-rc-1 switch_kind=default automatic_retry=False manual_switch=False hand_choice=False transcript=/mnt/1tb_kingston/Tekmerion/.bench/xcii771/M041/kernel/capture/verdict.attempt1.transcript sha256=319a2ab618c28b7671ceceea0643a89864ea3cd778e63cb122719be61bdf784e failure_class=tactic_exception message_bytes=435 message_lines=6
attempt_ledger: OK
$ python3 tools/attempt_budget.py check-ledger --ledger .bench/xcii771/M041/kernel/capture/attempt-ledger.json --budget 1 --target arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT
{"attempts":1,"budget":1,"failure_class_counts":{"tactic_exception":1},"ok":true,"outcome":"refused","problems":[]}
```

### M053

```text
$ /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 8G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_capture.sh --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --arch arm --statement /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --library-dir /mnt/1tb_kingston/Tekmerion/.bench/t111142/lib --extra-module dev_moduli_cmul --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M053/emit_hist.answer --object /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M053/kernel/M053.o --mc-name bignum_cmul_dev_n6_mc --exec-name P_CMUL_DEV_N6_EXEC --sealed-manifest /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M053/kernel/sealed-manifest.mutant.json --cap 8G --timeout 600 --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M053/kernel/capture --attempt-budget 1
sealed_capture_rc=5 status=killed_kernel_or_adjudicator closed=False tactic_exception=True adjudicator_rejected=True
cap.sh: preflight memory available_gb=67 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=621626 rc=5 sampled_group_peak_rss_kb=39972 max_process_vmhwm_kb=24940 elapsed_s=41.179
transcript exception: ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")
transcript copy: research/experiments/xcii771/transcripts/M053.txt sha256=9c8b262590bef40be5c3cd0a29f6ec5f77b9a123065638ef89c92233ee5d01ad
```

```text
$ python3 tools/attempt_ledger.py validate --ledger .bench/xcii771/M053/kernel/capture/attempt-ledger.json
attempts=1 final=1 outcome=refused hand_choice_count=0
attempt 1 constructor=ARM_MK_EXEC_RULE rc=0 adjudicator_rc=1 status=failed reason=adjudicator-rejected-rc-1 switch_kind=default automatic_retry=False manual_switch=False hand_choice=False transcript=/mnt/1tb_kingston/Tekmerion/.bench/xcii771/M053/kernel/capture/verdict.attempt1.transcript sha256=9c8b262590bef40be5c3cd0a29f6ec5f77b9a123065638ef89c92233ee5d01ad failure_class=tactic_exception message_bytes=511 message_lines=6
attempt_ledger: OK
$ python3 tools/attempt_budget.py check-ledger --ledger .bench/xcii771/M053/kernel/capture/attempt-ledger.json --budget 1 --target arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT
{"attempts":1,"budget":1,"failure_class_counts":{"tactic_exception":1},"ok":true,"outcome":"refused","problems":[]}
```

### M080

```text
$ /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 8G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_capture.sh --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --arch arm --statement /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --library-dir /mnt/1tb_kingston/Tekmerion/.bench/t111142/lib --extra-module dev_moduli_cmul --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M080/emit_hist.answer --object /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M080/kernel/M080.o --mc-name bignum_cmul_dev_n6_mc --exec-name P_CMUL_DEV_N6_EXEC --sealed-manifest /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M080/kernel/sealed-manifest.mutant.json --cap 8G --timeout 600 --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M080/kernel/capture --attempt-budget 1
sealed_capture_rc=5 status=killed_kernel_or_adjudicator closed=False tactic_exception=True adjudicator_rejected=True
cap.sh: preflight memory available_gb=67 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=624431 rc=5 sampled_group_peak_rss_kb=40224 max_process_vmhwm_kb=6296 elapsed_s=41.302
transcript exception: ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")
transcript copy: research/experiments/xcii771/transcripts/M080.txt sha256=479ea7a2f9d3936932453c0ef26db1f5f6e7f0c2110253ed3cefdece42ebf02d
```

```text
$ python3 tools/attempt_ledger.py validate --ledger .bench/xcii771/M080/kernel/capture/attempt-ledger.json
attempts=1 final=1 outcome=refused hand_choice_count=0
attempt 1 constructor=ARM_MK_EXEC_RULE rc=0 adjudicator_rc=1 status=failed reason=adjudicator-rejected-rc-1 switch_kind=default automatic_retry=False manual_switch=False hand_choice=False transcript=/mnt/1tb_kingston/Tekmerion/.bench/xcii771/M080/kernel/capture/verdict.attempt1.transcript sha256=479ea7a2f9d3936932453c0ef26db1f5f6e7f0c2110253ed3cefdece42ebf02d failure_class=tactic_exception message_bytes=511 message_lines=6
attempt_ledger: OK
$ python3 tools/attempt_budget.py check-ledger --ledger .bench/xcii771/M080/kernel/capture/attempt-ledger.json --budget 1 --target arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT
{"attempts":1,"budget":1,"failure_class_counts":{"tactic_exception":1},"ok":true,"outcome":"refused","problems":[]}
```

### M081

```text
$ /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 8G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_capture.sh --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --arch arm --statement /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --library-dir /mnt/1tb_kingston/Tekmerion/.bench/t111142/lib --extra-module dev_moduli_cmul --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M081/emit_hist.answer --object /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M081/kernel/M081.o --mc-name bignum_cmul_dev_n6_mc --exec-name P_CMUL_DEV_N6_EXEC --sealed-manifest /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M081/kernel/sealed-manifest.mutant.json --cap 8G --timeout 600 --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M081/kernel/capture --attempt-budget 1
sealed_capture_rc=5 status=killed_kernel_or_adjudicator closed=False tactic_exception=True adjudicator_rejected=True
cap.sh: preflight memory available_gb=67 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=627249 rc=5 sampled_group_peak_rss_kb=39700 max_process_vmhwm_kb=6180 elapsed_s=41.389
transcript exception: ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")
transcript copy: research/experiments/xcii771/transcripts/M081.txt sha256=ea331fc763051aac42da542b2371b6712cc6c11e31fd7bf85764f8e87e5d6e06
```

```text
$ python3 tools/attempt_ledger.py validate --ledger .bench/xcii771/M081/kernel/capture/attempt-ledger.json
attempts=1 final=1 outcome=refused hand_choice_count=0
attempt 1 constructor=ARM_MK_EXEC_RULE rc=0 adjudicator_rc=1 status=failed reason=adjudicator-rejected-rc-1 switch_kind=default automatic_retry=False manual_switch=False hand_choice=False transcript=/mnt/1tb_kingston/Tekmerion/.bench/xcii771/M081/kernel/capture/verdict.attempt1.transcript sha256=ea331fc763051aac42da542b2371b6712cc6c11e31fd7bf85764f8e87e5d6e06 failure_class=tactic_exception message_bytes=511 message_lines=6
attempt_ledger: OK
$ python3 tools/attempt_budget.py check-ledger --ledger .bench/xcii771/M081/kernel/capture/attempt-ledger.json --budget 1 --target arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT
{"attempts":1,"budget":1,"failure_class_counts":{"tactic_exception":1},"ok":true,"outcome":"refused","problems":[]}
```

### M083

```text
$ /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 8G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_capture.sh --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --arch arm --statement /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --library-dir /mnt/1tb_kingston/Tekmerion/.bench/t111142/lib --extra-module dev_moduli_cmul --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M083/emit_hist.answer --object /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M083/kernel/M083.o --mc-name bignum_cmul_dev_n6_mc --exec-name P_CMUL_DEV_N6_EXEC --sealed-manifest /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M083/kernel/sealed-manifest.mutant.json --cap 8G --timeout 600 --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M083/kernel/capture --attempt-budget 1
sealed_capture_rc=5 status=killed_kernel_or_adjudicator closed=False tactic_exception=True adjudicator_rejected=True
cap.sh: preflight memory available_gb=67 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=629880 rc=5 sampled_group_peak_rss_kb=39948 max_process_vmhwm_kb=6260 elapsed_s=41.421
transcript exception: ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")
transcript copy: research/experiments/xcii771/transcripts/M083.txt sha256=c34c6a3f83ad28f3642b8707844da35d0e04bf49cd1f936b1b07e8b42f171f67
```

```text
$ python3 tools/attempt_ledger.py validate --ledger .bench/xcii771/M083/kernel/capture/attempt-ledger.json
attempts=1 final=1 outcome=refused hand_choice_count=0
attempt 1 constructor=ARM_MK_EXEC_RULE rc=0 adjudicator_rc=1 status=failed reason=adjudicator-rejected-rc-1 switch_kind=default automatic_retry=False manual_switch=False hand_choice=False transcript=/mnt/1tb_kingston/Tekmerion/.bench/xcii771/M083/kernel/capture/verdict.attempt1.transcript sha256=c34c6a3f83ad28f3642b8707844da35d0e04bf49cd1f936b1b07e8b42f171f67 failure_class=tactic_exception message_bytes=511 message_lines=6
attempt_ledger: OK
$ python3 tools/attempt_budget.py check-ledger --ledger .bench/xcii771/M083/kernel/capture/attempt-ledger.json --budget 1 --target arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT
{"attempts":1,"budget":1,"failure_class_counts":{"tactic_exception":1},"ok":true,"outcome":"refused","problems":[]}
```

### M086

```text
$ /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 8G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_capture.sh --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --arch arm --statement /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --library-dir /mnt/1tb_kingston/Tekmerion/.bench/t111142/lib --extra-module dev_moduli_cmul --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M086/emit_hist.answer --object /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M086/kernel/M086.o --mc-name bignum_cmul_dev_n6_mc --exec-name P_CMUL_DEV_N6_EXEC --sealed-manifest /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M086/kernel/sealed-manifest.mutant.json --cap 8G --timeout 600 --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M086/kernel/capture --attempt-budget 1
sealed_capture_rc=5 status=killed_kernel_or_adjudicator closed=False tactic_exception=True adjudicator_rejected=True
cap.sh: preflight memory available_gb=67 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=632489 rc=5 sampled_group_peak_rss_kb=40144 max_process_vmhwm_kb=23380 elapsed_s=41.627
transcript exception: ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")
transcript copy: research/experiments/xcii771/transcripts/M086.txt sha256=a0e92568bceb297a771db9cb674a366b6c5991374f8b749322f03ee5f989a019
```

```text
$ python3 tools/attempt_ledger.py validate --ledger .bench/xcii771/M086/kernel/capture/attempt-ledger.json
attempts=1 final=1 outcome=refused hand_choice_count=0
attempt 1 constructor=ARM_MK_EXEC_RULE rc=0 adjudicator_rc=1 status=failed reason=adjudicator-rejected-rc-1 switch_kind=default automatic_retry=False manual_switch=False hand_choice=False transcript=/mnt/1tb_kingston/Tekmerion/.bench/xcii771/M086/kernel/capture/verdict.attempt1.transcript sha256=a0e92568bceb297a771db9cb674a366b6c5991374f8b749322f03ee5f989a019 failure_class=tactic_exception message_bytes=511 message_lines=6
attempt_ledger: OK
$ python3 tools/attempt_budget.py check-ledger --ledger .bench/xcii771/M086/kernel/capture/attempt-ledger.json --budget 1 --target arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT
{"attempts":1,"budget":1,"failure_class_counts":{"tactic_exception":1},"ok":true,"outcome":"refused","problems":[]}
```

### M100

```text
$ /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 8G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_capture.sh --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --arch arm --statement /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/query_cmul_dev_n6.txt --library-dir /mnt/1tb_kingston/Tekmerion/.bench/t111142/lib --extra-module dev_moduli_cmul --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M100/emit_hist.answer --object /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M100/kernel/M100.o --mc-name bignum_cmul_dev_n6_mc --exec-name P_CMUL_DEV_N6_EXEC --sealed-manifest /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M100/kernel/sealed-manifest.mutant.json --cap 8G --timeout 600 --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii771/M100/kernel/capture --attempt-budget 1
sealed_capture_rc=5 status=killed_kernel_or_adjudicator closed=False tactic_exception=True adjudicator_rejected=True
cap.sh: preflight memory available_gb=67 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=635132 rc=5 sampled_group_peak_rss_kb=40060 max_process_vmhwm_kb=24024 elapsed_s=41.694
transcript exception: ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")
transcript copy: research/experiments/xcii771/transcripts/M100.txt sha256=21b41f403aeba89d6846de1f09e1c82d4c8a75d4877a229765ebcf7b812511e3
```

```text
$ python3 tools/attempt_ledger.py validate --ledger .bench/xcii771/M100/kernel/capture/attempt-ledger.json
attempts=1 final=1 outcome=refused hand_choice_count=0
attempt 1 constructor=ARM_MK_EXEC_RULE rc=0 adjudicator_rc=1 status=failed reason=adjudicator-rejected-rc-1 switch_kind=default automatic_retry=False manual_switch=False hand_choice=False transcript=/mnt/1tb_kingston/Tekmerion/.bench/xcii771/M100/kernel/capture/verdict.attempt1.transcript sha256=21b41f403aeba89d6846de1f09e1c82d4c8a75d4877a229765ebcf7b812511e3 failure_class=tactic_exception message_bytes=511 message_lines=6
attempt_ledger: OK
$ python3 tools/attempt_budget.py check-ledger --ledger .bench/xcii771/M100/kernel/capture/attempt-ledger.json --budget 1 --target arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT
{"attempts":1,"budget":1,"failure_class_counts":{"tactic_exception":1},"ok":true,"outcome":"refused","problems":[]}
```


### Actual transcript tail excerpts around the exception

`M011`:

```text
CPU time (user): 0.004177
CPU time (user): 0.008651
ANSWER_EXCEPTION: Failure("RAND_CONV: Not a combination")
===TACTIC EXCEPTION===
Failure("RAND_CONV: Not a combination")
===RESIDUAL===
1 subgoal (1 total)
```

`M039`:

```text
CPU time (user): 0.004257
CPU time (user): 0.008634
ANSWER_EXCEPTION: Failure("RAND_CONV: Not a combination")
===TACTIC EXCEPTION===
Failure("RAND_CONV: Not a combination")
===RESIDUAL===
1 subgoal (1 total)
```

`M041`:

```text
CPU time (user): 0.004257
CPU time (user): 0.008593
ANSWER_EXCEPTION: Failure("RAND_CONV: Not a combination")
===TACTIC EXCEPTION===
Failure("RAND_CONV: Not a combination")
===RESIDUAL===
1 subgoal (1 total)
```

`M053`:

```text
CPU time (user): 0.004134
CPU time (user): 0.008521
ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")
===TACTIC EXCEPTION===
Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")
===RESIDUAL===
1 subgoal (1 total)
```

`M080`:

```text
CPU time (user): 0.004243
CPU time (user): 0.008792
ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")
===TACTIC EXCEPTION===
Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")
===RESIDUAL===
1 subgoal (1 total)
```

`M081`:

```text
CPU time (user): 0.004264
CPU time (user): 0.008791
ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")
===TACTIC EXCEPTION===
Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")
===RESIDUAL===
1 subgoal (1 total)
```

`M083`:

```text
CPU time (user): 0.00414
CPU time (user): 0.008636
ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")
===TACTIC EXCEPTION===
Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")
===RESIDUAL===
1 subgoal (1 total)
```

`M086`:

```text
CPU time (user): 0.004152
CPU time (user): 0.008604
ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")
===TACTIC EXCEPTION===
Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")
===RESIDUAL===
1 subgoal (1 total)
```

`M100`:

```text
CPU time (user): 0.004399
CPU time (user): 0.009417
ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")
===TACTIC EXCEPTION===
Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")
===RESIDUAL===
1 subgoal (1 total)
```

## 6. Defect ledger and observed weakness

All nine entries are recorded in `research/experiments/xcii771/defect-ledger.json` with `equivalence_confirmed_by_emission_and_kernel: false` and status `not_closed_emission_kernel_weakness`. The exact observed defect for every survivor is:

| mutant | mutation | archived emitted sha256 | bytes | current emission rc | kernel rc | exception |
|---|---|---|---:|---:|---:|---|
| M011 | drop instruction 10: adc	x22, x22, xzr | `f6bd0a8ca54fe1b49a3aa3ac4dbd2d19e24b0dd92c5b2501ec4ebb134bdebf4f` | 447958 | 1 | 5 | `ANSWER_EXCEPTION: Failure("RAND_CONV: Not a combination")` |
| M039 | drop instruction 38: umulh	x22, x8, x1 | `78520fd13b3b853aea1f4443dd18dbc0c4b98f650d66ce3317e7d0ee9bbb2d8d` | 447958 | 1 | 5 | `ANSWER_EXCEPTION: Failure("RAND_CONV: Not a combination")` |
| M041 | drop instruction 40: adc	x22, x22, xzr | `78520fd13b3b853aea1f4443dd18dbc0c4b98f650d66ce3317e7d0ee9bbb2d8d` | 447958 | 1 | 5 | `ANSWER_EXCEPTION: Failure("RAND_CONV: Not a combination")` |
| M053 | flip instruction 10: adc	x22, x22, xzr -> add x22, x22, xzr | `0192a91366002abceba16ed14593b73f68797d68e25a26f87f5c73ded1c129cd` | 447958 | 1 | 5 | `ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")` |
| M080 | flip instruction 37: mul	x21, x8, x1 -> umulh x21, x8, x1 | `b7474e4217837e06c63bdc2bd2acd98348b03beccbb8880253874d46275b83d4` | 447961 | 1 | 5 | `ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")` |
| M081 | flip instruction 38: umulh	x22, x8, x1 -> mul x22, x8, x1 | `b7474e4217837e06c63bdc2bd2acd98348b03beccbb8880253874d46275b83d4` | 447961 | 1 | 5 | `ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")` |
| M083 | flip instruction 40: adc	x22, x22, xzr -> add x22, x22, xzr | `ca1739eef7dc83f1ff52b2489dd3129ae631786273fbdd97c54c5a38846a454f` | 447958 | 1 | 5 | `ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")` |
| M086 | swap dependent instructions 10,11: adc	x22, x22, xzr ; mov	x20, x22 | `a09dcc9165e7e90b8ad979fa429e381d3eb75d99da0c7e670197b65bd6a5e773` | 447961 | 1 | 5 | `ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")` |
| M100 | swap dependent instructions 39,40: adds	x21, x21, x20 ; adc	x22, x22, xzr | `b7474e4217837e06c63bdc2bd2acd98348b03beccbb8880253874d46275b83d4` | 447961 | 1 | 5 | `ANSWER_EXCEPTION: Failure("BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'")` |

Concrete fragile constructor/specification weakness: the committed row query uses the legacy product-below-modulus guard `a < 2 EXP 320`, while the T11.115.3 frozen emitter and current `tools/bridge_cmul.ml` require the full-reduction guard `a < p_cmul_dev_n6`. The current frozen emitter therefore refuses the row and all its mutants. The archived XCII.716 emitter no longer reproduces the pinned answer because it inlines the revised `tools/bridge_cmul.ml`; its newly emitted answers are rejected by the kernel (`RAND_CONV: Not a combination` for `M011`, `M039`, `M041`; `BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'` for the other six). The fast-model equivalence claims remain unconfirmed by emission+kernel; no general equivalence beyond the stated row/precondition is claimed.

Tooling incident recorded honestly in `research/experiments/xcii771/tooling-incident-M011.json`: the first M011 invocation used a relative `--workdir`; `sealed_capture.sh` changed directory into the workdir and then invoked a doubled relative `sealed.exe` path, exiting rc=127 before the kernel launched. `tools/mutation_harness.py` now resolves paths to absolute; the preserved failed ledger and the fresh preregistered budget-1 M011 outcome are both recorded.

## 7. Tooling changes and tests

- `tools/sealed_capture.sh`: additive `--attempt-budget <n>`; when given, preregisters the budget in `attempt-ledger.json` via `attempt_ledger.py init` before the kernel run and passes `--attempt-budget` to every recorded attempt. Absent flag is unchanged.
- `tools/attempt_ledger.py`: additive `init` subcommand creating an empty ledger with optional positive-integer `attempt_budget`, refusing to overwrite an existing ledger. Existing record/finalize/validate paths unchanged.
- `tools/mutation_harness.py`: additive `emission` mode and `emission_capture_one` helper; `kernel` mode accepts `--attempt-budget`; all workdir/input paths are resolved to absolute before invoking sealed capture. Existing modes remain backwards compatible.
- `tests/test_mutation_harness.py`: added tests for emission success/refusal recording, parser `--attempt-budget`, sealed-capture early budget validation, and ledger init/preregistration/overspend.
- `tests/test_xcii771_mutation_survivors.py`: permanent tests for all nine emission/kernel outcomes, exact exception classes, transcript digests, budget-1 ledger validation, defect ledger completeness, and the 8 MiB blob bound.
- Orchestrator follow-up: `tools/attempt_budget.py` now scans the xcii771 mutation kernel results and attempt-ledger copies; `research/axis-a/kernel-attempt-budget-table.{json,md}` includes all nine `xcii771:kernel/*` rows with `attempt_budget=1` recorded, `attempts=1`, `failure_classes=[tactic_exception]`, `failure_information_present=true`, and updated totals (`rows=20`, `attempts=19`, `closes=5`, `refused=14`). `tests/test_attempt_budget.py` asserts those rows.

Focused permanent tests (actual output tail):

```text
$ python3 -m unittest tests.test_mutation_harness tests.test_xcii771_mutation_survivors tests.test_attempt_budget tests.test_t11_118_7_attempt_ledger -v
test_structural_retry_decision_and_no_task_specialisation (tests.test_t11_118_7_attempt_ledger.AttemptLedgerTests.test_structural_retry_decision_and_no_task_specialisation) ... ok

----------------------------------------------------------------------
Ran 34 tests in 1.796s

OK
```

Relevant tool checks (actual output):

```text
$ python3 tools/attempt_budget.py table --check
attempt_budget_table: check=ok rows=20 attempts=19 closes=5 json=research/axis-a/kernel-attempt-budget-table.json md=research/axis-a/kernel-attempt-budget-table.md
rc=0
$ python3 tools/template_provenance.py --check
template_provenance: OK templates=81 consulted=44 pre_lock_unknown=31 unknown_needs_review=0 rows=279 rows_matched=108 tags=ok schema=ok records=ok census=ok
rc=0
$ python3 tools/attempt_budget.py validate-protocol --protocol research/sealed/attempt-budget-protocol.json
{"default_attempt_budget":1,"failure_classes":["structural_signature","tactic_exception","adjudicator_rejection","process_failure","other"],"max_message_bytes":4096,"max_message_lines":64,"ok":true,"problems":[],"protocol_id":"kernel-attempt-budget-v1","schema":"tekmerion.kernel-attempt-budget-protocol/v1"}
rc=0
```

No `src/**` file, `Cargo.toml`/`Cargo.lock`, `research/sealed/frozen.json`, artifact, OTS, coverage/evidence-dimension ledger, answer/ledger, historical receipt/experiment, `README.md`, `SOUNDNESS.md` or `TODO.md` was changed. The orchestrator owns git; this subagent did not commit or push.

## 8. Bounded prior-art check

Local mutation-testing receipts checked: `research/receipts/xcii747-mutation-harness.md` (this harness and nine survivors), `research/receipts/xcii464-register-mutations.md` (emission-only register mutations; 23 emitted / 27 refused), `research/receipts/ix-o9-guard-mutation.md` (equivalent-mutant table), and `research/receipts/xxv-e-mutation-operator2.md` (silent-acceptance vs reachability operators).

Public references fetched (no private data uploaded):

- https://en.wikipedia.org/wiki/Mutation_testing (oldid 1390760576): "However, there are cases where it is not possible to find a test case that could kill this mutant. The resulting program is behaviorally equivalent to the original one. Such mutants are called equivalent mutants." and "Equivalent mutants detection is one of the biggest obstacles to practical usage of mutation testing."
- https://pitest.org/quickstart/mutators/ : "The operators are largely designed to be stable (i.e not be too easy to detect) and minimise the number of equivalent mutations that they generate."

## 9. New evidence file sizes and digests (all below 8,388,608 B)

| path | bytes | sha256 |
|---|---:|---|
| `research/experiments/xcii771/README.md` | 6495 | `e30b3852b125d5eb6c2cce5645eb39d3e4d6baa85f71c77c76544130279ad425` |
| `research/experiments/xcii771/attempt-ledgers/M011.json` | 1337 | `99be65738404fb42e1439a142070314eda2326a0134c2d6ba2b6f78530969de7` |
| `research/experiments/xcii771/attempt-ledgers/M039.json` | 1337 | `7fc8bc3c2f0c4fd6dbe0caae51078cb54bd5a4e149a89f2d1e940b9728913ade` |
| `research/experiments/xcii771/attempt-ledgers/M041.json` | 1337 | `3c6022600989860c220e061061132cbdf0c4d85e0235ac9529e6f722b871a10b` |
| `research/experiments/xcii771/attempt-ledgers/M053.json` | 1337 | `e76b12e78b910cf5c37fac519505dfee3a474c31083bf645cb37e93ecb32ec56` |
| `research/experiments/xcii771/attempt-ledgers/M080.json` | 1337 | `7faa8a85ad9bc073b899828c2d297cea2477adfca6c7d803b349551b39dea9b5` |
| `research/experiments/xcii771/attempt-ledgers/M081.json` | 1337 | `d7e3bf23c534a6fed3e7d8999512c81facff976da721dd64632263a668942133` |
| `research/experiments/xcii771/attempt-ledgers/M083.json` | 1337 | `6852952eb36862d9f5643728e7894414cfda1b2594a47aff0fc22a0e86d723be` |
| `research/experiments/xcii771/attempt-ledgers/M086.json` | 1337 | `a856db59b34ca6e183c277d4e7ea53e6c1b66ffea027de8b1612d5ff3b3714aa` |
| `research/experiments/xcii771/attempt-ledgers/M100.json` | 1337 | `12ac1197aefcbc4c3a7ea7416216968db086d72bae6d1a0e51795e4231847484` |
| `research/experiments/xcii771/defect-ledger.json` | 18930 | `54befb74d2deb2afb0227299ff8802c7f5c0e366c3405467d6317538be88be68` |
| `research/experiments/xcii771/emission-results.json` | 29647 | `953dc84586511e8ea1f331f09612e8ddd8620ae78dedef1f514c612ead38ba38` |
| `research/experiments/xcii771/kernel/M011.json` | 5369 | `aa2a27a41ffeb504732dd1df4f51c34b8ec5a04c89b1e507b05c36b0a96e8f40` |
| `research/experiments/xcii771/kernel/M039.json` | 5371 | `c2ef7b5fbe421065b26796d244f25b3d94c853b6108a9a337e27f5af6c95b5b5` |
| `research/experiments/xcii771/kernel/M041.json` | 5370 | `9510db21bc4f2c3ff22529f919058fa5656c7431b8d0b4fdf40775a97bcda949` |
| `research/experiments/xcii771/kernel/M053.json` | 5399 | `0821c3f4ffee97a1ea6ac52f41a09e26ad85edf099b393667e01bd1592a8650d` |
| `research/experiments/xcii771/kernel/M080.json` | 5394 | `f8de734a76576f17decf7917ba6f0ef7f88e27b86d59633614c43f21e7b21c80` |
| `research/experiments/xcii771/kernel/M081.json` | 5396 | `5aaeb8d8b527cd5c4301f075ea0bdb53281776d85100483a6df6b98b377ffc55` |
| `research/experiments/xcii771/kernel/M083.json` | 5398 | `f515477dbc9a4639729a098200c5021793993552082dbbd1ae2da2d7eacdbb11` |
| `research/experiments/xcii771/kernel/M086.json` | 5459 | `a7941d139d60fb79e88d03fc0e216c962540cb3a95203e9ac5a37d7747f2038b` |
| `research/experiments/xcii771/kernel/M100.json` | 5478 | `b16172e887147f3f2cbd5e3f523e9bd6142a05caa2f2610cf3b59d737372c3aa` |
| `research/experiments/xcii771/mutants.json` | 8894 | `a6c540f9f95ad8ee7a205056ab84c8c9ed2b30573ebe41599c042e3fff748eee` |
| `research/experiments/xcii771/results.json` | 51466 | `06da4b37e9f6898017582a06d6864c66cc198db233795941857659b507dbafee` |
| `research/experiments/xcii771/tooling-incident-M011.json` | 3181 | `0ba55df711a57a535d90056e865f45183a4126b8d0c2ea45d6e00664a32b31fc` |
| `research/experiments/xcii771/transcripts/M011.txt` | 786880 | `b8d9ab2886ed97d7b404f7f825d1d7b94581614f955a5913cbb09c2e3f783720` |
| `research/experiments/xcii771/transcripts/M039.txt` | 786875 | `7dd39d0e259f8bc3cb0c581572459dab9ca73c64677055f2de78da3da3095e03` |
| `research/experiments/xcii771/transcripts/M041.txt` | 786912 | `319a2ab618c28b7671ceceea0643a89864ea3cd778e63cb122719be61bdf784e` |
| `research/experiments/xcii771/transcripts/M053.txt` | 786964 | `9c8b262590bef40be5c3cd0a29f6ec5f77b9a123065638ef89c92233ee5d01ad` |
| `research/experiments/xcii771/transcripts/M080.txt` | 786943 | `479ea7a2f9d3936932453c0ef26db1f5f6e7f0c2110253ed3cefdece42ebf02d` |
| `research/experiments/xcii771/transcripts/M081.txt` | 786961 | `ea331fc763051aac42da542b2371b6712cc6c11e31fd7bf85764f8e87e5d6e06` |
| `research/experiments/xcii771/transcripts/M083.txt` | 786936 | `c34c6a3f83ad28f3642b8707844da35d0e04bf49cd1f936b1b07e8b42f171f67` |
| `research/experiments/xcii771/transcripts/M086.txt` | 787035 | `a0e92568bceb297a771db9cb674a366b6c5991374f8b749322f03ee5f989a019` |
| `research/experiments/xcii771/transcripts/M100.txt` | 786979 | `21b41f403aeba89d6846de1f09e1c82d4c8a75d4877a229765ebcf7b812511e3` |
| `tests/test_xcii771_mutation_survivors.py` | 11012 | `0a860f5ca3371512dc5031c9ec024b8f70eae797adab914e706b5daaac542c61` |
| `tests/test_mutation_harness.py` | 27890 | `a8a5fa5791c954e6e3d249cdeb4f4beb05941ad6199e1291a73bbaab3b6ec5f1` |
| `tools/mutation_harness.py` | 74267 | `b57cd0afbc1bd8d4aa94309614de0053af4f08e39b811500403e48ac44a30723` |
| `tools/attempt_ledger.py` | 49863 | `1a4204392663da5452127448c5c82435a19078c435e74c122c943a3fa035829d` |
| `tools/sealed_capture.sh` | 37265 | `3a06c6745af6d19459c60566692a081dcdc023a8afe973a469f02961257e6a9b` |

Maximum blob size among the listed files: 787035 B (< 8,388,608 B).

## 10. Repository status and final receipt lint

Start of task (`git --no-optional-locks status --short --branch` before any edits):

```text
## staging...origin/staging [ahead 306]
```

End of task (`git --no-optional-locks status --short --branch` after all evidence and this receipt were added):

```text
## staging...origin/staging [ahead 306]
 M tests/test_mutation_harness.py
 M tools/attempt_ledger.py
 M tools/mutation_harness.py
 M tools/sealed_capture.sh
?? research/experiments/xcii771/
?? research/receipts/xcii771-mutation-survivors-kernel.md
?? tests/test_xcii771_mutation_survivors.py
```

Final `python3 tools/receipt_lint.py` output (run after this receipt and the status edit were written):

```text
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```
