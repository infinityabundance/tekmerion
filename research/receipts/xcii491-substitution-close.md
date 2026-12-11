# XCII.491 — the substituted pointer maps the product operands (T11.89.24)

Date: 2026-12-11. Branch: `staging` (HEAD `677acf3`, `T11.89.23: recognise the
two-operand address build`). Scope: **shared address recognition + emission-level
sweep + four sequential kernel checks**. `pass_close.rs`, README, CHANGELOG,
`TODO.md` and the frozen/evidence tables are unchanged. No commit and no push.

## 0. Resource record

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          38          73           0          14          86
Swap:            125          67          57

$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T   81G  94% /mnt/1tb_kingston
```

86 GiB available before the first kernel run (≥ 3× the 3 G cap, rule 7a); no run
was blocked by memory. All HOL runs were sequential, one process at a time,
through `tools/cap.sh --timeout 2400 3G --`.

`emit_x86` built from this tree and used by the sweep:

```
69a650356c0b40a79e7e988be953455dd26f0c1cf88df7428c9a5231fde7dfbd  target/debug/emit_x86
```

## 1. Defect and fix

### 1.1 The defect (XCII.490 §5.2)

The 38 substitution variants emitted, but their top-level invariant named the
product operands by the raw decoded spelling:

```
(\k1. (rax k1 * qword ptr [r12] k1))
```

The generated script then applied `rax` (a `gpr` variable) as a function:

```
Failure("typechecking error (initial type assignment): rax has type gpr, it cannot be used with type _->num")
```

`positional.rs::x86_inner_operand_arrays` built its `pointer_array` map **only**
from `lea reg,[array + …]`. A substituted pointer (`mov`/`add`) produced no
entry, so the helper returned `None` and `emit.rs` fell back to raw tokens.

### 1.2 The shared recogniser

The two-operand address grammar already lives in `eliminate.rs::IndexTracker`
(the `AddressBuild` state machine used by `OuterIndexRelation::derive`). Rather
than duplicate it, a `pub(crate)` helper exposes the pointer map the tracker
computes:

```rust
pub(crate) fn x86_setup_pointers<'a, I>(
    setup: I,
    array_bases: &BTreeSet<String>,
) -> BTreeMap<String, String>
where
    I: IntoIterator<Item = &'a Step>,
{
    let mut tracker = IndexTracker::default();
    for step in setup {
        tracker.apply_setup(step);
    }
    tracker
        .pointers
        .into_iter()
        .filter_map(|(pointer, (base, _offset))| {
            array_bases.contains(&base).then_some((pointer, base))
        })
        .collect()
}
```

`x86_inner_operand_arrays` now calls it over the same outer-head→inner-head
slice, with the decoded array tokens (`roles.arrays` keys) as the allow-list:

```rust
let array_bases: BTreeSet<String> = roles.arrays.keys().cloned().collect();
let pointer_array = x86_setup_pointers(
    steps
        .iter()
        .filter(|step| step.address >= outer_head && step.address < inner_head),
    &array_bases,
);
```

Consequences:

- **`lea` behaviour is unchanged.** `IndexTracker`'s `lea` branch publishes the
  same `(base, offset)` pointer the old loop inserted, and the base filter is the
  old `roles.arrays.contains_key(...)` test.
- **The substitution is recognised.** `mov dst,index; add dst,dst ×3; add
  dst,base; add dst,disp` reaches `resolve_build_pointer`, which accepts scale 8
  and a whole-limb displacement only — the same shapes the `lea` branch accepts.
- **The conservative refusal is kept.** A build the tracker cannot represent
  contributes no map entry; with fewer than two operand loads into two distinct
  arrays the helper still returns `None`. No task, routine or register name is
  special-cased.

### 1.3 Files changed (allowed set only)

```
 src/tools/arith_derive/eliminate.rs  |  35 +++++++++++
 src/tools/arith_derive/positional.rs |  42 ++++++--------
 tests/tools_arith_derive.rs          | 173 ++++++++++++++++++++++++++++++++++++++-----
 3 files changed, 213 insertions(+), 37 deletions(-)
```

Source digests on this tree:

```
41cf365231940007801b5f96ee876131d7ebb7d045c75637f31cf357fab81035  src/tools/arith_derive/eliminate.rs
00a1e915aec2102e6a618503f39707d29169a63a1e56e7ae2dd97130c7c9fb75  src/tools/arith_derive/positional.rs
27cbd00a8c59fdd56a0cd28c2c31aa0b18120a28c741df775966dde4e1830622  tests/tools_arith_derive.rs
```

`positional.rs` is edited only at `x86_inner_operand_arrays` (the old `lea` loop
is replaced by the helper call) and its doc comment; the load scan and
`x86_bracket_contents`/`x86_address_base` are unchanged. `eliminate.rs` gains
only the helper, after the `IndexTracker` implementation.

## 2. Before/after product-operand map (variant 000)

The test `the_substituted_pointer_maps_the_same_product_operands_as_lea`
transcribes the decoded 000 stream from

```
$ objdump -d -M intel --no-show-raw-insn \
    .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_instruction_substitution_000.o
```

(object sha256 `854848715f36b2ca6c599b3b8b873cd19564c9113a12d89f18fc6e38de770d53`;
outer head `0x32`, inner head `0x79`, inner test `0x92`). The substituted setup
is exactly:

```
57: mov r12,rax
5a: add r12,r12
5d: add r12,r12
60: add r12,r12
63: add r12,rcx
66: mov r11,rdx
69: add r11,r11
6c: add r11,r11
6f: add r11,r11
72: add r11,r9
75: add r11,0xfffffffffffffff8
79: mov rax,QWORD PTR [r11+rbx*8]
7d: mul QWORD PTR [r12]
```

| stage | `x86_inner_operand_arrays` (000) |
| --- | --- |
| before (XCII.490) | `None` — no `lea`, so no pointer map; emitted `(rax k1 * qword ptr [r12] k1)` |
| after (this change) | `Some([("rax", "r9"), ("qword ptr [r12]", "rcx")])` |

The two arrays are the decoded role tokens: `r9` is `y` (`source_value b`) and
`rcx` is `x` (`source_value a`), so the invariant now reads

```
(\k1. (bigdigit b ((r101 - (((r101 + 1) - n) + k1))) *
        bigdigit a ((((r101 + 1) - n) + k1))))
```

Corroboration in the emitted 000 answer:

```
$ grep -o 'qword ptr \[r12\] k' .bench/xcii491/before/000.answer | wc -l
3
$ grep -o 'qword ptr \[r12\] k' .bench/xcii490/answer/000.answer | wc -l
0
$ grep -o 'bigdigit a' <answer> | wc -l   # before → after
12 → 16
```

The `lea` form the substitution replaced yields the identical
operand→array vector (the test asserts both maps and compares their array
halves); only the decoded operand token spelling differs (lower-cased by the
helper).

## 3. Tests added

- `the_substituted_pointer_maps_the_same_product_operands_as_lea` — the decoded
  000 `mov`/`add` stream maps `rax→r9`, `qword ptr [r12]→rcx`, and the retained
  `lea` stream maps the same arrays.
- `a_non_affine_address_build_keeps_the_conservative_refusal` — replacing the
  `r12` build's final add with a memory-operand add, or dropping one doubling
  (scale 4), makes the helper return `None`.

## 4. Sweep counts and digest comparison

The XCII.490 answers were snapshotted to `.bench/xcii491/before/` before the
emitter was rebuilt. The emitter was rebuilt from the changed source and the
generated-query arm re-run over the frozen XCII.464 inputs:

```
$ tools/cap.sh 8G -- cargo build --offline --bin emit_x86
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.39s
cap.sh: group=3725846 rc=0 sampled_group_peak_rss_kb=2352900 max_process_vmhwm_kb=2415748

$ tools/cap.sh 8G -- python3 .bench/xcii490/run_sweep.py
assembled=50 emitted=50 refused=0 classes={}
emitted indices: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49]
...
previous_emitted=12 preserved=12 mismatch=[]
cap.sh: group=3726321 rc=0 sampled_group_peak_rss_kb=36284 max_process_vmhwm_kb=22380
```

- `emitted=50 refused=0`: coverage unchanged from XCII.490 (50/50).
- `preserved=12 mismatch=[]`: the 12 xor-only answers are byte-identical to the
  committed manifest baseline recorded in
  `research/experiments/xcii464/manifest.json`.
- Against the XCII.490 answer snapshot: **12 identical, 38 changed** — exactly
  the 12 xor-only (`006,007,008,013,015,021,029,030,031,034,036,043`) unchanged
  and the 38 lea-substitution variants changed.

The 38 changes are confined to the product-operand term. A unified diff of
`before/000.answer` vs `after/000.answer` has exactly **3 hunks**, at the three
places the invariant appears (top-level `ENSURES_WHILE_UP_TAC`, the
`ENSURES_WHILE_PADOWN_TAC` inner invariant, and the exit `SUBGOAL_THEN`); each
hunk replaces only the raw operand spelling with `bigdigit a`/`bigdigit b`.
Every other line is byte-identical. The digest change is therefore the intended
map change, not collateral.

| idx | before sha256 | after sha256 | bytes | changed |
|---|---|---|---|---|
| 000 | `1c4765bd2c7bd5e5…` | `bb70374ed2eba7a7…` | 170671→170890 | yes |
| 001 | `1c4765bd2c7bd5e5…` | `bb70374ed2eba7a7…` | 170671→170890 | yes |
| 002 | `5918d8eaeb7716ad…` | `2bc37f630db050a2…` | 170671→170890 | yes |
| 003 | `524b758fa1e6ab75…` | `1cb3d9e9366852d9…` | 169740→169959 | yes |
| 004 | `13679b582cc2a078…` | `bf664dcd5bf0aabf…` | 169558→169777 | yes |
| 005 | `98d8344341932885…` | `1a605c9437315044…` | 169683→169902 | yes |
| 006 | `d00e6156cac658af…` | `d00e6156cac658af…` | 169234→169234 | no |
| 007 | `5a89e25575e8ce33…` | `5a89e25575e8ce33…` | 168962→168962 | no |
| 008 | `d00e6156cac658af…` | `d00e6156cac658af…` | 169234→169234 | no |
| 009 | `6d6ec2c40e9b3373…` | `22fdb0f76550fc31…` | 170671→170890 | yes |
| 010 | `5918d8eaeb7716ad…` | `2bc37f630db050a2…` | 170671→170890 | yes |
| 011 | `6d6ec2c40e9b3373…` | `22fdb0f76550fc31…` | 170671→170890 | yes |
| 012 | `95b076bb659fd09a…` | `fe4254771f45f92b…` | 169740→169959 | yes |
| 013 | `f6bf4331d78caf89…` | `f6bf4331d78caf89…` | 169234→169234 | no |
| 014 | `84a714c606a7e129…` | `333be470e8d69ea7…` | 169615→169834 | yes |
| 015 | `d00e6156cac658af…` | `d00e6156cac658af…` | 169234→169234 | no |
| 016 | `ea0929e798a80257…` | `26be6d6dc045eabd…` | 169615→169834 | yes |
| 017 | `b9f1e28aade857ed…` | `06945a589b2839b9…` | 169740→169959 | yes |
| 018 | `95b076bb659fd09a…` | `fe4254771f45f92b…` | 169740→169959 | yes |
| 019 | `95b076bb659fd09a…` | `fe4254771f45f92b…` | 169740→169959 | yes |
| 020 | `cb682fbeaa681162…` | `bd8bf59779684e3e…` | 169683→169902 | yes |
| 021 | `a3ce9cdebb120d14…` | `a3ce9cdebb120d14…` | 168905→168905 | no |
| 022 | `81d8e23d289be735…` | `59a089153cf306f8…` | 169740→169959 | yes |
| 023 | `ec8292a48bfd4d9a…` | `978328441fc03dbc…` | 169740→169959 | yes |
| 024 | `1c4765bd2c7bd5e5…` | `bb70374ed2eba7a7…` | 170671→170890 | yes |
| 025 | `116849896b6a5010…` | `33c2fa724e9d2db3…` | 169683→169902 | yes |
| 026 | `85eeb05e872d9150…` | `ffefd361163683fa…` | 169558→169777 | yes |
| 027 | `26f79a4cd45315e6…` | `f6c784b903da7c0e…` | 170614→170833 | yes |
| 028 | `971e48d17a5722ae…` | `58d4b348dd4e4c3f…` | 169740→169959 | yes |
| 029 | `d00e6156cac658af…` | `d00e6156cac658af…` | 169234→169234 | no |
| 030 | `4d4f39df332a7bdd…` | `4d4f39df332a7bdd…` | 168962→168962 | no |
| 031 | `d00e6156cac658af…` | `d00e6156cac658af…` | 169234→169234 | no |
| 032 | `0d442da3b3845986…` | `50bd9692d22abfa8…` | 169558→169777 | yes |
| 033 | `272d0b7525a5420d…` | `7dbcc000ea390acc…` | 169683→169902 | yes |
| 034 | `6c96d0916664216b…` | `6c96d0916664216b…` | 168905→168905 | no |
| 035 | `b9f1e28aade857ed…` | `06945a589b2839b9…` | 169740→169959 | yes |
| 036 | `f0d3797054e9303f…` | `f0d3797054e9303f…` | 169234→169234 | no |
| 037 | `a14d78e7729d8c1c…` | `7b599c6286d30dfc…` | 169740→169959 | yes |
| 038 | `73e512df44ed449d…` | `1993a0b6a8b90b88…` | 169683→169902 | yes |
| 039 | `7021a364b3022dee…` | `33c4a5b3d93d0ef0…` | 169558→169777 | yes |
| 040 | `62a4a96e07376cc6…` | `b8d61a89a3b5d1f6…` | 170614→170833 | yes |
| 041 | `166796d5f71e4afb…` | `fa3f241a658e8464…` | 169615→169834 | yes |
| 042 | `94a0ca6df43347c5…` | `9278a3ab2e584d97…` | 170671→170890 | yes |
| 043 | `4d4f39df332a7bdd…` | `4d4f39df332a7bdd…` | 168962→168962 | no |
| 044 | `761a91234f9ca999…` | `fdeb32190d11768f…` | 169615→169834 | yes |
| 045 | `84a714c606a7e129…` | `333be470e8d69ea7…` | 169615→169834 | yes |
| 046 | `761a91234f9ca999…` | `fdeb32190d11768f…` | 169615→169834 | yes |
| 047 | `a79e3151d1019a76…` | `4984788aa992a831…` | 169615→169834 | yes |
| 048 | `166796d5f71e4afb…` | `fa3f241a658e8464…` | 169615→169834 | yes |
| 049 | `e359747a5a63fcd1…` | `d4db258436e9df1d…` | 170614→170833 | yes |

## 5. Kernel checks (three attempted variants + one baseline control)

Command shape (XCII.474 §10.4 / XCII.490 §5), fresh workdir per run, sequential:

```
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/instruction_substitution_NNN.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_instruction_substitution_NNN.o \
    --answer .bench/xcii490/answer/NNN.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii491/sealed_NNN
```

`000` (both leas), `004` (x pointer only), `003` (y pointer only) are the three
attempted in XCII.490. `006` is the extra baseline control: its answer is
**byte-identical** to both the pre-change XCII.490 answer and the committed
manifest baseline, so it measures the residual that exists without any operand
map change.

| # | object sha256 | answer sha256 | kernel peak (KB) | kernel rc | adjudicator | exception |
| --- | --- | --- | --- | --- | --- | --- |
| 000 | `8548487…` | `bb70374ed2eba7a76d0dad9903aa624f82f3be5d4485ce437e45ea4a3d83cb1b` | 268416 | 0 | rejected (rc=1) | `Failure("X_GEN_TAC: invalid variable")` |
| 004 | `948be44…` | `bf664dcd5bf0aabfc9a1c49bc38e317c6a9ffca963bfe4adf44e01a903848f2e` | 217068 | 0 | rejected (rc=1) | `Failure("dest_eq")` |
| 003 | `78f6035…` | `1cb3d9e9366852d971671efe52d5eb914a80bb64f43a542874f9f9f5b8f4757f` | 219888 | 0 | rejected (rc=1) | `Failure("X_GEN_TAC: invalid variable")` |
| 006 | `bd6cf67…` | `d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a` | 222688 | 0 | rejected (rc=1) | `Failure("X_GEN_TAC: invalid variable")` |

### 5.1 The typechecking error is gone

```
$ for v in 000 003 004 006; do grep -c "it cannot be used with type _->num" \
    .bench/xcii491/sealed_$v/verdict.transcript; done
0
0
0
0
```

No run reports `rax has type gpr`. The emitted product term typechecks; the
proof now reaches the next downstream tactic.

### 5.2 Smaller exact residual

- **`000`, `003`, `006`** stop at the same transcript block (`ANSWER_EXCEPTION`
  at line 22115, `===TACTIC EXCEPTION===` at 22116) with
  `Failure("X_GEN_TAC: invalid variable")`, after the exit simulation
  (`Stepping to state s7`). There is still no `===CLOSED===` and no
  `status=checked`; the residual is the undischarged top-level `ensures`.
- `006` is the decisive control: its proof text is **byte-identical** to the
  pre-change answer, so this failure is **pre-existing** and independent of the
  operand map. The map change moved `000`/`003` onto the same residual that the
  unchanged xor-only variant already had.
- **`004`** advances further and stops at transcript lines 22131–22132 with
  `Failure("dest_eq")`. It is a distinct, later, variant-specific tactic
  residual.

These are downstream tactic gaps in the generated `madd` close, not the operand
map: the fix requested here is complete and the failure it targeted is gone.
Chasing them is a separate change (and `pass_close.rs` was not touched).

## 6. Required test/clippy commands (verbatim tails)

```
$ tools/cap.sh --timeout 2400 8G -- cargo test --offline --lib
test result: ok. 877 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
cap.sh: group=3753975 rc=0 sampled_group_peak_rss_kb=3147348 max_process_vmhwm_kb=3261104

$ tools/cap.sh --timeout 2400 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 171 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.25s
cap.sh: group=3755501 rc=0 sampled_group_peak_rss_kb=27340 max_process_vmhwm_kb=27340

$ tools/cap.sh --timeout 2400 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.42s
cap.sh: group=3755954 rc=0 sampled_group_peak_rss_kb=2365720 max_process_vmhwm_kb=999728
```

The suite reports 171 passed; the two tests in §3 are the additions. No test was
weakened.

## 7. Boundary and honest interpretation

- **Semantic normalisation within the `madd` family.** The change makes the
  emitter's operand-role assignment consume the same structural address build
  (`lea` or the substitution's `mov`/`add`) that the outer-index derivation
  already recognises. It is not a new theorem and not a new proof.
- **Coverage is unchanged.** The instruction-substitution arm emits 50/50 before
  and after; the 12 xor-only answers are byte-identical; the 38 substituted
  answers changed only in the three product-operand terms.
- **No claim without a checked verdict.** None of the four kernel runs closed.
  The typechecking exception is eliminated; the exact residual for each variant
  is named above, and `006` proves the `X_GEN_TAC` residual pre-exists the map
  change. No `status=checked`, no `===CLOSED===`, and no arithmetic claim is made
  for any substitution variant.

## 8. Reproduction summary

```
tools/cap.sh 8G -- cargo build --offline --bin emit_x86
tools/cap.sh 8G -- python3 .bench/xcii490/run_sweep.py
# (answers written to .bench/xcii490/answer; before snapshot .bench/xcii491/before)
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh ...  # per variant
```

All driver output, snapshots and sealed workdirs under `.bench/**` are
git-ignored and were not committed.

## 9. `git status --short`

```
 M src/tools/arith_derive/eliminate.rs
 M src/tools/arith_derive/positional.rs
 M tests/tools_arith_derive.rs
?? research/receipts/xcii491-substitution-close.md
```

Only the allowed files changed. No commit and no push.
