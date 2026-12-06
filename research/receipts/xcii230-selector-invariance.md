# XCII.230 — the frozen sealed selection is invariant to later records (T11.43.3 follow-up)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (checked out; no commit, no push — the orchestrator commits)
- **Base HEAD:** `1a6c05c` (XCII.228)
- **Frozen manifest:** `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605`
- **Result in one line:** `tools/select_sealed_targets.py` now derives its
  prior-work evidence from *freeze-epoch* records only (XCII number `< 218`) and
  ignores `research/sealed/**`, and its new `--recheck` mode audits the frozen
  manifest against the **recorded** `touched_ops` instead of re-deriving from
  the live tree; `tests/xcii218_sealed_targets.rs` passes again, the manifest is
  still `4437f90f…`, and a synthetic later receipt that names a sealed target is
  reported as ignored contamination without moving the selection.

## 1. The regression

`tests/xcii218_sealed_targets.rs::the_script_is_deterministic` failed:

```
$ python3 tools/select_sealed_targets.py --out /tmp/xcii218-check.json
select_sealed_targets: only 3 distinct ops; need at least 6
rc=2
```

Root cause: the "touched" op set was derived by scanning `research/receipts` as
text. XCII.227's strata pre-registration (`research/sealed/strata.json`,
`research/sealed/STRATA.md`) and XCII.228's freeze receipt name all 12 sealed
targets, so on re-derivation those 11 ops (`amontredc`, `cdiv`, `cmnegadd`,
`cmod`, `divmod10`, `kmul`, `ksqr`, `modexp`, `montifier`, `montredc`,
`muladd10`) became "touched" and the eligible pool collapsed from 66 to 77
touched ops, leaving only 3 distinct candidate ops.

A second, subtler dependence was also present: the selection *order* uses
`receipt_mentions(op)`, and the later receipts had inflated those counts (for
example `montifier` went from 2 recorded mentions to 4). Even with the original
touched set, re-running against the live receipt tree chose different targets.

Both defects are the same self-reference class the script had already handled
once for its own selection receipt, now triggered by the strata/freeze records.

## 2. The fix

Only `tools/select_sealed_targets.py` changed (plus the new test and this
receipt). The manifest was **not** edited.

1. **Freeze-epoch evidence.** `load_receipts` now excludes, from both the
   touched-set derivation and the `receipt_mentions` ordering:

   - every file under `research/sealed/**` (`targets.json`, `strata.json`,
     `frozen.json`, `queries.json`, `STRATA.md`, `SELECTION.md`);
   - the literal selection receipt `research/receipts/xcii218-sealed-targets.md`;
   - every receipt whose XCII number is `>= 218`, parsed from the filename
     `^xcii(\d+)-`. This covers `xcii218-*` (selection), `xcii219-*`,
     `xcii227-*` (strata), `xcii228-*` (freeze), `xcii229-*`, and any future
     `xcii2xx` record that merely names a sealed target.

   Receipts without an XCII number are historical and kept. The cutoff is
   `FREEZE_NUMBER = 218`: the selection was frozen at XCII.218, so records
   numbered at or after it are records *of* the selection or later development,
   not evidence about what was unread at selection time.

2. **Recorded evidence.** `targets.json` already stores the derived touched set
   (`touched_ops`) and the rule (`selection_rule.touched_ops_rule`); its
   per-target `receipt_mentions` are recorded too. The new `--recheck` mode reads
   `touched_ops` from the manifest and re-runs the deterministic selection with
   that recorded set and the freeze-epoch ordering. It never re-derives the
   touched set from the live tree and never writes the manifest.

3. **`--receipts DIR` override.** Added for testability. In generation mode the
   cutoff still applies. In `--recheck` mode the override is used only to report
   what a naive live derivation would add; the re-selection always uses the
   repository's freeze-epoch receipts.

4. **`--manifest PATH`.** Added so `--recheck` can audit a named manifest;
   defaults to `research/sealed/targets.json`.

`targets.json` is byte-identical, so its freeze-time
`selection_rule.touched_ops_rule` wording is preserved unchanged. The precise
current rule is documented in the script docstring, `receipt_is_excluded`, and
this receipt.

## 3. Manifest invariance

Before the change and after:

```
$ sha256sum research/sealed/targets.json
4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605  research/sealed/targets.json
```

Generation from the live tree after the fix:

```
$ python3 tools/select_sealed_targets.py --out /tmp/x230-r.json
selected 12 targets (6 arm + 6 x86, 11 distinct ops)
candidates 230 (arm 122, x86 108); touched ops 66
manifest /tmp/x230-r.json

$ cmp -s /tmp/x230-r.json research/sealed/targets.json && echo byte-identical
byte-identical
```

Recorded-evidence recheck:

```
$ python3 tools/select_sealed_targets.py --recheck
recheck: recorded touched ops 66 (from research/sealed/targets.json)
recheck: live receipts under research/receipts would add 11 touched op(s), ignored: amontredc, cdiv, cmnegadd, cmod, divmod10, kmul, ksqr, modexp, montifier, montredc, muladd10
recheck: selection unchanged: 12 targets (6 arm + 6 x86, 11 distinct ops)
rc=0
```

The `would add 11 … ignored` line is the contamination the recorded set
neutralises; the selection is unchanged.

## 4. Invariance probe (the new regression test)

A temporary receipt naming `arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT`
(op `montifier`) was placed in a temp directory and rechecked:

```
$ python3 tools/select_sealed_targets.py --recheck --receipts /tmp/x230-rprobe.UQRTh7
recheck: recorded touched ops 66 (from research/sealed/targets.json)
recheck: live receipts under /tmp/x230-rprobe.UQRTh7 would add 1 touched op(s), ignored: montifier
recheck: selection unchanged: 12 targets (6 arm + 6 x86, 11 distinct ops)
rc=0
```

`tests/xcii230_selector_invariance.rs` pins this:

1. `the_frozen_manifest_hash_is_still_4437f90f` — the manifest hash is unchanged.
2. `a_later_receipt_does_not_change_the_selection` — writes a probe receipt with
   a sealed task id and op, runs `--recheck --receipts <temp>`, asserts success,
   asserts the probe is reported (`would add 1 touched op(s), ignored: montifier`)
   so the test is not vacuous, asserts the selection is unchanged, and asserts
   `--recheck` did not write the manifest.
3. `recheck_passes_and_generation_reproduces_the_frozen_manifest` — plain
   `--recheck` succeeds and generation reproduces the committed bytes.

`tests/xcii218_sealed_targets.rs` was left intact (its five tests were not
weakened): all five pass.

## 5. Tests

Targeted run through `cap.sh`:

```
$ tools/cap.sh 12G -- cargo test --offline --test xcii218_sealed_targets --test xcii230_selector_invariance
...
running 5 tests
test the_manifest_parses_and_has_twelve_targets ... ok
test the_selected_ops_are_outside_the_touched_set ... ok
test every_hashed_object_exists_and_rehashes ... ok
test no_sealed_target_is_in_the_253 ... ok
test the_script_is_deterministic ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.31s

running 3 tests
test the_frozen_manifest_hash_is_still_4437f90f ... ok
test a_later_receipt_does_not_change_the_selection ... ok
test recheck_passes_and_generation_reproduces_the_frozen_manifest ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.85s

cap.sh: group=3592222 rc=0 sampled_group_peak_rss_kb=186608 max_process_vmhwm_kb=133440
```

Full suite through `cap.sh` (output captured to a log because it exceeded the
terminal response limit):

```
$ tools/cap.sh 12G -- cargo test --offline > /tmp/x230-full.log 2>&1; echo "suite_rc=$?"
suite_rc=0

$ grep -E 'test result:' /tmp/x230-full.log
... 447 passed; 0 failed (unit) ...
... every integration suite: 0 failed ...
(no line contains "failed" other than "0 failed")

cap.sh: group=3596425 rc=0 sampled_group_peak_rss_kb=320656 max_process_vmhwm_kb=295912
```

No test failed and no test was ignored except the 1+5 pre-existing ignored
tests recorded by the tree.

## 6. Resources (AGENTS.md §7a)

`free -g` before the runs (available **78 GB**; cap **12G**, and
`78 >= 3 × 12`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          46          56           0          22          78
Swap:            125          59          65
```

`/proc/pressure/memory` before:

```
some avg10=0.00 avg60=0.00 avg300=0.18 total=1138889654
full avg10=0.00 avg60=0.00 avg300=0.16 total=1126310122
```

`free -g` after (available **78 GB**):

```
               total        used        free      shared  buff/cache   available
Mem:             125          47          56           0          22          78
Swap:            125          59          65
```

`/proc/pressure/memory` after:

```
some avg10=0.00 avg60=0.00 avg300=0.14 total=1138891793
full avg10=0.00 avg60=0.00 avg300=0.13 total=1126312115
```

Every compiling/running command went through `tools/cap.sh 12G`, one at a time.
The cap lines are recorded verbatim in §5. Nothing was built that needs a proof
build; the work was file scans and hashing.

## 7. Files

Written:

- `tools/select_sealed_targets.py` (modified: freeze-epoch exclusion,
  `--receipts`, `--manifest`, `--recheck`)
- `tests/xcii230_selector_invariance.rs` (new, 3 tests)
- this receipt

Not touched: `research/sealed/targets.json` (byte-identical), `strata.json`,
`frozen.json`, `queries.json`, `coverage.csv`, `TODO.md`, source code, other
tests, the upstream proofs, and `.bench/s2n-bignum-bench`.

`git status --short` after the work (the `src/` and XCII.229 files are a
different task's uncommitted work, left untouched):

```
 M src/tools/arith_derive/mod.rs
 M src/tools/config.rs
 M src/tools/emit.rs
 M tools/select_sealed_targets.py
?? research/receipts/xcii229-accumulator-certificate.md
?? research/receipts/xcii230-selector-invariance.md
?? src/tools/arith_derive/accumulator.rs
?? tests/xcii229_accumulator_certificate.rs
?? tests/xcii230_selector_invariance.rs
```

## 8. Honest limits

- The rule is keyed on the XCII number in the receipt filename. A future
  *numberless* receipt that names a sealed op is not excluded by the cutoff;
  this repository's convention is to number receipts, and `--recheck` still
  reads the recorded `touched_ops`, so such a record cannot move the *selection*
  even if it changes a future *generation*. Generation is expected to be run at
  freeze time, not re-run to re-freeze.
- The manifest's recorded `touched_ops_rule` string is the freeze-time wording
  and is deliberately not edited, because editing it would change the manifest
  hash. The precise, current exclusion is the one in §2.
- This receipt is XCII.230, so it is itself excluded by the `>= 218` cutoff; it
  cannot contaminate the selection it audits.

## 9. Post-receipt re-verification

After this receipt was written (so the live receipt tree now contains it), the
same checks were rerun:

```
$ sha256sum research/sealed/targets.json
4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605  research/sealed/targets.json

$ python3 tools/select_sealed_targets.py --out /tmp/x230-final.json && cmp -s /tmp/x230-final.json research/sealed/targets.json && echo "gen byte-identical"
gen byte-identical

$ python3 tools/select_sealed_targets.py --recheck
recheck: recorded touched ops 66 (from research/sealed/targets.json)
recheck: live receipts under research/receipts would add 11 touched op(s), ignored: amontredc, cdiv, cmnegadd, cmod, divmod10, kmul, ksqr, modexp, montifier, montredc, muladd10
recheck: selection unchanged: 12 targets (6 arm + 6 x86, 11 distinct ops)
recheck rc=0

$ tools/cap.sh 12G -- cargo test --offline --test xcii218_sealed_targets --test xcii230_selector_invariance
... test result: ok. 5 passed; 0 failed ... (xcii218)
... test result: ok. 3 passed; 0 failed ... (xcii230)
cap.sh: group=3600722 rc=0 sampled_group_peak_rss_kb=163852 max_process_vmhwm_kb=133920
```

The new receipt did not change the derived touched set, the ordering, or the
manifest.
