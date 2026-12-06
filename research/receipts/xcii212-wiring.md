# XCII.212 — wiring the derived operand pointers into the emitted inner invariant

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `a15fd09` (`XCII.211: derive the X14/X15 pointer components from decoded addressing (not wired yet)`)
- Predecessors: `research/receipts/xcii211-pointers.md` (§6), `xcii210-body.md` (§5)
- Deliverable: in `src/tools/emit.rs`, derive the inner invariant's operand
  pointer components from the decoded `steps`, the `kernel` plan and the built
  role map, attach them with `StateRoleMap::with_pointers`, record a refusal
  instead of inventing a fact, then measure the emitted candidate with at most
  two 6 GB captures.
- **Result, in one line:** the wiring is in place; the derivation succeeds on
  the real decoded ARM slice, the emitted tactic now contains both pointer
  facts (`read X14 s`, `read X15 s`), and the 6 GB capture is still `Residual`
  at **3 subgoals** — but at a **new** snapshot `fbc87587…` (10491 B) and a new
  artifact `7b83fa8b…` (415663 B).  Goal 0's post-simulation state now carries
  the two pointer conjuncts
  (`sum_s3 = word_add (word x) …`, `sum_s5 = word_add (word y) …`) and the
  hypotheses `read X14 s8 = sum_s3` / `read X15 s8 = sum_s5`; they are not yet
  discharged, so goal 0 does not close.  No cap fired.

## 1. Resources (`AGENTS.md` §7a)

At the start of the task:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          19          83           0          24         106
Swap:            125          35          90
$ cat /proc/pressure/memory
some avg10=0.95 avg60=0.45 avg300=0.49 total=1097164782
full avg10=0.95 avg60=0.45 avg300=0.47 total=1086688882
```

Immediately before the capture:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          20          83           0          22         104
Swap:            125          34          91
$ cat /proc/pressure/memory
some avg10=0.05 avg60=0.17 avg300=0.32 total=1097369482
full avg10=0.04 avg60=0.14 avg300=0.29 total=1086852667
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  151G  89% /mnt/1tb_kingston
$ tools/mem_guard.sh --cap 6G
mem_guard: available_gb=104 full_avg10=0.04 class=custom class_cap_gb=6 recommended_gb=32 chosen_gb=6 verdict=allow reason=ok
```

Available memory (104 GB) is far above `3 × 6G`; disk had 151 GB free.  One
capture ran under a 6 GB per-process cap, one at a time, no other proof build
running.

## 2. The wiring (the only `emit.rs` change)

Spliced into `src/tools/emit.rs` at the `madd` role-map assembly, immediately
after the two `Limb` roles are registered and before `assemble_madd_candidate`:

```rust
// XCII.212: attach the inner
// invariant's operand-pointer
// components, derived from the decoded
// `lsl`/`add`/`sub` setup and the two
// inner `ldr` address modes.  Every
// register, array and bound is read from
// `steps`, `kernel` and the role map; a
// shape the derivation cannot decode
// keeps the old invariant and is
// recorded, never guessed.
match arith_derive::derive_pointer_components(
    &steps,
    &kernel,
    &roles,
    &phase.counter,
) {
    Ok(pointers) => {
        roles = roles.with_pointers(pointers)
    }
    Err(refusal) => println!(
        "ROUTE_REASON reason=pointer-derivation-refused inner_counter={} detail={refusal}",
        phase.counter
    ),
}
```

`steps`, `kernel` and `roles` are the same values passed to
`assemble_madd_candidate`, and `phase.counter` is the inner phase's counter
token (`X10` in the decoded plan; the derivation normalises case).  No register
number, array token or routine name is spelled in the wiring: `X14`/`X15`, the
bases `x3`/`x5` and the inner index `x10` all come from the decoded `Step`s and
the role map.  An `Err` records the refusal and leaves `roles` unchanged, so
the old invariant is emitted and no pointer fact is invented.

The file was restored to HEAD after the editor reflowed it and the block was
spliced by script; `git diff --stat` reports only the intended hunk:

```
$ git --no-pager diff --stat
 src/tools/emit.rs | 24 ++++++++++++++++++++++++
 1 file changed, 24 insertions(+)
```

## 3. Emission probe (not a capture)

Before the capture, `emit` was rebuilt and run once on the same inputs (no HOL
process), to check the derivation against the runtime-decoded slice.  It
printed **no** `pointer-derivation-refused` line:

```
$ tools/cap.sh --timeout 300 4G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii212/probe/emitted.tactic
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=up counter=X9 head=0x10 test=0x84 ret=0x90
ROUTE_REASON reason=principal-loop principal=1 head=0x10 tail=0x88 test=0x84 counter=X9 direction=up carry=X7:adcs(["X6", "X7"]) nested=[1:X8:adc]
ROUTE_REASON reason=phase-detail idx=0 head=0x50 tail=0x70 test=0x70 counter=X10 dir=down loads=2 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x10 tail=0x88 test=0x84 counter=X9 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x90 decoded=0x90
ROUTE_REASON reason=madd-answer bytes=33844 count=p outer_head=pc + 0x10 outer_test=pc + 0x84 inner_head=pc + 0x50 inner_test=pc + 0x70 ret=0x90
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=33844 outer_composed=true summed=["X10"]
wrote .bench/xcii212/probe/emitted.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=415663
cap.sh: group=1990836 rc=0 sampled_group_peak_rss_kb=139580 max_process_vmhwm_kb=140680
```

The rendered facts:

```
$ grep -c "read X14 s" .bench/xcii212/probe/emitted.tactic
1
$ grep -c "read X15 s" .bench/xcii212/probe/emitted.tactic
1
$ grep -o "read X14 s = word_add (word [a-z0-9]*) ([^)]*" .bench/xcii212/probe/emitted.tactic
read X14 s = word_add (word x) (word (8 * ((MIN (i + 1
$ grep -o "read X15 s = word_add (word [a-z0-9]*)" .bench/xcii212/probe/emitted.tactic
read X15 s = word_add (word y)
$ sha256sum .bench/xcii212/probe/emitted.tactic
7b83fa8bb82ec32f6fae462d743302536ec2bae6172a9ec165d88dd1097bddb6  .bench/xcii212/probe/emitted.tactic
```

## 4. The capture (one run, verbatim)

```
$ tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
    --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 6G --timeout 1800 --workdir .bench/xcii212/final
=== emitter ===
$ emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /mnt/1tb_kingston/Tekmerion/.bench/xcii212/final/emitted.tactic
ROUTE_REASON reason=phase-detail idx=1 head=0x10 tail=0x88 test=0x84 counter=X9 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x90 decoded=0x90
ROUTE_REASON reason=madd-answer bytes=33844 count=p outer_head=pc + 0x10 outer_test=pc + 0x84 inner_head=pc + 0x50 inner_test=pc + 0x70 ret=0x90
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=33844 outer_composed=true summed=["X10"]
wrote /mnt/1tb_kingston/Tekmerion/.bench/xcii212/final/emitted.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=415663
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii212/final/emitted.tactic bytes=415663 sha256=7b83fa8bb82ec32f6fae462d743302536ec2bae6172a9ec165d88dd1097bddb6
manifest=library closure=complete hashed=6 unhashed=0 missing=0
note: completeness is relative to declared components, not proof of exhaustive system dependency closure
MANIFEST_library=complete
manifest=kernel closure=complete hashed=4 unhashed=0 missing=0
note: completeness is relative to declared components, not proof of exhaustive system dependency closure
MANIFEST_kernel=complete
manifest=execution closure=open hashed=13 unhashed=3 missing=0
note: completeness is relative to declared components, not proof of exhaustive system dependency closure
MANIFEST_execution=open
unhashed=findlib-stdlib-interfaces:/mnt/1tb_kingston/Tekmerion/.bench/hol-light/_opam/lib/ocaml
unhashed=system-linker:/usr/bin/ld
unhashed=system-libc
CAPTURE_PROBLEM_ID=3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd
CAPTURE_ATTEMPT_ID=156c0cb65d34852fe8112ad68336ac057d0fdca2c1e0f0aa7069befc00b0b338
=== capture exit rc=0 ===
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"156c0cb65d34852fe8112ad68336ac057d0fdca2c1e0f0aa7069befc00b0b338","subgoals":3,"snapshot_sha256":"fbc87587a8141554b6e07d6734485259704b6ce3aab648cbb60402bd7cd1ef86","snapshot_bytes":10491,"verified_close":false}
EMITTED_SUBGOALS=3
cap.sh: group=1990909 rc=20 sampled_group_peak_rss_kb=142140 max_process_vmhwm_kb=137296
```

One capture was run.  `rc=20` is the driver reporting `Residual`; the cap did
not fire (`max_process_vmhwm_kb=137296` under a 6 GB limit).  The problem id is
unchanged (`3827c297…`); the attempt id, artifact and snapshot are new because
the candidate changed.  A second identical run was not made: one binary, one
input set, no observed nondeterminism — it could only repeat this result.

## 5. The residual (verbatim from `.bench/xcii212/final/emitted.console`)

The snapshot is `fbc87587…` (10491 B), not XCII.209/210/211's `e9ac81a6…`
(9762 B): the emitted inner invariant changed.  Still **3 subgoals**.

The residual lists three goals.  Goal 0 (inner-body preservation) has **50**
hypotheses (`0..49`, the XCII.210 goal had 46, `0..45`) and its conclusion grew
from four conjuncts to six.  The two new conjuncts are the derived pointer
facts, and the simulator supplies the post-state register equalities:

```
 31 [`read X15 s8 = sum_s5`]
 32 [`read X14 s8 = sum_s3`]
...
 i' <= MIN (i + 1) m - ((i + 1) - n) /\
 sum_s3 = word_add (word x) (word (8 * (MIN (i + 1) m - i'))) /\
 sum_s5 =
 word_add (word y)
 (word (8 * ((i + 1) - MIN (i + 1) m) + 18446744073709551608)) /\
 word_sub (word (i' + 1)) (word 1) = word i' /\
 ((i' + 1) MOD 2 EXP dimindex (:64) = 1 <=> i' = 0)`
```

So goal 0's state now contains the pointer facts (as the two `sum_s3`/`sum_s5`
conjuncts plus the register hypotheses), but the tactic does not discharge
them; goal 0 does **not** close.  The invariant itself, printed in goal 1
(the inner `ensures` at `pc + 80`), carries both facts:

```
      (read X14 s =
       word_add (word x)
       (word (8 * (MIN (i + 1) m - (MIN (i + 1) m - ((i + 1) - n))))) /\
       read X15 s =
       word_add (word y)
       (word (8 * ((i + 1) - MIN (i + 1) m) + 2 EXP 64 - 8))) /\
      read X10 s = word (MIN (i + 1) m - ((i + 1) - n)))
```

The three remaining goals:

- **Goal 0** — inner-body preservation: 50 hypotheses; the six-conjunct
  conclusion above (accumulator equality, progress bound, the two pointer
  address equalities, the `word_sub` successor, the modulo flag).
- **Goal 1** — the inner entry obligation (`ensures` from the decoded entry at
  `pc + 16` to the invariant at `pc + 80`), whose target invariant is the one
  printed above (both pointer facts present); hypotheses `0..18`.
- **Goal 2** — the inner exit obligation (`ensures` to `pc + 132`) in the
  zero-trip case `MIN (i + 1) m - ((i + 1) - n) = 0`; hypotheses `0..18`.

The pointer facts are therefore in the *emitted* inner invariant and in goal
0's post-simulation state; the residual moved in exactly the way the XCII.210
analysis predicted, but the address equalities are left as conjuncts rather
than rewritten away.

## 6. Validation (actual output)

```
$ tools/cap.sh --timeout 900 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.56s
cap.sh: group=1993408 rc=0 sampled_group_peak_rss_kb=1982480 max_process_vmhwm_kb=764956
```

```
$ tools/cap.sh --timeout 1800 12G -- cargo test --offline > .bench/xcii212/probe/cargo-test.log 2>&1
$ echo "rc=$?"
rc=0
$ grep -c "test result: ok" .bench/xcii212/probe/cargo-test.log
139
$ grep -c "test result: FAILED" .bench/xcii212/probe/cargo-test.log
0
$ grep -cE "^error(\[|:)|panicked at" .bench/xcii212/probe/cargo-test.log
0
$ tail -3 .bench/xcii212/probe/cargo-test.log
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.05s

cap.sh: group=1994378 rc=0 sampled_group_peak_rss_kb=9107012 max_process_vmhwm_kb=1784168
```

(The 139 suites are the 138 of XCII.211 plus `xcii212_wiring`.)

The new suite:

```
$ tools/cap.sh --timeout 600 6G -- cargo test --offline --test xcii212_wiring
    Finished `test` profile [optimized + debuginfo] target(s) in 14.02s
     Running tests/xcii212_wiring.rs (target/debug/deps/xcii212_wiring-ddb9e15c7fcd281b)

running 3 tests
test the_emitter_derives_and_attaches_the_pointer_components ... ok
test the_wired_components_lower_into_the_runtime_invariant ... ok
test the_wired_facts_follow_the_decoded_registers ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=1987764 rc=0 sampled_group_peak_rss_kb=4333988 max_process_vmhwm_kb=3053984
```

The tests pin: the wiring calls `derive_pointer_components` with `&steps`,
`&kernel`, `&roles`, `&phase.counter` and attaches with `with_pointers`; the
refusal arm only records; the wiring block contains no quoted register or array
literal; the runtime case (`X10`) derives the two facts; renaming `x14`/`x15`
to `x20`/`x21` moves the rendered facts; and an undecoded load index is refused
with no fact emitted.

## 7. Files changed

- `src/tools/emit.rs` — one block at the `madd` role-map assembly: derive,
  attach, record a refusal (`ROUTE_REASON reason=pointer-derivation-refused`).
  24 added lines, no other hunk.
- `tests/xcii212_wiring.rs` (new) — 3 tests: the wiring shape and the
  literal-free origin, the runtime lower, and the decoded-register/refusal
  behaviour.
- `research/receipts/xcii212-wiring.md` (this file).

No `src/tools/arith_derive/*`, `src/bin/capture_outcome.rs`, `coverage.csv`,
`TODO.md`, HOL source, prelude, `.bench/hol-light-stamp3` or
`.bench/s2n-bignum-bench` was changed.

## 8. Stop condition

One capture, reported verbatim in §4; the cap did not fire.  The exact residual
is `Residual`, 3 subgoals, snapshot `fbc87587…`, artifact `7b83fa8b…`
(415663 B).  The pointer facts now appear in the emitted inner invariant and in
goal 0's post-state (hypotheses 31/32 and the `sum_s3`/`sum_s5` conjuncts), but
goal 0 does not close: the address equalities remain as goal conjuncts.  The
next experiment is a tactic change to discharge them, not another capture of
this candidate.
