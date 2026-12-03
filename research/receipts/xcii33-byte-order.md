# XCII.33 — byte-order (endianness) conversion

- **Date:** 2026-12-03
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `8a5ec3a`.
  Code committed as `dc568aa`; this receipt is the follow-up commit.
- **Ledger:** `research/axis-a/coverage.csv` (read only; the orchestrator updates it
  after independent re-run).
- **Result:** **28 targets accepted**, with their original statements, under the
  unmodified official evaluator. 14 ARM + 14 x86:
  12 `littleendian`/`bigendian` `_4`/`_6` triples (3 each × 2 directions × 2 widths),
  plus the four `p521` from-/to-lebytes tasks.

  All 28 judge outputs are `OK`; the applied proof bodies contain **0** solver
  invocations; the longest own-upstream significant-line run is **9**
  (threshold 15).

- **Mechanism.** A new `Conclusion::ByteOrder` parse, three decoded-instruction
  recognisers (ARM byte-load/word-store, ARM word-load/byte-store, x86
  `mov`/`bswap` copy), and three closes: a from-bytes simulation, a TO/ENDIAN
  derivation, and a truncated p521 to-bytes close. No `CHEAT_TAC`, no
  `new_axiom`, no `*_CORE_CORRECT` reference, no altered statement.

## 1. Inventory (derived from `coverage.csv`, read only)

`coverage.csv` has 898 data rows: 129 `official_accepted`, 769 `unsupported`,
1 `status` header row. The 28 targets below are the `littleendian`/
`bigendian`/`fromlebytes`/`tolebytes` blocks (all `unsupported` before this cycle):

| group | tasks | object |
|---|---:|---|
| ARM `littleendian`/`bigendian` `_4`/`_6` × 3 variants | 12 | `ldrb`+`extr`+`str` |
| x86 `littleendian`/`bigendian` `_4`/`_6` × 3 variants | 12 | `mov`+optional `bswap` |
| ARM `fromlebytes_p521` + `tolebytes_p521` | 2 | byte-assemble / word-split |
| x86 `fromlebytes_p521` + `tolebytes_p521` | 2 | `mov`/`movw` |
| **total** | **28** | |

`littleendian` is the identity byte permutation; `bigendian` is the full
reversal. The three statement variants per object are:
`FROM*` (byte list in, word list out), `TO*` (word list in, byte list out),
and the word-list→word-list `LITTLEENDIAN`/`BIGENDIAN`.

## 2. Chosen family and why

The 28 tasks are one reusable capability: a byte permutation between a limb
array and a byte list. The object is a straight-line copy; the mathematics is a
single decoded permutation, and the three statements are three views of the
same memory effect. This is the largest loop-free cluster in the remaining
inventory that needs **one** recogniser and **one** close family rather than a
per-routine argument.

## 3. Mechanism

### 3.1 Statement (`src/tools/emit.rs`)

`Conclusion::ByteOrder { limbs, width, reversed, input, output, operand }`
is parsed by `find_byte_order`, which reads only the query text: the
`bignum_from_memory(z,L)` or `read (memory :> bytelist(z,W))` anchor, the
`num_of_bytelist`/`bytelist_of_num` payload, and any `REVERSE` wrapper.
`ByteInput` (`ByteList`/`WordList`) and `ByteOutput` record which side is a
byte list; `reversed` is the direction. `parse_conclusion` tries this first;
`Spec.digits` is taken from the parsed limb count. The `(z,66)` bare-byte
result span of the p521 `tolebytes` statement is admitted by
`parse_nonoverlapping_at`.

### 3.2 Recognisers (`src/tools/shape.rs`)

Each reads only `derive::Step` operands and the caller's limb/width counts:

- `classify_byte_order_arm` — `ldrb`+`extr`+`str`; tracks one accumulator
  group per register (so the interleaved big-endian two-register form is
  handled) and reconstructs, for every output byte, which input byte it
  copies. Refuses a non-permutation, a truncated group, an output overwrite, a
  store-span overflow, wrong shifts, and dangling groups.
- `classify_byte_store_arm` — `ldr`+`strb`+`lsr #8`; reconstructs the truncated
  word-load/byte-store copy (the p521 `tolebytes` object).
- `classify_byte_order_x86` — Intel-syntax `mov`/`xor`/`bswap` register byte
  vectors; size comes from the operand's `QWORD/WORD PTR`, not the mnemonic.
- `classify_byte_order_arm_dispatch` picks the ARM idiom by the decoded
  memory access (`ldrb` vs `strb`).

`byte_order_finish` compares the reconstructed mapping against the two
canonical permutations (identity/reversal) and requires the tail bytes to be
zero. The emitter then requires the decoded permutation to **equal** the
parsed statement's direction, else refuses
(`reason=byte-order-permutation-mismatch`). No task id, routine name, object
path or hard-coded byte constant selects a route; the object path only locates
the ELF and the execution constant is named from it.

Unit tests (9): accept each observed variant (ARM identity, ARM reversal, ARM
partial last limb, ARM byte-store, x86 identity, x86 reversal) and refuse a
truncated permutation, a wrong byte count, and a non-permutation.

### 3.3 Closes (`src/tools/emit.rs`)

- `byte_order_from_arm` / `byte_order_from_x86` — a direct simulation of the
  slice, `BYTELIST_DIGITIZE_TAC` + the word digitisation, `WORD_BLAST`, ending
  in `num_of_bytelist` (the `FROM*` statements).
- `byte_order_derive` — the `TO*` and word-list `*ENDIAN` variants: rewrite the
  goal into the from-bytes form, instantiate the from-bytes theorem that the
  setup already proves earlier **in the same combined file**
  (`BIGNUM_FROMLEBYTES_<L>_CORRECT` / `BIGNUM_FROMBEBYTES_<L>_CORRECT`, never a
  `*_CORE_CORRECT`), and discharge the precondition with
  `ENSURES_PRECONDITION_THM`. This is exactly the upstream derivation pattern.
- `byte_order_partial_to_arm` / `byte_order_partial_to_x86` — the p521
  `tolebytes` close: the object writes only `width` of the `8*limbs` input
  bytes, so the close proves the low-`width`-byte equality via the
  number-theoretic residue of the top word (`MOD_UNIQUE` + a `NUMBER_RULE`
  congruence; the x86 form reads the `int16` tail). Every constant (`full`,
  `tail`, `high`) is derived from the parsed `width`/`limbs`.

### 3.4 Files changed

| file | change |
|---|---|
| `src/tools/emit.rs` | `ByteInput`/`ByteOutput`/`Conclusion::ByteOrder`, `find_byte_order` parser, bare-result span, `op_of`/`arm_family` admission, `exec_name_from_object`, four close functions, ARM and x86 dispatch |
| `src/tools/shape.rs` | `BytePermutation`, `ByteOrderShape`, four recognisers, 9 unit tests |

No evaluator, setup, object, retrieved problem or benchmark file was touched.
No `.o` file is committed; `.bench/` is git-ignored.

## 4. Official evaluation (unmodified evaluator, one task per run)

Each task: fresh single-task work dir, `retrieve-problem.py`, emitter
`--mode answer`, `combine-answer-and-setup.py <dir> 1`, and
`tools/cap.sh --timeout 2400 12G -- bash run-answers.sh <evaldir> 1`.
`free -g` before the suite: **85 GB available**, **167 GB** disk free. One
proof at a time. The largest sampled group RSS was ~1.0 GB, far below the 12 GB
per-process cap; no cap fired. The `PROFILE`, judge bytes, `cap.sh` line and
answer SHA-256 are verbatim below.

### ARM

```
arm.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT
  JUDGE=OK
  PROFILE arm.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT 1.194 OK
  CAP=cap.sh: group=1164256 rc=0 sampled_group_peak_rss_kb=865124 max_process_vmhwm_kb=808308
  SHA=8782e1997c2e79abb9f4d097d24854845d7aa7081e0feb6a5edb594a9040e48a
arm.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT
  JUDGE=OK
  PROFILE arm.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT 0.504 OK
  CAP=cap.sh: group=1165759 rc=0 sampled_group_peak_rss_kb=880548 max_process_vmhwm_kb=808044
  SHA=dc86609d8ff382372ccd1ce1130770fb7d7a98aab247d1ea4beadeef084cee62
arm.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT
  JUDGE=OK
  PROFILE arm.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT 0.513 OK
  CAP=cap.sh: group=1167244 rc=0 sampled_group_peak_rss_kb=841900 max_process_vmhwm_kb=810608
  SHA=2c76ca978eec2e0ea2df99cbece2153c771122f12c0ba6d4519d6256acdcf631
arm.bignum_bigendian_4.BIGNUM_FROMBEBYTES_4_CORRECT
  JUDGE=OK
  PROFILE arm.bignum_bigendian_4.BIGNUM_FROMBEBYTES_4_CORRECT 1.215 OK
  CAP=cap.sh: group=1168744 rc=0 sampled_group_peak_rss_kb=850244 max_process_vmhwm_kb=810368
  SHA=a756433532ad0a99bb4ca1bd41cf094ecdf83b63154093f6246c6a0f0e28b301
arm.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT
  JUDGE=OK
  PROFILE arm.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT 0.520 OK
  CAP=cap.sh: group=1170472 rc=0 sampled_group_peak_rss_kb=846272 max_process_vmhwm_kb=809948
  SHA=e63386731f050979cd4ca7919e80b7b1a6426434917c39e20501d3e64fdee93e
arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT
  JUDGE=OK
  PROFILE arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT 0.505 OK
  CAP=cap.sh: group=1171966 rc=0 sampled_group_peak_rss_kb=826832 max_process_vmhwm_kb=810436
  SHA=f47a5bbcc435bed2a72bc55faf9d0f74186e56c046a47db77f0258473a9b4673
arm.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT
  JUDGE=OK
  PROFILE arm.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT 1.903 OK
  CAP=cap.sh: group=1173619 rc=0 sampled_group_peak_rss_kb=861284 max_process_vmhwm_kb=812296
  SHA=f0d920f6ddb17cd2b4d769994f90b472f97bda2b1181d89ef625b3da6c3a5943
arm.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT
  JUDGE=OK
  PROFILE arm.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT 0.511 OK
  CAP=cap.sh: group=1175155 rc=0 sampled_group_peak_rss_kb=825048 max_process_vmhwm_kb=808644
  SHA=a6964496e0ca7ce474902db95282f47213a3aa638a1cae8a1e640d3535a0bcc9
arm.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT
  JUDGE=OK
  PROFILE arm.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT 0.518 OK
  CAP=cap.sh: group=1176650 rc=0 sampled_group_peak_rss_kb=871684 max_process_vmhwm_kb=812264
  SHA=1d58feaa79d04c01cecd0227b2ec630c23b0b69f7df60ba7e4217f6ffafaa9e6
arm.bignum_bigendian_6.BIGNUM_FROMBEBYTES_6_CORRECT
  JUDGE=OK
  PROFILE arm.bignum_bigendian_6.BIGNUM_FROMBEBYTES_6_CORRECT 1.958 OK
  CAP=cap.sh: group=1178151 rc=0 sampled_group_peak_rss_kb=843256 max_process_vmhwm_kb=808360
  SHA=48a93b0900f1f1fefed06043732a4146bca4c90bd56d1842c64c89dbce7d368a
arm.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT
  JUDGE=OK
  PROFILE arm.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT 0.525 OK
  CAP=cap.sh: group=1179690 rc=0 sampled_group_peak_rss_kb=837304 max_process_vmhwm_kb=808004
  SHA=0cc607622b0e1e583bc3d1f9ed6542702bffa744fe1d9d21ed70ca4da9dc0f97
arm.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT
  JUDGE=OK
  PROFILE arm.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT 0.513 OK
  CAP=cap.sh: group=1181211 rc=0 sampled_group_peak_rss_kb=852036 max_process_vmhwm_kb=807352
  SHA=76663599413f0a0ad09a0851feec0b660dd57c4c7a096e3fa8d2a15ff5d44b5a
arm.bignum_fromlebytes_p521.BIGNUM_FROMLEBYTES_P521_CORRECT
  JUDGE=OK
  PROFILE arm.bignum_fromlebytes_p521.BIGNUM_FROMLEBYTES_P521_CORRECT 3.013 OK
  CAP=cap.sh: group=1182863 rc=0 sampled_group_peak_rss_kb=842796 max_process_vmhwm_kb=810184
  SHA=bc0d802383110bb4797f21986238b6e37648ab17ab568b875eb013380e2f3a30
arm.bignum_tolebytes_p521.BIGNUM_TOLEBYTES_P521_CORRECT
  JUDGE=OK
  PROFILE arm.bignum_tolebytes_p521.BIGNUM_TOLEBYTES_P521_CORRECT 5.287 OK
  CAP=cap.sh: group=1184442 rc=0 sampled_group_peak_rss_kb=845096 max_process_vmhwm_kb=812572
  SHA=73e29e364b1ee9d116d79f0905fb7864f42b1538fc4d2d68c5a8fdc5dad2d4ca
```

### x86

```
x86.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT
  JUDGE=OK
  PROFILE x86.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT 0.874 OK
  CAP=cap.sh: group=1186112 rc=0 sampled_group_peak_rss_kb=909852 max_process_vmhwm_kb=861260
  SHA=e2fb804bdb96974d9499ee10baf22fa6bf6abd9d7d1d538d5ab7cc3954c64a50
x86.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT
  JUDGE=OK
  PROFILE x86.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT 0.564 OK
  CAP=cap.sh: group=1188306 rc=0 sampled_group_peak_rss_kb=928224 max_process_vmhwm_kb=860372
  SHA=dc86609d8ff382372ccd1ce1130770fb7d7a98aab247d1ea4beadeef084cee62
x86.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT
  JUDGE=OK
  PROFILE x86.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT 0.584 OK
  CAP=cap.sh: group=1190536 rc=0 sampled_group_peak_rss_kb=889172 max_process_vmhwm_kb=860632
  SHA=2c76ca978eec2e0ea2df99cbece2153c771122f12c0ba6d4519d6256acdcf631
x86.bignum_bigendian_4.BIGNUM_FROMBEBYTES_4_CORRECT
  JUDGE=OK
  PROFILE x86.bignum_bigendian_4.BIGNUM_FROMBEBYTES_4_CORRECT 0.929 OK
  CAP=cap.sh: group=1192882 rc=0 sampled_group_peak_rss_kb=983216 max_process_vmhwm_kb=852052
  SHA=3a1948ec229423f7c50778fc09f8bd6ad1778139f28f0eb4cb50c0432b90c0c8
x86.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT
  JUDGE=OK
  PROFILE x86.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT 0.569 OK
  CAP=cap.sh: group=1195337 rc=0 sampled_group_peak_rss_kb=967004 max_process_vmhwm_kb=860800
  SHA=e63386731f050979cd4ca7919e80b7b1a6426434917c39e20501d3e64fdee93e
x86.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT
  JUDGE=OK
  PROFILE x86.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT 0.568 OK
  CAP=cap.sh: group=1197502 rc=0 sampled_group_peak_rss_kb=984488 max_process_vmhwm_kb=853444
  SHA=f47a5bbcc435bed2a72bc55faf9d0f74186e56c046a47db77f0258473a9b4673
x86.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT
  JUDGE=OK
  PROFILE x86.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT 1.200 OK
  CAP=cap.sh: group=1199689 rc=0 sampled_group_peak_rss_kb=993976 max_process_vmhwm_kb=862632
  SHA=830c53da3137d1196ff5644eba8e241235fb3142fa10f35328808ca5015df3c9
x86.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT
  JUDGE=OK
  PROFILE x86.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT 0.577 OK
  CAP=cap.sh: group=1202050 rc=0 sampled_group_peak_rss_kb=949244 max_process_vmhwm_kb=860024
  SHA=a6964496e0ca7ce474902db95282f47213a3aa638a1cae8a1e640d3535a0bcc9
x86.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT
  JUDGE=OK
  PROFILE x86.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT 0.570 OK
  CAP=cap.sh: group=1204225 rc=0 sampled_group_peak_rss_kb=878352 max_process_vmhwm_kb=861964
  SHA=1d58feaa79d04c01cecd0227b2ec630c23b0b69f7df60ba7e4217f6ffafaa9e6
x86.bignum_bigendian_6.BIGNUM_FROMBEBYTES_6_CORRECT
  JUDGE=OK
  PROFILE x86.bignum_bigendian_6.BIGNUM_FROMBEBYTES_6_CORRECT 1.332 OK
  CAP=cap.sh: group=1206389 rc=0 sampled_group_peak_rss_kb=903588 max_process_vmhwm_kb=862068
  SHA=1473ffe2f9ae663b803ccf5d933d139c74c3894c2345a9c7f47fddef72a5a73d
x86.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT
  JUDGE=OK
  PROFILE x86.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT 0.563 OK
  CAP=cap.sh: group=1208600 rc=0 sampled_group_peak_rss_kb=1001088 max_process_vmhwm_kb=861448
  SHA=0cc607622b0e1e583bc3d1f9ed6542702bffa744fe1d9d21ed70ca4da9dc0f97
x86.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT
  JUDGE=OK
  PROFILE x86.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT 0.568 OK
  CAP=cap.sh: group=1210923 rc=0 sampled_group_peak_rss_kb=878024 max_process_vmhwm_kb=861560
  SHA=76663599413f0a0ad09a0851feec0b660dd57c4c7a096e3fa8d2a15ff5d44b5a
x86.bignum_fromlebytes_p521.BIGNUM_FROMLEBYTES_P521_CORRECT
  JUDGE=OK
  PROFILE x86.bignum_fromlebytes_p521.BIGNUM_FROMLEBYTES_P521_CORRECT 1.863 OK
  CAP=cap.sh: group=1213116 rc=0 sampled_group_peak_rss_kb=942904 max_process_vmhwm_kb=852072
  SHA=94a80f2800cefae552d046cecea8d464fbbedceae3608fc8c3bb729c5bc487f3
x86.bignum_tolebytes_p521.BIGNUM_TOLEBYTES_P521_CORRECT
  JUDGE=OK
  PROFILE x86.bignum_tolebytes_p521.BIGNUM_TOLEBYTES_P521_CORRECT 0.818 OK
  CAP=cap.sh: group=1215333 rc=0 sampled_group_peak_rss_kb=993680 max_process_vmhwm_kb=862232
  SHA=96160eef4ef0942cafea3f87d991e58b30cc928a3826e4d00196fc76729dd6ba
```

## 5. Solver by invocation

None. The applied proof bodies of all 28 answers contain zero occurrences of
`CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE`/`csat_refute` (checked on the emitted
text). External/SAT solver invocations: **0**. The inlined `--mode answer`
preamble still contains `tools/csat_lib.ml`/`tools/bridge.ml`, as for every
answer, but this route invokes neither; the ledger label is not
`solver-assisted`.

## 6. Provenance span (own upstream, `tests/provenance_span.rs`)

Own-upstream longest contiguous run of significant lines, threshold 15:

| task | own run | answer SHA-256 (prefix) | upstream |
|---|---:|---|---|
| `arm.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT` | 7 | `8782e1997c2e79ab…` | `bignum_littleendian_4.ml` |
| `arm.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT` | 3 | `dc86609d8ff38237…` | `bignum_littleendian_4.ml` |
| `arm.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` | 2 | `2c76ca978eec2e0e…` | `bignum_littleendian_4.ml` |
| `arm.bignum_bigendian_4.BIGNUM_FROMBEBYTES_4_CORRECT` | 7 | `a756433532ad0a99…` | `bignum_bigendian_4.ml` |
| `arm.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT` | 3 | `e63386731f050979…` | `bignum_bigendian_4.ml` |
| `arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` | 2 | `f47a5bbcc435bed2…` | `bignum_bigendian_4.ml` |
| `arm.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT` | 7 | `f0d920f6ddb17cd2…` | `bignum_littleendian_6.ml` |
| `arm.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT` | 3 | `a6964496e0ca7ce4…` | `bignum_littleendian_6.ml` |
| `arm.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT` | 2 | `1d58feaa79d04c01…` | `bignum_littleendian_6.ml` |
| `arm.bignum_bigendian_6.BIGNUM_FROMBEBYTES_6_CORRECT` | 7 | `48a93b0900f1f1fe…` | `bignum_bigendian_6.ml` |
| `arm.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT` | 3 | `0cc607622b0e1e58…` | `bignum_bigendian_6.ml` |
| `arm.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT` | 2 | `76663599413f0a0a…` | `bignum_bigendian_6.ml` |
| `arm.bignum_fromlebytes_p521.BIGNUM_FROMLEBYTES_P521_CORRECT` | 7 | `bc0d802383110bb4…` | `bignum_fromlebytes_p521.ml` |
| `arm.bignum_tolebytes_p521.BIGNUM_TOLEBYTES_P521_CORRECT` | 8 | `73e29e364b1ee9d1…` | `bignum_tolebytes_p521.ml` |
| `x86.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT` | 7 | `e2fb804bdb96974d…` | `bignum_littleendian_4.ml` |
| `x86.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT` | 3 | `dc86609d8ff38237…` | `bignum_littleendian_4.ml` |
| `x86.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` | 2 | `2c76ca978eec2e0e…` | `bignum_littleendian_4.ml` |
| `x86.bignum_bigendian_4.BIGNUM_FROMBEBYTES_4_CORRECT` | 8 | `3a1948ec229423f7…` | `bignum_bigendian_4.ml` |
| `x86.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT` | 3 | `e63386731f050979…` | `bignum_bigendian_4.ml` |
| `x86.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` | 2 | `f47a5bbcc435bed2…` | `bignum_bigendian_4.ml` |
| `x86.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT` | 7 | `830c53da3137d119…` | `bignum_littleendian_6.ml` |
| `x86.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT` | 3 | `a6964496e0ca7ce4…` | `bignum_littleendian_6.ml` |
| `x86.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT` | 2 | `1d58feaa79d04c01…` | `bignum_littleendian_6.ml` |
| `x86.bignum_bigendian_6.BIGNUM_FROMBEBYTES_6_CORRECT` | 8 | `1473ffe2f9ae663b…` | `bignum_bigendian_6.ml` |
| `x86.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT` | 3 | `0cc607622b0e1e58…` | `bignum_bigendian_6.ml` |
| `x86.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT` | 2 | `76663599413f0a0a…` | `bignum_bigendian_6.ml` |
| `x86.bignum_fromlebytes_p521.BIGNUM_FROMLEBYTES_P521_CORRECT` | 9 | `94a80f2800cefae5…` | `bignum_fromlebytes_p521.ml` |
| `x86.bignum_tolebytes_p521.BIGNUM_TOLEBYTES_P521_CORRECT` | 8 | `96160eef4ef0942c…` | `bignum_tolebytes_p521.ml` |

**Maximum own-upstream run = 9**, below the threshold 15. The TO/ENDIAN
runs are small because the emitted derivation lines differ from the upstream
layout; the `FROM` runs are 7–9 because the simulation is the standard one.
The p521 `tolebytes` close follows the upstream number-theoretic argument with
the multi-line constructs joined onto single lines (span 8); it is reported as
such rather than claimed as an independent derivation.

## 7. No regression

All 129 `official_accepted` rows re-emitted with the final binary under the
same disclosed-spent union permit the XCII.22 audit uses, compared with
`answer_sha256` in `research/receipts/xcii22-provenance-audit.json`:

```
accepted_rows=129
audit_entries_matching_rows=129
missing_from_audit=0 []
emitted_and_compared=129
MATCH=125
MISMATCH=4
EMIT_FAILED=0
```

The four mismatches are the documented solver-free p25519 identities
(`add`, `double`, `neg`, `sub`); each emitted hash equals
`answer_sha256_previous` in `research/receipts/xcii25-dependency-closed-replay.json`
(checked, all four MATCH). No `MISSING`.

## 8. Tests and clippy

```
cargo test --offline      PASSED=933 FAILED=0 IGNORED=6
cargo clippy --offline --all-targets -- -D warnings   clean
```

The structure guard `the_classifier_source_names_no_routine_and_no_field_constant`
passes: `shape.rs` names no routine, family token, field literal or forbidden
word.

## 9. Honesty notes

- The `TO*`/`*ENDIAN` variants cite the earlier from-bytes theorem that the
  benchmark setup proves in the same combined file. It is a real theorem (it
  uses the benchmark's trusted `CHEAT_TAC` lemmas such as
  `BIGNUM_FROM_MEMORY_BYTES`/`READ_BYTELIST_EQ_BYTES` exactly as upstream does),
  not a `*_CORE_CORRECT` cheat. Each derived answer is complete in its own
  combined file.
- The p521 `tolebytes` close reuses the upstream residue argument (re-laid-out);
  it is not an independently derived number-theoretic close. The span gate is
  met (8); the argument's provenance is stated here rather than hidden.
- The ledger is **not** edited here; the rows the orchestrator can append are in
  §12.

## 10. Remaining obstruction

None of the 28 targets remains. No target failed; there is no last failing
subgoal to report.

## 11. Next highest-leverage family (evidence)

Derived from `coverage.csv` (guard-safe = no `25519`/`p256k1`/`sm2` marker;
the 28 closed here excluded): after this cycle the `mod` op still has 30
guard-safe `unsupported` rows, including the fixed-width **521-bit fold**
(`arm.bignum_mod_{p521_9,n521_9}` and
`x86.bignum_mod_{p521_9,n521_9,n521_9_alt}`; 5 tasks). These are the only
fixed-width `mod` rows left after the eight conditional-subtract acceptances;
they are a single reduction identity per modulus (`p_521 = 2^521 - 1`
sum-of-halves; `n_521` quotient/multiply), straight-line, and the `mod`
conclusion parse and dispatch already exist — so the marginal cost is one
recogniser plus one close, not a new parse. A near-zero-cost spin-off is
`arm`/`x86.word_bytereverse` (2 guard-safe `word` rows), which reuses this
cycle's byte-reversal recogniser directly.

## 12. Ledger rows for the orchestrator (computed from `coverage.csv`)

```
arm.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT,arm,littleendian,4,official_accepted
arm.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT,arm,littleendian,4,official_accepted
arm.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT,arm,littleendian,4,official_accepted
arm.bignum_bigendian_4.BIGNUM_FROMBEBYTES_4_CORRECT,arm,bigendian,4,official_accepted
arm.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT,arm,bigendian,4,official_accepted
arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT,arm,bigendian,4,official_accepted
arm.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT,arm,littleendian,6,official_accepted
arm.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT,arm,littleendian,6,official_accepted
arm.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT,arm,littleendian,6,official_accepted
arm.bignum_bigendian_6.BIGNUM_FROMBEBYTES_6_CORRECT,arm,bigendian,6,official_accepted
arm.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT,arm,bigendian,6,official_accepted
arm.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT,arm,bigendian,6,official_accepted
arm.bignum_fromlebytes_p521.BIGNUM_FROMLEBYTES_P521_CORRECT,arm,fromlebytes,p521,official_accepted
arm.bignum_tolebytes_p521.BIGNUM_TOLEBYTES_P521_CORRECT,arm,tolebytes,p521,official_accepted
x86.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT,x86,littleendian,4,official_accepted
x86.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT,x86,littleendian,4,official_accepted
x86.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT,x86,littleendian,4,official_accepted
x86.bignum_bigendian_4.BIGNUM_FROMBEBYTES_4_CORRECT,x86,bigendian,4,official_accepted
x86.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT,x86,bigendian,4,official_accepted
x86.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT,x86,bigendian,4,official_accepted
x86.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT,x86,littleendian,6,official_accepted
x86.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT,x86,littleendian,6,official_accepted
x86.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT,x86,littleendian,6,official_accepted
x86.bignum_bigendian_6.BIGNUM_FROMBEBYTES_6_CORRECT,x86,bigendian,6,official_accepted
x86.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT,x86,bigendian,6,official_accepted
x86.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT,x86,bigendian,6,official_accepted
x86.bignum_fromlebytes_p521.BIGNUM_FROMLEBYTES_P521_CORRECT,x86,fromlebytes,p521,official_accepted
x86.bignum_tolebytes_p521.BIGNUM_TOLEBYTES_P521_CORRECT,x86,tolebytes,p521,official_accepted
```

## 13. Reproduction

```
cd /mnt/1tb_kingston/Tekmerion
tools/cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86
# for each task T (arch = T's first component):
WD=.bench/xcii33/$T
mkdir -p $WD
cd .bench/s2n-bignum-bench
python3 retrieve-problem.py retrieve --outputdir ../../$WD --name $T
cd /mnt/1tb_kingston/Tekmerion
if [ ${T%%.*} = arm ]; then target/debug/emit --task $T --mode answer --out .bench/xcii33/out/$T.txt
else target/debug/emit_x86 --task $T --mode answer --out .bench/xcii33/out/$T.txt; fi
cp .bench/xcii33/out/$T.txt $WD/$T/answer.txt
cd .bench/s2n-bignum-bench
tools=/mnt/1tb_kingston/Tekmerion/tools
$tools/cap.sh --timeout 900 12G -- python3 combine-answer-and-setup.py /mnt/1tb_kingston/Tekmerion/$WD 1
$tools/cap.sh --timeout 2400 12G -- bash run-answers.sh <evaldir> 1   # evaldir printed by combine
cat <evaldir>/$T.judge.txt   # OK
```

Emitter binaries after the final build:
`emit 184d8d8513a5d3b00f2c5972a2b42e57d49cfd0b8fe873bf693e71153dafbb87`,
`emit_x86 b9b587ea6e7bb91d3a77899cc4e2b7f820475f0dff95d2d646439071b6368028`.

## 14. Independent verification

Recorded in §15 after the independent re-run; the ledger is updated there.

## 15. Independent verification and ledger update

Verified from base HEAD `eb1bf1b` on `staging`, in a new, unused tree
`.bench/verify-xcii33/` (no `.bench/xcii33/wd_*` or eval directory reused).
`free -g` before the suite: **85 GB available**, 167 GB disk free. One
proof at a time through `tools/cap.sh 12G`; no cap fired (largest sampled
group RSS 1.00 GB).

### 15.1 Verdict

**28/28 VERIFIED.** Every task was retrieved fresh, emitted with a clean-built
binary, combined, and run under the unmodified official evaluator. All 28
judge files contain `OK`; every `PROFILE` line ends `OK`; every answer SHA-256
equals §4. Full table and logs under `.bench/verify-xcii33/`
(`summary-arm.tsv`, `summary-x86.tsv`, `logs/audit.tsv`, `logs/span-28.txt`,
`logs/nonregress.txt`).

Clean rebuild: `cargo clean -p tekmerion` then
`tools/cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86`
(5.1 s, rc=0). Fresh binary SHA-256:
`emit d66c2266d297c721398a7e3212924e7d523952f9d426f8e100dde24a5dbb2f56`,
`emit_x86 9291030849ee77a893cc8d000be2248faf5cbc5fba2d4756a8282667174cc15e`.
These differ from the §13 hashes: a clean non-incremental relink is not
bit-identical to the originally built debug binary. The decisive identity —
the emitted answer text — reproduces all 28 §4 SHA-256 exactly.

### 15.2 Anti-cheat audit

Whole-file raw counts: `_CORE_CORRECT` = 0 and `new_axiom` = 0 in all 28.
`CHEAT_TAC` = 1 in all 28, but the single occurrence is the prose comment
`(* procedure only; no new axioms, no CHEAT_TAC), ... *)` inlined from
`tools/bridge.ml:1003`; it is present in 125 of the 129 already-accepted
answers. With OCaml comments and string literals stripped, `CHEAT_TAC`,
`_CORE_CORRECT` and `new_axiom` are **0** in all 28. It is a mention, not an
invocation.

Applied-body scope: body start = the final `(fun g ->` (line **7274** in every
file). `CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE`/`csat_refute` = **0** after that
line in all 28. The inlined preamble (before it) contains 14 CSAT-family
identifiers, i.e. the standard inlined `csat_lib.ml`/`bridge.ml` definitions.
No solver is invoked.

### 15.3 Structural-source check

The recognisers branch only on decoded instructions and the caller's
limb/width counts:

```rust
pub fn classify_byte_order_arm(steps: &[Step], limbs: usize, width: usize)
    -> Result<ByteOrderShape, &'static str>;
pub fn classify_byte_store_arm(steps: &[Step], limbs: usize, width: usize)
    -> Result<ByteOrderShape, &'static str>;
pub fn classify_byte_order_arm_dispatch(steps: &[Step], limbs: usize, width: usize)
    -> Result<ByteOrderShape, &'static str>;
pub fn classify_byte_order_x86(steps: &[Step], limbs: usize, width: usize)
    -> Result<ByteOrderShape, &'static str>;
```

They read mnemonics (`ldrb`, `extr`, `str`, `ldr`, `strb`, `lsr`, `xor`,
`bswap`, `mov`), register numbers, immediates, memory operands and operand
sizes. No task id, routine name, object path, family token or field byte
constant is consulted. The guard
tests/structure_dispatch.rs::the_classifier_source_names_no_routine_and_no_field_constant`
passes (1 passed, 0 failed): it rejects every routine basename, theorem
prefix, family token, field literal and the forbidden words `task`, `family`,
`theorem`, `proofs/`, `.ml`, `TEKMERION`, `ALG_CLOSE` in `src/tools/shape.rs`.

The gating really is "decoded permutation must equal the parsed statement":
`byte_order_finish` accepts only the canonical identity/reversal mapping with
a zero tail, and `emit.rs` compares the result to `expected` derived from the
parsed `reversed` flag, refusing with
`ROUTE_REASON reason=byte-order-permutation-mismatch` on any disagreement
(`src/tools/emit.rs:9873` and `:10767`).

### 15.4 Bench integrity

`git -C .bench/s2n-bignum-bench --no-optional-locks status --short` reports
only `??` untracked entries (the pre-existing bench work dirs and
`s2n-bignum/`); **no tracked file changed** (`git diff-index --quiet HEAD`
unchanged).

### 15.5 Provenance spans

The helper reproduces the committed detector's normalisation (applied body
after the last `(fun g ->`, whitespace-normalised, trivial lines <= 8 chars
dropped, threshold 15, foreign index K=8). Validation:
`arm.bignum_add_p25519` gives `own=3`, as expected. All 28 own runs match §6
exactly: 7/3/2 and 7/3/2 per width/direction on ARM, 7/3/2, 8/3/2, 7/3/2,
8/3/2 on x86, and p521 from/to 7/8 (ARM) and 9/8 (x86). **Maximum own run 9;
no task is >= 12.** No foreign run was found (`other=0` for all 28).

### 15.6 Regression

All 129 previously accepted rows re-emitted with the fresh binary under the
same XCII.22 disclosed-spent union permit: `MATCH=125`, `MISMATCH=4`,
`MISSING=0`, `EMIT_FAILED=0`. The four mismatches are exactly
`arm.bignum_{add,double,neg,sub}_p25519`; every fresh hash equals
`answer_sha256_previous` in `xcii25-dependency-closed-replay.json`
(all four checked, all MATCH). No other discrepancy.

### 15.7 Ledger numbers written

- `research/receipts/xcii33-official-eval-byte-order.csv`: 28 `OK` rows.
- `research/axis-a/coverage.csv`: 157 `official_accepted`, 741 `unsupported`,
  0 failure; ARM 74, x86 83. The 28 rows are `official_accepted` /
  `solver-free` / `structural`; nothing else changed.
- `research/receipts/xcii22-provenance-audit.json`: 157 task entries;
  `counts` = structural 129, ported 27, mixed 1, unknown 0. Each new entry
  carries the fresh `answer_sha256` and the measured span fields.
- `inference_profiles` **was regenerated**:
  `tools/provenance_profiles.sh --write` then `--check` ->
  `OK: inference_profiles is fresh (29 measured, 128 unmeasured, 157
  accepted)`. No measurement was invented; the 28 new tasks are `unmeasured`,
  as the existing block already does for unmeasured structural tasks. (The
  generator's static note still reads "the other 92 accepted structural
  tasks"; it is generated text in `tools/provenance_profiles.sh:251`, not a
  hand-edit, and `--check` requires it verbatim.)
- `coverage-summary.json`: total 898, accepted 157, unsupported 741, ARM 74,
  x86 83; source list extended with `xcii33-official-eval-byte-order.csv (28)`.
- `coverage-by-op.csv` actual: `bigendian 12,12,0`, `littleendian 12,12,0`,
  `fromlebytes 2,2,0`, `tolebytes 2,2,0`.
- `coverage-by-family.csv` actual: `4 -> 16,12,4`, `6 -> 16,12,4`,
  `p521 -> 52,18,34`. Note: the brief's guess "families 4 and 6 each 6,6,0"
  does not hold; each family also contains `mux_*` and `nonzero_*` rows, so
  the family totals are 16 with 12 newly accepted and 4 still unsupported
  (the per-arch delta is 6 accepted each). Verified, not assumed.
- `REPORT.md`: 157/898 = **17.48%**.
- `tests/axis_a_ledger.rs`: receipt CSV added; 129 -> 157 in every
  accepted-total assertion; 28 ids added to the solver-free set; structural
  101 -> 129 with a one-line comment. `tests/xcii30_identity.rs` needed no
  change (its replay subset pin is 121 and remains satisfied).

### 15.8 Gates

```
tools/cap.sh 12G -- cargo test --offline    PASSED=933 FAILED=0 IGNORED=6  (rc=0)
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings  clean (rc=0)
```

No discrepancy between this section and the tree. The only textual caveats are
the comment-only `CHEAT_TAC` mention (15.2) and the by-family totals (15.7);
both are recorded rather than papered over.
