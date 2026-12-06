# XCII.178 — the emitted exit consumes the derived decomposition (T11.34.1, T11.31.6)

**Status: `emit.rs` now renders the exit tactic from the solved decomposition instead of a
hand-written sequence. The artifact changes (`03c98200…`, 397090 B). The kernel capture is
`Residual` at 5 subgoals: the word-identity conjunct closes, the pointwise frame and
`NESTED_CONSERVATION` attach, and the two remaining exit goals are exactly the missing theorem
instantiations — the gap T11.31.6 names, surfaced as goals rather than hidden behind a
`FAIL_TAC`. `madd` does not close; no evaluator ran; both rows stay `superseded`.**

XCII.176–177 derived all five relations on the real decoded `madd` chain and gave each an explicit
`Justification`, but `emit.rs` was untouched, so the derivation was computed and then ignored: the
artifact stayed byte-identical (`2044bbc1…`, 396509 B) and the capture stayed at 4 subgoals
(`e79ec552…`). This change makes the emitter *use* the derivation.

## 1. What the exit is generated from

`src/tools/arith_derive/remainder.rs` adds:

* `ExitFact` — one fact application: the relation tag, the derived label, the decomposition's own
  coefficient (rendered), the justification kind, the selected HOL application, and the recorded
  definitional expansion.
* `ExitFact::from_relation` — selects the application **by justification**, not by relation number:
  * `KernelLemma` — an equational law (`NSUM_APPEND_ONE`) is a rewrite; an implication
    (`BIGNUM_FROM_MEMORY_POINTWISE_FRAME`) is matched as a rule;
  * `Definitional` — emits the recorded expansion as a rewrite (the partition unfolds the memory
    sum and splits the `nsum`; a decode is the named quantity's unfolding);
  * `Decoded` — the relation is already a decoded hypothesis;
  * `Unjustified` — refused with `ExitTacticRefusal::UnjustifiedFact { label }`.
* `derived_exit_facts` — flattens the four discovery probes into the ordered facts (1), (2), (3),
  (4), (5). The per-pass probe carries (2) and (3); its terms are tagged by whether they are the
  carrier relation or the decoded step. An obstructed probe contributes no facts.
* `MaddRelations::weighted_exponent` — reads `B^i`'s exponent from relation (5), so the exit weight
  is the derived one.

`src/tools/emit.rs` adds `render_derived_exit_tactic` and wires `inner_padown_close` to it. Every
application in the emitted exit comes from an `ExitFact`; a fact that is not justified never reaches
the renderer. On an obstructed discovery the old terse attempt remains as an explicit fallback (and
still never closes by construction).

## 2. The emitted exit tactic (verbatim, from `.bench/xcii178/final3/emitted.tactic`)

```text
(* XCII.178: the exit is generated from the derived decomposition (T11.34.1). Derived relations:
   (1)*[pre-store partition: Z_k = B^k*z_k + R] ((1), definitional)
   + (1)*[pre-store decode: Z_k = Σ B^j*z_j] ((1), definitional)
   + (1)*[A = C_k + z_k + P_k] ((2), decoded)
   + (-1)*[decoded per-pass step] ((3), decoded)
   + (1)*[store-frame partition: Z_{k+1} = B^k*z'_k + R] ((4), kernel-lemma)
   + (1)*[post-store decode: Z_{k+1} = Σ B^j*z'_j] ((4), definitional)
   + (1)*[partial-sum extension: S_{k+1} = S_k + B^k*P_k] ((5), kernel-lemma).
   NESTED_CONSERVATION uses the derived coefficients B = 2 EXP 64 and B^i = 2 EXP (64 * i). *)
CONJ_TAC THENL
[ REWRITE_TAC[WORD_ADD];
  SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) s5 =
                2 EXP (64 * i) * val (read X6 s1) + Rghost`
    (fun th -> ONCE_REWRITE_TAC[th]) THENL
  [ (* relation (4) coefficient 1 [kernel-lemma] *)
    MATCH_MP_TAC BIGNUM_FROM_MEMORY_POINTWISE_FRAME THEN
    (* relation (1) coefficient 1 [definitional] pre-store partition … *)
    REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; NSUM_DELETE] THEN
    ASM_REWRITE_TAC[];
    (* relation (2) coefficient 1 [decoded] *) ASM_REWRITE_TAC[] THEN
    (* relation (3) coefficient -1 [decoded] *) ASM_REWRITE_TAC[] THEN
    (* relation (5) coefficient 1 [kernel-lemma] *)
    REWRITE_TAC[GSYM ADD1; NSUM_APPEND_ONE] THEN
    REWRITE_TAC[EXP_MULT; SUB_0; GSYM ADD_ASSOC] THEN
    TRY (MATCH_MP_TAC (REWRITE_RULE[GSYM ADD1] NESTED_CONSERVATION)) ] ] THEN
ALL_TAC
```

The two direction fixes are data, not guesses: HOL's `ADD1` is `SUC m = m + 1`, so `GSYM ADD1`
is what aligns the goal's `i + 1` with `NSUM_APPEND_ONE`'s `SUC n`; HOL's `ADD_ASSOC` is
`m + (n + p) = (m + n) + p`, so `GSYM ADD_ASSOC` is what matches `NESTED_CONSERVATION`'s
right-associated conclusion. Both were found from the capture, not assumed.

## 3. Per-goal result (sealed capture, 3G cap)

```
$ tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
    --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 3G --timeout 1800 --workdir .bench/xcii178/final3
emitted tactic: …/emitted.tactic bytes=397090 sha256=03c98200e228cf3713bb69804d7e77849821b1ab0df66e171654eb0d6eeafc72
CAPTURE_PROBLEM_ID=bbaa7fcd57f8b686b17780300d4b86b5d97a5efc25c3ce799c8a2a1a763be1d4
CAPTURE_ATTEMPT_ID=0790cc1ad5105324035c0b85b09c3f7f5e39cec20b20f5661b8b6b486109867f
CAPTURE_OUTCOME={"outcome":"Residual", …, "subgoals":5,
  "snapshot_sha256":"c2865cfa407c5d19df440cbe1f47694f4641961fad6e0a0133592eb9b6afc042",
  "snapshot_bytes":25975, "verified_close":false}
EMITTED_SUBGOALS=5
cap.sh: group=362126 rc=20 sampled_group_peak_rss_kb=143496 max_process_vmhwm_kb=138736
```

Before this change the exit contributed one residual goal and the first conjunct was not even
attempted. Now, per goal:

* **Conjunct 1 closes.** `word_add (word i) (word 1) = word (i + 1)` is discharged by `WORD_ADD`.
* **Relations (4) and (1) attach.** `BIGNUM_FROM_MEMORY_POINTWISE_FRAME` matches the frame
  conclusion and `NSUM_DELETE` splits the pre-store array. The leftover is **exit goal A**, the
  frame's pre-state bundle:

  ```text
  `exists s.
       val (read X6 s1) < 2 EXP 64 /\
       read X6 s1 = word (val (read X6 s1)) /\
       (forall j. j < p /\ ~(j = i)
            ==> read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s5 =
                read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s) /\
       bignum_from_memory (word z,p) s =
       2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s) + Rghost`
  ```

  The frame's pre-state `s` occurs **only in its premises**, so `MATCH_MP_TAC` cannot recover it
  from the conclusion and leaves it as a goal variable. The `j ≠ i` limb preservation and the
  concrete `s = s1` instance are the two facts the simulation does not expose. This is the
  theorem-application gap, not a rewrite failure.
* **Relations (2), (3), (5) and `NESTED_CONSERVATION` attach.** `NSUM_APPEND_ONE` extends the
  running sum (`nsum {x9 | x9 < i + 1}` → `nsum {x9 | x9 < i} + f i`) and `NESTED_CONSERVATION`
  matches the carrier conclusion. The leftover is **exit goal B**, the carrier instantiation:

  ```text
  `exists A C Zi.
       A = C + Zi + nsum {k1 | k1 < MIN (SUC i) m - (SUC i - n)} (…) /\
       A = 2 EXP 64 * (2 EXP 64 * val (read X8 s3) + val (read X7 s2)) + val (read X6 s1) /\
       2 EXP 64 EXP i * C + 2 EXP 64 EXP i * Zi + Rghost =
       c + nsum {x9 | x9 < i} (…)`
  ```

  The three premises are `NESTED_CONSERVATION`'s hypotheses; the printed goals have `s5` where the
  simulation hypotheses (the accumulator at `s1`, operands preserved `s1 → s5`) would supply `s1`.
  The missing stage is recovering `A, C, Zi` and transporting the `nsum` across the preserved
  operands.
* The other three residual goals are the unchanged XCII.173 body/back-edge goals (inner body tail,
  outer body tail, outer back edge); this change does not touch them.

So the exit went from 1 opaque residual at 4 subgoals to **5 subgoals, two of which name exactly
which relation failed to instantiate**. It does **not** go to 0; the evaluator is therefore not run.

## 4. Non-regression

Artifact: `2044bbc1…` (396509 B) → `03c98200…` (397090 B). The six anchors are byte-identical:

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_bignum_add_BIGNUM_ADD_CORRECT.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_bignum_sub_BIGNUM_SUB_CORRECT.txt
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_bignum_add_BIGNUM_ADD_CORRECT.txt
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_bignum_sub_BIGNUM_SUB_CORRECT.txt
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt
```

`research/axis-a/evidence-keys.csv` has **253** data rows (254 lines with the header) and is not
modified; no ledger or aggregate file is touched.

## 5. Tests, clippy, full suite

New tests (`tests/xcii178_apply_decomposition.rs`, 3):

```
test a_missing_justification_cannot_be_emitted ... ok
test the_decomposition_coefficients_appear_in_the_emitted_tactic ... ok
test the_exit_tactic_is_generated_from_the_derived_decomposition ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The neighbouring derivation tests still pass (XCII.175/176/177: 3 + 4 + 5, green).

Full suite:

```
$ tools/cap.sh --timeout 5400 12G -- cargo test --offline -- --test-threads=1
rc=0; final block: test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.51s
cap.sh: group=380828 rc=0 sampled_group_peak_rss_kb=8499760 max_process_vmhwm_kb=2624028
```

Clippy:

```
$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 9.80s
cap.sh: group=403722 rc=0 sampled_group_peak_rss_kb=1640468 max_process_vmhwm_kb=753468
```

## 6. Resources (`AGENTS.md` §7a)

`free -g` / `/proc/pressure/memory` before the first run: available **109 GB**
(`cap = min(32G, 109/3 ≈ 36G) = 32G`, sized to the task — 12G build/test, 3G capture).

```
              total        used        free      shared  buff/cache   available
Mem:             125          15          92           0          18         110
Swap:            125          17         108
some avg10=0.33 avg60=0.81 avg300=0.83 total=1023214397
full avg10=0.31 avg60=0.77 avg300=0.78 total=1016155247
```

After the last run: available **109 GB**.

```
              total        used        free      shared  buff/cache   available
Mem:             125          16          98           0          11         109
Swap:            125          17         108
some avg10=0.05 avg60=0.18 avg300=0.18 total=1024009648
full avg10=0.04 avg60=0.15 avg300=0.15 total=1016809398
```

Every build/test/clippy ran through `tools/cap.sh`, one process at a time
(`--test-threads=1`), at **12G** (build class); the capture ran at **3G** (the `madd` proof class).
No cap fired. Cap lines, verbatim:

```
cap.sh: group=328470 rc=0 sampled_group_peak_rss_kb=1405520 max_process_vmhwm_kb=1443488    # cargo build --lib (12G)
cap.sh: group=340781 rc=0 sampled_group_peak_rss_kb=3310212 max_process_vmhwm_kb=2821008    # tests/xcii178_apply_decomposition (12G)
cap.sh: group=343226 rc=0 sampled_group_peak_rss_kb=2370368 max_process_vmhwm_kb=899652     # clippy (first) (12G)
cap.sh: group=344040 rc=0 sampled_group_peak_rss_kb=6149576 max_process_vmhwm_kb=353724     # cargo build --bins (12G)
cap.sh: group=346751 rc=0 sampled_group_peak_rss_kb=148944 max_process_vmhwm_kb=187756      # dry emit (3G)
cap.sh: group=346824 rc=20 sampled_group_peak_rss_kb=139332 max_process_vmhwm_kb=134588     # capture final (3G); rc=20 is Residual
cap.sh: group=354586 rc=20 sampled_group_peak_rss_kb=145636 max_process_vmhwm_kb=140876     # capture final2 (3G)
cap.sh: group=362126 rc=20 sampled_group_peak_rss_kb=143496 max_process_vmhwm_kb=138736     # capture final3 (3G)
cap.sh: group=367066 rc=0 sampled_group_peak_rss_kb=222888 max_process_vmhwm_kb=216652      # six anchors (12G)
cap.sh: group=377732 rc=0 sampled_group_peak_rss_kb=4295792 max_process_vmhwm_kb=1342488     # cargo build --bins (re-apply) (12G)
cap.sh: group=380828 rc=0 sampled_group_peak_rss_kb=8499760 max_process_vmhwm_kb=2624028     # full suite (final) (12G)
cap.sh: group=403722 rc=0 sampled_group_peak_rss_kb=1640468 max_process_vmhwm_kb=753468      # clippy (final) (12G)
```

## 7. What remains uncertified

* **No HOL verdict.** The capture is `Residual` at 5 subgoals (`c2865cfa…`); both `madd` rows stay
  `superseded`, ledger 253. No evaluator ran.
* **Two named instantiations are still missing** (T11.31.6), and they are now goals rather than a
  hidden `FAIL_TAC`:
  * the frame's pre-state `s`: recover `s = s1` and the `j ≠ i` limb preservation from the
    simulation's `MAYCHANGE`/step semantics;
  * the carrier terms `A, C, Zi`: instantiate `NESTED_CONSERVATION`'s premises from the accumulator
    relation and transport the `nsum` across the preserved operands.
* **The five relations are justified, not re-proved here.** Definitional facts are recorded
  expansions; the kernel-lemma facts cite `hyps=0` registrations (`NSUM_APPEND_ONE`,
  `BIGNUM_FROM_MEMORY_POINTWISE_FRAME`). This change consumes those registrations; it does not
  re-prove them.
* **Still open:** T11.34.1 (exit does not close), T11.31.6 (the instantiation stage), T11.26.1
  (the `madd` rows remain `superseded`), T11.38.5/.7/.9/.10.

## 8. Reproduction

```
free -g && cat /proc/pressure/memory          # require available >= 3 * cap
tools/cap.sh --timeout 1800 12G -- cargo build --offline --bins
tools/cap.sh --timeout 1800 12G -- cargo test --offline --test xcii178_apply_decomposition -- --test-threads=1
tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 3G --timeout 1800 --workdir .bench/xcii178/final3     # EMITTED_SUBGOALS=5, snapshot c2865cfa
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt \
  TEKMERION_XCII30_DUMP=.bench/xcii178/anchors \
  tools/cap.sh --timeout 1800 12G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --test-threads=1
sha256sum .bench/xcii178/anchors/*.txt | sort -k2
tools/cap.sh --timeout 5400 12G -- cargo test --offline -- --test-threads=1
tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
```

The capture artefacts and anchor dumps live under `.bench/xcii178/**` and are git-ignored.
