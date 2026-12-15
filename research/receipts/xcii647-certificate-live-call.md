# XCII.647 — exact certificate finder on the live accumulator path (T11.102.2)

## 0. Environment

```
$ free -g
total        used        free      shared  buff/cache   available
Mem:             125          25          88           0          11          99
Swap:            125          70          55
```

```
$ git rev-parse HEAD
37ad821e88b873c0b770dad64ac709980aca75ad
$ git branch --show-current
staging
```

No commit, push, branch switch, tag, or stash was performed. `TODO.md`,
`README.md`, `research/sealed/**`, existing receipts and `research/axis-a/**`
(except the two generated files written through their sanctioned tools) were
not touched. Scratch lives under the git-ignored `.bench/xcii647/`.

## 1. Change (production path)

* `src/tools/arith_derive/solve.rs` — adds typed
  `SolvePath::LinearCertificate`, recorded when the exact finder produced the
  coefficients (`solve_complete` itself never returns it).
* `src/tools/arith_derive/accumulator.rs`:
  * `linear_certificate_coefficients(&[AccumulatorComponent], &LinearEquation,
    &Budgets)` converts every component equation and the target with
    `defect::linear_form_of_relation`, calls
    `linear_certificate::find_certificate_with_budgets`, and on an integral
    (`denominator == 1`) certified solution returns the finder's exact `lambda`
    as `BasePoly` constants in component order.
  * `accumulator_solve_report` is the single production decision: use the
    finder when it certifies integrally and the combination replays; otherwise
    run the existing `solve_complete` path and preserve its report/coefficients.
    `accumulator_certificate` builds the certificate from that report and
    replays it (`AccumulatorCertificate::check`).
  * typed provenance: `AccumulatorCertificate::provenance()` and
    `certificate_finder_used()`.
  * typed fallback reasons: `LinearCertificateRefusal` (`OutsideLinearFragment`,
    `BudgetExceeded`, `OutOfSpan`, `NonUnitDenominator`, `Uncertified`,
    `ShapeMismatch`).
* `src/tools/emit.rs` — in `accumulator_driver` (the production call site of
  `accumulator_certificate`), adds a stderr-only trace gated on
  `TEKMERION_CERT_TRACE`; it does not alter stdout or the emitted answer bytes.
* Tests: `tests/xcii229_accumulator_certificate.rs` (production system solved by
  `find_certificate` with integral `lambda = (1,1,-1)`, non-unit rational
  fallback, outside-fragment fallback, component replay),
  `tests/xcii220_accumulator.rs` (extends the exhaustive `SolvePath` match for
  the new typed variant), plus unit tests in `accumulator.rs`.

## 2. Production emit + trace (verbatim)

Commands (scratch files under `.bench/xcii647/`):

```
$ target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --query .bench/xcii349/queries/x86.bignum_madd.BIGNUM_MADD_CORRECT.txt \
    --out .bench/xcii647/verify.answer > .bench/xcii647/verify.default.stdout \
    2> .bench/xcii647/verify.default.stderr
$ TEKMERION_CERT_TRACE=1 target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --query .bench/xcii349/queries/x86.bignum_madd.BIGNUM_MADD_CORRECT.txt \
    --out .bench/xcii647/verify.answer > .bench/xcii647/verify.trace.stdout \
    2> .bench/xcii647/verify.trace.stderr
$ diff -u .bench/xcii647/verify.default.stdout .bench/xcii647/verify.trace.stdout && echo "default_stdout_identical=yes"
default_stdout_identical=yes
$ wc -c .bench/xcii647/verify.default.stderr
0 .bench/xcii647/verify.default.stderr
$ cat .bench/xcii647/verify.trace.stderr
CERTIFICATE_TRACE target=accumulator path=LinearCertificate finder_used=true components=3
$ sha256sum .bench/xcii647/verify.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii647/verify.answer
$ wc -c .bench/xcii647/verify.answer
169177 .bench/xcii647/verify.answer
```

The earlier scratch copies (trace vs no-trace) are byte-identical:

```
$ sha256sum .bench/xcii647/x86.madd.answer .bench/xcii647/x86.madd.default.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii647/x86.madd.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii647/x86.madd.default.answer
$ wc -c .bench/xcii647/x86.madd.answer .bench/xcii647/x86.madd.default.answer
169177 .bench/xcii647/x86.madd.answer
169177 .bench/xcii647/x86.madd.default.answer
$ cmp -s .bench/xcii647/x86.madd.answer .bench/xcii647/x86.madd.default.answer && echo "answer_identical=yes"
answer_identical=yes
```

## 3. Kernel check of the production answer (verbatim decisive lines)

Command:

```
$ tools/cap.sh --timeout 900 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement research/evidence/x86.bignum_madd/statement.query.txt \
    --library-dir .bench/xcii34/gen \
    --object research/evidence/x86.bignum_madd/object.o \
    --answer .bench/xcii647/x86.madd.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 900 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii647/sealed
```

Decisive output lines (verbatim from that run):

```
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
===END===
cap.sh: group=4074922 rc=0 sampled_group_peak_rss_kb=564920 max_process_vmhwm_kb=565016
===SEALED MANIFEST===
mode=sealed
task=x86.bignum_madd.BIGNUM_MADD_CORRECT
arch=x86
kernel=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3
exec_ctor=X86_MK_CORE_EXEC_RULE
exec_ctor_mode=explicit
library_dir=/mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen
library=/mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen/x25_prelude_x86.cmx sha256=8c775dd402cd8f5d93c3c8623f72170f2f571e1dd2cc277b8c6bca66596e0484
library_source=/mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen/x25_prelude_x86.ml sha256=96231f2aab1945fed5fba064a5a69c0dfa41bca828df9233c0277038c44064f6
library=/mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen/x25_defs.cmx sha256=e78b3c4b9717163192200a94b2e63f357f1dd85f1014ec672da761e6ee6f3405
library_source=/mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen/x25_defs.ml sha256=c827a13133ca3dbc96051b73949b2dfb223acf6449c6186173010db0feb71de8
object=/mnt/1tb_kingston/Tekmerion/research/evidence/x86.bignum_madd/object.o sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
statement=/mnt/1tb_kingston/Tekmerion/research/evidence/x86.bignum_madd/statement.query.txt sha256=2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18
expected_statement_source=expected-statements.csv
expected_statement_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
expected_object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
adjudicator=/mnt/1tb_kingston/Tekmerion/target/debug/adjudicate sha256=441c9904c1d846d5d0f9508ef15fe6342625120c36fc816893af4b3004666589
upstream_proof=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_madd.ml reachable=no read=no
answer=/mnt/1tb_kingston/Tekmerion/.bench/xcii647/x86.madd.answer sha256=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
answer_fed=/mnt/1tb_kingston/Tekmerion/.bench/xcii647/sealed/answer.fed sha256=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
===END MANIFEST===
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f answer_sha256=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_madd.BIGNUM_MADD_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=4074483 rc=0 sampled_group_peak_rss_kb=29960 max_process_vmhwm_kb=11672
```

## 4. Validation commands (verbatim)

### Build

```
$ tools/cap.sh 12G -- cargo build --offline
Compiling tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 18.57s
cap.sh: group=4063909 rc=0 sampled_group_peak_rss_kb=4776756 max_process_vmhwm_kb=3767432
```

### Targeted tests

```
$ tools/cap.sh 12G -- cargo test --offline --lib arith
...
test result: ok. 382 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.72s
cap.sh: group=4065713 rc=0 sampled_group_peak_rss_kb=4364456 max_process_vmhwm_kb=4671648
```

```
$ tools/cap.sh 12G -- cargo test --offline --test xcii229_accumulator_certificate
running 7 tests
test an_outside_fragment_case_falls_back_cleanly ... ok
test a_non_unit_rational_case_falls_back_cleanly ... ok
test the_strict_accumulator_flag_is_off_by_default ... ok
test a_relations_value_without_the_contribution_is_refused ... ok
test the_certificate_coefficients_are_computed_from_the_decoded_chain ... ok
test the_production_system_is_solved_by_the_linear_certificate_finder ... ok
test the_default_accumulator_is_guarded ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=4065754 rc=0 sampled_group_peak_rss_kb=7900724 max_process_vmhwm_kb=5512768
```

```
$ tools/cap.sh 12G -- cargo test --offline --test xcii220_accumulator
running 2 tests
test the_accumulator_identity_has_constant_coefficients ... ok
test the_body_pointer_branch_restores_the_successor_arithmetic ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=4072521 rc=0 sampled_group_peak_rss_kb=9688 max_process_vmhwm_kb=712
```

```
$ tools/cap.sh 12G -- cargo test --offline --test tools_emit
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.43s
cap.sh: group=4073880 rc=0 sampled_group_peak_rss_kb=289896 max_process_vmhwm_kb=308000
```

```
$ tools/cap.sh 12G -- cargo test --offline --test tools_arith_derive
test result: ok. 177 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
cap.sh: group=4074151 rc=0 sampled_group_peak_rss_kb=519900 max_process_vmhwm_kb=492840
```

### Clippy

```
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
Checking tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.75s
cap.sh: group=4072643 rc=0 sampled_group_peak_rss_kb=3753228 max_process_vmhwm_kb=1317336
```

## 5. Census / dimensions / dashboard / non-regression (verbatim)

### Census

```
$ tools/cap.sh --timeout 1800 12G -- python3 tools/emission_census.py \
    --tasks-file .bench/xcii636/tasks_census.txt \
    --spent-manifest .bench/xcii558/spent-arm-demont.json \
    --spent-manifest research/axis-a/disclosed-development-allowlist.json \
    --out research/axis-a/current-emission.csv
...
  x86.bignum_cmadd.BIGNUM_CMADD_CORRECT emitted=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 audit=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 matches=yes emitter=194e1d977c90ac78cee3f55c2d9490f0cef718332045bb7fb56aa0a0a4d7e770
cap.sh: group=4082016 rc=0 sampled_group_peak_rss_kb=331328 max_process_vmhwm_kb=187160
```

Diff of the generated census vs the pre-run copy
(`.bench/xcii647/current-emission.before.csv`):

```
$ python3 - <<'PY'
...
PY
rows before/after 273 273 tasks_equal True
273 ('compiler_revision', 'emitter_sha256', 'emitter_bytes_sha256', 'emitter_source_sha256')
emitted_sha256_changed 0
x86madd emitted ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 matches no
```

So the census differs only in the identity columns (`compiler_revision`,
`emitter_sha256`, `emitter_bytes_sha256`, `emitter_source_sha256`); no
`emitted_sha256` changed.

### Evidence dimensions

```
$ tools/cap.sh 12G -- python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 273
  changed 0
  emitter_source_sha256 a05b2b67dc11b72af27f43b3ae2670b09f8b2291694abec758782654e95e2b07
cap.sh: group=4084696 rc=0 sampled_group_peak_rss_kb=32240 max_process_vmhwm_kb=34964
```

### Dashboard

```
$ python3 tools/research_dashboard.py && python3 tools/research_dashboard.py --check
research_dashboard: wrote research/DASHBOARD.md (24785 bytes), research/dashboard.json (46462 bytes), updated research/CLAIMS.md metrics block; accepted=273/898 unsupported=625
research_dashboard: OK (accepted=273/898, unsupported=625; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

### Non-regression

```
$ tools/cap.sh 8G -- python3 .bench/xcii589/nonreg.py
name rc sha bytes MATCH
x86_madd                     rc=0 ac6c4c0ed89f6988 169177 want=ac6c4c0ed89f6988 MATCH
arm_demont_p256              rc=0 f9e95c242bebbfd6   1681 want=f9e95c242bebbfd6 MATCH
arm_demont_p256k1            rc=0 0dd3a8169b99fd28   5686 want=0dd3a8169b99fd28 MATCH
arm_demont_sm2               rc=0 43e574f701658515   1680 want=43e574f701658515 MATCH
arm_demont_p521              rc=0 eb8d0c4e6abca7f4   6614 want=eb8d0c4e6abca7f4 MATCH
x86_p256_alt                 rc=0 bd4904baaff7ae9d   2054 want=bd4904baaff7ae9d MATCH
arm_corpus_demont_n4         rc=0 0f873a8de4078e6a   8391 want=0f873a8de4078e6a MATCH
arm_corpus_demont_n5         rc=0 e958d3065c03a230   8959 want=e958d3065c03a230 MATCH
arm_corpus_demont_n6         rc=0 8a7820afc58b5680   9512 want=8a7820afc58b5680 MATCH
arm_corpus_demont_n7         rc=0 0cdda523537122f1  10070 want=0cdda523537122f1 MATCH
arm_corpus_demont_n8         rc=0 afab3a12a03112fc  10633 want=afab3a12a03112fc MATCH
arm_corpus_demont_n9         rc=0 5246160e9df83073  11191 want=5246160e9df83073 MATCH
x86_corpus_lg_n4             rc=0 1ed90f192fd86d71   2091 want=1ed90f192fd86d71 MATCH
x86_corpus_adx_n4            rc=0 c4f22d0660bce57e   2012 want=c4f22d0660bce57e MATCH
x86_corpus_sf_n4             rc=0 450fe53203317522   4077 want=450fe53203317522 MATCH
x86_corpus_lg_n5             rc=0 d270ca8c878e178c   2091 want=d270ca8c878e178c MATCH
x86_corpus_adx_n5            rc=0 c6c3322330baeb40   2012 want=c6c3322330baeb40 MATCH
x86_corpus_sf_n5             rc=0 fc4ab5ae4aad3ebf   4091 want=fc4ab5ae4aad3ebf MATCH
x86_corpus_lg_n6             rc=0 49c3f7e9f5f99df9   2091 want=49c3f7e9f5f99df9 MATCH
x86_corpus_adx_n6            rc=0 68c536dbc0f110e4   2012 want=68c536dbc0f110e4 MATCH
x86_corpus_sf_n6             rc=0 8426154ce5113281   4107 want=8426154ce5113281 MATCH
x86_corpus_lg_n7             rc=0 5aa5ecddf0391008   2091 want=5aa5ecddf0391008 MATCH
x86_corpus_adx_n7            rc=0 b86f3257fe8daf40   2012 want=b86f3257fe8daf40 MATCH
x86_corpus_sf_n7             rc=0 6fb07c202ff415b6   4124 want=6fb07c202ff415b6 MATCH
x86_corpus_lg_n8             rc=0 b2efd8e298b8b5dd   2091 want=b2efd8e298b8b5dd MATCH
x86_corpus_adx_n8            rc=0 583534da5ab248ee   2014 want=583534da5ab248ee MATCH
x86_corpus_sf_n8             rc=0 616961f3a1556c38   4139 want=616961f3a1556c38 MATCH
x86_corpus_lg_n9             rc=0 7310beca1acba622   2091 want=7310beca1acba622 MATCH
x86_corpus_adx_n9            rc=0 c960cedb3992e5df   2014 want=c960cedb3992e5df MATCH
x86_corpus_sf_n9             rc=0 20eb7a592667c13b   4154 want=20eb7a592667c13b MATCH
total=30 diff=0
cap.sh: group=4084858 rc=0 sampled_group_peak_rss_kb=82428 max_process_vmhwm_kb=66952
```

## 6. Digests of changed/generated files

```
$ sha256sum src/tools/arith_derive/accumulator.rs src/tools/arith_derive/solve.rs src/tools/emit.rs \
    tests/xcii220_accumulator.rs tests/xcii229_accumulator_certificate.rs \
    research/axis-a/current-emission.csv research/axis-a/evidence-dimensions.csv \
    research/DASHBOARD.md research/dashboard.json research/CLAIMS.md
ed81d804b034da73ef97c696bd0ffaffe3b7aacad38e2196ac48ddea6769f514  src/tools/arith_derive/accumulator.rs
75cc727312c54a27ca44dc9820d9314a093b2523fb81fb709dfd35a4a62eb180  src/tools/arith_derive/solve.rs
ae9f9feff6cc8fc67920fdb5a2a7990c10ea0595e4cc1bebf0b4a9534e6ef067  src/tools/emit.rs
b038addb40e6577be92c4ffa76d0584b9bff1e43954d7f1d774626e322001ced  tests/xcii220_accumulator.rs
32d96f6622f2f36baf15193c6cf539b2fb9c66429ea27dc1967e6765f2c464be  tests/xcii229_accumulator_certificate.rs
ebe2e0f5cc6c7359ca732727135e1847aee0bf85d54ea32a2f98647333811188  research/axis-a/current-emission.csv
d76b5db02bd836ec2d4629b59a0d8c18eb632f3a3982c18c3104bce7a0b0c79c  research/axis-a/evidence-dimensions.csv
b1cdff0c8a52816eda06d3e31509157f1ea8e94c2353d401a5333ade7c70d331  research/DASHBOARD.md
2fc56ee9fa29aed0c0c352f4b1dce33236c1aa3cfd32135ced14c4aaedd67b84  research/dashboard.json
411c171a57159e836482b5c97d88a3cfbe5342189640e1a298c8af7adb792a4f  research/CLAIMS.md
```

Note: `cargo fmt -- --check` reports pre-existing formatting differences in
unrelated files (`tests/structure_dispatch.rs`, `tests/xcii210_body.rs`, and
`src/tools/emit.rs:16687`, outside this task's hunk); no reformat was applied to
those files.
