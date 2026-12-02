# XCII.9 — x86 non-alt P-521 tripling: the rotation-seed relation wired and closed

- **Date:** 2026-12-02
- **Branch / HEAD:** `staging` @ `f93df1c` (no branch, commit or push made)
- **Task:** `x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT`
- **Outcome:** the missing leaf is proved as a kernel lemma (`hyps=0`), wired
  through a structure-gated route, and the **official evaluator (unmodified,
  x86, `emit_x86`) returns `OK`**.
- **Diagnosis this follows:** `research/receipts/xcii8-x86-p521-triple.md`.

## 1. The lemma (ported from the human proof)

The upstream `overflowbit8lemma` in
`.bench/s2n-bignum/x86/proofs/bignum_triple_p521.ml` is the mathematical
content; it is ported verbatim into `tools/bridge_triple_ref.ml` as
`BRIDGE_DOUBLE_SHIFT_OVERFLOW`:

```
|- !n:int64.
       val n < 2 EXP 9
       ==> (~(ival(word_shl n 54) + ival(word_shl n 54) =
              ival(word_add (word_shl n 54) (word_shl n 54))) <=>
            bit 8 n)
```

Kernel check (standalone, `needs "x86/proofs/base.ml"`):

```
LEMMA_OK hyps=0 axioms=3
```

`hyps=0`: the antecedent is discharged inside the proof, so the theorem has no
hypotheses. `axioms=3` is the ambient HOL Light basis count, unchanged by the
proof (no new axioms, no `CHEAT_TAC`).

## 2. How the close uses it

`ACCUMULATE_ARITH_TAC` keeps the linear digit equation for the first ADOX step
and passes the flag equivalence `(2^64 <= A) <=> carry_sN` to `SUBST_ALL_TAC`,
which discards it. The digit equation therefore contains the *uninterpreted*
atom

```
P = ival(word_shl n 54) + ival(word_shl n 54) =
    ival(word_add (word_shl n 54) (word_shl n 54))
```

as `bitval P`, and `BITBLAST_THEN` cannot evaluate `ival`. The new tactic
`BRIDGE_TRIPLE_RAW_REF_SEED_TAC` (in `tools/bridge_triple_ref.ml`):

1. finds the top-limb word `v` from a `word_shl v 54` occurrence in the kept
   hypotheses;
2. derives `val v < 2 EXP 9` from the guard hypothesis (the bignum bound
   `... + 2^k * val v < p`), by an `ARITH_TAC` subgoal on the addend that
   contains `v` plus `ASM_ARITH_TAC`;
3. instantiates the lemma to get `~P <=> bit 8 v`, re-orients it to
   `P <=> ~(bit 8 v)`, and rewrites `P` in every hypothesis;
4. hands the result to `BRIDGE_FINISH_KEEP_TAC` as before.

The working rewrite leaves the atom as `bitval(~(bit 8 n_8))`, which the
bit-blaster evaluates by case-splitting on `bit 8 n_8`. A prototype that
instead rewrote to `1 - bitval(bit 8 n_8)` (via `BITVAL_NOT`) stayed **SAT**
even with `TEKMERION_SLICE_CONTROL=full`: the blaster treats the bare
`bitval(bit 8 n_8)` as an atom. This is recorded because the xcii8 probe
reported the bare boolean equivalence as sufficient; it is sufficient in the
blaster's own encodings only when the `bitval` argument remains a reducible
boolean formula, which the `~` form is.

`TRIPLE_RAW_VAL_WORD`, `BRIDGE_TRIPLE_RAW_REF_TAC` and every other route are
unchanged.

## 3. The gate (structure, not task id)

`src/tools/emit.rs`:

- `triple_rotation_seed(steps)` recovers the seed from the decoded slice: an
  `adox` occurs, and some `shl`/`sal r, k` is immediately followed by
  `add r, r` on the same register. It returns `k`.
- `guarded_triple_post(op, guarded, seed, state, modulus)` selects
  `post_text_guarded_triple_seed` only when `op == "triple"`, the spec is
  guarded, and `seed == Some(54)`. Every other slice — including a guarded
  tripling with no seed — keeps `post_text_guarded_triple` and therefore
  `BRIDGE_TRIPLE_RAW_REF_TAC`.
- `route_support_sources` now also recognises the new entry point, so the
  support file is inlined.

The emitter gate is covered by four unit tests in `src/tools/emit.rs`
(`mod backend_tests`), in particular:

```
the_rotation_seed_is_recovered_from_shl_add_then_adox   (shl rbx,0x36; add rbx,rbx; stc; adox -> Some(54))
a_slice_without_the_seed_keeps_the_plain_raw_route       (adox without shl;add -> None; post has no SEED entry)
a_seeded_slice_selects_the_rotation_route
the_shl_add_form_without_adox_is_not_a_seed              (shl;add with no adox -> None)
```

The third test is the required negative: a slice without the seed does not get
the extra relation. A shift other than 54 also keeps the plain route, which is
asserted in the same test.

## 4. Official evaluator (unmodified, x86, `emit_x86`)

Workdir `.bench/xcii9-official-wd`, eval `eval-20261202_030341`, `num_cores=1`,
tracked 120 s budget, timeout not raised. Emitted answer: 370,602 bytes,
accumulate set unchanged (`[4;8;9;...;62]`, `entry=3 last=63`), tail:

```
BRIDGE_TRIPLE_RAW_REF_SEED_TAC (CONV_TAC (ONCE_DEPTH_CONV BIGNUM_OF_WORDLIST_CONV)) p_521
```

Verbatim:

```
x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT: syntactic check PASSED
PROFILE x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT 73.694 OK
```

`verdicts.csv`:

```
Problem,Verdict
x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT,OK
--,
SUMMARY,
OK,1
```

The run peaked at `sampled_group_peak_rss_kb=1511560`
(`max_process_vmhwm_kb=1459052`) under `tools/cap.sh --timeout 3600 12G`.

## 5. Siblings (re-run because the inlined support file changed)

Both tasks inline `tools/bridge_triple_ref.ml`, so both were re-run; the
rotation-seed entry point is *not* selected for either (neither has an `adox`;
the x86 alt disassembles to `mul`/`add`/`adc` only). Eval
`eval-20261202_030627`, `num_cores=1`:

```
PROFILE arm.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT 106.169 OK
PROFILE x86.bignum_triple_p521_alt.BIGNUM_TRIPLE_P521_ALT_CORRECT 70.146 OK
```

```
Problem,Verdict
arm.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT,OK
x86.bignum_triple_p521_alt.BIGNUM_TRIPLE_P521_ALT_CORRECT,OK
--,
SUMMARY,
OK,2
```

## 6. Tree health (verbatim)

`free -g` at the first run: `total 125`, `free 75`, `available 96`. Disk: 190 G
avail. (A later re-run of the exact command list below: `free 67`,
`available 88`.) The listed commands were run exactly as written, each through
`tools/cap.sh 12G` (rc=0 for every invocation):

```
tools/cap.sh 12G -- cargo build --offline
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.07s
tools/cap.sh 12G -- cargo clippy --offline --lib --tests -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.15s
tools/cap.sh 12G -- cargo test --offline --lib
test result: ok. 215 passed; 0 failed; 0 ignored
tools/cap.sh 12G -- cargo test --offline --test tools_derive
test result: ok. 26 passed; 0 failed; 0 ignored
tools/cap.sh 12G -- cargo test --offline --test tools_emit
test result: ok. 14 passed; 0 failed; 0 ignored
tools/cap.sh 12G -- cargo test --offline --test structure_dispatch
test result: ok. 17 passed; 0 failed; 0 ignored
tools/cap.sh 12G -- cargo test --offline --test axis_a_ledger
test result: ok. 5 passed; 0 failed; 0 ignored
```

(A cached re-run of the last five produced the same counts: 215, 26, 14, 17,
5.) The three byte-identity fixtures are add/sub/neg only; none inlines
`bridge_triple_ref.ml`, so they are unaffected and still pass.

## 7. Ledger

`x86.bignum_triple_p521` is still recorded as `official_failure` in
`research/axis-a/coverage.csv`. **That status is now stale**: the unmodified
official evaluator returns `OK` (Section 4). Per the brief this receipt does
not edit `research/axis-a/**`; the orchestrator should promote the row to
`official_accepted` (the entry is the single former `official_failure`).

## 8. Files changed

- `tools/bridge_triple_ref.ml` — added `BRIDGE_DOUBLE_SHIFT_OVERFLOW` and
  `BRIDGE_TRIPLE_RAW_REF_SEED_TAC`; existing definitions unchanged.
- `src/tools/emit.rs` — `triple_rotation_seed`, `guarded_triple_post`,
  `post_text_guarded_triple_seed`, support-source gate, and four tests.
- `research/receipts/xcii9-x86-p521-triple-close.md` — this receipt.

No theorem statement, problem/setup/evaluator script, timeout, or existing
test was changed.
