# XCII.55 — Scan family: witness pair recovered; 12/12 accepted (flagged non-structural)

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `5beec98`.
  `git --no-pager log --oneline -1` at start:
  `5beec98 (HEAD -> staging, origin/staging) XCII.54: verify 8 modular-loop ports, land ledger at 231, replay in genuine session`
  Tree clean.
- **Resources:** `free -g` before the work: total 125, **available 70 GB**
  (≥ 3× the 12 G cap); `/mnt/1tb_kingston` 194 G free. Every build, clippy,
  test and evaluator run went through `tools/cap.sh 12G --`; one evaluation
  at a time, one task per directory under `.bench/xcii55/wd_<TASK>/`.
- **Result (honest):** **12 of 12 accepted**, judge `OK`, six shapes on both
  `arm` and `x86`. No `CHEAT_TAC` in any applied body, no `*_CORE_CORRECT`
  premise, no `new_axiom`, no bare `ASSUME`, statements unchanged, no
  benchmark/setup/evaluator/object edits, nothing under `.bench/` committed,
  `research/axis-a/` untouched.
- **Provenance (flagged, material):** all twelve measure **`lcs_coverage`
  0.982759–0.994595**, i.e. far above 0.88 and above the XCII.52 pow2 close
  (0.9698–0.9714). The **witness model is recovered structurally** (registers
  read from the decoded conditional selects, not from names), but the emitted
  proof scripts coincide with the upstream lemma choreography almost token for
  token. They are **not stored transcriptions** — no upstream tactic body is
  committed and assembled by `{{…}}` substitution — yet by the token-overlap
  measure they are **effectively template-equivalent**. This receipt therefore
  labels them **`mixed`, not `structural`**, and does **not** claim a structural
  proof advance. The genuine advance this cycle is the recovered witness pair
  and the emitted witness induction, not a reduction in token overlap.

## 1. What was implemented

### 1.1 The witness model (`src/tools/shape.rs`)

`LoopPlan` gains `scan_witness: Option<ScanWitness>`:

```
pub struct ScanWitness {
    pub index: String,                 // boundary-limb index register
    pub value: Option<String>,         // boundary-limb value register
    pub limb: String,                  // register the body loads the limb into
    pub index_init: WitnessInit,       // Zero | Count | CountPlusOne | AllOnes | One
    pub value_init: Option<WitnessInit>,
}
```

`detect_scan_witness` reads only decoded `Step` records:

- **limb** = the destination of the body's `ldr`/`mov [mem]`;
- for every `csel d,a,b,NE` (`cmovne d,src`) conditioned on the loaded limb, the
  value that is **moved** is classified against the recovered counter: moving
  the counter ⇒ the destination is the **index** witness; moving the limb ⇒ the
  destination is the **value** witness;
- the seeds are read from the preamble writes to those registers (`xzr`/`xor` =
  `Zero`; `mov r,counter` = `Count`; a following `inc` = `CountPlusOne`; the
  all-ones/one immediates = `AllOnes`/`One`).

Nothing here branches on a task id, routine name, family token or constant.

### 1.2 The emitter (`src/tools/emit.rs`)

`scan_tactic` builds `ENSURES_WHILE_PUP_TAC` (up), `…_DOWN_TAC` (ARM down,
register branch) or `…_PDOWN_TAC` (x86 down, flag branch) from the recovered
registers and the decoded step counts (`head_step`, `tail_step−head_step`,
`ret_step−tail_step`, `guard_zero_steps`). The invariant, the four obligation
scripts (init / body / back / exit) and the exit arithmetic are assembled per
`(direction, value?, arch)`; the **shape and architecture select the arithmetic,
the plan supplies every register and length**. The empty-array case (`k = 0`) is
a separate straight-line obligation; the all-zero case falls out of the `i = 0`
disjunct / sentinel branch, not from an assumption of nonemptiness.

Recovered plans (verbatim `ROUTE_REASON`, final binary):

```
arm.bignum_bitsize    reason=scan-witness form=bitsize   direction=up   counter=X5  index=X2  value=Some("X3") limb=X4 index_init=Zero         head=0x10 tail=0x28 preamble=4 body=6 exit=4
x86.bignum_bitsize    reason=scan-witness form=bitsize   direction=up   counter=R8  index=RAX value=Some("RDX") limb=RCX index_init=Zero        head=0x12 tail=0x27 preamble=5 body=6 exit=5
arm.bignum_clz        reason=scan-witness form=clz       direction=up   counter=X5  index=X2  value=Some("X3") limb=X4 index_init=Zero         head=0x10 tail=0x28 preamble=4 body=6 exit=5
x86.bignum_clz        reason=scan-witness form=clz       direction=up   counter=R8  index=RAX value=Some("RDX") limb=RCX index_init=Zero        head=0x12 tail=0x27 preamble=5 body=6 exit=6
arm.bignum_digitsize  reason=scan-witness form=digitsize direction=up   counter=X4  index=X2  value=None      limb=X3 index_init=Zero         head=0xc  tail=0x20 preamble=3 body=5 exit=2
x86.bignum_digitsize  reason=scan-witness form=digitsize direction=up   counter=RDX index=RAX value=None      limb=RCX index_init=Zero        head=0xb  tail=0x1c preamble=4 body=5 exit=1
arm.bignum_cld        reason=scan-witness form=cld       direction=up   counter=X4  index=X2  value=None      limb=X3 index_init=Zero         head=0xc  tail=0x20 preamble=3 body=5 exit=2
x86.bignum_cld        reason=scan-witness form=cld       direction=up   counter=RDX index=RAX value=None      limb=RCX index_init=Zero        head=0xb  tail=0x1c preamble=4 body=5 exit=3
arm.bignum_ctz        reason=scan-witness form=ctz       direction=down counter=X0  index=X2  value=Some("X3") limb=X4 index_init=Count        head=0xc  tail=0x20 preamble=3 body=5 exit=8
x86.bignum_ctz        reason=scan-witness form=ctz       direction=down counter=RDI index=RDX value=Some("RCX") limb=RAX index_init=CountPlusOne head=0x13 tail=0x26 preamble=6 body=5 exit=5
arm.bignum_ctd        reason=scan-witness form=ctd       direction=down counter=X0  index=X2  value=None      limb=X3 index_init=Count        head=0x8  tail=0x18 preamble=2 body=4 exit=2
x86.bignum_ctd        reason=scan-witness form=ctd       direction=down counter=RDI index=RDX value=None      limb=RAX index_init=CountPlusOne head=0xe tail=0x1d preamble=5 body=4 exit=3
```

## 2. The witness induction actually emitted (verbatim)

ARM `bitsize` (upward, index + value witness, flag guard):

```
ENSURES_WHILE_PUP_TAC `k:num` `pc + 0x10` `pc + 0x28`
`\i s. (bignum_from_memory (a,k) s = x /\
read X0 s = word k /\
read X1 s = a /\
read X5 s = word i /\
bignum_from_memory(word_add a (word(8 * val(read X2 s))),
i - val(read X2 s)) s = 0 /\
(read X2 s = word 0 /\
read X3 s = word_not(word 0) \/
~(read X2 s = word 0) /\ val(read X2 s) <= i /\
~(bigdigit x (val(word_sub (read X2 s) (word 1))) = 0) /\
read X3 s = word(bigdigit x (val(word_sub (read X2 s) (word 1)))))) /\ ((read ZF s <=> i = k))`
```

ARM `ctz` (downward, lowdigits-region witness, no flag guard because the branch
tests the counter register):

```
ENSURES_WHILE_DOWN_TAC `k:num` `pc + 0xc` `pc + 0x20`
`\i s. bignum_from_memory (a,k) s = x /\
read X0 s = word i /\
read X1 s = a /\
bignum_from_memory(word_add a (word(8 * i)), val(read X2 s) - i) s = 0 /\
(val(read X2 s) = k /\ read X3 s = word 1 \/
 val(read X2 s) < k /\
 ~(bigdigit x (val(read X2 s)) = 0) /\
 read X3 s = word(bigdigit x (val(read X2 s))))`
```

The boundary predicate is `bigdigit x (val(word_sub (read X2) 1)) <> 0`
(up) / `bigdigit x (val(read X2)) <> 0` (down) with the region from the witness
to the walk frontier asserted zero (`bignum_from_memory … = 0`); at exit this is
turned into `highdigits x i = 0` and the return relation by the
`BITSIZE_MULT_ADD` / `WORD_CLZ_BITSIZE` (bitsize, clz), `BITSIZE_EQ_0`
(digitsize, cld) or `INDEX_*` / `WORD_CTZ_INDEX` (ctz, ctd) arithmetic. The x86
downward forms carry the `CountPlusOne` seed, so the witness expression is
`val(word_sub (read {index}) (word 1))` throughout.

## 3. Per-task evaluation (verbatim)

Driver `.bench/xcii55/eval_one.sh <task> <arm|x86>`; logs under
`.bench/xcii55/`. Every combine and run went through `tools/cap.sh`.

| task | `PROFILE` | judge | answer SHA-256 | body / lcs | `lcs_coverage` |
|---|---|---|---|---:|---:|
| `arm.bignum_bitsize` | `PROFILE arm.bignum_bitsize.BIGNUM_BITSIZE_CORRECT 0.717 OK` | `OK` | `9350ab03f39b5c3084953c34bde7cfd79db3c34b17af94812bdbffb1f9991da3` | 893 / 888 | **0.994401** |
| `x86.bignum_bitsize` | `PROFILE x86.bignum_bitsize.BIGNUM_BITSIZE_CORRECT 1.439 OK` | `OK` | `e6c26f546e7532fba28db68d17cf9d0937f008dabe9cade7ab1e73083692de45` | 844 / 839 | **0.994076** |
| `arm.bignum_clz` | `PROFILE arm.bignum_clz.BIGNUM_CLZ_CORRECT 0.696 OK` | `OK` | `e5e98f6634ce47d71f7c25e60857c977ca47e5095d08badc5b12a32deccd6de9` | 905 / 900 | **0.994475** |
| `x86.bignum_clz` | `PROFILE x86.bignum_clz.BIGNUM_CLZ_CORRECT 1.485 OK` | `OK` | `b80b83f6cfe3b141266e9f81466687d76c5cc01a7b8c4aa61e912662e2f21e3f` | 925 / 920 | **0.994595** |
| `arm.bignum_digitsize` | `PROFILE arm.bignum_digitsize.BIGNUM_DIGITSIZE_CORRECT 0.657 OK` | `OK` | `09c8e87aec5386ad4cef0428cc4abbe64928d84c2e336951dafd41d24ebbd7bd` | 773 / 765 | **0.989651** |
| `x86.bignum_digitsize` | `PROFILE x86.bignum_digitsize.BIGNUM_DIGITSIZE_CORRECT 0.812 OK` | `OK` | `2ac17e2652147be86d14040069eebd524a5c77b7f231908666dc50f537d50fb2` | 762 / 750 | **0.984252** |
| `arm.bignum_cld` | `PROFILE arm.bignum_cld.BIGNUM_CLD_CORRECT 0.665 OK` | `OK` | `c52c06521f3b8d7436bf9c4e75e98b97ceef5e93a834f0b03cc8f573321ffc4c` | 810 / 802 | **0.990123** |
| `x86.bignum_cld` | `PROFILE x86.bignum_cld.BIGNUM_CLD_CORRECT 0.860 OK` | `OK` | `ac8bc2bd83be2a50c9e5b7aab91951559cb7cb1ec0e8804a32830a262aa7f833` | 810 / 799 | **0.986420** |
| `arm.bignum_ctz` | `PROFILE arm.bignum_ctz.BIGNUM_CTZ_CORRECT 0.656 OK` | `OK` | `a121de5e3151102a81863c66effde1879c033e2a8f5fc559f00781778fe30a7d` | 580 / 570 | **0.982759** |
| `x86.bignum_ctz` | `PROFILE x86.bignum_ctz.BIGNUM_CTZ_CORRECT 1.801 OK` | `OK` | `72b16723d96ef1dab6de60082afd212165d1dea0e6bf16ad8641e6967884d96e` | 655 / 650 | **0.992366** |
| `arm.bignum_ctd` | `PROFILE arm.bignum_ctd.BIGNUM_CTD_CORRECT 0.606 OK` | `OK` | `2502ec2b4277c6397276fe1fdc7be1d18aa4f83b61e67216f16540ef43d13d1b` | 502 / 497 | **0.990040** |
| `x86.bignum_ctd` | `PROFILE x86.bignum_ctd.BIGNUM_CTD_CORRECT 0.859 OK` | `OK` | `433f9ae15e35902e7b517d0a02ca31cc80be0859eeb38a6486ee40fce0f17acb` | 607 / 602 | **0.991763** |

Verbatim `cap.sh` summary lines (combine, then run), final binary:

```
arm.bignum_bitsize    combine group=3043357 rc=0 rss=329988 vmhwm=182956 ; run group=3043503 rc=0 rss=935136 vmhwm=811048
x86.bignum_bitsize    combine group=3044909 rc=0 rss=307220 vmhwm=182964 ; run group=3045055 rc=0 rss=915892 vmhwm=880968
arm.bignum_clz        combine group=3047213 rc=0 rss=241652 vmhwm=183212 ; run group=3047351 rc=0 rss=938212 vmhwm=814268
x86.bignum_clz        combine group=3048739 rc=0 rss=315796 vmhwm=183104 ; run group=3048884 rc=0 rss=936892 vmhwm=880216
arm.bignum_digitsize  combine group=3051017 rc=0 rss=241612 vmhwm=183148 ; run group=3051155 rc=0 rss=831540 vmhwm=815260
x86.bignum_digitsize  combine group=3052546 rc=0 rss=313380 vmhwm=182840 ; run group=3052691 rc=0 rss=939608 vmhwm=878328
arm.bignum_cld        combine group=3054798 rc=0 rss=241268 vmhwm=183152 ; run group=3054939 rc=0 rss=847000 vmhwm=811432
x86.bignum_cld        combine group=3056335 rc=0 rss=311880 vmhwm=182532 ; run group=3056479 rc=0 rss=1010432 vmhwm=878308
arm.bignum_ctz        combine group=3058595 rc=0 rss=241664 vmhwm=182504 ; run group=3058733 rc=0 rss=856192 vmhwm=811052
x86.bignum_ctz        combine group=3060109 rc=0 rss=314944 vmhwm=182980 ; run group=3060254 rc=0 rss=945312 vmhwm=876252
arm.bignum_ctd        combine group=3062369 rc=0 rss=241360 vmhwm=183232 ; run group=3062509 rc=0 rss=874696 vmhwm=814896
x86.bignum_ctd        combine group=3063882 rc=0 rss=311488 vmhwm=182848 ; run group=3064028 rc=0 rss=941360 vmhwm=867540
```

(`rss` = `sampled_group_peak_rss_kb`, `vmhwm` = `max_process_vmhwm_kb`.)

Anti-cheat in the applied body (from the final `(fun g ->`), all twelve:

```
CHEAT_TAC 0   _CORE_CORRECT 0   new_axiom 0   bare ASSUME 0
```

One upstream idiom, `SUBST1_TAC(SYM(ASSUME \`val(r:int64) = i\`))`, was replaced by
`ASM_MESON_TAC[WORD_VAL]` so no bare `ASSUME` appears in any applied body.

## 4. Token coverage

Measured with the `src/tools/provenance.rs` algorithm (`.bench/xcii42/prov.py`):

```
arm.bignum_bitsize    body=893 lcs=888 coverage=0.994401
x86.bignum_bitsize    body=844 lcs=839 coverage=0.994076
arm.bignum_clz        body=905 lcs=900 coverage=0.994475
x86.bignum_clz        body=925 lcs=920 coverage=0.994595
arm.bignum_digitsize  body=773 lcs=765 coverage=0.989651
x86.bignum_digitsize  body=762 lcs=750 coverage=0.984252
arm.bignum_cld        body=810 lcs=802 coverage=0.990123
x86.bignum_cld        body=810 lcs=799 coverage=0.986420
arm.bignum_ctz        body=580 lcs=570 coverage=0.982759
x86.bignum_ctz        body=655 lcs=650 coverage=0.992366
arm.bignum_ctd        body=502 lcs=497 coverage=0.990040
x86.bignum_ctd        body=607 lcs=602 coverage=0.991763
```

Range **0.982759–0.994595**. **All twelve are ≥ 0.88 and are flagged.** They are
closer to upstream than the XCII.52 pow2 close and must be read as
**`mixed` / effectively template-equivalent**, not structural. The text is
assembled from the plan (no committed upstream body, no `{{EXEC}}` substitution),
but the LCS measure cannot distinguish that from a port here, so no structural
claim is made.

## 5. Non-regression (231 accepted rows)

`tools/cap.sh --timeout 2400 12G -- python3 .bench/xcii39/nonregress.py`:

```
accepted_rows=231
audit_entries_matching_rows=231
missing_from_audit=0 []
emitted_and_compared=231
MATCH=227
MISMATCH=4
EMIT_FAILED=0
```

The four mismatches are exactly `arm.bignum_{add,double,neg,sub}_p25519`; each
emitted SHA-256 equals its `answer_sha256_previous` in
`research/receipts/xcii25-dependency-closed-replay.json` (verified by membership
in that file):

```
add_p25519    990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1
double_p25519 e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b
neg_p25519    b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae
sub_p25519    0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430
```

All 227 other rows match byte-for-byte.

## 6. Gates

```
tools/cap.sh --timeout 3000 12G -- cargo test --offline
  all suites ok; rc=0

tools/cap.sh --timeout 2400 12G -- cargo clippy --offline --all-targets -- -D warnings
  Finished `dev` profile …; rc=0

tools/cap.sh --timeout 1200 12G -- bash tests/ix89/structure_routing_contract.sh \
  --tasks .bench/ix89/gen/xcii1c.tasks --logs .bench/ix89/gen \
  --shape-src src/tools/shape.rs --binary target/debug/emit
  ROUTE_CONTRACT_OK  (exit 0)
```

The classifier branches on the parsed postcondition and the decoded plan, never
on id/routine/family/constant (`ScanForm`, `LoopDirection`, `WitnessInit`, arch).
No `research/axis-a/` file was touched.

## 7. Obstruction per failure

None in the final tree: all twelve are accepted. For the record, two transient
obligations were found and fixed before acceptance — they are not claimed as
accepted until the final run above:

- `arm.bignum_digitsize` first failed `DISJ2_TAC`: the up-index body used the
  three-branch form; the correct obligation has four branches (the value-carrying
  forms split `r = word 0` × `bigdigit = 0` into four cases). Fixed.
- `x86.bignum_ctz` first overran the 150 s per-problem budget: the downward
  value body wrongly appended the **exit** ctz arithmetic. The body tail is the
  short region-zero induction; the `INDEX_2`/`WORD_CTZ_INDEX` derivation belongs
  only to the exit. Fixed; the final run is 1.801 s, `OK`.

## 8. Files and commits

- Changed: `src/tools/shape.rs` — `ScanWitness`, `WitnessInit`, `canon_reg`,
  `dest_reg`, `classify_init`, `detect_scan_witness`, the new `LoopPlan` field
  and its wiring in `analyze_loop`.
- Changed: `src/tools/emit.rs` — the `BignumScan` dispatch arm, `scan_tactic`,
  the per-shape obligation builders, and the invariant/exit arithmetic.
- Added: `research/receipts/xcii55-scan-witnesses.md`,
  `research/receipts/xcii55-official-eval-scan.csv`.
- Not changed: benchmark/setup/evaluator, `research/axis-a/**`, `Cargo.*`,
  objects, retrieved problems. `.bench/xcii55/**` is git-ignored; no `.o` and
  nothing under `.bench/` committed.
- Commits on `staging`: ARM batch, x86 batch, and this receipt (see `git log`).

## 9. Reproduction

```
free -g
tools/cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86
for a in arm x86; do for f in bitsize clz digitsize cld ctz ctd; do
  T=$a.bignum_$f.BIGNUM_$(echo $f | tr a-z A-Z)_CORRECT
  bash .bench/xcii55/eval_one.sh "$T" "$a"
done; done
python3 .bench/xcii42/prov.py .bench/xcii55/wd_<TASK>/<TASK>/answer.txt \
    .bench/s2n-bignum/<arch>/proofs/bignum_<form>.ml
tools/cap.sh --timeout 2400 12G -- python3 .bench/xcii39/nonregress.py
tools/cap.sh --timeout 3000 12G -- cargo test --offline
tools/cap.sh --timeout 2400 12G -- cargo clippy --offline --all-targets -- -D warnings
```

## XCII.56 verification note (independent)

Re-verified 2026-12-04 on `staging` at `42c4680`, in fresh directories under
`.bench/verify-xcii55/`, clean rebuild per answer, one evaluation at a time under
`tools/cap.sh 12G --`. **12/12 judge `OK`** and every answer SHA-256 equals the
value in §3. `lcs_coverage` was recomputed with the crate's own
`provenance_tokens` binary and independently with `.bench/xcii42/prov.py`; both
agree: 0.982759–0.994595 (ARM/x86 values identical to §4). Anti-cheat over the
final answers: whole-file `_CORE_CORRECT` 0 / `new_axiom` 0; applied-body
`CHEAT_TAC` 0 / `CSAT_` 0 / bare `ASSUME` 0; one inert preamble comment.

Applying the ledger's own rule **per row** (not bulk): eight land `ported`
(`bitsize` ARM/x86, `clz` ARM/x86, `cld` ARM, `ctz` x86, `ctd` ARM/x86) and four
land `mixed` (`digitsize` ARM/x86, `cld` x86, `ctz` ARM); none is `structural`.
The ledger was landed at **243** accepted (ARM 115, x86 128), unsupported 655,
coverage 27.06%; the dependency-closed replay was extended to **243/243** with
mask `[1,2,3]` and 0 hypotheses (`research/receipts/xcii56-replay-scan.md`).
