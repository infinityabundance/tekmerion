# XCII.490 — two-operand address sequence for `OuterIndexRelation::derive`

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging` at `b95823b` (`T11.89.3: lower lea as a flag-preserving
  address add`). No branch created or switched; nothing committed, pushed, or tagged.
- **Task:** T11.89.23 (P0). The `lea` lowering (XCII.489) is in place; the 38
  `lea`-containing instruction-substitution variants still refused at
  `IndexTracker::apply_setup` / `OuterIndexRelation::derive`.
- **Result in one line:** the Intel two-operand address computation
  `mov dst,index; add dst,dst …; add dst,base; add dst,disp` is now recognised
  structurally as the counterpart of the `lea` branch. The generated-query
  substitution sweep goes from **12/50 emitted** to **50/50 emitted**, the 12
  previous answers are **byte-identical**, and the end-to-end derivation sees the
  two inner operand loads. The three sampled newly-emitted variants **do not yet
  close in the kernel**: each reaches the kernel and dies in the generated proof
  script with a single typechecking tactic exception (details in §5), which is a
  downstream operand-role gap, not an emission or arithmetic failure. No checked
  verdict is claimed.

---

## 0. Resource record

`free -g` immediately before the batch (the emitter rebuild, the sweeps, and the
three sequential kernel runs):

```
               total        used        free      shared  buff/cache   available
Mem:             125          40          72           0          13          84
Swap:            125          64          60
```

Available `84 GiB ≥ 3 × 3 GiB = 9 GiB`; the 3 G gate held for every HOL run. Disk:
`/dev/nvme1n1p1 1.3T 1.2T 82G 94% /mnt/1tb_kingston` (`82 G ≥ 3 G`). Every
allocating command ran through `tools/cap.sh`; the HOL runs used `3 G`, one at a
time, `--timeout 2400`. `.bench/` is git-ignored.

---

## 1. Defect and rule

### 1.1 The defect

`IndexTracker::apply_setup` in `src/tools/arith_derive/eliminate.rs` accepted the
three-operand ARM `add` and the single-instruction x86 `lea`, but the two-operand
`add` fell to `clobber(operands.first())`. The substitution operator replaces

```
lea x,[rcx+8*a]      lea y,[r9+8*d-8]
```

with

```
mov r12,rax          mov r11,rdx
add r12,r12          add r11,r11
add r12,r12          add r11,r11
add r12,r12          add r11,r11
add r12,rcx          add r11,r9
                     add r11,-8          # decoded as 0xfffffffffffffff8
```

so `apply_setup` dropped `r12`/`r11` from `pointers`, the inner-body scan found no
operand loads, and `derive` refused with
`expected two inner operand loads, decoded 0`.

### 1.2 The rule (structural; no task, routine, or register name)

A new `AddressBuild` state per destination is threaded through `apply_setup`:

- `mov dst, src` (general register, `src != dst`) starts a build with the source
  limb expression **frozen at that instruction** (`index_of(src)`), exactly where
  the equivalent `lea` would read it; `mov dst, imm` starts a build from a constant.
- An in-place two-operand `add dst, x` is folded into an active build:
  - `x == dst` (`add dst,dst`) doubles the value (`doublings += 1`, constant `*= 2`);
  - a different register sets the **base** (the first non-destination register add);
  - an immediate adds to the byte displacement (`x86_immediate(...) as i64`, so the
    decoded `0xfffffffffffffff8` is `-8`).
- The build is published as a pointer only when it reaches the same affine shape the
  `lea` branch accepts: base + index·8 + whole-limb displacement, i.e.
  `doublings == 3` (scale 8) with `constant % 8 == 0`. The offset is the frozen
  `index_of(index)` plus `constant / 8`, so the result is **identical** to the
  `lea` branch's `(base, offset)` entry.
- `mov dst,src; add dst,imm` is recognised as `base = src`, `displacement = imm`
  (whole-limb only). A sub-limb displacement is not published.

Conservative refusals are kept and extended:

- a second base register (`base` already set) drops the build;
- a doubling after the base drops the build;
- an `add` operand that is neither a register nor an immediate drops the build;
- any other instruction that writes the destination (`sub`, `csel`, `xor`, `cmovc`,
  unknown mnemonics, …) drops the build via `clobber`;
- an intermediate non-representable state removes any stale pointer/index for the
  destination, so a partial chain never leaks a guessed address.

The end-to-end counterpart (`the_two_operand_substitution_object_derives_the_diagonal_if_the_bench_is_present`)
runs `OuterIndexRelation::derive` on the real substituted object and recovers the
same `r10 - 1` diagonal as the `lea` form.

### 1.3 Files changed

Only one source file:

- `src/tools/arith_derive/eliminate.rs` — `AddressBuild`, the `builds` field of
  `IndexTracker`, `start_build_register`, `start_build_immediate`,
  `apply_build_add`, `resolve_build_pointer`, `pointer_of`, `clear_derived`, and
  the `mov` / `add` / `sub` / `lea` / `lsl` / `clobber` arms of `apply_setup`.
  Unit tests were added in the file's `mod tests`.

No other file was edited. `pass_close.rs`, `README.md`, `CHANGELOG.md`,
`TODO.md`, `research/experiments/xcii464/manifest.json`, and every evidence/frozen
table are untouched.

---

## 2. Tests

New tests in `src/tools/arith_derive/eliminate.rs` (`mod tests`):

| test | what it asserts |
| --- | --- |
| `the_two_operand_address_sequence_builds_the_same_lea_pointer` | the exact substitution sequence yields `r12 → (rcx, rax)` and `r11 → (r9, r10 - rbx - 1)`, identical to `lea x,[rcx+8*a]` / `lea y,[r9+8*d-8]` |
| `a_mov_prefix_and_an_immediate_add_are_recognised` | `mov dst,src; add dst,0x10` → `(src, 2 limbs)`; `add dst,0x4` keeps the refusal |
| `an_intervening_write_breaks_the_two_operand_chain` | an intervening `cmovc dst,…` breaks the chain (no pointer); a second base register is also refused |
| `the_two_operand_substitution_object_derives_the_diagonal_if_the_bench_is_present` | end-to-end: the real `.bench/xcii464/obj/instruction_substitution_000.o` derives `sum = r10 - 1` (skips cleanly if `.bench` is absent) |

Commands and verbatim results (from the final tree):

```
tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 877 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
cap.sh: group=3710164 rc=0 sampled_group_peak_rss_kb=2536676 max_process_vmhwm_kb=2579400

tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 170 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.25s
cap.sh: group=3711647 rc=0 sampled_group_peak_rss_kb=6679192 max_process_vmhwm_kb=949048

tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 14.34s
cap.sh: group=3694491 rc=0 sampled_group_peak_rss_kb=3150792 max_process_vmhwm_kb=1184872
```

---

## 3. Sweep reproduction

The emitter was rebuilt from the changed source, then the **generated-query arm**
was re-run over the frozen inputs recorded in the committed manifest
(`research/experiments/xcii464/manifest.json`): for each variant the recorded
`object` and `generated_query` paths were fed to
`target/debug/emit_x86 --mode answer`. The object/query/manifest were **not**
regenerated and the manifest was **not** rewritten; the driver lives under
`.bench/xcii490/` (git-ignored).

```
tools/cap.sh 8G -- cargo build --offline --bin emit_x86
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.03s
cap.sh: group=3689424 rc=0 sampled_group_peak_rss_kb=1147420 max_process_vmhwm_kb=1121568

python3 .bench/xcii490/run_sweep.py
assembled=50 emitted=50 refused=0 classes={}
emitted indices: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49]
previous_emitted=12 preserved=12 mismatch=[]
```

| arm | before (HEAD `b95823b`) | after (this change) |
| --- | --- | --- |
| generated-query, emitted | **12/50** | **50/50** |
| generated-query, refused | 38 (`outer-composition-refused`) | **0** |

The 38 previously refusing variants all contained at least one `lea_to_movadd`
site; the 12 that emitted were xor-only. All 38 now emit; **no** previously
emitted answer changed.

---

## 4. Digests

### 4.1 The 12 existing answers — byte-identical

`preserved=12 mismatch=[]`; every digest equals the baseline recorded in
`manifest.json`.

| index | bytes | sha256 |
| --- | --- | --- |
| 06 | 169234 | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` |
| 07 | 168962 | `5a89e25575e8ce3302c6565fe8d1f0284bdedb734e7a8d485ed151b9c4f9976b` |
| 08 | 169234 | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` |
| 13 | 169234 | `f6bf4331d78caf89c63a21915c50d80fba21ae5cfb78fd42d54d347728fbe0c9` |
| 15 | 169234 | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` |
| 21 | 168905 | `a3ce9cdebb120d1402c408eddf67a838bacc09aec1c463de8667ed594787a0cf` |
| 29 | 169234 | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` |
| 30 | 168962 | `4d4f39df332a7bddab40cd82827078ac02a95972e15e8c0914444ce7eedbcd6e` |
| 31 | 169234 | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` |
| 34 | 168905 | `6c96d0916664216b66b57232a846d78d595ca959c538b293a83f0c7a90037508` |
| 36 | 169234 | `f0d3797054e9303f4c14e21df2cf409b16011bc169988319686437b08b786c91` |
| 43 | 168962 | `4d4f39df332a7bddab40cd82827078ac02a95972e15e8c0914444ce7eedbcd6e` |

### 4.2 The 38 newly emitted answers

Each was written to `.bench/xcii490/answer/NNN.answer`.

| index | bytes | sha256 |
| --- | --- | --- |
| 00 | 170671 | `1c4765bd2c7bd5e58ebc13caa78a70c2413c67b0fc0d54f64aa283423232e379` |
| 01 | 170671 | `1c4765bd2c7bd5e58ebc13caa78a70c2413c67b0fc0d54f64aa283423232e379` |
| 02 | 170671 | `5918d8eaeb7716ad074756fb46093c94d185ca3850613de491673a7830f3a390` |
| 03 | 169740 | `524b758fa1e6ab75bf375eff865842fde267a7cc3ac2f0f12b9fcf28b1c99702` |
| 04 | 169558 | `13679b582cc2a0789d65c8e7cc81a07de368f8bc72bf80d8172a3c39a6663dff` |
| 05 | 169683 | `98d8344341932885345699ce42baa3c0c31a845f75fc0ccd495f19adab5fd562` |
| 09 | 170671 | `6d6ec2c40e9b337390832f089f950cffe7937fa36561e9ded7e25f64ca61d497` |
| 10 | 170671 | `5918d8eaeb7716ad074756fb46093c94d185ca3850613de491673a7830f3a390` |
| 11 | 170671 | `6d6ec2c40e9b337390832f089f950cffe7937fa36561e9ded7e25f64ca61d497` |
| 12 | 169740 | `95b076bb659fd09a41e33ce86db930e2877ef027f2ef6e77d25ac1d0e68db45a` |
| 14 | 169615 | `84a714c606a7e12988b28ba6b2b24221d7007dad41a293921341ff74a6c4f95a` |
| 16 | 169615 | `ea0929e798a802574edf5726ade9862a56cbce71a0d5b467fc951d7d1e505748` |
| 17 | 169740 | `b9f1e28aade857edb35e08a0f4d05fcb5bee2d61ed8faa498de27c55b32a65df` |
| 18 | 169740 | `95b076bb659fd09a41e33ce86db930e2877ef027f2ef6e77d25ac1d0e68db45a` |
| 19 | 169740 | `95b076bb659fd09a41e33ce86db930e2877ef027f2ef6e77d25ac1d0e68db45a` |
| 20 | 169683 | `cb682fbeaa681162d046e7b78a290118d83da8d3649950d0755e98438153d991` |
| 22 | 169740 | `81d8e23d289be735b86de9941abed5a8c8b499aa760f8e77866fe0c8462d5abc` |
| 23 | 169740 | `ec8292a48bfd4d9a00b5a36fb84656e146b56e992ea803cf887b87fa1885bad4` |
| 24 | 170671 | `1c4765bd2c7bd5e58ebc13caa78a70c2413c67b0fc0d54f64aa283423232e379` |
| 25 | 169683 | `116849896b6a50109c76297becff090df6d4195f4eb0442e901b5a68284602e2` |
| 26 | 169558 | `85eeb05e872d9150d1e4680dc5284b99d9a6f02db4c75d001ddc865024321151` |
| 27 | 170614 | `26f79a4cd45315e672c49eb4c213e81bbd69cfdb28eceb103dd0b0eb0b0141a0` |
| 28 | 169740 | `971e48d17a5722ae5c7cb2e16f5ec8f9c1e93372a7ee05f146632dec7c2d6f39` |
| 32 | 169558 | `0d442da3b3845986a9ee4fe95fad940bde35b221c888a4943b4ec374313e4778` |
| 33 | 169683 | `272d0b7525a5420d44c58d6d0faa1c7300fa017a138d1d62791d219174f6a18d` |
| 35 | 169740 | `b9f1e28aade857edb35e08a0f4d05fcb5bee2d61ed8faa498de27c55b32a65df` |
| 37 | 169740 | `a14d78e7729d8c1c66b917f19a7720d9d26c3dcb7eed7031cd048b5f0625357e` |
| 38 | 169683 | `73e512df44ed449d7ac37f53505b8de6f4eb538a682e2acf0f90de2abefcb152` |
| 39 | 169558 | `7021a364b3022dee3b9d45c7c198488f2d22bcceb5845f3cb1850106574ed462` |
| 40 | 170614 | `62a4a96e07376cc6d42c81e18c7bf8ae87f3139f20feeecef6341079a227c2a0` |
| 41 | 169615 | `166796d5f71e4afbdc762f029b03e0f25dc6cdd9a6f6132697504d7be4baf2f9` |
| 42 | 170671 | `94a0ca6df43347c59ef15a7b73a4a232eca75ce84605b743bf6b36e673ec6977` |
| 44 | 169615 | `761a91234f9ca9993b5accee4252202a78f4667a0394981d649748f3a01acd12` |
| 45 | 169615 | `84a714c606a7e12988b28ba6b2b24221d7007dad41a293921341ff74a6c4f95a` |
| 46 | 169615 | `761a91234f9ca9993b5accee4252202a78f4667a0394981d649748f3a01acd12` |
| 47 | 169615 | `a79e3151d1019a7628e932670995638614b811fb9917fec5c15ca8ba55f9b303` |
| 48 | 169615 | `166796d5f71e4afbdc762f029b03e0f25dc6cdd9a6f6132697504d7be4baf2f9` |
| 49 | 170614 | `e359747a5a63fcd16cf0eba8d553f21fb45213700368f95b87331a25ab958ce4` |

---

## 5. Kernel checks (three newly emitted variants, sequential, 3 G)

Command shape (XCII.474 §10.4, `register_permutation` → `instruction_substitution`;
fresh workdir per run, kernel standard output is from the sealed transcript):

```
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/instruction_substitution_NNN.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_instruction_substitution_NNN.o \
    --answer .bench/xcii490/answer/NNN.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii490/sealed_NNN
```

Selected to cover both lea shapes: `000` (both leas, incl. the `-8` displacement),
`004` (`x`: `[rcx+8*a]`, disp 0), `003` (`y`: `[r9+8*d-8]`, disp −8). Runs were
sequential; no two HOL processes overlapped.

| # | object sha256 | query sha256 | answer sha256 | kernel peak (KB) | kernel rc | adjudicator |
| --- | --- | --- | --- | --- | --- | --- |
| 000 | `854848715f36b2ca6c599b3b8b873cd19564c9113a12d89f18fc6e38de770d53` | `ec06648d3869a9d40cd8507675de2bfff286d900ecc0eb8f314ccf840aeaa08b` | `1c4765bd2c7bd5e58ebc13caa78a70c2413c67b0fc0d54f64aa283423232e379` | 308584 | 0 | TacticException (rc=5) |
| 004 | `948be44805936ecb8102744cc89561ddda184e3d96486fbd3b2603b427f121ca` | `8f9a796cd43f09194a605ad98b520a8bf5aa57563af1f2c32a472725b1c22b12` | `13679b582cc2a0789d65c8e7cc81a07de368f8bc72bf80d8172a3c39a6663dff` | 309100 | 0 | TacticException (rc=5) |
| 003 | `78f6035ef6e849a6f080cdde0211ec2b514e1caea379d895d8cdd6f6d9cef108` | `14ddb24feffd823124bc10df855b751e266e81f502163ab94b69882eeb31debc` | `524b758fa1e6ab75bf375eff865842fde267a7cc3ac2f0f12b9fcf28b1c99702` | 308668 | 0 | TacticException (rc=5) |

### 5.1 Verdict — exact tactic residual (all three runs)

The kernel compiled and ran each captured proof (`kernel rc=0`); the generated
script then raised the **same** exception at the same transcript line (22069 in
each):

```
ANSWER_EXCEPTION: Failure("typechecking error (initial type assignment): rax has type gpr, it cannot be used with type _->num")
===TACTIC EXCEPTION===
Failure("typechecking error (initial type assignment): rax has type gpr, it cannot be used with type _->num")
===RESIDUAL===
1 subgoal (1 total)

`forall p m n z x y a b c pc.
     ALL (nonoverlapping (z,8 * val p))
     [word pc,184; x,8 * val m; y,8 * val n]
     ==> ensures x86
         (\s.
              bytes_loaded s (word pc) (BUTLAST bignum_madd_tmc) /\
              read RIP s = word (pc + 10) /\
              C_ARGUMENTS [p; z; m; x; n; y] s /\
              bignum_from_memory (x,val m) s = a /\
              bignum_from_memory (y,val n) s = b /\
              bignum_from_memory (z,val p) s = c)
         (\s. … the unchanged top-level `ensures` postcondition …)
         (MAYCHANGE [RIP; R10; R11; R12; R13; R14; R15; RAX; RBP; RBX; RDI; RDX; RSI] ,,
          MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events] ,,
          MAYCHANGE [memory :> bignum (z,val p)])`
===END===
```

There is **no** `===CLOSED===`, no `status=checked`, and no `hyp/frees/mask` line:
the proof does not reach the kernel. The residual is the undischarged top-level
`ensures` (1 subgoal), so the exception, not a narrowed residual, is the outcome.

### 5.2 Root cause of the kernel exception (the exact missing piece)

The emitted answer itself shows the gap. The `lea` (xor-only) answer names the
product operands mathematically:

```
(bigdigit b ((r101 - (((r101 + 1) - n) + k1))) * bigdigit a ((((r101 + 1) - n) + k1)))
```

whereas the substituted answer names them by the raw decoded spelling:

```
(rax k1 * qword ptr [r12] k1)
```

The invariant's operand arrays are assigned by
`src/tools/arith_derive/positional.rs::x86_inner_operand_arrays`, which builds its
`pointer_array` map **only from `lea reg,[array + …]` in the outer→inner setup**
(lines 1541–1558). The substituted `mov dst,index; add dst,dst…; add dst,base`
builds the same pointer in `IndexTracker`, but `x86_inner_operand_arrays` does not
see a `lea`, returns `None`, and the emitter falls back to the raw tokens `rax`
and `qword ptr [r12]`. The quoted script then applies `rax` (a `gpr` variable) as
a function, which is the reported typechecking error.

That function lives in `positional.rs`, which is **outside this task's allowed
file set** (`eliminate.rs`, `lift.rs`/`sequential.rs`/`sum.rs`, the tests file, the
receipt, `.bench/**`). It is a downstream emitter/lifter operand-role gap, not the
`IndexTracker` rule: the derivation (item 2 of the brief) already succeeds and the
rule is sound. Completing the kernel close needs `x86_inner_operand_arrays` to
recognise the same two-operand address sequence (or to consume the pointer map the
tracker already derives) and map the product operand registers to `bigdigit a/b`.
This is recorded here as the precise remaining piece; no partial guess was made and
`positional.rs` was not edited.

---

## 6. Boundary and honest interpretation

- **What changed:** a structural semantic normalisation inside the `madd` family —
  the two-operand Intel address computation is now recognised as the counterpart of
  the `lea` branch for outer-index derivation. No task, routine, register, or
  variant is special-cased.
- **Emission, not proof:** the 38 new answers are **emitted only**. Emission is not
  checking. Three sampled variants reach the kernel and **do not close**
  (§5); the typechecking exception is schedule/operand-naming-dependent script
  generation, not arithmetic.
- **Coverage unchanged:** this is a mutation-variant robustness result. It does not
  change the 256/898 coverage claim (212 generated + 44 transplanted) and is not
  independent synthesis.
- **The 12 previous answers are byte-identical** (§4.1); the change is additive on
  the 38 previously refusing variants.
- **No claim without a checked verdict.** No `===CLOSED===`/`status=checked` was
  observed for any newly emitted variant, so none is claimed.

---

## 7. Reproduction summary

```
tools/cap.sh 8G -- cargo build --offline --bin emit_x86
python3 .bench/xcii490/run_sweep.py     # writes .bench/xcii490/answer/
tools/cap.sh 8G -- cargo test --offline --lib
tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
# kernel (one at a time): the sealed_capture.sh command in §5, NNN ∈ {000, 004, 003}
```

`git status --short` at the end of the task:

```
 M src/tools/arith_derive/eliminate.rs
```

Only `src/tools/arith_derive/eliminate.rs` is modified; this receipt is a new
untracked file; everything else is under git-ignored `.bench/`. Nothing was
committed or pushed.
