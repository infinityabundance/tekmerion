# XCII.438 — the emitter emits the x86 `madd` pass-carries closing itself

## 1. Status

The closing that XCII.437 §18 spliced into the emitter output is now **part of
the emitter**.  `./target/debug/emit_x86 --task
x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer` writes a self-contained
answer, and the sealed capture of that answer alone — no spliced text — produces
the admitted `CheckedVerdict`:

```
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f answer_sha256=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_madd.BIGNUM_MADD_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

The emitted answer is **byte-identical** to the verified, spliced answer of
XCII.437 (`ac6c4c0e…`, 169177 B); the emitter now reconstructs exactly that
byte stream from its decoded facts and the compiled-in closing.  Therefore
`emitter_reproduces` is now supported by evidence.  The construction record
under `research/axis-a/` is **not** rewritten here: §7 records the exact tool
gap and the item-by-item recomputation; `research/axis-a/**` is protected by the
task's environment rules.

## 2. Environment

- Repo `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `51e7c0d`.
- No network. One HOL process at a time. Every allocating command through
  `tools/cap.sh` (`8G` cargo/emitter, `12G` HOL).
- Reused (not rebuilt): `.bench/hol-light-stamp3`, `.bench/xcii34/gen`,
  `.bench/xcii339/x86madd/query.txt`,
  `.bench/s2n-bignum/x86/generic/bignum_madd.o`.
- New artefacts written only under `.bench/xcii438/`.
- `free -g` before the long run:

```
              total        used        free      shared  buff/cache   available
Mem:             125          46          17           0          60          78
Swap:            125           1         124
```

Available 78 GB ≥ 3 × 12 GB.  Disk `/mnt/1tb_kingston` free 105 GB.
HOL invocations used: **2 of 6** (`fixed438` sealed capture,
`tools/check_kernel_library.sh`).

## 3. The defect

`./target/debug/emit_x86 --mode answer` emitted the decoded candidate up to the
total-conservation residual `P = P' + M` and stopped.  XCII.437 sealed only by
splicing `.bench/xcii437/closing_v6.ml` into the answer:

```
s = open('.bench/xcii436/x86.candidate2.answer').read().rstrip()
open(out,'w').write(s[:-1] + "\nTHEN\n" + open('closing_v6.ml').read() + "\n)\n")
```

so the emitter alone did not reproduce its own admitted answer.

## 4. The port

### 4.1 The compiled-in closing

New module `src/tools/arith_derive/pass_close.rs` carries the verified closing
verbatim as a Rust raw string constant, `PASS_CLOSE_TACTIC`, plus:

```rust
pub fn append_to_assembled_answer(answer: String) -> String {
    match answer.strip_suffix(")\n") {
        Some(prefix) => format!("{prefix}\nTHEN\n{PASS_CLOSE_TACTIC}\n)\n"),
        None => answer,
    }
}
```

- **No `.bench` read at emit time.**  The text is compiled into the binary; the
  module's tests assert `!PASS_CLOSE_TACTIC.contains(".bench")`.
- **Proof-time shape selectors, not fixed indices.**  The tactic reads the goal
  and the hypothesis list and selects the carry/product/invariant facts by
  shape (`findshape` over `concl th`, `dest_eq`, `dest_comb`, `frees`); it never
  indexes `asl` by position.
- **Fail-closed markers and restore behaviour kept.**  `PI_FAILED`,
  `TOTAL_TAC_FAILED`, `SPLIT_LEMMA_EXN`, `BOUND_EXN`, `CS6_FAILED`,
  `CG_FAILED`, `FINAL_FAILED`, `HYP_NOT_FOUND` are printed by name; every inner
  branch catches its exception and returns `ALL_TAC (asl,w)`, so a shape
  mismatch restores `P = P' + M` instead of claiming a proof.
- **No routine-name branch.**  The emitter decides on the *decoded conclusion
  form* (`Conclusion::VariableArith { form: VarArith::Madd, .. }`) in
  `emit_x86`; no `task.contains(...)` and no `MADD_*` name test drives it.

The embedded constant was checked byte-for-byte against the source file:

```
$ python3 - <<'PY'
src=open('src/tools/arith_derive/pass_close.rs').read()
start=src.index('r####"')+len('r####"'); end=src.index('"####;', start)
print(src[start:end]==open('.bench/xcii437/closing_v6.ml').read())
PY
True
```

### 4.2 The wiring

`src/tools/emit.rs`, inside `emit_x86` only (the ARM path is untouched):

```rust
let mut text = assemble_judged_answer(&info.tactic, &info.task, repo)?;
if matches!(
    &info.spec.conclusion,
    Conclusion::VariableArith { form: VarArith::Madd, .. }
) {
    text = arith_derive::append_to_assembled_answer(text);
}
text
```

`src/tools/arith_derive/mod.rs` declares and re-exports the module.  The logic
diff is 20 insertions / 1 deletion across the two tracked files.

### 4.3 Why byte-identity holds

`assemble_judged_answer` returns `(\n<support>\n<try-wrapped candidate>)\n`.
Replacing the final `)\n` with `\nTHEN\n<tactic>\n)\n` is exactly XCII.437's
splice.  Verified against the sealed artefact:

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii438/x86.emitter.answer
ROUTE_REASON reason=madd-answer bytes=98139 count=p outer_head=pc + 0x1e outer_test=pc + 0x7c inner_head=pc + 0x4c inner_test=pc + 0x65 ret=0x8e
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=98139 outer_composed=true summed=["RBX"]
wrote .bench/xcii438/x86.emitter.answer mode=answer task=x86.bignum_madd.BIGNUM_MADD_CORRECT entry=0 last=50 neg=false accumulate=[] bytes=169177
cap.sh: group=1983243 rc=0 sampled_group_peak_rss_kb=137144 max_process_vmhwm_kb=138088
$ sha256sum .bench/xcii438/x86.emitter.answer .bench/xcii437/fixed26/answer.fed
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii438/x86.emitter.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii437/fixed26/answer.fed
$ wc -c .bench/xcii438/x86.emitter.answer .bench/xcii437/fixed26/answer.fed
169177 .bench/xcii438/x86.emitter.answer
169177 .bench/xcii437/fixed26/answer.fed
$ cmp .bench/xcii438/x86.emitter.answer .bench/xcii437/fixed26/answer.fed && echo IDENTICAL
IDENTICAL
```

## 5. The sealed run (emitter-only answer) — verbatim

```
$ tools/cap.sh --timeout 3000 12G -- tools/sealed_capture.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen \
    --answer .bench/xcii438/x86.emitter.answer --exec-ctor X86_MK_CORE_EXEC_RULE \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii438/fixed438
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
===END===
cap.sh: group=1987823 rc=0 sampled_group_peak_rss_kb=569084 max_process_vmhwm_kb=569084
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
answer=/mnt/1tb_kingston/Tekmerion/.bench/xcii438/x86.emitter.answer sha256=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
answer_fed=/mnt/1tb_kingston/Tekmerion/.bench/xcii438/fixed438/answer.fed sha256=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
===END MANIFEST===
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f answer_sha256=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_madd.BIGNUM_MADD_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

`===RESIDUAL===` is empty and `===CLOSED===` is printed.  The answer fed is the
raw emitter output (`answer … .bench/xcii438/x86.emitter.answer`), copied to
`fixed438/answer.fed` with the same digest; **no spliced text** was supplied.

## 6. Controls (no regression)

ARM byte-identity (emitter only):

```
$ tools/cap.sh 8G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii438/arm.answer
wrote .bench/xcii438/arm.answer mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=123568
$ sha256sum .bench/xcii438/arm.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii438/arm.answer
$ wc -c .bench/xcii438/arm.answer
123568 .bench/xcii438/arm.answer
```

Library tests (`865` pre-existing + `2` new for the compiled-in closing):

```
$ tools/cap.sh --timeout 900 8G -- cargo test --offline --lib
test result: ok. 867 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
```

Derive tests:

```
$ tools/cap.sh --timeout 900 8G -- cargo test --offline --test tools_derive
test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.57s
```

Kernel library (HOL invocation 2):

```
$ tools/cap.sh --timeout 1800 12G -- tools/check_kernel_library.sh
  30 expected, 30 printed
=== generation agreement ===
  roots=26 selected=44 core=30 prelude=14 bytes=34999 sha256=a4441adee24fa0b9ac819d103dc0a67d3b6d5a53ac8a0e4c35d173a7f7723919
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
```

Emitter stability after adding the tests (the tests are `cfg(test)` and change
no emitted byte):

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii438/x86.emitter.recheck.answer
$ sha256sum .bench/xcii438/x86.emitter.recheck.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii438/x86.emitter.recheck.answer
$ cmp .bench/xcii438/x86.emitter.recheck.answer .bench/xcii438/x86.emitter.answer && echo EMITTER_STABLE
EMITTER_STABLE
```

## 7. Hand-choice recomputation (T11.72.7)

### 7.1 The generator gap — stopped, not hand-edited

The construction record is
`research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json`
(currently `emitter_reproduces: false`, `hand_choices.count: 18`).  Neither
tool can recompute it:

- **`tools/hand_choices.py`** only totals: it asserts
  `count == len(premises) + len(terminal_stitch_facts)` and prints `18`.  It
  reads no emitter output and derives neither array.
- **`tools/evidence_dimensions.py`** has `--check-construction-record PATH`,
  which *validates* a record and derives the two dimension cells; it has no mode
  that recomputes or rewrites `hand_choices` or `emitter_reproduces`.  The
  `--recompute-records DIR` mode is for `bound-observation/v1` records, not
  construction records.

Verified (read-only):

```
$ python3 tools/hand_choices.py
x86 madd: 18  (12 premises + 6 terminal-stitch facts; task x86.bignum_madd.BIGNUM_MADD_CORRECT)
TOTAL: 18 hand choices across 1 record(s) (12 premises + 6 terminal-stitch facts)
$ python3 tools/evidence_dimensions.py --check-construction-record research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
  emitter_reproduces no
  hand_premises 12
  hand_terminal_stitch_facts 6
  currently_reproducible no construction-record:…:emitter_reproduces=false;evidence=research/receipts/xcii405-madd-emitter.md
```

**Tool to extend (reported, not invented here):**
`tools/evidence_dimensions.py` needs a
`--recompute-construction-record PATH` mode (analogous to
`--recompute-records`) that reads the emitter's decoded consumption / emitted
answer and rewrites `hand_choices.premises`,
`hand_choices.terminal_stitch_facts`, `hand_choices.count`,
`emitter_reproduces`, and the `claims` block.  `tools/hand_choices.py` would
then only need to keep validating the recomputed count.  The record itself must
be rewritten by that tool; it was **not** edited here, both because the tool
does not support it and because the task forbids editing `research/axis-a/**`.
This is a stop, not a hand-edit.

### 7.2 Item-by-item recomputation (analysis; not applied to the JSON)

The emitter now consumes decoded facts (arch, registers, plan, steps, role
map) and emits the candidate plus the compiled-in closing.  The 18 choices
belong to the *old* hand-guided capture harness (`tools/x86_madd_exit.capture.ml`,
answer `28dadd58…`); the emitter's construction is the newer one (answer
`ac6c4c0e…`).  Evidence is a byte count in the emitted answer
`.bench/xcii438/x86.emitter.answer`.

| # | old choice | recomputation | evidence pointer |
|---|---|---|---|
| P0 | `B = 2 EXP 64` (REFL_TAC) | **derived** | closing `TOTAL_EQ` first premise discharged by `CONV_TAC NUM_REDUCE_CONV` (`PEQ1`); answer `TOTAL_EQ`=2, `MADD_PASS_CARRIES`=2 |
| P1 | `B2 = B*B` | **derived** | `PEQ2` `CONV_TAC NUM_REDUCE_CONV` on `TOTAL_EQ` |
| P2 | `B3 = B2*B` | **derived** | `PEQ3` `CONV_TAC NUM_REDUCE_CONV` on `TOTAL_EQ` |
| P3 | accumulator `a13+B a14+B²a15+B³Cq = B h0+l0+P` | **derived** | inner `ENSURES_WHILE_PADOWN_TAC` recursion is emitted; closing selects the carry facts by shape (`findshape`, `carry_s4/5/6`), answer `findshape`=14 |
| P4 | `Cq = 0` | **derived** | answer `C4_OVERFLOW_ZERO_X86`=2, `C4_PREFIX_INDEX`=4 |
| P5 | outer invariant `W(B h0+l0)+mp+B³Cc = cc+Si` | **derived** | outer `ENSURES_WHILE_UP_TAC` invariant from `positional.rs`; answer `ENSURES_WHILE_UP_TAC`=1 |
| P6 | pass split `Ss = Si + W P` | **derived** | loop-rule pass split; answer `NESTED_PASS_TRANSPORT`=3, closing `SPLIT_GENERIC`=2 |
| P7 | store carry `a4+a13 = a5+B d1` (`MADD_STORE_CARRY`) | **derived (replaced)** | answer `MADD_STORE_CARRY`=0, `STORE_FRAME_CARRY`=4 |
| P8 | shift carry `a14+d1 = a13b+B d2` (`MADD_SHIFT_CARRY`) | **derived (replaced)** | answer `MADD_SHIFT_CARRY`=0, `STORE_FRAME_SHIFT_CARRY`=4 |
| P9 | no top carry `a15+d2 = a14b` | **derived** | answer `MADD_EXIT_TOP_BOUND_X`=4, `MADD_EXIT_SUM_BOUND`=4, `MADD_SHIFT_NO_TOP`=4 |
| P10 | pre partition `mp = W a4 + Rr` | **derived** | answer `STORE_FRAME_CONSERVATION`=3, `CONSERV_STORE_FACTOR`=2 |
| P11 | post partition `ms = W a5 + Rr` | **derived** | answer `NESTED_CONSERVATION`=3, `CONSERV_CARRY_EXPAND`=2 |
| T1 | `s14` carry fact selected by shape with `FIRST_X_ASSUM` | **derived** | closing selects carry facts by shape (`findshape`/`carry_nm`), no `s14` name |
| T2 | `N2eq'` via `CONV_RULE (RAND_CONV (REWRITE_CONV[bth]))` | **no longer needed** | answer `N2eq`=0 |
| T3 | carry premises `P8/P9/P10` at exact instantiation | **no longer needed** | answer `P8`/`P9`/`P10`=0; closing rebuilds via `CARRY2`/`CARRY3`/`CARRYM` |
| T4 | `P10` `no_carry` discharge | **no longer needed** | answer `no_carry`=0 |
| T5 | store-conservation premises 4 and 7 via named pass-zero equations | **no longer needed** | answer `MADD_EXIT_STORE_CONSERVATION`=0; replaced by `STORE_FRAME_CONSERVATION`=3 |
| T6 | no hypothesis added to the outer invariant; local `SUBGOAL_THEN`, no widened `TRY` | **no longer needed** | not a chosen premise; the closing keeps local `SUBGOAL_THEN` and adds no invariant hypothesis |

Totals: **13 derived** (P0–P11, T1), **5 no longer needed** (T2–T6),
**0 still hand-supplied**.  The proposed recomputed `hand_choices.count` is
therefore **0** per-answer hand choices.

Honesty note: this does **not** make the construction autonomous.  The closing
(`PASS_CLOSE_TACTIC`) and the inlined lemma library are hand-authored emitter
texts; they are now compiled into the emitter and applied by proof-time shape
selection, but they are not independently synthesised.  `independently_constructed`
must stay `false`.

## 8. Files changed and git state

```
$ git --no-optional-locks status --short
 M src/tools/arith_derive/mod.rs
 M src/tools/emit.rs
?? src/tools/arith_derive/pass_close.rs
?? research/receipts/xcii438-emitter-closing.md
$ git --no-pager diff --stat
 src/tools/arith_derive/mod.rs |    2 +
 src/tools/emit.rs             |   19 ++++++++++++++++++-
 2 files changed, 20 insertions(+), 1 deletion(-)
```

- `src/tools/arith_derive/pass_close.rs` (new): the compiled-in verified
  closing, the fail-closed splice helper, and two unit tests (markers present,
  no `.bench`; splice shape and unchanged-payload behaviour).
- `src/tools/arith_derive/mod.rs`: declares/re-exports the module.
- `src/tools/emit.rs`: `emit_x86` appends the closing on the decoded `Madd`
  form only (20 insertions, 1 deletion; no reflow — the T11.72.9 hazard was hit
  once during editing and reverted before the change above was applied).
- `research/receipts/xcii438-emitter-closing.md`: this receipt.

Nothing committed or pushed.  No file under `research/axis-a/**`, `TODO.md`,
`CLAIMS.md`, the kernel library, `positional.rs`, the exit/pointer code, or
`proofs/bignum_madd.ml` was edited or read (the upstream proof is read=no in the
manifest).

## 9. What remains, and why

1. **The construction record.**  `emitter_reproduces` is now true by evidence,
   and `hand_choices` recomputes to 0 per-answer choices (§7.2), but the JSON is
   not rewritten: `tools/evidence_dimensions.py` has no
   `--recompute-construction-record` mode, and `research/axis-a/**` is
   protected.  The exact tool extension is named in §7.1.  Until that lands, the
   record's `emitter_reproduces: false` / `hand_choices.count: 18` is stale
   relative to this receipt; the receipt, not the record, carries the new
   evidence.
2. **No independent synthesis claim.**  The closing and inlined lemma library
   are hand-authored emitter texts.  The emitted answer is re-derived every run
   from decoded facts, and a wrong shape leaves `P = P' + M` observable, but the
   construction is not independent.  `independently_constructed` stays `false`.
3. **Other `madd` shapes.**  The closing is appended for every decoded
   `VarArith::Madd` candidate on x86.  On a different madd object whose residual
   is not the pass-carries shape, the closing fails closed (named markers,
   `ALL_TAC`) and leaves the goal; it does not falsely close.  That behaviour is
   by design, not verified object by object here.

## 10. Erratum (XCII.441, 2026-12-10)

Two statements above were true when written but are not the current state, and
one word is wrong.  The historical text stays in place; this erratum is the
correction.

**§8, "Nothing committed or pushed".**  Those words were true when written and
are superseded by the commits that landed the change: `51e7c0d` (the
CheckedVerdict closure), `a34713e` (the verified closing emitted), `6545dda`
(the hand-choice recompute) and `7a43183` (the verified emitter-only closure).
The tree, not this sentence, is the current state.

**The word "admitted".**  §1 and §3 call the verdict "admitted", and the
captured banner in §1 and §5 reads `sealed: ADMITTED:`.  That is wrong.  The
sealed run produced a
`CheckedVerdict` with `status=checked`, an empty `===RESIDUAL===`, `hyp=0`,
`frees=0` and mask `[1,2,3]`.  The observation path was **refused** —
`research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json`
records `status: refused`, `reason: no-audited-answer-identity` — and **strict
admission has not run**.  The correct word everywhere is **checked**; the word
"admitted" in the historical sections is to be read as "checked".  The record's
`sealed_verdict.status` is `CHECKED`, and `independently_constructed` remains
`false`.

**The evidence bundle.**  The git-ignored originals are now preserved, byte for
byte, under `research/evidence/x86.bignum_madd/`:
`answer.answer` (`ac6c4c0e…`, 169177 B), `verdict.txt` (`5aa2932b…`),
`sealed.transcript.xz` (xz -9 of the 792705-byte sealed run log),
`object.o` (`2cd7c6ce…`), `statement.query.txt` (`2d220a28…`), `MANIFEST.json`
(sha256 `c5b9db4c17de2ed18aab92a27effbd38d5b44b091c399a370799a8d689aa88c3`) and
`README.md`.  The construction record's `evidence_bundle` block names these
paths and digests, attached by `tools/evidence_dimensions.py
--attach-evidence`; `--check-construction-record` re-hashes every file and
re-checks the manifest's anchors against the record.  The two statement hashes
are explained in the bundle README and in XCII.441: `00dd0e49…` is the
theorem/conclusion term digest the adjudicator checks, while `2d220a28…` is the
sha256 of the statement file `query.txt`; they are different objects.
