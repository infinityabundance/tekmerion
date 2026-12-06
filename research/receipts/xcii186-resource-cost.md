# XCII.186 — pre-flight memory guard and a typed proof-cost model (T11.40.14.1–.3, T11.40.11.1–.2)

**Status: two definitions and the measurements that pin them.**
`tools/mem_guard.sh` is the pre-flight availability check the revised §7a rule
requires; `src/tools/cost.rs` is a typed definition of `Cost(Π)` — a weighted,
integer-only ordering of candidate proofs. This receipt records the rule as
binding, the XCII.172 host-memory finding as a *diagnosed condition*, the
memory state at the time of this run, the guard's four passing cases, the
weight definition, and the exact test / clippy / diff evidence.

**These are definitions and measurements. They are not comparative claims.**
No two proof strategies are compared here, no `Π*` is declared, and no
verification result is asserted. The cost weights are a choice for comparison,
not a universal truth; the memory numbers are point observations on this host,
not a benchmark.

## 1. The rule, as binding (`AGENTS.md` §7a, revised)

> Before any expensive command, read `free -g` and `/proc/pressure/memory`,
> record both, and choose the cap as `min(32G, available/3)` **sized to the
> task** (12 G full `cargo test`/clippy, 6 G lemma run, 3 G HOL capture). If
> available memory is under 3× the requested cap, stop and report instead of
> running. A cap so low that legitimate work fails is as wrong as no cap.

`tools/mem_guard.sh` implements that rule as a pre-flight gate, with no new
dependencies and no bashisms (`#!/bin/sh`):

* task classes `capture` → 3 G, `lemma` → 6 G, `build`/`test` → 12 G, or an
  explicit `--cap <N>G`;
* `recommended = min(32, floor(available/3))`, `chosen = min(recommended, class_cap)`;
* exit `3` (refuse) when `available < 3 × class_cap`, printing the exact numbers
  and **“stop and report instead of running”**;
* a warning on stderr (exit `0`) when PSI `full avg10 > 10 %` even if memory
  looks free;
* one machine-readable line on stdout in every allow/refuse case:

```
mem_guard: available_gb=<n> full_avg10=<x> class=<c> class_cap_gb=<n> recommended_gb=<n> chosen_gb=<n> verdict=<allow|refuse> reason=<text>
```

`MEMGUARD_FREE` (a replacement `free` command) and `MEMGUARD_PRESSURE` (a
replacement PSI file) are the testability overrides; `tests/mem_guard.sh` uses a
fake `free` and a fake pressure file so the four cases do not depend on the
host.

## 2. The XCII.172 finding, as a diagnosed condition

This is **not** re-measured this turn. It is the condition recorded in
`research/receipts/xcii172-dest-frame.md` §1, quoted here as the failure mode the
guard exists to catch:

* physical memory **125 GiB**;
* `MemAvailable` **0.5–1.2 GiB** (`free -g` rounded this to 0–2 GB);
* **≈178 GiB** of anonymous **anon + swap** held by the editor service cgroup
  (`zed-editor`, `Pss_Anon` ≈ 104.6 GB, `Swap` ≈ 81.0 GB);
* **≈35 %** PSI **full** memory stall (`full avg10=35.37`, `avg60=30.72`);
* `zed-editor` was the dominant consumer, not a project build.

At the start of *this* run that condition had cleared: available memory was
107 GiB and PSI `full avg10` was `0.00`. The guard is the mechanism that would
have refused the XCII.172 launch without the operator having to notice the stall
by hand.

## 3. Host memory at the time of this run

At task start (`2026-12-06`):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          17          92           0          16         107
Swap:            125          23         102
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.00 avg300=0.05 total=1046164903
full avg10=0.00 avg60=0.00 avg300=0.05 total=1037767074
```

Immediately before the final full-suite run (`2026-12-06T07:08:26Z`):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          18          93           0          15         107
Swap:            125          23         102
$ cat /proc/pressure/memory
some avg10=5.27 avg60=3.50 avg300=0.98 total=1049507357
full avg10=5.07 avg60=3.36 avg300=0.94 total=1041008489
```

After the runs:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          18          93           0          15         107
Swap:            125          23         102
$ cat /proc/pressure/memory
some avg10=1.30 avg60=2.77 avg300=0.93 total=1049514991
full avg10=1.25 avg60=2.66 avg300=0.89 total=1041015641
```

`available=107 G` is far above `3 × 12 G = 36 G`, so the 12 G cap was allowed
by the same rule the guard enforces. Both `tools/mem_guard.sh build` and
`tools/mem_guard.sh capture` were allowed at this state:

```
mem_guard: available_gb=107 full_avg10=0.00 class=build class_cap_gb=12 recommended_gb=32 chosen_gb=12 verdict=allow reason=ok
mem_guard: available_gb=107 full_avg10=0.00 class=capture class_cap_gb=3 recommended_gb=32 chosen_gb=3 verdict=allow reason=ok
```

No command was run concurrently with another; every heavy command below went
through `tools/cap.sh`, and every reported `cap.sh` line is pasted verbatim.

## 4. The guard's four test cases (`sh tests/mem_guard.sh`)

```
PASS: case 1: available=108G build -> allow, chosen_gb=12
PASS: case 2: available=10G lemma (needs 18G) -> refuse, exit 3
PASS: case 3: available=1200G --cap 64G -> chosen_gb=32 (capped)
PASS: case 4: available=108G full avg10=42% -> allow with warning

mem_guard tests: 4 passed, 0 failed
ALL PASS
```

The cases exercise: plenty of memory (`allow`, `chosen_gb` == class cap);
available below 3× the class cap (`refuse`, exit 3, with the phrase “stop and
report instead of running”); a large-memory `--cap 64G` request (chosen clamped
to 32); and high PSI pressure with free memory (`allow` plus a warning line).

## 5. The cost model (`src/tools/cost.rs`)

`Cost(Π)` is defined as the integer weighted sum of five measured components.
The weights are **explicit constants**, documented in the module as *a choice
for comparison, not a universal truth*; all arithmetic is `u128` (no floating
point), so the result is exact and reproducible:

| component | field | weight |
|---|---|---:|
| synthesis time | `synthesis_time_ms` | ×10 |
| kernel inferences | `kernel_inferences` | ×1000 |
| certificate size | `certificate_bytes` | ×1 |
| reusable dependencies | `reusable_dependencies` | ×10000 |
| peak memory | `peak_memory_kb` | ×1 |

```
total = synthesis_time_ms*10
      + kernel_inferences*1000
      + certificate_bytes
      + reusable_dependencies*10000
      + peak_memory_kb
```

`cheapest` returns the first minimum by `total` (`Iterator::min_by_key`), so the
tie-break is deterministic by slice order; an empty slice returns `None`.
`render` emits one line naming all five components and the total.

The module doc states the two properties the definition must not hide:
expansion is a **trade-off**, and a longer proof is **not** cheaper by length
alone. The tests pin one such case so the weights are visible rather than
silently baked in:

* `wide` = 10 inferences, 1 000 000 certificate bytes → `1 010 000`;
* `deep` = 500 inferences, 100 certificate bytes → `500 100`;
* under the shipped weights `deep` is cheaper; under an inference-heavy
  weighting (1 000 000 per inference, 1 per byte) `wide` becomes cheaper
  (`11 000 000` vs `500 000 100`). The order depends on the weights.

## 6. Tests, clippy, diff

New test `tests/xcii186_cost_model.rs` (4 tests):

```
running 4 tests
test certificate_size_and_inference_count_trade_off_is_visible ... ok
test cheapest_picks_lowest_total_and_first_on_a_tie ... ok
test render_names_every_component ... ok
test total_is_the_documented_integer_weighted_sum ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=832960 rc=0 sampled_group_peak_rss_kb=4586408 max_process_vmhwm_kb=2342504
```

Full suite on the delivered tree (`cargo test --offline`, output saved to
`.bench/xcii186/cargo-test.log`; 119 test binaries):

```
passed=1378 failed=0 ignored=7
cap.sh: group=859773 rc=0 sampled_group_peak_rss_kb=275156 max_process_vmhwm_kb=258024
```

(The low group peak here is the test-execution phase; the earlier run on the
same tree, whose compile phase was still fresh, reported
`cap.sh: group=840935 rc=0 sampled_group_peak_rss_kb=8688500 max_process_vmhwm_kb=2064612`.)

Clippy:

```
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 12.73s
cap.sh: group=837681 rc=0 sampled_group_peak_rss_kb=2145700 max_process_vmhwm_kb=1079460
```

An earlier clippy attempt failed with `clippy::needless_lifetimes` on the
explicit `'a` in `cheapest`; the signature was elided to the identical type and
the re-run above is clean. No existing test was weakened or deleted.

Diff (targeted; no whole-file reformat):

```
$ git --no-pager diff --stat
 src/tools/mod.rs | 1 +
 1 file changed, 1 insertion(+)
```

The one tracked edit is the `pub mod cost;` line. The four new files
(`tools/mem_guard.sh`, `tests/mem_guard.sh`, `src/tools/cost.rs`,
`tests/xcii186_cost_model.rs`) and this receipt are untracked additions; `tools/cap.sh`,
`src/tools/arith_derive/*`, `src/tools/emit.rs`, `src/bin/capture_outcome.rs`,
`coverage.csv`, `TODO.md` and the HOL files were not touched.

## 7. Honest limits

* **The weights are a definition.** A different weighting gives a different
  `Π*`. §5 and the test make that dependence explicit; nothing here claims the
  shipped weights are correct for any project but this one.
* **The memory numbers are point observations.** They are not a benchmark and
  not a comparison of hosts. The XCII.172 figures are quoted from a committed
  receipt as a diagnosed condition, not re-measured here.
* **The guard is a pre-flight check, not a cap.** It refuses or warns before a
  command; the hard cap remains `tools/cap.sh` (RLIMIT_AS per process). A cap
  that fires is a result, not a retry.
* **Nothing is on the native verdict path.** Neither `mem_guard.sh` nor
  `cost::cheapest` decides admissibility; the latter only orders candidates.

## 8. Reproduction

```
sh tests/mem_guard.sh
tools/cap.sh 12G -- cargo test --offline
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
tools/mem_guard.sh build
```
