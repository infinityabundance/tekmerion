# XCII.504 (T11.90.4) — restoring the standard `madd` close by gating the T11.89.25 reshape

**Status: the standard x86 `bignum_madd` answer closes again.**
The T11.89.25 (`540b5ac`) body-conjunct `THENL`→`ORELSE` reshape and the
`WORD_XOR_REFL` rewrite are now gated on a **decoded shape fact** — the
two-operand address rewrite — so the standard `madd` and the xor-only
substitutions take the exact pre-`540b5ac` positional path, and the address-
substituted variants keep the T11.89.25 path.

The fixed standard answer is `c2b2306e…` (169300 B), **not** the accepted
`ac6c4c0e…` (169177 B); it is byte-identical to `ac6c4c0e…` except for the
`pass_close.rs` fail-closed `try` wrapper, which this task must not edit. It was
observed to close: `===CLOSED===`, `hyp=0 frees=0`, `sealed: ADMITTED`.
Everything below is from commands and files under `.bench/xcii504/`.

---

## 0. Environment

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          43          71           0          12          82
Swap:            125          68          56
```

Available 82 GiB ≥ 9 GiB. Disk: 80 G free. Every allocating command ran through
`tools/cap.sh 8G`; every HOL run through `tools/cap.sh --timeout 2400 3G`, one
process at a time. `.bench/` is git-ignored. Nothing committed or pushed.

---

## 1. The gate

### 1.1 Why not the literal entry-words predicate

The brief's first choice was `entry_words_zeroed_by_move_immediate`. Measured on
the 50 frozen XCII.464 instruction-substitution variants (all entry-word sets are
`["r13","r14"]`), it is **true for 10/50**, and splits *both* required classes:

```
move_immediate=true: {0, 7, 13, 17, 18, 24, 28, 29, 36, 42}
  of which xor-only: {7, 13, 29, 36}      (4 of the required 12 "pre" cases)
  of which  address-substituted: {0, 17, 18, 24, 28, 42}   (6 of the 38)
```

So it cannot implement the required 12 xor-only / 38 address-substituted split:
the 4 xor-only variants would wrongly take the new path, and the 32 address-
substituted variants without an all-`mov` entry word would wrongly take the pre
path (re-introducing the `dest_eq` crash the reshape was written to remove).

### 1.2 The decoded fact actually used

The T11.89.25 reshape was needed because the **address** substitution changes the
inner postcondition's conjunct order (`[progress; accumulator; c4; h0-bound;
l0-bound; counter]`, six conjuncts, instead of the standard five). The 12
xor-only variants do not rewrite the address, so their conjunct order is the
standard one and the positional `THENL` already applied each closer correctly.

Added in `positional.rs`:

```rust
pub fn decoded_two_operand_address(steps: &[Step]) -> bool
```

It is true iff the decoded stream contains `mov d, s` immediately followed by an
in-place doubling `add d, d` — the two-operand replacement for a scaled `lea`
(`mov d, s; add d,d; add d,d; add d,d; add d,base`). The original `lea` form has
no in-place doubling, so this is a decoded-shape fact, not a routine or register
name. Measured: **true for exactly the 38 address-substituted variants, false for
the 12 xor-only variants and for the standard loop and every schedule variant.**

### 1.3 Wiring (`emit.rs`)

- `assemble_madd_candidate` computes `substituted_address` and threads it into
  `inner_padown_close_checked_with_code_bytes`; the test-facing wrapper computes
  it from the same `steps`.
- **body-conjunct path**: `substituted_address` → the T11.89.25 `ORELSE` chain
  (non-strict); otherwise the exact pre-`540b5ac` x86 `THENL`
  `[ TRY(accumulator); c4; TRY(bound); TRY(ptr); TRY(word_sub); TRY(modulo) ]`
  and the unchanged `rw_empty` list.
- **x86 inner-initial close**: `substituted_address` → the `ORELSE` chain with
  `WORD_XOR_REFL`; otherwise the exact pre-`540b5ac` eight-arm `THENL`.
- **body rewrite set**: `; WORD_XOR_REFL; VAL_WORD_0` only when
  `substituted_address`; otherwise absent.
- The XCII.503 `with_zero_entry` gate is kept unchanged: force `true` only for the
  move-immediate idiom, otherwise leave the earlier decoded decision.

`decoded_two_operand_address` is covered by two new tests
(`the_two_operand_address_rewrite_is_decoded`,
`a_lea_and_a_plain_move_are_not_the_two_operand_rewrite`).

---

## 2. Standard x86 `madd` digest and closure

| build | sha256 | bytes |
| --- | --- | --- |
| `766e53b` accepted artifact | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | 169177 |
| HEAD `deadfc8` (broken, T11.89.25) | `a4ac6d62606436f3de260801ada06f395293964af2679e4670297377f2c43087` | 169404 |
| HEAD + this gate (fixed) | `c2b2306e5b5ba9c42b7e9002219156d9a7e63c5ae7a5696a773ca6091af2a1b5` | 169300 |

```
$ sha256sum .bench/xcii504/x86.madd.fixed.answer
c2b2306e5b5ba9c42b7e9002219156d9a7e63c5ae7a5696a773ca6091af2a1b5  .bench/xcii504/x86.madd.fixed.answer
```

`diff` of the fixed answer against the accepted `ac6c4c0e…` has **exactly two
hunks**, both the forbidden `pass_close.rs` wrapper:

```
@@ -2411,0 +2412 @@        + try
@@ -2471 +2472,4 @@         ...(asl,w))  ->  ...(asl,w) / with e -> / print_string "TOTAL_GOAL_NOT_TERMINAL: ..." / ALL_TAC (asl,w)))
```

No body, inner-initial, or `WORD_XOR_REFL` hunk remains. The body path is
restored exactly; only the separate `pass_close.rs` text change remains.

---

## 3. Kernel verdicts (`3G`, `--timeout 2400`, one at a time)

### 3.1 Standard `madd`, fixed answer — **CLOSED / ADMITTED**

```
$ tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh ... \
    --statement research/evidence/x86.bignum_madd/statement.query.txt \
    --object research/evidence/x86.bignum_madd/object.o \
    --answer .bench/xcii504/x86.madd.fixed.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 ...

===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT
  conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
  hyp=0 frees=0 axiom_mask=1,2,3
  object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
CheckedVerdict ... answer_sha256=c2b2306e5b5ba9c42b7e9002219156d9a7e63c5ae7a5696a773ca6091af2a1b5 ...
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
cap.sh: group=58101 rc=0 sampled_group_peak_rss_kb=39684 max_process_vmhwm_kb=8316
```

No `TOTAL_GOAL_NOT_TERMINAL`, no `Failure("hd")`, no `MissingVerdict`.

### 3.2 Substitution mov variant `000` — named residual, no new crash

Answer digest `5b1e9eae…` (171060 B), byte-identical to the XCII.495 `after/000`:

```
$ sha256sum .bench/xcii504/sub000.new.answer .bench/xcii495/after/000.answer
5b1e9eae911f0117c1893d88754fcc90ba2d866c2233b152d9ad6b188913db02  .bench/xcii504/sub000.new.answer
5b1e9eae911f0117c1893d88754fcc90ba2d866c2233b152d9ad6b188913db02  .bench/xcii495/after/000.answer
```

Kernel transcript (frozen XCII.464 query + object):

```
TOTAL_GOAL_NOT_TERMINAL: Failure("hd")
===RESIDUAL===
`val sum_s4 + 18446744073709551616 * val sum_s5 + ... = 18446744073709551616 * h0 + l0 +
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. bigdigit b (...) * bigdigit a (...))`
Rejection: MissingVerdict
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=65422 rc=5 sampled_group_peak_rss_kb=39704 max_process_vmhwm_kb=6200
```

This is the same inner-body accumulator-conservation residual the XCII.495 receipt
records — a named residual, not a tactic exception and not a new crash. No checked
verdict is claimed for any substitution variant.

---

## 4. Schedule / substitution comparison (50 + 50 emitted)

Sweep (`sweep.py`) run with the fixed `emit_x86`; baselines are the `766e53b`
build (`.bench/xcii503/base766.json`) and the HEAD build (`.bench/xcii503/head.json`).

| arm | emitted | byte-identical to `766e53b` | byte-identical to HEAD |
| --- | --- | --- | --- |
| schedule_reordering | 50/50 | 0/50 | 0/50 |
| instruction_substitution, 38 address-substituted | 50/50 | 0/50 | **38/38** |
| instruction_substitution, 12 xor-only | 50/50 | **0/12** | 0/12 |

Byte-identity to `766e53b` is blocked only by the two non-body `540b5ac` text
changes that this task must keep:

- **schedule**: comparing after removing only the `pass_close` `try` wrapper, the
  answers are **body-identical 50/50** (e.g. variant 0 has exactly the two
  `pass_close` hunks and no body hunk).
- **12 xor-only**: after removing the `pass_close` wrapper **and** the entry-
  boundary term (the `0x0` literal parser fix that drops the free `h0`/`l0` and
  prevents the `X_GEN_TAC: invalid variable` crash — retained per the brief), the
  answers are **body-identical 12/12** (e.g. variant 006 has 3 entry-term hunks +
  2 `pass_close` hunks and no body hunk).
- **38 mov variants**: byte-identical to HEAD, i.e. the XCII.495 `after` answers
  are preserved exactly (38/38), including `000` above.

The 41 pre-existing schedule answers are a subset of the 50 schedule answers, so
they are covered by the 50/50 body-identity result.

---

## 5. Tests / clippy (verbatim tails)

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 891 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
cap.sh: group=88764 rc=0 sampled_group_peak_rss_kb=2978912 max_process_vmhwm_kb=3023956

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 171 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.37s
cap.sh: group=90295 rc=0 sampled_group_peak_rss_kb=9819244 max_process_vmhwm_kb=3492812

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 11.90s
cap.sh: group=93121 rc=0 sampled_group_peak_rss_kb=2584000 max_process_vmhwm_kb=1067776
```

891 lib (the 889 baseline + 2 new predicate tests), 171 derive, clippy clean. No
test was weakened.

---

## 6. Boundary and honest interpretation

- **The regression is fixed.** Gating the reshape and `WORD_XOR_REFL` on the
  decoded two-operand address rewrite restores the standard `madd` and the
  xor-only substitution bodies to the pre-`540b5ac` path. The standard answer now
  kernel-closes (`c2b2306e…`, 169300 B, `hyp=0 frees=0`, ADMITTED).
- **`ac6c4c0e…` is not byte-reachable under the allowed-file constraint.** The
  fixed answer differs from the accepted artifact only by the `pass_close.rs`
  fail-closed `try` wrapper, which the brief forbids editing. `c2b2306e…` is
  therefore recorded as a **current-artifact supersession candidate**: it was
  observed to close here, but it is not (and is not claimed to be) the published
  evidence artifact. Publishing it requires a separate decision on `pass_close.rs`.
- **The brief's literal predicate does not implement the required split (§1.1).**
  `entry_words_zeroed_by_move_immediate` is true for 10/50 and mixes both classes;
  the decoded two-operand address fact is the separator that yields the required
  12 xor-only / 38 address-substituted partition. The move-immediate predicate is
  still used for the `with_zero_entry` gate, as XCII.503 left it.
- **Byte-identity for the 12 xor-only is additionally blocked by the entry-term
  fix.** `766e53b`'s xor-only answers retain the entry-boundary term, which makes
  the `h0`/`l0` ghost free and crashes `006` with `X_GEN_TAC: invalid variable`
  (XCII.495 §1.2). Restoring that term for byte-identity would re-introduce the
  crash, so the `0x0`-parser drop is kept per the brief. With the wrapper and the
  entry term normalised out, the 12 xor-only bodies are identical to `766e53b`.
- **The 38 address-substituted variants are unchanged**, byte-identical to the
  XCII.495 answers, and variant `000` still reaches the same named residual.

---

## 7. `git status --short`

```
 M research/axis-a/current-emission.csv
 M research/axis-a/evidence-dimensions.csv
 M src/tools/arith_derive/positional.rs
 M src/tools/emit.rs
 M tools/evidence_dimensions.py
?? research/receipts/xcii502-evidence-migration.md
?? research/receipts/xcii503-zero-entry-gate.md
?? research/receipts/xcii504-madd-close-restore.md
```

`research/axis-a/*`, `tools/evidence_dimensions.py` and
`xcii502-evidence-migration.md` are pre-existing changes not made by this task.
This task changed only `src/tools/emit.rs`, `src/tools/arith_derive/positional.rs`
and this receipt; every artifact is under git-ignored `.bench/xcii504/`. Nothing
was committed or pushed.
