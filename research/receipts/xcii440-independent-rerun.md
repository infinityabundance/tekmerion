# XCII.440 — independent re-run of the XCII.438 x86 `madd` closing (control)

## 1. Status

This is an **independent re-run of XCII.438**
(`research/receipts/xcii438-emitter-closing.md`), performed at branch `staging`,
HEAD `6545dda`, from a clean build. It reproduces the XCII.438 artefact exactly:

- the emitted answer is
  `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`, **169177 B**;
- the sealed capture of that answer is **admitted**: `status=checked`,
  conclusion `00dd0e49…`, `hyp=0`, `frees=0`, `mask=[1, 2, 3]`.

**This is a control, not a new claim.** It adds no new theorem, no new emitter
behaviour, and no new construction record. It only checks that the XCII.438
result reproduces from the committed tree at `6545dda`. The claim remains
XCII.438's.

- Branch: `staging`
- HEAD: `6545dda` (`6545dda67c507c7d5b056d5b9bb310af14a2fd1f`)
- Full transcript: `.bench/xcii440/sealed.run.log`

## 2. Environment

- No network. One HOL invocation (the sealed capture in §5).
- Every allocating command through `tools/cap.sh`.
- Reused (not rebuilt): `.bench/hol-light-stamp3`, `.bench/xcii34/gen`,
  `.bench/xcii339/x86madd/query.txt`,
  `.bench/s2n-bignum/x86/generic/bignum_madd.o`.
- New artefacts written only under `.bench/xcii440/` (git-ignored).

`free -g` (checked before the long run):

```
               total        used        free      shared  buff/cache   available
Mem:             125          49          17           0          57          75
Swap:            125           1         124
```

Available 75 GB ≥ 3 × 12 GB.

`df -h .`:

```
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.2T  105G  92% /mnt/1tb_kingston
```

## 3. Build and emit (clean build)

The first `cargo build` in the run reported `Finished … in 0.00s` (the binary was
already current for `6545dda`). To make "clean build" literal, the crate's own
artefacts were then removed and the binary rebuilt from scratch; the fresh
binary emits **byte-identical** output to the sealed answer (`cmp` → `IDENTICAL`).

```
$ tools/cap.sh 8G -- cargo clean -p tekmerion
     Removed 44291 files, 42.3GiB total

$ tools/cap.sh 8G -- cargo build --offline --bin emit_x86
   Compiling tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 10.98s

$ tools/cap.sh 8G -- ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii440/x86.verify.answer
wrote .bench/xcii440/x86.verify.answer mode=answer task=x86.bignum_madd.BIGNUM_MADD_CORRECT entry=0 last=50 neg=false accumulate=[] bytes=169177

$ sha256sum .bench/xcii440/x86.verify.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii440/x86.verify.answer

$ wc -c .bench/xcii440/x86.verify.answer
169177 .bench/xcii440/x86.verify.answer

$ cmp .bench/xcii440/x86.verify.answer .bench/xcii440/sealed/answer.fed && echo IDENTICAL
IDENTICAL
```

The clean-built answer is byte-identical to `.bench/xcii440/sealed/answer.fed`
(the copy fed to the kernel), so the clean build stands behind the sealed
artefact.

## 4. Answer digest and size

```
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii440/x86.verify.answer
169177 .bench/xcii440/x86.verify.answer
```

## 5. The sealed run — verbatim

```
$ tools/cap.sh --timeout 2400 12G -- tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen --object .bench/s2n-bignum/x86/generic/bignum_madd.o --answer .bench/xcii440/x86.verify.answer --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii440/sealed
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
===END===
cap.sh: group=2014827 rc=0 sampled_group_peak_rss_kb=565208 max_process_vmhwm_kb=565272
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
object=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/generic/bignum_madd.o sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
statement=/mnt/1tb_kingston/Tekmerion/.bench/xcii339/x86madd/query.txt sha256=2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18
expected_statement_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
expected_object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
adjudicator=/mnt/1tb_kingston/Tekmerion/target/debug/adjudicate sha256=54a47815b3c3d18d6663b56eee81b25faf71792f43df613a97791818dd7fa58a
upstream_proof=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_madd.ml reachable=no read=no
answer=/mnt/1tb_kingston/Tekmerion/.bench/xcii440/x86.verify.answer sha256=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
answer_fed=/mnt/1tb_kingston/Tekmerion/.bench/xcii440/sealed/answer.fed sha256=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
===END MANIFEST===
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f answer_sha256=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_madd.BIGNUM_MADD_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

`===RESIDUAL===` is empty and `===CLOSED===` is printed. `===EXEC CTOR===` shows
`retried=0`, so this was a single HOL invocation. The answer fed is the raw
emitter output, copied to `sealed/answer.fed` with the same digest
(`ac6c4c0e…`); no spliced text was supplied.

## 6. Interpretation

- The re-run reproduces XCII.438: answer `ac6c4c0e…` at 169177 B, and the
  admitted `CheckedVerdict` (`status=checked`, conclusion `00dd0e49…`, `hyp=0`,
  `frees=0`, `mask=[1, 2, 3]`, `sealed: ADMITTED`).
- All digests match XCII.438: answer, object (`2cd7c6ce…`), statement
  (`2d220a28…`), expected statement (`00dd0e49…`), and adjudicator
  (`54a47815…`).
- **Control only.** This receipt records reproduction, not a new result. It
  changes no code, adds no claim, and does not rewrite the construction record.
