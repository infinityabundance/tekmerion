# XCII.289 — matched DSFB (residual-directed discovery) baseline ablation of the `madd` P3 discovery

- **Date:** 2026-12-07
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`, base HEAD `f94ca71` (working tree clean at start).
- **Task:** T11.49.9.1 — a matched-representation ablation of the `madd` P3
  discovery. `TEKMERION_DSFB_BASELINE` previously gated only the shift-discovery
  path, so DSFB's causal contribution to the `madd` close was not established.
- **Target task:** `arm.bignum_madd.BIGNUM_MADD_CORRECT` (development-exposed;
  `bignum_madd` is not sealed, so its drop-in proof may be read).
- **Result:** **negative.** On the same engine, both arms close the theorem
  (`THM_HYPS 0`, `MAKE_RC 0`): the primary emits the discovered P3 ledger, the
  matched baseline withholds it and emits the hand-written template chains, and
  the baseline still closes. The discovered ledger is therefore **not causally
  necessary** for this close — the template chain is sufficient. The primary
  consumes **84 more** theorem-body primitive inferences (7,318,388 vs
  7,318,304).

## 0. What was changed (and what it means)

One early branch in `carrier_ledger_from_certificate` (`src/tools/emit.rs`). The
discovery (`arith_derive::discover_madd_correction`) and its certificate still
run; only the read-out of the ledger is withheld. The caller then records
`CarrierConstruction::Template` and emits the hand-written P3 chain, exactly as
it already does when the certificate does not have the unit-coefficient shape.

```diff
     if break_p3_requested() == BreakMode::Absent {
         return Err("negative control: the P3 ledger is reported unavailable".to_string());
     }
+    // Matched baseline arm: the discovery still runs and the certificate is still
+    // computed, but its ledger is withheld, so the caller records Template and
+    // emits the hand-written P3 chain.  Not a reasoning mode; default output is
+    // unchanged.
+    if dsfb_baseline_requested() {
+        return Err("baseline arm: the discovered P3 ledger is withheld".to_string());
+    }
     // The invariant must be the three-term `Z + W*C - S`: exactly one chosen
```

The flag helper reads the **same** variable the shift path reads
(`TEKMERION_DSFB_BASELINE`) with the **same** truthiness rule (`is_some`,
presence of the variable, not `== "1"`). The shift path at ~line 10989 is
untouched.

```rust
pub const DSFB_BASELINE_ENV: &str = "TEKMERION_DSFB_BASELINE";

/// Interpret a raw `TEKMERION_DSFB_BASELINE` value.  Presence (matching the
/// shift path's `is_some`) selects the baseline arm; unset is off.
pub fn dsfb_baseline_flag(value: Option<&std::ffi::OsStr>) -> bool {
    value.is_some()
}

/// Read the matched DSFB baseline flag from the environment.
pub fn dsfb_baseline_requested() -> bool {
    dsfb_baseline_flag(std::env::var_os(DSFB_BASELINE_ENV).as_deref())
}
```

Two unit tests were added to `backend_tests` in `src/tools/emit.rs`:

1. `dsfb_baseline_flag_is_presence_based` — `None` is off; `"1"`, `"0"` and
   `""` are all on (presence, not `== "1"`). This is the pure interpreter, so
   the test does not mutate process-global environment (which would race other
   tests in the same process).
2. `the_default_madd_answer_is_byte_identical_without_the_baseline_flag` — with
   the flag unset, the bare `madd` answer is the previously pinned
   `1500113b…` / 470309 B. It is a bench-guarded integration check (returns
   early without `.bench`) and a no-op if the ambient environment already
   selects the baseline arm. The madd task id is assembled at run time because
   `tests/tools_arith_derive.rs::the_emit_path_uses_the_shared_close` forbids
   the literal `BIGNUM_MADD` in `emit.rs`.

`git diff --stat` after the change: `src/tools/emit.rs | 87 +++++++++++`
(87 insertions, 0 deletions; no reflow).

## 1. Preconditions

### 1a. `free -g` before the first proof build

```
               total        used        free      shared  buff/cache   available
Mem:             125          57          43           0          25          67
Swap:            125          53          71
```

Available 67 GB ≥ 3 × 12 GB (36 GB). Proceed. (The two builds are ~30 s each;
the cap is inside `measure.sh`; `measure.sh` is **not** wrapped in `cap.sh`.)

### 1b. Live proof pristine

```
$ grep -c 'stamp_mark_\|STAMP_INFERENCES\|stamp_rules_\|emitted_tactic' \
    .bench/dropin/arm/proofs/bignum_madd.ml
0
```

No pristine copy existed under `.bench/xcii27/orig/`; `measure.sh` snapshotted
the pristine live file to `.bench/xcii28/orig/arm__bignum_madd.ml.pristine`
(24027 B, 0 marks) on first run (lines 26–32 of `measure.sh`). The live file was
confirmed pristine (0 marks) before the copy, so the snapshot is trustworthy.
The live file is restored after every run (see the "restored marks" line in each
capture: 0).

## 2. Emit both arms

Verbatim (the only difference in the route diagnostics is the emitted answer
size, 88490 vs 88533 bytes; the decoding is identical).

### 2a. Primary (discovered ledger)

```
$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/madd_primary.answer
ROUTE_REASON reason=madd-answer bytes=88490 count=p outer_head=pc + 0x10 outer_test=pc + 0x84 inner_head=pc + 0x50 inner_test=pc + 0x70 ret=0x90
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=88490 outer_composed=true summed=["X10"]
wrote /tmp/madd_primary.answer mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=470309
rc=0
1500113b898a13a43e0d0c33d1ad86e0cc43165031bcb7a6cd2b2e49dcc64fdb  /tmp/madd_primary.answer
470309 /tmp/madd_primary.answer
```

- **sha256:** `1500113b898a13a43e0d0c33d1ad86e0cc43165031bcb7a6cd2b2e49dcc64fdb`
- **bytes:** `470309`
- **P3 marker:** `(* carrier construction: discovered via D_T I = W*(pass) *) `
  (present exactly once; `grep -c` → 1).

### 2b. Baseline (ledger withheld)

```
$ TEKMERION_DSFB_BASELINE=1 target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/madd_baseline.answer
ROUTE_REASON reason=madd-answer bytes=88533 count=p outer_head=pc + 0x10 outer_test=pc + 0x84 inner_head=pc + 0x50 inner_test=pc + 0x70 ret=0x90
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=88533 outer_composed=true summed=["X10"]
wrote /tmp/madd_baseline.answer mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=470352
rc=0
8afc7db3fb30bfc312d260df2c327bd70a506c6ee25db50934bb7447d48ba219  /tmp/madd_baseline.answer
470352 /tmp/madd_baseline.answer
```

- **sha256:** `8afc7db3fb30bfc312d260df2c327bd70a506c6ee25db50934bb7447d48ba219`
- **bytes:** `470352`
- **P3 marker:** `(* carrier construction: template (baseline arm: the discovered
  P3 ledger is withheld) *) ` (present exactly once; `grep -c` → 1).

### 2c. First difference between the two tactic texts

`cmp` reports byte 394792 (1-based), line 8209. There are exactly **two**
differing lines (the files have 8471 lines each; `diff` headers: `8209c8209`,
`8400c8400`).

**First region — line 8209, the zero-trip conservation ledger.** The first
character difference is at column 3963:

```
P ... SUB_REFL] THEN (* zero-trip conservation: certificate ledger
        (correction 1, z 1, sum 1, weight 2 EXP (64 * i)) *) ((CONJ_TAC THENL [
B ... SUB_REFL] THEN (* zero-trip conservation: certificate ledger unavailable
        (baseline arm: the discovered P3 ledger is withheld); the guarded chain is
        omitted *) ((CONJ_TAC THENL [
```

**Second region — line 8400, the P3 carrier.** The first character difference is
at column 7030:

```
P ... GSYM ADD_ASSOC] THEN (* carrier construction: discovered via D_T I = W*(pass) *)
        (* carrier construction: P1=template (pointwise premise; not covered by the
        conservation certificate) *) TRY (MATCH_MP_TAC (R...
B ... GSYM ADD_ASSOC] THEN (* carrier construction: template
        (baseline arm: the discovered P3 ledger is withheld) *)
        (* carrier construction: P1=template (pointwise premise; not covered by the
        conservation certificate) *) TRY (MATCH_MP_TAC (R...
```

**Why two regions, not one:** `carrier_ledger_from_certificate` is the single
read-out for the certificate's conservation ledger `D_T I = W*(pass)`. That one
ledger is consumed twice in the `madd` answer: by the zero-trip conservation
(XCII.237, comment: "the same `D_T I = W*(pass)` the exit's P3 consumes") and by
the exit's P3 carrier. The baseline branch withholds that one ledger, so both
consumers fall back to their template chains. This is one certificate, not two
discoveries; the ablation is still "the discovered ledger vs the hand-written
chain", it simply surfaces at the two places the ledger is read.

## 3. Matched capture (XCII.28 harness; one build at a time)

The harness is `.bench/xcii28/build_proof.py` (theorem-body scope; the emitted
answer is hoisted before the body stamp) and `.bench/xcii28/measure.sh` (one
process, `-j1`, internal `tools/cap.sh --timeout 3600 12G`). `measure.sh` restores
the live proof and prints `MAKE_RC`, the restored-marks check, the stamp lines,
the group-kill cap line and the build-log tail.

### 3a. Primary proof (discovered ledger)

```
$ python3 .bench/xcii28/build_proof.py gen arm bignum_madd BIGNUM_MADD_CORRECT /tmp/madd_primary.answer /tmp/madd_primary.ml
wrote /tmp/madd_primary.ml: 476155 bytes mode=gen theorem=BIGNUM_MADD_CORRECT
$ grep -c 'let bignum_madd_emitted_tactic' /tmp/madd_primary.ml
1
$ bash .bench/xcii28/measure.sh arm bignum_madd generic /tmp/madd_primary.ml \
    arm__bignum_madd__BIGNUM_MADD_CORRECT__primary
=== free -g ===
               total        used        free      shared  buff/cache   available
Mem:             125          57          43           0          25          67
MAKE_RC 0
=== restored marks (must be 0) ===
0
=== stamp lines ===
STAMP_INF_BEFORE 14976842
STAMP_INF_AFTER 79191751
STAMP_INFERENCES 64214909
STAMP_INF_BODY_BEFORE 69821346
STAMP_INF_BODY_AFTER 77139734
STAMP_INF_BODY 7318388
THM_CONCL_LEN 946
THM_HYPS 0
Running time: 29.000000 sec, Start unixtime: 1796632927.000000, End unixtime: 1796632956.000000
=== cap line ===
cap.sh: group=2978333 rc=0 sampled_group_peak_rss_kb=2253896 max_process_vmhwm_kb=2159564
```

- `MAKE_RC` **0**; restored marks **0**; `THM_HYPS` **0**; no cap fired.
- This reproduces the XCII.281 generated figure exactly
  (`STAMP_INF_BODY 7318388`), so the code change did not perturb the primary.

### 3b. Baseline proof (ledger withheld)

```
$ python3 .bench/xcii28/build_proof.py gen arm bignum_madd BIGNUM_MADD_CORRECT /tmp/madd_baseline.answer /tmp/madd_baseline.ml
wrote /tmp/madd_baseline.ml: 476198 bytes mode=gen theorem=BIGNUM_MADD_CORRECT
$ grep -c 'let bignum_madd_emitted_tactic' /tmp/madd_baseline.ml
1
$ bash .bench/xcii28/measure.sh arm bignum_madd generic /tmp/madd_baseline.ml \
    arm__bignum_madd__BIGNUM_MADD_CORRECT__baseline
=== free -g ===
               total        used        free      shared  buff/cache   available
Mem:             125          57          43           0          25          67
MAKE_RC 0
=== restored marks (must be 0) ===
0
=== stamp lines ===
STAMP_INF_BEFORE 14976842
STAMP_INF_AFTER 79191667
STAMP_INFERENCES 64214825
STAMP_INF_BODY_BEFORE 69821346
STAMP_INF_BODY_AFTER 77139650
STAMP_INF_BODY 7318304
THM_CONCL_LEN 946
THM_HYPS 0
Running time: 29.000000 sec, Start unixtime: 1796633030.000000, End unixtime: 1796633059.000000
=== cap line ===
cap.sh: group=2980947 rc=0 sampled_group_peak_rss_kb=2368612 max_process_vmhwm_kb=2159976
```

- `MAKE_RC` **0**; restored marks **0**; `THM_HYPS` **0**; no cap fired.

### 3c. Comparison on the same engine

The preamble is identical in both arms (`STAMP_INF_BEFORE 14976842`,
`STAMP_INF_BODY_BEFORE 69821346`), so the two runs are matched: only the
theorem body differs.

| quantity | primary (discovered) | baseline (withheld) | primary − baseline |
|---|---:|---:|---:|
| `MAKE_RC` | 0 | 0 | 0 |
| `THM_HYPS` | 0 | 0 | 0 |
| `STAMP_INF_BODY` | 7,318,388 | 7,318,304 | **+84** |
| `STAMP_INFERENCES` | 64,214,909 | 64,214,825 | +84 |
| `STAMP_INF_BODY_AFTER` | 77,139,734 | 77,139,650 | +84 |
| `THM_CONCL_LEN` | 946 | 946 | 0 |

`84 / 7,318,304 = 1.15 × 10⁻⁵` (+0.0011 %). The discovered-ledger arm is
marginally *more* expensive, not cheaper.

## 4. Interpretation (honest)

This is a **negative result** for the claim that DSFB's discovered P3 ledger is
causally required to close `arm.bignum_madd.BIGNUM_MADD_CORRECT`:

- The primary closes (`THM_HYPS 0`, `MAKE_RC 0`).
- The matched baseline — same discovery, same certificate, ledger withheld,
  template P3 + template zero-trip conservation — **also closes**
  (`THM_HYPS 0`, `MAKE_RC 0`).

So the discovery did not change the outcome for this route: **the hand-written
template chain is sufficient**, and the discovered ledger is not necessary.
Because this comparison was previously unavailable (`TEKMERION_DSFB_BASELINE`
gated only shift discovery), it closes the reviewer's objection in the direction
of *withdrawing* a causal claim rather than supporting one: on this routine the
P3 discovery is an alternative representation, not a load-bearing step. The
84-inference difference is a small cost, not evidence of necessity.

This does **not** say DSFB is useless, and it does not say the discovered ledger
is wrong; both representations close. It says this particular close does not
depend on the discovered P3 ledger. If anything, it strengthens the honesty of
the programme: the emitted template was already capable of the close.

### Scope

- **One development-exposed routine:** `arm.bignum_madd.BIGNUM_MADD_CORRECT`.
- **P3 discovery only:** the matched ledger is the certificate's conservation
  ledger `D_T I = W*(pass)`; the ablation withholds that one ledger at its two
  read sites (zero-trip conservation and P3). This is the P3 half.
- **Not a broad DSFB claim.** No statement here generalises to other routines,
  to shift discovery, or to DSFB as a whole. It is an ablation control on one
  route, and its outcome is negative.

## 5. Golden invariants unchanged

With `TEKMERION_DSFB_BASELINE` **unset**, both pinned strict answers are
byte-identical:

```
== ARM madd strict (TEKMERION_STRICT_ZT=1, DSFB baseline unset) ==
rc=0
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  /tmp/madd_strict.answer
470313 /tmp/madd_strict.answer
== ARM add (baseline unset) ==
rc=0
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  /tmp/add_check.answer
376129 /tmp/add_check.answer
```

- ARM `madd` strict (`TEKMERION_STRICT_ZT=1`): `9b72b5a0…`, 470313 B — matches
  the XCII.275 anchor.
- ARM `add`: `fec6d538…`, 376129 B — matches the XCII.275 anchor.

The bare (non-`STRICT_ZT`) `madd` answer is `1500113b…`, 470309 B, matching the
XCII.281 generated answer. The `TEKMERION_STRICT_ZT=1` flag is the recorded
condition under which the 470313 B strict anchor is produced (XCII.275 §3); the
bare `--mode answer` is a distinct 4-byte-shorter artifact. Both are unchanged
by this change.

The baseline must not be used as a real reasoning mode: it is an ablation
control only, and the default (unset) path is byte-identical.

## 6. Build, tests, clippy

```
$ tools/cap.sh 12G -- cargo build --offline
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.12s
cap.sh: group=2983578 rc=0 sampled_group_peak_rss_kb=5331844 max_process_vmhwm_kb=974272
BUILD_RC=0
```

```
$ tools/cap.sh 12G -- cargo test --offline
...
ok_blocks 183 total_passed 1712 total_failed 0
TEST_RC=0
```

- **`test result: ok` blocks: 183** (baseline 183 or later).
- **0 FAILED**, 0 failed tests; 1712 passed across the 183 blocks.
- The two new unit tests both pass:
  `cargo test --offline --lib -- dsfb_baseline_flag_is_presence_based the_default_madd_answer_is_byte_identical_without_the_baseline_flag`
  → `test result: ok. 2 passed; 0 failed`.
- `tests/tools_arith_derive.rs::the_emit_path_uses_the_shared_close` passes
  (the emitter source still contains no literal `BIGNUM_MADD`).

```
$ tools/cap.sh 12G -- cargo clippy --offline -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.47s
cap.sh: group=2983651 rc=0 sampled_group_peak_rss_kb=76228 max_process_vmhwm_kb=49908
CLIPPY_RC=0
```

Claim-count check before citing the emit.rs test count:

```
$ bash tools/check_claims.sh src/tools/emit.rs 78
check_claims: OK src/tools/emit.rs: cited 78, actual 78
```

## 7. Reproduction

```
# code change + build
tools/cap.sh 12G -- cargo build --offline

# emit both arms
target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/madd_primary.answer
TEKMERION_DSFB_BASELINE=1 target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/madd_baseline.answer

# capture each on the same engine (do not wrap measure.sh in cap.sh)
python3 .bench/xcii28/build_proof.py gen arm bignum_madd BIGNUM_MADD_CORRECT /tmp/madd_primary.answer /tmp/madd_primary.ml
bash .bench/xcii28/measure.sh arm bignum_madd generic /tmp/madd_primary.ml arm__bignum_madd__BIGNUM_MADD_CORRECT__primary
python3 .bench/xcii28/build_proof.py gen arm bignum_madd BIGNUM_MADD_CORRECT /tmp/madd_baseline.answer /tmp/madd_baseline.ml
bash .bench/xcii28/measure.sh arm bignum_madd generic /tmp/madd_baseline.ml arm__bignum_madd__BIGNUM_MADD_CORRECT__baseline
```

## 8. Files

- `src/tools/emit.rs`: the env-gated baseline branch in
  `carrier_ledger_from_certificate`, `DSFB_BASELINE_ENV`,
  `dsfb_baseline_flag`, `dsfb_baseline_requested`, and the two unit tests.
- `research/receipts/xcii289-madd-dsfb-ablation.md`: this file.
- No `.bench/` artifact is committed; `research/axis-a/*` and the sealed
  manifest are untouched.

## Correction (XCII.314)

The baseline arm withheld the discovered P3 ledger but emitted the **hand-written `Template` chain**
for the same invariant. A hand-written chain is an oracle, so the arm could not fail; the result
establishes only that the template text is sufficient for this close, **not** that discovery is
causally unnecessary in general. The correct baseline for a causal test is generic tactics with
neither the template nor the certificate, and causal necessity can only be shown on a target where
no template for the discovered fact exists (a sealed target, or an exposed analogue without one).
Recorded as T11.53.7.1; the XCII.289 row in `research/axis-a/madd-obligations.json` already records
the measured fact ("not established: the discovered P3 ledger is not causally necessary for this
close"), which stands as stated.
