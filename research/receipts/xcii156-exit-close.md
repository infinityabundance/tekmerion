# XCII.156 — the outer-exit close: capture, conjunct 1, and the remaining carry bound (T11.27.6 / T11.26.1)

**Status: the outer exit is exercised on the *actual* exit subgoal (XCII.155's probe
had stepped the wrong goal — see §2). The ghost capture of `X6` works: after
`GHOST_INTRO_TAC `cout:int64` `read X6`` and `ARM_SIM_TAC (1--3)`, the goal carries
`read X0 s3 = cout` and `read X6 s3 = cout` (hypotheses 15 and 30), so the returned
carry linkage survives the simulation. Conjunct 1 — `mem = lowdigits (a*b+c) p` —
**closes** on the real goal: naming `dA`/`dB`, `REINDEX`, `GSYM DIAG_TRUNC`,
`SUM_RECOVER` (twice), `BRIDGE_POS`, then the modular relaxation `CONJ1`. Conjunct 2
— `m+n<=p ==> B^p*val cout + mem = a*b+c` — does **not** close, and the reason is
not the discarded `mov`: the captured exit carries no bound on the input addend
`c`. `CARRY_TERM` needs `a*b+c < 2*B^p`, which needs `c < B^p`; the exit hypotheses
carry `mem < B^p` but never `c < B^p`. So the two items named in the ticket
(ghost-capture `X6`; assemble conjunct 1) are necessary but not sufficient: the loop
invariant must also carry `c < 2 EXP(64*p)` (the upstream reference carries the
`highdigits`/`lowdigits` decomposition for exactly this reason). `emit --mode answer`
still refuses; no evaluator run, no judge `OK`. Six anchors byte-identical,
`cargo test --offline` green, clippy `-D warnings` clean, ledger untouched at 253.**

---

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g                     # session start
               total        used        free      shared  buff/cache   available
Mem:             125          89          26           0          10          35
Swap:            125          80          45

$ free -g                     # before the test/anchor runs (host recovered)
               total        used        free      shared  buff/cache   available
Mem:             125          57          64           0           4          68
Swap:            125         125           0
```

Cap = `min(12G, available/3)`, checked with `free -g` before each family of runs:
**3G** for the whole-prelude lemma/anchor emissions and captures (the captures peak
at ~160 MB; the build/`cargo test` group peaks at ~2.2 GB with a max process
≤1.1 GB) and **8G** for the full `cargo test`/clippy runs. Every command ran through
`tools/cap.sh`; one proof at a time; no network; the stamped kernel
`.bench/hol-light-stamp3` and the approved genuine prelude `.bench/xcii34/gen` were
reused with no rebuild. `.bench/` is git-ignored. `/usr/bin/time -v` is absent; the
wrapper's `sampled_group_peak_rss_kb` / `max_process_vmhwm_kb` lines are the memory
record.

---

## 2. Correcting the probe: XCII.155 stepped the outer body, not the exit

`ENSURES_WHILE_UP_TAC ... THEN REPEAT CONJ_TAC THENL [init; body; back; exit]`
leaves the inner-loop bundle (from `body`) at the **head** and the outer exit
**second**. HOL Light's `p()` prints the stack in reverse, so the XCII.155 probe
saw the exit printed first and then applied its `ABBREV`/`REINDEX`/`BRIDGE_POS`
steps to the head — the outer **body** goal (`0 < MIN … /\ ensures …`). That is why
`conj1_a` / `split` there failed with `MATCH_MP_TAC: No match` / `CONJ_TAC`: they
were aimed at a triple, not the arithmetic.

XCII.156 rotates the stack with `r 1` (HOL Light `tactics.ml`, `rotate`) so the exit
is the head before stepping. After `r 1` the goal is the exit, verbatim:

```
`read (memory :> bytes (word z,8 * p)) s3 = lowdigits (a * b + c) p /\
 (m + n <= p
  ==> 2 EXP (64 * p) * val cout + read (memory :> bytes (word z,8 * p)) s3 =
      a * b + c)`
```

with `read X6 s3 = cout` (hyp 15), `read X0 s3 = cout` (hyp 30), the invariant
`2 EXP(64*p)*(2 EXP 64 * val(read X7 s3) + val cout) + mem = c + S_inline`
(hyp 16), `read(memory,8*n) s3 = b` (17), `read(memory,8*m) s3 = a` (18), and
`mem = read(memory,8*p) s3`.

---

## 3. The capture and the conjunct-1 assembly (verbatim from the sealed capture)

The probe is `.bench/xcii156/probe.sh` (same stamp3 kernel + genuine prelude +
object as XCII.155) applied to `.bench/xcii156/cand156.txt` — XCII.151's candidate
with item 3 (the exit) replaced by

```
GHOST_INTRO_TAC `cout:int64` `read X6` THEN ARM_SIM_TAC BIGNUM_MADD_EXEC (1--3) THEN ALL_TAC
```

then `r 1`, then the assembly steps. Verbatim status from `.bench/xcii156/e4.log`:

```
===STEP abbrev_dA OK===
===STEP abbrev_dB OK===
===STEP rw_eq OK===          (* s_inline = s_named *)
===STEP rw_eq_prove OK===    (* GSYM(abbrev) + BETA *)
===STEP rw_re OK===
===STEP rw_re_prove OK===    (* REINDEX on the named operands *)
===STEP rw_diag OK===
===STEP rw_diag_prove OK===  (* GSYM DIAG_TRUNC *)
===STEP Zbound OK===
===STEP Zbound_prove OK===   (* mem < B^p *)
===STEP sumA OK===
===STEP sumA_prove OK===     (* SUM_RECOVER: nsum dA = a *)
===STEP sumB OK===
===STEP sumB_prove OK===     (* SUM_RECOVER: nsum dB = b *)
===STEP bridge OK===
===STEP bridge_prove OK===   (* BRIDGE_POS *)
===STEP split OK===          (* CONJ_TAC *)
===STEP conj1 OK===          (* conjunct 1 closes: CONJ1 + bridge *)
===STEP conj2disch OK===     (* m+n<=p assumed; carry remains *)
```

The exact sequence on the exit goal:

```
GHOST_INTRO_TAC `cout:int64` `read X6` THEN
ARM_SIM_TAC BIGNUM_MADD_EXEC (1--3) THEN
ABBREV_TAC `dA = \u:num. val (read (memory :> bytes64 (word_add (word x) (word (8*(u))))) s3)` THEN
ABBREV_TAC `dB = \u:num. val (read (memory :> bytes64 (word_add (word y) (word (8*(u))))) s3)` THEN
(* s_inline = s_named, then rewrite the invariant *)
SUBGOAL_THEN `s_inline = s_named` (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
  [REWRITE_TAC[GSYM eqA; GSYM eqB; BETA_THM]; ALL_TAC] THEN
(* s_named = REINDEX ... ; t_rhs = GSYM DIAG_TRUNC ... *)
SUBGOAL_THEN `s_named = t_rhs` (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
  [REWRITE_TAC[REINDEX]; ALL_TAC] THEN
SUBGOAL_THEN `t_rhs = d_rhs` (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
  [REWRITE_TAC[GSYM DIAG_TRUNC]; ALL_TAC] THEN
(* mem < B^p *)
SUBGOAL_THEN `mem < 2 EXP (64*p)` ASSUME_TAC THENL
  [REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
   MATCH_ACCEPT_TAC (ISPECL [`p:num`; `word z:int64`; `s3:armstate`] BIGNUM_FROM_MEMORY_BOUND);
   ALL_TAC] THEN
(* SUM_RECOVER: nsum dA = a, nsum dB = b *)
SUBGOAL_THEN `nsum {i | i < m} (\i. 2 EXP (64*i) * dA i) = a` ASSUME_TAC THENL
  [MATCH_MP_TAC (ISPECL [`word x`; `dA`; `m`; `a`; `s3`] SUM_RECOVER) THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
SUBGOAL_THEN `nsum {j | j < n} (\j. 2 EXP (64*j) * dB j) = b` ASSUME_TAC THENL
  [MATCH_MP_TAC (ISPECL [`word y`; `dB`; `n`; `b`; `s3`] SUM_RECOVER) THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
(* BRIDGE_POS at the named goal *)
SUBGOAL_THEN `(d_rhs + c) MOD 2 EXP (64*p) = lowdigits (a*b+c) p` ASSUME_TAC THENL
  [REWRITE_TAC[BRIDGE_POS] THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
(* conjunct 1: EQ_TRANS through (d_rhs + c) MOD B^p; the first half is CONJ1 *)
CONJ_TAC THENL
  [MATCH_MP_TAC EQ_TRANS THEN EXISTS_TAC `(d_rhs + c) MOD 2 EXP (64*p)` THEN CONJ_TAC THENL
    [MATCH_MP_TAC (ISPECL [`2 EXP (64*p):num`; `c:num`; d_rhs;
        `2 EXP 64 * val (read X7 s3) + val (cout:int64):num`;
        `read (memory :> bytes (word z,8*p)) (s3:armstate):num`] CONJ1) THEN ASM_REWRITE_TAC[];
     ASM_REWRITE_TAC[]];
   ALL_TAC] THEN
(* conjunct 2 *)
DISCH_TAC THEN ...
```

`conj1` reuses the same `EQ_TRANS`/`CONJ1` split shown above; after it the goal is
verbatim the carry:

```
`m + n <= p
 ==> 2 EXP (64 * p) * val cout + read (memory :> bytes (word z,8 * p)) s3 =
     a * b + c`
```

### 3.1 The four arithmetic lemmas (all proved in the genuine prelude)

`.bench/xcii156/lemtest.ml`, run through `lemtest.sh` (kernel + genuine prelude, no
ELF capture), proves and prints:

```
===LEMMA CONJ1 OK===
===LEMMA CARRY OK===
===LEMMA CARRY_LAST OK===
===LEMMA EXIT_CARRY OK===
```

- `CONJ1` — `mem < N /\ N*V + mem = c + S ==> mem = (S + c) MOD N`. The modular
  relaxation of conjunct 1 (`MOD_MULT_ADD` + `MOD_LT`).
- `CARRY` — the carried lemma already in `.bench/xcii155/madd_lemmas.ml`:
  `0<N /\ a*b<N /\ c<N /\ N*H+mem=c+a*b /\ mem=(a*b+c) MOD N ==> H=(a*b+c) DIV N /\ H<2`.
- `CARRY_LAST` — dropping a zero high word: `h=0 /\ N*(2 EXP 64*h+l)+mem=c+a*b
  ==> N*l+mem=a*b+c`.
- `EXIT_CARRY` — the full returned-carry package: from `0<p`, `a*b<N`, `c<N`,
  `mem=(a*b+c) MOD N` and `N*(2 EXP 64*h+l)+mem=c+a*b`, gives `h=0`,
  `l = (a*b+c) DIV N` and `N*l+mem=a*b+c`.

`EXIT_CARRY` is exactly the conjunct-2 closer **once its hypotheses are available**.

---

## 4. The outcome, honestly

### 4.1 Conjunct 1 closes

`conj1 OK` above is on the real exit goal. Conjunct 1 uses only
`BRIDGE_POS`/`REINDEX`/`DIAG_TRUNC`/`SUM_RECOVER`/`CONJ1`, no bound on `c`. This is
the first time the conjunct-1 assembly is demonstrated end-to-end on the exit (not
the body).

### 4.2 Conjunct 2 is blocked by a missing invariant conjunct: `c < B^p`

Conjunct 2 reduces to the carry equation above, but the captured exit **has no
bound on `c`**. The hypotheses are exactly those listed in §2 (0–37 in the capture
log); none is `c < 2 EXP(64*p)` or `bignum_from_memory(z,p) < 2 EXP(64*p)`. They
carry `mem < B^p` (the *current* destination) but neither the entry `c` nor its
bound.

`CARRY_TERM` / `EXIT_CARRY` need `a*b+c < 2*2 EXP(64*p)`. Under `m+n<=p`,
`a*b < B^p` is derivable, but `c < B^p` is not: `c` is the original `z` value,
which the `ENSURES_WHILE_UP` exit obligation does not see (that obligation is
`ensures (invariant p) post`, standalone — the entry precondition, which contains
`bignum_from_memory(z,val p) = c`, is discharged by the initial obligation and is
not a hypothesis at the exit). So `CARRY_TERM` correctly does not fire.

The upstream reference (`arm/proofs/bignum_madd.ml`, lines 126–132) avoids this by
carrying the decomposition into the invariant:
`bignum_from_memory(word_add z (word(8*k)), p-k) s = highdigits c k` and
`lowdigits c k`. At `k=p` that gives `c DIV B^p = highdigits c p = 0`, hence
`c < B^p`. The XCII.151 candidate's invariant (`mem = c + S`) does not carry it.

**The fix is therefore an invariant change**: add `c < 2 EXP(64*p)` (or the
`highdigits`/`lowdigits` decomposition) to the loop invariant, so the exit
obligation can apply `EXIT_CARRY`. That is a body/initial re-proof, not the ghost
capture or the conjunct-1 assembly.

---

## 5. What was changed in the shared emitter

`PositionalRelation::outer_exit_attachment` (`src/tools/arith_derive/positional.rs`)
now emits, after the register linkage, the concrete exit sequence:

- the returned-carry capture `(5a)`: `GHOST_INTRO_TAC `cout:int64` `read X6` THEN
  ARM_SIM_TAC <EXEC> (1--3)`, with the note that `ARM_STEPS` discards the old state
  and the capture is what preserves `read X0 = read X6`;
- the conjunct-1 assembly `(5b)`: `s_inline = s_named` (GSYM ABBREV + BETA),
  `REINDEX`, `GSYM DIAG_TRUNC`, `SUM_RECOVER` (`nsum dA = a`, `nsum dB = b`),
  `BRIDGE_POS`, `CONJ1`;
- the conjunct-2 note `(5c)`: `CARRY_TERM` needs `a*b+c < 2*B^p`, hence
  `c < 2 EXP (64*p)`, which the captured exit does not carry, so the invariant must
  also carry the entry bound (as the upstream reference's highdigits decomposition
  does).

The test `the_outer_exit_names_the_operand_reads_for_bridge_pos` is extended to pin
`GHOST_INTRO_TAC`, `SUM_RECOVER`, `REINDEX`, `DIAG_TRUNC`, `CONJ1`, and the
`c < 2 EXP (64*p)` requirement. The emitted relation is still only *named*
(beta-equal), never altered; no premise dropped, no lemma statement changed.

---

## 6. Six anchors byte-identical

Re-emitted from this tree with `target/debug/emit` / `emit_x86`
(`--mode answer`), one capped process at a time into
`.bench/xcii156/anchors/`:

```
$ sha256sum …/answer.txt                                   bytes
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm.bignum_add.BIGNUM_ADD_CORRECT              376129
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm.bignum_sub.BIGNUM_SUB_CORRECT              376644
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86.bignum_add.BIGNUM_ADD_CORRECT              372319
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86.bignum_sub.BIGNUM_SUB_CORRECT              376452
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT      373177
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT      377206
```

All six match the published identities and byte counts. (The change is confined to
the `madd` outer-exit emission text; add/sub never enter it.)

---

## 7. Tests, clippy, ledger

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 8G -- cargo test --offline
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out
cap.sh: group=3100489 rc=0 sampled_group_peak_rss_kb=2165412 max_process_vmhwm_kb=679028
```

`cargo test --offline` exits `rc=0` across all suites (including the doc-tests). The
targeted exit test passes:

```
$ … cargo test --offline --test tools_arith_derive the_outer_exit_names_the_operand_reads_for_bridge_pos -- --exact
test the_outer_exit_names_the_operand_reads_for_bridge_pos ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 123 filtered out
```

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.86s
cap.sh: group=3110213 rc=0 sampled_group_peak_rss_kb=2280116 max_process_vmhwm_kb=637316

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 600 8G -- cargo test --offline --test axis_a_ledger
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=3110936 rc=0 sampled_group_peak_rss_kb=25852 max_process_vmhwm_kb=26308
```

The ledger is untouched: `axis_a_ledger` still asserts exactly **253**
`official_accepted` rows (`assert_eq!(ledger_ok.len(), 253, …)` passes).

Final diff:

```
$ git --no-pager diff --stat
 src/tools/arith_derive/positional.rs | 70 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 tests/tools_arith_derive.rs          | 21 +++++++++++++++++
 2 files changed, 91 insertions(+)
```

---

## 8. What this does **not** prove

- **The `madd` close is still open.** `emit --mode answer` refuses (`rc=1`, no
  `answer.txt`); no `combine-answer-and-setup.py`, no evaluator run, no judge `OK`,
  no `PROFILE`. Both `madd` rows stay `superseded`; the ledger is untouched at 253.
- **Conjunct 2 needs the invariant to carry `c < 2 EXP(64*p)`** (§4.2). The ghost
  capture and the conjunct-1 assembly are done; the returned carry additionally
  needs the entry bound (or the upstream highdigits decomposition).
- **The whole theorem also has the inner-loop bundle open** (the `ENSURES_WHILE_PADOWN`
  obligations), which is a separate, pre-existing gap; it is not touched here.
- **Scope.** ARM `madd`, base `B = 2^64`. The x86 transfer (T11.26.2) and the family
  reuse (T11.27.7) are untouched.

---

## 9. Reproduce

```
$ free -g
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1200 8G -- cargo build --offline --bin emit --bin emit_x86
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1200 8G -- \
    cargo test --offline --test tools_arith_derive \
    the_outer_exit_names_the_operand_reads_for_bridge_pos -- --exact
$ MEMCAP=3G tools/cap.sh --timeout 900 4G -- .bench/xcii156/lemtest.sh .bench/xcii156/lemtest.ml run
$ LEMMAS=$PWD/.bench/xcii156/lemmas.ml MEMCAP=4G \
    tools/cap.sh --timeout 1600 4G -- .bench/xcii156/probe.sh .bench/xcii156/cand156.txt e
$ sha256sum .bench/xcii156/anchors/*/*/answer.txt
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 8G -- cargo test --offline
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
```

The capture artefacts (`.bench/xcii156/**`) are git-ignored. `.bench/xcii156/lemmas.ml`
is `.bench/xcii155/madd_lemmas.ml` plus `CONJ1`, `CARRY_LAST`, `EXIT_CARRY` and
`SUM_RECOVER`.
