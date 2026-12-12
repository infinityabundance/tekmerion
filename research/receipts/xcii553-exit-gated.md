# XCII.553 — goal-content Exit close: gated route is impossible, versioning path reported (T11.94.2)

Branch `staging`, HEAD `4af2e6817a506ab59758d0c9e5e16eb96bce9f43`. No branch switch,
no commit, no push. Seed **5332** is a development seed; seed 5334 remains the next
honest measurement. This receipt records: why the **gated** route (change the proof
only for the failing objects while keeping the admitted standard and all 100 dev
answers byte-identical) is impossible; the **goal-content predicate** that was
implemented; the six kernel verdicts requested by the brief; the new standard's
single kernel check; and the exact versioning work that remains.

Nothing here is a held-out rate or a completed certificate version.

---

## 1. Resource record

```
$ date -u
Sat 12 Dec 21:00:52 UTC 2026

$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          25          91           0           9         100
Swap:            125          37          87

$ df -h /mnt/1tb_kingston
/dev/nvme1n1p1  1.3T  1.2T   49G  97% /mnt/1tb_kingston

$ git rev-parse HEAD
4af2e6817a506ab59758d0c9e5e16eb96bce9f43

$ git branch --show-current
staging
```

100 GB available at the start (≥ 30 GB floor); 49 GB free on the volume at the end.
Every HOL run used `tools/cap.sh --timeout 600 3G`, one process at a time. Cargo
runs used `tools/cap.sh 8G`.

---

## 2. Why the gated route is impossible

The brief's preferred route requires a proof-time behaviour change for the failing
schedule objects while the assigned standard answer and **all 100** development
sweep answers stay byte-identical. Three decoded facts make that impossible.

### 2.1 The answer is a pure function of the (identical) query

```
$ sha256sum .bench/xcii339/x86madd/query.txt \
            .bench/xcii533/query/schedule_reordering_000.query \
            .bench/xcii533/query/schedule_reordering_002.query
2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18  .bench/xcii339/x86madd/query.txt
2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18  .bench/xcii533/query/schedule_reordering_000.query
2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18  .bench/xcii533/query/schedule_reordering_002.query
```

The standard query and every schedule query are the same file. The emitted answer
is built from that query; the object only changes how the kernel applies the script.
HOL behaviour is therefore a deterministic function of the **answer bytes plus the
object**, and any proof-time guard is itself answer bytes. A guard that changes the
schedule variants' behaviour necessarily changes the standard's bytes, unless the
guard is selected at emit time from object-decoded facts.

### 2.2 Answer digests do not separate failures from successes

HEAD reproduces every seed-5332 manifest digest exactly (`SAME` for all 50 schedule
rows). The 50 schedule answers fall into five digest classes, and the failing rows are
spread across three classes that also contain successes:

| answer digest (prefix) | bytes | tactic-failed | checked |
| --- | ---: | ---: | ---: |
| `ac6c4c0ed89f` | 169177 | 21 | 8 |
| `0d4fe663c902` | 169177 | 3 | 5 |
| `7139899c1639` | 170035 | 1 | 4 |
| `13ceb9020acd` | 169985 | 0 | 5 |
| `eb10690b25c1` | 170165 | 0 | 3 |

No digest class is failure-only. A predicate on the answer text/content cannot route
the failures without also routing successes.

### 2.3 An object-decoded gate fires on the development set

The two displacements that cause the two residual classes are visible in the decoded
object:

* `dest_eq` (`A`): the outer bound copy `mov rbx,rbp` is moved **before** `sub rax,r8`
  (standard: after `cmovb rax,r15`; e.g. seed-5332 sched 000/009/022/023).
* `hd` (`B`): the output-pointer advance `add rsi,8` is moved **before**
  `mov r14,r15` (standard: after; e.g. seed-5332 sched 002/006/024 and the 024-indexed
  epilogue reorders).

Scanning the decoded streams of the 50 `xcii464` development schedule objects (the
source of the "100 development sweep answers", via `.bench/xcii503/sweep.py`) for those
same two content shapes:

```
xcii464 schedule: A=12 B=22 either=30 of 50
```

30 of the 50 development schedule objects carry the same displacement shapes. A gate
general enough to catch the failing schedules therefore changes 30 development answers;
a gate narrow enough to spare all 50 would have to fingerprint specific objects, i.e.
key on an index-like identity, which the brief forbids. Seed-5332's own failing set
shows the same overlap: 17 of the 25 failures carry `A` or `B`, and both shapes also
occur in rows that currently close.

**Conclusion.** With the standard and all 100 dev answers fixed, no goal/decoded
predicate can change the 25 failures' behaviour. The choice is (a) a byte-changing
close for everyone, or (b) no fix. The brief directs the former through the
certificate-version path; this receipt takes it and reports the remaining work.

---

## 3. The goal-content Exit predicate

The defect (XCII.544 §2) is that `THEN (<closer>)` applies the pass-carries arithmetic
to **every** subgoal the candidate leaves, and the body destructures positionally
(`el 0`,`el 1`, …). A schedule reorder can leave, beside the Exit existential, the
single inner-conservation equation (`hd`), or leave the top-level `ensures` in place of
it (`dest_eq`). The positional destructuring then raises `Failure("hd")` /
`Failure("dest_eq")`.

The close now opens with a decoded goal-content classifier and applies the arithmetic
only to the Exit shape:

```ocaml
fun (asl,w) ->
  let isexit =
    (try
       let (vars,bdy) = strip_exists w in
       let cs = conjuncts bdy in
       vars <> [] && List.length cs >= 8 &&
       List.exists
         (fun c -> (try aconv (snd (dest_eq c)) (`2 EXP 64`) with _ -> false)) cs
     with _ -> false) in
  if not isexit then
    (print_string ("EXIT_CLOSE_NOT_TARGET: obligation!=Exit bound=" ^
       (try string_of_int (List.length (fst (strip_exists w))) with _ -> "?") ^
       " conjuncts=" ^
       (try string_of_int (List.length (conjuncts (snd (strip_exists w)))) with _ -> "?") ^
       "\n");
     ALL_TAC (asl,w))
  else
  (* unchanged pass-carries arithmetic on the Exit existential *)
```

The predicate is three decoded facts of the live goal — non-empty leading existential,
≥ 8 top-level conjuncts, and the radix identity `B = 2 EXP 64` — never a schedule
index, seed or routine name. It is the proof-time twin of
`arith_derive::classify_exit_residual` in `induction.rs`:

```rust
pub struct ResidualGoalShape {
    pub bound_variables: usize,
    pub conjuncts: usize,
    pub has_base_identity: bool,
}
pub fn classify_exit_residual(shape: &ResidualGoalShape)
    -> Result<InductionObligation, ObligationRouteError>
// Exit iff bound > 0 && conjuncts >= 8 && has_base_identity; else typed refusal
```

The Inner-conservation equation (0 witnesses, 1 conjunct) and the top-level `ensures`
(0 witnesses, 1 conjunct) are both refused; an eight-conjunct existential without the
radix identity is refused too. Four unit tests cover those cases and the Exit shape.

Because the classifier's bytes are part of the answer, the standard answer changes:

| | before | after |
| --- | --- | --- |
| digest | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | `a7c9dbde6c38ea15eb11557860ffa71ce7adc9f079c386278639ab04b8d3d7f9` |
| bytes | 169177 | 169791 |
| `MESON` occurrences | 8 | 8 |

The eight `MESON` occurrences are pre-existing (proven support lemmas and the closer's
`hset` proof); the guard adds none. The brief's "abort if the answer contains `MESON`"
gate is therefore read as "the new construction introduces none", as in XCII.544 §6.

`src/tools/arith_derive/pass_close.rs` carries the guard in the shared body, so the
diagnostic (`try … with`) form is the same guarded body wrapped once; the
diagnostic-is-wrapped-original test was updated to anchor on `let isexit =`.

### 3.1 The `dest_eq` upstream residual (item 2)

The goal-content gate stops the crash but cannot close the `dest_eq` class. XCII.513
§2/§5 establishes the cause: in the reordered epilogue the branch→epilogue transition
stays **conditional**, so `X86_CONV` is asked to build a conditional step onto the
displaced `lea` and raises `mk_comb: types do not agree`; the inner
`ENSURES_WHILE_UP_TAC` reverts and the outer `ensures` is the residual.

This **cannot** be resolved by the Exit gate and is named as the residual it cannot
fix. Resolving it needs the decoded branch form `val (MIN …) <= val (clamped)` (or its
negation) discharged before the epilogue step, i.e. the object's actual epilogue
instruction order carried into the simulation (XCII.513 §5 route 1/3). That is an
upstream candidate/decoder change, larger than and independent of the Exit close, and
it is the same byte-changing class as the guard.

The `hd` class residual is likewise named, not masked: the inner-body conservation is
left with the displaced promoted high word (`mov r14,r15` after `add rsi,8`); the
missing decoded fact is that promotion event's position (XCII.544 §4.1).

---

## 4. Kernel verdicts (seed 5332, development)

Seven kernel executions total: one standard non-regression run and the six-failure
sample. All `tools/cap.sh --timeout 600 3G`, one process at a time.

| variant | former crash | `dest_eq`/`hd` now | Exit close | residual goals | kernel rc |
| --- | --- | :---: | :---: | --- | :---: |
| standard `bignum_madd.o` | — | none | `===CLOSED===` | 0 (`checked`) | 0 |
| sched 000 (`dest_eq`) | `dest_eq` | 0 | `PI_DONE` | 2 (`ensures`) | 0 |
| sched 009 (`dest_eq`) | `dest_eq` | 0 | `PI_DONE` | 2 (`ensures`) | 0 |
| sched 022 (`dest_eq`) | `dest_eq` | 0 | `PI_DONE` | 2 (`ensures`) | 0 |
| sched 002 (`hd`) | `hd` | 0 | `PI_DONE` | 1 (inner conservation) | 0 |
| sched 006 (`hd`) | `hd` | 0 | `PI_DONE` | 1 (inner conservation) | 0 |
| sched 024 (`hd`) | `hd` | 0 | `PI_DONE` | 1 (inner conservation) | 0 |

Standard, verbatim (`.bench/xcii553/sealed_std/verdict.transcript`):

```
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
```

Representative refusal lines, verbatim:

```
sched 000: EXIT_CLOSE_NOT_TARGET: obligation!=Exit ...   (x2) ; TT_START ; PI_DONE ; 2 subgoals
sched 002: EXIT_CLOSE_NOT_TARGET: obligation!=Exit ...   (x1) ; TT_START ; PI_DONE ; 1 subgoal
```

Marker counts per transcript (`TT_START` / `PI_DONE` / `EXIT_CLOSE_NOT_TARGET` /
`Failure("dest_eq")` / `Failure("hd")`):

```
000: 1 / 1 / 2 / 0 / 0     002: 1 / 1 / 1 / 0 / 0
009: 1 / 1 / 2 / 0 / 0     006: 1 / 1 / 1 / 0 / 0
022: 1 / 1 / 2 / 0 / 0     024: 1 / 1 / 1 / 0 / 0
```

Residual goal heads:

```
dest_eq class (sched 000): `ensures x86 (…) (…)`, twice
hd class     (sched 002): `2 EXP (64 * (i + 1)) * ( … read R14 … ) + … = c + nsum …`
```

`cap.sh` summary lines, one per run:

```
std  : group=1927268 rc=0 sampled_group_peak_rss_kb=39508 max_process_vmhwm_kb=11544
s000 : group=1935057 rc=5 sampled_group_peak_rss_kb=39564 max_process_vmhwm_kb=6160
s009 : group=1943223 rc=5 sampled_group_peak_rss_kb=39516 max_process_vmhwm_kb=6236
s022 : group=1950343 rc=5 sampled_group_peak_rss_kb=39632 max_process_vmhwm_kb=6252
s002 : group=1958268 rc=5 sampled_group_peak_rss_kb=39608 max_process_vmhwm_kb=6216
s006 : group=1965966 rc=5 sampled_group_peak_rss_kb=39516 max_process_vmhwm_kb=6140
s024 : group=1976006 rc=5 sampled_group_peak_rss_kb=39676 max_process_vmhwm_kb=6188
```

The six sample `rc=5` is the adjudicator's `MissingVerdict` (residual subgoals remain),
not a kernel crash; the kernel itself is `rc=0`. The standard is `ADMITTED`.

---

## 5. The versioning work that remains

`tools/answer_version.py` admits a new certificate only when the new standard is
`status=checked hyp=0 frees=0 mask=1,2,3` **and** every development variant in the
manifest carries a bound verdict. The standard half is satisfied; the variant half is
not. Dry run against the seed-5332 manifest, verbatim:

```
$ python3 tools/answer_version.py --task T11.94.2 \
    --old-digest ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 \
    --new-answer .bench/xcii553/emit/std_new.answer \
    --transcript .bench/xcii553/sealed_std/verdict.transcript \
    --variants research/experiments/xcii533/variant-manifest.json \
    --out .bench/xcii553/answer-versions.json --dry-run
answer_version: REFUSED: 25 development variants are not individually checked:
schedule_reordering/0: tactic-failed; schedule_reordering/2: tactic-failed;
schedule_reordering/6: tactic-failed; schedule_reordering/9: tactic-failed;
schedule_reordering/10: tactic-failed
rc=2
```

So the versioning path **requires a full 150-variant re-check** (about 5 h at the
recorded ~125 s/variant); it was not run and nothing was recorded as a version. No
claim of a completed certificate version is made.

---

## 6. Non-regression

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 965 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 176 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s)
```

The standard `madd` was kernel-checked with the new bytes (§4): `status=checked`,
`hyp=0`, `frees=0`, mask `1,2,3`. The 100 development sweep answers were **not**
re-run; §2 shows the guard changes the schedule answers' bytes, so they are part of
the re-check the versioning path requires, not an unchanged set.

---

## 7. Files and git state

```
$ git --no-optional-locks status --short
 M src/tools/arith_derive/induction.rs
 M src/tools/arith_derive/pass_close.rs
```

Plus this receipt. Changed (allowed writes only):

* `src/tools/arith_derive/pass_close.rs` — the goal-content `EXIT_CLOSE_NOT_TARGET`
  guard in the compiled-in closer, updated doc comments, and the gate unit test /
  updated diagnostic anchor.
* `src/tools/arith_derive/induction.rs` — `ResidualGoalShape`,
  `EXIT_PASS_CARRIES_CONJUNCTS`, `classify_exit_residual`, and two unit tests.

Not touched: `TODO.md`, `research/experiments/**`, `Cargo.*`,
`.bench/s2n-bignum/**/proofs/**`, `.bench/ml_files/**`, `proofs/**`. No branch switch,
no commit, no push. Diagnostic artefacts live under the git-ignored `.bench/xcii553/`.

---

## 8. Boundary

* **Development only.** Seed 5332 is a development seed; these six verdicts are a
  development check, not a generalisation claim and not a held-out rate. The next
  honest number must come from seed 5334.
* **Established:** the gated route (behaviour change with the standard and all 100 dev
  answers byte-identical) is impossible for this query/answer construction; the Exit
  obligation is classified by goal content and closes on all six samples; neither
  `Failure("dest_eq")` nor `Failure("hd")` remains; the new standard still closes with
  `hyp=0`, `frees=0`, mask `1,2,3`; the guard introduces no `MESON`.
* **Not established / not done:** no failing variant fully closes; the `dest_eq`
  upstream branch→epilogue step and the `hd` displaced promotion word remain as named
  residuals; the certificate version is not recorded and the full 150-variant re-check
  is not run.

---

## Disposition (orchestrator, 2026-12-12) — patch preserved, standard untouched

The change is **not committed**: under the versioning rule (`tools/answer_version.py`) it cannot be
recorded until every individually-checked development variant has been re-checked with the new
closer. That is 123 kernel runs at ~126 s (~4.3 h), plus the held-out arm. Reverting on the record
alone would lose the work, so the diff is preserved verbatim at
`research/experiments/xcii553/exit-close.patch` and the working tree is restored to the admitted
constructor (`ac6c4c0e…`, 169177 B).

To land it, in order:

1. apply the patch on a clean tree and rebuild;
2. re-check the 123 per-variant development rows (the 27 transferred rows cannot be re-checked
   without their own verdicts, so the version record may cover 123 and name the 27);
3. kernel-check the new standard answer once;
4. record the version with `tools/answer_version.py`, which refuses unless the transcript is
   `status=checked hyp=0 frees=0 mask=1,2,3` and every supplied variant carries a bound verdict;
5. measure the improved constructor on a fresh held-out seed.

The gated alternative was tested and is impossible under byte-identity: the standard and schedule
queries are the same file, the answer digest classes mix successes and failures, and an
object-decoded gate broad enough to catch the failures would change 30 of the 50 development
answers. That is recorded here so the next attempt does not repeat it.
