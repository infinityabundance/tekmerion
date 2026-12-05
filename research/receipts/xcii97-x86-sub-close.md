# XCII.97 — x86 generic subtraction closes (T9.3.1 partial; T10.1.6 done)

- **Date:** 2026-12-05
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `a37f707`
  (`git --no-pager log --oneline -1` at start:
  `a37f707 (HEAD -> staging, origin/staging) XCII.96: verify and admit x86.bignum_add (T9.3.1 partial; sub open)`).
- **Binary used for x86.** `target/debug/emit_x86` (separate `src/bin`); the ARM
  emitter is `target/debug/emit`.

## Result (honest)

- **`x86.bignum_sub.BIGNUM_SUB_CORRECT` is accepted** by the unmodified official
  s2n-bignum-bench evaluator: judge `OK`,
  `PROFILE x86.bignum_sub.BIGNUM_SUB_CORRECT 2.880 OK`.
- The x86 **addition** and the two **ARM** answers are byte-identical to their
  recorded anchors (below).
- **Windows variants were not attempted** (`x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT`
  stays with T9.3.2).
- **Added lines `src/tools/emit.rs`: 805 insertions / 53 deletions** (default
  `git diff --numstat` shows 904/152 because Myers mis-aligns the insertion;
  `--patience`/`--histogram`/`--minimal` all agree on 805/53). This **exceeds the
  300-line target**; the honest reason is in §7 — it is not disguised by
  compressing code.

## 1. `free -g`

Start of the task:

```
               total        used        free      shared  buff/cache   available
Mem:             125          26           7           0          90          98
Swap:            125           0         125
```

After the runs:

```
               total        used        free      shared  buff/cache   available
Mem:             125          28           5           0          90          96
Swap:            125           0         125
```

Cap = min(12 G, available/3) = 12 G on this host (available 96 G). Every build,
emit, kernel run and gate ran through `tools/cap.sh`, one at a time: `4 G` for the
evaluator, `12 G` for `cargo test`/`clippy` and the HOL kernel build. No OOM.
Project volume `/dev/nvme1n1p1` 1.3 T, ~170 G available; no cap fired.

## 2. Re-verified decoded facts (from the actual disassembly)

`emit_x86` decodes the **trimmed** code constant (it drops the four-byte
`endbr64` and re-bases by −4, `define_trimmed = TRIM_LIST(4,0)`). So every
**emitter offset = object address − 4**. This reconciles the brief's object
addresses with the plan:

| fact | object addr | trimmed (plan) |
|---|---|---|
| `sbb rax,rax` (first mask) | `0x52` | `0x4e` |
| `sbb rax,rax` (second mask) | `0x9e` | `0x9a` |
| `neg rax` (first) | `0x66` | `0x62` |
| `neg rax` (second) | `0xa6` | `0xa2` |
| `ret` / exit (first) | `0x69` | `0x65` |
| `ret` / exit (second) | `0xa9` | `0xa5` |

The live decode (capped `emit_x86`, verbatim):

```
ROUTE_REASON reason=variable-arith form=sub phases=6 direction=down counter=RDI head=0x56 test=0x9d ret=0xa5
ROUTE_REASON reason=principal-loop principal=5 head=0x56 tail=0xa0 test=0x9d counter=RDI direction=down carry=RAX:neg(["RAX"]) nested=[5:-;5:-;5:RAX:sbb]
ROUTE_REASON reason=phase-detail idx=0 head=0x24 tail=0x36 test=0x36 counter=R8 dir=down loads=2
ROUTE_REASON reason=phase-detail idx=1 head=0x3a tail=0x4c test=0x4c counter=RDX dir=down loads=1
ROUTE_REASON reason=phase-detail idx=2 head=0x56 tail=0x60 test=0x60 counter=RDI dir=down loads=0
ROUTE_REASON reason=phase-detail idx=3 head=0x71 tail=0x83 test=0x83 counter=RDX dir=down loads=2
ROUTE_REASON reason=phase-detail idx=4 head=0x85 tail=0x98 test=0x98 counter=R8 dir=down loads=1
ROUTE_REASON reason=phase-detail idx=5 head=0x56 tail=0xa0 test=0x9d counter=RDI dir=down loads=2
ROUTE_REASON reason=multitail-exits form=sub stated=0x65,0xa5 decoded=0x65,0xa5
```

**Corrections to the task summary** (each re-derived above):

1. The **fill loop is `0x56..0x60`** (3-instruction body: `mov [rsi+r10*8],rax;
   inc r10; dec rdi; jne`), not `0x56..0xa0`. The plan's principal phase 5 has
   `tail=0xa0` because the shared fill has **two** back edges: `jne 0x56` at
   `0x60` (x-longer) and `jne 0x56` at `0xa0` (y-longer). The `0xa0` is the second
   back edge, not part of the fill body.
2. The borrow is `0` or `-1` (`sbb rax,rax`), turned into `0/1` by `neg rax`; the
   live fill writes the mask, so a surviving borrow fills limbs with `B - 1`
   (`B = 2^64`). The return value is the negated mask.
3. There are indeed **six phases** and **two exits** (`0x65`, `0xa5`), both
   `ret`; the statement's exit set matches the decoded set exactly.

## 3. Encoding design and kernel lemma

`CarryEncoding` (in `proof_ir.rs`) gains a typed variant:

```rust
MaskThenNegate { width: usize }   // borrow = val(word_neg(read r s))
```

- `derive::carry_encoding(arch, subtracts, register, writer)` returns it when the
  writer is a `self_carry_materialisation` step (`sbb r,r`), derived from the
  decoded instruction, and `WordValue` for any other word. It is **not** the
  value `1`; rendering it as `val(read r s)` would be wrong.
- The sub renderer requires the derived encoding to be `MaskThenNegate` and
  refuses otherwise (`REFUSED by structure: the x86 sub borrow is not a
  mask-then-negate`).
- Tests: `derive::carry_encoding_tests::x86_sbb_self_materialisation_is_a_mask_not_a_value`,
  `proof_ir::tests::carry_encoding_renders_one_term_per_variant`, plus the
  unchanged `carry_encoding_is_derived_from_the_decoded_form_and_register_role`.

Kernel lemmas added to `tools/single_limb_check.ml` (both `hyps=0`):

```
SINGLE_LIMB_SUB_MASK         !c. val(word_neg (word(bitval c))) = (2 EXP 64 - 1) * bitval c
SINGLE_LIMB_SUB_MASK_NEGATE  !c. val(word_neg(word_neg(word(bitval c)))) = bitval c
SINGLE_LIMB_SUB_MASK hyps=0
SINGLE_LIMB_SUB_MASK_NEGATE hyps=0
===SINGLE_LIMB_OK===
```

(`check_axioms ()` also passes; no new axiom.)

## 4. Phase handling and the shared fill

`arith_close_x86_sub` recovers the **five real loops** from the plan rather than
requiring five phases:

- `fill` = the unique `source_loads == 0` loop (`counter = RDI`);
- `main_a` = `loads == 2 & counter == R8` (`xmainloop`);
- `tail_a` = `loads == 1 & counter == RDX` (`xtoploop`, a only);
- `main_b` = `loads == 2 & counter == RDX` (`ymainloop`);
- `tail_b` = `loads == 1 & counter == R8` (`ytoploop`, b only).

It accepts the six-phase plan only if `plan.phases.len() == 6` and the principal
phase is the merged fill (`head == fill.head_step`, `counter == RDI`); otherwise
it refuses. The two branch arms enter the **same** fill loop: the x arm after
`p - m` limbs (`base = m`), the y arm after `p - n` (`base = n`). The fill
invariant keeps `read RAX = word_neg(word(bitval carryout))` and the surviving
borrow is written as `B - 1` via the mask, not zero-fill. The two exits are taken
from `plan.exits` and rendered as the `pc + 0x65` / `pc + 0xa5` disjunction.

## 5. Evaluator protocol (unmodified s2n-bignum-bench), fresh dir `.bench/xcii97/wd`

```
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii97/wd \
    --name x86.bignum_sub.BIGNUM_SUB_CORRECT
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit_x86 \
    --task x86.bignum_sub.BIGNUM_SUB_CORRECT --mode answer \
    --out ../../.bench/xcii97/wd/x86.bignum_sub.BIGNUM_SUB_CORRECT/answer.txt
ROUTE_REASON reason=arith-close-sub form=sub arch=x86 body=plan-derived phases=6 fill=0x56..0x60 mask=RAX exits=0x65,0xa5
ROUTE_REASON reason=arith-close form=sub arch=x86 body=plan-derived phases=6 fill_merged=true branch=a|b shared=arith_close_x86_sub
wrote …/answer.txt mode=answer task=x86.bignum_sub.BIGNUM_SUB_CORRECT entry=0 last=33 neg=false accumulate=[] bytes=376452
$ ../../tools/cap.sh --timeout 300 4G -- python3 combine-answer-and-setup.py ../../.bench/xcii97/wd 1
x86.bignum_sub.BIGNUM_SUB_CORRECT: syntactic check PASSED
eval-20261205_010036
$ ../../tools/cap.sh --timeout 3000 4G -- bash run-answers.sh eval-20261205_010036 1
cap.sh: group=420710 rc=0 sampled_group_peak_rss_kb=1092840 max_process_vmhwm_kb=1005252
```

Judge file `eval-20261205_010036/x86.bignum_sub.BIGNUM_SUB_CORRECT.judge.txt`:

```
OK
```

`eval-20261205_010036/ml_files_x86_bignum_sub.run.outlog` (last line):

```
PROFILE x86.bignum_sub.BIGNUM_SUB_CORRECT 2.880 OK
```

### Determinism and identity

Two independent emissions are byte-identical:

```
$ cmp -s answer.txt /tmp/sub_det2.txt && echo byte-identical
byte-identical
```

Answer size **376452 bytes**; SHA-256
`674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355`.

The judge writes `OK` only when `axioms_before = axioms_after`; the candidate
tactic does not use `CHEAT_TAC`, a `*_CORE_CORRECT` premise, or `new_axiom`.

## 6. Non-regression — the three anchors are unchanged

Re-emitted from the cleaned tree with the same binaries:

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm.bignum_add  (376129 bytes)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm.bignum_sub  (376644 bytes)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86.bignum_add  (372319 bytes)
```

These are the recorded XCII.88 / XCII.95 anchors. The addition renderer's emitted
bytes are unchanged even though its preamble body was extracted into the shared
`x86_arith_preamble` helper (the helper reproduces the exact format string).

## 7. Added-line figure and shared-vs-specific split

- `src/tools/emit.rs`: **805 insertions / 53 deletions** (`git diff --patience
  --numstat`; Myers shows 904/152). The 53 deletions are the addition preamble
  `format!` replaced by the shared call.
- `src/tools/proof_ir.rs`: 33 / 14 (`MaskThenNegate`, rendering, test).
- `src/tools/derive.rs`: 5 / 4 (encoding derives the mask).
- `tools/single_limb_check.ml`: 27 / 0 (two kernel lemmas).

**Shared:** `x86_arith_preamble` (the generalise/ABI/postcondition-reduction/
clamp block, used verbatim by both closes), `generalise_short`, `hol_reg`,
`first_dest`, `branch_target_index`, `is_switch`, `is_unconditional`,
`step_index_at`, `after_loop_landing`, and the `ACCUMULATE_SBB*` arithmetic
lemmas.

**x86-sub specific:** the branch/fill body — the merged six-phase plan, the two
mask materialisations (`MaskThenNegate`), the shared mask-fill loop with `B - 1`
padding, and the two-exit disjunction. This is **~690 lines** of tactic body.
**The honest one-sentence reason the < 300 target is missed:** the subtraction
body is structurally distinct from addition (a single fill loop that both arms
enter, writing the live borrow mask, versus addition's per-branch zero-fill pad),
so it cannot be expressed as a parameter of the addition body without changing
the addition's byte-identical anchor, and it is reported rather than compressed.

## 8. Gates (actual)

`cargo clippy --offline --all-targets -- -D warnings`:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.06s
cap.sh: group=423082 rc=0 …
```

`cargo test --offline` (all suites `ok`, 0 failed; tail):

```
test result: ok. 26 passed; 0 failed; ...
test result: ok. 15 passed; 0 failed; ...
test result: ok. 7 passed; 0 failed; ...
test result: ok. 2 passed; 0 failed; ...
test result: ok. 4 passed; 0 failed; 1 ignored; ...
```

The new encoding tests:

```
test tools::derive::carry_encoding_tests::x86_sbb_self_materialisation_is_a_mask_not_a_value ... ok
test tools::proof_ir::tests::carry_encoding_renders_one_term_per_variant ... ok
test result: ok. 6 passed; 0 failed; ...
```

Kernel lemmas (`tools/single_limb_check.ml`, HOL build capped 12 G): all 16
theorems `hyps=0`, `===SINGLE_LIMB_OK===`.

## 9. What did not close / caveats

- The **Windows ABI subtraction variant** is untouched (T9.3.2). Only the
  non-Windows `x86.bignum_sub.BIGNUM_SUB_CORRECT` is closed.
- **T9.3.1 stays `[~]`** under its "on the shared IR" wording: the sub close
  shares the preamble and the plan/derivation layer, but its tactic body is an
  x86-specific sibling renderer, exactly as the addition body is. The extraction
  of add/sub into a single generic IR renderer (T9.2) is not done here.
- The line target is exceeded (§7).
- The fallback `lower_arith_close` obligation path is no longer reached for x86
  sub: `arith_close_x86_sub` either emits the close or refuses a plan that is not
  the six-phase merged-fill shape. The obligation diagnostics for sub therefore
  live in the renderer's shape checks, not in `lower_arith_close`.

## 10. Files touched

- `src/tools/emit.rs` — shared `x86_arith_preamble`, new `arith_close_x86_sub`,
  x86-sub routing; `arith_close_x86` (addition) output unchanged.
- `src/tools/proof_ir.rs` — `CarryEncoding::MaskThenNegate` + rendering + test.
- `src/tools/derive.rs` — mask encoding derived from the decoded writer.
- `tools/single_limb_check.ml` — `SINGLE_LIMB_SUB_MASK`, `SINGLE_LIMB_SUB_MASK_NEGATE`.
- `research/receipts/xcii97-x86-sub-close.md` (this file).
- `TODO.md` — `T9.3.1`, `T10.1.6`.
- `CHANGELOG.md` `[Unreleased]`.

No change to `research/axis-a/coverage.csv` (the ledger), `REPORT.md`,
`.bench/s2n-bignum-bench/**`, problem statements, objects, README or tags.
