# XCII.729 — T11.116.7 width-generic selection/correction lemmas instantiated at widths 4–9

Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`, verified dispatch
HEAD `303ea6ba` (`303ea6bad9b1207f4206600740a5d4adc21b810f`).  Task
**T11.116.7 (P0)**: identify a repeated width-dependent fact/family re-derived
per width (4–9 limbs) in constructors/helpers, factor it into width-generic
lemmas instantiated across widths, preserve exact statements/semantics and no
hand-choice regression, and report actual before/after proof-cost and
emission/verdict identity on a permitted dev-corpus sample (kernel replay only;
no human proof files).  Structured measurements:
`research/receipts/xcii729-width-generic-instantiation.json`.

**Outcome in one line:** the repeated `MONT_SELECT_MOD` / `MONT_CORRECTION`
family (6 widths × 2 lemmas, previously re-proved per width) is now five
symbolic lemmas proved once and instantiated at widths 4–9 by pure
`SPEC`/`MP`/conversion helpers; the family proof cost fell from `582.105 s` to
`6.707 s` (86.791×), total proof time from `586.257 s` to `11.104 s`
(52.797×), timed library load from `622.596 s` to `42.274 s` (14.728×), all
118 exported theorem names and the entire semantic table are byte-identical,
the regenerated image is 22.19% smaller, and a kernel-replay dev-corpus capture
returns the same `CheckedVerdict` conclusion/answer/object identities as
XCII.706/XCII.721.

## 1. Resource record and discipline

Before the HOL work (`.bench/t111116_7/free_before.txt`,
`.bench/t111116_7/disk_before.txt`; before build 2 available memory was 67 GiB,
disk free 102 GB):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          58          14           0          51          67
Swap:            125           4         121
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.2T  102G  92% /mnt/1tb_kingston
```

One heavy HOL process at a time; every compile/link/load/generator/capture/
in-memory proof run passed through `tools/cap.sh` (16G outer cap where noted;
the library script's own per-step caps are 3G/6G as documented).  Peak RSS of
the instrumented after-load was 230,872 kB (`.bench/t111116_7/timed_after/
baseline_after.err`); peak RSS of the dev-corpus capture was 344,080 kB.  No
cap fired.  No file under `.bench/s2n-bignum/*/proofs`, `.bench/ml_files` or
`.bench/toplevel-thms/*.ml` was read, listed or chmod-ed; no human proof file
was read.  Proof-access status (`python3 tools/proof_access.py status`) reports
`"content_read": false, "locked": true` and
`research/axis-a/proof-consultations.jsonl` is `0` lines.  No `src/**` file
changed, so the mandatory `src/**` refreeze/release protocol does not apply.

## 2. What changed

| path | change | before (HEAD `303ea6ba`) | after |
|---|---|---|---|
| `research/dev-corpus/mont/mont_help_extra.ml` | added five generic lemmas, instantiation helpers and refusal checks; n=4 `MONT_SELECT_MOD`/`MONT_CORRECTION_N4` now derived from generic lemmas | 440 lines, 21,922 B, `267f63a6e2b184b0e58a2f7dbb6538def78a1df3f64f2775e785a285db100e49` | 541 lines, 24,788 B, `14e0b02ef0edcf7f4e359bf4d0ad13173af64f4f1da46ffe65af40fb13d9eeff` |
| `research/dev-corpus/mont/mont_help_widths.ml` | generated `MONT_SELECT_MOD_N5..9` / `MONT_CORRECTION_N5..9` are instantiations; remaining 8 helpers still per width | 793 lines, 99,860 B, `1b63589b051f94da9ecf21aa05d55a216a1d85f4f9e40fbb906ef3f1c2443259` | 473 lines, 70,996 B, `71d5f8d66ba0bf9723260186c1b6dc7a1d11f4926f605c485b7e22bff335f7ff` |
| `research/dev-corpus/mont/gen_mont_help_widths.py` | emits instantiations, no longer extracts n=4 proof bodies | — | `3baa1f4e0ef97cd77ee88ba9c3cdfa31b32ea01751af33e65475e8c7cc65dfb3` |
| `research/dev-corpus/mont/gen_mont_help_image.py` | theorem-name scanner recognises derived theorem bindings and skips lowercase internal generic lemmas; 118 exported names unchanged | — | `be370653dba3c77b30e642210e99064468d24e396c59f4fb07093129e88d7d11` |
| `research/dev-corpus/mont/mont_help.image` | deterministic regenerated image (118 theorem values) | 2,239,181 B, `34b5c7adf78fb81188cee35c28043869bac075a83f0a5a9bafd47ddb6def1096` | 1,742,276 B, `2fed0993171e3f9ef74fea815eb4f99c8d0793098a79caec1083628aa0221bfe` |
| `research/dev-corpus/mont/mont_help_image.semantics.txt` | **unchanged** (byte-identical) | 22,932 B, `5fe7db983ddf325beb4d333775091f7b945edba7cc4dd9751887fdaa48e31a67` | 22,932 B, `5fe7db983ddf325beb4d333775091f7b945edba7cc4dd9751887fdaa48e31a67` |
| `research/dev-corpus/mont/mont_help_image.digest` | updated image bytes/hash and changed source hashes | — | `aa65dcb76c58f7d72eeaa1bc3492b634c0789c4947e1e0ea122bb98327da833d` |
| `research/dev-corpus/mont/generic_inst_check.ml` + `run_generic_inst_check.sh` | new kernel-checked instantiation equality and refusal harness/runner | — | `88feba0635dc1be57b43d32e821f859c8a5c72c271ce7871c1e92e06a0066dcd` / `d6b4e39de4c015e87c2124f837c22315cf2ef135d6d41286fb70a443d4b423da` |
| `tests/test_generic_width_instantiation.py` | new deterministic generic/instantiation/refusal-presence tests | — | `ef1e909420b0b3aa66a9d1d1c5cd1a45271ce30d84a96f61dbcf92fb2c50c539` |
| `tests/test_mont_help_preloaded_image.py` | scanner recognises derived instances, still expects 118 finite names | — | `6f8c62ee54a9c0c0e7a97131097792e143f6bbc7219f0aa67e5d86e2076bfbf0` |
| `research/dev-corpus/mont/README.md` | documents generated instantiations, new image pin and new tests/harness | — | — |

No `.S`, `.o`, query, manifest, `dev_moduli.ml` or `tools/dev_corpus_mont.py`
file changed.

## 3. The converted family and generic statements

Previously `MONT_SELECT_MOD_Nn` (n=4..9, n=4 named `MONT_SELECT_MOD`) and
`MONT_CORRECTION_Nn` (n=4..9, n=4 named `MONT_CORRECTION_N4`) were proved
separately after substituting `R = 2^(64n)`, `C = 2^32 + (2n+1)`, `P = R - C`
into identical proof bodies.  The generic lemmas, all proved once in
`research/dev-corpus/mont/mont_help_extra.ml`, contain only symbolic
`R, C, P, ... : num` and no task id, modulus literal, limb count, register
name or long numeric literal (asserted by
`tests/test_generic_width_instantiation.py`):

* `mont_coprime_shift`: `!P C R. P + C = R /\ coprime(C,R) ==> coprime(P,R)`
* `mont_coprime_r_pow2`: `!k C. ODD C ==> coprime(C, 2 EXP k)`
* `mont_t_lt_2p_gen`: `!R P Q AB Tv. 0 < R /\ 0 < P /\ Q < R /\ AB <= R * P /\ AB + P * Q = R * Tv ==> Tv < 2 * P`
* `mont_select_mod_gen`: `!R C P Rlow s Sval c cond sel Tv. 0 < P ==> P + C = R ==> ... ==> sel = Tv MOD P`
* `mont_correction_gen`: `!R C P AB Q Tv Rlow s Sval c cond sel. 0 < P ==> P + C = R ==> coprime(C,R) ==> ... ==> sel = (inverse_mod P R * AB) MOD P`

The committed helpers `mont_inst_select_mod r c p` and
`mont_inst_correction r c p n` build each instance by `SPECL`, `MP` with
kernel `NUM_REDUCE_CONV` side conditions, and `GENL` (no `prove`) and validate
the modulus/radix/relative-prime side conditions explicitly.  Widths 4..9 are
instantiated: n=4 in `mont_help_extra.ml`, n=5..9 in generated
`mont_help_widths.ml` with `R=2^(64n)`, `C=2^32+(2n+1)`, `P=R-C`.

Exact statement preservation was checked independently in the prototype
`.bench/t111116_7/proto/test_generic.out`: all 12 instantiations reproduce the
committed `concl_sha256` values for `MONT_SELECT_MOD`, `MONT_CORRECTION_N4`,
`MONT_SELECT_MOD_N5..N9`, `MONT_CORRECTION_N5..N9` (`match=true` for all 12;
e.g. `MONT_SELECT_MOD` `0e493bf1...`, `MONT_CORRECTION_N9`
`0e1b111c...`).  The final generated semantic table is byte-identical to the
pre-change committed table (below).

## 4. Before/after proof cost (actual measurements)

Both timings were produced by the same scratch instrumentation transform over
the committed source concatenation (inserting `Sys.time` around every
`prove`/`TAUT`, compiled as native OCaml and run via `tools/cap.sh`), one HOL
process at a time.  Baseline log `.bench/t111116_7/timed/baseline_timed.err`
(`sha256 80172872...`), after log
`.bench/t111116_7/timed_after/baseline_after.err` (`sha256 55bc66f3...`).

| measurement | before (HEAD `303ea6ba`) | after | change |
|---|---:|---:|---:|
| `MONT_SELECT_MOD` family proof time (6 widths) | 564.664 s | included in generic | — |
| `MONT_CORRECTION` family proof time (6 widths) | 17.441 s | included in generic | — |
| **selection/correction family total** | **582.105 s** | **6.707 s** (`mont_select_mod_gen` 6.290 + `mont_correction_gen` 0.417) | **86.791× less** |
| total proof time (all top-level proofs) | 586.257 s (118 proofs) | 11.104 s (111 proofs) | 52.797× less |
| timed native load cap elapsed | 622.596 s | 42.274 s | 14.728× less |

Baseline per-width family timings (verbatim from
`.bench/t111116_7/timed/baseline_timed.err`):

```text
PROOF_TIME MONT_SELECT_MOD 61.907
PROOF_TIME MONT_CORRECTION_N4 0.945
PROOF_TIME MONT_SELECT_MOD_N5 75.015
PROOF_TIME MONT_CORRECTION_N5 1.527
PROOF_TIME MONT_SELECT_MOD_N6 88.005
PROOF_TIME MONT_CORRECTION_N6 4.656
PROOF_TIME MONT_SELECT_MOD_N7 100.501
PROOF_TIME MONT_CORRECTION_N7 3.640
PROOF_TIME MONT_SELECT_MOD_N8 110.477
PROOF_TIME MONT_CORRECTION_N8 4.285
PROOF_TIME MONT_SELECT_MOD_N9 128.759
PROOF_TIME MONT_CORRECTION_N9 2.388
```

After generic proofs (verbatim from
`.bench/t111116_7/timed_after/baseline_after.err`):

```text
PROOF_TIME mont_select_mod_gen 6.290
PROOF_TIME mont_correction_gen 0.417
```

Committed-source proof sites fell from 118 to 111 (12 per-width proofs
removed, 5 generic proofs added; 12 exported bindings are now instantiations).
`mont_help_widths.ml` fell 793 → 473 lines / 99,860 → 70,996 bytes; the same
8 remaining cheap per-width helpers are still generated as before.

## 5. Kernel replay, image identity and verdict identity

### 5.1 Real kernel-replay load test (committed sources)

```sh
python3 research/dev-corpus/mont/gen_mont_help_widths.py --check
tools/cap.sh --timeout 600 16G -- research/dev-corpus/mont/build_mont_help.sh \
  .bench/t111116_7/after_lib --load-test
```

Verbatim tail/markers (`.bench/t111116_7/after_build.out`, rc=0):

```text
gen_mont_help_widths: OK /mnt/1tb_kingston/Tekmerion/research/dev-corpus/mont/mont_help_widths.ml lines=473 sha256=71d5f8d66ba0bf9723260186c1b6dc7a1d11f4926f605c485b7e22bff335f7ff
...
L_GEN_CONV_OK
MONT_HELP_LOAD_TEST_OK
cap.sh: group=1137776 rc=0 sampled_group_peak_rss_kb=226720 max_process_vmhwm_kb=226720 elapsed_s=43.103
cap.sh: group=1137379 rc=0 sampled_group_peak_rss_kb=51728 max_process_vmhwm_kb=6212 elapsed_s=44.859
```

### 5.2 Preloaded image: exact semantics preserved, deterministic double build

Full real-kernel image build:
`research/dev-corpus/mont/build_mont_help_image.sh .bench/t111116_7/image_build2`
under `tools/cap.sh --timeout 900 16G`.  Build 1 generated the same image
(`.bench/t111116_7/image_build1`; it stopped on the old digest pin as expected
before the pin update) and build 2 passed the updated pin, verified
`SEMANTICS_IDENTICAL`, and loaded the committed load test:

```text
build_mont_help_image: image bytes=1742276 sha256=2fed0993171e3f9ef74fea815eb4f99c8d0793098a79caec1083628aa0221bfe
build_mont_help_image: committed digest pin verified
build_mont_help_image: SEMANTICS_IDENTICAL
MONT_HELP_LOAD_TEST_OK
build_mont_help_image: OK /mnt/1tb_kingston/Tekmerion/.bench/t111116_7/image_build2
```

`cmp` of the two independent generated images and two semantic tables:

```text
IMAGE_DOUBLE_BUILD_IDENTICAL
SEMANTICS_DOUBLE_BUILD_IDENTICAL
2fed0993171e3f9ef74fea815eb4f99c8d0793098a79caec1083628aa0221bfe  .bench/t111116_7/image_build1/images/mont_help.image
2fed0993171e3f9ef74fea815eb4f99c8d0793098a79caec1083628aa0221bfe  .bench/t111116_7/image_build2/images/mont_help.image
COMMITTED_IMAGE_MATCHES_BUILD2
```

The committed semantic table was byte-identical to the pre-change table:

```text
SEMANTICS_BYTE_IDENTICAL
5fe7db983ddf325beb4d333775091f7b945edba7cc4dd9751887fdaa48e31a67  research/dev-corpus/mont/mont_help_image.semantics.txt
5fe7db983ddf325beb4d333775091f7b945edba7cc4dd9751887fdaa48e31a67  .bench/t111116_7/image_build1/build/semantics.real.txt
```

All 118 exported theorem names and their order match the committed semantic
table (`test_mont_help_preloaded_image.py` passes; image size 2,239,181 →
1,742,276 bytes, sha `34b5c7ad...` → `2fed0993...`).

### 5.3 Permitted private dev-corpus sample: kernel replay only, verdict identity

Command (library = committed-source kernel-replay build
`.bench/t111116_7/after_lib`; no preloaded marker; no `--answer` from a human
proof file — only the committed synthetic dev-corpus tactic
`research/dev-corpus/mont/montmul_n4_base.tactic`; statement/object/manifest
under `research/dev-corpus/mont/`):

```sh
tools/cap.sh --timeout 900 16G -- tools/sealed_capture.sh \
  --task arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT --arch arm \
  --statement /mnt/1tb_kingston/Tekmerion/research/dev-corpus/mont/query_montmul_n4.txt \
  --library-dir /mnt/1tb_kingston/Tekmerion/.bench/t111116_7/after_lib \
  --extra-module dev_moduli --extra-module mont_help \
  --answer /mnt/1tb_kingston/Tekmerion/research/dev-corpus/mont/montmul_n4_base.tactic \
  --object /mnt/1tb_kingston/Tekmerion/research/dev-corpus/mont/bignum_montmul_dev_n4.o \
  --sealed-manifest /mnt/1tb_kingston/Tekmerion/research/dev-corpus/mont/sealed-manifest.json \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/t111116_7/capture_dev_n4
```

Verbatim identity lines (`.bench/t111116_7/capture_dev_n4.out`, rc=0):

```text
===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N4_CORRECT conclusion_sha256=30d770e6c7dc0e1646738e2c182ff1633286a0a28963a94c53ac0b5fc1cf06bb hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=81a432bf8f380a89511770687f92b493b12c678805c081a8b7ef854d89ff862b
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N4_CORRECT conclusion_sha256=30d770e6c7dc0e1646738e2c182ff1633286a0a28963a94c53ac0b5fc1cf06bb answer_sha256=47158978e8d43c4b64b499605a3fc8b2ae6193f9885d3b41279d655b1c2c81ef object_sha256=81a432bf8f380a89511770687f92b493b12c678805c081a8b7ef854d89ff862b hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=1161629 rc=0 sampled_group_peak_rss_kb=344080 max_process_vmhwm_kb=344080 elapsed_s=57.518
cap.sh: group=1161279 rc=0 sampled_group_peak_rss_kb=40004 max_process_vmhwm_kb=6240 elapsed_s=59.285
```

The same `conclusion_sha256` (`30d770e6...`), `answer_sha256`
(`47158978...`) and `object_sha256` (`81a432bf...`) are recorded in
XCII.706/XCII.721 for the same dev-corpus sample; emission/verdict identity is
unchanged.  The manifest records `upstream_proof=... reachable=no read=no`;
proof-exposure log remains 0 lines.  Capture wall time dropped from the
XCII.721 profile's ~654 s (helper loading 639.580 s) to ~59 s cap elapsed here.

## 6. Tests and checks

New deterministic unit tests (`tests/test_generic_width_instantiation.py`)
cover generic statement non-specialisation, widths 4–9 pure instantiation,
generator determinism and refusal-harness presence.  Kernel-checked
instantiation/refusal harness (`research/dev-corpus/mont/
run_generic_inst_check.sh`) output (`.bench/t111116_7/generic_inst.out`,
rc=0):

```text
MATCH n5 select
MATCH n5 correction
MATCH n9 select
MATCH n9 correction
MATCH n4 select
MATCH n4 correction
REFUSED select P+C!=R: mont_inst: P + C = R not satisfied
REFUSED select 0<P: mont_inst: 0 < P not satisfied
REFUSED correction odd C: mont_inst: ODD C not satisfied
REFUSED correction radix: mont_inst: R = 2 EXP (64 * n) not satisfied
REFUSED correction width: mont_inst: width must be positive
GENERIC_INST_CHECK_OK
cap.sh: group=1155658 rc=0 sampled_group_peak_rss_kb=231452 max_process_vmhwm_kb=231452 elapsed_s=42.418
cap.sh: group=1155246 rc=0 sampled_group_peak_rss_kb=57536 max_process_vmhwm_kb=6212 elapsed_s=44.223
```

Other actual test commands and results:

```text
$ python3 -m unittest tests.test_generic_width_instantiation tests.test_mont_help_preloaded_image -v
Ran 15 tests in 0.790s
OK
$ python3 research/dev-corpus/mont/test_constructor.py -v
Ran 7 tests in 0.115s
OK
$ tools/cap.sh --timeout 300 16G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 260 tests in 26.529s
OK (skipped=1)
cap.sh: group=1164973 rc=0 sampled_group_peak_rss_kb=238580 max_process_vmhwm_kb=239860 elapsed_s=26.598
```

Pre-commit lint/dashboard/marginal-cost/blob checks are recorded in the
follow-up verification section below (receipt_lint and dashboard are run on
the staged tree; marginal-cost is refreshed from committed HEAD in the
follow-up commit as in XCII.721/XCII.724/XCII.725).  A blob-size check over
the staged paths confirms every blob is below 8,388,608 bytes (largest is
`mont_help.image` at 1,742,276 bytes).

## 7. Honest limits and follow-ups

- Only the repeated selection/correction family was converted.  The other
  eight helper lemmas per width remain per-width; this task's acceptance asked
  for one real fact/constructor family converted, which this is.
- The generic `mont_select_mod_gen` proof still takes 6.290 s once (the
  `ASM_SIMP_TAC`/`ASM_ARITH_TAC` case split is over symbolic `R/C/P`); this is
  retained as-is because instantiation identity depends on the exact generic
  statements and the cost is already ~87× below the per-width baseline.
- The preloaded `mont_help.image` is a deterministic marshaled theorem image
  (development-corpus only, trust-fenced by the existing preloaded-image
  guard); the committed semantic table is unchanged, and double builds are
  byte-identical.
- No `src/**` file, coverage cell, admission, reserve population or kernel
  semantics changed.  No coverage/new-capability claim is made.
- The dev-corpus capture was run on the permitted synthetic private development
  sample `arm.bignum_montmul_dev_n4` only; it is not a benchmark or reserve
  result.

## 8. Pre-commit lint, dashboard and marginal-cost checks (actual)

```text
$ python3 tools/receipt_lint.py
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

$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (41143 bytes), research/dashboard.json (67223 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)

$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=49 measured_kernel_sessions=2646 measured_elapsed_s=104538.838 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
```

rc=0 for each.  Coverage is unchanged (279/898 accepted; 619 unsupported)
because no admission/coverage cell changed.  As in XCII.725, the
marginal-cost refresh is re-run from committed HEAD in the immediate follow-up
verification commit after this receipt/TODO commit; `tools/marginal_cost.py
--check` is then re-run and the working tree left clean.
