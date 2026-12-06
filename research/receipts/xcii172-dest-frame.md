# XCII.172 — the destination-array frame at the exit (T11.34.1)

**Status: stopped before execution by the AGENTS.md §7a memory rule. No proof,
capture, build, test or clippy run was started, so this receipt contains no new
measured result, no exit count and no evaluator verdict. It records the
`free -g` evidence, the exact frame that is missing (read off the committed
XCII.171 residual snapshot), and the derivation and instantiation the next
unblocked attempt must emit. Nothing in `src/`, `tools/` or the kernel-lemma
registry is changed.**

Branch `staging`, base `86939bc` (clean, pushed). One commit adds this receipt
and the `TODO.md` / `CHANGELOG.md` notes. No branch is created. No target
template, no `CHEAT_TAC`, no construction is claimed.

## 1. Resources (`AGENTS.md` §7a) — the stop

`free -g` at task start and repeatedly while the tree was inspected:

```
              total        used        free      shared  buff/cache   available
Mem:             125         124           0           0           1           2
Swap:            125          91          33

              total        used        free      shared  buff/cache   available
Mem:             125         124           1           0           1           1
Swap:            125         114          10
```

`/proc/meminfo` at the last reading:

```
MemTotal:       131564180 kB
MemAvailable:    1255612 kB
SwapFree:        11169916 kB
```

`/proc/pressure/memory` at the same moment (sustained stall, not a spike):

```
some avg10=35.55 avg60=30.83 avg300=16.79 total=949914652
full avg10=35.37 avg60=30.72 avg300=16.67 total=943916950
```

The dominant consumer is the editor host process itself, not a project build:

```
    PID       RSS COMMAND
   4315  97748644 zed-editor
   1887    622328 plasmashell
```

`/proc/4315/smaps_rollup` reports `Rss: 104678536 kB`, `Pss_Anon:
104623120 kB`, `Swap: 80967652 kB` — ≈178 GiB (≈191 GB) of anonymous state held
by the editor service cgroup, with `kswapd0` at ~3 % CPU and `si`/`so` in the
hundreds of MB/s. This is the failure mode §7a was written for.

The cap the brief prescribes is `min(12G, available/3)`, floored to `3G` when
available is under 9 GB — so **3G** here. §7a requires available memory to be at
least **3× the cap = 9 GB** before a long run; the observed `MemAvailable` was
**0.5–1.2 GB** (`free -g` rounds this to 0–2 GB), roughly an order of magnitude
below that bound. §7a is explicit
that this is a **hard stop**, not a retry, and that a capped/failed run is a
result rather than a reason to re-run. **No run was attempted.**

Disk is not the blocker (`df -h .`: `/dev/nvme1n1p1 1.3T 1.1T 159G 88%`, 159 GB
free ≫ the 3 GB floor). Only RAM is.

## 2. The missing frame, verbatim from the committed residual

Source: `.bench/xcii171/final/emitted.console` (git-ignored), the sealed capture
XCII.171 recorded (`Residual`, 4 subgoals, snapshot `e79ec552…`), lines
22058–22614. The exit goal is lines 22278–22297; the relevant hypotheses are:

```
 14 [`i < p`]
 19 [`contained (word_add (word z) (word (8 * i)),8) (word z,8 * p)`]
 33 [... 2 EXP (64 * i) * (2 EXP 64 * h0 + l0) +
       read (memory :> bytes (word z,8 * p)) s0 = c + nsum ... s0`]
 44 [`2 EXP (64 * i) * (2 EXP 64 * h0 + l0) +
       read (memory :> bytes (word z,8 * p)) s1 = c + nsum ... s1`]
 56 [`nsum ({j | j < p} DELETE i)
       (\j. 2 EXP (64 * j) *
            val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s1))
       = Rghost`]
 69 [`read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s2 = read X6 s1`]
104 [`read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s5 = read X6 s1`]
116 [`read X6 s5 = read X7 s2`]
117 [`(MAYCHANGE [PC] ,,
        MAYCHANGE [events] ,,
        MAYCHANGE [memory :> bytes64 (word_add (word z) (word (8 * i)))] ,,
        MAYCHANGE [X6] ,, MAYCHANGE [X7] ,, MAYCHANGE [X9]) s0 s5`]
```

The goal (line 22278):

```
word_add (word i) (word 1) = word (i + 1) /\
2 EXP (64 * (i + 1)) * (2 EXP 64 * val (read X8 s3) + val (read X7 s2)) +
read (memory :> bytes (word z,8 * p)) s5 =
c + nsum {x9 | x9 < i + 1} (...)
```

The absent premise, in the actual term shapes, is

```
read (memory :> bytes (word z,8 * p)) (s5:armstate) =
read (memory :> bytes (word z,8 * p))
  (write (memory :> bytes64 (word_add (word z) (word (8 * i))))
         (word (val (read X6 s1))) (s1:armstate))          [DEST_FRAME]
```

i.e. the brief's `znew := val (read X6 s1)`, and `word (val w) = w` for
`w : int64` by `VAL_WORD_EQ` / `DIMINDEX_64`.

## 3. Derivation of the frame (paper — not executed)

The derivation uses only the simulation's own objects. The mechanism was read
from the committed prelude `.bench/xcii34/gen/x25_prelude_arm.ml`:

* `MAYCHANGE` is defined as a `,,`-chain of `ASSIGNS`:
  `MAYCHANGE [] = (=)`, `MAYCHANGE (CONS c cs) = ASSIGNS c ,, MAYCHANGE cs`
  (lines 28084–28086), and `ASSIGNS c s s' <=> ?y. write c y s = s'`
  (line 27601). Canonicalisation is `MAYCHANGE_CANON_CONV` (line 28255).
* Therefore hyp 117 is, after `MAYCHANGE_CANON_CONV` and unfolding
  `MAYCHANGE`/`ASSIGNS_THM`/`assign`/`seq`, the existential decomposition

  ```
  ?y1 y2 y3 y4 y5 y6.
    s5 = write X9 y6 (write X7 y5 (write X6 y4
           (write (memory :> bytes64 (word_add (word z) (word (8 * i)))) y3
             (write events y2 (write PC y1 s0)))))
  ```

  The only `memory` component in the list is the stored limb; `PC`, `events`,
  `X6`, `X7`, `X9` are orthogonal to `memory :> bytes (word z,8*p)`.
* Reading `bytes (word z,8*p)` out of that nest peels the orthogonal writes
  (`READ_WRITE_ORTHOGONAL_COMPONENTS`, `READ_COMPONENT_COMPOSE`), leaving

  ```
  read (memory :> bytes (word z,8*p)) s5 =
  read (memory :> bytes (word z,8*p))
    (write (memory :> bytes64 (word_add (word z) (word (8 * i)))) y3 s0)
  ```

  and reading `bytes64 (word_add (word z) (word (8*i)))` out of the same nest
  gives `y3 = read (bytes64 …) s5`. Hyp 104 then fixes `y3 = read X6 s1`.
* `s1` is the state after the untaken branch, whose `MAYCHANGE` changes only
  `PC`, `events`, `ZF`, `X10` (hyps 42/54/55 show no memory component). Peeling
  those from `s1` and commuting the `bytes64` write past them (orthogonal
  components) yields the same `s0`-rooted composed read on both sides, so the
  two sides of `DEST_FRAME` normalise to the identical term; `REFL` closes it
  once `y3` is replaced by `read X6 s1` and `word (val (read X6 s1))` is
  rewritten to `read X6 s1`.

This is exactly the "step's `MAYCHANGE` plus the branch's no-memory-change"
the brief asks for. In the current emitter the fact is never *stated*, so the
arithmetic step cannot use it: `ASSUMPTION_STATE_UPDATE_TAC` cannot carry the
`bytes (word z,8*p)` read across `s1 -> s2`, because the store is not orthogonal
to that component — which is why hyp 44 exists at `s1` and has no successor at
`s2`.

### Where it must be emitted

`inner_padown_close` in `src/tools/emit.rs` (the `exit_facts` / `exit_sim` /
`exit_arith` arms, around lines 11750–11813) splits the non-discarding stepper
after step 1 and ghosts `Rghost`; `ARM_VSTEPS_TAC` then discards each state
equation (`DISCH_THEN` in `ARM_STEP_TAC`, `x25_prelude_arm.ml:41067`). The fix
is to assert `DEST_FRAME` as a `SUBGOAL_THEN … ASSUME_TAC` immediately after the
full exit simulation and discharge it from hyp 117 + hyp 104 before
`exit_arith`. It must not be folded behind the existing `TRY` net, so that a
failure is observable as a residual.

## 4. Instantiation plan (paper — not executed)

With `DEST_FRAME` assumed:

1. **Pre-store decomposition at `s1`.** From `BIGNUM_FROM_MEMORY_BYTES` and
   `NSUM_DELETE` at `i` (`i < p`, hyp 14), then hyp 56,

   ```
   read (memory :> bytes (word z,8*p)) s1 =
     2 EXP (64*i) * val (read (memory :> bytes64 (word_add (word z) (word (8*i)))) s1)
     + Rghost
   ```

2. **Instantiate `BIGNUM_FROM_MEMORY_UPDATE_BYTES_64`** (`research/axis-a/
   kernel-lemmas.json`, `hyps=0`, `mask=[1,2,3]`, sha256 `0efafde1…`) with
   `base := word z`, `znew := val (read X6 s1)`, `s := s1`, `R := Rghost`:
   * `i < p` — hyp 14;
   * `znew < 2 EXP 64` — `VAL_BOUND`/`DIMINDEX_64`;
   * the pointwise non-overlap — `WITHIN_ARRAY_POINTWISE` (sha256 `eac6c843…`)
     applied to `8*p < 2 EXP 64`, which is derived from hyp 12
     (`ALL (nonoverlapping (word z,8*p)) [word pc,148; …]`) and `~(p = 0)`
     (hyp 13) by `NONOVERLAPPING_IMP_SMALL_2` — the upstream step, documented
     in XCII.171 §3;
   * the decomposition of item 1.

   Conclusion:

   ```
   read (memory :> bytes (word z,8*p))
     (write (memory :> bytes64 (word_add (word z) (word (8*i))))
            (word (val (read X6 s1))) s1)
   = 2 EXP (64*i) * val (read X6 s1) + Rghost
   ```

3. **`DEST_FRAME` rewrites** `read … s5` to that value, so the goal's array read
   becomes `2^(64i)*val (read X6 s1) + Rghost`.

4. **`NESTED_CONSERVATION`** (sha256 `9b3628bf…`) advances the outer invariant
   from `i` to `i+1`: with `A = 2^64*h0 + l0` (hyp 43), `Zi = val (read X6 s1)`,
   `znew`, `C' = 2^64*val (read X8 s3) + val (read X7 s2)` (from the `mov`s,
   hyps 103/116), `C` the outer coefficient and `S` the `s1` nsum of hyp 44;
   **`NSUM_APPEND_ONE`** (sha256 `a4233558…`) turns the `i+1` sum into the `i`
   sum plus the new pass term. Both are kernel-checked, `hyps=0`, `mask=[1,2,3]`
   and already selected (`selected=43 prelude=13`, XCII.171 §5).

The remaining exit goal is then the conjunction of `word_add (word i) (word 1) =
word (i+1)` (`WORD_ADD`, `VAL_WORD`) and the conservation equation above.

**None of this was run**, so no `hyps=0` line, no subgoal count and no snapshot
digest is claimed for it.

## 5. Exit result (not measured)

No capture was run. The last recorded state of the emitter is XCII.171:
`Residual`, 4 subgoals, snapshot `e79ec5529c7f4756b8047254f3e630e67f93fba1199450c0205f6a983aa8ece5`
(quoted from `research/receipts/xcii171-store-frame.md` §6, which is a committed
receipt). Because no source changed, that is also the state of the tree at
`86939bc`. The four goals are unchanged and are quoted in full in that receipt
§6; they are **not** re-quoted here as measurements.

## 6. Non-regression: six anchors, tests, clippy (all not re-run)

The identity guard, `cargo test` and `cargo clippy` all require the same memory
that triggered the stop, so none was run. This is not a claim that they pass on
this tree; it is a statement that they were not executed.

The last committed verification is `research/receipts/xcii171-store-frame.md`
§7–§8, whose six recorded anchors are

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc
```

copied from that receipt, **not** re-measured here. This commit changes only
docs, so those values are expected to still hold, but the next unblocked attempt
must re-run the guard before relying on them.

## 7. Ledger (measured)

`research/axis-a/evidence-keys.csv` has **253** data rows
(`tail -n +2 … | wc -l` → `253`) and is **not modified**. No ledger or aggregate
file is touched. `git --no-optional-locks status --porcelain` → empty at task
start.

## 8. Honest limits

* **The frame is not exposed and the exit is not closed.** No run happened; the
  paper derivation and instantiation above are a plan, not a result.
* **The stop is resource-driven and recorded**, per §7a: `MemAvailable` 0.5–1.2 GB
  against a 9 GB requirement, sustained swap thrash (PSI full ≈ 35%), ≈178 GiB of
  anonymous memory in the editor cgroup. Launching a 3 GB-capped HOL process
  would add to the thrash and risk an OOM kill of the host process — the exact
  failure §7a says a verification project must not cause.
* **No source, tool, kernel-lemma or ledger file is changed**, so there is no
  unverified construction to trust or to break: the tree is byte-identical to
  `86939bc` except for documentation.
* **Scope.** ARM `madd`, base `B = 2^64`; x86 and the family reuse are untouched.

## 9. Reproduction when memory is available

```
free -g                                  # require available >= 3 * cap; cap <= 12G
tools/cap.sh --timeout 900 9G -- cargo build --offline --bins
tools/cap.sh --timeout 2400 9G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 9G --timeout 1800 --workdir .bench/xcii172/final
#   -> EMITTED_SUBGOALS=...; if 0, run the evaluator exactly as the brief lists
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt \
  TEKMERION_XCII30_DUMP=.bench/xcii172/anchors \
  tools/cap.sh --timeout 1800 9G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --test-threads=1
tools/cap.sh --timeout 3600 9G -- cargo test --offline -- --test-threads=1
tools/cap.sh --timeout 1800 9G -- cargo clippy --offline --all-targets -- -D warnings
```

The two `madd` rows stay `superseded`; the ledger stays at 253.

## 10. Dated correction (6 December 2026) — the conservation sketch was wrong

The §4 sketch wrote `A = B*h0 + l0`. That is the **incoming carried value** `C`, not the
completed inner accumulator. The correct instantiation for `NESTED_CONSERVATION` is:

```
C      = l0 + B*h0                 (frozen entry carry)
A      = l  + B*h + B^2*t          (three-word inner accumulator at exit)
z_new  = l                         (the low word written to the destination)
z_old  = the destination limb before the store (distinct from l)
C'     = h + B*t                   (the carried value for the next outer iteration)

thus   A = B*C' + z_new
and    A = C + z_old + D
```

`z_old` must not be identified with `l`: the store replaces the old limb, and the accumulator
already contains the product contribution. Conflating them makes the conservation step look
provable when it is not. This correction supersedes §4; §4 is left in place rather than edited.

## 11. Dated addition (6 December 2026) — a smaller frame is enough

Rather than unfolding `MAYCHANGE` into nested existential writes, it suffices to prove
pointwise from the captured relation and component orthogonality:

```
z_i(s5) = z_new
forall j < p. j != i ==> z_j(s5) = z_j(s1)
```

Summation decomposition then gives `Z(s5) = B^i*z_new + R` directly. Whichever route is taken,
the certificate must be kernel-checked; the pointwise route is expected to be smaller.
