# XCII.510 — copy-propagation canonicalisation before the madd pattern derivation

Task: T11.90.10 (P0). Branch: `staging` (no commit, no push). Date: 2026-12-11.

This receipt records the copy-propagation pass, its tests, the digest comparison, the
kernel verdict table, and its boundary. It claims **no checked verdict for a variant the
kernel did not return `status=checked` for**. The pass itself is a derivation-layer
normalisation; it changes no kernel lemma and no arithmetic semantics.

---

## 1. The pass

### 1.1 Where it lives

`src/tools/arith_derive/lift.rs` (new, exported through `pub use lift::*`):

* `pub struct CopyPropagation` — the explicit, deterministic alias map.
* `pub fn copy_propagate_steps(arch, body) -> Vec<Step>` — the decoded-stream rewrite.

`src/tools/arith_derive/pass_conservation.rs`:

* `derive_pass_transport` canonicalises the decoded stream with
  `copy_propagate_steps(LiftArch::X86, steps)` before any pattern scan.
* `fn shift_chain` matches the two zero-`adc` shifts by their **carry-flag data
  dependency**, not by adjacency.

### 1.2 Semantics

A pure register move `mov d,s` makes `d` hold the value `s` held at that point. The pass
records `d @ k` as an alias of the fully-resolved source symbol (e.g. `r15@3`):

```
versions: BTreeMap<register, usize>          // SSA version per physical register
aliases:  BTreeMap<register, CopiedValue>    // register -> (source register, source symbol)

read(d)          = aliases[d].symbol        or  d@versions[d]
read_register(d) = aliases[d].register      or  d
write(d)         = { versions[d] += 1; aliases.remove(d); return d@versions[d] }
copy(d, s)       = { resolve s first; write(d); aliases[d] = resolved(s) }
```

* The alias target is always a **fully resolved** symbol, so a chain (`mov a,b; mov c,a`)
  resolves in one step and cannot cycle.
* A write to `d` deletes `aliases[d]`, so the equivalence ends exactly at the overwrite.
* A move that is not a pure register-to-register copy (memory operand, self-move, an
  operand that is not a general register) is **refused as an alias**; the destination is
  still treated as a write, so a later read never silently resolves through it.
* `BTreeMap` everywhere: the result is deterministic and ordering-stable.
* `copy_propagate_steps` keeps the stream length and instruction order. It rewrites only
  plain-register **read** operands; an explicit write destination is left verbatim (a
  write is what ends an alias), and memory/immediate operands are untouched. A pure
  `mov` is still present in the stream; the pattern derivation may skip it because it
  writes no flag.

### 1.3 Why it fixes the two failure classes

* **Class B (035–040, and the 14-member `2e636a1e` group).** `mov r13,r14` sits between
  the two `adc $0` shifts. The old code required `steps[store+1]` and `steps[store+2]` to
  be the shifts. `shift_chain` now walks forward: a `mov` writes no carry flag, so it is
  transparent to the store→shift→shift dependency; only another flag-writing instruction
  breaks the chain. `derive_pass_transport` therefore derives the same
  `accumulator=[R13,R14,R15]`, `store_value=R13`, `shift_words=[R14,R15]` as the
  standard chain.
* **Class A (000/016/041).** The pass names the copied value, but the remaining failure is
  not in `derive_pass_transport`: it is in the emitter's exit/carried-window substitution
  (section 4). The exact residual is recorded there.

### 1.4 Tests (all pass)

`src/tools/arith_derive/lift.rs`:

| test | what it asserts |
| --- | --- |
| `a_copy_resolves_later_reads_through_its_source` | `read(r14)` is `r15@0` after `mov r14,r15` |
| `a_write_to_the_copy_destination_breaks_the_alias` | `r14` is `r14@2` and unaliased after a write |
| `a_copy_chain_resolves_to_the_original_source` | `mov r13,r14; mov r15,r13` ⇒ `r15` reads `r14@0` |
| `a_self_move_or_memory_move_is_not_an_alias` | `mov r13,r13`, `mov r13,[r11]` refused; `mov r13,rax` accepted |
| `copy_propagate_steps_rewrites_a_read_after_a_move` | `add r13,r14` becomes `add r13,r15` |
| `copy_propagate_steps_leaves_an_overwritten_destination_alone` | an `add r14,rbx` breaks the alias; the later read stays `r14` |

`src/tools/arith_derive/pass_conservation.rs`:

| test | what it asserts |
| --- | --- |
| `an_interleaved_copy_does_not_hide_the_two_adc_shifts` | class-B step stream derives `shift_words=[R14,R15]` |
| `a_flag_writing_step_still_breaks_the_shift_chain` | a pointer `add` between the shifts is refused |

Command output:

```
$ tools/cap.sh 8G -- cargo test --offline --lib copy_propagation
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 895 filtered out

$ tools/cap.sh 8G -- cargo test --offline --lib pass_conservation
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 895 filtered out
```

---

## 2. Digest comparison

Baseline: `.bench/xcii505/sweep_final.json` (the state described in the brief: standard
`ac6c4c0e…`, 41 schedule answers, 12 xor-only substitution answers). New:
`.bench/xcii510/sweep.json`, emitted by the rebuilt `target/debug/emit_x86`.

```
$ python3 .bench/xcii503/sweep.py …        # re-emitted with the new binary
schedule_reordering: total=50 changed=20 identical=30
  changed indices: [2, 17, 18, 19, 20, 21, 26, 27, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40]
    ac6c4c0ed89f n=27 base=ac6c4c0ed89f idx=[1,3,4,5,6,7,8,9,10,11,12,13,14,15,22,23,24,25,28,42,43,44,45,46,47,48,49]
    0d4fe663c902 n=14 base=2e636a1e8eb4 idx=[2,17,18,19,20,21,26,27,29,30,31,32,33,34]
    41effe8f610f n=8  base=41effe8f610f idx=[0,16,35,36,37,38,39,40]
    6b7efd07dfc1 n=1  base=6b7efd07dfc1 idx=[41]
instruction_substitution: total=50 changed=0 identical=50
  changed indices: []
```

Interpretation:

* **The standard x86 `madd` is byte-identical:** `ac6c4c0e…` (169,177 B).
* **The 27 `ac6c4c0e…` schedule answers are byte-identical** (the identities above).
* **All 50 substitution answers are byte-identical**, hence the 12 xor-only answers are
  unchanged.
* **The 20 changed schedule answers all carry an interleaved `mov` between the two `adc`
  shifts.** The 14 `2e636a1e…` members and the 6 `05524833…` members each have
  `mov r13,r14` between the shifts; the normalisation is therefore **not a no-op** on
  them. This is the gate stated in T11.90.4 (“the 41 existing answers stay byte-identical
  **where the SSA normalisation is a no-op**”). The 6 class-B members now take the
  transport route (168,731 bytes instead of 147,988); the 14 members now emit the
  169,177-byte transport answer.
* **No substitution answer changed**, so the “38 address-substituted variants keep the
  inner-body accumulator residual” state is preserved; no substitution kernel check was
  required by “kernel-check any variant whose answer changed”.

The standard digest command:

```
$ ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --query .bench/xcii339/x86madd/query.txt --theorem BIGNUM_MADD_CORRECT --out …
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  169177 bytes
```

---

## 3. Kernel verdict table

Environment before the runs:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          35          79           0          11          90
$ df -h /mnt/1tb_kingston
/dev/nvme1n1p1  1.3T  1.2T   80G  94% /mnt/1tb_kingston
```

Availability gate: `90 GiB ≥ 3 × 3 G = 9 GiB`; disk `80 G ≥ 3 G`.

One process at a time, each under the required cap, using the xcii474 §10.4 shape:

```
$ tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii464/query/schedule_reordering_NNN.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_schedule_reordering_NNN.o \
    --answer .bench/xcii510/answers/schedule_reordering_NNN.generated.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii510/sealed_NNN
```

All 23 runs completed with no cap fire and no OOM; every kernel `cap.sh` line read
`rc=0`; the `rc=5` on the sealed driver is the expected strict-admission refusal
(`TacticException` or `ObjectMismatch`), not a kernel failure.

| variant | answer sha (12) | kernel verdict | strict admission | residual |
| --- | --- | --- | --- | --- |
| 000 | `41effe8f610f` | not checked | `TacticException` | `EXIT_CONSERVATION_UNCLOSED` + `Failure("hd")` |
| 002 | `0d4fe663c902` | **checked hyp=0 frees=0 mask=1,2,3** | `ObjectMismatch` | — |
| 016 | `41effe8f610f` | not checked | `TacticException` | `EXIT_CONSERVATION_UNCLOSED` + `Failure("hd")` |
| 017 | `0d4fe663c902` | **checked hyp=0 frees=0 mask=1,2,3** | `ObjectMismatch` | — |
| 018 | `0d4fe663c902` | **checked hyp=0 frees=0 mask=1,2,3** | `ObjectMismatch` | — |
| 019 | `0d4fe663c902` | **checked hyp=0 frees=0 mask=1,2,3** | `ObjectMismatch` | — |
| 020 | `0d4fe663c902` | **checked hyp=0 frees=0 mask=1,2,3** | `ObjectMismatch` | — |
| 021 | `0d4fe663c902` | **checked hyp=0 frees=0 mask=1,2,3** | `ObjectMismatch` | — |
| 026 | `0d4fe663c902` | not checked | `TacticException` | `Failure("dest_eq")` / `tryfind` |
| 027 | `0d4fe663c902` | not checked | `TacticException` | `Failure("dest_eq")` / `tryfind` |
| 029 | `0d4fe663c902` | not checked | `TacticException` | `Failure("dest_eq")` / `tryfind` |
| 030 | `0d4fe663c902` | not checked | `TacticException` | `Failure("dest_eq")` / `tryfind` |
| 031 | `0d4fe663c902` | **checked hyp=0 frees=0 mask=1,2,3** | `ObjectMismatch` | — |
| 032 | `0d4fe663c902` | **checked hyp=0 frees=0 mask=1,2,3** | `ObjectMismatch` | — |
| 033 | `0d4fe663c902` | **checked hyp=0 frees=0 mask=1,2,3** | `ObjectMismatch` | — |
| 034 | `0d4fe663c902` | **checked hyp=0 frees=0 mask=1,2,3** | `ObjectMismatch` | — |
| 035 | `41effe8f610f` | not checked | `TacticException` | `EXIT_CONSERVATION_UNCLOSED` + `Failure("hd")` |
| 036 | `41effe8f610f` | not checked | `TacticException` | `EXIT_CONSERVATION_UNCLOSED` + `Failure("hd")` |
| 037 | `41effe8f610f` | not checked | `TacticException` | `EXIT_CONSERVATION_UNCLOSED` + `Failure("dest_eq")` |
| 038 | `41effe8f610f` | not checked | `TacticException` | `EXIT_CONSERVATION_UNCLOSED` + `Failure("dest_eq")` |
| 039 | `41effe8f610f` | not checked | `TacticException` | `EXIT_CONSERVATION_UNCLOSED` + `Failure("dest_eq")` |
| 040 | `41effe8f610f` | not checked | `TacticException` | `EXIT_CONSERVATION_UNCLOSED` + `Failure("dest_eq")` |
| 041 | `6b7efd07dfc1` | not checked | `TacticException` | `EXIT_CONSERVATION_UNCLOSED` + `Failure("dest_eq")` |

Non-strict note: a “checked” row means the kernel transcript printed

```
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT \
  conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f \
  hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=…
```

and the only strict-admission refusal was `ObjectMismatch` against the pinned original
object `2cd7c6ce…`. No checked verdict is claimed for any other row.

**Result:** 10 of the 20 changed schedule variants now **close** (002, 017–021,
031–034). Those 10 are the first schedule variants outside the identity group to be
kernel-checked since XCII.474; they were previously not closing. The nine target variants
(000, 016, 035–040, 041) do **not** close; each has a named residual below.

---

## 4. The exact remaining residual (class A / class B after the pass)

The target class now reaches the transport lemma and leaves the post-store conservation
goal. For 035 the carrier applies

```
(* the conservation lemma *)
MATCH_MP_TAC (ISPECL
  [ `2 EXP 64`; `2 EXP (2 * 64)`; `2 EXP (3 * 64)`; `2 EXP (64 * i)`;
    `2 EXP 64 * h0 + l0`; … ] NESTED_PASS_TRANSPORT) THEN
REPEAT CONJ_TAC THENL [ REFL_TAC ; … ]
```

A diagnostic build that prints the goal immediately before that `MATCH_MP_TAC` recorded
(`.bench/xcii510/sealed/035.diag.log`):

```
NP_GOAL: (2 EXP (64 * i) * 2 EXP 64) *
(2 EXP 64 * val (word_add (read R14 s2) (word (bitval (read CF s2)))) +
 val (word_add (read R14 s2) (word (bitval (read CF s2))))) +
(2 EXP (64 * i) *
 val (word_add (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1)
               (read R13 s1)) + Rghost) +
2 EXP (3 * 64) * nsum {r101 | r101 < i} (…) =
c + nsum {r101 | r101 < i} (…) +
2 EXP (64 * i) *
nsum {k1 | k1 < MIN (i + 1) m - ((i + 1) - n)}
(\k1. bigdigit b (i - ((i + 1) - n + k1)) * bigdigit a ((i + 1) - n + k1))
```

The two carried words are the **same term**
`val (word_add (read R14 s2) (word (bitval (read CF s2))))`, i.e. `a13b = a14b`. The
lemma's distinct-window hypotheses (`a14 + d1 = a13b + Radix*d2`,
`a15 + d2 = a14b`) cannot be discharged from the exit simulation's actual distinct shift
values, the guarded `MATCH_MP_TAC` reverts, `EXIT_CONSERVATION_UNCLOSED` is printed, and
the stitch then raises `Failure("hd")`.

**The missing piece (not a lemma patch):** the emitter's exit/carried-window substitution
does not yet carry the pass's canonical symbol into the *proof text*. The high word is
read as `read R14 s2` instead of resolving `read R14` through the `mov r14,r15` to the
value of `read R15` before that move. Making class A close requires threading the
canonical `(register, state)` through `mov_steps`/`stability`/`carrier` in `emit.rs` — a
larger SSA-to-proof-text step, not a change to `NESTED_PASS_TRANSPORT`. This receipt
therefore reports the residual rather than weakening the lemma or special-casing the
schedule.

For the `dest_eq` variants the residual is the derived-exit rewrite

```
RULE_ASSUM_TAC (fun th -> try let l,r = dest_eq (concl th) in
  if is_var r && fst (dest_var r) <> "s12" && … then SYM th else th with _ -> th)
```

with `Failed … Failure("tryfind")` before it and `===TACTIC EXCEPTION=== Failure("dest_eq")`
after it; the exception is raised on a non-equation assumption and the enclosing guard
reverts the exit block, so the logged residual is the top-level `ensures` goal.

---

## 5. Boundary

* **Schedule generalisation is within the `madd` family only.** The pass is a
  decoded-shape normalisation (a pure `mov` is an alias; a non-flag writer is transparent
  to a carry chain). It introduces no routine, task, register or step-count name.
* **Coverage is unchanged.** The 10 newly checked variants are reorderings of the same
  `bignum_madd` object shape; they are a robustness result, not independent synthesis and
  not a new family. No evidence table or frozen statement was touched.
* **The standard and every no-copy substitution answer are byte-identical.** The 20
  changed schedule answers are exactly the shapes where the normalisation is not a no-op
  (an interleaved copy), which is the qualified gate of T11.90.4.
* **No claim without a checked verdict.** Only the 10 `status=checked` rows above carry a
  checked claim; `hyp=0`, `frees=0`, `axiom_mask=1,2,3` are quoted from their transcripts.
* **Working tree.** The subagent left the tree uncommitted; the orchestrator committed the allowed
  files afterwards.

---

## 6. Commands and working tree

```
$ tools/cap.sh 8G -- cargo build --offline --lib
    Finished `dev` profile [unoptimized + debuginfo] in 9.44s
cap.sh: group=224471 rc=0 sampled_group_peak_rss_kb=2936336 max_process_vmhwm_kb=2978480

$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 901 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
cap.sh: group=232038 rc=0 sampled_group_peak_rss_kb=1188296 max_process_vmhwm_kb=1184776

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 171 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.35s
cap.sh: group=233343 rc=0 sampled_group_peak_rss_kb=5099980 max_process_vmhwm_kb=4092644

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 14.23s
cap.sh: group=236371 rc=0 sampled_group_peak_rss_kb=3103724 max_process_vmhwm_kb=1464944
```

Changed files (allowed set only):

* `src/tools/arith_derive/lift.rs` — `CopyPropagation`, `copy_propagate_steps`, tests.
* `src/tools/arith_derive/pass_conservation.rs` — canonicalisation before
  `derive_pass_transport`, `shift_chain`, tests.
* `research/receipts/xcii510-copy-propagation.md` — this receipt.

`pass_close.rs`, `emit.rs`, the standard/41/12 answers, the evidence tables and the queue
were not modified. Kernel work directories and answers live under the git-ignored
`.bench/xcii510/`.
