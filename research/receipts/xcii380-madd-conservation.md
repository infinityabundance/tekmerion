# XCII.380 / T11.65.6 — the madd conservation residual: kernel lemma, typed refusal, and the exact residual

Scope: branch `staging`, one capped HOL process at a time (`tools/cap.sh`), no
sealed target, no full-candidate run. This receipt covers T11.65.6 only.

Resource record taken before any run:

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          27          52           0          46          97
$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.2T  114G  91% /mnt/1tb_kingston
```

97 GB available ≥ 3 × 12 GiB, 114 GB free > 3 GB. Exactly one proof process at a
time; every allocating step through `tools/cap.sh` at `12G`. No cap was raised;
no cap fired; no timeout fired.

## 1. Reproduction (the committed harness, before this change)

```
$ cd /mnt/1tb_kingston/Tekmerion
$ D=.bench/xcii380/repro; rm -rf "$D"; mkdir -p "$D"
$ cp tools/x86_madd_exit.capture.ml "$D/capture.ml"; : > "$D/capture.mli"
$ RUNTO=1800 .bench/xcii364/s1probe/build_run_dir.sh "$D"
```

Measured:

```
cap.sh: group=2425608 rc=0 sampled_group_peak_rss_kb=362144 max_process_vmhwm_kb=363168
=== preprobe run exit rc=0 ===
PNEZERO_REMAINING=9
```

This matches `research/receipts/xcii374-madd-exit.md` §5/§7 exactly: nine open
goals, the `c4` overflow sum the first remaining mathematical obligation.

## 2. (a) An unclosed mandatory conservation obligation now refuses explicitly

The harness previously reported an unclosed obligation only through the
downstream goal-count (`seqapply`) or, after XCII.374, swallowed it under `TRY`.
Both are silent about *which* obligation failed. The harness now carries a
`record_conservation_refusal` tactic. It is applied *at the point of the exit
conservation obligation* (the `CONJ1` premise), and it

* prints a typed marker naming the obligation and the failing goal with its
  hypothesis count, and
* records the refusal so the process exits non-zero.

Verbatim from the run that produces the residual (§4):

```
MANDATORY_CONSERVATION_UNCLOSED name=cons-exit HYPS=46 CONCL=2 EXP (64 * p) * (2 EXP 64 * val (read R14 s3) + val cout) + read (memory :> bytes (word z,8 * p)) s3 = c + nsum {k | k < p} (\k.      2 EXP (64 * k) *      nsum {i,j | i < m /\ j < n /\ i + j = k} (\(i,j). dA i * dB j))
...
===MANDATORY_CONSERVATION_REFUSED count=1===
===HARNESS_FAIL_CLOSED remaining_goals=8===
===END===
```

`rc=2`. The goal-count check is *not* made independent of the obligation: the
refusal is recorded from the obligation itself, and the process additionally
fails closed on any remaining goal, so an extra goal can never become silent
success. There is no `seqapply` in the output.

## 3. (b) The kernel lemma for the `c4` prefix

Added to `tools/conservation_check.ml` (four claims, `hyps=0`, mask `[1;2;3]`):

```hol
WEIGHTED_NSUM_PREFIX_ZERO
  !(w:num->num) (c4:num->num) (N:num->num) K:num.
    (!r. r < K ==> (!k. k < N r ==> c4 k = 0))
    ==> nsum {r | r < K} (\r. w r * nsum {k | k < N r} (\k. c4 k)) = 0

WEIGHTED_NSUM_GLOBAL_PREFIX_ZERO
  !(w:num->num) (c4:num->num) (N:num->num) K Top:num.
    (!t. t < Top ==> c4 t = 0) /\ (!r. r < K ==> N r <= Top)
    ==> nsum {r | r < K} (\r. w r * nsum {k | k < N r} (\k. c4 k)) = 0

MADD_C4_SUM_ZERO
  !m n p (c4:num->num).
    (!r. r < p ==> (!k. k < (MIN (r + 1) m) - ((r + 1) - n) ==> c4 k = 0))
    ==> nsum {r | r < p}
          (\r. 2 EXP (64 * r) *
               nsum {k | k < (MIN (r + 1) m) - ((r + 1) - n)} (\k. c4 k)) = 0

MADD_C4_OVERFLOW_ZERO
  !m n p (c4:num->num).
    (!r. r < p ==> (!k. k < (MIN (r + 1) m) - ((r + 1) - n) ==> c4 k = 0))
    ==> 2 EXP (3 * 64) *
        nsum {r | r < p}
          (\r. 2 EXP (64 * r) *
               nsum {k | k < (MIN (r + 1) m) - ((r + 1) - n)} (\k. c4 k)) = 0
```

`WEIGHTED_NSUM_GLOBAL_PREFIX_ZERO` is the intended outer-invariant form: one
global prefix `t < Top` covering every pass (`N r <= Top`) makes the whole
weighted sum vanish. `MADD_C4_OVERFLOW_ZERO` is the goal's exact shape (the
`2 EXP (3*64)` factor and the harness's `(MIN (r+1) m) - ((r+1) - n)` index).
Every proof uses only `NSUM_EQ_0` and `nsum`; no hypothesis survives.

Verbatim kernel run (the existing stamped image, no rebuild):

```
$ tools/cap.sh --timeout 900 12G -- \
    bash -c 'cat tools/conservation_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh'
```

```
WEIGHTED_NSUM_PREFIX_ZERO hyps=0 stamp=[1; 2; 3]
WEIGHTED_NSUM_GLOBAL_PREFIX_ZERO hyps=0 stamp=[1; 2; 3]
MADD_C4_SUM_ZERO hyps=0 stamp=[1; 2; 3]
MADD_C4_OVERFLOW_ZERO hyps=0 stamp=[1; 2; 3]
===CONSERVATION_FOLD_OK===
cap.sh: group=2783255 rc=0 sampled_group_peak_rss_kb=249168 max_process_vmhwm_kb=237376
```

## 4. (4) The two pre-existing false obligations

### 4.1 `GOAL_1`: false RIP equality — a wrong simulation count (`1--1` → `1--7`)

The initial obligation runs from the entry `pc + 0xa` to the outer head
`pc + 0x1e`. `define_trimmed` drops the leading `endbr64` (−4 bytes), so the
trimmed program is

```
pc+0x0a  mov rbp,rdx      (raw 0x0e)
pc+0x0d  xor rax,rax
pc+0x10  test rdi,rdi
pc+0x13  je  pc+0x84      (not taken for p != 0)
pc+0x15  xor r14,r14
pc+0x18  xor r13,r13
pc+0x1b  xor r10,r10
pc+0x1e  <outer head>
```

That is **seven** instructions. The harness ran `X86_SIM_TAC (1--1)`, which
stopped at `pc + 0x0d` and produced the false equality
`word (pc + 13) = word (pc + 30)`. Corrected to `(1--7)`. The corrected run
introduces one true word identity at init (`word z = word_add (word z) (word 0)`,
the `k = 0` instance of the corrected `RSI` frame), closed by `CONV_TAC
WORD_RULE`. The false RIP goal is gone.

### 4.2 `GOAL_2`: stale `RSI`/`RDX` frame

The code executes `add rsi,0x8` (raw 0x7c) at the end of every outer pass, and
`mov rdx,r10` (raw 0x3c) inside every pass. The outer invariant nevertheless
carried `read RDX s = word m` and `read RSI s = word z` unchanged, so the body
"preservation" was false for every pass after the first. Corrected, in the
**outer** invariant only:

```
-  read RBP s = word m /\ read RDX s = word m /\ read RSI s = word z
+  read RBP s = word m /\ read RSI s = word_add (word z) (word (8 * k))
```

`RSI` now tracks the destination pointer `z + 8*k` (the code's `add rsi,8`).
`RDX` is dropped: the body re-initialises it with `mov rdx,r10`, so no
`k`-indexed frame exists (it is `m` at `k = 0` and `k` afterwards). This is a
genuine invariant correction, not a tactic.

(The inner PADOWN invariant carries the same `RSI`/`RDX`/`R10` stale shapes; it
is inside a `TRY`-guarded body proof and is **not** corrected here — see §6. It
is the same class of defect and needs the same re-derivation of the inner
frame, which is a proof-design change.)

## 5. Goal count before / after

| | goals | the false RIP goal | the stale outer `RSI` frame |
|---|---|---|---|
| committed harness (XCII.374) | 9 | present | present |
| after §4 (this change) | 8 | gone | corrected (outer) |

The eight remaining goals are the pre-existing body/back-edge/exit residuals
(the body's inner frame, the back-edge counter, the store isolation, the
`CONJ1` conservation, and its mod consequence). `PNEZERO_REMAINING=8`.

## 6. (d) The exact residual

The theorem does **not** close. The first remaining mathematical obligation is
the exit conservation, reproduced verbatim with its typed marker and hypothesis
count:

```
MANDATORY_CONSERVATION_UNCLOSED name=cons-exit HYPS=46 CONCL=
2 EXP (64 * p) * (2 EXP 64 * val (read R14 s3) + val cout)
+ read (memory :> bytes (word z,8 * p)) s3
= c + nsum {k | k < p}
      (\k. 2 EXP (64 * k) *
           nsum {i,j | i < m /\ j < n /\ i + j = k} (\(i,j). dA i * dB j))
```

The available hypothesis (the outer conservation) is the same equation with the
extra summand `2 EXP (3*64) * nsum {r < p} (2 EXP (64*r) * nsum {k < N_r} (c4 k))`
on the left. Cancelling it needs exactly

```
2 EXP (3*64) * nsum {r | r < p} (2 EXP (64*r) * nsum {k < N_r} (c4 k)) = 0
```

which is `MADD_C4_OVERFLOW_ZERO` (§3) **provided the prefix
`!r. r < p ==> !k. k < N_r. c4 k = 0` is available**. It is not, because `c4`
is a *free* `num -> num` carried only in the branch-split invariant. For an
arbitrary `c4` the prefix cannot be established at init (the invariant's `k = 0`
obligation would have to prove `c4 t = 0` for all `t < Top` with no constraint
on `c4`), so adding it as a conjunct or assuming it would be unsound.

The legitimate closure is therefore **not** to add an unprovable prefix, but to
*define* `c4` as the accumulator's fourth word and discharge the prefix from the
range bound. That bound is already a generic kernel theorem in
`tools/bigdigit_correspondence.ml`:

* `CARRY_ZERO_FROM_BELOW_WINDOW` : `A = B^3 * c4 + low /\ A < B^3 ==> c4 = 0`
* `X86_MADD_C4_ZERO_FROM_RANGE`  : the same with the concrete
  `A <= 6277101735386680763155224689365789489249393205895336296445`
  (`B^3 - 2*B^2 + 4*B - 3`, `B = 2 EXP 64`).

Wiring that definition into the harness (so `c4` is the machine's overflow, and
the per-pass prefix is the range certificate rather than a free slack) is the
remaining proof-design step. It is the certificate path the TODO names; it is
not a tactic change, and it was not completed here.

`seqapply` is absent; the harness exits `2` with the typed refusal.

## 7. Adjudication

No `CheckedVerdict` and no dependency-closed replay, because the object does not
close. The adjudicator path was **not** run; no count is asserted from it. The
accepted count stays **255** for this item; 256 is claimable only from a
`CheckedVerdict` with `hyp=0` and axiom mask `[1;2;3]` on the closed object.

## 8. Authoritative harness run (this change)

```
$ D=.bench/xcii380/run5; rm -rf "$D"; mkdir -p "$D"
$ cp tools/x86_madd_exit.capture.ml "$D/capture.ml"; : > "$D/capture.mli"
$ RUNTO=1800 .bench/xcii364/s1probe/build_run_dir.sh "$D"
```

```
cap.sh: group=2820620 rc=2 sampled_group_peak_rss_kb=362928 max_process_vmhwm_kb=362928
=== preprobe run exit rc=2 ===
```

73 s, peak ≈ 354 MiB, well under `12G`; no cap fired; no timeout. `grep -c
seqapply` = 0. The typed marker fires once (`count=1`), `PNEZERO_REMAINING=8`.

## 9. Files

- `tools/conservation_check.ml` — §3, the four kernel lemmas (added, registered
  in `conservation_theorems`).
- `tools/x86_madd_exit.capture.ml` — §2 typed refusal, §4.1 simulation count,
  §4.2 outer frame.
- `research/receipts/xcii380-madd-conservation.md` — this receipt.
- `TODO.md` — the T11.65.6 line.
- `.bench/xcii380/` — reproduction, kernel and harness logs (git-ignored).
