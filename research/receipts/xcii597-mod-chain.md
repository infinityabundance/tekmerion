# XCII.597 — the variable-length `mod` argument-adjust prefix and the remaining class difference

- **Date:** 2026-12-13
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `14c1204` (not switched; no commit, push, or tag)
- **Deliverable:** the 8 `x86.bignum_mod_*_WINDOWS` rows and 10 System V rows that
  refused with `mod-condsub-x86-chain-form`, plus `x86.bignum_mod_p521_9`
  (`no-borrow-chain`). Fix `classify_mod_condsub_x86` so the variable-length
  `cmp/jb/sub rsi` argument-adjust prefix is a decoded prologue rather than the
  chain head; re-emit, kernel-check whatever closes, integrate.
- **Result in one line:** the classifier now skips the **exact** three-instruction
  prefix and begins the chain at the real `add`/`sub`. All 16 variable-length
  objects then advance from `chain-form` to a **genuine, recorded class
  difference** — the initial `sbb r,r` mask restore is followed by a
  digit-reduction loop that rewrites the result registers, so the single
  fixed-width restore model does not describe the result (`restore-mismatch`).
  The three remaining rows are a different reduction class (`mul`/`mulx`
  column sums; a `stc`-seeded `adc` chain). Per the brief, that class is
  **stopped, not widened**: **0 emitted, 0 checked, 0 captures, 0 integrations**.
  Coverage is unchanged at **272 / 898 (30.29 %)**.

## 0. Resource record

`free -g` before any build/capture: **125 total / 84 free / 94 available** GB
(≫ 3 × the 3 G capture cap; no capture was run). Disk `/mnt/1tb_kingston`:
39 GB available. Every build/test/scan ran under `tools/cap.sh` (12 G), `-j1`,
one process group at a time. No cap fired. Peak group RSS by step: release build
`2 048 552` KB, debug build `3 328 552` KB, pre-change worktree build
`1 995 508` KB, test runs `8 465 888` KB, census `334 428` KB, non-regression
`203 280` KB, sweep `15 704` KB, fold `67 896` KB. **0 / 14 captures used**;
well under the 180-minute budget.

## 1. Prefix evidence — all 16 variable-length objects decode to the same prologue

Decoded exactly as `tools/disasm` does: `trim_x86_prefix` drops the leading
4-byte `endbr64` and subtracts 4 from every address; `enter_at` keeps
instructions with `address >= entry` and requires the first kept address to equal
`entry`. Steps are renumbered from 1.

System V `bignum_mod_n256.o`, entry `0x3` (the query's first `pc+N`):

```
  1 @0x3   cmp     rsi, 0x4
  2 @0x7   jb      135 <Lbignum_mod_n256_shortinput>
  3 @0xd   sub     rsi, 0x4                 <- the false chain head
  4 @0x11  mov     r11, QWORD PTR [rdx+rsi*8+0x18]
  5 @0x16  mov     r10, QWORD PTR [rdx+rsi*8+0x10]
  6 @0x1b  mov     r9,  QWORD PTR [rdx+rsi*8+0x8]
  7 @0x20  mov     r8,  QWORD PTR [rdx+rsi*8]
  8 @0x24  mov     rcx, rdx
  9 @0x27  movabs  rax, 0xc46353d039cdaaf
 10 @0x31  movabs  rbx, 0x4319055258e8617b
 11 @0x3b  mov     edx, 0xffffffff
 12 @0x40  add     r8, rax                   <- real chain head
 13 @0x43  adc     r9, rbx
 14 @0x46  adc     r10, 0x0
 15 @0x4a  adc     r11, rdx
 16 @0x4d  sbb     r12, r12                  <- restore mask
```

Windows `bignum_mod_n256.obj`, entry `0xe` (the query's first `pc+N`; the Win64
argument shuffle and pushes precede the entry and are not simulated):

```
  1 @0xe   cmp     rsi, 0x4
  2 @0x12  jb      142 <Lbignum_mod_n256_shortinput>
  3 @0x18  sub     rsi, 0x4
  4 @0x1c  mov     r11, QWORD PTR [rdx+rsi*8+0x18]
  ...
 11 @0x46  mov     edx, 0xffffffff
 12 @0x4b  add     r8, rax
 13 @0x4e  adc     r9, rbx
 14 @0x51  adc     r10, 0x0
```

All eight base objects and all eight Windows `.obj`s produce the identical
three-step prefix; only the compare/adjust immediate differs by field width:

| objects | prefix (decoded) |
|---|---|
| `n256`, `n256_alt`, `p256`, `p256_alt` (`.o` and `.obj`) | `cmp rsi,0x4 ; jb ; sub rsi,0x4` |
| `n384`, `n384_alt`, `p384`, `p384_alt` (`.o` and `.obj`) | `cmp rsi,0x6 ; jb ; sub rsi,0x6` |

The two `p256` subtract-restore variants (`.o`/`.obj` of `p256`, `p256_alt`,
`p384`, `p384_alt`) start the chain with `sub r8,rax` instead of `add r8,rax`;
the prefix is unchanged.

### 1.1 Where the classifier gave up (before the change)

For `bignum_mod_n256` (both frames), the carry-arithmetic positions were

```
positions = [3, 12, 13, 14, 15, 16, 21, 22, ...]
chain      = positions[..4] = [3, 12, 13, 14]
```

`head_mnemonic` is `sub` (step 3, the length adjust), so `k = 0` accepts it and
`k = 1` demands `sbb` but sees `steps[12] = add` → `mod-condsub-x86-chain-form`
(shape.rs chain-form loop). The `sub rsi` is the defect; the following `add/adc`
run is the real borrow/carry chain.

## 2. The classifier change (structural)

`src/tools/shape.rs`:

- New `fn x86_varlen_adjust_prefix(steps) -> Option<usize>` (line 2567). It
  accepts **only** the exact decoded shape:

  ```
  steps[0].mnemonic == "cmp"  && steps[1].mnemonic == "jb"  && steps[2].mnemonic == "sub"
  steps[0] = <rsi>, <imm>;  steps[2] = <rsi>, <same imm>
  ```

  and returns `Some(3)`; anything else returns `None`. It keys on the decoded
  instruction pattern, never a task id or object path. A `sub` with a different
  register/immediate, or a missing/renamed branch, is **not** skipped.

- `classify_mod_condsub_x86` (line 2605) sets `body = prefix.unwrap_or(0)` and
  computes the carry-arithmetic positions over `body..steps.len()`, so the chain
  search starts after the prologue. The leading operand-construction check now
  scans `steps[body..chain[0]]` (line 2646), so the prologue is not required to
  be operand construction. Fixed-width objects (`_4`/`_6`) have no prefix;
  `body == 0` keeps their behaviour byte-identical.

Unit tests added in the same file (shape.rs `mod tests`):

- `x86_varlen_adjust_prefix_is_skipped_before_the_chain` — a prefixed
  complement-subtract slice classifies with `first = 8`, `chain = [8,10,12,14]`,
  `flag = 14`, `mask = 15`, `restore = [20,22,24,26]`; the head is the `add`, not
  the `sub rsi`.
- `x86_varlen_prefix_with_a_different_adjust_is_not_skipped` — changing the
  adjust immediate to `0x5` makes the prefix unrecognised; the `sub rsi` then
  heads the chain and the classifier refuses `mod-condsub-x86-chain-form`. This
  is the guard against skipping arbitrary instructions.

## 3. Per-target verdicts (release emitters rebuilt from the changed source)

Command:

```
target/release/emit_x86 --task <TASK> --mode answer --out <OUT> \
  --object .bench/s2n-bignum/x86/<dir>/bignum_mod_<family>.o \
  --query .bench/xcii597/queries/<TASK>.txt
```

All 19 rows: **rc=1, 0 bytes** (refused before emission). The machine record is
`.bench/xcii597/verdicts.csv`.

| target | before (XCII.596 census) | after | class |
|---|---|---|---|
| `x86.bignum_mod_n256` | `chain-form` | **`restore-mismatch`** | varlen loop |
| `x86.bignum_mod_n256_WINDOWS` | `chain-form` | **`restore-mismatch`** | varlen loop |
| `x86.bignum_mod_n256_alt` | `chain-form` | **`restore-mismatch`** | varlen loop |
| `x86.bignum_mod_n256_alt_WINDOWS` | `chain-form` | **`restore-mismatch`** | varlen loop |
| `x86.bignum_mod_n384` | `chain-form` | **`restore-mismatch`** | varlen loop |
| `x86.bignum_mod_n384_WINDOWS` | `chain-form` | **`restore-mismatch`** | varlen loop |
| `x86.bignum_mod_n384_alt` | `chain-form` | **`restore-mismatch`** | varlen loop |
| `x86.bignum_mod_n384_alt_WINDOWS` | `chain-form` | **`restore-mismatch`** | varlen loop |
| `x86.bignum_mod_p256` | `chain-form` | **`restore-mismatch`** | varlen loop |
| `x86.bignum_mod_p256_WINDOWS` | `chain-form` | **`restore-mismatch`** | varlen loop |
| `x86.bignum_mod_p256_alt` | `chain-form` | **`restore-mismatch`** | varlen loop |
| `x86.bignum_mod_p256_alt_WINDOWS` | `chain-form` | **`restore-mismatch`** | varlen loop |
| `x86.bignum_mod_p384` | `chain-form` | **`restore-mismatch`** | varlen loop |
| `x86.bignum_mod_p384_WINDOWS` | `chain-form` | **`restore-mismatch`** | varlen loop |
| `x86.bignum_mod_p384_alt` | `chain-form` | **`restore-mismatch`** | varlen loop |
| `x86.bignum_mod_p384_alt_WINDOWS` | `chain-form` | **`restore-mismatch`** | varlen loop |
| `x86.bignum_mod_n521_9` | `chain-form` | `chain-form` | `mulx`/`adcx`/`adox` reduction |
| `x86.bignum_mod_n521_9_alt` | `chain-form` | `chain-form` | legacy-`mul` column sum |
| `x86.bignum_mod_p521_9` | `no-borrow-chain` | `no-borrow-chain` | `stc`-seeded `adc` chain |

The prefix defect is gone for all 16 variable-length rows: the chain head moved
from the `sub rsi` (step 3) to the real `add`/`sub` (step 12 for 4-limb, step 14
for 6-limb; `9`/`14` for the subtract-restore variants). The remaining refusal
is a different, pre-existing structural fact.

## 4. The recorded class difference (why the class is stopped, not widened)

For every one of the 16, the classifier now finds the correct second chain:
`flag` = the last `add/adc` (4-limb: 15; 6-limb: 17), `mask` = the following
`sbb r,r` (16 / 20), and the **first** restore run is exactly `limbs` long:

```
n256:  restore 21:sub 22:sbb 23:sbb 24:sbb          (4 = limbs)
n384:  restore 25:sub ... 30:sbb                    (6 = limbs)
```

But the restore collection also sees the **digit-reduction loop** that follows
the initial reduction. Those steps are carry arithmetic writing the same stored
result registers, so `restore.len()` is 11–20 instead of 4/6 →
`restore-mismatch` (shape.rs:2694). Machine table (`.bench/xcii597/restore_evidence.py`):

| object | chain | mask | first restore run | later carry writes (loop) | carry-writes |
|---|---|---:|---|---|---:|
| `bignum_mod_n256.o` | `12:add 13:adc 14:adc 15:adc` | 16 | `21:sub 22:sbb 23:sbb 24:sbb` | `38:sub 42:adc 46:add 47:adc 50:adc 51:adc 59:sbb 60:sbb 61:sbb` | 13 |
| `bignum_mod_n256_alt.o` | `12:add 13:adc 14:adc 15:adc` | 16 | `21:sub 22:sbb 23:sbb 24:sbb` | `38:sub 42:adc 43:adc 44:adc 45:adc 48:add 49:adc 50:adc 51:adc 54:add 55:adc 63:sbb 64:sbb 65:sbb` | 18 |
| `bignum_mod_n384.o` | `14:add 15:adc 16:adc 17:adc` | 20 | `25:sub 26:sbb 27:sbb 28:sbb 29:sbb 30:sbb` | `38:sub 54:adc 55:adc 56:adc 64:sbb 65:sbb 66:sbb 67:sbb 68:sbb` | 15 |
| `bignum_mod_n384_alt.o` | `14:add 15:adc 16:adc 17:adc` | 20 | `25:sub 26:sbb 27:sbb 28:sbb 29:sbb 30:sbb` | `38:sub 42:adc 47:add 48:adc 53:add 54:adc 55:adc 56:adc 57:adc 65:sbb 66:sbb 67:sbb 68:sbb 69:sbb` | 20 |
| `bignum_mod_p256.o` | `9:sub 11:sbb 13:sbb 14:sbb` | 15 | `18:add 19:adc 20:adc 21:adc` | `40:sub 41:sbb 44:sbb 45:sbb 51:adc 52:adc 53:adc` | 11 |
| `bignum_mod_p256_alt.o` | `9:sub 11:sbb 13:sbb 14:sbb` | 15 | `18:add 19:adc 20:adc 21:adc` | `40:sub 41:sbb 42:sbb 43:sbb 46:sub 47:sbb 53:adc 54:adc 55:adc` | 13 |
| `bignum_mod_p384.o` | `14:sub 15:sbb 16:sbb 17:sbb` | 20 | `24:add 25:adc 26:adc 27:adc 28:adc 29:adc` | `37:sub 51:adc 52:adc 53:adc 60:sbb 61:sbb 62:sbb 63:sbb 64:sbb` | 15 |
| `bignum_mod_p384_alt.o` | `14:sub 15:sbb 16:sbb 17:sbb` | 20 | `24:add 25:adc 26:adc 27:adc 28:adc 29:adc` | `37:sub 41:adc 42:adc 48:add 49:adc 50:adc 51:adc 52:adc 53:adc 60:sbb 61:sbb 62:sbb 63:sbb 64:sbb` | 20 |

The `.obj` frames are identical (same steps, shifted addresses). The exact
difference: these routines are **digit-serial**. After the initial conditional
subtract they loop over the remaining input digits (`test rsi,rsi; je`;
`dec rsi; jne loop`), and the final stored words are produced by the loop, whose
correction uses the loop's net-top register as the mask (`and rax,r11; ...;
sub/sbb`) rather than an `sbb r,r`. The existing `mod_condsub_x86_close` closes a
one-shot reduction: it accumulates only the initial chain + restore and treats
the mask as `word_neg(word(bitval b))`. Applying it here would relate the final
stored words to the **initial** restore, which is false. Closing the class needs
a loop-invariant proof, which is outside this task and explicitly not what the
brief asks (`stop that class rather than widening the recogniser`).

The remaining three rows are different reduction classes and are recorded, not
touched:

- `n521_9` (`mulx`/`adcx`/`adox`): first carry arithmetic after the p521 fold is
  `add rdx,1`; the chain candidate then hits `sbb rdx,rdx` where `adc` is
  expected → `chain-form`.
- `n521_9_alt` (legacy `mul` column sum): first carry arithmetic `add rcx,1`,
  then `add r9,rax` where `adc` is expected → `chain-form`.
- `p521_9`: the chain is `stc; adc rax,[rsi]; adc ...` with no `add`/`sub` head,
  so `head_mnemonic == "adc"` → `no-borrow-chain`.

## 5. Kernel capture and integration

**None.** No target emitted an answer, so none reached `status=checked`
(`hyp=0`, `frees=0`, mask `1,2,3`). Therefore: no `tools/sealed_capture.sh` run,
no binding rows, no official-evaluator run, no replay, no ledger entry, no
constants/fold/README change, **0 / 14 captures used**. Coverage is unchanged.

## 6. Census and evidence refresh after the `src/` change

`src/tools/shape.rs` changed, so the recorded emitter-source identity moved. The
272 accepted rows were re-emitted with the current **debug** emitters (the census
uses `target/debug/emit{,_x86}`):

```console
$ tools/cap.sh --timeout 3600 12G -- python3 tools/emission_census.py \
    --tasks-file .bench/xcii597/tasks.txt \
    --spent-manifest .bench/xcii558/spent-arm-demont.json \
    --spent-manifest research/axis-a/disclosed-development-allowlist.json \
    --out research/axis-a/current-emission.csv
```

Diff against `HEAD`:

```
old rows 272  new rows 272
added []  removed []
emitted_sha256 changed 0
audit_sha256   changed 0
matches        changed 0
emission_path  changed 0
matches dist {'yes': 226, 'no': 46}
emitter_sha256 changed 272
emitter_source_sha256 changed 272  (-> fdeef2f9f3e98563fbc43d73ac064a04f9d3885398bf28f0293e98347cdd55c7)
```

No accepted emission changed: the prefix branch only fires on variable-length
mod objects, none of which is accepted, and fixed-width `_4`/`_6` objects have
`body == 0`.

```console
$ tools/cap.sh --timeout 1800 12G -- python3 tools/evidence_dimensions.py \
    --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 272
  changed 0
  emitter_source_sha256 fdeef2f9f3e98563fbc43d73ac064a04f9d3885398bf28f0293e98347cdd55c7
```

## 7. Canonical fold, dimension check, closure

```console
$ tools/cap.sh --timeout 1800 12G -- python3 tools/evidence_dimensions.py \
    --bound-observations research/axis-a/observations
currently_reproducible: yes=226 no=46 unknown=0
dependency_closed: yes=272 no=0 unknown=0
artifact_bound: yes=272 no=0 unknown=0
independently_constructed: yes=0 no=45 unknown=227
statement_bound: yes=272 no=0 unknown=0
revoked: yes=0 no=272 unknown=0
currently_admissible: yes=272 no=0 unknown=0
evidence_key_admitted 239 refused 33
bound_observations: used=239 unavailable=0 current_artifact_superseded=31
freeze_authenticity: no

$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 272
dimensions_checked 2448
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0

$ python3 tools/dependency_closure.py --audit
rows 272
components 17
evidence_record_complete 239/272
gaps 246
gap_rows 33
class recoverable-from-stored-bytes 0
class permanently-unrecorded 231
class policy-superseded 15
```

Identical to XCII.594/595/596. `freeze_authenticity: no` is pre-existing and
unchanged.

## 8. Non-regression (verbatim)

Pre-change emitter built from HEAD `14c1204` in an isolated `git worktree`
(`/tmp/xcii597-pre`, removed afterwards; the working tree was never reverted);
post-change from the shipped release emitters. Driver:
`.bench/xcii597/nonreg_all.py` (adapted from XCII.596).

```console
x86_madd                                 pre=0 post=0 MATCH sha=ac6c4c0ed89f6988 bytes=169177
arm_demont_p256                          pre=0 post=0 MATCH sha=f9e95c242bebbfd6 bytes=1681
arm_demont_p256k1                        pre=0 post=0 MATCH sha=0dd3a8169b99fd28 bytes=5686
arm_demont_sm2                           pre=0 post=0 MATCH sha=43e574f701658515 bytes=1680
arm_demont_p521                          pre=0 post=0 MATCH sha=eb8d0c4e6abca7f4 bytes=6614
x86_p256_alt                             pre=0 post=0 MATCH sha=bd4904baaff7ae9d bytes=2054
corpus_bignum_demont_dev_n4 .. n9        pre=0 post=0 MATCH   (6)
corpus_bignum_demont_sfs15_n5 .. n7      pre=0 post=0 MATCH   (3)
corpus_bignum_demont_sfs32_n5 .. n7      pre=0 post=0 MATCH   (3)
corpus_bignum_demont_x86_{lg,adx,sf}_n4..9 pre=0 post=0 MATCH (18)
corpus_bignum_montmul_dev_n4 .. n9       pre=1 post=1 MATCH refused rc=1 (6)
total=66 diff=0
```

The 24 stored XCII.589 corpus baselines compare equal as well
(`baseline_arm_corpus_demont_n4..9` and `baseline_x86_corpus_*` all MATCH).

100-variant sweep (`.bench/xcii570/sweep_debug.sh .bench/xcii597/sweep
.bench/xcii464/answer`):

```text
schedule_reordering:     assembled=50 emitted=50 identical_compare=50 differ_compare=0
instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0
```

## 9. Tests (verbatim)

```console
$ cargo test --offline --lib arith
test result: ok. 350 passed; 0 failed; 0 ignored; 0 measured; 630 filtered out

$ cargo test --offline --lib constructive_shape_tests
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 959 filtered out

$ cargo test --offline --lib x86_fixed_width_mod
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 973 filtered out

$ cargo test --offline --lib x86_varlen
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 978 filtered out

$ cargo test --offline --lib x86_
test result: ok. 74 passed; 0 failed; 0 ignored; 0 measured; 906 filtered out

$ cargo test --offline --test evidence_lifecycle
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ cargo test --offline --test axis_a_ledger
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ cargo test --offline --test tools_arith_derive
test result: ok. 176 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ cargo test --offline --test tools_derive
test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ cargo test --offline --test structure_dispatch
test result: ok. 33 passed; 0 failed; 5 ignored; 0 measured; 0 filtered out

$ cargo clippy --offline --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.50s   rc=0
```

The two new tests (shape.rs `mod tests`):

```text
test tools::emit::shape::tests::x86_varlen_adjust_prefix_is_skipped_before_the_chain ... ok
test tools::emit::shape::tests::x86_varlen_prefix_with_a_different_adjust_is_not_skipped ... ok
```

## 10. Coverage

- **272 / 898 accepted** (ARM 128 / 463; x86 144 / 435), 0 failures, 626
  unsupported — **30.29 %**. **Unchanged**: no row closed.
- All 19 targets remain `unsupported`. The `chain-form` defect in
  `classify_mod_condsub_x86` is fixed; the residual is the honest, recorded
  digit-loop class difference of §4 (16 rows) plus two other reduction classes
  and the `stc`-seeded `adc` chain (3 rows).

## 11. Exposure disclosure

The brief describes the targets as development-exposed. The tree disagrees:
none of the 19 appears in `research/axis-a/disclosed-development-allowlist.json`
(which lists 69 held-out `25519`/`secp256k1`/`p256k1`/`sm2` tasks, no `WINDOWS`
entry). They are ordinary benchmark rows, so no `--develop` was applied. This is
moot: no target emitted, no sealed claim is made, and no row was admitted.

## 12. What was touched and reproduction

Tracked writes:

- `src/tools/shape.rs` — `x86_varlen_adjust_prefix` + the `body` slice in
  `classify_mod_condsub_x86` + two unit tests.
- `research/axis-a/current-emission.csv` — metadata-only refresh (source id and
  debug binary digest across 272 rows; 0 emitted byte or match changes).

Not touched: `TODO.md`, `research/sealed/**`, `.bench/s2n-bignum/**` (read
only), `.bench/ml_files/**`, `setup.ml`; no `README.md`, ledger, constants,
coverage row, or `evidence-dimensions.csv` (refresh was `changed 0`). No commit,
branch switch, or tag. Scratch under `.bench/xcii597/**` (git-ignored).

```sh
cd /mnt/1tb_kingston/Tekmerion
free -g
cargo build --offline --release --bin emit --bin emit_x86        # tools/cap.sh 12G
cargo build --offline --bin emit --bin emit_x86                 # census uses debug
python3 .bench/xcii597/emit_all.py                              # 19 verdicts
python3 tools/emission_census.py --tasks-file .bench/xcii597/tasks.txt \
  --spent-manifest .bench/xcii558/spent-arm-demont.json \
  --spent-manifest research/axis-a/disclosed-development-allowlist.json \
  --out research/axis-a/current-emission.csv
python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
python3 .bench/xcii597/nonreg_all.py
bash .bench/xcii570/sweep_debug.sh .bench/xcii597/sweep .bench/xcii464/answer
```
