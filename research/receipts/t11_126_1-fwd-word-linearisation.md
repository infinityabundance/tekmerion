# T11.126.1 / T11.126.2 — generic word-op linearisation, carry rows, bounded split fallback

- **Date:** 2026-12-20
- **Base:** `staging` at `5800480eb984dfc8295c441609a7af689c0b28a5`
- **Scope:** T11.126.1 (generic kernel-checked carry rows and word-op
  linearisation in `tools/bridge_fwd_mont.ml`) and T11.126.2 (remove the 75
  `FWD_UNCERTIFIABLE_ATOM` refusals on development `tomont_p384`, or report the
  exact next blocker; bound any split fallback to <=4).
- **Constraints observed:** pinned answer hash/size only
  (`7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901`,
  428,057 B, `text_read=false`); `research/axis-a/proof-consultations.jsonl`
  remains 0 lines, sha256
  `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`;
  no protected proof path or answer text was read/printed; pinned/frozen/sealed
  evidence was not modified; one heavy process at a time; `free -g` checked
  before each run (`measurements/free_before_dev.txt`,
  `measurements/free_before_target.txt`); `research/receipts/t11_126_1-measurements/tomont_p384_trace.reference.txt`
  records the out-of-band location/hash of the 42,756,991-byte target
  measurement JSON (over the 8 MiB evidence blob cap).

## Files changed

- `tools/bridge_fwd_mont.ml`
- `tests/bridge_fwd_cert_selftest.sh`
- `tests/bridge_fwd_cert_selftest_driver.ml`
- `tests/test_bridge_fwd_cert.py`
- `research/receipts/t11_126_1-fwd-word-linearisation.md` (this receipt)
- `research/receipts/t11_126_1-measurements/` (files below; largest 2.1 MB)

## Generic facts / linearisation implemented

All facts are proved once generically in `FWD_WORD_STANDALONE` from the HOL
Light word library; no target/modulus/atom special case, no new axiom or oracle,
no unchecked native computation.

- Carry telescopes `FWD_WC_TEL_2`, `FWD_WC_TEL_3` (two/three limb weighted-sum
  carry rows eliminate the shared incoming carry into the limb aggregate).
- `FWD_BITVAL_TRUE`, `FWD_BITVAL_FALSE`: boolean branch/flag facts are turned
  into int equalities `&(bitval b) = &1` / `&0`, so they enter the linear row
  system (`fwd_bool_fact_rows`).
- `FWD_VAL_WORD_NOT_ZERO`, `FWD_VAL_WORD_NOT`, `FWD_VAL_WORD_NOT_CONST`:
  `word_not` linearisation, including constant `word_not (word m)` with
  `m < 2 EXP dimindex(:N)` and the all-ones constant (value 0 case).
- `FWD_MASK_AND_EQ`, `FWD_MASK_AND_WORD`, `FWD_MASK_AND_WORD_SYM`: constant
  mask `word_and` on a `word_neg(word(bitval b))` selection value.
- `FWD_VAL_WORD_AND_BINARY`: constant-mask `word_and (word m) x` when
  `&(val x) = &(bitval b)` gives `&(m MOD 2) * &(bitval b)`; the proof was
  repaired (correct `BOOL_CASES_TAC` branch order and explicit `MOD_LT_EQ_LT` /
  `VAL_WORD_EQ` steps). Symbolic `word_and` / `word_xor` remain explicitly
  refused by `FWD_WORD_OP_REFUSED`.
- `FWD_VAL_DIVMOD_SUBWORD`, `FWD_VAL_SHL_LOW`, `FWD_VAL_SUBWORD_JOIN_SPLIT`,
  `FWD_VAL_USHR_HI_INT`, `FWD_VAL_SUBWORD_HI`, `FWD_VAL_SUBWORD_LT`,
  `FWD_VAL_WORD_SUB_ZERO`, `FWD_VAL_WORD_NE_ZERO`, `FWD_INT_QUOTIENT_NONNEG`:
  exact defining rows / quotient-remainder bounds for `word_shl`, `word_ushr`,
  `word_subword`, and `word_sub (word 0) v`; integer rounding handles the
  bounded quotient/remainder auxiliaries.
- The decoded weighted-sum carry rows already present in the decoded state are
  consumed by `fwd_linearise_decoded`; `fwd_bool_fact_rows` adds the boolean
  fact rows and `fwd_ineq_ths` threads integer inequality hypotheses into atom
  forcing (`fwd_extra_ineq_ths`).
- Bounded split fallback: `fwd_split_limit = 4`, `fwd_split_plan` refuses
  >limit bit atoms (`FWD_SPLIT_LIMIT`), `fwd_prove_w_lt_p` splits only binary
  bitval candidates up to 4 levels (budget 64), and `solve_residual` raises a
  bounded split request only for residual atoms certified in `0..1`; the close
  proof is re-run under the assumed 0/1 equality and combined with
  `DISJ_CASES` over `FWD_INT_BINARY_CASES`. Beyond the limit it fails closed
  with `FWD_SPLIT_LIMIT`. Forced atoms are removed from the unit-elimination
  protected `free_atoms` set so their equality rows eliminate them from the
  residual.

## Development `tomont_p384` — before / after

Command (decision 0028, cgroup-only reserve policy, cap 23G):

```bash
python3 tools/tomont_memory_diagnosis.py --workload tomont_p384_trace --kind spent \
  --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm --op tomont \
  --query research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
  --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
  --statement research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
  --theorem BIGNUM_TOMONT_P384_CORRECT \
  --manifest research/sealed/reserve3/attempt2/harness-manifest-jail.json \
  --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC \
  --spent-manifest research/receipts/t11_123_1-spent-dev-manifest.json \
  --workdir .bench/t11_126_1/run56 \
  --full-gc off --trace --skip-decoded --objects 0 --top-relations 1 \
  --cap 23G --policy reserve --reserve 8G \
  --decision research/decisions/0028-development-tomont-p384-memory-diagnosis-cap.md \
  --inner-timeout 240 --outer-timeout 320 --limb-width 6 \
  --pinned-answer .bench/t1111185/emission/answer.txt \
  --out .bench/t11_126_1/run56.json
```

Metric sources: T11.124.1 baseline
`research/receipts/t11_124_1-measurements/tomont_p384_trace.json`; candidate
out-of-band `.bench/t11_126_1/run56.json` (sha256
`adee97b66f9227d2b3841ce1087e3acdc138d53cb146d138e7deed76e947a200`,
42,756,991 B) and `research/receipts/t11_126_1-measurements/refusal_lines.txt`.

| Metric | T11.124.1 baseline | T11.126.1 `run56` |
|---|---:|---:|
| outcome | rc 5, `FWD_UNCERTIFIABLE_ATOM: 75 of 75 residual quotient atoms not decidable to 0/1` | rc 5, `FWD_UNCERTIFIABLE_ATOM: residual not divisible by modulus after forcing (atoms 8)` |
| `checked` / verdict line | false / none | false / none |
| markers | 382 | 11,542 |
| outer `bridge:entry` / `bridge:done` | not recorded in baseline table | 5 / 4 |
| `bad_nonempty` / `force_atom:entry` markers | 75 / 75 | 4 / 6 (sums over marker labels) |
| max marker `gc_live_bytes` | 443,809,128 | 695,703,512 |
| max marker `gc_alloc_bytes` | 142,850,511,224 | 221,942,491,608 |
| `rss_summary.max_bytes` / `max_peak_bytes` | 554,663,936 / — | 935,170,048 / 937,381,888 |
| cgroup `memory.peak_bytes` | 556,765,184 | 937,381,888 |
| outer elapsed_s (`cap.sh`) | 62.091 | 249.313 |
| `phase_answer` bytes / sha256 | 466,770 / `fe7e9c5d...` | 529,788 / `ca738b054088129b2c9171a3e17cc000bf59bd0c61e278e746732a7deda014e1` |
| `patched_answer` bytes / sha256 | 466,770 / — | 534,453 / `05df7f95d555b535d24ec7ae02a25b37c19cc862c15c80a82a50edd4feae1497` |

Actual failure diagnostic (`measurements/refusal_lines.txt`, from the final
`run56` transcript):

```text
34411:ANSWER_EXCEPTION: Failure("FWD_UNCERTIFIABLE_ATOM: residual not divisible by modulus after forcing (atoms 8)")
```

An intermediate diagnostic revision (run51, before the final cleanup) reported
the split branch reached by the bounded fallback:

```text
extra=[&(bitval carry_s78) = &0; &(bitval carry_s66) = &1]
```

## Private development witness `dev_real_p384`

Exact T11.124.1 baseline command (default 2G policy for gate comparability; the
2G cap is below the 16G threshold and does not require decision 0028 per point
5 of that decision; the earlier decision-0028-policy witness run
`.bench/t11_126_1/dev_real_p384.json` also returned `checked`).

```bash
python3 tools/tomont_memory_diagnosis.py --workload dev_real_p384 --kind dev \
  --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm --op tomont \
  --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o \
  --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --theorem P_TOMONT_REAL_P384_CORRECT \
  --manifest research/dev-corpus/tomont-real/sealed-manifest.json \
  --mc-name bignum_tomont_real_p384_mc --exec-name P_TOMONT_REAL_P384_EXEC \
  --dev-object-root research/dev-corpus/tomont-real \
  --workdir .bench/t11_126_1/dev_real_p384_2 \
  --full-gc all --cap 2G --inner-timeout 480 --outer-timeout 600 \
  --objects 8 --top-relations 8 --limb-width 6 \
  --out .bench/t11_126_1/dev_real_p384_2.json
```

Candidate copied as `measurements/dev_real_p384.json` (sha256
`ea51d17aab8f55e42cda5575bed47310348e549deeaf3f1b5af2efa77e17fb9b`).

| Metric | T11.124.1 baseline | T11.126.1 `dev_real_p384_2` |
|---|---:|---:|
| run rc / verdict | 0 / checked | 0 / checked |
| conclusion sha256 / hyp / frees / axiom_mask | `0a8ded2b...d9af210` / 0 / 0 / 1,2,3 | identical |
| markers | 320 | 320 |
| max marker `gc_live_bytes` | 162,322,816 | 164,036,272 |
| max marker `gc_alloc_bytes` | 119,875,500,280 | 121,269,775,696 |
| `rss_summary.max_bytes` / `max_peak_bytes` | 425,508,864 / 466,337,792 | 489,803,776 / 540,438,528 |
| cgroup `memory.peak_bytes` | 466,337,792 | 540,438,528 |
| outer elapsed_s (`cap.sh`) | 169.612 | 175.639 |
| `phase_answer` bytes / sha256 | 466,831 / `edf56089...` | 529,849 / `e4f4871f6cc7a58c1635bf8d645dde778a3f09d643a5229aa363a01c5a58b4a3` |

## Ledger gates (`tools/memory_ledger.py gate`)

- `measurements/gate_dev.json`: `comparable=true`,
  `matched_workload=true`, `matched_instrumentation=true`, `overall=fail`.
  Passing: `peak_live_bytes` 105,265,184 -> 105,298,392 (1.0003x),
  `peak_rss_kb` 237,776 -> 241,116 (1.014x), `allocated_in_run_bytes`
  23,175,938,640 -> 24,415,652,344 (1.053x), `peak_sharing_ratio` 3.816796 ->
  3.815704 (>=0.9). Failing: `peak_cgroup_bytes` 466,337,792 -> 540,438,528
  (1.1589x > 1.10 threshold).
- `measurements/gate_target.json`: `comparable=true`,
  `matched_workload=true`, `matched_instrumentation=true`, `overall=fail`, with
  all four memory metrics over the 1.10x threshold and sharing passing:
  `peak_live_bytes` 443,809,128 -> 695,703,512 (1.568x),
  `peak_rss_kb` 511,184 -> 863,284 (1.689x),
  `allocated_in_run_bytes` 46,413,003,000 -> 125,350,421,456 (2.701x),
  `peak_cgroup_bytes` 556,765,184 -> 937,381,888 (1.684x),
  `peak_sharing_ratio` 3.666692 -> 3.862709 (1.053x). This is not a completed
  proof regression comparison: the candidate now executes 5 outer branches
  (4 close) and bounded splits instead of refusing at the first 75-atom stage.
  The ledger gate result is reported as observed (`fail`), not waived.

## Tests (verbatim in `measurements/tests_verbatim.txt`)

```text
$ python3 -m unittest tests.test_bridge_fwd_cert -v
...
Ran 12 tests in 0.002s
OK

$ tools/cap.sh --timeout 340 4G -- bash tests/bridge_fwd_cert_selftest.sh
cap.sh: preflight memory available_gb=76 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=129 failures=0)
cap.sh: group=2376092 rc=0 sampled_group_peak_rss_kb=272996 max_process_vmhwm_kb=239216 elapsed_s=63.393
```

(Selftest covers all new generic word/carry/not/shl/ushr/subword/mask/bool
lemmas with kernel proof stamps, `word_op_shape` cases for `not`,
`and_const_left/right`, `and_symbolic`, `xor_and_self`, `xor_const`,
`xor_symbolic`, `shl`, `ushr`, `subword`, the split bound
(`fwd_split_limit=4`; 3 bits -> split; 5 bits -> refuse; non-bit -> none), and
the non-multiple quotient refusal; Python tests check structural tokens,
anchor uniqueness, generic cert block, and selftest assets.)

## Remaining blocker (exact)

The private witness is kernel-checked. Development `tomont_p384` now proves 4
of 5 outer branches (`bridge:entry` 5, `bridge:done` 4) and reduces the first
refusal from 75 uncertifiable atoms to a bounded split that reaches
`carry_s78 = &0` and `carry_s66 = &1`; that branch ends with
`FWD_UNCERTIFIABLE_ATOM: residual not divisible by modulus after forcing
(atoms 8)`. The local 9 rows touching the split atoms and an expanded 96-row
closure do not yield a contradiction inside the bounded CG certificate
(`max_cuts=64`, `max_pairs=512`, `max_rounds=3`); using all 231 rows exceeded
the 240 s inner timeout in the rational/CG certificate solver. The next
bounded step is to emit/use a compact carry-chain aggregate refutation (or
tighter per-limb carry bounds) for the two carry assumptions, or reduce the
full-row integer certificate before retrying; no unbounded search or case split
is introduced.
