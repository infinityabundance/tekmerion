# XCII.474 — kernel checks of variant A and a 5-variant register-permutation sample

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging` at `a25e688` (`T11.87.2: measure schedule and substitution mutations`).
  No branch created or switched; nothing committed, pushed, or tagged.
- **Tasks:** T11.77.27 / T11.87.1 (variant A) and T11.87.8 (seeded sample, emission → verification).
- **Result in one line:** variant A now **closes in the kernel** — `===CLOSED===`,
  `===VERDICT=== status=checked`, conclusion `00dd0e49…`, `hyp=0`, `frees=0`,
  `axiom_mask=1,2,3` — and is refused only by strict-admission `ObjectMismatch`
  (original `2cd7c6ce…` vs variant `5270f8bd…`). All five sampled register-permutation
  variants also **close in the kernel** with `hyp=0`, `frees=0`, `axiom_mask=1,2,3`; each is
  refused at strict admission by `ConclusionMismatch` (variants 0/1/3, whose generated query
  names a different exit than the frozen statement) or `ObjectMismatch` (variants 2/4).
- **Scope / honesty:** these are **historical, object-specific kernel checks**. They are **not**
  strict admission (no record is admitted), **not** independent synthesis, and **not** a
  coverage change. The frozen query, objects, golden answers, `pass_close.rs`, `TODO.md`, and
  the source were not modified.

---

## 0. Resource record

`free -g` before the build:

```
               total        used        free      shared  buff/cache   available
Mem:             125          63          60           0           2          62
Swap:            125          55          69
```

`free -g` immediately before the variant-A 12 G sealed run (available `64 ≥ 3×12 = 36`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          60          62           0           3          64
Swap:            125          58          66
```

`free -g` immediately before each sampled 12 G sealed run:

| run | available (GiB) | total | used | free | buff/cache | swap used |
| --- | --- | --- | --- | --- | --- | --- |
| variant 000 | 64 | 125 | 61 | 61 | 3 | 58 |
| variant 001 | 64 | 125 | 61 | 61 | 3 | 58 |
| variant 002 | 65 | 125 | 60 | 62 | 4 | 59 |
| variant 003 | 66 | 125 | 58 | 63 | 4 | 62 |
| variant 004 | 70 | 125 | 55 | 66 | 4 | 65 |

Every allocating command ran through `tools/cap.sh` (8 G for build/emit, 12 G for HOL). One HOL
process at a time, sequential, one target. Disk after all runs:
`/dev/nvme1n1p1 1.3T 1.2T 84G 94% /mnt/1tb_kingston` (`84 G ≥ 3 G`). `.bench/` is git-ignored.

---

## 1. Emitter currency

`target/debug/emit_x86` predated `src/tools/failure.rs` and `Cargo.toml`, so it was rebuilt:

```
$ tools/cap.sh 8G -- cargo build --offline --bin emit_x86
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 12.10s
cap.sh: group=2771845 rc=0 sampled_group_peak_rss_kb=2713096 max_process_vmhwm_kb=2860716
```

---

## 2. Part 1 — variant A (T11.77.27 / T11.87.1)

### 2.1 Inputs

| input | path | sha256 |
| --- | --- | --- |
| variant-A object | `.bench/s2n-bignum/x86/generic/bignum_madd_variant.o` | `5270f8bd55a5234b6d26ce337e840c876dbe6bf381e49a7cb7dc11ebcde2a820` (1 456 B) |
| frozen statement | `.bench/xcii339/x86madd/query.txt` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` (970 B) |

### 2.2 Emission (deterministic)

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_variant.o \
    --query .bench/xcii339/x86madd/query.txt --theorem BIGNUM_MADD_CORRECT --op madd \
    --mode answer --out .bench/xcii474/emit/variantA.answer
...
ROUTE_REASON reason=madd-answer bytes=98139 count=p outer_head=pc + 0x1e outer_test=pc + 0x7c inner_head=pc + 0x4c inner_test=pc + 0x65 ret=0x8e
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=98139 outer_composed=true summed=["R10"]
wrote .bench/xcii474/emit/variantA.answer mode=answer task=BIGNUM_MADD_CORRECT entry=0 last=50 neg=false accumulate=[] bytes=169177
cap.sh: group=2772567 rc=0 sampled_group_peak_rss_kb=13608 max_process_vmhwm_kb=13776

$ sha256sum .bench/xcii474/emit/variantA.answer
7bc1cf8f117d16e2adad44302b90f2cf884abc60da14f618a7f82e429b13c102  .bench/xcii474/emit/variantA.answer
$ wc -c .bench/xcii474/emit/variantA.answer
169177
```

The digest matches the expected variant-A answer `7bc1cf8f…` and the size `169177 B` exactly.
This differs from the earlier variant-A answer `3e8b93fa…` / `c90658ae…` recorded at older
engine revisions, so the current engine's variant-A answer is used here.

### 2.3 Sealed adjudication

```
$ tools/cap.sh --timeout 2400 12G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_variant.o \
    --answer .bench/xcii474/emit/variantA.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii474/sealedA
PI_DONE
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5270f8bd55a5234b6d26ce337e840c876dbe6bf381e49a7cb7dc11ebcde2a820
===END===
cap.sh: group=2773079 rc=0 sampled_group_peak_rss_kb=566192 max_process_vmhwm_kb=566224
===SEALED MANIFEST===
...
object=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/generic/bignum_madd_variant.o sha256=5270f8bd55a5234b6d26ce337e840c876dbe6bf381e49a7cb7dc11ebcde2a820
statement=/mnt/1tb_kingston/Tekmerion/.bench/xcii339/x86madd/query.txt sha256=2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18
expected_statement_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
expected_object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
upstream_proof=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_madd.ml reachable=no read=no
answer=/mnt/1tb_kingston/Tekmerion/.bench/xcii474/emit/variantA.answer sha256=7bc1cf8f117d16e2adad44302b90f2cf884abc60da14f618a7f82e429b13c102
answer_fed=/mnt/1tb_kingston/Tekmerion/.bench/xcii474/sealedA/answer.fed sha256=7bc1cf8f117d16e2adad44302b90f2cf884abc60da14f618a7f82e429b13c102
===END MANIFEST===
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "5270f8bd55a5234b6d26ce337e840c876dbe6bf381e49a7cb7dc11ebcde2a820" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2772613 rc=5 sampled_group_peak_rss_kb=39752 max_process_vmhwm_kb=6224
```

The transcript contains `PI_START`, `PI_PRODUCT`, and the `PI_*` close steps before
`===CLOSED===` (`PI_START` count = 1, `PI_PRODUCT` count = 1), so `PASS_CLOSE_TACTIC` was
**entered and completed**. `===RESIDUAL===` is immediately followed by `===CLOSED===`: **no
residual subgoals**. The kernel returned `status=checked` with the frozen conclusion digest
`00dd0e49…`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3`. Admission is refused **only** by
`ObjectMismatch` (pinned original object vs the variant object), which is the expected
provenance gate and **not** a close failure. Wall time ≈ 134 s (emit finished 23:07:03 UTC,
transcript closed 23:09:19 UTC).

---

## 3. Part 2 — seeded register-permutation sample (T11.87.8)

The five sample variants were taken from `research/experiments/xcii464/manifest.json`
(`operators.register_permutation.variants[0..4]`). Each used its own object, its own generated
query, and the answer recorded in the manifest `generated_query` arm. All object, query, and
answer digests were recomputed and match the manifest (answers: 169 177 B each).

| # | object sha256 | query sha256 | answer sha256 | query vs frozen |
| --- | --- | --- | --- | --- |
| 0 | `7798f2d346fdb73d0f3216bd028b087386c2a7fa2e440508c70afcb114f578b8` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `a9bce5889aa662f3c64bad9ab06d227b0723158c86b415b3f6d2ca1be6fbce07` | differs (exit `pc+0x83`) |
| 1 | `6ef2967a23e8e20080ced83d1034825e85862d9fc7338e8cfe4a9dd5bfaa3d55` | `9cb13f1f539a339a033d15186a254d50d612be2e2a10bbfb7d5b6ddb4e6b2ebb` | `bd919d65628b60f8fb3a920500b125ff7127b2f4fa82d6fcef3f725ff42be412` | differs (exit `pc+0x85`) |
| 2 | `720e02418df7755da02ccf73cc934c64c70c84a1a093cbaa35967c96398307b8` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `36d1d834c6935f4eef2e0c81f1af1e934791453cebfe171edf8b098bbf7e9d9c` | **equals frozen** |
| 3 | `f716799614944980e1561e9b2a6a9d281f45952057633a8a924aede9dcf3a577` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `fab1ae3b61271f87762aa3852c38c51007f740a0b2fdbe3568267b9d3b4ab65a` | differs (exit `pc+0x83`) |
| 4 | `c607207916bb83022f51f5068d092977bcb8580aab68098f749a7659efe25d47` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `c306c4d03117fa239a455fae426a05f0b71bd686bc2af5ef4bc252ec21fbf24e` | **equals frozen** |

Spot-check that the freshly built emitter reproduces the stored answer (variant 0):

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_register_permutation_000.o \
    --query .bench/xcii464/query/register_permutation_000.query \
    --theorem BIGNUM_MADD_CORRECT --op madd --mode answer \
    --out .bench/xcii474/emit/rp000.recheck.answer
wrote .bench/xcii474/emit/rp000.recheck.answer ... bytes=169177
cap.sh: group=2818965 rc=0 sampled_group_peak_rss_kb=13428 max_process_vmhwm_kb=13736
$ sha256sum .bench/xcii474/emit/rp000.recheck.answer .bench/xcii464/answer/register_permutation_000.generated.answer
a9bce5889aa662f3c64bad9ab06d227b0723158c86b415b3f6d2ca1be6fbce07  .bench/xcii474/emit/rp000.recheck.answer
a9bce5889aa662f3c64bad9ab06d227b0723158c86b415b3f6d2ca1be6fbce07  .bench/xcii464/answer/register_permutation_000.generated.answer
```

Each run used a fresh workdir and the same sealed invocation shape:

```
tools/cap.sh --timeout 2400 12G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/register_permutation_NNN.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_register_permutation_NNN.o \
    --answer .bench/xcii464/answer/register_permutation_NNN.generated.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii474/sealed_NNN
```

### 3.1 Variant 0 — kernel CLOSED; `ConclusionMismatch`

```
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=7798f2d346fdb73d0f3216bd028b087386c2a7fa2e440508c70afcb114f578b8
===END===
cap.sh: group=2780911 rc=0 sampled_group_peak_rss_kb=551036 max_process_vmhwm_kb=551036
...
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2780462 rc=5 sampled_group_peak_rss_kb=39644 max_process_vmhwm_kb=8272
```

Wall time 127 s. Kernel rc 0, `PI_START`/`PI_PRODUCT` present, no residual. The refusal is
`ConclusionMismatch` because this variant's generated query names exit `pc+0x83` (the object
returns at `0x8d`), so the proved conclusion differs from the frozen statement's `00dd0e49…`.
This is a statement/identity gate, not a close failure.

### 3.2 Variant 1 — kernel CLOSED; `ConclusionMismatch`

```
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=dacc06d1129e748ec7076a7840b10734a04d445bcb969497e08b66c022b25c56 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=6ef2967a23e8e20080ced83d1034825e85862d9fc7338e8cfe4a9dd5bfaa3d55
===END===
cap.sh: group=2788226 rc=0 sampled_group_peak_rss_kb=565908 max_process_vmhwm_kb=565940
...
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "dacc06d1129e748ec7076a7840b10734a04d445bcb969497e08b66c022b25c56" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2787772 rc=5 sampled_group_peak_rss_kb=39640 max_process_vmhwm_kb=6164
```

Wall time 129 s. Kernel rc 0, no residual, `hyp=0`/`frees=0`/`axiom_mask=1,2,3`. Refused by
`ConclusionMismatch` (this variant's query names exit `pc+0x85`).

### 3.3 Variant 2 — kernel CLOSED; `ObjectMismatch`

```
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=720e02418df7755da02ccf73cc934c64c70c84a1a093cbaa35967c96398307b8
===END===
cap.sh: group=2795721 rc=0 sampled_group_peak_rss_kb=567032 max_process_vmhwm_kb=567032
...
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "720e02418df7755da02ccf73cc934c64c70c84a1a093cbaa35967c96398307b8" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2795269 rc=5 sampled_group_peak_rss_kb=39676 max_process_vmhwm_kb=6172
```

Wall time 128 s. Query equals the frozen statement, so the conclusion is the frozen
`00dd0e49…`; the only refusal is `ObjectMismatch`.

### 3.4 Variant 3 — kernel CLOSED; `ConclusionMismatch`

```
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=f716799614944980e1561e9b2a6a9d281f45952057633a8a924aede9dcf3a577
===END===
cap.sh: group=2803206 rc=0 sampled_group_peak_rss_kb=554144 max_process_vmhwm_kb=554144
...
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2802729 rc=5 sampled_group_peak_rss_kb=39740 max_process_vmhwm_kb=6228
```

Wall time 129 s. Variant 3 shares variant 0's generated query (exit `pc+0x83`) but has a
different object, so it proves the same conclusion `f24c04a5…` and is refused by
`ConclusionMismatch`.

### 3.5 Variant 4 — kernel CLOSED; `ObjectMismatch`

```
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=c607207916bb83022f51f5068d092977bcb8580aab68098f749a7659efe25d47
===END===
cap.sh: group=2811034 rc=0 sampled_group_peak_rss_kb=566672 max_process_vmhwm_kb=566800
...
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "c607207916bb83022f51f5068d092977bcb8580aab68098f749a7659efe25d47" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2810394 rc=5 sampled_group_peak_rss_kb=39908 max_process_vmhwm_kb=6220
```

Wall time 130 s. Query equals the frozen statement; refusal is only `ObjectMismatch`.

### 3.6 Sample summary

| # | kernel | verdict | hyp/frees/mask | residual | refusal | wall (s) |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch | 127 |
| 1 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch | 129 |
| 2 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch | 128 |
| 3 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch | 129 |
| 4 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch | 130 |

**Verified/refused for this sample:** 5/5 kernel-checked (`===CLOSED===`, `status=checked`),
0 close failures; 5/5 refused at strict admission — 3 by `ConclusionMismatch` (statement exit
differs from frozen) and 2 by `ObjectMismatch` (object identity differs). Every refusal is a
provenance/identity gate; none is a tactic exception or residual.

---

## 4. Classification and scope

- No tactic exceptions, no residuals, no structural failures in any of the six runs. All six
  produced `===CLOSED===` with `hyp=0`, `frees=0`, `axiom_mask=1,2,3`.
- Variant A's kernel outcome is definitive: **closed/checked** with the frozen conclusion
  `00dd0e49…`; the sole refusal is the expected `ObjectMismatch`.
- These are **historical, object-specific** checks. No strict admission is claimed; the sample
  variants are refused on statement/object identity. Nothing here changes coverage, the
  trusted base, or any published count.
- Untouched: the query, objects, golden answers, `src/tools/arith_derive/pass_close.rs`,
  `TODO.md`, and all tracked source. `.bench/` outputs are git-ignored.

Artifacts: `.bench/xcii474/emit/`, `.bench/xcii474/sealedA/`, `.bench/xcii474/sealed_00{0..4}/`
(each with `transcript.txt`), `.bench/xcii474/emit/rp000.recheck.*`.

---

## 5. `git status --short` (after writing this receipt)

```
?? research/receipts/xcii474-kernel-variant-checks.md
```

(Only the new, untracked receipt; `.bench/` is git-ignored. Nothing committed, pushed, or tagged.)
