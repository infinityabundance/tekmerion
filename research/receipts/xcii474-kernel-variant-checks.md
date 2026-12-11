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

---

## 6. Part 3 — register-permutation indices 5–19 (T11.87.8, continuation)

- **Repository / branch:** `/mnt/1tb_kingston/Tekmerion`, `staging` at `87553b7`. No branch
  created or switched; nothing committed, pushed, or tagged. This section is append-only.
- **Scope:** kernel checks of `operators.register_permutation.variants[5..19]` from
  `research/experiments/xcii464/manifest.json`, 15 variants, **sequentially**, one sealed process
  at a time. Stopped after index 19 as instructed; indices 20–49 were not started.
- **Result in one line:** all 15 variants **close in the kernel** — `===RESIDUAL===` immediately
  followed by `===CLOSED===`, `===VERDICT=== status=checked`, `hyp=0`, `frees=0`,
  `axiom_mask=1,2,3` — and each is refused at strict admission, 9 by `ConclusionMismatch` and 6 by
  `ObjectMismatch`. **No strict admission is claimed.**

### 6.1 Calibration decision (recorded)

The completed same-shape madd adjudications (sample 0–4) had peak group RSS
`551 036–567 032 KB` (read from their `cap.sh` lines; Part 2 above). These runs therefore used a
**3 G** cap — about 5× the measured peak — rather than 12 G. The host gate is `3 × 3 G = 9 GiB`;
`free -g` before every run reported ≥ 53 GiB available, so the gate held with wide margin.
A cap was not used as a retry mechanism: had one fired, the batch would have stopped and been
reported as `capped` at 3 G.

### 6.2 Inputs (recomputed, not trusted)

Objects, generated queries, and answers for 5–19 were re-hashed and compared with
`manifest.json` (`operators.register_permutation`: `variants[i].object_sha256`,
`variants[i].generated_query_sha256`, and `arms.generated_query.results[i].answer_sha256`):

- 15/15 objects present and matching; 15/15 queries present and matching.
- 15/15 answers present, **169 177 B** each, and matching the manifest hash; none duplicated.
- No answer was absent, so no answer was re-emitted with `target/debug/emit_x86`.

Each sealed run's own `manifest.txt` re-records the object/statement/answer digests it consumed;
the per-variant table below is read from those files and the transcripts, not transcribed by hand.

### 6.3 `free -g` immediately before each run

| variant | total | used | free | buff/cache | available | swap used |
| --- | --- | --- | --- | --- | --- | --- |
| 005 | 125 | 65 | 57 | 3 | 60 | 62 |
| 006 | 125 | 67 | 56 | 2 | 57 | 63 |
| 007 | 125 | 67 | 57 | 2 | 58 | 62 |
| 008 | 125 | 71 | 52 | 2 | 53 | 63 |
| 009 | 125 | 71 | 52 | 2 | 53 | 64 |
| 010 | 125 | 70 | 53 | 2 | 54 | 65 |
| 011 | 125 | 67 | 56 | 2 | 57 | 68 |
| 012 | 125 | 70 | 54 | 2 | 55 | 69 |
| 013 | 125 | 65 | 59 | 2 | 60 | 77 |
| 014 | 125 | 60 | 63 | 2 | 64 | 83 |
| 015 | 125 | 57 | 66 | 2 | 67 | 86 |
| 016 | 125 | 58 | 65 | 2 | 67 | 86 |
| 017 | 125 | 58 | 65 | 2 | 66 | 85 |
| 018 | 125 | 59 | 64 | 2 | 66 | 84 |
| 019 | 125 | 59 | 64 | 2 | 66 | 84 |

`free -g` after the batch (23:56Z, before writing this section):

```
               total        used        free      shared  buff/cache   available
Mem:             125          60          63           0           2          65
Swap:            125          83          42
```

Disk unchanged: `/dev/nvme1n1p1 1.3T 1.2T 84G 94% /mnt/1tb_kingston` (`84 G ≥ 3 G`).
`.bench/` is git-ignored.

### 6.4 Exact command shape

Each run used a fresh workdir and differed only in `NNN`:

```
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/register_permutation_NNN.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_register_permutation_NNN.o \
    --answer .bench/xcii464/answer/register_permutation_NNN.generated.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii474/sealed_NNN
```

Full stdout+stderr for 008–019 is retained at `.bench/xcii474/logs/rpNNN.log`; 005–007 were
captured directly (no log redirection) and their transcripts and manifests are in their workdirs.
The outer and inner `cap.sh` both used `3G`; no run printed an out-of-memory or
`Cannot allocate` line, and all kernel `cap.sh` lines read `rc=0`.

For 005–007, whose `Rejection:` line was not redirected to a log at run time, the rejection was
regenerated **without re-running the kernel** from the retained transcript with the shipped
adjudicator (identical output to the run; `rc=1`):

```
$ ./target/debug/adjudicate --theorem BIGNUM_MADD_CORRECT \
    --conclusion-sha256 00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f \
    --object-sha256 2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80 \
    --answer .bench/xcii474/sealed_00N/answer.fed --answer-digest <that answer's sha256> \
    --transcript .bench/xcii474/sealed_00N/verdict.transcript \
    --exit-code 0 --source x86.bignum_madd.BIGNUM_MADD_CORRECT
Rejection: ConclusionMismatch { ... found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }   # 005, 007
Rejection: ObjectMismatch { ... found: "216bfc1628291b12ad87d00316b79b6b44194798df92ee54161e7f8689ab5f1b" }        # 006
```

### 6.5 Per-variant table

The object/query/answer digests are the ones each run consumed (from its `manifest.txt`); the
conclusion and peak are read from `verdict.transcript`; the wall time is the difference between
the printed UTC start and end stamps. `q=frozen` is `generated_query_equals_frozen`.

| # | object sha256 | query sha256 | answer sha256 | q=frozen | exit | conclusion | kernel peak (KB) | rejection | wall (s) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 5 | `2c4d0d9e07be80d44cc5855ef920a66613180b6c1485a21ce5d6e9ab3a7a2531` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `8f056c6e24cdb1e8513d1fe8171745439f15a16dad5b0f448475029db2336037` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 473100 | ConclusionMismatch | 131 |
| 6 | `216bfc1628291b12ad87d00316b79b6b44194798df92ee54161e7f8689ab5f1b` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `ad016d907569c7eeeb060c4bf766bdccc1e90adcee25ce4a28a155b32b2ba4e4` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 520976 | ObjectMismatch | 128 |
| 7 | `1278462102c55856d72496457da2a5c14eaf9eb596c3abbe0906d9de441ee9ad` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `2129a8ed797036b8dbef7727a3413ca8e35bd1d5af5945cd186243a8c7a282c2` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 480012 | ConclusionMismatch | 132 |
| 8 | `e36573ddbbbc44e4ec819bbb463069d9c8e359e3186f0258fea0066ad244f643` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `9b288c790a7c73d91eb367183551023a8bf3be1b2682a5670295fe81a828e81b` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 569672 | ObjectMismatch | 129 |
| 9 | `061ae19cab6381ba20f6e0b83a1e069f6fd09ac25be49d7097a9a6f889015fc1` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `edd38445a55713e9e4633b5887f2c7fb1988dbbaef58ca0f4c8737390cc839ba` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 513368 | ObjectMismatch | 129 |
| 10 | `25b3c59cdd241d091620c0177c930284264b1204a21c9e4b3465d2906cddee46` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `2f5e2aa9d74446a0f1074582271d0c5fa0b5936be8a1c6ab0972018a5d33056d` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 477864 | ConclusionMismatch | 130 |
| 11 | `7bda879deec8db589abec3e37c1e29647e5bc0214a36c9ac4662af53d79cd433` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `647bf1ae727aa6645e4a4b9d7eb7190b983cfc9e4c13f66df672a2c26c780a6e` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 524460 | ConclusionMismatch | 131 |
| 12 | `02964af6e40b73276f96ec39cd9112cbfb10157c3e2a31fedc7b6253b9164e4b` | `9cb13f1f539a339a033d15186a254d50d612be2e2a10bbfb7d5b6ddb4e6b2ebb` | `8965b0bd2e1c6d7d59ea4db1e826921703a6516728895668535ad8bbbfcf8d29` | no | `0x85` | `dacc06d1129e748ec7076a7840b10734a04d445bcb969497e08b66c022b25c56` | 564664 | ConclusionMismatch | 132 |
| 13 | `b950b8dc038585da02e5470d0cdf2bdb2d60be33b86f79b3ecd190144f2a71d2` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `91352f8aea56b7f00c55b32f5ba73e532a21ebe5775571cb49fdc8ced59f9fbd` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 477472 | ConclusionMismatch | 132 |
| 14 | `e59d482700bb0bcb92339a5c1b27d32384bf5dad5504eef8631475f09e330bf6` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `ce0549212325d194a1a919b832c19907d944d689bff16bf006e354f36c662dd9` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 481896 | ConclusionMismatch | 130 |
| 15 | `bfb82d8fba607e95e6caaad115b6052196cd64b83a93ed6ccaf17ed1abe6fe7a` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `ea51a0d729d6202da314e2e4d7517f94be085500ba4d168fa47fd88d965fba71` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 564564 | ObjectMismatch | 128 |
| 16 | `23a967d9d8c8c39b238d7a21826b9cf4b5294685ae149e72056ae08907dd9b0c` | `9cb13f1f539a339a033d15186a254d50d612be2e2a10bbfb7d5b6ddb4e6b2ebb` | `5cfd66a450b16012ccda752e79d37bbc9410ae984517ddfecb6b2edd72a96103` | no | `0x85` | `dacc06d1129e748ec7076a7840b10734a04d445bcb969497e08b66c022b25c56` | 567580 | ConclusionMismatch | 128 |
| 17 | `8fc3d14f848d9a7a3b70bc6dcaa3f2f98d0f8baa6d6ef1a3007763ea6e1b2dc9` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `50cc6ac1529c9ccadfff1e1f217a0b3f1be9ecd85a81da54ad81d8377dbcfe5a` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 564788 | ObjectMismatch | 127 |
| 18 | `3f9be8dad1513718be94852079b2c55218e2646701e4e2fcec859a7d7306ef39` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `2d56baae81e8125829d08d1af6785f94f0772fbfe58e32fa1131693877bc3334` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 479908 | ConclusionMismatch | 127 |
| 19 | `247aff6c4d0e386733e9c9a51ed852fb4a1c703e614516e9e9e939114019b6e9` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `036830bc6b302ce84a7055b359a6b3fe01d2f674f1489eee4e2b5c68a1679324` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 483912 | ObjectMismatch | 129 |

Pattern: every `q=frozen` (query equals the frozen statement) proves the frozen conclusion
`00dd0e49…`; a query whose derived exit is `0x83` proves `f24c04a5…`; exit `0x85` proves
`dacc06d1…`. Object identity is independent of the conclusion, so the equals-frozen rows are
`ObjectMismatch` and the exit-changing rows are `ConclusionMismatch`.

### 6.6 Verbatim key lines per variant

Each block is taken from `sealed_NNN/verdict.transcript` (and, for the `Rejection:` line,
from `logs/rpNNN.log` or the adjudicator re-run described in 6.4); the final `cap.sh` line is the
kernel run (`rc=0`). The outer wrapper returned `rc=5` on every variant (expected adjudicator
refusal, kernel `rc=0`).

```
--- 005 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=2c4d0d9e07be80d44cc5855ef920a66613180b6c1485a21ce5d6e9ab3a7a2531
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2821334 rc=0 sampled_group_peak_rss_kb=473100 max_process_vmhwm_kb=473100
--- 006 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=216bfc1628291b12ad87d00316b79b6b44194798df92ee54161e7f8689ab5f1b
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "216bfc1628291b12ad87d00316b79b6b44194798df92ee54161e7f8689ab5f1b" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2829734 rc=0 sampled_group_peak_rss_kb=520976 max_process_vmhwm_kb=520976
--- 007 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=1278462102c55856d72496457da2a5c14eaf9eb596c3abbe0906d9de441ee9ad
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2837152 rc=0 sampled_group_peak_rss_kb=480012 max_process_vmhwm_kb=480012
--- 008 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=e36573ddbbbc44e4ec819bbb463069d9c8e359e3186f0258fea0066ad244f643
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "e36573ddbbbc44e4ec819bbb463069d9c8e359e3186f0258fea0066ad244f643" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2845846 rc=0 sampled_group_peak_rss_kb=569672 max_process_vmhwm_kb=569672
--- 009 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=061ae19cab6381ba20f6e0b83a1e069f6fd09ac25be49d7097a9a6f889015fc1
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "061ae19cab6381ba20f6e0b83a1e069f6fd09ac25be49d7097a9a6f889015fc1" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2853764 rc=0 sampled_group_peak_rss_kb=513368 max_process_vmhwm_kb=513368
--- 010 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=25b3c59cdd241d091620c0177c930284264b1204a21c9e4b3465d2906cddee46
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2861701 rc=0 sampled_group_peak_rss_kb=477864 max_process_vmhwm_kb=477864
--- 011 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=7bda879deec8db589abec3e37c1e29647e5bc0214a36c9ac4662af53d79cd433
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2869185 rc=0 sampled_group_peak_rss_kb=524460 max_process_vmhwm_kb=524460
--- 012 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=dacc06d1129e748ec7076a7840b10734a04d445bcb969497e08b66c022b25c56 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=02964af6e40b73276f96ec39cd9112cbfb10157c3e2a31fedc7b6253b9164e4b
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "dacc06d1129e748ec7076a7840b10734a04d445bcb969497e08b66c022b25c56" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2877468 rc=0 sampled_group_peak_rss_kb=564664 max_process_vmhwm_kb=564696
--- 013 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b950b8dc038585da02e5470d0cdf2bdb2d60be33b86f79b3ecd190144f2a71d2
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2885304 rc=0 sampled_group_peak_rss_kb=477472 max_process_vmhwm_kb=477472
--- 014 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=e59d482700bb0bcb92339a5c1b27d32384bf5dad5504eef8631475f09e330bf6
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2893364 rc=0 sampled_group_peak_rss_kb=481896 max_process_vmhwm_kb=481896
--- 015 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=bfb82d8fba607e95e6caaad115b6052196cd64b83a93ed6ccaf17ed1abe6fe7a
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "bfb82d8fba607e95e6caaad115b6052196cd64b83a93ed6ccaf17ed1abe6fe7a" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2900827 rc=0 sampled_group_peak_rss_kb=564564 max_process_vmhwm_kb=564596
--- 016 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=dacc06d1129e748ec7076a7840b10734a04d445bcb969497e08b66c022b25c56 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=23a967d9d8c8c39b238d7a21826b9cf4b5294685ae149e72056ae08907dd9b0c
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "dacc06d1129e748ec7076a7840b10734a04d445bcb969497e08b66c022b25c56" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2908115 rc=0 sampled_group_peak_rss_kb=567580 max_process_vmhwm_kb=567612
--- 017 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=8fc3d14f848d9a7a3b70bc6dcaa3f2f98d0f8baa6d6ef1a3007763ea6e1b2dc9
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "8fc3d14f848d9a7a3b70bc6dcaa3f2f98d0f8baa6d6ef1a3007763ea6e1b2dc9" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2915507 rc=0 sampled_group_peak_rss_kb=564788 max_process_vmhwm_kb=564820
--- 018 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=3f9be8dad1513718be94852079b2c55218e2646701e4e2fcec859a7d7306ef39
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2922661 rc=0 sampled_group_peak_rss_kb=479908 max_process_vmhwm_kb=479908
--- 019 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=247aff6c4d0e386733e9c9a51ed852fb4a1c703e614516e9e9e939114019b6e9
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "247aff6c4d0e386733e9c9a51ed852fb4a1c703e614516e9e9e939114019b6e9" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2930058 rc=0 sampled_group_peak_rss_kb=483912 max_process_vmhwm_kb=483912
```

### 6.7 Batch summary and cumulative count

| # | kernel | verdict | hyp/frees/mask | residual | refusal |
| --- | --- | --- | --- | --- | --- |
| 5 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 6 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |
| 7 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 8 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |
| 9 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |
| 10 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 11 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 12 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 13 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 14 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 15 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |
| 16 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 17 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |
| 18 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 19 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |

**This batch:** 15/15 kernel-checked (`===CLOSED===`, `status=checked`, `hyp=0`, `frees=0`,
`axiom_mask=1,2,3`; 0 close failures, 0 residuals, 0 tactic exceptions); 15/15 refused at strict
admission — 9 by `ConclusionMismatch` and 6 by `ObjectMismatch`.

**Cumulative for `register_permutation` (sample 0–4 + this batch, indices 0–19):**

- Kernel-checked: **20/20** (5 from Part 2 + 15 here).
- Refused at strict admission: **20/20** — **12** `ConclusionMismatch` (0, 1, 3, 5, 7, 10, 11, 12,
  13, 14, 16, 18) and **8** `ObjectMismatch` (2, 4, 6, 8, 9, 15, 17, 19).
- Strict admissions: **0**. No `ADMITTED` line was produced.
- Remaining indices not yet run: **20–49** (30 variants). The sweep stopped after 19 as instructed.

### 6.8 Resource and safety notes

- 15 sealed processes, one at a time, `-j1`-equivalent (no parallel proof).
- Peak group RSS across the batch: `473 100–569 672 KB` (≈0.45–0.54 GiB), i.e. the 3 G cap was
  never approached. No cap fired; no run was retried uncapped; no out-of-memory line appeared.
- Wall time per variant 127–132 s (from printed UTC stamps). The inner kernel `cap.sh` reported
  `rc=0` on all 15; the outer wrapper `rc=5` is the expected adjudicator refusal, not a kernel
  failure.
- Untouched: query, objects, golden answers, `src/tools/arith_derive/pass_close.rs`, `TODO.md`,
  and all tracked source. `.bench/` outputs are git-ignored.

Artifacts: `.bench/xcii474/sealed_00{5..9}/` and `.bench/xcii474/sealed_01{0..9}/` (each with
`verdict.transcript`, `manifest.txt`, `answer.fed`), plus `.bench/xcii474/logs/rpNNN.log` for
008–019.

---

## 7. `git status --short` (after appending this section)

```
 M research/receipts/xcii474-kernel-variant-checks.md
```

(Only this receipt is modified; `.bench/` is git-ignored. Nothing committed, pushed, or tagged.)
---

## 8. Part 4 — register-permutation indices 20–39 (T11.87.8, continuation)

- **Repository / branch:** `/mnt/1tb_kingston/Tekmerion`, `staging` at `1bd666b`. No branch created
  or switched; nothing committed, pushed, or tagged. This section is append-only.
- **Scope:** kernel checks of `operators.register_permutation.variants[20..39]`, 20 variants,
  **sequentially**, one sealed process at a time, under the same calibrated **3 G** cap. Stopped
  after index 39 as instructed; indices 40–49 were not started.
- **Result in one line:** all 20 variants **close in the kernel** — `===RESIDUAL===` immediately
  followed by `===CLOSED===`, `===VERDICT=== status=checked`, `hyp=0`, `frees=0`,
  `axiom_mask=1,2,3` — and each is refused at strict admission, 11 by `ConclusionMismatch` and 9 by
  `ObjectMismatch`. **No strict admission is claimed.**

### 8.1 Calibration

Same decision as Part 3: **3 G** cap (≈5× the 551 036–567 032 KB measured same-shape peak), gate
`3 × 3 G = 9 GiB`. `free -g` before every run reported ≥ 54 GiB available. No cap fired; no run was
retried uncapped.

### 8.2 Inputs (recomputed)

Objects, generated queries, and answers for 20–39 were re-hashed against `manifest.json`:
**20/20** objects, **20/20** queries, and **20/20** answers match, each answer **169 177 B**, none
duplicated. No answer was absent, so nothing was re-emitted.
Each run's `manifest.txt` re-records the digests it consumed; the table below is read from those
files and the transcripts.

### 8.3 `free -g` immediately before each run

| variant | total | used | free | buff/cache | available | swap used |
| --- | --- | --- | --- | --- | --- | --- |
| 020 | 125 | 67 | 56 | 2 | 57 | 72 |
| 021 | 125 | 67 | 55 | 3 | 57 | 72 |
| 022 | 125 | 67 | 54 | 4 | 57 | 72 |
| 023 | 125 | 68 | 54 | 4 | 57 | 72 |
| 024 | 125 | 68 | 54 | 4 | 57 | 72 |
| 025 | 125 | 67 | 54 | 4 | 57 | 70 |
| 026 | 125 | 67 | 54 | 4 | 57 | 70 |
| 027 | 125 | 67 | 54 | 4 | 57 | 70 |
| 028 | 125 | 67 | 54 | 4 | 57 | 70 |
| 029 | 125 | 67 | 54 | 4 | 57 | 70 |
| 030 | 125 | 67 | 55 | 4 | 58 | 70 |
| 031 | 125 | 67 | 55 | 4 | 58 | 71 |
| 032 | 125 | 67 | 55 | 4 | 58 | 71 |
| 033 | 125 | 67 | 54 | 4 | 57 | 70 |
| 034 | 125 | 68 | 54 | 4 | 57 | 71 |
| 035 | 125 | 71 | 52 | 3 | 54 | 71 |
| 036 | 125 | 68 | 54 | 3 | 56 | 77 |
| 037 | 125 | 69 | 54 | 2 | 56 | 79 |
| 038 | 125 | 68 | 54 | 3 | 56 | 78 |
| 039 | 125 | 70 | 53 | 2 | 55 | 78 |

`free -g` after the batch (00:42Z, before writing this section):

```
               total        used        free      shared  buff/cache   available
Mem:             125          60          63           0           2          65
Swap:            125          83          42
```

Disk unchanged: `/dev/nvme1n1p1 1.3T 1.2T 84G 94% /mnt/1tb_kingston`.

### 8.4 Exact command shape

Each run used a fresh workdir and differed only in `NNN`:

```
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/register_permutation_NNN.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_register_permutation_NNN.o \
    --answer .bench/xcii464/answer/register_permutation_NNN.generated.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii474/sealed_NNN
```

Full stdout+stderr for every variant is retained at `.bench/xcii474/logs/rpNNN.log` (020–039).
No run printed an out-of-memory or `Cannot allocate` line; all kernel `cap.sh` lines read `rc=0`,
and the outer wrapper read `rc=5` (expected adjudicator refusal).

### 8.5 Per-variant table

Digests are those each run consumed (from `manifest.txt`); conclusion and peak are from
`verdict.transcript`; wall time is the difference of the printed UTC start/end stamps.

| # | object sha256 | query sha256 | answer sha256 | q=frozen | exit | conclusion | kernel peak (KB) | rejection | wall (s) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 20 | `3c0cda0dc578de71948b34da1d642b7653cf1aba1d07e6f2f2dac9b5b9d7236c` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `4f96b44e1493eaaae36b5889cb49db5e462a419c6c3956212b4b87ba009108cc` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 567172 | ConclusionMismatch | 128 |
| 21 | `77bd5473ff8d253d0a94fa84d11c2024a2dae056ef3fcaded8ac808e47213f00` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `0796053d607a9feef0382ce258fc0150eefa5f2bc07df7b70513476f956fed27` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 522848 | ObjectMismatch | 127 |
| 22 | `2e023ae2d8f12cb27bc8e3af18cfcbb4a3eefc6f8f3a6c9a98fdc1068afdf56a` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `ab0bfd761d1ce64c43a2dcfe9654229e1a7cd2317749541f23153d5cff661914` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 544068 | ObjectMismatch | 128 |
| 23 | `ad35579ad5a624ed8d577dc7e5ad1ec75245ba3c2f42cf67e2477c44c1cd064e` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `b69a9eae1e8547f418d976d8c55b8f1b660164821601600bf5cf4b0ba634e8a3` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 569664 | ObjectMismatch | 128 |
| 24 | `c84037269621369a54dfefc536290187f11c2326805138bba71edf53fcb665be` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `2c0000ffc0073fdb1e3a104e7720259e0866b3ca2a051675d65160f690711654` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 566712 | ConclusionMismatch | 127 |
| 25 | `c8b8dd91283cc22452970b708cc6021d54d0594fd6fb824a61f77b00770085eb` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `d2f7c5430f737200afd3a93ac11392509cdfe50a03a9afccaa0b2c42faca4548` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 534724 | ObjectMismatch | 127 |
| 26 | `204bf9062945874b7c4f4ee9d3bc72a7abe3604fd8b1c2919fa5be6930f4fc8a` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `3eb8f40d26e90087d427f57b1a930f76040cd3b20d346a2d6a48ea440e1cf19d` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 476416 | ConclusionMismatch | 127 |
| 27 | `80f723ab05015452dc104556f666684774c0a2112b1a40380930be4e8b7a858c` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `c9ed64b2ce7e10221292b3a62491b8e1232ba7c2775725f9e00e22880fe25f62` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 475312 | ConclusionMismatch | 128 |
| 28 | `7f6029fccc74de7edbd891562be924a25e80e7121060478468420c5d2d0e0374` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `4dbc6b3ddd86daf1fa87697432cdea4256321e77660409e7694db7854fd6da85` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 516432 | ObjectMismatch | 128 |
| 29 | `6f2a8b2d0cd1d58a2f1454c077c9e52d0b5a06cd5228ae9995c97599203778a6` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `8e4c458090a8515787f2055e22e7e4dc17914256940645c83bdd1b0f3d6de886` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 569256 | ObjectMismatch | 134 |
| 30 | `77806a961bd67c3da9e9c1aa7d1cb2018a25cc27d6565cfd34aad7ac1659cedc` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `8f2223aeca12f65517ca52c17ebacf2303bb12a1ce8cb1d5834094a1b9890bf7` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 481652 | ConclusionMismatch | 128 |
| 31 | `760b55b848d1bb422749ee6a519b9d929fb77eb22e9e17a02b4708dd8f8b0def` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `25536e7837740641ad94ee4f8ec9b6114a243df3f2c2d643636aa67464405ba4` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 568504 | ObjectMismatch | 127 |
| 32 | `9f67731ff701166ff177d7b911f7a38b1ee3da240ab38e48288bda0dbec4b2d8` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `4aa430c3eb30e78b3426b4602c8f1640d4d919961720c326cd567a66295db4dd` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 566328 | ObjectMismatch | 128 |
| 33 | `d3d48d67a966172bf479251d91ad426202c5bd1da9e9d14134989c9d0358195d` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `94d8f28d3bee077f9ec2567a01549e2e35f8896066249128927b37a2d16b3c13` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 566096 | ConclusionMismatch | 129 |
| 34 | `a1e2934266bf0666a95cf63150bccfe24e4615f129d32e0977dac9e01ac29da2` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `c57a014e6efedd4d9b8b1ec67e5f16762b74c52c2fb2e297420a0bb3d825f4b2` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 494172 | ConclusionMismatch | 132 |
| 35 | `546e9fa954df3562e61390b260ba949d18e87688ca5ed7c1f1d28cb0b3bfe84b` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `aa8fdbe72149c8a9fa1c7626022cad3b956b00fd7c5330ab7fb27079826b5c71` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 564284 | ConclusionMismatch | 132 |
| 36 | `89d3da0dc72511222a761b088e9a8dffaff24e27cce93802e3724920c3e2cb92` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `4ba8f7f59de92991d0fe2d267aa9811830866fc1ac84b1f175f79f607090c6fc` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 567380 | ObjectMismatch | 131 |
| 37 | `b5734160f939d8bdcdcaa8e789303f3da8fabf753ac4112f5a37ff66b3379d83` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `4addac35c4e045a3e8ac71468abd3e93b61ad4c52f24c03a57d7458b5ae87c59` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 483348 | ConclusionMismatch | 130 |
| 38 | `c6aeb4cb728038cdb75082f6afdef552c7a880656822fd637e9ffc978dfafc45` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `7957d4367b5352d60683cd936ac70c6e6924915a1c85b1c73f63e805963b332f` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 505584 | ConclusionMismatch | 130 |
| 39 | `5c7e82ea9edf2c327f2640537aa15e1f737598b4a7419974f19b2fa470c53169` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `06e0aec018fa49e323d1919da674518a359b42709b7d364aae99411ce90839a8` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 483076 | ConclusionMismatch | 131 |

### 8.6 Verbatim key lines per variant

Each block is from `sealed_NNN/verdict.transcript` plus the `Rejection:` line from
`logs/rpNNN.log`; the final `cap.sh` line is the kernel run (`rc=0`).

```
--- 020 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=3c0cda0dc578de71948b34da1d642b7653cf1aba1d07e6f2f2dac9b5b9d7236c
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2938200 rc=0 sampled_group_peak_rss_kb=567172 max_process_vmhwm_kb=567204
--- 021 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=77bd5473ff8d253d0a94fa84d11c2024a2dae056ef3fcaded8ac808e47213f00
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "77bd5473ff8d253d0a94fa84d11c2024a2dae056ef3fcaded8ac808e47213f00" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2945630 rc=0 sampled_group_peak_rss_kb=522848 max_process_vmhwm_kb=522848
--- 022 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=2e023ae2d8f12cb27bc8e3af18cfcbb4a3eefc6f8f3a6c9a98fdc1068afdf56a
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "2e023ae2d8f12cb27bc8e3af18cfcbb4a3eefc6f8f3a6c9a98fdc1068afdf56a" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2952824 rc=0 sampled_group_peak_rss_kb=544068 max_process_vmhwm_kb=544068
--- 023 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=ad35579ad5a624ed8d577dc7e5ad1ec75245ba3c2f42cf67e2477c44c1cd064e
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "ad35579ad5a624ed8d577dc7e5ad1ec75245ba3c2f42cf67e2477c44c1cd064e" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2960233 rc=0 sampled_group_peak_rss_kb=569664 max_process_vmhwm_kb=569728
--- 024 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=c84037269621369a54dfefc536290187f11c2326805138bba71edf53fcb665be
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2967474 rc=0 sampled_group_peak_rss_kb=566712 max_process_vmhwm_kb=566712
--- 025 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=c8b8dd91283cc22452970b708cc6021d54d0594fd6fb824a61f77b00770085eb
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "c8b8dd91283cc22452970b708cc6021d54d0594fd6fb824a61f77b00770085eb" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2974939 rc=0 sampled_group_peak_rss_kb=534724 max_process_vmhwm_kb=534724
--- 026 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=204bf9062945874b7c4f4ee9d3bc72a7abe3604fd8b1c2919fa5be6930f4fc8a
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2982299 rc=0 sampled_group_peak_rss_kb=476416 max_process_vmhwm_kb=476416
--- 027 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=80f723ab05015452dc104556f666684774c0a2112b1a40380930be4e8b7a858c
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2989464 rc=0 sampled_group_peak_rss_kb=475312 max_process_vmhwm_kb=475312
--- 028 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=7f6029fccc74de7edbd891562be924a25e80e7121060478468420c5d2d0e0374
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "7f6029fccc74de7edbd891562be924a25e80e7121060478468420c5d2d0e0374" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2996870 rc=0 sampled_group_peak_rss_kb=516432 max_process_vmhwm_kb=516432
--- 029 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=6f2a8b2d0cd1d58a2f1454c077c9e52d0b5a06cd5228ae9995c97599203778a6
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "6f2a8b2d0cd1d58a2f1454c077c9e52d0b5a06cd5228ae9995c97599203778a6" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3004120 rc=0 sampled_group_peak_rss_kb=569256 max_process_vmhwm_kb=569320
--- 030 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=77806a961bd67c3da9e9c1aa7d1cb2018a25cc27d6565cfd34aad7ac1659cedc
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3011988 rc=0 sampled_group_peak_rss_kb=481652 max_process_vmhwm_kb=481652
--- 031 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=760b55b848d1bb422749ee6a519b9d929fb77eb22e9e17a02b4708dd8f8b0def
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "760b55b848d1bb422749ee6a519b9d929fb77eb22e9e17a02b4708dd8f8b0def" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3019219 rc=0 sampled_group_peak_rss_kb=568504 max_process_vmhwm_kb=568600
--- 032 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=9f67731ff701166ff177d7b911f7a38b1ee3da240ab38e48288bda0dbec4b2d8
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "9f67731ff701166ff177d7b911f7a38b1ee3da240ab38e48288bda0dbec4b2d8" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3026624 rc=0 sampled_group_peak_rss_kb=566328 max_process_vmhwm_kb=566424
--- 033 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=d3d48d67a966172bf479251d91ad426202c5bd1da9e9d14134989c9d0358195d
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3034051 rc=0 sampled_group_peak_rss_kb=566096 max_process_vmhwm_kb=566160
--- 034 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=a1e2934266bf0666a95cf63150bccfe24e4615f129d32e0977dac9e01ac29da2
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3041749 rc=0 sampled_group_peak_rss_kb=494172 max_process_vmhwm_kb=494172
--- 035 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=546e9fa954df3562e61390b260ba949d18e87688ca5ed7c1f1d28cb0b3bfe84b
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3049938 rc=0 sampled_group_peak_rss_kb=564284 max_process_vmhwm_kb=564284
--- 036 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=89d3da0dc72511222a761b088e9a8dffaff24e27cce93802e3724920c3e2cb92
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "89d3da0dc72511222a761b088e9a8dffaff24e27cce93802e3724920c3e2cb92" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3058124 rc=0 sampled_group_peak_rss_kb=567380 max_process_vmhwm_kb=567476
--- 037 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b5734160f939d8bdcdcaa8e789303f3da8fabf753ac4112f5a37ff66b3379d83
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3066106 rc=0 sampled_group_peak_rss_kb=483348 max_process_vmhwm_kb=483348
--- 038 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=c6aeb4cb728038cdb75082f6afdef552c7a880656822fd637e9ffc978dfafc45
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3073501 rc=0 sampled_group_peak_rss_kb=505584 max_process_vmhwm_kb=505584
--- 039 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5c7e82ea9edf2c327f2640537aa15e1f737598b4a7419974f19b2fa470c53169
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3081559 rc=0 sampled_group_peak_rss_kb=483076 max_process_vmhwm_kb=483076
```

### 8.7 Batch summary and cumulative count

| # | kernel | verdict | hyp/frees/mask | residual | refusal |
| --- | --- | --- | --- | --- | --- |
| 20 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 21 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |
| 22 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |
| 23 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |
| 24 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 25 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |
| 26 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 27 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 28 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |
| 29 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |
| 30 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 31 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |
| 32 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |
| 33 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 34 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 35 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 36 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |
| 37 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 38 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 39 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |

**This batch:** 20/20 kernel-checked (`===CLOSED===`, `status=checked`, `hyp=0`, `frees=0`,
`axiom_mask=1,2,3`; 0 close failures, 0 residuals, 0 tactic exceptions); 20/20 refused at strict
admission — **11** `ConclusionMismatch` and **9** `ObjectMismatch`.

**Cumulative for `register_permutation` (indices 0–39: sample 0–4 + batches 5–19 and 20–39):**

- Kernel-checked: **40/40**.
- Refused at strict admission: **40/40** — **23** `ConclusionMismatch` (0, 1, 3, 5, 7, 10, 11, 12,
  13, 14, 16, 18, 20, 24, 26, 27, 30, 33, 34, 35, 37, 38, 39) and **17** `ObjectMismatch`
  (2, 4, 6, 8, 9, 15, 17, 19, 21, 22, 23, 25, 28, 29, 31, 32, 36).
- Strict admissions: **0**. No `ADMITTED` line was produced.
- Remaining indices not yet run: **40–49** (10 variants). The sweep stopped after 39 as instructed.

### 8.8 Resource and safety notes

- 20 sealed processes, one at a time, no parallel proof.
- Peak group RSS across the batch: `475 312–569 664 KB` (≈0.45–0.54 GiB); the 3 G cap was never
  approached. No cap fired, no OOM line, no retry.
- Wall time per variant 127–134 s (from printed UTC stamps).
- Untouched: query, objects, golden answers, `src/tools/arith_derive/pass_close.rs`, `TODO.md`, and
  all tracked source. `.bench/` outputs are git-ignored.

Artifacts: `.bench/xcii474/sealed_02{0..9}/` and `.bench/xcii474/sealed_03{0..9}/` (each with
`verdict.transcript`, `manifest.txt`, `answer.fed`), plus `.bench/xcii474/logs/rpNNN.log`.

---

## 9. `git status --short` (after appending this section)

```
 M research/receipts/xcii474-kernel-variant-checks.md
```

(Only this receipt is modified; `.bench/` is git-ignored. Nothing committed, pushed, or tagged.)
---

## 10. Part 5 — register-permutation indices 40–49 (T11.87.8, final batch)

- **Repository / branch:** `/mnt/1tb_kingston/Tekmerion`, `staging` at `75c6fe6`. No branch created
  or switched; nothing committed, pushed, or tagged. This section is append-only.
- **Scope:** kernel checks of `operators.register_permutation.variants[40..49]`, 10 variants,
  **sequentially**, one sealed process at a time, under the same calibrated **3 G** cap. The sweep
  stopped after index 49; there are no remaining register-permutation indices.
- **Result in one line:** all 10 variants **close in the kernel** — `===RESIDUAL===` immediately
  followed by `===CLOSED===`, `===VERDICT=== status=checked`, `hyp=0`, `frees=0`,
  `axiom_mask=1,2,3` — and each is refused at strict admission, 4 by `ConclusionMismatch` and 6 by
  `ObjectMismatch`. **No strict admission is claimed.**

### 10.1 Calibration

Same decision as Parts 3–4: **3 G** cap (≈5× the 551 036–567 032 KB measured same-shape peak), gate
`3 × 3 G = 9 GiB`. `free -g` before every run reported ≥ 51 GiB available. No cap fired; no run was
retried uncapped.

### 10.2 Inputs (recomputed)

Objects, generated queries, and answers for 40–49 were re-hashed against `manifest.json`:
**10/10** objects, **10/10** queries, and **10/10** answers match, each answer **169 177 B**, none
duplicated. No answer was absent, so nothing was re-emitted. Each run's `manifest.txt` re-records
the digests it consumed.

### 10.3 `free -g` immediately before each run

| variant | total | used | free | buff/cache | available | swap used |
| --- | --- | --- | --- | --- | --- | --- |
| 040 | 125 | 73 | 50 | 3 | 51 | 73 |
| 041 | 125 | 72 | 51 | 2 | 53 | 75 |
| 042 | 125 | 73 | 51 | 2 | 52 | 76 |
| 043 | 125 | 69 | 54 | 2 | 56 | 82 |
| 044 | 125 | 65 | 58 | 2 | 60 | 88 |
| 045 | 125 | 68 | 55 | 2 | 57 | 84 |
| 046 | 125 | 68 | 55 | 2 | 56 | 83 |
| 047 | 125 | 69 | 54 | 2 | 56 | 84 |
| 048 | 125 | 67 | 56 | 2 | 58 | 86 |
| 049 | 125 | 68 | 56 | 2 | 57 | 85 |

`free -g` after the batch (01:05Z, before writing this section):

```
               total        used        free      shared  buff/cache   available
Mem:             125          60          63           0           2          65
Swap:            125          83          42
```

Disk unchanged: `/dev/nvme1n1p1 1.3T 1.2T 83G 94% /mnt/1tb_kingston`.

### 10.4 Exact command shape

Each run used a fresh workdir and differed only in `NNN`:

```
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/register_permutation_NNN.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_register_permutation_NNN.o \
    --answer .bench/xcii464/answer/register_permutation_NNN.generated.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii474/sealed_NNN
```

Full stdout+stderr for every variant is retained at `.bench/xcii474/logs/rpNNN.log` (040–049).
No run printed an out-of-memory or `Cannot allocate` line; all kernel `cap.sh` lines read `rc=0`,
and the outer wrapper read `rc=5` (expected adjudicator refusal).

### 10.5 Per-variant table

Digests are those each run consumed (from `manifest.txt`); conclusion and peak are from
`verdict.transcript`; wall time is the difference of the printed UTC start/end stamps.

| # | object sha256 | query sha256 | answer sha256 | q=frozen | exit | conclusion | kernel peak (KB) | rejection | wall (s) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 40 | `889cb076213b5ff81f1bb2091652fa54f8096bdcb82946f735a9bb63de7945e9` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `dae165901b6519e98b67c490f5a7d1f24357d3b5714b677e9fc725258b36b4e8` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 563980 | ObjectMismatch | 128 |
| 41 | `533594d2d0230e4fecbf67bd6bcd95abc367f2d29be2e7b76841e8f8fd7d73dc` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `e0490b0f71eb6bb885d5ef860b9bafd051e699d9dac1a6679ef35fed5c8608a3` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 480020 | ConclusionMismatch | 129 |
| 42 | `3f5fc63aa59cc5c718cf01d732cfb4851b5ecfb4aa90763e2ff9a1aa2006cd3b` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `233608f9f06c3476f7d6556dad22f47715e17eecdeaa3b2eea072ef880956049` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 551304 | ConclusionMismatch | 130 |
| 43 | `90afdf01340fc53795b26fb32ab9773e9ae2d009bec8b2edb8de14704c02f30d` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `f7c519dfd1991ac0eea2653823ceb05ef35423e62872837a91aa9edc525bd544` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 564692 | ObjectMismatch | 129 |
| 44 | `c99ee89698909679904324b2da409a6ec587ceae32238268368fe68c613a0117` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `1d82ec7934a12c88800249a2d0e375eb379199a58fa6a5e061f531dd49bab981` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 476356 | ObjectMismatch | 128 |
| 45 | `af586efe19ea7410efc67e529aab1137e0ac2c3d79755e855a4bbba0b5d1cd06` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `c070ca5d6bd9745787e026d738b22673d98f30a5aea42dfd620d035638a60da8` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 568992 | ObjectMismatch | 129 |
| 46 | `887b852f9c25c0beea5456ef8ca2f1d2bcf91ab3af05953d728b871ca131587c` | `3179cb01b5d8cefa79da628fb904dc28f7f62e80a82b182de9b4a296e8814016` | `b92b9684be4249f134a78755d4f408fd09d745e22395c973932496591b0ece02` | no | `0x83` | `f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee` | 487360 | ConclusionMismatch | 130 |
| 47 | `c5ee41083bdb9a1bca940d896ec9e319de12cc9208cabb1a8cdf8a991d241f75` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `be4553fc21170e09484913c19f87d0e93b60c6bdb593f091e11563a020b9fc97` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 570768 | ObjectMismatch | 129 |
| 48 | `b765f2f460a9913f0ced733f27537d965525dea8717d95443e2d5e6109b05efe` | `9cb13f1f539a339a033d15186a254d50d612be2e2a10bbfb7d5b6ddb4e6b2ebb` | `90342ffabf24aeb7278bda6909d6dddae8be13b72c9f5f26fc0adc01c3dd879c` | no | `0x85` | `dacc06d1129e748ec7076a7840b10734a04d445bcb969497e08b66c022b25c56` | 476952 | ConclusionMismatch | 129 |
| 49 | `11f7664b8bef9d5040e4ee7a8e3f83226c4aa5ca3d404a1a36460b279863f963` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | `96c2ce4e77ddc02b955914ce97fa9f45cd0d13fd7558717f7e21fb6bd367fa18` | yes | `0x84` | `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` | 565812 | ObjectMismatch | 129 |

### 10.6 Verbatim key lines per variant

Each block is from `sealed_NNN/verdict.transcript` plus the `Rejection:` line from
`logs/rpNNN.log`; the final `cap.sh` line is the kernel run (`rc=0`).

```
--- 040 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=889cb076213b5ff81f1bb2091652fa54f8096bdcb82946f735a9bb63de7945e9
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "889cb076213b5ff81f1bb2091652fa54f8096bdcb82946f735a9bb63de7945e9" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3090481 rc=0 sampled_group_peak_rss_kb=563980 max_process_vmhwm_kb=564044
--- 041 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=533594d2d0230e4fecbf67bd6bcd95abc367f2d29be2e7b76841e8f8fd7d73dc
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3097938 rc=0 sampled_group_peak_rss_kb=480020 max_process_vmhwm_kb=480020
--- 042 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=3f5fc63aa59cc5c718cf01d732cfb4851b5ecfb4aa90763e2ff9a1aa2006cd3b
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3105671 rc=0 sampled_group_peak_rss_kb=551304 max_process_vmhwm_kb=551304
--- 043 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=90afdf01340fc53795b26fb32ab9773e9ae2d009bec8b2edb8de14704c02f30d
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "90afdf01340fc53795b26fb32ab9773e9ae2d009bec8b2edb8de14704c02f30d" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3113677 rc=0 sampled_group_peak_rss_kb=564692 max_process_vmhwm_kb=564724
--- 044 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=c99ee89698909679904324b2da409a6ec587ceae32238268368fe68c613a0117
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "c99ee89698909679904324b2da409a6ec587ceae32238268368fe68c613a0117" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3121050 rc=0 sampled_group_peak_rss_kb=476356 max_process_vmhwm_kb=476356
--- 045 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=af586efe19ea7410efc67e529aab1137e0ac2c3d79755e855a4bbba0b5d1cd06
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "af586efe19ea7410efc67e529aab1137e0ac2c3d79755e855a4bbba0b5d1cd06" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3128886 rc=0 sampled_group_peak_rss_kb=568992 max_process_vmhwm_kb=568992
--- 046 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=887b852f9c25c0beea5456ef8ca2f1d2bcf91ab3af05953d728b871ca131587c
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "f24c04a523cead01edd1fe943ec472d16a9c9c3a4cf847fe4adb60d32a0ce1ee" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3136409 rc=0 sampled_group_peak_rss_kb=487360 max_process_vmhwm_kb=487360
--- 047 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=c5ee41083bdb9a1bca940d896ec9e319de12cc9208cabb1a8cdf8a991d241f75
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "c5ee41083bdb9a1bca940d896ec9e319de12cc9208cabb1a8cdf8a991d241f75" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3144343 rc=0 sampled_group_peak_rss_kb=570768 max_process_vmhwm_kb=565840
--- 048 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=dacc06d1129e748ec7076a7840b10734a04d445bcb969497e08b66c022b25c56 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b765f2f460a9913f0ced733f27537d965525dea8717d95443e2d5e6109b05efe
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ConclusionMismatch { expected: "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f", found: "dacc06d1129e748ec7076a7840b10734a04d445bcb969497e08b66c022b25c56" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3152396 rc=0 sampled_group_peak_rss_kb=476952 max_process_vmhwm_kb=476952
--- 049 ---
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=11f7664b8bef9d5040e4ee7a8e3f83226c4aa5ca3d404a1a36460b279863f963
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "11f7664b8bef9d5040e4ee7a8e3f83226c4aa5ca3d404a1a36460b279863f963" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3159764 rc=0 sampled_group_peak_rss_kb=565812 max_process_vmhwm_kb=565844
```

### 10.7 Batch summary and final cumulative count

| # | kernel | verdict | hyp/frees/mask | residual | refusal |
| --- | --- | --- | --- | --- | --- |
| 40 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |
| 41 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 42 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 43 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |
| 44 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |
| 45 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |
| 46 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 47 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |
| 48 | CLOSED | checked | 0/0/1,2,3 | none | ConclusionMismatch |
| 49 | CLOSED | checked | 0/0/1,2,3 | none | ObjectMismatch |

**This batch:** 10/10 kernel-checked (`===CLOSED===`, `status=checked`, `hyp=0`, `frees=0`,
`axiom_mask=1,2,3`; 0 close failures, 0 residuals, 0 tactic exceptions); 10/10 refused at strict
admission — **4** `ConclusionMismatch` (41, 42, 46, 48) and **6** `ObjectMismatch` (40, 43, 44, 45,
47, 49).

**Final cumulative for `register_permutation` (indices 0–49, complete):**

- Kernel-checked: **50/50**.
- Refused at strict admission: **50/50** — **27** `ConclusionMismatch`
  (0, 1, 3, 5, 7, 10, 11, 12, 13, 14, 16, 18, 20, 24, 26, 27, 30, 33, 34, 35, 37, 38, 39, 41, 42, 46, 48) and **23** `ObjectMismatch`
  (2, 4, 6, 8, 9, 15, 17, 19, 21, 22, 23, 25, 28, 29, 31, 32, 36, 40, 43, 44, 45, 47, 49).
- Strict admissions: **0**. No `ADMITTED` line was produced.
- Remaining register-permutation indices: **none**. The sweep is complete.

### 10.8 Resource and safety notes

- 10 sealed processes, one at a time, no parallel proof.
- Peak group RSS across the batch: `476 356–570 768 KB` (≈0.45–0.54 GiB); the 3 G cap was never
  approached. No cap fired, no OOM line, no retry.
- Wall time per variant 128–130 s (from printed UTC stamps).
- Untouched: query, objects, golden answers, `src/tools/arith_derive/pass_close.rs`, `TODO.md`, and
  all tracked source. `.bench/` outputs are git-ignored.

Artifacts: `.bench/xcii474/sealed_04{0..9}/` (each with `verdict.transcript`, `manifest.txt`,
`answer.fed`), plus `.bench/xcii474/logs/rpNNN.log`.

---

## 11. `git status --short` (after appending this section)

```
 M research/receipts/xcii474-kernel-variant-checks.md
```

(Only this receipt is modified; `.bench/` is git-ignored. Nothing committed, pushed, or tagged.)
