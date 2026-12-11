# XCII.521 — the derivation of the pointer facts for the address-build substitution (T11.90.19, P0)

Task: T11.90.19 (P0). Branch: `staging` (no commit, no push). Date: 2026-12-11.

**Verdict up front: the 16 remaining instruction-substitution variants now kernel-close
— `status=checked hyp=0 frees=0 axiom_mask=1,2,3` — so the instruction-substitution
operator is 50/50 checked** (22 address-build + 12 xor-only + these 16). The cause was
one decoded-fact gate in `derive_pointer_components_x86`: a zeroing `mov r, <zero>` was
recognised as zero only when the object had **no** two-operand address rewrite. Every one
of the 16 rewrites a `lea` into the `mov`/`add` build **and** rewrites the loop-head
`xor r15, r15` into `mov r15, 0`, so the clamp `cmovc rax, r15` lost its zero and the
`x`-start candidate (`Start`) — and with it both `read R11` / `read R12` facts — was
never published. Removing that gate (the decoded fact is unconditional) restores the two
facts and the terminal `prove_pi` product identity closes.

Only the 16 change; the standard x86 `madd`, all 50 schedule answers, the 22 checked
address-build answers and the 12 xor-only answers are byte-identical.

Everything below is from commands and files under `.bench/xcii521/` or cited receipts.

---

## 0. Resource record

```
$ free -g        # before the 16-variant kernel sweep
               total        used        free      shared  buff/cache   available
Mem:             125          61          51           0          12          63
Swap:            125         107          17
$ free -g        # after the sweep
               total        used        free      shared  buff/cache   available
Mem:             125          60          55           0          10          65
Swap:            125         110          14
$ df -h /mnt/1tb_kingston | tail -n 1
/dev/nvme1n1p1  1.3T  1.2T   72G  95% /mnt/1tb_kingston
```

Availability gate: `63 GiB ≥ 3 × 3 G = 9 GiB`; disk `72 G ≥ 3 G`. Every kernel run was
one process at a time under `tools/cap.sh --timeout 2400 3G --` and the inner
`sealed_capture.sh --cap 3G --timeout 2400`. The inner kernel wrapper reports one proof
process per variant at **0.52–0.69 GiB** peak (`sampled_group_peak_rss_kb`), far below
the 3 G cap; no cap fired, no OOM. `.bench/` is git-ignored. Nothing committed or pushed.

---

## 1. Reproduction — the product identity and the missing pointer fact

The 16 are, from `research/experiments/xcii464/variant-manifest.json`
(`operator == "instruction_substitution"`, `kernel_status == "emitted-unchecked"`):

```
002 010 014 016 022 023 027 032 033 037 038 039 041 042 045 048
```

Every one of the 16 rewrites `xor r15, r15` → `mov r15, 0` (substitution site index 22)
and at least one `lea` → `mov`/`add` build (site 34 or 35). The 22 already-checked
address-build variants never substitute site 22 (their `xor r15, r15` survives), and the
12 xor-only variants use `lea`, which is why neither class was affected.

Pre-fix variant `002` is emitted **byte-for-byte** from the pre-XCII.521 HEAD state
(`7c8f1918b53cbfa2552d5d3c0d597760e049eed46b33a3a06ecfe1e9c386241d`, 181129 B — equal
to `.bench/xcii520/sweep_final.json` and the manifest `answer_sha256`):

```
$ target/debug/emit_x86 --object \
    .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_instruction_substitution_002.o \
    --query .bench/xcii464/query/instruction_substitution_002.query \
    --theorem BIGNUM_MADD_CORRECT --op madd --mode answer \
    --out .bench/xcii521/answers_before/002.answer
ROUTE_REASON reason=pointer-derivation-refused inner_counter=RBX detail=the inner operand pointers cannot be derived from the decoded addresses: the post-incremented pointer does not start at the decoded diagonal start
```

Kernel-checked (fresh, current tree, pre-fix answer), the single residual subgoal is the
terminal product identity (`.bench/xcii521/sealed_before_002/verdict.transcript`):

```
PI_FAILED: Failure("ISPECL")
PI_GOAL: nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
(\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) =
nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (i' + 1)}
(\j. bigdigit b (i - ((i + 1) - n + j)) * bigdigit a ((i + 1) - n + j)) +
val
(read
 (memory :>
  bytes64 (word_add (read R11 s0) (word (8 * val (word (i' + 1))))))
s0) *
val (read (memory :> bytes64 (read R12 s1)) s1)
===RESIDUAL===
1 subgoal (1 total)
```

The subgoal names the product operands as the raw `read R11 s0` / `read R12 s1`. The 22
checked variants instead carry the derived pointer facts in the inner-invariant
hypotheses, e.g. variant 000:

```
read R11 s = word_add (word y) (word (8 * (((i) + 1) - (MIN (i + 1) m)) + (2 EXP 64 - 8)))
read R12 s = word_add (word x) (word (8 * ((MIN (i + 1) m) - (p1))))
```

Those two facts are **absent** from the pre-fix 002 answer:

```
$ grep -o 'read R11 s = [^/]*' .bench/xcii521/answers_before/002.answer    # (no output)
$ grep -o 'read R12 s = [^/]*' .bench/xcii521/answers_before/002.answer    # (no output)
$ grep -o 'read R11 s = [^/]*' .bench/xcii521/answers_before/000.answer
read R11 s = word_add (word y) (word (8 * (((i) + 1) - (MIN (i + 1) m)) + (2 EXP 64 - 8)))
```

`prove_pi`'s `dest_read64` then sees the nested `word_add (read R11 s0) (…)` / `read R12 s1`
instead of the bignum regions, and `BIGDIGIT_BYTES64_VAL`'s `ISPECL` fails. That is the
exact missing fact.

---

## 2. Root cause and the rule

`derive_pointer_components_x86` (`src/tools/arith_derive/positional.rs`) scans the decoded
outer setup `[outer_head, inner_head)` symbolically and needs the clamp `cmovc rax, r15` to
resolve its source `r15` as the zero it means, so that `rax` stays at the decoded diagonal
`Start`. It is `Start` that the `lea` decoder and the two-operand `mov`/`add` build both
read to publish the `x` pointer; without it the derivation refuses
(`the post-incremented pointer does not start at the decoded diagonal start`) and **both**
pointer facts are dropped.

XCII.520 added recognition of `mov r, <zero>` as a zeroing idiom, but gated it:

```rust
} else if !address_rewrite && decoded_zero_immediate(&ops[1]) {
```

The 16 combine a two-operand address rewrite (`address_rewrite == true`) with
`mov r15, 0` at the loop head, so the gate skipped the zeroing, `cmovc rax, r15` failed,
and `rax` was dropped from the tracked map. (This also explains the r11-only variants:
their `x` pointer is a plain `lea r12,[rcx+8*rax]`, whose `Start` lookup on `rax` also
failed.)

### The rule (generic; no task/routine/register/index)

`mov r, <zero>` zeroes `r` — the same decoded fact as `xor r, r` — **regardless of which
address spelling the setup uses**. The gate is removed:

```diff
-    let address_rewrite = super::decoded_two_operand_address(steps);
...
-                } else if !address_rewrite && decoded_zero_immediate(&ops[1]) {
+                } else if decoded_zero_immediate(&ops[1]) {
                     tracked.insert(dest.clone(), Tracked::Affine(LimbIndex::zero()));
                     builds.remove(dest);
```

No register name, routine, task, index or step count is named; only the decoded mnemonic
and the parsed zero literal are inspected, by the same `decoded_zero_immediate` used by
the xor-only path. The removal is safe for the already-checked classes because within
`[outer_head, inner_head)` their loop-head zeroing is still `xor r15, r15` (the xor arm was
never gated), and their other `xor_to_mov` sites are before `outer_head`.

Test added (`xcii436_tests`, `positional.rs`):
`a_two_operand_address_build_with_a_move_zeroed_loop_head_derives_the_components`
transcribes the combined decoded shape (`mov r15,0` + both `mov`/`add` builds) and
asserts the derived components equal the `lea` form. No test was weakened.

---

## 3. Digest comparison

Baseline: the pre-XCII.521 HEAD emitter, recorded in `.bench/xcii520/sweep_final.json`
(which reproduces the XCII.519/520 digests). New: `.bench/xcii521/sweep.json`. Both
produced by `.bench/xcii503/sweep.py` over the frozen XCII.464 inputs.

```
$ tools/cap.sh 8G -- python3 .bench/xcii503/sweep.py \
      /mnt/1tb_kingston/Tekmerion/target/debug/emit_x86 \
      /mnt/1tb_kingston/Tekmerion/.bench/xcii521/sweep.json
schedule_reordering total=50 changed=0
  changed indices: []
instruction_substitution total=50 changed=16
  changed indices: [2, 10, 14, 16, 22, 23, 27, 32, 33, 37, 38, 39, 41, 42, 45, 48]
  changed-not-in-16: []
  16-not-changed: []
```

* **The standard x86 `madd` is byte-identical:**
  `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` (169,177 B), emitted
  with `--object .bench/s2n-bignum/x86/generic/bignum_madd.o --query .bench/xcii339/x86madd/query.txt`.
* **All 50 schedule answers are byte-identical** (`changed=0`).
* **The 34 checked substitution answers are byte-identical** — the 22 address-build
  (`0,1,3,4,5,9,11,12,17,18,19,20,24,25,26,28,35,40,44,46,47,49`) and the 12 xor-only
  (`6,7,8,13,15,21,29,30,31,34,36,43`). The changed set is exactly the 16.
* **The 16 changed answers gain the two pointer facts** and close (§4).

Before/after digests for the 16:

| idx | before (XCII.520) | after (XCII.521) | bytes |
| --- | --- | --- | --- |
| 002 | `7c8f1918b53cbfa2552d5d3c0d597760e049eed46b33a3a06ecfe1e9c386241d` | `988d69087df2acd9c1bdf73e4132199802f528f788782d375021c2d038847c0c` | 181129→181401 |
| 010 | `7c8f1918b53cbfa2552d5d3c0d597760e049eed46b33a3a06ecfe1e9c386241d` | `988d69087df2acd9c1bdf73e4132199802f528f788782d375021c2d038847c0c` | 181129→181401 |
| 014 | `038358c194da8cb7bd748271d139938d7a5d0171fa3004f72edfd817c5149923` | `8b622ad94fb0dc4f62346e6f0f17fcbd54d096452ab70a0198df8a1fa36fc489` | 180073→180345 |
| 016 | `4fc713ab137ccd7a7e0c884c2230272de5a9cd3804d2b01576d9880c04af4b54` | `94a3c567d2a8d657dcfd5907eb9f4a613207ec7ac19316b754083fb7817cbe30` | 180073→180345 |
| 022 | `b4a611277935feabbfc1da40174facd5fe8fdf43d09338b3a9b9848b5cd3a2b7` | `b1e03a78e81f999fce31e2316887f213a5c321feb146b6b123a4a870435bbe3c` | 180198→180470 |
| 023 | `92466e601fdc2766f585165f06b1b58a13a5d3bf824fd63cdd663472c7544ae7` | `0d85487dbf93fa676db92fce7fe3346c64ce10aa436b9ed50a3d0076acd5df70` | 180198→180470 |
| 027 | `7c8f1918b53cbfa2552d5d3c0d597760e049eed46b33a3a06ecfe1e9c386241d` | `988d69087df2acd9c1bdf73e4132199802f528f788782d375021c2d038847c0c` | 181129→181401 |
| 032 | `8c8046921433cc3cafc3ff308e6a504e156983dd2368efdc1d4319cb28578dc4` | `f2d026af2ec05f59091fc7d86e80ab1b77e5141e8cf0a31159fd46473f4e88f3` | 180073→180345 |
| 033 | `192e99187be1c2cde4fbbf314845140e04fef33f358fa4e54f0f96e3e06f1080` | `0248bd3ef74969d041e26c3bbff155ff6a66f1d0bd47e8fa460014dea7826358` | 180198→180470 |
| 037 | `9883b5d840266dc2110a4e10e31d9dd5291e7c4444a577477bb17dbb7591bcf2` | `c926c4b068bef92579be1e1c4621b7df0a9b5a1ef178a9e344122e7009151c82` | 180198→180470 |
| 038 | `b4a611277935feabbfc1da40174facd5fe8fdf43d09338b3a9b9848b5cd3a2b7` | `b1e03a78e81f999fce31e2316887f213a5c321feb146b6b123a4a870435bbe3c` | 180198→180470 |
| 039 | `379eefe898aa0ca2da7fab3417db0d41561002395dfdb96215c61fbe6855cc46` | `dc590b1ccb5705f09c60b031060be72e5a5a8416525ea566f3b075132aaba439` | 180073→180345 |
| 041 | `379eefe898aa0ca2da7fab3417db0d41561002395dfdb96215c61fbe6855cc46` | `dc590b1ccb5705f09c60b031060be72e5a5a8416525ea566f3b075132aaba439` | 180073→180345 |
| 042 | `481391ae802b561ce5918e8371b82acad8248f11321b3e9552710dcc3fe144c1` | `db25f313dafec1a8b006b4bcfc3cf64ab6fad833fd9ef967783e7845bf85d3b6` | 181129→181401 |
| 045 | `038358c194da8cb7bd748271d139938d7a5d0171fa3004f72edfd817c5149923` | `8b622ad94fb0dc4f62346e6f0f17fcbd54d096452ab70a0198df8a1fa36fc489` | 180073→180345 |
| 048 | `379eefe898aa0ca2da7fab3417db0d41561002395dfdb96215c61fbe6855cc46` | `dc590b1ccb5705f09c60b031060be72e5a5a8416525ea566f3b075132aaba439` | 180073→180345 |

The fixed 002 answer now carries both facts:

```
$ grep -o 'read R11 s = [^/]*' .bench/xcii521/answers_after/002.answer
read R11 s = word_add (word y) (word (8 * (((i) + 1) - (MIN (i + 1) m)) + (2 EXP 64 - 8)))
$ grep -o 'read R12 s = [^/]*' .bench/xcii521/answers_after/002.answer
read R12 s = word_add (word x) (word (8 * ((MIN (i + 1) m) - (p1))))
```

---

## 4. Kernel verdict table (all 16, sequential, `3G`, `--timeout 2400`)

Invocation:

```
tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/instruction_substitution_NNN.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_instruction_substitution_NNN.o \
    --answer .bench/xcii521/answers_after/NNN.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii521/sealed_NNN
```

**Rate: 16/16 close → instruction substitution 50/50 checked.** Every row is
`===CLOSED===`, `status=checked`, `hyp=0 frees=0 axiom_mask=1,2,3`; the inner kernel
wrapper exits `rc=0`. The transcript advances past the former `PI_FAILED`:
`PI_PRODUCT → PI_HF → PI_HSET → PI_HA → PI_DONE → ===CLOSED===`.

| idx | inner kernel cap line | verdict | conclusion_sha256 |
| --- | --- | --- | --- |
| 002 | `rc=0 … peak=621384` | `hyp=0 frees=0 mask=1,2,3` | `ab0b740db66d1b7b6327a57a408212f9af14510b5104b35d8b6f65e98c4dff67` |
| 010 | `rc=0 … peak=619960` | `hyp=0 frees=0 mask=1,2,3` | `ab0b740db66d1b7b6327a57a408212f9af14510b5104b35d8b6f65e98c4dff67` |
| 014 | `rc=0 … peak=685024` | `hyp=0 frees=0 mask=1,2,3` | `fe531ceb3110ec5a90c2a286a1d001620f417155e98a287ff7b608c89b19fa0f` |
| 016 | `rc=0 … peak=654844` | `hyp=0 frees=0 mask=1,2,3` | `fa4eb08a735eefc10d26afe8d372f8489017e96f83210f84c12895868b52eb9d` |
| 022 | `rc=0 … peak=685752` | `hyp=0 frees=0 mask=1,2,3` | `222d8b06affb3bf2c68af9a3982b86ef5c479e307b84df981f4946c8547d55f4` |
| 023 | `rc=0 … peak=663160` | `hyp=0 frees=0 mask=1,2,3` | `a748fae2475c091519e27604a17ee3c70d6c295ba157a3b39b4828c02bfc649d` |
| 027 | `rc=0 … peak=633504` | `hyp=0 frees=0 mask=1,2,3` | `ab0b740db66d1b7b6327a57a408212f9af14510b5104b35d8b6f65e98c4dff67` |
| 032 | `rc=0 … peak=666088` | `hyp=0 frees=0 mask=1,2,3` | `9db8c198a2a1b38545b3734f5cd3890047c17039ac3808fc4bd4fb1b2ec79080` |
| 033 | `rc=0 … peak=669936` | `hyp=0 frees=0 mask=1,2,3` | `4c6463058088f4f8fdeac91a80e9861a303c88dbcf31494ffb59f11f86931ffb` |
| 037 | `rc=0 … peak=677204` | `hyp=0 frees=0 mask=1,2,3` | `ef349d53e5c73a5e5202283399bb794e3a2e6e942675873fbd81100befe05061` |
| 038 | `rc=0 … peak=522476` | `hyp=0 frees=0 mask=1,2,3` | `222d8b06affb3bf2c68af9a3982b86ef5c479e307b84df981f4946c8547d55f4` |
| 039 | `rc=0 … peak=678912` | `hyp=0 frees=0 mask=1,2,3` | `49165aeca6fe3a422731b46bfd5abfcb9d56f2eb6b8a0164d1e01033652f3658` |
| 041 | `rc=0 … peak=668872` | `hyp=0 frees=0 mask=1,2,3` | `49165aeca6fe3a422731b46bfd5abfcb9d56f2eb6b8a0164d1e01033652f3658` |
| 042 | `rc=0 … peak=647844` | `hyp=0 frees=0 mask=1,2,3` | `14062f17b7dd667b03ccdebded75d2addc2fbf31403675db20ff126dd0437493` |
| 045 | `rc=0 … peak=669176` | `hyp=0 frees=0 mask=1,2,3` | `fe531ceb3110ec5a90c2a286a1d001620f417155e98a287ff7b608c89b19fa0f` |
| 048 | `rc=0 … peak=688028` | `hyp=0 frees=0 mask=1,2,3` | `49165aeca6fe3a422731b46bfd5abfcb9d56f2eb6b8a0164d1e01033652f3658` |

Sample verbatim verdict line:

```
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=ab0b740db66d1b7b6327a57a408212f9af14510b5104b35d8b6f65e98c4dff67 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=109c5a6060f19ee5aa9ee8e046299661c9e4d3626a4e9afe59b46c5c4e5ccd8e
```

The checked conclusion is the **object's own** statement, not the standard's. The sealed
`adjudicate` still reports `ConclusionMismatch` (`expected 00dd0e49… [the standard object's
statement] found ab0b740d…`), because the evidence binding is keyed to the standard
task/object, which a byte-mutated `.text` cannot carry — exactly as recorded for the 22
XCII.519-closed variants. `--derive-expected` confirms the object-specific digest:

```
===EXPECTED=== ab0b740db66d1b7b6327a57a408212f9af14510b5104b35d8b6f65e98c4dff67   (002; proved: same)
```

---

## 5. Required commands (verbatim tails)

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 914 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.38s
cap.sh: group=2621814 rc=0 sampled_group_peak_rss_kb=2865636 max_process_vmhwm_kb=2960292

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 171 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.06s
cap.sh: group=2623519 rc=0 sampled_group_peak_rss_kb=7811608 max_process_vmhwm_kb=3511280

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 16.18s
cap.sh: group=2626418 rc=0 sampled_group_peak_rss_kb=1928500 max_process_vmhwm_kb=979300
```

The library suite is 914 passed (one new test in `positional.rs`); the tools suite is 171
passed. Clippy is clean with `-D warnings`. No test was weakened.

```
$ git --no-optional-locks status --short
 M research/axis-a/evidence-keys.csv
 M src/tools/arith_derive/positional.rs
?? research/receipts/xcii521-pointer-facts.md
```

`research/axis-a/evidence-keys.csv` was already modified before this task and was not
touched. The only task change is `src/tools/arith_derive/positional.rs` (remove the
`!address_rewrite` gate on the zeroing `mov`, and one regression test); this receipt is
new/untracked. Kernel work, sweeps and answers live under the git-ignored `.bench/xcii521/`.
Nothing was committed or pushed.

---

## 6. Boundary and honest interpretation

* **Instruction-substitution operator: 50/50 checked.** 22 address-build (XCII.519) +
  12 xor-only (XCII.520) + these 16, each `status=checked hyp=0 frees=0 axiom_mask=1,2,3`
  on the object's own conclusion. This closes the 16 shapes that stopped at the terminal
  product identity.
* **The rule is generic.** It names no task, routine, register, index or step count; it
  is the decoded fact "`mov r, <zero>` zeroes `r`", applied wherever the setup scan sees
  it. The standard, all 50 schedule answers and the 34 already-checked answers are
  byte-identical (§3), so the change does not perturb the accepted state.
* **This is variant robustness, not independent synthesis.** The answers are machine
  emitted by the same derivation; the kernel checks each object's own statement. No
  frozen or evidence table was touched.
* **Adjudication boundary.** The sealed adjudicator is keyed to the standard task/object,
  so it returns `ConclusionMismatch` for every byte-mutated object even when the kernel
  returns `status=checked`; the accepted evidence here is the kernel verdict plus the
  `--derive-expected` match, as for the 22 XCII.519 variants. This is a pre-existing
  evidence-binding boundary, not a defect in the proofs.
