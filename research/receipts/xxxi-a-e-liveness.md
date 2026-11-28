# XXXI.A + XXXI.E — one static read/last-use analysis, and general liveness

**Date:** 2026-11-28
**Branch:** `staging`, HEAD `aec302b` (uncommitted; `main` untouched; nothing committed, nothing pushed)
**Files:** `src/tools/emit.rs` (embedded Tekmerion tactic), `tests/ix89/{ab_lib.ml,ab_gen.pl,framework_check.sh,run_gen.sh,ASSURANCE.md}`, 17 ARM answer fixtures.
**Shared framework:** untouched. `UPSTREAM_UNCHANGED 1` on every run.

## Verdict

- **Implemented and validated** on `add`/`sub`/`neg`: a single static read/last-use
  analysis over the decoded instruction sequence, computed once per proof, feeding a
  conservative liveness filter in `TEKMERION_ASSUMPTION_STATE_UPDATE_TAC`.
- **Large, real savings** (charged to the task, no L7):

  | task | strict before | strict after | Δ | matched after | human | ratio |
  |---|---:|---:|---:|---:|---:|---:|
  | add | 3,749,057 | **3,614,049** | −135,008 | **2,117,452** | 1,848,494 | 1.15× |
  | sub | 4,712,887 | **4,592,446** | −120,441 | **3,095,849** | 1,283,174 | 2.41× |
  | neg | 2,276,021 | **2,221,294** | −54,727 | **724,697** | 721,473 | **1.004×** |

- **The pre-registered target is NOT met.** `neg` matched-session is **724,697**, which is
  **3,224 above** the human 721,473 (1.004×). Every run is `STATEMENT_OK aconv=1 hyps=0
  axioms=3`; the 39/39/35 goals and 7/13/13 bridge hypotheses are `aconv`-identical to the
  upstream backend. The shortfall is a genuine floor of conservative liveness under this
  framework, not a static-analysis blocker (§4).

## 1. The analysis (computed once per proof)

`decode_ths` from the exec rule (`ARM_MK_EXEC_RULE`) maps each byte offset to a theorem
whose conclusion names the **concrete decoded instruction**. On the first step the tactic
folds that array into the instruction sequence, assigns each instruction its 1-based step,
and records:

- **read keys** per instruction — every component term it names (source *and* destination,
  a superset of true reads), plus the flags its condition/`ADC`/`SBC` form consults, plus
  PC (the fetch); a load adds the 8-byte word offsets at its immediate offset;
- **write keys** for flags (an under-approximation: only mnemonics that definitely set
  flags), and the first store step;
- from these, a **last-use step per component key** and a **flag epoch table** (a flag fact
  dies at the next flag write if no read of that flag remains before it).

Keys: `reg:<i>`, `flag:<CF|ZF|NF|VF>`, `mem:<immediate byte offset>`, `PC`, `zero`.
Memory is keyed by the load/store **immediate offset**, so an input-array fact dies after
its own load, not after the last load of any address. It is cached on the decode array's
physical identity; every later step reuses it. It prints one `TEKMERION_LIVENESS` line and
one `TEKMERION_LIVE step=… dropped=… assume_cost=…` line per step.

The analysis is conservative on purpose: a superset of reads only keeps a fact longer; it
can never drop one whose component is read later. Memory liveness is additionally **frozen
from the first store step onward**, so a store-produced fact always survives to the final
proof (the supersede rule still removes what a later store overwrites). Dropping an
unclassified component, or a fact with no state read, is never done.

`TEKMERION_LIVENESS=0` disables the filter at run time (the fallback); the pre-liveness
figures below were measured this way.

### neg last-use table

```
instructions=20 first_store=18
PC@20  reg:0@19 reg:1@7 reg:2@18 reg:3@18 reg:4@19 reg:5@19 reg:6@13 reg:7@12
mem:0@1 mem:8@1 mem:16@7 mem:24@7  flag:CF@12 flag:ZF@17
```

So liveness drops `n_0,n_1` at step 2, `n_2,n_3` at step 8, `X1` at step 8, `X7` at 13,
`X6` at 14, and `X2,X3` at 19; the flag epochs drop `CF/NF/VF` at 14 and `ZF` at 18.

## 2. Per-task assumption bucket

Measured at HEAD with `TEKMERION_LIVENESS=0` (before) and default (after):

| task | assume before | assume after | Δ assume | sim before | sim after |
|---|---:|---:|---:|---:|---:|
| add | 241,266 | 111,392 | −129,874 | 637,768 | 504,346 |
| sub | 207,403 | 91,935 | −115,468 | 546,616 | 428,089 |
| neg | **121,843** | **66,955** | **−54,888** | 414,793 | 360,962 |

`neg` strict is exactly `2,276,021 − 54,727 = 2,221,294`; `L7 = 1,496,597` (measured in
`matched_session.sh neg`: `MATCHED_RESULT … l7=1496597 task=724697 total=2221294`).

## 3. Validation (final theorem + bridge, not intermediate assumptions)

Because liveness drops dead facts, the intermediate assumption sets differ from upstream
**by design**. The sanctioned comparison is goals + bridge + final statement
(`TEKMERION_AB_MODE=goals`, now the default of `run_gen.sh`):

| task | goals | bridge hyps | STATEMENT_OK (tekmerion) | STATEMENT_OK_UP | task-only |
|---|---:|---:|---|---|---:|
| neg | 39/39 aconv | **7 aconv** | ok, hyps=0, axioms=3 | ok | 724,697 |
| add | 39/39 aconv | **13 aconv** | ok, hyps=0, axioms=3 | ok | 2,117,452 |
| sub | 35/35 aconv | **13 aconv** | ok, hyps=0, axioms=3 | ok | 3,095,849 |

`ab_lib.ml` still compares **every goal** in all modes and **always** compares the bridge
hypotheses; only the per-state intermediate assumption lists are skipped in `goals` mode.
`full` mode is retained for a backend without liveness.

## 4. Why the ≈11.5 K projection is not reached (precise)

The ≈11.5 K figure multiplied the `s11–s17` residual (607/step, memory facts gone) by all
19 steps. Steps 1–7 and 18–19 cannot reach that residual:

- `neg` loads at steps 1 (`x+0,x+8`) and 7 (`x+16,x+24`). `n_2,n_3` are needed at step 7,
  so they are carried across the six write spines of steps 2–7; per-offset liveness already
  removes `n_0,n_1` at step 2.
- The base register `X0` (= `z`) is read by both stores (steps 18–19) and is carried from
  step 1; dropping it earlier leaves the store address symbolic, the produced memory fact
  keeps a stale state read, and `DISCARD_OLDSTATE_TAC` removes it.
- The two store-produced output facts (`z+0,z+8`) must be propagated through step 19 for
  the final `INT_ARITH` close. **Measured:** allowing memory liveness at step 19 drops them
  and the proof fails in the bridge (`REAL_ARITH … linear_ineqs: no contradiction`), so the
  freeze from the first store step is required.

The measured floor is therefore `66,955` (assume) rather than `≈11.5 K`. The liveness
filter is not the blocker; the remaining live facts are genuinely live under the stated
conservative criterion.

## 5. Commands, exits, resources

```
free -g (before runs):  total 125, used 34–37, free 74–79, available 88–91
df -h /mnt/1tb_kingston: 264 GB available
```

| command | rc |
|---|---:|
| `cargo build --release --offline` | 0 |
| `TEKMERION_RECORD_ANSWERS=1 cargo test --offline --test tools_emit` | 0 (14 ok) |
| `cargo test --offline --no-fail-fast` | 0 (45 suites ok, 0 failed) |
| `cargo clippy --offline --all-targets -- -D warnings` | 0 |
| `tests/ix89/run_gen.sh plain {add,sub,neg}` | 0, `STATEMENT_OK` |
| `tests/ix89/matched_session.sh neg` | 0, matched 724,697 |
| `TEKMERION_AB_MODE=goals framework_check.sh ab <task>` ×3 | 0, `AB_IDENTICAL` |
| `tests/ix89/framework_check.sh hashes` | 0, `UPSTREAM_UNCHANGED 1` |

Every HOL build ran through `tools/cap.sh 12G -- make -j1`, one at a time; no cap fired.
Logs: `.bench/xxx-live/` (git-ignored).

## 6. Changed files

- `src/tools/emit.rs`: the analysis + liveness filter in `TEKMERION_ARM_TACTIC`
  (`TEKMERION_LIVENESS`, `TEKMERION_DEAD_READS`, flag epochs, the `TEKMERION_LIVENESS`
  runtime switch), threaded `step`/`live` through `TEKMERION_ARM_STEP_TAC`.
- `tests/ix89/ab_lib.ml`, `ab_gen.pl`, `framework_check.sh`: `TEKMERION_AB_MODE=goals`.
- `tests/ix89/run_gen.sh`: defaults `TEKMERION_AB_MODE=goals`.
- `tests/ix89/ASSURANCE.md`: documents the new comparison contract.
- 17 ARM answer fixtures re-recorded (`TEKMERION_RECORD_ANSWERS=1`).

## Orchestrator verification and the miss (append)

Re-read from the run artefacts, not the prose:

```
.bench/xxx-live/run_add_plain.log   STAMP_INFERENCES 3614049  STATEMENT_OK aconv=1 hyps=0 axioms=3
.bench/xxx-live/run_sub_plain.log   STAMP_INFERENCES 4592446  STATEMENT_OK
.bench/ix89/gen/arm_neg_p25519.plain.correct  2221294        STATEMENT_OK
.bench/ix89/matched/arm_neg_p25519.correct    724697         STATEMENT_OK
.bench/ix89/ab/{add,sub,neg}/ab.correct  AB_INFERENCES tekmerion 2117452 / 3095849 / 724697
```

The `.bench/ix89/gen/arm_{add,sub}_p25519.plain.correct` files are **stale** (overwritten by the
earlier assurance run); the liveness totals for add/sub are in `.bench/xxx-live/run_*_plain.log`.
Future runs should write one canonical `.correct` per task.

**Against the pre-registered target (`XXXI.0.3`):**

| task | strict | matched | human | ratio | target |
|---|---:|---:|---:|---:|---|
| add | 3,614,049 | 2,117,452 | 1,848,494 | 1.145× | — |
| sub | 4,592,446 | 3,095,849 | 1,283,174 | 2.412× | — |
| neg | 2,221,294 | **724,697** | 721,473 | **1.0045×** | **< 721,473 — MISSED by 3,224** |

The mechanism is general and wins large on add/sub, but it does **not** clear the neg bar. The miss is
a floor of conservative liveness, not an analysis failure: the step-7 load needs `n_2,n_3` (so they
cross steps 2–7), `X0` is read by both stores and must be carried from step 1, and the store-produced
`z+0,z+8` memory facts are required by the final `INT_ARITH` close (allowing memory liveness there
makes the proof fail). The remaining 3,224 is the next item (state-engine fast path / static frame),
not a reason to relabel this result.
