# XCII.396 — the madd inner-loop pointer invariants, and the exact C0 residual

**Status.** `tools/x86_madd_exit.capture.ml` now carries the two inner-loop pointer
invariants that the decoded operand reads go through (`R12`, `R11`) and proves them in
the PADOWN **initial** and **body** obligations; the exit obligation consumes them from
its precondition. The two false inner-exit stability claims are replaced by the decoded
store/carry construction. The committed harness still fails closed at **3** goals
(`MANDATORY_CONSERVATION_REFUSED count=0`, `HARNESS_FAIL_CLOSED remaining_goals=3`,
`rc=2`), the same count as the baseline, and **C0 is not closed**. No `CheckedVerdict` was
produced, so coverage stays **255/898**; **256 is not claimed**.

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          65          14           0          45          59
```

59 GB available (> 3× the 12G cap). One HOL process at a time; the stamped kernel
`.bench/hol-light-stamp3` was reused (no rebuild); prelude `.bench/xcii34/gen`;
`RUNTO=2400`; every allocating step through `tools/cap.sh 12G`. The authoritative run
(`.bench/xcii364/xcii396/authoritative`, byte-identical to the committed
`tools/x86_madd_exit.capture.ml`) prints:

```
cap.sh: group=3534195 rc=0 sampled_group_peak_rss_kb=172548 max_process_vmhwm_kb=160244
cap.sh: group=3534287 rc=0 sampled_group_peak_rss_kb=30412 max_process_vmhwm_kb=23920
cap.sh: group=3534322 rc=2 sampled_group_peak_rss_kb=444924 max_process_vmhwm_kb=444924
```

Peak ≈ 445 MB, far under 12G; **no cap fired**. The baseline run of the unchanged
`8a720cf` file (`.bench/xcii364/xcii396/base`) printed
`cap.sh: group=3503016 rc=2 sampled_group_peak_rss_kb=431852 max_process_vmhwm_kb=431852`
and `PNEZERO_REMAINING=3`.

## 2. The pointer invariants: source, statement, where each is proved

Both decoded `lea`s are at the head of the inner loop (object offsets; the harness pc is
4 bytes below the object offset, so trimmed 0x43/0x47):

```
47: lea (%rcx,%rax,8),%r12        ; r12 = x + 8*rax
4b: lea -0x8(%r9,%rdx,8),%r11     ; r11 = y + 8*rdx - 8
```

with `rax = max(0,(i+1)-n)` (`mov rax,r10` 0x28, `sub rax,r8` 0x2b, `cmovb rax,r15` 0x2e,
`r15 = 0` from 0x22) and `rdx = (i+1) - min(i+1,m)` (`mov rbx,rbp` 0x32, `cmp` 0x35,
`cmovb rbx,r10` 0x38 = min, `mov rdx,r10` 0x3c, `sub rdx,rbx` 0x3f). The body advances the
x pointer with `add $0x8,%r12` at object 0x58, reads x with `mulq (%r12)` at 0x54 and y
with `mov (%r11,%rbx,8),%rax` at 0x50 (`rbx` = the remaining pass count `p1`), and never
writes `R11`. These are the x86 counterparts of X14/X15 in the generated ARM reference
`.bench/xcii34/gen/X245_t_000.ml`:

```
read R12 s = word_add (word x) (word (8 * (MIN (i+1) m - p1)))
read R11 s = word_add (word y) (word (8 * ((i+1) - MIN (i+1) m) + (2 EXP 64 - 8)))
```

The PADOWN invariant now carries them (after `read RBX s = word p1`), and all three
obligations discharge them:

| obligation | how |
|---|---|
| **initial** (3.1, prologue pc+0x1e → pc+0x4c) | the 14-step prologue simulation keeps `R11`,`R12`, giving the two `lea` results as the goal; new lemmas `INIT_R12_VAL` (evaluates the `cmovb`-selected `rax` to `(i+1)-n`) and `INIT_R11_VAL` (evaluates `rbx`/`rdx` to `(i+1)-min(i+1,m)`) plus `MIN_SUB_ID` (`a < b ==> b-(b-a)=a`) close both. The initial obligation now has **8** conjuncts and **closes** (it left a residual in the XCII.393 scratch attempt, which is what had held the goal count at 4). |
| **body** (3.2, pc+0x4c → pc+0x65) | `R11` is unchanged by the body, so its conjunct is discharged by the existing `ASM_REWRITE_TAC`; `R12` reduces to the word identity `word_add (word_add (word x) (word (8*(min-(i'+1))))) (word 8) = word_add (word x) (word (8*(min-i')))`, proved from `GSYM WORD_ADD`/`ADD_ASSOC` and `i'+1 <= N` (arithmetic only). The body goal now has **6** top-level conjuncts (C0..C5); C1–C5 close, C0 remains. |
| **exit** (3.4, p1 = 0) | the invariant at `p1 = 0` supplies both facts; they are part of the exit goal's precondition (`read R12 s = word_add (word x) (word (8 * MIN (i+1) m))`, `read R11 s = …`). No new hypothesis. |

## 3. Per-goal table (authoritative run, verbatim)

| # | goal | `TSIZE` / `HYPS` | disposition |
|---|---|---|---|
| 0 | zero-trip outer body (`ensures`, deliberate `ALL_TAC`) | 1481 / 19 | open, unchanged |
| 1 | C0 (per-iteration accumulator congruence, below) | 1115 / **280** | open (was 269 hyp: the pointer facts are now in context) |
| 2 | inner exit (`ensures`, pc+101 → pc+124) | 2136 / 23 | open |

`PNEZERO_REMAINING=3`; `MANDATORY_CONSERVATION_REFUSED count=0`; `HARNESS_FAIL_CLOSED
remaining_goals=3`; `rc=2`. The count never rises above 3.

## 4. C0: the exact remaining identity

After the `c4` lane is zeroed (`C4_PREFIX_INDEX`), the committed harness leaves C0
verbatim as

```
val sum_s4 + 2^64 * val sum_s5 + 2^128 * val sum_s6 + 2^192 * nsum {j | j < N_i - i'} c4 j
  = 2^64 * h0 + l0 + nsum {j | j < N_i - i'} (bigdigit b (i - ((i+1)-n+j)) * bigdigit a ((i+1)-n+j))
```

with `N_i = MIN (i+1) m - ((i+1) - n)`. Separating the successor term
(`NSUM_APPEND_ONE`) and using `C4_PREFIX_INDEX` on the suffix leaves the single
real-arithmetic identity

```
(&val sum_s4 + 2^64*&val sum_s5 + 2^128*&val sum_s6)
- (2^64*&h0 + &l0 + &(prefix nsum) + &(bigdigit b (i-K))*&(bigdigit a K))
= -(2^192 * &(bitval carry_s6)),     K = MIN (i+1) m - (i'+1)
```

which is `final_arith`'s conclusion under the prescriptions in the brief, instantiated to
the x86 words the body simulation actually produces:

| lemma var | x86 instantiation | available fact |
|---|---|---|
| `s5 s6 s7` | `val sum_s4`, `val sum_s5`, `val sum_s6` | the `add/adc/adc` results |
| `x6 x7 x8` | `val (read R13 s0)`, `val (read R14 s0)`, `val (read R15 s0)` | pre-store accumulator |
| `b6 b7 b8` | same as `x6 x7 x8` | — |
| `mu mh` | `val mullo_s2`, `val mulhi_s2` | `mulq` result words |
| `c5 c6 c7` | `bitval carry_s4`, `bitval carry_s5`, `bitval carry_s6` | the three-step carry chain |
| `SH` | `&(prefix nsum)` | pre-state accumulator equation at `s0` |

The three carry equations are present in real form in the body context, e.g.
`&2^64 * &(bitval carry_s6) + &(val sum_s6) = &(val (read R15 s0)) + &(bitval carry_s5)`,
and the pre-state equation is a num equation whose real image needs
`REAL_OF_NUM_ADD/MUL/POW` plus `2*64 = 128`. Two further pieces are needed and were
located, not yet wired:

1. the **product identity in `bigdigit` form**,
   `&(bigdigit b K) * &(bigdigit a K') = &(val mullo_s2) + 2^64 * &(val mulhi_s2)`,
   which follows from the `mulq` step equation (`H190` in the run) by rewriting the y
   read with the `y_src` fact and `val (word (bigdigit _ _)) = bigdigit _ _`
   (`VAL_WORD`, `BIGDIGIT_BOUND`);
2. the local `int_from_diff` lemma names its carry `carry_s7` while the decoded top
   `adc` produces `carry_s6` (`dec %rbx` does not touch CF), so the lemma must name
   `carry_s6`.

The XCII.393 scratch run had already proved the product address bridge and the
`bigdigit`/`val` sum bridge (`NSUM_EQ` + `BIGDIGIT_BYTES64_VAL`) and then failed only at a
cost-blind `REAL_ARITH_TAC`; the identity above is what remains, and it is expressible as
the `final_arith` instance. **Not closed in this timebox; the harness is left at the
baseline 3 goals.**

## 5. Inner exit: the store/carry construction (replaces the false claims)

The exit steps from pc+101 are `jne` (s1), `add %r13,(%rsi)` store (s2),
`adc $0,%r14` (s3), `adc $0,%r15` (s4), `mov %r14,%r13` (s5), `mov %r15,%r14` (s6),
`add $8,%rsi` (s7). Hence `read R14 s4 = read R14 s1` and `read R15 s5 = read R15 s1`
were **false** (R14 changes at s3, R15 at s4). They are replaced, in code, by

```
read R14 s3 = word_add (read R14 s2) (word (bitval (read CF s2))) /\
read R15 s4 = word_add (read R15 s3) (word (bitval (read CF s3))) /\
read R13 s7 = read R14 s4 /\ read R14 s7 = read R15 s5 /\
read R15 s7 = read R15 s5 /\ read RSI s7 = word_add (read RSI s6) (word 8)
```

which is **proved** (`ASM_REWRITE_TAC` over the kept step equations; no new hypothesis).
With it, a scratch run that lets the block continue (`EXIT_CONJ N=3`) decomposes the exit
postcondition into its three real conjuncts:

```
C0 read RBP s7 = word m
C1 word_add (word_add (word z) (word (8*i))) (word 8) = word_add (word z) (word (8*(i+1)))
C2 2^(64*(i+1)) * (2^64*val (word_add (read R15 s0) (word (bitval (2^64 <= val (read R14 s0) + 0 + bitval (2^64 <= val (read (memory :> bytes64 (word z+8i))) s1) + val (read R13 s0))))))
   + val (word_add (read R14 s0) (word (bitval (…same…))))
   + mem(z) s7 + 2^192 * Σc4 = c + Σ products
```

C1 is the `add $8,%rsi` offset, C2 is the decoded store/carry conservation. **C0 is not
derivable from the PADOWN invariant**: the invariant carries no `read RBP s = word m`, and
the exit precondition has no other source for it, while the outer invariant at `i+1`
requires it. That is a third register fact the invariant is missing (a parameter register,
stable across both loops), and it is recorded here rather than added unrequested.

Because C2 is still open, the block is wrapped with `THEN NO_TAC` (the file's existing
idiom for "a partial success must not leave extra goals"): the block's progress is proved
but a non-closing result reverts, so the goal count stays 3.

## 6. Fail-closed / refusal

```
===MANDATORY_CONSERVATION_REFUSED count=0===
===HARNESS_FAIL_CLOSED remaining_goals=3===
===END===
```

and the process exits `rc=2`. No mandatory obligation is wrapped in `TRY`; no goal is
closed by assumption, and no hypothesis was added to the invariant.
