# LXXXVI — README add and P-521 solver claims, re-measured at HEAD

- **Date:** 2026-12-01
- **Branch:** `staging`
- **HEAD:** `21947f4ebcee787de43957823dd79533515a7528` (`RV.49: adder semantic correspondence …`)
- **Working tree:** clean at the start of the runs (`git status --short` → 0 lines).
- **Identity pins:**
  - `tools/bridge.ml` `sha256 7b514cf8eae586cc877fe858f235dbc00cc64db6a96d5a29c84cf63e894abe28`
    (matches the digest recorded in commit `501dec1`)
  - `tools/bridge_seeded.ml` `sha256 742b129d4ed2a306db3c378e99c95530d055733f02725eed859882f8ff4b3ff3`
  - `target/release/emit` `sha256 807a0e8f5383f32678edafff1c21962160febde30242ef2726d3d657fe183b3c`
  - `tests/ix89/run_gen.sh` `sha256 216e11cb7fa0da23648e59ca4d11fafbc34e0fb5cf85343f21eeb3d36c9371ee`
  - `tests/ix89/matched_session.sh` `sha256 47842448831cbbedcb02f1854919b1016c9a02fe3b3d2573503e3d20d380e42d`

## 0. Pre-run resource state

`free -g` before the first run:

```
               total        used        free      shared  buff/cache   available
Mem:             125          78          28           2           5          46
```

Available 46 GB is above the mandatory 3 × 12 G = 36 G floor. One unrelated HOL
process was live: PID 925287, the `.bench/ix88-hol-replay` replay
(`VmHWM 334080 kB`, `VmRSS 8512 kB`). It is the path that `run_gen.sh` and
`matched_session.sh` deliberately exclude from their one-proof-at-a-time guard; it
is not a `hol-light-stamp2`/`hol-light-objects` proof build. It was left running
and not interfered with. Every proof below was run one at a time, `-j1`, capped.

**Note on the brief's command form.** `tools/cap.sh 12G --timeout 3600 -- …` is
rejected by the wrapper: `--timeout` must precede the memory argument. The literal
brief form exits 2 with:

```
usage: tools/cap.sh [--timeout <secs>] <MEM> -- <command> [args...]
```

All runs below therefore use the documented order
`tools/cap.sh --timeout 3600 12G -- …`. The outer wrapper adds the group
timeout/kill; `run_gen.sh` and `matched_session.sh` additionally invoke their own
inner `tools/cap.sh 12G -- make -j1` exactly as shipped.

## 1. Claim 1 — the README addition figure is stale

### Commands

```
tools/cap.sh --timeout 3600 12G -- tests/ix89/run_gen.sh plain add p25519 2>&1 | tee /tmp/ix86-a-plain-add.log
tools/cap.sh --timeout 3600 12G -- tests/ix89/run_gen.sh phase add p25519 2>&1 | tee /tmp/ix86-b-phase-add.log
tools/cap.sh --timeout 3600 12G -- tests/ix89/matched_session.sh add p25519 2>&1 | tee /tmp/ix86-c-matched-add.log
```

`MATCHED_TASK`/`MATCHED_STRICT` are emitted by `matched_session.sh`; `run_gen.sh`
does not print them. The matched run is the receipt's own verification path
(`lix-add-folded-shipped.md` §3) and is what produces the split.

### Output — plain (`/tmp/ix86-a-plain-add.log`)

```
STATEMENT_OK task=arm.bignum_add_p25519 aconv=1 hyps=0 axioms=3
GEN_RUN arm_add_p25519.plain rc=0 phase_marks=13 statement_rc=0
STAMP_INF_BEFORE 67646907
STAMP_INFERENCES 2314256
Running time: 24.000000 sec, Start unixtime: 1796094657.000000, End unixtime: 1796094681.000000
cap.sh: group=3882773 rc=0 sampled_group_peak_rss_kb=177808 max_process_vmhwm_kb=177308
```

### Output — phase (`/tmp/ix86-b-phase-add.log`)

```
STATEMENT_OK task=arm.bignum_add_p25519 aconv=1 hyps=0 axioms=3
LEVER liveness fired=1 skipped=0 reasons=none
LEVER supersede fired=12 skipped=0 reasons=none
LEVER frame fired=19 skipped=0 reasons=none
LEVER aggregate cache fired=0 skipped=1 reasons=replaced-by-residue
LEVER carry certificate fired=0 skipped=1 reasons=replaced-by-residue
LEVER hoist fired=0 skipped=1 reasons=replaced-by-residue
LEVER selector fold fired=0 skipped=1 reasons=not-used,no-event
LEVER borrow fired=0 skipped=1 reasons=not-used,no-event
LEVER modular-projection fired=1 skipped=0 reasons=none
LEVER_REPORT_OK
LEVER_REPORT_RC 0
GEN_RUN arm_add_p25519.phase rc=0 phase_marks=32 statement_rc=0
STAMP_INF_BEFORE 67646907
STAMP_INFERENCES 2314256
Running time: 25.000000 sec, Start unixtime: 1796094748.000000, End unixtime: 1796094773.000000
cap.sh: group=3888270 rc=0 sampled_group_peak_rss_kb=33236 max_process_vmhwm_kb=6204
```

The folded-close event is written into the proof artefact, not the console.
Verbatim, from `.bench/ix89/gen/arm_add_p25519.phase.correct`:

```
$ grep -n 'TEKMERION_RESIDUE_CLOSE' .bench/ix89/gen/arm_add_p25519.phase.correct
22030:TEKMERION_RESIDUE_CLOSE fired=1 kind=add limbs=4 radix_bits=256
```

Exactly one occurrence of the `fired=1 kind=add limbs=4 radix_bits=256` form
(`grep -c` → 1); no `fallback=1` line for the add route.

### Output — matched split (`/tmp/ix86-c-matched-add.log`)

```
MATCHED_SESSION task=arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT
FREE_G total=125 used=78 free=28 available=46
RAW_ANSWER_SHA256 986b72538000c8760b30d42994ca40effbdaaa5c3777c75384f1b32ca4e710b9
MATCHED_L7 1573355
MATCHED_TASK 740901
MATCHED_TOTAL 2314256
MATCHED_STRICT 2314256
STATEMENT_OK task=arm.bignum_add_p25519 aconv=1 hyps=0 axioms=3
STATEMENT_RC 0
MATCHED_RESULT task=arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT l7=1573355 task=740901 total=2314256 strict=2314256
cap.sh: group=3894379 rc=0 sampled_group_peak_rss_kb=33332 max_process_vmhwm_kb=6108
```

### Verdict on Claim 1

Measured at HEAD: **task-only 740,901, strict 2,314,256, L7 1,573,355** — the
figures in `lix-add-folded-shipped.md`, reproduced exactly. The README's
1,844,583 is the **pre-folded-close** generated figure (also the
`MATCHED_TASK` cell of `xxxiv-2x2.md` §3). It is stale by 1,103,682
(0.4017× the old value).

The exact first divergence between the two hypotheses named in the brief is the
first measured quantity: `MATCHED_TASK 740901`, not `1,844,583`. The mechanism is
live — `TEKMERION_RESIDUE_CLOSE fired=1 kind=add limbs=4 radix_bits=256` — so the
"folded close is not firing" branch does not apply. The shipped answer fixture
also still carries the folded close: `tests/fixtures/answers/arm/bignum_add_p25519.answer.txt`
contains `ADD_RESIDUE_FOLD` (`grep -c` → 2) and the `fired=1 kind=add limbs=4
radix_bits=256` event string.

**No append to `lix-add-folded-shipped.md` was made: the measurement agrees with
it on every reported number (740,901 / 2,314,256 / 1,573,355 / `LEVER_REPORT_OK` /
the residue-close line).**

### All three Curve25519 routes re-measured (for the corrected sentence)

```
tools/cap.sh --timeout 3600 12G -- tests/ix89/matched_session.sh neg p25519 2>&1 | tee /tmp/ix86-f-matched-neg.log
tools/cap.sh --timeout 3600 12G -- tests/ix89/matched_session.sh sub p25519 2>&1 | tee /tmp/ix86-g-matched-sub.log
```

```
MATCHED_RESULT task=arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT l7=1573355 task=688058 total=2261413 strict=2261413
MATCHED_RESULT task=arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT l7=1573355 task=683597 total=2256952 strict=2256952
```

Both `STATEMENT_OK … aconv=1 hyps=0 axioms=3`, `MAKE_RC 0`, `STATEMENT_RC 0`,
caps not fired (peaks 33 MB / 6 MB). Task-only costs are unchanged from
`lix-add-folded-shipped.md` §1.

Derived ratios (task-only, generated ÷ same human proof on Tekmerion's simulation
engine, `awk`):

| route | generated `MATCHED_TASK` | human on Tekmerion engine | ratio | source of human cell |
|---|---:|---:|---:|---|
| add p25519 | 740,901 | 1,576,920 | 0.46984 | `xxxiv-2x2.md` §3 |
| sub p25519 | 683,597 | 991,532 | 0.68944 | `xxxviii-sub2x2.md` §1 |
| neg p25519 | 688,058 | 562,053 | 1.22419 | `xxxiv-2x2.md` §1 |

Against Harrison's original (unmodified-engine) add proof, 740,901 / 1,848,494 =
**0.40081×**.

## 2. Claim 2 — is the P-521 route solver-free?

### The shim

```
mkdir -p /tmp/nocadical && printf '#!/bin/sh\necho "cadical: disabled for this control" >&2\nexit 127\n' > /tmp/nocadical/cadical && chmod +x /tmp/nocadical/cadical
```

Verbatim contents and resolution (the literal PATH string below is the caller's
PATH with the shim directory prepended, written out rather than expanded from
`$PATH`):

```
$ cat /tmp/nocadical/cadical
#!/bin/sh
echo "cadical: disabled for this control" >&2
exit 127

$ env PATH=/tmp/nocadical:/home/one/.wasmtime/bin:/home/one/.local/bin:/home/one/.cargo/bin:/home/one/.dotnet/tools:/home/one/.opencode/bin:/home/one/bin:/opt/cuda/bin:/opt/rocm/bin:/usr/local/sbin:/usr/local/bin:/usr/bin:/usr/bin/site_perl:/usr/bin/vendor_perl:/usr/bin/core_perl:/home/one/.lmstudio/bin which cadical
/tmp/nocadical/cadical

$ /tmp/nocadical/cadical; echo "shim_rc=$?"
cadical: disabled for this control
shim_rc=127
```

### The real solver is present and functional on this host

```
$ command -v cadical
/usr/bin/cadical
$ cadical --version
3.1.0
$ printf 'p cnf 1 2\n1 0\n-1 0\n' > /tmp/ix86-unsat.cnf
$ cadical /tmp/ix86-unsat.cnf > /tmp/ix86-cadical.out 2>&1; echo "cadical_unsat_rc=$?"
cadical_unsat_rc=20
$ grep -E '^s |^c exit' /tmp/ix86-cadical.out
s UNSATISFIABLE
c exit 20
```

`ls -l /usr/bin/cadical` → `Nov 17 16:53`, i.e. **installed before** the
2026-11-30 `lxxii-p521-shipped.md` receipt that states "There is **no `cadical`
binary anywhere on this host** (`command -v cadical` → nothing)." That
environmental statement is false. It is recorded here because `lxxii` is outside
this brief's write set and was not modified.

### Run under the shim

```
env PATH=/tmp/nocadical:/home/one/.wasmtime/bin:/home/one/.local/bin:/home/one/.cargo/bin:/home/one/.dotnet/tools:/home/one/.opencode/bin:/home/one/bin:/opt/cuda/bin:/opt/rocm/bin:/usr/local/sbin:/usr/local/bin:/usr/bin:/usr/bin/site_perl:/usr/bin/vendor_perl:/usr/bin/core_perl:/home/one/.lmstudio/bin tools/cap.sh --timeout 3600 12G -- tests/ix89/run_gen.sh plain add p521 2>&1 | tee /tmp/ix86-d-p521-shim.log
```

```
STATEMENT_OK task=arm.bignum_add_p521 aconv=1 hyps=0 axioms=3
GEN_RUN arm_add_p521.plain rc=0 phase_marks=13 statement_rc=0
STAMP_INF_BEFORE 67710801
STAMP_INFERENCES 3745339
Running time: 26.000000 sec, Start unixtime: 1796094969.000000, End unixtime: 1796094995.000000
cap.sh: group=3899838 rc=0 sampled_group_peak_rss_kb=33296 max_process_vmhwm_kb=6320
```

### Control with the real solver present

```
tools/cap.sh --timeout 3600 12G -- tests/ix89/run_gen.sh plain add p521 2>&1 | tee /tmp/ix86-e-p521-control.log
```

```
STATEMENT_OK task=arm.bignum_add_p521 aconv=1 hyps=0 axioms=3
GEN_RUN arm_add_p521.plain rc=0 phase_marks=13 statement_rc=0
STAMP_INF_BEFORE 67710801
STAMP_INFERENCES 3745339
Running time: 25.000000 sec, Start unixtime: 1796095065.000000, End unixtime: 1796095090.000000
cap.sh: group=3906709 rc=0 sampled_group_peak_rss_kb=33136 max_process_vmhwm_kb=6404
```

### Was the shim ever invoked?

The shim prints to stderr on every invocation; both the console tee and the make
log capture stderr. Zero occurrences anywhere:

```
$ grep -c 'disabled for this control' /tmp/ix86-d-p521-shim.log .bench/ix89/gen/arm_add_p521.plain.log .bench/ix89/gen/arm_add_p521.plain.correct
/tmp/ix86-d-p521-shim.log:0
.bench/ix89/gen/arm_add_p521.plain.log:0
.bench/ix89/gen/arm_add_p521.plain.correct:0
$ grep -c 'cadical: command not found\|cadical did not report UNSAT' /tmp/ix86-d-p521-shim.log .bench/ix89/gen/arm_add_p521.plain.log .bench/ix89/gen/arm_add_p521.plain.correct
/tmp/ix86-d-p521-shim.log:0
.bench/ix89/gen/arm_add_p521.plain.log:0
.bench/ix89/gen/arm_add_p521.plain.correct:0
```

Route event, from `.bench/ix89/gen/arm_add_p521.plain.correct`:

```
22071:TEKMERION_BIASED_CLOSE fired=1 kind=add-seeded
```

### Verdict on Claim 2

The P-521 seeded add route **completes at the same strict count, 3,745,339, with
`cadical` replaced by an exit-127 shim, and the shim is never called.** There is
no exit 127 anywhere. Only the external solver is at issue: `tools/csat_lib.ml`
shells out to `cadical`, while the seeded route's close is
`TEKMERION_BIASED_CLOSE` and the proof artefact contains no `CSAT` line. The
solver-free claim is therefore true **for this route**, and it is now
demonstrated by an active control rather than by assuming the solver is absent.

What does **not** survive is the receipt's supporting premise: CaDiCaL 3.1.0 *is*
installed at `/usr/bin/cadical` (binary dated 2026-11-17, before the 2026-11-30
`lxxii` receipt). The README must not repeat "solver absent" as the basis; it
should state the shim control. The 421,975,664 baseline figure remains the
measured LV-bridge baseline, unchanged by this receipt.

## 3. Artefact digests

```
d0f49eed85b2ae4ce7b7791fb953e0e6c3b1c1b7f6f13dc4d02c07d0742bac77  .bench/ix89/gen/arm_add_p25519.plain.correct
f13b55eca5da05bb0c6b68c05be5b7d3e80b1e27cf472ad07dc9062855bf8a07  .bench/ix89/gen/arm_add_p25519.phase.correct
f4493a19f86baf1077a6d6c360ac4378f03ae34279e67358d2bf41adcecf23d7  .bench/ix89/gen/arm_add_p521.plain.correct
45c452d2bf3a15b4559091c4758453bde3f94efe87b0c07685441df1f7b3aff6  .bench/ix89/matched/arm_add_p25519.correct
b59983a8b346c15ef3bd028b5772aa15232477ab55efd06d6d105d31ea4a10a3  .bench/ix89/matched/arm_neg_p25519.correct
1d1cb340710e015938fc5a7b5044ec70b8da4de66d9626f178a71230ab136f12  .bench/ix89/matched/arm_sub_p25519.correct
```

These are `.bench/` (git-ignored) scratch artefacts. The digests pin what was
read; they are not committed inputs.

## 4. README before → after

| location | before | after | evidence |
|---|---|---|---|
| Results table, P-521 scope cell (line 35) | "…historical SAT-based route; solver-free replacement" | "…historical SAT-based route (421,975,664 → 3,745,339; receipts `lxxii`, `lxxxvi`); no external SAT solver is invoked (CaDiCaL replaced by an exit-127 shim, receipt `lxxxvi`)" | §2: shim run 3,745,339, rc 0, zero shim invocations; control with real solver 3,745,339 |
| Arithmetic table, Addition generated cell (line 48) | `1,844,583` | `740,901` | §1: `MATCHED_TASK 740901`; phase artefact carries `TEKMERION_RESIDUE_CLOSE fired=1 kind=add limbs=4 radix_bits=256`; agrees with `lix` |
| Sentence "Subtraction is the strongest … Addition and negation are not yet cheaper" (line 52) | addition and negation not cheaper; subtraction strongest | addition **and** subtraction cheaper than the same human proof on the same engine (0.46984× and 0.68944×); addition now cheapest by ratio; negation still dearer (1.22419×) | §1 matched runs for all three; human cells from `xxxiv-2x2.md` §3, `xxxviii-sub2x2.md` §1, `xxxiv-2x2.md` §1 |
| Sentence "…from 421,975,664 to 3,745,339, without a SAT solver" (line 56) | asserts solver-free on the strength of presumed absence | states the shim control and that CaDiCaL 3.1.0 is installed, superseding `lxxii` §3's absence premise | §2 |
| Evidence line (line 60) | no link for this work | adds `lxxxvi-readme-add-and-solver-claims.md` | this file |

## 5. Not established / limits

- **One run per cell.** The plain and phase add runs are a single pair (both
  2,314,256); `lix` records four earlier runs at the same count. No five-run
  repetition was done here.
- **P-521 task-only split.** Only the strict total was needed for this claim; the
  task-only split for p521 was not measured. `lxxii` §6 records that
  `matched_session.sh` did not support the split at that time; this receipt does
  not claim otherwise.
- **The reference (SAT-based) P-521 route was not re-run.** It is a 421,975,664
  inference build; the claim under test is about the shipped seeded route, and
  the shim control is sufficient to show the seeded route does not call the
  solver.
- **"Never invoked" is inferred from captured stderr**, not from a syscall trace:
  a caller that redirected the shim's stderr to `/dev/null` would hide it. Both
  the console tee and the make log were captured and show zero occurrences.
- The unrelated `ix88` replay process was live throughout (see §0); it is on a
  different HOL tree and is excluded by the shipped one-proof-at-a-time guard.

## XCII.281 addition — first loop-proof (`madd`) cost figure

Appended 2026-12-07; earlier text above is unchanged. Full method, cap lines and
verbatim build output: `research/receipts/xcii281-madd-cost.md`.

This row uses the XCII.28 same-engine instrument and reports `STAMP_INF_BODY`
(the measured theorem's own primitive inferences), **not** `MATCHED_TASK`. The
metric differs from the table in §1 above, so it is kept in its own table and is
not directly comparable cell-for-cell to the `MATCHED_TASK` rows. `madd` is a
loop routine (outer principal loop plus a nested inner `adc` loop) and is the
first loop-proof figure recorded here; the `add`/`sub`/`neg` rows above are
straight-line.

| route | generated `STAMP_INF_BODY` | human on Tekmerion engine | ratio | source of human cell |
|---|---:|---:|---:|---|
| madd p25519 (loop) | 7,318,388 | 3,373,698 | 2.169248 | `xcii281-madd-cost.md` §4 |
| x86 muladd10 (const-mult loop) | 1,446,741 | 1,451,047 | 0.997032 | `xcii343-muladd10-cost.md` §4 |

The generated `madd` answer takes ~2.17× the human proof's primitive inferences on
the same engine — a **loss** on `madd`, recorded as such. Both proofs closed with
`THM_HYPS 0` and `MAKE_RC 0`; no cap fired. This is a same-engine, in-sample,
task-only comparison on one development-exposed routine and is not a
frontier-superiority result; the `madd` answer is contaminated by the `W*C`
term, which accounts for part of the extra inference.

The x86 `bignum_muladd10` row (XCII.343) is a **different task on a different
architecture** and must not be compared against the `madd` row as if they were the
same task. On its own task it is a **marginal win**: generated body 1,446,741 vs
human 1,451,047, i.e. 4,306 fewer primitive inferences (0.997032×, −0.2968%), which
is essentially at parity, marginally **under** the human baseline. Both closed
(`THM_HYPS 0`, `MAKE_RC 0`; no cap), with an identical `STAMP_INF_BODY_BEFORE`
(81,604,780) on both sides. Same scope as the `madd` row: same-engine, in-sample,
theorem-body only, one development-exposed routine.
