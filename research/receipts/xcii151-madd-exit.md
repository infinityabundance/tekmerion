# XCII.151 — the `madd` exit-bridge algebra, derived and verified (T11.26.1 / T11.7.1)

**Status: the exit-bridge algebra is proved, in full, in the genuine prelude.
The exit subgoal (1) is NOT yet closed in the sealed capture: the reindex lemma
does not fire on the raw-memory invariant, because its two index functions are
not named. This receipt records the derivation, the exact proof that fails to
wire, and the precise missing plumbing.**

XCII.150 reduced the two remaining `madd` algebra goals to (1) the outer exit
`pc+0x84 → 0x90` and (2) the inner 192-bit accumulator congruence. This cycle
derives and mechanically proves the *whole algebra* of the exit bridge — the
reindex of the raw diagonal sum, the `a*b` product expansion, the truncation
congruence and equality, and the carry bound — as six lemmas that all typecheck
and `prove` under the same stamp3 kernel + approved genuine prelude the sealed
capture uses. It then attempts to discharge subgoal (1) in the capture and shows
exactly where the wiring stops.

---

## 1. Environment (`AGENTS.md` §7)

```
$ free -g                     # session start
               total        used        free      shared  buff/cache   available
Mem:             125          37          54           0          34          87
Swap:            125          37          88

$ free -g                     # after the proof runs
               total        used        free      shared  buff/cache   available
Mem:             125          51          58           0          12          73
Swap:            125          36          88
```

Cap = `min(12G, available/3)` = **12G** for every HOL proof and the capture;
**8G** for `cargo test` and `clippy`. Every command ran through `tools/cap.sh`;
one proof at a time. No network. The scratch prover and the capture both load the
stamp3 kernel + the approved genuine prelude `.bench/xcii34/gen`
(`x25_prelude_arm`), and neither reads the upstream `bignum_madd.ml` proof.

---

## 2. The derivation

Let `B = 2^64`, `N = B^p = 2^(64p)`, and let `X`, `Y` be the two operand-read
functions (`X i` = the i-th 64-bit limb of `a`, `Y j` = the j-th limb of `b`).
The invariant relation XCII.150 leaves at the exit is

```
N * (2^64 * X7 + X6) + mem
  = c + nsum {x9 | x9 < p}
        (\x9. 2^(64*x9) *
              nsum {k1 | k1 < MIN (x9+1) m - ((x9+1) - n)}
                   (\k1. X ((x9+1) - n + k1) * Y (x9 - ((x9+1) - n + k1))))
```

with `mem = bignum_from_memory (word z,p) s`, `X = bigdigit a`, `Y = bigdigit b`
on their ranges, and `a*b+c < 2N` under `m+n <= p`. The exit postcondition is

```
mem = lowdigits (a*b + c) p
  /\ (m+n <= p ==> N * val(read X0) + mem = a*b + c).
```

The bridge is five facts. Each is a separate, mechanically proved lemma.

### 2.1 The reindex (`REINDEX`) — the raw diagonal sum is the truncated pair sum

The outer/inner `nsum` is a nested (diagonal) sum; the terminal comparison needs
it as a flat pair sum. Two lemmas compose:

* `LEVELF` — for a fixed level `s = i+j`, the decoded diagonal window
  `[ (s+1)-n , MIN (s+1) m )` of `k1` is the *level set* `{i,j | i<m ∧ j<n ∧ i+j=s}`,
  and the weight `2^(64s)` equals `2^(64(i+j))` on it. Proved with
  `NSUM_EQ_GENERAL_INVERSES` (forward `k1 ↦ ((s+1)-n+k1, s-((s+1)-n+k1))`,
  inverse `(i,j) ↦ i-((s+1)-n)`).
* `LEVEL2G` — summing the level sets over `s < p` is the flat set
  `{i,j | i<m ∧ j<n ∧ i+j<p}`. Proved with `NSUM_GROUP` (grouping the pair set by
  `(i,j) ↦ i+j`) plus a set-equality rewrite.
* `REINDEX` — composition: `GSYM NSUM_LMUL` pulls the `2^(64s)` factor into the
  inner sum, then `LEVELF`, then `LEVEL2G`. It is stated for **arbitrary**
  `X Y : num->num`, so it consumes the raw reads verbatim:

```
REINDEX:
  nsum {x9 | x9 < p}
    (\x9. 2^(64*x9) *
          nsum {k1 | k1 < MIN (x9+1) m - ((x9+1) - n)}
               (\k1. X ((x9+1)-n+k1) * Y (x9-((x9+1)-n+k1))))
  = nsum {i,j | i<m /\ j<n /\ i+j<p} (\i,j. 2^(64*(i+j)) * (X i * Y j))
```

### 2.2 The product identity (`BIGPROD`, `PROD2`)

`a*b` expanded through `BIGDIGITSUM_WORKS`. `PROD2` is the iterated-product =
pair-sum identity (an explicit `ISPECL` of `NSUM_NSUM_PRODUCT` with a *bare
function variable* — the function-valued `x` of the core lemma has inconsistent
patterning and cannot be matched by `REWRITE`, which is why the explicit
instantiation and the 2-ary restatement are needed). `BIGPROD` pulls the two
`BIGDIGITSUM_WORKS` sums together with `GSYM NSUM_RMUL` then `GSYM NSUM_LMUL`
(note the directions: the core `NSUM_RMUL`/`NSUM_LMUL` are the pull-*out*
direction), builds the pair sum with `PROD2`, and normalises the summand with
`EXP_ADD` + `ARITH_TAC`:

```
BIGPROD: a = nsum {i<m} (\i. 2^(64i) dA i) /\ b = nsum {j<n} (\j. 2^(64j) dB j)
  ==> a*b = nsum {i,j | i<m /\ j<n} (\i,j. 2^(64*(i+j)) * (dA i * dB j))
```

### 2.3 Truncation (`TRUNCEQ`, `TRUNCCONG`)

* `TRUNCEQ` — under `m+n <= p` every pair has `i+j < p`, so the truncated set is
  the full set; the two pair sums are equal (`EXTENSION` + `ASM_ARITH_TAC`).
* `TRUNCCONG` — for all `p`, `TRUNC ≡ FULL (mod N)`. Push `MOD N` into each sum
  with `MOD_NSUM_MOD` (the summand is first `ABBREV`'d so the lemma matches
  first-order), then use `NSUM_SUPERSET`: an omitted pair has `i+j >= p`, so its
  weight `2^(64(i+j))` is divisible by `2^(64p)` (`DIVIDES_EXP_LE_IMP`,
  `DIVIDES_RMUL`), hence its residue is `0`.

```
TRUNCCONG: nsum {i<m,j<n}     f  MOD N = nsum {i<m,j<n,i+j<p} f  MOD N
            where f(i,j) = 2^(64*(i+j)) * (dA i * dB j)
```

### 2.4 The carry (`CARRY`)

With `N*H + mem = c + a*b`, `mem = (a*b+c) MOD N`, `a*b < N`, `c < N`, `0 < N`:

```
CARRY: H = (a*b+c) DIV N  /\  H < 2.
```

via `DIV_UNIQ` and `LT_MULT_RCANCEL` (`H*N < 2*N`, `0 < N`). So the returned
carry is in `{0,1}`; together with `H = 2^64*val X7 + val X6` and `H < 2` it
forces `val X7 = 0` and `val X6 = H`, which is how `val(read X0)` (after
`mov x0,x6`) equals the high limb `H`.

### 2.5 All six lemmas close in one genuine session

`.bench/xcii151/algebra-run.log` (script `.bench/xcii151/scratch/tall/body.ml`):

```
===LEVELF OK===
===LEVEL2G OK===
===REINDEX OK===
===PROD2 OK===
===BIGPROD OK===
===TRUNCEQ OK===
===CARRY OK===
===TRUNCCONG OK===
===ALL-ALGEBRA-DONE===
cap.sh: group=2833794 rc=0 sampled_group_peak_rss_kb=159680 max_process_vmhwm_kb=159712
```

The scripts are in `.bench/xcii151/algebra-lemmas.ml` (git-ignored), replayed by
`capture151.sh`. None uses `CHEAT_TAC`, `mk_thm`, or any target template; every
lemma is `prove`d from the genuine prelude (`NSUM_EQ_GENERAL_INVERSES`,
`NSUM_GROUP`, `NSUM_SUPERSET`, `NSUM_NSUM_PRODUCT`, `MOD_NSUM_MOD`,
`DIVIDES_EXP_LE_IMP`, `DIV_UNIQ`, `BIGDIGITSUM_WORKS`, …).

---

## 3. The sealed-capture attempt on subgoal (1)

The candidate `.bench/xcii151/cand_reindex.txt` is exactly XCII.150's
`candidate_report.txt` with the exit branch extended:

```
ARM_SIM_TAC BIGNUM_MADD_EXEC (1--3) THEN REWRITE_TAC[REINDEX]
```

run through `capture151.sh` (stamp3 kernel + genuine prelude **plus** the six
algebra lemmas above, all proved in the same session):

```
$ .bench/xcii151/capture151.sh .bench/xcii151/cand_reindex.txt reindex
rc=0
===RESIDUAL===
2 subgoals (2 total)
```

**No tactic exception, and exactly the same two subgoals as XCII.150.** The
outer exit is verbatim (`.bench/xcii151/reindex.out`, hypotheses 14–29 and the
goal):

```
15 [`2 EXP (64*p) * (2 EXP 64 * val (read X7 s3) + val (read X6 s3)) +
     read (memory :> bytes (word z,8*p)) s3
   = c + nsum {x9 | x9 < p}
         (\x9. 2 EXP (64*x9) *
               nsum {k1 | k1 < MIN (x9+1) m - ((x9+1) - n)}
               (\k1. val (read (memory :> bytes64
                        (word_add (word x) (word (8*((x9+1)-n+k1)))))) s3) *
                     val (read (memory :> bytes64
                        (word_add (word y) (word (8*(x9-((x9+1)-n+k1))))))) s3)))`]
16 [`read (memory :> bytes (word y,8*n)) s3 = b`]
17 [`read (memory :> bytes (word x,8*m)) s3 = a`]
...
`read (memory :> bytes (word z,8*p)) s3 = lowdigits (a*b+c) p /\
 (m+n <= p ==> 2 EXP (64*p) * val (read X0 s3) +
               read (memory :> bytes (word z,8*p)) s3 = a*b + c)`
```

**Finding: `REWRITE_TAC[REINDEX]` did not fire.** Hypothesis 15 still carries the
raw diagonal sum; the goal is unchanged. `REINDEX`'s two index functions `X,Y`
are universally quantified *function* variables applied to
`(x9+1)-n+k1` / `x9-((x9+1)-n+k1)`, while the goal writes the limb reads as
`val(read (memory :> bytes64 (word_add (word x) (word (8 * …))))) s3`. The
higher-order matcher cannot abstract `X = \u. val(read(word x + word(8*u)))` out
of an occurrence where the index is nested inside `word(8 * …)`; `REWRITE`
silently leaves the subterm alone (no exception), which is why the residual is
byte-for-byte the XCII.150 one.

The second residual subgoal is still the inner-rule bundle
(`ENSURES_WHILE_PADOWN_TAC`'s five-part antecedent), untouched by this cycle.

---

## 4. The exact missing plumbing

The algebra (§2) is complete. To *close* subgoal (1) two wiring steps remain, and
they are plumbing, not mathematics:

1. **Name the two read functions in the invariant.** The outer invariant must be
   stated with `X`/`Y` (the operand-read functions) in place of the inline
   `val(read …)`, so `REINDEX` matches syntactically. This is an emitter change
   in `StateRoleMap::lower_outer_frame` / `PositionalRelation::outer_invariant`:
   emit the invariant's inner summand as `X i * Y j` with
   `X = \u. val(read(memory :> bytes64 (word_add (word x)(word(8*u))))) s` and
   `Y = \v. …(word y)…`, and carry the frame facts `read(…)=a`, `read(…)=b`.
   Then `REWRITE_TAC[REINDEX]` rewrites the diagonal sum to the pair sum, and
   `MEM2BIG` (`val(read … 8*i) = bigdigit a i` for `i<m`, from
   `BIGDIGIT_BIGNUM_FROM_MEMORY`) turns the pair summand into `X i = bigdigit a i`,
   `Y j = bigdigit b j`.
2. **The terminal assembly + register linkage.** `BIGPROD` with
   `BIGDIGITSUM_WORKS` gives `a*b = FULL`; `TRUNCEQ`/`TRUNCCONG` give
   `TRUNC = FULL` under `m+n<=p` and `TRUNC ≡ FULL (mod N)` always; `CARRY` gives
   `H = (a*b+c) DIV N`, `H < 2`, hence `val X7 = 0`, `val X6 = H`, and
   `val(read X0) = H`. The remaining kernel steps are the register linkage
   `read X0 s3 = read X6 s3` (from `mov x0,x6`) and `val X6, val X7 < 2^64`
   (`VAL_BOUND`), and `mem < N` (`READ_BYTES_BOUND`). These are one `METIS`/
   arithmetic step each once the model above is attached.

Neither step is a mathematical gap: the reindex, the product identity, the
truncation congruence/equality and the carry bound are all proved. The gap is
the *model-to-goal attachment* — naming the reads and the register linkage.

`MEM2BIG` (`val(read … 8*i) = bigdigit a i` from `BIGDIGIT_BIGNUM_FROM_MEMORY`)
was **attempted but not proved this cycle**: as a bare `prove` its `ISPECL` of
`BIGDIGIT_BIGNUM_FROM_MEMORY` fails because the polymorphic `read`/`memory` state
type is not fixed, so it must be carried inline in the capture (where `s3` has a
concrete type) rather than stated standalone. It remains one of the missing
wiring steps, not part of the proved algebra.

---

## 5. Six anchors byte-identical

No source under `src/` was changed this cycle (the tree is `f5ecea2` plus
documentation only), so the emitter is byte-identical and the six emitted
anchors are unchanged. Re-hashed from the same commit (`.bench/xcii150` build):

```
$ sha256sum /tmp/anchors150/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt
```

All six match the published identities exactly.

---

## 6. Tests and clippy

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 8G -- cargo test --offline
...
test result: ok. 8 passed; 0 failed; 1 ignored   (doc-tests)
cap.sh: group=2838498 rc=0 sampled_group_peak_rss_kb=216760 max_process_vmhwm_kb=208564

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.06s
cap.sh: group=2842051 rc=0 sampled_group_peak_rss_kb=88328 max_process_vmhwm_kb=66316

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 600 8G -- \
    cargo test --offline --test axis_a_ledger
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

rc = 0 throughout; no warning. `tests/axis_a_ledger.rs` asserts
`ledger_ok.len() == 253`; the seven anchor tests pass, so the ledger is
untouched at **253**.

---

## 7. What this does **not** prove

- **Subgoal (1) is not closed.** The sealed capture still returns two residual
  subgoals. `emit --mode answer` still refuses (it emits the emitted invariant,
  not a proof), so no `answer.txt`, no evaluator run, no judge `OK`.
- **The exit bridge is proved as algebra, not as a closed obligation.** The six
  lemmas (§2) are complete and verified, but they are not yet attached to the
  raw-memory invariant (§4). The reindex is derived, not asserted; it simply
  does not yet fire on the emitted term.
- **The inner bundle (2) is untouched** — the 192-bit accumulator congruence,
  left for a later cycle as the brief states.
- **Scope.** Base `B = 2^64`, `p` a 64-bit word count, `X,Y` the operand reads.
  Nothing is claimed for `m+n > p` beyond the `lowdigits` clause.
- **Rows.** Both `madd` rows stay `superseded`; the ledger is untouched at 253.

---

## 8. Reproduce

```
$ free -g
$ .bench/xcii151/scratch/run.sh tall          # six algebra lemmas, ===ALL-ALGEBRA-DONE===
$ .bench/xcii151/capture151.sh .bench/xcii151/cand_reindex.txt reindex
    # rc=0, ===RESIDUAL=== 2 subgoals; hypothesis 15 still the raw diagonal sum
$ sha256sum /tmp/anchors150/*.txt
$ tools/cap.sh --timeout 2400 8G -- cargo test --offline
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
```
